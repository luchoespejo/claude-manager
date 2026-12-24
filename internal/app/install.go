package app

import (
	"fmt"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/profiles"
	"github.com/luchoespejo/claude-manager/internal/service"
	"github.com/luchoespejo/claude-manager/internal/window"
)

// Instalación en la PC: la app corre como servicio de usuario (sobrevive a cerrar la terminal y arranca
// con la sesión) y se abre desde el menú de aplicaciones. El servicio no abre ventana: la abre el lanzador
// del menú (-abrir), que además enfoca la que ya esté abierta.
//
//	claude-manager -instalar      servicio + entrada en el menú
//	claude-manager -desinstalar   saca las dos cosas (el estado y los logins no se tocan)
//	claude-manager -abrir         lo que lanza el menú: arranca el servicio si hace falta y abre la ventana

const desktopName = "claude-manager.desktop"

// Nombres de antes de quitarle el "v3": se retiran al instalar para no dejar entradas duplicadas en el menú.
const (
	legacyDesktopName = "claude-manager-v3.desktop"
	legacyIconName    = "claude-manager-v3.png"
)

func desktopPath() string {
	home, _ := os.UserHomeDir()
	return filepath.Join(home, ".local", "share", "applications", desktopName)
}

func iconPath() string {
	home, _ := os.UserHomeDir()
	return filepath.Join(home, ".local", "share", "icons", "hicolor", "512x512", "apps", "claude-manager.png")
}

// desktopText es la entrada del menú. class es la clase de la ventana que se va a abrir: así el menú y la barra
// la reconocen como la misma aplicación.
func desktopText(exe string, port int, icon, class string) string {
	return fmt.Sprintf("[Desktop Entry]\nType=Application\nName=Claude Manager\nComment=Sesiones de Claude Code y orquestadores\nExec=%s -abrir -port %d\nIcon=%s\nTerminal=false\nCategories=Development;\nStartupWMClass=%s\n", exe, port, icon, class)
}

// localURL es la dirección con la clave para entrar desde esta PC.
func localURL(port int, token string) string {
	return fmt.Sprintf("http://127.0.0.1:%d/?k=%s", port, token)
}

func portUp(port int) bool {
	c, err := net.DialTimeout("tcp", fmt.Sprintf("127.0.0.1:%d", port), 400*time.Millisecond)
	if err != nil {
		return false
	}
	c.Close()
	return true
}

func waitPort(port int, d time.Duration) bool {
	for end := time.Now().Add(d); time.Now().Before(end); time.Sleep(250 * time.Millisecond) {
		if portUp(port) {
			return true
		}
	}
	return false
}

// installEnv completa, para el servicio, lo que lanzar.sh deduce al arrancar: un servicio no hereda nada.
func installEnv(root string) {
	home, _ := os.UserHomeDir()
	if os.Getenv("CPM3_PROFILES") == "" {
		if _, err := os.Stat(filepath.Join(root, "profiles.json")); err != nil {
			// Primero el lugar propio (~/.config/claude-manager/); el clon viejo de la v2 queda solo como último recurso.
			for _, p := range []string{profiles.ConfigPath(), filepath.Join(home, "apps", "claude-manager", "profiles.linux.json")} {
				if p != "" && fileExists(p) {
					os.Setenv("CPM3_PROFILES", p)
					break
				}
			}
		}
	}
	wh := filepath.Join(home, "code", "personal", "local", "whisper-local")
	if os.Getenv("CPM_WHISPER_PY") == "" && fileExists(filepath.Join(wh, ".venv", "bin", "python")) {
		os.Setenv("CPM_WHISPER_PY", filepath.Join(wh, ".venv", "bin", "python"))
		os.Setenv("CPM_WHISPER_MODELS", filepath.Join(wh, "models"))
	}
}

func fileExists(p string) bool { _, err := os.Stat(p); return err == nil }

