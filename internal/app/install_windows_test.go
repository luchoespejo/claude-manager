//go:build windows

package app

import (
	"strings"
	"testing"
)

func TestShortcutScript(t *testing.T) {
	s := shortcutScript(`C:\Users\o'neil\Start Menu\Claude Manager.lnk`, `C:\apps\cm\claude-manager.exe`, 8790)
	for _, want := range []string{
		`CreateShortcut('C:\Users\o''neil\Start Menu\Claude Manager.lnk')`, // la comilla del nombre se duplica
		`TargetPath='C:\apps\cm\claude-manager.exe'`,
		`Arguments='-abrir -port 8790'`,
		`WorkingDirectory='C:\apps\cm'`,
		`WindowStyle=7`,
	} {
		if !strings.Contains(s, want) {
			t.Errorf("falta %q en:\n%s", want, s)
		}
	}
}

func TestAutostartCommand(t *testing.T) {
	got := autostartCommand(`C:\Program Files\cm\claude-manager.exe`, 8790)
	if got != `"C:\Program Files\cm\claude-manager.exe" -no-window -port 8790` {
		t.Fatalf("dio %s", got)
	}
}
