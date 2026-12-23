// Package term es una terminal viva: un proceso dentro de un pseudo-terminal, su historial reciente y las ventanas conectadas.
// Sabe de bytes, tamaño y procesos; no sabe de Claude, de cuentas ni de HTTP. Quien la usa se entera de lo que pasa por Hooks.
package term

import (
	"encoding/json"
	"fmt"
	"github.com/luchoespejo/claude-manager/internal/procgroup"
	"io"
	"os"
	"os/exec"
	"sync"
	"time"
)

// ptyConn es el lado del servidor de un pseudo-terminal: lo que se lee es la salida del proceso, lo que se escribe es su
// entrada. Es lo único que Terminal necesita del sistema, así cada sistema (pty en Unix, ConPTY en Windows) aporta el suyo en
// term_unix.go / term_windows.go sin tocar el resto.
//
// Wait espera a que el proceso termine (puede llamarse varias veces) y Pid es el del proceso: en Unix los da el *exec.Cmd que
// lanzó el pty; en Windows, el que lanzó ConPTY, porque ahí el proceso nace con el pseudo-terminal y no con exec.Cmd.
type ptyConn interface {
	io.ReadWriteCloser
	Resize(rows, cols uint16)
	Wait() error
	Pid() int
}

// filePTY es un pty hecho con un *os.File: el caso de Unix y el de las pruebas (UseFile, donde no hay proceso: cmd es nil).
type filePTY struct {
	*os.File
	cmd *exec.Cmd
}

func (p filePTY) Resize(rows, cols uint16) { setWinsize(p.File, rows, cols) }

func (p filePTY) Wait() error {
	if p.cmd == nil {
		return nil
	}
	return p.cmd.Wait()
}

func (p filePTY) Pid() int {
	if p.cmd == nil || p.cmd.Process == nil {
		return 0
	}
	return p.cmd.Process.Pid
}

// ScrollbackBytes es lo que se repite al reconectar una ventana.
const ScrollbackBytes = 1 << 20

// Tamaño con el que arranca una terminal que todavía no tuvo ventana.
const defaultRows, defaultCols = 30, 110

// exitNotice es lo que se escribe en la terminal cuando el proceso termina.
const exitNotice = "\r\n\x1b[2m[proceso terminado · clic derecho → Reiniciar]\x1b[0m\r\n"

// Client es una ventana conectada a la terminal. Cada una tiene su cola: si una ventana se traba, no frena la lectura de la
// terminal ni a las demás ventanas.
type Client struct {
	Out  chan []byte // salida de la terminal; se cierra si la ventana se traba o se desconecta
	Ctrl chan string // mensajes de control (por ahora, cambios de tamaño hechos desde otra ventana)
}

// Hooks son los avisos que la terminal le da a quien la usa. Se llaman sin candado y desde la goroutine que lee la terminal.
type Hooks struct {
	// OnOutput: llegó salida nueva.
	OnOutput func(now time.Time)
	// OnExit: el proceso terminó. current dice si seguía siendo el proceso de la terminal: un reinicio pudo lanzar otro antes.
	OnExit func(current bool)
}

// Terminal es un pty con su historial y sus ventanas. El valor cero sirve; se arranca con Spawn y Pump.
type Terminal struct {
	mu         sync.Mutex
	ptmx       ptyConn
	cmd        *exec.Cmd
	buf        []byte
	clients    map[*Client]struct{}
	rows, cols uint16
	alive      bool
}

// Spawn lanza cmd dentro de un pty con el tamaño actual (o el de fábrica la primera vez). El historial se conserva: un
// reinicio sigue en la misma pantalla.
func (t *Terminal) Spawn(cmd *exec.Cmd) error {
	t.mu.Lock()
	rows, cols := t.rows, t.cols
	t.mu.Unlock()
	if rows == 0 {
		rows, cols = defaultRows, defaultCols
	}
	ptmx, err := startPTY(cmd, rows, cols)
	if err != nil {
		return fmt.Errorf("no pude abrir la terminal: %w", err)
	}
	procgroup.Adopt(ptmx.Pid()) // en Windows mete el árbol en un Job Object; en Unix no hace nada
	t.mu.Lock()
	t.ptmx, t.cmd, t.alive, t.rows, t.cols = ptmx, cmd, true, rows, cols
	t.mu.Unlock()
	return nil
}

// Pump lee la terminal y reparte la salida a las ventanas. Es una goroutine por terminal: el resto del servidor nunca espera a
// una terminal (la lección de Alethe). Va después de Spawn, y puede ir después de escribir el primer comando.
func (t *Terminal) Pump(h Hooks) {
	t.mu.Lock()
	ptmx, cmd := t.ptmx, t.cmd
	t.mu.Unlock()
	go t.pump(ptmx, cmd, h)
}

