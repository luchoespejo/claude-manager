package orch

import (
	"crypto/hmac"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"sync"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/safepath"
)

// Orquestador: una sesión de Claude (la que escribe la persona) con herramientas MCP para repartir
// trabajo en workers. Un worker es un proceso `claude -p` sin pantalla, dueño de este servidor, que
// corre en su propio git worktree y bajo un hook que decide qué puede hacer. Ver docs/ARQUITECTURA.md.

const (
	JobQueued      = "queued"
	jobRunning     = "running"
	jobWaiting     = "waiting" // espera una respuesta de la persona a un pedido de permiso
	JobDone        = "done"    // terminó el turno; el proceso sigue vivo un rato por si llega otro mensaje
	JobFailed      = "failed"
	jobCancelled   = "cancelled"
	JobTimeout     = "timeout"
	jobInterrupted = "interrupted" // el servidor se reinició mientras corría
)

// Config son los límites de un orquestador. Se eligen al crearlo y valen solo para él.
type Config struct {
	MaxParallel int `json:"maxParallel"` // workers a la vez
	MaxTotal    int `json:"maxTotal"`    // workers que puede lanzar en toda su vida
	TimeoutSec  int `json:"timeoutSec"`  // tiempo máximo de cada worker
	// MaxTurns son los pasos de cada worker: una vuelta con el modelo (leer, editar o correr algo). Mide
	// trabajo, no mensajes; el consumo real del plan se controla con QuotaPct.
	MaxTurns  int      `json:"maxTurns"`
	Mode      string   `json:"mode"`      // permisos por defecto de una tarea: edit | read
	Accounts  []string `json:"accounts"`  // cuentas que puede usar además de la suya
	QuotaPct  int      `json:"quotaPct"`  // desde este % de la ventana de 5 h se redirige o se rechaza
	BudgetUSD float64  `json:"budgetUsd"` // tope de gasto de cada worker
	// Folders son carpetas extra donde puede trabajar además de la de su sesión: el back, el front y
	// los tests pueden vivir en repos distintos. Roles limita qué roles puede usar (vacío = todos).
	Folders []string `json:"folders"`
	Roles   []string `json:"roles"`
	// Repos fija qué roles pueden trabajar en cada carpeta y cuáles son solo de lectura. Lo hace cumplir el
	// servidor al encolar: no depende de que el orquestador (un Claude) respete un texto. Una carpeta sin
	// regla acepta cualquier rol.
	Repos []RepoRule `json:"repos"`
	// Stages ordena los roles en etapas (desarrollo, pruebas, revisión): el servidor no deja lanzar un
	// rol de una etapa mientras la anterior no termine ni se integre. Vacío = sin orden impuesto.
	// MaxRounds limita cuántas veces se puede volver a una etapa anterior (retrabajo).
	Stages    [][]string `json:"stages"`
	MaxRounds int        `json:"maxRounds"`
	// Coordinator cambia las instrucciones del orquestador: en vez de planificar etapas, coordina a pocos
	// workers por área, define criterios de aceptación y los verifica. No cambia ningún límite del servidor.
	Coordinator bool `json:"coordinator,omitempty"`
	// RoleTune ajusta un rol solo para esta corrida (modelo, esfuerzo, pasos), sin tocar el rol de la biblioteca.
	RoleTune map[string]RoleTune `json:"roleTune,omitempty"`
}

// RoleTune son los ajustes de un rol para una corrida. Vacío o cero = lo que dice el rol.
type RoleTune struct {
	Model    string `json:"model,omitempty"`
	Effort   string `json:"effort,omitempty"`
	MaxTurns int    `json:"maxTurns,omitempty"`
}

// apply pisa del rol lo que la corrida ajustó.
func (t RoleTune) apply(r model.Role) model.Role {
	if t.Model != "" {
		r.Model = t.Model
	}
	if t.Effort != "" {
		r.Effort = t.Effort
	}
	if t.MaxTurns != 0 {
		r.MaxTurns = t.MaxTurns
	}
	return r
}

// tuned devuelve el rol con los ajustes de esta corrida.
func (c Config) tuned(r model.Role) model.Role {
	if t, ok := c.RoleTune[r.Name]; ok {
		return t.apply(r)
	}
	return r
}

// RepoRule es la regla de una carpeta de trabajo. Roles vacío = cualquier rol puede trabajar ahí.
type RepoRule struct {
	Path     string   `json:"path"`
	ReadOnly bool     `json:"readOnly"` // solo workers con mode=read
	Roles    []string `json:"roles"`
	// Access fija, rol por rol, cómo trabaja ese rol en esta carpeta: "edit" o "read". Un rol sin entrada usa
	// el modo que trae el rol. Así el mismo rol puede editar en un repo y solo leer en otro.
	Access map[string]string `json:"access,omitempty"`
}

func defaultOrchConfig() Config {
	return Config{MaxParallel: 3, MaxTotal: 20, TimeoutSec: 900, MaxTurns: 40, Mode: "edit", QuotaPct: 80, BudgetUSD: 1, Folders: []string{}, Roles: []string{}, Repos: []RepoRule{}, Stages: [][]string{}, MaxRounds: 2}
}

// Topes de un orquestador. Son bajos a propósito: más workers a la vez gastan la ventana del plan sin que el trabajo
// salga mejor. La interfaz de la PC y la del celular usan estos mismos valores como extremo de sus barras.
const (
	maxParallelCap = 4
	maxTotalCap    = 6
	maxTimeoutSec  = 1800
	maxTurnsCap    = 100
	maxQuotaPct    = 90
	maxRoundsCap   = 3
)

func clampInt(v, lo, hi, def int) int {
	if v == 0 {
		return def
	}
	return min(max(v, lo), hi)
}

