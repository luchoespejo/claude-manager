package app

import (
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/resources"
)

// apiResources mide bajo demanda el consumo por sesión. La medición vive en internal/resources; acá solo se juntan las raíces
// de las sesiones vivas y el proceso de dictado.
func (a *App) apiResources(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.Res.Snapshot(a.resourceRoots))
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
