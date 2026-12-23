//go:build !windows

package profiles

import "os"

// linkShared enlaza lo compartido de ~/.claude en la carpeta de una cuenta: el enlace ES la sincronización.
func linkShared(src, dst string) error { return os.Symlink(src, dst) }
