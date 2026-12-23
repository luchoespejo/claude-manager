package jira

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"regexp"
	"sort"
	"strings"
	"time"
)

// Panel de sprint: lo que se ve de un sprint activo (cuántas tarjetas van hechas, en curso o sin empezar, cuánto falta, a qué
// ritmo se cierra y cómo se reparte). Lo arma el servidor para que la PC y el celular muestren los mismos números. Es solo
// lectura. A diferencia del tablero personal, trae las tarjetas de todo el sprint, no solo las asignadas a quien conectó.

// SprintInfo son los datos del sprint tal como los da Jira.
type SprintInfo struct {
	ID    int    `json:"id"`
	Name  string `json:"name"`
	Start int64  `json:"start"` // ms; 0 si Jira no lo trae
	End   int64  `json:"end"`
	Goal  string `json:"goal,omitempty"`
}

type sprintCounts struct {
	Todo      int `json:"todo"`
	Doing     int `json:"doing"`
	Done      int `json:"done"`
	Cancelled int `json:"cancelled"` // aparte: «Cancelado» cierra la tarjeta en Jira pero no es avance
}

// SprintFocus separa lo que el equipo de desarrollo tiene en la mano (por hacer y en curso) de lo que ya pasó a otras manos
// (pruebas, staging, UAT…). Jira junta todo eso en la categoría «En curso», y así lo urgente queda tapado por lo que espera a QA.
type SprintFocus struct {
	Todo      int            `json:"todo"`
	Doing     int            `json:"doing"`
	Waiting   int            `json:"waiting"`   // abiertas que no están en «En curso»: esperan a otros
	WaitingBy []SprintStatus `json:"waitingBy"` // esas mismas, por el nombre real de su estado
}

type SprintStatus struct {
	Name  string `json:"name"`
	Count int    `json:"count"`
}

type SprintPoints struct {
	Total float64 `json:"total"`
	Done  float64 `json:"done"`
	Rated int     `json:"rated"` // tarjetas con estimación cargada
}

// SprintCard es una tarjeta de las que merecen mirarse.
type SprintCard struct {
	Key      string `json:"key"`
	Summary  string `json:"summary"`
	Status   string `json:"status"`
	Assignee string `json:"assignee,omitempty"`
	Reason   string `json:"reason"` // «stalled» (en curso sin cambios hace días) o «unassigned»
	Days     int    `json:"days,omitempty"`
	URL      string `json:"url"`
}

type SprintDay struct {
	Day       int64 `json:"day"`       // ms del inicio del día
	Closed    int   `json:"closed"`    // tarjetas cerradas ese día
	Remaining int   `json:"remaining"` // las que seguían sin cerrar al terminar el día
}

type SprintGroup struct {
	Name string `json:"name"`
	sprintCounts
}

type SprintView struct {
	Account      string        `json:"account"`
	Sprint       SprintInfo    `json:"sprint"`
	Now          int64         `json:"now"`
	Subtasks     bool          `json:"subtasks"` // si las subtareas están contadas
	Total        int           `json:"total"`    // sin las canceladas
	Counts       sprintCounts  `json:"counts"`
	Points       SprintPoints  `json:"points"`
	Focus        SprintFocus   `json:"focus"`
	Unassigned   int           `json:"unassigned"`   // solo entre las que están en la mano del equipo (por hacer o en curso)
	ClosedWeek   int           `json:"closedWeek"`   // cerradas en los últimos 7 días
	ClosedBefore int           `json:"closedBefore"` // cerradas la semana anterior, para comparar
	Days         []SprintDay   `json:"days"`
	ByPerson     []SprintGroup `json:"byPerson"`
	ByModule     []SprintGroup `json:"byModule"`
	Watch        []SprintCard  `json:"watch"`
}

var sprintModRe = regexp.MustCompile(`^(\p{L}{2,10})(?:-\d+\w*)?\s*[·:—–-]`)

// sprintModule saca el módulo del prefijo del título («CIR-06 · …», «CLI · …»), igual que «Mi foco».
func sprintModule(summary string) string {
	if m := sprintModRe.FindStringSubmatch(summary); m != nil {
		return strings.ToUpper(m[1])
	}
	return ""
}

// isWorking dice si un estado de la categoría «En curso» es trabajo en marcha y no una espera (pruebas, staging, UAT…). Se decide
// por el nombre porque Jira no distingue las dos cosas: ambas son «indeterminate».
func isWorking(status string) bool {
	switch strings.ToLower(strings.TrimSpace(status)) {
	case "en curso", "en progreso", "in progress", "doing":
		return true
	}
	return false
}

