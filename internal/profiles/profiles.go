// Package profiles lleva las cuentas de Claude: de dónde se leen, cómo se dan de alta o se quitan las que se agregan desde la
// interfaz y qué entorno lleva la terminal de cada una. Solo lógica, sin HTTP ni sesiones: los handlers están en app.
package profiles

import (
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/model"
)

// Profile vive en internal/model: lo comparten varios dominios y es solo datos.
type Profile = model.Profile

var (
	// ErrNotFound: la cuenta no existe o no se puede quitar (solo se quitan las agregadas desde la interfaz).
	ErrNotFound = errors.New("solo se pueden quitar las cuentas agregadas desde la interfaz")
	// ErrDuplicate: ya hay una cuenta con ese nombre.
	ErrDuplicate = errors.New("ya hay una cuenta con ese nombre")
)

// InputError es un error en los datos que mandó quien llama (un nombre, una etiqueta o un color inválidos).
type InputError struct{ Err error }

func (e *InputError) Error() string { return e.Err.Error() }
func (e *InputError) Unwrap() error { return e.Err }

func inputErr(msg string) error { return &InputError{errors.New(msg)} }

var (
	nameRe  = regexp.MustCompile(`^[a-z0-9][a-z0-9-]{0,23}$`)
	colorRe = regexp.MustCompile(`^#[0-9a-fA-F]{6}$`)
)

// shareDirs son las cosas que una cuenta nueva comparte con ~/.claude para tener las mismas skills, agentes
// y comandos sin copiarlos: el enlace ES la sincronización.
var shareDirs = []string{"skills", "agents", "commands", "plugins", "CLAUDE.md", "settings.json"}

// Store lee y escribe las cuentas de una instancia. root es la carpeta del binario y runtime la de esta instancia.
// No guarda estado: cada llamada lee del disco, así un cambio hecho a mano se ve enseguida.
type Store struct{ root, runtime string }

func New(root, runtime string) *Store { return &Store{root: root, runtime: runtime} }

// ConfigPath es el lugar propio de las cuentas, fuera del repo y de cualquier otra versión: la carpeta de configuración
// del usuario (`~/.config/claude-manager/` en Linux, `%AppData%\claude-manager\` en Windows). Nunca se sube.
func ConfigPath() string {
	d, err := os.UserConfigDir()
	if err != nil {
		return ""
	}
	return filepath.Join(d, "claude-manager", "profiles.json")
}

// Path busca, en este orden: la variable CPM3_PROFILES, un profiles.json junto al binario, el de la carpeta de
// configuración del usuario.
// Ninguno de ellos se sube: están en el .gitignore o fuera del repo.
func (s *Store) Path() string {
	if p := os.Getenv("CPM3_PROFILES"); p != "" {
		return p
	}
	for _, p := range []string{filepath.Join(s.root, "profiles.json"), ConfigPath()} {
		if p == "" {
			continue
		}
		if _, err := os.Stat(p); err == nil {
			return p
		}
	}
	return filepath.Join(s.root, "profiles.json")
}

// Las cuentas que se dan de alta desde la interfaz viven en la carpeta de esta instancia, no en el
// archivo base: ese archivo se edita a mano y no se toca desde acá.
func (s *Store) extraPath() string { return filepath.Join(s.runtime, "profiles-extra.json") }

type file struct {
	Profiles []Profile `json:"profiles"`
}

func (s *Store) loadExtra() []Profile {
	var data file
	if b, err := os.ReadFile(s.extraPath()); err == nil {
		json.Unmarshal(b, &data)
	}
	return data.Profiles
}

func (s *Store) saveExtra(ps []Profile) error {
	b, _ := json.MarshalIndent(file{Profiles: ps}, "", "  ")
	return os.WriteFile(s.extraPath(), b, 0o600)
}

// ImplicitName es el nombre de la cuenta implícita. Las sesiones lo guardan: no se puede cambiar.
const ImplicitName = "claude"

