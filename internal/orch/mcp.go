package orch

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
)

// Servidor MCP mínimo (JSON-RPC sobre HTTP, sin streaming). Claude lo usa con `--mcp-config` de tipo
// http. Hay dos: /mcp/o/<sesión> para el orquestador (repartir trabajo) y /mcp/w/<worker> para cada
// worker (solo el canal de aprobación). Cada uno con su clave, derivada del id.

const maxReply = 16000 // límite de lo que se le devuelve al modelo en una respuesta

type RPCReq struct {
	ID     json.RawMessage `json:"id"`
	Method string          `json:"method"`
	Params json.RawMessage `json:"params"`
}

type toolDef struct {
	Name        string         `json:"name"`
	Description string         `json:"description"`
	InputSchema map[string]any `json:"inputSchema"`
}

func obj(props map[string]any, required ...string) map[string]any {
	o := map[string]any{"type": "object", "properties": props}
	// Sin campos obligatorios se omite la clave: una lista vacía sin inicializar se serializa como null y
	// Claude Code descarta toda la respuesta de tools/list (queda con cero herramientas, sin avisar).
	if len(required) > 0 {
		o["required"] = required
	}
	return o
}

func str(desc string) map[string]any { return map[string]any{"type": "string", "description": desc} }

var orchTools = []toolDef{
	{"delegate", "Lanza un worker (un Claude aparte) con una tarea. Devuelve enseguida el id: no espera el resultado. " +
		"Usá check para esperar. Cada tarea tiene que bastarse sola: el worker no ve esta conversación.",
		obj(map[string]any{
			"name":            str("nombre corto para el tablero"),
			"prompt":          str("la tarea completa y acotada: objetivo, archivos o fuentes a mirar, qué NO tocar, formato en que querés la respuesta y criterio de terminado. Una tarea vaga hace que dos workers repitan el mismo trabajo"),
			"cwd":             str("repo donde trabaja el worker: relativa al proyecto, o absoluta si es una de las carpetas habilitadas. status → repos dice qué rol puede trabajar en cada una y cuáles son solo de lectura; si el rol tiene un solo repo, se usa ese"),
			"role":            str("rol del worker (ver status): fija permisos, modelo, esfuerzo y reglas. Con role no pasar mode, model ni effort"),
			"mode":            map[string]any{"type": "string", "enum": []string{"edit", "read", "test"}, "description": "sin role: edit (worktree, cambia archivos), read (solo lee) o test (solo escribe pruebas)"},
			"account":         str("cuenta de Claude (opcional; se redirige sola si la cuota está alta)"),
			"model":           str("modelo (opcional)"),
			"effort":          str("low, medium, high, xhigh o max (opcional)"),
			"timeout_seconds": map[string]any{"type": "integer", "description": "tiempo máximo del worker"},
		}, "name", "prompt")},
	{"check", "Espera hasta 40 s a que algún worker termine y devuelve el estado de los workers (todos, o los de ids). " +
		"Si vuelve sin novedades, llamalo de nuevo. Un worker con permisos pendientes aparece como waiting: lo resuelve la persona.",
		obj(map[string]any{"ids": map[string]any{"type": "array", "items": map[string]any{"type": "string"}},
			"wait_seconds": map[string]any{"type": "integer", "description": "0 a 40 (por defecto 30)"}})},
	{"send", "Le manda un mensaje a un worker que ya terminó su turno, para seguir con el mismo contexto.",
		obj(map[string]any{"id": str("id del worker"), "message": str("qué más hacer")}, "id", "message")},
	{"cancel", "Corta un worker en cola o en curso.", obj(map[string]any{"id": str("id del worker")}, "id")},
	{"release", "Cierra el proceso de un worker terminado. Los cambios del worktree se conservan para que la persona los aplique.",
		obj(map[string]any{"id": str("id del worker")}, "id")},
	{"diff", "Muestra los cambios que hizo un worker en su worktree.", obj(map[string]any{"id": str("id del worker")}, "id")},
	{"status", "Lista todos los workers de este orquestador con su estado y los límites.", obj(map[string]any{})},
}

var workerTools = []toolDef{
	{"approve", "Canal interno de permisos.", obj(map[string]any{
		"tool_name": str("herramienta"), "input": map[string]any{"type": "object"}, "tool_use_id": str("id")}, "tool_name")},
}

