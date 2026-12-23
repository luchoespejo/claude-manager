package ghpr

import (
	"encoding/json"
	"errors"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Bandeja de PRs: los pull requests de todos los repos que la persona ve, no de una carpeta. Son cuatro búsquedas GraphQL
// con `gh api graphql`, en paralelo: los que le piden revisar, los asignados, los suyos y todos los de los dueños visibles
// (sus organizaciones y su usuario). Juntas en un solo pedido GitHub cortaba por tiempo (HTTP 502). Solo lectura, igual que
// el resto del paquete.

// Ownerish: un login de GitHub (usuario u organización). Repo: dueño/nombre. Se validan antes de llegar a gh o a la búsqueda,
// así un ajuste roto no mete calificadores ni opciones.
var (
	ownerRe = regexp.MustCompile(`^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})$`)
	repoRe  = regexp.MustCompile(`^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})/[A-Za-z0-9._-]{1,100}$`)
)

func ValidOwner(s string) bool { return ownerRe.MatchString(s) }
func ValidRepo(s string) bool {
	return repoRe.MatchString(s) && !strings.HasSuffix(s, "/.") && !strings.HasSuffix(s, "/..")
}

const (
	inboxTTL  = 60 * time.Second
	viewerTTL = 10 * time.Minute
	inboxMax  = 50 // por búsqueda. Con 100 y los campos anidados GitHub corta por tiempo (HTTP 502)
)

// Person es alguien de GitHub tal como lo muestra el panel. Team marca un equipo (@org/slug) en vez de una persona.
type Person struct {
	Login string `json:"login"`
	Name  string `json:"name,omitempty"`
	Team  bool   `json:"team,omitempty"`
	State string `json:"state,omitempty"` // revisores: pending | approved | changes | commented | dismissed
}

type Label struct {
	Name  string `json:"name"`
	Color string `json:"color"`
}

// InboxPR es un PR de la bandeja. Las marcas dicen en qué pestañas aparece: un mismo PR puede estar en varias.
type InboxPR struct {
	Repo      string   `json:"repo"`
	Owner     string   `json:"owner"`
	Number    int      `json:"number"`
	Title     string   `json:"title"`
	URL       string   `json:"url"`
	Author    string   `json:"author"`
	Head      string   `json:"head"`
	Base      string   `json:"base"`
	Draft     bool     `json:"draft"`
	Review    string   `json:"review"`    // approved | changes | required | ""
	Checks    string   `json:"checks"`    // success | failure | pending | none
	Mergeable string   `json:"mergeable"` // yes | conflicts | unknown (GitHub todavía lo está calculando)
	Additions int      `json:"additions"`
	Deletions int      `json:"deletions"`
	Updated   string   `json:"updated"`
	Assignees []Person `json:"assignees"`
	Reviewers []Person `json:"reviewers"`
	Labels    []Label  `json:"labels"`
	ToReview  bool     `json:"toReview"` // te pidieron revisión (a vos o a un equipo tuyo)
	Assigned  bool     `json:"assigned"`
	Mine      bool     `json:"mine"`
}

// Inbox es la respuesta. Owners son los dueños para los chips: tus organizaciones, tu usuario y los de cualquier PR que
// apareció (si te piden revisión en el repo de otra persona, ese dueño también se puede ocultar). Truncated avisa que
// «Todos» trajo el máximo de una página y hay más.
type Inbox struct {
	Viewer    string    `json:"viewer"`
	Owners    []string  `json:"owners"`
	PRs       []InboxPR `json:"prs"`
	Truncated bool      `json:"truncated,omitempty"`
	Error     string    `json:"error,omitempty"`
	At        int64     `json:"at,omitempty"`
}

// Hidden es lo que la persona eligió ver y no ver. Cada dueño está en uno de dos modos:
//   - «todos menos los ocultos» (el de partida): se ve todo salvo Repos; un repo nuevo aparece solo.
//   - «solo los tildados» (dueño en Only): se ven únicamente sus repos de Allow; uno nuevo no aparece hasta tildarlo. Sirve
//     para una organización con muchos repos de los que interesan pocos.
//
// Owners oculta el dueño entero en cualquier modo. Se aplica en las búsquedas de «Todos» y después sobre todo el resultado
// (las búsquedas tuyas, como «me piden revisar», no filtran por dueño).
type Hidden struct {
	Owners []string `json:"owners"`
	Repos  []string `json:"repos"`
	Only   []string `json:"only"`
	Allow  []string `json:"allow"`
}

// only dice si el dueño está en modo «solo los tildados».
func (h Hidden) only(owner string) bool {
	return slices.ContainsFunc(h.Only, func(o string) bool { return strings.EqualFold(o, owner) })
}

// allowedOf son los repos tildados de un dueño.
func (h Hidden) allowedOf(owner string) []string {
	var out []string
	for _, r := range h.Allow {
		if own, _, _ := strings.Cut(r, "/"); strings.EqualFold(own, owner) {
			out = append(out, r)
		}
	}
	return out
}

// key identifica la combinación para el caché de la bandeja.
func (h Hidden) key() string {
	return strings.Join(h.Owners, ",") + "|" + strings.Join(h.Repos, ",") + "|" + strings.Join(h.Only, ",") + "|" + strings.Join(h.Allow, ",")
}

// CleanHidden deja solo dueños y repos con forma válida, sin repetidos y con tope. No devuelve error a propósito: un ajuste
// guardado no tiene que poder romper la lectura de los demás.
func CleanHidden(h Hidden) Hidden {
	clean := func(in []string, ok func(string) bool) []string {
		out := []string{}
		for _, s := range in {
			s = strings.TrimSpace(s)
			if ok(s) && !slices.ContainsFunc(out, func(x string) bool { return strings.EqualFold(x, s) }) && len(out) < 300 {
				out = append(out, s)
			}
		}
		return out
	}
	return Hidden{Owners: clean(h.Owners, ValidOwner), Repos: clean(h.Repos, ValidRepo),
		Only: clean(h.Only, ValidOwner), Allow: clean(h.Allow, ValidRepo)}
}

func (h Hidden) hides(pr InboxPR) bool {
	has := func(list []string, v string) bool {
		return slices.ContainsFunc(list, func(x string) bool { return strings.EqualFold(x, v) })
	}
	if has(h.Owners, pr.Owner) {
		return true
	}
	if h.only(pr.Owner) {
		return !has(h.Allow, pr.Repo)
	}
	return has(h.Repos, pr.Repo)
}

// searchMaxLen es el largo máximo de una búsqueda en GitHub.
const searchMaxLen = 256

const searchBase = "is:pr is:open archived:false sort:updated-desc"

// inboxQueries arma las búsquedas: las tres tuyas y una de «Todos» por cada dueño visible. Una sola búsqueda con todos los
// dueños trae solo los 50 más recientes, y un dueño con mucho movimiento (la organización) tapaba a los demás (los repos
// personales no aparecían). Sin dueños visibles no hay búsqueda de «Todos»: sin calificador de dueño sería todo GitHub.
// Los repos ocultos de cada dueño se excluyen en la búsqueda misma (-repo:), así no gastan el cupo de 50; los que no entran
// en el largo máximo de GitHub se filtran igual después, en fromSearches.
func inboxQueries(owners []string, hidden Hidden) (review, assigned, mine string, all []string) {
	review, assigned, mine = searchBase+" review-requested:@me", searchBase+" assignee:@me", searchBase+" author:@me"
	for _, o := range owners {
		if !ValidOwner(o) || slices.ContainsFunc(hidden.Owners, func(h string) bool { return strings.EqualFold(h, o) }) {
			continue
		}
		if hidden.only(o) {
			all = append(all, onlyQueries(hidden.allowedOf(o))...)
			continue
		}
		q := searchBase + " user:" + o
		for _, r := range hidden.Repos {
			if own, _, _ := strings.Cut(r, "/"); strings.EqualFold(own, o) && len(q)+len(" -repo:"+r) <= searchMaxLen {
				q += " -repo:" + r
			}
		}
		all = append(all, q)
	}
	return review, assigned, mine, all
}

// onlyQueries busca en los repos tildados de un dueño: varios repo: en una búsqueda se suman (GitHub los toma como «o»).
// Si no entran en el largo máximo se reparten en varias búsquedas. Sin repos tildados no hay búsqueda.
func onlyQueries(repos []string) []string {
	var out []string
	q := ""
	for _, r := range repos {
		if q != "" && len(q)+len(" repo:"+r) > searchMaxLen {
			out = append(out, q)
			q = ""
		}
		if q == "" {
			q = searchBase
		}
		q += " repo:" + r
	}
	if q != "" {
		out = append(out, q)
	}
	return out
}

// Lo que se pide de cada PR. reviewRequests son los pendientes; latestReviews, la última revisión de cada uno.
const prGraphFields = `... on PullRequest{number title url isDraft headRefName baseRefName updatedAt additions deletions mergeable
reviewDecision author{login} repository{nameWithOwner owner{login}}
assignees(first:10){nodes{login name}}
labels(first:10){nodes{name color}}
reviewRequests(first:10){nodes{requestedReviewer{__typename ... on User{login name} ... on Team{slug organization{login}}}}}
latestReviews(first:10){nodes{state author{login}}}
commits(last:1){nodes{commit{statusCheckRollup{state}}}}}`

// searchGraphQL es una búsqueda sola, con el texto como variable: nunca se concatena en la consulta.
func searchGraphQL() string {
	return `query($q:String!){s:search(query:$q,type:ISSUE,first:` + strconv.Itoa(inboxMax) + `){issueCount nodes{` + prGraphFields + `}}}`
}

type gqlPR struct {
	Number, Additions, Deletions                                               int
	Title, URL, HeadRefName, BaseRefName, UpdatedAt, Mergeable, ReviewDecision string
	IsDraft                                                                    bool
	Author                                                                     *struct{ Login string }
	Repository                                                                 struct {
		NameWithOwner string
		Owner         struct{ Login string }
	}
	Assignees struct {
		Nodes []struct{ Login, Name string }
	}
	Labels struct {
		Nodes []struct{ Name, Color string }
	}
	ReviewRequests struct {
		Nodes []struct {
			RequestedReviewer *struct {
				Typename     string `json:"__typename"`
				Login, Name  string
				Slug         string
				Organization struct{ Login string }
			}
		}
	}
	LatestReviews struct {
		Nodes []struct {
			State  string
			Author *struct{ Login string }
		}
	}
	Commits struct {
		Nodes []struct {
			Commit struct {
				StatusCheckRollup *struct{ State string }
			}
		}
	}
}

type gqlSearch struct {
	IssueCount int
	Nodes      []gqlPR
}

type gqlOne struct {
	Data struct {
		S *gqlSearch
	}
	Errors []struct{ Message string }
}

type gqlInbox struct {
	Data struct {
		Viewer struct {
			Login         string
			Organizations struct{ Nodes []struct{ Login string } }
		}
		Review, Assigned, Mine *gqlSearch
		All                    *gqlSearch   // el fixture de los tests trae una sola
		Alls                   []*gqlSearch `json:"-"` // una por dueño visible
	}
	Errors []struct{ Message string }
}

func (g gqlPR) view() InboxPR {
	v := InboxPR{Repo: g.Repository.NameWithOwner, Owner: g.Repository.Owner.Login, Number: g.Number, Title: g.Title, URL: g.URL,
		Head: g.HeadRefName, Base: g.BaseRefName, Draft: g.IsDraft, Additions: g.Additions, Deletions: g.Deletions, Updated: g.UpdatedAt,
		Assignees: []Person{}, Reviewers: []Person{}, Labels: []Label{}, Checks: "none"}
	if g.Author != nil {
		v.Author = g.Author.Login
	}
	switch g.ReviewDecision {
	case "APPROVED":
		v.Review = "approved"
	case "CHANGES_REQUESTED":
		v.Review = "changes"
	case "REVIEW_REQUIRED":
		v.Review = "required"
	}
	switch g.Mergeable {
	case "MERGEABLE":
		v.Mergeable = "yes"
	case "CONFLICTING":
		v.Mergeable = "conflicts"
	default: // UNKNOWN: GitHub lo calcula la primera vez que se pide; no es «sin conflictos»
		v.Mergeable = "unknown"
	}
	if n := g.Commits.Nodes; len(n) > 0 && n[0].Commit.StatusCheckRollup != nil {
		switch n[0].Commit.StatusCheckRollup.State {
		case "SUCCESS":
			v.Checks = "success"
		case "FAILURE", "ERROR":
			v.Checks = "failure"
		case "PENDING", "EXPECTED":
			v.Checks = "pending"
		}
	}
	for _, a := range g.Assignees.Nodes {
		v.Assignees = append(v.Assignees, Person{Login: a.Login, Name: a.Name})
	}
	for _, l := range g.Labels.Nodes {
		v.Labels = append(v.Labels, Label{Name: l.Name, Color: l.Color})
	}
	// Primero los pendientes; después, quien ya revisó, con su última decisión. Alguien a quien se le volvió a pedir revisión
	// figura como pendiente aunque haya revisado antes.
	for _, r := range g.ReviewRequests.Nodes {
		rr := r.RequestedReviewer
		switch {
		case rr == nil:
		case rr.Typename == "Team":
			v.Reviewers = append(v.Reviewers, Person{Login: rr.Organization.Login + "/" + rr.Slug, Team: true, State: "pending"})
		case rr.Login != "":
			v.Reviewers = append(v.Reviewers, Person{Login: rr.Login, Name: rr.Name, State: "pending"})
		}
	}
	for _, r := range g.LatestReviews.Nodes {
		if r.Author == nil || slices.ContainsFunc(v.Reviewers, func(p Person) bool { return p.Login == r.Author.Login }) {
			continue
		}
		st := map[string]string{"APPROVED": "approved", "CHANGES_REQUESTED": "changes", "COMMENTED": "commented", "DISMISSED": "dismissed"}[r.State]
		if st != "" {
			v.Reviewers = append(v.Reviewers, Person{Login: r.Author.Login, State: st})
		}
	}
	return v
}

// parseInbox junta las búsquedas en una sola lista sin repetidos (por repo y número), marca en qué pestañas está cada PR y
// aplica lo oculto.
func parseInbox(raw []byte, hidden Hidden) (Inbox, error) {
	var g gqlInbox
	if err := json.Unmarshal(raw, &g); err != nil {
		return Inbox{}, errors.New("respuesta de GitHub ilegible")
	}
	if len(g.Errors) > 0 && g.Data.Review == nil {
		return Inbox{}, errors.New(g.Errors[0].Message)
	}
	return fromSearches(g, hidden), nil
}

func fromSearches(g gqlInbox, hidden Hidden) Inbox {
	res := Inbox{Viewer: g.Data.Viewer.Login, Owners: []string{}, PRs: []InboxPR{}}
	addOwner := func(o string) {
		if o != "" && !slices.ContainsFunc(res.Owners, func(x string) bool { return strings.EqualFold(x, o) }) {
			res.Owners = append(res.Owners, o)
		}
	}
	for _, o := range g.Data.Viewer.Organizations.Nodes {
		addOwner(o.Login)
	}
	addOwner(res.Viewer)
	idx := map[string]int{}
	add := func(s *gqlSearch, mark func(*InboxPR)) {
		if s == nil {
			return
		}
		for _, n := range s.Nodes {
			if n.Number == 0 { // un resultado que no es un PR
				continue
			}
			v := n.view()
			addOwner(v.Owner)
			key := v.Repo + "#" + strconv.Itoa(v.Number)
			i, ok := idx[key]
			if !ok {
				i = len(res.PRs)
				idx[key] = i
				res.PRs = append(res.PRs, v)
			}
			mark(&res.PRs[i])
		}
	}
	add(g.Data.Review, func(p *InboxPR) { p.ToReview = true })
	add(g.Data.Assigned, func(p *InboxPR) { p.Assigned = true })
	add(g.Data.Mine, func(p *InboxPR) { p.Mine = true })
	for _, a := range append([]*gqlSearch{g.Data.All}, g.Data.Alls...) {
		add(a, func(*InboxPR) {})
		if a != nil && a.IssueCount > len(a.Nodes) {
			res.Truncated = true
		}
	}
	res.PRs = slices.DeleteFunc(res.PRs, hidden.hides)
	slices.SortStableFunc(res.PRs, func(a, b InboxPR) int { return strings.Compare(b.Updated, a.Updated) })
	return res
}

// searchOnce corre una búsqueda. GitHub a veces corta una búsqueda pesada (502/504): se reintenta una vez.
func searchOnce(q string) (*gqlSearch, error) {
	var out []byte
	var err error
	for try := 0; try < 2; try++ {
		// Una carpeta neutra: gh no tiene que tomar nada del repo en el que esté parado el servidor.
		out, err = runGh(os.TempDir(), "api", "graphql", "-f", "query="+searchGraphQL(), "-f", "q="+q)
		if err == nil || !(strings.Contains(err.Error(), "HTTP 502") || strings.Contains(err.Error(), "HTTP 504")) {
			break
		}
	}
	if err != nil {
		return nil, err
	}
	var g gqlOne
	if json.Unmarshal(out, &g) != nil {
		return nil, errors.New("respuesta de GitHub ilegible")
	}
	if g.Data.S == nil {
		if len(g.Errors) > 0 {
			return nil, errors.New(g.Errors[0].Message)
		}
		return nil, errors.New("respuesta de GitHub ilegible")
	}
	return g.Data.S, nil
}

// Los dueños (tus organizaciones y tu usuario) cambian poco: se piden una vez cada tanto, con una consulta aparte y barata,
// porque la búsqueda de «Todos» los necesita antes de armarse.
func (s *Service) viewerOwners() ([]string, error) {
	s.mu.Lock()
	if time.Since(s.ownersAt) < viewerTTL && len(s.owners) > 0 {
		o := s.owners
		s.mu.Unlock()
		return o, nil
	}
	s.mu.Unlock()
	out, err := runGh(os.TempDir(), "api", "graphql", "-f", "query=query{viewer{login organizations(first:50){nodes{login}}}}")
	if err != nil {
		return nil, err
	}
	var g gqlInbox
	if json.Unmarshal(out, &g) != nil || g.Data.Viewer.Login == "" {
		return nil, errors.New("respuesta de GitHub ilegible")
	}
	owners := []string{}
	for _, o := range g.Data.Viewer.Organizations.Nodes {
		owners = append(owners, o.Login)
	}
	owners = append(owners, g.Data.Viewer.Login)
	s.mu.Lock()
	s.owners, s.ownersAt = owners, time.Now()
	s.mu.Unlock()
	return owners, nil
}

// Find busca un PR en la última bandeja traída, aunque ya haya vencido: el pedido de revisión se arma con los datos que la
// persona estaba viendo, sin otra consulta a GitHub y sin tomar texto del cliente.
func (s *Service) Find(repo string, n int) (InboxPR, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, p := range s.inbox.PRs {
		if strings.EqualFold(p.Repo, repo) && p.Number == n {
			return p, true
		}
	}
	return InboxPR{}, false
}

// Inbox trae la bandeja. refresh salta el caché. Un error viaja en Error (no se cachea): el panel lo muestra y deja reintentar.
func (s *Service) Inbox(hidden Hidden, refresh bool) Inbox {
	hidden = CleanHidden(hidden)
	key := hidden.key()
	s.mu.Lock()
	if !refresh && s.inboxKey == key && time.Since(s.inboxAt) < inboxTTL {
		r := s.inbox
		s.mu.Unlock()
		return r
	}
	s.mu.Unlock()
	owners, err := s.viewerOwners()
	if err != nil {
		return Inbox{Owners: []string{}, PRs: []InboxPR{}, Error: err.Error()}
	}
	review, assigned, mine, all := inboxQueries(owners, hidden)
	qs := append([]string{review, assigned, mine}, all...)
	found := make([]*gqlSearch, len(qs))
	errs := make([]error, len(qs))
	var wg sync.WaitGroup
	for i, q := range qs {
		wg.Add(1)
		go func() { defer wg.Done(); found[i], errs[i] = searchOnce(q) }()
	}
	wg.Wait()
	// Si falla una sola búsqueda (un dueño, un corte de GitHub) se muestra el resto con el aviso; si fallan todas, solo el error.
	failed := 0
	for i, e := range errs {
		if e != nil {
			failed++
			found[i] = nil
		}
	}
	if failed == len(qs) {
		return Inbox{Owners: owners, PRs: []InboxPR{}, Error: firstErr(errs).Error()}
	}
	var g gqlInbox
	// viewerOwners nunca devuelve una lista vacía sin error, y el usuario va siempre último.
	g.Data.Viewer.Login = owners[len(owners)-1]
	for _, o := range owners[:len(owners)-1] {
		g.Data.Viewer.Organizations.Nodes = append(g.Data.Viewer.Organizations.Nodes, struct{ Login string }{o})
	}
	g.Data.Review, g.Data.Assigned, g.Data.Mine, g.Data.Alls = found[0], found[1], found[2], found[3:]
	res := fromSearches(g, hidden)
	res.At = time.Now().UnixMilli()
	if failed > 0 {
		// Incompleta: se avisa y no se guarda, así la próxima apertura vuelve a intentar.
		res.Error = "GitHub no contestó una de las búsquedas, la lista puede estar incompleta: " + firstErr(errs).Error()
		return res
	}
	s.mu.Lock()
	s.inbox, s.inboxAt, s.inboxKey = res, time.Now(), key
	s.mu.Unlock()
	return res
}

func firstErr(errs []error) error {
	for _, e := range errs {
		if e != nil {
			return e
		}
	}
	return nil
}

// GetRepo es Get para un PR de cualquier repo (owner/name), sin carpeta: el detalle que abre la bandeja.
func (s *Service) GetRepo(repo string, n int) (Detail, error) {
	if !ValidRepo(repo) {
		return Detail{}, ErrBadRepo
	}
	if n <= 0 {
		return Detail{}, ErrBadNumber
	}
	arg := strconv.Itoa(n)
	// Descripción y diff en paralelo: son dos llamadas a GitHub independientes y una detrás de la otra sumaban ~2 s.
	var diff []byte
	var derr error
	done := make(chan struct{})
	go func() {
		defer close(done)
		diff, derr = runGh(os.TempDir(), "pr", "diff", arg, "-R", repo, "--color", "never")
	}()
	info, err := runGh(os.TempDir(), "pr", "view", arg, "-R", repo, "--json", prFields)
	<-done
	if err != nil {
		return Detail{}, &GhError{err}
	}
	var g ghPR
	if json.Unmarshal(info, &g) != nil {
		return Detail{}, ghErr("respuesta de gh ilegible")
	}
	d := Detail{PR: g.view(true), Diff: string(truncate(diff, maxDiff))}
	if derr != nil {
		d.DiffError = derr.Error()
	}
	return d, nil
}

// ErrBadRepo: el repo no tiene la forma dueño/nombre. Se rechaza antes de llamar a gh.
var ErrBadRepo = errors.New("repo inválido")
