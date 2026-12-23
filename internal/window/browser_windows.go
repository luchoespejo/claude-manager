//go:build windows

package window

import (
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
)

// findBrowser busca Edge o Chrome para abrir la ventana en modo app. Edge viene con Windows 10 y 11, así que casi siempre hay uno.
func findBrowser() string {
	return findBrowserIn(os.Getenv, func(p string) bool { st, err := os.Stat(p); return err == nil && st.Mode().IsRegular() })
}

func findBrowserIn(getenv func(string) string, exists func(string) bool) string {
	rels := []string{
		`Microsoft\Edge\Application\msedge.exe`,
		`Google\Chrome\Application\chrome.exe`,
		`BraveSoftware\Brave-Browser\Application\brave.exe`,
	}
	for _, key := range []string{"ProgramFiles(x86)", "ProgramFiles", "LocalAppData"} {
		base := getenv(key)
		if base == "" {
			continue
		}
		for _, rel := range rels {
			if p := filepath.Join(base, rel); exists(p) {
				return p
			}
		}
	}
	for _, name := range []string{"msedge.exe", "chrome.exe"} {
		if p, err := exec.LookPath(name); err == nil {
			return p
		}
	}
	return ""
}

// appCmd: en Windows no hace falta aislar nada del servicio. Se lanza aparte de la consola para que cerrarla no cierre la ventana.
func appCmd(browser string, args []string) *exec.Cmd {
	cmd := exec.Command(browser, args...)
	cmd.SysProcAttr = &syscall.SysProcAttr{CreationFlags: 0x00000200} // CREATE_NEW_PROCESS_GROUP
	return cmd
}

// sizeArgs: en Windows la ventana abre maximizada cada vez, aunque se haya cerrado achicada. No puede ir con --window-size: si están
// los dos, Edge usa el tamaño y no maximiza (probado).
func sizeArgs() []string { return []string{"--start-maximized"} }