// NormalizeShape ajusta lo que no depende de la máquina: números, modo, roles y etapas. Lo usan
// también las plantillas, que se guardan sin carpetas ni cuentas.
func (c *Config) NormalizeShape() {
	d := defaultOrchConfig()
	c.MaxParallel = clampInt(c.MaxParallel, 1, maxParallelCap, d.MaxParallel)
	c.MaxTotal = clampInt(c.MaxTotal, 1, maxTotalCap, d.MaxTotal)
	c.TimeoutSec = clampInt(c.TimeoutSec, 60, maxTimeoutSec, d.TimeoutSec)
	c.MaxTurns = clampInt(c.MaxTurns, 5, maxTurnsCap, d.MaxTurns)
	c.QuotaPct = clampInt(c.QuotaPct, 50, maxQuotaPct, d.QuotaPct)
	if c.Mode != "read" && c.Mode != "test" {
		c.Mode = "edit"
	}
	if c.BudgetUSD <= 0 {
		c.BudgetUSD = d.BudgetUSD
	}
	c.BudgetUSD = min(max(c.BudgetUSD, 0.1), 20)
	c.MaxRounds = clampInt(c.MaxRounds, 1, maxRoundsCap, 2)
	var stages [][]string
	for _, g := range c.Stages {
		var grp []string
		for _, r := range g {
			if r = strings.TrimSpace(r); NameRe.MatchString(r) && !slices.Contains(grp, r) && len(grp) < 6 {
				grp = append(grp, r)
			}
		}
		if len(grp) > 0 && len(stages) < 6 {
			stages = append(stages, grp)
		}
	}
	if stages == nil {
		stages = [][]string{}
	}
	c.Stages = stages
	if c.Roles == nil {
		c.Roles = []string{}
	}
	c.Repos = cleanRepos(c.Repos, false)
	c.Folders = cleanPaths(c.Folders, false)
	tune := map[string]RoleTune{}
	for name, t := range c.RoleTune {
		if !NameRe.MatchString(name) || len(tune) >= 30 {
			continue
		}
		if (t.Model != "" && !model.ValidModel(t.Model)) || (t.Effort != "" && !model.ValidEffort(t.Effort)) {
			continue
		}
		t.MaxTurns = min(max(t.MaxTurns, 0), maxTurnsCap)
		if t.MaxTurns != 0 && t.MaxTurns < 5 {
			t.MaxTurns = 5
		}
		tune[name] = t
	}
	c.RoleTune = tune
}

// cleanPaths deja rutas absolutas y sin repetir. Con disk=true además exige que existan (y resuelve enlaces).
func cleanPaths(in []string, disk bool) []string {
	out := []string{}
	for _, f := range in {
		f = filepath.Clean(expand(strings.TrimSpace(f)))
		if !filepath.IsAbs(f) {
			continue
		}
		if disk {
			if !isDir(f) {
				continue
			}
			if real, err := filepath.EvalSymlinks(f); err == nil {
				f = real
			}
		}
		if !slices.Contains(out, f) && len(out) < 10 {
			out = append(out, f)
		}
	}
	return out
}

// cleanRepos normaliza las reglas por carpeta: ruta absoluta, sin repetir, roles con nombre válido.
func cleanRepos(in []RepoRule, disk bool) []RepoRule {
	out := []RepoRule{}
	seen := map[string]bool{}
	for _, r := range in {
		ps := cleanPaths([]string{r.Path}, disk)
		if len(ps) == 0 || seen[ps[0]] || len(out) >= 10 {
			continue
		}
		seen[ps[0]] = true
		roles := []string{}
		for _, n := range r.Roles {
			if n = strings.TrimSpace(n); NameRe.MatchString(n) && !slices.Contains(roles, n) {
				roles = append(roles, n)
			}
		}
		access := map[string]string{}
		for n, a := range r.Access {
			if n = strings.TrimSpace(n); NameRe.MatchString(n) && (a == "edit" || a == "read") && len(access) < 30 {
				access[n] = a
			}
		}
		rule := RepoRule{Path: ps[0], ReadOnly: r.ReadOnly, Roles: roles}
		if len(access) > 0 {
			rule.Access = access
		}
		out = append(out, rule)
	}
	return out
}

// ruleFor devuelve la regla más específica (la ruta más larga) que contiene a dir, o nil.
func (c Config) ruleFor(dir string) *RepoRule {
	var best *RepoRule
	for i := range c.Repos {
		r := &c.Repos[i]
		rel, err := filepath.Rel(r.Path, dir)
		if err != nil || safepath.Escapes(rel) {
			continue
		}
		if best == nil || len(r.Path) > len(best.Path) {
			best = r
		}
	}
	return best
}

// reposFor lista las carpetas donde el rol puede trabajar. Sin rol, solo las que no restringen roles.
func (c Config) reposFor(role string) []string {
	out := []string{}
	for _, r := range c.Repos {
		if len(r.Roles) == 0 || (role != "" && slices.Contains(r.Roles, role)) {
			out = append(out, r.Path)
		}
	}
	return out
}

// modeIn devuelve el modo con que el rol trabaja en cwd. Si la carpeta fija cómo trabaja ese rol, manda la
// carpeta: "read" siempre baja a solo lectura, y "edit" sube un rol que de por sí solo lee. Un rol de pruebas
// que la carpeta deja en "edit" sigue siendo de pruebas: ese modo ya escribe, pero solo pruebas.
func (c Config) modeIn(cwd, role, mode string) string {
	r := c.ruleFor(cwd)
	if r == nil || role == "" {
		return mode
	}
	switch r.Access[role] {
	case "read":
		return "read"
	case "edit":
		if mode == "read" {
			return "edit"
		}
	}
	return mode
}

