package jira

import "context"

// Último cambio de estado de cada tarjeta. La búsqueda de Jira solo trae la fecha en que cambió la categoría (por hacer,
// en curso, hecho), y pasar de «En desarrollo» a «En pruebas» no la mueve. Para eso hay que mirar el historial, y el pedido
// por lote devuelve solo los cambios del campo estado de muchas tarjetas de una vez, en vez de uno por tarjeta.

const (
	statusPageSize = 1000 // máximo del pedido por lote
	statusMaxPages = 5
)

type statusItem struct {
	FieldID string `json:"fieldId"`
}

type statusBulk struct {
	Logs []struct {
		IssueID   string `json:"issueId"`
		Histories []struct {
			Created string       `json:"created"`
			Items   []statusItem `json:"items"`
		} `json:"changeHistories"`
	} `json:"issueChangeLogs"`
	Next string `json:"nextPageToken"`
}

// statusChanges devuelve, por id de tarjeta, el momento (ms) de su último cambio de estado según el historial. Si Jira no
// responde o no tiene el historial, devuelve lo que alcanzó a leer (posiblemente nada): la interfaz usa entonces la fecha de
// la categoría que ya viene en la búsqueda.
func (j *Service) statusChanges(ctx context.Context, a Account, token string, ids []string) map[string]int64 {
	last := map[string]int64{}
	if len(ids) == 0 {
		return last
	}
	next := ""
	for page := 0; page < statusMaxPages; page++ {
		body := map[string]any{"issueIdsOrKeys": ids, "fieldIds": []string{"status"}, "maxResults": statusPageSize}
		if next != "" {
			body["nextPageToken"] = next
		}
		var res statusBulk
		if err := j.send(ctx, "POST", a.Site, a.Email, token, "/rest/api/3/changelog/bulkfetch", body, &res); err != nil {
			return last
		}
		for _, l := range res.Logs {
			for _, h := range l.Histories {
				if ms := jiraTime(h.Created); ms > last[l.IssueID] && touchesStatus(h.Items) {
					last[l.IssueID] = ms
				}
			}
		}
		if res.Next == "" {
			break
		}
		next = res.Next
	}
	return last
}

func touchesStatus(items []statusItem) bool {
	for _, it := range items {
		if it.FieldID == "status" {
			return true
		}
	}
	return false
}
