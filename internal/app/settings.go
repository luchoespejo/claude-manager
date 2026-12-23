package app

import (
	"errors"
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/settings"
)

// Los tipos viven en internal/settings; los alias dejan intactos los nombres acá.
type (
	Settings      = settings.Settings
	SettingsStore = settings.Store
	RuleBlock     = settings.RuleBlock
	Flow          = settings.Flow
	Role          = settings.Role
)

func (a *App) apiGetSettings(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.Settings.Get())
}

func (a *App) apiPutSettings(w http.ResponseWriter, r *http.Request) {
	next, err := a.Settings.Update(func(s *Settings) error { return readJSON(r, s) })
	var input *settings.InputError
	switch {
	case errors.As(err, &input):
		httpErr(w, err, http.StatusBadRequest)
	case err != nil:
		httpErr(w, err, http.StatusInternalServerError)
	default:
		writeJSON(w, next)
	}
}