// checkRepo aplica la regla de la carpeta donde va a trabajar el worker.
func (c Config) checkRepo(cwd, role, mode string) error {
	r := c.ruleFor(cwd)
	if r == nil {
		return nil
	}
	if len(r.Roles) > 0 && !slices.Contains(r.Roles, role) {
		who := "un worker sin rol"
		if role != "" {
			who = fmt.Sprintf("el rol %q", role)
		}
		return fmt.Errorf("en %s solo pueden trabajar: %s; %s no. Carpetas donde sí puede: %s",
			r.Path, strings.Join(r.Roles, ", "), who, joinOrNone(c.reposFor(role)))
	}
	if r.ReadOnly && mode != "read" {
		return fmt.Errorf("%s es solo de lectura: lanzá un worker con mode=read (o un rol que solo lea)", r.Path)
	}
	return nil
}

// referenceDirs son los repos de solo lectura que no contienen a cwd. Cualquier worker los puede leer como
// referencia (por ejemplo, un MCP viejo para comparar), aunque su rol no pueda lanzarse ahí; escribir
// sigue prohibido por el hook, que solo deja escribir dentro de la carpeta del propio worker.
func (c Config) referenceDirs(cwd string) []string {
	out := []string{}
	for _, r := range c.Repos {
		if !r.ReadOnly {
			continue
		}
		if rel, err := filepath.Rel(r.Path, cwd); err == nil && !safepath.Escapes(rel) {
			continue
		}
		out = append(out, r.Path)
	}
	return out
}

func joinOrNone(l []string) string {
	if len(l) == 0 {
		return "ninguna"
	}
	return strings.Join(l, ", ")
}

// Normalize deja la configuración dentro de rangos razonables y con cuentas y carpetas que existen.
func (c *Config) Normalize(known []model.Profile) {
	c.NormalizeShape()
	c.Repos = cleanRepos(c.Repos, true)
	c.Folders = cleanPaths(c.Folders, true)
	for _, r := range c.Repos { // una carpeta con regla también es una carpeta habilitada
		if !slices.Contains(c.Folders, r.Path) && len(c.Folders) < 10 {
			c.Folders = append(c.Folders, r.Path)
		}
	}
	var ok []string
	for _, a := range c.Accounts {
		for _, p := range known {
			if p.Name == a {
				ok = append(ok, a)
				break
			}
		}
	}
	if ok == nil {
		ok = []string{}
	}
	c.Accounts = ok
	if c.Roles == nil {
		c.Roles = []string{}
	}
}

// Approval es un permiso que un worker pidió y que la persona todavía no contestó.
type Approval struct {
	ID      string `json:"id"`
	Tool    string `json:"tool"`
	Summary string `json:"summary"`
	// Pattern es el prefijo que se recordaría con «permitir siempre»; vacío si el comando no es simple y
	// por lo tanto no se puede dejar permitido de forma permanente.
	Pattern string `json:"pattern,omitempty"`
	At      int64  `json:"at"`
	ch      chan bool
	cmd     string
}

type JobEvent struct {
	T    int64  `json:"t"`
	Kind string `json:"kind"` // start | denied | approval | approved | rejected | done | error | note
	Text string `json:"text"`
}

// Job es un worker: lo que se le pidió, dónde corre y cómo va. Todo se guarda en jobs.json salvo los
// procesos (ver Orch.procs).
type Job struct {
	ID            string      `json:"id"`
	Orch          string      `json:"orch"` // id de la sesión orquestadora
	Name          string      `json:"name"`
	Task          string      `json:"task"`
	Profile       string      `json:"profile"`
	Model         string      `json:"model,omitempty"`
	Effort        string      `json:"effort,omitempty"`
	Mode          string      `json:"mode"` // edit | read | test
	Role          string      `json:"role,omitempty"`
	Rules         string      `json:"-"`   // reglas ya armadas del rol, se agregan al prompt del worker
	Cwd           string      `json:"cwd"` // carpeta del proyecto donde se pidió
	Dir           string      `json:"dir"` // donde corre de verdad (el worktree, si lo hay)
	Repo          string      `json:"repo,omitempty"`
	Worktree      string      `json:"worktree,omitempty"`
	Branch        string      `json:"branch,omitempty"`
	Status        string      `json:"status"`
	TimeoutSec    int         `json:"timeoutSec"`
	MaxTurns      int         `json:"maxTurns,omitempty"`
	Created       int64       `json:"created"`
	Started       int64       `json:"started,omitempty"`
	Ended         int64       `json:"ended,omitempty"`
	Tool          string      `json:"tool,omitempty"` // lo último que hizo
	ToolArg       string      `json:"toolArg,omitempty"`
	Result        string      `json:"result,omitempty"`
	Err           string      `json:"err,omitempty"`
	Tail          []string    `json:"tail"`
	Cost          float64     `json:"cost"`
	Turns         int         `json:"turns"`
	ClaudeSession string      `json:"claudeSession,omitempty"`
	Files         []string    `json:"files"`
	Denied        int         `json:"denied"`
	Pending       []*Approval `json:"pending"`
	Events        []JobEvent  `json:"events"`
	EventsN       int         `json:"eventsN,omitempty"` // cuántos eventos hay en total; solo se completa en view()
	Delivered     bool        `json:"delivered"`         // el orquestador ya leyó el resultado de este turno
	Integrated    bool        `json:"integrated"`        // ya unido a la rama del run
	Conflict      []string    `json:"conflict,omitempty"`
	BaseRef       string      `json:"baseRef,omitempty"`
	Stage         int         `json:"stage,omitempty"` // etapa del flujo (1…), 0 si no hay
	Rework        bool        `json:"rework,omitempty"`
	Applied       bool        `json:"applied"`
	Discarded     bool        `json:"discarded"`
	Note          string      `json:"note,omitempty"` // por ejemplo, el reparto entre cuentas
}

