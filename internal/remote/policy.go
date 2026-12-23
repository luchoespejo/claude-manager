package remote

import (
	"errors"
	"net/http"
	"net/url"
	"strings"
)

// La política del acceso remoto: decide si un pedido que llegó por el proxy de Tailscale sigue o se rechaza. No escribe la
// respuesta: devuelve un Verdict y quien atiende el pedido (internal/app) lo traduce a HTTP. Así la regla se prueba sin
// servidor y el transporte queda afuera del dominio.

// Verdict es la decisión sobre un pedido. Con Allow en false, Status y Message dicen qué responder; si RedirectTo no está
// vacío, en vez de un error se redirige ahí (la pantalla de vinculación). RefreshCookie pide reenviar la cookie de la
// sesión porque su vencimiento se acaba de correr.
type Verdict struct {
	Allow         bool
	Status        int
	Message       string
	RedirectTo    string
	RefreshCookie bool
}

var allowed = Verdict{Allow: true}

func deny(status int, msg string) Verdict { return Verdict{Status: status, Message: msg} }

// Check decide un pedido que llegó por el proxy. La configuración la pasa quien llama (app la lee de los ajustes): así este
// paquete no sabe dónde ni cómo se guardan.
//
// Una cookie faltante o vencida NO cuenta como intento fallido: la cookie es un valor aleatorio de 32 bytes que no se
// adivina probando, y un dispositivo con la sesión vencida sigue consultando cada pocos segundos, así que contarlo
// bloqueaba la IP antes de que la persona pudiera volver a vincular. Lo que sí se puede adivinar es la clave remota, y
// esos intentos los cuenta Link.
func (rm *Store) Check(r *http.Request, cfg Config) Verdict {
	if !cfg.Enabled {
		return deny(http.StatusForbidden, "Acceso remoto desactivado. Se activa desde la PC: Ajustes > Acceso remoto.")
	}
	// Un navegador en otra página no puede falsificar el Host, pero sí fijar cabeceras propias si hace
	// DNS rebinding: por eso el nombre tiene que ser de una tailnet (*.ts.net) y además hace falta la cookie.
	host := strings.ToLower(strings.Split(remoteHost(r), ":")[0])
	if !strings.HasSuffix(host, ".ts.net") {
		return deny(http.StatusForbidden, "host no permitido")
	}
	login := strings.ToLower(strings.TrimSpace(r.Header.Get("Tailscale-User-Login")))
	if login == "" {
		return deny(http.StatusForbidden, "Pedido sin identidad de Tailscale (por ejemplo vía Funnel): rechazado.")
	}
	ok := false
	for _, u := range strings.Split(cfg.AllowedUsers, ",") {
		if strings.ToLower(strings.TrimSpace(u)) == login {
			ok = true
		}
	}
	if !ok {
		return deny(http.StatusForbidden, "El usuario "+login+" no está permitido.")
	}

	path := r.URL.Path
	if path != "/login" && !AllowedPath(r.Method, path) {
		return deny(http.StatusForbidden, "Esta acción solo se puede hacer desde la PC.")
	}

	ip := ClientIP(r)
	if rm.Locked(ip) {
		return deny(http.StatusTooManyRequests, "Demasiados intentos fallidos. Probá en unos minutos.")
	}

	// Pedidos cruzados: lo que cambia algo y los WebSocket tienen que venir de esta misma página.
	if r.Method != http.MethodGet || r.Header.Get("Upgrade") != "" || path == "/login" {
		if o := r.Header.Get("Origin"); o != "" {
			u, err := url.Parse(o)
			if err != nil || u.Host != remoteHost(r) {
				return deny(http.StatusForbidden, "origen no permitido")
			}
		}
	}

	if remoteOpen(path) {
		return allowed
	}
	ok, renewed := rm.useSession(r)
	if !ok {
		if strings.HasPrefix(path, "/api") || strings.HasPrefix(path, "/ws") {
			return deny(http.StatusUnauthorized, "No autorizado")
		}
		return Verdict{Status: http.StatusSeeOther, RedirectTo: "/login"}
	}
	return Verdict{Allow: true, RefreshCookie: renewed}
}

var (
	// ErrLocked: la IP superó los intentos fallidos y está bloqueada un rato.
	ErrLocked = errors.New("demasiados intentos fallidos")
	// ErrBadKey: la clave remota no es la vigente. Cuenta como intento fallido.
	ErrBadKey = errors.New("clave incorrecta")
)

// Link vincula un dispositivo: si la clave es la vigente, emite una sesión nueva y devuelve el valor para la cookie.
func (rm *Store) Link(ip, key string) (string, error) {
	if rm.Locked(ip) {
		return "", ErrLocked
	}
	if !rm.KeyOK(key) {
		rm.Fail(ip)
		return "", ErrBadKey
	}
	return rm.NewSession(), nil
}

// SessionMaxAge es cuánto dura la cookie de una sesión vinculada sin usarse, en segundos (se renueva con el uso).
const SessionMaxAge = cookieDays * 86400
