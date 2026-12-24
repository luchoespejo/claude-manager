package app

import (
	"errors"
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/profiles"
)

// Profile y AuthInfo viven en internal/model e internal/profiles; los alias dejan intactos los nombres acá.
type (
	Profile  = model.Profile
	AuthInfo = profiles.AuthInfo
)

// profileStore se arma en cada uso: no guarda estado (lee del disco) y así sigue a Root y Runtime si cambian.
func (a *App) profileStore() *profiles.Store { return profiles.New(a.Root, a.Runtime) }

func (a *App) loadProfiles() ([]Profile, error) { return a.profileStore().Load() }

func (a *App) profile(name string) (Profile, error) { return a.profileStore().Get(name) }

func (a *App) sessionEnv(p Profile, sessionID string) []string {
	return profiles.Env(p, sessionID, a.Token)
}

func expand(path string) string { return profiles.Expand(path) }

// La interfaz solo necesita nombre, etiqueta y color. Las variables y rutas no salen del servidor.
func (a *App) apiProfiles(w http.ResponseWriter, r *http.Request) {
	ps, err := a.loadProfiles()
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	store := a.profileStore()
	out := make([]map[string]string, 0, len(ps))
	for _, p := range ps {
		m := map[string]string{"name": p.Name, "label": p.Label, "color": p.Color}
		if store.IsExtra(p.Name) {
			m["extra"] = "1" // se puede quitar desde la interfaz
		}
		if p.Implicit {
			m["implicit"] = "1" // no está en ningún archivo
		}
		if profiles.IsDefaultConfigDir(p.ConfigDir) {
			m["default"] = "1" // la que usa `claude` sin CLAUDE_CONFIG_DIR
		}
		out = append(out, m)
	}
	writeJSON(w, out)
}

func (a *App) apiAddProfile(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Name, Label, Color string
		Share              bool
	}
	if readJSON(r, &in) != nil {
		httpErr(w, errors.New("pedido inválido"), http.StatusBadRequest)
		return
	}
	err := a.profileStore().Add(in.Name, in.Label, in.Color, in.Share)
	var input *profiles.InputError
	switch {
	case errors.As(err, &input):
		httpErr(w, err, http.StatusBadRequest)
	case errors.Is(err, profiles.ErrDuplicate):
		httpErr(w, err, http.StatusConflict)
	case err != nil:
		httpErr(w, err, http.StatusInternalServerError)
	default:
		a.Hub.Changed()
		w.WriteHeader(http.StatusNoContent)
	}
}

func (a *App) apiDeleteProfile(w http.ResponseWriter, r *http.Request) {
	name := r.PathValue("name")
	store := a.profileStore()
	if !store.IsExtra(name) {
		httpErr(w, profiles.ErrNotFound, http.StatusNotFound)
		return
	}
	for _, s := range a.State.view().Sessions {
		if s.Profile == name && s.Alive {
			httpErr(w, errors.New("la cuenta tiene sesiones abiertas: cerralas primero"), http.StatusConflict)
			return
		}
	}
	if err := store.Remove(name); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	a.Hub.Changed()
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiProfileAuth(w http.ResponseWriter, r *http.Request) {
	p, err := a.profile(r.PathValue("name"))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	info, err := profiles.Auth(p)
	if err != nil {
		httpErr(w, err, http.StatusBadGateway)
		return
	}
	writeJSON(w, info)
}
