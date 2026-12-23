package app

import (
	"crypto/subtle"
	"fmt"
	"net/http"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/remote"
)

const cookieName = "cpm3"

// guard es el único control de acceso. Los pedidos directos (la ventana de esta PC) se resuelven acá;
// los que vienen por Tailscale, en guardRemote (remote.go).
//
//   - Host: solo 127.0.0.1 o localhost con este puerto. Corta el DNS rebinding (una página de
//     internet que hace que su dominio resuelva a 127.0.0.1 para hablarle a este servidor).
//   - Clave: la ventana entra con ?k=<token> una vez y queda una cookie HttpOnly y SameSite=Strict.
//     Cualquier otro proceso o página sin la clave recibe 401.
//   - Origin: los pedidos que cambian algo y los WebSocket tienen que venir de esta misma página.
//     Corta el CSRF (otra página que hace POST a este servidor usando la cookie del navegador).
//   - /hook y /hook/statusline: los llama claude, no el navegador. Usan la clave en Authorization.
func (a *App) guard(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		// Lo que llega por el proxy de Tailscale (celular) va por otro camino, con su propia lista de rutas.
		// Las rutas de claude (/hook, /mcp) nunca están en esa lista.
		if remote.IsProxied(r) {
			if a.remoteGuard(w, r) {
				next.ServeHTTP(w, r)
			}
			return
		}

		host := r.Host
		if host != fmt.Sprintf("127.0.0.1:%d", a.Port) && host != fmt.Sprintf("localhost:%d", a.Port) {
			http.Error(w, "host no permitido", http.StatusForbidden)
			return
		}

		if r.URL.Path == "/hook" || r.URL.Path == "/hook/statusline" {
			if !a.tokenOK(strings.TrimPrefix(r.Header.Get("Authorization"), "Bearer ")) {
				http.Error(w, "clave inválida", http.StatusUnauthorized)
				return
			}
			next.ServeHTTP(w, r)
			return
		}

		// Rutas que llama claude (orquestador o worker), cada una con su propia clave derivada.
		if strings.HasPrefix(r.URL.Path, "/mcp/") || r.URL.Path == "/hook/worker" {
			if !a.mcpAuthOK(r) {
				http.Error(w, "clave inválida", http.StatusUnauthorized)
				return
			}
			next.ServeHTTP(w, r)
			return
		}

		if r.URL.Path == "/" && r.URL.Query().Has("k") {
			if !a.tokenOK(r.URL.Query().Get("k")) {
				http.Error(w, "clave inválida", http.StatusUnauthorized)
				return
			}
			http.SetCookie(w, &http.Cookie{Name: cookieName, Value: a.Token, Path: "/", HttpOnly: true,
				SameSite: http.SameSiteStrictMode})
			// Se saca la clave de la barra de direcciones y del historial.
			http.Redirect(w, r, "/", http.StatusSeeOther)
			return
		}

		c, err := r.Cookie(cookieName)
		if err != nil || !a.tokenOK(c.Value) {
			http.Error(w, "Falta la clave. Abrí la ventana desde el binario de Claude Manager.", http.StatusUnauthorized)
			return
		}

		if r.Method != http.MethodGet || r.Header.Get("Upgrade") != "" {
			origin := r.Header.Get("Origin")
			if origin != "http://"+host {
				http.Error(w, "origen no permitido", http.StatusForbidden)
				return
			}
		}
		w.Header().Set("X-Content-Type-Options", "nosniff")
		w.Header().Set("Referrer-Policy", "no-referrer")
		next.ServeHTTP(w, r)
	})
}

func (a *App) tokenOK(got string) bool {
	return got != "" && subtle.ConstantTimeCompare([]byte(got), []byte(a.Token)) == 1
}

// mcpAuthOK valida las rutas que llama claude: /mcp/s/<sesión> (entre sesiones) con su clave, y las del orquestador y los workers.
func (a *App) mcpAuthOK(r *http.Request) bool {
	if strings.HasPrefix(r.URL.Path, "/mcp/s/") {
		return a.entreAuthOK(r)
	}
	return a.Orch.AuthOK(r)
}