// Service junta los jobs de todos los orquestadores y decide quién arranca.
type Service struct {
	host  Host // todo lo que necesita del resto del servidor (ver orch_host.go)
	mu    sync.Mutex
	jobs  map[string]*Job
	order []string
	procs map[string]*proc
	runs  map[string]*Run     // orquestador|repo -> run abierto
	allow map[string][]string // orquestador -> prefijos de comando que la persona dejó permitidos «siempre»
	integ sync.Mutex          // serializa lo que toca ramas: crear runs y unir workers
	bmu   sync.Mutex
	bcast chan struct{} // se cierra y se rehace en cada cambio: despierta a los `check` que esperan
	path  string
	saveT *time.Timer
}

func New(h Host) *Service {
	m := &Service{host: h, jobs: map[string]*Job{}, procs: map[string]*proc{}, runs: map[string]*Run{}, allow: map[string][]string{}, bcast: make(chan struct{}),
		path: filepath.Join(h.Runtime(), "jobs.json")}
	var file struct {
		Jobs  []*Job              `json:"jobs"`
		Runs  []*Run              `json:"runs"`
		Allow map[string][]string `json:"allow"`
	}
	readJSONFile(m.path, &file)
	if file.Allow != nil {
		m.allow = file.Allow
	}
	for _, r := range file.Runs {
		m.runs[runKey(r.Orch, r.Repo)] = r
	}
	for _, j := range file.Jobs {
		if j.Status == JobQueued || j.Status == jobRunning || j.Status == jobWaiting {
			j.Status, j.Pending, j.Ended = jobInterrupted, nil, time.Now().Unix()
			m.eventLocked(j, "note", "el servidor se reinició: el worker quedó interrumpido (se puede retomar con send)")
		}
		m.jobs[j.ID] = j
		m.order = append(m.order, j.ID)
	}
	return m
}

func (m *Service) eventLocked(j *Job, kind, text string) {
	j.Events = append(j.Events, JobEvent{T: time.Now().Unix(), Kind: kind, Text: text})
	if len(j.Events) > 60 {
		j.Events = j.Events[len(j.Events)-60:]
	}
}

// mutate es la única forma de cambiar un job: bajo el candado, y después avisa a quien espera, a las
// ventanas y al disco. Así ninguna ruta se olvida de avisar.
func (m *Service) mutate(fn func()) {
	m.mu.Lock()
	fn()
	m.scheduleLocked()
	m.mu.Unlock()
	m.bmu.Lock()
	close(m.bcast)
	m.bcast = make(chan struct{})
	m.bmu.Unlock()
	m.host.Changed()
	m.saveSoon()
}

func (m *Service) waitCh() chan struct{} {
	m.bmu.Lock()
	defer m.bmu.Unlock()
	return m.bcast
}

func (m *Service) saveSoon() {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.saveT != nil {
		return
	}
	m.saveT = time.AfterFunc(400*time.Millisecond, func() {
		m.mu.Lock()
		m.saveT = nil
		list := make([]*Job, 0, len(m.order))
		for _, id := range m.order {
			c := *m.jobs[id]
			list = append(list, &c)
		}
		runs := make([]*Run, 0, len(m.runs))
		for _, r := range m.runs {
			c := *r
			runs = append(runs, &c)
		}
		allow := make(map[string][]string, len(m.allow))
		for k, v := range m.allow {
			allow[k] = append([]string(nil), v...)
		}
		m.mu.Unlock()
		b, _ := json.MarshalIndent(map[string]any{"jobs": list, "runs": runs, "allow": allow}, "", " ")
		tmp := m.path + ".tmp"
		if os.WriteFile(tmp, b, 0o600) == nil {
			os.Rename(tmp, m.path)
		}
	})
}

// view devuelve copias para la interfaz.
// viewKeep: cuántos pasos y eventos por job viajan en el estado (lo mismo que dibuja la pantalla: static/js/orquestador/orch.js).
const viewKeep = 14

func (m *Service) View() []Job {
	m.mu.Lock()
	defer m.mu.Unlock()
	out := make([]Job, 0, len(m.order))
	for _, id := range m.order {
		c := *m.jobs[id]
		c.Pending = append([]*Approval(nil), c.Pending...)
		// La pantalla solo dibuja los últimos pasos y eventos de cada job; mandarlos todos en cada refresco eran cientos de KB.
		c.EventsN = len(c.Events)
		if len(c.Tail) > viewKeep {
			c.Tail = c.Tail[len(c.Tail)-viewKeep:]
		}
		if len(c.Events) > viewKeep {
			c.Events = c.Events[len(c.Events)-viewKeep:]
		}
		out = append(out, c)
	}
	return out
}

func (m *Service) Get(id string) (Job, bool) {
	m.mu.Lock()
	defer m.mu.Unlock()
	j, ok := m.jobs[id]
	if !ok {
		return Job{}, false
	}
	return *j, true
}

// ---------------------------------------------------------------- autenticación de las rutas

// tok es la clave de un orquestador ("o") o de un worker ("w"): sale de la clave de la app y del id,
// así lo que queda escrito en el archivo de un worker no sirve para nada más que para ese worker.
func (m *Service) tok(kind, id string) string {
	h := hmac.New(sha256.New, []byte(m.host.Secret()))
	h.Write([]byte(kind + ":" + id))
	return hex.EncodeToString(h.Sum(nil))
}

