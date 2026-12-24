package recent

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

// use deja una cuenta con una conversación en esa carpeta, fechada hace `ago`.
func use(t *testing.T, p model.Profile, cwd string, ago time.Duration) {
	t.Helper()
	dir := transcript.ProjectDir(p.ConfigDir, cwd)
	os.MkdirAll(dir, 0o755)
	f := filepath.Join(dir, "c.jsonl")
	os.WriteFile(f, []byte("{}\n"), 0o644)
	at := time.Now().Add(-ago)
	os.Chtimes(f, at, at)
	known := filepath.Join(p.ConfigDir, ".claude.json")
	os.WriteFile(known, projects(cwd), 0o644)
}

// projects arma el .claude.json con esas carpetas. Va con Marshal: en Windows la ruta trae «\\» y pegada a mano rompe el JSON.
func projects(paths ...string) []byte {
	m := map[string]struct{}{}
	for _, p := range paths {
		m[p] = struct{}{}
	}
	b, _ := json.Marshal(map[string]any{"projects": m})
	return b
}

func TestFoldersAndSuggest(t *testing.T) {
	proyecto := t.TempDir()
	a := model.Profile{Name: "a", ConfigDir: t.TempDir()}
	b := model.Profile{Name: "b", ConfigDir: t.TempDir()}
	use(t, a, proyecto, 48*time.Hour)
	use(t, b, proyecto, time.Hour) // la usó más cerca en el tiempo

	got := Folders([]model.Profile{a, b}, 10)
	if len(got) != 1 || got[0].Profile != "b" || got[0].Name != filepath.Base(proyecto) {
		t.Fatalf("debía quedar la cuenta del uso más reciente: %+v", got)
	}
	if s := SuggestProfile([]model.Profile{a, b}, proyecto); s != "b" {
		t.Fatalf("sugerencia: %q", s)
	}
	if s := SuggestProfile([]model.Profile{a, b}, t.TempDir()); s != "" {
		t.Fatalf("carpeta sin uso: %q", s)
	}
}

func TestFoldersSkipsMissingDirsAndHonorsLimit(t *testing.T) {
	p := model.Profile{Name: "a", ConfigDir: t.TempDir()}
	p1, p2 := t.TempDir(), t.TempDir()
	use(t, p, p1, 2*time.Hour)
	// use pisa .claude.json: lo reescribimos con las tres carpetas, una inexistente.
	os.WriteFile(filepath.Join(p.ConfigDir, ".claude.json"), projects(p1, p2, filepath.Join(t.TempDir(), "no-existe")), 0o644)
	use2 := transcript.ProjectDir(p.ConfigDir, p2)
	os.MkdirAll(use2, 0o755)
	os.WriteFile(filepath.Join(use2, "c.jsonl"), []byte("{}\n"), 0o644)
	if got := Folders([]model.Profile{p}, 10); len(got) != 2 {
		t.Fatalf("la inexistente no cuenta: %+v", got)
	}
	if got := Folders([]model.Profile{p}, 1); len(got) != 1 || got[0].Path != p2 {
		t.Fatalf("el límite se queda con la más reciente: %+v", got)
	}
}

func TestTrustedMiraLaCarpetaYLasDeArriba(t *testing.T) {
	cfg, base := t.TempDir(), t.TempDir()
	repo, otro := filepath.Join(base, "repo"), filepath.Join(base, "otro")
	b, _ := json.Marshal(map[string]any{"projects": map[string]any{
		repo: map[string]bool{"hasTrustDialogAccepted": true},
		otro: map[string]bool{"hasTrustDialogAccepted": false},
	}})
	os.WriteFile(filepath.Join(cfg, ".claude.json"), b, 0o600)
	for dir, want := range map[string]bool{
		repo:                                  true,
		filepath.Join(repo, "sub", "hondo"):   true,
		otro:                                  false,
		filepath.Join(base, "repo-worktrees"): false,
	} {
		if got := Trusted(model.Profile{ConfigDir: cfg}, dir); got != want {
			t.Errorf("Trusted(%q) = %v, quería %v", dir, got, want)
		}
	}
	if Trusted(model.Profile{ConfigDir: t.TempDir()}, repo) {
		t.Error("sin archivo de la cuenta no hay confianza")
	}
}

