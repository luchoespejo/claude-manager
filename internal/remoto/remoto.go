// Package remoto deja trabajar desde esta máquina sobre el Claude Manager de OTRA PC, con la interfaz completa y sin tocar la
// lista de rutas permitidas del acceso remoto (esa es para el celular). Funciona por SSH: se trae el token de la otra PC, se
// abre un túnel hacia su puerto y una ventana apunta a él. No conoce sesiones ni HTTP del servidor: solo cuentas SSH, túnel y proxy.
package remoto

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"sync"
)

// PC es una máquina a la que se puede entrar. Solo se guarda cómo llegar: el token se lee de la otra PC en cada conexión y no
// queda en disco acá.
type PC struct {
	Name    string `json:"name"`    // cómo se la llama en la lista
	SSH     string `json:"ssh"`     // usuario@host, o un alias de ~/.ssh/config
	Port    int    `json:"port"`    // puerto del servidor en esa PC (8790 por defecto)
	Runtime string `json:"runtime"` // carpeta .runtime-<puerto> de esa PC, donde está el archivo token
}

var (
	nameRe    = regexp.MustCompile(`^[\p{L}\p{N} ._-]{1,40}$`)
	destRe    = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9._@:-]{0,99}$`) // sin guion inicial: no puede pasar por opción del cliente
	runtimeRe = regexp.MustCompile(`^[A-Za-z0-9._/~+-]{1,300}$`)          // va al shell de la otra PC: solo caracteres inertes
)

// Normalize completa el puerto y valida los campos. Lo que se escribe acá termina en la línea de comandos del cliente SSH y en
// el shell de la otra PC, por eso las listas de caracteres son cerradas.
func (p PC) Normalize() (PC, error) {
	if p.Port == 0 {
		p.Port = 8790
	}
	switch {
	case !nameRe.MatchString(p.Name):
		return p, errors.New("el nombre admite letras, números, espacio, punto, guion y guion bajo (hasta 40)")
	case !destRe.MatchString(p.SSH):
		return p, errors.New("el destino SSH tiene que ser usuario@host (o un alias de ~/.ssh/config), sin espacios")
	case p.Port < 1024 || p.Port > 65535:
		return p, errors.New("el puerto tiene que estar entre 1024 y 65535")
	case !runtimeRe.MatchString(p.Runtime):
		return p, errors.New("la carpeta runtime de la otra PC tiene caracteres no permitidos")
	}
	return p, nil
}

// Store guarda la lista de PCs en un archivo JSON (sin secretos).
type Store struct {
	mu   sync.Mutex
	path string
}

// NewStore usa el archivo remotos.json de la carpeta de configuración de la app.
func NewStore(configDir string) *Store { return &Store{path: filepath.Join(configDir, "remotos.json")} }

// List devuelve las PCs guardadas por nombre; sin archivo, la lista vacía.
func (s *Store) List() ([]PC, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	b, err := os.ReadFile(s.path)
	if errors.Is(err, os.ErrNotExist) {
		return []PC{}, nil
	}
	if err != nil {
		return nil, err
	}
	var list []PC
	if err := json.Unmarshal(b, &list); err != nil {
		return nil, fmt.Errorf("%s: %w", s.path, err)
	}
	sort.Slice(list, func(i, j int) bool { return list[i].Name < list[j].Name })
	return list, nil
}

// Get busca una PC por nombre.
func (s *Store) Get(name string) (PC, bool) {
	list, _ := s.List()
	for _, p := range list {
		if p.Name == name {
			return p, true
		}
	}
	return PC{}, false
}

// Save reemplaza toda la lista, ya validada. Nombres repetidos se rechazan.
func (s *Store) Save(list []PC) error {
	seen := map[string]bool{}
	out := make([]PC, 0, len(list))
	for _, p := range list {
		n, err := p.Normalize()
		if err != nil {
			return fmt.Errorf("%q: %w", p.Name, err)
		}
		if seen[n.Name] {
			return fmt.Errorf("el nombre %q está repetido", n.Name)
		}
		seen[n.Name] = true
		out = append(out, n)
	}
	b, err := json.MarshalIndent(out, "", "  ")
	if err != nil {
		return err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if err := os.MkdirAll(filepath.Dir(s.path), 0o700); err != nil {
		return err
	}
	return os.WriteFile(s.path, b, 0o600)
}
