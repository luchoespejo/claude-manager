package remote

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
	"sync"
	"time"
)

// Acceso desde fuera de la PC (celular, otra máquina). Mismo modelo de dos capas que la v2:
//
//  1. Red: Tailscale. El servidor sigue escuchando SOLO en 127.0.0.1; `tailscale serve` hace de puerta
//     HTTPS para tus dispositivos y agrega la identidad de quien llama. No se abre ningún puerto.
//  2. App (este archivo), por si la capa 1 falla: apagado por defecto, usuario permitido, dispositivo
//     vinculado con una clave remota (cookie HttpOnly + Secure + SameSite=Strict, 30 días, revocable
//     rotando la clave), control de Origin y bloqueo temporal por intentos fallidos.
//
// Diferencia con la v2 a propósito: acá no hay lista de rutas prohibidas sino de rutas permitidas
// (remoteAllowed). Un endpoint nuevo nace cerrado para el celular y abrirlo es una decisión explícita.

const (
	Cookie     = "cpm_s"
	cookieDays = 30
	MaxFails   = 10
	failWindow = 10 * time.Minute
	lockFor    = 5 * time.Minute
)

// Config es lo que se guarda en settings.json. Solo se cambia desde la PC.
type Config struct {
	Enabled      bool   `json:"enabled"`
	AllowedUsers string `json:"allowedUsers"` // logins de Tailscale separados por coma
}

type Store struct {
	mu          sync.Mutex
	keyFile     string
	sessFile    string
	fails       map[string][]time.Time
	lockedUntil map[string]time.Time
}

func New(dir string) *Store {
	return &Store{
		keyFile:     filepath.Join(dir, "remote-key"),
		sessFile:    filepath.Join(dir, "remote-sessions.json"), // solo hashes, nunca el valor de la cookie
		fails:       map[string][]time.Time{},
		lockedUntil: map[string]time.Time{},
	}
}

func randomKey(n int) string {
	b := make([]byte, n)
	if _, err := rand.Read(b); err != nil {
		panic(err)
	}
	return base64.RawURLEncoding.EncodeToString(b)
}

func hashOf(v string) string {
	h := sha256.Sum256([]byte(v))
	return hex.EncodeToString(h[:])
}

func (rm *Store) Key() string {
	rm.mu.Lock()
	defer rm.mu.Unlock()
	return rm.keyLocked()
}

func (rm *Store) keyLocked() string {
	if b, err := os.ReadFile(rm.keyFile); err == nil && len(strings.TrimSpace(string(b))) >= 24 {
		return strings.TrimSpace(string(b))
	}
	k := randomKey(24)
	os.WriteFile(rm.keyFile, []byte(k), 0o600)
	return k
}

// Rotate genera una clave nueva e invalida TODOS los dispositivos vinculados.
func (rm *Store) Rotate() string {
	rm.mu.Lock()
	defer rm.mu.Unlock()
	os.WriteFile(rm.keyFile, []byte(randomKey(24)), 0o600)
	rm.saveSessionsLocked(map[string]int64{})
	return rm.keyLocked()
}

func (rm *Store) loadSessionsLocked() map[string]int64 {
	out := map[string]int64{}
	b, err := os.ReadFile(rm.sessFile)
	if err != nil {
		return out
	}
	var raw map[string]int64
	if json.Unmarshal(b, &raw) != nil {
		return out
	}
	now := time.Now().Unix()
	for h, exp := range raw {
		if exp > now {
			out[h] = exp
		}
	}
	return out
}

func (rm *Store) saveSessionsLocked(m map[string]int64) {
	b, _ := json.Marshal(m)
	os.WriteFile(rm.sessFile, b, 0o600)
}

func (rm *Store) NewSession() string {
	rm.mu.Lock()
	defer rm.mu.Unlock()
	v := randomKey(32)
	m := rm.loadSessionsLocked()
	m[hashOf(v)] = time.Now().Add(cookieDays * 24 * time.Hour).Unix()
	rm.saveSessionsLocked(m)
	return v
}

func (rm *Store) CookieOK(r *http.Request) bool {
	ok, _ := rm.useSession(r)
	return ok
}

