package safepath

import (
	"os"
	"path/filepath"
	"testing"
)

func TestRel(t *testing.T) {
	root := t.TempDir()
	os.WriteFile(filepath.Join(root, "a.txt"), []byte("x"), 0o644)
	outside := t.TempDir()
	os.WriteFile(filepath.Join(outside, "secreto"), []byte("x"), 0o644)
	os.Symlink(outside, filepath.Join(root, "salida"))
	os.Symlink(filepath.Join(root, "a.txt"), filepath.Join(root, "interno"))

	for _, c := range []struct {
		in, want string
		fail     bool
	}{
		{"a.txt", "a.txt", false},
		{"", ".", false},
		{"../../etc/passwd", "etc/passwd", false}, // Clean contra "/" ancla los .. a la raíz: queda adentro y no existe
		{"interno", "interno", false},             // un enlace que apunta adentro sirve
		{"salida/secreto", "", true},              // un enlace que sale no
		{"borrado.txt", "borrado.txt", false},     // lo que git status muestra como borrado no se puede resolver
	} {
		got, err := Rel(root, c.in)
		if (err != nil) != c.fail || got != c.want {
			t.Errorf("Rel(%q) = %q, %v; quería %q (falla=%v)", c.in, got, err, c.want, c.fail)
		}
	}
}

func TestReadable(t *testing.T) {
	home, cwd, otro := t.TempDir(), t.TempDir(), t.TempDir()
	t.Setenv("HOME", home)
	t.Setenv("USERPROFILE", home) // Windows resuelve ~ por aquí, no por HOME
	t.Setenv("USERPROFILE", home) // os.UserHomeDir lee esta en Windows; sin ella el HOME real contiene a TempDir y todo "está adentro"
	mk := func(dir, name string) string {
		p := filepath.Join(dir, name)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte("x"), 0o644)
		return p
	}
	ok1, ok2 := mk(home, "notas.txt"), mk(cwd, "src/main.go")
	fuera := mk(otro, "ajeno.txt")
	secreto := mk(home, ".ssh/id_ed25519")
	os.Symlink(fuera, filepath.Join(home, "atajo.txt"))

	for _, p := range []string{ok1, ok2} {
		if _, err := Readable(cwd, p); err != nil {
			t.Errorf("%s debía poder leerse: %v", p, err)
		}
	}
	for name, p := range map[string]string{
		"fuera del home y la sesión": fuera,
		"clave":                      secreto,
		"enlace hacia afuera":        filepath.Join(home, "atajo.txt"),
		"carpeta":                    home,
		"inexistente":                filepath.Join(home, "no-esta"),
	} {
		if _, err := Readable(cwd, p); err == nil {
			t.Errorf("%s: debía rechazarse", name)
		}
	}
}

// Escapes tiene que frenar «..» con el separador del sistema: en Windows Rel devuelve «..\x», no «../x».
func TestEscapes(t *testing.T) {
	for rel, want := range map[string]bool{
		"..":                             true,
		filepath.Join("..", "x"):         true,
		filepath.Join("..", "..", "etc"): true,
		"a":                              false,
		filepath.Join("a", "..b"):        false, // un nombre que empieza con «..» no es salir
		"..sombra":                       false,
		".":                              false,
	} {
		if got := Escapes(rel); got != want {
			t.Errorf("Escapes(%q) = %v; quería %v", rel, got, want)
		}
	}
}