// AuthOK valida las rutas que llama claude y no el navegador: /mcp/o/<id>, /mcp/w/<id> y /hook/worker.
func (m *Service) AuthOK(r *http.Request) bool {
	var kind, id string
	switch {
	case strings.HasPrefix(r.URL.Path, "/mcp/o/"):
		kind, id = "o", strings.TrimPrefix(r.URL.Path, "/mcp/o/")
	case strings.HasPrefix(r.URL.Path, "/mcp/w/"):
		kind, id = "w", strings.TrimPrefix(r.URL.Path, "/mcp/w/")
	case r.URL.Path == "/hook/worker":
		kind, id = "w", r.URL.Query().Get("job")
	default:
		return false
	}
	got := strings.TrimPrefix(r.Header.Get("Authorization"), "Bearer ")
	return id != "" && got != "" && subtle.ConstantTimeCompare([]byte(got), []byte(m.tok(kind, id))) == 1
}

// ---------------------------------------------------------------- límites y reparto

func (m *Service) cfgOf(orch string) (Config, model.Profile, bool) {
	s, ok := m.host.Session(orch)
	if !ok || s.Config == nil {
		return Config{}, model.Profile{}, false
	}
	p, err := m.host.Profile(s.Profile)
	if err != nil {
		return Config{}, model.Profile{}, false
	}
	return *s.Config, p, true
}

func IsActive(st string) bool { return st == jobRunning || st == jobWaiting }

func (m *Service) activeLocked(orch string) int {
	n := 0
	for _, j := range m.jobs {
		if IsActive(j.Status) && (orch == "" || j.Orch == orch) {
			n++
		}
	}
	return n
}

// scheduleLocked arranca los que estén en cola mientras haya lugar: el tope del orquestador y el
// tope global entre todos. Se llama dentro de mutate, así que corre en cada cambio.
func (m *Service) scheduleLocked() {
	global := m.host.GlobalWorkers()
	for _, id := range m.order {
		j := m.jobs[id]
		if j.Status != JobQueued {
			continue
		}
		cfg, _, ok := m.cfgOf(j.Orch)
		if !ok {
			j.Status, j.Ended = jobCancelled, time.Now().Unix()
			m.eventLocked(j, "note", "el orquestador ya no existe")
			continue
		}
		if m.activeLocked(j.Orch) >= cfg.MaxParallel || m.activeLocked("") >= global {
			continue
		}
		j.Status, j.Started = jobRunning, time.Now().Unix()
		m.eventLocked(j, "start", "arrancó")
		go m.launch(j.ID, "")
	}
}

// quotaPct es el uso de la ventana de 5 horas de una cuenta, según la statusline de claude. Sin dato
// (cuenta que no tiene sesiones abiertas o sin plan) devuelve false y no se aplica el límite.
func (m *Service) quotaPct(profile string) (float64, bool) {
	return m.host.FiveHourPct(profile)
}

// pickAccount elige la cuenta de un worker: la pedida (o la del orquestador) si tiene margen; si no,
// otra de las permitidas que lo tenga; si ninguna, rechaza. Devuelve una nota cuando redirige.
func (m *Service) pickAccount(cfg Config, own, requested string) (string, string, error) {
	allowed := []string{own}
	for _, a := range cfg.Accounts {
		if a != own {
			allowed = append(allowed, a)
		}
	}
	first := own
	if requested != "" {
		ok := false
		for _, a := range allowed {
			ok = ok || a == requested
		}
		if !ok {
			return "", "", fmt.Errorf("la cuenta %q no está permitida para este orquestador (permitidas: %s)", requested, strings.Join(allowed, ", "))
		}
		first = requested
	}
	thr := float64(cfg.QuotaPct)
	pct, known := m.quotaPct(first)
	if !known || pct < thr {
		return first, "", nil
	}
	for _, a := range allowed {
		if a == first {
			continue
		}
		if p2, ok := m.quotaPct(a); ok && p2 < thr {
			return a, fmt.Sprintf("redirigido a %s: %s está al %.0f%% de su ventana de 5 h (umbral %d%%)", a, first, pct, cfg.QuotaPct), nil
		}
	}
	return "", "", fmt.Errorf("la cuenta %s está al %.0f%% de su ventana de 5 h (umbral %d%%) y no hay otra con margen", first, pct, cfg.QuotaPct)
}

// ---------------------------------------------------------------- crear, cancelar, soltar

var NameRe = regexp.MustCompile(`^[\p{L}\p{N} ._-]{1,40}$`)

// resolveInside devuelve la carpeta pedida si existe y queda dentro de root (con enlaces resueltos).
func resolveInside(root, p string) (string, error) {
	if p == "" {
		p = "."
	}
	if !filepath.IsAbs(p) {
		p = filepath.Join(root, p)
	}
	real, err := filepath.EvalSymlinks(filepath.Clean(p))
	if err != nil || !isDir(real) {
		return "", errors.New("la carpeta no existe")
	}
	base, err := filepath.EvalSymlinks(root)
	if err != nil {
		return "", err
	}
	rel, err := filepath.Rel(base, real)
	if err != nil || safepath.Escapes(rel) {
		return "", errors.New("la carpeta queda fuera del proyecto del orquestador")
	}
	return real, nil
}

// resolveAny acepta la carpeta si cae dentro de alguna de las raíces permitidas. Una ruta relativa se
// toma respecto de la primera (la carpeta de la sesión).
func resolveAny(roots []string, p string) (string, error) {
	var err error
	for _, root := range roots {
		var got string
		if got, err = resolveInside(root, p); err == nil {
			return got, nil
		}
		if !filepath.IsAbs(p) && p != "" {
			break
		}
	}
	return "", err
}

type TaskIn struct {
	Role           string `json:"role"`
	Name           string `json:"name"`
	Prompt         string `json:"prompt"`
	Cwd            string `json:"cwd"`
	Account        string `json:"account"`
	Model          string `json:"model"`
	Effort         string `json:"effort"`
	Mode           string `json:"mode"`
	TimeoutSeconds int    `json:"timeout_seconds"`
}

