//go:build linux

package app

import (
	"log"
	"time"

	"fyne.io/systray"
	"github.com/godbus/dbus/v5"
)

// Icono en la bandeja (StatusNotifierItem por D-Bus, sin GTK ni cgo). Sin él, el servicio corre sin que se note:
// cerrar la ventana no lo apaga y no hay forma visible de volver a abrirla o de cerrarlo. Como en Alethe,
// en Linux el clic no siempre llega como evento: todo lo importante está también en el menú.
func (a *App) startTray() {
	go func() {
		waitTrayWatcher(2 * time.Minute)
		systray.Run(a.trayReady, func() {})
	}()
}

// waitTrayWatcher espera a que alguien ofrezca org.kde.StatusNotifierWatcher en D-Bus: es la «recepción» donde se registran
// los iconos de bandeja y la ofrece la barra del escritorio. Con el inicio de sesión el servicio arranca medio segundo
// antes que la barra; si intenta registrarse sin ella falla con «The name is not activatable», no reintenta y la bandeja
// queda muerta hasta reiniciar. Si en `max` no aparece, sigue igual (puede haber otra barra o ninguna) y que falle como antes.
func waitTrayWatcher(max time.Duration) {
	conn, err := dbus.ConnectSessionBus()
	if err != nil {
		return
	}
	defer conn.Close()
	for end := time.Now().Add(max); time.Now().Before(end); time.Sleep(time.Second) {
		var has bool
		if err := conn.BusObject().Call("org.freedesktop.DBus.NameHasOwner", 0, "org.kde.StatusNotifierWatcher").Store(&has); err == nil && has {
			return
		}
	}
	log.Printf("bandeja: no apareció org.kde.StatusNotifierWatcher en %s; se intenta igual", max)
}

// trayIcon: en Linux la bandeja (StatusNotifierItem) lee el PNG tal cual.
func trayIcon() ([]byte, error) { return staticFS.ReadFile("static/icons/icon-192.png") }
