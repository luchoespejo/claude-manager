package orch

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"github.com/luchoespejo/claude-manager/internal/procgroup"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/safepath"
	"github.com/luchoespejo/claude-manager/internal/sensitive"
)

// proc es el proceso `claude -p` de un worker. Sigue vivo entre turnos (se le escriben mensajes por
// stdin) hasta que se corta, vence por inactividad o termina solo.
type proc struct {
	cmd     *exec.Cmd
	stdin   io.WriteCloser
	mu      sync.Mutex
	stopped bool
	timer   *time.Timer // vence el turno en curso
	idle    *time.Timer // corta el proceso si nadie le escribe más
}

func (p *proc) stop(kill bool) {
	p.mu.Lock()
	p.stopped = true
	if p.timer != nil {
		p.timer.Stop()
	}
	if p.idle != nil {
		p.idle.Stop()
	}
	p.mu.Unlock()
	p.stdin.Close()
	if p.cmd.Process == nil {
		return
	}
	if kill {
		procgroup.Stop(p.cmd.Process.Pid, false)
	}
}

func (p *proc) send(text string) error {
	b, _ := json.Marshal(map[string]any{"type": "user", "message": map[string]any{"role": "user", "content": text}})
	p.mu.Lock()
	defer p.mu.Unlock()
	if p.stopped {
		return errors.New("el proceso ya terminó")
	}
	_, err := p.stdin.Write(append(b, '\n'))
	return err
}

// workerRules se agrega al prompt de sistema de cada worker. Son indicaciones, no barreras: lo que
// de verdad se hace cumplir está en el hook (ver workerHook).
const workerRules = `Sos un worker de un orquestador. Reglas:
- Hacé solo lo que pide la tarea, en tu carpeta de trabajo.
- Si tu rol es de solo lectura o de pruebas, no cambies código de la aplicación aunque la tarea lo sugiera.
- No hagas commit, push, merge, rebase ni cambies de rama: los cambios se revisan y aplican desde afuera.
- No delegues en otros agentes ni pidas más workers.
- Terminá con un resumen corto: qué hiciste, qué archivos tocaste y qué quedó pendiente.`

// rolePrompt agrega al prompt de sistema las reglas del rol (General más sus bloques).
func rolePrompt(j Job) string {
	if j.Rules == "" {
		return ""
	}
	return "\n\nReglas de tu rol (" + j.Role + "):\n" + j.Rules
}

// testPathRe reconoce archivos de prueba: el rol tester solo puede escribir ahí.
var testPathRe = regexp.MustCompile(`(?i)(^|/)(tests?|__tests__|specs?|e2e|cypress|playwright|fixtures|testdata|mocks?)/|(_test\.go|\.(test|spec)\.[cm]?[jt]sx?|(Tests?|Spec)\.(cs|java|kt)|(^|/)test_[^/]*\.py|_test\.py|_spec\.rb)$`)

// ---------------------------------------------------------------- worktree

var protectedBranch = map[string]bool{"main": true, "master": true, "testing": true}

