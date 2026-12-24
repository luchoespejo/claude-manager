package jira

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/url"
	"regexp"
	"strings"
)

// Detalle de una tarjeta y lo único que se escribe en Jira: cambiar el estado y reasignar. Toda escritura exige
// "confirm": true en el cuerpo (la interfaz pregunta antes) y no hay nada más: ni crear, ni borrar, ni comentar. Las rutas
// son solo de la PC (no están en remoteAllowed).

var (
	KeyRe   = regexp.MustCompile(`^[A-Z][A-Z0-9_]{1,19}-[0-9]{1,7}$`)
	TransRe = regexp.MustCompile(`^[0-9]{1,8}$`)
	AcctRe  = regexp.MustCompile(`^[0-9A-Za-z:_-]{1,128}$`)
)

const (
	jiraDescMax   = 8000 // caracteres de la descripción que se leen
	jiraPromptMax = 1500 // caracteres de la descripción que van al primer mensaje: más texto, más consumo
)

// Detail es la tarjeta completa para mostrarla y para armar la sesión que se abre con ella.
type Detail struct {
	Issue
	Description string   `json:"description"`
	Assignee    string   `json:"assignee,omitempty"`
	AssigneeID  string   `json:"assigneeId,omitempty"`
	Labels      []string `json:"labels,omitempty"`
	Branch      string   `json:"branch"` // nombre sugerido para la rama de trabajo
	Prompt      string   `json:"prompt"` // primer mensaje sugerido para claude
}

// ---------------------------------------------------------------- ADF (el formato de texto de Jira)

type adfNode struct {
	Type    string    `json:"type"`
	Text    string    `json:"text"`
	Content []adfNode `json:"content"`
}

// adfText pasa el formato de documento de Jira (ADF) a texto plano: lo suficiente para leerlo y para dárselo a claude.
func adfText(raw json.RawMessage) string {
	if len(raw) == 0 || string(raw) == "null" {
		return ""
	}
	var plain string
	if json.Unmarshal(raw, &plain) == nil { // versiones viejas de la API devuelven texto
		return strings.TrimSpace(plain)
	}
	var doc adfNode
	if json.Unmarshal(raw, &doc) != nil {
		return ""
	}
	var b strings.Builder
	adfWrite(&b, doc, "")
	return strings.TrimSpace(regexp.MustCompile(`\n{3,}`).ReplaceAllString(b.String(), "\n\n"))
}

func adfWrite(b *strings.Builder, n adfNode, prefix string) {
	switch n.Type {
	case "text":
		b.WriteString(n.Text)
		return
	case "hardBreak":
		b.WriteString("\n")
		return
	case "mention", "emoji", "status", "inlineCard":
		if n.Text != "" {
			b.WriteString(n.Text)
		}
		return
	case "rule":
		b.WriteString("\n---\n")
		return
	case "listItem":
		var item strings.Builder
		for _, c := range n.Content {
			adfWrite(&item, c, prefix)
		}
		b.WriteString("\n• " + strings.TrimSpace(item.String()))
		return
	}
	block := n.Type == "paragraph" || n.Type == "heading" || n.Type == "codeBlock" || n.Type == "blockquote"
	if block {
		b.WriteString("\n")
	}
	for _, c := range n.Content {
		adfWrite(b, c, prefix)
	}
	if block {
		b.WriteString("\n")
	}
}

// ---------------------------------------------------------------- nombre de rama y primer mensaje

var kebabFold = strings.NewReplacer("á", "a", "é", "e", "í", "i", "ó", "o", "ú", "u", "ü", "u", "ñ", "n",
	"Á", "a", "É", "e", "Í", "i", "Ó", "o", "Ú", "u", "Ü", "u", "Ñ", "n")

// suggestBranch arma <tipo>/<CLAVE>-<título-en-kebab>, la convención de ramas: solo los bugs son `fix`; todo lo demás (historia, tarea, subtarea) es `feat`.
func suggestBranch(issueType, key, summary string) string {
	kind := "feat"
	switch strings.ToLower(issueType) {
	case "bug", "error", "incidencia", "incident":
		kind = "fix"
	}
	slug := regexp.MustCompile(`[^a-z0-9]+`).ReplaceAllString(strings.ToLower(kebabFold.Replace(summary)), "-")
	slug = strings.Trim(slug, "-")
	if len(slug) > 48 {
		slug = slug[:48]
		if i := strings.LastIndex(slug, "-"); i > 20 {
			slug = slug[:i]
		}
		slug = strings.Trim(slug, "-")
	}
	if slug == "" {
		return kind + "/" + key
	}
	return kind + "/" + key + "-" + slug
}

