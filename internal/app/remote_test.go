package app

import (
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/remote"
	"github.com/luchoespejo/claude-manager/internal/settings"
)

// remoteReq arma un pedido como lo manda `tailscale serve`: Host de la tailnet y cabeceras de proxy.
func remoteReq(method, path, user string, cookie *http.Cookie) *http.Request {
	r := httptest.NewRequest(method, "http://pc.tail1234.ts.net"+path, nil)
	r.Host = "pc.tail1234.ts.net"
	r.RemoteAddr = "100.64.0.9:5555"
	r.Header.Set("X-Forwarded-For", "100.64.0.9")
	r.Header.Set("X-Forwarded-Host", "pc.tail1234.ts.net")
	if user != "" {
		r.Header.Set("Tailscale-User-Login", user)
	}
	if cookie != nil {
		r.AddCookie(cookie)
	}
	return r
}

func remoteApp(t *testing.T, enabled bool) (*App, http.Handler) {
	t.Helper()
	app, _ := testApp(t)
	app.Settings.Update(func(s *Settings) error {
		s.Remote = remote.Config{Enabled: enabled, AllowedUsers: "yo@mail.com"}
		return nil
	})
	return app, app.guard(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { w.WriteHeader(http.StatusNoContent) }))
}

func do(h http.Handler, r *http.Request) *httptest.ResponseRecorder {
	w := httptest.NewRecorder()
	h.ServeHTTP(w, r)
	return w
}

