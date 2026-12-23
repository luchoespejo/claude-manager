package httpgzip

import (
	"compress/gzip"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func gzipDe(t *testing.T, h http.Handler, r *http.Request) *httptest.ResponseRecorder {
	t.Helper()
	w := httptest.NewRecorder()
	h.ServeHTTP(w, r)
	return w
}

func TestGzip(t *testing.T) {
	grande := strings.Repeat(`{"clave":"valor repetido para que comprima bien"},`, 100) // ~5 KB
	h := Handler(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/json":
			w.Header().Set("Content-Type", "application/json")
			w.Header().Set("Content-Length", fmt.Sprint(len(grande)))
			io.WriteString(w, grande)
		case "/chico":
			w.Header().Set("Content-Type", "application/json")
			io.WriteString(w, "[]")
		case "/imagen":
			w.Header().Set("Content-Type", "image/png")
			io.WriteString(w, grande)
		case "/sintipo": // net/http adivina el tipo: es texto
			io.WriteString(w, grande)
		case "/conestado": // como los handlers que sirven páginas: WriteHeader explícito y después el cuerpo
			w.Header().Set("Content-Type", "text/html; charset=utf-8")
			w.WriteHeader(http.StatusOK)
			io.WriteString(w, grande)
		case "/sincuerpo":
			w.WriteHeader(http.StatusAccepted)
		case "/304":
			w.WriteHeader(http.StatusNotModified)
		case "/error":
			http.Error(w, "no existe", 404)
		}
	}))
	pide := func(path string, cab ...string) *http.Request {
		r := httptest.NewRequest("GET", path, nil)
		for i := 0; i+1 < len(cab); i += 2 {
			r.Header.Set(cab[i], cab[i+1])
		}
		return r
	}

	t.Run("texto grande se comprime, sin Content-Length, y descomprime igual", func(t *testing.T) {
		w := gzipDe(t, h, pide("/json", "Accept-Encoding", "gzip, deflate"))
		if w.Header().Get("Content-Encoding") != "gzip" || w.Header().Get("Content-Length") != "" {
			t.Fatalf("cabeceras: %v", w.Header())
		}
		if w.Header().Get("Vary") != "Accept-Encoding" {
			t.Fatalf("falta Vary: %v", w.Header())
		}
		zr, err := gzip.NewReader(w.Body)
		if err != nil {
			t.Fatal(err)
		}
		got, _ := io.ReadAll(zr)
		if string(got) != grande {
			t.Fatalf("el contenido cambió al comprimir (%d vs %d bytes)", len(got), len(grande))
		}
		if w.Body.Len() >= len(grande)/3 {
			t.Fatalf("debía comprimir bastante: %d de %d", w.Body.Len(), len(grande))
		}
	})
	t.Run("WriteHeader explícito antes del cuerpo también se comprime", func(t *testing.T) {
		w := gzipDe(t, h, pide("/conestado", "Accept-Encoding", "gzip"))
		if w.Code != 200 || w.Header().Get("Content-Encoding") != "gzip" {
			t.Fatalf("%d %v", w.Code, w.Header())
		}
		zr, err := gzip.NewReader(w.Body)
		if err != nil {
			t.Fatal(err)
		}
		if got, _ := io.ReadAll(zr); string(got) != grande {
			t.Fatal("el contenido cambió")
		}
	})
	t.Run("un código sin cuerpo se conserva", func(t *testing.T) {
		if w := gzipDe(t, h, pide("/sincuerpo", "Accept-Encoding", "gzip")); w.Code != http.StatusAccepted || w.Body.Len() != 0 {
			t.Fatalf("%d %q", w.Code, w.Body.String())
		}
	})
	t.Run("sin Accept-Encoding no se toca", func(t *testing.T) {
		w := gzipDe(t, h, pide("/json"))
		if w.Header().Get("Content-Encoding") != "" || w.Body.String() != grande {
			t.Fatal("debía salir tal cual")
		}
	})
	t.Run("lo chico no se comprime (pesaría más)", func(t *testing.T) {
		w := gzipDe(t, h, pide("/chico", "Accept-Encoding", "gzip"))
		if w.Header().Get("Content-Encoding") != "" || w.Body.String() != "[]" {
			t.Fatalf("debía salir tal cual: %q %v", w.Body.String(), w.Header())
		}
	})
	t.Run("lo que no es texto no se comprime", func(t *testing.T) {
		w := gzipDe(t, h, pide("/imagen", "Accept-Encoding", "gzip"))
		if w.Header().Get("Content-Encoding") != "" {
			t.Fatal("una imagen ya viene comprimida")
		}
	})
	t.Run("sin Content-Type se adivina como net/http", func(t *testing.T) {
		w := gzipDe(t, h, pide("/sintipo", "Accept-Encoding", "gzip"))
		if w.Header().Get("Content-Encoding") != "gzip" {
			t.Fatalf("texto sin tipo debía comprimirse: %v", w.Header())
		}
	})
	t.Run("WebSocket, Range y 304 pasan sin tocar", func(t *testing.T) {
		for _, r := range []*http.Request{
			pide("/json", "Accept-Encoding", "gzip", "Upgrade", "websocket"),
			pide("/json", "Accept-Encoding", "gzip", "Range", "bytes=0-10"),
			pide("/ws/chat/x", "Accept-Encoding", "gzip"),
		} {
			if w := gzipDe(t, h, r); w.Header().Get("Content-Encoding") != "" {
				t.Errorf("%s no debía comprimirse", r.URL.Path)
			}
		}
		if w := gzipDe(t, h, pide("/304", "Accept-Encoding", "gzip")); w.Code != 304 || w.Header().Get("Content-Encoding") != "" {
			t.Fatalf("304: %d %v", w.Code, w.Header())
		}
	})
	t.Run("un error corto sigue leyéndose igual", func(t *testing.T) {
		w := gzipDe(t, h, pide("/error", "Accept-Encoding", "gzip"))
		if w.Code != 404 || !strings.Contains(w.Body.String(), "no existe") {
			t.Fatalf("%d %q", w.Code, w.Body.String())
		}
	})
}