// Enqueue valida una tarea y la deja en cola. Los errores vuelven al orquestador como texto: es él
// quien tiene que corregir el pedido.
func (m *Service) Enqueue(orch string, t TaskIn) (*Job, error) {
	cfg, p, ok := m.cfgOf(orch)
	s, sok := m.host.Session(orch)
	if !ok || !sok {
		return nil, errors.New("orquestador desconocido")
	}
	t.Name = strings.TrimSpace(t.Name)
	if !NameRe.MatchString(t.Name) {
		return nil, errors.New("name: 1 a 40 caracteres (letras, números, espacio, . _ -)")
	}
	if n := len([]rune(t.Prompt)); n < 3 || n > 8000 {
		return nil, errors.New("prompt: entre 3 y 8000 caracteres")
	}
	if t.Model != "" && !model.ValidModel(t.Model) {
		return nil, errors.New("model inválido")
	}
	if t.Effort != "" && !model.ValidEffort(t.Effort) {
		return nil, errors.New("effort inválido (low, medium, high, xhigh o max)")
	}
	mode, rules, roleTimeout, roleTurns := t.Mode, "", 0, 0
	if t.Role != "" {
		role, ok := m.host.Role(t.Role)
		if !ok {
			return nil, fmt.Errorf("role %q no existe (status lista los disponibles)", t.Role)
		}
		if len(cfg.Roles) > 0 && !slices.Contains(cfg.Roles, role.Name) {
			return nil, fmt.Errorf("role %q no está habilitado para este orquestador", role.Name)
		}
		if t.Mode != "" || t.Model != "" || t.Effort != "" || t.TimeoutSeconds != 0 {
			return nil, errors.New("con role no se pasan mode, model, effort ni timeout_seconds: los define el rol")
		}
		role = cfg.tuned(role)
		mode, t.Model, t.Effort, roleTimeout, roleTurns = role.Mode, role.Model, role.Effort, role.TimeoutSec, role.MaxTurns
		rules = m.host.RulesFor(role)
	}
	if mode == "" {
		mode = cfg.Mode
	}
	if mode != "edit" && mode != "read" && mode != "test" {
		return nil, errors.New("mode: edit, read o test")
	}
	if t.Cwd == "" && len(cfg.Repos) > 0 {
		// Si el rol solo puede trabajar en un repo, no hace falta que el orquestador lo nombre.
		if ok := cfg.reposFor(t.Role); len(ok) == 1 {
			t.Cwd = ok[0]
		}
	}
	cwd, err := resolveAny(append([]string{s.Cwd}, cfg.Folders...), t.Cwd)
	if err != nil {
		return nil, fmt.Errorf("cwd: %w", err)
	}
	mode = cfg.modeIn(cwd, t.Role, mode)
	if err := cfg.checkRepo(cwd, t.Role, mode); err != nil {
		return nil, err
	}
	if mode != "read" {
		if _, err := gitx.Run(cwd, 10*time.Second, nil, "rev-parse", "--show-toplevel"); err != nil {
			return nil, errors.New("mode edit y test exigen una carpeta dentro de un repo git (el worker trabaja en un worktree). Usá mode=read o elegí otra carpeta")
		}
	}
	acct, note, err := m.pickAccount(cfg, p.Name, t.Account)
	if err != nil {
		return nil, err
	}
	timeout := cfg.TimeoutSec
	if roleTimeout > 0 {
		timeout = min(roleTimeout, cfg.TimeoutSec)
	}
	if t.TimeoutSeconds > 0 {
		timeout = min(max(t.TimeoutSeconds, 30), cfg.TimeoutSec)
	}
	// El rol puede pedir menos pasos que el orquestador, nunca más: el tope del orquestador manda.
	turns := cfg.MaxTurns
	if roleTurns > 0 {
		turns = min(roleTurns, cfg.MaxTurns)
	}

	m.mu.Lock()
	total := 0
	for _, j := range m.jobs {
		if j.Orch == orch {
			total++
		}
	}
	stage, rework, err := m.stageGateLocked(orch, cfg, t.Role)
	if err != nil {
		m.mu.Unlock()
		return nil, err
	}
	if total >= cfg.MaxTotal {
		m.mu.Unlock()
		return nil, fmt.Errorf("este orquestador ya lanzó %d workers (tope %d)", total, cfg.MaxTotal)
	}
	j := &Job{ID: "w-" + newID(), Orch: orch, Name: t.Name, Task: t.Prompt, Profile: acct, Model: t.Model, Effort: t.Effort,
		Mode: mode, Role: t.Role, Stage: stage, Rework: rework, Rules: rules, Cwd: cwd, Dir: cwd, Status: JobQueued, TimeoutSec: timeout, MaxTurns: turns, Created: time.Now().Unix(),
		Tail: []string{}, Files: []string{}, Pending: []*Approval{}, Events: []JobEvent{}, Note: note}
	m.jobs[j.ID] = j
	m.order = append(m.order, j.ID)
	m.eventLocked(j, "note", "en cola"+map[bool]string{true: ". " + note, false: ""}[note != ""])
	m.mu.Unlock()
	m.mutate(func() {})
	return j, nil
}

