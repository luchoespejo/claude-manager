package model

import "regexp"

// Reglas de validación que comparten el arranque de sesiones, los workers del orquestador, la biblioteca de roles y
// la lista de modelos. Una sola copia: si cambia la regla, cambia para todos.

var (
	modelRe      = regexp.MustCompile(`^[A-Za-z0-9._\[\]-]{1,60}$`)
	validEfforts = map[string]bool{"low": true, "medium": true, "high": true, "xhigh": true, "max": true}
)

// ValidModel dice si un nombre de modelo es seguro de pasarle a --model.
func ValidModel(m string) bool { return modelRe.MatchString(m) }

// ValidEffort dice si es uno de los niveles de esfuerzo que conoce claude.
func ValidEffort(e string) bool { return validEfforts[e] }
