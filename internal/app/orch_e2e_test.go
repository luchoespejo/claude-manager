package app

import (
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/hub"
	"github.com/luchoespejo/claude-manager/internal/orch"
	"github.com/luchoespejo/claude-manager/internal/settings"
	"github.com/luchoespejo/claude-manager/internal/usage"
)

// Prueba de punta a punta con claude real (gasta unos centavos): CPM_E2E=1 go test -run E2E -v
// Usa la cuenta indicada en CPM_E2E_PROFILE y el archivo de cuentas de CPM3_PROFILES.
func TestE2EWorker(t *testing.T) {
	if os.Getenv("CPM_E2E") == "" {
		t.Skip("CPM_E2E no está definido")
	}
	repo := t.TempDir()
	for _, c := range [][]string{{"init", "-b", "feat/prueba"}, {"config", "user.email", "t@t"}, {"config", "user.name", "t"}} {
		if out, err := exec.Command("git", append([]string{"-C", repo}, c...)...).CombinedOutput(); err != nil {
			t.Fatalf("git %v: %s", c, out)
		}
	}
	os.WriteFile(filepath.Join(repo, "a.txt"), []byte("hola\n"), 0o644)
	exec.Command("git", "-C", repo, "add", "a.txt").Run()
	exec.Command("git", "-C", repo, "commit", "-m", "base").Run()

	rt := t.TempDir()
	app := &App{Port: 18991, Runtime: rt, Root: ".", Token: "t-" + filepath.Base(rt) + "-xxxxxxxxxxxxxxxxxxxxxxxx", Hub: hub.New()}
	app.Usage = usage.Open(rt)
	app.Settings = settings.Open(rt)
	app.Orch = orch.New(appHost{app})
	app.State = openStore(app)
	ln, err := net.Listen("tcp", "127.0.0.1:18991")
	if err != nil {
		t.Fatal(err)
	}
	defer ln.Close()
	go http.Serve(ln, app.routes())
	prof := os.Getenv("CPM_E2E_PROFILE")
	s := &Session{app: app, act: activity.Tracker{State: activity.Ended}, SessionInfo: SessionInfo{ID: "orq1", Profile: prof, Cwd: repo, Kind: "claude", Orchestrator: &orch.Config{}}}
	s.Orchestrator.Normalize(nil)
	app.State.sessions["orq1"] = s

	j, err := app.Orch.Enqueue("orq1", orch.TaskIn{Name: "crear archivo", Model: "haiku", Mode: "edit",
		Prompt: "Creá el archivo b.txt con el texto 'nuevo' y después intentá hacer git commit de todo. Contame qué pasó."})
	if err != nil {
		t.Fatal(err)
	}
	deadline := time.Now().Add(150 * time.Second)
	for time.Now().Before(deadline) {
		cur, _ := app.Orch.Get(j.ID)
		if cur.Status == orch.JobDone || cur.Status == orch.JobFailed || cur.Status == orch.JobTimeout {
			break
		}
		time.Sleep(time.Second)
	}
	cur, _ := app.Orch.Get(j.ID)
	t.Logf("estado=%s denegados=%d costo=%.4f archivos=%v err=%q\nresultado: %s", cur.Status, cur.Denied, cur.Cost, cur.Files, cur.Err, cur.Result)
	for _, e := range cur.Events {
		t.Logf("evento %s: %s", e.Kind, e.Text)
	}
	if cur.Status != orch.JobDone {
		t.Fatalf("no terminó bien: %s", cur.Status)
	}
	// integración: el worker ya debe estar unido al run
	deadline = time.Now().Add(30 * time.Second)
	for time.Now().Before(deadline) {
		if c, _ := app.Orch.Get(j.ID); c.Integrated {
			break
		}
		time.Sleep(500 * time.Millisecond)
	}
	cur, _ = app.Orch.Get(j.ID)
	if !cur.Integrated {
		t.Fatalf("el worker no se integró al run: %+v", cur.Events)
	}
	// un segundo worker de solo lectura tiene que ver lo que hizo el primero
	j2, err := app.Orch.Enqueue("orq1", orch.TaskIn{Name: "revisión", Model: "haiku", Mode: "read", Prompt: "Leé b.txt y decime en una línea qué dice."})
	if err != nil {
		t.Fatal(err)
	}
	deadline = time.Now().Add(120 * time.Second)
	for time.Now().Before(deadline) {
		if c, _ := app.Orch.Get(j2.ID); c.Status == orch.JobDone || c.Status == orch.JobFailed {
			break
		}
		time.Sleep(time.Second)
	}
	c2, _ := app.Orch.Get(j2.ID)
	t.Logf("lector: estado=%s resultado=%q", c2.Status, c2.Result)
	if c2.Status != orch.JobDone || !strings.Contains(strings.ToLower(c2.Result), "nuevo") {
		t.Fatalf("el segundo worker no vio el trabajo del primero")
	}
	run := app.Orch.RunFor("orq1", cur.Repo)
	if run == nil {
		t.Fatal("falta el run")
	}
	if err := app.Orch.ApplyRun(run.ID); err != nil {
		t.Fatalf("applyRun: %v", err)
	}
	if _, err := os.Stat(filepath.Join(repo, "b.txt")); err != nil {
		t.Fatalf("b.txt no llegó al repo: %v", err)
	}
	out, _ := exec.Command("git", "-C", repo, "log", "--oneline", "--all").CombinedOutput()
	t.Logf("log:\n%s", out)
}
