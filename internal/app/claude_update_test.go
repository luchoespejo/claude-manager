package app

import (
	"os"
	"path/filepath"
	"testing"
)

func TestWithLocalBin(t *testing.T) {
	home := t.TempDir()
	dir, sep := filepath.Join(home, ".local", "bin"), string(os.PathListSeparator)
	if got := withLocalBin("/usr/bin", home); got != "/usr/bin"+sep+dir {
		t.Errorf("va al final: %q", got)
	}
	if ya := dir + sep + "/usr/bin"; withLocalBin(ya, home) != ya {
		t.Error("si ya está no se repite ni cambia de lugar")
	}
}

func TestParseMiseOutdated(t *testing.T) {
	cur, latest := parseMiseOutdated([]byte(`{"claude":{"name":"claude","requested":"latest","current":"2.1.304","latest":"2.1.319"}}`))
	if cur != "2.1.304" || latest != "2.1.319" {
		t.Fatalf("quería 2.1.304 → 2.1.319, salió %q → %q", cur, latest)
	}
	// Sin nada desactualizado mise imprime {}; una salida rota tampoco debe inventar una versión.
	for _, in := range []string{`{}`, ``, `no es json`} {
		if c, l := parseMiseOutdated([]byte(in)); c != "" || l != "" {
			t.Errorf("%q: quería vacío, salió %q → %q", in, c, l)
		}
	}
}

func TestVersionNumber(t *testing.T) {
	if got := versionNumber("2.1.319 (Claude Code)\n"); got != "2.1.319" {
		t.Fatalf("salió %q", got)
	}
	if got := versionNumber(""); got != "" {
		t.Fatalf("salió %q", got)
	}
}
