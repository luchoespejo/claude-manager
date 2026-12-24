package app

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/ghpr"
	"github.com/luchoespejo/claude-manager/internal/settings"
)

// El mensaje del revisor empieza con la skill (si no, Claude Code no la toma como comando) y siempre termina con la regla de
// no publicar sin confirmación.
func TestPrReviewPromptSkillPrimeroYRegla(t *testing.T) {
	p := ghpr.InboxPR{Repo: "org/api", Number: 7, Title: "Arreglo", URL: "https://github.com/org/api/pull/7", Author: "ana", Head: "fix/x", Base: "main"}
	got := prReviewPrompt(p, settings.PRReviewer{Name: "Senior", Skill: "/review-pr", Prompt: "Sos un revisor senior."}, false)
	if !strings.HasPrefix(got, "/review-pr https://github.com/org/api/pull/7\n\n") {
		t.Errorf("debía empezar con la skill y el link: %q", got)
	}
	for _, want := range []string{"Sos un revisor senior.", "org/api #7 · «Arreglo» (fix/x → main), de ana.", prSafeRule} {
		if !strings.Contains(got, want) {
			t.Errorf("falta %q en %q", want, got)
		}
	}
	if sin := prReviewPrompt(p, settings.PRReviewer{Name: "x"}, false); !strings.HasPrefix(sin, "Revisá el pull request https://") {
		t.Errorf("sin skill debía pedir la revisión en palabras: %q", sin)
	}
}

// Desde el celular solo se lanza un revisor sobre un PR que la PC ya trajo: lo demás se rechaza sin abrir ninguna sesión.
func TestPRsDelCelularRechazanLoInvalido(t *testing.T) {
	a, _ := testApp(t)
	mux := http.NewServeMux()
	mux.HandleFunc("POST /api/m/prs/{owner}/{repo}/{n}/agent", a.apiMobilePRAgent)
	mux.HandleFunc("POST /api/m/prs/{owner}/{repo}/{n}/send", a.apiMobilePRSend)
	for _, c := range []struct {
		path, body string
		want       int
	}{
		{"/api/m/prs/org/api/0/agent", `{"cwd":"/"}`, 400},
		{"/api/m/prs/-org/api/7/agent", `{"cwd":"/"}`, 400},
		{"/api/m/prs/org/api/7/agent", `{"cwd":"/"}`, 404}, // no está en la bandeja
		{"/api/m/prs/org/api/7/send", `{"session":"nope"}`, 404},
	} {
		w := httptest.NewRecorder()
		mux.ServeHTTP(w, httptest.NewRequest("POST", c.path, strings.NewReader(c.body)))
		if w.Code != c.want {
			t.Errorf("%s %s: %d %s", c.path, c.body, w.Code, w.Body)
		}
	}
}

// Sin revisores guardados hay uno por defecto, y un nombre que no existe no cae en otro.
func TestPrReviewerPorNombre(t *testing.T) {
	a, _ := testApp(t)
	if rv, ok := a.prReviewer(""); !ok || rv.Skill != "/review-pr" {
		t.Errorf("sin revisores debía usar el estándar: %+v %v", rv, ok)
	}
	if _, ok := a.prReviewer("Inventado"); ok {
		t.Error("un revisor que no existe no debía resolverse")
	}
}
