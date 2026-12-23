//go:build linux

package app

import (
	"testing"
	"time"

	"github.com/godbus/dbus/v5"
)

// Si la barra ya ofrece el watcher, la espera no puede demorar el arranque de la bandeja. Sin bus de sesión o sin barra
// (CI, servidor sin escritorio) no hay nada que comprobar.
func TestWaitTrayWatcherSinDemora(t *testing.T) {
	conn, err := dbus.ConnectSessionBus()
	if err != nil {
		t.Skip("sin bus de sesión")
	}
	defer conn.Close()
	var has bool
	if err := conn.BusObject().Call("org.freedesktop.DBus.NameHasOwner", 0, "org.kde.StatusNotifierWatcher").Store(&has); err != nil || !has {
		t.Skip("la barra no ofrece StatusNotifierWatcher")
	}
	t0 := time.Now()
	waitTrayWatcher(10 * time.Second)
	if d := time.Since(t0); d > 2*time.Second {
		t.Fatalf("con el watcher presente tardó %s", d)
	}
}

// Sin watcher espera hasta el tope y sigue: no debe quedarse colgado para siempre.
func TestWaitTrayWatcherTope(t *testing.T) {
	if _, err := dbus.ConnectSessionBus(); err != nil {
		t.Skip("sin bus de sesión")
	}
	t0 := time.Now()
	waitTrayWatcher(0)
	if d := time.Since(t0); d > time.Second {
		t.Fatalf("con tope 0 tardó %s", d)
	}
}
