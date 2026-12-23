package app

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync/atomic"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/hub"
	"github.com/luchoespejo/claude-manager/internal/jira"
)

// testJiraApp arma una App con un Jira que acepta sitios de prueba (http y 127.0.0.1) y sus archivos en carpetas temporales.
func testJiraApp(t *testing.T) *App {
	t.Helper()
	t.Setenv("CPM3_JIRA", t.TempDir())
	rt := t.TempDir()
	return &App{Runtime: rt, Hub: hub.New(), Jira: jira.New(rt, jira.Deps{AllowAnySite: true})}
}

// jiraTokenPath es donde el servicio guarda el token de una cuenta: <CPM3_JIRA>/<id>.env.
func jiraTokenPath(t *testing.T, id string) string {
	return filepath.Join(os.Getenv("CPM3_JIRA"), id+".env")
}

// fakeJira imita lo mínimo de la API de Jira Cloud. Exige correo + token por autenticación básica.
func fakeJira(t *testing.T, searches *atomic.Int32) *httptest.Server {
	t.Helper()
	return httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		u, p, ok := r.BasicAuth()
		if !ok || u != "ana@mail.com" || p != "tok-secreto" {
			http.Error(w, "no", 401)
			return
		}
		switch r.URL.Path {
		case "/rest/api/3/myself":
			w.Write([]byte(`{"displayName":"Ana"}`))
		case "/rest/api/3/project/search":
			w.Write([]byte(`{"total":14}`))
		case "/rest/api/3/search/jql":
			searches.Add(1)
			if !strings.Contains(r.URL.Query().Get("jql"), "assignee = currentUser()") {
				http.Error(w, "jql", 400)
				return
			}
			w.Write([]byte(`{"issues":[
			 {"key":"PROY-1","fields":{"summary":"Vieja","status":{"name":"Por hacer","statusCategory":{"key":"new"}},"priority":{"name":"Alta"},"issuetype":{"name":"Bug"},"project":{"key":"WEB","name":"Sitio web"},"updated":"2026-10-20T10:00:00.000-0300"}},
			 {"key":"PROY-2","fields":{"summary":"Nueva","status":{"name":"En QA","statusCategory":{"key":"indeterminate"}},"project":{"key":"WEB","name":"Sitio web"},"updated":"2026-10-22T10:00:00.000-0300"}},
			 {"key":"PROY-3","fields":{"summary":"Lista","status":{"name":"Listo","statusCategory":{"key":"done"}},"project":{"key":"WEB","name":"Sitio web"},"updated":"2026-10-21T10:00:00.000-0300","resolutiondate":"2026-10-21T09:00:00.000-0300"}}]}`))
		default:
			http.NotFound(w, r)
		}
	}))
}

func TestJiraAccountsKeepTokenOutOfEverything(t *testing.T) {
	srv := fakeJira(t, new(atomic.Int32))
	defer srv.Close()
	a := testJiraApp(t)

	w := call(a.apiJiraCreate, "POST", `{"name":"Acme","site":"`+srv.URL+`","email":"ana@mail.com","token":"tok-secreto"}`)
	if w.Code != 200 || strings.Contains(w.Body.String(), "tok-secreto") {
		t.Fatalf("crear: %d %s", w.Code, w.Body)
	}
	var v jira.AccountView
	json.Unmarshal(w.Body.Bytes(), &v)
	if !v.HasToken || v.Color != "#7aa2f7" {
		t.Errorf("vista: %+v", v)
	}
	// El token está en su archivo, con permisos 600, y no en jira.json ni en la lista.
	fi, err := os.Stat(jiraTokenPath(t, v.ID))
	if err != nil {
		t.Errorf("archivo del token: %v", err)
	} else if runtime.GOOS != "windows" && fi.Mode().Perm() != 0o600 { // Windows no tiene modos Unix: lo protege la ACL del perfil
		t.Errorf("archivo del token: %v", fi.Mode().Perm())
	}
	if b, _ := os.ReadFile(a.Runtime + "/jira.json"); strings.Contains(string(b), "tok-secreto") {
		t.Error("el token no debe estar en jira.json")
	}
	if w := call(a.apiJiraAccounts, "GET", ""); strings.Contains(w.Body.String(), "tok-secreto") || !strings.Contains(w.Body.String(), `"hasToken":true`) {
		t.Errorf("lista: %s", w.Body)
	}

	// Cambiar solo el color conserva el token; borrar la cuenta borra el archivo.
	if w := call(a.apiJiraPatch, "PATCH", `{"color":"#ffb454"}`, "id", v.ID); w.Code != 200 || !strings.Contains(w.Body.String(), `"hasToken":true`) {
		t.Errorf("patch: %d %s", w.Code, w.Body)
	}
	if w := call(a.apiJiraDelete, "DELETE", "", "id", v.ID); w.Code != 204 {
		t.Errorf("borrar: %d", w.Code)
	}
	if _, err := os.Stat(jiraTokenPath(t, v.ID)); err == nil {
		t.Error("el archivo del token debía borrarse")
	}
}

