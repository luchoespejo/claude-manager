// Package launch arma lo que hace falta para abrir claude dentro de una terminal: la línea de comandos, el entorno según el perfil
// de arranque, los hooks de la sesión y el archivo con el primer mensaje. No sabe de sesiones ni del servidor: recibe todo lo que
// decide el resultado y devuelve texto o bytes.
package launch

import (
	"encoding/json"
	"fmt"
	"github.com/luchoespejo/claude-manager/internal/model"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"
)

// Perfiles de arranque de claude, portados de Alethe ("perfil de runtime"):
//   - completo (""): la CLI normal, con todos los MCP y personalizaciones.
//   - lean: menos herramientas en paralelo y los MCP se conectan de a uno; sirve cuando hay muchos MCP o
//     plugins y el arranque se pone pesado.
//   - diagnostic: lean más --safe-mode, que arranca sin plugins, skills, CLAUDE.md, hooks ni MCP. Para saber si
//     un fallo viene de la configuración. Sin hooks la app no recibe el estado de la sesión ni retiene sus
//     permisos (se contestan en la terminal), y sin MCP no sirve para un orquestador.
var validRuntime = map[string]bool{"": true, "lean": true, "diagnostic": true}

// ValidRuntime dice si es un perfil de arranque conocido.
func ValidRuntime(runtime string) bool { return validRuntime[runtime] }

// RuntimeEnv son las variables que cambian el arranque de claude según el perfil.
func RuntimeEnv(kind, runtime string) []string {
	if kind != "claude" || runtime == "" {
		return nil
	}
	return []string{"CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY=4", "MCP_SERVER_CONNECTION_BATCH_SIZE=1", "ENABLE_TOOL_SEARCH=true"}
}

// Quote pone un argumento entre comillas simples para el shell.
func Quote(s string) string {
	return "'" + strings.ReplaceAll(s, "'", `'\''`) + "'"
}

// Spec es todo lo que decide la línea de comandos de claude.
type Spec struct {
	Resume            string   // id de la conversación a reabrir ("" = una nueva)
	Fork              bool     // con Resume: copiar la conversación con un id nuevo en vez de seguirla
	Name              string   // nombre de la sesión
	Model, Effort     string   // se ignoran si no son válidos
	PermMode          string   // modo de permisos al arrancar: "" (el de claude), default, acceptEdits, auto o bypassPermissions
	AllowBypass       bool     // deja pasar a bypassPermissions con claude corriendo (lo pone ChatArgs; no saltea nada por sí solo)
	MCPFiles          []string // archivos de MCP de la cuenta
	OrchestratorMCP   string   // archivo de MCP del orquestador ("" = no es una sesión de orquestador)
	OrchestratorGuide string   // texto que se agrega al prompt de sistema del orquestador
	SessionsMCP       string   // archivo de MCP para hablar con las otras sesiones ("" = ninguno)
	AllowedTools      []string // herramientas de SessionsMCP que no piden permiso (las que solo leen)
	Diagnostic        bool     // --safe-mode
	SkipPermissions   bool     // --dangerously-skip-permissions: no pide permiso para nada
	HooksFile         string   // archivo de hooks de esta sesión (va en --settings)
	FirstArg          string   // primer mensaje, ya armado con FirstMessageArg ("" = ninguno)
}

// Command arma la línea que se escribe en el shell de la terminal. Todo valor que viene de afuera va entre comillas o validado.
func Command(sp Spec) string {
	args := append([]string{"claude"}, flags(sp, Quote)...)
	if sp.FirstArg != "" {
		args = append(args, sp.FirstArg)
	}
	return strings.Join(args, " ")
}

// ChatArgs son los argumentos de claude para el modo chat: la misma sesión (cuenta, MCP, hooks, orquestador) pero sin terminal,
// hablando JSON por stdin y stdout (ver internal/chat). Van como argv a exec, no a un shell: no llevan comillas. Los permisos no
// van por stdio: los sigue pidiendo el hook PermissionRequest, como en la terminal (probado con claude en modo -p), así se
// contestan igual desde la PC o el celular. FirstArg no se usa: en el chat el primer mensaje se manda por stdin.
// ValidPermMode dice si m es un modo de permisos que el manager deja elegir ("" es pedir aprobación, el de siempre). plan y
// dontAsk no van: plan no ejecuta nada y dontAsk niega en silencio lo que pediría permiso.
func ValidPermMode(m string) bool {
	switch m {
	case "", "default", "acceptEdits", "auto", "bypassPermissions":
		return true
	}
	return false
}