// renewEvery es cada cuánto se corre el vencimiento de una sesión en uso. Renovar en cada pedido escribiría el archivo
// varias veces por segundo (la app consulta seguido); con una vez por día el vencimiento sigue siendo "30 días sin usarlo".
const renewEvery = 24 * time.Hour

// useSession valida la cookie y, si la sesión está en uso, corre su vencimiento a cookieDays desde ahora. El plazo es
// deslizante a propósito: un dispositivo que se usa todos los días no tiene por qué volver a vincularse cada 30 días, y
// uno abandonado vence igual. Revocar sigue siendo rotar la clave. renewed avisa que conviene reenviar la cookie, para que
// un navegador tampoco la descarte por su propio Max-Age.
func (rm *Store) useSession(r *http.Request) (ok, renewed bool) {
	c, err := r.Cookie(Cookie)
	if err != nil || c.Value == "" {
		return false, false
	}
	rm.mu.Lock()
	defer rm.mu.Unlock()
	m := rm.loadSessionsLocked()
	h := hashOf(c.Value)
	exp, ok := m[h]
	if !ok {
		return false, false
	}
	full := time.Now().Add(cookieDays * 24 * time.Hour).Unix()
	if full-exp < int64(renewEvery/time.Second) {
		return true, false
	}
	m[h] = full
	rm.saveSessionsLocked(m)
	return true, true
}

func (rm *Store) KeyOK(got string) bool {
	return got != "" && subtle.ConstantTimeCompare([]byte(got), []byte(rm.Key())) == 1
}

func (rm *Store) Locked(ip string) bool {
	rm.mu.Lock()
	defer rm.mu.Unlock()
	return rm.lockedUntil[ip].After(time.Now())
}

func (rm *Store) Fail(ip string) {
	rm.mu.Lock()
	defer rm.mu.Unlock()
	now := time.Now()
	recent := []time.Time{now}
	for _, t := range rm.fails[ip] {
		if now.Sub(t) < failWindow {
			recent = append(recent, t)
		}
	}
	rm.fails[ip] = recent
	if len(recent) >= MaxFails {
		rm.lockedUntil[ip] = now.Add(lockFor)
		rm.fails[ip] = nil
	}
}

// proxyHeaders son los que agrega `tailscale serve`. Un pedido directo desde esta PC no los trae.
var proxyHeaders = []string{"X-Forwarded-For", "X-Forwarded-Host", "X-Forwarded-Proto", "Tailscale-User-Login"}

func IsProxied(r *http.Request) bool {
	for _, h := range proxyHeaders {
		if r.Header.Get(h) != "" {
			return true
		}
	}
	return false
}

func ClientIP(r *http.Request) string {
	if f := r.Header.Get("X-Forwarded-For"); f != "" {
		return strings.TrimSpace(strings.Split(f, ",")[0])
	}
	h, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return h
}

// remoteHost es el nombre con el que el celular llegó (el que vio el navegador).
func remoteHost(r *http.Request) string {
	if h := r.Header.Get("X-Forwarded-Host"); h != "" {
		return h
	}
	return r.Host
}

