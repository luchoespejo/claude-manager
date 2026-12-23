//go:build windows

package app

import (
	"errors"
	"testing"
)

func TestFindGitBash(t *testing.T) {
	env := map[string]string{"ProgramFiles": `C:\Program Files`, "LocalAppData": `C:\Users\x\AppData\Local`}
	getenv := func(k string) string { return env[k] }
	never := func(string) (string, error) { return "", errors.New("no está") }

	// La variable de Claude Code manda sobre todo lo demás.
	env["CLAUDE_CODE_GIT_BASH_PATH"] = `D:\git\bash.exe`
	if p, err := findGitBash(getenv, func(p string) bool { return p == `D:\git\bash.exe` }, never); err != nil || p != `D:\git\bash.exe` {
		t.Fatalf("dio %q, %v", p, err)
	}
	delete(env, "CLAUDE_CODE_GIT_BASH_PATH")

	// Instalación habitual.
	want := `C:\Program Files\Git\bin\bash.exe`
	if p, err := findGitBash(getenv, func(p string) bool { return p == want }, never); err != nil || p != want {
		t.Fatalf("dio %q, %v", p, err)
	}

	// El bash de System32 es WSL: no sirve.
	wsl := func(string) (string, error) { return `C:\Windows\System32\bash.exe`, nil }
	if _, err := findGitBash(getenv, func(string) bool { return false }, wsl); !errors.Is(err, errSinGitBash) {
		t.Fatalf("debía rechazar el bash de WSL, dio %v", err)
	}

	// Un bash.exe en el PATH que no es el de WSL sí.
	path := func(string) (string, error) { return `C:\tools\bash.exe`, nil }
	if p, err := findGitBash(getenv, func(string) bool { return false }, path); err != nil || p != `C:\tools\bash.exe` {
		t.Fatalf("dio %q, %v", p, err)
	}
}
