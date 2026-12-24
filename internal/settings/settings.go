// Package settings guarda los ajustes de la ventana que sobreviven a un reinicio y los valida. Los handlers HTTP están en app.
package settings

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"sync"

	"github.com/luchoespejo/claude-manager/internal/dictation"
	"github.com/luchoespejo/claude-manager/internal/ghpr"
	"github.com/luchoespejo/claude-manager/internal/library"
	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/notify"
	"github.com/luchoespejo/claude-manager/internal/profiles"
	"github.com/luchoespejo/claude-manager/internal/remote"
)

// RuleBlock, Flow y Role viven en internal/library e internal/model; los alias dejan intactos los nombres acá.
type (
	RuleBlock = library.Block
	Flow      = library.Flow
	Role      = model.Role
)

// InputError es un ajuste inválido en lo que mandó quien llama; cualquier otro error es del disco.
type InputError struct{ Err error }

func (e *InputError) Error() string { return e.Err.Error() }
func (e *InputError) Unwrap() error { return e.Err }

// Settings son los ajustes de la ventana: apariencia, carpeta por defecto, acceso remoto, avisos y biblioteca del
// orquestador. Se guardan en settings.json dentro del runtime de la instancia (no en el navegador, así
// no se pierden si se borra el perfil de Chromium).
type Settings struct {
	Theme       string `json:"theme"`       // ver uiThemes
	Accent      string `json:"accent"`      // #rrggbb, o "" para el del tema
	FontFamily  string `json:"fontFamily"`  // meslo | jetbrains | iawriter | cascadia | fira | hack | sourcecode | plex | geist | … | system (FONTS en apariencia.js)
	FontSize    int    `json:"fontSize"`    // 10 a 22
	CursorStyle string `json:"cursorStyle"` // block | bar | underline
	CursorBlink bool   `json:"cursorBlink"`
	Scrollback  int    `json:"scrollback"` // líneas de historial por terminal
	// NoWebgl apaga la aceleración por GPU de las terminales (dibujan con el render común del navegador). Viene apagada de
	// fábrica: con varias terminales a la vez los contextos WebGL cargan la GPU y se sospecha de cuelgues del compositor.
	NoWebgl    bool   `json:"noWebgl"`
	DefaultCwd string `json:"defaultCwd"` // carpeta con la que arranca "nueva sesión"
	// GlobalWorkers: workers vivos a la vez entre todos los orquestadores, para que varios juntos no
	// agoten la cuota.
	GlobalWorkers int `json:"globalWorkers"`
	// Blocks y Roles son la biblioteca del orquestador. Un bloque es un texto corto de reglas con
	// nombre; un rol dice qué bloques lleva un worker, con qué permisos trabaja y con qué modelo.
	// Plantillas de orquestador (etapas, roles y límites) que se eligen al crear uno.
	Flows []Flow `json:"flows"`
	// Apariencia extra.
	UIZoom        int           `json:"uiZoom"`        // % de zoom de la interfaz, 70 a 150
	Lang          string        `json:"lang"`          // idioma de la interfaz: es | en | "" = el del sistema de cada pantalla
	ReducedMotion bool          `json:"reducedMotion"` // sin animaciones
	VisualStyle   string        `json:"visualStyle"`   // normal | clean
	TermTheme     string        `json:"termTheme"`     // "" = el del tema de la interfaz
	Remote        remote.Config `json:"remote"`
	Alerts        notify.Config `json:"alerts"`
	Blocks        []RuleBlock   `json:"blocks"`
	Roles         []Role        `json:"roles"`
	// Voice: dictado por voz (proveedor, modelo local, idioma). La key de Groq no va acá: vive en ~/privado/voz.
	Voice dictation.Config `json:"voice"`
	// PRs: dueños y repos que la bandeja de pull requests no muestra. Se normaliza en Validate y nunca da error: una entrada
	// rota no puede hacer que se descarten todos los ajustes al arrancar.
	PRs ghpr.Hidden `json:"prs"`
	// PRReviewers: los agentes que revisan pull requests. Igual que PRs, se normalizan y nunca dan error.
	PRReviewers []PRReviewer `json:"prReviewers"`
}

// PRReviewer es un agente revisor: una sesión de Claude que arranca con este rol (prompt), esta skill y esta cuenta. El
// revisor propone; publicar en GitHub queda siempre del lado de la persona.
type PRReviewer struct {
	Name    string `json:"name"`
	Prompt  string `json:"prompt"`            // quién es y qué mirar: «Sos un revisor senior de .NET…»
	Skill   string `json:"skill"`             // /review-pr, o vacío para revisar sin skill
	Profile string `json:"profile,omitempty"` // cuenta de Claude; vacío = la que se elija al lanzar
	Model   string `json:"model,omitempty"`
	Effort  string `json:"effort,omitempty"`
}

const (
	prReviewersMax = 30
	prPromptMax    = 8000
)

var skillRe = regexp.MustCompile(`^/?[A-Za-z0-9][A-Za-z0-9:_-]{0,63}$`)

