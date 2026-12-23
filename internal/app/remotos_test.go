package app

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

// remotosLlamar prueba los handlers tal cual (la puerta de seguridad se prueba aparte, en TestRemoteGate). La lista vive en la
// carpeta de configuración del usuario: se aísla para no tocar la de verdad.
func remotosLlamar(t *testing.T) func(h http.HandlerFunc, method, path, name, body string) *httptest.ResponseRecorder {
	t.Helper()
	cfg := t.TempDir()
	t.Setenv("XDG_CONFIG_HOME", cfg)
	t.Setenv("AppData", cfg)
	return func(h http.HandlerFunc, method, path, name, body string) *httptest.ResponseRecorder {
		r := httptest.NewRequest(method, path, strings.NewReader(body))
		r.SetPathValue("name", name)
		w := httptest.NewRecorder()
		h(w, r)
		return w
	}
}

func TestRemotosGuardaListaYValida(t *testing.T) {
	llamar := remotosLlamar(t)
	a := &App{}
	if w := llamar(a.apiRemotos, "GET", "/api/remotos", "", ""); w.Code != 200 || !strings.Contains(w.Body.String(), `"pcs":[]`) {
		t.Fatalf("sin nada guardado, lista vacía: %d %s", w.Code, w.Body)
	}
	ok := `[{"name":"Escritorio","ssh":"beto@escritorio","runtime":"~/code/x/.runtime-8790"}]`
	if w := llamar(a.apiPutRemotos, "PUT", "/api/remotos", "", ok); w.Code != 200 || !strings.Contains(w.Body.String(), `"port":8790`) {
		t.Fatalf("guardar y completar el puerto: %d %s", w.Code, w.Body)
	}
	mal := `[{"name":"x","ssh":"-oProxyCommand=algo","runtime":"~/r"}]`
	if w := llamar(a.apiPutRemotos, "PUT", "/api/remotos", "", mal); w.Code != 400 {
		t.Fatalf("un destino que parece opción de ssh se rechaza: %d", w.Code)
	}
	if w := llamar(a.apiRemotos, "GET", "/api/remotos", "", ""); !strings.Contains(w.Body.String(), "Escritorio") {
		t.Fatalf("un guardado rechazado no pisa el anterior: %s", w.Body)
	}
}

func TestRemotosAbrirDesconocidaDa404(t *testing.T) {
	llamar := remotosLlamar(t)
	a := &App{}
	if w := llamar(a.apiOpenRemoto, "POST", "/api/remotos/Nada/abrir", "Nada", ""); w.Code != 404 {
		t.Fatalf("una PC que no está en la lista no abre nada: %d", w.Code)
	}
}