// Rutas que un dispositivo remoto vinculado puede usar. Todo lo demás es solo de la PC: ajustes,
// cuentas, abrir cosas en la PC, ver archivos, aplicar o descartar un run, y las rutas que llama claude.
var remoteAllowed = []struct {
	method string
	re     *regexp.Regexp
}{
	{"GET", regexp.MustCompile(`^/(m)?$`)},
	{"GET", regexp.MustCompile(`^/(manifest\.webmanifest)$`)},
	{"GET", regexp.MustCompile(`^/static/`)},
	{"GET", regexp.MustCompile(`^/api/(state|usage|profiles|dirs|repo|version|permissions|suggest)$`)},
	{"GET", regexp.MustCompile(`^/api/profiles/[^/]+/models$`)},
	// Plan, correo y organización de la cuenta: el selector de «nueva sesión» del celular los muestra, como el de la PC.
	// `claude auth status` no devuelve claves ni tokens, y solo se guardan esos tres campos (ver AuthInfo).
	{"GET", regexp.MustCompile(`^/api/profiles/[^/]+/auth$`)},
	{"GET", regexp.MustCompile(`^/api/m/(sessions|recent|commands|chats)$`)},
	// Jira, solo lectura: las tarjetas que la PC ya trajo y los avisos (sin token ni correo de las cuentas). Marcar un aviso
	// como visto solo cambia el estado local. Escribir en Jira, vincular a mano, crear ramas y las cuentas son de la PC.
	{"GET", regexp.MustCompile(`^/api/m/jira/(cards|events)$`)},
	{"POST", regexp.MustCompile(`^/api/m/jira/seen$`)},
	// Abrir una sesión con una tarjeta: sin crear ramas y con el primer mensaje armado por el servidor (ver apiMobileJiraOpen).
	{"POST", regexp.MustCompile(`^/api/m/jira/open$`)},
	// El contenido de una tarjeta, solo lectura (sin id de la persona asignada ni rama). Cambiar estado y reasignar siguen cerrados.
	{"GET", regexp.MustCompile(`^/api/m/jira/issue$`)},
	// Pull requests (decisión de producto): ver la bandeja y el detalle, comentar, aprobar, pedir cambios y mergear, cada
	// acción con confirmación en la app y GitHub aplicando sus propias reglas de rama. Lanzar un revisor solo nombra uno de
	// los revisores guardados en la PC: el servidor arma el mensaje (ver prs_mobile.go). Las rutas /api/prs de la PC, que
	// aceptan un mensaje libre, y la configuración de revisores y repos ocultos siguen cerradas.
	{"GET", regexp.MustCompile(`^/api/m/prs$`)},
	{"GET", regexp.MustCompile(`^/api/m/prs/[^/]+/[^/]+/[0-9]+$`)},
	{"POST", regexp.MustCompile(`^/api/m/prs/[^/]+/[^/]+/[0-9]+/(review|merge|agent|send)$`)},
	// El panel de sprint, solo lectura: conteos, reparto por persona y módulo y tarjetas a mirar (ver jira_sprint.go).
	{"GET", regexp.MustCompile(`^/api/m/jira/sprints$`)},
	// Archivos, git e historial de una sesión: solo lectura, para mirar desde el celular. Lo que modifica (stage, commit,
	// fetch) y la lectura de rutas arbitrarias (/api/read, /api/raw) siguen cerrados. El contenido de archivos sensibles
	// (.env, claves) se niega aparte, en serveText y en apiGitDiff.
	{"GET", regexp.MustCompile(`^/api/sessions/[^/]+/(files|file|chats|worktree|git|git/diff|git/graph|git/commit|git/inout|git/file)$`)},
	// Imagen de la carpeta de la sesión para dibujarla en el celular: solo PNG/JPG/GIF/WebP por sus bytes, nunca SVG, y
	// los archivos sensibles se niegan aparte (ver apiImage). /api/raw sigue cerrada.
	{"GET", regexp.MustCompile(`^/api/sessions/[^/]+/image$`)},
	{"GET", regexp.MustCompile(`^/ws/(events|term/[^/]+|chat/[^/]+)$`)},
	{"POST", regexp.MustCompile(`^/api/sessions$`)},
	{"POST", regexp.MustCompile(`^/api/sessions/[^/]+/(restart|fork|image|attach)$`)},
	{"PATCH", regexp.MustCompile(`^/api/sessions/[^/]+$`)},
	{"DELETE", regexp.MustCompile(`^/api/sessions/[^/]+$`)},
	{"POST", regexp.MustCompile(`^/api/permissions/[^/]+$`)},
	{"POST", regexp.MustCompile(`^/api/transcribe(/warm)?$`)},
	// Tareas de la lista del workspace: agregar, tildar, editar y borrar desde el celular, igual que en la PC. Son texto corto
	// (máx. 200 caracteres) y no ejecutan nada.
	{"POST", regexp.MustCompile(`^/api/tasks$`)},
	{"PATCH", regexp.MustCompile(`^/api/tasks/[^/]+$`)},
	{"DELETE", regexp.MustCompile(`^/api/tasks/[^/]+$`)},
	// Baúl: el celular deja datos en una carpeta de la PC. Solo guardar, ver la lista de títulos y borrar; no hay ruta
	// que devuelva el contenido (ver baul.go).
	{"POST", regexp.MustCompile(`^/api/baul$`)},
	{"GET", regexp.MustCompile(`^/api/baul$`)},
	{"DELETE", regexp.MustCompile(`^/api/baul/[^/]+$`)},
	{"POST", regexp.MustCompile(`^/api/m/trust/[^/]+$`)},
	{"POST", regexp.MustCompile(`^/api/jobs/[^/]+/(answer|cancel)$`)},
	{"GET", regexp.MustCompile(`^/api/jobs/[^/]+/diff$`)},
	// Orquestadores desde el celular (decisión de producto): ver todo en un pedido compacto, parar, descartar el trabajo de un
	// worker, aplicar, entregar como rama o descartar el run (aplicar une la rama a tu repo local; entregar solo la deja como rama) y ajustar límites. Los límites NO incluyen
	// carpetas ni reglas por repo: ensanchar dónde escribe un worker sigue siendo solo de la PC (ver apiOrchLimits).
	{"GET", regexp.MustCompile(`^/api/m/orch(/library)?$`)},
	{"POST", regexp.MustCompile(`^/api/orch/[^/]+/stop$`)},
	{"PUT", regexp.MustCompile(`^/api/orch/[^/]+/limits$`)},
	{"POST", regexp.MustCompile(`^/api/jobs/[^/]+/discard$`)},
	{"DELETE", regexp.MustCompile(`^/api/jobs/[^/]+$`)},
	{"GET", regexp.MustCompile(`^/api/runs/[^/]+/diff$`)},
	{"POST", regexp.MustCompile(`^/api/runs/[^/]+/(apply|discard|deliver)$`)},
	// Crear una carpeta desde el selector del celular (decisión de producto). Solo hace Mkdir de un nombre suelto dentro de una
	// carpeta que ya existe: no pisa nada ni crea rutas anidadas.
	{"POST", regexp.MustCompile(`^/api/mkdir$`)},
}

