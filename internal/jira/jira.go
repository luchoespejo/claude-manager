package jira

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"sync"
	"time"
)

// Panel de Jira: cuentas de Jira Cloud (una por empresa) y sus tarjetas asignadas. Habla directo con la API de Jira,
// sin terceros, con correo + token de API. Esta primera parte es solo lectura; escribir en Jira (cambiar estado,
// reasignar) es otra etapa y pedirá confirmación.
//
// El token es un secreto: vive en ~/privado/jira/<id>.env (permisos 600, fuera de ~/code), nunca en el estado de la app
// ni en ninguna respuesta de la API. La interfaz solo sabe si hay token (hasToken). Las rutas no están en remoteAllowed:
// abrirlas al celular es otra decisión.

const (
	Timeout        = 20 * time.Second
	TTL            = 2 * time.Minute
	jiraMaxBody    = 4 << 20 // tope de lo que se lee de Jira
	jiraMaxIssues  = 300
	jiraDoneDays   = 7 // las resueltas más viejas no se descargan
	jiraNameMax    = 40
	jiraTokenMax   = 512
	jiraSiteSuffix = ".atlassian.net"
)

var (
	jiraIDRe    = regexp.MustCompile(`^[0-9a-f]{8}$`)
	jiraColorRe = regexp.MustCompile(`^#[0-9a-fA-F]{6}$`)
)

// Account es lo que se guarda en jira.json (sin el token).
type Account struct {
	ID    string `json:"id"`
	Name  string `json:"name"`
	Color string `json:"color"`
	Site  string `json:"site"` // https://empresa.atlassian.net
	Email string `json:"email"`
	// Alerts: de qué cosas avisar. Por defecto, asignaciones y cambios de estado.
	Alerts Alerts `json:"alerts"`
	// Hidden: claves de proyecto que no se traen. Se aplica en la consulta a Jira, así el tope de tarjetas se gasta solo en
	// lo que se ve y los avisos y el celular también lo respetan. Un proyecto nuevo aparece solo: oculto es la excepción.
	Hidden []string `json:"hidden,omitempty"`
	// Workspaces: ids de los workspaces donde se usa esta cuenta. Solo ahí aparecen el Panel de Jira y la pestaña de tarjeta; un
	// workspace que no figura en ninguna cuenta no ve nada de Jira. Vacío = la cuenta no se muestra en ningún workspace.
	Workspaces []string `json:"workspaces,omitempty"`
}

var workspaceIDRe = regexp.MustCompile(`^[A-Za-z0-9_-]{1,64}$`)

// CleanWorkspaces deja solo ids de workspace con forma válida, sin repetir. No comprueba que el workspace exista: borrar uno no
// tiene por qué tocar esta lista, y un id que ya no existe no se muestra en ningún lado.
func CleanWorkspaces(in []string) ([]string, error) {
	if len(in) > 200 {
		return nil, errors.New("demasiados workspaces")
	}
	seen := map[string]bool{}
	var out []string
	for _, id := range in {
		id = strings.TrimSpace(id)
		if !workspaceIDRe.MatchString(id) {
			return nil, errors.New("id de workspace inválido")
		}
		if !seen[id] {
			seen[id] = true
			out = append(out, id)
		}
	}
	sort.Strings(out)
	return out, nil
}

var jiraProjectRe = regexp.MustCompile(`^[A-Z][A-Z0-9_]{0,19}$`)

// CleanHidden deja solo claves de proyecto válidas, sin repetir. La clave va a la consulta JQL: por eso se valida estricta.
func CleanHidden(in []string) ([]string, error) {
	if len(in) > 200 {
		return nil, errors.New("demasiados proyectos ocultos")
	}
	seen := map[string]bool{}
	var out []string
	for _, k := range in {
		k = strings.ToUpper(strings.TrimSpace(k))
		if !jiraProjectRe.MatchString(k) {
			return nil, errors.New("clave de proyecto inválida")
		}
		if !seen[k] {
			seen[k] = true
			out = append(out, k)
		}
	}
	sort.Strings(out)
	return out, nil
}

// Alerts son los tipos de novedad por los que una cuenta genera avisos.
type Alerts struct {
	Assigned bool `json:"assigned"` // te asignaron una tarjeta
	Status   bool `json:"status"`   // cambió el estado de una tuya
	Removed  bool `json:"removed"`  // te la sacaron
}

// AccountView es lo que ve la interfaz: la cuenta y si tiene token, nunca el token.
type AccountView struct {
	Account
	HasToken bool `json:"hasToken"`
}

