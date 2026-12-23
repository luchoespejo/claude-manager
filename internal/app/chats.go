package app

import (
	"net/http"
	"strconv"

	"github.com/luchoespejo/claude-manager/internal/recent"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

// apiChats lista las conversaciones previas de la carpeta de una sesión (las más recientes primero), para poder retomarlas.
func (a *App) apiChats(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	p, err := a.profile(s.Profile)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	writeJSON(w, transcript.List(p.ConfigDir, s.Cwd, 30))
}

// chatsPorPagina es cuántas conversaciones trae cada pedido de apiChatsAll: lo justo para elegir a ojo; el resto, con «ver más».
const chatsPorPagina = 20

// apiChatsAll lista las conversaciones de todas las cuentas y carpetas (o de una cuenta, con ?profile=, o de una carpeta, con ?cwd=), las más recientes
// primero, para retomar una sin tener antes una sesión abierta. ?offset= pide la página siguiente.
func (a *App) apiChatsAll(w http.ResponseWriter, r *http.Request) {
	ps, _ := a.loadProfiles()
	offset, _ := strconv.Atoi(r.URL.Query().Get("offset"))
	if offset < 0 {
		offset = 0
	}
	cwd := r.URL.Query().Get("cwd")
	if cwd != "" {
		cwd = expand(cwd)
	}
	writeJSON(w, recent.ChatsIn(ps, r.URL.Query().Get("profile"), cwd, offset, chatsPorPagina))
}