func TestRemoteGate(t *testing.T) {
	_, h := remoteApp(t, false)
	if w := do(h, remoteReq("GET", "/login", "yo@mail.com", nil)); w.Code != 403 {
		t.Fatalf("apagado debía dar 403, dio %d", w.Code)
	}

	app, h := remoteApp(t, true)
	cases := []struct {
		name string
		req  *http.Request
		want int
	}{
		{"sin identidad (Funnel)", remoteReq("GET", "/login", "", nil), 403},
		{"usuario no permitido", remoteReq("GET", "/login", "otro@mail.com", nil), 403},
		{"usuario permitido, login", remoteReq("GET", "/login", "YO@mail.com", nil), 204},
		{"api sin cookie", remoteReq("GET", "/api/state", "yo@mail.com", nil), 401},
		{"página sin cookie va al login", remoteReq("GET", "/", "yo@mail.com", nil), 303},
	}
	bad := remoteReq("GET", "/login", "yo@mail.com", nil)
	bad.Host, bad.Header = "evil.com", http.Header{"Tailscale-User-Login": {"yo@mail.com"}}
	cases = append(cases, struct {
		name string
		req  *http.Request
		want int
	}{"host que no es de tailnet", bad, 403})
	for _, c := range cases {
		if w := do(h, c.req); w.Code != c.want {
			t.Errorf("%s: esperaba %d, dio %d", c.name, c.want, w.Code)
		}
	}

	// Vincular con la clave: mal y bien.
	post := func(key string) *httptest.ResponseRecorder {
		r := remoteReq("POST", "/login", "yo@mail.com", nil)
		r.Body = httptest.NewRequest("POST", "/", strings.NewReader(url.Values{"k": {key}}.Encode())).Body
		r.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		r.Header.Set("Origin", "https://pc.tail1234.ts.net")
		w := httptest.NewRecorder()
		app.routes().ServeHTTP(w, r)
		return w
	}
	if w := post("clave-mala"); w.Code != 401 {
		t.Fatalf("clave mala: dio %d", w.Code)
	}
	w := post(app.Remote.Key())
	if w.Code != 303 {
		t.Fatalf("clave buena: dio %d", w.Code)
	}
	var ck *http.Cookie
	for _, c := range w.Result().Cookies() {
		if c.Name == remote.Cookie {
			ck = c
		}
	}
	if ck == nil || !ck.HttpOnly || !ck.Secure || ck.SameSite != http.SameSiteStrictMode {
		t.Fatalf("la cookie debía ser HttpOnly+Secure+Strict: %+v", ck)
	}

	// Con la cookie: lo permitido pasa, lo demás no.
	allow := []string{"GET /api/state", "GET /ws/events", "GET /ws/term/abc", "POST /api/sessions", "POST /api/sessions/abc/restart", "POST /api/sessions/abc/fork", "POST /api/sessions/abc/image", "POST /api/sessions/abc/attach", "PATCH /api/sessions/abc", "DELETE /api/sessions/abc", "POST /api/jobs/j1/answer",
		"GET /api/sessions/abc/files", "GET /api/sessions/abc/file", "GET /api/sessions/abc/image", "GET /api/sessions/abc/chats", "GET /api/sessions/abc/git", "GET /api/sessions/abc/git/diff",
		"GET /api/profiles/work/models", "GET /api/profiles/work/auth", "GET /api/sessions/abc/git/graph", "GET /api/sessions/abc/git/commit", "GET /api/sessions/abc/git/inout", "GET /api/sessions/abc/git/file",
		"GET /api/repo", "GET /api/sessions/abc/worktree", "GET /api/m/chats",
		"GET /api/m/orch", "GET /api/m/orch/library", "POST /api/orch/o1/stop", "PUT /api/orch/o1/limits", "POST /api/jobs/j1/discard", "DELETE /api/jobs/j1", "GET /api/runs/r1/diff", "POST /api/runs/r1/apply", "POST /api/runs/r1/deliver", "POST /api/runs/r1/discard", "POST /api/mkdir",
		"POST /api/tasks", "PATCH /api/tasks/t1", "DELETE /api/tasks/t1",
		"POST /api/baul", "GET /api/baul", "DELETE /api/baul/20260101-101010-nota-ab12.json",
		"GET /api/m/jira/cards", "GET /api/m/jira/events", "POST /api/m/jira/seen", "POST /api/m/jira/open", "GET /api/m/jira/issue", "GET /api/m/jira/sprints"}
	for _, a := range allow {
		m, p, _ := strings.Cut(a, " ")
		r := remoteReq(m, p, "yo@mail.com", ck)
		r.Header.Set("Origin", "https://pc.tail1234.ts.net")
		if w := do(h, r); w.Code != 204 {
			t.Errorf("%s debía pasar, dio %d", a, w.Code)
		}
	}
	deny := []string{"GET /api/jira/events", "POST /api/jira/events/seen", "POST /api/jira/open", "PUT /api/sessions/abc/jira", "DELETE /api/sessions/abc/jira", "GET /api/inspect",
		"GET /api/jira/accounts/ab12cd34/issues/PROY-1", "POST /api/jira/accounts/ab12cd34/issues/PROY-1/transition", "POST /api/jira/accounts/ab12cd34/issues/PROY-1/assign", "GET /api/jira/accounts/ab12cd34/issues/PROY-1/assignees",
		"GET /api/jira/accounts/ab12cd34/sprints", "GET /api/jira/accounts", "POST /api/jira/accounts", "POST /api/jira/test", "GET /api/jira/accounts/ab12cd34/issues", "DELETE /api/jira/accounts/ab12cd34", "GET /api/sessions/abc/prs", "GET /api/sessions/abc/prs/12", "GET /api/prs", "GET /api/prs/org/repo/12", "POST /api/prs/org/repo/12/review", "POST /api/prs/org/repo/12/merge", "POST /api/prs/org/repo/12/agent", "POST /api/prs/org/repo/12/send", "PUT /api/settings", "GET /api/settings", "GET /api/remote", "POST /api/remote/rotate", "POST /hook", "POST /hook/worker",
		"POST /mcp/o/x", "POST /mcp/s/x", "PUT /api/orch/o1/config", "POST /api/orch/o1/restart", "POST /api/runs/r1/merge", "POST /api/open", "GET /api/read", "GET /api/raw",
		"POST /api/sessions/abc/git/commit", "POST /api/sessions/abc/git/stage", "POST /api/sessions/abc/git/unstage", "POST /api/sessions/abc/git/fetch",
		"POST /api/sessions/abc/files", "GET /api/sessions/abc/git/otra", "GET /api/sessions/abc/reveal", "POST /api/sessions/abc/reveal",
		"POST /api/profiles/work/auth", "DELETE /api/profiles/work", "POST /api/profiles",
		"GET /api/remotos", "PUT /api/remotos", "POST /api/remotos/PC/abrir",
		"GET /api/baul/20260101-101010-nota-ab12.json", "PUT /api/baul", "GET /api/baul/contenido", "GET /api/tasks", "PUT /api/tasks/t1"}
	for _, a := range deny {
		m, p, _ := strings.Cut(a, " ")
		r := remoteReq(m, p, "yo@mail.com", ck)
		r.Header.Set("Origin", "https://pc.tail1234.ts.net")
		if w := do(h, r); w.Code != 403 {
			t.Errorf("%s debía dar 403, dio %d", a, w.Code)
		}
	}

	// Origin de otra página: rechazado aunque tenga cookie.
	r := remoteReq("POST", "/api/sessions", "yo@mail.com", ck)
	r.Header.Set("Origin", "https://evil.example")
	if w := do(h, r); w.Code != 403 {
		t.Errorf("Origin ajeno debía dar 403, dio %d", w.Code)
	}

	// Rotar la clave invalida los dispositivos vinculados.
	app.Remote.Rotate()
	if w := do(h, remoteReq("GET", "/api/state", "yo@mail.com", ck)); w.Code != 401 {
		t.Errorf("tras rotar debía dar 401, dio %d", w.Code)
	}
}

