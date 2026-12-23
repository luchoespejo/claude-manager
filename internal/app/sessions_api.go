package app

import (
	"encoding/json"
	"errors"
	"fmt"
	"github.com/luchoespejo/claude-manager/internal/model"
	"io"
	"log"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/gitx"
	"github.com/luchoespejo/claude-manager/internal/launch"
	"github.com/luchoespejo/claude-manager/internal/orch"
	"github.com/luchoespejo/claude-manager/internal/recent"
	"github.com/luchoespejo/claude-manager/internal/remote"
	"github.com/luchoespejo/claude-manager/internal/transcript"
	"github.com/luchoespejo/claude-manager/internal/worktree"
)

// createIn es lo que hace falta para crear una sesión. Los campos con json:"-" no se aceptan por la ruta pública
// (que también abre el celular): solo los completa el código del servidor, por ejemplo al abrir una sesión desde una
// tarjeta de Jira, que es una ruta solo de la PC.
type createIn struct {
	Workspace, Profile, Cwd, Kind, Name, Model, Effort, Resume, Runtime string
	Orchestrator                                                        *orch.Config
	Fullscreen                                                          bool
	SkipPermissions                                                     bool      // claude sin pedir permisos (solo desde la PC, ver apiCreateSession)
	Worktree                                                            bool      // arma un worktree nuevo del repo y abre la sesión ahí; exige nombre
	Mode                                                                string    // "" (terminal) o "chat": la sesión arranca en el modo chat
	First                                                               string    `json:"-"` // primer mensaje para claude
	Jira                                                                *JiraLink `json:"-"` // tarjeta vinculada
}

func (a *App) apiCreateSession(w http.ResponseWriter, r *http.Request) {
	var in createIn
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	// Permiso total desde el celular no: la ruta está abierta al acceso remoto para crear sesiones, pero darle a una sesión
	// permiso para todo sin preguntar es una decisión que se toma sentado en la PC.
	if in.SkipPermissions && remote.IsProxied(r) {
		httpErr(w, errors.New("el permiso total solo se puede elegir desde la PC"), http.StatusForbidden)
		return
	}
	v, code, err := a.createSession(in)
	if err != nil {
		httpErr(w, err, code)
		return
	}
	writeJSON(w, v)
}

// httpError es un error de validación con el código HTTP que le corresponde.
type httpError struct {
	code int
	err  error
}

func (e *httpError) Error() string { return e.err.Error() }
func (e *httpError) Unwrap() error { return e.err }

// orchOff dice por qué no se pueden crear orquestadores en este sistema ("" si se puede). En Windows queda apagado a propósito:
// las reglas de rutas y comandos de los workers ya entienden Windows (orch/rutas.go, winBadCmdRe) y sus tests pasan, pero nadie
// probó un worker real ahí. Es variable y no constante para que los tests puedan probar los dos casos.
var orchOff = func() string {
	if runtime.GOOS == "windows" {
		return "Los orquestadores todavía no están disponibles en Windows."
	}
	return ""
}()

// shortID es el id corto con el que se distinguen sesiones de igual nombre.
func shortID(id string) string {
	if len(id) > 4 {
		return id[:4]
	}
	return id
}

func badRequest(msg string) error { return &httpError{http.StatusBadRequest, errors.New(msg)} }

