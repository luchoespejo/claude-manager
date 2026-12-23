package app

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/hub"
	"github.com/luchoespejo/claude-manager/internal/jira"
)

func gitIn(t *testing.T, dir string, args ...string) {
	t.Helper()
	if out, err := exec.Command("git", append([]string{"-C", dir}, args...)...).CombinedOutput(); err != nil {
		t.Fatalf("git %v: %s", args, out)
	}
}

func TestInspectAndOpenGuards(t *testing.T) {
	plain := t.TempDir()
	if ri := inspectRepo(plain); !ri.Exists || ri.IsGit {
		t.Errorf("carpeta sin git: %+v", ri)
	}
	if ri := inspectRepo(plain + "/no-existe"); ri.Exists {
		t.Error("carpeta inexistente")
	}
	repo := t.TempDir()
	gitIn(t, repo, "init", "-b", "main")
	gitIn(t, repo, "config", "user.email", "t@t")
	gitIn(t, repo, "config", "user.name", "t")
	gitIn(t, repo, "remote", "add", "origin", "https://usuario:CLAVE@github.com/Empresa/repo.git")
	os.WriteFile(repo+"/a.txt", []byte("a"), 0o644)
	gitIn(t, repo, "add", "a.txt")
	gitIn(t, repo, "commit", "-m", "uno")
	ri := inspectRepo(repo)
	if !ri.IsGit || ri.Branch != "main" || ri.Dirty != 0 || ri.Base != "main" || ri.Origin != "Empresa/repo" {
		t.Errorf("repo limpio: %+v", ri)
	}
	b, _ := json.Marshal(ri)
	if strings.Contains(string(b), "CLAVE") || strings.Contains(string(b), "usuario") {
		t.Error("el remoto no debe mostrar credenciales")
	}
	os.WriteFile(repo+"/b.txt", []byte("b"), 0o644)
	if ri := inspectRepo(repo); ri.Dirty != 1 {
		t.Errorf("cambios sin guardar: %+v", ri)
	}
	if remoteName("git@github.com:Empresa/repo.git") != "Empresa/repo" {
		t.Error("remoto scp")
	}
	for _, bad := range []string{"", "-x", "a b", "a..b", "x.lock", "~algo"} {
		if validRef(bad) {
			t.Errorf("%q no debía ser un nombre de rama válido", bad)
		}
	}
	if !validRef("fix/PROY-1-algo") {
		t.Error("fix/PROY-1-algo debía ser válido")
	}

	// «Abrir con tarjeta»: sin cuenta no avanza; con el árbol sucio no crea la rama.
	rt := t.TempDir()
	t.Setenv("CPM3_JIRA", t.TempDir())
	app := &App{Jira: jira.New(rt, jira.Deps{}), Hub: hub.New()}
	// El cwd se arma con Marshal: en Windows la ruta trae «\» y pegada a mano rompe el JSON.
	jsonBody := func(account string) string {
		b, _ := json.Marshal(map[string]any{"account": account, "key": "PROY-1", "cwd": repo, "createBranch": true, "branch": "fix/PROY-1-x"})
		return string(b)
	}
	body := jsonBody("zzzzzzzz")
	if w := call(app.apiJiraOpen, "POST", body); w.Code != 400 {
		t.Errorf("cuenta inexistente: %d", w.Code)
	}
	// Una cuenta con id conocido: se escribe donde New la lee, igual que después de un reinicio.
	cuentas, _ := json.Marshal([]jira.Account{{ID: "aaaaaaaa", Name: "S"}})
	os.WriteFile(rt+"/jira.json", cuentas, 0o600)
	app.Jira = jira.New(rt, jira.Deps{})
	body = jsonBody("aaaaaaaa")
	w := call(app.apiJiraOpen, "POST", body)
	if w.Code != 400 || !strings.Contains(w.Body.String(), "cambios sin guardar") {
		t.Errorf("árbol sucio: %d %s", w.Code, w.Body)
	}
	if ri := inspectRepo(repo); ri.Branch != "main" {
		t.Errorf("no debía cambiar de rama: %s", ri.Branch)
	}
}

func call(h http.HandlerFunc, method, body string, kv ...string) *httptest.ResponseRecorder {
	r := httptest.NewRequest(method, "/x", strings.NewReader(body))
	for i := 0; i+1 < len(kv); i += 2 {
		r.SetPathValue(kv[i], kv[i+1])
	}
	w := httptest.NewRecorder()
	h(w, r)
	return w
}
