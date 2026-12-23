// Package window abre la interfaz en una ventana propia (Chromium en modo app) o, si ya hay una abierta,
// la trae al frente. No conoce el servidor: recibe la carpeta de runtime y la URL.
package window

import (
	"encoding/json"
	"fmt"
	"log"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// Class es el --class de la ventana: así el menú y la barra la reconocen como la misma aplicación.
const Class = "claude-manager"

const title = "Claude Manager"

// lightFlags recortan lo que un navegador hace de más para esta ventana, que solo muestra la interfaz local: sin
// extensiones, sin sincronización, sin consultas ni actualizaciones en segundo plano, sin telemetría y un solo proceso de
// render. Medido contra la ventana sin flags: de 338 MB a 298 MB (PSS). No se toca nada de la GPU a propósito: ayuda al
// dibujado de las terminales y apagarla pasa ese trabajo a la CPU.
var lightFlags = []string{
	"--renderer-process-limit=1",
	"--disable-extensions",
	"--disable-background-networking",
	"--disable-sync",
	"--disable-component-update",
	"--disable-default-apps",
	"--no-pings",
	"--disable-breakpad",
	"--metrics-recording-only",
	"--disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication,CertificateTransparencyComponentUpdater",
}

// find busca la ventana ya abierta entre los clientes de Hyprland (`hyprctl clients -j`).
// Se la reconoce por el título ("Claude Manager") o, si el título
// cambió —por ejemplo la página de error mientras el servidor se reinicia—, porque la ventana pertenece al
// Chromium que arrancó esta app con su perfil propio. `owns` dice si un pid es de ese Chromium.
func find(clients []byte, owns func(pid int) bool) string {
	var list []struct {
		Address string `json:"address"`
		Title   string `json:"title"`
		Pid     int    `json:"pid"`
	}
	if json.Unmarshal(clients, &list) != nil {
		return ""
	}
	for _, c := range list {
		if c.Title == title || (owns != nil && c.Pid > 0 && owns(c.Pid)) {
			return c.Address
		}
	}
	return ""
}

// focusExisting trae al frente la ventana abierta en vez de abrir otra (así no se acumulan ventanas).
// Devuelve false si no hay Hyprland o no hay ventana, y entonces se abre una nueva.
func focusExisting(runtime string) bool {
	if _, err := exec.LookPath("hyprctl"); err != nil {
		return false
	}
	out, err := exec.Command("hyprctl", "clients", "-j").Output()
	if err != nil {
		return false
	}
	profile := "--user-data-dir=" + filepath.Join(runtime, "browser")
	owns := func(pid int) bool {
		b, err := os.ReadFile(fmt.Sprintf("/proc/%d/cmdline", pid))
		return err == nil && strings.Contains(strings.ReplaceAll(string(b), "\x00", " "), profile)
	}
	addr := find(out, owns)
	return addr != "" && focus(addr)
}

// focus pone el foco en una ventana. Hyprland 0.56+ configura con Lua y el dispatcher viejo
// (`focuswindow address:…`) falla con "')' expected"; por eso se prueba primero la sintaxis nueva y, si no
// contesta "ok" (hyprctl sale con 0 aunque diga "window not found"), la anterior.
func focus(addr string) bool {
	tries := [][]string{
		{"dispatch", fmt.Sprintf(`hl.dsp.focus({ window = "address:%s" })`, addr)},
		{"dispatch", "focuswindow", "address:" + addr},
	}
	for _, args := range tries {
		if out, err := exec.Command("hyprctl", args...).Output(); err == nil && strings.TrimSpace(string(out)) == "ok" {
			return true
		}
	}
	return false
}

// Open abre Chromium en modo app con un perfil propio (dentro de runtime): así es una ventana aparte, con su propio icono en la barra, y no
// se mezcla con el navegador de todos los días. Si ya hay una, la enfoca. Es el respaldo de la nativa (nativa.go).
func Open(runtime, url string) {
	if focusExisting(runtime) || focusNative(runtime) {
		return
	}
	if _, err := launch(runtime, url, Class); err != nil {
		log.Printf("%v", err)
	}
}

// OpenSeparate abre una ventana que NO reemplaza ni enfoca a la de esta instancia: la de otra PC (ver internal/remoto). Tiene su
// propio perfil dentro de dir y su propia clase. Devuelve cuando la ventana se cierra (con su propio perfil, Chromium no entrega
// la ventana a otro proceso y el comando vive mientras haya una abierta), para que quien la lanzó pueda apagar el túnel.
func OpenSeparate(dir, url, class string) error {
	cmd, err := launch(dir, url, class)
	if err != nil {
		return err
	}
	return cmd.Wait()
}

// launch arranca Chromium en modo app sobre url, con el perfil dir/browser y la clase dada.
func launch(dir, url, class string) (*exec.Cmd, error) {
	browser := findBrowser()
	if browser == "" {
		return nil, fmt.Errorf("no encontré Chromium ni Chrome: abrí a mano %s", url)
	}
	args := append([]string{"--app=" + url, "--no-first-run", "--hide-crash-restore-bubble",
		"--class=" + class, "--user-data-dir=" + filepath.Join(dir, "browser")}, lightFlags...)
	args = append(args, sizeArgs()...)
	cmd := appCmd(browser, args)
	if err := cmd.Start(); err != nil {
		return nil, fmt.Errorf("no pude abrir la ventana: %w", err)
	}
	if class == Class {
		go cmd.Wait() // que no quede como zombie
	}
	return cmd, nil
}
