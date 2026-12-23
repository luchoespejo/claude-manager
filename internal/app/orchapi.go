package app

import (
	"errors"
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/orch"
)

// Rutas de la interfaz para los workers: ver, aprobar, cancelar, aplicar y descartar. Las llama la
// ventana (cookie + Origin), no claude.

func (a *App) apiJobDiff(w http.ResponseWriter, r *http.Request) {
	j, ok := a.Orch.Get(r.PathValue("id"))
	if !ok {
		http.NotFound(w, r)
		return
	}
	d, err := a.Orch.Diff(j, true)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.Write(truncate([]byte(d), 400_000))
}

func (a *App) apiJobAnswer(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Approval string `json:"approval"`
		Allow    bool   `json:"allow"`
		Always   bool   `json:"always"` // además, recordar el comando para este orquestador
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if err := a.Orch.Answer(r.PathValue("id"), in.Approval, in.Allow, in.Always); err != nil {
		httpErr(w, err, http.StatusNotFound)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiJobCancel(w http.ResponseWriter, r *http.Request) {
	if err := a.Orch.Cancel(r.PathValue("id"), "lo pidió la persona"); err != nil {
		httpErr(w, err, http.StatusNotFound)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

// apiOrchStop es el botón "Parar todo": cancela los workers en curso o en cola del orquestador y le manda un
// Esc a su terminal para que interrumpa lo que estaba haciendo. Sin eso, al ver los workers cancelados podría
// lanzar otros. Es solo desde la PC: parar desde el celular se decide aparte.
func (a *App) apiOrchStop(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil || s.Orchestrator == nil {
		httpErr(w, errors.New("no es un orquestador"), http.StatusNotFound)
		return
	}
	n := a.Orch.StopWorkers(s.ID, "lo pidió la persona (parar todo)")
	s.term.Write([]byte{0x1b}) // un solo Esc: dos seguidos abren el selector de mensajes de Claude Code
	writeJSON(w, map[string]int{"stopped": n})
}

func (a *App) apiJobRemove(w http.ResponseWriter, r *http.Request) {
	if err := a.Orch.Remove(r.PathValue("id")); err != nil {
		httpErr(w, err, http.StatusConflict)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiJobDiscard(w http.ResponseWriter, r *http.Request) {
	switch err := a.Orch.DiscardJob(r.PathValue("id")); {
	case errors.Is(err, orch.ErrJobNotFound):
		http.NotFound(w, r)
	case err != nil:
		httpErr(w, err, http.StatusConflict)
	default:
		w.WriteHeader(http.StatusNoContent)
	}
}