// Issue es una tarjeta ya resumida. Category agrupa los estados propios de cada proyecto en tres columnas
// comunes (todo, doing, done): Jira trae esa categoría en todos los proyectos, los nombres de estado no.
type Issue struct {
	Key         string `json:"key"`
	Summary     string `json:"summary"`
	Status      string `json:"status"`
	Category    string `json:"category"`
	Priority    string `json:"priority,omitempty"`
	Type        string `json:"type,omitempty"`
	Project     string `json:"project"`
	ProjectName string `json:"projectName,omitempty"`
	Updated     int64  `json:"updated"`
	Resolved    int64  `json:"resolved,omitempty"`
	// StatusChanged es cuándo cambió el estado por última vez (ms). Sirve para saber si una tarjeta llegó hace poco o
	// quedó olvidada. 0 si Jira no lo dijo.
	StatusChanged int64  `json:"statusChanged,omitempty"`
	URL           string `json:"url"`
	// Assignee y Labels son columnas de la lista: quién la tiene y sus etiquetas.
	Assignee string   `json:"assignee,omitempty"`
	Labels   []string `json:"labels,omitempty"`
}

type Cache struct {
	at     time.Time
	issues []Issue
}

type Service struct {
	mu          sync.Mutex
	file        string // jira.json dentro del runtime
	dir         string // carpeta de los tokens
	accounts    []Account
	cache       map[string]Cache
	sprintCache map[string]SprintCacheEntry // panel de sprint (jira_sprint.go), por cuenta y con o sin subtareas
	projKeys    map[string]projKeysEntry    // claves de proyecto para el buscador (jira_search.go), por cuenta
	hc          *http.Client
	anySite     bool // solo pruebas: acepta http y cualquier host

	Every, First time.Duration // cada cuánto se consulta y cuánto se espera la primera vez (ver jira_events.go)

	evFile, snapFile string
	mentionFile      string
	events           []Event                        // más nuevas primero (ver jira_events.go)
	snap             map[string]map[string]jiraSnap // cuenta -> tarjeta -> última foto
	mentionAt        map[string]int64               // cuenta -> hasta cuándo se miraron las menciones (jira_mentions.go)
	meID             map[string]string              // cuenta -> accountId de Jira
	onChange         func()
	notify           func([]Event) // lo llama el sondeo con las novedades; las manda a los canales de aviso
}

// Deps es lo que Jira necesita de afuera. Lo entrega quien arma el servicio (app), así este paquete no importa nada de
// ventanas, escritorio ni ntfy: solo sabe que existen estos dos ganchos. Ambos son opcionales.
type Deps struct {
	OnChange func()        // algo cambió: que las ventanas vuelvan a pedir el estado
	Notify   func([]Event) // novedades del sondeo; quien las recibe decide por qué canales avisar

	// AllowAnySite es solo para pruebas: acepta http y cualquier host, para apuntar a un Jira falso en 127.0.0.1.
	AllowAnySite bool
}

func New(runtime string, d Deps) *Service {
	dir := os.Getenv("CPM3_JIRA")
	if dir == "" {
		home, _ := os.UserHomeDir()
		dir = filepath.Join(home, "privado", "jira")
	}
	j := &Service{onChange: d.OnChange, notify: d.Notify, anySite: d.AllowAnySite, file: filepath.Join(runtime, "jira.json"), dir: dir, cache: map[string]Cache{},
		hc: &http.Client{Timeout: Timeout}, Every: defaultEvery, First: defaultFirst, evFile: filepath.Join(runtime, "jira-events.json"),
		snapFile: filepath.Join(runtime, "jira-snap.json"), snap: map[string]map[string]jiraSnap{},
		mentionFile: filepath.Join(runtime, "jira-mentions.json"), mentionAt: map[string]int64{}, meID: map[string]string{}}
	jiraDevHook(j)
	readJSONFile(j.file, &j.accounts)
	readJSONFile(j.evFile, &j.events)
	readJSONFile(j.snapFile, &j.snap)
	readJSONFile(j.mentionFile, &j.mentionAt)
	if j.mentionAt == nil {
		j.mentionAt = map[string]int64{}
	}
	if j.snap == nil {
		j.snap = map[string]map[string]jiraSnap{}
	}
	return j
}

func (j *Service) saveLocked() error {
	b, err := json.MarshalIndent(j.accounts, "", "  ")
	if err != nil {
		return err
	}
	return os.WriteFile(j.file, b, 0o600)
}

func (j *Service) tokenPath(id string) string { return filepath.Join(j.dir, id+".env") }

