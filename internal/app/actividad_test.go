package app

import (
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

// Un evento de claude marca el movimiento de la sesión; sin eventos no hay marca (el celular no la confunde con "reciente").
func TestSessionActiveAtFollowsHooks(t *testing.T) {
	app, _ := testApp(t)
	s := permSession(t, app)
	if v := s.view(); v.ActiveAt != 0 {
		t.Fatalf("sin eventos no debía haber marca: %d", v.ActiveAt)
	}
	antes := time.Now().Add(-time.Second).UnixMilli()
	r := httptest.NewRequest("POST", "/hook", strings.NewReader(`{"hook_event_name":"UserPromptSubmit"}`))
	r.Header.Set("X-Session", "s1")
	app.apiHook(httptest.NewRecorder(), r)
	if v := s.view(); v.ActiveAt < antes {
		t.Fatalf("el hook debía marcar la actividad: %d < %d", v.ActiveAt, antes)
	}
}
