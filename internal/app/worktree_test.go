package app

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"testing"
	"time"
)

// appConWorktree arma la app de pruebas con una cuenta y un repo con un commit, y devuelve el repo.
// fakeClaudeOnPath hace que la sesión encuentre el claude de mentira de bin y no el instalado. No alcanza con ponerlo primero en
// el PATH: la sesión abre el shell del usuario y su rc (en Omarchy, también el de los shells no interactivos) vuelve a poner
// adelante la carpeta del claude real. Sin esto el test corría el claude de verdad. Por eso el shell de estos tests no lee
// ninguna configuración del usuario.
func fakeClaudeOnPath(t *testing.T, bin string) {
	t.Helper()
	sh := filepath.Join(bin, "shell-limpio")
	os.WriteFile(sh, []byte("#!/bin/sh\nexec bash --noprofile --norc \"$@\"\n"), 0o755)
	t.Setenv("SHELL", sh)
	t.Setenv("PATH", bin+string(os.PathListSeparator)+os.Getenv("PATH"))
}

func appConWorktree(t *testing.T) (*App, string) {
	t.Helper()
	a, dir := testApp(t)
	cfg := t.TempDir() // la carpeta de la cuenta: sin tocar la real
	base := filepath.Join(t.TempDir(), "profiles.json")
	os.WriteFile(base, []byte(`{"profiles":[{"name":"work","label":"W","configDir":`+strconv.Quote(cfg)+`,"color":"#f80"}]}`), 0o600)
	t.Setenv("CPM3_CFG_PRUEBA", cfg)
	t.Setenv("CPM3_PROFILES", base)
	repo := filepath.Join(dir, "mi-app")
	os.Mkdir(repo, 0o755)
	gitRepo(t, repo)
	t.Cleanup(func() {
		a.State.mu.Lock()
		var vivas []*Session
		for _, s := range a.State.sessions {
			s.term.Kill()
			vivas = append(vivas, s)
		}
		a.State.mu.Unlock()
		// En Windows no se puede borrar una carpeta que un proceso todavía tiene como directorio de trabajo.
		for _, s := range vivas {
			for i := 0; i < 50 && s.term.Alive(); i++ {
				time.Sleep(100 * time.Millisecond)
			}
		}
	})
	return a, repo
}

func TestValidateCreateWorktree(t *testing.T) {
	a, repo := appConWorktree(t)
	for nombre, in := range map[string]createIn{
		"sin nombre":        {Profile: "work", Cwd: repo, Worktree: true},
		"nombre sin letras": {Profile: "work", Cwd: repo, Worktree: true, Name: "***"},
		"con retomar":       {Profile: "work", Cwd: repo, Worktree: true, Name: "bugs", Resume: "abc"},
	} {
		if _, _, err := a.validateCreate(in); err == nil {
			t.Errorf("%s: debía rechazarse", nombre)
		}
	}
	if _, _, err := a.validateCreate(createIn{Profile: "work", Cwd: repo, Worktree: true, Name: "bugs"}); err != nil {
		t.Errorf("con nombre es válido: %v", err)
	}
	// Una carpeta que no es un repo se rechaza al crear, con un 400 claro y sin dejar nada armado.
	v, code, err := a.createSession(createIn{Profile: "work", Cwd: t.TempDir(), Kind: "shell", Worktree: true, Name: "bugs"})
	if err == nil || code != http.StatusBadRequest || v.ID != "" {
		t.Errorf("fuera de un repo: %v %d", err, code)
	}
}

