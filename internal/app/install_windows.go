//go:build windows

package app

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"syscall"
	"time"

	"github.com/luchoespejo/claude-manager/internal/service"
	"github.com/luchoespejo/claude-manager/internal/window"
	"golang.org/x/sys/windows/registry"
)

// Instalación en Windows: sin servicio ni privilegios de administrador, todo dentro del usuario.
//
//   - Un acceso directo en el menú Inicio, que abre la ventana (y arranca el servidor si hace falta).
//   - El inicio automático, con una entrada en HKCU\...\Run que arranca solo el servidor al iniciar sesión.
//
// La carpeta de estado (.runtime-*) queda junto al binario, igual que en Linux: no mover el .exe después de instalar.

const (
	runKeyPath = service.RunKeyPath
	runValue   = service.RunValue
)

const (
	createNoWindow        = 0x08000000
	createNewProcessGroup = 0x00000200
)

func startMenuLink() string {
	return filepath.Join(os.Getenv("APPDATA"), "Microsoft", "Windows", "Start Menu", "Programs", "Claude Manager.lnk")
}

// psQuote escapa para una cadena entre comillas simples de PowerShell.
func psQuote(s string) string { return strings.ReplaceAll(s, "'", "''") }

// shortcutScript es el PowerShell que crea el acceso directo (WScript.Shell, que viene en todo Windows). WindowStyle 7 es
// «minimizada»: la consola del .exe casi no se ve (además se esconde sola, ver hideOwnConsole).
func shortcutScript(link, exe string, port int) string {
	return fmt.Sprintf("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('%s');$s.TargetPath='%s';$s.Arguments='-abrir -port %d';$s.WorkingDirectory='%s';$s.WindowStyle=7;$s.Save()",
		psQuote(link), psQuote(exe), port, psQuote(filepath.Dir(exe)))
}

// autostartCommand es lo que Windows ejecuta al iniciar sesión: solo el servidor, sin ventana.
func autostartCommand(exe string, port int) string { return service.AutostartCommand(exe, port) }

func installCmd(port int) int {
	exe := service.SelfPath()
	if portUp(port) {
		fmt.Fprint(os.Stderr, aviso("El puerto %d ya está ocupado por otra instancia. Cerrala (claude-manager.exe -desinstalar, o el Administrador de tareas) y volvé a instalar.\n", port))
		return 1
	}
	link := startMenuLink()
	os.MkdirAll(filepath.Dir(link), 0o755)
	if out, err := exec.Command("powershell", "-NoProfile", "-NonInteractive", "-Command", shortcutScript(link, exe, port)).CombinedOutput(); err != nil {
		fmt.Fprint(os.Stderr, aviso("no pude crear el acceso directo: %v\n%s\n", err, strings.TrimSpace(string(out))))
		return 1
	}
	k, _, err := registry.CreateKey(registry.CURRENT_USER, runKeyPath, registry.SET_VALUE)
	if err != nil {
		fmt.Fprintln(os.Stderr, aviso("no pude registrar el inicio automático:"), err)
		return 1
	}
	defer k.Close()
	if err := k.SetStringValue(runValue, autostartCommand(exe, port)); err != nil {
		fmt.Fprintln(os.Stderr, aviso("no pude registrar el inicio automático:"), err)
		return 1
	}
	fmt.Print(aviso("Listo.\n  Menú Inicio:  Claude Manager (%s)\n  Arranca solo al iniciar sesión (solo el servidor; la ventana se abre desde el menú Inicio).\n  Estado: %s\n", link, runtimeFor(port)))
	return 0
}

func uninstallCmd() int {
	os.Remove(startMenuLink())
	if k, err := registry.OpenKey(registry.CURRENT_USER, runKeyPath, registry.SET_VALUE); err == nil {
		k.DeleteValue(runValue)
		k.Close()
	}
	// Corta el servidor que esté corriendo (menos este mismo proceso): no hay servicio que bajar.
	exe := service.SelfPath()
	closeNativa()
	exec.Command("taskkill", "/F", "/T", "/IM", filepath.Base(exe), "/FI", fmt.Sprintf("PID ne %d", os.Getpid())).Run()
	fmt.Println(aviso("Acceso directo, inicio automático y servidor quitados. El estado (.runtime-*) y los logins de las cuentas no se tocaron."))
	return 0
}

// closeNativa cierra las ventanas nativas: Windows no deja reemplazar ni borrar un .exe en uso. Primero se les pide, así guardan lo que
// se estaba escribiendo; a la que no contesta se la corta.
func closeNativa() {
	const name = window.NativaName + ".exe"
	exec.Command("taskkill", "/IM", name).Run()
	for range 20 {
		out, err := exec.Command("tasklist", "/NH", "/FI", "IMAGENAME eq "+name).Output()
		if err != nil || !strings.Contains(string(out), name) {
			return
		}
		time.Sleep(100 * time.Millisecond)
	}
	exec.Command("taskkill", "/F", "/IM", name).Run()
}

// openCmd es lo que ejecuta el acceso directo: arranca el servidor si no está arriba y abre (o trae al frente) la ventana.
func openCmd(port int) int {
	if !portUp(port) {
		cmd := exec.Command(service.SelfPath(), "-no-window", "-port", fmt.Sprint(port))
		// Aparte de esta consola y de este proceso: el servidor tiene que seguir cuando el acceso directo termina. Con CREATE_NO_WINDOW
		// (y no DETACHED_PROCESS) tiene una consola oculta que heredan sus hijos; sin consola, cada git o powershell abriría una ventana negra.
		cmd.SysProcAttr = &syscall.SysProcAttr{CreationFlags: createNoWindow | createNewProcessGroup, HideWindow: true}
		if err := cmd.Start(); err != nil {
			fmt.Fprintln(os.Stderr, aviso("no pude arrancar el servidor:"), err)
			return 1
		}
		go cmd.Wait()
		if !waitPort(port, 15*time.Second) {
			fmt.Fprintln(os.Stderr, aviso("Claude Manager no levantó."))
			return 1
		}
	}
	rt := runtimeFor(port)
	window.OpenLocal(rt, port, localURL(port, loadToken(rt)))
	return 0
}
