// Package activity sigue lo que hace una sesión de Claude a partir de los eventos (hooks) que Claude Code manda: en qué estado
// está, qué subagentes tiene corriendo y cuánto hace que se mueve. Es una máquina de estados sin candado, sin HTTP y sin saber de
// sesiones: quien la contiene la protege.
package activity

import (
	"fmt"
	"sort"
	"strings"
	"time"
)

// maxAgentAge: un subagente que lleva más que esto sin avisar que terminó se da por perdido (el hook de fin no llegó).
const maxAgentAge = 3 * time.Hour

// maxBgAge: un comando en segundo plano que lleva más que esto sin avisar que terminó se da por perdido.
const maxBgAge = 3 * time.Hour

// pingEvery: cada cuánto, como mucho, se despierta a las ventanas por algo que no cambió el estado visible.
const pingEvery = 5 * time.Second

// Estados de una sesión.
const (
	Idle      = "idle"
	Working   = "working"
	Done      = "done"
	Attention = "attention"
	Error     = "error"
	Ended     = "ended"
	Shell     = "shell"
)

// Event es lo que importa de un evento de Claude Code.
type Event struct {
	Name             string // hook_event_name
	Message          string
	NotificationType string
	AgentID          string
	AgentType        string
	// BackgroundID, BackgroundDesc: la herramienta que acaba de correr dejó un comando andando en segundo plano
	// (tool_response.backgroundTaskId). Sobrevive al fin del turno: Claude avisa cuando termina con un mensaje
	// <task-notification> que llega como un UserPromptSubmit.
	BackgroundID   string
	BackgroundDesc string
	// TargetID: la herramienta cortó un comando en segundo plano (KillShell, TaskStop).
	TargetID string
	// Prompt: el texto del UserPromptSubmit; solo importa para reconocer el aviso de fin de un comando.
	Prompt string
}

// Effect es lo que hay que hacer afuera tras aplicar un evento.
type Effect struct {
	AlertKind string // "" si no hay nada que avisar: done | error | attention
	AlertText string
	// Quiet: nada visible cambió. Un PostToolUse llega después de CADA herramienta y casi nunca cambia nada; despertar a todas las
	// ventanas por cada uno les hace pedir el estado y rehacer la pantalla decenas de veces por minuto. Solo se avisa cuando cambió
	// el estado, o como mucho cada 5 s por sesión (el celular lee `activeAt` para ordenar por movimiento).
	Quiet bool
}

type agentRun struct {
	typ   string
	since time.Time
}

type bgRun struct {
	desc  string
	since time.Time
}

// BgView es lo que ven la PC y el celular de un comando en segundo plano.
type BgView struct {
	ID    string `json:"id"`
	Desc  string `json:"desc,omitempty"`
	Since int64  `json:"since"` // milisegundos Unix
}

// TaskDone lee el aviso que manda Claude Code cuando un comando en segundo plano termina
// («<task-notification><task-id>…</task-id>…»). Devuelve el id, o "" si el texto no es ese aviso.
func TaskDone(prompt string) string {
	if !strings.Contains(prompt, "<task-notification>") {
		return ""
	}
	const open, close = "<task-id>", "</task-id>"
	i := strings.Index(prompt, open)
	if i < 0 {
		return ""
	}
	rest := prompt[i+len(open):]
	j := strings.Index(rest, close)
	if j < 0 {
		return ""
	}
	return strings.TrimSpace(rest[:j])
}

// AgentView es lo que ven la PC y el celular de un subagente.
type AgentView struct {
	ID    string `json:"id"`
	Type  string `json:"type,omitempty"`
	Since int64  `json:"since"` // milisegundos Unix
}

// Tracker lleva el estado de una sesión. El valor cero sirve.
type Tracker struct {
	State, Detail string
	active        time.Time           // último evento de claude: distingue lo que se usa hoy de lo que quedó dormido
	lastOut       time.Time           // última vez que la terminal escribió algo: la señal real de que la sesión se mueve
	outPing       time.Time           // último aviso a las ventanas por salida de la terminal
	lastPing      time.Time           // último aviso a las ventanas por un evento que no cambió nada
	agents        map[string]agentRun // subagentes en marcha; mueren con el proceso claude de la sesión
	bg            map[string]bgRun    // comandos en segundo plano; sobreviven al turno y mueren con el proceso claude
}

// Set cambia el estado a mano (arranque, fin del proceso, permiso rechazado en la terminal).
func (t *Tracker) Set(state, detail string) { t.State, t.Detail = state, detail }

