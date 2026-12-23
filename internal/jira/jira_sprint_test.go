package jira

import (
	"encoding/json"
	"strings"
	"testing"
	"time"
)

// Un sprint de 14 días con 8 tarjetas: una cancelada, una subtarea, una sin dueño y una en curso quieta hace días.
func fakeSprintIssues() string {
	sp := `[{"id":7,"name":"Sprint 7","state":"active","startDate":"2026-10-12T09:00:00.000Z","endDate":"2026-10-26T09:00:00.000Z","goal":"Piloto"},{"id":6,"name":"Sprint 6","state":"closed"}]`
	it := func(key, summary, status, cat, who, typ string, sub bool, upd, res string, pts string) string {
		as := "null"
		if who != "" {
			as = `{"displayName":"` + who + `"}`
		}
		r := "null"
		if res != "" {
			r = `"` + res + `"`
		}
		return `{"key":"` + key + `","fields":{"summary":"` + summary + `","status":{"name":"` + status + `","statusCategory":{"key":"` + cat + `"}},"issuetype":{"name":"` + typ + `","subtask":` + map[bool]string{true: "true", false: "false"}[sub] +
			`},"assignee":` + as + `,"updated":"` + upd + `","resolutiondate":` + r + `,"customfield_10020":` + sp + `,"customfield_10016":` + pts + `}}`
	}
	return `{"issues":[` + strings.Join([]string{
		it("PROY-1", "CLI-01 · Totales", "Finalizada", "done", "ana", "Tarea", false, "2026-10-14T10:00:00.000-0300", "2026-10-14T10:00:00.000-0300", "3"),
		it("PROY-2", "CLI-02 · Saldos", "Finalizada", "done", "Ana", "Tarea", false, "2026-10-20T10:00:00.000-0300", "2026-10-20T10:00:00.000-0300", "null"),
		it("PROY-3", "CLI-03 · Cuenta", "En curso", "indeterminate", "ana", "Tarea", false, "2026-10-16T10:00:00.000-0300", "", "5"),
		it("PROY-4", "CIR-01 · Router", "En curso", "indeterminate", "Ana", "Tarea", false, "2026-10-22T10:00:00.000-0300", "", "null"),
		it("PROY-5", "CIR-02 · Control", "Por hacer", "new", "", "Tarea", false, "2026-10-12T10:00:00.000-0300", "", "null"),
		it("PROY-6", "Suelta sin módulo", "Por hacer", "new", "Ana", "Tarea", false, "2026-10-12T10:00:00.000-0300", "", "null"),
		it("PROY-7", "CLI-04 · Cancelada", "Cancelado", "done", "ana", "Tarea", false, "2026-10-15T10:00:00.000-0300", "2026-10-15T10:00:00.000-0300", "null"),
		it("PROY-8", "CLI-05 · Subtarea", "Finalizada", "done", "ana", "Subtarea", true, "2026-10-21T10:00:00.000-0300", "2026-10-21T10:00:00.000-0300", "null"),
	}, ",") + `]}`
}