// El recorrido completo: crear con worktree, mirar el estado, cerrar dejándolo y cerrar borrándolo (con la confirmación
// que pide cuando hay algo sin subir).
func TestSessionWorktreeLifecycle(t *testing.T) {
	a, repo := appConWorktree(t)
	v, code, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "shell", Worktree: true, Name: "Bugs"})
	if err != nil {
		t.Fatalf("createSession: %v (%d)", err, code)
	}
	if v.Worktree == nil || v.Cwd != v.Worktree.Path || v.Name != "Bugs" {
		t.Fatalf("la sesión debía abrir en el worktree: %+v", v)
	}
	// Se compara por archivo y no por texto: en Windows la misma carpeta puede escribirse con nombre corto (RUNNER~1) o largo.
	want, _ := os.Stat(filepath.Join(filepath.Dir(repo), "mi-app-worktrees"))
	got, _ := os.Stat(filepath.Dir(v.Worktree.Path))
	if want == nil || got == nil || !os.SameFile(want, got) {
		t.Errorf("el worktree va en la carpeta hermana del repo: %s", v.Worktree.Path)
	}

	llamar := func(h http.HandlerFunc, metodo, url string) *httptest.ResponseRecorder {
		w := httptest.NewRecorder()
		r := httptest.NewRequest(metodo, url, nil)
		r.SetPathValue("id", v.ID)
		h(w, r)
		return w
	}

	w := llamar(a.apiSessionWorktree, "GET", "/api/sessions/x/worktree")
	var e struct {
		Existe, Pendiente bool
		Dirty, Unpushed   int
	}
	json.NewDecoder(w.Body).Decode(&e)
	if w.Code != 200 || e.Pendiente {
		t.Fatalf("recién creado: %d %s", w.Code, w.Body)
	}

	// Algo sin commitear: cerrar pidiendo borrar se frena con un 409 y la sesión sigue abierta.
	os.WriteFile(filepath.Join(v.Worktree.Path, "nuevo.txt"), []byte("x"), 0o644)
	w = llamar(a.apiDeleteSession, "DELETE", "/api/sessions/x?worktree=remove")
	if w.Code != http.StatusConflict || !strings.Contains(w.Body.String(), "sin commitear") {
		t.Fatalf("debía pedir confirmación: %d %s", w.Code, w.Body)
	}
	if a.State.session(v.ID) == nil {
		t.Fatal("la sesión no se cierra mientras se espera la confirmación")
	}

	// Confirmando se borra todo.
	w = llamar(a.apiDeleteSession, "DELETE", "/api/sessions/x?worktree=remove&worktreeForce=1")
	if w.Code != 200 || !strings.Contains(w.Body.String(), `"removed"`) {
		t.Fatalf("con la confirmación debía borrar: %d %s", w.Code, w.Body)
	}
	if _, err := os.Stat(v.Worktree.Path); err == nil {
		t.Error("la carpeta del worktree debía desaparecer")
	}
	if a.State.session(v.ID) != nil {
		t.Error("la sesión debía cerrarse")
	}
}

func TestCloseSessionKeepsWorktreeByDefault(t *testing.T) {
	a, repo := appConWorktree(t)
	v, _, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "shell", Worktree: true, Name: "tarea"})
	if err != nil {
		t.Fatal(err)
	}
	w := httptest.NewRecorder()
	r := httptest.NewRequest("DELETE", "/api/sessions/x", nil)
	r.SetPathValue("id", v.ID)
	s := a.State.session(v.ID)
	a.apiDeleteSession(w, r)
	if w.Code != http.StatusNoContent {
		t.Fatalf("sin pedir borrar, cierra y listo: %d", w.Code)
	}
	// La sesión ya salió del estado, así que la limpieza general no la ve: se espera acá a que muera su terminal
	// (en Windows una carpeta con un proceso adentro no se puede borrar).
	for i := 0; i < 50 && s.term.Alive(); i++ {
		time.Sleep(100 * time.Millisecond)
	}
	if _, err := os.Stat(v.Worktree.Path); err != nil {
		t.Error("sin ?worktree=remove el worktree se queda")
	}
}

func TestApiRepo(t *testing.T) {
	a, repo := appConWorktree(t)
	ver := func(dir string) map[string]any {
		w := httptest.NewRecorder()
		a.apiRepo(w, httptest.NewRequest("GET", "/api/repo?path="+dir, nil))
		var m map[string]any
		json.NewDecoder(w.Body).Decode(&m)
		return m
	}
	if m := ver(repo); m["repo"] != true || m["branch"] != "feat/x" {
		t.Errorf("repo: %v", m)
	}
	if m := ver(t.TempDir()); m["repo"] != false {
		t.Errorf("no repo: %v", m)
	}
}

// Una bifurcación hereda la carpeta del worktree pero no es su dueña: borrar el worktree desde la sesión original se frena
// mientras la bifurcación siga abierta, para no dejarla sin carpeta.
func TestWorktreeNoSeBorraSiOtraSesionLoUsa(t *testing.T) {
	a, repo := appConWorktree(t)
	v, _, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "shell", Worktree: true, Name: "tarea"})
	if err != nil {
		t.Fatal(err)
	}
	otra, _, err := a.createSession(createIn{Profile: "work", Cwd: v.Cwd, Kind: "shell", Name: "hermana"})
	if err != nil {
		t.Fatal(err)
	}
	w := httptest.NewRecorder()
	r := httptest.NewRequest("DELETE", "/api/sessions/x?worktree=remove&worktreeForce=1", nil)
	r.SetPathValue("id", v.ID)
	a.apiDeleteSession(w, r)
	if w.Code != http.StatusConflict || !strings.Contains(w.Body.String(), otra.Name) {
		t.Fatalf("debía frenarse por la otra sesión: %d %s", w.Code, w.Body)
	}
	if _, err := os.Stat(v.Worktree.Path); err != nil {
		t.Error("el worktree no se toca")
	}
}

