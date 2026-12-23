package jira

import (
	"context"
	"errors"
	"net/url"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"
)

// Búsqueda de la vista de lista: los mismos filtros que la pestaña de tareas de Orca (buildJiraPresetJql). A diferencia de
// AccountIssues, que trae siempre «lo mío» para el contador y las novedades, acá cada filtro es otra consulta a Jira: no se
// cachea, porque la vista la pide solo cuando cambia un filtro o se toca «Actualizar».

// Presets de la lista. keys son las tarjetas que tienen una sesión vinculada: la pantalla manda sus claves.
const (
	PresetAssigned = "assigned"
	PresetReported = "reported"
	PresetAll      = "all"
	PresetDone     = "done"
	PresetKeys     = "keys"
)

// Filter es lo que elige la barra de la lista.
type Filter struct {
	Preset string
	Text   string
	Sprint bool     // solo los sprints abiertos
	Keys   []string // para PresetKeys
}

const (
	searchMax  = 100
	maxTextLen = 200
	maxKeys    = 100
)

func jqlQuote(s string) string {
	return `"` + strings.ReplaceAll(strings.ReplaceAll(s, `\`, `\\`), `"`, `\"`) + `"`
}

// Lo que se tipea en el buscador y se parece a una clave sin serlo. «896» es el número de una tarjeta de algún proyecto;
// «WEB-» es el principio de una clave («WEB-89» ya es una clave entera y se busca como tal). Ninguno de los dos lo encuentra «text ~»: Jira no busca la clave dentro del
// texto, así que «896» no traía nada e «ia-» traía cualquier tarjeta que dijera «IA».
var (
	soloNumero = regexp.MustCompile(`^[0-9]{1,7}$`)
	claveParte = regexp.MustCompile(`^([A-Z][A-Z0-9_]{1,19})-$`)
)

// NeedsProjects dice si el texto necesita la lista de proyectos para armar la consulta (ver buildJQL).
func NeedsProjects(text string) bool {
	up := strings.ToUpper(strings.TrimSpace(text))
	return soloNumero.MatchString(up) || claveParte.MatchString(up)
}

// buildJQL arma la consulta. ok=false cuando no hay nada que buscar (preset de sesiones sin ninguna): no vale la pena
// preguntarle a Jira. hidden son los proyectos que la cuenta oculta; ya vienen validados por CleanHidden. projects son las
// claves de los proyectos visibles: solo hacen falta cuando NeedsProjects (si no, puede ir nil).
func buildJQL(f Filter, hidden, projects []string) (jql string, ok bool, err error) {
	text := strings.TrimSpace(f.Text)
	if len(text) > maxTextLen {
		return "", false, inputErr("la búsqueda es demasiado larga")
	}
	// Lo que se tipea busca dentro de lo filtrado (pestaña, sprint y proyectos ocultos), nunca en todo Jira: los proyectos que se
	// ven ya los eligió la persona. Una clave es esa tarjeta; un número, la tarjeta con ese número en cada proyecto visible (Jira
	// no se queja de las claves que no existen dentro de un «key in»); el principio de una clave, ese proyecto. Lo que no se
	// resuelve así es texto: con más proyectos que maxKeys el «key in» sería enorme, y «project =» con un proyecto que no existe
	// es un error de Jira.
	var busca string
	up := strings.ToUpper(text)
	switch m := claveParte.FindStringSubmatch(up); {
	case KeyRe.MatchString(up):
		busca = "key = " + jqlQuote(up)
	case soloNumero.MatchString(up) && len(projects) > 0 && len(projects) <= maxKeys:
		ks := make([]string, 0, len(projects))
		for _, p := range projects {
			ks = append(ks, jqlQuote(p+"-"+up))
		}
		busca = "key in (" + strings.Join(ks, ", ") + ")"
	case m != nil && slices.Contains(projects, m[1]):
		busca = "project = " + jqlQuote(m[1])
	case text != "":
		busca = "text ~ " + jqlQuote(text)
	}
	var c []string
	switch f.Preset {
	case PresetAssigned, "":
		c = append(c, "assignee = currentUser()", "statusCategory != Done")
	case PresetReported:
		c = append(c, "reporter = currentUser()", "statusCategory != Done")
	case PresetAll:
		c = append(c, "statusCategory != Done")
	case PresetDone:
		c = append(c, "assignee = currentUser()", "statusCategory = Done")
	case PresetKeys:
		if len(f.Keys) > maxKeys {
			return "", false, inputErr("demasiadas claves")
		}
		ks := make([]string, 0, len(f.Keys))
		for _, k := range f.Keys {
			k = strings.ToUpper(strings.TrimSpace(k))
			if !KeyRe.MatchString(k) {
				return "", false, inputErr("clave de tarjeta inválida")
			}
			ks = append(ks, jqlQuote(k))
		}
		if len(ks) == 0 {
			return "", false, nil
		}
		c = append(c, "key in ("+strings.Join(ks, ", ")+")")
	default:
		return "", false, inputErr("filtro desconocido")
	}
	if len(hidden) > 0 {
		c = append(c, "project NOT IN ("+strings.Join(hidden, ",")+")")
	}
	if f.Sprint {
		c = append(c, "sprint in openSprints()")
	}
	if busca != "" {
		c = append(c, busca)
	}
	return strings.Join(c, " AND ") + " ORDER BY updated DESC", true, nil
}

// Search trae las tarjetas del filtro. Igual que AccountIssues, un error de Jira (o la falta de token) viaja dentro de la
// respuesta y no como error: la pantalla lo muestra en la lista y deja reintentar.
func (j *Service) Search(ctx context.Context, id string, f Filter) (IssuesResp, error) {
	ac, tk, err := j.acctToken(id)
	if errors.Is(err, ErrNoToken) {
		return IssuesResp{Issues: []Issue{}, Error: err.Error()}, nil
	}
	if err != nil {
		return IssuesResp{}, err
	}
	var projects []string
	if NeedsProjects(f.Text) {
		// Sin la lista (Jira no responde) se sigue con la búsqueda de texto de siempre: no es motivo para no buscar.
		projects, _ = j.projectKeys(ctx, id, ac, tk)
	}
	jql, ok, err := buildJQL(f, ac.Hidden, projects)
	if err != nil {
		return IssuesResp{}, err
	}
	now := time.Now().UnixMilli()
	if !ok {
		return IssuesResp{Issues: []Issue{}, FetchedAt: now}, nil
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	list, _, err := j.searchJQL(ctx, ac, tk, jql, searchMax)
	if err != nil {
		return IssuesResp{Issues: []Issue{}, Error: err.Error()}, nil
	}
	return IssuesResp{Issues: list, FetchedAt: now}, nil
}

// projKeysTTL es cuánto se reusa la lista de proyectos para el buscador: cambia muy de vez en cuando y pedirla en cada tecla
// sumaría una consulta a Jira por búsqueda.
const projKeysTTL = 10 * time.Minute

type projKeysEntry struct {
	keys []string
	at   time.Time
}

// projectKeys son las claves de los proyectos que ve la cuenta, sin los ocultos. Solo las claves: no cuenta tarjetas como
// projectList, que es para Ajustes.
func (j *Service) projectKeys(ctx context.Context, id string, ac Account, tk string) ([]string, error) {
	j.mu.Lock()
	e, hit := j.projKeys[id]
	j.mu.Unlock()
	if hit && time.Since(e.at) < projKeysTTL {
		return e.keys, nil
	}
	hid := map[string]bool{}
	for _, k := range ac.Hidden {
		hid[k] = true
	}
	ctx, cancel := context.WithTimeout(ctx, Timeout)
	defer cancel()
	keys := []string{}
	for start := 0; start < 500; start += 100 {
		var res struct {
			Values []struct {
				Key string `json:"key"`
			} `json:"values"`
			IsLast bool `json:"isLast"`
		}
		q := url.Values{"maxResults": {"100"}, "startAt": {strconv.Itoa(start)}, "orderBy": {"key"}}
		if err := j.get(ctx, ac.Site, ac.Email, tk, "/rest/api/3/project/search", q, &res); err != nil {
			return nil, err
		}
		for _, p := range res.Values {
			// La clave viaja dentro de la consulta: solo se usa si tiene la forma de una clave de Jira.
			if up := strings.ToUpper(p.Key); !hid[up] && KeyRe.MatchString(up+"-1") {
				keys = append(keys, up)
			}
		}
		if res.IsLast || len(res.Values) == 0 {
			break
		}
	}
	j.mu.Lock()
	if j.projKeys == nil {
		j.projKeys = map[string]projKeysEntry{}
	}
	j.projKeys[id] = projKeysEntry{keys: keys, at: time.Now()}
	j.mu.Unlock()
	return keys, nil
}
