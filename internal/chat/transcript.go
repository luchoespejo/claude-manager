package chat

import (
	"bufio"
	"bytes"
	"encoding/json"
	"os"
	"strings"
)

// Al pasar una sesión al chat, lo que ya se habló en la terminal tiene que verse. claude no lo vuelve a mandar al retomar con
// --resume, pero está en su transcript (~/.claude/projects/<carpeta>/<id>.jsonl): acá se convierte a los mismos eventos que
// manda el stream, así la pantalla lo muestra con el mismo código. Portado de internal/consola del IDE.

// maxLine es el tope de una línea del transcript (un resultado de herramienta grande puede ocupar varios MB).
const maxLine = 32 << 20

type line struct {
	Type        string `json:"type"`
	IsMeta      bool   `json:"isMeta"`
	IsSidechain bool   `json:"isSidechain"`
	Message     struct {
		ID      string          `json:"id"`
		Role    string          `json:"role"`
		Content json.RawMessage `json:"content"`
	} `json:"message"`
}

// History lee el transcript y devuelve sus últimos max eventos, numerados desde 1: lo escrito por la persona (prompt), las
// respuestas (asistente, con sus herramientas) y los resultados de herramientas (user). Se saltean los mensajes internos de
// claude (isMeta, comandos locales como /clear) y los de subagentes (isSidechain). Un archivo que no existe no es un error: la
// conversación todavía no empezó.
func History(path string, max int) ([]Event, error) {
	f, err := os.Open(path)
	if os.IsNotExist(err) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	defer f.Close()
	r := bufio.NewReaderSize(f, 1<<16)
	var evs []Event
	add := func(e Event) {
		evs = append(evs, e)
		if len(evs) > 2*max { // se recorta de a tandas: copiar en cada evento sería cuadrático en un transcript largo
			evs = append([]Event(nil), evs[len(evs)-max:]...)
		}
	}
	// claude escribe cada bloque de una respuesta en su propia línea con el mismo message.id: se juntan en un solo mensaje.
	var asis struct {
		id     string
		blocks []json.RawMessage
	}
	closeAssistant := func() {
		if len(asis.blocks) > 0 {
			add(event("asistente", map[string]any{"message": map[string]any{"role": "assistant", "content": asis.blocks}}))
		}
		asis.id, asis.blocks = "", nil
	}
	for {
		b, err := r.ReadBytes('\n')
		if err != nil {
			break // EOF o una línea que claude está escribiendo: se verá la próxima vez
		}
		if len(b) > maxLine {
			continue
		}
		var l line
		if json.Unmarshal(bytes.TrimSpace(b), &l) != nil || l.IsSidechain || l.IsMeta {
			continue
		}
		switch l.Type {
		case "assistant":
			var blocks []json.RawMessage
			if json.Unmarshal(l.Message.Content, &blocks) != nil {
				continue
			}
			if asis.id != "" && asis.id != l.Message.ID {
				closeAssistant()
			}
			asis.id = l.Message.ID
			asis.blocks = append(asis.blocks, blocks...)
		case "user":
			closeAssistant()
			for _, e := range fromUser(l.Message.Content) {
				add(e)
			}
		}
	}
	closeAssistant()
	if len(evs) > max {
		evs = evs[len(evs)-max:]
	}
	for i := range evs {
		evs[i].Seq = uint64(i + 1)
	}
	return evs, nil
}

// fromUser convierte un mensaje «user» del transcript: texto escrito por la persona → prompt; resultados de herramientas → el
// mismo evento «user» que manda claude en el stream.
func fromUser(content json.RawMessage) []Event {
	var text string
	if json.Unmarshal(content, &text) == nil {
		if isLocalCommand(text) {
			return nil
		}
		return []Event{event("prompt", map[string]any{"type": "prompt", "texto": text})}
	}
	var blocks []struct {
		Type string `json:"type"`
		Text string `json:"text"`
	}
	if json.Unmarshal(content, &blocks) != nil {
		return nil
	}
	var texts []string
	results := false
	images := 0
	for _, b := range blocks {
		switch b.Type {
		case "text":
			texts = append(texts, b.Text)
		case "tool_result":
			results = true
		case "image":
			images++
		}
	}
	var out []Event
	if results {
		out = append(out, event("user", map[string]any{"type": "user", "message": map[string]any{"role": "user", "content": content}}))
	}
	if t := strings.Join(texts, "\n"); (t != "" || images > 0) && !isLocalCommand(t) {
		pr := map[string]any{"type": "prompt", "texto": t}
		if images > 0 && !results {
			// Del transcript no se sabe qué archivo era (la imagen va adentro): la pantalla muestra «Imagen» sin miniatura.
			pr["imagenes"] = make([]string, images)
		}
		out = append(out, event("prompt", pr))
	}
	return out
}

// isLocalCommand reconoce lo que claude guarda de un comando como /clear o /model: no es algo que haya escrito la persona.
func isLocalCommand(t string) bool {
	t = strings.TrimSpace(t)
	return strings.HasPrefix(t, "<command-") || strings.HasPrefix(t, "<local-command-")
}

func event(kind string, v any) Event {
	b, _ := json.Marshal(v)
	return Event{Kind: kind, Data: b}
}
