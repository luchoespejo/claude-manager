package app

import (
	"encoding/json"
	"net/http"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/activity"
)

// apiHook traduce los eventos de claude a estado de la sesión, sin leer la pantalla.
func (a *App) apiHook(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.Header.Get("X-Session"))
	var p struct {
		Event     string         `json:"hook_event_name"`
		Session   string         `json:"session_id"`
		Message   string         `json:"message"`
		Type      string         `json:"notification_type"`
		ToolName  string         `json:"tool_name"`
		ToolInput map[string]any `json:"tool_input"`
		// Suggestions: las reglas que claude ofrecería en su diálogo («no volver a preguntar»), en un PermissionRequest.
		Suggestions []json.RawMessage `json:"permission_suggestions"`
		// ToolResponse trae backgroundTaskId cuando el comando quedó corriendo en segundo plano.
		ToolResponse map[string]any `json:"tool_response"`
		Prompt       string         `json:"prompt"`
		AgentID      string         `json:"agent_id"`
		AgentType    string         `json:"agent_type"`
		PermMode     string         `json:"permission_mode"`
	}
	if s == nil || readJSON(r, &p) != nil {
		w.WriteHeader(http.StatusOK)
		return
	}
	if s.notePermMode(p.PermMode) {
		a.State.save()
		a.Hub.Changed()
	}
	// Un permiso se deja abierto hasta que se decida (por ejemplo desde el celular): esta llamada no
	// vuelve hasta entonces. Contestar en la terminal también la cierra.
	if p.Event == "PermissionRequest" {
		a.holdPermission(w, r, s, p.ToolName, p.ToolInput, p.Suggestions)
		return
	}
	switch p.Event {
	case "PostToolUse", "PostToolUseFailure", "Stop", "UserPromptSubmit", "SessionEnd":
		a.Perms.Release(s.ID, p.Event, p.ToolName, p.ToolInput)
	}
	save := false
	s.mu.Lock()
	if p.Session != "" && p.Session != s.ClaudeSession {
		s.ClaudeSession, save = p.Session, true
	}
	ev := activity.Event{Name: p.Event, Message: p.Message, NotificationType: p.Type, AgentID: p.AgentID, AgentType: p.AgentType, Prompt: p.Prompt}
	if p.Event == "PostToolUse" {
		ev.BackgroundID, _ = p.ToolResponse["backgroundTaskId"].(string)
		ev.BackgroundDesc = backgroundDesc(p.ToolInput)
		if p.ToolName == "KillShell" || p.ToolName == "TaskStop" {
			for _, k := range []string{"shell_id", "task_id", "bash_id"} {
				if id, _ := p.ToolInput[k].(string); id != "" {
					ev.TargetID = id
				}
			}
		}
	}
	eff := s.act.Apply(ev, time.Now())
	s.mu.Unlock()
	if save {
		a.State.save()
	} else if !eff.Quiet {
		a.Hub.Changed()
	}
	if eff.AlertKind != "" {
		a.alert(s, eff.AlertKind, eff.AlertText)
	}
	w.WriteHeader(http.StatusOK)
}

// backgroundDesc es lo que se muestra de un comando en segundo plano: su descripción, o el comando recortado.
func backgroundDesc(in map[string]any) string {
	if d, _ := in["description"].(string); strings.TrimSpace(d) != "" {
		return clip(strings.TrimSpace(d), 100)
	}
	c, _ := in["command"].(string)
	return clip(strings.Join(strings.Fields(c), " "), 100)
}
