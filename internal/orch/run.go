package orch

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
)

// Run es la rama de integración de un orquestador sobre un repo. Cada worker que edita parte de ella y,
// al terminar, se une de vuelta: así el que viene después (tester, revisor) ve lo que hicieron los
// anteriores. La rama del repo de la persona no se toca hasta Aplicar, que une el run completo.
//
// Los workers viven en ramas cpm/* y el run en orq/*, todo en worktrees del runtime: ninguna es una rama de
// trabajo de la persona hasta que ella la aplica o la recibe con DeliverRun.
type Run struct {
	ID       string   `json:"id"`
	Orch     string   `json:"orch"`
	Repo     string   `json:"repo"`
	Branch   string   `json:"branch"`
	Worktree string   `json:"worktree"`
	Base     string   `json:"base"` // commit del repo cuando arrancó el run
	Created  int64    `json:"created"`
	Files    []string `json:"files"`
	Stat     string   `json:"stat"`
}

func runKey(orch, repo string) string { return orch + "|" + repo }

// RunFor devuelve el run abierto de un orquestador sobre un repo, si hay.
func (m *Service) RunFor(orch, repo string) *Run {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.runs[runKey(orch, repo)]
}

// ensureRun crea el run la primera vez que un worker edita ese repo. Quien llama tiene m.integ.
func (m *Service) ensureRun(orch, repo string) (*Run, error) {
	if r := m.RunFor(orch, repo); r != nil {
		return r, nil
	}
	head, err := gitx.Run(repo, 10*time.Second, nil, "rev-parse", "HEAD")
	if err != nil {
		return nil, fmt.Errorf("el repo no tiene commits: %w", err)
	}
	id := "r-" + newID()
	// El nombre es automático y provisorio: el ítem de Jira se sabe recién al final, y renombrar una rama que
	// todavía no se pusheó no cuesta nada (ver DeliverRun). Va en orq/*, no en cpm/*, porque esta rama puede
	// terminar siendo la que la persona revisa y sube.
	r := &Run{ID: id, Orch: orch, Repo: repo, Branch: "orq/" + time.Now().Format("0102") + "-" + id[2:6], Base: strings.TrimSpace(string(head)), Created: time.Now().Unix(),
		Worktree: filepath.Join(m.host.Runtime(), "worktrees", id), Files: []string{}}
	if _, err := gitx.Run(repo, 60*time.Second, nil, "worktree", "add", "-b", r.Branch, r.Worktree, "HEAD"); err != nil {
		return nil, fmt.Errorf("no pude crear la rama del run: %w", err)
	}
	m.mu.Lock()
	m.runs[runKey(orch, repo)] = r
	m.mu.Unlock()
	return r, nil
}

var conflictMarkRe = regexp.MustCompile(`(?m)^(<<<<<<< |=======$|>>>>>>> )`)

func stillConflicted(dir string, files []string) []string {
	var left []string
	for _, f := range files {
		if b, err := os.ReadFile(filepath.Join(dir, f)); err == nil && conflictMarkRe.Match(b) {
			left = append(left, f)
		}
	}
	return left
}

// integrate junta el trabajo de un worker en el run. Hace un commit en la rama del worker (privada de la
// app) y la une al run. Si choca con lo que ya había, deja el choque dentro del worktree del worker para
// que lo resuelva él (con send) y no toca el run.
func (m *Service) integrate(id string) {
	j, ok := m.Get(id)
	if !ok || j.Worktree == "" || j.Mode == "read" || j.Branch == "" || j.Applied || j.Discarded {
		return
	}
	m.integ.Lock()
	defer m.integ.Unlock()
	run := m.RunFor(j.Orch, j.Repo)
	if run == nil {
		return
	}
	note := func(kind, text string, fn func(*Job)) {
		m.mutate(func() {
			if jj := m.jobs[id]; jj != nil {
				if fn != nil {
					fn(jj)
				}
				m.eventLocked(jj, kind, text)
			}
		})
	}
	if len(j.Conflict) > 0 {
		if left := stillConflicted(j.Worktree, j.Conflict); len(left) > 0 {
			note("conflict", "siguen los marcadores de conflicto en: "+strings.Join(left, ", "), nil)
			return
		}
	}
	if err := stageWorker(j.Worktree, 60*time.Second); err != nil {
		note("error", "no pude preparar los cambios: "+err.Error(), nil)
		return
	}
	if out, _ := gitx.Run(j.Worktree, 30*time.Second, nil, "status", "--porcelain"); len(strings.TrimSpace(string(out))) > 0 {
		if _, err := gitx.Run(j.Worktree, 120*time.Second, nil, "commit", "-m", j.Name, "-m", "Trabajo de un worker del orquestador ("+j.ID+").\n\n"+firstLine(j.Task)); err != nil {
			note("error", "no pude hacer el commit del worker: "+firstLine(err.Error()), nil)
			return
		}
	}
	if _, err := gitx.Run(run.Worktree, 120*time.Second, nil, "merge", "--no-edit", j.Branch); err != nil {
		gitx.Run(run.Worktree, 30*time.Second, nil, "merge", "--abort")
		// Se trae el run al worker: si no choca, ahora se puede unir sin problema; si choca, los
		// marcadores quedan en sus archivos para que los resuelva.
		if _, err2 := gitx.Run(j.Worktree, 120*time.Second, nil, "merge", "--no-edit", run.Branch); err2 != nil {
			out, _ := gitx.Run(j.Worktree, 15*time.Second, nil, "diff", "--name-only", "--diff-filter=U")
			files := strings.Fields(string(out))
			note("conflict", "choca con lo ya integrado en: "+strings.Join(files, ", "), func(jj *Job) { jj.Conflict = files; jj.Integrated = false })
			return
		}
		if _, err3 := gitx.Run(run.Worktree, 120*time.Second, nil, "merge", "--no-edit", j.Branch); err3 != nil {
			gitx.Run(run.Worktree, 30*time.Second, nil, "merge", "--abort")
			note("error", "no pude unir el worker al run: "+firstLine(err3.Error()), nil)
			return
		}
	}
	m.refreshRun(run)
	note("integrated", "integrado en el run", func(jj *Job) { jj.Integrated, jj.Conflict = true, nil })
}

