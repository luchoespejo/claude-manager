//go:build !windows

package window

import "os/exec"

// findBrowser busca un Chromium para abrir la ventana en modo app.
func findBrowser() string {
	for _, name := range []string{"chromium", "google-chrome-stable", "google-chrome", "brave", "microsoft-edge-stable"} {
		if p, err := exec.LookPath(name); err == nil {
			return p
		}
	}
	return ""
}

// appCmd arma el comando que abre el navegador. Si Chromium cuelga del servicio, reiniciarlo mata la ventana y Chromium, al
// volver a abrirse, restaura la que se cortó además de la nueva: quedan dos. En un scope aparte la ventana sobrevive al
// reinicio y se reconecta sola.
func appCmd(browser string, args []string) *exec.Cmd {
	if sr, err := exec.LookPath("systemd-run"); err == nil {
		return exec.Command(sr, append([]string{"--user", "--scope", "--collect", "--quiet", "--", browser}, args...)...)
	}
	return exec.Command(browser, args...)
}

// sizeArgs: fuera de Windows la ventana parte de 1600x950 y su lugar lo resuelve el gestor de ventanas (Hyprland).
func sizeArgs() []string { return []string{"--window-size=1600,950"} }