func AllowedPath(method, path string) bool {
	for _, a := range remoteAllowed {
		if a.method == method && a.re.MatchString(path) {
			return true
		}
	}
	return false
}

// remoteOpen: páginas y recursos que se sirven con solo la identidad de Tailscale, sin cookie, para
// poder mostrar la pantalla de vinculación y la app instalada.
func remoteOpen(path string) bool {
	return path == "/login" || path == "/manifest.webmanifest" || strings.HasPrefix(path, "/static/icons/")
}

// ---------------------------------------------------------------- Tailscale

type TSStatus struct {
	Installed bool   `json:"installed"`
	Running   bool   `json:"running"`
	DNSName   string `json:"dnsName"`
	Login     string `json:"login"`
	Serving   bool   `json:"serving"`
	Funnel    bool   `json:"funnel"`
}

func TailscaleStatus(port int) TSStatus {
	exe, err := exec.LookPath("tailscale")
	if err != nil {
		if runtime.GOOS == "windows" {
			exe = `C:\Program Files\Tailscale\tailscale.exe`
		} else {
			exe = "/usr/bin/tailscale"
		}
		if _, err := os.Stat(exe); err != nil {
			return TSStatus{}
		}
	}
	run := func(args ...string) string {
		ctx, cancel := context.WithTimeout(context.Background(), 6*time.Second)
		defer cancel()
		out, _ := exec.CommandContext(ctx, exe, args...).Output()
		return string(out)
	}
	var st struct {
		BackendState string
		Self         struct {
			DNSName string
			UserID  int64
		}
		User map[string]struct{ LoginName string }
	}
	json.Unmarshal([]byte(run("status", "--json")), &st)
	serve := run("serve", "status")
	return TSStatus{
		Installed: true,
		Running:   st.BackendState == "Running",
		DNSName:   strings.TrimSuffix(st.Self.DNSName, "."),
		Login:     st.User[fmt.Sprint(st.Self.UserID)].LoginName,
		Serving:   strings.Contains(serve, fmt.Sprintf("127.0.0.1:%d", port)) || strings.Contains(serve, fmt.Sprintf("localhost:%d", port)),
		Funnel:    strings.Contains(serve, "Funnel on"),
	}
}