// Probar claves equivocadas bloquea la IP un rato, también para las rutas de datos.
func TestRemoteLockout(t *testing.T) {
	app, h := remoteApp(t, true)
	for i := 0; i < remote.MaxFails; i++ {
		app.Remote.Link("100.64.0.9", "mala")
	}
	if w := do(h, remoteReq("GET", "/api/state", "yo@mail.com", nil)); w.Code != 429 {
		t.Fatalf("tras %d claves malas debía bloquear, dio %d", remote.MaxFails, w.Code)
	}
}

// Un celular con la sesión vencida sigue consultando: eso no puede bloquearlo, porque después no podría volver a vincular.
func TestExpiredCookiePollingDoesNotLockOut(t *testing.T) {
	app, h := remoteApp(t, true)
	vencida := &http.Cookie{Name: remote.Cookie, Value: "sesion-vencida"}
	for i := 0; i < remote.MaxFails*3; i++ {
		if w := do(h, remoteReq("GET", "/api/state", "yo@mail.com", vencida)); w.Code != 401 {
			t.Fatalf("una cookie vencida debía dar 401, dio %d", w.Code)
		}
	}
	if app.Remote.Locked("100.64.0.9") {
		t.Fatal("consultar con la cookie vencida no debía bloquear la IP")
	}
	if _, err := app.Remote.Link("100.64.0.9", app.Remote.Key()); err != nil {
		t.Fatalf("debía poder volver a vincular: %v", err)
	}
}

func TestRemoteSettingsNeedUser(t *testing.T) {
	s := settings.Defaults()
	s.Remote = remote.Config{Enabled: true}
	if err := settings.Validate(&s); err == nil {
		t.Fatal("remoto activo sin usuarios debía fallar")
	}
}

// Un pedido directo (sin cabeceras de proxy) nunca puede usar la cookie remota ni /login.
func TestLocalIgnoresRemote(t *testing.T) {
	app, h := remoteApp(t, true)
	ck := &http.Cookie{Name: remote.Cookie, Value: app.Remote.NewSession()}
	r := httptest.NewRequest("GET", "http://127.0.0.1:18992/api/state", nil)
	r.AddCookie(ck)
	if w := do(h, r); w.Code != 401 {
		t.Fatalf("la cookie remota no debe valer en local, dio %d", w.Code)
	}
}

