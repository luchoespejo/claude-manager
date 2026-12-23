package app

import (
	"errors"
	"net/http"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/jira"
)

// Handlers HTTP de Jira: leen el pedido, llaman a una operación de jira.Service y traducen el resultado a un código. La
// lógica (validar, guardar, hablar con Jira) vive en internal/jira; acá solo está el transporte.

func (a *App) registerJiraRoutes(mux *http.ServeMux) {
	mux.HandleFunc("GET /api/jira/accounts", a.apiJiraAccounts)
	mux.HandleFunc("POST /api/jira/accounts", a.apiJiraCreate)
	mux.HandleFunc("PATCH /api/jira/accounts/{id}", a.apiJiraPatch)
	mux.HandleFunc("DELETE /api/jira/accounts/{id}", a.apiJiraDelete)
	mux.HandleFunc("POST /api/jira/test", a.apiJiraTest)
	mux.HandleFunc("POST /api/jira/projects", a.apiJiraProbe)
	mux.HandleFunc("POST /api/jira/accounts/{id}/test", a.apiJiraTest)
	mux.HandleFunc("GET /api/jira/accounts/{id}/issues", a.apiJiraIssues)
	mux.HandleFunc("GET /api/jira/accounts/{id}/search", a.apiJiraSearch)
	mux.HandleFunc("GET /api/jira/accounts/{id}/projects", a.apiJiraProjects)
	mux.HandleFunc("GET /api/jira/accounts/{id}/issues/{key}", a.apiJiraIssue)
	mux.HandleFunc("GET /api/jira/accounts/{id}/issues/{key}/transitions", a.apiJiraTransitions)
	mux.HandleFunc("POST /api/jira/accounts/{id}/issues/{key}/transition", a.apiJiraTransition)
	mux.HandleFunc("GET /api/jira/accounts/{id}/issues/{key}/assignees", a.apiJiraAssignees)
	mux.HandleFunc("POST /api/jira/accounts/{id}/issues/{key}/assign", a.apiJiraAssign)
	mux.HandleFunc("GET /api/jira/events", a.apiJiraEvents)
	mux.HandleFunc("POST /api/jira/events/seen", a.apiJiraSeen)
	mux.HandleFunc("GET /api/m/jira/cards", a.apiMobileJiraCards)
	mux.HandleFunc("GET /api/m/jira/events", a.apiJiraEvents)
	mux.HandleFunc("POST /api/m/jira/seen", a.apiJiraSeen)
	mux.HandleFunc("GET /api/m/jira/sprints", a.apiMobileJiraSprints)
	mux.HandleFunc("GET /api/jira/accounts/{id}/sprints", a.apiJiraSprints)
}

// jiraFail responde un error propio de una operación (datos inválidos, cuenta inexistente, falla al guardar) con su código.
// Es el único lugar que sabe qué error de jira.Service es un 400, un 404 o un 500.
func jiraFail(w http.ResponseWriter, err error) {
	var in *jira.InputError
	code := http.StatusInternalServerError
	switch {
	case errors.Is(err, jira.ErrNotFound):
		code = http.StatusNotFound
	case errors.As(err, &in), errors.Is(err, jira.ErrNoToken):
		code = http.StatusBadRequest
	}
	httpErr(w, err, code)
}

// jiraUpstreamFail es para las operaciones que hablan con Jira: además de los errores propios, un error que viene de Jira es
// un 404 si Jira dijo que no existe y, en cualquier otro caso, un 502 (la falla no es de este servidor).
func jiraUpstreamFail(w http.ResponseWriter, err error) {
	var in *jira.InputError
	if errors.Is(err, jira.ErrNotFound) || errors.Is(err, jira.ErrNoToken) || errors.As(err, &in) {
		jiraFail(w, err)
		return
	}
	code := http.StatusBadGateway
	if jira.IsNotFoundUpstream(err) {
		code = http.StatusNotFound
	}
	httpErr(w, err, code)
}

func (a *App) apiJiraAccounts(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.Jira.Accounts())
}

func (a *App) apiJiraCreate(w http.ResponseWriter, r *http.Request) {
	var b jira.Body
	if err := readJSON(r, &b); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	v, err := a.Jira.CreateAccount(b)
	if err != nil {
		jiraFail(w, err)
		return
	}
	writeJSON(w, v)
}

func (a *App) apiJiraPatch(w http.ResponseWriter, r *http.Request) {
	var b jira.Body
	if err := readJSON(r, &b); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	v, err := a.Jira.UpdateAccount(r.PathValue("id"), b)
	if err != nil {
		jiraFail(w, err)
		return
	}
	writeJSON(w, v)
}

