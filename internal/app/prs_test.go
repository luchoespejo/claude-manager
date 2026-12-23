package app

import (
	"net/http/httptest"
	"os/exec"
	"testing"
)

// Un número que no es un entero positivo no llega a gh.
func TestPRRejectsBadNumber(t *testing.T) {
	app, _ := testApp(t)
	// La sesión necesita una carpeta que sea un repo git: sin eso apiPR contesta «no es un repo» (200) antes de mirar el
	// número, y el test dependería de correr dentro del repo del proyecto (en una copia sin .git fallaba).
	repo := t.TempDir()
	if out, err := exec.Command("git", "-C", repo, "init", "-q").CombinedOutput(); err != nil {
		t.Skipf("sin git para armar el repo de prueba: %v %s", err, out)
	}
	permSession(t, app).Cwd = repo
	for _, n := range []string{"abc", "-1", "0", "1;ls"} {
		r := httptest.NewRequest("GET", "/x", nil)
		r.SetPathValue("id", "s1")
		r.SetPathValue("n", n)
		rec := httptest.NewRecorder()
		app.apiPR(rec, r)
		if rec.Code == 200 {
			t.Errorf("%q debía rechazarse", n)
		}
	}
}