func TestJiraRejectsBadInput(t *testing.T) {
	a := testJiraApp(t)
	a.Jira = jira.New(a.Runtime, jira.Deps{}) // sin AllowAnySite: solo sitios de Atlassian por https
	bad := []string{
		`{"name":"","site":"https://x.atlassian.net","email":"a@b.c","token":"t"}`,
		`{"name":"X","site":"https://evil.example.com","email":"a@b.c","token":"t"}`,
		`{"name":"X","site":"http://x.atlassian.net","email":"a@b.c","token":"t"}`,
		`{"name":"X","site":"https://x.atlassian.net.evil.com","email":"a@b.c","token":"t"}`,
		`{"name":"X","site":"https://x.atlassian.net","email":"sin-arroba","token":"t"}`,
		`{"name":"X","site":"https://x.atlassian.net","email":"a@b.c","token":""}`,
		`{"name":"X","color":"rojo","site":"https://x.atlassian.net","email":"a@b.c","token":"t"}`,
	}
	for _, b := range bad {
		if w := call(a.apiJiraCreate, "POST", b); w.Code != 400 {
			t.Errorf("debía rechazar %s, dio %d", b, w.Code)
		}
	}
	// Sin esquema se asume https; es válido.
	if w := call(a.apiJiraCreate, "POST", `{"name":"X","site":"x.atlassian.net","email":"a@b.c","token":"t"}`); w.Code != 200 {
		t.Errorf("sitio sin https: %d %s", w.Code, w.Body)
	}
}

func TestJiraTestConnection(t *testing.T) {
	srv := fakeJira(t, new(atomic.Int32))
	defer srv.Close()
	a := testJiraApp(t)

	var c jira.Check
	w := call(a.apiJiraTest, "POST", `{"site":"`+srv.URL+`","email":"ana@mail.com","token":"tok-secreto"}`)
	json.Unmarshal(w.Body.Bytes(), &c)
	if !c.OK || c.User != "Ana" || c.Projects != 14 {
		t.Errorf("conexión buena: %+v", c)
	}
	w = call(a.apiJiraTest, "POST", `{"site":"`+srv.URL+`","email":"ana@mail.com","token":"malo"}`)
	c = jira.Check{}
	json.Unmarshal(w.Body.Bytes(), &c)
	if c.OK || !strings.Contains(c.Error, "token inválido") || strings.Contains(w.Body.String(), "malo") {
		t.Errorf("token malo: %+v", c)
	}
}

func TestJiraIssuesMapAndCache(t *testing.T) {
	var searches atomic.Int32
	srv := fakeJira(t, &searches)
	defer srv.Close()
	a := testJiraApp(t)
	w := call(a.apiJiraCreate, "POST", `{"name":"Acme","site":"`+srv.URL+`","email":"ana@mail.com","token":"tok-secreto"}`)
	var v jira.AccountView
	json.Unmarshal(w.Body.Bytes(), &v)

	get := func(q string) jira.IssuesResp {
		r := httptest.NewRequest("GET", "/x"+q, nil)
		r.SetPathValue("id", v.ID)
		rec := httptest.NewRecorder()
		a.apiJiraIssues(rec, r)
		var out jira.IssuesResp
		json.Unmarshal(rec.Body.Bytes(), &out)
		return out
	}
	res := get("")
	if res.Error != "" || len(res.Issues) != 3 {
		t.Fatalf("tarjetas: %+v", res)
	}
	if res.Issues[0].Key != "PROY-2" { // la más reciente primero
		t.Errorf("orden: %s", res.Issues[0].Key)
	}
	cat := map[string]string{}
	for _, it := range res.Issues {
		cat[it.Key] = it.Category
	}
	if cat["PROY-1"] != "todo" || cat["PROY-2"] != "doing" || cat["PROY-3"] != "done" {
		t.Errorf("categorías: %v", cat)
	}
	if res.Issues[2].URL != srv.URL+"/browse/PROY-1" && res.Issues[1].URL != srv.URL+"/browse/PROY-1" && res.Issues[0].URL != srv.URL+"/browse/PROY-1" {
		t.Error("falta el link a la tarjeta")
	}
	get("")
	if searches.Load() != 1 {
		t.Errorf("la segunda lectura debía salir del caché, hubo %d consultas", searches.Load())
	}
	get("?refresh=1")
	if searches.Load() != 2 {
		t.Errorf("refresh debía consultar de nuevo, hubo %d", searches.Load())
	}
}