func clip(s string, n int) string {
	if r := []rune(s); len(r) > n {
		return string(r[:n]) + "\n…[recortado]"
	}
	return s
}

// jobBrief es lo que el orquestador necesita saber de un worker, sin el ruido de la interfaz.
func jobBrief(j Job, withResult bool) map[string]any {
	out := map[string]any{"id": j.ID, "name": j.Name, "status": j.Status, "account": j.Profile, "mode": j.Mode,
		"files_changed": j.Files, "permission_denials": j.Denied, "cost_usd": j.Cost}
	if j.Note != "" {
		out["note"] = j.Note
	}
	if j.Tool != "" && IsActive(j.Status) {
		out["doing"] = j.Tool + " " + j.ToolArg
	}
	if len(j.Pending) > 0 {
		out["waiting_for_person"] = j.Pending[0].Summary
	}
	if j.Err != "" {
		out["error"] = j.Err
	}
	if j.Integrated {
		out["integrated_in_run"] = true
	}
	if len(j.Conflict) > 0 {
		out["conflict_files"] = j.Conflict
		out["next"] = "El trabajo de este worker choca con lo ya integrado. Mandale send pidiéndole que resuelva los marcadores <<<<<<< / ======= / >>>>>>> en esos archivos conservando los cambios de ambos lados."
	}
	if withResult && j.Result != "" {
		out["result"] = j.Result
	}
	return out
}

func asJSON(v any) string { b, _ := json.MarshalIndent(v, "", " "); return string(b) }

func (m *Service) mine(orch, id string) (Job, bool) {
	j, ok := m.Get(id)
	return j, ok && j.Orch == orch // un orquestador no toca workers ajenos
}

func (m *Service) callTool(orch, name string, args map[string]any) (string, bool) {
	gs := func(k string) string { s, _ := args[k].(string); return s }
	gi := func(k string) int { f, _ := args[k].(float64); return int(f) }
	switch name {
	case "delegate":
		j, err := m.Enqueue(orch, TaskIn{Name: gs("name"), Prompt: gs("prompt"), Cwd: gs("cwd"), Account: gs("account"),
			Model: gs("model"), Effort: gs("effort"), Mode: gs("mode"), Role: gs("role"), TimeoutSeconds: gi("timeout_seconds")})
		if err != nil {
			return "No se pudo lanzar: " + err.Error(), true
		}
		return asJSON(map[string]any{"id": j.ID, "status": j.Status, "account": j.Profile, "note": j.Note,
			"next": "Llamá check para esperar el resultado."}), false
	case "status":
		cfg, _, _ := m.cfgOf(orch)
		var list []any
		for _, j := range m.View() {
			if j.Orch == orch {
				list = append(list, jobBrief(j, false))
			}
		}
		s, _ := m.host.Session(orch)
		return asJSON(map[string]any{"limits": cfg, "project": s.Cwd, "folders": cfg.Folders, "repos": cfg.Repos, "roles": m.rolesFor(cfg, s.Cwd), "workers": list}), false
	case "check":
		return m.check(orch, args), false
	case "send":
		j, ok := m.mine(orch, gs("id"))
		if !ok {
			return "worker desconocido", true
		}
		if err := m.send(j.ID, gs("message")); err != nil {
			return err.Error(), true
		}
		return "enviado; llamá check", false
	case "cancel":
		if _, ok := m.mine(orch, gs("id")); !ok {
			return "worker desconocido", true
		}
		m.Cancel(gs("id"), "lo pidió el orquestador")
		return "cancelado", false
	case "release":
		if _, ok := m.mine(orch, gs("id")); !ok {
			return "worker desconocido", true
		}
		m.release(gs("id"))
		return "liberado", false
	case "diff":
		j, ok := m.mine(orch, gs("id"))
		if !ok {
			return "worker desconocido", true
		}
		d, err := m.Diff(j, true)
		if err != nil {
			return err.Error(), true
		}
		return d, false
	}
	return "herramienta desconocida: " + name, true
}

