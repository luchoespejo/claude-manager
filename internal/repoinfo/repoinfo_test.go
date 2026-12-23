package repoinfo

import (
	"os"
	"os/exec"
	"path/filepath"
	"sync/atomic"
	"testing"
	"time"
)

func git(t *testing.T, dir string, args ...string) {
	t.Helper()
	cmd := exec.Command("git", args...)
	cmd.Dir = dir
	cmd.Env = append(cmd.Environ(), "GIT_AUTHOR_NAME=t", "GIT_AUTHOR_EMAIL=t@t", "GIT_COMMITTER_NAME=t", "GIT_COMMITTER_EMAIL=t@t")
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("git %v: %v %s", args, err, out)
	}
}

func TestLeerRepoYWorktree(t *testing.T) {
	base := t.TempDir()
	repo := filepath.Join(base, "tienda")
	git(t, base, "init", "-q", "-b", "develop", repo)
	git(t, repo, "commit", "-q", "--allow-empty", "-m", "uno")
	wt := filepath.Join(base, "tienda-worktrees", "cupones")
	git(t, repo, "worktree", "add", "-q", "-b", "fix/WEB-865-cupones", wt)

	if i := Leer(repo); i.Name != "tienda" || i.Branch != "develop" || i.Worktree {
		t.Fatalf("repo: %+v", i)
	}
	i := Leer(wt)
	if i.Name != "tienda" || i.Branch != "fix/WEB-865-cupones" || !i.Worktree || i.Root != Leer(repo).Root {
		t.Fatalf("worktree: %+v", i)
	}
	// Una subcarpeta del repo es del repo, no un worktree.
	sub := filepath.Join(repo, "docs")
	if err := os.Mkdir(sub, 0o755); err != nil {
		t.Fatal(err)
	}
	if i := Leer(sub); i.Name != "tienda" || i.Worktree {
		t.Fatalf("subcarpeta: %+v", i)
	}
	if i := Leer(t.TempDir()); i.Root != "" {
		t.Fatalf("sin git: %+v", i)
	}
}

func TestCacheNoEsperaYRefresca(t *testing.T) {
	var avisos, lecturas atomic.Int32
	var reloj atomic.Int64
	reloj.Store(1000)
	listo := make(chan struct{}, 4)
	c := New(func() { avisos.Add(1); listo <- struct{}{} })
	c.ahora = func() time.Time { return time.Unix(reloj.Load(), 0) }
	c.leer = func(string) Info { n := lecturas.Add(1); return Info{Name: "r", Branch: "b" + string(rune('0'+n))} }

	if i := c.Get("/x"); i.Name != "" {
		t.Fatalf("la primera vez no espera a git: %+v", i)
	}
	<-listo
	if i := c.Get("/x"); i.Branch != "b1" {
		t.Fatalf("tras leer: %+v", i)
	}
	reloj.Add(int64(vigencia/time.Second) + 1)
	if i := c.Get("/x"); i.Branch != "b1" {
		t.Fatalf("vieja mientras refresca: %+v", i)
	}
	<-listo
	if i := c.Get("/x"); i.Branch != "b2" {
		t.Fatalf("refrescada: %+v", i)
	}
	if avisos.Load() != 2 {
		t.Fatalf("avisos: %d", avisos.Load())
	}
}