// readToken devuelve el token guardado, o "" si no hay.
func (j *Service) readToken(id string) string {
	b, err := os.ReadFile(j.tokenPath(id))
	if err != nil {
		return ""
	}
	for _, ln := range strings.Split(string(b), "\n") {
		if v, ok := strings.CutPrefix(strings.TrimSpace(ln), "JIRA_TOKEN="); ok {
			return v
		}
	}
	return ""
}

func (j *Service) writeToken(id, token string) error {
	if err := os.MkdirAll(j.dir, 0o700); err != nil {
		return err
	}
	return os.WriteFile(j.tokenPath(id), []byte("JIRA_TOKEN="+token+"\n"), 0o600)
}

// cleanSite acepta solo Jira Cloud por https: el servidor va a hacer pedidos a esa dirección con tus credenciales, así
// que no se le puede pasar cualquier host.
func (j *Service) cleanSite(s string) (string, error) {
	s = strings.TrimRight(strings.TrimSpace(s), "/")
	if s != "" && !strings.Contains(s, "://") {
		s = "https://" + s
	}
	u, err := url.Parse(s)
	if err != nil || u.Host == "" || u.Path != "" || u.RawQuery != "" || u.User != nil {
		return "", errors.New("el sitio debe ser algo como https://empresa.atlassian.net")
	}
	if !j.anySite && (u.Scheme != "https" || !strings.HasSuffix(u.Hostname(), jiraSiteSuffix) || u.Port() != "") {
		return "", errors.New("el sitio debe ser de Jira Cloud: https://empresa" + jiraSiteSuffix)
	}
	return u.Scheme + "://" + u.Host, nil
}

func CleanFields(name, color, email string) (string, string, string, error) {
	name, email = strings.TrimSpace(name), strings.TrimSpace(email)
	if name == "" || len([]rune(name)) > jiraNameMax {
		return "", "", "", fmt.Errorf("el nombre es obligatorio (hasta %d caracteres)", jiraNameMax)
	}
	if color == "" {
		color = "#7aa2f7"
	}
	if !jiraColorRe.MatchString(color) {
		return "", "", "", errors.New("el color debe ser como #7aa2f7")
	}
	if !strings.Contains(email, "@") || len(email) > 200 {
		return "", "", "", errors.New("falta el correo de Atlassian")
	}
	return name, color, email, nil
}

func CleanToken(t string) (string, error) {
	t = strings.TrimSpace(t)
	if t == "" || len(t) > jiraTokenMax || strings.ContainsAny(t, "\r\n") {
		return "", errors.New("el token de API es obligatorio")
	}
	return t, nil
}

// ---------------------------------------------------------------- cliente de Jira

type APIError struct {
	status int
	msg    string
}

func (e *APIError) Error() string { return e.msg }

// get hace un GET autenticado a la API de Jira. Los errores se traducen a un texto que sirve para actuar; nunca
// incluyen el token ni el cuerpo que devolvió Jira.
func (j *Service) get(ctx context.Context, site, email, token, path string, q url.Values, out any) error {
	req, err := http.NewRequestWithContext(ctx, "GET", site+path, nil)
	if err != nil {
		return err
	}
	if q != nil {
		req.URL.RawQuery = q.Encode()
	}
	req.SetBasicAuth(email, token)
	req.Header.Set("Accept", "application/json")
	return j.run(req, out)
}

// run ejecuta el pedido y traduce los errores de Jira a un texto que sirve para actuar.
func (j *Service) run(req *http.Request, out any) error {
	res, err := j.hc.Do(req)
	if err != nil {
		return &APIError{0, "no se pudo conectar con Jira: revisá el sitio y la red"}
	}
	defer res.Body.Close()
	switch {
	case res.StatusCode == 401:
		return &APIError{401, "token inválido o vencido, o el correo no coincide"}
	case res.StatusCode == 403:
		return &APIError{403, "Jira rechazó el acceso (permisos del token)"}
	case res.StatusCode == 404:
		return &APIError{404, "no se encontró en Jira: revisá el sitio o la tarjeta"}
	case res.StatusCode == 429:
		return &APIError{429, "Jira pide esperar un poco (demasiados pedidos)"}
	case res.StatusCode >= 300:
		return &APIError{res.StatusCode, fmt.Sprintf("Jira respondió %d", res.StatusCode)}
	}
	if out == nil || res.StatusCode == http.StatusNoContent {
		return nil
	}
	return json.NewDecoder(io.LimitReader(res.Body, jiraMaxBody)).Decode(out)
}

type Check struct {
	OK       bool   `json:"ok"`
	User     string `json:"user,omitempty"`
	Projects int    `json:"projects,omitempty"`
	Error    string `json:"error,omitempty"`
}