// check espera como máximo 40 s: una llamada MCP que pasa de ~60 s la corta claude (Fase 0).
func (m *Service) check(orch string, args map[string]any) string {
	want := map[string]bool{}
	if ids, ok := args["ids"].([]any); ok {
		for _, x := range ids {
			if s, ok := x.(string); ok {
				want[s] = true
			}
		}
	}
	wait := 30
	if f, ok := args["wait_seconds"].(float64); ok {
		wait = min(max(int(f), 0), 40)
	}
	scope := func() (list []Job) {
		for _, j := range m.View() {
			if j.Orch == orch && (len(want) == 0 || want[j.ID]) && !j.Discarded && !j.Applied {
				list = append(list, j)
			}
		}
		return
	}
	terminal := func(s string) bool { return !(s == JobQueued || IsActive(s)) }
	deadline := time.Now().Add(time.Duration(wait) * time.Second)
	for {
		ch := m.waitCh()
		list := scope()
		ready, busy := false, false
		for _, j := range list {
			if terminal(j.Status) && !j.Delivered {
				ready = true
			}
			if !terminal(j.Status) {
				busy = true
			}
		}
		if ready || !busy || !time.Now().Before(deadline) {
			var out []any
			for _, j := range list {
				fresh := terminal(j.Status) && !j.Delivered
				out = append(out, jobBrief(j, fresh))
			}
			m.mutate(func() {
				for _, j := range list {
					if x := m.jobs[j.ID]; x != nil && terminal(x.Status) && x.Result == j.Result {
						x.Delivered = true
					}
				}
			})
			msg := "hay workers en curso: volvé a llamar check."
			switch {
			case len(list) == 0:
				msg = "no hay workers."
			case !busy:
				msg = "ningún worker sigue en curso."
			case ready:
				msg = "terminó al menos uno; los demás siguen. Seguí con lo que terminó o volvé a llamar check."
			}
			return asJSON(map[string]any{"workers": out, "note": msg})
		}
		select {
		case <-ch:
		case <-time.After(time.Until(deadline)):
		}
	}
}

// junkPathspec deja afuera lo que corre el propio worker al probar (cachés de Python, .pyc): no es trabajo
// suyo, ensucia el diff y terminaría commiteado al aplicar.
var junkPathspec = []string{":(exclude,glob)**/__pycache__/**", ":(exclude,glob)**/*.pyc"}

// stageWorker prepara los cambios del worktree sin la basura de ejecución.
func stageWorker(dir string, timeout time.Duration) error {
	_, err := gitx.Run(dir, timeout, nil, append([]string{"add", "-A", "--", "."}, junkPathspec...)...)
	return err
}

// Diff devuelve los cambios del worktree. Hace `git add -A` ahí adentro: es la copia del worker, no la
// de la persona, y así se ven también los archivos nuevos.
func (m *Service) Diff(j Job, full bool) (string, error) {
	if j.Worktree == "" {
		return "", fmt.Errorf("este worker no tiene worktree (modo %s)", j.Mode)
	}
	if err := stageWorker(j.Worktree, 30*time.Second); err != nil {
		return "", err
	}
	args := []string{"diff", "--cached", "--stat"}
	if full {
		args = []string{"diff", "--cached", "--no-color"}
	}
	if j.BaseRef != "" {
		args = append(args, j.BaseRef) // todo lo hecho desde que arrancó, también lo ya commiteado
	}
	out, err := gitx.Run(j.Worktree, 30*time.Second, nil, args...)
	if err != nil {
		return "", err
	}
	if len(strings.TrimSpace(string(out))) == 0 {
		return "sin cambios", nil
	}
	return string(out), nil
}

// rolesFor son los roles que un orquestador puede usar, con lo justo para elegir.
func (m *Service) rolesFor(cfg Config, project string) []map[string]any {
	out := []map[string]any{}
	for _, r := range m.host.Roles() {
		r = cfg.tuned(r)
		if len(cfg.Roles) == 0 || slices.Contains(cfg.Roles, r.Name) {
			repos := cfg.reposFor(r.Name)
			if len(cfg.Repos) == 0 {
				repos = append([]string{project}, cfg.Folders...)
			}
			// access dice cómo trabaja el rol en cada carpeta: puede diferir de su modo si la carpeta lo fija.
			access := map[string]string{}
			for _, p := range repos {
				access[p] = cfg.modeIn(p, r.Name, r.Mode)
			}
			out = append(out, map[string]any{"name": r.Name, "description": r.Description, "mode": r.Mode, "model": r.Model, "effort": r.Effort, "repos": repos, "access": access})
		}
	}
	return out
}
