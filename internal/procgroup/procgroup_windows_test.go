//go:build windows

package procgroup

import (
	"os/exec"
	"strings"
	"testing"
	"time"
)

func pingCount(t *testing.T) int {
	t.Helper()
	out, _ := exec.Command("tasklist", "/FI", "IMAGENAME eq ping.exe", "/NH").Output()
	return strings.Count(strings.ToLower(string(out)), "ping.exe")
}

// Stop tiene que cortar el árbol entero: cmd.exe lanza un ping largo y, al cortar cmd, el ping también debe morir.
func TestStopKillsProcessTree(t *testing.T) {
	base := pingCount(t)
	cmd := exec.Command("cmd.exe", "/c", "ping -n 60 127.0.0.1 > nul")
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	Adopt(cmd.Process.Pid)
	deadline := time.Now().Add(5 * time.Second)
	for pingCount(t) <= base && time.Now().Before(deadline) {
		time.Sleep(100 * time.Millisecond)
	}
	if pingCount(t) <= base {
		t.Fatal("el ping hijo no arrancó: la prueba no sirve")
	}

	Stop(cmd.Process.Pid, false)
	cmd.Wait()
	deadline = time.Now().Add(Grace + 5*time.Second)
	for pingCount(t) > base && time.Now().Before(deadline) {
		time.Sleep(200 * time.Millisecond)
	}
	if got := pingCount(t); got > base {
		t.Fatalf("quedaron %d ping vivos: Stop no cortó el árbol", got-base)
	}
}

// Release, con el proceso ya terminado, se lleva lo que haya quedado vivo.
func TestReleaseKillsOrphans(t *testing.T) {
	base := pingCount(t)
	// cmd lanza el ping con start y termina enseguida: el ping queda huérfano.
	cmd := exec.Command("cmd.exe", "/c", "start /b ping -n 60 127.0.0.1 > nul")
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	Adopt(cmd.Process.Pid)
	cmd.Wait()
	deadline := time.Now().Add(5 * time.Second)
	for pingCount(t) <= base && time.Now().Before(deadline) {
		time.Sleep(100 * time.Millisecond)
	}
	Release(cmd.Process.Pid)
	deadline = time.Now().Add(5 * time.Second)
	for pingCount(t) > base && time.Now().Before(deadline) {
		time.Sleep(200 * time.Millisecond)
	}
	if got := pingCount(t); got > base {
		t.Fatalf("quedaron %d ping huérfanos tras Release", got-base)
	}
}