// check prueba la conexión: quién sos y cuántos proyectos ve el token.
func (j *Service) check(ctx context.Context, site, email, token string) Check {
	var me struct {
		DisplayName string `json:"displayName"`
	}
	if err := j.get(ctx, site, email, token, "/rest/api/3/myself", nil, &me); err != nil {
		return Check{Error: err.Error()}
	}
	out := Check{OK: true, User: me.DisplayName}
	var pr struct {
		Total int `json:"total"`
	}
	if j.get(ctx, site, email, token, "/rest/api/3/project/search", url.Values{"maxResults": {"1"}}, &pr) == nil {
		out.Projects = pr.Total
	}
	return out
}

type jiraSearch struct {
	Issues []struct {
		ID     string `json:"id"`
		Key    string `json:"key"`
		Fields struct {
			Summary string `json:"summary"`
			Status  struct {
				Name     string `json:"name"`
				Category struct {
					Key string `json:"key"`
				} `json:"statusCategory"`
			} `json:"status"`
			Priority struct {
				Name string `json:"name"`
			} `json:"priority"`
			IssueType struct {
				Name string `json:"name"`
			} `json:"issuetype"`
			Project struct {
				Key  string `json:"key"`
				Name string `json:"name"`
			} `json:"project"`
			Assignee *struct {
				DisplayName string `json:"displayName"`
			} `json:"assignee"`
			Labels     []string `json:"labels"`
			Updated    string   `json:"updated"`
			Resolution string   `json:"resolutiondate"`
			CatChanged string   `json:"statuscategorychangedate"`
		} `json:"fields"`
	} `json:"issues"`
}

// jiraTime lee las fechas de Jira ("2026-10-22T10:15:30.123-0300").
func jiraTime(s string) int64 {
	for _, layout := range []string{"2006-01-02T15:04:05.000-0700", time.RFC3339} {
		if t, err := time.Parse(layout, s); err == nil {
			return t.UnixMilli()
		}
	}
	return 0
}

// Category pasa la categoría de estado de Jira a las tres columnas del tablero.
func Category(key string) string {
	switch key {
	case "done":
		return "done"
	case "indeterminate":
		return "doing"
	}
	return "todo"
}

// issues trae las tarjetas asignadas a la persona: las sin resolver y las resueltas en los últimos días.
func (j *Service) issues(ctx context.Context, a Account, token string) ([]Issue, error) {
	hide := ""
	if len(a.Hidden) > 0 {
		hide = " AND project NOT IN (" + strings.Join(a.Hidden, ",") + ")"
	}
	jql := fmt.Sprintf("assignee = currentUser()%s AND (statusCategory != Done OR resolved >= -%dd) ORDER BY updated DESC", hide, jiraDoneDays)
	out, ids, err := j.searchJQL(ctx, a, token, jql, jiraMaxIssues)
	if err != nil {
		return nil, err
	}
	at := make(map[string]int, len(ids)) // id de la tarjeta → posición en out
	for n, id := range ids {
		at[id] = n
	}
	// La fecha de la categoría solo cambia entre por hacer, en curso y hecho; el historial dice cuándo pasó a «En pruebas».
	for id, ms := range j.statusChanges(ctx, a, token, ids) {
		if i, ok := at[id]; ok {
			out[i].StatusChanged = ms
		}
	}
	return out, nil
}

// searchJQL corre una consulta y pasa cada resultado a Issue. Devuelve también los id internos de Jira, en el mismo orden,
// para quien necesite pedir algo más de esas tarjetas (el historial de estados).
func (j *Service) searchJQL(ctx context.Context, a Account, token, jql string, max int) ([]Issue, []string, error) {
	var res jiraSearch
	q := url.Values{"jql": {jql}, "maxResults": {fmt.Sprint(max)},
		"fields": {"summary,status,priority,issuetype,project,assignee,labels,updated,resolutiondate,statuscategorychangedate"}}
	if err := j.get(ctx, a.Site, a.Email, token, "/rest/api/3/search/jql", q, &res); err != nil {
		return nil, nil, err
	}
	out := make([]Issue, 0, len(res.Issues))
	ids := make([]string, 0, len(res.Issues))
	for _, it := range res.Issues {
		f := it.Fields
		is := Issue{Key: it.Key, Summary: f.Summary, Status: f.Status.Name, Category: Category(f.Status.Category.Key),
			Priority: f.Priority.Name, Type: f.IssueType.Name, Project: f.Project.Key, ProjectName: f.Project.Name,
			Updated: jiraTime(f.Updated), Resolved: jiraTime(f.Resolution), StatusChanged: jiraTime(f.CatChanged),
			URL: a.Site + "/browse/" + it.Key, Labels: f.Labels}
		if f.Assignee != nil {
			is.Assignee = f.Assignee.DisplayName
		}
		out = append(out, is)
		ids = append(ids, it.ID)
	}
	return out, ids, nil
}