// prepareDir crea el worktree de un worker. Es una segunda copia de trabajo del mismo repo, en otra
// carpeta y otra rama, que comparte el .git: el worker puede romper lo que quiera ahí sin tocar la copia
// de la persona. Queda en el runtime, fuera del repo.
//
// Los que editan parten de la rama del run (lo que ya hicieron los anteriores) y no de HEAD. Un worker de
// solo lectura usa la carpeta real, salvo que ya haya un run: ahí revisa una copia del run, para ver lo
// que se hizo.
func (m *Service) prepareDir(j *Job) error {
	if j.Worktree != "" {
		return nil
	}
	top, err := gitx.Run(j.Cwd, 10*time.Second, nil, "rev-parse", "--show-toplevel")
	if err != nil {
		if j.Mode == "read" {
			return nil
		}
		return errors.New("no es un repo git")
	}
	repo := strings.TrimSpace(string(top))
	rel, _ := filepath.Rel(repo, j.Cwd)
	wt := filepath.Join(m.host.Runtime(), "worktrees", j.ID)

	m.integ.Lock()
	defer m.integ.Unlock()
	var args []string
	branch := ""
	if j.Mode == "read" {
		run := m.RunFor(j.Orch, repo)
		if run == nil {
			return nil
		}
		args = []string{"worktree", "add", "--detach", wt, run.Branch}
	} else {
		run, err := m.ensureRun(j.Orch, repo)
		if err != nil {
			return err
		}
		branch = "cpm/" + j.ID
		args = []string{"worktree", "add", "-b", branch, wt, run.Branch}
	}
	if _, err := gitx.Run(repo, 60*time.Second, nil, args...); err != nil {
		return fmt.Errorf("no pude crear el worktree: %w", err)
	}
	ref, _ := gitx.Run(wt, 10*time.Second, nil, "rev-parse", "HEAD")
	m.mutate(func() {
		j.Repo, j.Worktree, j.Branch, j.Dir, j.BaseRef = repo, wt, branch, filepath.Join(wt, rel), strings.TrimSpace(string(ref))
		m.eventLocked(j, "note", "worktree "+map[bool]string{true: "en la rama " + branch, false: "de solo lectura sobre el run"}[branch != ""])
	})
	return nil
}

// ---------------------------------------------------------------- lanzar

func (m *Service) workerFiles(j *Job) (mcpPath, settingsPath string, err error) {
	dir := filepath.Join(m.host.Runtime(), "workers")
	if err = os.MkdirAll(dir, 0o700); err != nil {
		return
	}
	tok := m.tok("w", j.ID)
	mcp := map[string]any{"mcpServers": map[string]any{"cpm": map[string]any{
		"type": "http", "url": fmt.Sprintf("http://127.0.0.1:%d/mcp/w/%s", m.host.Port(), j.ID),
		"headers": map[string]string{"Authorization": "Bearer " + tok}}}}
	b, _ := json.Marshal(mcp)
	mcpPath = filepath.Join(dir, j.ID+".mcp.json")
	if err = os.WriteFile(mcpPath, b, 0o600); err != nil {
		return
	}
	// El hook es un comando porque así se probó en la Fase 0. curl reenvía el evento y devuelve
	// al stdout lo que contesta el servidor, que es la decisión.
	hook := map[string]any{"type": "command", "timeout": 10, "command": fmt.Sprintf(
		`curl -s --max-time 8 -X POST -H "Authorization: Bearer %s" -H "Content-Type: application/json" --data-binary @- "http://127.0.0.1:%d/hook/worker?job=%s"`,
		tok, m.host.Port(), j.ID)}
	st := map[string]any{"hooks": map[string]any{"PreToolUse": []any{map[string]any{"matcher": "*", "hooks": []any{hook}}}}}
	b, _ = json.Marshal(st)
	settingsPath = filepath.Join(dir, j.ID+".settings.json")
	err = os.WriteFile(settingsPath, b, 0o600)
	return
}

// referencePrompt le avisa al worker qué repos puede leer además del suyo.
func referencePrompt(refs []string) string {
	if len(refs) == 0 {
		return ""
	}
	return "\n\nRepos de referencia (solo lectura; podés leerlos y compararlos, no escribir en ellos):\n- " + strings.Join(refs, "\n- ") + "\n"
}

func (m *Service) workerEnv(p model.Profile) []string {
	var env []string
	for _, kv := range m.host.SessionEnv(p) {
		if !strings.HasPrefix(kv, "CPM_") {
			env = append(env, kv)
		}
	}
	return env
}

