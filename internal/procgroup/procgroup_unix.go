//go:build !windows

package procgroup

import (
	"os/exec"
	"syscall"
)

// Own hace que el proceso arranque como líder de su propio grupo, para poder cortarlo entero con Stop.
func Own(cmd *exec.Cmd) {
	if cmd.SysProcAttr == nil {
		cmd.SysProcAttr = &syscall.SysProcAttr{}
	}
	cmd.SysProcAttr.Setpgid = true
}

// Adopt y Release no hacen falta en Unix: el grupo de procesos ya lo crea Own (o el pty) al lanzar.
func Adopt(pid int) {}

func Release(pid int) {}

func signal(pid int, hangup bool) {
	s := syscall.SIGTERM
	if hangup {
		s = syscall.SIGHUP
	}
	syscall.Kill(-pid, s)
}

func kill(pid int) { syscall.Kill(-pid, syscall.SIGKILL) }
