package ghpr

import (
	"strconv"
	"strings"
	"testing"
)

// «Todos» nunca sale sin un calificador de dueño: sería la búsqueda de todo GitHub.
func TestInboxQueriesSinDueñosVisiblesNoBuscaTodo(t *testing.T) {
	if _, _, _, all := inboxQueries([]string{"Org", "ana"}, Hidden{Owners: []string{"org", "ANA"}}); len(all) != 0 {
		t.Fatalf("con todos los dueños ocultos no debía armar «all»: %q", all)
	}
	if _, _, _, all := inboxQueries(nil, Hidden{}); len(all) != 0 {
		t.Fatalf("sin dueños no debía armar «all»: %q", all)
	}
	// Una búsqueda por dueño: con una sola, el que más se mueve tapaba a los demás.
	review, _, mine, all := inboxQueries([]string{"Org", "ana", "beto", "-x"}, Hidden{Owners: []string{"ana"}})
	if strings.Join(all, "|") != searchBase+" user:Org|"+searchBase+" user:beto" {
		t.Fatalf("all: %q", all)
	}
	if !strings.HasSuffix(review, "review-requested:@me") || !strings.HasSuffix(mine, "author:@me") {
		t.Fatalf("review %q, mine %q", review, mine)
	}
}

func TestCleanHidden(t *testing.T) {
	h := CleanHidden(Hidden{Owners: []string{"Org", "org", "-mal", "", "con espacio"}, Repos: []string{"org/repo", "ORG/REPO", "sin-barra", "org/..", "o/r user:x"}})
	if strings.Join(h.Owners, ",") != "Org" || strings.Join(h.Repos, ",") != "org/repo" {
		t.Fatalf("%+v", h)
	}
}

const inboxFixture = `{"data":{
 "viewer":{"login":"beto","organizations":{"nodes":[{"login":"Org"}]}},
 "review":{"issueCount":1,"nodes":[{"number":7,"title":"Saldo","url":"u7","isDraft":false,"headRefName":"fix/a","baseRefName":"develop",
   "updatedAt":"2026-12-09T10:00:00Z","additions":3,"deletions":1,"mergeable":"UNKNOWN","reviewDecision":"REVIEW_REQUIRED",
   "author":{"login":"ana"},"repository":{"nameWithOwner":"Org/api","owner":{"login":"Org"}},
   "assignees":{"nodes":[{"login":"beto","name":"Beto"}]},"labels":{"nodes":[{"name":"bug","color":"d73a4a"}]},
   "reviewRequests":{"nodes":[{"requestedReviewer":{"__typename":"User","login":"beto","name":"Beto"}},{"requestedReviewer":{"__typename":"Team","slug":"backend","organization":{"login":"Org"}}}]},
   "latestReviews":{"nodes":[{"state":"APPROVED","author":{"login":"juan"}},{"state":"COMMENTED","author":{"login":"beto"}}]},
   "commits":{"nodes":[{"commit":{"statusCheckRollup":{"state":"FAILURE"}}}]}}]},
 "assigned":{"issueCount":1,"nodes":[{"number":7,"repository":{"nameWithOwner":"Org/api","owner":{"login":"Org"}},"updatedAt":"2026-12-09T10:00:00Z","mergeable":"MERGEABLE","commits":{"nodes":[]}}]},
 "mine":{"issueCount":1,"nodes":[{"number":3,"title":"Mío","updatedAt":"2026-12-09T12:00:00Z","mergeable":"CONFLICTING","author":{"login":"beto"},
   "repository":{"nameWithOwner":"otra/tool","owner":{"login":"otra"}},"commits":{"nodes":[{"commit":{"statusCheckRollup":null}}]}}]},
 "all":{"issueCount":250,"nodes":[{"number":9,"title":"Oculto","updatedAt":"2026-12-09T11:00:00Z","repository":{"nameWithOwner":"Org/wiki","owner":{"login":"Org"}}},{}]}
}}`