// launch arranca (o retoma) el proceso de un worker y lee su salida hasta que termina. Corre en su
// propia goroutine. first es el mensaje inicial; vacío usa la tarea del job.
func (m *Service) launch(id, first string) {
	j, ok := m.Get(id)
	if !ok {
		return
	}
	fail := func(msg string) {
		m.mutate(func() {
			j := m.jobs[id]
			j.Status, j.Err, j.Ended = JobFailed, msg, time.Now().Unix()
			m.eventLocked(j, "error", msg)
		})
	}
	m.mu.Lock()
	jobPtr := m.jobs[id]
	m.mu.Unlock()
	if err := m.prepareDir(jobPtr); err != nil {
		fail(err.Error())
		return
	}
	j, _ = m.Get(id)
	prof, err := m.host.Profile(j.Profile)
	if err != nil {
		fail(err.Error())
		return
	}
	mcpPath, setPath, err := m.workerFiles(&j)
	if err != nil {
		fail(err.Error())
		return
	}
	cfg, _, _ := m.cfgOf(j.Orch)
	refs := cfg.referenceDirs(j.Cwd)
	mode := "acceptEdits"
	if j.Mode == "read" {
		mode = "plan"
	}
	args := []string{"-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
		"--permission-mode", mode, "--permission-prompts", "host", "--permission-prompt-tool", "mcp__cpm__approve",
		"--mcp-config", mcpPath, "--strict-mcp-config", "--settings", setPath,
		"--append-system-prompt", workerRules + rolePrompt(j) + referencePrompt(refs), "--max-budget-usd", fmt.Sprintf("%.2f", cfg.BudgetUSD)}
	if len(refs) > 0 {
		args = append(args, append([]string{"--add-dir"}, refs...)...)
	}
	if j.Model != "" {
		args = append(args, "--model", j.Model)
	}
	if j.Effort != "" {
		args = append(args, "--effort", j.Effort)
	}
	if j.MaxTurns > 0 {
		args = append(args, "--max-turns", strconv.Itoa(j.MaxTurns))
	}
	if j.ClaudeSession != "" {
		args = append(args, "--resume", j.ClaudeSession)
	}
	cmd := exec.Command("claude", args...)
	cmd.Dir, cmd.Env = j.Dir, m.workerEnv(prof)
	procgroup.Own(cmd)
	stdin, err := cmd.StdinPipe()
	if err != nil {
		fail(err.Error())
		return
	}
	stdout, _ := cmd.StdoutPipe()
	var stderr strings.Builder
	cmd.Stderr = &limitedWriter{w: &stderr, n: 4000}
	if err := cmd.Start(); err != nil {
		fail("no pude lanzar claude: " + err.Error())
		return
	}
	procgroup.Adopt(cmd.Process.Pid)
	pr := &proc{cmd: cmd, stdin: stdin}
	m.mu.Lock()
	m.procs[id] = pr
	m.mu.Unlock()

	if first == "" {
		first = j.Task
	}
	m.armTimeout(id, pr, j.TimeoutSec)
	if err := pr.send(first); err != nil {
		fail(err.Error())
		return
	}

	sc := bufio.NewScanner(stdout)
	sc.Buffer(make([]byte, 1<<20), 8<<20)
	for sc.Scan() {
		m.onLine(id, pr, sc.Bytes())
	}
	err = cmd.Wait()
	procgroup.Release(cmd.Process.Pid)
	pr.stop(false)
	m.mu.Lock()
	if m.procs[id] == pr {
		delete(m.procs, id)
	}
	m.mu.Unlock()
	m.mutate(func() {
		j := m.jobs[id]
		if j == nil {
			return
		}
		if IsActive(j.Status) { // murió sin dar resultado
			msg := strings.TrimSpace(stderr.String())
			if msg == "" && err != nil {
				msg = err.Error()
			}
			if msg == "" {
				msg = "el proceso terminó sin resultado"
			}
			j.Status, j.Err, j.Ended = JobFailed, msg, time.Now().Unix()
			m.eventLocked(j, "error", msg)
		}
		for _, a := range j.Pending {
			select {
			case a.ch <- false:
			default:
			}
		}
		j.Pending = []*Approval{}
	})
}

