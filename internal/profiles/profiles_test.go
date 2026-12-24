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

// cuentasVacias es la PC de alguien que recién instala: sin archivo de cuentas en ningún lado.
func cuentasVacias(t *testing.T) (*Store, string) {
	t.Helper()
	home := t.TempDir()
	for _, k := range []string{"HOME", "USERPROFILE", "XDG_CONFIG_HOME", "APPDATA"} {
		t.Setenv(k, home)
	}
	t.Setenv("CPM3_PROFILES", "")
	return New(t.TempDir(), t.TempDir()), home
}

func TestSinArchivoHayUnaCuenta(t *testing.T) {
	s, home := cuentasVacias(t)
	ps, err := s.Load()
	if err != nil || len(ps) != 1 || !ps[0].Implicit || ps[0].ConfigDir != filepath.Join(home, ".claude") {
		t.Fatalf("sin archivo: %+v %v", ps, err)
	}
	if got := ps[0].StateFile(); got != filepath.Join(home, ".claude.json") {
		t.Errorf("la implícita usa el .claude.json de siempre: %s", got)
	}
	for _, kv := range Env(ps[0], "s1", "tok") {
		if strings.HasPrefix(kv, "CLAUDE_CONFIG_DIR=") {
			t.Errorf("la implícita va sin la variable: %s", kv)
		}
	}
	if err := s.Add("otra", "Otra", "#112233", false); err != nil {
		t.Fatal(err)
	}
	if ps, _ = s.Load(); len(ps) != 2 {
		t.Fatalf("la agregada tenía que sumarse: %+v", ps)
	}
}

func TestLaImplicitaSigueAlEscribirElArchivo(t *testing.T) {
	s, _ := cuentasVacias(t)
	os.WriteFile(s.Path(), []byte(`{"profiles":[{"name":"trabajo","configDir":"~/.claude"}]}`), 0o600)
	if p, err := s.Get(ImplicitName); err != nil || p.Name != "trabajo" || p.Implicit {
		t.Fatalf("la sesión vieja tenía que seguir con trabajo: %+v %v", p, err)
	}
}

func TestArchivoRotoSigueSiendoError(t *testing.T) {
	s, _ := cuentasVacias(t)
	os.WriteFile(s.Path(), []byte("{"), 0o600)
	if _, err := s.Load(); err == nil {
		t.Error("un archivo inválido no se puede ignorar")
	}
	if err := s.Add("otra", "Otra", "#112233", false); err == nil {
		t.Error("no se puede agregar a una lista que no se lee")
	}
	t.Setenv("CPM3_PROFILES", filepath.Join(t.TempDir(), "no-esta.json"))
	if _, err := s.Load(); err == nil {
		t.Error("el archivo nombrado a mano tiene que existir")
	}
}

func TestExpandHome(t *testing.T) {
	home, _ := os.UserHomeDir()
	if got := Expand("~"); got != home {
		t.Errorf("Expand(~) = %q", got)
	}
}
