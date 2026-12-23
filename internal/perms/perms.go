package perms

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"sync"
	"time"
)

// Permisos que se pueden resolver desde el celular. Claude manda un hook `PermissionRequest` cuando va a pedir permiso: el
// pedido queda abierto hasta que alguien decide (o pasa el plazo). Mientras tanto el diálogo de la terminal sigue ahí y se
// puede contestar desde cualquiera de los dos lados. Sin decisión se responde vacío, y claude sigue con su diálogo normal, así
// que nada queda colgado.
//
// Este paquete lleva la cuenta de los pedidos abiertos y convierte una decisión en la respuesta que espera el hook. No conoce
// HTTP, sesiones ni la pantalla: quien lo usa abre el pedido, espera y escribe la respuesta.

// Decisiones. «elsewhere» no la manda una persona: significa que claude ya siguió por otro lado.
const (
	Allow     = "allow"
	Deny      = "deny"
	Defer     = "defer"
	Elsewhere = "elsewhere"
)

// Result es lo que se decidió: la decisión y, si era una pregunta con opciones, las respuestas.
type Result struct {
	Decision string
	Answers  map[string]string // respuestas a una AskUserQuestion
	// Always: permitir y guardar en el proyecto la regla que propuso claude (sus permission_suggestions con destino
	// localSettings), así no vuelve a preguntar lo mismo. Es el «Siempre en este proyecto» del chat.
	Always bool
}

// Pending es un pedido abierto.
type Pending struct {
	ID      string         `json:"id"`
	SID     string         `json:"sid"`
	Tool    string         `json:"tool"`
	Input   map[string]any `json:"input"`
	Created float64        `json:"created"`
	// Project son las reglas que claude propone guardar en el proyecto; vacío si no propuso ninguna (entonces no se ofrece
	// «Siempre en este proyecto»).
	Project []json.RawMessage `json:"project,omitempty"`
	ch      chan Result
}

// Perms guarda los pedidos abiertos.
type Perms struct {
	mu sync.Mutex
	m  map[string]*Pending
}

func New() *Perms { return &Perms{m: map[string]*Pending{}} }

func newID() string {
	b := make([]byte, 4)
	rand.Read(b)
	return hex.EncodeToString(b)
}

// Open registra un pedido nuevo de la sesión sid. Hay que cerrarlo con Await.
func (p *Perms) Open(sid, tool string, input map[string]any, suggestions ...json.RawMessage) *Pending {
	x := &Pending{ID: newID(), SID: sid, Tool: tool, Input: input, Created: float64(time.Now().UnixNano()) / 1e9, ch: make(chan Result, 1),
		Project: ProjectRules(suggestions)}
	if x.Input == nil {
		x.Input = map[string]any{}
	}
	p.mu.Lock()
	p.m[x.ID] = x
	p.mu.Unlock()
	return x
}

// Await espera la decisión sobre x hasta que el cliente corte (dropped: contestaste en la terminal y claude canceló el hook)
// o pase wait (se devuelve Defer). Al volver el pedido ya no figura como abierto.
func (p *Perms) Await(ctx context.Context, x *Pending, wait time.Duration) (res Result, dropped bool) {
	select {
	case res = <-x.ch:
	case <-ctx.Done():
		dropped = true
	case <-time.After(wait):
		res.Decision = Defer
	}
	p.mu.Lock()
	delete(p.m, x.ID)
	p.mu.Unlock()
	return res, dropped
}

// List devuelve los pedidos abiertos.
func (p *Perms) List() []*Pending {
	p.mu.Lock()
	defer p.mu.Unlock()
	out := []*Pending{}
	for _, x := range p.m {
		out = append(out, x)
	}
	return out
}

// CountFor cuenta los pedidos abiertos de una sesión.
func (p *Perms) CountFor(sid string) int {
	p.mu.Lock()
	defer p.mu.Unlock()
	n := 0
	for _, x := range p.m {
		if x.SID == sid {
			n++
		}
	}
	return n
}

