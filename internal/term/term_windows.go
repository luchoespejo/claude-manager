//go:build windows

package term

import (
	"fmt"
	"os"
	"os/exec"
	"sync"
	"time"

	"github.com/aymanbagabas/go-pty"
)

// Las terminales de Windows usan ConPTY, el pseudo-terminal de Windows 10 (1809) en adelante, a través de go-pty (que usa
// exactamente las llamadas del sistema, sin reinventarlas). A diferencia de Unix, ahí el proceso nace junto con el pseudo-terminal:
// no lo lanza exec.Cmd.Start. Por eso startPTY solo toma de cmd lo que describe (ruta, argumentos, carpeta, entorno) y lo vuelve a
// armar con go-pty.

// drainWait es lo que se espera, tras terminar el proceso, antes de cerrar el pseudo-terminal: ConPTY sigue entregando la
// salida pendiente un rato después de que el proceso muere, y cerrarlo antes la cortaría.
const drainWait = 150 * time.Millisecond

// conPTY adapta un pty de go-pty a ptyConn. ConPTY no avisa el fin de la salida cuando el proceso termina (la lectura sigue
// abierta hasta cerrar el pseudo-terminal), así que una goroutine espera al proceso, deja drenar la salida y lo cierra: eso es
// lo que hace que Read devuelva error y la terminal se entere de que terminó.
type conPTY struct {
	pty   pty.Pty
	cmd   *pty.Cmd
	done  chan struct{} // se cierra cuando el proceso terminó y el pseudo-terminal ya se cerró
	err   error
	close sync.Once
}

func startPTY(cmd *exec.Cmd, rows, cols uint16) (ptyConn, error) {
	if cmd.Err != nil {
		return nil, cmd.Err
	}
	p, err := pty.New()
	if err != nil {
		return nil, fmt.Errorf("ConPTY no disponible (hace falta Windows 10 1809 o más nuevo): %w", err)
	}
	if err := p.Resize(int(cols), int(rows)); err != nil {
		p.Close()
		return nil, err
	}
	c := p.Command(cmd.Path, cmd.Args[1:]...)
	c.Dir, c.Env = cmd.Dir, cmd.Env
	if err := c.Start(); err != nil {
		p.Close()
		return nil, err
	}
	cp := &conPTY{pty: p, cmd: c, done: make(chan struct{})}
	go func() {
		cp.err = c.Wait()
		time.Sleep(drainWait)
		cp.Close()
		close(cp.done)
	}()
	return cp, nil
}

func (c *conPTY) Read(b []byte) (int, error)  { return c.pty.Read(b) }
func (c *conPTY) Write(b []byte) (int, error) { return c.pty.Write(b) }

// Close cierra el pseudo-terminal una sola vez (cerrar dos veces los manejadores de Windows es un error grave).
func (c *conPTY) Close() error {
	var err error
	c.close.Do(func() { err = c.pty.Close() })
	return err
}

func (c *conPTY) Resize(rows, cols uint16) { c.pty.Resize(int(cols), int(rows)) }

func (c *conPTY) Wait() error {
	<-c.done
	return c.err
}

func (c *conPTY) Pid() int {
	if c.cmd.Process == nil {
		return 0
	}
	return c.cmd.Process.Pid
}

func setWinsize(f *os.File, rows, cols uint16) {}