func isCancelled(status string) bool {
	switch strings.ToLower(strings.TrimSpace(status)) {
	case "cancelado", "cancelada", "cancelled", "canceled":
		return true
	}
	return false
}

type jiraSprintField struct {
	ID    int    `json:"id"`
	Name  string `json:"name"`
	State string `json:"state"`
	Start string `json:"startDate"`
	End   string `json:"endDate"`
	Goal  string `json:"goal"`
}

// sprintFields busca cómo se llaman en esta cuenta los campos de sprint y de estimación: son campos personalizados y su id
// cambia de un Jira a otro.
func (j *Service) sprintFields(ctx context.Context, a Account, token string) (sprint, points string, err error) {
	var fields []struct {
		ID     string `json:"id"`
		Name   string `json:"name"`
		Schema struct {
			Custom string `json:"custom"`
		} `json:"schema"`
	}
	if err = j.get(ctx, a.Site, a.Email, token, "/rest/api/3/field", nil, &fields); err != nil {
		return "", "", err
	}
	for _, f := range fields {
		if f.Schema.Custom == "com.pyxis.greenhopper.jira:gh-sprint" && sprint == "" {
			sprint = f.ID
		}
		switch strings.ToLower(f.Name) {
		case "story point estimate":
			points = f.ID // el de Jira moderno gana sobre «Story Points»
		case "story points", "story point":
			if points == "" {
				points = f.ID
			}
		}
	}
	if sprint == "" {
		return "", "", errors.New("este Jira no tiene campo de sprint: no hay tablero Scrum")
	}
	return sprint, points, nil
}

type sprintIssue struct {
	Key, Summary, Status, Assignee, Module string
	Category                               string
	Sub                                    bool
	Points                                 float64
	HasPoints                              bool
	Updated, Resolved                      int64
	Sprints                                []jiraSprintField
}

// sprintIssues trae todas las tarjetas de los sprints abiertos de la cuenta, con la paginación de Jira.
func (j *Service) sprintIssues(ctx context.Context, a Account, token, spField, ptField string) ([]sprintIssue, error) {
	hide := ""
	if len(a.Hidden) > 0 {
		hide = " AND project NOT IN (" + strings.Join(a.Hidden, ",") + ")"
	}
	fields := "summary,status,issuetype,assignee,updated,resolutiondate," + spField
	if ptField != "" {
		fields += "," + ptField
	}
	var out []sprintIssue
	next := ""
	for page := 0; page < 10; page++ {
		q := url.Values{"jql": {"sprint in openSprints()" + hide + " ORDER BY key"}, "maxResults": {"100"}, "fields": {fields}}
		if next != "" {
			q.Set("nextPageToken", next)
		}
		var res struct {
			Issues []struct {
				Key    string             `json:"key"`
				Fields map[string]jsonRaw `json:"fields"`
			} `json:"issues"`
			Next string `json:"nextPageToken"`
		}
		if err := j.get(ctx, a.Site, a.Email, token, "/rest/api/3/search/jql", q, &res); err != nil {
			return nil, err
		}
		for _, it := range res.Issues {
			f := it.Fields
			var st struct {
				Name     string `json:"name"`
				Category struct {
					Key string `json:"key"`
				} `json:"statusCategory"`
			}
			var ty struct {
				Subtask bool `json:"subtask"`
			}
			var as struct {
				Name string `json:"displayName"`
			}
			var summary, upd, resd string
			f["status"].into(&st)
			f["issuetype"].into(&ty)
			f["assignee"].into(&as)
			f["summary"].into(&summary)
			f["updated"].into(&upd)
			f["resolutiondate"].into(&resd)
			si := sprintIssue{Key: it.Key, Summary: summary, Status: st.Name, Assignee: as.Name, Module: sprintModule(summary),
				Category: Category(st.Category.Key), Sub: ty.Subtask, Updated: jiraTime(upd), Resolved: jiraTime(resd)}
			f[spField].into(&si.Sprints)
			if ptField != "" {
				var p *float64
				if f[ptField].into(&p); p != nil {
					si.Points, si.HasPoints = *p, true
				}
			}
			out = append(out, si)
		}
		if res.Next == "" {
			break
		}
		next = res.Next
	}
	return out, nil
}

// jsonRaw deja leer cada campo de una tarjeta con su forma, sin declarar un struct por cada campo personalizado.
type jsonRaw []byte

