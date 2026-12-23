package app

import (
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/library"
)

func (a *App) apiLibraryDefaults(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, map[string]any{"blocks": library.Blocks(), "roles": library.Roles(), "flows": library.Flows()})
}
