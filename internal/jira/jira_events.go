package jira

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"sort"
	"time"
)

// Avisos de Jira: cada pocos minutos se consultan las tarjetas de cada cuenta y se comparan con la última foto. Lo que
// cambió es un evento (te asignaron, cambió de estado, te la sacaron). La PRIMERA vez que se ve una cuenta solo se toma la
// foto y no se avisa nada: si no, te llegarían de golpe todas las tarjetas que ya tenías.
//
// Los eventos y las fotos se guardan en el runtime, así un reinicio del servidor no repite avisos ni los pierde.

const jiraMaxEvents = 100

// Every es cada cuánto se consulta. Con 2 o 3 cuentas son pocos pedidos por hora, lejos de los límites de Jira. First es
// la espera antes de la primera consulta, para no competir con el arranque. Son campos del servicio (y no variables del
// paquete) para que las pruebas con un Jira falso los acorten sin tocar un estado global.
const (
	defaultEvery = 3 * time.Minute
	defaultFirst = 20 * time.Second
)

// jiraSnap es lo que se recuerda de cada tarjeta entre una consulta y la siguiente.
type jiraSnap struct {
	Status   string `json:"status"`
	Category string `json:"category"`
	Summary  string `json:"summary"`
}

type Event struct {
	ID          string `json:"id"`
	Account     string `json:"account"`
	AccountName string `json:"accountName"`
	Color       string `json:"color"`
	Kind        string `json:"kind"` // assigned | status | removed | mention
	Key         string `json:"key"`
	Summary     string `json:"summary"`
	From        string `json:"from,omitempty"`
	To          string `json:"to,omitempty"`
	URL         string `json:"url"`
	At          int64  `json:"at"`
	Seen        bool   `json:"seen"`
}

func (j *Service) saveEventsLocked() {
	if b, err := json.Marshal(j.events); err == nil {
		os.WriteFile(j.evFile, b, 0o600)
	}
}

func (j *Service) saveSnapLocked() {
	if b, err := json.Marshal(j.snap); err == nil {
		os.WriteFile(j.snapFile, b, 0o600)
	}
}

// diffJira compara la foto anterior con las tarjetas de ahora. Una tarjeta que ya estaba hecha cuando se tomó la foto, o
// que aparece ya hecha, no genera nada: lo que interesa es lo que se te asigna y lo que cambia de estado.
func diffJira(old map[string]jiraSnap, now []Issue, al Alerts) []Event {
	var out []Event
	have := map[string]bool{}
	for _, it := range now {
		have[it.Key] = true
		prev, had := old[it.Key]
		switch {
		case !had && it.Category != "done":
			if al.Assigned {
				out = append(out, Event{Kind: "assigned", Key: it.Key, Summary: it.Summary, To: it.Status, URL: it.URL})
			}
		case had && prev.Status != it.Status:
			if al.Status {
				out = append(out, Event{Kind: "status", Key: it.Key, Summary: it.Summary, From: prev.Status, To: it.Status, URL: it.URL})
			}
		}
	}
	if al.Removed {
		for key, prev := range old {
			if !have[key] && prev.Category != "done" {
				out = append(out, Event{Kind: "removed", Key: key, Summary: prev.Summary, From: prev.Status})
			}
		}
	}
	sort.Slice(out, func(a, b int) bool { return out[a].Key < out[b].Key })
	return out
}