// implicit es la cuenta de quien no declaró ninguna: la que Claude Code ya usa en esta PC.
func implicit() Profile {
	return Profile{Name: ImplicitName, Label: "Claude", Color: "#ff8a3d", ConfigDir: "~/.claude", Implicit: true}
}

// base son las cuentas del archivo. Sin archivo no hay error: alcanza con la implícita, y nadie tiene que escribir un JSON para
// empezar. Si CPM3_PROFILES nombra uno que no está, en cambio, algo está mal puesto y se avisa.
func (s *Store) base() ([]Profile, error) {
	b, err := os.ReadFile(s.Path())
	if errors.Is(err, fs.ErrNotExist) && os.Getenv("CPM3_PROFILES") == "" {
		return []Profile{implicit()}, nil
	}
	if err != nil {
		return nil, fmt.Errorf("no se pudo leer el archivo de cuentas: %w", err)
	}
	var data file
	if err := json.Unmarshal(b, &data); err != nil {
		return nil, fmt.Errorf("archivo de cuentas inválido (%s): %w", s.Path(), err)
	}
	return data.Profiles, nil
}

// Load devuelve las cuentas del archivo base más las agregadas desde la interfaz (la base gana si el nombre se repite).
func (s *Store) Load() ([]Profile, error) {
	ps, err := s.base()
	if err != nil {
		return nil, err
	}
	for _, e := range s.loadExtra() {
		dup := false
		for _, p := range ps {
			dup = dup || p.Name == e.Name
		}
		if !dup {
			ps = append(ps, e)
		}
	}
	for i := range ps {
		ps[i].ConfigDir = Expand(ps[i].ConfigDir)
	}
	return ps, nil
}

func (s *Store) Get(name string) (Profile, error) {
	ps, err := s.Load()
	if err != nil {
		return Profile{}, err
	}
	for _, p := range ps {
		if p.Name == name {
			return p, nil
		}
	}
	// Quien empezó sin archivo y después lo escribió tiene sesiones guardadas con la implícita: siguen con la que usa su carpeta.
	if name == ImplicitName {
		for _, p := range ps {
			if IsDefaultConfigDir(p.ConfigDir) {
				return p, nil
			}
		}
	}
	return Profile{}, fmt.Errorf("cuenta desconocida: %s", name)
}

// IsExtra dice si la cuenta se agregó desde la interfaz (y por eso se puede quitar).
func (s *Store) IsExtra(name string) bool {
	for _, e := range s.loadExtra() {
		if e.Name == name {
			return true
		}
	}
	return false
}

// Add da de alta una cuenta: una carpeta de configuración propia (su propio login e historial). No inicia sesión: eso lo
// hace claude la primera vez que se abre una sesión con esa cuenta. Con share, la carpeta enlaza skills, agentes y demás
// de ~/.claude. Los datos inválidos vuelven como *InputError.
func (s *Store) Add(name, label, color string, share bool) error {
	name, label = strings.ToLower(strings.TrimSpace(name)), strings.TrimSpace(label)
	switch {
	case !nameRe.MatchString(name):
		return inputErr("el nombre va en minúsculas, números y guiones (hasta 24)")
	case label == "" || len([]rune(label)) > 30:
		return inputErr("la etiqueta va de 1 a 30 caracteres")
	case !colorRe.MatchString(color):
		return inputErr("color inválido")
	}
	known, err := s.Load()
	if err != nil {
		return err // guardarla igual la dejaría invisible: la lista entera no se puede leer
	}
	for _, p := range known {
		if strings.EqualFold(p.Name, name) {
			return ErrDuplicate
		}
	}
	home, _ := os.UserHomeDir()
	dir := filepath.Join(home, ".claude-"+name)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return err
	}
	if share {
		for _, n := range shareDirs {
			src, dst := filepath.Join(home, ".claude", n), filepath.Join(dir, n)
			if _, err := os.Stat(src); err != nil {
				continue
			}
			if _, err := os.Lstat(dst); err == nil {
				continue // nunca se pisa algo que ya existe
			}
			linkShared(src, dst)
		}
	}
	return s.saveExtra(append(s.loadExtra(), Profile{Name: name, Label: label, Color: color, ConfigDir: dir}))
}

