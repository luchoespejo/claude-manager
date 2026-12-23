package jira

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
)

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

// testJira devuelve el servicio dos veces: los tests viejos lo llamaban «a» (App) y «j» (Jira) y así siguen leyéndose.
func testJira(t *testing.T) (*Service, *Service) {
	t.Helper()
	dir := t.TempDir()
	t.Setenv("CPM3_JIRA", dir)
	j := New(t.TempDir(), Deps{})
	j.anySite = true
	return j, j
}

func TestJiraHiddenProjects(t *testing.T) {
	var jqls []string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/rest/api/3/search/jql":
			jqls = append(jqls, r.URL.Query().Get("jql"))
			w.Write([]byte(`{"issues":[]}`))
		case "/rest/api/3/project/search":
			w.Write([]byte(`{"isLast":true,"values":[{"key":"WEB","name":"Sitio web"},{"key":"OPS","name":"Operaciones"}]}`))
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	j, _ := testJira(t)
	tk := "t"
	v, err := j.CreateAccount(Body{Name: "S", Site: srv.URL, Email: "l@m.c", Token: &tk})
	if err != nil {
		t.Fatal(err)
	}
	patch := func(hidden []string) (AccountView, error) { return j.UpdateAccount(v.ID, Body{Hidden: &hidden}) }

	// Claves que no son de proyecto no pasan: van a una consulta JQL.
	for _, bad := range [][]string{{"IA) OR (1=1"}, {"ia x"}, {""}} {
		var in *InputError
		if _, err := patch(bad); !errors.As(err, &in) {
			t.Errorf("debía rechazar %q como dato inválido, dio %v", bad, err)
		}
	}
	// Cambiar el filtro descarta la foto: lo que deja de verse no debe salir como «te la sacaron».
	j.mu.Lock()
	j.snap[v.ID] = map[string]jiraSnap{"OPS-1": {Status: "x", Category: "todo"}}
	j.mu.Unlock()
	upd, err := patch([]string{"ops", "OPS", "WEB"})
	if err != nil || len(upd.Hidden) != 2 {
		t.Fatalf("patch: %v %+v", err, upd)
	}
	if _, ok := j.snap[v.ID]; ok {
		t.Error("la foto debía descartarse al cambiar el filtro")
	}
	if _, err := j.issues(context.Background(), j.accounts[0], "t"); err != nil {
		t.Fatal(err)
	}
	if len(jqls) != 1 || !strings.Contains(jqls[0], "project NOT IN (OPS,WEB)") {
		t.Errorf("jql: %v", jqls)
	}
	// El listado marca cuáles están ocultos.
	list, err := j.Projects(context.Background(), v.ID)
	if err != nil {
		t.Fatal(err)
	}
	var ops *Project
	for i := range list {
		if list[i].Key == "OPS" {
			ops = &list[i]
		}
	}
	if ops == nil || !ops.Hidden || ops.Name != "Operaciones" {
		t.Errorf("proyectos: %+v", list)
	}
	// Sin ocultos, la consulta no lleva la cláusula.
	patch([]string{})
	jqls = nil
	j.issues(context.Background(), j.accounts[0], "t")
	if strings.Contains(jqls[0], "NOT IN") {
		t.Errorf("no debía filtrar: %s", jqls[0])
	}
}

// Una cuenta solo se muestra en los workspaces que se le asignan: sin asignar ninguno no se ve en ninguno. Editar otra cosa no la pierde.
func TestJiraAccountWorkspaces(t *testing.T) {
	j, _ := testJira(t)
	tk := "t"
	v, err := j.CreateAccount(Body{Name: "S", Site: "https://s.atlassian.net", Email: "l@m.c", Token: &tk})
	if err != nil {
		t.Fatal(err)
	}
	if len(v.Workspaces) != 0 {
		t.Fatalf("una cuenta nueva no está en ningún workspace: %v", v.Workspaces)
	}
	ws := []string{"w2", "w1", "w2"}
	if v, err = j.UpdateAccount(v.ID, Body{Workspaces: &ws}); err != nil || len(v.Workspaces) != 2 || v.Workspaces[0] != "w1" {
		t.Fatalf("se guardan ordenados y sin repetir: %v %v", v.Workspaces, err)
	}
	if v, err = j.UpdateAccount(v.ID, Body{Color: "#112233"}); err != nil || len(v.Workspaces) != 2 {
		t.Fatalf("cambiar el color no toca los workspaces: %v %v", v.Workspaces, err)
	}
	for _, bad := range [][]string{{"../x"}, {"a b"}, {""}, {"w1;rm"}} {
		if _, err := j.UpdateAccount(v.ID, Body{Workspaces: &bad}); err == nil {
			t.Errorf("%q debía rechazarse", bad)
		}
	}
	none := []string{}
	if v, err = j.UpdateAccount(v.ID, Body{Workspaces: &none}); err != nil || len(v.Workspaces) != 0 {
		t.Fatalf("lista vacía la saca de todos: %v %v", v.Workspaces, err)
	}
}