func TestParseInbox(t *testing.T) {
	in, err := parseInbox([]byte(inboxFixture), CleanHidden(Hidden{Repos: []string{"org/wiki"}}))
	if err != nil {
		t.Fatal(err)
	}
	if in.Viewer != "beto" || strings.Join(in.Owners, ",") != "Org,beto,otra" || !in.Truncated {
		t.Fatalf("cabecera: %+v", in)
	}
	if len(in.PRs) != 2 || in.PRs[0].Number != 3 || in.PRs[1].Number != 7 {
		t.Fatalf("sin repetidos, sin el repo oculto y del más nuevo al más viejo: %+v", in.PRs)
	}
	mine, p := in.PRs[0], in.PRs[1]
	if !mine.Mine || mine.ToReview || mine.Mergeable != "conflicts" || mine.Checks != "none" {
		t.Fatalf("mío: %+v", mine)
	}
	if !p.ToReview || !p.Assigned || p.Mine || p.Mergeable != "unknown" || p.Checks != "failure" || p.Review != "required" {
		t.Fatalf("marcas y estados: %+v", p)
	}
	// El que tiene la revisión pedida de nuevo figura pendiente, aunque ya haya comentado antes.
	got := []string{}
	for _, r := range p.Reviewers {
		got = append(got, r.Login+":"+r.State)
	}
	if strings.Join(got, ",") != "beto:pending,Org/backend:pending,juan:approved" || !p.Reviewers[1].Team {
		t.Fatalf("revisores: %v", got)
	}
	if len(p.Assignees) != 1 || p.Assignees[0].Name != "Beto" || p.Labels[0].Name != "bug" {
		t.Fatalf("asignados y etiquetas: %+v", p)
	}
}

func TestParseInboxError(t *testing.T) {
	if _, err := parseInbox([]byte(`{"errors":[{"message":"Bad credentials"}]}`), Hidden{}); err == nil || err.Error() != "Bad credentials" {
		t.Fatalf("el error de GitHub viaja con su texto: %v", err)
	}
}

func TestGetRepoRechazaLoInvalido(t *testing.T) {
	s := New()
	for _, r := range []string{"", "sin-barra", "-R/x", "o/r --web"} {
		if _, err := s.GetRepo(r, 1); err != ErrBadRepo {
			t.Errorf("%q debía dar ErrBadRepo, dio %v", r, err)
		}
	}
	if _, err := s.GetRepo("o/r", 0); err != ErrBadNumber {
		t.Errorf("número 0: %v", err)
	}
}

// El camino real: una búsqueda de «Todos» por dueño. Un PR que aparece en dos búsquedas se cuenta una vez, un dueño con más
// PRs que los traídos marca la bandeja como cortada y un repo oculto no se muestra aunque GitHub lo haya devuelto.
func TestFromSearchesUnaBusquedaPorDueño(t *testing.T) {
	pr := func(repo string, n int, updated string) gqlPR {
		var p gqlPR
		p.Number, p.UpdatedAt = n, updated
		p.Repository.NameWithOwner = repo
		p.Repository.Owner.Login, _, _ = strings.Cut(repo, "/")
		return p
	}
	var g gqlInbox
	g.Data.Viewer.Login = "beto"
	g.Data.Review = &gqlSearch{IssueCount: 1, Nodes: []gqlPR{pr("org/api", 7, "2026-12-03")}}
	g.Data.Alls = []*gqlSearch{
		{IssueCount: 90, Nodes: []gqlPR{pr("org/api", 7, "2026-12-03"), pr("org/wiki", 2, "2026-12-04")}},
		{IssueCount: 1, Nodes: []gqlPR{pr("beto/juego", 1, "2026-12-01")}},
	}
	in := fromSearches(g, CleanHidden(Hidden{Repos: []string{"org/wiki"}}))
	got := []string{}
	for _, p := range in.PRs {
		got = append(got, p.Repo)
	}
	if strings.Join(got, ",") != "org/api,beto/juego" {
		t.Fatalf("PRs: %v", got)
	}
	if !in.PRs[0].ToReview || !in.Truncated {
		t.Fatalf("toReview=%v truncated=%v", in.PRs[0].ToReview, in.Truncated)
	}
}

