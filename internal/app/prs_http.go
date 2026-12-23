package app

import (
	"errors"
	"net/http"
	"strconv"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/ghpr"
)

// Handlers de los PR del repo de la sesión. La consulta a gh y su caché viven en internal/ghpr; acá solo se resuelve
// la carpeta de la sesión y se traduce el resultado. La ruta no está en remoteAllowed: abrirla al celular es otra decisión.

// apiPRs lista los PR abiertos del repo de la sesión. Que no haya repo, remoto de GitHub o `gh` no es un fallo del servidor:
// la respuesta lo dice en "error" y el panel lo muestra.
func (a *App) apiPRs(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	writeJSON(w, a.PRs.Open(root, r.URL.Query().Get("refresh") == "1"))
}

// apiPR trae un PR: su descripción y el diff completo (cortado si es enorme).
func (a *App) apiPR(w http.ResponseWriter, r *http.Request) {
	_, root, ok := a.repoOf(w, r)
	if !ok {
		return
	}
	n, err := strconv.Atoi(r.PathValue("n"))
	if err != nil {
		n = 0 // no es un entero: el servicio lo rechaza como ErrBadNumber
	}
	d, err := a.PRs.Get(root, n)
	switch {
	case errors.Is(err, ghpr.ErrBadNumber):
		httpErr(w, err, http.StatusBadRequest)
	case err != nil:
		httpErr(w, err, http.StatusBadGateway)
	default:
		writeJSON(w, d)
	}
}

// apiPRInbox es la bandeja de la pestaña «Pull requests»: los PRs de todos los repos visibles, sin depender de la carpeta de
// una sesión. Lo oculto sale de Ajustes (prs). Como Jira, un error de gh viaja dentro de la respuesta y la vista lo muestra.
func (a *App) apiPRInbox(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.PRs.Inbox(a.Settings.Get().PRs, r.URL.Query().Get("refresh") == "1"))
}

// apiPRRepos lista los repos de un dueño para el selector de la bandeja. Solo la PC: elegir qué se ve es configuración.
func (a *App) apiPRRepos(w http.ResponseWriter, r *http.Request) {
	list, err := a.PRs.Repos(r.URL.Query().Get("owner"), r.URL.Query().Get("refresh") == "1")
	switch {
	case errors.Is(err, ghpr.ErrBadRepo):
		httpErr(w, err, http.StatusBadRequest)
	case err != nil:
		httpErr(w, err, http.StatusBadGateway)
	default:
		writeJSON(w, map[string]any{"repos": list})
	}
}

// apiPRInboxOne es el detalle de un PR de la bandeja: descripción y diff, por dueño/repo y número.
func (a *App) apiPRInboxOne(w http.ResponseWriter, r *http.Request) {
	n, err := strconv.Atoi(r.PathValue("n"))
	if err != nil {
		n = 0
	}
	d, err := a.PRs.GetRepo(r.PathValue("owner")+"/"+r.PathValue("repo"), n)
	switch {
	case errors.Is(err, ghpr.ErrBadNumber), errors.Is(err, ghpr.ErrBadRepo):
		httpErr(w, err, http.StatusBadRequest)
	case err != nil:
		httpErr(w, err, http.StatusBadGateway)
	default:
		writeJSON(w, d)
	}
}

// prTarget lee dueño/repo y número de la ruta. Si no son válidos, ghpr lo rechaza con su error tipificado.
func prTarget(r *http.Request) (string, int) {
	n, err := strconv.Atoi(r.PathValue("n"))
	if err != nil {
		n = 0
	}
	return r.PathValue("owner") + "/" + r.PathValue("repo"), n
}

// prWriteErr traduce el resultado de una acción: lo inválido es del pedido (400), lo que rechaza GitHub vuelve con su texto.
func prWriteErr(w http.ResponseWriter, err error) {
	switch {
	case errors.Is(err, ghpr.ErrBadRepo), errors.Is(err, ghpr.ErrBadNumber), errors.Is(err, ghpr.ErrBadEvent),
		errors.Is(err, ghpr.ErrNeedBody), errors.Is(err, ghpr.ErrBadMethod), errors.Is(err, ghpr.ErrLongBody):
		httpErr(w, err, http.StatusBadRequest)
	default:
		httpErr(w, err, http.StatusBadGateway)
	}
}

