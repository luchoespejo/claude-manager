package app

import (
	"fmt"

	"github.com/luchoespejo/claude-manager/internal/idioma"
	"github.com/luchoespejo/claude-manager/internal/usage"
)

// limitAlert avisa (escritorio y celular, según los canales de avisos) cuando un límite de la cuenta llega al tope, con la hora
// en que se renueva. Si hay otra cuenta, sugiere seguir con ella: la conversación no pasa de una cuenta a otra, pero una
// sesión nueva en la misma carpeta sí se abre con la otra. La ventana abierta muestra su propio aviso con el atajo.
func (a *App) limitAlert(s *Session, profile string, acc map[string]any, before map[string]float64) {
	for _, l := range []struct{ key, name string }{{"five_hour", "5 horas"}, {"seven_day", "la semana"}} {
		now, ok := pctOf(acc[l.key])
		if !ok {
			continue
		}
		old, had := before[l.key]
		if !usage.ReachedLimit(old, had, now) {
			continue
		}
		text := fmt.Sprintf("la cuenta «%s» llegó al límite de %s", profile, l.name)
		if lim, ok := acc[l.key].(usage.Limit); ok {
			if at := usage.ResetClock(lim.ResetsAt); at != "" {
				text += " (se renueva a las " + at + ")"
			}
		}
		if ps, err := a.loadProfiles(); err == nil && len(ps) > 1 {
			text += "; abrí una sesión con otra cuenta para seguir"
		}
		a.alert(s, "attention", idioma.Decir(a.ingles(), text))
	}
}

// pctOf lee el porcentaje de un límite, tanto recién anotado (Limit) como leído de usage.json (mapa).
func pctOf(v any) (float64, bool) {
	switch l := v.(type) {
	case usage.Limit:
		return l.Pct, true
	case map[string]any:
		p, ok := l["pct"].(float64)
		return p, ok
	}
	return 0, false
}
