//go:build jiradev

package jira

import (
	"os"
	"strconv"
	"time"
)

// Solo para probar la interfaz de punta a punta contra un Jira falso: acepta cualquier sitio (hasta http) y acorta los
// tiempos del sondeo. Se compila con `go build -tags jiradev`; el binario que se instala no lo trae.
func jiraDevHook(j *Service) {
	if os.Getenv("CPM3_JIRA_DEV") != "1" {
		return
	}
	j.anySite = true
	if ms, err := strconv.Atoi(os.Getenv("CPM3_JIRA_EVERY_MS")); err == nil && ms > 0 {
		j.Every = time.Duration(ms) * time.Millisecond
		j.First = time.Second
	}
}
