//go:build !windows

package app

import "os"

// defaultShell es el shell con el que arranca una sesión: el del usuario o, si no hay, bash.
func defaultShell() (string, error) {
	if sh := os.Getenv("SHELL"); sh != "" {
		return sh, nil
	}
	return "/bin/bash", nil
}