type limitedWriter struct {
	w *strings.Builder
	n int
}

func (l *limitedWriter) Write(p []byte) (int, error) {
	if l.w.Len() < l.n {
		l.w.Write(p[:min(len(p), l.n-l.w.Len())])
	}
	return len(p), nil
}

// armTimeout corta el turno si pasa de su tiempo (el watchdog de Alethe): un worker colgado
// no ocupa un lugar para siempre.
func (m *Service) armTimeout(id string, pr *proc, sec int) {
	pr.mu.Lock()
	defer pr.mu.Unlock()
	if pr.idle != nil {
		pr.idle.Stop()
	}
	if pr.timer != nil {
		pr.timer.Stop()
	}
	pr.timer = time.AfterFunc(time.Duration(sec)*time.Second, func() {
		m.mutate(func() {
			if j := m.jobs[id]; j != nil && IsActive(j.Status) {
				j.Status, j.Ended = JobTimeout, time.Now().Unix()
				m.eventLocked(j, "error", fmt.Sprintf("superó el tiempo máximo (%d s)", sec))
			}
		})
		pr.stop(true)
	})
}

// ---------------------------------------------------------------- salida de claude

type streamLine struct {
	Type      string `json:"type"`
	Subtype   string `json:"subtype"`
	SessionID string `json:"session_id"`
	Message   struct {
		Content []struct {
			Type  string          `json:"type"`
			Text  string          `json:"text"`
			Name  string          `json:"name"`
			Input json.RawMessage `json:"input"`
		} `json:"content"`
	} `json:"message"`
	IsError           bool            `json:"is_error"`
	Result            string          `json:"result"`
	Cost              float64         `json:"total_cost_usd"`
	Turns             int             `json:"num_turns"`
	PermissionDenials json.RawMessage `json:"permission_denials"`
}

var editTools = map[string]bool{"Write": true, "Edit": true, "MultiEdit": true, "NotebookEdit": true}

func toolArg(name string, raw json.RawMessage) string {
	var in map[string]any
	json.Unmarshal(raw, &in)
	for _, k := range []string{"command", "file_path", "path", "pattern", "url", "description"} {
		if s, ok := in[k].(string); ok && s != "" {
			s = strings.Join(strings.Fields(s), " ")
			if r := []rune(s); len(r) > 140 {
				s = string(r[:140]) + "…"
			}
			return s
		}
	}
	return ""
}

func (m *Service) onLine(id string, pr *proc, line []byte) {
	var ev streamLine
	if json.Unmarshal(line, &ev) != nil {
		return
	}
	switch ev.Type {
	case "system":
		if ev.Subtype == "init" && ev.SessionID != "" {
			m.mutate(func() { m.jobs[id].ClaudeSession = ev.SessionID })
		}
	case "assistant":
		m.mutate(func() {
			j := m.jobs[id]
			for _, c := range ev.Message.Content {
				switch c.Type {
				case "text":
					if t := strings.TrimSpace(c.Text); t != "" {
						j.Tail = append(j.Tail, t)
					}
				case "tool_use":
					j.Tool, j.ToolArg = c.Name, toolArg(c.Name, c.Input)
					j.Tail = append(j.Tail, "▸ "+c.Name+" "+j.ToolArg)
					if editTools[c.Name] {
						var in struct {
							P string `json:"file_path"`
							N string `json:"notebook_path"`
						}
						json.Unmarshal(c.Input, &in)
						if in.N != "" {
							in.P = in.N
						}
						if rel, err := filepath.Rel(j.Dir, in.P); err == nil && !safepath.Escapes(rel) {
							addFile(j, rel)
						}
					}
				}
			}
			if len(j.Tail) > 40 {
				j.Tail = j.Tail[len(j.Tail)-40:]
			}
		})
	case "result":
		var denied []json.RawMessage
		json.Unmarshal(ev.PermissionDenials, &denied)
		pr.mu.Lock()
		if pr.timer != nil {
			pr.timer.Stop()
		}
		pr.idle = time.AfterFunc(10*time.Minute, func() { pr.stop(true) })
		pr.mu.Unlock()
		m.mutate(func() {
			j := m.jobs[id]
			if j.Status == JobTimeout || j.Status == jobCancelled {
				return
			}
			j.Cost, j.Turns, j.Result, j.Delivered, j.Ended = ev.Cost, ev.Turns, ev.Result, false, time.Now().Unix()
			if ev.IsError {
				j.Status, j.Err = JobFailed, ev.Result
				m.eventLocked(j, "error", firstLine(ev.Result))
			} else {
				j.Status = JobDone
				m.eventLocked(j, "done", "terminó el turno")
			}
		})
		go func() { m.refreshFiles(id); m.integrate(id) }()
	}
}

