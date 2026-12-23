package profiles

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestPathOrden(t *testing.T) {
	root := t.TempDir()
	cfg := t.TempDir()
	t.Setenv("CPM3_PROFILES", "")
	t.Setenv("XDG_CONFIG_HOME", cfg)
	t.Setenv("APPDATA", cfg) // Windows: UserConfigDir lee %AppData%
	s := New(root, "")
	own := filepath.Join(root, "profiles.json")
	if got := s.Path(); got != own {
		t.Errorf("sin ningún archivo debería apuntar al propio junto al binario: %s", got)
	}
	conf := ConfigPath()
	os.MkdirAll(filepath.Dir(conf), 0o700)
	os.WriteFile(conf, []byte("{}"), 0o600)
	if got := s.Path(); got != conf {
		t.Errorf("con el de la carpeta de configuración debería usarlo: %s", got)
	}
	os.WriteFile(own, []byte("{}"), 0o600)
	if got := s.Path(); got != own {
		t.Errorf("el de junto al binario gana al de configuración: %s", got)
	}
	t.Setenv("CPM3_PROFILES", "/x/y.json")
	if got := s.Path(); got != "/x/y.json" {
		t.Errorf("la variable de entorno gana a todo: %s", got)
	}
}

func TestAddValidatesAndRemove(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	t.Setenv("USERPROFILE", home) // Windows resuelve ~ por aquí, no por HOME
	base := filepath.Join(t.TempDir(), "profiles.json")
	os.WriteFile(base, []byte(`{"profiles":[{"name":"work","label":"W","configDir":"~/.claude","color":"#ff8800"}]}`), 0o600)
	t.Setenv("CPM3_PROFILES", base)
	s := New(t.TempDir(), t.TempDir())

	var in *InputError
	if err := s.Add("Mala Cuenta", "x", "#112233", false); !errors.As(err, &in) {
		t.Fatalf("nombre inválido debía ser InputError: %v", err)
	}
	if err := s.Add("otra", "", "#112233", false); !errors.As(err, &in) {
		t.Fatalf("etiqueta vacía debía ser InputError: %v", err)
	}
	if err := s.Add("otra", "x", "rojo", false); !errors.As(err, &in) {
		t.Fatalf("color inválido debía ser InputError: %v", err)
	}
	if err := s.Add("work", "x", "#112233", false); !errors.Is(err, ErrDuplicate) {
		t.Fatalf("repetida: %v", err)
	}
	if err := s.Add("tercera", "T", "#112233", false); err != nil {
		t.Fatal(err)
	}
	if !s.IsExtra("tercera") || s.IsExtra("work") {
		t.Fatal("solo la agregada desde la interfaz es extra")
	}
	if err := s.Remove("work"); !errors.Is(err, ErrNotFound) {
		t.Fatalf("la base no se quita: %v", err)
	}
	if err := s.Remove("tercera"); err != nil {
		t.Fatal(err)
	}
	if ps, _ := s.Load(); len(ps) != 1 {
		t.Fatalf("tras quitar: %+v", ps)
	}
}

// El servidor puede haberse lanzado desde otra sesión de Claude: sus variables no deben llegar a la terminal nueva.
func TestEnvCleansOtherClaudeSession(t *testing.T) {
	t.Setenv("CLAUDECODE", "1")
	t.Setenv("CLAUDE_CONFIG_DIR", "/otra")
	t.Setenv("CPM_TOKEN", "viejo")
	env := Env(Profile{Name: "w", ConfigDir: "/cuenta"}, "s1", "tok")
	got := map[string]string{}
	for _, kv := range env {
		k, v, _ := strings.Cut(kv, "=")
		got[k] = v
	}
	if _, ok := got["CLAUDECODE"]; ok {
		t.Error("CLAUDECODE no debía pasar")
	}
	if got["CLAUDE_CONFIG_DIR"] != "/cuenta" || got["CPM_TOKEN"] != "tok" || got["CPM_SESSION"] != "s1" {
		t.Errorf("entorno inesperado: %v", got)
	}
}
