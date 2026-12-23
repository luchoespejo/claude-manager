package app

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/baul"
)

func baulApp(t *testing.T) (*App, http.Handler, string) {
	t.Helper()
	app, _ := testApp(t)
	app.Baul = filepath.Join(t.TempDir(), "baul")
	mux := http.NewServeMux()
	mux.HandleFunc("POST /api/baul", app.apiBaulGuardar)
	mux.HandleFunc("GET /api/baul", app.apiBaulLista)
	mux.HandleFunc("DELETE /api/baul/{id}", app.apiBaulBorrar)
	return app, mux, app.Baul
}

func baulPost(h http.Handler, body string) *httptest.ResponseRecorder {
	r := httptest.NewRequest("POST", "/api/baul", strings.NewReader(body))
	w := httptest.NewRecorder()
	h.ServeHTTP(w, r)
	return w
}

func TestBaul(t *testing.T) {
	t.Run("guarda con permisos privados y la lista no devuelve el texto", func(t *testing.T) {
		_, h, dir := baulApp(t)
		w := baulPost(h, `{"titulo":"Clave de Groq","texto":"gsk_NOSALE","secreto":true,"cuenta":"work"}`)
		if w.Code != 200 {
			t.Fatalf("guardar dio %d: %s", w.Code, w.Body)
		}
		var res map[string]string
		json.Unmarshal(w.Body.Bytes(), &res)
		if !baul.ValidID(res["id"]) || !strings.Contains(res["id"], "clave-de-groq") {
			t.Fatalf("id inesperado: %q", res["id"])
		}
		st, err := os.Stat(filepath.Join(dir, res["id"]))
		if err != nil {
			t.Fatalf("no quedó el archivo: %v", err)
		}
		// Windows no tiene modos Unix (Perm() siempre da 0666): ahí lo protege la ACL del perfil del usuario.
		if runtime.GOOS != "windows" {
			if st.Mode().Perm() != 0o600 {
				t.Fatalf("el archivo debía ser 0600: %v", st.Mode().Perm())
			}
			if d, _ := os.Stat(dir); d.Mode().Perm() != 0o700 {
				t.Fatalf("la carpeta debía ser 0700, es %v", d.Mode().Perm())
			}
		}
		l := httptest.NewRecorder()
		h.ServeHTTP(l, httptest.NewRequest("GET", "/api/baul", nil))
		if strings.Contains(l.Body.String(), "NOSALE") || strings.Contains(l.Body.String(), "texto") {
			t.Fatalf("la lista no puede incluir el contenido: %s", l.Body)
		}
		if !strings.Contains(l.Body.String(), `"secreto":true`) || !strings.Contains(l.Body.String(), "Clave de Groq") {
			t.Fatalf("la lista debía traer título y marca de secreto: %s", l.Body)
		}
	})
	t.Run("vacío o inválido se rechaza", func(t *testing.T) {
		_, h, _ := baulApp(t)
		if w := baulPost(h, `{"titulo":"x","texto":"   "}`); w.Code != 400 {
			t.Errorf("texto vacío debía dar 400, dio %d", w.Code)
		}
		if w := baulPost(h, `no es json`); w.Code != http.StatusRequestEntityTooLarge {
			t.Errorf("json inválido debía rechazarse, dio %d", w.Code)
		}
		if w := baulPost(h, `{"texto":"`+strings.Repeat("a", baul.MaxBytes)+`"}`); w.Code != http.StatusRequestEntityTooLarge {
			t.Errorf("ítem enorme debía rechazarse, dio %d", w.Code)
		}
	})
	t.Run("el título no puede escapar de la carpeta", func(t *testing.T) {
		_, h, dir := baulApp(t)
		w := baulPost(h, `{"titulo":"../../etc/passwd","texto":"x"}`)
		var res map[string]string
		json.Unmarshal(w.Body.Bytes(), &res)
		if w.Code != 200 || strings.ContainsAny(res["id"], "/\\") {
			t.Fatalf("id inválido: %d %q", w.Code, res["id"])
		}
		if _, err := os.Stat(filepath.Join(dir, res["id"])); err != nil {
			t.Fatalf("debía quedar dentro del baúl: %v", err)
		}
	})
	t.Run("borrar: solo nombres válidos", func(t *testing.T) {
		_, h, dir := baulApp(t)
		var res map[string]string
		json.Unmarshal(baulPost(h, `{"titulo":"a","texto":"b"}`).Body.Bytes(), &res)
		for _, id := range []string{"..", "x.json", "20260101-101010-a-..json"} {
			w := httptest.NewRecorder()
			h.ServeHTTP(w, httptest.NewRequest("DELETE", "/api/baul/"+id, nil))
			if w.Code == 204 {
				t.Errorf("%q no debía poder borrarse", id)
			}
		}
		w := httptest.NewRecorder()
		h.ServeHTTP(w, httptest.NewRequest("DELETE", "/api/baul/"+res["id"], nil))
		if w.Code != 204 {
			t.Fatalf("borrar dio %d", w.Code)
		}
		if _, err := os.Stat(filepath.Join(dir, res["id"])); !os.IsNotExist(err) {
			t.Fatal("el archivo debía haberse borrado")
		}
	})
	t.Run("la lista sin carpeta es vacía", func(t *testing.T) {
		_, h, _ := baulApp(t)
		w := httptest.NewRecorder()
		h.ServeHTTP(w, httptest.NewRequest("GET", "/api/baul", nil))
		if w.Code != 200 || !strings.Contains(w.Body.String(), `"items":[]`) {
			t.Fatalf("esperaba lista vacía: %d %s", w.Code, w.Body)
		}
	})
}