func (m *Service) refreshRun(run *Run) {
	var files []string
	if out, err := gitx.Run(run.Worktree, 30*time.Second, nil, "diff", "--name-only", run.Base, "HEAD"); err == nil {
		files = strings.Fields(string(out))
	}
	stat, _ := gitx.Run(run.Worktree, 30*time.Second, nil, "diff", "--shortstat", run.Base, "HEAD")
	m.mutate(func() { run.Files, run.Stat = append([]string{}, files...), strings.TrimSpace(string(stat)) })
}

// RunsView lista los runs con algo para revisar. Uno sin cambios no se muestra: no hay nada para aplicar ni
// para entregar, y verlo con sus botones solo confundía (aplicar fallaba y descartar no cambiaba nada).
func (m *Service) RunsView() []Run {
	m.mu.Lock()
	defer m.mu.Unlock()
	out := make([]Run, 0, len(m.runs))
	for _, r := range m.runs {
		if len(r.Files) == 0 {
			continue
		}
		c := *r
		out = append(out, c)
	}
	return out
}

// allRuns incluye los vacíos: para limpiar, no para mostrar.
func (m *Service) allRuns() []*Run {
	m.mu.Lock()
	defer m.mu.Unlock()
	out := make([]*Run, 0, len(m.runs))
	for _, r := range m.runs {
		out = append(out, r)
	}
	return out
}

func (m *Service) RunByID(id string) *Run {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, r := range m.runs {
		if r.ID == id {
			return r
		}
	}
	return nil
}

// runJobs son los workers que parten de un run: los de ese orquestador sobre ese repo.
func (m *Service) runJobsLocked(r *Run) []*Job {
	var out []*Job
	for _, id := range m.order {
		if j := m.jobs[id]; j.Orch == r.Orch && j.Repo == r.Repo && j.Worktree != "" {
			out = append(out, j)
		}
	}
	return out
}

// closeRun borra el run y los worktrees de sus workers, y marca cada uno como aplicado o descartado.
func (m *Service) closeRun(r *Run, applied bool) { m.closeRunKeep(r, applied, false) }

// closeRunKeep es closeRun; con keepBranch deja la rama del run en el repo (sin worktree) para que la persona
// la revise y la suba: es lo que hace DeliverRun.
func (m *Service) closeRunKeep(r *Run, applied, keepBranch bool) {
	m.mu.Lock()
	jobs := m.runJobsLocked(r)
	var copies []Job
	for _, j := range jobs {
		copies = append(copies, *j)
	}
	delete(m.runs, runKey(r.Orch, r.Repo))
	m.mu.Unlock()
	for _, j := range copies {
		m.cleanup(j)
	}
	rt := filepath.Join(m.host.Runtime(), "worktrees") + string(os.PathSeparator)
	if strings.HasPrefix(r.Worktree, rt) {
		removeWorktree(r.Repo, r.Worktree)
		if !keepBranch {
			gitx.Run(r.Repo, 30*time.Second, nil, "branch", "-D", r.Branch)
		}
	}
	m.mutate(func() {
		for _, j := range jobs {
			if applied && j.Integrated {
				j.Applied = true
				m.eventLocked(j, "note", "aplicado con el run")
			} else {
				j.Discarded = true
				m.eventLocked(j, "note", "descartado con el run")
			}
		}
	})
}

