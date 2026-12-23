package window

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// La ventana nativa (escritorio/, en Rust) se instala aparte del servidor. Donde no está, se sigue con la de Chromium.
// NativaName es el programa y la clase de la ventana.
const NativaName = "claude-manager-nativa"

// NativaPath devuelve dónde está instalada la ventana nativa, o "" si no está. Primero al lado del servidor, que es como la dejan los
// instaladores: así cada uno abre la de su misma versión. Mira también ~/.local/bin porque un servicio puede arrancar sin esa carpeta en
// el PATH.
func NativaPath() string {
	if exe, err := os.Executable(); err == nil {
		if p := filepath.Join(filepath.Dir(exe), NativaName+exeSuffix); fileExists(p) {
			return p
		}
	}
	if p, err := exec.LookPath(NativaName); err == nil {
		return p
	}
	if home, err := os.UserHomeDir(); err == nil {
		if p := filepath.Join(home, ".local", "bin", NativaName); fileExists(p) {
			return p
		}
	}
	return ""
}

// OpenLocal abre la ventana de este servidor, o trae al frente la que ya está: la nativa si está instalada y, si no, la de Chromium.
func OpenLocal(runtime string, port int, url string) {
	if !OpenNativa(runtime, port) {
		Open(runtime, url)
	}
}

// LocalClass es la clase de la ventana que abre OpenLocal. La entrada del menú la lleva para que la barra las reconozca como la misma
// aplicación.
func LocalClass() string {
	if NativaPath() != "" {
		return NativaName
	}
	return Class
}

// OpenNativa abre la ventana nativa sobre este servidor o trae al frente la que ya está. Devuelve false si no está instalada o no
// arrancó, para seguir con la otra.
func OpenNativa(runtime string, port int) bool {
	bin := NativaPath()
	if bin == "" {
		return false
	}
	if focusNativa(port) {
		return true
	}
	cmd := appCmd(bin, []string{"--puerto", fmt.Sprint(port), "--runtime", runtime})
	if cmd.Start() != nil {
		return false
	}
	go cmd.Wait() // que no quede como zombie
	return true
}

// OpenNativaRemota abre la ventana nativa de otra PC, que arma su propio túnel. Llama a opened cuando ya abrió y vuelve cuando se
// cierra, o antes con el motivo si no se pudo.
func OpenNativaRemota(name string, opened func()) error {
	bin := NativaPath()
	if bin == "" {
		return errors.New("la ventana nativa no está instalada")
	}
	cmd := appCmd(bin, []string{"--remoto", name})
	out, err := cmd.StdoutPipe()
	if err != nil {
		return err
	}
	if err := cmd.Start(); err != nil {
		return err
	}
	line, _ := bufio.NewReader(out).ReadString('\n')
	if err := nativaAnswer(line); err != nil {
		cmd.Wait()
		return err
	}
	opened()
	return cmd.Wait()
}

// nativaAnswer interpreta lo primero que escribe la ventana de otra PC: «lista», o «error: …».
func nativaAnswer(line string) error {
	switch line = strings.TrimSpace(line); line {
	case "lista":
		return nil
	case "":
		return errors.New("la ventana no llegó a abrirse")
	default:
		return errors.New(strings.TrimPrefix(line, "error: "))
	}
}

// findNativa busca la ventana nativa de este servidor. Las de otras PCs tienen la misma clase pero llevan el nombre en el título.
func findNativa(clients []byte, owns func(pid int) bool) string {
	var list []struct {
		Address string `json:"address"`
		Class   string `json:"class"`
		Title   string `json:"title"`
		Pid     int    `json:"pid"`
	}
	if json.Unmarshal(clients, &list) != nil {
		return ""
	}
	for _, c := range list {
		if c.Class == NativaName && c.Title == title && owns(c.Pid) {
			return c.Address
		}
	}
	return ""
}

// nativaPort saca el puerto de los argumentos de la ventana (como los da /proc, separados por NUL). Sin --puerto usa el 8790.
func nativaPort(cmdline string) string {
	args := strings.Split(cmdline, "\x00")
	for i, a := range args {
		if a == "--puerto" && i+1 < len(args) {
			return args[i+1]
		}
	}
	return "8790"
}

func fileExists(p string) bool {
	st, err := os.Stat(p)
	return err == nil && !st.IsDir()
}
