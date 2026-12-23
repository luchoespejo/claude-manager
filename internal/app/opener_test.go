package app

import (
	"reflect"
	"testing"
)

func TestOpenerCmd(t *testing.T) {
	casos := []struct {
		goos, target string
		folder       bool
		name         string
		args         []string
	}{
		{"linux", "http://x", false, "xdg-open", []string{"http://x"}},
		{"darwin", "/a", true, "open", []string{"/a"}},
		{"windows", `C:\a b`, true, "explorer.exe", []string{`C:\a b`}},
		{"windows", "https://x", false, "rundll32.exe", []string{"url.dll,FileProtocolHandler", "https://x"}},
	}
	for _, c := range casos {
		name, args := openerCmd(c.goos, c.target, c.folder)
		if name != c.name || !reflect.DeepEqual(args, c.args) {
			t.Errorf("%s %q: %s %v", c.goos, c.target, name, args)
		}
	}
}

func TestRunsOnOpen(t *testing.T) {
	if !runsOnOpen("windows", `C:\x\Setup.EXE`) || !runsOnOpen("windows", "a.bat") {
		t.Error("un ejecutable de Windows no puede abrirse con la aplicación predeterminada")
	}
	if runsOnOpen("windows", "notas.md") || runsOnOpen("linux", "a.exe") {
		t.Error("un archivo común sí se abre")
	}
}
