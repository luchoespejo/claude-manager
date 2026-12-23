package app

import (
	"os"
	"os/exec"
	"path/filepath"
	"sync"
	"time"

	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/attach"
	"github.com/luchoespejo/claude-manager/internal/chat"
	"github.com/luchoespejo/claude-manager/internal/launch"
	"github.com/luchoespejo/claude-manager/internal/orch"
	"github.com/luchoespejo/claude-manager/internal/profiles"
	"github.com/luchoespejo/claude-manager/internal/repoinfo"
	"github.com/luchoespejo/claude-manager/internal/term"
	"github.com/luchoespejo/claude-manager/internal/transcript"
	"github.com/luchoespejo/claude-manager/internal/worktree"
)

// Session es una terminal viva. Lo que se guarda entre reinicios está en SessionInfo; el resto
// (proceso, pantalla, clientes) vive solo mientras corre el servidor.
type Session struct {
	SessionInfo

	app    *App
	mu     sync.Mutex
	term   term.Terminal    // el proceso, su historial y las ventanas; se protege solo, sin s.mu
	act    activity.Tracker // estado, subagentes y movimiento según los hooks de claude y la salida de la terminal
	status *LineStatus      // modelo y % de contexto, según la statusline de claude
	fork   bool             // el próximo arranque bifurca la conversación (--fork-session) en vez de seguirla
	first  string           // primer mensaje para claude (una sola vez, no se guarda): lo usa una sesión abierta desde una tarjeta de Jira
	chat   *chat.Session    // claude en modo chat, si está corriendo (ver chat_http.go)
}

// SessionInfo es lo que se persiste y lo que ve la interfaz.
type SessionInfo struct {
	ID         string `json:"id"`
	Workspace  string `json:"workspace"`
	Name       string `json:"name"`
	Profile    string `json:"profile"`
	Cwd        string `json:"cwd"`
	Kind       string `json:"kind"` // claude | shell
	Model      string `json:"model,omitempty"`
	Effort     string `json:"effort,omitempty"`     // low | medium | high | xhigh | max
	Runtime    string `json:"runtime,omitempty"`    // perfil de arranque de claude: "" (completo) | lean | diagnostic
	Fullscreen bool   `json:"fullscreen,omitempty"` // interfaz de pantalla completa de claude: maneja el mouse (hover de imágenes) y su propio scroll
	// SkipPermissions: claude arranca con --dangerously-skip-permissions y no pide permiso para nada. Se guarda con la sesión
	// para que un reinicio o un --resume sigan igual; solo se elige al crearla desde la PC.
	SkipPermissions bool `json:"skipPermissions,omitempty"`
	// PermMode: modo de permisos de la sesión ("" = el de claude al arrancar, que es el automático; default, acceptEdits, auto o
	// bypassPermissions). Sale del menú del chat o de lo que claude informa en sus hooks (Shift+Tab en la terminal) y se usa
	// al volver a arrancar. bypassPermissions y SkipPermissions van siempre juntos (ver apiConvoSettings).
	PermMode      string `json:"permMode,omitempty"`
	ClaudeSession string `json:"claudeSession,omitempty"` // para reabrir con --resume
	// Mode: "" (claude en la terminal) o "chat" (claude sin terminal, con la vista de conversación; la terminal queda en el shell
	// de la carpeta). Es la misma conversación: al cambiar, uno se cierra y el otro la retoma con --resume.
	Mode  string `json:"mode,omitempty"`
	Order int    `json:"order"`
	// Orchestrator marca una sesión de Claude que reparte trabajo en workers; trae sus límites.
	Orchestrator *orch.Config `json:"orchestrator,omitempty"`
	// Jira: la tarjeta con la que se trabaja en esta sesión (una sola; una tarjeta puede tener varias sesiones).
	Jira *JiraLink `json:"jira,omitempty"`
	// Worktree: el worktree de git que se armó junto con la sesión. Se guarda para poder ofrecer borrarlo al cerrarla, aunque
	// el servidor se haya reiniciado en el medio.
	Worktree *worktree.Info `json:"worktree,omitempty"`
}

