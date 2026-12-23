package app

import (
	"net/http"
	"path/filepath"

	"github.com/luchoespejo/claude-manager/internal/notify"
)

// alert avisa por los canales activados. kind: done | attention | error. Nunca bloquea al hook que lo llama.
func (a *App) alert(s *Session, kind, text string) {
	cfg := a.Settings.Alerts()
	if !cfg.Wants(kind) {
		return
	}
	where := s.Profile + " · " + filepath.Base(s.Cwd)
	msg := map[string]string{"done": "✔ Terminó · " + where, "error": "✖ Falló · " + where, "attention": "❗ " + where + ": " + text}[kind]
	if cfg.Native && !(cfg.OnlyUnfocused && a.Hub.FocusedWindows() > 0) {
		go notify.Desktop("Claude Manager", msg)
	}
	if cfg.Phone {
		go notify.Phone(cfg, msg, kind)
	}
}

// apiTestPhone manda un aviso de prueba al celular aunque los avisos estén apagados.
func (a *App) apiTestPhone(w http.ResponseWriter, r *http.Request) {
	cfg := a.Settings.Alerts()
	if err := notify.Phone(cfg, "🔔 Prueba: si ves esto, los avisos al celular funcionan", "done"); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}
