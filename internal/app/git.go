package app

import (
	"errors"
	"net/http"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitpanel"
	"github.com/luchoespejo/claude-manager/internal/gitx"
	"github.com/luchoespejo/claude-manager/internal/remote"
	"github.com/luchoespejo/claude-manager/internal/safepath"
	"github.com/luchoespejo/claude-manager/internal/sensitive"
)

// Panel de git, con el diseño del de Alethe. Escribe solo stage, unstage y commit (lo que
// después se revisa antes de subir). Push, pull, discard y reset quedan afuera a propósito: el push
// se hace en la terminal.
//
// git status da las rutas relativas a la raíz del repo, no a la carpeta de la sesión: por eso todo
// corre en la raíz, y las rutas se validan contra ella.

const (
	gitTimeout    = 5 * time.Second
	gitNetTimeout = 30 * time.Second  // fetch
	gitHookTime   = 120 * time.Second // commit: los hooks de pre-commit pueden tardar
)

// repoOf devuelve la sesión y la raíz del repo de su carpeta.
func (a *App) repoOf(w http.ResponseWriter, r *http.Request) (*Session, string, bool) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return nil, "", false
	}
	out, err := gitx.Run(s.Cwd, gitTimeout, nil, "rev-parse", "--show-toplevel")
	if err != nil {
		writeJSON(w, map[string]any{"repo": false, "error": err.Error()})
		return nil, "", false
	}
	return s, strings.TrimSpace(string(out)), true
}

func (a *App) apiGitStatus(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	out, err := gitx.Run(root, gitTimeout, nil, "status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all")
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	st := gitpanel.ParseStatus(out)
	res := map[string]any{"repo": true, "root": root, "name": filepath.Base(root), "files": st.Files}
	if st.Branch != "" {
		res["branch"], res["detached"] = st.Branch, st.Detached
	}
	if st.Upstream != "" {
		res["upstream"] = st.Upstream
	}
	if st.HasAB {
		res["ahead"], res["behind"] = st.Ahead, st.Behind
	}
	writeJSON(w, res)
}

// apiGitGraph: los últimos commits de todas las ramas, con sus padres, para dibujar el grafo.
func (a *App) apiGitGraph(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	limit, _ := strconv.Atoi(r.URL.Query().Get("limit"))
	if limit <= 0 || limit > 2000 {
		limit = 300
	}
	out, err := gitx.Run(root, gitTimeout, nil, "log", "--all", "--date-order", "-n", strconv.Itoa(limit), gitpanel.LogFormat)
	commits := []gitpanel.Commit{}
	if err == nil { // un repo sin commits da error: se devuelve la lista vacía
		commits = gitpanel.ParseLog(out)
	}
	head, _ := gitx.Run(root, gitTimeout, nil, "rev-parse", "HEAD")
	writeJSON(w, map[string]any{"commits": commits, "head": strings.TrimSpace(string(head))})
}

// apiGitCommit: mensaje completo y archivos de un commit.
func (a *App) apiGitCommitInfo(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	hash := r.URL.Query().Get("hash")
	if !gitx.IsHash(hash) {
		httpErr(w, errors.New("hash inválido"), http.StatusBadRequest)
		return
	}
	msg, err := gitx.Run(root, gitTimeout, nil, "show", "-s", "--format=%B%x1f%an <%ae>%x1f%ad", "--date=format:%Y-%m-%d %H:%M", hash)
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	head := strings.SplitN(strings.TrimRight(string(msg), "\n"), "\x1f", 3)
	for len(head) < 3 {
		head = append(head, "")
	}
	// --root: el primer commit también lista sus archivos. -M: detecta renombres.
	names, _ := gitx.Run(root, gitTimeout, nil, "diff-tree", "--no-commit-id", "-r", "--root", "-M", "--name-status", "-z", hash)
	files := []map[string]string{}
	parts := strings.Split(string(names), "\x00")
	for i := 0; i+1 < len(parts); i++ {
		st := parts[i]
		if st == "" {
			continue
		}
		f := map[string]string{"status": st[:1], "path": parts[i+1]}
		i++
		if (st[0] == 'R' || st[0] == 'C') && i+1 < len(parts) {
			f["orig"], f["path"] = f["path"], parts[i+1]
			i++
		}
		files = append(files, f)
	}
	writeJSON(w, map[string]any{"message": strings.TrimSpace(head[0]), "author": head[1], "date": head[2], "files": files})
}

func (a *App) apiGitDiff(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	q := r.URL.Query()
	rel, err := safepath.Rel(root, q.Get("path"))
	if err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if remote.IsProxied(r) && q.Get("path") != "" && sensitive.For(root, rel) {
		httpErr(w, sensitive.Err, http.StatusForbidden)
		return
	}
	hash := q.Get("hash")
	if (q.Get("mode") == "commit" || q.Get("mode") == "commitfile") && !gitx.IsHash(hash) {
		httpErr(w, errors.New("hash inválido"), http.StatusBadRequest)
		return
	}
	var out []byte
	switch q.Get("mode") {
	case "staged":
		out, _ = gitx.Run(root, gitTimeout, nil, "diff", "--no-color", "--cached", "--", rel)
	case "untracked":
		// Un archivo nuevo no tiene contra qué compararse en el repo: se compara contra vacío.
		// Sale con código 1 cuando hay diferencias, así que el error se ignora.
		out, _ = gitx.Run(root, gitTimeout, nil, "diff", "--no-color", "--no-index", "--", "/dev/null", rel)
	case "commit":
		out, _ = gitx.Run(root, gitTimeout, nil, "show", "--no-color", "--stat", "--patch", hash)
	case "commitfile":
		out, _ = gitx.Run(root, gitTimeout, nil, "show", "--no-color", "--format=", "-M", hash, "--", rel)
	default:
		out, _ = gitx.Run(root, gitTimeout, nil, "diff", "--no-color", "--", rel)
	}
	if remote.IsProxied(r) {
		out = sensitive.DropDiffs(out)
	}
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.Write(truncate(out, 400_000))
}

