package jira

import (
	"context"
	"encoding/json"
	"fmt"
	"net/url"
	"sort"
	"strings"
	"time"
)

// Menciones: un comentario donde te arrobaron («@vos») no cambia ni el estado ni el asignado de la tarjeta, así que la
// comparación de fotos no lo ve. Se busca aparte: en cada sondeo se piden las tarjetas tocadas desde el sondeo anterior,
// se leen sus comentarios y se queda con los nuevos que nombran a esta cuenta. Lo mismo que te avisa Jira por correo.
//
// La marca de «desde cuándo» se guarda por cuenta. La PRIMERA vez solo se fija: no se avisan menciones viejas.

const (
	jiraMentionMinWindow = 5 * time.Minute
	jiraMentionMaxWindow = 7 * 24 * time.Hour // un servidor apagado una semana no pide más historia que esa
	jiraMentionExcerpt   = 160
)

type jiraMentionSearch struct {
	Issues []struct {
		Key    string `json:"key"`
		Fields struct {
			Summary string `json:"summary"`
			Comment struct {
				Comments []struct {
					ID      string `json:"id"`
					Created string `json:"created"`
					Author  struct {
						DisplayName string `json:"displayName"`
						AccountID   string `json:"accountId"`
					} `json:"author"`
					Body json.RawMessage `json:"body"`
				} `json:"comments"`
			} `json:"comment"`
		} `json:"fields"`
	} `json:"issues"`
}

// adfMentions recorre el cuerpo de un comentario (formato ADF de Jira, un árbol de nodos) buscando el nodo «mention» de
// esta cuenta. Devuelve si estaba y el texto plano para mostrar un extracto.
func adfMentions(body json.RawMessage, me string) (bool, string) {
	var root any
	if json.Unmarshal(body, &root) != nil {
		return false, ""
	}
	var found bool
	var text strings.Builder
	var walk func(n any)
	walk = func(n any) {
		m, ok := n.(map[string]any)
		if !ok {
			return
		}
		switch m["type"] {
		case "text":
			if s, ok := m["text"].(string); ok {
				text.WriteString(s)
			}
		case "mention":
			attrs, _ := m["attrs"].(map[string]any)
			if id, _ := attrs["id"].(string); id == me && me != "" {
				found = true
			}
			if s, _ := attrs["text"].(string); s != "" {
				text.WriteString(s)
			}
		case "hardBreak", "paragraph":
			text.WriteString(" ")
		}
		if kids, ok := m["content"].([]any); ok {
			for _, k := range kids {
				walk(k)
			}
		}
	}
	walk(root)
	return found, clipRunes(strings.Join(strings.Fields(text.String()), " "), jiraMentionExcerpt)
}

func clipRunes(s string, n int) string {
	r := []rune(s)
	if len(r) <= n {
		return s
	}
	return string(r[:n]) + "…"
}

// accountID es el identificador de la cuenta de Jira detrás del token; se pide una vez y se recuerda.
func (j *Service) accountID(ctx context.Context, a Account, token string) (string, error) {
	j.mu.Lock()
	id := j.meID[a.ID]
	j.mu.Unlock()
	if id != "" {
		return id, nil
	}
	var me struct {
		AccountID string `json:"accountId"`
	}
	if err := j.get(ctx, a.Site, a.Email, token, "/rest/api/3/myself", nil, &me); err != nil {
		return "", err
	}
	j.mu.Lock()
	j.meID[a.ID] = me.AccountID
	j.mu.Unlock()
	return me.AccountID, nil
}

// mentions devuelve los comentarios nuevos (creados después de `since`) donde te arrobaron, de más viejo a más nuevo.
func (j *Service) mentions(ctx context.Context, a Account, token string, since, now time.Time) ([]Event, error) {
	me, err := j.accountID(ctx, a, token)
	if err != nil || me == "" {
		return nil, err
	}
	win := now.Sub(since) + 3*time.Minute
	if win < jiraMentionMinWindow {
		win = jiraMentionMinWindow
	}
	if win > jiraMentionMaxWindow {
		win = jiraMentionMaxWindow
	}
	hide := ""
	if len(a.Hidden) > 0 {
		hide = " AND project NOT IN (" + strings.Join(a.Hidden, ",") + ")"
	}
	jql := fmt.Sprintf("updated >= -%dm%s ORDER BY updated DESC", int(win.Minutes())+1, hide)
	var res jiraMentionSearch
	q := url.Values{"jql": {jql}, "maxResults": {"50"}, "fields": {"summary,comment"}}
	if err := j.get(ctx, a.Site, a.Email, token, "/rest/api/3/search/jql", q, &res); err != nil {
		return nil, err
	}
	var out []Event
	for _, it := range res.Issues {
		for _, c := range it.Fields.Comment.Comments {
			at := jiraTime(c.Created)
			if at == 0 || at <= since.UnixMilli() || c.Author.AccountID == me {
				continue
			}
			if hit, text := adfMentions(c.Body, me); hit {
				out = append(out, Event{Kind: "mention", Key: it.Key, Summary: it.Fields.Summary, From: c.Author.DisplayName, To: text,
					URL: a.Site + "/browse/" + it.Key + "?focusedCommentId=" + c.ID, At: at})
			}
		}
	}
	// Más nuevas primero, como el resto de la lista de novedades.
	sort.SliceStable(out, func(x, y int) bool { return out[x].At > out[y].At })
	return out, nil
}
