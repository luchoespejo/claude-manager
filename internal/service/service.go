// Package service maneja el servicio de usuario de systemd con el que corre la app: su unidad, el inicio
// automático y la ruta del binario. Solo Linux; en otros sistemas el inicio automático no existe.
package service

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
)

// Name es el nombre de la unidad (sin .service).
const Name = "claude-manager"

// legacyName es cómo se llamaba la unidad antes de quitarle el "v3" al nombre.
const legacyName = "claude-manager-v3"

// UnitPath es dónde vive el archivo de la unidad de usuario.
func UnitPath() string {
	home, _ := os.UserHomeDir()
	return filepath.Join(home, ".config", "systemd", "user", Name+".service")
}

// SelfPath es el binario que está corriendo. Si lo reemplazaron mientras corría (lanzar.sh lo hace al
// recompilar), Linux agrega " (deleted)" y la ruta sin eso apunta ya a la versión nueva.
func SelfPath() string {
	exe, err := os.Executable()
	if err != nil {
		return os.Args[0]
	}
	return strings.TrimSuffix(exe, " (deleted)")
}

// UnitText arma el servicio de usuario. Lleva lo que la app necesita y un servicio no hereda: el PATH (para
// encontrar claude y git), dónde están las cuentas y el dictado. Sin ventana (la abre el lanzador del menú) y con icono en la bandeja.
//
// Arranca con la sesión gráfica (graphical-session.target) y no con el login (default.target): el administrador de
// usuario levanta los servicios de default.target unos segundos antes de que exista Hyprland, y un servicio que nace
// antes no recibe WAYLAND_DISPLAY ni HYPRLAND_INSTANCE_SIGNATURE. Sin eso no puede abrir la ventana ni el editor, y el
// clic en el icono de la bandeja no hace nada hasta salir y volver a abrir desde el menú. No lleva PartOf= a propósito:
// con él, reiniciar el target reiniciaría el servicio y cortaría las sesiones.
func UnitText(exe string, port int, getenv func(string) string) string {
	var env strings.Builder
	for _, k := range []string{"PATH", "CPM3_PROFILES", "CPM_WHISPER_PY", "CPM_WHISPER_MODELS"} {
		if v := getenv(k); v != "" {
			fmt.Fprintf(&env, "Environment=%s=%s\n", k, v)
		}
	}
	return fmt.Sprintf("[Unit]\nDescription=Claude Manager\nAfter=graphical-session.target\n\n[Service]\nExecStart=%s -port %d -no-window -tray\n%sRestart=on-failure\n\n[Install]\nWantedBy=graphical-session.target\n", exe, port, env.String())
}

// Write deja la unidad escrita y systemd la relee.
func Write(port int) error {
	if err := os.MkdirAll(filepath.Dir(UnitPath()), 0o755); err != nil {
		return err
	}
	if err := os.WriteFile(UnitPath(), []byte(UnitText(SelfPath(), port, os.Getenv)), 0o644); err != nil {
		return err
	}
	exec.Command("systemctl", "--user", "daemon-reload").Run()
	return nil
}

// Active dice si la unidad está corriendo ahora.
func Active() bool {
	return exec.Command("systemctl", "--user", "is-active", "--quiet", Name).Run() == nil
}

// AutostartEnabled dice si el servicio arranca con la sesión.
func AutostartEnabled() bool {
	if runtime.GOOS == "windows" {
		return winAutostartEnabled()
	}
	if runtime.GOOS != "linux" {
		return false
	}
	return exec.Command("systemctl", "--user", "is-enabled", "--quiet", Name).Run() == nil
}

// SetAutostart activa o desactiva el inicio con la sesión; al activar reescribe la unidad con el binario actual.
func SetAutostart(on bool, port int) error {
	if runtime.GOOS == "windows" {
		return winSetAutostart(on, port)
	}
	if runtime.GOOS != "linux" {
		return errors.New("el inicio automático solo está hecho para Linux (systemd) y Windows")
	}
	if on {
		if err := Write(port); err != nil {
			return err
		}
	}
	verb := "disable"
	if on {
		verb = "enable"
	}
	if out, err := exec.Command("systemctl", "--user", verb, Name).CombinedOutput(); err != nil {
		return fmt.Errorf("systemctl %s: %s", verb, strings.TrimSpace(string(out)))
	}
	return nil
}

// systemctl corre `systemctl --user ...`. Es una variable para que los tests no toquen el systemd real: bajar una
// unidad con el mismo nombre que la de la máquina pararía el servicio que está corriendo.
var systemctl = func(args ...string) error {
	return exec.Command("systemctl", append([]string{"--user"}, args...)...).Run()
}

// LegacyActive dice si la unidad con el nombre viejo (claude-manager-v3) está corriendo.
func LegacyActive() bool {
	return exec.Command("systemctl", "--user", "is-active", "--quiet", legacyName).Run() == nil
}

// MigrateLegacy despeja el lugar del nombre nuevo y retira lo anterior. Devuelve una línea por cosa que movió, para
// que la instalación lo cuente. Hace dos cosas:
//
//   - Quita la unidad vieja claude-manager-v3 (la baja y borra su archivo): si siguiera, dos servicios pelearían por el puerto.
//   - Aparta la unidad de la versión en Python si ocupa el nombre claude-manager.service (y su carpeta .d con ajustes), porque
//     el nombre nuevo es justamente ese y systemd mezclaría sus ajustes con la unidad nueva. No se borra: queda como .bak-python.
//
// Bajar la unidad vieja corta las sesiones; es lo mismo que reiniciar, y solo ocurre al instalar con el nombre viejo activo.
func MigrateLegacy() []string {
	var moved []string
	dir := filepath.Dir(UnitPath())

	oldUnit := filepath.Join(dir, legacyName+".service")
	if _, err := os.Stat(oldUnit); err == nil {
		systemctl("disable", "--now", legacyName)
		if os.Remove(oldUnit) == nil {
			moved = append(moved, "unidad vieja "+legacyName+" quitada")
		}
	}

	if b, err := os.ReadFile(UnitPath()); err == nil && strings.Contains(string(b), "server.py") {
		systemctl("disable", "--now", Name)
		if os.Rename(UnitPath(), UnitPath()+".bak-python") == nil {
			moved = append(moved, "unidad de la versión en Python apartada en "+UnitPath()+".bak-python")
		}
		if d := UnitPath() + ".d"; fileExists(d) && os.Rename(d, d+".bak-python") == nil {
			moved = append(moved, "su carpeta .d apartada en "+d+".bak-python")
		}
	}

	if len(moved) > 0 {
		systemctl("daemon-reload")
	}
	return moved
}

func fileExists(p string) bool { _, err := os.Stat(p); return err == nil }
