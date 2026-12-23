//go:build windows

package resources

import (
	"os"
	"os/exec"
	"testing"
	"time"
)

func TestReadProcsVeAlPropioProcesoYSusHijos(t *testing.T) {
	cmd := exec.Command("ping", "-n", "6", "127.0.0.1")
	if err := cmd.Start(); err != nil {
		t.Skip(err)
	}
	defer cmd.Process.Kill()
	time.Sleep(300 * time.Millisecond)
	procs := readProcs()
	me, ok := procs[os.Getpid()]
	if !ok || me.rssKB <= 0 {
		t.Fatalf("no se leyó el proceso propio: %+v ok=%v", me, ok)
	}
	if kid, ok := procs[cmd.Process.Pid]; !ok || kid.ppid != os.Getpid() {
		t.Fatalf("el hijo no aparece colgando de este proceso: %+v ok=%v", kid, ok)
	}
	v := measure(New(), []Root{{ID: "s", Name: "prueba", PID: os.Getpid()}}, 0)
	if !v.Supported || len(v.Sessions) != 1 || v.Sessions[0].Procs < 2 || v.Sessions[0].MB <= 0 || v.FreeMB <= 0 {
		t.Fatalf("medición: %+v", v)
	}
}
