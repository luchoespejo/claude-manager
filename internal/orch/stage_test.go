package orch

import (
	"github.com/luchoespejo/claude-manager/internal/model"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

// Los .pyc y __pycache__ que deja un worker al probar no deben entrar al diff ni al commit.
func TestStageWorkerSkipsJunk(t *testing.T) {
	dir := t.TempDir()
	run := func(args ...string) string {
		c := exec.Command("git", args...)
		c.Dir = dir
		out, err := c.CombinedOutput()
		if err != nil {
			t.Fatalf("git %v: %v\n%s", args, err, out)
		}
		return string(out)
	}
	run("init", "-q")
	os.MkdirAll(filepath.Join(dir, "pkg", "__pycache__"), 0o755)
	os.WriteFile(filepath.Join(dir, "pkg", "a.py"), []byte("x=1\n"), 0o644)
	os.WriteFile(filepath.Join(dir, "pkg", "__pycache__", "a.cpython-312.pyc"), []byte("bin"), 0o644)
	os.WriteFile(filepath.Join(dir, "b.pyc"), []byte("bin"), 0o644)
	if err := stageWorker(dir, 10*time.Second); err != nil {
		t.Fatal(err)
	}
	got := run("diff", "--cached", "--name-only")
	if strings.TrimSpace(got) != "pkg/a.py" {
		t.Fatalf("staged = %q, quería solo pkg/a.py", got)
	}
}

// Los ajustes de rol de una corrida pisan al rol, y los inválidos se descartan al normalizar.
func TestRoleTune(t *testing.T) {
	c := Config{RoleTune: map[string]RoleTune{
		"Back":       {Model: "opus", MaxTurns: 3},
		"Front":      {Model: "con espacio; rm"},
		"mal/nombre": {Effort: "low"},
	}}
	c.NormalizeShape()
	if len(c.RoleTune) != 1 {
		t.Fatalf("debía quedar solo Back: %+v", c.RoleTune)
	}
	r := c.tuned(model.Role{Name: "Back", Model: "sonnet", Effort: "low", MaxTurns: 40})
	if r.Model != "opus" || r.Effort != "low" || r.MaxTurns != 5 {
		t.Fatalf("rol ajustado = %+v", r)
	}
	if got := c.tuned(model.Role{Name: "Otro", Model: "haiku"}); got.Model != "haiku" {
		t.Fatalf("un rol sin ajuste no cambia: %+v", got)
	}
}
