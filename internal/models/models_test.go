package models

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/model"
)

func write(t *testing.T, path, body string) {
	t.Helper()
	os.MkdirAll(filepath.Dir(path), 0o700)
	if err := os.WriteFile(path, []byte(body), 0o600); err != nil {
		t.Fatal(err)
	}
}

// Gana el catálogo más reciente, y se descartan los ids raros y los niveles de esfuerzo que no existen.
func TestCatalogTakesNewestAndFilters(t *testing.T) {
	dir := t.TempDir()
	cat := filepath.Join(dir, "cache", "model-catalog")
	write(t, filepath.Join(cat, "a-cc.json"), `{"fetchedAt":1,"catalog":{"config":{"models":[{"id":"viejo","name":"Viejo"}]},"state":{"model":"viejo"}}}`)
	write(t, filepath.Join(cat, "b-cc.json"), `{"fetchedAt":9,"catalog":{"config":{"models":[
		{"id":"opus","name":"Opus","fast_mode":{"type":"x"},"runtime":{"effort_levels":["low","raro","max"],"default_effort":"raro"}},
		{"id":"con espacio","name":"Malo"}]},"state":{"model":"opus"}}}`)
	ms, cur, fetched, ok := Catalog(dir)
	if !ok || fetched != 9 || cur != "opus" || len(ms) != 1 {
		t.Fatalf("catálogo inesperado: %+v %q %d %v", ms, cur, fetched, ok)
	}
	if got := ms[0]; !got.Fast || got.DefaultEffort != "" || len(got.Efforts) != 2 {
		t.Fatalf("modelo mal leído: %+v", got)
	}
	if _, _, _, ok := Catalog(t.TempDir()); ok {
		t.Fatal("sin archivo debía dar ok=false")
	}
}

func TestAliasesFallback(t *testing.T) {
	dir := t.TempDir()
	list, cur := Aliases(model.Profile{ConfigDir: dir})
	if len(list) != 3 || cur != "" {
		t.Fatalf("sin archivos van los 3 alias base: %+v %q", list, cur)
	}
	write(t, filepath.Join(dir, ".claude.json"), `{"additionalModelOptionsCache":[{"value":"opus","label":"dup"},{"value":"extra-1","label":"Extra"},{"value":"mal id","label":"x"}]}`)
	write(t, filepath.Join(dir, "settings.json"), `{"model":"sonnet","availableModels":["Sonnet","extra-1"]}`)
	list, cur = Aliases(model.Profile{ConfigDir: dir})
	if cur != "sonnet" || len(list) != 2 || list[0].Value != "sonnet" || list[1].Value != "extra-1" {
		t.Fatalf("filtrado por availableModels: %+v %q", list, cur)
	}
}
