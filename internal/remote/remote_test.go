package remote

import (
	"net/http"
	"net/http/httptest"
	"testing"
	"time"
)

// La lista de rutas permitidas es lo que separa «el celular puede» de «solo la PC». Estas son las que NUNCA deben abrirse
// por el acceso remoto, y una de las que sí.
func TestAllowedPathsNeverOpenInternalRoutes(t *testing.T) {
	cerradas := []struct{ method, path string }{
		{"POST", "/hook"},
		{"POST", "/hook/statusline"},
		{"POST", "/hook/worker"},
		{"POST", "/mcp/algo"},
		{"GET", "/api/remote"},
		{"POST", "/api/remote/rotate"},
		{"GET", "/api/jira/accounts"},
		{"DELETE", "/api/jira/accounts/abc"},
	}
	for _, c := range cerradas {
		if AllowedPath(c.method, c.path) {
			t.Errorf("%s %s no debía estar permitido por el acceso remoto", c.method, c.path)
		}
	}
	if !AllowedPath("GET", "/api/m/jira/cards") {
		t.Error("GET /api/m/jira/cards es de solo lectura para el celular y debía estar permitido")
	}
}

// PRs desde el celular: abiertas solo las rutas /api/m/prs. Las de la PC (que aceptan un mensaje libre para el revisor) y
// cualquier otra acción sobre un PR siguen cerradas.
func TestAllowedPathsPRsDelCelular(t *testing.T) {
	abiertas := []struct{ method, path string }{
		{"GET", "/api/m/prs"},
		{"GET", "/api/m/prs/acme/api/12"},
		{"POST", "/api/m/prs/acme/api/12/review"},
		{"POST", "/api/m/prs/acme/api/12/merge"},
		{"POST", "/api/m/prs/acme/api/12/agent"},
		{"POST", "/api/m/prs/acme/api/12/send"},
	}
	for _, c := range abiertas {
		if !AllowedPath(c.method, c.path) {
			t.Errorf("%s %s debía estar permitido para el celular", c.method, c.path)
		}
	}
	cerradas := []struct{ method, path string }{
		{"GET", "/api/prs"},
		{"POST", "/api/prs/acme/api/12/agent"},
		{"POST", "/api/prs/acme/api/12/send"},
		{"POST", "/api/prs/acme/api/12/merge"},
		{"POST", "/api/m/prs/acme/api/12/close"},
		{"POST", "/api/m/prs/acme/api/x/merge"},
		{"DELETE", "/api/m/prs/acme/api/12"},
		{"PUT", "/api/settings"},
	}
	for _, c := range cerradas {
		if AllowedPath(c.method, c.path) {
			t.Errorf("%s %s no debía estar permitido por el acceso remoto", c.method, c.path)
		}
	}
}

func TestIsProxiedDetectsTailscaleHeaders(t *testing.T) {
	r := httptest.NewRequest("GET", "/", nil)
	if IsProxied(r) {
		t.Error("un pedido directo no está detrás de un proxy")
	}
	for _, h := range []string{"X-Forwarded-For", "Tailscale-User-Login"} {
		r := httptest.NewRequest("GET", "/", nil)
		r.Header.Set(h, "x")
		if !IsProxied(r) {
			t.Errorf("con %s debía contar como proxy", h)
		}
	}
}

func TestLockoutAfterTooManyFailures(t *testing.T) {
	rm := New(t.TempDir())
	for i := 0; i < MaxFails-1; i++ {
		rm.Fail("1.2.3.4")
	}
	if rm.Locked("1.2.3.4") {
		t.Fatal("no debía bloquear antes del umbral")
	}
	rm.Fail("1.2.3.4")
	if !rm.Locked("1.2.3.4") {
		t.Error("debía bloquear al llegar al umbral")
	}
	if rm.Locked("5.6.7.8") {
		t.Error("el bloqueo es por IP: otra IP no se toca")
	}
}

