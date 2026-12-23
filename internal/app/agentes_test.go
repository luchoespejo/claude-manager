package app

import (
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/activity"
)

func hookSync(app *App, body string) {
	r := httptest.NewRequest("POST", "/hook", strings.NewReader(body))
	r.Header.Set("X-Session", "s1")
	app.apiHook(httptest.NewRecorder(), r)
}

// La máquina de estados y el conteo de subagentes se prueban en internal/activity; acá se ve que el hook HTTP los alimenta.
func TestHookFeedsSubagentsAndState(t *testing.T) {
	app, _ := testApp(t)
	s := &Session{app: app, SessionInfo: SessionInfo{ID: "s1", Kind: "claude"}, act: activity.Tracker{State: activity.Working}}
	app.State.sessions["s1"] = s

	hookSync(app, `{"hook_event_name":"SubagentStart","agent_id":"a1","agent_type":"Explore"}`)
	hookSync(app, `{"hook_event_name":"SubagentStart","agent_id":"a2","agent_type":"general-purpose"}`)
	if v := s.view(); len(v.Agents) != 2 || v.Agents[0].ID != "a1" {
		t.Fatalf("esperaba 2 agentes con a1 primero: %+v", v.Agents)
	}
	hookSync(app, `{"hook_event_name":"Stop"}`)
	if v := s.view(); len(v.Agents) != 0 || v.State != activity.Done || v.ActiveAt == 0 {
		t.Fatalf("al terminar el turno: %+v", v)
	}
}

// Un comando que quedó en segundo plano se ve en la sesión aunque ella ya no esté trabajando, hasta que Claude avisa su fin.
func TestHookTracksBackgroundCommands(t *testing.T) {
	app, _ := testApp(t)
	s := &Session{app: app, SessionInfo: SessionInfo{ID: "s1", Kind: "claude"}, act: activity.Tracker{State: activity.Working}}
	app.State.sessions["s1"] = s

	hookSync(app, `{"hook_event_name":"PostToolUse","tool_name":"Bash","tool_input":{"command":"uv run python -m eval.run_e2e","description":"Correr e2e","run_in_background":true},"tool_response":{"backgroundTaskId":"bk1"}}`)
	hookSync(app, `{"hook_event_name":"Stop"}`)
	v := s.view()
	if v.State != activity.Done || len(v.Background) != 1 || v.Background[0].ID != "bk1" || v.Background[0].Desc != "Correr e2e" {
		t.Fatalf("debía verse el comando tras el Stop: %+v", v)
	}
	hookSync(app, `{"hook_event_name":"UserPromptSubmit","prompt":"<task-notification>\n<task-id>bk1</task-id>\n<status>completed</status>\n</task-notification>"}`)
	if v := s.view(); len(v.Background) != 0 {
		t.Fatalf("el aviso de fin debía sacarlo: %+v", v.Background)
	}
}