// Remove quita una cuenta dada de alta desde la interfaz. No borra su carpeta (ahí está el login).
func (s *Store) Remove(name string) error {
	extra := s.loadExtra()
	keep := extra[:0:0]
	for _, p := range extra {
		if p.Name != name {
			keep = append(keep, p)
		}
	}
	if len(keep) == len(extra) {
		return ErrNotFound
	}
	return s.saveExtra(keep)
}

// Env arma el entorno de una terminal: lo que separa una cuenta de otra es CLAUDE_CONFIG_DIR.
// Se limpian las variables de otra sesión de Claude Code: si el servidor se lanza desde una, cada
// claude hijo arranca sin guardar la conversación (mismo arreglo que la v2).
func Env(p Profile, sessionID, token string) []string {
	env := make([]string, 0, len(os.Environ())+8)
	for _, kv := range os.Environ() {
		k := kv[:strings.IndexByte(kv, '=')]
		if strings.HasPrefix(k, "CLAUDE_CODE_") || strings.HasPrefix(k, "CLAUDE_AGENT_SDK") ||
			strings.HasPrefix(k, "CLAUDE_PREVIEW") || k == "CLAUDECODE" || k == "CLAUDE_PID" ||
			k == "CLAUDE_CONFIG_DIR" || strings.HasPrefix(k, "CPM_") {
			continue
		}
		env = append(env, kv)
	}
	env = append(withConfigDir(env, p), "TERM=xterm-256color", "COLORTERM=truecolor")
	for k, v := range p.ExtraEnv {
		env = append(env, k+"="+v)
	}
	// envFiles: el valor se lee de un archivo al lanzar (secretos que no quedan en el archivo de cuentas).
	for k, path := range p.EnvFiles {
		if b, err := os.ReadFile(Expand(path)); err == nil {
			env = append(env, k+"="+strings.TrimSpace(string(b)))
		}
	}
	return append(env, "CPM_SESSION="+sessionID, "CPM_TOKEN="+token)
}

// withConfigDir deja en env la carpeta de esa cuenta y ninguna otra. La implícita va sin la variable (ver model.Profile).
func withConfigDir(env []string, p Profile) []string {
	out := make([]string, 0, len(env)+8)
	for _, kv := range env {
		if !strings.HasPrefix(kv, "CLAUDE_CONFIG_DIR=") {
			out = append(out, kv)
		}
	}
	if p.Implicit {
		return out
	}
	return append(out, "CLAUDE_CONFIG_DIR="+p.ConfigDir)
}

// MCPFiles: el archivo común de MCP y los propios de la cuenta. Los que no existen se saltean,
// porque claude no arranca si le pasan uno que falta.
func MCPFiles(p Profile) []string {
	home, _ := os.UserHomeDir()
	var out []string
	for _, f := range append([]string{filepath.Join(home, ".config/claude-linux/mcp.json")}, p.MCPConfig...) {
		f = Expand(f)
		if st, err := os.Stat(f); err == nil && !st.IsDir() {
			out = append(out, f)
		}
	}
	return out
}

// Expand resuelve variables de entorno y el ~ inicial de una ruta.
func Expand(path string) string {
	path = os.ExpandEnv(path)
	if path == "~" {
		home, _ := os.UserHomeDir()
		return home
	}
	if strings.HasPrefix(path, "~/") || strings.HasPrefix(path, `~\`) {
		home, _ := os.UserHomeDir()
		path = filepath.Join(home, path[2:])
	}
	return path
}

// IsDefaultConfigDir dice si una carpeta de configuración es la que Claude Code usa cuando no se le indica otra.
func IsDefaultConfigDir(dir string) bool {
	home, err := os.UserHomeDir()
	if err != nil {
		return false
	}
	return filepath.Clean(dir) == filepath.Join(home, ".claude")
}