func (a *App) apiJiraDelete(w http.ResponseWriter, r *http.Request) {
	if err := a.Jira.DeleteAccount(r.PathValue("id")); err != nil {
		jiraFail(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

// apiJiraTest prueba la conexión. Con "id" usa la cuenta guardada; sin él, los datos del cuerpo (para probar antes de guardar).
func (a *App) apiJiraTest(w http.ResponseWriter, r *http.Request) {
	var b jira.Body
	if err := readJSON(r, &b); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	c, err := a.Jira.TestConnection(r.Context(), r.PathValue("id"), b)
	if err != nil {
		jiraFail(w, err)
		return
	}
	writeJSON(w, c)
}

// apiJiraProbe es el paso 1 del alta: prueba la conexión y trae los proyectos para elegir. No guarda nada.
func (a *App) apiJiraProbe(w http.ResponseWriter, r *http.Request) {
	var b jira.Body
	if err := readJSON(r, &b); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	writeJSON(w, a.Jira.ProbeConnection(r.Context(), b))
}

// apiJiraIssues devuelve las tarjetas de una cuenta. ?refresh=1 salta el caché.
func (a *App) apiJiraIssues(w http.ResponseWriter, r *http.Request) {
	res, err := a.Jira.AccountIssues(r.Context(), r.PathValue("id"), r.URL.Query().Get("refresh") == "1")
	if err != nil {
		jiraFail(w, err)
		return
	}
	writeJSON(w, res)
}

// apiJiraSearch es la lista con filtros: preset, texto (q), sprint=1 y, para el preset de sesiones, las claves separadas por coma.
func (a *App) apiJiraSearch(w http.ResponseWriter, r *http.Request) {
	q := r.URL.Query()
	f := jira.Filter{Preset: q.Get("preset"), Text: q.Get("q"), Sprint: q.Get("sprint") == "1"}
	if k := q.Get("keys"); k != "" {
		f.Keys = strings.Split(k, ",")
	}
	res, err := a.Jira.Search(r.Context(), r.PathValue("id"), f)
	if err != nil {
		jiraFail(w, err)
		return
	}
	writeJSON(w, res)
}

func (a *App) apiJiraProjects(w http.ResponseWriter, r *http.Request) {
	list, err := a.Jira.Projects(r.Context(), r.PathValue("id"))
	if err != nil {
		if errors.Is(err, jira.ErrNotFound) || errors.Is(err, jira.ErrNoToken) {
			jiraFail(w, err)
			return
		}
		httpErr(w, err, http.StatusBadGateway) // cualquier falla de Jira acá es «puerta de enlace», aun si Jira dijo 404
		return
	}
	writeJSON(w, list)
}

func (a *App) apiJiraEvents(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.Jira.Events())
}

// apiJiraSeen marca avisos como vistos: los de "ids" o todos con "all". No toca Jira: es solo el estado local.
func (a *App) apiJiraSeen(w http.ResponseWriter, r *http.Request) {
	var in struct {
		IDs []string `json:"ids"`
		All bool     `json:"all"`
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	a.Jira.MarkSeen(in.IDs, in.All)
	w.WriteHeader(http.StatusNoContent)
}

// apiMobileJiraCards: solo lectura, abierta al celular a propósito. Sin token ni correo de las cuentas.
func (a *App) apiMobileJiraCards(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.Jira.Boards())
}

func (a *App) writeJiraSprints(w http.ResponseWriter, r *http.Request, account string) {
	q := r.URL.Query()
	views, err := a.Jira.Sprints(r.Context(), account, q.Get("subtasks") != "0", q.Get("refresh") == "1")
	if err != nil {
		jiraUpstreamFail(w, err)
		return
	}
	writeJSON(w, views)
}

// apiJiraSprints: GET /api/jira/accounts/{id}/sprints?subtasks=0|1
func (a *App) apiJiraSprints(w http.ResponseWriter, r *http.Request) {
	a.writeJiraSprints(w, r, r.PathValue("id"))
}

// apiMobileJiraSprints: lo mismo para el celular, solo lectura. GET /api/m/jira/sprints?account=…&subtasks=0|1
func (a *App) apiMobileJiraSprints(w http.ResponseWriter, r *http.Request) {
	a.writeJiraSprints(w, r, r.URL.Query().Get("account"))
}

func (a *App) apiJiraIssue(w http.ResponseWriter, r *http.Request) {
	d, err := a.Jira.Issue(r.Context(), r.PathValue("id"), r.PathValue("key"))
	if err != nil {
		jiraUpstreamFail(w, err)
		return
	}
	writeJSON(w, d)
}

func (a *App) apiJiraTransitions(w http.ResponseWriter, r *http.Request) {
	out, err := a.Jira.Transitions(r.Context(), r.PathValue("id"), r.PathValue("key"))
	if err != nil {
		jiraUpstreamFail(w, err)
		return
	}
	writeJSON(w, out)
}

func (a *App) apiJiraTransition(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Transition string `json:"transition"`
		Confirm    bool   `json:"confirm"`
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if err := a.Jira.MoveIssue(r.Context(), r.PathValue("id"), r.PathValue("key"), in.Transition, in.Confirm); err != nil {
		jiraUpstreamFail(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiJiraAssignees(w http.ResponseWriter, r *http.Request) {
	out, err := a.Jira.Assignees(r.Context(), r.PathValue("id"), r.PathValue("key"), r.URL.Query().Get("q"))
	if err != nil {
		jiraUpstreamFail(w, err)
		return
	}
	writeJSON(w, out)
}

func (a *App) apiJiraAssign(w http.ResponseWriter, r *http.Request) {
	var in struct {
		AccountID string `json:"accountId"`
		Confirm   bool   `json:"confirm"`
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if err := a.Jira.AssignIssue(r.Context(), r.PathValue("id"), r.PathValue("key"), in.AccountID, in.Confirm); err != nil {
		jiraUpstreamFail(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}