func TestBuildSprints(t *testing.T) {
	var res struct {
		Issues []struct {
			Key    string             `json:"key"`
			Fields map[string]jsonRaw `json:"fields"`
		} `json:"issues"`
	}
	json.Unmarshal([]byte(fakeSprintIssues()), &res)
	if len(res.Issues) != 8 {
		t.Fatal("el JSON de prueba está mal")
	}
	// Las tarjetas se leen como las lee sprintIssues: se prueba por el endpoint más abajo; acá, el cálculo con tarjetas armadas.
	sp := []jiraSprintField{{ID: 7, Name: "Sprint 7", State: "active", Start: "2026-10-12T09:00:00.000Z", End: "2026-10-26T09:00:00.000Z"}}
	ms := func(s string) int64 { return jiraTime(s) }
	list := []sprintIssue{
		{Key: "PROY-1", Summary: "CLI-01 · a", Status: "Finalizada", Category: "done", Assignee: "ana", Module: "CLI", Resolved: ms("2026-10-14T10:00:00.000-0300"), Updated: ms("2026-10-14T10:00:00.000-0300"), Sprints: sp, Points: 3, HasPoints: true},
		{Key: "PROY-2", Summary: "CLI-02 · b", Status: "Finalizada", Category: "done", Assignee: "Ana", Module: "CLI", Resolved: ms("2026-10-20T10:00:00.000-0300"), Updated: ms("2026-10-20T10:00:00.000-0300"), Sprints: sp},
		{Key: "PROY-3", Summary: "CLI-03 · c", Status: "En curso", Category: "doing", Assignee: "ana", Module: "CLI", Updated: ms("2026-10-16T10:00:00.000-0300"), Sprints: sp, Points: 5, HasPoints: true},
		{Key: "PROY-4", Summary: "CIR-01 · d", Status: "En curso", Category: "doing", Assignee: "Ana", Module: "CIR", Updated: ms("2026-10-22T10:00:00.000-0300"), Sprints: sp},
		{Key: "PROY-5", Summary: "CIR-02 · e", Status: "Por hacer", Category: "todo", Module: "CIR", Sprints: sp, Updated: ms("2026-10-12T10:00:00.000-0300")},
		{Key: "PROY-6", Summary: "Suelta", Status: "Por hacer", Category: "todo", Assignee: "Ana", Sprints: sp},
		{Key: "PROY-7", Summary: "CLI-04 · x", Status: "Cancelado", Category: "done", Assignee: "ana", Module: "CLI", Resolved: ms("2026-10-15T10:00:00.000-0300"), Sprints: sp},
		{Key: "PROY-8", Summary: "CLI-05 · sub", Status: "Finalizada", Category: "done", Assignee: "ana", Module: "CLI", Sub: true, Resolved: ms("2026-10-21T10:00:00.000-0300"), Sprints: sp},
		{Key: "PROY-10", Summary: "CLI-06 · f", Status: "Pruebas", Category: "doing", Module: "CLI", Updated: ms("2026-10-12T10:00:00.000-0300"), Sprints: sp},
		{Key: "PROY-11", Summary: "CLI-07 · g", Status: "Staging", Category: "doing", Assignee: "ana", Module: "CLI", Updated: ms("2026-10-12T10:00:00.000-0300"), Sprints: sp},
		{Key: "PROY-9", Summary: "Otro sprint", Status: "En curso", Category: "doing", Sprints: []jiraSprintField{{ID: 6, Name: "Sprint 6", State: "closed"}}},
	}
	now := time.Date(2026, 10, 23, 12, 0, 0, 0, time.FixedZone("ART", -3*3600))

	v := BuildSprints("a1", list, true, now, "https://x.atlassian.net")
	if len(v) != 1 || v[0].Sprint.Name != "Sprint 7" {
		t.Fatalf("debía haber un solo sprint activo: %+v", v)
	}
	s := v[0]
	if s.Total != 9 || s.Counts.Done != 3 || s.Counts.Doing != 4 || s.Counts.Todo != 2 || s.Counts.Cancelled != 1 {
		t.Errorf("conteos con subtareas: total %d %+v", s.Total, s.Counts)
	}
	if s.Unassigned != 1 || s.Points.Total != 8 || s.Points.Done != 3 || s.Points.Rated != 2 {
		t.Errorf("sin asignar %d, puntos %+v", s.Unassigned, s.Points)
	}
	// Lo que espera a QA (Pruebas, Staging) no entra al foco, aunque esté sin dueño o quieto hace días.
	if f := s.Focus; f.Todo != 2 || f.Doing != 2 || f.Waiting != 2 || len(f.WaitingBy) != 2 || f.WaitingBy[0].Name != "Pruebas" || f.WaitingBy[0].Count != 1 {
		t.Errorf("foco: %+v", f)
	}
	// PROY-3 está en curso desde hace 7 días; PROY-5 no tiene dueño.
	if len(s.Watch) != 2 || s.Watch[0].Key != "PROY-3" || s.Watch[0].Reason != "stalled" || s.Watch[0].Days < 6 || s.Watch[1].Key != "PROY-5" || s.Watch[1].Reason != "unassigned" {
		t.Errorf("para mirar: %+v", s.Watch)
	}
	// Día por día: arranca el 12 y llega hasta hoy (12 → 23 = 12 días); lo que queda baja con cada cierre.
	if len(s.Days) != 12 {
		t.Fatalf("días: %d", len(s.Days))
	}
	if s.Days[0].Remaining != 9 || s.Days[2].Closed != 1 || s.Days[2].Remaining != 8 || s.Days[len(s.Days)-1].Remaining != 6 {
		t.Errorf("serie: %+v", s.Days)
	}
	if s.ClosedWeek != 2 { // PROY-2 (20 oct) e PROY-8 (21 oct)
		t.Errorf("cerradas esta semana: %d", s.ClosedWeek)
	}
	// Reparto: «CLI» tiene varias y es módulo; «CIR» también; la suelta cae en «otros», que va al final.
	if s.ByModule[0].Name != "CLI" || s.ByModule[len(s.ByModule)-1].Name != "otros" {
		t.Errorf("módulos: %+v", s.ByModule)
	}
	if s.ByPerson[len(s.ByPerson)-1].Name != "Sin asignar" {
		t.Errorf("personas: %+v", s.ByPerson)
	}

	// Sin subtareas: PROY-8 sale de todo.
	s2 := BuildSprints("a1", list, false, now, "")[0]
	if s2.Total != 8 || s2.Counts.Done != 2 || s2.Subtasks {
		t.Errorf("sin subtareas: %d %+v", s2.Total, s2.Counts)
	}
}

func TestSprintModule(t *testing.T) {
	for in, want := range map[string]string{"CIR-06 · algo": "CIR", "CLI · algo": "CLI", "Clientes · C1 · x": "CLIENTES", "sin prefijo": "", "[AUD-12] Versión": ""} {
		if got := sprintModule(in); got != want {
			t.Errorf("%q: %q, esperaba %q", in, got, want)
		}
	}
}