// validateCreate revisa el pedido de una sesión nueva y lo deja normalizado: la carpeta limpia, el tipo por defecto, el
// perfil de arranque "full" como "" y el orquestador con sus cuentas resueltas. No toca el estado de la app.
func (a *App) validateCreate(in createIn) (createIn, string, error) {
	if in.Resume != "" && !transcript.ValidChatID(in.Resume) {
		return in, "", badRequest("id de conversación inválido")
	}
	cwd := filepath.Clean(expand(strings.TrimSpace(in.Cwd)))
	if st, err := os.Stat(cwd); err != nil || !st.IsDir() {
		return in, "", badRequest("la carpeta no existe")
	}
	if in.Kind != "shell" {
		in.Kind = "claude"
	}
	if in.Model != "" && !model.ValidModel(in.Model) {
		return in, "", badRequest("nombre de modelo inválido")
	}
	if _, err := a.profile(in.Profile); err != nil {
		return in, "", &httpError{http.StatusBadRequest, err}
	}
	if in.Runtime == "full" {
		in.Runtime = ""
	}
	switch {
	case !launch.ValidRuntime(in.Runtime):
		return in, "", badRequest("perfil de arranque inválido (completo, lean o diagnostic)")
	case in.Runtime == "diagnostic" && in.Orchestrator != nil:
		return in, "", badRequest("el modo diagnóstico desactiva los MCP y un orquestador los necesita")
	}
	if in.Orchestrator != nil && orchOff != "" {
		return in, "", badRequest(orchOff)
	}
	if in.Orchestrator != nil && in.Kind != "claude" {
		return in, "", badRequest("un orquestador es una sesión de Claude")
	}
	if in.Orchestrator != nil {
		if err := a.normalizeOrch(in.Orchestrator); err != nil {
			return in, "", badRequest(err.Error())
		}
	}
	if in.Effort != "" && !model.ValidEffort(in.Effort) {
		return in, "", badRequest("nivel de esfuerzo inválido")
	}
	if in.Mode == "terminal" {
		in.Mode = ""
	}
	switch {
	case in.Mode != "" && in.Mode != "chat":
		return in, "", badRequest("modo inválido (terminal o chat)")
	case in.Mode == "chat" && in.Kind != "claude":
		return in, "", badRequest("solo una sesión de Claude tiene modo chat")
	case in.Mode == "chat" && in.Orchestrator != nil:
		// El tablero y los workers del orquestador se probaron solo con claude en la terminal.
		return in, "", badRequest("un orquestador arranca en la terminal")
	}
	if in.Worktree {
		switch {
		case worktree.Slug(in.Name) == "":
			return in, "", badRequest("para crear un worktree la sesión necesita un nombre (letras o números): de ahí salen la carpeta y la rama")
		case in.Orchestrator != nil:
			return in, "", badRequest("un orquestador arma sus propios worktrees: no se combina con uno")
		case in.Resume != "":
			return in, "", badRequest("retomar una conversación no se combina con un worktree nuevo")
		}
	}
	return in, cwd, nil
}

// createSession valida, crea y arranca la sesión. Devuelve el código HTTP que corresponde si falla.
func (a *App) createSession(in createIn) (SessionView, int, error) {
	in, cwd, err := a.validateCreate(in)
	if err != nil {
		var he *httpError
		if errors.As(err, &he) {
			return SessionView{}, he.code, err
		}
		return SessionView{}, http.StatusInternalServerError, err
	}
	// Retomar una conversación que otra sesión viva ya tiene abierta deja dos procesos sobre el mismo archivo. Se frena y se
	// ofrece lo que sí sirve: ir a la que está abierta o bifurcarla (copia la conversación en vez de compartirla).
	if in.Resume != "" && in.Kind == "claude" {
		if d := a.State.liveByConversation(in.Resume); d != nil {
			return SessionView{}, http.StatusConflict, fmt.Errorf("esa conversación ya está abierta en la sesión «%s» (%s): abrila o bifurcala para trabajar en paralelo", d.Name, shortID(d.ID))
		}
	}
	// El worktree se arma antes de la sesión y, si la sesión no arranca, se deshace: no queda una carpeta huérfana.
	var wt *worktree.Info
	if in.Worktree {
		root, prefix, ok := worktree.RepoRoot(cwd)
		if !ok {
			return SessionView{}, http.StatusBadRequest, badRequest("la carpeta no es un repositorio de git")
		}
		info, err := worktree.Crear(root, in.Name)
		if err != nil {
			return SessionView{}, http.StatusInternalServerError, err
		}
		wt = &info
		// Si se eligió una subcarpeta del repo, la sesión abre en la misma subcarpeta del worktree.
		cwd = filepath.Join(info.Path, prefix)
	}
	st := a.State
	st.mu.Lock()
	if !st.board.Has(in.Workspace) {
		in.Workspace = st.board.First()
	}
	if in.Name == "" {
		in.Name = filepath.Base(cwd)
	}
	s := &Session{app: a, SessionInfo: SessionInfo{ID: newID(), Workspace: in.Workspace, Name: in.Name,
		Profile: in.Profile, Cwd: cwd, Kind: in.Kind, Model: in.Model, Effort: in.Effort, Runtime: in.Runtime, Fullscreen: in.Fullscreen && in.Kind == "claude", SkipPermissions: in.SkipPermissions && in.Kind == "claude", Order: st.nextOrderLocked(), Orchestrator: in.Orchestrator, Jira: in.Jira, Worktree: wt, Mode: in.Mode}}
	if in.Kind == "claude" {
		s.ClaudeSession = in.Resume
		if in.Resume == "" {
			s.first = in.First
		}
	}
	st.sessions[s.ID] = s
	st.mu.Unlock()
	if err := s.start(); err != nil {
		st.mu.Lock()
		delete(st.sessions, s.ID)
		st.mu.Unlock()
		if wt != nil {
			worktree.Quitar(*wt, true)
		}
		return SessionView{}, http.StatusInternalServerError, err
	}
	st.save()
	// En el chat el primer mensaje sale por el chat (en la terminal lo escribe start al arrancar claude).
	if first := s.takeFirst(); first != "" && s.inChat() {
		go func() {
			if err := a.chatSend(s, first); err != nil {
				log.Printf("sesión %s: no pude mandar el primer mensaje al chat: %v", s.ID, err)
			}
		}()
	}
	// El worktree es un clon de un repo en el que la cuenta ya confía: no hace falta que la persona conteste el diálogo de
	// confianza de la carpeta nueva (y desde el celular ni se veía).
	if wt != nil && in.Kind == "claude" {
		if p, err := a.profile(in.Profile); err == nil && recent.Trusted(p.ConfigDir, wt.Root) {
			go s.autoTrust()
		}
	}
	return s.view(), 0, nil
}

