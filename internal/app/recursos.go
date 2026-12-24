package app

import (
	"fmt"
	"net/http"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/resources"
)

// apiResources contesta el consumo por sesión. La medición vive en internal/resources; acá solo se juntan las raíces
// de las sesiones vivas y el proceso de dictado.
func (a *App) apiResources(w http.ResponseWriter, r *http.Request) {
	v := a.Res.Snapshot(a.resourceRoots)
	v.LimitMB = a.Settings.Alerts().MemMB
	writeJSON(w, v)
}

const memEvery = time.Minute

// memLoop avisa cuando una sesión se queda por encima del tope de memoria, aunque no haya ninguna ventana abierta.
func (a *App) memLoop() {
	for {
		time.Sleep(memEvery)
		cfg := a.Settings.Alerts()
		alerts, supported := a.Res.Watch(a.resourceRoots, cfg.MemMB)
		if !supported {
			return
		}
		for _, s := range alerts {
			a.send(cfg, "memory", memText(s, a.ingles()))
		}
	}
}

func memText(s resources.Session, ingles bool) string {
	gb := fmt.Sprintf("%.1f", float64(s.MB)/1024)
	if !ingles {
		gb = strings.Replace(gb, ".", ",", 1)
	}
	return "⚠ " + s.Name + " usa " + gb + " GB de memoria"
}

// resourceRoots copia, bajo el candado, el proceso de cada sesión viva; la medición se hace afuera.
func (a *App) resourceRoots() ([]resources.Root, int) {
	var roots []resources.Root
	a.State.mu.Lock()
	for id, s := range a.State.sessions {
		if pid := s.term.Pid(); pid != 0 {
			roots = append(roots, resources.Root{ID: id, Name: s.Name, PID: pid})
		}
	}
	a.State.mu.Unlock()
	return roots, a.Voice.Pid()
}