// Los repos ocultos de un dueño se excluyen en su búsqueda (no gastan el cupo de 50) y nunca se pasa del largo de GitHub.
func TestInboxQueriesExcluyeReposOcultos(t *testing.T) {
	_, _, _, all := inboxQueries([]string{"org", "beto"}, Hidden{Repos: []string{"org/wiki", "otra/x"}})
	if all[0] != searchBase+" user:org -repo:org/wiki" || all[1] != searchBase+" user:beto" {
		t.Fatalf("all: %q", all)
	}
	many := []string{}
	for i := range 40 {
		many = append(many, "org/repositorio-largo-"+strings.Repeat("x", i%5)+string(rune('a'+i%26)))
	}
	_, _, _, all = inboxQueries([]string{"org"}, Hidden{Repos: many})
	if len(all[0]) > searchMaxLen {
		t.Fatalf("búsqueda de %d caracteres", len(all[0]))
	}
}

// Un dueño en «solo los tildados» busca únicamente en sus repos tildados y, sin ninguno, no busca nada. El otro dueño sigue
// en «todos menos los ocultos».
func TestInboxQueriesSoloLosTildados(t *testing.T) {
	h := CleanHidden(Hidden{Only: []string{"org"}, Allow: []string{"org/api", "org/web", "yo/x"}, Repos: []string{"yo/viejo"}})
	_, _, _, all := inboxQueries([]string{"org", "yo"}, h)
	if len(all) != 2 {
		t.Fatalf("una búsqueda por dueño: %q", all)
	}
	if !strings.HasSuffix(all[0], " repo:org/api repo:org/web") || strings.Contains(all[0], "user:") {
		t.Errorf("org debía buscar solo sus tildados: %q", all[0])
	}
	if !strings.Contains(all[1], "user:yo -repo:yo/viejo") {
		t.Errorf("yo sigue en «todos menos los ocultos»: %q", all[1])
	}
	_, _, _, none := inboxQueries([]string{"org"}, CleanHidden(Hidden{Only: []string{"org"}}))
	if len(none) != 0 {
		t.Errorf("sin repos tildados no se busca: %q", none)
	}
}

// Muchos repos tildados se reparten en varias búsquedas, cada una dentro del largo máximo de GitHub.
func TestOnlyQueriesRespetaElLargo(t *testing.T) {
	var repos []string
	for i := 0; i < 30; i++ {
		repos = append(repos, "organizacion/repositorio-"+strings.Repeat("x", 5)+string(rune('a'+i%26))+strconv.Itoa(i))
	}
	qs := onlyQueries(repos)
	if len(qs) < 2 {
		t.Fatalf("debía repartir en varias búsquedas: %d", len(qs))
	}
	n := 0
	for _, q := range qs {
		if len(q) > searchMaxLen {
			t.Errorf("búsqueda de %d caracteres: %q", len(q), q)
		}
		n += strings.Count(q, " repo:")
	}
	if n != len(repos) {
		t.Errorf("se perdieron repos: %d de %d", n, len(repos))
	}
}

// El filtro final aplica el modo de cada dueño también a las búsquedas tuyas (me piden revisar, asignados).
func TestHidesSegunElModoDelDueño(t *testing.T) {
	h := CleanHidden(Hidden{Only: []string{"org"}, Allow: []string{"org/api"}, Repos: []string{"yo/viejo"}, Owners: []string{"otro"}})
	for _, c := range []struct {
		owner, repo string
		hide        bool
	}{
		{"org", "org/api", false},
		{"org", "org/web", true},
		{"yo", "yo/x", false},
		{"yo", "yo/viejo", true},
		{"otro", "otro/a", true},
	} {
		if got := h.hides(InboxPR{Owner: c.owner, Repo: c.repo}); got != c.hide {
			t.Errorf("%s: oculto=%v, quería %v", c.repo, got, c.hide)
		}
	}
}