// cleanReviewers deja la lista usable sin rechazar nada: lo inválido se descarta o se vacía campo por campo.
func cleanReviewers(in []PRReviewer) []PRReviewer {
	out := []PRReviewer{}
	seen := map[string]bool{}
	for _, r := range in {
		r.Name = strings.TrimSpace(r.Name)
		if r.Name == "" || len([]rune(r.Name)) > 60 || seen[strings.ToLower(r.Name)] || len(out) >= prReviewersMax {
			continue
		}
		seen[strings.ToLower(r.Name)] = true
		if p := []rune(strings.TrimSpace(r.Prompt)); len(p) > prPromptMax {
			r.Prompt = string(p[:prPromptMax])
		} else {
			r.Prompt = string(p)
		}
		r.Skill = strings.TrimSpace(r.Skill)
		if !skillRe.MatchString(r.Skill) {
			r.Skill = ""
		} else if !strings.HasPrefix(r.Skill, "/") {
			r.Skill = "/" + r.Skill
		}
		r.Profile = strings.TrimSpace(r.Profile)
		if len(r.Profile) > 64 || strings.ContainsAny(r.Profile, "/\\ \n") {
			r.Profile = ""
		}
		if r.Model != "" && !model.ValidModel(r.Model) {
			r.Model = ""
		}
		if r.Effort != "" && !model.ValidEffort(r.Effort) {
			r.Effort = ""
		}
		out = append(out, r)
	}
	return out
}

// termThemes son las paletas de terminal que conoce la interfaz (static/index.html las define).
var termThemes = map[string]bool{"dracula": true, "solarized": true, "gruvbox": true, "nord": true, "tokyo": true, "mono": true,
	"catppuccin": true, "rosepine": true, "onedark": true, "everforest": true, "ayu": true, "monokai": true,
	"solarizedlight": true, "latte": true, "gruvlight": true, "githublight": true}

// uiThemes son los temas de la interfaz que acepta el servidor; los colores viven en static/js/apariencia/look.js.
var uiThemes = map[string]bool{"dark": true, "midnight": true, "graphite": true, "light": true,
	"nord": true, "dracula": true, "tokyo": true, "gruvbox": true, "solarized": true, "catppuccin": true, "rosepine": true,
	"onedark": true, "everforest": true, "ayu": true, "solarizedlight": true, "latte": true, "gruvlight": true}

// Defaults son los ajustes de fábrica.
func Defaults() Settings {
	return Settings{Theme: "dark", FontFamily: "meslo", FontSize: 16, CursorStyle: "block", CursorBlink: true, Scrollback: 8000, NoWebgl: true, GlobalWorkers: 6,
		Blocks: library.Blocks(), Roles: library.Roles(), Flows: library.Flows(),
		UIZoom: 100, VisualStyle: "normal", Alerts: notify.Defaults(), Voice: dictation.Defaults(), PRs: ghpr.CleanHidden(ghpr.Hidden{}), PRReviewers: []PRReviewer{}}
}

// Store guarda los ajustes en memoria y en settings.json dentro del runtime de la instancia (no en el navegador, así no se
// pierden si se borra el perfil de Chromium).
type Store struct {
	mu   sync.Mutex
	path string
	cur  Settings
}

// Open lee los ajustes del runtime. Se lee sobre los valores por defecto: una clave que falta en el archivo conserva el suyo;
// un archivo inválido se ignora.
func Open(dir string) *Store {
	st := &Store{path: filepath.Join(dir, "settings.json"), cur: Defaults()}
	if b, err := os.ReadFile(st.path); err == nil {
		cur := Defaults()
		if json.Unmarshal(b, &cur) == nil && Validate(&cur) == nil {
			st.cur = cur
		}
	}
	return st
}

var accentRe = regexp.MustCompile(`^#[0-9a-fA-F]{6}$`)

