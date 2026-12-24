package idioma

import (
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"testing"
)

func TestIngles(t *testing.T) {
	for es, en := range map[string]string{
		"la ruta no existe":    "the path doesn't exist",
		"no existe: /tmp/x":    "doesn't exist: /tmp/x",
		"cuenta desconocida: ": "unknown account: ",
		"no se pudo crear el worktree: el repo no tiene ningún commit todavía: fatal: x": "couldn't create the worktree: the repo has no commits yet: fatal: x",
		"fatal: not a git repository":         "fatal: not a git repository",
		"Te asignaron CLI-1 · Pagos · cuotas": "CLI-1 was assigned to you · Pagos · cuotas",
	} {
		if got := Ingles(es); got != en {
			t.Errorf("%q: %q, esperaba %q", es, got, en)
		}
	}
}

func TestElegir(t *testing.T) {
	for _, c := range []struct {
		ajuste, sistema string
		ingles          bool
	}{{"", "es_AR.UTF-8", false}, {"", "en_US.UTF-8", true}, {"", "", true}, {"es", "en_US", false}, {"en", "es_AR", true}} {
		if got := elegir(c.ajuste, c.sistema); got != c.ingles {
			t.Errorf("ajuste %q con sistema %q: %v", c.ajuste, c.sistema, got)
		}
	}
}

func TestLaRespuestaVaEnElIdiomaDelPedido(t *testing.T) {
	h := Middleware(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		w.Write([]byte(Decir(Respuesta(w), "la ruta no existe")))
	}))
	for idioma, espera := range map[string]string{"": "la ruta no existe", "es": "la ruta no existe", "en": "the path doesn't exist"} {
		r, w := httptest.NewRequest("GET", "/", nil), httptest.NewRecorder()
		r.Header.Set(Cabecera, idioma)
		if h.ServeHTTP(w, r); w.Body.String() != espera {
			t.Errorf("%q: %q", idioma, w.Body)
		}
	}
}

func TestJSONSoloTocaLosCamposConocidos(t *testing.T) {
	got := string(JSON([]byte(`{"error":"no existe: \"a\"","name":"la ruta no existe","note":"propia"}`)))
	if want := `{"error":"doesn't exist: \"a\"","name":"la ruta no existe","note":"propia"}`; got != want {
		t.Errorf("%s", got)
	}
}

// Un error nuevo sin traducir le llega en español a quien usa la ventana en inglés. Se arregla sumándolo a en.json, con sus %s.
func TestTodosLosErroresTienenIngles(t *testing.T) {
	arma := regexp.MustCompile(`(?:errors\.New|fmt\.Errorf|inputErr|badRequest|httpMsg\(w,|APIError\{\d+,|aviso)\s*\(?\s*("(?:[^"\\]|\\.)*")( ?\+)?`)
	// El orquestador todavía no está en la ventana, y a entre.go lo lee claude y no una persona.
	aparte := regexp.MustCompile(`/(orch|library|web|idioma)/|entre\.go$|_test\.go$`)
	filepath.WalkDir("..", func(ruta string, d os.DirEntry, _ error) error {
		if d.IsDir() || !strings.HasSuffix(ruta, ".go") || aparte.MatchString(filepath.ToSlash(ruta)) {
			return nil
		}
		b, err := os.ReadFile(ruta)
		if err != nil {
			t.Fatal(err)
		}
		for _, m := range arma.FindAllStringSubmatch(string(b), -1) {
			texto, _ := strconv.Unquote(m[1])
			if regexp.MustCompile(`[a-zñáéíóú]{3}`).MatchString(hueco.ReplaceAllString(texto, "")) && !esta(texto, m[2] != "") && !iguales[texto] {
				t.Errorf("%s: %q no está en en.json", ruta, texto)
			}
		}
		return nil
	})
}

// esta dice si un texto tiene traducción. De uno que sigue con un dato («no existe: » + ruta) se conoce solo el principio.
func esta(texto string, sigue bool) bool {
	if Ingles(texto) != texto {
		return true
	}
	_, moldes := cargar()
	for _, m := range moldes {
		if sigue && strings.HasPrefix(m.busca.String(), `(?s)^`+regexp.QuoteMeta(texto)) {
			return true
		}
	}
	return false
}

// iguales son los que no hay que traducir.
var iguales = map[string]bool{"systemctl %s: %s": true}
