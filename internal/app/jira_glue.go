package app

import (
	"context"
	"time"

	"github.com/luchoespejo/claude-manager/internal/idioma"
	"github.com/luchoespejo/claude-manager/internal/jira"
	"github.com/luchoespejo/claude-manager/internal/notify"
)

// jiraLoop corre mientras viva el servidor. La primera consulta espera un poco para no competir con el arranque.
func (a *App) jiraLoop() {
	time.Sleep(a.Jira.First)
	for {
		ctx, cancel := context.WithTimeout(context.Background(), 2*time.Minute)
		a.Jira.Poll(ctx)
		cancel()
		time.Sleep(a.Jira.Every)
	}
}

// jiraNotify manda las novedades por los mismos canales que las sesiones (escritorio y celular por ntfy). El celular
// respeta «sin detalle»: el título de una tarjeta no sale a un servicio de terceros si lo pediste así.
func (a *App) jiraNotify(evs []jira.Event) {
	a.Hub.Changed()
	cfg := a.Settings.Alerts()
	if len(evs) > 5 {
		evs = evs[:5] // un diluvio de avisos no sirve; el resto queda en la lista
	}
	for _, e := range evs {
		text := idioma.Decir(a.ingles(), e.Text())
		msg := "🎫 " + e.AccountName + ": " + text
		if cfg.Native && !(cfg.OnlyUnfocused && a.Hub.FocusedWindows() > 0) {
			go notify.Desktop("Jira · "+e.AccountName, text)
		}
		if cfg.Phone {
			go notify.Phone(cfg, msg, "jira", a.ingles())
		}
	}
}
