package profiles

import (
	"os"
	"path/filepath"
	"testing"
)

// Lo compartido tiene que quedar visible en la cuenta nueva con o sin permiso de symlinks (en Windows cae a junction y hard link).
func TestLinkSharedDirAndFile(t *testing.T) {
	src, dst := t.TempDir(), t.TempDir()
	os.WriteFile(filepath.Join(src, "CLAUDE.md"), []byte("reglas"), 0o600)
	os.MkdirAll(filepath.Join(src, "skills"), 0o755)
	os.WriteFile(filepath.Join(src, "skills", "a.md"), []byte("a"), 0o600)

	if err := linkShared(filepath.Join(src, "CLAUDE.md"), filepath.Join(dst, "CLAUDE.md")); err != nil {
		t.Fatal(err)
	}
	if err := linkShared(filepath.Join(src, "skills"), filepath.Join(dst, "skills")); err != nil {
		t.Fatal(err)
	}
	if b, err := os.ReadFile(filepath.Join(dst, "CLAUDE.md")); err != nil || string(b) != "reglas" {
		t.Fatalf("archivo compartido: %q %v", b, err)
	}
	if b, err := os.ReadFile(filepath.Join(dst, "skills", "a.md")); err != nil || string(b) != "a" {
		t.Fatalf("carpeta compartida: %q %v", b, err)
	}
}

func TestExpandWindowsHome(t *testing.T) {
	home, _ := os.UserHomeDir()
	if got := Expand(`~\x`); got != filepath.Join(home, "x") {
		t.Errorf("Expand(~\\x) = %q", got)
	}
}