// pollAccount consulta una cuenta, actualiza el caché y devuelve las novedades. Con error no toca la foto: la próxima
// consulta que ande compara contra la última buena.
func (j *Service) pollAccount(ctx context.Context, a Account) ([]Event, error) {
	j.mu.Lock()
	token := j.readToken(a.ID)
	j.mu.Unlock()
	if token == "" {
		return nil, fmt.Errorf("la cuenta %s no tiene token", a.Name)
	}
	list, err := j.issues(ctx, a, token)
	if err != nil {
		return nil, err
	}
	sort.SliceStable(list, func(x, y int) bool { return list[x].Updated > list[y].Updated })
	now := time.Now()

	// Menciones: antes de tomar el candado porque piden a Jira. Un fallo acá no frena el resto del sondeo.
	j.mu.Lock()
	since := time.UnixMilli(j.mentionAt[a.ID])
	first := j.mentionAt[a.ID] == 0
	j.mu.Unlock()
	var ments []Event
	if !first {
		if m, err := j.mentions(ctx, a, token, since, now); err == nil {
			ments = m
		} else {
			since = time.Time{} // sin éxito no se avanza la marca: se reintenta con la misma ventana
		}
	}

	j.mu.Lock()
	defer j.mu.Unlock()
	if first || !since.IsZero() {
		j.mentionAt[a.ID] = now.UnixMilli()
		if b, err := json.Marshal(j.mentionAt); err == nil {
			os.WriteFile(j.mentionFile, b, 0o600)
		}
	}
	j.cache[a.ID] = Cache{at: now, issues: list}
	old, seen := j.snap[a.ID]
	snap := make(map[string]jiraSnap, len(list))
	for _, it := range list {
		snap[it.Key] = jiraSnap{Status: it.Status, Category: it.Category, Summary: it.Summary}
	}
	j.snap[a.ID] = snap
	j.saveSnapLocked()
	var evs []Event
	if seen { // primera vez: solo la foto
		evs = diffJira(old, list, a.Alerts)
	}
	for i := range evs {
		evs[i].At = now.UnixMilli()
	}
	evs = append(evs, ments...) // las menciones traen la hora de su comentario
	for i := range evs {
		evs[i].ID = newID()
		evs[i].Account, evs[i].AccountName, evs[i].Color = a.ID, a.Name, a.Color
		if evs[i].URL == "" {
			evs[i].URL = a.Site + "/browse/" + evs[i].Key
		}
	}
	if len(evs) > 0 {
		j.events = append(append([]Event{}, evs...), j.events...)
		if len(j.events) > jiraMaxEvents {
			j.events = j.events[:jiraMaxEvents]
		}
		j.saveEventsLocked()
	}
	return evs, nil
}

// Poll recorre las cuentas de a una. Una que falla no frena a las demás.
func (j *Service) Poll(ctx context.Context) []Event {
	j.mu.Lock()
	accts := append([]Account{}, j.accounts...)
	j.mu.Unlock()
	var all []Event
	for _, a := range accts {
		evs, err := j.pollAccount(ctx, a)
		if err == nil {
			all = append(all, evs...)
		}
	}
	if len(all) > 0 && j.notify != nil {
		j.notify(all)
	}
	return all
}

var jiraKindText = map[string]string{"assigned": "Te asignaron", "status": "Cambió de estado", "removed": "Te la sacaron"}

func (e Event) Text() string {
	switch e.Kind {
	case "status":
		return fmt.Sprintf("%s · %s: %s → %s", e.Key, e.Summary, e.From, e.To)
	case "removed":
		return fmt.Sprintf("Te sacaron %s · %s", e.Key, e.Summary)
	case "mention":
		return fmt.Sprintf("%s te mencionó en %s · %s", e.From, e.Key, e.Summary)
	}
	return fmt.Sprintf("Te asignaron %s · %s", e.Key, e.Summary)
}

// ---------------------------------------------------------------- API de eventos

type EventsResp struct {
	Events []Event `json:"events"`
	Unseen int     `json:"unseen"`
}

func (j *Service) eventsView() EventsResp {
	j.mu.Lock()
	defer j.mu.Unlock()
	out := EventsResp{Events: append([]Event{}, j.events...)}
	for _, e := range j.events {
		if !e.Seen {
			out.Unseen++
		}
	}
	return out
}

// BoardView es lo que ve el celular: las tarjetas que el sondeo ya trajo, sin consultar a Jira cada vez.
type BoardView struct {
	Account string  `json:"account"`
	Name    string  `json:"name"`
	Color   string  `json:"color"`
	Site    string  `json:"site"`
	Issues  []Issue `json:"issues"`
	Fetched int64   `json:"fetchedAt"`
}
