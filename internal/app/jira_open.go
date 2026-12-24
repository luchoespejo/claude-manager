package app

import (
	"context"
	"errors"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
	"github.com/luchoespejo/claude-manager/internal/idioma"
	"github.com/luchoespejo/claude-manager/internal/jira"
)

// Abrir una sesión desde una tarjeta de Jira: mirar la carpeta (¿es un repo?, ¿en qué rama estás?, ¿hay cambios sin
// guardar?), crear la rama de trabajo si se pidió y arrancar la sesión con la tarjeta vinculada y un primer mensaje.
// Crear ramas y vincular a mano es solo de la PC; el celular tiene su propia ruta angosta (apiMobileJiraOpen).

// JiraLink vincula una sesión con una tarjeta. Una sesión tiene una sola; una tarjeta puede tener varias sesiones
// (por ejemplo, una por repo cuando el trabajo toca el back y el front).
type JiraLink struct {
	Account string `json:"account"`
	Key     string `json:"key"`
}

type repoInfo struct {
	Exists   bool   `json:"exists"`
	IsGit    bool   `json:"isGit"`
	Root     string `json:"root,omitempty"`
	Branch   string `json:"branch,omitempty"`
	Detached bool   `json:"detached,omitempty"`
	Dirty    int    `json:"dirty"`            // archivos con cambios sin guardar
	Origin   string `json:"origin,omitempty"` // dueño/repo del remoto, sin credenciales
	Base     string `json:"base,omitempty"`   // rama de la que sale una rama nueva, por defecto
}

// remoteName deja solo "dueño/repo" de la URL del remoto: sin usuario ni clave, aunque la URL los traiga.
func remoteName(raw string) string {
	raw = strings.TrimSpace(raw)
	if raw == "" {
		return ""
	}
	path := raw
	if u, err := url.Parse(raw); err == nil && u.Host != "" {
		path = u.Path
	} else if i := strings.Index(raw, ":"); i >= 0 { // git@host:dueño/repo.git
		path = raw[i+1:]
	}
	path = strings.TrimSuffix(strings.Trim(path, "/"), ".git")
	parts := strings.Split(path, "/")
	if len(parts) > 2 {
		parts = parts[len(parts)-2:]
	}
	return strings.Join(parts, "/")
}

// inspectRepo mira la carpeta sin modificar nada. La rama base sale de lo que el remoto marca como rama por defecto
// (origin/HEAD); si no hay remoto, de main, master o develop si existen.
func inspectRepo(cwd string) repoInfo {
	cwd = filepath.Clean(expand(strings.TrimSpace(cwd)))
	var ri repoInfo
	if st, err := os.Stat(cwd); err != nil || !st.IsDir() {
		return ri
	}
	ri.Exists = true
	out, err := gitx.Run(cwd, gitTimeout, nil, "rev-parse", "--show-toplevel")
	if err != nil {
		return ri
	}
	ri.IsGit, ri.Root = true, strings.TrimSpace(string(out))
	if b, err := gitx.Run(cwd, gitTimeout, nil, "symbolic-ref", "--short", "-q", "HEAD"); err == nil {
		ri.Branch = strings.TrimSpace(string(b))
	} else if b, err := gitx.Run(cwd, gitTimeout, nil, "rev-parse", "--short", "HEAD"); err == nil {
		ri.Branch, ri.Detached = strings.TrimSpace(string(b)), true
	}
	if b, err := gitx.Run(cwd, gitTimeout, nil, "status", "--porcelain"); err == nil {
		for _, l := range strings.Split(string(b), "\n") {
			if strings.TrimSpace(l) != "" {
				ri.Dirty++
			}
		}
	}
	if b, err := gitx.Run(cwd, gitTimeout, nil, "remote", "get-url", "origin"); err == nil {
		ri.Origin = remoteName(string(b))
	}
	if b, err := gitx.Run(cwd, gitTimeout, nil, "symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"); err == nil {
		ri.Base = strings.TrimSpace(string(b))
	} else {
		for _, name := range []string{"main", "master", "develop"} {
			if _, err := gitx.Run(cwd, gitTimeout, nil, "show-ref", "--verify", "--quiet", "refs/heads/"+name); err == nil {
				ri.Base = name
				break
			}
		}
	}
	return ri
}