func ChatArgs(sp Spec) []string {
	sp.AllowBypass = true // el menú de permisos del chat puede pasar a Acceso total sin reiniciar claude
	// claude en la terminal arranca en modo automático, pero con -p arranca en default (verificado en la v2.1.339: el mensaje
	// init dice permissionMode "default"). Sin un modo elegido, el chat arranca como la terminal: si no, pregunta por todo.
	if sp.PermMode == "" && !sp.SkipPermissions {
		sp.PermMode = "auto"
	}
	args := []string{"-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages"}
	return append(args, flags(sp, func(s string) string { return s })...)
}

// flags son las opciones de claude que deciden la sesión. q pone comillas para el shell (terminal) o deja el valor tal cual (argv).
func flags(sp Spec, q func(string) string) []string {
	var args []string
	if sp.Resume != "" {
		args = append(args, "--resume", q(sp.Resume))
		if sp.Fork {
			// Copia la conversación con un id nuevo: la original sigue intacta en su sesión.
			// El hook SessionStart trae el id nuevo y desde ahí se reabre con ese.
			args = append(args, "--fork-session")
		}
	}
	// El nombre que se eligió en el manager también es el de la sesión de Claude: así se la puede buscar
	// por ese nombre (claude --resume, historial, otro Claude que quiera encontrarla).
	if strings.TrimSpace(sp.Name) != "" {
		args = append(args, "--name", q(sp.Name))
	}
	if sp.Model != "" && model.ValidModel(sp.Model) {
		args = append(args, "--model", q(sp.Model))
	}
	if model.ValidEffort(sp.Effort) {
		args = append(args, "--effort", sp.Effort)
	}
	if len(sp.MCPFiles) > 0 {
		args = append(args, "--mcp-config")
		for _, f := range sp.MCPFiles {
			args = append(args, q(f))
		}
	}
	if sp.OrchestratorMCP != "" {
		// --allowedTools: las herramientas del orquestador no piden permiso cada vez. Lo que sí
		// pasa por permisos es lo demás que haga esta sesión, como siempre.
		args = append(args, "--mcp-config", q(sp.OrchestratorMCP), "--allowedTools", q("mcp__cpm__*"),
			"--append-system-prompt", q(sp.OrchestratorGuide))
	}
	if sp.SessionsMCP != "" {
		// Solo se permiten sin preguntar las herramientas de lectura: la que manda texto a otra sesión pasa por el permiso de siempre.
		args = append(args, "--mcp-config", q(sp.SessionsMCP))
		if len(sp.AllowedTools) > 0 {
			args = append(args, "--allowedTools")
			for _, t := range sp.AllowedTools {
				args = append(args, q(t))
			}
		}
	}
	if sp.Diagnostic {
		args = append(args, "--safe-mode")
	}
	switch {
	case sp.SkipPermissions || sp.PermMode == "bypassPermissions":
		args = append(args, "--dangerously-skip-permissions")
	case sp.PermMode != "" && ValidPermMode(sp.PermMode):
		args = append(args, "--permission-mode", sp.PermMode)
	}
	if sp.AllowBypass && !sp.SkipPermissions && sp.PermMode != "bypassPermissions" {
		// Sin esto claude rechaza pasar a bypassPermissions en caliente («bypass_not_launched»). El modo sigue siendo el pedido.
		args = append(args, "--allow-dangerously-skip-permissions")
	}
	return append(args, "--settings", q(sp.HooksFile))
}

// hookEvents son los eventos de claude que se reenvían al servidor.
// Post*: para enterarse de que un permiso ya se resolvió (por ejemplo en la PC).
var hookEvents = []string{"SessionStart", "UserPromptSubmit", "Notification", "Stop", "StopFailure", "SessionEnd", "SubagentStart", "SubagentStop", "PermissionRequest", "PostToolUse", "PostToolUseFailure"}

