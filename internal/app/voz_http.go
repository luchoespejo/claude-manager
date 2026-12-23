package app

import (
	"errors"
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/dictation"
)

// Ajustes › Voz: modelos locales (descargar, borrar) y la key de Groq. La configuración en sí (proveedor, modelo, idioma) va
// con el resto de los ajustes por PUT /api/settings. Ninguna de estas rutas está en remoteAllowed: se manejan desde la PC.

func (a *App) registerVozRoutes(mux *http.ServeMux) {
	mux.HandleFunc("GET /api/voz", a.apiVoz)
	mux.HandleFunc("POST /api/voz/modelos/{id}", a.apiVozDescargar)
	mux.HandleFunc("DELETE /api/voz/modelos/{id}", a.apiVozBorrar)
	mux.HandleFunc("PUT /api/voz/groq", a.apiVozGroqKey)
	mux.HandleFunc("DELETE /api/voz/groq", a.apiVozGroqKey)
}

// vozView es el estado de la voz en esta PC: si hay whisper-local, los modelos y si hay key de Groq (nunca la key).
type vozView struct {
	Local  bool                  `json:"local"`
	HasKey bool                  `json:"hasGroqKey"`
	Models []dictation.ModelView `json:"models"`
}

func (a *App) apiVoz(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, vozView{Local: a.Voice.Available(), HasKey: a.Voice.HasGroqKey(), Models: a.Voice.Models(r.Context())})
}

func (a *App) apiVozDescargar(w http.ResponseWriter, r *http.Request) {
	err := a.Voice.Download(r.PathValue("id"))
	switch {
	case errors.Is(err, dictation.ErrBusy):
		httpErr(w, err, http.StatusConflict)
	case err != nil:
		httpErr(w, err, http.StatusBadRequest)
	default:
		w.WriteHeader(http.StatusAccepted)
	}
}

func (a *App) apiVozBorrar(w http.ResponseWriter, r *http.Request) {
	err := a.Voice.DeleteModel(r.PathValue("id"), a.Settings.Get().Voice.Model)
	switch {
	case errors.Is(err, dictation.ErrBusy):
		httpErr(w, err, http.StatusConflict)
	case err != nil:
		httpErr(w, err, http.StatusBadRequest)
	default:
		w.WriteHeader(http.StatusNoContent)
	}
}

// apiVozGroqKey guarda (PUT {key}) o borra (DELETE) la key de Groq. La respuesta nunca la devuelve.
func (a *App) apiVozGroqKey(w http.ResponseWriter, r *http.Request) {
	var err error
	if r.Method == http.MethodDelete {
		err = a.Voice.DeleteGroqKey()
	} else {
		var b struct {
			Key string `json:"key"`
		}
		if err = readJSON(r, &b); err == nil {
			err = a.Voice.SetGroqKey(b.Key)
		}
	}
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}
