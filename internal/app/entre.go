package app

import (
	"crypto/hmac"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/orch"
)

// Entre sesiones: cada sesión de Claude recibe un servidor MCP propio (/mcp/s/<sesión>) con tres herramientas para ver las
// demás sesiones, leer lo que muestran y mandarles un mensaje. Sin esto, pasar información de una sesión a otra era copiar y
// pegar a mano.
//
// Qué lo hace seguro:
//   - Es de este equipo y de claude: /mcp/ nunca está en la lista del acceso remoto, y cada sesión tiene su propia clave, derivada
//     de la de la app y del id (lo que queda escrito en su archivo no sirve para otra cosa).
//   - Mirar no cambia nada, así que `sesiones` y `leer` van permitidas. Mandar sí: `enviar` no está en --allowedTools y por eso
//     pasa por el permiso de siempre, que le llega a la persona (en la PC o en el celular). Una sesión no puede empujar texto a otra
//     sin que alguien lo apruebe.
//   - El mensaje llega marcado con la sesión de origen, para que quien lo recibe sepa que no lo escribió la persona.

const (
	entreServer   = "sesiones"
	entreMaxLines = 300  // tope de líneas que devuelve `leer`
	entreDefLines = 60   // si no se pide cantidad
	entreMaxText  = 8000 // tope de caracteres de un mensaje
)

// entreAllowed son las herramientas que no piden permiso: solo leen.
var entreAllowed = []string{"mcp__" + entreServer + "__sesiones", "mcp__" + entreServer + "__leer"}

var entreTools = []map[string]any{
	{"name": "sesiones", "description": "Lista las sesiones abiertas en Claude Manager: id, nombre, workspace, carpeta, estado " +
		"(working, waiting, idle) y si es la tuya (yo). Sirve para saber con quién podés hablar.",
		"inputSchema": map[string]any{"type": "object", "properties": map[string]any{}}},
	{"name": "leer", "description": "Devuelve lo que se ve ahora en la terminal de otra sesión (sus últimas líneas). No cambia nada.",
		"inputSchema": map[string]any{"type": "object", "properties": map[string]any{
			"id":     map[string]any{"type": "string", "description": "id de la sesión (sale de `sesiones`)"},
			"lineas": map[string]any{"type": "integer", "description": fmt.Sprintf("cuántas líneas del final (por defecto %d, máximo %d)", entreDefLines, entreMaxLines)},
		}, "required": []string{"id"}}},
	{"name": "enviar", "description": "Le manda un mensaje a otra sesión de Claude, como si la persona lo escribiera en su terminal. " +
		"Llega marcado con tu nombre. Pide permiso a la persona. Escribí el mensaje completo: la otra sesión no ve esta conversación.",
		"inputSchema": map[string]any{"type": "object", "properties": map[string]any{
			"id":      map[string]any{"type": "string", "description": "id de la sesión que lo recibe (sale de `sesiones`)"},
			"mensaje": map[string]any{"type": "string", "description": "el texto a enviar"},
		}, "required": []string{"id", "mensaje"}}},
}

// entreTok es la clave de la sesión id para su servidor MCP.
func (a *App) entreTok(id string) string {
	h := hmac.New(sha256.New, []byte(a.Token))
	h.Write([]byte("s:" + id))
	return hex.EncodeToString(h.Sum(nil))
}

// entreAuthOK valida un pedido a /mcp/s/<id> con la clave de esa sesión.
func (a *App) entreAuthOK(r *http.Request) bool {
	id := strings.TrimPrefix(r.URL.Path, "/mcp/s/")
	got := strings.TrimPrefix(r.Header.Get("Authorization"), "Bearer ")
	return id != "" && got != "" && subtle.ConstantTimeCompare([]byte(got), []byte(a.entreTok(id))) == 1
}

// entreFile escribe el archivo de MCP de la sesión (va en --mcp-config) y devuelve su ruta. Queda en el runtime con permisos 600.
func (a *App) entreFile(id string) (string, error) {
	dir := filepath.Join(a.Runtime, "entre")
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return "", err
	}
	cfg := map[string]any{"mcpServers": map[string]any{entreServer: map[string]any{
		"type": "http", "url": fmt.Sprintf("http://127.0.0.1:%d/mcp/s/%s", a.Port, id),
		"headers": map[string]string{"Authorization": "Bearer " + a.entreTok(id)}}}}
	b, _ := json.Marshal(cfg)
	path := filepath.Join(dir, "ses-"+id+".mcp.json")
	return path, os.WriteFile(path, b, 0o600)
}