// ---------------------------------------------------------------- API local

func (j *Service) find(id string) (Account, bool) {
	for _, a := range j.accounts {
		if a.ID == id {
			return a, true
		}
	}
	return Account{}, false
}

type Body struct {
	Name       string    `json:"name"`
	Color      string    `json:"color"`
	Site       string    `json:"site"`
	Email      string    `json:"email"`
	Token      *string   `json:"token"`
	Alerts     *Alerts   `json:"alerts"`
	Hidden     *[]string `json:"hidden"`
	Workspaces *[]string `json:"workspaces"`
}

type IssuesResp struct {
	Issues    []Issue `json:"issues"`
	FetchedAt int64   `json:"fetchedAt"`
	Error     string  `json:"error,omitempty"`
}

type Project struct {
	Key    string `json:"key"`
	Name   string `json:"name"`
	Hidden bool   `json:"hidden"`
	Mine   int    `json:"mine"` // tarjetas sin terminar asignadas a vos en este proyecto
}

// projectList lista los proyectos que la cuenta puede ver y cuántas tarjetas tuyas tiene cada uno, para elegir cuáles traer.
// Es solo para configurar: va a Jira cada vez, no en cada refresco.
func (j *Service) projectList(ctx context.Context, site, email, token string, hidden []string) ([]Project, error) {
	hid := map[string]bool{}
	for _, k := range hidden {
		hid[k] = true
	}
	out := []Project{}
	idx := map[string]int{}
	for start := 0; start < 500; start += 100 {
		var res struct {
			Values []struct {
				Key  string `json:"key"`
				Name string `json:"name"`
			} `json:"values"`
			IsLast bool `json:"isLast"`
		}
		q := url.Values{"maxResults": {"100"}, "startAt": {fmt.Sprint(start)}, "orderBy": {"key"}}
		if err := j.get(ctx, site, email, token, "/rest/api/3/project/search", q, &res); err != nil {
			return nil, err
		}
		for _, p := range res.Values {
			idx[p.Key] = len(out)
			out = append(out, Project{Key: p.Key, Name: p.Name, Hidden: hid[p.Key]})
		}
		if res.IsLast || len(res.Values) == 0 {
			break
		}
	}
	// Un solo pedido con todas tus tarjetas abiertas, contadas por proyecto. Si falla no es grave: la lista sale sin cuentas.
	var mine jiraSearch
	q := url.Values{"jql": {"assignee = currentUser() AND statusCategory != Done"}, "maxResults": {fmt.Sprint(jiraMaxIssues)}, "fields": {"project"}}
	if err := j.get(ctx, site, email, token, "/rest/api/3/search/jql", q, &mine); err == nil {
		for _, it := range mine.Issues {
			if n, ok := idx[it.Fields.Project.Key]; ok {
				out[n].Mine++
			}
		}
	}
	// Los que tienen tarjetas tuyas primero; después, por clave.
	sort.SliceStable(out, func(a, b int) bool {
		if (out[a].Mine > 0) != (out[b].Mine > 0) {
			return out[a].Mine > 0
		}
		return out[a].Key < out[b].Key
	})
	return out, nil
}

type Probe struct {
	Check
	List []Project `json:"list"`
}

// changed avisa a las ventanas que algo cambió. Es un gancho que pone quien arma el servicio: así este paquete no sabe
// nada de ventanas ni de Hub.
func (j *Service) changed() {
	if j.onChange != nil {
		j.onChange()
	}
}

// HasAccount dice si existe una cuenta con ese id. Lo usa app para validar antes de vincular o abrir una tarjeta, sin
// tener que conocer el candado ni cómo se guardan las cuentas.
func (j *Service) HasAccount(id string) bool {
	j.mu.Lock()
	defer j.mu.Unlock()
	_, ok := j.find(id)
	return ok
}

// ErrNoAccount: la cuenta no existe o no tiene token guardado.
var ErrNoAccount = errors.New("cuenta de Jira inexistente o sin token")

// CardDetail trae el detalle de una tarjeta de la cuenta indicada.
func (j *Service) CardDetail(ctx context.Context, accountID, key string) (Detail, error) {
	j.mu.Lock()
	ac, ok := j.find(accountID)
	tk := j.readToken(ac.ID)
	j.mu.Unlock()
	if !ok || tk == "" {
		return Detail{}, ErrNoAccount
	}
	return j.detail(ctx, ac, tk, key)
}
