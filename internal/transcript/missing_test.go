package transcript

import (
	"os"
	"path/filepath"
	"testing"
)

func TestMissingSoloCuandoNoHayConversacionEnNingunProyecto(t *testing.T) {
	const id = "4205504d-d27e-4138-8849-29c17668d61a"
	cfg := t.TempDir()

	// Sin projects/ no se puede saber: no se descarta el resume.
	if Missing(cfg, id) {
		t.Fatal("sin carpeta projects no debería darla por inexistente")
	}
	if Missing("", id) || Missing(cfg, "../raro") {
		t.Fatal("sin carpeta de configuración o con un id inválido no debería darla por inexistente")
	}

	otro := filepath.Join(cfg, "projects", "-home-x-otro")
	if err := os.MkdirAll(otro, 0o755); err != nil {
		t.Fatal(err)
	}
	if !Missing(cfg, id) {
		t.Fatal("con projects/ y sin el archivo, la conversación no existe")
	}

	// Está en otra carpeta de trabajo: igual existe.
	if err := os.WriteFile(filepath.Join(otro, id+".jsonl"), []byte("{}\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	if Missing(cfg, id) {
		t.Fatal("la conversación existe en otro proyecto")
	}
}