func TestKeyRotationInvalidatesTheOldOne(t *testing.T) {
	rm := New(t.TempDir())
	vieja := rm.Key()
	if !rm.KeyOK(vieja) || rm.KeyOK("otra") {
		t.Fatal("la clave actual debía validar y una ajena no")
	}
	nueva := rm.Rotate()
	if nueva == vieja || rm.KeyOK(vieja) || !rm.KeyOK(nueva) {
		t.Error("al rotar, la clave vieja debía dejar de valer")
	}
}

func TestSessionCookieOnlyValidForIssuedSessions(t *testing.T) {
	rm := New(t.TempDir())
	buena := rm.NewSession()
	r := httptest.NewRequest("GET", "/", nil)
	r.AddCookie(&http.Cookie{Name: Cookie, Value: buena})
	if !rm.CookieOK(r) {
		t.Error("una sesión emitida debía valer")
	}
	r = httptest.NewRequest("GET", "/", nil)
	r.AddCookie(&http.Cookie{Name: Cookie, Value: "inventada"})
	if rm.CookieOK(r) {
		t.Error("una cookie inventada no debía valer")
	}
}

// expiryOf devuelve el vencimiento guardado de una sesión, para mirar la renovación sin depender del reloj del test.
func expiryOf(t *testing.T, rm *Store, value string) int64 {
	t.Helper()
	rm.mu.Lock()
	defer rm.mu.Unlock()
	return rm.loadSessionsLocked()[hashOf(value)]
}

// setExpiry fuerza el vencimiento de una sesión, como si se hubiera vinculado hace tiempo.
func setExpiry(rm *Store, value string, exp time.Time) {
	rm.mu.Lock()
	defer rm.mu.Unlock()
	m := rm.loadSessionsLocked()
	m[hashOf(value)] = exp.Unix()
	rm.saveSessionsLocked(m)
}

func withCookie(value string) *http.Request {
	r := httptest.NewRequest("GET", "/", nil)
	r.AddCookie(&http.Cookie{Name: Cookie, Value: value})
	return r
}

// El vencimiento es deslizante: una sesión que se sigue usando vuelve a tener 30 días por delante, en vez de cortarse a
// los 30 días de haberse vinculado.
func TestSessionInUseIsRenewed(t *testing.T) {
	rm := New(t.TempDir())
	v := rm.NewSession()
	setExpiry(rm, v, time.Now().Add(2*time.Hour))
	ok, renewed := rm.useSession(withCookie(v))
	if !ok || !renewed {
		t.Fatalf("una sesión vigente cerca de vencer debía valer y renovarse: ok=%v renewed=%v", ok, renewed)
	}
	if left := time.Until(time.Unix(expiryOf(t, rm, v), 0)); left < (cookieDays*24-1)*time.Hour {
		t.Errorf("tras renovar debían quedar ~%d días, quedan %v", cookieDays, left)
	}
}

// Renovar escribe el archivo: una sesión recién renovada no se vuelve a tocar hasta que pase renewEvery.
func TestFreshSessionIsNotRewritten(t *testing.T) {
	rm := New(t.TempDir())
	v := rm.NewSession()
	antes := expiryOf(t, rm, v)
	ok, renewed := rm.useSession(withCookie(v))
	if !ok || renewed {
		t.Fatalf("una sesión recién emitida debía valer sin renovarse: ok=%v renewed=%v", ok, renewed)
	}
	if expiryOf(t, rm, v) != antes {
		t.Error("no debía cambiar el vencimiento de una sesión recién emitida")
	}
}

// Una sesión vencida no revive por usarla: hay que volver a vincular.
func TestExpiredSessionIsNotRenewed(t *testing.T) {
	rm := New(t.TempDir())
	v := rm.NewSession()
	setExpiry(rm, v, time.Now().Add(-time.Minute))
	if ok, _ := rm.useSession(withCookie(v)); ok {
		t.Fatal("una sesión vencida no debía valer")
	}
}
