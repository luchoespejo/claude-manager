package app

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/ghpr"
	"github.com/luchoespejo/claude-manager/internal/hub"
	"github.com/luchoespejo/claude-manager/internal/library"
	"github.com/luchoespejo/claude-manager/internal/orch"
	"github.com/luchoespejo/claude-manager/internal/perms"
	"github.com/luchoespejo/claude-manager/internal/remote"
	"github.com/luchoespejo/claude-manager/internal/settings"
	"github.com/luchoespejo/claude-manager/internal/usage"
)

func testApp(t *testing.T) (*App, string) {
	t.Helper()
	rt := t.TempDir()
	app := &App{Port: 18992, Runtime: rt, Root: ".", Token: "tok-" + filepath.Base(rt) + "-xxxxxxxxxxxxxxxxxxxx", Hub: hub.New()}
	app.Remote = remote.New(rt)
	app.PRs = ghpr.New()
	app.Perms = perms.New()
	app.Usage = usage.Open(rt)
	app.Settings = settings.Open(rt)
	app.Orch = orch.New(appHost{app})
	app.State = openStore(app)
	return app, t.TempDir()
}

func gitRepo(t *testing.T, dir string) {
	t.Helper()
	for _, c := range [][]string{{"init", "-b", "feat/x"}, {"config", "user.email", "t@t"}, {"config", "user.name", "t"}} {
		if out, err := exec.Command("git", append([]string{"-C", dir}, c...)...).CombinedOutput(); err != nil {
			t.Fatalf("git %v: %s", c, out)
		}
	}
	os.WriteFile(filepath.Join(dir, "a.txt"), []byte("x\n"), 0o644)
	exec.Command("git", "-C", dir, "add", "a.txt").Run()
	exec.Command("git", "-C", dir, "commit", "-m", "base").Run()
}

func TestDefaultLibraryIsValid(t *testing.T) {
	s := settings.Defaults()
	if err := settings.Validate(&s); err != nil {
		t.Fatal(err)
	}
	s.Blocks = s.Blocks[1:] // sin General
	if err := library.Validate(s.Blocks, s.Roles, s.Flows); err == nil || !strings.Contains(err.Error(), "General") {
		t.Fatalf("debía exigir General, dio %v", err)
	}
	s = settings.Defaults()
	s.Roles[0].Blocks = []string{"NoExiste"}
	if err := library.Validate(s.Blocks, s.Roles, s.Flows); err == nil {
		t.Fatal("debía rechazar un bloque inexistente")
	}
}

func TestRulesForPutsGeneralFirst(t *testing.T) {
	app, _ := testApp(t)
	r, _ := app.Settings.Role("Back")
	txt := app.Settings.RulesFor(r)
	if !strings.HasPrefix(txt, "## General") || !strings.Contains(txt, "## Backend") || strings.Contains(txt, "## Frontend") {
		t.Fatalf("reglas mal armadas:\n%s", txt)
	}
}

func TestDefaultFlowsValid(t *testing.T) {
	s := settings.Defaults()
	if err := settings.Validate(&s); err != nil {
		t.Fatal(err)
	}
	if len(s.Flows) != 3 || len(s.Flows[0].Config.Stages) != 3 || !s.Flows[2].Config.Coordinator {
		t.Fatalf("plantillas de fábrica inesperadas: %+v", s.Flows)
	}
	s.Flows = append(s.Flows, Flow{Name: s.Flows[0].Name})
	if err := settings.Validate(&s); err == nil {
		t.Fatal("debía rechazar plantilla repetida")
	}
	s = settings.Defaults()
	s.UIZoom = 300
	if err := settings.Validate(&s); err == nil {
		t.Fatal("zoom fuera de rango")
	}
}
