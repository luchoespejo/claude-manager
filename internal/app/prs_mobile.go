package app

import (
	"errors"
	"fmt"
	"net/http"
	"strconv"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/ghpr"
	"github.com/luchoespejo/claude-manager/internal/idioma"
	"github.com/luchoespejo/claude-manager/internal/settings"
)

// La bandeja de PRs desde el celular, bajo /api/m/prs. Ver, comentar, aprobar, pedir cambios y mergear usan los mismos
// manejadores que la PC. Lo que cambia es lanzar un revisor: el celular no arma el primer mensaje, solo nombra el revisor
// y el servidor lo compone con los datos del PR que ya trajo (Find) y con el rol guardado en los ajustes. Así no llega
// texto libre del celular al prompt y la regla de no publicar sin confirmación no depende de la app.

// prSafeRule es la misma regla que agrega la PC (PB_SAFE en prs-acciones.js): si cambia una, cambiar la otra.
const prSafeRule = "Regla: no publiques nada en GitHub (comentarios, aprobación, pedido de cambios ni merge) sin mostrarme antes el texto exacto y esperar mi OK."
const prSafeRuleEn = "Rule: don't post anything to GitHub (comments, approval, change requests or merge) without first showing me the exact text and waiting for my OK."

// prDefaultReviewer es el que se usa sin revisores configurados: la skill /review-pr, sin rol.
var prDefaultReviewer = settings.PRReviewer{Name: "Revisión estándar", Skill: "/review-pr"}

// mobileReviewer es lo que el celular necesita para elegir: nombre, skill y cuenta sugerida. El rol (prompt) no viaja.
type mobileReviewer struct {
	Name    string `json:"name"`
	Skill   string `json:"skill,omitempty"`
	Profile string `json:"profile,omitempty"`
}

func (a *App) prReviewers() []settings.PRReviewer {
	if l := a.Settings.Get().PRReviewers; len(l) > 0 {
		return l
	}
	return []settings.PRReviewer{prDefaultReviewer}
}

func (a *App) prReviewer(name string) (settings.PRReviewer, bool) {
	for _, rv := range a.prReviewers() {
		if name == "" || strings.EqualFold(rv.Name, name) {
			return rv, true
		}
	}
	return settings.PRReviewer{}, false
}

// prReviewPrompt arma el primer mensaje del revisor igual que pbAgentPrompt en la PC. La skill va primero: Claude Code solo
// la toma como comando si el mensaje empieza con ella.
func prReviewPrompt(p ghpr.InboxPR, rv settings.PRReviewer, ingles bool) string {
	first, cual, regla := "Revisá el pull request "+p.URL, "PR: %s #%d · «%s» (%s → %s), de %s.", prSafeRule
	if ingles {
		first, cual, regla = "Review pull request "+p.URL, "PR: %s #%d · “%s” (%s → %s), by %s.", prSafeRuleEn
	}
	if rv.Skill != "" {
		first = rv.Skill + " " + p.URL
	}
	parts := []string{first}
	if s := strings.TrimSpace(rv.Prompt); s != "" {
		parts = append(parts, s)
	}
	parts = append(parts, fmt.Sprintf(cual, p.Repo, p.Number, p.Title, p.Head, p.Base, p.Author), regla)
	prompt := strings.Join(parts, "\n\n")
	if r := []rune(prompt); len(r) > prAgentMax {
		prompt = string(r[:prAgentMax])
	}
	return prompt
}

// apiMobilePRInbox es la bandeja más los revisores para elegir (sin su rol).
func (a *App) apiMobilePRInbox(w http.ResponseWriter, r *http.Request) {
	in := a.PRs.Inbox(a.Settings.Get().PRs, r.URL.Query().Get("refresh") == "1")
	rv := []mobileReviewer{}
	for _, x := range a.prReviewers() {
		rv = append(rv, mobileReviewer{Name: x.Name, Skill: x.Skill, Profile: x.Profile})
	}
	writeJSON(w, struct {
		ghpr.Inbox
		Reviewers []mobileReviewer `json:"reviewers"`
	}{in, rv})
}

// mobilePRRequest valida el PR de la ruta, lo busca en la bandeja y resuelve el revisor elegido.
func (a *App) mobilePRRequest(r *http.Request, reviewer string) (ghpr.InboxPR, settings.PRReviewer, int, error) {
	repo, n := prTarget(r)
	if !ghpr.ValidRepo(repo) || n <= 0 {
		return ghpr.InboxPR{}, settings.PRReviewer{}, http.StatusBadRequest, errors.New("PR inválido")
	}
	p, ok := a.PRs.Find(repo, n)
	if !ok {
		return p, settings.PRReviewer{}, http.StatusNotFound, errors.New("ese PR no está en la bandeja: actualizá la lista")
	}
	rv, ok := a.prReviewer(strings.TrimSpace(reviewer))
	if !ok {
		return p, rv, http.StatusBadRequest, errors.New("ese revisor no existe")
	}
	return p, rv, 0, nil
}

// apiMobilePRAgent abre una sesión de Claude que revisa el PR con el revisor elegido. Cuenta, modelo y esfuerzo salen del
// revisor salvo que el celular elija otra cuenta.
func (a *App) apiMobilePRAgent(w http.ResponseWriter, r *http.Request) {
	var in struct{ Reviewer, Workspace, Profile, Cwd, Name string }
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	p, rv, code, err := a.mobilePRRequest(r, in.Reviewer)
	if err != nil {
		httpErr(w, err, code)
		return
	}
	profile := strings.TrimSpace(in.Profile)
	if profile == "" {
		profile = rv.Profile
	}
	name := strings.TrimSpace(in.Name)
	if name == "" {
		name = "PR #" + strconv.Itoa(p.Number) + " · " + r.PathValue("repo")
	}
	v, code, err := a.createSession(createIn{Workspace: in.Workspace, Profile: profile, Cwd: in.Cwd, Kind: "claude", Name: name,
		Model: rv.Model, Effort: rv.Effort, First: prReviewPrompt(p, rv, idioma.Pedido(r))})
	if err != nil {
		httpErr(w, err, code)
		return
	}
	writeJSON(w, v)
}

// apiMobilePRSend manda el mismo pedido a una sesión de Claude que ya está corriendo.
func (a *App) apiMobilePRSend(w http.ResponseWriter, r *http.Request) {
	var in struct{ Reviewer, Session string }
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	p, rv, code, err := a.mobilePRRequest(r, in.Reviewer)
	if err != nil {
		httpErr(w, err, code)
		return
	}
	if code, err := a.sendToClaude(in.Session, prReviewPrompt(p, rv, idioma.Pedido(r))); err != nil {
		httpErr(w, err, code)
		return
	}
	writeJSON(w, map[string]bool{"ok": true})
}