func addFile(j *Job, rel string) {
	for _, f := range j.Files {
		if f == rel {
			return
		}
	}
	j.Files = append(j.Files, rel)
}

func firstLine(s string) string {
	s = strings.TrimSpace(s)
	if i := strings.IndexByte(s, '\n'); i >= 0 {
		s = s[:i]
	}
	if r := []rune(s); len(r) > 200 {
		s = string(r[:200]) + "…"
	}
	return s
}

// refreshFiles recalcula los archivos tocados mirando el worktree: es más fiel que lo que el worker
// dice haber hecho (un comando de shell también cambia archivos).
func (m *Service) refreshFiles(id string) {
	j, ok := m.Get(id)
	if !ok || j.Worktree == "" {
		return
	}
	out, err := gitx.Run(j.Worktree, 15*time.Second, nil, "status", "--porcelain", "-uall")
	if err != nil {
		return
	}
	var files []string
	for _, l := range strings.Split(string(out), "\n") {
		if len(l) > 3 {
			files = append(files, strings.Trim(strings.TrimSpace(l[3:]), `"`))
		}
	}
	m.mutate(func() {
		if jj := m.jobs[id]; jj != nil {
			jj.Files = append([]string{}, files...)
		}
	})
}

// send le escribe a un worker: si el proceso sigue vivo, un mensaje más; si no, se retoma la
// conversación con --resume.
func (m *Service) send(id, text string) error {
	j, ok := m.Get(id)
	if !ok {
		return errors.New("worker desconocido")
	}
	if IsActive(j.Status) || j.Status == JobQueued {
		return errors.New("el worker está trabajando: esperá a que termine el turno (check) o cancelalo")
	}
	if j.Discarded || j.Applied {
		return errors.New("el worker ya fue aplicado o descartado")
	}
	cfg, _, _ := m.cfgOf(j.Orch)
	m.mu.Lock()
	pr := m.procs[id]
	active := m.activeLocked(j.Orch)
	m.mu.Unlock()
	if active >= cfg.MaxParallel {
		return fmt.Errorf("ya hay %d workers trabajando (tope %d)", active, cfg.MaxParallel)
	}
	m.mutate(func() {
		jj := m.jobs[id]
		jj.Status, jj.Ended, jj.Result, jj.Err, jj.Delivered = jobRunning, 0, "", "", false
		m.eventLocked(jj, "start", "mensaje nuevo: "+firstLine(text))
	})
	if pr != nil {
		m.armTimeout(id, pr, j.TimeoutSec)
		if err := pr.send(text); err == nil {
			return nil
		}
	}
	go m.launch(id, text)
	return nil
}

// ---------------------------------------------------------------- el hook de reglas