type SessionView struct {
	SessionInfo
	Alive bool `json:"alive"`
	// Tag: id corto, solo cuando otra sesión del mismo workspace se llama igual; sin él las dos tarjetas se ven idénticas.
	Tag    string      `json:"tag,omitempty"`
	State  string      `json:"state"`
	Detail string      `json:"detail"`
	Status *LineStatus `json:"status,omitempty"`
	// Wait: qué espera una sesión en «te espera»: "input" (una pregunta de claude) o "permission" (permiso para una herramienta).
	// Vacío si no espera o no se sabe (por ejemplo, ya se contestó en la terminal).
	Wait string `json:"wait,omitempty"`
	// ActiveAt: milisegundos Unix del último movimiento de la sesión (0 si todavía no hubo desde que arrancó el servidor).
	ActiveAt int64 `json:"activeAt,omitempty"`
	// IdleMs: cuánto hace que la sesión no se mueve (el último evento de claude o la última salida de la terminal, lo más
	// reciente). Es relativo al momento de la respuesta, así que no depende de que el reloj del cliente coincida con el del
	// servidor. Ausente si todavía no hubo movimiento desde que arrancó.
	IdleMs *int64 `json:"idleMs,omitempty"`
	// Git: el repo, la rama y si la carpeta es un worktree (ver repoinfo). Ausente si la carpeta no es de git o todavía no se
	// sabe: el panel agrupa por repo con esto.
	Git *repoinfo.Info `json:"git,omitempty"`
	// Agents: los subagentes que claude tiene corriendo en esta sesión ahora mismo.
	Agents []AgentView `json:"agents,omitempty"`
	// Background: comandos que claude dejó corriendo en segundo plano. Con la sesión quieta no son visibles de otra forma.
	Background []activity.BgView `json:"background,omitempty"`
}

// AgentView es lo que ven la PC y el celular de un subagente.
type AgentView = activity.AgentView

func (s *Session) view() SessionView {
	s.mu.Lock()
	defer s.mu.Unlock()
	act := s.act.Snapshot(time.Now())
	wait := ""
	if act.State == activity.Attention && s.app != nil && s.app.Perms != nil {
		wait = s.app.Perms.KindFor(s.ID)
	}
	var g *repoinfo.Info
	if s.app != nil && s.app.Repos != nil {
		if i := s.app.Repos.Get(s.Cwd); i.Root != "" {
			g = &i
		}
	}
	return SessionView{SessionInfo: s.SessionInfo, Alive: s.term.Alive(), State: act.State, Detail: act.Detail, Status: s.status, Wait: wait,
		ActiveAt: act.ActiveAt, IdleMs: act.IdleMs, Agents: act.Agents, Background: act.Background, Git: g}
}

// start lanza el shell de la cuenta y, si es una sesión de Claude, escribe el comando `claude` en
// él. Así, al salir de claude, la terminal queda en el shell de esa carpeta.
func (s *Session) start() error {
	p, err := s.app.profile(s.Profile)
	if err != nil {
		return err
	}
	shell, err := defaultShell()
	if err != nil {
		return err
	}
	cmd := exec.Command(shell)
	cmd.Dir = s.Cwd
	cmd.Env = append(s.app.sessionEnv(p, s.ID), launch.RuntimeEnv(s.Kind, s.Runtime)...)

	if err := s.term.Spawn(cmd); err != nil {
		return err
	}
	s.mu.Lock()
	inChat := s.Kind == "claude" && s.Mode == "chat"
	switch {
	case inChat:
		s.act.Set(activity.Idle, "en el chat") // claude arranca recién al mandar un mensaje: mirar el chat no cuesta un proceso
	case s.Kind == "claude":
		s.act.Set(activity.Idle, "arrancando…")
	default:
		s.act.Set(activity.Shell, "")
	}
	s.mu.Unlock()

	if s.Kind == "claude" && !inChat {
		line, err := s.claudeCommand(p)
		if err != nil {
			return err
		}
		s.term.Write([]byte(line + "\r"))
	}
	s.term.Pump(term.Hooks{OnOutput: s.onOutput, OnExit: s.onExit})
	return nil
}

