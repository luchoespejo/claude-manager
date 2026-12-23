package app

import (
	"encoding/json"
	"errors"
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/baul"
)

// Handlers del baúl. El almacenamiento y sus reglas viven en internal/baul; acá se lee el pedido y se traduce el resultado.

// baul abre el baúl: la variable CPM3_BAUL manda (las pruebas y una instancia aparte la usan para no tocar la carpeta real).
func (a *App) baul() (*baul.Store, error) {
	if a.Baul != "" {
		return baul.New(a.Baul), nil
	}
	dir, err := baul.DefaultDir()
	if err != nil {
		return nil, err
	}
	return baul.New(dir), nil
}

func (a *App) apiBaulGuardar(w http.ResponseWriter, r *http.Request) {
	b, err := a.baul()
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	var in baul.Item
	dec := json.NewDecoder(http.MaxBytesReader(w, r.Body, baul.MaxBytes))
	if err := dec.Decode(&in); err != nil {
		httpErr(w, errors.New("el ítem es inválido o demasiado grande"), http.StatusRequestEntityTooLarge)
		return
	}
	id, err := b.Save(in)
	switch {
	case errors.Is(err, baul.ErrEmpty):
		httpErr(w, err, http.StatusBadRequest)
	case errors.Is(err, baul.ErrFull):
		httpErr(w, err, http.StatusInsufficientStorage)
	case err != nil:
		httpErr(w, err, http.StatusInternalServerError)
	default:
		writeJSON(w, map[string]string{"id": id})
	}
}

// apiBaulLista devuelve solo metadatos: título, si es secreto, cuenta, fecha y tamaño. Nunca el texto.
func (a *App) apiBaulLista(w http.ResponseWriter, r *http.Request) {
	b, err := a.baul()
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	writeJSON(w, map[string]any{"items": b.List()})
}

func (a *App) apiBaulBorrar(w http.ResponseWriter, r *http.Request) {
	b, err := a.baul()
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	switch err := b.Delete(r.PathValue("id")); {
	case errors.Is(err, baul.ErrBadName):
		httpErr(w, err, http.StatusBadRequest)
	case errors.Is(err, baul.ErrNotFound):
		httpErr(w, err, http.StatusNotFound)
	default:
		w.WriteHeader(http.StatusNoContent)
	}
}
