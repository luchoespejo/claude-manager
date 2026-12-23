//go:build windows

package term

import (
	"os/exec"
	"strings"
	"testing"
	"time"
)

// Pruebas de ConPTY con cmd.exe, que está en toda Windows (las demás pruebas del paquete usan sh y necesitan Git Bash).
// Corren en CI sobre Windows de verdad: es la forma de verificar esta fase sin una máquina a mano.

func runCmd(t *testing.T, term *Terminal, args ...string) chan bool {
	t.Helper()
	exited := make(chan bool, 1)
	if err := term.Spawn(exec.Command("cmd.exe", args...)); err != nil {
		t.Fatal(err)
	}
	term.Pump(Hooks{OnExit: func(current bool) { exited <- current }})
	return exited
}

func TestConPTYOutputAndExit(t *testing.T) {
	var term Terminal
	exited := runCmd(t, &term, "/c", "echo hola-conpty")
	if !wait(t, exited) {
		t.Fatal("el proceso terminó y seguía siendo el actual")
	}
	if tail := string(term.Tail(1 << 20)); !strings.Contains(tail, "hola-conpty") || !strings.Contains(tail, "proceso terminado") {
		t.Fatalf("historial: %q", tail)
	}
	if term.Alive() || term.Pid() != 0 {
		t.Fatal("tras terminar no queda vivo")
	}
}

func TestConPTYWriteAndResize(t *testing.T) {
	var term Terminal
	exited := runCmd(t, &term, "/k")
	for i := 0; i < 100 && !term.Alive(); i++ {
		time.Sleep(10 * time.Millisecond)
	}
	term.Resize(40, 120, nil)
	term.Write([]byte("echo eco-conpty\r"))
	deadline := time.Now().Add(5 * time.Second)
	for !strings.Contains(string(term.Tail(1<<20)), "eco-conpty") && time.Now().Before(deadline) {
		time.Sleep(50 * time.Millisecond)
	}
	if !strings.Contains(string(term.Tail(1<<20)), "eco-conpty") {
		t.Fatalf("lo escrito no llegó al proceso: %q", term.Tail(1<<20))
	}
	if rows, cols := term.Size(); rows != 40 || cols != 120 {
		t.Fatalf("tamaño: %d x %d", rows, cols)
	}
	term.Kill()
	wait(t, exited)
	if term.Alive() {
		t.Fatal("Kill no cortó el proceso")
	}
}