// claudeCommand arma la línea de claude de esta sesión para la terminal. El primer mensaje se entrega una sola vez.
func (s *Session) claudeCommand(p Profile) (string, error) {
	sp, err := s.claudeSpec(p)
	if err != nil {
		return "", err
	}
	if first := s.takeFirst(); first != "" {
		if sp.FirstArg, err = launch.FirstMessageArg(filepath.Join(s.app.Runtime, "first"), first); err != nil {
			return "", err
		}
	}
	return launch.Command(sp), nil
}

// claudeSpec escribe los hooks de la sesión y junta lo que decide cómo arranca claude (cuenta, orquestador, MCP), igual en la
// terminal y en el chat. El fork se entrega una sola vez.
func (s *Session) claudeSpec(p Profile) (launch.Spec, error) {
	hooks, err := s.app.writeHooksFile(s.ID, s.Fullscreen)
	if err != nil {
		return launch.Spec{}, err
	}
	s.mu.Lock()
	fork := s.fork
	s.fork = false
	resume := s.ClaudeSession
	s.mu.Unlock()
	// Una sesión que arrancó y nunca recibió un mensaje (por ejemplo, abierta en el chat y pasada a la terminal sin escribir)
	// tiene id pero no conversación: retomarla falla. Sin nada que retomar, arranca de cero y el hook trae el id nuevo.
	if resume != "" && transcript.Missing(p.ConfigDir, resume) {
		resume, fork = "", false
	}
	sp := launch.Spec{Resume: resume, Fork: fork, Name: s.Name, Model: s.Model, Effort: s.Effort,
		MCPFiles: profiles.MCPFiles(p), Diagnostic: s.Runtime == "diagnostic", HooksFile: hooks, SkipPermissions: s.SkipPermissions, PermMode: s.PermMode}
	if s.Orchestrator != nil {
		if sp.OrchestratorMCP, err = s.app.Orch.OrchestratorFiles(s.ID); err != nil {
			return launch.Spec{}, err
		}
		sp.OrchestratorGuide = orch.GuideFor(*s.Orchestrator)
	}
	if sp.SessionsMCP, err = s.app.entreFile(s.ID); err != nil {
		return launch.Spec{}, err
	}
	sp.AllowedTools = entreAllowed
	return sp, nil
}

// onOutput anota que la terminal escribió algo y, si hace falta, despierta a las ventanas.
func (s *Session) onOutput(now time.Time) {
	s.mu.Lock()
	ping := s.act.Output(now)
	s.mu.Unlock()
	if ping && s.app != nil && s.app.Hub != nil {
		s.app.Hub.Changed()
	}
}

// onExit marca la sesión como terminada, salvo que un reinicio ya haya lanzado otro proceso.
func (s *Session) onExit(current bool) {
	if current {
		s.setState(activity.Ended, "terminada")
	}
	s.app.Hub.Changed()
}

func (s *Session) setState(state, detail string) {
	s.mu.Lock()
	s.act.Set(state, detail)
	s.mu.Unlock()
}

// writeHooksFile escribe en el runtime los hooks de la sesión (ver launch.HooksConfig) con permisos 600: lleva la clave.
func (a *App) writeHooksFile(sessionID string, fullscreen bool) (string, error) {
	path := launch.HooksPath(a.Runtime, sessionID)
	var read []string
	if dir, err := attach.Dir(a.Runtime); err == nil {
		read = append(read, dir)
	}
	return path, os.WriteFile(path, launch.HooksConfig(a.Port, a.Token, sessionID, fullscreen, permWait, read...), 0o600)
}

// takeFirst entrega el primer mensaje una sola vez: un reinicio de la sesión no lo vuelve a mandar.
func (s *Session) takeFirst() string {
	s.mu.Lock()
	defer s.mu.Unlock()
	p := s.first
	s.first = ""
	return p
}