var (
	gitBlockRe = regexp.MustCompile(`(?i)(^|[\s;&|(` + "`" + `])git\s+(\S+\s+)*?(commit|push|tag|merge|rebase|reset|checkout|switch|stash|pull|fetch|clean|am|cherry-pick|revert|worktree|remote|config|branch|restore|update-ref|filter-branch|gc|reflog)(\s|$)`)
	badCmdRe   = regexp.MustCompile(`(?i)(^|[\s;&|(` + "`" + `])(sudo|su|ssh|scp|rsync|doas|systemctl|shutdown|reboot|mkfs|dd|chmod\s+-R|chown)\b|rm\s+(-\S*\s+)*-\S*[rf]|(curl|wget)[^|]*\|\s*(ba|z)?sh|>\s*/(etc|usr|bin|boot)/|/dev/tcp/`)
	safeCmdRe  = regexp.MustCompile(`^(ls|cat|head|tail|wc|pwd|date|echo|grep|rg|find|tree|diff|sort|uniq|stat|file|which|sed -n|go (test|build|vet|fmt|list|mod (tidy|download))|npm (test|run (test|build|lint|typecheck)|ls)|npx (tsc|eslint|prettier)|dotnet (build|test|restore)|cargo (test|build|check)|pytest|python3? -m (pytest|unittest)|git (status|diff|log|show|add|ls-files|rev-parse|branch --show-current))\b`)
	// Separadores de un comando compuesto (a && b; c | d). Cada tramo se evalúa por separado.
	cmdSplitRe = regexp.MustCompile(`&&|\|\||;|\|`)
	// Lo que impide aprobar solo aunque cada tramo sea seguro: sustitución, redirecciones a archivos, escrituras de find/sort.
	unsafeBitsRe = regexp.MustCompile("[`<>\\\n]|\\$\\(|\\$\\{|\\s-(exec|execdir|delete|fprint\\w*|ok)\\b|\\bsort\\s+(\\S+\\s+)*-o\\b")
	shellMeta    = regexp.MustCompile("[;&|`$<>(){}\\\\\\n]")
)

type hookDecision struct {
	deny   bool
	reason string
}

// workerHook decide las reglas duras de un worker. Se ejecuta antes de cada herramienta, también con
// permisos abiertos. Lo que no se prohíbe acá sigue al canal de aprobación.
//
// No es un límite estanco: un shell puede esquivar un patrón de texto. Lo que de verdad protege el
// repo es el worktree; esto frena lo previsible y deja registro.
func (m *Service) workerHook(j Job, tool string, in map[string]any) hookDecision {
	str := func(k string) string { s, _ := in[k].(string); return s }
	if j.Mode == "read" && (editTools[tool]) {
		return hookDecision{true, "este worker es de solo lectura"}
	}
	if editTools[tool] {
		p := str("file_path")
		if p == "" {
			p = str("notebook_path")
		}
		p, native := nativePath(p)
		if !filepath.IsAbs(p) && native {
			p = filepath.Join(j.Dir, p)
		}
		p = filepath.Clean(p)
		if rel, err := filepath.Rel(j.Dir, p); !native || err != nil || safepath.Escapes(rel) {
			return hookDecision{true, "solo se puede escribir dentro de " + j.Dir}
		}
		if sensitive.Re.MatchString(p) || strings.Contains(filepath.ToSlash(p), "/.git/") {
			return hookDecision{true, "archivo reservado"}
		}
		if rel, _ := filepath.Rel(j.Dir, p); j.Mode == "test" && !testPathRe.MatchString(filepath.ToSlash(rel)) {
			return hookDecision{true, "este worker solo puede escribir archivos de prueba (carpeta tests/ o nombres *_test, *.spec, *.test); reportá lo que falla en el código en vez de cambiarlo"}
		}
	}
	for _, k := range []string{"file_path", "path", "notebook_path"} {
		if p := str(k); p != "" && sensitive.Re.MatchString(p) {
			return hookDecision{true, "archivo reservado (claves o credenciales)"}
		}
	}
	if tool == "Bash" {
		c := str("command")
		switch {
		case gitBlockRe.MatchString(c):
			return hookDecision{true, "git que cambia el repo no está permitido: los commits y el merge los hace la persona desde el tablero"}
		case badCmdRe.MatchString(c), winBadCmd(c):
			return hookDecision{true, "comando no permitido para un worker"}
		case sensitive.Re.MatchString(c) || strings.Contains(c, ".claude"):
			return hookDecision{true, "el comando toca archivos reservados"}
		}
	}
	return hookDecision{}
}