// Por el acceso remoto, el contenido de archivos sensibles no sale aunque estén dentro de la carpeta de la sesión;
// desde la PC (sin cabeceras de proxy) sí se ven.
func TestRemoteHidesSensitiveContent(t *testing.T) {
	app, dir := testApp(t)
	gitRepo(t, dir)
	os.WriteFile(filepath.Join(dir, ".env"), []byte("SECRETO=1\n"), 0o644)
	os.WriteFile(filepath.Join(dir, "notas.txt"), []byte("hola\n"), 0o644)
	os.Symlink(filepath.Join(dir, ".env"), filepath.Join(dir, "atajo.txt"))
	exec.Command("git", "-C", dir, "add", ".env", "notas.txt").Run()
	exec.Command("git", "-C", dir, "commit", "-m", "con env").Run()
	app.State.sessions["s1"] = &Session{app: app, SessionInfo: SessionInfo{ID: "s1", Cwd: dir, Kind: "claude"}}

	get := func(h http.HandlerFunc, path string, remote bool) *httptest.ResponseRecorder {
		r := httptest.NewRequest("GET", path, nil)
		r.SetPathValue("id", "s1")
		if remote {
			r.Header.Set("X-Forwarded-For", "100.64.0.9")
		}
		w := httptest.NewRecorder()
		h(w, r)
		return w
	}
	for _, c := range []struct {
		path string
		want int
	}{{"/f?path=.env", 403}, {"/f?path=atajo.txt", 403}, {"/f?path=notas.txt", 200}} {
		if w := get(app.apiFile, c.path, true); w.Code != c.want {
			t.Errorf("remoto %s: esperaba %d, dio %d", c.path, c.want, w.Code)
		}
	}
	if w := get(app.apiFile, "/f?path=.env", false); w.Code != 200 || !strings.Contains(w.Body.String(), "SECRETO") {
		t.Errorf("desde la PC el .env debía verse: %d %q", w.Code, w.Body.String())
	}
	if w := get(app.apiGitFile, "/f?path=.env", true); w.Code != 403 {
		t.Errorf("git/file remoto de .env: esperaba 403, dio %d", w.Code)
	}
	if w := get(app.apiGitDiff, "/d?path=.env&mode=untracked", true); w.Code != 403 {
		t.Errorf("git/diff remoto de .env: esperaba 403, dio %d", w.Code)
	}
	// Un commit entero trae el .env y notas.txt: remoto, la sección del .env se reemplaza por un aviso.
	hash, _ := exec.Command("git", "-C", dir, "rev-parse", "HEAD").Output()
	path := "/d?mode=commit&hash=" + strings.TrimSpace(string(hash))
	remoto := get(app.apiGitDiff, path, true).Body.String()
	if strings.Contains(remoto, "SECRETO") || !strings.Contains(remoto, "contenido sensible") || !strings.Contains(remoto, "notas.txt") {
		t.Errorf("el diff remoto debía ocultar solo el .env:\n%s", remoto)
	}
	if !strings.Contains(get(app.apiGitDiff, path, false).Body.String(), "SECRETO") {
		t.Errorf("desde la PC el diff completo debía verse")
	}
}

// La imagen que se manda al celular: solo imágenes reales de la carpeta de la sesión. Un texto con extensión .png, un
// SVG, un archivo sensible o una ruta que sale de la carpeta no salen.
func TestRemoteImageRoute(t *testing.T) {
	app, dir := testApp(t)
	png := append([]byte("\x89PNG\r\n\x1a\n"), make([]byte, 32)...)
	os.WriteFile(filepath.Join(dir, "captura.png"), png, 0o644)
	os.WriteFile(filepath.Join(dir, "falsa.png"), []byte("no soy una imagen\n"), 0o644)
	os.WriteFile(filepath.Join(dir, "dibujo.svg"), []byte("<svg onload=alert(1)/>"), 0o644)
	os.WriteFile(filepath.Join(dir, ".env"), png, 0o644) // sensible aunque los bytes sean de imagen
	app.State.sessions["s1"] = &Session{app: app, SessionInfo: SessionInfo{ID: "s1", Cwd: dir, Kind: "claude"}}

	get := func(path string, remote bool) *httptest.ResponseRecorder {
		r := httptest.NewRequest("GET", path, nil)
		r.SetPathValue("id", "s1")
		if remote {
			r.Header.Set("X-Forwarded-For", "100.64.0.9")
		}
		w := httptest.NewRecorder()
		app.apiImage(w, r)
		return w
	}
	for _, c := range []struct {
		path string
		want int
	}{{"/i?path=captura.png", 200}, {"/i?path=falsa.png", 415}, {"/i?path=dibujo.svg", 415}, {"/i?path=.env", 403}, {"/i?path=../x.png", 400}, {"/i?path=no-existe.png", 400}} {
		if w := get(c.path, true); w.Code != c.want {
			t.Errorf("remoto %s: esperaba %d, dio %d", c.path, c.want, w.Code)
		}
	}
	w := get("/i?path=captura.png", true)
	if ct := w.Header().Get("Content-Type"); ct != "image/png" || w.Header().Get("X-Content-Type-Options") != "nosniff" {
		t.Errorf("cabeceras de la imagen: %q %q", ct, w.Header().Get("X-Content-Type-Options"))
	}
}

// El permiso total (--dangerously-skip-permissions) no se puede pedir desde el celular, aunque crear sesiones sí se pueda.
func TestRemoteNoPuedeCrearSesionConPermisoTotal(t *testing.T) {
	app, _ := remoteApp(t, true)
	r := remoteReq("POST", "/api/sessions", "yo@mail.com", nil)
	r.Body = io.NopCloser(strings.NewReader(`{"cwd":"` + t.TempDir() + `","skipPermissions":true}`))
	w := httptest.NewRecorder()
	app.apiCreateSession(w, r)
	if w.Code != http.StatusForbidden {
		t.Fatalf("debía dar 403, dio %d: %s", w.Code, w.Body.String())
	}
}