// apiPRReview deja una revisión: comentar, aprobar o pedir cambios. La interfaz la manda después de que la persona confirma
// el texto exacto. Solo desde la PC: no está en remoteAllowed.
func (a *App) apiPRReview(w http.ResponseWriter, r *http.Request) {
	var in struct{ Event, Body string }
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	repo, n := prTarget(r)
	if err := a.PRs.Review(repo, n, in.Event, in.Body); err != nil {
		prWriteErr(w, err)
		return
	}
	writeJSON(w, map[string]bool{"ok": true})
}

// apiPRMerge mergea el PR. Mismo criterio que apiPRReview: confirmación en la interfaz y solo desde la PC.
func (a *App) apiPRMerge(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Method       string
		DeleteBranch bool
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	repo, n := prTarget(r)
	if err := a.PRs.Merge(repo, n, in.Method, in.DeleteBranch); err != nil {
		prWriteErr(w, err)
		return
	}
	writeJSON(w, map[string]bool{"ok": true})
}

// prAgentMax: el rol del revisor (hasta 8000) más la línea del PR y la regla de no publicar.
const prAgentMax = 10000

// apiPRAgent abre una sesión de Claude que revisa el PR: el primer mensaje lo arma la interfaz con el revisor elegido (rol,
// skill y el link) y la persona lo puede editar antes, igual que al abrir una tarjeta de Jira. La sesión es una más: se ve,
// se le habla y se cierra como cualquier otra.
func (a *App) apiPRAgent(w http.ResponseWriter, r *http.Request) {
	var in struct{ Workspace, Profile, Cwd, Name, Model, Effort, Prompt string }
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	repo, n := prTarget(r)
	if !ghpr.ValidRepo(repo) || n <= 0 {
		httpErr(w, errors.New("PR inválido"), http.StatusBadRequest)
		return
	}
	prompt := strings.TrimSpace(in.Prompt)
	if prompt == "" {
		httpErr(w, errors.New("falta el primer mensaje"), http.StatusBadRequest)
		return
	}
	if p := []rune(prompt); len(p) > prAgentMax {
		prompt = string(p[:prAgentMax])
	}
	name := strings.TrimSpace(in.Name)
	if name == "" {
		name = "PR #" + strconv.Itoa(n) + " · " + r.PathValue("repo")
	}
	v, code, err := a.createSession(createIn{Workspace: in.Workspace, Profile: in.Profile, Cwd: in.Cwd, Kind: "claude", Name: name,
		Model: in.Model, Effort: in.Effort, First: prompt})
	if err != nil {
		httpErr(w, err, code)
		return
	}
	writeJSON(w, v)
}

// apiPRSend manda el pedido de revisión a una sesión de Claude que ya está abierta, como si la persona lo escribiera.
func (a *App) apiPRSend(w http.ResponseWriter, r *http.Request) {
	var in struct{ Session, Text string }
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	repo, n := prTarget(r)
	text := strings.TrimSpace(in.Text)
	switch {
	case !ghpr.ValidRepo(repo) || n <= 0:
		httpErr(w, errors.New("PR inválido"), http.StatusBadRequest)
		return
	case text == "" || len([]rune(text)) > prAgentMax:
		httpErr(w, errors.New("el mensaje está vacío o es demasiado largo"), http.StatusBadRequest)
		return
	}
	if code, err := a.sendToClaude(in.Session, text); err != nil {
		httpErr(w, err, code)
		return
	}
	writeJSON(w, map[string]bool{"ok": true})
}

// sendToClaude escribe text en una sesión de Claude que esté corriendo, como si la persona lo tipeara.
func (a *App) sendToClaude(id, text string) (int, error) {
	dst := a.State.session(id)
	if dst == nil {
		return http.StatusNotFound, errors.New("esa sesión no existe")
	}
	if v := dst.view(); v.Kind != "claude" || !v.Alive {
		return http.StatusBadRequest, errors.New("esa sesión no es un Claude que esté corriendo")
	}
	dst.sendText(text, false)
	return 0, nil
}
