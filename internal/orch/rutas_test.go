package orch

import (
	"path/filepath"
	"runtime"
	"testing"
)

// ap vuelve nativa una ruta de prueba escrita al estilo POSIX: en Windows «/w/proj» no es absoluta, así que se le pone una unidad.
func ap(p string) string {
	if runtime.GOOS == "windows" {
		return "C:" + filepath.FromSlash(p)
	}
	return p
}

// msys es la misma ruta como la escribe un worker en Git Bash (/c/w/proj).
func msys(p string) string {
	if runtime.GOOS == "windows" {
		return "/c" + p
	}
	return p
}

func TestNativePath(t *testing.T) {
	if runtime.GOOS != "windows" {
		if got, ok := nativePath("/etc/passwd"); got != "/etc/passwd" || !ok {
			t.Fatalf("fuera de Windows no se toca: %q %v", got, ok)
		}
		return
	}
	if got, ok := nativePath("/c/Users/x"); !ok || got != `C:\Users\x` {
		t.Errorf("unidad MSYS: %q %v", got, ok)
	}
	if _, ok := nativePath("/etc/passwd"); ok {
		t.Error("una ruta absoluta de MSYS sin unidad no se puede ubicar: debe tratarse como afuera")
	}
	if got, ok := nativePath(`C:\a\b`); !ok || got != `C:\a\b` {
		t.Errorf("ruta nativa: %q %v", got, ok)
	}
}

func TestWinBadCmd(t *testing.T) {
	bad := []string{`del /s /q x`, `rd /s build`, `Remove-Item -Recurse -Force .`, `powershell -Command "x"`, `cmd /c del x`, `reg delete HKCU\x`, `format c:`}
	for _, c := range bad {
		if !winBadCmdRe.MatchString(c) {
			t.Errorf("debía prohibirse: %q", c)
		}
	}
	for _, c := range []string{`dotnet format`, `go test ./...`, `ls -la`, `git status`, `cat registro.txt`} {
		if winBadCmdRe.MatchString(c) {
			t.Errorf("no debía prohibirse: %q", c)
		}
	}
}