func (m *Service) busyRun(r *Run) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, j := range m.runJobsLocked(r) {
		if j.Status == JobQueued || IsActive(j.Status) {
			return errors.New("hay workers trabajando: esperá a que terminen o cancelalos")
		}
	}
	return nil
}

// ApplyRun une el run a la rama actual del repo. Es el único punto donde se toca la rama de la
// persona, y solo porque apretó el botón. Rehúsa en main, master y testing, con cambios sin commitear
// o con workers en conflicto sin resolver. Nunca hace push.
func (m *Service) ApplyRun(id string) error {
	r := m.RunByID(id)
	if r == nil {
		return errors.New("el run ya no existe")
	}
	if err := m.busyRun(r); err != nil {
		return err
	}
	if err := m.runConflicts(r); err != nil {
		return err
	}
	m.integ.Lock()
	defer m.integ.Unlock()
	cur := func() string {
		out, _ := gitx.Run(r.Repo, 10*time.Second, nil, "branch", "--show-current")
		return strings.TrimSpace(string(out))
	}()
	if cur == "" || protectedBranch[cur] {
		return errors.New("el repo está en " + map[bool]string{true: "una rama protegida (" + cur + ")", false: "HEAD suelto"}[cur != ""] + ": pasate a una rama de trabajo antes de aplicar, o usá «Dejar como rama» y no hace falta tocar tu repo")
	}
	if out, err := gitx.Run(r.Repo, 15*time.Second, nil, "status", "--porcelain", "--untracked-files=no"); err != nil || len(strings.TrimSpace(string(out))) > 0 {
		return errors.New("el repo tiene cambios sin commitear: resolvelos antes de aplicar")
	}
	if _, err := gitx.Run(r.Repo, 60*time.Second, nil, "merge", "--no-commit", "--no-ff", r.Branch); err != nil {
		gitx.Run(r.Repo, 30*time.Second, nil, "merge", "--abort")
		return errors.New("choca con la rama actual, resolvelo a mano: " + firstLine(err.Error()))
	}
	gitx.Run(r.Repo, 30*time.Second, nil, "merge", "--abort")
	if _, err := gitx.Run(r.Repo, 60*time.Second, nil, "merge", "--no-edit", r.Branch); err != nil {
		gitx.Run(r.Repo, 30*time.Second, nil, "merge", "--abort")
		return errors.New("el merge falló: " + firstLine(err.Error()))
	}
	m.closeRun(r, true)
	return nil
}

func (m *Service) runConflicts(r *Run) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, j := range m.runJobsLocked(r) {
		if len(j.Conflict) > 0 {
			return fmt.Errorf("el worker %q tiene un conflicto sin resolver", j.Name)
		}
	}
	return nil
}

// DeliverRun deja el run como una rama normal del repo, sin unirlo a ninguna otra ni tocar la rama que la
// persona tiene abierta. Es el camino que no falla por «rama protegida»: nadie trabajó sobre main, así que no
// hay nada que proteger. name es opcional: vacío conserva el nombre automático; si no, renombra la rama
// (`git branch -m`, que mientras no se haya pusheado es solo cambiar la etiqueta). Devuelve el nombre final.
// Nunca hace push.
func (m *Service) DeliverRun(id, name string) (string, error) {
	r := m.RunByID(id)
	if r == nil {
		return "", errors.New("el run ya no existe")
	}
	if err := m.busyRun(r); err != nil {
		return "", err
	}
	if err := m.runConflicts(r); err != nil {
		return "", err
	}
	m.integ.Lock()
	defer m.integ.Unlock()
	final := r.Branch
	if name = strings.TrimSpace(name); name != "" && name != r.Branch {
		if protectedBranch[name] || strings.HasPrefix(name, "cpm/") {
			return "", errors.New("ese nombre está reservado: elegí uno de trabajo, por ejemplo feat/WEB-123-descripcion")
		}
		if _, err := gitx.Run(r.Repo, 10*time.Second, nil, "check-ref-format", "--branch", name); err != nil {
			return "", errors.New("nombre de rama inválido: sin espacios ni caracteres como ~ ^ : ?")
		}
		if _, err := gitx.Run(r.Repo, 10*time.Second, nil, "show-ref", "--verify", "--quiet", "refs/heads/"+name); err == nil {
			return "", errors.New("ya existe una rama con ese nombre")
		}
		if _, err := gitx.Run(r.Repo, 30*time.Second, nil, "branch", "-m", r.Branch, name); err != nil {
			return "", errors.New("no pude renombrar la rama: " + firstLine(err.Error()))
		}
		final = name
	}
	m.closeRunKeep(r, true, true)
	return final, nil
}

func (m *Service) DiscardRun(id string) error {
	r := m.RunByID(id)
	if r == nil {
		return errors.New("el run ya no existe")
	}
	if err := m.busyRun(r); err != nil {
		return err
	}
	m.integ.Lock()
	defer m.integ.Unlock()
	m.closeRun(r, false)
	return nil
}
