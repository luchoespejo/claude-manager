//go:build windows

package app

import (
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// errSinGitBash es lo que se le muestra a quien abre una sesión sin tener Git para Windows: Claude Code lo necesita para
// correr en Windows, y el comando que se le escribe al shell (comillas, variables, rutas) está pensado para bash.
var errSinGitBash = errors.New("no encontré Git Bash. Instalá Git para Windows (https://git-scm.com/download/win) o indicá la ruta de bash.exe en la variable CLAUDE_CODE_GIT_BASH_PATH")

// defaultShell busca bash.exe de Git para Windows: primero la variable que usa Claude Code, después las carpetas de instalación
// habituales y, por último, el PATH. Se descarta el bash.exe de System32: es el lanzador de WSL, no Git Bash, y entra a Linux.
func defaultShell() (string, error) {
	return findGitBash(os.Getenv, fileIsRegular, exec.LookPath)
}

func fileIsRegular(p string) bool {
	st, err := os.Stat(p)
	return err == nil && st.Mode().IsRegular()
}

func findGitBash(getenv func(string) string, exists func(string) bool, lookPath func(string) (string, error)) (string, error) {
	if p := getenv("CLAUDE_CODE_GIT_BASH_PATH"); p != "" && exists(p) {
		return p, nil
	}
	for _, base := range []string{getenv("ProgramFiles"), getenv("ProgramFiles(x86)"), filepath.Join(getenv("LocalAppData"), "Programs")} {
		if base == "" || base == "Programs" {
			continue
		}
		for _, rel := range []string{`Git\bin\bash.exe`, `Git\usr\bin\bash.exe`} {
			if p := filepath.Join(base, rel); exists(p) {
				return p, nil
			}
		}
	}
	if p, err := lookPath("bash.exe"); err == nil && !strings.Contains(strings.ToLower(p), `\windows\system32\`) {
		return p, nil
	}
	return "", errSinGitBash
}