// Validate revisa los ajustes y deja normalizados los que lo necesitan (usuarios remotos, carpeta por defecto).
func Validate(s *Settings) error {
	s.PRs = ghpr.CleanHidden(s.PRs)
	s.PRReviewers = cleanReviewers(s.PRReviewers)
	in := func(v string, ok ...string) bool {
		for _, o := range ok {
			if v == o {
				return true
			}
		}
		return false
	}
	switch {
	case !uiThemes[s.Theme]:
		return errors.New("tema inválido")
	case s.Accent != "" && !accentRe.MatchString(s.Accent):
		return errors.New("color de acento inválido")
	case !in(s.FontFamily, "meslo", "jetbrains", "iawriter", "cascadia", "fira", "hack", "sourcecode", "plex", "geist", "ubuntu", "victor", "roboto", "inconsolata", "commit", "maple", "system"):
		return errors.New("fuente inválida")
	case s.FontSize < 10 || s.FontSize > 22:
		return errors.New("el tamaño de fuente va de 10 a 22")
	case !in(s.CursorStyle, "block", "bar", "underline"):
		return errors.New("estilo de cursor inválido")
	case s.GlobalWorkers < 1 || s.GlobalWorkers > 20:
		return errors.New("el tope global de workers va de 1 a 20")
	case s.Scrollback < 1000 || s.Scrollback > 100000:
		return errors.New("el historial va de 1000 a 100000 líneas")
	}
	switch {
	case s.UIZoom < 70 || s.UIZoom > 150:
		return errors.New("el zoom va de 70 a 150")
	case !in(s.Lang, "", "es", "en"):
		return errors.New("idioma inválido")
	case !in(s.VisualStyle, "normal", "clean"):
		return errors.New("estilo visual inválido")
	case s.TermTheme != "" && !termThemes[s.TermTheme]:
		return errors.New("tema de terminal inválido")
	}
	if err := s.Alerts.Validate(); err != nil {
		return err
	}
	if err := s.Voice.Validate(); err != nil {
		return err
	}
	s.Remote.AllowedUsers = strings.TrimSpace(s.Remote.AllowedUsers)
	if s.Remote.Enabled && s.Remote.AllowedUsers == "" {
		return errors.New("el acceso remoto necesita al menos un usuario de Tailscale permitido")
	}
	if err := library.Validate(s.Blocks, s.Roles, s.Flows); err != nil {
		return err
	}
	if s.DefaultCwd != "" {
		dir := filepath.Clean(profiles.Expand(s.DefaultCwd))
		if !isDir(dir) {
			return errors.New("la carpeta por defecto no existe")
		}
		s.DefaultCwd = dir
	}
	return nil
}

func isDir(p string) bool {
	st, err := os.Stat(p)
	return err == nil && st.IsDir()
}

// Get devuelve una copia independiente de los ajustes actuales: quien la lee fuera del candado no ve cambios a medias.
func (st *Store) Get() Settings {
	st.mu.Lock()
	defer st.mu.Unlock()
	return clone(st.cur)
}

// clone copia en profundidad: Settings lleva slices (roles, bloques, plantillas) y una copia de la estructura sola los
// seguiría compartiendo con el original.
func clone(s Settings) Settings {
	var cp Settings
	b, _ := json.Marshal(s)
	json.Unmarshal(b, &cp)
	return cp
}

// Update parte de los ajustes actuales (lo que no cambie queda como estaba), deja que apply los modifique, los valida y los
// guarda de forma atómica. Un ajuste inválido vuelve como *InputError y no cambia nada.
func (st *Store) Update(apply func(*Settings) error) (Settings, error) {
	st.mu.Lock()
	defer st.mu.Unlock()
	// Copia profunda: si apply toca un rol o un bloque y después falla, lo guardado no puede quedar a medias.
	next := clone(st.cur)
	if err := apply(&next); err != nil {
		return Settings{}, &InputError{err}
	}
	if err := Validate(&next); err != nil {
		return Settings{}, &InputError{err}
	}
	b, _ := json.MarshalIndent(next, "", "  ")
	tmp := st.path + ".tmp"
	if err := os.WriteFile(tmp, b, 0o600); err != nil {
		return Settings{}, err
	}
	if err := os.Rename(tmp, st.path); err != nil {
		return Settings{}, err
	}
	st.cur = next
	return next, nil
}

func (st *Store) Remote() remote.Config {
	st.mu.Lock()
	defer st.mu.Unlock()
	return st.cur.Remote
}

func (st *Store) Lang() string {
	st.mu.Lock()
	defer st.mu.Unlock()
	return st.cur.Lang
}

func (st *Store) Alerts() notify.Config {
	st.mu.Lock()
	defer st.mu.Unlock()
	return st.cur.Alerts
}

// Roles devuelve una copia de la lista de roles.
func (st *Store) Roles() []Role {
	st.mu.Lock()
	defer st.mu.Unlock()
	return slices.Clone(st.cur.Roles)
}

// Flows devuelve una copia de las plantillas de orquestador.
func (st *Store) Flows() []Flow {
	st.mu.Lock()
	defer st.mu.Unlock()
	return slices.Clone(st.cur.Flows)
}

func (st *Store) GlobalWorkers() int {
	st.mu.Lock()
	defer st.mu.Unlock()
	return st.cur.GlobalWorkers
}

func (st *Store) Role(name string) (Role, bool) {
	st.mu.Lock()
	defer st.mu.Unlock()
	for _, r := range st.cur.Roles {
		if r.Name == name {
			return r, true
		}
	}
	return Role{}, false
}

// RulesFor arma el texto de reglas de un rol: General primero y después sus bloques.
func (st *Store) RulesFor(r Role) string {
	st.mu.Lock()
	defer st.mu.Unlock()
	var parts []string
	add := func(name string) {
		for _, b := range st.cur.Blocks {
			if b.Name == name {
				parts = append(parts, "## "+b.Name+"\n"+strings.TrimSpace(b.Text))
				return
			}
		}
	}
	add("General")
	for _, n := range r.Blocks {
		if n != "General" {
			add(n)
		}
	}
	return strings.Join(parts, "\n\n")
}
