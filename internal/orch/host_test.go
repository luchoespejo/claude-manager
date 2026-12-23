package orch

import (
	"os"
	"os/exec"
	"path/filepath"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/model"
)

// fakeHost es un Host de mentira: lo justo para probar el orquestador sin armar un servidor entero.
type fakeHost struct {
	runtime string
	port    int
}

func (h fakeHost) Runtime() string                         { return h.runtime }
func (h fakeHost) Port() int                               { return h.port }
func (h fakeHost) Secret() string                          { return "tok-" + filepath.Base(h.runtime) + "-xxxxxxxxxxxxxxxxxxxx" }
func (h fakeHost) Changed()                                {}
func (h fakeHost) Session(string) (HostSession, bool)      { return HostSession{}, false }
func (h fakeHost) Profile(n string) (model.Profile, error) { return model.Profile{Name: n}, nil }
func (h fakeHost) SessionEnv(model.Profile) []string       { return nil }
func (h fakeHost) FiveHourPct(string) (float64, bool)      { return 0, false }
func (h fakeHost) GlobalWorkers() int                      { return 6 }
func (h fakeHost) Role(string) (model.Role, bool)          { return model.Role{}, false }
func (h fakeHost) Roles() []model.Role                     { return nil }
func (h fakeHost) RulesFor(model.Role) string              { return "" }

func testService(t *testing.T) (*Service, string) {
	t.Helper()
	return New(fakeHost{runtime: t.TempDir(), port: 18992}), t.TempDir()
}

// gitRepo arma un repo mínimo con un commit, en la rama feat/x.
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
