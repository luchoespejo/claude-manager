//go:build windows

package app

import (
	"os"
	"os/exec"
	"unsafe"

	"golang.org/x/sys/windows"
)

// hideOwnConsole esconde la ventana de consola si este proceso es el único que la usa (lo lanzó el menú Inicio o el inicio
// automático, no una terminal): el .exe es de consola, y sin esto quedaría una ventana negra abierta mientras corre el servidor.
// Lanzado desde cmd o PowerShell la consola es compartida y no se toca.
func hideOwnConsole() {
	k32 := windows.NewLazySystemDLL("kernel32.dll")
	var pids [2]uint32
	n, _, _ := k32.NewProc("GetConsoleProcessList").Call(uintptr(unsafe.Pointer(&pids[0])), 2)
	if n != 1 {
		return
	}
	if hwnd, _, _ := k32.NewProc("GetConsoleWindow").Call(); hwnd != 0 {
		windows.NewLazySystemDLL("user32.dll").NewProc("ShowWindow").Call(hwnd, 0) // SW_HIDE
	}
}

// relaunch: en Windows no se puede reemplazar el proceso en su lugar, así que lanza el binario nuevo y este sale. Pendiente
// (fase 6 del plan): el arranque no reintenta el puerto, y el nuevo proceso puede encontrarlo todavía ocupado.
func relaunch(path string, args []string) {
	cmd := exec.Command(path, args[1:]...)
	cmd.Stdout, cmd.Stderr = os.Stdout, os.Stderr
	if cmd.Start() == nil {
		os.Exit(0)
	}
}
