//go:build !windows

package app

// En Linux (y macOS) instalar es un servicio de usuario y una entrada del menú: ver install.go.
func installCmd(port int) int { return runInstall(port) }
func uninstallCmd() int       { return runUninstall() }
func openCmd(port int) int    { return runOpen(port) }