// chat deja una conversación con título (su primer mensaje) en esa carpeta, fechada hace `ago`.
func chat(t *testing.T, p model.Profile, cwd, id, texto string, ago time.Duration) {
	t.Helper()
	dir := transcript.ProjectDir(p.ConfigDir, cwd)
	os.MkdirAll(dir, 0o755)
	f := filepath.Join(dir, id+".jsonl")
	line, _ := json.Marshal(map[string]any{"type": "user", "message": map[string]any{"role": "user", "content": texto}})
	os.WriteFile(f, append(line, '\n'), 0o644)
	at := time.Now().Add(-ago)
	os.Chtimes(f, at, at)
}

func TestChatsDeTodasLasCuentasFiltroYPagina(t *testing.T) {
	p1, p2 := t.TempDir(), t.TempDir()
	a := model.Profile{Name: "a", ConfigDir: t.TempDir()}
	b := model.Profile{Name: "b", ConfigDir: t.TempDir()}
	os.WriteFile(filepath.Join(a.ConfigDir, ".claude.json"), projects(p1), 0o644)
	os.WriteFile(filepath.Join(b.ConfigDir, ".claude.json"), projects(p1, p2), 0o644)
	chat(t, a, p1, "11111111-1111-1111-1111-111111111111", "de a", 3*time.Hour)
	chat(t, b, p1, "22222222-2222-2222-2222-222222222222", "de b en p1", time.Hour)
	chat(t, b, p2, "33333333-3333-3333-3333-333333333333", "de b en p2", 2*time.Hour)
	ps := []model.Profile{a, b}

	todas := Chats(ps, "", 0, 10)
	if len(todas) != 3 || todas[0].Profile != "b" || todas[0].Title != "de b en p1" || todas[2].Profile != "a" {
		t.Fatalf("todas, de la más reciente a la más vieja y con su cuenta: %+v", todas)
	}
	if todas[1].Path != filepath.Clean(p2) || todas[1].Name != filepath.Base(p2) {
		t.Fatalf("cada conversación lleva su carpeta: %+v", todas[1])
	}
	if sola := Chats(ps, "a", 0, 10); len(sola) != 1 || sola[0].Profile != "a" {
		t.Fatalf("filtro por cuenta: %+v", sola)
	}
	if pag := Chats(ps, "", 1, 1); len(pag) != 1 || pag[0].Title != "de b en p2" {
		t.Fatalf("segunda página: %+v", pag)
	}
	if fuera := Chats(ps, "", 5, 10); len(fuera) != 0 {
		t.Fatalf("más allá del final: %+v", fuera)
	}
}

func TestChatsInSoloDeEsaCarpeta(t *testing.T) {
	p1, p2, sinHistorial := t.TempDir(), t.TempDir(), t.TempDir()
	a := model.Profile{Name: "a", ConfigDir: t.TempDir()}
	b := model.Profile{Name: "b", ConfigDir: t.TempDir()}
	os.WriteFile(filepath.Join(a.ConfigDir, ".claude.json"), projects(p1), 0o644)
	os.WriteFile(filepath.Join(b.ConfigDir, ".claude.json"), projects(p1, p2), 0o644)
	chat(t, a, p1, "11111111-1111-1111-1111-111111111111", "de a", 3*time.Hour)
	chat(t, b, p1, "22222222-2222-2222-2222-222222222222", "de b en p1", time.Hour)
	chat(t, b, p2, "33333333-3333-3333-3333-333333333333", "de b en p2", 2*time.Hour)
	ps := []model.Profile{a, b}

	if en := ChatsIn(ps, "", p1, 0, 10); len(en) != 2 || en[0].Title != "de b en p1" || en[1].Profile != "a" {
		t.Fatalf("solo p1, de las dos cuentas: %+v", en)
	}
	if en := ChatsIn(ps, "b", p2, 0, 10); len(en) != 1 || en[0].Title != "de b en p2" {
		t.Fatalf("carpeta y cuenta a la vez: %+v", en)
	}
	if en := ChatsIn(ps, "", sinHistorial, 0, 10); len(en) != 0 {
		t.Fatalf("una carpeta sin historial no devuelve nada: %+v", en)
	}
}