// ---------------------------------------------------------------- aprobaciones

const approveWait = 50 * time.Second // por debajo del corte de ~60 s que se vio en la Fase 0

// safeCompound dice si un comando, simple o compuesto con && ; |, solo lee o corre pruebas dentro de dir.
// Sin esto cada `cd carpeta && wc -l *.mjs; head x` pedía permiso a mano por traer un ; o un &&.
// `cd` se acepta solo si queda dentro de la carpeta de trabajo del worker.
func safeCompound(c, dir string) bool {
	c = strings.TrimSpace(strings.ReplaceAll(c, "2>&1", ""))
	if c == "" || unsafeBitsRe.MatchString(c) {
		return false
	}
	for _, seg := range cmdSplitRe.Split(c, -1) {
		seg = strings.TrimSpace(seg)
		if seg == "" {
			return false
		}
		if rest, ok := strings.CutPrefix(seg, "cd "); ok {
			t := strings.Trim(strings.TrimSpace(rest), `"'`)
			if t == "" || strings.ContainsAny(t, " $~*?") {
				return false
			}
			t, native := nativePath(t)
			if !filepath.IsAbs(t) && native {
				t = filepath.Join(dir, t)
			}
			if rel, err := filepath.Rel(dir, filepath.Clean(t)); !native || err != nil || safepath.Escapes(rel) {
				return false
			}
			continue
		}
		if !(safeCmdRe.MatchString(seg) || confinedCmd(seg, dir)) || strings.ContainsAny(seg, "&") {
			return false
		}
	}
	return true
}

// approve contesta el pedido de permiso de un worker. Lo seguro se aprueba solo; el resto espera a la
// persona en el tablero. Si no contesta a tiempo se deniega y el worker puede volver a pedirlo.
func (m *Service) approve(id string, args map[string]any) map[string]any {
	tool, _ := args["tool_name"].(string)
	input, _ := args["input"].(map[string]any)
	var cmd, pattern string
	if tool == "Bash" {
		cmd, _ = input["command"].(string)
		j, _ := m.Get(id)
		// Reglas fijas primero (lectura, pruebas, archivos dentro del worktree), después lo que la persona
		// dejó permitido «siempre» para este orquestador.
		if safeCompound(cmd, j.Dir) || m.allowed(j.Orch, cmd) {
			return map[string]any{"behavior": "allow", "updatedInput": input}
		}
		pattern, _ = allowPattern(cmd)
	}
	if tool == "Read" || tool == "Glob" || tool == "Grep" || tool == "LS" || tool == "TodoWrite" {
		return map[string]any{"behavior": "allow", "updatedInput": input}
	}
	summary := tool + " " + toolArg(tool, mustJSON(input))
	ap := &Approval{ID: newID(), Tool: tool, Summary: summary, Pattern: pattern, cmd: cmd, At: time.Now().Unix(), ch: make(chan bool, 1)}
	m.mutate(func() {
		j := m.jobs[id]
		j.Status = jobWaiting
		j.Pending = append(j.Pending, ap)
		m.eventLocked(j, "approval", summary)
	})
	var allowed, answered bool
	select {
	case allowed = <-ap.ch:
		answered = true
	case <-time.After(approveWait):
	}
	m.mutate(func() {
		j := m.jobs[id]
		for i, x := range j.Pending {
			if x == ap {
				j.Pending = append(j.Pending[:i], j.Pending[i+1:]...)
				break
			}
		}
		if j.Status == jobWaiting && len(j.Pending) == 0 {
			j.Status = jobRunning
		}
		switch {
		case !answered:
			m.eventLocked(j, "rejected", "sin respuesta: "+summary)
		case allowed:
			m.eventLocked(j, "approved", summary)
		default:
			m.eventLocked(j, "rejected", summary)
		}
	})
	switch {
	case allowed:
		return map[string]any{"behavior": "allow", "updatedInput": input}
	case !answered:
		return map[string]any{"behavior": "deny", "message": "La persona no contestó a tiempo. Si es imprescindible, pedilo de nuevo; si no, seguí sin eso."}
	}
	return map[string]any{"behavior": "deny", "message": "La persona denegó este permiso. Buscá otra forma o explicá qué quedó sin hacer."}
}