func (t *Terminal) pump(ptmx ptyConn, cmd *exec.Cmd, h Hooks) {
	chunk := make([]byte, 32*1024)
	for {
		n, err := ptmx.Read(chunk)
		if n > 0 {
			data := append([]byte(nil), chunk[:n]...)
			t.mu.Lock()
			t.buf = append(t.buf, data...)
			if len(t.buf) > ScrollbackBytes {
				t.buf = append([]byte(nil), t.buf[len(t.buf)-ScrollbackBytes:]...)
			}
			for c := range t.clients {
				select {
				case c.Out <- data:
				default: // ventana trabada: se le corta y al reconectar recibe la repetición
					close(c.Out)
					delete(t.clients, c)
				}
			}
			t.mu.Unlock()
			if h.OnOutput != nil {
				h.OnOutput(time.Now())
			}
		}
		if err != nil {
			break
		}
	}
	ptmx.Wait()
	procgroup.Release(ptmx.Pid()) // lo que el proceso dejó vivo se va con él
	t.mu.Lock()
	// Se cierra bajo el candado: Resize usa el descriptor con el candado tomado y solo si sigue vivo, así nunca toca uno cerrado.
	ptmx.Close()
	current := t.cmd == cmd // un reinicio ya pudo haber lanzado otro proceso
	if current {
		t.alive = false
		t.buf = append(t.buf, exitNotice...)
		for c := range t.clients {
			select {
			case c.Out <- []byte(exitNotice):
			default:
			}
		}
	}
	t.mu.Unlock()
	if h.OnExit != nil {
		h.OnExit(current)
	}
}

// Attach conecta una ventana. Devuelve su cliente, el historial para repetirle y el tamaño actual.
func (t *Terminal) Attach() (c *Client, replay []byte, rows, cols uint16) {
	c = &Client{Out: make(chan []byte, 512), Ctrl: make(chan string, 8)}
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.clients == nil {
		t.clients = map[*Client]struct{}{}
	}
	t.clients[c] = struct{}{}
	return c, append([]byte(nil), t.buf...), t.rows, t.cols
}

// Detach desconecta una ventana (si ya la habían cortado por trabada, no hace nada).
func (t *Terminal) Detach(c *Client) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if _, ok := t.clients[c]; ok {
		delete(t.clients, c)
		close(c.Out)
	}
}

// Write manda bytes al proceso, si está vivo.
func (t *Terminal) Write(data []byte) {
	t.mu.Lock()
	ptmx, alive := t.ptmx, t.alive
	t.mu.Unlock()
	if alive {
		ptmx.Write(data)
	}
}

// Resize cambia el tamaño: manda la última ventana que lo pide, y las demás se adaptan a ese tamaño. A quien lo pidió también se
// le avisa, con mine: si dos ventanas lo piden casi a la vez, el orden en que llegan los avisos le dice a cada una cuál quedó.
func (t *Terminal) Resize(rows, cols uint16, from *Client) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if rows < 2 || cols < 10 || (rows == t.rows && cols == t.cols) {
		return
	}
	t.rows, t.cols = rows, cols
	if t.alive {
		t.ptmx.Resize(rows, cols)
	}
	for c := range t.clients {
		msg, _ := json.Marshal(map[string]any{"t": "size", "rows": rows, "cols": cols, "mine": c == from})
		select {
		case c.Ctrl <- string(msg):
		default:
		}
	}
}

// Kill corta el grupo de procesos entero (shell, claude y lo que hayan lanzado). SIGHUP es lo que recibe un proceso cuando se
// cierra su terminal; si a los 2 s sigue vivo, SIGKILL.
func (t *Terminal) Kill() {
	t.mu.Lock()
	ptmx, alive := t.ptmx, t.alive
	t.mu.Unlock()
	if !alive || ptmx == nil || ptmx.Pid() == 0 {
		return
	}
	procgroup.Stop(ptmx.Pid(), true)
}

// Alive dice si el proceso sigue vivo.
func (t *Terminal) Alive() bool {
	t.mu.Lock()
	defer t.mu.Unlock()
	return t.alive
}

// Pid es el del proceso vivo, o 0 si no hay.
func (t *Terminal) Pid() int {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.alive && t.ptmx != nil {
		return t.ptmx.Pid()
	}
	return 0
}

// Size es el tamaño actual (0, 0 si todavía no arrancó).
func (t *Terminal) Size() (rows, cols uint16) {
	t.mu.Lock()
	defer t.mu.Unlock()
	return t.rows, t.cols
}

// Tail devuelve una copia de los últimos n bytes de salida (todo el historial si es más corto).
func (t *Terminal) Tail(n int) []byte {
	t.mu.Lock()
	defer t.mu.Unlock()
	tail := t.buf
	if len(tail) > n {
		tail = tail[len(tail)-n:]
	}
	return append([]byte(nil), tail...)
}

// Append agrega bytes al historial sin pasarlos al proceso: sirve para dejar la pantalla limpia antes de un reinicio.
func (t *Terminal) Append(b []byte) {
	t.mu.Lock()
	t.buf = append(t.buf, b...)
	t.mu.Unlock()
}

// Reset reemplaza el historial. Lo usan las pruebas de lo que se reconoce en pantalla.
func (t *Terminal) Reset(b []byte) {
	t.mu.Lock()
	t.buf = append([]byte(nil), b...)
	t.mu.Unlock()
}

// UseFile hace que la terminal escriba en f como si fuera su pty y la da por viva. Solo para pruebas de lo que se le escribe al
// proceso, sin lanzar uno.
func (t *Terminal) UseFile(f *os.File) {
	t.mu.Lock()
	t.ptmx, t.alive = filePTY{File: f}, true
	t.mu.Unlock()
}