func (r *jsonRaw) UnmarshalJSON(b []byte) error { *r = append((*r)[:0], b...); return nil }
func (r jsonRaw) into(v any) bool {
	if len(r) == 0 || string(r) == "null" {
		return false
	}
	return json.Unmarshal(r, v) == nil
}

func dayStart(t time.Time) time.Time {
	return time.Date(t.Year(), t.Month(), t.Day(), 0, 0, 0, 0, t.Location())
}

// BuildSprints agrupa las tarjetas por sprint activo y calcula todo lo que muestra el panel.
func BuildSprints(account string, issues []sprintIssue, withSubtasks bool, now time.Time, siteURL string) []SprintView {
	byID := map[int]*SprintView{}
	cards := map[int][]sprintIssue{}
	var order []int
	for _, is := range issues {
		if is.Sub && !withSubtasks {
			continue
		}
		for _, sp := range is.Sprints {
			if sp.State != "active" {
				continue
			}
			if _, ok := byID[sp.ID]; !ok {
				byID[sp.ID] = &SprintView{Account: account, Now: now.UnixMilli(), Subtasks: withSubtasks,
					Sprint: SprintInfo{ID: sp.ID, Name: sp.Name, Start: jiraTime(sp.Start), End: jiraTime(sp.End), Goal: sp.Goal}}
				order = append(order, sp.ID)
			}
			cards[sp.ID] = append(cards[sp.ID], is)
		}
	}
	sort.Ints(order)
	out := make([]SprintView, 0, len(order))
	for _, id := range order {
		v := byID[id]
		fillSprint(v, cards[id], now, siteURL)
		out = append(out, *v)
	}
	return out
}

func fillSprint(v *SprintView, list []sprintIssue, now time.Time, siteURL string) {
	person, module := map[string]*SprintGroup{}, map[string]*SprintGroup{}
	modCount := map[string]int{}
	for _, is := range list {
		if is.Module != "" {
			modCount[is.Module]++
		}
	}
	add := func(m map[string]*SprintGroup, name string, cat string, cancelled bool) {
		g := m[name]
		if g == nil {
			g = &SprintGroup{Name: name}
			m[name] = g
		}
		switch {
		case cancelled:
			g.Cancelled++
		case cat == "done":
			g.Done++
		case cat == "doing":
			g.Doing++
		default:
			g.Todo++
		}
	}
	waiting := map[string]int{}
	week := now.AddDate(0, 0, -7)
	week2 := now.AddDate(0, 0, -14)
	closedAt := map[int64]int{}
	for _, is := range list {
		cancelled := isCancelled(is.Status)
		who := is.Assignee
		if who == "" {
			who = "Sin asignar"
		}
		mod := "otros"
		if is.Module != "" && modCount[is.Module] > 1 {
			mod = is.Module
		}
		add(person, who, is.Category, cancelled)
		add(module, mod, is.Category, cancelled)
		if cancelled {
			v.Counts.Cancelled++
			continue
		}
		v.Total++
		switch is.Category {
		case "done":
			v.Counts.Done++
			if is.Resolved > 0 {
				closedAt[dayStart(time.UnixMilli(is.Resolved).In(now.Location())).UnixMilli()]++
				switch r := time.UnixMilli(is.Resolved); {
				case r.After(week):
					v.ClosedWeek++
				case r.After(week2):
					v.ClosedBefore++
				}
			}
		case "doing":
			v.Counts.Doing++
			if isWorking(is.Status) {
				v.Focus.Doing++
			} else {
				v.Focus.Waiting++
				waiting[is.Status]++
			}
		default:
			v.Counts.Todo++
			v.Focus.Todo++
		}
		if is.HasPoints {
			v.Points.Rated++
			v.Points.Total += is.Points
			if is.Category == "done" {
				v.Points.Done += is.Points
			}
		}
		// Mirar es mirar lo que le toca al equipo: una tarjeta en pruebas sin dueño la va a tomar QA, no es un apuro.
		mine := is.Category == "todo" || (is.Category == "doing" && isWorking(is.Status))
		if is.Assignee == "" && mine {
			v.Unassigned++
			v.Watch = append(v.Watch, SprintCard{Key: is.Key, Summary: is.Summary, Status: is.Status, Reason: "unassigned", URL: siteURL + "/browse/" + is.Key})
		}
		if is.Category == "doing" && isWorking(is.Status) && is.Updated > 0 {
			if d := int(now.Sub(time.UnixMilli(is.Updated)).Hours() / 24); d >= 3 {
				v.Watch = append(v.Watch, SprintCard{Key: is.Key, Summary: is.Summary, Status: is.Status, Assignee: is.Assignee, Reason: "stalled", Days: d, URL: siteURL + "/browse/" + is.Key})
			}
		}
	}
	// Las que más días llevan quietas primero; después las sin dueño.
	sort.SliceStable(v.Watch, func(x, y int) bool {
		a, b := v.Watch[x], v.Watch[y]
		if (a.Reason == "stalled") != (b.Reason == "stalled") {
			return a.Reason == "stalled"
		}
		return a.Days > b.Days
	})
	if len(v.Watch) > 8 {
		v.Watch = v.Watch[:8]
	}
	if v.Watch == nil {
		v.Watch = []SprintCard{}
	}
	v.Focus.WaitingBy = make([]SprintStatus, 0, len(waiting))
	for name, n := range waiting {
		v.Focus.WaitingBy = append(v.Focus.WaitingBy, SprintStatus{name, n})
	}
	sort.Slice(v.Focus.WaitingBy, func(x, y int) bool {
		a, b := v.Focus.WaitingBy[x], v.Focus.WaitingBy[y]
		return a.Count > b.Count || (a.Count == b.Count && a.Name < b.Name)
	})
	v.Days = sprintDays(v, closedAt, now)
	v.ByPerson = sortedGroups(person, "Sin asignar")
	v.ByModule = sortedGroups(module, "otros")
}

