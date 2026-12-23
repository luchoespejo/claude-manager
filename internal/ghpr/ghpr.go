package ghpr

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Pull requests abiertos de un repo, para verlos sin salir a GitHub ni al correo. Se usa `gh` (ya logueado en la PC). Lo
// único que escribe en GitHub está en actions.go (revisar y mergear), y solo cuando la persona lo confirma en la interfaz.
// Este paquete no conoce HTTP ni sesiones: recibe la raíz del repo o dueño/repo y devuelve datos o un error tipificado.
//
// Varias sesiones pueden compartir carpeta: la consulta se cachea por raíz del repo, así una segunda sesión no
// vuelve a pegarle a GitHub.

const (
	ghTimeout = 30 * time.Second
	prsTTL    = 60 * time.Second
	prsMax    = 30
)

// runGh corre gh sin shell, con timeout y sin nada interactivo ni colores.
func runGh(dir string, args ...string) ([]byte, error) {
	ctx, cancel := context.WithTimeout(context.Background(), ghTimeout)
	defer cancel()
	cmd := exec.CommandContext(ctx, "gh", args...)
	cmd.Dir = dir
	cmd.Env = append(cleanEnv(), "GH_PROMPT_DISABLED=1", "GH_NO_UPDATE_NOTIFIER=1", "NO_COLOR=1", "GH_PAGER=cat")
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	out, err := cmd.Output()
	if ctx.Err() != nil {
		return out, errors.New("gh tardó más de " + ghTimeout.String())
	}
	if err != nil {
		var nf *exec.Error
		if errors.As(err, &nf) {
			return out, errors.New("gh no está instalado en la PC")
		}
		msg := strings.TrimSpace(stderr.String())
		if msg == "" {
			msg = err.Error()
		}
		return out, errors.New(msg)
	}
	return out, nil
}

// PRView es un PR como lo muestra el panel: lo justo para decidir si hay que mirarlo.
type PRView struct {
	Number    int    `json:"number"`
	Title     string `json:"title"`
	Author    string `json:"author"`
	Head      string `json:"head"`
	Base      string `json:"base"`
	Draft     bool   `json:"draft"`
	Review    string `json:"review"` // approved | changes | required | "" (sin decisión)
	Checks    string `json:"checks"` // success | failure | pending | none
	Conflicts bool   `json:"conflicts"`
	Additions int    `json:"additions"`
	Deletions int    `json:"deletions"`
	Files     int    `json:"files"`
	Updated   string `json:"updated"`
	URL       string `json:"url"`
	Body      string `json:"body,omitempty"`
}

type ghPR struct {
	Number      int    `json:"number"`
	Title       string `json:"title"`
	Body        string `json:"body"`
	URL         string `json:"url"`
	IsDraft     bool   `json:"isDraft"`
	HeadRefName string `json:"headRefName"`
	BaseRefName string `json:"baseRefName"`
	UpdatedAt   string `json:"updatedAt"`
	Additions   int    `json:"additions"`
	Deletions   int    `json:"deletions"`
	ChangedFile int    `json:"changedFiles"`
	Merge       string `json:"mergeStateStatus"`
	Decision    string `json:"reviewDecision"`
	Author      struct {
		Login string `json:"login"`
	} `json:"author"`
	Checks []struct {
		State      string `json:"state"`      // StatusContext: SUCCESS | FAILURE | ERROR | PENDING
		Status     string `json:"status"`     // CheckRun: COMPLETED | IN_PROGRESS | QUEUED
		Conclusion string `json:"conclusion"` // CheckRun: SUCCESS | FAILURE | NEUTRAL | SKIPPED | ...
	} `json:"statusCheckRollup"`
}

const prFields = "number,title,body,url,isDraft,headRefName,baseRefName,updatedAt,additions,deletions,changedFiles,mergeStateStatus,reviewDecision,author,statusCheckRollup"

// summarizeChecks reduce los checks de un PR a un solo estado: cualquier falla gana, después lo pendiente.
func summarizeChecks(g ghPR) string {
	if len(g.Checks) == 0 {
		return "none"
	}
	pending := false
	for _, c := range g.Checks {
		switch {
		case c.State == "FAILURE" || c.State == "ERROR",
			c.Conclusion == "FAILURE" || c.Conclusion == "TIMED_OUT" || c.Conclusion == "CANCELLED" || c.Conclusion == "STARTUP_FAILURE" || c.Conclusion == "ACTION_REQUIRED":
			return "failure"
		case c.State == "PENDING" || c.State == "EXPECTED",
			c.Status != "" && c.Status != "COMPLETED":
			pending = true
		}
	}
	if pending {
		return "pending"
	}
	return "success"
}

