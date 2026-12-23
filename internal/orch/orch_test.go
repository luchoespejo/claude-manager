package orch

import (
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestWorkerHookTestMode(t *testing.T) {
	m, _ := testService(t)
	j := Job{Mode: "test", Dir: ap("/w/proj")}
	cases := []struct {
		file string
		deny bool
	}{
		{"/w/proj/src/app.go", true},
		{"/w/proj/src/app_test.go", false},
		{"/w/proj/web/login.spec.ts", false},
		{"/w/proj/tests/helpers.py", false},
		{"/w/proj/src/Service.cs", true},
		{"/w/proj/src/ServiceTests.cs", false},
		{"/etc/passwd", true},
	}
	for _, c := range cases {
		d := m.workerHook(j, "Write", map[string]any{"file_path": ap(c.file)})
		if d.deny != c.deny {
			t.Errorf("%s: deny=%v, esperaba %v (%s)", c.file, d.deny, c.deny, d.reason)
		}
	}
	if d := m.workerHook(Job{Mode: "read", Dir: ap("/w")}, "Edit", map[string]any{"file_path": ap("/w/a.go")}); !d.deny {
		t.Error("read no debe editar")
	}
	for _, cmd := range []string{"git commit -m x", "git -C . push", "sudo ls", "rm -rf /tmp/x", "cat ~/.ssh/id_ed25519"} {
		if d := m.workerHook(Job{Mode: "edit", Dir: "/w"}, "Bash", map[string]any{"command": cmd}); !d.deny {
			t.Errorf("debía denegar %q", cmd)
		}
	}
	for _, cmd := range []string{"go test ./...", "git status", "git diff", "npm test"} {
		if d := m.workerHook(Job{Mode: "edit", Dir: "/w"}, "Bash", map[string]any{"command": cmd}); d.deny {
			t.Errorf("no debía denegar %q: %s", cmd, d.reason)
		}
	}
}

func TestResolveAnyFolders(t *testing.T) {
	a, b := t.TempDir(), t.TempDir()
	os.MkdirAll(filepath.Join(a, "sub"), 0o755)
	if got, err := resolveAny([]string{a, b}, "sub"); err != nil || !strings.HasSuffix(got, "sub") {
		t.Fatalf("relativa: %v %v", got, err)
	}
	if _, err := resolveAny([]string{a, b}, b); err != nil {
		t.Fatalf("absoluta en la segunda raíz: %v", err)
	}
	if _, err := resolveAny([]string{a, b}, "/tmp"); err == nil {
		t.Fatal("/tmp no está habilitada")
	}
	if _, err := resolveAny([]string{a}, "../"); err == nil {
		t.Fatal("no debe salir de la raíz")
	}
}

// Dos workers tocan la misma línea: el segundo choca, el conflicto queda en su worktree y, resuelto, se integra.
func TestIntegrateConflictFlow(t *testing.T) {
	m, _ := testService(t)
	repo := t.TempDir()
	gitRepo(t, repo)
	os.WriteFile(filepath.Join(repo, "a.txt"), []byte("uno\ndos\ntres\n"), 0o644)
	exec.Command("git", "-C", repo, "commit", "-am", "tres lineas").Run()

	mk := func(id string) *Job {
		j := &Job{ID: id, Orch: "o", Name: id, Task: "t", Mode: "edit", Cwd: repo, Dir: repo, Status: JobDone,
			Files: []string{}, Pending: []*Approval{}, Events: []JobEvent{}, Tail: []string{}}
		m.jobs[id] = j
		m.order = append(m.order, id)
		if err := m.prepareDir(j); err != nil {
			t.Fatal(err)
		}
		return j
	}
	a, b := mk("w-a"), mk("w-b")
	os.WriteFile(filepath.Join(a.Dir, "a.txt"), []byte("uno\nDOS-A\ntres\n"), 0o644)
	os.WriteFile(filepath.Join(b.Dir, "a.txt"), []byte("uno\nDOS-B\ntres\n"), 0o644)
	os.WriteFile(filepath.Join(b.Dir, "otro.txt"), []byte("x\n"), 0o644)

	m.integrate("w-a")
	if ja, _ := m.Get("w-a"); !ja.Integrated {
		t.Fatalf("w-a debía integrarse: %+v", ja.Events)
	}
	m.integrate("w-b")
	jb, _ := m.Get("w-b")
	if jb.Integrated || len(jb.Conflict) != 1 || jb.Conflict[0] != "a.txt" {
		t.Fatalf("w-b debía quedar en conflicto sobre a.txt: %+v %+v", jb.Conflict, jb.Events)
	}
	// sin resolver, no avanza
	m.integrate("w-b")
	if jb, _ = m.Get("w-b"); jb.Integrated {
		t.Fatal("no debía integrarse con marcadores")
	}
	// el worker resuelve y se integra
	os.WriteFile(filepath.Join(b.Dir, "a.txt"), []byte("uno\nDOS-A y DOS-B\ntres\n"), 0o644)
	m.integrate("w-b")
	if jb, _ = m.Get("w-b"); !jb.Integrated || len(jb.Conflict) != 0 {
		t.Fatalf("w-b debía integrarse tras resolver: %+v %+v", jb.Conflict, jb.Events)
	}
	run := m.RunFor("o", jb.Repo)
	if got, _ := os.ReadFile(filepath.Join(run.Worktree, "a.txt")); !strings.Contains(string(got), "DOS-A y DOS-B") {
		t.Fatalf("el run no tiene lo resuelto: %s", got)
	}
	if _, err := os.Stat(filepath.Join(run.Worktree, "otro.txt")); err != nil {
		t.Fatal("falta otro.txt en el run")
	}

	// un lector posterior ve el run
	r := &Job{ID: "w-r", Orch: "o", Name: "r", Mode: "read", Cwd: repo, Dir: repo, Status: JobDone}
	m.jobs["w-r"] = r
	if err := m.prepareDir(r); err != nil || r.Worktree == "" {
		t.Fatalf("el lector debía tener una copia del run: %v", err)
	}
	if got, _ := os.ReadFile(filepath.Join(r.Dir, "a.txt")); !strings.Contains(string(got), "DOS-A y DOS-B") {
		t.Fatal("el lector no ve el run")
	}

	// aplicar: repo en rama protegida se rehúsa; en rama de trabajo, une
	exec.Command("git", "-C", repo, "checkout", "-q", "-b", "main").Run()
	if err := m.ApplyRun(run.ID); err == nil || !strings.Contains(err.Error(), "protegida") {
		t.Fatalf("debía rehusar en main: %v", err)
	}
	exec.Command("git", "-C", repo, "checkout", "-q", "-b", "feat/z").Run()
	if err := m.ApplyRun(run.ID); err != nil {
		t.Fatalf("applyRun: %v", err)
	}
	if got, _ := os.ReadFile(filepath.Join(repo, "a.txt")); !strings.Contains(string(got), "DOS-A y DOS-B") {
		t.Fatalf("el repo no recibió el run: %s", got)
	}
	if m.RunFor("o", repo) != nil {
		t.Fatal("el run debía cerrarse")
	}
	if ja, _ := m.Get("w-a"); !ja.Applied {
		t.Fatal("w-a debía quedar aplicado")
	}
	if out, _ := exec.Command("git", "-C", repo, "branch", "--list", "cpm/*").Output(); strings.TrimSpace(string(out)) != "" {
		t.Fatalf("quedaron ramas cpm/*: %s", out)
	}
}

// Entregar deja el run como rama del repo aunque la persona esté en main: no se une a nada ni se toca su checkout.
func TestDeliverRun(t *testing.T) {
	m, _ := testService(t)
	repo := t.TempDir()
	gitRepo(t, repo)
	exec.Command("git", "-C", repo, "checkout", "-q", "-b", "main").Run()
	j := &Job{ID: "w-a", Orch: "o", Name: "a", Task: "t", Mode: "edit", Cwd: repo, Dir: repo, Status: JobDone,
		Files: []string{}, Pending: []*Approval{}, Events: []JobEvent{}, Tail: []string{}}
	m.jobs[j.ID] = j
	m.order = append(m.order, j.ID)
	if err := m.prepareDir(j); err != nil {
		t.Fatal(err)
	}
	os.WriteFile(filepath.Join(j.Dir, "nuevo.txt"), []byte("x\n"), 0o644)
	m.integrate(j.ID)
	run := m.RunFor("o", j.Repo)
	if run == nil || !strings.HasPrefix(run.Branch, "orq/") {
		t.Fatalf("el run debía tener rama orq/*: %+v", run)
	}
	if len(m.RunsView()) != 1 {
		t.Fatal("un run con cambios debía verse")
	}
	for _, bad := range []string{"main", "cpm/algo", "con espacio"} {
		if _, err := m.DeliverRun(run.ID, bad); err == nil {
			t.Fatalf("debía rehusar el nombre %q", bad)
		}
	}
	got, err := m.DeliverRun(run.ID, "feat/WEB-1-prueba")
	if err != nil || got != "feat/WEB-1-prueba" {
		t.Fatalf("deliver: %q %v", got, err)
	}
	if out, _ := exec.Command("git", "-C", repo, "show", "feat/WEB-1-prueba:nuevo.txt").Output(); strings.TrimSpace(string(out)) != "x" {
		t.Fatalf("la rama entregada no tiene el trabajo: %q", out)
	}
	if out, _ := exec.Command("git", "-C", repo, "branch", "--show-current").Output(); strings.TrimSpace(string(out)) != "main" {
		t.Fatalf("no debía tocar la rama de la persona: %s", out)
	}
	if m.RunFor("o", repo) != nil {
		t.Fatal("el run debía cerrarse")
	}
	if _, err := os.Stat(run.Worktree); err == nil {
		t.Fatal("debía borrarse el worktree del run")
	}
	if out, _ := exec.Command("git", "-C", repo, "branch", "--list", "cpm/*", "orq/*").Output(); strings.TrimSpace(string(out)) != "" {
		t.Fatalf("quedaron ramas temporales: %s", out)
	}
	if ja, _ := m.Get("w-a"); !ja.Applied {
		t.Fatal("w-a debía quedar aplicado")
	}
}

// Un run sin cambios no se muestra: no hay nada para aplicar ni entregar.
func TestEmptyRunHidden(t *testing.T) {
	m, _ := testService(t)
	repo := t.TempDir()
	gitRepo(t, repo)
	m.integ.Lock()
	_, err := m.ensureRun("o", repo)
	m.integ.Unlock()
	if err != nil {
		t.Fatal(err)
	}
	if len(m.RunsView()) != 0 {
		t.Fatal("un run vacío no debía mostrarse")
	}
	if len(m.allRuns()) != 1 {
		t.Fatal("pero sigue existiendo para limpiarlo")
	}
}

func TestStageGate(t *testing.T) {
	m, _ := testService(t)
	cfg := Config{Stages: [][]string{{"dev-back", "dev-front"}, {"tester"}, {"qa"}}, MaxRounds: 1}
	cfg.NormalizeShape()
	add := func(id, role string, stage int, st string, integrated bool) {
		m.jobs[id] = &Job{ID: id, Orch: "o", Role: role, Stage: stage, Status: st, Mode: "edit", Worktree: "/w", Integrated: integrated}
		m.order = append(m.order, id)
	}
	gate := func(role string) (int, bool, error) {
		m.mu.Lock()
		defer m.mu.Unlock()
		return m.stageGateLocked("o", cfg, role)
	}
	if st, _, err := gate("dev-back"); err != nil || st != 1 {
		t.Fatalf("etapa 1 libre: %d %v", st, err)
	}
	if st, _, err := gate("otro-rol"); err != nil || st != 0 {
		t.Fatalf("rol fuera del flujo es libre: %d %v", st, err)
	}
	add("a", "dev-back", 1, jobRunning, false)
	if _, _, err := gate("tester"); err == nil {
		t.Fatal("tester no puede arrancar con dev-back en curso")
	}
	m.jobs["a"].Status = JobDone // terminó pero sin integrar
	if _, _, err := gate("tester"); err == nil {
		t.Fatal("tester no puede arrancar hasta que se integre")
	}
	m.jobs["a"].Integrated = true
	if st, rw, err := gate("tester"); err != nil || st != 2 || rw {
		t.Fatalf("tester debía poder: %d %v %v", st, rw, err)
	}
	add("t", "tester", 2, JobDone, true)
	if _, _, err := gate("qa"); err != nil {
		t.Fatalf("qa debía poder: %v", err)
	}
	// retrabajo: volver a dev-back con tester ya arrancado
	if st, rw, err := gate("dev-back"); err != nil || st != 1 || !rw {
		t.Fatalf("retrabajo debía permitirse: %d %v %v", st, rw, err)
	}
	add("a2", "dev-back", 1, JobDone, true)
	m.jobs["a2"].Rework = true
	if _, _, err := gate("dev-back"); err == nil || !strings.Contains(err.Error(), "tope") {
		t.Fatalf("debía cortar por tope de vueltas: %v", err)
	}
}

// Cerrar un orquestador con un worker integrado exige confirmar y descarta el run.
func TestCloseOrchestratorWithRun(t *testing.T) {
	m, repo := testService(t)
	gitRepo(t, repo)
	m.mu.Lock()
	m.jobs["j1"] = &Job{ID: "j1", Orch: "o1", Repo: repo, Worktree: "/nada/wt", Integrated: true, Status: JobDone}
	m.order = append(m.order, "j1")
	m.runs[runKey("o1", repo)] = &Run{ID: "r1", Orch: "o1", Repo: repo}
	m.mu.Unlock()
	if n := m.UnappliedRuns("o1"); n != 1 {
		t.Fatalf("esperaba 1 run con cambios, dio %d", n)
	}
	if n := m.UnappliedRuns("otro"); n != 0 {
		t.Fatalf("otro orquestador no tiene runs, dio %d", n)
	}
	// un worker terminado con cambios sin aplicar también cuenta, y uno de otro orquestador no
	m.mu.Lock()
	m.jobs["j2"] = &Job{ID: "j2", Orch: "o1", Repo: repo, Worktree: "/nada/wt2", Status: JobDone, Files: []string{"a.go"}}
	m.jobs["j3"] = &Job{ID: "j3", Orch: "otro", Repo: repo, Status: JobDone}
	m.order = append(m.order, "j2", "j3")
	m.allow["o1"] = []string{"go test"}
	m.mu.Unlock()
	if n := m.UnappliedRuns("o1"); n != 2 {
		t.Fatalf("esperaba run + worker suelto, dio %d", n)
	}
	m.DropOrch("o1")
	if len(m.RunsView()) != 0 {
		t.Fatal("cerrar el orquestador debía limpiar su run")
	}
	if _, ok := m.Get("j1"); ok {
		t.Fatal("los jobs del orquestador debían salir del tablero")
	}
	if _, ok := m.Get("j2"); ok {
		t.Fatal("los jobs del orquestador debían salir del tablero")
	}
	if _, ok := m.Get("j3"); !ok || len(m.View()) != 1 {
		t.Fatal("no debía tocar jobs de otro orquestador")
	}
	if len(m.allow["o1"]) != 0 {
		t.Fatal("debía olvidar los comandos permitidos")
	}
}

func TestRepoRules(t *testing.T) {
	base := t.TempDir()
	mk := func(n string) string { d := filepath.Join(base, n); os.MkdirAll(d, 0o755); return d }
	poc, mcp, front := mk("app-demo"), mk("mcp-viejo"), mk("app-front")
	cfg := Config{Repos: []RepoRule{
		{Path: mcp, ReadOnly: true, Roles: []string{"seguridad", "qa"}},
		{Path: poc},
		{Path: front, Roles: []string{"dev-front"}},
	}}
	cfg.Normalize(nil)
	if len(cfg.Repos) != 3 || len(cfg.Folders) != 3 {
		t.Fatalf("las carpetas con regla deben quedar habilitadas: %+v", cfg)
	}
	deep := filepath.Join(mcp, "src")
	os.MkdirAll(deep, 0o755)
	cases := []struct {
		name, dir, role, mode string
		ok                    bool
	}{
		{"auditor lee mcp", mcp, "seguridad", "read", true},
		{"subcarpeta hereda la regla", deep, "seguridad", "read", true},
		{"dev no entra a mcp", mcp, "dev-poc", "edit", false},
		{"nadie edita mcp, ni el rol permitido", mcp, "seguridad", "edit", false},
		{"sin rol no entra a un repo restringido", mcp, "", "read", false},
		{"repo sin restricción acepta cualquiera", poc, "dev-poc", "edit", true},
		{"dev-front solo en front", front, "dev-front", "edit", true},
		{"otro rol no entra a front", front, "dev-poc", "edit", false},
		{"carpeta sin regla es libre", base, "dev-poc", "edit", true},
	}
	for _, c := range cases {
		if err := cfg.checkRepo(c.dir, c.role, c.mode); (err == nil) != c.ok {
			t.Errorf("%s: err=%v, esperado ok=%v", c.name, err, c.ok)
		}
	}
	if got := cfg.reposFor("dev-front"); len(got) != 2 {
		t.Errorf("dev-front: poc (libre) y front: %v", got)
	}
	if got := cfg.reposFor("seguridad"); len(got) != 2 {
		t.Errorf("seguridad: mcp y poc: %v", got)
	}
}

func TestRepoRulesTravelInTemplates(t *testing.T) {
	c := Config{Repos: []RepoRule{{Path: ap("/no/existe/x"), ReadOnly: true, Roles: []string{"qa", "mal nombre!"}}, {Path: "relativa"}}}
	c.NormalizeShape()
	if len(c.Repos) != 1 || c.Repos[0].Path != ap("/no/existe/x") || !c.Repos[0].ReadOnly || len(c.Repos[0].Roles) != 1 {
		t.Fatalf("plantilla: %+v", c.Repos)
	}
}

func TestReferenceDirs(t *testing.T) {
	base := t.TempDir()
	mk := func(n string) string { d := filepath.Join(base, n); os.MkdirAll(d, 0o755); return d }
	poc, mcp, ev := mk("poc"), mk("mcp"), mk("ev")
	cfg := Config{Repos: []RepoRule{{Path: poc}, {Path: mcp, ReadOnly: true}, {Path: ev, ReadOnly: true}}}
	cfg.Normalize(nil)
	if got := cfg.referenceDirs(poc); len(got) != 2 {
		t.Fatalf("desde poc se leen mcp y ev: %v", got)
	}
	if got := cfg.referenceDirs(filepath.Join(mcp, "src")); len(got) != 1 || got[0] != cfg.Repos[2].Path {
		t.Fatalf("dentro de mcp solo queda ev: %v", got)
	}
	if got := (Config{}).referenceDirs(poc); len(got) != 0 {
		t.Fatalf("sin reglas no hay referencias: %v", got)
	}
}

func TestStopWorkers(t *testing.T) {
	m, _ := testService(t)
	add := func(id, orch, st string) {
		m.jobs[id] = &Job{ID: id, Orch: orch, Status: st, Pending: []*Approval{}, Events: []JobEvent{}}
		m.order = append(m.order, id)
	}
	add("a", "o1", jobRunning)
	add("b", "o1", jobWaiting)
	add("c", "o1", JobQueued)
	add("d", "o1", JobDone)
	add("e", "o2", jobRunning) // de otro orquestador: no se toca
	if n := m.StopWorkers("o1", "prueba"); n != 3 {
		t.Fatalf("debían cortarse 3, fueron %d", n)
	}
	for id, want := range map[string]string{"a": jobCancelled, "b": jobCancelled, "c": jobCancelled, "d": JobDone, "e": jobRunning} {
		if got := m.jobs[id].Status; got != want {
			t.Errorf("%s: %s, esperado %s", id, got, want)
		}
	}
}

func TestSafeCompound(t *testing.T) {
	dir := ap("/w/run/wk")
	ok := []string{
		`cd src/panel && wc -l *.mjs publico/index.html; head -80 ../../docs/PENDIENTES.md; ls ../../tests; grep -n "test" ../../package.json`,
		`ls -la`, "cd " + msys("/w/run/wk") + "/src && ls", `grep -rn foo . | head -20`, `sed -n 15,135p chains/p.py`, `pytest 2>&1 | tail -5`,
	}
	bad := []string{
		`cd /home/user/code/acme/app-demo && ls`, `cd .. && ls`, `ls; rm x`, `cat a > b`, `echo $(whoami)`,
		`find . -name x -delete`, `ls && sed -i s/a/b/ f`, "echo `id`", `sort -o out in`, `ls &`, `cd ~ && ls`,
	}
	for _, c := range ok {
		if !safeCompound(c, dir) {
			t.Errorf("debería aprobarse solo: %s", c)
		}
	}
	for _, c := range bad {
		if safeCompound(c, dir) {
			t.Errorf("no debería aprobarse solo: %s", c)
		}
	}
}

// Claude Code descarta toda la lista de herramientas si un esquema trae null donde espera una lista
// (le pasó a "required": null en check y status: el orquestador arrancaba sin ver ninguna herramienta).
func TestMCPToolsHaveNoNulls(t *testing.T) {
	var walk func(v any, path string)
	walk = func(v any, path string) {
		switch x := v.(type) {
		case nil:
			t.Errorf("null en %s", path)
		case []any:
			for i, e := range x {
				walk(e, fmt.Sprintf("%s[%d]", path, i))
			}
		case map[string]any:
			for k, e := range x {
				walk(e, path+"."+k)
			}
		}
	}
	for name, tools := range map[string][]toolDef{"orquestador": orchTools, "worker": workerTools} {
		b, _ := json.Marshal(map[string]any{"tools": tools})
		var generic any
		json.Unmarshal(b, &generic)
		walk(generic, name)
	}
}

// Los pasos de un worker tienen valor por defecto y se acotan: sin tope un worker perdido podría dar
// vueltas hasta agotar la ventana del plan.
func TestNormalizeShapeMaxTurns(t *testing.T) {
	cases := map[int]int{0: 40, 3: 5, 40: 40, 500: maxTurnsCap}
	for in, want := range cases {
		c := Config{MaxTurns: in}
		c.NormalizeShape()
		if c.MaxTurns != want {
			t.Errorf("MaxTurns %d: dio %d, esperaba %d", in, c.MaxTurns, want)
		}
	}
}

// Un orquestador no puede pedir más workers, rondas ni tiempo que los topes: gastarían la ventana del plan.
func TestNormalizeShapeTopes(t *testing.T) {
	c := Config{MaxParallel: 50, MaxTotal: 500, TimeoutSec: 99999, QuotaPct: 100, MaxRounds: 9}
	c.NormalizeShape()
	if c.MaxParallel != maxParallelCap || c.MaxTotal != maxTotalCap || c.TimeoutSec != maxTimeoutSec || c.QuotaPct != maxQuotaPct || c.MaxRounds != maxRoundsCap {
		t.Errorf("sin acotar: %+v", c)
	}
}

// El modo coordinador cambia solo las instrucciones; la guía clásica sigue siendo la de siempre.
func TestGuideFor(t *testing.T) {
	if GuideFor(Config{}) != OrchestratorGuide {
		t.Error("sin Coordinator tiene que usar la guía de siempre")
	}
	g := GuideFor(Config{Coordinator: true})
	if g != CoordinatorGuide || !strings.Contains(g, "criterios de aceptación") {
		t.Error("con Coordinator tiene que usar la guía del coordinador")
	}
	if strings.Contains(g, "'") {
		t.Error("la guía va entre comillas simples en la línea de comandos: no puede llevar apóstrofos")
	}
}

func TestAccessPerRoleInFolder(t *testing.T) {
	base := t.TempDir()
	api, web := filepath.Join(base, "api"), filepath.Join(base, "web")
	os.MkdirAll(api, 0o755)
	os.MkdirAll(web, 0o755)
	cfg := Config{Repos: []RepoRule{
		{Path: api, Roles: []string{"back"}, Access: map[string]string{"back": "edit"}},
		{Path: web, Roles: []string{"back", "front", "revisor"}, Access: map[string]string{"back": "read", "front": "edit", "revisor": "edit", "malo": "x"}},
	}}
	cfg.Normalize(nil)
	if _, ok := cfg.Repos[1].Access["malo"]; ok || len(cfg.Repos[1].Access) != 3 {
		t.Fatalf("debía descartar valores inválidos: %v", cfg.Repos[1].Access)
	}
	cases := []struct{ name, dir, role, mode, want string }{
		{"back edita en api", api, "back", "edit", "edit"},
		{"el mismo rol solo lee en web", web, "back", "edit", "read"},
		{"front edita en web", web, "front", "edit", "edit"},
		{"un rol que solo lee sube a edit si la carpeta lo dice", web, "revisor", "read", "edit"},
		{"un rol de pruebas sigue siendo de pruebas", web, "front", "test", "test"},
		{"sin entrada, manda el modo del rol", base, "back", "edit", "edit"},
		{"sin rol no cambia", web, "", "edit", "edit"},
	}
	for _, c := range cases {
		if got := cfg.modeIn(c.dir, c.role, c.mode); got != c.want {
			t.Errorf("%s: %q, esperado %q", c.name, got, c.want)
		}
	}
	// Bajado a lectura, el rol ya no choca con el chequeo de la carpeta.
	if err := cfg.checkRepo(web, "back", cfg.modeIn(web, "back", "edit")); err != nil {
		t.Errorf("back lee en web: %v", err)
	}
}