// DropOrch es el borrado de un orquestador, de una vez: corta sus workers, limpia el worktree y la rama de cada
// uno que no se integró ni se descartó, cierra sus runs (sin tocar tus ramas), saca sus jobs del tablero y
// olvida los comandos «permitir siempre». Quien lo llama ya confirmó que se pierde lo que no se aplicó
// (ver UnappliedRuns). Si quedara a medias, un job sin dueño seguiría ocupando el tablero y el disco.
func (m *Service) DropOrch(orch string) {
	m.mu.Lock()
	var ids []string
	for id, j := range m.jobs {
		if j.Orch == orch {
			ids = append(ids, id)
		}
	}
	m.mu.Unlock()
	for _, id := range ids {
		m.Cancel(id, "se cerró el orquestador")
	}
	// Sin orquestador no hay quien aplique el run: se limpian su worktree y su rama.
	for _, r := range m.allRuns() {
		if r.Orch == orch {
			m.closeRun(r, false)
		}
	}
	for _, id := range ids {
		if j, ok := m.Get(id); ok && j.Worktree != "" && !j.Applied && !j.Discarded && !j.Integrated {
			m.cleanup(j)
		}
	}
	m.mu.Lock()
	for _, id := range ids {
		delete(m.jobs, id)
	}
	kept := m.order[:0]
	for _, id := range m.order {
		if _, ok := m.jobs[id]; ok {
			kept = append(kept, id)
		}
	}
	m.order = kept
	delete(m.allow, orch)
	m.mu.Unlock()
	m.host.Changed()
	m.saveSoon()
}

// UnappliedRuns cuenta el trabajo que se pierde si se cierra el orquestador sin aplicar: los runs con algún
// worker integrado y los workers terminados con cambios que nadie aplicó ni descartó.
func (m *Service) UnappliedRuns(orch string) int {
	m.mu.Lock()
	defer m.mu.Unlock()
	n := 0
	for _, r := range m.runs {
		if r.Orch != orch {
			continue
		}
		for _, j := range m.runJobsLocked(r) {
			if j.Integrated {
				n++
				break
			}
		}
	}
	for _, j := range m.jobs {
		if j.Orch == orch && j.Worktree != "" && !j.Integrated && !j.Applied && !j.Discarded && len(j.Files) > 0 {
			n++
		}
	}
	return n
}

// Cancel corta un worker (en cola, trabajando o ya terminado con el proceso vivo).
func (m *Service) Cancel(id, why string) error {
	m.mu.Lock()
	j, ok := m.jobs[id]
	if !ok {
		m.mu.Unlock()
		return errors.New("worker desconocido")
	}
	pr := m.procs[id]
	wasActive := j.Status == JobQueued || IsActive(j.Status)
	m.mu.Unlock()
	if pr != nil {
		pr.stop(true)
	}
	m.mutate(func() {
		j := m.jobs[id]
		if wasActive {
			j.Status, j.Ended = jobCancelled, time.Now().Unix()
			m.eventLocked(j, "note", "cancelado: "+why)
		}
		for _, a := range j.Pending {
			select {
			case a.ch <- false:
			default:
			}
		}
		j.Pending = []*Approval{}
	})
	return nil
}

// StopWorkers cancela los workers de un orquestador que están en cola o en curso y devuelve cuántos eran.
// Lo ya terminado no se toca: sus cambios siguen en el run hasta que la persona los aplique o los descarte.
func (m *Service) StopWorkers(orch, why string) int {
	m.mu.Lock()
	var ids []string
	for id, j := range m.jobs {
		if j.Orch == orch && (j.Status == JobQueued || IsActive(j.Status)) {
			ids = append(ids, id)
		}
	}
	m.mu.Unlock()
	for _, id := range ids {
		m.Cancel(id, why)
	}
	return len(ids)
}

func (m *Service) release(id string) error {
	if _, ok := m.Get(id); !ok {
		return errors.New("worker desconocido")
	}
	m.mu.Lock()
	pr := m.procs[id]
	m.mu.Unlock()
	if pr != nil {
		pr.stop(true)
	}
	m.mutate(func() { m.eventLocked(m.jobs[id], "note", "liberado por el orquestador") })
	return nil
}

func (m *Service) Remove(id string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	j, ok := m.jobs[id]
	if !ok {
		return errors.New("worker desconocido")
	}
	if j.Status == JobQueued || IsActive(j.Status) || (j.Worktree != "" && !j.Applied && !j.Discarded) {
		return errors.New("el worker sigue activo o tiene cambios sin aplicar ni descartar")
	}
	delete(m.jobs, id)
	for i, x := range m.order {
		if x == id {
			m.order = append(m.order[:i], m.order[i+1:]...)
			break
		}
	}
	go func() { m.host.Changed(); m.saveSoon() }()
	return nil
}

// OrchestratorFiles escribe la config MCP de una sesión orquestadora, con su clave. Va en el runtime
// (permisos 600) y no se sube a ningún lado.
func (m *Service) OrchestratorFiles(sessionID string) (string, error) {
	dir := filepath.Join(m.host.Runtime(), "workers")
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return "", err
	}
	cfg := map[string]any{"mcpServers": map[string]any{"cpm": map[string]any{
		"type": "http", "url": fmt.Sprintf("http://127.0.0.1:%d/mcp/o/%s", m.host.Port(), sessionID),
		"headers": map[string]string{"Authorization": "Bearer " + m.tok("o", sessionID)}}}}
	b, _ := json.Marshal(cfg)
	path := filepath.Join(dir, "orq-"+sessionID+".mcp.json")
	return path, os.WriteFile(path, b, 0o600)
}

