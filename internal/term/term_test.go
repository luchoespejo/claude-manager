package term

import (
	"bytes"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"
)

// run lanza un comando y espera a que la terminal avise que terminó.
func run(t *testing.T, term *Terminal, script string, h Hooks) (exited chan bool) {
	t.Helper()
	exited = make(chan bool, 1)
	h.OnExit = func(current bool) { exited <- current }
	if err := term.Spawn(exec.Command(shellFor(t), "-c", script)); err != nil {
		t.Fatal(err)
	}
	term.Pump(h)
	return exited
}

func wait(t *testing.T, ch chan bool) bool {
	t.Helper()
	select {
	case v := <-ch:
		return v
	case <-time.After(5 * time.Second):
		t.Fatal("la terminal no terminó a tiempo")
		return false
	}
}

func TestOutputReachesHistoryClientsAndHooks(t *testing.T) {
	var term Terminal
	client, _, _, _ := term.Attach()
	outputs := make(chan struct{}, 8)
	exited := run(t, &term, "printf hola", Hooks{OnOutput: func(time.Time) { outputs <- struct{}{} }})
	if !wait(t, exited) {
		t.Fatal("el proceso terminó y seguía siendo el actual")
	}
	if len(outputs) == 0 {
		t.Fatal("OnOutput no se llamó")
	}
	if term.Alive() || term.Pid() != 0 {
		t.Fatal("tras terminar no queda vivo")
	}
	tail := string(term.Tail(1 << 20))
	if !strings.Contains(tail, "hola") || !strings.Contains(tail, "proceso terminado") {
		t.Fatalf("historial: %q", tail)
	}
	var got bytes.Buffer
	for len(client.Out) > 0 {
		got.Write(<-client.Out)
	}
	if !strings.Contains(got.String(), "hola") || !strings.Contains(got.String(), "proceso terminado") {
		t.Fatalf("la ventana conectada no recibió todo: %q", got.String())
	}
	_, replay, _, _ := term.Attach()
	if !bytes.Contains(replay, []byte("hola")) {
		t.Fatal("una ventana nueva recibe el historial")
	}
}

func TestWriteReachesProcess(t *testing.T) {
	var term Terminal
	exited := run(t, &term, "read x; printf eco-$x", Hooks{})
	term.Write([]byte("abc\n"))
	wait(t, exited)
	if !strings.Contains(string(term.Tail(1<<20)), "eco-abc") {
		t.Fatalf("historial: %q", term.Tail(1<<20))
	}
}

func TestKillStopsProcessGroup(t *testing.T) {
	var term Terminal
	exited := run(t, &term, "sleep 30", Hooks{})
	for i := 0; i < 50 && !term.Alive(); i++ {
		time.Sleep(10 * time.Millisecond)
	}
	if term.Pid() == 0 {
		t.Fatal("debía estar vivo")
	}
	term.Kill()
	wait(t, exited)
	if term.Alive() {
		t.Fatal("Kill no cortó el proceso")
	}
}

// Un reinicio lanza otro proceso antes de que el viejo termine de morir: el aviso del viejo no debe dar por muerta la terminal.
func TestOldProcessExitIsNotCurrent(t *testing.T) {
	var term Terminal
	first := run(t, &term, "sleep 0.3", Hooks{})
	second := run(t, &term, "sleep 30", Hooks{})
	if wait(t, first) {
		t.Fatal("el primero ya no era el actual")
	}
	if !term.Alive() {
		t.Fatal("el segundo sigue vivo")
	}
	term.Kill()
	if !wait(t, second) {
		t.Fatal("el segundo sí era el actual")
	}
}

func TestResizeNotifiesClients(t *testing.T) {
	var term Terminal
	a, _, _, _ := term.Attach()
	b, _, _, _ := term.Attach()
	exited := run(t, &term, "sleep 30", Hooks{})
	term.Resize(40, 120, a)
	if rows, cols := term.Size(); rows != 40 || cols != 120 {
		t.Fatalf("tamaño: %d x %d", rows, cols)
	}
	select {
	case msg := <-b.Ctrl:
		if !strings.Contains(msg, `"rows":40`) || !strings.Contains(msg, `"mine":false`) {
			t.Fatalf("mensaje: %s", msg)
		}
	default:
		t.Fatal("la otra ventana debía enterarse")
	}
	select {
	case msg := <-a.Ctrl:
		if !strings.Contains(msg, `"mine":true`) {
			t.Fatalf("a quien lo pidió le llega marcado como propio: %s", msg)
		}
	default:
		t.Fatal("quien cambió el tamaño recibe la confirmación")
	}
	term.Resize(40, 120, b) // el mismo tamaño: no hay cambio que avisar
	if len(a.Ctrl) != 0 || len(b.Ctrl) != 0 {
		t.Fatal("sin cambio de tamaño no se avisa")
	}
	term.Resize(1, 5, a) // demasiado chico: se ignora
	if rows, _ := term.Size(); rows != 40 {
		t.Fatal("un tamaño absurdo no debía aplicarse")
	}
	term.Kill()
	wait(t, exited)
}

func TestTailAndReset(t *testing.T) {
	var term Terminal
	term.Reset([]byte("0123456789"))
	if string(term.Tail(4)) != "6789" || string(term.Tail(99)) != "0123456789" {
		t.Fatal("Tail")
	}
	term.Append([]byte("ab"))
	if string(term.Tail(3)) != "9ab" {
		t.Fatal("Append")
	}
}

// shellFor da un sh para los tests. En Windows no viene en el PATH: se usa el de Git for Windows, y sin él se omite el test.
func shellFor(t *testing.T) string {
	t.Helper()
	if p, err := exec.LookPath("sh"); err == nil {
		return p
	}
	for _, p := range []string{`C:\Program Files\Git\usr\bin\sh.exe`, `C:\Program Files (x86)\Git\usr\bin\sh.exe`} {
		if _, err := os.Stat(p); err == nil {
			return p
		}
	}
	t.Skip("no hay sh (en Windows se necesita Git for Windows)")
	return ""
}
