package app

import (
	"github.com/luchoespejo/claude-manager/internal/service"
	"net/http"
	"os"
	"time"
)

// Inicio automático y reinicio desde la interfaz. Solo desde la PC: ninguna de estas rutas está en la
// lista que se abre al remoto.

func (a *App) apiGetAutostart(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, map[string]bool{"on": service.AutostartEnabled()})
}

func (a *App) apiPutAutostart(w http.ResponseWriter, r *http.Request) {
	var in struct {
		On bool `json:"on"`
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if err := service.SetAutostart(in.On, a.Port); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	writeJSON(w, map[string]bool{"on": service.AutostartEnabled()})
}

// apiRestart cierra los procesos que cuelgan de este servidor y se vuelve a lanzar a sí mismo. Las sesiones
// se reabren solas y cada claude retoma su conversación con --resume; los workers en curso quedan como
// interrumpidos. Toma el binario nuevo si se recompiló. Sin ventana nueva: la abierta se reconecta sola.
func (a *App) apiRestart(w http.ResponseWriter, r *http.Request) {
	w.WriteHeader(http.StatusNoContent)
	go a.restartServer()
}

// restartServer corta lo que cuelga de este servidor y se vuelve a lanzar con el mismo binario y argumentos.
// Lo usan la interfaz y la bandeja del sistema.
func (a *App) restartServer() {
	time.Sleep(300 * time.Millisecond) // que la respuesta, si la hay, salga antes de cortar
	a.stopAll("se reinició el servidor")
	time.Sleep(2500 * time.Millisecond) // kill() espera 2 s antes del SIGKILL
	args := os.Args
	if !contains(args, "-no-window") && !contains(args, "--no-window") {
		args = append(args, "-no-window")
	}
	relaunch(service.SelfPath(), args)
}

// stopAll mata las terminales y cancela los workers en curso.
func (a *App) stopAll(why string) {
	for _, s := range a.State.view().Sessions {
		if sess := a.State.session(s.ID); sess != nil {
			sess.term.Kill()
		}
	}
	for _, j := range a.Orch.View() {
		a.Orch.Cancel(j.ID, why)
	}
}

func contains(list []string, s string) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}