func (g ghPR) view(withBody bool) PRView {
	v := PRView{
		Number: g.Number, Title: g.Title, Author: g.Author.Login, Head: g.HeadRefName, Base: g.BaseRefName,
		Draft: g.IsDraft, Checks: summarizeChecks(g), Conflicts: g.Merge == "DIRTY",
		Additions: g.Additions, Deletions: g.Deletions, Files: g.ChangedFile, Updated: g.UpdatedAt, URL: g.URL,
	}
	switch g.Decision {
	case "APPROVED":
		v.Review = "approved"
	case "CHANGES_REQUESTED":
		v.Review = "changes"
	case "REVIEW_REQUIRED":
		v.Review = "required"
	}
	if withBody {
		v.Body = g.Body
	}
	return v
}

// cleanEnv es el entorno del proceso sin las variables propias del manager (CPM_ y CPM3_): un gh que arranca desde acá
// no tiene por qué heredar la clave ni el puerto. Se copia de a propósito, para que este paquete no dependa de nadie.
func cleanEnv() []string {
	var env []string
	for _, kv := range os.Environ() {
		if !strings.HasPrefix(kv, "CPM_") && !strings.HasPrefix(kv, "CPM3_") {
			env = append(env, kv)
		}
	}
	return env
}

// ErrBadNumber: el número de PR no es un entero positivo. Se rechaza antes de llamar a gh.
var ErrBadNumber = errors.New("número de PR inválido")

// GhError es una falla de gh o de GitHub (no está instalado, tardó de más, respuesta ilegible), no un dato mal pedido.
type GhError struct{ Err error }

func (e *GhError) Error() string { return e.Err.Error() }
func (e *GhError) Unwrap() error { return e.Err }

func ghErr(msg string) error { return &GhError{errors.New(msg)} }

// List es lo que devuelve el listado. Que no haya remoto de GitHub o `gh` no es un fallo del servidor: el motivo viaja en
// Error y el panel lo muestra. At (milisegundos) solo está cuando la lista salió bien.
type List struct {
	Repo  bool     `json:"repo"`
	PRs   []PRView `json:"prs"`
	Error string   `json:"error,omitempty"`
	At    int64    `json:"at,omitempty"`
}

// Detail es un PR con su descripción y el diff (cortado si es enorme). DiffError explica por qué no hay diff.
type Detail struct {
	PR        PRView `json:"pr"`
	Diff      string `json:"diff"`
	DiffError string `json:"diffError,omitempty"`
}

type entry struct {
	at   time.Time
	data List
}

// Service consulta los PR y los cachea por raíz de repo: varias sesiones pueden compartir carpeta y la segunda no
// vuelve a pegarle a GitHub.
type Service struct {
	mu    sync.Mutex
	cache map[string]entry

	// Bandeja (inbox.go): la última respuesta, con qué ocultos se armó, y los dueños del usuario.
	inbox    Inbox
	inboxAt  time.Time
	inboxKey string
	owners   []string
	ownersAt time.Time

	// Repos de cada dueño para el selector (repos.go).
	repos map[string]reposEntry
}

func New() *Service { return &Service{cache: map[string]entry{}, repos: map[string]reposEntry{}} }

// Open lista los PR abiertos del repo en root. refresh salta el caché. Un error no se cachea: el próximo pedido reintenta.
func (s *Service) Open(root string, refresh bool) List {
	s.mu.Lock()
	e, hit := s.cache[root]
	s.mu.Unlock()
	if hit && !refresh && time.Since(e.at) < prsTTL {
		return e.data
	}
	out, err := runGh(root, "pr", "list", "--state", "open", "--limit", strconv.Itoa(prsMax), "--json", prFields)
	res := List{Repo: true, PRs: []PRView{}}
	if err != nil {
		res.Error = err.Error()
		return res
	}
	var list []ghPR
	if json.Unmarshal(out, &list) != nil {
		res.Error = "respuesta de gh ilegible"
		return res
	}
	for _, g := range list {
		res.PRs = append(res.PRs, g.view(false))
	}
	res.At = time.Now().UnixMilli()
	s.mu.Lock()
	s.cache[root] = entry{at: time.Now(), data: res}
	s.mu.Unlock()
	return res
}

// Get trae un PR: su descripción y el diff completo. Devuelve ErrBadNumber o un *GhError.
func (s *Service) Get(root string, n int) (Detail, error) {
	if n <= 0 {
		return Detail{}, ErrBadNumber
	}
	arg := strconv.Itoa(n)
	info, err := runGh(root, "pr", "view", arg, "--json", prFields)
	if err != nil {
		return Detail{}, &GhError{err}
	}
	var g ghPR
	if json.Unmarshal(info, &g) != nil {
		return Detail{}, ghErr("respuesta de gh ilegible")
	}
	diff, derr := runGh(root, "pr", "diff", arg, "--color", "never")
	d := Detail{PR: g.view(true), Diff: string(truncate(diff, maxDiff))}
	if derr != nil {
		d.DiffError = derr.Error()
	}
	return d, nil
}

const maxDiff = 400_000

func truncate(b []byte, n int) []byte {
	if len(b) <= n {
		return b
	}
	return append(b[:n:n], []byte("\n… (cortado: el diff es muy largo)\n")...)
}