// apiGitInOut: commits para bajar y para subir respecto de la rama remota. No hace fetch solo: la
// información es la del último fetch, y el panel tiene un botón para actualizarla.
func (a *App) apiGitInOut(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	if _, err := gitx.Run(root, gitTimeout, nil, "rev-parse", "--abbrev-ref", "@{u}"); err != nil {
		writeJSON(w, map[string]any{"upstream": false})
		return
	}
	list := func(rng string) []map[string]string {
		out, _ := gitx.Run(root, gitTimeout, nil, "log", "-n", "50", "--pretty=format:%h%x1f%s%x1f%an%x1f%at", rng)
		res := []map[string]string{}
		for _, l := range strings.Split(string(out), "\n") {
			if f := strings.Split(l, "\x1f"); len(f) == 4 {
				res = append(res, map[string]string{"hash": f[0], "subject": f[1], "author": f[2], "at": f[3]})
			}
		}
		return res
	}
	writeJSON(w, map[string]any{"upstream": true, "incoming": list("HEAD..@{u}"), "outgoing": list("@{u}..HEAD")})
}

// apiGitFetch trae las referencias del remoto. No toca la carpeta ni la rama actual.
func (a *App) apiGitFetch(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	if _, err := gitx.Run(root, gitNetTimeout, nil, "fetch", "--prune"); err != nil {
		httpErr(w, err, http.StatusBadGateway)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) gitPaths(root string, in []string) ([]string, error) {
	out := make([]string, 0, len(in))
	for _, p := range in {
		rel, err := safepath.Rel(root, p)
		if err != nil {
			return nil, err
		}
		out = append(out, rel)
	}
	return out, nil
}

// apiGitStage: con -A también se registran los borrados.
func (a *App) apiGitStage(w http.ResponseWriter, r *http.Request) {
	a.gitPathAction(w, r, func(root string, paths []string) error {
		_, err := gitx.Run(root, gitTimeout, nil, append([]string{"add", "-A", "--"}, paths...)...)
		return err
	})
}

// apiGitUnstage: en un repo sin commits no hay HEAD contra el cual restaurar; ahí se usa rm --cached.
func (a *App) apiGitUnstage(w http.ResponseWriter, r *http.Request) {
	a.gitPathAction(w, r, func(root string, paths []string) error {
		if _, err := gitx.Run(root, gitTimeout, nil, "rev-parse", "--verify", "-q", "HEAD"); err != nil {
			_, err := gitx.Run(root, gitTimeout, nil, append([]string{"rm", "--cached", "-r", "-q", "--"}, paths...)...)
			return err
		}
		_, err := gitx.Run(root, gitTimeout, nil, append([]string{"restore", "--staged", "--"}, paths...)...)
		return err
	})
}

func (a *App) gitPathAction(w http.ResponseWriter, r *http.Request, run func(root string, paths []string) error) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	var in struct {
		Paths []string
		All   bool
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	paths := []string{"."}
	if !in.All {
		var err error
		if paths, err = a.gitPaths(root, in.Paths); err != nil || len(paths) == 0 {
			httpErr(w, errors.New("rutas inválidas"), http.StatusBadRequest)
			return
		}
	}
	if err := run(root, paths); err != nil {
		httpErr(w, err, http.StatusConflict)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

// apiGitCommit hace el commit de lo que está en stage. Los hooks del repo corren (nunca
// --no-verify) y el mensaje va por stdin, sin pasar por un shell. No se agrega nada al mensaje.
func (a *App) apiGitCommit(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	var in struct {
		Message  string
		StageAll bool
	}
	if err := readJSON(r, &in); err != nil || strings.TrimSpace(in.Message) == "" {
		httpErr(w, errors.New("falta el mensaje del commit"), http.StatusBadRequest)
		return
	}
	if in.StageAll {
		if _, err := gitx.Run(root, gitTimeout, nil, "add", "-A"); err != nil {
			httpErr(w, err, http.StatusConflict)
			return
		}
	}
	out, err := gitx.Run(root, gitHookTime, []byte(in.Message), "commit", "-F", "-")
	if err != nil {
		httpErr(w, err, http.StatusConflict)
		return
	}
	writeJSON(w, map[string]string{"output": strings.TrimSpace(string(out))})
}

// apiGitFile muestra un archivo del repo (rutas relativas a la raíz, como las da git status).
func (a *App) apiGitFile(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	serveText(w, r, root, r.URL.Query().Get("path"))
}