func TestJiraProbeListsProjectsWithMyCards(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/rest/api/3/myself":
			w.Write([]byte(`{"displayName":"Ana"}`))
		case "/rest/api/3/project/search":
			w.Write([]byte(`{"isLast":true,"values":[{"key":"CAM","name":"Campañas"},{"key":"APP","name":"Tienda"},{"key":"OPS","name":"Operaciones"}]}`))
		case "/rest/api/3/search/jql":
			w.Write([]byte(`{"issues":[{"key":"PROY-1","fields":{"project":{"key":"APP"}}},{"key":"PROY-2","fields":{"project":{"key":"APP"}}},{"key":"OPS-1","fields":{"project":{"key":"OPS"}}}]}`))
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	a := testJiraApp(t)
	w := call(a.apiJiraProbe, "POST", `{"site":"`+srv.URL+`","email":"l@m.c","token":"t"}`)
	var p jira.Probe
	json.Unmarshal(w.Body.Bytes(), &p)
	if !p.OK || p.User != "Ana" || len(p.List) != 3 {
		t.Fatalf("probe: %s", w.Body)
	}
	// Los que tienen tarjetas tuyas van primero, con su cuenta; después los demás por clave.
	if p.List[0].Key != "APP" || p.List[0].Mine != 2 || p.List[1].Key != "OPS" || p.List[1].Mine != 1 || p.List[2].Key != "CAM" {
		t.Errorf("orden o cuentas: %+v", p.List)
	}
	if strings.Contains(w.Body.String(), `"t"`) {
		t.Error("el token no debe volver en la respuesta")
	}
	// Sin credenciales no se consulta nada.
	w = call(a.apiJiraProbe, "POST", `{"site":"`+srv.URL+`","email":"","token":""}`)
	if !strings.Contains(w.Body.String(), "faltan el correo o el token") {
		t.Errorf("sin datos: %s", w.Body)
	}
	// El alta puede traer los proyectos ocultos de entrada.
	w = call(a.apiJiraCreate, "POST", `{"name":"S","site":"`+srv.URL+`","email":"l@m.c","token":"t","hidden":["CAM","ops"]}`)
	if w.Code != 200 || !strings.Contains(w.Body.String(), `"hidden":["CAM","OPS"]`) {
		t.Errorf("alta con ocultos: %d %s", w.Code, w.Body)
	}
}

// fakeJiraFull suma lo que usa el detalle y las dos escrituras.
func fakeJiraFull(t *testing.T, writes *[]string) *httptest.Server {
	t.Helper()
	return httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if u, p, _ := r.BasicAuth(); u != "ana@mail.com" || p != "tok-secreto" {
			http.Error(w, "no", 401)
			return
		}
		switch {
		case r.URL.Path == "/rest/api/3/issue/PROY-7" && r.Method == "GET":
			w.Write([]byte(`{"key":"PROY-7","fields":{"summary":"Mensaje claro","description":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Detalle"}]}]},"status":{"name":"Por hacer","statusCategory":{"key":"new"}},"priority":{"name":"Alta"},"issuetype":{"name":"Bug"},"project":{"key":"WEB","name":"Sitio web"},"assignee":{"accountId":"acc-1","displayName":"Ana"},"labels":["front"],"updated":"2026-10-22T10:00:00.000-0300"}}`))
		case r.URL.Path == "/rest/api/3/issue/PROY-7/transitions" && r.Method == "GET":
			w.Write([]byte(`{"transitions":[{"id":"21","name":"Iniciar","to":{"name":"En curso","statusCategory":{"key":"indeterminate"}}}]}`))
		case r.URL.Path == "/rest/api/3/issue/PROY-7/transitions" && r.Method == "POST":
			b := make([]byte, 200)
			n, _ := r.Body.Read(b)
			*writes = append(*writes, "T "+string(b[:n]))
			w.WriteHeader(204)
		case r.URL.Path == "/rest/api/3/issue/PROY-7/assignee" && r.Method == "PUT":
			b := make([]byte, 200)
			n, _ := r.Body.Read(b)
			*writes = append(*writes, "A "+string(b[:n]))
			w.WriteHeader(204)
		case r.URL.Path == "/rest/api/3/user/assignable/search":
			w.Write([]byte(`[{"accountId":"acc-2","displayName":"Ana","active":true},{"accountId":"acc-3","displayName":"Baja","active":false}]`))
		default:
			http.NotFound(w, r)
		}
	}))
}

