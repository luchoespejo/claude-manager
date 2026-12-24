package app

import (
	"net/http"
	"path/filepath"

	"github.com/luchoespejo/claude-manager/internal/idioma"
	"github.com/luchoespejo/claude-manager/internal/notify"
)

// ingles dice en qué idioma va lo que no contesta un pedido: los avisos y el menú de la bandeja.
func (a *App) ingles() bool { return idioma.Elegido(a.Settings.Lang()) }

// alert avisa por los canales activados. kind: done | attention | error. Nunca bloquea al hook que lo llama.
func (a *App) alert(s *Session, kind, text string) {
	cfg := a.Settings.Alerts()
	if !cfg.Wants(kind) {
		return
	}
	where := s.Profile + " · " + filepath.Base(s.Cwd)
	msg := map[string]string{"done": "✔ Terminó · " + where, "error": "✖ Falló · " + where, "attention": "❗ " + where + ": " + text}[kind]
	a.send(cfg, kind, msg)
}

// send traduce y manda por los canales activados.
func (a *App) send(cfg notify.Config, kind, msg string) {
	ingles := a.ingles()
	msg = idioma.Decir(ingles, msg)
	if cfg.Native && !(cfg.OnlyUnfocused && a.Hub.FocusedWindows() > 0) {
		go notify.Desktop("Claude Manager", msg)
	}
	if cfg.Phone {
		go notify.Phone(cfg, msg, kind, ingles)
	}
}

// apiTestPhone manda un aviso de prueba al celular aunque los avisos estén apagados.
func (a *App) apiTestPhone(w http.ResponseWriter, r *http.Request) {
	cfg := a.Settings.Alerts()
	if err := notify.Phone(cfg, idioma.Decir(a.ingles(), "🔔 Prueba: si ves esto, los avisos al celular funcionan"), "done", a.ingles()); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}
