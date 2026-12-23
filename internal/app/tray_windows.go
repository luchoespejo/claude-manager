//go:build windows

package app

import (
	"encoding/binary"
	"runtime"

	"fyne.io/systray"
)

// startTray pone el icono junto al reloj. Windows no necesita esperar a ninguna «recepción» como en Linux: la barra de tareas
// ya existe cuando arranca la sesión. systray.Run bloquea su hilo con el bucle de mensajes, por eso va en su propia goroutine.
func (a *App) startTray() {
	go func() {
		// La ventana oculta de la bandeja y su bucle de mensajes tienen que vivir en el mismo hilo del sistema: los mensajes de
		// Windows son de un hilo. La librería solo fija el hilo principal; en una goroutine, Go puede mover el bucle a otro hilo y el
		// icono queda en pantalla sin responder a ningún clic.
		runtime.LockOSThread()
		systray.Run(a.trayReady, func() {})
	}()
}

// trayIcon envuelve el PNG en un .ico: la bandeja de Windows no lee PNG suelto, pero un .ico puede llevar un PNG adentro
// (desde Vista), así que no hace falta convertir la imagen ni agregar una dependencia.
func trayIcon() ([]byte, error) {
	png, err := staticFS.ReadFile("static/icons/icon-192.png")
	if err != nil {
		return nil, err
	}
	return pngToICO(png, 192), nil
}

func pngToICO(png []byte, size int) []byte {
	b := make([]byte, 22, 22+len(png))
	binary.LittleEndian.PutUint16(b[2:], 1)   // tipo: icono
	binary.LittleEndian.PutUint16(b[4:], 1)   // una imagen
	b[6], b[7] = byte(size), byte(size)       // ancho y alto (0 sería 256)
	binary.LittleEndian.PutUint16(b[10:], 1)  // planos
	binary.LittleEndian.PutUint16(b[12:], 32) // bits por pixel
	binary.LittleEndian.PutUint32(b[14:], uint32(len(png)))
	binary.LittleEndian.PutUint32(b[18:], 22) // la imagen empieza justo después del encabezado
	return append(b, png...)
}
