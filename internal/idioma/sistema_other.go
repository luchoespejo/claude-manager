//go:build !windows

package idioma

import (
	"os"
	"strings"
)

func delSistema() string {
	for _, k := range []string{"LC_ALL", "LC_MESSAGES", "LANG"} {
		if v := os.Getenv(k); v != "" {
			return v
		}
	}
	// Un servicio de usuario puede arrancar sin esas variables.
	b, _ := os.ReadFile("/etc/locale.conf")
	for _, l := range strings.Split(string(b), "\n") {
		if v, ok := strings.CutPrefix(l, "LANG="); ok {
			return strings.Trim(v, `"`)
		}
	}
	return ""
}