func TestJiraDetailAndWritesNeedConfirmation(t *testing.T) {
	var writes []string
	srv := fakeJiraFull(t, &writes)
	defer srv.Close()
	a := testJiraApp(t)
	w := call(a.apiJiraCreate, "POST", `{"name":"Acme","site":"`+srv.URL+`","email":"ana@mail.com","token":"tok-secreto"}`)
	var v jira.AccountView
	json.Unmarshal(w.Body.Bytes(), &v)

	w = call(a.apiJiraIssue, "GET", "", "id", v.ID, "key", "PROY-7")
	var d jira.Detail
	json.Unmarshal(w.Body.Bytes(), &d)
	if w.Code != 200 || d.Description != "Detalle" || d.Assignee != "Ana" || d.Branch != "fix/PROY-7-mensaje-claro" || !strings.Contains(d.Prompt, "fix/PROY-7-mensaje-claro") {
		t.Fatalf("detalle: %d %+v", w.Code, d)
	}
	if w := call(a.apiJiraIssue, "GET", "", "id", v.ID, "key", "../x"); w.Code != 400 {
		t.Errorf("clave inválida debía dar 400, dio %d", w.Code)
	}
	w = call(a.apiJiraTransitions, "GET", "", "id", v.ID, "key", "PROY-7")
	if !strings.Contains(w.Body.String(), `"id":"21"`) || !strings.Contains(w.Body.String(), `"category":"doing"`) {
		t.Errorf("transiciones: %s", w.Body)
	}
	// Sin «confirm» no se escribe nada en Jira.
	if w := call(a.apiJiraTransition, "POST", `{"transition":"21"}`, "id", v.ID, "key", "PROY-7"); w.Code != 400 || len(writes) != 0 {
		t.Errorf("sin confirmar: %d, escrituras %v", w.Code, writes)
	}
	if w := call(a.apiJiraTransition, "POST", `{"transition":"21; drop","confirm":true}`, "id", v.ID, "key", "PROY-7"); w.Code != 400 {
		t.Errorf("transición inválida: %d", w.Code)
	}
	if w := call(a.apiJiraTransition, "POST", `{"transition":"21","confirm":true}`, "id", v.ID, "key", "PROY-7"); w.Code != 204 || len(writes) != 1 || !strings.Contains(writes[0], `"id":"21"`) {
		t.Errorf("transición: %d %v", w.Code, writes)
	}
	w = call(a.apiJiraAssignees, "GET", "", "id", v.ID, "key", "PROY-7")
	if !strings.Contains(w.Body.String(), "Ana") || strings.Contains(w.Body.String(), "Baja") {
		t.Errorf("asignables (solo activos): %s", w.Body)
	}
	if w := call(a.apiJiraAssign, "POST", `{"accountId":"acc-2"}`, "id", v.ID, "key", "PROY-7"); w.Code != 400 {
		t.Errorf("reasignar sin confirmar: %d", w.Code)
	}
	if w := call(a.apiJiraAssign, "POST", `{"accountId":"acc-2","confirm":true}`, "id", v.ID, "key", "PROY-7"); w.Code != 204 || len(writes) != 2 || !strings.Contains(writes[1], "acc-2") {
		t.Errorf("reasignar: %d %v", w.Code, writes)
	}
}