// sprintDays arma el día por día desde el inicio del sprint hasta hoy (o hasta el fin, si ya terminó). Parte del total
// de ahora y resta lo que se cerró hasta cada día: no ve las tarjetas que se sumaron o se sacaron a mitad del sprint.
func sprintDays(v *SprintView, closedAt map[int64]int, now time.Time) []SprintDay {
	if v.Sprint.Start == 0 {
		return []SprintDay{}
	}
	first := dayStart(time.UnixMilli(v.Sprint.Start).In(now.Location()))
	last := dayStart(now)
	if v.Sprint.End > 0 {
		if e := dayStart(time.UnixMilli(v.Sprint.End).In(now.Location())); e.Before(last) {
			last = e
		}
	}
	out := []SprintDay{}
	closed := 0
	for d := first; !d.After(last) && len(out) < 120; d = d.AddDate(0, 0, 1) {
		n := closedAt[d.UnixMilli()]
		closed += n
		out = append(out, SprintDay{Day: d.UnixMilli(), Closed: n, Remaining: v.Total - closed})
	}
	return out
}

func sortedGroups(m map[string]*SprintGroup, last string) []SprintGroup {
	out := make([]SprintGroup, 0, len(m))
	for _, g := range m {
		out = append(out, *g)
	}
	total := func(g SprintGroup) int { return g.Todo + g.Doing + g.Done + g.Cancelled }
	sort.Slice(out, func(x, y int) bool {
		if (out[x].Name == last) != (out[y].Name == last) {
			return out[y].Name == last
		}
		if total(out[x]) != total(out[y]) {
			return total(out[x]) > total(out[y])
		}
		return out[x].Name < out[y].Name
	})
	return out
}

type SprintCacheEntry struct {
	at    time.Time
	views []SprintView
}

// sprints trae los sprints activos de una cuenta ya calculados. Se recuerda un minuto: la PC y el celular lo piden seguido.
func (j *Service) sprints(ctx context.Context, id string, withSubtasks, refresh bool) ([]SprintView, error) {
	key := fmt.Sprintf("%s:%t", id, withSubtasks)
	j.mu.Lock()
	ac, ok := j.find(id)
	tk := j.readToken(id)
	c, hit := j.sprintCache[key]
	j.mu.Unlock()
	if !ok || tk == "" {
		return nil, errors.New("cuenta de Jira inexistente o sin token")
	}
	if hit && !refresh && time.Since(c.at) < time.Minute {
		return c.views, nil
	}
	spf, ptf, err := j.sprintFields(ctx, ac, tk)
	if err != nil {
		return nil, err
	}
	list, err := j.sprintIssues(ctx, ac, tk, spf, ptf)
	if err != nil {
		return nil, err
	}
	views := BuildSprints(id, list, withSubtasks, time.Now(), ac.Site)
	j.mu.Lock()
	if j.sprintCache == nil {
		j.sprintCache = map[string]SprintCacheEntry{}
	}
	j.sprintCache[key] = SprintCacheEntry{at: time.Now(), views: views}
	j.mu.Unlock()
	return views, nil
}
