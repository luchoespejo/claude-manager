package app

import (
	"bytes"
	"errors"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"unicode/utf8"

	"github.com/luchoespejo/claude-manager/internal/attach"
	"github.com/luchoespejo/claude-manager/internal/remote"
	"github.com/luchoespejo/claude-manager/internal/safepath"
	"github.com/luchoespejo/claude-manager/internal/sensitive"
)

// Panel derecho: archivos de la carpeta de una sesión (solo lectura). Git está en git.go.
// La carpeta sale siempre de la sesión (por id), nunca del pedido: así no se puede usar para
// leer cualquier carpeta del disco.

func (a *App) apiFiles(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	rel, err := safepath.Rel(s.Cwd, r.URL.Query().Get("path"))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	entries, err := os.ReadDir(filepath.Join(s.Cwd, rel))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	type entry struct {
		Name string `json:"name"`
		Dir  bool   `json:"dir"`
	}
	list := []entry{}
	for _, e := range entries {
		if e.Name() == ".git" {
			continue
		}
		list = append(list, entry{e.Name(), e.IsDir() || (e.Type()&os.ModeSymlink != 0 && isDir(filepath.Join(s.Cwd, rel, e.Name())))})
	}
	sort.Slice(list, func(i, j int) bool {
		if list[i].Dir != list[j].Dir {
			return list[i].Dir
		}
		return strings.ToLower(list[i].Name) < strings.ToLower(list[j].Name)
	})
	writeJSON(w, map[string]any{"path": rel, "entries": list})
}

func (a *App) apiFile(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	serveText(w, r, s.Cwd, r.URL.Query().Get("path"))
}

// maxViewImage es el tope de una imagen que se manda al celular: una captura normal pesa menos; más que esto es
// otra cosa (o un archivo disfrazado) y no vale la pena por datos móviles.
const maxViewImage = 8 << 20

// apiImage manda una imagen de la carpeta de la sesión, para que el celular la dibuje. Es de solo lectura y mucho más
// estricta que /api/raw (que sigue cerrada al remoto): la carpeta sale de la sesión, la ruta pasa por safeRel, los
// archivos sensibles se niegan por el proxy y solo sale lo que por sus primeros bytes es PNG, JPG, GIF o WebP. Sin SVG:
// un SVG puede llevar scripts y abrirlo en un navegador los ejecutaría.
func (a *App) apiImage(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	rel, err := safepath.Rel(s.Cwd, r.URL.Query().Get("path"))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if remote.IsProxied(r) && sensitive.For(s.Cwd, rel) {
		httpErr(w, sensitive.Err, http.StatusForbidden)
		return
	}
	f, err := os.Open(filepath.Join(s.Cwd, rel))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	defer f.Close()
	if st, err := f.Stat(); err != nil || !st.Mode().IsRegular() {
		httpErr(w, errors.New("no es un archivo"), http.StatusBadRequest)
		return
	} else if st.Size() > maxViewImage {
		httpErr(w, errors.New("imagen demasiado grande"), http.StatusRequestEntityTooLarge)
		return
	}
	data, err := io.ReadAll(io.LimitReader(f, maxViewImage+1))
	if err != nil || len(data) > maxViewImage {
		httpErr(w, errors.New("no se pudo leer la imagen"), http.StatusBadRequest)
		return
	}
	ctype := map[string]string{".png": "image/png", ".jpg": "image/jpeg", ".gif": "image/gif", ".webp": "image/webp"}[attach.ImageExt(data)]
	if ctype == "" {
		httpErr(w, errors.New("no es una imagen PNG, JPG, GIF o WebP"), http.StatusUnsupportedMediaType)
		return
	}
	w.Header().Set("Content-Type", ctype)
	w.Header().Set("X-Content-Type-Options", "nosniff")
	w.Header().Set("Content-Security-Policy", "sandbox")
	w.Write(data)
}

// serveText muestra un archivo de texto de dentro de root (hasta 300 KB). Un binario no se manda.
func serveText(w http.ResponseWriter, r *http.Request, root, path string) {
	rel, err := safepath.Rel(root, path)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if remote.IsProxied(r) && sensitive.For(root, rel) {
		httpErr(w, sensitive.Err, http.StatusForbidden)
		return
	}
	serveFile(w, filepath.Join(root, rel))
}

// serveFile manda el principio de un archivo de texto. Las dos entradas (carpeta de la sesión y
// ruta absoluta de /api/read) ya validaron la ruta antes de llegar acá.
func serveFile(w http.ResponseWriter, full string) {
	f, err := os.Open(full)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	defer f.Close()
	buf := make([]byte, 300_000)
	n, _ := io.ReadFull(f, buf)
	buf = buf[:n]
	if bytes.IndexByte(buf, 0) >= 0 || !utf8.Valid(buf[:max(0, n-4)]) {
		httpErr(w, errors.New("archivo binario: no se muestra"), http.StatusUnsupportedMediaType)
		return
	}
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.Write(buf)
}

func truncate(b []byte, n int) []byte {
	if len(b) <= n {
		return b
	}
	return append(b[:n:n], []byte("\n… (cortado: el diff es muy largo)\n")...)
}

// apiRead muestra un archivo por ruta absoluta (el que aparece en la terminal). Exige una sesión
// existente como contexto y pasa por readablePath.
func (a *App) apiRead(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.URL.Query().Get("session"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	real, err := safepath.Readable(s.Cwd, r.URL.Query().Get("path"))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	serveFile(w, real)
}

// mediaTypes son los únicos archivos que /api/raw entrega tal cual (imágenes y video para el visor).
var mediaTypes = map[string]string{
	".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".gif": "image/gif", ".webp": "image/webp",
	".bmp": "image/bmp", ".avif": "image/avif", ".ico": "image/x-icon", ".svg": "image/svg+xml",
	".mp4": "video/mp4", ".m4v": "video/mp4", ".webm": "video/webm", ".ogv": "video/ogg", ".mov": "video/quicktime",
}

// apiRaw sirve una imagen o un video por ruta absoluta, con las mismas reglas que apiRead. El
// sandbox del CSP evita que un SVG abierto directo ejecute scripts en el origen de la app, y
// ServeContent da soporte de Range, que el video necesita para adelantar y retroceder.
func (a *App) apiRaw(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.URL.Query().Get("session"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	real, err := safepath.Readable(s.Cwd, r.URL.Query().Get("path"))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	ct, ok := mediaTypes[strings.ToLower(filepath.Ext(real))]
	if !ok {
		httpErr(w, errors.New("solo imágenes y videos"), http.StatusUnsupportedMediaType)
		return
	}
	f, err := os.Open(real)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	defer f.Close()
	st, _ := f.Stat()
	w.Header().Set("Content-Type", ct)
	w.Header().Set("Content-Security-Policy", "sandbox")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	http.ServeContent(w, r, "", st.ModTime(), f)
}