// Un sprint de 14 días con 8 tarjetas: una cancelada, una subtarea, una sin dueño y una en curso quieta hace días.
func fakeSprintIssues() string {
	sp := `[{"id":7,"name":"Sprint 7","state":"active","startDate":"2026-10-12T09:00:00.000Z","endDate":"2026-10-26T09:00:00.000Z","goal":"Piloto"},{"id":6,"name":"Sprint 6","state":"closed"}]`
	it := func(key, summary, status, cat, who, typ string, sub bool, upd, res string, pts string) string {
		as := "null"
		if who != "" {
			as = `{"displayName":"` + who + `"}`
		}
		r := "null"
		if res != "" {
			r = `"` + res + `"`
		}
		return `{"key":"` + key + `","fields":{"summary":"` + summary + `","status":{"name":"` + status + `","statusCategory":{"key":"` + cat + `"}},"issuetype":{"name":"` + typ + `","subtask":` + map[bool]string{true: "true", false: "false"}[sub] +
			`},"assignee":` + as + `,"updated":"` + upd + `","resolutiondate":` + r + `,"customfield_10020":` + sp + `,"customfield_10016":` + pts + `}}`
	}
	return `{"issues":[` + strings.Join([]string{
		it("PROY-1", "CLI-01 · Totales", "Finalizada", "done", "ana", "Tarea", false, "2026-10-14T10:00:00.000-0300", "2026-10-14T10:00:00.000-0300", "3"),
		it("PROY-2", "CLI-02 · Saldos", "Finalizada", "done", "Ana", "Tarea", false, "2026-10-20T10:00:00.000-0300", "2026-10-20T10:00:00.000-0300", "null"),
		it("PROY-3", "CLI-03 · Cuenta", "En curso", "indeterminate", "ana", "Tarea", false, "2026-10-16T10:00:00.000-0300", "", "5"),
		it("PROY-4", "CIR-01 · Router", "En curso", "indeterminate", "Ana", "Tarea", false, "2026-10-22T10:00:00.000-0300", "", "null"),
		it("PROY-5", "CIR-02 · Control", "Por hacer", "new", "", "Tarea", false, "2026-10-12T10:00:00.000-0300", "", "null"),
		it("PROY-6", "Suelta sin módulo", "Por hacer", "new", "Ana", "Tarea", false, "2026-10-12T10:00:00.000-0300", "", "null"),
		it("PROY-7", "CLI-04 · Cancelada", "Cancelado", "done", "ana", "Tarea", false, "2026-10-15T10:00:00.000-0300", "2026-10-15T10:00:00.000-0300", "null"),
		it("PROY-8", "CLI-05 · Subtarea", "Finalizada", "done", "ana", "Subtarea", true, "2026-10-21T10:00:00.000-0300", "2026-10-21T10:00:00.000-0300", "null"),
	}, ",") + `]}`
}

func TestApiJiraSprints(t *testing.T) {
	var pedidos []string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if u, p, _ := r.BasicAuth(); u != "ana@mail.com" || p != "tok-secreto" {
			http.Error(w, "no", 401)
			return
		}
		pedidos = append(pedidos, r.URL.Path+"?"+r.URL.RawQuery)
		switch r.URL.Path {
		case "/rest/api/3/field":
			w.Write([]byte(`[{"id":"summary","name":"Summary","schema":{}},{"id":"customfield_10020","name":"Sprint","schema":{"custom":"com.pyxis.greenhopper.jira:gh-sprint"}},{"id":"customfield_10016","name":"Story point estimate","schema":{}}]`))
		case "/rest/api/3/search/jql":
			w.Write([]byte(fakeSprintIssues()))
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	a := testJiraApp(t)
	w := call(a.apiJiraCreate, "POST", `{"name":"Acme","site":"`+srv.URL+`","email":"ana@mail.com","token":"tok-secreto"}`)
	var acc jira.AccountView
	json.Unmarshal(w.Body.Bytes(), &acc)

	w = call(a.apiJiraSprints, "GET", "", "id", acc.ID)
	var vs []jira.SprintView
	if err := json.Unmarshal(w.Body.Bytes(), &vs); err != nil || w.Code != 200 || len(vs) != 1 {
		t.Fatalf("sprints: %d %s", w.Code, w.Body)
	}
	s := vs[0]
	if s.Sprint.Name != "Sprint 7" || s.Sprint.Goal != "Piloto" || s.Total != 7 || s.Counts.Cancelled != 1 || s.Points.Total != 8 {
		t.Errorf("vista: %+v", s)
	}
	if !strings.Contains(strings.Join(pedidos, " "), "openSprints") {
		t.Errorf("la consulta debía pedir los sprints abiertos: %v", pedidos)
	}
	// El token no viaja en la respuesta.
	if strings.Contains(w.Body.String(), "tok-secreto") {
		t.Error("la respuesta no puede llevar el token")
	}
	// Segundo pedido: sale del recuerdo de un minuto, sin volver a Jira.
	n := len(pedidos)
	call(a.apiJiraSprints, "GET", "", "id", acc.ID)
	if len(pedidos) != n {
		t.Errorf("debía usar el recuerdo: %d pedidos más", len(pedidos)-n)
	}
	if w := call(a.apiMobileJiraSprints, "GET", "", "account", "no-existe"); w.Code == 200 {
		t.Errorf("cuenta inexistente no puede dar 200")
	}
}