// normalizeOrch valida y deja en forma la configuración de un orquestador, al crearlo y al editarlo.
func (a *App) normalizeOrch(c *orch.Config) error {
	for _, f := range c.Folders {
		if f = strings.TrimSpace(f); f != "" && !isDir(filepath.Clean(expand(f))) {
			return fmt.Errorf("la carpeta extra %q no existe", f)
		}
	}
	known, _ := a.loadProfiles()
	c.Normalize(known)
	return nil
}

func (a *App) apiPatchSession(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Name      *string
		Workspace *string
		Order     *int
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	a.State.mu.Lock()
	validWS := in.Workspace != nil && a.State.board.Has(*in.Workspace)
	a.State.mu.Unlock()
	s.mu.Lock()
	if in.Name != nil && strings.TrimSpace(*in.Name) != "" {
		s.Name = strings.TrimSpace(*in.Name)
	}
	if validWS {
		s.Workspace = *in.Workspace
	}
	if in.Order != nil {
		s.Order = *in.Order
	}
	s.mu.Unlock()
	a.State.save()
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiDeleteSession(w http.ResponseWriter, r *http.Request) {
	st := a.State
	st.mu.Lock()
	s := st.sessions[r.PathValue("id")]
	st.mu.Unlock()
	if s == nil {
		http.NotFound(w, r)
		return
	}
	// Cerrar un orquestador descarta su run: si tiene cambios sin aplicar, hay que confirmarlo (?force=1).
	if s.Orchestrator != nil && r.URL.Query().Get("force") != "1" {
		if n := a.Orch.UnappliedRuns(s.ID); n > 0 {
			httpErr(w, fmt.Errorf("este orquestador tiene %d run con cambios sin aplicar: cerrarlo los descarta", n), http.StatusConflict)
			return
		}
	}
	// Borrar el worktree junto con la sesión es opcional (?worktree=remove). Se revisa ANTES de cerrar: si hay cambios sin
	// commitear o commits sin subir, se pide confirmar (?worktreeForce=1) y la sesión sigue abierta mientras tanto.
	quitarWT := s.Worktree != nil && r.URL.Query().Get("worktree") == "remove"
	forzarWT := r.URL.Query().Get("worktreeForce") == "1"
	if quitarWT {
		if otra := a.otraSesionEnWorktree(s); otra != "" {
			httpErr(w, fmt.Errorf("la sesión %q también trabaja en este worktree: cerrala antes o dejalo", otra), http.StatusConflict)
			return
		}
		if e := worktree.Mirar(*s.Worktree); e.Existe && e.Pendiente && !forzarWT {
			httpErr(w, fmt.Errorf("el worktree tiene %d archivos con cambios sin commitear y %d commits sin subir: borrarlo los pierde", e.Dirty, e.Unpushed), http.StatusConflict)
			return
		}
	}
	st.mu.Lock()
	delete(st.sessions, s.ID)
	st.mu.Unlock()
	s.closeChat()
	s.term.Kill()
	if s.Orchestrator != nil {
		a.Orch.DropOrch(s.ID)
	}
	os.Remove(filepath.Join(a.Runtime, "hooks-"+s.ID+".json"))
	st.save()
	if !quitarWT {
		w.WriteHeader(http.StatusNoContent)
		return
	}
	// El proceso tiene el worktree como carpeta de trabajo: se espera a que muera para poder borrarla (en Windows no se deja).
	for i := 0; i < 30 && s.term.Alive(); i++ {
		time.Sleep(100 * time.Millisecond)
	}
	nota, err := worktree.Quitar(*s.Worktree, forzarWT)
	if err != nil {
		writeJSON(w, map[string]string{"worktree": "kept", "error": err.Error()})
		return
	}
	writeJSON(w, map[string]string{"worktree": "removed", "note": nota})
}

// otraSesionEnWorktree devuelve el nombre de otra sesión abierta cuya carpeta está dentro del worktree de s ("" si no hay):
// por ejemplo una bifurcación, que hereda la carpeta pero no es dueña del worktree.
func (a *App) otraSesionEnWorktree(s *Session) string {
	a.State.mu.Lock()
	defer a.State.mu.Unlock()
	for id, o := range a.State.sessions {
		if id == s.ID {
			continue
		}
		if rel, err := filepath.Rel(s.Worktree.Path, o.Cwd); err == nil && !strings.HasPrefix(rel, "..") {
			return o.Name
		}
	}
	return ""
}

// apiSessionWorktree dice qué hay en el worktree de la sesión, para decidir si se ofrece borrarlo al cerrarla.
func (a *App) apiSessionWorktree(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil || s.Worktree == nil {
		http.NotFound(w, r)
		return
	}
	writeJSON(w, worktree.Mirar(*s.Worktree))
}

// apiRepo dice si una carpeta está dentro de un repo de git, para ofrecer «crear un worktree» al armar una sesión.
func (a *App) apiRepo(w http.ResponseWriter, r *http.Request) {
	dir := filepath.Clean(expand(strings.TrimSpace(r.URL.Query().Get("path"))))
	if !isDir(dir) {
		httpErr(w, errors.New("la carpeta no existe"), http.StatusBadRequest)
		return
	}
	root, _, ok := worktree.RepoRoot(dir)
	if !ok {
		writeJSON(w, map[string]any{"repo": false})
		return
	}
	branch := ""
	if out, err := gitx.Run(dir, 10*time.Second, nil, "rev-parse", "--abbrev-ref", "HEAD"); err == nil {
		branch = strings.TrimSpace(string(out))
	}
	writeJSON(w, map[string]any{"repo": true, "root": root, "branch": branch})
}

// Reiniciar corta el proceso y lanza uno nuevo con el mismo id. Si es Claude, retoma la
// conversación con --resume.
func (a *App) apiRestartSession(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	s.term.Kill()
	// Se espera a que muera para no tener dos claude sobre la misma conversación.
	for i := 0; i < 30 && s.view().Alive; i++ {
		time.Sleep(100 * time.Millisecond)
	}
	s.term.Append([]byte("\x1b[2J\x1b[H"))
	if err := s.start(); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	a.State.save()
	w.WriteHeader(http.StatusNoContent)
}

// apiSeenSession apaga el verde: una sesión que terminó y ya miraste deja de contar como activa. Solo cambia lo que se
// ve; no toca el proceso. Cualquier otro estado queda como está (una que te espera no se puede dar por vista).
// Es una ruta solo de la PC: no está en la lista del acceso remoto.
func (a *App) apiSeenSession(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	s.mu.Lock()
	if s.act.State == activity.Done {
		s.act.Set(activity.Idle, "")
	}
	s.mu.Unlock()
	a.Hub.Changed()
	w.WriteHeader(http.StatusNoContent)
}

// apiForkSession abre una sesión nueva que arranca con una copia de la conversación de otra
// (claude --resume <id> --fork-session). Sirve para probar otro camino sin perder el original.
func (a *App) apiForkSession(w http.ResponseWriter, r *http.Request) {
	src := a.State.session(r.PathValue("id"))
	if src == nil {
		http.NotFound(w, r)
		return
	}
	info := src.view().SessionInfo
	if info.Kind != "claude" || info.ClaudeSession == "" {
		httpErr(w, errors.New("esta sesión todavía no tiene una conversación para bifurcar"), http.StatusBadRequest)
		return
	}
	st := a.State
	st.mu.Lock()
	s := &Session{app: a, fork: true, SessionInfo: SessionInfo{ID: newID(), Workspace: info.Workspace,
		Name: info.Name + " (rama)", Profile: info.Profile, Cwd: info.Cwd, Kind: "claude", Model: info.Model, Effort: info.Effort, Fullscreen: info.Fullscreen,
		ClaudeSession: info.ClaudeSession, Order: st.nextOrderLocked()}}
	st.sessions[s.ID] = s
	st.mu.Unlock()
	if err := s.start(); err != nil {
		st.mu.Lock()
		delete(st.sessions, s.ID)
		st.mu.Unlock()
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	st.save()
	writeJSON(w, s.view())
}

// Abre la carpeta de la sesión en el explorador de archivos del escritorio.
func (a *App) apiRevealSession(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	name, args := opener(s.Cwd, true)
	cmd := exec.Command(name, args...)
	if err := cmd.Start(); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	go cmd.Wait()
	w.WriteHeader(http.StatusNoContent)
}

// apiDirs lista subcarpetas para el selector de carpeta de la ventana (sin diálogos del sistema,
// que en la v2 bloqueaban un hilo esperando a zenity).
func (a *App) apiDirs(w http.ResponseWriter, r *http.Request) {
	home, _ := os.UserHomeDir()
	dir := r.URL.Query().Get("path")
	if dir == "" {
		dir = home
	}
	dir = filepath.Clean(expand(dir))
	entries, err := os.ReadDir(dir)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	dirs := []string{}
	for _, e := range entries {
		if strings.HasPrefix(e.Name(), ".") {
			continue
		}
		if e.IsDir() || (e.Type()&os.ModeSymlink != 0 && isDir(filepath.Join(dir, e.Name()))) {
			dirs = append(dirs, e.Name())
		}
	}
	sort.Strings(dirs)
	writeJSON(w, map[string]any{"path": dir, "parent": filepath.Dir(dir), "sep": string(os.PathSeparator), "dirs": dirs, "recent": a.recentFolders()})
}

// apiMkdir crea una carpeta dentro de otra ya existente (el botón «Nueva carpeta» del selector). El nombre es un solo
// tramo: sin barras ni «..», para que no se pueda salir de la carpeta elegida; la ruta completa se arma acá.
func (a *App) apiMkdir(w http.ResponseWriter, r *http.Request) {
	var in struct{ Parent, Name string }
	if err := json.NewDecoder(io.LimitReader(r.Body, 1<<16)).Decode(&in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	name := strings.TrimSpace(in.Name)
	if name == "" || name == "." || name == ".." || strings.ContainsAny(name, `/\`) || strings.ContainsRune(name, 0) {
		httpErr(w, errors.New("nombre de carpeta inválido: un solo nombre, sin barras"), http.StatusBadRequest)
		return
	}
	parent := filepath.Clean(expand(strings.TrimSpace(in.Parent)))
	if !isDir(parent) {
		httpErr(w, errors.New("la carpeta de arriba no existe"), http.StatusBadRequest)
		return
	}
	path := filepath.Join(parent, name)
	// Mkdir (no MkdirAll): si ya existe se avisa en vez de pisar o aceptar en silencio.
	if err := os.Mkdir(path, 0o755); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	writeJSON(w, map[string]any{"path": path})
}

func (a *App) recentFolders() []string {
	seen := map[string]bool{}
	out := []string{}
	for _, s := range a.State.view().Sessions {
		if !seen[s.Cwd] {
			seen[s.Cwd] = true
			out = append(out, s.Cwd)
		}
	}
	return out
}

func isDir(p string) bool {
	st, err := os.Stat(p)
	return err == nil && st.IsDir()
}