// KindFor dice qué espera esa sesión: "input" si claude le hace una pregunta (AskUserQuestion), "permission" si pide permiso
// para otra herramienta y "" si no hay nada pendiente. Si hay de las dos, gana la pregunta: es la que bloquea la conversación.
func (p *Perms) KindFor(sid string) string {
	p.mu.Lock()
	defer p.mu.Unlock()
	kind := ""
	for _, x := range p.m {
		if x.SID != sid {
			continue
		}
		if x.Tool == "AskUserQuestion" {
			return "input"
		}
		kind = "permission"
	}
	return kind
}

// Resolve entrega una decisión a quien espera. false si el pedido ya no está pendiente.
func (p *Perms) Resolve(id string, res Result) bool {
	p.mu.Lock()
	x := p.m[id]
	p.mu.Unlock()
	if x == nil {
		return false
	}
	select {
	case x.ch <- res:
		return true
	default:
		return false
	}
}

// Release cierra los pedidos de la sesión sid que ya no esperan a nadie porque claude siguió (se contestó en la PC o terminó el
// turno). Con PostToolUse (y su variante de falla) se cierra solo el de ESA herramienta con ESE comando, porque puede haber
// otros en paralelo; con cualquier otro evento se limpian todos los de la sesión.
func (p *Perms) Release(sid, event, tool string, input map[string]any) {
	one := event == "PostToolUse" || event == "PostToolUseFailure"
	same := func(x map[string]any) string {
		c := map[string]any{}
		for k, v := range x {
			if k != "answers" { // el input de una pregunta respondida trae "answers"
				c[k] = v
			}
		}
		b, _ := json.Marshal(c)
		return string(b)
	}
	for _, x := range p.List() {
		if x.SID != sid || (one && !(x.Tool == tool && same(x.Input) == same(input))) {
			continue
		}
		p.Resolve(x.ID, Result{Decision: Elsewhere})
	}
}

// HookDecision convierte lo decidido en la respuesta que espera el hook de claude. ok es false cuando no hay nada que
// contestar (Defer, Elsewhere, una pregunta sin respuestas): entonces se responde vacío y claude sigue con su diálogo.
func HookDecision(tool string, input map[string]any, project []json.RawMessage, res Result) (decision map[string]any, ok bool) {
	switch {
	case res.Decision == Deny:
		return map[string]any{"behavior": "deny", "message": "Denegado desde el celular"}, true
	case res.Decision == Allow && tool == "AskUserQuestion":
		if len(res.Answers) == 0 {
			return nil, false
		}
		// La respuesta a una pregunta con opciones viaja en updatedInput.answers: claude la muestra como
		// "User answered Claude's questions" y sigue, sin mostrar el diálogo.
		upd := map[string]any{}
		for k, v := range input {
			upd[k] = v
		}
		upd["answers"] = res.Answers
		return map[string]any{"behavior": "allow", "updatedInput": upd}, true
	case res.Decision == Allow && res.Always && len(project) > 0:
		return map[string]any{"behavior": "allow", "updatedPermissions": project}, true
	case res.Decision == Allow:
		return map[string]any{"behavior": "allow"}, true
	}
	return nil, false
}

// ProjectRules se queda con las sugerencias de claude que agregan una regla en la configuración local del proyecto
// (.claude/settings.local.json): son las que corresponden a «Siempre en este proyecto». Las de la sesión o del usuario no.
func ProjectRules(suggestions []json.RawMessage) []json.RawMessage {
	var out []json.RawMessage
	for _, x := range suggestions {
		var m struct {
			Type        string `json:"type"`
			Destination string `json:"destination"`
		}
		if json.Unmarshal(x, &m) == nil && m.Destination == "localSettings" && m.Type == "addRules" {
			out = append(out, x)
		}
	}
	return out
}
