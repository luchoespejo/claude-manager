//go:build !windows

package window

import (
	"fmt"
	"os"
	"os/exec"
)

const exeSuffix = ""

// focusNative: fuera de Windows el foco lo resuelve Hyprland (focusExisting).
func focusNative(string) bool { return false }

// focusNativa trae al frente la ventana nativa de este servidor. Fuera de Hyprland no hay cómo buscarla y se abre otra.
func focusNativa(port int) bool {
	if _, err := exec.LookPath("hyprctl"); err != nil {
		return false
	}
	out, err := exec.Command("hyprctl", "clients", "-j").Output()
	if err != nil {
		return false
	}
	addr := findNativa(out, func(pid int) bool {
		b, err := os.ReadFile(fmt.Sprintf("/proc/%d/cmdline", pid))
		return err == nil && nativaPort(string(b)) == fmt.Sprint(port)
	})
	return addr != "" && focus(addr)
}