func (a *App) apiInspect(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, inspectRepo(r.URL.Query().Get("cwd")))
}

// validRef acepta solo nombres de rama que git considera válidos y que no se confundan con una opción.
func validRef(name string) bool {
	if name == "" || strings.HasPrefix(name, "-") || len(name) > 120 {
		return false
	}
	_, err := gitx.Run(".", gitTimeout, nil, "check-ref-format", "--branch", name)
	return err == nil
}

type jiraOpenIn struct {
	Account      string `json:"account"`
	Key          string `json:"key"`
	Cwd          string `json:"cwd"`
	Profile      string `json:"profile"`
	Name         string `json:"name"`
	Workspace    string `json:"workspace"`
	Prompt       string `json:"prompt"`
	CreateBranch bool   `json:"createBranch"`
	Branch       string `json:"branch"`
	Base         string `json:"base"`
}

const jiraFirstMax = 6000

// apiJiraOpen abre la sesión. Si se pidió crear la rama, lo hace ANTES de arrancar y solo con el árbol limpio: cambiar de
// rama con cambios sin guardar es justo lo que no hay que hacer a ciegas.
func (a *App) apiJiraOpen(w http.ResponseWriter, r *http.Request) {
	var in jiraOpenIn
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if !jira.KeyRe.MatchString(in.Key) {
		httpErr(w, errors.New("clave de tarjeta inválida"), http.StatusBadRequest)
		return
	}
	if !a.Jira.HasAccount(in.Account) {
		httpErr(w, errors.New("cuenta de Jira inexistente"), http.StatusBadRequest)
		return
	}
	if in.CreateBranch {
		ri := inspectRepo(in.Cwd)
		switch {
		case !ri.IsGit:
			httpErr(w, errors.New("la carpeta no es un repositorio git: no se puede crear la rama"), http.StatusBadRequest)
			return
		case ri.Dirty > 0:
			httpErr(w, errors.New("hay cambios sin guardar en la carpeta: guardalos o abrí sin crear la rama"), http.StatusBadRequest)
			return
		case !validRef(in.Branch):
			httpErr(w, errors.New("nombre de rama inválido"), http.StatusBadRequest)
			return
		}
		args := []string{"switch", "-c", in.Branch}
		if base := strings.TrimSpace(in.Base); base != "" {
			if !validRef(strings.TrimPrefix(base, "origin/")) {
				httpErr(w, errors.New("rama base inválida"), http.StatusBadRequest)
				return
			}
			args = append(args, base)
		}
		if _, err := gitx.Run(ri.Root, 30*time.Second, nil, args...); err != nil {
			httpErr(w, err, http.StatusBadRequest)
			return
		}
	}
	prompt := in.Prompt
	if r := []rune(prompt); len(r) > jiraFirstMax {
		prompt = string(r[:jiraFirstMax])
	}
	name := strings.TrimSpace(in.Name)
	if name == "" {
		name = in.Key
	}
	v, code, err := a.createSession(createIn{Workspace: in.Workspace, Profile: in.Profile, Cwd: in.Cwd, Kind: "claude", Name: name,
		First: prompt, Jira: &JiraLink{Account: in.Account, Key: in.Key}})
	if err != nil {
		httpErr(w, err, code)
		return
	}
	writeJSON(w, v)
}

