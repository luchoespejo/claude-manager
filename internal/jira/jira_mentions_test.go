package jira

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

const adfConMencion = `{"type":"doc","content":[{"type":"paragraph","content":[{"type":"mention","attrs":{"id":"acc-yo","text":"@Ana"}},{"type":"text","text":" ¿podés mirar esto?"}]}]}`
const adfSinMencion = `{"type":"doc","content":[{"type":"paragraph","content":[{"type":"mention","attrs":{"id":"acc-otro","text":"@Ana"}},{"type":"text","text":" hola"}]}]}`

func TestAdfMentions(t *testing.T) {
	hit, txt := adfMentions(json.RawMessage(adfConMencion), "acc-yo")
	if !hit || txt != "@Ana ¿podés mirar esto?" {
		t.Errorf("con mención: %v %q", hit, txt)
	}
	if hit, _ := adfMentions(json.RawMessage(adfSinMencion), "acc-yo"); hit {
		t.Error("la mención a otra persona no es para mí")
	}
	if hit, _ := adfMentions(json.RawMessage(`no es json`), "acc-yo"); hit {
		t.Error("un cuerpo roto no puede dar mención")
	}
	if got := clipRunes(strings.Repeat("á", 200), 160); len([]rune(got)) != 161 {
		t.Errorf("el extracto se corta por letras, no por bytes: %d", len([]rune(got)))
	}
}

func TestMentions(t *testing.T) {
	now := time.Now()
	nuevo := now.Add(-2 * time.Minute).Format("2006-01-02T15:04:05.000-0700")
	viejo := now.Add(-2 * time.Hour).Format("2006-01-02T15:04:05.000-0700")
	var jql string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/rest/api/3/myself":
			w.Write([]byte(`{"accountId":"acc-yo","displayName":"Ana"}`))
		case "/rest/api/3/search/jql":
			jql = r.URL.Query().Get("jql")
			w.Write([]byte(`{"issues":[{"key":"PROY-5","fields":{"summary":"Algo","comment":{"comments":[
			 {"id":"1","created":"` + viejo + `","author":{"displayName":"Ana","accountId":"acc-ana"},"body":` + adfConMencion + `},
			 {"id":"2","created":"` + nuevo + `","author":{"displayName":"Ana","accountId":"acc-ana"},"body":` + adfConMencion + `},
			 {"id":"3","created":"` + nuevo + `","author":{"displayName":"Ana","accountId":"acc-ana"},"body":` + adfSinMencion + `},
			 {"id":"4","created":"` + nuevo + `","author":{"displayName":"Ana","accountId":"acc-yo"},"body":` + adfConMencion + `}]}}}]}`))
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	_, j := testJira(t)
	j.anySite = true
	acc := Account{ID: "x", Site: srv.URL, Email: "ana@mail.com", Hidden: []string{"ZZ"}}
	evs, err := j.mentions(context.Background(), acc, "tok", now.Add(-10*time.Minute), now)
	if err != nil {
		t.Fatal(err)
	}
	// Solo el comentario 2: el 1 es anterior a la marca, el 3 nombra a otra persona y el 4 lo escribí yo.
	if len(evs) != 1 || evs[0].Kind != "mention" || evs[0].From != "Ana" || !strings.HasSuffix(evs[0].URL, "/browse/PROY-5?focusedCommentId=2") {
		t.Fatalf("menciones: %+v", evs)
	}
	if !strings.Contains(jql, "NOT IN (ZZ)") || !strings.Contains(jql, "updated >= -") {
		t.Errorf("jql: %s", jql)
	}
}
