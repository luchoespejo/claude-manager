package sensitive

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestReCatchesSecretsAndLeavesNormalFiles(t *testing.T) {
	secretos := []string{".env", "app/.env.local", "casa/.ssh/id_ed25519", "x/.aws/credentials", "privado/jira/token", "remote-key",
		"claves/servidor.pem", "a/b/clave.key", "gpg/.gnupg/pubring.kbx", ".credentials.json", "bd/llaves.kdbx"}
	for _, p := range secretos {
		if !Re.MatchString(p) {
			t.Errorf("%q debía contar como sensible", p)
		}
	}
	normales := []string{"README.md", "src/main.go", "docs/entorno.md", "tokens.md", "internal/app/token_test.go", "env/config.json"}
	for _, p := range normales {
		if Re.MatchString(p) {
			t.Errorf("%q no debía contar como sensible", p)
		}
	}
}

func TestForFollowsSymlinks(t *testing.T) {
	dir := t.TempDir()
	os.WriteFile(filepath.Join(dir, ".env"), []byte("SECRETO"), 0o600)
	if err := os.Symlink(filepath.Join(dir, ".env"), filepath.Join(dir, "notas.txt")); err != nil {
		t.Skip("sin symlinks")
	}
	if !For(dir, ".env") {
		t.Error(".env directo debía ser sensible")
	}
	if !For(dir, "notas.txt") {
		t.Error("un enlace a un .env no debía servir para esquivar el filtro")
	}
	os.WriteFile(filepath.Join(dir, "ok.txt"), []byte("hola"), 0o600)
	if For(dir, "ok.txt") {
		t.Error("un archivo común no es sensible")
	}
}

func TestDropDiffs(t *testing.T) {
	diff := "diff --git a/main.go b/main.go\n+ok\n" +
		"diff --git a/.env b/.env\n+SECRETO=1\n" +
		"diff --git a/lib.go b/lib.go\n+otro\n"
	got := string(DropDiffs([]byte(diff)))
	if strings.Contains(got, "SECRETO") || !strings.Contains(got, "+ok") || !strings.Contains(got, "+otro") || !strings.Contains(got, "contenido sensible") {
		t.Fatalf("salida inesperada:\n%s", got)
	}
}
