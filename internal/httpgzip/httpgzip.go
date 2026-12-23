// Package httpgzip es un middleware que comprime con gzip las respuestas de texto. No sabe de sesiones ni de rutas.
package httpgzip

import (
	"compress/gzip"
	"net/http"
	"strings"
)

// minimo: por debajo de esto comprimir pesa más de lo que ahorra (la cabecera de gzip son ~20 bytes).
const minimo = 1024

// Handler comprime las respuestas de texto (JSON, HTML, JS, CSS) cuando el cliente lo acepta. Importa sobre todo por
// el celular, que llega por datos móviles: el estado, un diff o un archivo bajan a la quinta parte. Quedan afuera los
// WebSocket (tienen su propia compresión), los pedidos con Range (el tamaño tiene que ser exacto) y lo que ya viene
// comprimido (imágenes, fuentes).
func Handler(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.Contains(r.Header.Get("Accept-Encoding"), "gzip") ||
			r.Header.Get("Upgrade") != "" || r.Header.Get("Range") != "" ||
			r.Method == http.MethodHead || strings.HasPrefix(r.URL.Path, "/ws/") {
			next.ServeHTTP(w, r)
			return
		}
		w.Header().Add("Vary", "Accept-Encoding")
		gw := &gzipWriter{ResponseWriter: w}
		defer gw.close()
		next.ServeHTTP(gw, r)
	})
}

type gzipWriter struct {
	http.ResponseWriter
	gz      *gzip.Writer
	decided bool
	status  int  // 0 = el handler no llamó WriteHeader (equivale a 200)
	pending bool // WriteHeader llamado pero todavía no enviado: falta ver el cuerpo para decidir
}

func comprimible(tipo string) bool {
	tipo = strings.ToLower(tipo)
	for _, p := range []string{"application/json", "text/", "application/javascript", "image/svg+xml", "application/manifest+json"} {
		if strings.HasPrefix(tipo, p) {
			return true
		}
	}
	return false
}

// decide mira la primera escritura: si es de texto y alcanza el mínimo, a partir de ahí todo va por gzip.
func (g *gzipWriter) decide(primera []byte) {
	if g.decided {
		return
	}
	g.decided = true
	h := g.Header()
	if h.Get("Content-Encoding") != "" || g.status == http.StatusNoContent || g.status == http.StatusNotModified || len(primera) < minimo {
		return
	}
	tipo := h.Get("Content-Type")
	if tipo == "" {
		tipo = http.DetectContentType(primera) // lo mismo que haría net/http al no tener tipo
		h.Set("Content-Type", tipo)
	}
	if !comprimible(tipo) {
		return
	}
	h.Set("Content-Encoding", "gzip")
	h.Del("Content-Length") // el largo cambia al comprimir
	g.gz = gzip.NewWriter(g.ResponseWriter)
}

// WriteHeader no manda las cabeceras todavía: para elegir si se comprime hay que ver el primer pedazo del cuerpo, y una vez
// enviadas ya no se puede agregar Content-Encoding. (Un handler que llama WriteHeader(200) y después escribe, como el que
// sirve las páginas, quedaba sin comprimir.) Sin cuerpo posible (204, 304, 1xx) sale enseguida.
func (g *gzipWriter) WriteHeader(code int) {
	if g.status != 0 || g.decided {
		return
	}
	g.status = code
	if code == http.StatusNoContent || code == http.StatusNotModified || code < 200 {
		g.decided = true
		g.ResponseWriter.WriteHeader(code)
		return
	}
	g.pending = true
}

func (g *gzipWriter) enviarCabeceras() {
	if g.pending {
		g.pending = false
		g.ResponseWriter.WriteHeader(g.status)
	}
}

func (g *gzipWriter) Write(p []byte) (int, error) {
	if !g.decided {
		g.decide(p)
	}
	g.enviarCabeceras()
	if g.gz != nil {
		return g.gz.Write(p)
	}
	return g.ResponseWriter.Write(p)
}

func (g *gzipWriter) Flush() {
	if !g.decided {
		g.decide(nil) // sin cuerpo todavía: sale sin comprimir
	}
	g.enviarCabeceras()
	if g.gz != nil {
		g.gz.Flush()
	}
	if f, ok := g.ResponseWriter.(http.Flusher); ok {
		f.Flush()
	}
}

// Unwrap deja que http.ResponseController llegue al escritor de abajo.
func (g *gzipWriter) Unwrap() http.ResponseWriter { return g.ResponseWriter }

func (g *gzipWriter) close() {
	g.enviarCabeceras() // WriteHeader sin cuerpo
	if g.gz != nil {
		g.gz.Close()
	}
}
