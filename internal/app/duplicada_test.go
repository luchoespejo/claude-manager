package app

import (
	"net/http"
	"strings"
	"testing"
)

// Retomar una conversación que otra sesión viva ya tiene abierta se rechaza con un 409 que dice dónde está; con la
// otra sesión cerrada, se puede retomar.
func TestResumeDeConversacionAbiertaSeRechaza(t *testing.T) {
	a, repo := appConWorktree(t)
	v, code, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "shell", Name: "bugs"})
	if err != nil {
		t.Fatalf("createSession: %v (%d)", err, code)
	}
	const conv = "e3960844-6c2d-4a5a-8ee4-fe35ceccd6ed"
	s := a.State.session(v.ID)
	s.mu.Lock()
	s.Kind, s.ClaudeSession = "claude", conv // una shell viva que hace de claude: no hace falta el binario
	s.mu.Unlock()

	_, code, err = a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "claude", Name: "bugs", Resume: conv})
	if err == nil || code != http.StatusConflict {
		t.Fatalf("debía rechazarse con 409: %v (%d)", err, code)
	}
	if !strings.Contains(err.Error(), "«bugs»") || !strings.Contains(err.Error(), shortID(v.ID)) {
		t.Errorf("el mensaje debe decir cuál es la sesión: %v", err)
	}
	if a.State.liveByConversation("otra") != nil || a.State.liveByConversation("") != nil {
		t.Error("una conversación sin sesión no debe encontrar ninguna")
	}
}

// Solo las sesiones que comparten nombre dentro del mismo workspace llevan el id corto.
func TestMarcarRepetidas(t *testing.T) {
	ss := []SessionView{
		{SessionInfo: SessionInfo{ID: "60f84cc9", Workspace: "w1", Name: "bugs"}},
		{SessionInfo: SessionInfo{ID: "04279c1b", Workspace: "w1", Name: "Bugs "}},
		{SessionInfo: SessionInfo{ID: "aaaa1111", Workspace: "w2", Name: "bugs"}},
		{SessionInfo: SessionInfo{ID: "bbbb2222", Workspace: "w1", Name: "front"}},
	}
	marcarRepetidas(ss)
	want := []string{"60f8", "0427", "", ""}
	for i, s := range ss {
		if s.Tag != want[i] {
			t.Errorf("%s: tag %q, quería %q", s.ID, s.Tag, want[i])
		}
	}
}
