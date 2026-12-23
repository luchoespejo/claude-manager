package app

import (
	"errors"
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/orch"
)

// Lo que el celular necesita de los orquestadores, en un solo pedido y sin lo que pesa (eventos, tail, tarea completa).

type mobileWorker struct {
	ID         string           `json:"id"`
	Name       string           `json:"name"`
	Role       string           `json:"role,omitempty"`
	Model      string           `json:"model,omitempty"`
	Effort     string           `json:"effort,omitempty"`
	Status     string           `json:"status"`
	Turns      int              `json:"turns"`
	MaxTurns   int              `json:"maxTurns,omitempty"`
	Tool       string           `json:"tool,omitempty"`
	ToolArg    string           `json:"toolArg,omitempty"`
	Started    int64            `json:"started,omitempty"`
	Ended      int64            `json:"ended,omitempty"`
	Files      int              `json:"files"`
	Result     string           `json:"result,omitempty"`
	Err        string           `json:"err,omitempty"`
	Pending    []*orch.Approval `json:"pending"`
	Applied    bool             `json:"applied"`
	Discarded  bool             `json:"discarded"`
	Integrated bool             `json:"integrated"`
	Branch     string           `json:"branch,omitempty"`
	Worktree   bool             `json:"worktree"` // tiene copia propia en disco: borrar el orquestador la borra
}

type mobileOrch struct {
	ID      string         `json:"id"`
	Name    string         `json:"name"`
	Profile string         `json:"profile"`
	Cwd     string         `json:"cwd"`
	Model   string         `json:"model,omitempty"`
	Effort  string         `json:"effort,omitempty"`
	State   string         `json:"state"`
	Alive   bool           `json:"alive"`
	Config  orch.Config    `json:"config"`
	Workers []mobileWorker `json:"workers"`
	Runs    []orch.Run     `json:"runs"`
	Pending int            `json:"pending"` // aprobaciones de workers esperando a la persona
	Active  int            `json:"active"`  // workers en cola o trabajando
	// Background: comandos que la propia sesión del orquestador dejó corriendo (por ejemplo una evaluación larga). No son
	// workers, así que sin esto el panel diría que no pasa nada.
	Background []activity.BgView `json:"background,omitempty"`
}

const mobileResultMax = 400

func clip(s string, n int) string {
	if r := []rune(s); len(r) > n {
		return string(r[:n]) + "…"
	}
	return s
}

// apiMobileOrch lista los orquestadores con sus workers y runs. Solo lectura.
func (a *App) apiMobileOrch(w http.ResponseWriter, r *http.Request) {
	jobs, runs := a.Orch.View(), a.Orch.RunsView()
	out := []mobileOrch{}
	for _, sv := range a.State.view().Sessions {
		if sv.Orchestrator == nil {
			continue
		}
		m := mobileOrch{ID: sv.ID, Name: sv.Name, Profile: sv.Profile, Cwd: sv.Cwd, Model: sv.Model, Effort: sv.Effort,
			State: sv.State, Alive: sv.Alive, Config: *sv.Orchestrator, Workers: []mobileWorker{}, Runs: []orch.Run{}, Background: sv.Background}
		for _, j := range jobs {
			if j.Orch != sv.ID {
				continue
			}
			if j.Status == orch.JobQueued || orch.IsActive(j.Status) {
				m.Active++
			}
			m.Pending += len(j.Pending)
			m.Workers = append(m.Workers, mobileWorker{ID: j.ID, Name: j.Name, Role: j.Role, Model: j.Model, Effort: j.Effort,
				Status: j.Status, Turns: j.Turns, MaxTurns: j.MaxTurns, Tool: j.Tool, ToolArg: clip(j.ToolArg, 120),
				Started: j.Started, Ended: j.Ended, Files: len(j.Files), Result: clip(j.Result, mobileResultMax), Err: clip(j.Err, mobileResultMax),
				Pending: j.Pending, Applied: j.Applied, Discarded: j.Discarded, Integrated: j.Integrated, Branch: j.Branch, Worktree: j.Worktree != ""})
		}
		for _, run := range runs {
			if run.Orch == sv.ID {
				m.Runs = append(m.Runs, run)
			}
		}
		out = append(out, m)
	}
	writeJSON(w, out)
}

// apiOrchLimits cambia solo los límites de un orquestador que ya existe (workers, pasos, tiempo, cuota, vueltas).
// Vale para los workers que se lancen de ahí en más. A propósito no toca carpetas, reglas por repo, cuentas ni modo
// de permisos: ampliar dónde puede escribir un worker se decide al crear el orquestador, desde la PC, y así esta ruta
// se puede abrir al celular sin que sirva para ensanchar el alcance.
func (a *App) apiOrchLimits(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil || s.Orchestrator == nil {
		httpErr(w, errors.New("no es un orquestador"), http.StatusNotFound)
		return
	}
	var in struct {
		MaxParallel, MaxTotal, TimeoutSec, MaxTurns, QuotaPct, MaxRounds int
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	s.mu.Lock()
	c := *s.Orchestrator
	c.MaxParallel, c.MaxTotal, c.TimeoutSec, c.MaxTurns, c.QuotaPct, c.MaxRounds = in.MaxParallel, in.MaxTotal, in.TimeoutSec, in.MaxTurns, in.QuotaPct, in.MaxRounds
	c.NormalizeShape() // fuera de rango se acota; 0 vuelve al valor por defecto
	s.Orchestrator = &c
	s.mu.Unlock()
	a.State.save()
	writeJSON(w, c)
}

// apiMobileOrchLibrary es lo que el celular necesita para armar un orquestador sin pedir los ajustes completos (que
// siguen cerrados al remoto): los roles con su modelo, esfuerzo y pasos, y los límites de la plantilla de coordinador.
func (a *App) apiMobileOrchLibrary(w http.ResponseWriter, r *http.Request) {
	type role struct {
		Name        string `json:"name"`
		Description string `json:"description"`
		Mode        string `json:"mode"`
		Model       string `json:"model"`
		Effort      string `json:"effort"`
		MaxTurns    int    `json:"maxTurns"`
	}
	roles := []role{}
	for _, x := range a.Settings.Roles() {
		roles = append(roles, role{x.Name, x.Description, x.Mode, x.Model, x.Effort, x.MaxTurns})
	}
	var limits *orch.Config
	for _, f := range a.Settings.Flows() {
		if f.Config.Coordinator {
			c := f.Config
			limits = &c
			break
		}
	}
	if limits == nil {
		c := orch.Config{Coordinator: true, MaxParallel: 3, MaxTotal: 4, MaxRounds: 2}
		c.NormalizeShape()
		limits = &c
	}
	writeJSON(w, map[string]any{"roles": roles, "limits": limits})
}