// Apply aplica un evento de Claude y dice qué hay que avisar.
func (t *Tracker) Apply(ev Event, now time.Time) Effect {
	t.active = now
	prevState, prevDetail := t.State, t.Detail
	agentsChanged := false
	bgChanged := false
	switch ev.Name {
	case "PostToolUse":
		if ev.BackgroundID != "" {
			if t.bg == nil {
				t.bg = map[string]bgRun{}
			}
			t.bg[ev.BackgroundID] = bgRun{desc: ev.BackgroundDesc, since: now}
			bgChanged = true
		}
		if _, ok := t.bg[ev.TargetID]; ok && ev.TargetID != "" {
			delete(t.bg, ev.TargetID)
			bgChanged = true
		}
	case "UserPromptSubmit":
		if id := TaskDone(ev.Prompt); id != "" {
			if _, ok := t.bg[id]; ok {
				delete(t.bg, id)
				bgChanged = true
			}
		}
	}
	switch ev.Name {
	case "SubagentStart":
		if t.agents == nil {
			t.agents = map[string]agentRun{}
		}
		id := ev.AgentID
		if id == "" { // sin id no se puede emparejar con su fin: se numera para que al menos cuente
			id = fmt.Sprintf("sin-id-%d", now.UnixNano())
		}
		t.agents[id] = agentRun{typ: ev.AgentType, since: now}
		agentsChanged = true
	case "SubagentStop":
		if _, ok := t.agents[ev.AgentID]; ok {
			delete(t.agents, ev.AgentID)
			agentsChanged = true
		} else if ev.AgentID == "" { // sin id: se saca el más viejo del mismo tipo
			oldest, at := "", now
			for id, a := range t.agents {
				if a.typ == ev.AgentType && a.since.Before(at) {
					oldest, at = id, a.since
				}
			}
			if oldest != "" {
				delete(t.agents, oldest)
				agentsChanged = true
			}
		}
	}
	var eff Effect
	switch ev.Name {
	case "SessionStart":
		t.Set(Idle, "lista")
	case "UserPromptSubmit":
		t.Set(Working, "trabajando…")
	case "PostToolUse", "PostToolUseFailure":
		// Si estaba esperando un permiso y siguió, ya no espera.
		if t.State == Attention {
			t.Set(Working, "trabajando…")
		}
	case "Stop":
		t.Set(Done, "terminó")
		eff.AlertKind = "done"
		agentsChanged = agentsChanged || len(t.agents) > 0
		t.agents = nil // el turno terminó: lo que quedara anotado ya no corre
	case "StopFailure":
		t.Set(Error, "falló (error de API)")
		eff.AlertKind = "error"
	case "Notification":
		// "waiting for your input" llega un minuto después de terminar: no hay nada que atender.
		if ev.NotificationType != "idle_prompt" && !strings.Contains(strings.ToLower(ev.Message), "waiting for your input") {
			t.Set(Attention, ev.Message)
			eff.AlertKind, eff.AlertText = "attention", ev.Message
		}
	case "SessionEnd":
		t.Set(Ended, "claude cerrado")
		agentsChanged = agentsChanged || len(t.agents) > 0
		t.agents = nil
		bgChanged = bgChanged || len(t.bg) > 0
		t.bg = nil
	}
	eff.Quiet = !agentsChanged && !bgChanged && t.State == prevState && t.Detail == prevDetail && now.Sub(t.lastPing) < pingEvery
	if !eff.Quiet {
		t.lastPing = now
	}
	return eff
}

// Output anota que la terminal escribió algo y dice si hay que despertar a las ventanas. Mientras claude trabaja, las ventanas
// necesitan enterarse de que la terminal sigue escribiendo para no dar la sesión por trabada: se les avisa como mucho cada 5 s,
// igual que con los eventos de herramientas.
func (t *Tracker) Output(now time.Time) (ping bool) {
	t.lastOut = now
	ping = t.State == Working && now.Sub(t.outPing) >= pingEvery
	if ping {
		t.outPing = now
	}
	return ping
}

// SetMarks fija a mano el último evento y la última salida. Solo para pruebas del tiempo de inactividad.
func (t *Tracker) SetMarks(active, lastOut time.Time) { t.active, t.lastOut = active, lastOut }

// Snapshot es lo que se muestra de la actividad de una sesión.
type Snapshot struct {
	State, Detail string
	// ActiveAt: milisegundos Unix del último evento de claude (0 si todavía no hubo desde que arrancó el servidor).
	ActiveAt int64
	// IdleMs: cuánto hace que la sesión no se mueve (el último evento de claude o la última salida de la terminal, lo más
	// reciente). Es relativo al momento de la respuesta, así que no depende de que el reloj del cliente coincida con el del
	// servidor. Nil si todavía no hubo movimiento desde que arrancó.
	IdleMs *int64
	Agents []AgentView // los subagentes que claude tiene corriendo ahora mismo, el más viejo primero
	// Background: los comandos que claude dejó corriendo en segundo plano. La sesión puede verse quieta (terminó su turno)
	// y aun así estar midiendo o compilando algo.
	Background []BgView
}

// Snapshot arma la vista de ahora. Descarta de paso los subagentes que llevan demasiado sin avisar su fin.
func (t *Tracker) Snapshot(now time.Time) Snapshot {
	v := Snapshot{State: t.State, Detail: t.Detail}
	if !t.active.IsZero() {
		v.ActiveAt = t.active.UnixMilli()
	}
	if last := t.lastOut; last.After(t.active) || !t.active.IsZero() {
		if t.active.After(last) {
			last = t.active
		}
		if !last.IsZero() {
			idle := now.Sub(last).Milliseconds()
			v.IdleMs = &idle
		}
	}
	for id, a := range t.agents {
		if now.Sub(a.since) > maxAgentAge {
			delete(t.agents, id)
			continue
		}
		v.Agents = append(v.Agents, AgentView{ID: id, Type: a.typ, Since: a.since.UnixMilli()})
	}
	for id, b := range t.bg {
		if now.Sub(b.since) > maxBgAge {
			delete(t.bg, id)
			continue
		}
		v.Background = append(v.Background, BgView{ID: id, Desc: b.desc, Since: b.since.UnixMilli()})
	}
	sort.Slice(v.Background, func(i, j int) bool {
		if v.Background[i].Since != v.Background[j].Since {
			return v.Background[i].Since < v.Background[j].Since
		}
		return v.Background[i].ID < v.Background[j].ID
	})
	// Con la misma marca de tiempo (dos agentes lanzados en el mismo milisegundo) se desempata por id, para que el orden no cambie entre pedidos.
	sort.Slice(v.Agents, func(i, j int) bool {
		if v.Agents[i].Since != v.Agents[j].Since {
			return v.Agents[i].Since < v.Agents[j].Since
		}
		return v.Agents[i].ID < v.Agents[j].ID
	})
	return v
}
