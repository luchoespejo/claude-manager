//go:build windows

package service

import (
	"errors"
	"fmt"

	"golang.org/x/sys/windows/registry"
)

// En Windows el inicio automático es una entrada de HKCU\...\Run: no pide administrador y arranca solo el servidor.
const (
	RunKeyPath = `Software\Microsoft\Windows\CurrentVersion\Run`
	RunValue   = "ClaudeManager"
)

// AutostartCommand es lo que Windows ejecuta al iniciar sesión: solo el servidor, sin ventana.
func AutostartCommand(exe string, port int) string {
	return fmt.Sprintf(`"%s" -no-window -port %d`, exe, port)
}

func winAutostartEnabled() bool {
	k, err := registry.OpenKey(registry.CURRENT_USER, RunKeyPath, registry.QUERY_VALUE)
	if err != nil {
		return false
	}
	defer k.Close()
	_, _, err = k.GetStringValue(RunValue)
	return err == nil
}

func winSetAutostart(on bool, port int) error {
	if !on {
		k, err := registry.OpenKey(registry.CURRENT_USER, RunKeyPath, registry.SET_VALUE)
		if err != nil {
			return nil // sin la clave no hay nada que quitar
		}
		defer k.Close()
		if err := k.DeleteValue(RunValue); err != nil && !errors.Is(err, registry.ErrNotExist) {
			return err
		}
		return nil
	}
	k, _, err := registry.CreateKey(registry.CURRENT_USER, RunKeyPath, registry.SET_VALUE)
	if err != nil {
		return err
	}
	defer k.Close()
	return k.SetStringValue(RunValue, AutostartCommand(SelfPath(), port))
}
