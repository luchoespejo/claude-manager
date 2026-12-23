//go:build windows

package profiles

import (
	"os"
	"os/exec"
	"syscall"
)

// linkShared enlaza lo compartido de ~/.claude. Un symlink en Windows pide modo desarrollador o administrador, así que
// primero se prueba y, si no se puede, se usa lo que no pide nada: una junction para carpetas y un hard link para archivos
// (mismo volumen). Un hard link se rompe si un editor reemplaza el archivo en vez de escribirlo; es lo mejor sin privilegios.
func linkShared(src, dst string) error {
	if err := os.Symlink(src, dst); err == nil {
		return nil
	}
	st, err := os.Stat(src)
	if err != nil {
		return err
	}
	if !st.IsDir() {
		return os.Link(src, dst)
	}
	cmd := exec.Command("cmd", "/c", "mklink", "/J", dst, src)
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true}
	return cmd.Run()
}
