package app

import (
	"net/http"
	"os"

	"github.com/luchoespejo/claude-manager/internal/board"
	"github.com/luchoespejo/claude-manager/internal/launch"
	"github.com/luchoespejo/claude-manager/internal/orch"
)

// apiState: con ?lite=1 no manda los workers de orquestadores ni sus corridas, que son casi todo el peso (cientos de KB) y
// la app del celular no los usa: así el estado baja de unos 290 KB a unos pocos. Las tareas SÍ van: cada una son como mucho
// 200 caracteres y el celular las muestra y edita.
func (a *App) apiState(w http.ResponseWriter, r *http.Request) {
	v := a.State.view()
	if r.URL.Query().Get("lite") == "1" {
		v.Jobs, v.Runs = []orch.Job{}, []orch.Run{}
	}
	writeJSON(w, v)
}

func (a *App) apiCreateWorkspace(w http.ResponseWriter, r *http.Request) {
	var in struct{ Name, Color string }
	if err := readJSON(r, &in); err != nil {
		httpErr(w, board.ErrNoName, http.StatusBadRequest)
		return
	}
	st := a.State
	st.mu.Lock()
	ws, err := st.board.Create(in.Name, in.Color, st.nextOrderLocked())
	st.mu.Unlock()
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	st.save()
	writeJSON(w, ws)
}

func (a *App) apiPatchWorkspace(w http.ResponseWriter, r *http.Request) {
	var in board.Patch
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	st := a.State
	st.mu.Lock()
	found := st.board.Patch(r.PathValue("id"), in)
	st.mu.Unlock()
	if !found {
		http.NotFound(w, r)
		return
	}
	st.save()
	w.WriteHeader(http.StatusNoContent)
}

// Borrar un workspace cierra sus sesiones solo si se pide con ?sessions=close. Si no, las pasa
// al primer workspace que quede: nunca se corta una sesión por ordenar la lista.
func (a *App) apiDeleteWorkspace(w http.ResponseWriter, r *http.Request) {
	st := a.State
	id := r.PathValue("id")
	closeSessions := r.URL.Query().Get("sessions") == "close"
	st.mu.Lock()
	target, err := st.board.Delete(id, closeSessions)
	if err != nil {
		st.mu.Unlock()
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	var toKill []*Session
	for sid, s := range st.sessions {
		if s.Workspace != id {
			continue
		}
		if closeSessions {
			toKill = append(toKill, s)
			delete(st.sessions, sid)
		} else {
			s.mu.Lock()
			s.Workspace = target
			s.mu.Unlock()
		}
	}
	st.mu.Unlock()
	for _, s := range toKill {
		s.term.Kill()
		os.Remove(launch.HooksPath(a.Runtime, s.ID))
	}
	st.save()
	w.WriteHeader(http.StatusNoContent)
}

// ---------------------------------------------------------------- tareas

func (a *App) apiCreateTask(w http.ResponseWriter, r *http.Request) {
	var in struct{ Workspace, Text string }
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	st := a.State
	st.mu.Lock()
	t, err := st.board.AddTask(in.Workspace, in.Text)
	st.mu.Unlock()
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	st.save()
	writeJSON(w, t)
}

func (a *App) apiPatchTask(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Text *string
		Done *bool
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	st := a.State
	st.mu.Lock()
	found := st.board.PatchTask(r.PathValue("id"), in.Text, in.Done)
	st.mu.Unlock()
	if !found {
		http.NotFound(w, r)
		return
	}
	st.save()
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiDeleteTask(w http.ResponseWriter, r *http.Request) {
	st := a.State
	st.mu.Lock()
	st.board.DeleteTask(r.PathValue("id"))
	st.mu.Unlock()
	st.save()
	w.WriteHeader(http.StatusNoContent)
}