func mustJSON(v any) json.RawMessage { b, _ := json.Marshal(v); return b }

// Answer resuelve un pedido desde la interfaz. Con always, además del permiso de ahora se recuerda el
// prefijo del comando para este orquestador, así no se vuelve a preguntar.
func (m *Service) Answer(jobID, apID string, allow, always bool) error {
	m.mu.Lock()
	j, ok := m.jobs[jobID]
	if !ok {
		m.mu.Unlock()
		return errors.New("worker desconocido")
	}
	for _, a := range j.Pending {
		if a.ID == apID {
			select {
			case a.ch <- allow:
			default:
			}
			orch, pattern := j.Orch, a.Pattern
			m.mu.Unlock()
			if allow && always && pattern != "" {
				m.allowAdd(orch, pattern)
			}
			return nil
		}
	}
	m.mu.Unlock()
	return errors.New("ese pedido ya no está")
}

// PreToolUse decide si un worker puede usar una herramienta. Si la rechaza, lo deja anotado en el job (cuenta y evento) y
// devuelve el motivo. Un job desconocido no se frena: este chequeo es para los workers del servidor, no para otros claude.
func (m *Service) PreToolUse(jobID, tool string, input map[string]any) (reason string, denied bool) {
	j, ok := m.Get(jobID)
	if !ok {
		return "", false
	}
	d := m.workerHook(j, tool, input)
	if !d.deny {
		return "", false
	}
	m.mutate(func() {
		jj := m.jobs[j.ID]
		jj.Denied++
		m.eventLocked(jj, "denied", tool+": "+d.reason)
	})
	return d.reason, true
}

// winBadCmdRe es el equivalente de badCmdRe para Windows: borrado recursivo, formateo, registro, servicios y tareas, y
// PowerShell/cmd lanzados desde Bash para esquivar las reglas de arriba (Remove-Item -Recurse hace lo que rm -rf).
var winBadCmdRe = regexp.MustCompile(`(?i)(^|[\s;&|(` + "`" + `])format\s+[a-z]:|(^|[\s;&|(` + "`" + `])(del|erase)\s+(\S+\s+)*/[sfq]\b|(^|[\s;&|(` + "`" + `])(rd|rmdir)\s+(\S+\s+)*/s\b|` +
	`(^|[\s;&|(` + "`" + `])(remove-item|ri|diskpart|bcdedit|reg|regedit|netsh|sc|schtasks|taskkill|icacls|takeown|cipher|vssadmin|wmic|runas|` +
	`set-executionpolicy|invoke-expression|iex|start-process|new-service|stop-computer|restart-computer)\b|` +
	`(^|[\s;&|(` + "`" + `])(powershell|pwsh|cmd)(\.exe)?\s+(\S+\s+)*(-c|-command|-encodedcommand|-enc|/c|/k)\b`)

// winBadCmd aplica winBadCmdRe solo en Windows: palabras como «reg» o «sc» son comandos comunes en otros sistemas.
func winBadCmd(c string) bool { return runtime.GOOS == "windows" && winBadCmdRe.MatchString(c) }
