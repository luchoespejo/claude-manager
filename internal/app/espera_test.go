package app

import (
	"testing"

	"github.com/luchoespejo/claude-manager/internal/activity"
)

// «Te espera» dice qué espera: una pregunta de claude (AskUserQuestion) o un permiso para otra herramienta. Sin nada
// pendiente (por ejemplo, ya se contestó en la terminal) queda vacío, y fuera de «te espera» nunca se informa.
func TestEsperaPreguntaOPermiso(t *testing.T) {
	a, repo := appConWorktree(t)
	v, code, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "shell", Name: "uno"})
	if err != nil {
		t.Fatalf("createSession: %v (%d)", err, code)
	}
	s := a.State.session(v.ID)

	s.setState(activity.Attention, "Claude needs your permission")
	if w := s.view().Wait; w != "" {
		t.Errorf("sin nada pendiente no se sabe qué espera: %q", w)
	}
	a.Perms.Open(s.ID, "Bash", map[string]any{"command": "ls"})
	if w := s.view().Wait; w != "permission" {
		t.Errorf("con un permiso abierto: %q, quería permission", w)
	}
	a.Perms.Open(s.ID, "AskUserQuestion", map[string]any{})
	if w := s.view().Wait; w != "input" {
		t.Errorf("con una pregunta abierta gana la pregunta: %q, quería input", w)
	}
	s.setState(activity.Working, "trabajando…")
	if w := s.view().Wait; w != "" {
		t.Errorf("fuera de «te espera» no se informa: %q", w)
	}
}
