package app

import (
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/models"
)

// apiModels arma la lista de modelos de una cuenta, sin credenciales ni llamadas a la API:
//   - con catálogo (lo normal): el mismo de /model, con descripción, contexto, salida máxima y
//     niveles de esfuerzo de cada modelo, y cuál es el que usa la cuenta hoy;
//   - sin catálogo (cuenta que nunca abrió claude): los alias base más los modelos extra de la cuenta.
func (a *App) apiModels(w http.ResponseWriter, r *http.Request) {
	p, err := a.profile(r.PathValue("name"))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if list, current, fetched, ok := models.Catalog(p.ConfigDir); ok {
		writeJSON(w, map[string]any{"source": "catalog", "current": current, "fetchedAt": fetched, "models": list})
		return
	}
	list, current := models.Aliases(p.ConfigDir)
	writeJSON(w, map[string]any{"source": "alias", "current": current, "models": list})
}