// apiMobileJiraOpen es la versión del celular de apiJiraOpen: abre una sesión con la tarjeta vinculada y el primer mensaje
// que arma el servidor con el detalle que trae de Jira. Es más angosta a propósito: no crea ramas (un `git switch -c` en
// el repo de la PC lo decide quien está frente a ella) y no acepta un mensaje propio, así que lo único que llega del
// celular es qué tarjeta, en qué carpeta y con qué cuenta de Claude. Eso mismo ya se podía pedir con POST /api/sessions.
func (a *App) apiMobileJiraOpen(w http.ResponseWriter, r *http.Request) {
	var in jiraOpenIn
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if !jira.KeyRe.MatchString(in.Key) {
		httpErr(w, errors.New("clave de tarjeta inválida"), http.StatusBadRequest)
		return
	}
	ctx, cancel := context.WithTimeout(r.Context(), jira.Timeout)
	defer cancel()
	d, err := a.Jira.CardDetail(ctx, in.Account, in.Key)
	if err != nil {
		if errors.Is(err, jira.ErrNoAccount) {
			httpErr(w, err, http.StatusBadRequest)
			return
		}
		jiraUpstreamFail(w, err)
		return
	}
	prompt := []rune(d.FirstMessage(idioma.Pedido(r)))
	if len(prompt) > jiraFirstMax {
		prompt = prompt[:jiraFirstMax]
	}
	name := strings.TrimSpace(in.Name)
	if name == "" {
		name = in.Key
	}
	v, code, err := a.createSession(createIn{Workspace: in.Workspace, Profile: in.Profile, Cwd: in.Cwd, Kind: "claude", Name: name,
		First: string(prompt), Jira: &JiraLink{Account: in.Account, Key: in.Key}})
	if err != nil {
		httpErr(w, err, code)
		return
	}
	writeJSON(w, v)
}

// mobileJiraCard es lo que el celular puede leer de una tarjeta: el texto y los datos para entenderla. No lleva el id de
// la persona asignada, la rama ni el primer mensaje sugerido: eso es de quien abre la sesión o escribe en Jira.
type mobileJiraCard struct {
	Key         string   `json:"key"`
	Summary     string   `json:"summary"`
	Status      string   `json:"status"`
	Priority    string   `json:"priority,omitempty"`
	Type        string   `json:"type,omitempty"`
	Project     string   `json:"project"`
	ProjectName string   `json:"projectName,omitempty"`
	Assignee    string   `json:"assignee,omitempty"`
	Labels      []string `json:"labels,omitempty"`
	Description string   `json:"description"`
}

// apiMobileJiraIssue es solo lectura: devuelve el contenido de una tarjeta para verla en el celular, sin salir a una URL.
// No cambia estado ni asigna: esas escrituras siguen cerradas a remoto.
func (a *App) apiMobileJiraIssue(w http.ResponseWriter, r *http.Request) {
	acc, key := r.URL.Query().Get("account"), r.URL.Query().Get("key")
	if !jira.KeyRe.MatchString(key) {
		httpErr(w, errors.New("clave de tarjeta inválida"), http.StatusBadRequest)
		return
	}
	ctx, cancel := context.WithTimeout(r.Context(), jira.Timeout)
	defer cancel()
	d, err := a.Jira.CardDetail(ctx, acc, key)
	if err != nil {
		if errors.Is(err, jira.ErrNoAccount) {
			httpErr(w, err, http.StatusBadRequest)
			return
		}
		jiraUpstreamFail(w, err)
		return
	}
	writeJSON(w, mobileJiraCard{Key: d.Key, Summary: d.Summary, Status: d.Status, Priority: d.Priority, Type: d.Type, Project: d.Project,
		ProjectName: d.ProjectName, Assignee: d.Assignee, Labels: d.Labels, Description: d.Description})
}

// apiJiraLink vincula una sesión ya abierta con una tarjeta (PUT) o la desvincula (DELETE).
func (a *App) apiJiraLink(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	if r.Method == http.MethodDelete {
		s.mu.Lock()
		s.Jira = nil
		s.mu.Unlock()
	} else {
		var in JiraLink
		if err := readJSON(r, &in); err != nil {
			httpErr(w, err, http.StatusBadRequest)
			return
		}
		if !a.Jira.HasAccount(in.Account) || !jira.KeyRe.MatchString(in.Key) {
			httpErr(w, errors.New("cuenta o tarjeta inválida"), http.StatusBadRequest)
			return
		}
		s.mu.Lock()
		s.Jira = &in
		s.mu.Unlock()
	}
	a.State.save()
	a.Hub.Changed()
	w.WriteHeader(http.StatusNoContent)
}
