package transcript

import (
	"bufio"
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// Lectura de las conversaciones que Claude Code guarda en disco, una por sesión:
//
//	<cuenta>/projects/<carpeta codificada>/<session_id>.jsonl
//
// una línea por mensaje. Este paquete solo lee: interpreta cada línea como un mensaje de chat, trae el final de la
// conversación, lista las anteriores de una carpeta y mira el estado de la caché de prompt. No sabe de sesiones, terminales ni
// HTTP; quien lo usa decide de qué cuenta y carpeta leer.

// HistoryItems son los mensajes que se mandan al abrir una conversación (los más recientes).
const HistoryItems = 300

var (
	nonAlnumRe = regexp.MustCompile(`[^a-zA-Z0-9]`)
	chatIDRe   = regexp.MustCompile(`^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`)
)

// ValidChatID dice si un texto tiene la forma del id de una conversación (un UUID en minúscula).
func ValidChatID(id string) bool { return chatIDRe.MatchString(id) }

// ProjectDir es la carpeta donde una cuenta guarda las conversaciones de una carpeta de trabajo: el camino, con todo lo que
// no es letra ni número reemplazado por guiones.
func ProjectDir(configDir, cwd string) string {
	return filepath.Join(configDir, "projects", nonAlnumRe.ReplaceAllString(cwd, "-"))
}

type Chat struct {
	ID    string `json:"id"`
	Title string `json:"title"`
	At    int64  `json:"at"` // última modificación, unix
}

// Item es un mensaje de la conversación tal como lo muestra el chat del celular.
type Item struct {
	ID   string `json:"id"`
	Role string `json:"role"` // user | assistant | tool
	Name string `json:"name,omitempty"`
	Text string `json:"text"`
}

var commandRe = regexp.MustCompile(`(?s)<command-name>(.*?)</command-name>`)

// Path es el archivo de una conversación de una cuenta, en la carpeta de trabajo cwd.
func Path(configDir, cwd, conv string) string {
	return filepath.Join(configDir, "projects", nonAlnumRe.ReplaceAllString(strings.TrimRight(cwd, `/\`), "-"), conv+".jsonl")
}

// toolSummary: una línea legible de lo que hizo la herramienta, sin volcar todo su contenido.
func toolSummary(in map[string]any) string {
	for _, k := range []string{"command", "file_path", "pattern", "url", "query", "description", "prompt"} {
		if v, ok := in[k].(string); ok && strings.TrimSpace(v) != "" {
			v = strings.Join(strings.Fields(v), " ")
			if r := []rune(v); len(r) > 140 {
				return string(r[:140]) + "…"
			}
			return v
		}
	}
	return ""
}

// pastedRe: Claude Code guarda los textos largos (pegados o dictados) envueltos en <pasted_content id="…">…</pasted_content>.
// Si no se saca el envoltorio, el mensaje parece una etiqueta interna y se descarta, y el celular lo da por no enviado.
var pastedRe = regexp.MustCompile(`</?pasted_content[^>]*>`)

func unwrapPasted(t string) string {
	if strings.Contains(t, "<pasted_content") {
		t = pastedRe.ReplaceAllString(t, "")
	}
	return strings.TrimSpace(t)
}

// ParseLine convierte una línea del .jsonl en 0..n mensajes del chat.
// ParseLine interpreta una línea del archivo. Una línea puede traer varios mensajes (texto y herramientas) o ninguno.
func ParseLine(line []byte) []Item {
	var e struct {
		Type        string `json:"type"`
		UUID        string `json:"uuid"`
		IsSidechain bool   `json:"isSidechain"`
		IsMeta      bool   `json:"isMeta"`
		// Lo que se manda mientras Claude trabaja no queda como un «user» sino como un adjunto «queued_command».
		Attachment struct {
			Type   string `json:"type"`
			Prompt string `json:"prompt"`
		} `json:"attachment"`
		Message struct {
			Content json.RawMessage `json:"content"`
		} `json:"message"`
	}
	if json.Unmarshal(line, &e) != nil || e.IsSidechain || e.IsMeta {
		return nil // subagentes y mensajes internos no se muestran
	}
	if e.Type == "attachment" && e.Attachment.Type == "queued_command" {
		if text := unwrapPasted(e.Attachment.Prompt); text != "" && !strings.HasPrefix(text, "<") {
			return []Item{{ID: e.UUID, Role: "user", Text: text}}
		}
		return nil
	}
	if e.Type != "user" && e.Type != "assistant" {
		return nil
	}
	var parts []struct {
		Type  string         `json:"type"`
		Text  string         `json:"text"`
		Name  string         `json:"name"`
		Input map[string]any `json:"input"`
	}
	var plain string
	if json.Unmarshal(e.Message.Content, &plain) == nil {
		parts = append(parts, struct {
			Type  string         `json:"type"`
			Text  string         `json:"text"`
			Name  string         `json:"name"`
			Input map[string]any `json:"input"`
		}{Type: "text", Text: plain})
	} else {
		json.Unmarshal(e.Message.Content, &parts)
	}
	var items []Item
	if e.Type == "user" {
		for _, p := range parts {
			text := unwrapPasted(p.Text)
			if p.Type != "text" || text == "" || strings.HasPrefix(text, "<local-command") || strings.HasPrefix(text, "<system-reminder") || strings.HasPrefix(text, "Caveat:") {
				continue
			}
			if m := commandRe.FindStringSubmatch(text); m != nil { // un /comando que escribiste
				items = append(items, Item{ID: e.UUID, Role: "user", Text: strings.TrimSpace(m[1])})
			} else if !strings.HasPrefix(text, "<") {
				items = append(items, Item{ID: e.UUID, Role: "user", Text: text})
			}
		}
		return items
	}
	for i, p := range parts {
		id := e.UUID + ":" + strconv.Itoa(i)
		switch {
		case p.Type == "text" && strings.TrimSpace(p.Text) != "":
			items = append(items, Item{ID: id, Role: "assistant", Text: p.Text})
		case p.Type == "tool_use":
			name := p.Name
			if name == "" {
				name = "herramienta"
			}
			items = append(items, Item{ID: id, Role: "tool", Name: name, Text: toolSummary(p.Input)})
		}
	}
	return items
}

// ReadHistory trae los últimos HistoryItems mensajes y el tamaño del archivo, desde donde sigue leyendo quien lo acompaña.
func ReadHistory(path string) ([]Item, int64) {
	f, err := os.Open(path)
	if err != nil {
		return nil, 0
	}
	defer f.Close()
	st, err := f.Stat()
	if err != nil {
		return nil, 0
	}
	size := st.Size()
	// Una conversación puede pesar decenas de MB y solo hacen falta los últimos mensajes: se lee de atrás para adelante en
	// bloques cada vez más grandes hasta juntar los que se mandan. Cada línea se interpreta sola, así que no hace falta
	// el principio para entender el final.
	for chunk := int64(512 << 10); ; chunk *= 4 {
		off := size - chunk
		if off < 0 {
			off = 0
		}
		buf := make([]byte, size-off)
		n, _ := f.ReadAt(buf, off)
		buf = buf[:n]
		if off > 0 { // la primera línea del bloque puede venir cortada: se descarta
			if i := bytes.IndexByte(buf, '\n'); i >= 0 {
				buf = buf[i+1:]
			} else {
				buf = nil
			}
		}
		var items []Item
		for _, l := range bytes.Split(buf, []byte("\n")) {
			items = append(items, ParseLine(l)...)
		}
		if len(items) >= HistoryItems || off == 0 {
			if len(items) > HistoryItems {
				items = items[len(items)-HistoryItems:]
			}
			return items, size
		}
	}
}

// LastText: último mensaje con texto (tuyo o de claude), para la lista de sesiones. Se lee solo el
// final del archivo: las conversaciones pueden pesar varios MB.
func LastText(path string, max int) string {
	f, err := os.Open(path)
	if err != nil {
		return ""
	}
	defer f.Close()
	st, err := f.Stat()
	if err != nil {
		return ""
	}
	off := st.Size() - 150_000
	if off < 0 {
		off = 0
	}
	buf := make([]byte, st.Size()-off)
	n, _ := f.ReadAt(buf, off)
	lines := bytes.Split(buf[:n], []byte("\n"))
	for i := len(lines) - 1; i >= 0; i-- {
		items := ParseLine(lines[i])
		for j := len(items) - 1; j >= 0; j-- {
			if (items[j].Role == "user" || items[j].Role == "assistant") && items[j].Text != "" {
				t := strings.Join(strings.Fields(items[j].Text), " ")
				if r := []rune(t); len(r) > max {
					return string(r[:max]) + "…"
				}
				return t
			}
		}
	}
	return ""
}

// FirstPrompt devuelve el primer mensaje escrito por la persona en una conversación de claude
// (el .jsonl que guarda la cuenta), recortado. Lee solo el principio del archivo y descarta los
// mensajes que arma claude solo (etiquetas <command-…>, avisos del sistema).
func FirstPrompt(path string) string {
	f, err := os.Open(path)
	if err != nil {
		return ""
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	sc.Buffer(make([]byte, 0, 64*1024), 1<<20)
	for i := 0; i < 80 && sc.Scan(); i++ {
		var l struct {
			Type    string `json:"type"`
			Message struct {
				Content json.RawMessage `json:"content"`
			} `json:"message"`
		}
		if json.Unmarshal(sc.Bytes(), &l) != nil || l.Type != "user" {
			continue
		}
		text := ""
		var s string
		if json.Unmarshal(l.Message.Content, &s) == nil {
			text = s
		} else {
			var parts []struct{ Type, Text string }
			if json.Unmarshal(l.Message.Content, &parts) == nil {
				for _, p := range parts {
					if p.Type == "text" {
						text = p.Text
						break
					}
				}
			}
		}
		text = strings.Join(strings.Fields(text), " ")
		if text == "" || strings.HasPrefix(text, "<") || strings.HasPrefix(text, "Caveat:") {
			continue
		}
		if r := []rune(text); len(r) > 110 {
			text = string(r[:110]) + "…"
		}
		return text
	}
	return ""
}

// Scan devuelve las conversaciones de una carpeta de trabajo, las más recientes primero y sin título: solo mira los archivos
// (nombre y fecha). Leer el título abre cada conversación, así que se pide aparte (ver Title) y solo de las que se muestran.
func Scan(configDir, cwd string) []Chat {
	dir := ProjectDir(configDir, cwd)
	files, _ := filepath.Glob(filepath.Join(dir, "*.jsonl"))
	list := []Chat{}
	for _, f := range files {
		id := strings.TrimSuffix(filepath.Base(f), ".jsonl")
		st, err := os.Stat(f)
		if !ValidChatID(id) || err != nil || st.Size() == 0 {
			continue
		}
		list = append(list, Chat{ID: id, At: st.ModTime().Unix()})
	}
	sort.Slice(list, func(i, j int) bool { return list[i].At > list[j].At })
	return list
}

// Title es el título de una conversación: su primer mensaje.
func Title(configDir, cwd, id string) string {
	return FirstPrompt(Path(configDir, cwd, id))
}

// List devuelve las conversaciones previas de una carpeta de trabajo, las más recientes primero (hasta limit), con el título
// sacado de su primer mensaje. Sale de <cuenta>/projects/<carpeta codificada>/*.jsonl.
func List(configDir, cwd string, limit int) []Chat {
	list := Scan(configDir, cwd)
	if len(list) > limit {
		list = list[:limit]
	}
	for i := range list {
		list[i].Title = Title(configDir, cwd, list[i].ID)
	}
	return list
}

// LatestAt: fecha (unix) de la conversación más reciente de una carpeta de proyecto, o 0.
func LatestAt(dir string) float64 {
	files, _ := filepath.Glob(filepath.Join(dir, "*.jsonl"))
	var best float64
	for _, f := range files {
		if st, err := os.Stat(f); err == nil && float64(st.ModTime().Unix()) > best {
			best = float64(st.ModTime().Unix())
		}
	}
	return best
}

// Missing dice si es seguro que una cuenta no tiene la conversación conv en ninguna carpeta de trabajo. Claude le da id a
// una sesión apenas arranca, pero escribe el archivo recién con el primer mensaje: una sesión abierta y cerrada sin escribir
// nada tiene id y no tiene conversación, y `claude --resume` con ese id falla («No conversation found»). Busca en todas las
// carpetas de proyecto, no solo en la de cwd, y ante cualquier duda (sin carpeta de configuración, sin projects/, id raro)
// contesta false: perder el contexto de una conversación que sí existe es peor que un resume que falla.
func Missing(configDir, conv string) bool {
	if configDir == "" || !ValidChatID(conv) {
		return false
	}
	projects := filepath.Join(configDir, "projects")
	if st, err := os.Stat(projects); err != nil || !st.IsDir() {
		return false
	}
	found, err := filepath.Glob(filepath.Join(projects, "*", conv+".jsonl"))
	return err == nil && len(found) == 0
}
