//go:build windows

package window

import (
	"strings"
	"syscall"
	"unsafe"

	"golang.org/x/sys/windows"
)

var (
	user32           = windows.NewLazySystemDLL("user32.dll")
	pEnumWindows     = user32.NewProc("EnumWindows")
	pIsWindowVisible = user32.NewProc("IsWindowVisible")
	pGetWindowText   = user32.NewProc("GetWindowTextW")
	pGetClassName    = user32.NewProc("GetClassNameW")
	pIsIconic        = user32.NewProc("IsIconic")
	pShowWindow      = user32.NewProc("ShowWindow")
	pSetForeground   = user32.NewProc("SetForegroundWindow")
)

const (
	swRestore = 9
	exeSuffix = ".exe"

	chromiumWindow = "Chrome_WidgetWin_1"
	nativaWindow   = "Zed::Window" // la clase que GPUI les pone a todas sus ventanas
)

func windowText(h uintptr, f *windows.LazyProc) string {
	buf := make([]uint16, 256)
	n, _, _ := f.Call(h, uintptr(unsafe.Pointer(&buf[0])), uintptr(len(buf)))
	return windows.UTF16ToString(buf[:n])
}

// focusNative trae al frente la ventana de la app si ya está abierta. La busca entre las ventanas de nivel superior de
// Chromium por su título; sin ella (o con el título cambiado por la página de error de un reinicio) devuelve false y se abre una
// nueva. El runtime no se usa: con dos instancias a la vez gana la primera que aparezca.
func focusNative(runtime string) bool {
	return focusWindow(chromiumWindow, func(t string) bool { return strings.HasPrefix(t, title) })
}

// focusNativa hace lo mismo con la ventana nativa. El título va entero: el de otra PC lleva su nombre adelante. No distingue el puerto.
func focusNativa(port int) bool {
	return focusWindow(nativaWindow, func(t string) bool { return t == title })
}

func focusWindow(class string, ours func(title string) bool) bool {
	var found uintptr
	cb := syscall.NewCallback(func(h uintptr, _ uintptr) uintptr {
		if v, _, _ := pIsWindowVisible.Call(h); v == 0 {
			return 1
		}
		if windowText(h, pGetClassName) != class || !ours(windowText(h, pGetWindowText)) {
			return 1
		}
		found = h
		return 0 // cortar la enumeración
	})
	pEnumWindows.Call(cb, 0)
	if found == 0 {
		return false
	}
	if min, _, _ := pIsIconic.Call(found); min != 0 {
		pShowWindow.Call(found, swRestore)
	}
	pSetForeground.Call(found)
	return true // la ventana existe: aunque Windows niegue el foco (queda titilando en la barra), no se abre otra
}
