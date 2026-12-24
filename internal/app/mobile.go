package app

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"net/http"
	"runtime/debug"

	"github.com/luchoespejo/claude-manager/internal/commands"
	"github.com/luchoespejo/claude-manager/internal/recent"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

// Rutas de la app del celular (/m). Usan lo mismo que la ventana (sesiones, hooks, terminales) y agregan
// lo que el celular necesita: el último mensaje de cada sesión, los permisos pendientes, el diálogo de
// confianza, la conversación en vivo y la lista de comandos.

// mobileSession es lo que la lista del celular muestra de cada sesión.
type mobileSession struct {
	SessionView
	Last    string `json:"last"`
	Pending int    `json:"pending"`
	Prompt  string `json:"prompt"`
	Screen  string `json:"screen,omitempty"`
	Started bool   `json:"started"` // ya hay conversación (llegó el primer hook)
}

func (a *App) apiMobileSessions(w http.ResponseWriter, r *http.Request) {
	out := []mobileSession{}
	for _, s := range a.State.view().Sessions {
		sess := a.State.session(s.ID)
		if sess == nil || s.Kind != "claude" {
			continue
		}
		m := mobileSession{SessionView: s, Started: s.ClaudeSession != "", Pending: a.Perms.CountFor(s.ID)}
		if p, err := a.profile(s.Profile); err == nil && s.ClaudeSession != "" {
			m.Last = transcript.LastText(transcript.Path(p.ConfigDir, s.Cwd, s.ClaudeSession), 160)
		}
		m.Prompt = sess.screenPrompt()
		// Te necesita pero no hay ningún pedido guardado (el servidor se reinició con la pregunta abierta),
		// o es un diálogo que la app no reconoce: se manda lo que dice la terminal para poder leerlo.
		if m.Prompt == "other" || (s.State == "attention" && m.Pending == 0 && m.Prompt == "") {
			m.Screen = sess.screenText(22)
		}
		out = append(out, m)
	}
	writeJSON(w, out)
}

// apiMobileTrust contesta el diálogo de confianza eligiendo la opción CORRECTA (no manda Enter a ciegas).
func (a *App) apiMobileTrust(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	var in struct {
		Accept bool `json:"accept"`
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if s.screenPrompt() != "trust" {
		httpErr(w, errors.New("ese diálogo ya no está en pantalla"), http.StatusConflict)
		return
	}
	if !in.Accept {
		s.term.Write([]byte("\x1b")) // Esc = cancelar (claude sale)
		w.WriteHeader(http.StatusNoContent)
		return
	}
	if err := s.acceptTrust(); err != nil {
		httpErr(w, err, http.StatusConflict)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

// apiMobileRecent: carpetas donde usaste claude, las más recientes primero (de los proyectos que cada
// cuenta ya conoce).
func (a *App) apiMobileRecent(w http.ResponseWriter, r *http.Request) {
	ps, _ := a.loadProfiles()
	writeJSON(w, recent.Folders(ps, 30))
}

// apiSuggest: la cuenta con la que usaste esta carpeta más recientemente (solo sugerencia).
func (a *App) apiSuggest(w http.ResponseWriter, r *http.Request) {
	ps, _ := a.loadProfiles()
	writeJSON(w, map[string]any{"profile": recent.SuggestProfile(ps, expand(r.URL.Query().Get("cwd")))})
}

func (a *App) apiMobileCommands(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.URL.Query().Get("sid"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	p, err := a.profile(s.Profile)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	writeJSON(w, commands.List(p.ConfigDir, s.Cwd))
}

// ---------------------------------------------------------------- páginas

func (a *App) pageHandler(name string) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		b, err := staticFS.ReadFile("static/" + name)
		if err != nil {
			http.NotFound(w, r)
			return
		}
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		w.Header().Set("Cache-Control", "no-store")
		w.Write(b)
	}
}

// apiVersion: huella de la página y última versión publicada (cada quien la compara con la suya). Si el servidor tiene una versión nueva de la app del celular, ésta se
// recarga sola (las sesiones siguen vivas en la PC).
func (a *App) apiVersion(w http.ResponseWriter, r *http.Request) {
	page := "index.html"
	if r.URL.Query().Get("page") == "m.html" {
		page = "m.html"
	}
	b, _ := staticFS.ReadFile("static/" + page)
	h := sha256.Sum256(b)
	out := map[string]string{"build": hex.EncodeToString(h[:6])}
	// Quien compila por su cuenta ya sabe qué tiene: solo se pregunta desde una versión publicada.
	if info, _ := debug.ReadBuildInfo(); compiled(info).Version != "" {
		out["latest"] = a.latest.get(r.Context(), releasesURL)
	}
	writeJSON(w, out)
}

func (a *App) manifest(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/manifest+json")
	w.Header().Set("Cache-Control", "no-store")
	json.NewEncoder(w).Encode(map[string]any{
		"name": "Claude Manager", "short_name": "Claude", "start_url": "/m", "scope": "/", "display": "standalone",
		"background_color": "#0e1117", "theme_color": "#0e1117", "orientation": "portrait",
		"icons": []map[string]string{
			{"src": "/static/icons/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any maskable"},
			{"src": "/static/icons/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any maskable"},
		},
	})
}
