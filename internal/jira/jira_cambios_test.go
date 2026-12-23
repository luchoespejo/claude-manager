package jira

import (
	"context"
	"net/http"
	"net/http/httptest"
	"testing"
)

const jiraSearchConIDs = `{"issues":[
 {"id":"101","key":"WEB-1","fields":{"summary":"En pruebas","status":{"name":"En pruebas","statusCategory":{"key":"indeterminate"}},"project":{"key":"WEB","name":"WEB"},"updated":"2026-11-09T10:00:00.000-0300","statuscategorychangedate":"2026-10-01T10:00:00.000-0300"}},
 {"id":"102","key":"WEB-2","fields":{"summary":"Sin historial","status":{"name":"Por hacer","statusCategory":{"key":"new"}},"project":{"key":"WEB","name":"WEB"},"updated":"2026-11-09T10:00:00.000-0300","statuscategorychangedate":"2026-10-05T10:00:00.000-0300"}}]}`

// El último cambio de estado sale del historial; si una tarjeta no figura ahí queda la fecha de la categoría.
func TestIssuesTraenUltimoCambioDeEstado(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/rest/api/3/search/jql":
			w.Write([]byte(jiraSearchConIDs))
		case "/rest/api/3/changelog/bulkfetch":
			if r.Method != "POST" {
				http.Error(w, "método", 405)
				return
			}
			// Un cambio de estado viejo, otro más nuevo y uno de otro campo, que se ignora aunque sea el más reciente.
			w.Write([]byte(`{"issueChangeLogs":[{"issueId":"101","changeHistories":[
			 {"created":"2026-10-02T10:00:00.000-0300","items":[{"fieldId":"status"}]},
			 {"created":"2026-11-06T15:00:00.000-0300","items":[{"fieldId":"status"}]},
			 {"created":"2026-11-08T09:00:00.000-0300","items":[{"fieldId":"assignee"}]}]}]}`))
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	j, _ := testJira(t)
	got, err := j.issues(context.Background(), Account{Site: srv.URL, Email: "a@b.c"}, "t")
	if err != nil {
		t.Fatal(err)
	}
	if want := jiraTime("2026-11-06T15:00:00.000-0300"); got[0].StatusChanged != want {
		t.Errorf("WEB-1: quería el último cambio de estado %d, salió %d", want, got[0].StatusChanged)
	}
	if want := jiraTime("2026-10-05T10:00:00.000-0300"); got[1].StatusChanged != want {
		t.Errorf("WEB-2: sin historial tenía que quedar la fecha de la categoría %d, salió %d", want, got[1].StatusChanged)
	}
}

// Si Jira rechaza el pedido por lote, las tarjetas igual llegan, con la fecha de la categoría.
func TestIssuesSinHistorialSiJiraRechazaElLote(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/rest/api/3/search/jql" {
			w.Write([]byte(jiraSearchConIDs))
			return
		}
		http.Error(w, "no", 403)
	}))
	defer srv.Close()
	j, _ := testJira(t)
	got, err := j.issues(context.Background(), Account{Site: srv.URL, Email: "a@b.c"}, "t")
	if err != nil || len(got) != 2 {
		t.Fatalf("las tarjetas tenían que llegar igual: %v (%d)", err, len(got))
	}
	if want := jiraTime("2026-10-01T10:00:00.000-0300"); got[0].StatusChanged != want {
		t.Errorf("quería la fecha de la categoría %d, salió %d", want, got[0].StatusChanged)
	}
}
