//go:build !linux && !windows

package app

// La bandeja del sistema está hecha para Linux (StatusNotifierItem) y Windows. En otras plataformas no hace nada.
func (a *App) startTray() {}