// Si se elige una subcarpeta del repo, la sesión abre en la misma subcarpeta del worktree. La subcarpeta la da git: restar
// rutas fallaba en Windows, donde git devuelve la ruta larga y con otra mayúscula que la escrita.
func TestWorktreeAbreEnLaMismaSubcarpeta(t *testing.T) {
	a, repo := appConWorktree(t)
	sub := filepath.Join(repo, "src", "app")
	os.MkdirAll(sub, 0o755)
	os.WriteFile(filepath.Join(sub, "x.txt"), []byte("x"), 0o644)
	for _, c := range [][]string{{"add", "src"}, {"commit", "-m", "sub"}} {
		if out, err := exec.Command("git", append([]string{"-C", repo}, c...)...).CombinedOutput(); err != nil {
			t.Fatalf("git %v: %s", c, out)
		}
	}
	v, _, err := a.createSession(createIn{Profile: "work", Cwd: sub, Kind: "shell", Worktree: true, Name: "sub"})
	if err != nil {
		t.Fatal(err)
	}
	want, _ := os.Stat(filepath.Join(v.Worktree.Path, "src", "app"))
	got, _ := os.Stat(v.Cwd)
	if want == nil || got == nil || !os.SameFile(want, got) {
		t.Errorf("la sesión debía abrir en la misma subcarpeta del worktree: %s", v.Cwd)
	}
}

// Un worktree nuevo es una carpeta que Claude no conoce y pregunta si confía en ella. Si la cuenta ya confía en el repo, el
// servidor contesta solo, eligiendo la opción correcta aunque lo marcado sea «No, exit».
func TestWorktreeContestaSoloLaConfianzaSiElRepoEsDeConfianza(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("el claude de mentira es un script de bash")
	}
	a, repo := appConWorktree(t)
	cfg := os.Getenv("CPM3_CFG_PRUEBA")
	b, _ := json.Marshal(map[string]any{"projects": map[string]any{repo: map[string]bool{"hasTrustDialogAccepted": true}}})
	os.WriteFile(filepath.Join(cfg, ".claude.json"), b, 0o600)

	bin := t.TempDir()
	os.WriteFile(filepath.Join(bin, "claude"), []byte(`#!/bin/bash
printf 'Quick safety check: Is this a project you trust?\n'
printf ' ❯ No, exit\n   Yes, I trust this folder\n Enter to confirm · Esc to cancel\n'
IFS= read -rsn3 flecha
IFS= read -rsn1 enter
if [ "$flecha" = $'\x1b[B' ]; then printf 'Welcome to Claude Code\n'; else printf 'eligió mal\n'; fi
sleep 30
`), 0o755)
	fakeClaudeOnPath(t, bin)

	v, _, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "claude", Worktree: true, Name: "conf"})
	if err != nil {
		t.Fatal(err)
	}
	s := a.State.session(v.ID)
	ok := false
	for i := 0; i < 80 && !ok; i++ {
		time.Sleep(100 * time.Millisecond)
		ok = strings.Contains(s.flatTail(6000), "WelcometoClaudeCode")
	}
	if !ok {
		t.Fatalf("el diálogo debía contestarse solo con «Yes»: %q", s.flatTail(6000))
	}
}

// Si el repo no es de confianza, el diálogo se deja para la persona: nunca se acepta una carpeta que la cuenta no conoce.
func TestWorktreeNoContestaLaConfianzaDeUnRepoDesconocido(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("el claude de mentira es un script de bash")
	}
	a, repo := appConWorktree(t)
	bin := t.TempDir()
	os.WriteFile(filepath.Join(bin, "claude"), []byte(`#!/bin/bash
printf ' ❯ No, exit\n   Yes, I trust this folder\n Enter to confirm · Esc to cancel\n'
IFS= read -rsn1 tecla
printf 'RECIBIDO\n'
sleep 30
`), 0o755)
	fakeClaudeOnPath(t, bin)
	v, _, err := a.createSession(createIn{Profile: "work", Cwd: repo, Kind: "claude", Worktree: true, Name: "desc"})
	if err != nil {
		t.Fatal(err)
	}
	s := a.State.session(v.ID)
	time.Sleep(2 * time.Second)
	if strings.Contains(s.flatTail(6000), "RECIBIDO") {
		t.Fatal("no debía mandar ninguna tecla: el repo no es de confianza")
	}
	if s.screenPrompt() != "trust" {
		t.Errorf("el diálogo debía seguir esperando a la persona: %q", s.screenPrompt())
	}
}