// OrchestratorGuide es lo que el orquestador sabe de su rol. Indicaciones, no barreras: los límites
// reales los hace cumplir el servidor.
const OrchestratorGuide = `Sos el orquestador de este proyecto. Tenés las herramientas MCP "cpm" (delegate, check, send, cancel, release, diff, status).
- Dividí el trabajo en tareas que se puedan hacer en paralelo y que no pisen los mismos archivos.
- Llamá status primero: lista los roles disponibles (cada uno con sus permisos y reglas), las carpetas habilitadas y los límites.
- Delegá con role siempre que haya uno que encaje; el rol ya define permisos, modelo y reglas.
- Para un flujo con etapas (desarrollo, pruebas, revisión) esperá con check a que termine cada etapa antes de lanzar la siguiente; el tester y el revisor deben recibir lo que hizo el desarrollo.
- Cada delegate necesita un prompt completo: el worker no ve esta conversación.
- delegate no espera. Usá check para esperar; si vuelve sin novedades, llamalo de nuevo.
- Los workers trabajan en un worktree aparte. No hacen commit: la persona revisa y aplica desde el tablero.
- Antes de dar algo por hecho, mirá el resultado y el diff del worker.
- Si una herramienta devuelve un límite o un rechazo, respetalo e informalo; no lo esquives.
- Nunca hagas commit ni push vos tampoco, salvo que la persona lo pida.`

// CoordinatorGuide es la guía del orquestador en modo coordinador. Mismas herramientas y mismos límites que
// OrchestratorGuide; cambia el trabajo que se le pide: pocos workers por área, criterios de aceptación
// verificables y un reporte corto a la persona. Los permisos de comandos nunca los decide él: llegan a la persona.
const CoordinatorGuide = `Sos el orquestador de este proyecto y trabajás como coordinador de pocos workers, uno por área (por ejemplo Back, Front, Tester, Docs). Tenés las herramientas MCP "cpm" (delegate, check, send, cancel, release, diff, status). La persona te habla a vos; vos hablás con los workers y le reportás.
- Llamá status primero: roles, carpetas y límites. Usá pocos workers; no lances más de los que la tarea pide.
- Antes de delegar, escribí criterios de aceptación: cada uno tiene que poder comprobarse leyendo código o corriendo un comando (una prueba, el build). Mostráselos a la persona al empezar y no los cambies sin avisar.
- Delegá cada área con el rol que corresponda. El prompt de cada worker es completo (no ve esta conversación) e incluye los criterios que le tocan y cómo comprobarlos. Pedile que compile y corra las pruebas de su área antes de dar su parte por terminada. Un worker solo ve su carpeta y pedir salir de ella le genera permisos que resuelve la persona: dale en el prompt lo que necesite de otras áreas (firmas, rutas, formatos) para que no tenga que explorar.
- delegate no espera: usá check. Cuando un worker termine, mirá su resultado y su diff y verificá uno por uno los criterios; no los des por cumplidos por lo que el worker dice.
- Si falta algo, devolvelo con send al mismo worker (conserva su contexto). Si el hallazgo de un worker es de otra área, reenviáselo vos al worker de esa área con send. Respetá el tope de vueltas: al llegar, decidí con la persona.
- Si un worker te hace una pregunta, contestala vos con lo que sabés del pedido. Si no podés saberlo, no inventes: pasale la pregunta a la persona con tu recomendación.
- Los permisos de comandos de los workers no los decidís vos: le llegan a la persona. Si un worker queda esperando uno, mencionalo en tu reporte.
- Reportá solo lo importante: qué quedó hecho, qué criterios se cumplieron y cuáles no, qué falla y qué necesitás de la persona.
- Los workers trabajan en un worktree aparte y no hacen commit: la persona revisa y aplica desde el tablero. Vos tampoco hagas commit ni push salvo que lo pida.
- Si una herramienta devuelve un límite o un rechazo, respetalo e informalo; no lo esquives.`

// GuideFor elige las instrucciones del orquestador según su configuración.
func GuideFor(c Config) string {
	if c.Coordinator {
		return CoordinatorGuide
	}
	return OrchestratorGuide
}

// stageGateLocked aplica el orden de etapas. Devuelve la etapa del rol (0 si no está en el flujo) y si
// el pedido es un retrabajo (volver a una etapa anterior a la más avanzada que ya arrancó).
func (m *Service) stageGateLocked(orch string, cfg Config, role string) (stage int, rework bool, err error) {
	if len(cfg.Stages) == 0 || role == "" {
		return 0, false, nil
	}
	for i, g := range cfg.Stages {
		if slices.Contains(g, role) {
			stage = i + 1
		}
	}
	if stage == 0 {
		return 0, false, nil
	}
	furthest, reworks := 0, 0
	for _, id := range m.order {
		j := m.jobs[id]
		if j.Orch != orch || j.Stage == 0 || j.Applied || j.Discarded {
			continue
		}
		furthest = max(furthest, j.Stage)
		if j.Rework {
			reworks++
		}
		if j.Stage >= stage {
			continue
		}
		// una etapa anterior sigue en curso, en cola, con conflicto o sin integrar al run
		pending := j.Status == JobQueued || IsActive(j.Status) || len(j.Conflict) > 0 ||
			(j.Status == JobDone && j.Worktree != "" && j.Mode != "read" && !j.Integrated)
		if pending {
			return 0, false, fmt.Errorf("la etapa %d (%s) todavía no terminó (%q: %s). Esperá con check y volvé a lanzar",
				j.Stage, strings.Join(cfg.Stages[j.Stage-1], ", "), j.Name, JobStatusText(j))
		}
	}
	if stage < furthest {
		if reworks >= cfg.MaxRounds {
			return 0, false, fmt.Errorf("se alcanzó el tope de %d vueltas atrás en el flujo: decide la persona cómo seguir", cfg.MaxRounds)
		}
		rework = true
	}
	return stage, rework, nil
}

// JobStatusText es el estado de un worker para mensajes al orquestador.
func JobStatusText(j *Job) string {
	switch {
	case len(j.Conflict) > 0:
		return "conflicto sin resolver"
	case j.Status == JobDone && !j.Integrated:
		return "terminó pero todavía no se integró al run"
	}
	return j.Status
}
