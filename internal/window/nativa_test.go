package window

import (
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"
)

func TestFindNativa(t *testing.T) {
	clients := []byte(`[
		{"address":"0x1","class":"claude-manager","title":"Claude Manager","pid":1},
		{"address":"0x2","class":"claude-manager-nativa","title":"notebook · Claude Manager","pid":2},
		{"address":"0x3","class":"claude-manager-nativa","title":"Claude Manager","pid":3},
		{"address":"0x4","class":"claude-manager-nativa","title":"Claude Manager","pid":4}]`)
	if got := findNativa(clients, func(pid int) bool { return pid == 4 }); got != "0x4" {
		t.Errorf("debía elegir la de este servidor, dio %q", got)
	}
	if got := findNativa(clients, func(pid int) bool { return pid < 3 }); got != "" {
		t.Errorf("ni la vieja ni la de otra PC cuentan, dio %q", got)
	}
	if got := findNativa([]byte("basura"), func(int) bool { return true }); got != "" {
		t.Errorf("con basura debía dar vacío, dio %q", got)
	}
}

func TestNativaPort(t *testing.T) {
	for cmdline, want := range map[string]string{
		"/x/nativa\x00--puerto\x008791\x00--runtime\x00/r\x00": "8791",
		"/x/nativa\x00":             "8790",
		"/x/nativa\x00--puerto\x00": "",
	} {
		if got := nativaPort(cmdline); got != want {
			t.Errorf("%q: quería %q, dio %q", cmdline, want, got)
		}
	}
}

func TestNativaAnswer(t *testing.T) {
	if err := nativaAnswer("lista\n"); err != nil {
		t.Errorf("«lista» es que abrió, dio %v", err)
	}
	for line, want := range map[string]string{"error: sin conexión\n": "sin conexión", "": "la ventana no llegó a abrirse"} {
		if err := nativaAnswer(line); err == nil || err.Error() != want {
			t.Errorf("%q: quería %q, dio %v", line, want, err)
		}
	}
}

// conNativa deja un ejecutable de mentira que anota con qué argumentos lo llamaron, y nada más en el PATH.
func conNativa(t *testing.T) (called string) {
	t.Helper()
	if runtime.GOOS == "windows" {
		t.Skip("la ventana nativa todavía no se instala en Windows")
	}
	dir := t.TempDir()
	called = filepath.Join(dir, "args")
	script := "#!/bin/sh\necho \"$@\" > " + called + ".tmp && /bin/mv " + called + ".tmp " + called + "\n"
	if err := os.WriteFile(filepath.Join(dir, NativaName), []byte(script), 0o755); err != nil {
		t.Fatal(err)
	}
	t.Setenv("PATH", dir)
	return called
}

func TestOpenLocalPrefiereLaNativa(t *testing.T) {
	called := conNativa(t)
	OpenLocal("/r", 8791, "http://no-se-usa")
	for range 200 {
		if b, err := os.ReadFile(called); err == nil {
			if got := strings.TrimSpace(string(b)); got != "--puerto 8791 --runtime /r" {
				t.Errorf("la llamó con %q", got)
			}
			return
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Error("no abrió la ventana nativa")
}

func TestLocalClass(t *testing.T) {
	conNativa(t)
	if got := LocalClass(); got != NativaName {
		t.Errorf("con la nativa instalada dio %q", got)
	}
	t.Setenv("PATH", "")
	t.Setenv("HOME", t.TempDir())
	if got := LocalClass(); got != Class {
		t.Errorf("sin la nativa dio %q", got)
	}
}
