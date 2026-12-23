package app

import (
	"errors"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/safepath"
)

// apiOpen abre algo afuera de la app: una URL en el navegador del sistema, o una ruta en VS Code,
// en su aplicación o en el explorador de archivos. Es lo que usan los menús de links de la terminal
// y de archivos.
//
// Nunca pasa por un shell: cada argumento va aparte. Las URL tienen que ser http o https, y las
// rutas tienen que existir y ser absolutas (una relativa se resuelve contra la carpeta de la
// sesión). Así nada que empiece con "-" se puede leer como una opción del programa.
func (a *App) apiOpen(w http.ResponseWriter, r *http.Request) {
	var in struct {
		How     string // browser | vscode | default | folder
		Target  string
		Line    int
		Session string
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	var name string
	var args []string
	if in.How == "browser" {
		u, err := url.Parse(in.Target)
		if err != nil || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
			httpErr(w, errors.New("solo se abren URL http o https"), http.StatusBadRequest)
			return
		}
		name, args = opener(u.String(), false)
	} else {
		path := expand(in.Target)
		if !filepath.IsAbs(path) {
			s := a.State.session(in.Session)
			if s == nil {
				httpErr(w, errors.New("ruta relativa sin sesión"), http.StatusBadRequest)
				return
			}
			path = filepath.Join(s.Cwd, path)
		}
		path = filepath.Clean(path)
		st, err := os.Stat(path)
		if err != nil {
			httpErr(w, errors.New("no existe: "+path), http.StatusNotFound)
			return
		}
		switch in.How {
		case "vscode":
			target := path
			if in.Line > 0 && !st.IsDir() {
				target = path + ":" + strconv.Itoa(in.Line)
			}
			name, args = "code", []string{"-g", target}
			if st.IsDir() {
				args = []string{path}
			}
		case "folder":
			if !st.IsDir() {
				path = filepath.Dir(path)
			}
			name, args = opener(path, true)
		case "default":
			if runsOnOpen(runtime.GOOS, path) {
				httpErr(w, errors.New("ese tipo de archivo se ejecutaría en vez de abrirse"), http.StatusBadRequest)
				return
			}
			name, args = opener(path, false)
		default:
			httpErr(w, errors.New("acción desconocida"), http.StatusBadRequest)
			return
		}
	}
	if _, err := exec.LookPath(name); err != nil {
		httpErr(w, errors.New("no está instalado: "+name), http.StatusNotFound)
		return
	}
	cmd := exec.Command(name, args...)
	// Sin las variables de esta app: el programa que se abre no tiene por qué heredarlas.
	cmd.Env = cleanEnv()
	if err := cmd.Start(); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	go cmd.Wait()
	w.WriteHeader(http.StatusNoContent)
}

// apiResolve dice si una ruta escrita en la terminal existe y cómo quedó resuelta, para que el
// menú del link ofrezca solo lo que tiene sentido (ver dentro de la app, abrir carpeta, etc.).
// Las pistas (hint) son carpetas nombradas más arriba en la terminal; ver resolveLink.
// Si la búsqueda encuentra varios archivos, van en "candidates" para que el usuario elija.
func (a *App) apiResolve(w http.ResponseWriter, r *http.Request) {
	q := r.URL.Query()
	s := a.State.session(q.Get("session"))
	cwd := ""
	if s != nil {
		cwd = s.Cwd
	}
	var hints []string
	for _, h := range q["hint"] {
		if len(hints) < resolveMaxHints && h != "" {
			hints = append(hints, expand(h))
		}
	}
	asked := expand(q.Get("path"))
	found, candidates := resolveLink(cwd, asked, hints)
	if found == "" {
		// Sin coincidencia se informa la ruta como se pidió, para que el menú diga cuál no existe.
		found = filepath.Clean(asked)
		if !filepath.IsAbs(found) && cwd != "" {
			found = filepath.Join(cwd, found)
		}
	}
	out := resolveInfo(s, found)
	if len(candidates) > 1 {
		list := make([]map[string]any, len(candidates))
		for i, c := range candidates {
			list[i] = resolveInfo(s, c)
		}
		out["candidates"] = list
	}
	writeJSON(w, out)
}

// resolveInfo describe una ruta ya resuelta: si existe, si es carpeta y si se puede ver dentro de la app.
func resolveInfo(s *Session, path string) map[string]any {
	st, err := os.Stat(path)
	out := map[string]any{"path": path, "exists": err == nil, "dir": err == nil && st.IsDir()}
	if s != nil && err == nil {
		if rel, err := filepath.Rel(s.Cwd, path); err == nil && !safepath.Escapes(rel) {
			out["rel"] = rel // dentro de la carpeta de la sesión: se puede ver en la app
		}
	}
	if s != nil && err == nil && !st.IsDir() {
		_, rerr := safepath.Readable(s.Cwd, path)
		out["readable"] = rerr == nil
	}
	return out
}

func cleanEnv() []string {
	var env []string
	for _, kv := range os.Environ() {
		if !strings.HasPrefix(kv, "CPM_") && !strings.HasPrefix(kv, "CPM3_") {
			env = append(env, kv)
		}
	}
	return env
}
