package jira

import (
	"context"
	"net/url"
	"sort"
	"strings"
	"time"
)

// Operaciones sobre las tarjetas de una cuenta: leerlas, cambiarles el estado o el asignado. Cada una resuelve la cuenta
// y su token, valida lo que le llega y recién ahí le pega a Jira.

// acctToken busca la cuenta y su token. ErrNotFound si no existe, ErrNoToken si existe pero no tiene token guardado.
func (j *Service) acctToken(id string) (Account, string, error) {
	j.mu.Lock()
	ac, ok := j.find(id)
	tk := j.readToken(ac.ID)
	j.mu.Unlock()
	if !ok {
		return ac, "", ErrNotFound
	}
	if tk == "" {
		return ac, "", ErrNoToken
	}
	return ac, tk, nil
}

func validKey(key string) error {
	if !KeyRe.MatchString(key) {
		return inputErr("clave de tarjeta inválida")
	}
	return nil
}

// AccountIssues devuelve las tarjetas de una cuenta. Se cachean unos minutos: abrir el tablero varias veces no le pega a
// Jira cada vez. refresh la salta. Un error de Jira no se cachea y viaja dentro de la respuesta, así el reintento es inmediato.
func (j *Service) AccountIssues(ctx context.Context, id string, refresh bool) (IssuesResp, error) {
	j.mu.Lock()
	ac, ok := j.find(id)
	tk := j.readToken(id)
	c, hit := j.cache[id]
	j.mu.Unlock()
	if !ok {
		return IssuesResp{}, ErrNotFound
	}
	if hit && !refresh && time.Since(c.at) < TTL {
		return IssuesResp{Issues: c.issues, FetchedAt: c.at.UnixMilli()}, nil
	}
	if tk == "" {
		return IssuesResp{Issues: []Issue{}, Error: ErrNoToken.Error()}, nil
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	list, err := j.issues(ctx, ac, tk)
	if err != nil {
		return IssuesResp{Issues: []Issue{}, Error: err.Error()}, nil
	}
	sort.SliceStable(list, func(x, y int) bool { return list[x].Updated > list[y].Updated })
	now := time.Now()
	j.mu.Lock()
	j.cache[id] = Cache{at: now, issues: list}
	j.mu.Unlock()
	return IssuesResp{Issues: list, FetchedAt: now.UnixMilli()}, nil
}

// Boards son las tarjetas que la PC ya trajo, por cuenta. Solo lectura y sin token ni correo: es lo que ve el celular.
func (j *Service) Boards() []BoardView {
	j.mu.Lock()
	defer j.mu.Unlock()
	out := make([]BoardView, 0, len(j.accounts))
	for _, ac := range j.accounts {
		c := j.cache[ac.ID]
		v := BoardView{Account: ac.ID, Name: ac.Name, Color: ac.Color, Site: ac.Site, Issues: c.issues, Fetched: c.at.UnixMilli()}
		if v.Issues == nil {
			v.Issues = []Issue{}
			v.Fetched = 0
		}
		out = append(out, v)
	}
	return out
}

// Projects lista los proyectos de una cuenta guardada.
func (j *Service) Projects(ctx context.Context, id string) ([]Project, error) {
	ac, tk, err := j.acctToken(id)
	if err != nil {
		return nil, err
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	return j.projectList(ctx, ac.Site, ac.Email, tk, ac.Hidden)
}

// Issue trae el detalle de una tarjeta de una cuenta guardada.
func (j *Service) Issue(ctx context.Context, id, key string) (Detail, error) {
	ac, tk, err := j.acctToken(id)
	if err != nil {
		return Detail{}, err
	}
	if err := validKey(key); err != nil {
		return Detail{}, err
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	return j.detail(ctx, ac, tk, key)
}

// Transitions lista los cambios de estado posibles de una tarjeta.
func (j *Service) Transitions(ctx context.Context, id, key string) ([]Transition, error) {
	ac, tk, err := j.acctToken(id)
	if err != nil {
		return nil, err
	}
	if err := validKey(key); err != nil {
		return nil, err
	}
	var res struct {
		Transitions []struct {
			ID   string `json:"id"`
			Name string `json:"name"`
			To   struct {
				Name     string `json:"name"`
				Category struct {
					Key string `json:"key"`
				} `json:"statusCategory"`
			} `json:"to"`
		} `json:"transitions"`
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	if err := j.get(ctx, ac.Site, ac.Email, tk, "/rest/api/3/issue/"+key+"/transitions", nil, &res); err != nil {
		return nil, err
	}
	out := make([]Transition, 0, len(res.Transitions))
	for _, t := range res.Transitions {
		out = append(out, Transition{t.ID, t.Name, t.To.Name, Category(t.To.Category.Key)})
	}
	return out, nil
}

// MoveIssue cambia el estado de una tarjeta. Escribe en Jira, por eso exige confirmación explícita.
func (j *Service) MoveIssue(ctx context.Context, id, key, transition string, confirm bool) error {
	ac, tk, err := j.acctToken(id)
	if err != nil {
		return err
	}
	if err := validKey(key); err != nil {
		return err
	}
	if !confirm {
		return inputErr("falta la confirmación")
	}
	if !TransRe.MatchString(transition) {
		return inputErr("transición inválida")
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	body := map[string]any{"transition": map[string]string{"id": transition}}
	if err := j.send(ctx, "POST", ac.Site, ac.Email, tk, "/rest/api/3/issue/"+key+"/transitions", body, nil); err != nil {
		return err
	}
	j.forget(ac.ID)
	return nil
}

// Assignees lista a quién se puede asignar una tarjeta, con un filtro opcional por texto.
func (j *Service) Assignees(ctx context.Context, id, key, text string) ([]Person, error) {
	ac, tk, err := j.acctToken(id)
	if err != nil {
		return nil, err
	}
	if err := validKey(key); err != nil {
		return nil, err
	}
	q := url.Values{"issueKey": {key}, "maxResults": {"20"}}
	if s := strings.TrimSpace(text); s != "" && len(s) <= 100 {
		q.Set("query", s)
	}
	var res []struct {
		AccountID   string `json:"accountId"`
		DisplayName string `json:"displayName"`
		Active      bool   `json:"active"`
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	if err := j.get(ctx, ac.Site, ac.Email, tk, "/rest/api/3/user/assignable/search", q, &res); err != nil {
		return nil, err
	}
	out := []Person{}
	for _, p := range res {
		if p.Active {
			out = append(out, Person{p.AccountID, p.DisplayName})
		}
	}
	return out, nil
}

// AssignIssue asigna una tarjeta a una persona. Escribe en Jira, por eso exige confirmación explícita.
func (j *Service) AssignIssue(ctx context.Context, id, key, accountID string, confirm bool) error {
	ac, tk, err := j.acctToken(id)
	if err != nil {
		return err
	}
	if err := validKey(key); err != nil {
		return err
	}
	if !confirm {
		return inputErr("falta la confirmación")
	}
	if !AcctRe.MatchString(accountID) {
		return inputErr("persona inválida")
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	if err := j.send(ctx, "PUT", ac.Site, ac.Email, tk, "/rest/api/3/issue/"+key+"/assignee", map[string]string{"accountId": accountID}, nil); err != nil {
		return err
	}
	j.forget(ac.ID)
	return nil
}

// Sprints trae los sprints activos de una cuenta ya calculados, con más tiempo que una consulta común porque junta varios pedidos.
func (j *Service) Sprints(ctx context.Context, id string, withSubtasks, refresh bool) ([]SprintView, error) {
	ctx, cancel := context.WithTimeout(ctx, 3*Timeout)
	defer cancel()
	return j.sprints(ctx, id, withSubtasks, refresh)
}

// Events devuelve los avisos guardados y cuántos siguen sin verse.
func (j *Service) Events() EventsResp { return j.eventsView() }

// MarkSeen marca avisos como vistos: los de ids, o todos con all. No toca Jira: es solo el estado local.
func (j *Service) MarkSeen(ids []string, all bool) {
	want := map[string]bool{}
	for _, id := range ids {
		want[id] = true
	}
	j.mu.Lock()
	for i := range j.events {
		if all || want[j.events[i].ID] {
			j.events[i].Seen = true
		}
	}
	j.saveEventsLocked()
	j.mu.Unlock()
	j.changed()
}
