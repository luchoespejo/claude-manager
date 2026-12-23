package app

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/perms"
)

func permSession(t *testing.T, app *App) *Session {
	t.Helper()
	s := &Session{app: app, SessionInfo: SessionInfo{ID: "s1", Kind: "claude"}, act: activity.Tracker{State: activity.Attention}}
	app.State.sessions["s1"] = s
	return s
}

// hookCall manda un evento de hook como lo haría claude y devuelve la respuesta cuando el servidor contesta.
func hookCall(app *App, ctx context.Context, body string) <-chan *httptest.ResponseRecorder {
	out := make(chan *httptest.ResponseRecorder, 1)
	go func() {
		r := httptest.NewRequest("POST", "/hook", strings.NewReader(body)).WithContext(ctx)
		r.Header.Set("X-Session", "s1")
		w := httptest.NewRecorder()
		app.apiHook(w, r)
		out <- w
	}()
	return out
}

func waitPerm(t *testing.T, app *App) *perms.Pending {
	t.Helper()
	for i := 0; i < 200; i++ {
		if l := app.Perms.List(); len(l) > 0 {
			return l[0]
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Fatal("el permiso nunca quedó pendiente")
	return nil
}

func decide(app *App, id, body string) int {
	r := httptest.NewRequest("POST", "/api/permissions/"+id, strings.NewReader(body))
	r.SetPathValue("id", id)
	w := httptest.NewRecorder()
	app.apiDecidePermission(w, r)
	return w.Code
}

func TestPermissionAllowDeny(t *testing.T) {
	app, _ := testApp(t)
	permSession(t, app)
	for _, c := range []struct{ decision, behavior string }{{"allow", "allow"}, {"deny", "deny"}} {
		res := hookCall(app, context.Background(), `{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"ls"}}`)
		p := waitPerm(t, app)
		if p.Tool != "Bash" || p.Input["command"] != "ls" {
			t.Fatalf("pedido mal guardado: %+v", p)
		}
		if code := decide(app, p.ID, `{"decision":"`+c.decision+`"}`); code != 204 {
			t.Fatalf("decidir dio %d", code)
		}
		w := <-res
		var out struct {
			H struct {
				D struct{ Behavior string } `json:"decision"`
			} `json:"hookSpecificOutput"`
		}
		json.Unmarshal(w.Body.Bytes(), &out)
		if out.H.D.Behavior != c.behavior {
			t.Fatalf("%s: esperaba %s, dio %s", c.decision, c.behavior, w.Body.String())
		}
		if len(app.Perms.List()) != 0 {
			t.Fatal("el pedido tenía que borrarse")
		}
		if code := decide(app, p.ID, `{"decision":"allow"}`); code != 404 {
			t.Fatalf("decidir dos veces debía dar 404, dio %d", code)
		}
	}
}

func TestPermissionQuestionAnswers(t *testing.T) {
	app, _ := testApp(t)
	permSession(t, app)
	res := hookCall(app, context.Background(), `{"hook_event_name":"PermissionRequest","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"¿A?"}]}}`)
	p := waitPerm(t, app)
	decide(app, p.ID, `{"decision":"allow","answers":{"¿A?":"sí"}}`)
	w := <-res
	if !strings.Contains(w.Body.String(), `"answers":{"¿A?":"sí"}`) || !strings.Contains(w.Body.String(), `"questions"`) {
		t.Fatalf("la respuesta tenía que viajar en updatedInput junto al input original: %s", w.Body.String())
	}
	// Sin respuestas no hay nada que mandar: claude sigue con su diálogo.
	res = hookCall(app, context.Background(), `{"hook_event_name":"PermissionRequest","tool_name":"AskUserQuestion","tool_input":{}}`)
	p = waitPerm(t, app)
	decide(app, p.ID, `{"decision":"allow"}`)
	if w := <-res; w.Body.Len() != 0 {
		t.Fatalf("sin answers debía contestar vacío: %s", w.Body.String())
	}
}

// Contestar en la terminal hace que claude corte el pedido: la sesión no queda en "te necesita" para siempre.
func TestPermissionDroppedClientResetsState(t *testing.T) {
	app, _ := testApp(t)
	s := permSession(t, app)
	ctx, cancel := context.WithCancel(context.Background())
	res := hookCall(app, ctx, `{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"ls"}}`)
	waitPerm(t, app)
	cancel()
	<-res
	if s.act.State != activity.Idle || len(app.Perms.List()) != 0 {
		t.Fatalf("estado %q, pendientes %d", s.act.State, len(app.Perms.List()))
	}
}

// El PostToolUse de esa herramienta cierra su pedido (se resolvió en la PC) y no el de otro comando.
func TestPermissionReleasedByPostToolUse(t *testing.T) {
	app, _ := testApp(t)
	permSession(t, app)
	res := hookCall(app, context.Background(), `{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"ls"}}`)
	waitPerm(t, app)
	other := httptest.NewRequest("POST", "/hook", strings.NewReader(`{"hook_event_name":"PostToolUse","tool_name":"Bash","tool_input":{"command":"pwd"}}`))
	other.Header.Set("X-Session", "s1")
	app.apiHook(httptest.NewRecorder(), other)
	select {
	case <-res:
		t.Fatal("un comando distinto no debía cerrar el pedido")
	case <-time.After(100 * time.Millisecond):
	}
	same := httptest.NewRequest("POST", "/hook", strings.NewReader(`{"hook_event_name":"PostToolUse","tool_name":"Bash","tool_input":{"command":"ls"}}`))
	same.Header.Set("X-Session", "s1")
	app.apiHook(httptest.NewRecorder(), same)
	select {
	case w := <-res:
		if w.Body.Len() != 0 || w.Code != http.StatusOK {
			t.Fatalf("liberado debía contestar 200 vacío: %d %s", w.Code, w.Body.String())
		}
	case <-time.After(2 * time.Second):
		t.Fatal("el PostToolUse de la misma herramienta no cerró el pedido")
	}
}

func TestPermissionTimeout(t *testing.T) {
	app, _ := testApp(t)
	permSession(t, app)
	old := permWait
	permWait = 50 * time.Millisecond
	defer func() { permWait = old }()
	w := <-hookCall(app, context.Background(), `{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{}}`)
	if w.Body.Len() != 0 {
		t.Fatalf("sin decisión debía contestar vacío: %s", w.Body.String())
	}
}
