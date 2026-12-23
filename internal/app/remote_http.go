package app

import (
	"fmt"
	"html"
	"net/http"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/remote"
)

// Transporte del acceso remoto: traduce a HTTP las decisiones de internal/remote. La política (quién entra, qué rutas, cuántos
// intentos) vive allá; acá solo se escribe la respuesta, la cookie y la pantalla de vinculación.

// remoteGuard decide un pedido que llegó por el proxy de Tailscale. Devuelve true si sigue adelante.
func (a *App) remoteGuard(w http.ResponseWriter, r *http.Request) bool {
	v := a.Remote.Check(r, a.remoteCfg())
	switch {
	case v.Allow:
		if c, err := r.Cookie(remote.Cookie); v.RefreshCookie && err == nil {
			http.SetCookie(w, sessionCookie(c.Value))
		}
		w.Header().Set("X-Content-Type-Options", "nosniff")
		w.Header().Set("Referrer-Policy", "no-referrer")
		return true
	case v.RedirectTo != "":
		http.Redirect(w, r, v.RedirectTo, v.Status)
	default:
		http.Error(w, v.Message, v.Status)
	}
	return false
}

// apiRemoteLogin vincula un dispositivo con la clave remota. Solo existe para pedidos que llegan por Tailscale.
func (a *App) apiRemoteLogin(w http.ResponseWriter, r *http.Request) {
	if !remote.IsProxied(r) {
		http.NotFound(w, r)
		return
	}
	ip := remote.ClientIP(r)
	if a.Remote.Locked(ip) {
		http.Error(w, "Demasiados intentos fallidos. Probá en unos minutos.", http.StatusTooManyRequests)
		return
	}
	key := r.URL.Query().Get("k")
	if r.Method == http.MethodPost {
		r.ParseForm()
		key = r.PostForm.Get("k")
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	if key == "" {
		fmt.Fprint(w, strings.Replace(loginPage, "{error}", "", 1))
		return
	}
	session, err := a.Remote.Link(ip, key)
	if err != nil {
		w.WriteHeader(http.StatusUnauthorized)
		fmt.Fprint(w, strings.Replace(loginPage, "{error}", "<p class=e>"+html.EscapeString("Clave incorrecta.")+"</p>", 1))
		return
	}
	w.Header().Del("Content-Type")
	http.SetCookie(w, sessionCookie(session))
	http.Redirect(w, r, "/", http.StatusSeeOther)
}

// sessionCookie arma la cookie de un dispositivo vinculado. La usan la vinculación y la renovación, así las dos emiten
// exactamente los mismos atributos.
func sessionCookie(value string) *http.Cookie {
	return &http.Cookie{Name: remote.Cookie, Value: value, Path: "/",
		MaxAge: remote.SessionMaxAge, HttpOnly: true, Secure: true, SameSite: http.SameSiteStrictMode}
}

const loginPage = `<!doctype html><html lang=es><head><meta charset=utf-8>
<meta name=viewport content="width=device-width,initial-scale=1"><title>Claude Manager · vincular</title>
<style>body{background:#0f1115;color:#e4e7ee;font:15px system-ui,sans-serif;display:grid;place-items:center;min-height:100vh;margin:0;padding:16px}
form{background:#161922;border:1px solid #2a3042;border-radius:12px;padding:24px;max-width:340px;width:100%}
input{width:100%;box-sizing:border-box;background:#0f1115;border:1px solid #2a3042;color:#e4e7ee;border-radius:6px;padding:10px;font:14px monospace;margin:10px 0}
button{width:100%;background:#c792ff;color:#0b0d12;border:0;border-radius:6px;padding:10px;font-weight:700}.e{color:#ff6b6b}p{color:#8b93a7;font-size:13px}</style></head>
<body><form method=post><b>Vincular este dispositivo</b><p>Escaneá el QR de la PC (Ajustes &gt; Acceso remoto) o pegá la clave remota.</p>
{error}<input name=k type=password autocomplete=off placeholder="Clave remota" required><button>Vincular</button></form></body></html>`
