package perms

import (
	"encoding/json"
	"testing"
)

// «Siempre en este proyecto»: se devuelven a claude solo sus sugerencias para la configuración local del proyecto.
func TestSiempreEnElProyecto(t *testing.T) {
	sug := []json.RawMessage{
		json.RawMessage(`{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"go test:*"}],"behavior":"allow","destination":"localSettings"}`),
		json.RawMessage(`{"type":"setMode","mode":"acceptEdits","destination":"session"}`),
	}
	p := New()
	x := p.Open("s", "Bash", map[string]any{"command": "go test"}, sug...)
	if len(x.Project) != 1 {
		t.Fatalf("solo la regla del proyecto: %s", x.Project)
	}
	d, ok := HookDecision("Bash", x.Input, x.Project, Result{Decision: Allow, Always: true})
	if !ok || d["behavior"] != "allow" || len(d["updatedPermissions"].([]json.RawMessage)) != 1 {
		t.Fatalf("debía permitir y guardar la regla: %v", d)
	}
	if d, _ = HookDecision("Bash", x.Input, x.Project, Result{Decision: Allow}); d["updatedPermissions"] != nil {
		t.Fatalf("permitir una vez no guarda nada: %v", d)
	}
}
