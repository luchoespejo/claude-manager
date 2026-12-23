package remote

import (
	"net/http"
	"net/http/httptest"
	"testing"
	"time"
)

// proxied arma un pedido como lo entrega `tailscale serve`: nombre de la tailnet e identidad de quien llama.
func proxied(method, path, login string) *http.Request {
	r := httptest.NewRequest(method, path, nil)
	r.Host = "pc.tail1234.ts.net"
	r.Header.Set("X-Forwarded-For", "100.64.0.9")
	r.Header.Set("Tailscale-User-Login", login)
	return r
}

var on = Config{Enabled: true, AllowedUsers: "ana@mail.com"}

func TestCheckRejectsBeforeLookingAtCookie(t *testing.T) {
	rm := New(t.TempDir())
	casos := []struct {
		nombre string
		r      *http.Request
		cfg    Config
		status int
	}{
		{"apagado", proxied("GET", "/api/state", "ana@mail.com"), Config{}, 403},
		{"usuario no permitido", proxied("GET", "/api/state", "otro@mail.com"), on, 403},
		{"sin identidad (Funnel)", proxied("GET", "/api/state", ""), on, 403},
		{"ruta solo de la PC", proxied("GET", "/api/jira/accounts", "ana@mail.com"), on, 403},
	}
	for _, c := range casos {
		if v := rm.Check(c.r, c.cfg); v.Allow || v.Status != c.status {
			t.Errorf("%s: %+v, esperaba %d", c.nombre, v, c.status)
		}
	}
	r := proxied("GET", "/api/state", "ana@mail.com")
	r.Host = "evil.example.com"
	if v := rm.Check(r, on); v.Allow || v.Status != 403 {
		t.Errorf("host fuera de la tailnet: %+v", v)
	}
}

func TestCheckCookieAndLoginRedirect(t *testing.T) {
	rm := New(t.TempDir())
	// Sin cookie: una ruta de datos es 401 (sin contar como intento fallido); una página redirige a vincular.
	if v := rm.Check(proxied("GET", "/api/state", "ana@mail.com"), on); v.Allow || v.Status != 401 {
		t.Errorf("sin cookie en /api: %+v", v)
	}
	if v := rm.Check(proxied("GET", "/m", "ana@mail.com"), on); v.Allow || v.RedirectTo != "/login" {
		t.Errorf("sin cookie en una página: %+v", v)
	}
	r := proxied("GET", "/api/state", "ana@mail.com")
	r.AddCookie(&http.Cookie{Name: Cookie, Value: rm.NewSession()})
	if v := rm.Check(r, on); !v.Allow || v.RefreshCookie {
		t.Errorf("con cookie vigente y recién emitida debía pasar sin reenviarla: %+v", v)
	}
}

// Cuando la sesión se renueva, el veredicto pide reenviar la cookie: si no, un navegador la descartaría por su Max-Age
// aunque el servidor la siga aceptando.
func TestCheckAsksToRefreshRenewedCookie(t *testing.T) {
	rm := New(t.TempDir())
	v := rm.NewSession()
	setExpiry(rm, v, time.Now().Add(time.Hour))
	r := proxied("GET", "/api/state", "ana@mail.com")
	r.AddCookie(&http.Cookie{Name: Cookie, Value: v})
	if got := rm.Check(r, on); !got.Allow || !got.RefreshCookie {
		t.Errorf("una sesión renovada debía pasar y pedir reenviar la cookie: %+v", got)
	}
}

func TestCheckBlocksCrossOriginWrites(t *testing.T) {
	rm := New(t.TempDir())
	r := proxied("POST", "/api/tasks", "ana@mail.com")
	r.Header.Set("Origin", "https://evil.example.com")
	r.AddCookie(&http.Cookie{Name: Cookie, Value: rm.NewSession()})
	if v := rm.Check(r, on); v.Allow || v.Status != 403 {
		t.Errorf("un POST de otro origen debía rechazarse: %+v", v)
	}
}

func TestLinkIssuesSessionOnlyWithTheRightKey(t *testing.T) {
	rm := New(t.TempDir())
	if _, err := rm.Link("1.2.3.4", "mala"); err != ErrBadKey {
		t.Fatalf("clave mala: %v", err)
	}
	s, err := rm.Link("1.2.3.4", rm.Key())
	if err != nil || s == "" {
		t.Fatalf("clave buena: %q %v", s, err)
	}
	for i := 0; i < MaxFails; i++ {
		rm.Link("9.9.9.9", "mala")
	}
	if _, err := rm.Link("9.9.9.9", rm.Key()); err != ErrLocked {
		t.Errorf("tras demasiados fallos, aun con la clave buena: %v", err)
	}
}
