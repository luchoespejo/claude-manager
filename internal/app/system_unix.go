//go:build !windows

package app

import (
	"os"
	"syscall"
)

// relaunch reemplaza este proceso por el binario indicado, con el mismo pid. Si falla, el servidor sigue vivo.
func relaunch(path string, args []string) {
	syscall.Exec(path, args, os.Environ())
}

// hideOwnConsole solo hace algo en Windows.
func hideOwnConsole() {}
