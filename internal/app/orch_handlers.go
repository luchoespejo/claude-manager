package app

import (
	"net/http"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
	"github.com/luchoespejo/claude-manager/internal/orch"
)

// Handlers HTTP del orquestador: reciben el pedido, validan y llaman a Orch. La lógica vive en internal/orch.

func (a *App) apiRunApply(w http.ResponseWriter, r *http.Request) {
	if err := a.Orch.ApplyRun(r.PathValue("id")); err != nil {
		httpErr(w, err, http.StatusConflict)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

// apiRunDeliver deja el run como rama del repo, con el nombre que mande la persona (opcional).
func (a *App) apiRunDeliver(w http.ResponseWriter, r *http.Request) {
	var body struct {
		Name string `json:"name"`
	}
	if r.ContentLength > 0 && readJSON(r, &body) != nil {
		http.Error(w, "json inválido", http.StatusBadRequest)
		return
	}
	branch, err := a.Orch.DeliverRun(r.PathValue("id"), body.Name)
	if err != nil {
		httpErr(w, err, http.StatusConflict)
		return
	}
	writeJSON(w, map[string]string{"branch": branch})
}

func (a *App) apiRunDiscard(w http.ResponseWriter, r *http.Request) {
	if err := a.Orch.DiscardRun(r.PathValue("id")); err != nil {
		httpErr(w, err, http.StatusConflict)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiRunDiff(w http.ResponseWriter, r *http.Request) {
	run := a.Orch.RunByID(r.PathValue("id"))
	if run == nil {
		http.NotFound(w, r)
		return
	}
	out, err := gitx.Run(run.Worktree, 30*time.Second, nil, "diff", "--no-color", run.Base, "HEAD")
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if len(strings.TrimSpace(string(out))) == 0 {
		out = []byte("sin cambios")
	}
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.Write(truncate(out, 400_000))
}

func (a *App) apiMCP(w http.ResponseWriter, r *http.Request) {
	worker := strings.HasPrefix(r.URL.Path, "/mcp/w/")
	id := r.URL.Path[len("/mcp/o/"):]
	var req orch.RPCReq
	if readJSON(r, &req) != nil {
		http.Error(w, "json inválido", http.StatusBadRequest)
		return
	}
	resp := a.Orch.RPC(worker, id, req)
	if resp == nil { // notificación: sin respuesta
		w.WriteHeader(http.StatusAccepted)
		return
	}
	writeJSON(w, resp)
}

func (a *App) apiWorkerHook(w http.ResponseWriter, r *http.Request) {
	var ev struct {
		Tool  string         `json:"tool_name"`
		Input map[string]any `json:"tool_input"`
	}
	if readJSON(r, &ev) != nil {
		w.WriteHeader(http.StatusOK)
		return
	}
	reason, denied := a.Orch.PreToolUse(r.URL.Query().Get("job"), ev.Tool, ev.Input)
	if !denied {
		w.WriteHeader(http.StatusOK)
		return
	}
	writeJSON(w, map[string]any{"hookSpecificOutput": map[string]any{
		"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}})
}
