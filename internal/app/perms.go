package app

import (
	"encoding/json"
	"errors"
	"net/http"
	"time"

	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/perms"
)

// Handlers de los permisos desde el celular. Los pedidos abiertos y la conversión de una decisión a la respuesta del hook
// viven en internal/perms; acá se deja el pedido abierto, se escribe la respuesta HTTP y se ajusta el estado de la sesión.

// permWait es largo a propósito: con pocos minutos el pedido desaparecía del celular aunque claude
// siguiera esperando. La variable es solo para probar con una espera corta.
var permWait = time.Duration(envInt("CPM3_PERM_WAIT", 12*3600)) * time.Second

// holdPermission deja abierto el pedido hasta que haya decisión, el cliente corte o pase permWait.
func (a *App) holdPermission(w http.ResponseWriter, r *http.Request, s *Session, tool string, input map[string]any, suggestions []json.RawMessage) {
	x := a.Perms.Open(s.ID, tool, input, suggestions...)
	a.Hub.Changed() // se guarda aunque no haya ninguna pantalla conectada: el celular corta al apagarse y lo encuentra al volver

	res, dropped := a.Perms.Await(r.Context(), x, permWait)
	if dropped {
		// Rechazar en la terminal no dispara ningún hook: sin esto la sesión quedaba en "te necesita" para
		// siempre. Si aceptaste, el PostToolUse de esa herramienta la vuelve a poner en "trabajando".
		s.mu.Lock()
		if (s.act.State == activity.Attention || s.act.State == activity.Working) && a.Perms.CountFor(s.ID) == 0 {
			s.act.Set(activity.Idle, "lista")
		}
		s.mu.Unlock()
		a.Hub.Changed()
		return
	}
	a.Hub.Changed()

	out, ok := perms.HookDecision(tool, input, x.Project, res)
	if !ok { // defer / elsewhere / sin respuesta: 200 vacío = claude sigue con su diálogo normal
		w.WriteHeader(http.StatusOK)
		return
	}
	w.Header().Set("Content-Type", "application/json")
	json.NewEncoder(w).Encode(map[string]any{"hookSpecificOutput": map[string]any{"hookEventName": "PermissionRequest", "decision": out}})
}

func (a *App) apiPermissions(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.Perms.List())
}

func (a *App) apiDecidePermission(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Decision string            `json:"decision"`
		Answers  map[string]string `json:"answers"`
		Always   bool              `json:"always"` // con allow: guardar la regla que propuso claude en el proyecto
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if in.Decision != perms.Allow && in.Decision != perms.Deny && in.Decision != perms.Defer {
		httpErr(w, errors.New("decisión inválida"), http.StatusBadRequest)
		return
	}
	if !a.Perms.Resolve(r.PathValue("id"), perms.Result{Decision: in.Decision, Answers: in.Answers, Always: in.Always}) {
		httpErr(w, errors.New("ese pedido ya no está pendiente"), http.StatusNotFound)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}