// HooksConfig arma los hooks solo para una sesión, vía `claude --settings`: no se toca la configuración de la cuenta. Son de tipo
// http: claude hace POST de cada evento a /hook con la clave en el header. PermissionRequest espera a una persona (celular): ese
// hook lleva un timeout largo (permWait más un margen), los demás 5 s.
//
// readDirs son carpetas que claude puede leer sin pedir permiso (la de lo pegado: una imagen pegada en la terminal llega como
// ruta y claude la abre con Read; sin esto preguntaba por cada una). Solo lectura: editar ahí sigue pidiendo permiso.
func HooksConfig(port int, token, sessionID string, fullscreen bool, permWait time.Duration, readDirs ...string) []byte {
	hook := map[string]any{
		"type": "http", "url": fmt.Sprintf("http://127.0.0.1:%d/hook", port), "timeout": 5,
		"headers":        map[string]string{"Authorization": "Bearer $CPM_TOKEN", "X-Session": "$CPM_SESSION"},
		"allowedEnvVars": []string{"CPM_TOKEN", "CPM_SESSION"},
	}
	slow := map[string]any{}
	for k, v := range hook {
		slow[k] = v
	}
	slow["timeout"] = int(permWait/time.Second) + 30
	events := map[string]any{}
	for _, ev := range hookEvents {
		h := hook
		if ev == "PermissionRequest" {
			h = slow
		}
		events[ev] = []any{map[string]any{"hooks": []any{h}}}
	}
	// La statusline es un comando: claude le pasa por stdin el modelo, el contexto y el uso de la
	// cuenta, y muestra lo que el comando imprime. curl lo reenvía acá. La clave va escrita porque
	// no se sabe con qué shell lo corre claude; el archivo queda con permisos 600 en el runtime.
	statusLine := map[string]any{"type": "command", "command": fmt.Sprintf(
		`curl -s --max-time 3 -X POST -H "Authorization: Bearer %s" -H "X-Session: %s" -H "Content-Type: application/json" --data-binary @- http://127.0.0.1:%d/hook/statusline`,
		token, sessionID, port)}
	cfg := map[string]any{"hooks": events, "statusLine": statusLine}
	var allow []string
	for _, d := range readDirs {
		if filepath.IsAbs(d) && runtime.GOOS != "windows" { // «//» ancla la regla en la raíz del disco (una sola «/» la ancla en el settings)
			allow = append(allow, "Read(/"+filepath.ToSlash(filepath.Clean(d))+"/**)")
		}
	}
	if len(allow) > 0 {
		cfg["permissions"] = map[string]any{"allow": allow}
	}
	if fullscreen {
		cfg["tui"] = "fullscreen"
	}
	b, _ := json.MarshalIndent(cfg, "", "  ")
	return b
}

// firstTTL es lo que dura el archivo del primer mensaje: el shell ya lo leyó al arrancar.
const firstTTL = 2 * time.Minute

// FirstMessageArg arma el argumento con el primer mensaje. El texto va a un archivo temporal dentro de dir y el shell lo lee con
// "$(cat …)": así no hay que escapar saltos de línea ni comillas dentro de lo que se escribe en la terminal. Un
// mensaje que empiece con guion se tomaría como opción de claude, por eso se le antepone un punto.
func FirstMessageArg(dir, text string) (string, error) {
	text = strings.TrimSpace(text)
	if strings.HasPrefix(text, "-") {
		text = "· " + text
	}
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return "", err
	}
	f, err := os.CreateTemp(dir, "m-*.txt")
	if err != nil {
		return "", err
	}
	defer f.Close()
	if _, err := f.WriteString(text); err != nil {
		return "", err
	}
	time.AfterFunc(firstTTL, func() { os.Remove(f.Name()) })
	return `"$(cat ` + Quote(f.Name()) + `)"`, nil
}

// HooksPath es dónde queda el archivo de hooks de una sesión dentro del runtime.
func HooksPath(runtime, sessionID string) string {
	return filepath.Join(runtime, "hooks-"+sessionID+".json")
}
