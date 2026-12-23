package app

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

// Las acciones sobre PRs rechazan lo inválido antes de llamar a gh: ningún pedido mal formado llega a GitHub.
func TestAccionesDePRsRechazanLoInvalido(t *testing.T) {
	a, _ := testApp(t)
	mux := http.NewServeMux()
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/review", a.apiPRReview)
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/merge", a.apiPRMerge)
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/agent", a.apiPRAgent)
	mux.HandleFunc("POST /api/prs/{owner}/{repo}/{n}/send", a.apiPRSend)
	for _, c := range []struct {
		path, body string
		want       int
	}{
		{"/api/prs/org/api/7/review", `{"event":"comment","body":""}`, 400},
		{"/api/prs/org/api/7/review", `{"event":"dismiss","body":"x"}`, 400},
		{"/api/prs/org/api/x/review", `{"event":"approve"}`, 400},
		{"/api/prs/org/api%20--web/7/review", `{"event":"approve"}`, 400},
		{"/api/prs/-org/api/7/merge", `{"method":"merge"}`, 400},
		{"/api/prs/org/api/7/merge", `{"method":"--admin"}`, 400},
		{"/api/prs/org/api/7/agent", `{"cwd":"/","prompt":"  "}`, 400},
		{"/api/prs/org/api/0/agent", `{"cwd":"/","prompt":"revisá"}`, 400},
		{"/api/prs/org/api/7/send", `{"session":"nope","text":"revisá"}`, 404},
		{"/api/prs/org/api/7/send", `{"session":"nope","text":""}`, 400},
	} {
		w := httptest.NewRecorder()
		mux.ServeHTTP(w, httptest.NewRequest("POST", c.path, strings.NewReader(c.body)))
		if w.Code != c.want {
			t.Errorf("%s %s: %d %s", c.path, c.body, w.Code, w.Body)
		}
	}
}