// apiEntreMCP atiende el JSON-RPC de claude. El protocolo es el mismo que el del orquestador (orch.RPCReq).
func (a *App) apiEntreMCP(w http.ResponseWriter, r *http.Request) {
	var req orch.RPCReq
	if readJSON(r, &req) != nil {
		http.Error(w, "json inválido", http.StatusBadRequest)
		return
	}
	resp := a.entreRPC(r.PathValue("id"), req)
	if resp == nil { // notificación: sin respuesta
		w.WriteHeader(http.StatusAccepted)
		return
	}
	writeJSON(w, resp)
}

func (a *App) entreRPC(self string, req orch.RPCReq) map[string]any {
	if len(req.ID) == 0 {
		return nil
	}
	reply := func(result any) map[string]any {
		return map[string]any{"jsonrpc": "2.0", "id": req.ID, "result": result}
	}
	switch req.Method {
	case "initialize":
		var p struct {
			ProtocolVersion string `json:"protocolVersion"`
		}
		json.Unmarshal(req.Params, &p)
		if p.ProtocolVersion == "" {
			p.ProtocolVersion = "2025-03-26"
		}
		return reply(map[string]any{"protocolVersion": p.ProtocolVersion, "capabilities": map[string]any{"tools": map[string]any{}},
			"serverInfo": map[string]any{"name": entreServer, "version": "1"}})
	case "ping":
		return reply(map[string]any{})
	case "tools/list":
		return reply(map[string]any{"tools": entreTools})
	case "tools/call":
		var p struct {
			Name string         `json:"name"`
			Args map[string]any `json:"arguments"`
		}
		json.Unmarshal(req.Params, &p)
		text, isErr := a.entreCall(self, p.Name, p.Args)
		return reply(map[string]any{"content": []any{map[string]any{"type": "text", "text": clip(text, 16000)}}, "isError": isErr})
	}
	return map[string]any{"jsonrpc": "2.0", "id": req.ID, "error": map[string]any{"code": -32601, "message": "método desconocido"}}
}

func (a *App) entreCall(self, name string, args map[string]any) (string, bool) {
	switch name {
	case "sesiones":
		return a.entreList(self), false
	case "leer":
		id, _ := args["id"].(string)
		n := entreDefLines
		if f, ok := args["lineas"].(float64); ok && f >= 1 {
			n = min(int(f), entreMaxLines)
		}
		return a.entreRead(id, n)
	case "enviar":
		id, _ := args["id"].(string)
		msg, _ := args["mensaje"].(string)
		return a.entreSend(self, id, msg)
	}
	return "herramienta desconocida", true
}

func (a *App) entreList(self string) string {
	v := a.State.view()
	ws := map[string]string{}
	for _, w := range v.Workspaces {
		ws[w.ID] = w.Name
	}
	type row struct {
		ID        string `json:"id"`
		Nombre    string `json:"nombre"`
		Workspace string `json:"workspace"`
		Carpeta   string `json:"carpeta"`
		Tipo      string `json:"tipo"`
		Estado    string `json:"estado"`
		Vivo      bool   `json:"vivo"`
		Agentes   int    `json:"agentes,omitempty"`
		Yo        bool   `json:"yo,omitempty"`
	}
	out := make([]row, 0, len(v.Sessions))
	for _, s := range v.Sessions {
		out = append(out, row{s.ID, s.Name, ws[s.Workspace], s.Cwd, s.Kind, s.State, s.Alive, len(s.Agents), s.ID == self})
	}
	b, _ := json.MarshalIndent(out, "", " ")
	return string(b)
}

func (a *App) entreRead(id string, lines int) (string, bool) {
	s := a.State.session(id)
	if s == nil {
		return "esa sesión no existe", true
	}
	txt := strings.TrimRight(s.screenText(lines), "\n ")
	if txt == "" {
		return "(la terminal no muestra nada todavía)", false
	}
	return txt, false
}

func (a *App) entreSend(self, id, msg string) (string, bool) {
	msg = strings.TrimSpace(msg)
	switch {
	case id == "" || msg == "":
		return "faltan el id de la sesión y el mensaje", true
	case id == self:
		return "ese es tu propio id: elegí otra sesión", true
	case len([]rune(msg)) > entreMaxText:
		return fmt.Sprintf("el mensaje es demasiado largo (máximo %d caracteres)", entreMaxText), true
	}
	dst := a.State.session(id)
	if dst == nil {
		return "esa sesión no existe", true
	}
	v := dst.view()
	switch {
	case v.Kind != "claude":
		return "esa sesión es una terminal común, no un Claude: no le mando texto ahí", true
	case !v.Alive:
		return "esa sesión no está corriendo", true
	}
	from := "otra sesión"
	if s := a.State.session(self); s != nil {
		from = "«" + s.view().Name + "»"
	}
	dst.sendText("[Mensaje de la sesión "+from+" de Claude Manager, no de la persona]\n"+msg, false)
	return "enviado a «" + v.Name + "» (" + v.State + "). Para ver qué contestó, usá leer más tarde.", false
}
