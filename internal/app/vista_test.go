package app

import (
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/activity"
)

// «Marcar como vista» apaga solo el verde (terminó); una sesión que te espera o trabaja no se toca.
func TestMarcarVistaSoloApagaElVerde(t *testing.T) {
	a, repo := appConWorktree(t)
	v, code, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "shell", Name: "uno"})
	if err != nil {
		t.Fatalf("createSession: %v (%d)", err, code)
	}
	s := a.State.session(v.ID)
	estado := func() string { s.mu.Lock(); defer s.mu.Unlock(); return s.act.State }
	marcar := func() int {
		req := httptest.NewRequest("POST", "/api/sessions/"+v.ID+"/seen", nil)
		req.SetPathValue("id", v.ID)
		rec := httptest.NewRecorder()
		a.apiSeenSession(rec, req)
		return rec.Code
	}

	s.setState(activity.Attention, "permiso")
	if c := marcar(); c != http.StatusNoContent || estado() != activity.Attention {
		t.Errorf("una sesión que espera no se da por vista: código %d, estado %q", c, estado())
	}
	s.setState(activity.Done, "terminó")
	if c := marcar(); c != http.StatusNoContent || estado() != activity.Idle {
		t.Errorf("el verde debía pasar a lista: código %d, estado %q", c, estado())
	}

	req := httptest.NewRequest("POST", "/api/sessions/no-existe/seen", nil)
	req.SetPathValue("id", "no-existe")
	rec := httptest.NewRecorder()
	a.apiSeenSession(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Errorf("sesión inexistente: código %d, quería 404", rec.Code)
	}
}