// FirstMessage es el primer mensaje que se le deja a claude: lo justo para empezar, sin volcar la tarjeta entera. Va en el idioma de la
// persona porque claude contesta en el mismo.
func (d Detail) FirstMessage(ingles bool) string {
	inicio, prioridad, descripcion, cierre := "Trabajamos la tarjeta %s de Jira.\nTítulo: %s\nEstado: %s", " · Prioridad: %s", "\nDescripción:\n%s\n",
		"\nRama sugerida: %s\nLeé la tarjeta, mirá el código relacionado y proponeme un plan antes de cambiar nada."
	if ingles {
		inicio, prioridad, descripcion, cierre = "We're working on Jira issue %s.\nTitle: %s\nStatus: %s", " · Priority: %s", "\nDescription:\n%s\n",
			"\nSuggested branch: %s\nRead the issue, look at the related code and propose a plan before changing anything."
	}
	var b strings.Builder
	fmt.Fprintf(&b, inicio, d.Key, d.Summary, d.Status)
	if d.Priority != "" {
		fmt.Fprintf(&b, prioridad, d.Priority)
	}
	b.WriteString("\n")
	if desc := []rune(d.Description); len(desc) > 0 {
		if len(desc) > jiraPromptMax {
			desc = append(desc[:jiraPromptMax], '…')
		}
		fmt.Fprintf(&b, descripcion, string(desc))
	}
	fmt.Fprintf(&b, cierre, d.Branch)
	return b.String()
}

// ---------------------------------------------------------------- cliente

// send hace un pedido con cuerpo JSON (para las dos escrituras permitidas).
func (j *Service) send(ctx context.Context, method, site, email, token, path string, body any, out any) error {
	b, err := json.Marshal(body)
	if err != nil {
		return err
	}
	req, err := http.NewRequestWithContext(ctx, method, site+path, bytes.NewReader(b))
	if err != nil {
		return err
	}
	req.SetBasicAuth(email, token)
	req.Header.Set("Accept", "application/json")
	req.Header.Set("Content-Type", "application/json")
	return j.run(req, out)
}

type jiraIssueRaw struct {
	ID     string `json:"id"`
	Key    string `json:"key"`
	Fields struct {
		Summary     string          `json:"summary"`
		Description json.RawMessage `json:"description"`
		Status      struct {
			Name     string `json:"name"`
			Category struct {
				Key string `json:"key"`
			} `json:"statusCategory"`
		} `json:"status"`
		Priority  struct{ Name string }      `json:"priority"`
		IssueType struct{ Name string }      `json:"issuetype"`
		Project   struct{ Key, Name string } `json:"project"`
		Assignee  *struct {
			AccountID   string `json:"accountId"`
			DisplayName string `json:"displayName"`
		} `json:"assignee"`
		Labels     []string `json:"labels"`
		Updated    string   `json:"updated"`
		Resolution string   `json:"resolutiondate"`
		CatChanged string   `json:"statuscategorychangedate"`
	} `json:"fields"`
}

func (j *Service) detail(ctx context.Context, a Account, token, key string) (Detail, error) {
	var raw jiraIssueRaw
	q := url.Values{"fields": {"summary,description,status,priority,issuetype,project,assignee,labels,updated,resolutiondate"}}
	if err := j.get(ctx, a.Site, a.Email, token, "/rest/api/3/issue/"+key, q, &raw); err != nil {
		return Detail{}, err
	}
	f := raw.Fields
	d := Detail{Issue: Issue{Key: raw.Key, Summary: f.Summary, Status: f.Status.Name, Category: Category(f.Status.Category.Key),
		Priority: f.Priority.Name, Type: f.IssueType.Name, Project: f.Project.Key, ProjectName: f.Project.Name,
		Updated: jiraTime(f.Updated), Resolved: jiraTime(f.Resolution), StatusChanged: jiraTime(f.CatChanged), URL: a.Site + "/browse/" + raw.Key},
		Description: adfText(f.Description), Labels: f.Labels}
	if ms, ok := j.statusChanges(ctx, a, token, []string{raw.ID})[raw.ID]; ok {
		d.StatusChanged = ms
	}
	if r := []rune(d.Description); len(r) > jiraDescMax {
		d.Description = string(r[:jiraDescMax]) + "…"
	}
	if f.Assignee != nil {
		d.Assignee, d.AssigneeID = f.Assignee.DisplayName, f.Assignee.AccountID
	}
	d.Branch = suggestBranch(d.Type, d.Key, d.Summary)
	d.Prompt = d.FirstMessage(false)
	return d, nil
}

// ---------------------------------------------------------------- handlers

type Transition struct {
	ID       string `json:"id"`
	Name     string `json:"name"`
	To       string `json:"to"`
	Category string `json:"category"`
}

// forget descarta lo que se recordaba de una cuenta tras escribir en ella, para que la próxima lectura traiga lo nuevo.
func (j *Service) forget(id string) {
	j.mu.Lock()
	delete(j.cache, id)
	j.mu.Unlock()
}

type Person struct {
	AccountID string `json:"accountId"`
	Name      string `json:"name"`
}