func runInstall(port int) int {
	exe := service.SelfPath()
	installEnv(exeDir())
	if portUp(port) && !service.Active() && !service.LegacyActive() {
		fmt.Fprint(os.Stderr, aviso("El puerto %d ya está ocupado por otra instancia (¿./lanzar.sh?). Cerrala y volvé a correr la instalación: dos servidores no pueden compartir el puerto.\n", port))
		return 1
	}
	for _, m := range service.MigrateLegacy() {
		fmt.Println("Migración:", m)
	}
	removeLegacyDesktop()
	if err := service.Write(port); err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	// Para que el servicio vea el escritorio (abrir VS Code, notificaciones): es mejor esfuerzo, el menú ya lo tiene.
	exec.Command("systemctl", "--user", "import-environment", "WAYLAND_DISPLAY", "DISPLAY", "XDG_CURRENT_DESKTOP", "HYPRLAND_INSTANCE_SIGNATURE").Run()
	if out, err := exec.Command("systemctl", "--user", "enable", "--now", service.Name).CombinedOutput(); err != nil {
		fmt.Fprintf(os.Stderr, "systemctl enable: %s\n", strings.TrimSpace(string(out)))
		return 1
	}
	if icon, err := staticFS.ReadFile("static/icons/icon-512.png"); err == nil {
		os.MkdirAll(filepath.Dir(iconPath()), 0o755)
		os.WriteFile(iconPath(), icon, 0o644)
	}
	os.MkdirAll(filepath.Dir(desktopPath()), 0o755)
	if err := os.WriteFile(desktopPath(), []byte(desktopText(exe, port, iconPath(), window.LocalClass())), 0o644); err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	exec.Command("update-desktop-database", filepath.Dir(desktopPath())).Run()
	if !waitPort(port, 10*time.Second) {
		fmt.Fprint(os.Stderr, aviso("El servicio no levantó en 10 s. Mirá: journalctl --user -u %s -e\n", service.Name))
		return 1
	}
	fmt.Print(aviso("Listo.\n  Servicio:  %s (activo, arranca con tu sesión)\n  Menú:      Claude Manager (%s)\n  Logs:      journalctl --user -u %s -f\n", service.Name, desktopPath(), service.Name))
	return 0
}

func runUninstall() int {
	exec.Command("systemctl", "--user", "disable", "--now", service.Name).Run()
	service.MigrateLegacy()
	removeLegacyDesktop()
	for _, p := range []string{service.UnitPath(), desktopPath(), iconPath()} {
		os.Remove(p)
	}
	exec.Command("systemctl", "--user", "daemon-reload").Run()
	exec.Command("update-desktop-database", filepath.Dir(desktopPath())).Run()
	fmt.Println(aviso("Servicio y entrada del menú quitados. El estado (.runtime-*) y los logins de las cuentas no se tocaron."))
	return 0
}

// runOpen es lo que ejecuta el menú: si el servicio no está arriba lo arranca, y abre (o enfoca) la ventana.
func runOpen(port int) int {
	if !portUp(port) {
		exec.Command("systemctl", "--user", "start", service.Name).Run()
		if !waitPort(port, 15*time.Second) {
			msg := aviso("Claude Manager no levantó. Mirá: journalctl --user -u %s -e", service.Name)
			fmt.Fprintln(os.Stderr, msg)
			exec.Command("notify-send", "Claude Manager", msg).Run()
			return 1
		}
	}
	rt := runtimeFor(port)
	window.OpenLocal(rt, port, localURL(port, loadToken(rt)))
	return 0
}

// removeLegacyDesktop saca la entrada del menú y el icono con el nombre de antes.
func removeLegacyDesktop() {
	home, _ := os.UserHomeDir()
	os.Remove(filepath.Join(home, ".local", "share", "applications", legacyDesktopName))
	os.Remove(filepath.Join(home, ".local", "share", "icons", "hicolor", "512x512", "apps", legacyIconName))
}

func runtimeFor(port int) string { return migrateRuntime(exeDir(), port) }

// migrateRuntime devuelve la carpeta de estado de esta instancia (.runtime-<puerto>, junto al binario). Si todavía
// existe la de antes (.runtime-v3-<puerto>) y la nueva no, la renombra: lleva la clave, los workspaces, el consumo y los
// ajustes, y sin esto la app arrancaría vacía. Es idempotente y no pisa nada.
func migrateRuntime(dir string, port int) string {
	nuevo := filepath.Join(dir, fmt.Sprintf(".runtime-%d", port))
	viejo := filepath.Join(dir, fmt.Sprintf(".runtime-v3-%d", port))
	if !fileExists(nuevo) && fileExists(viejo) {
		if err := os.Rename(viejo, nuevo); err != nil {
			return viejo // sin poder moverla, se sigue con la que tiene los datos
		}
	}
	return nuevo
}
