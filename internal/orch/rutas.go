package orch

import (
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
)

var msysDriveRe = regexp.MustCompile(`^/([a-zA-Z])(/|$)`)

// nativePath traduce una ruta tal como la escribe un worker a una ruta del sistema. En Windows los workers usan Git Bash, donde
// «/c/Users/x» es C:\Users\x y «/etc/passwd» es una ruta absoluta de MSYS que Go no reconoce como absoluta: sin esta
// traducción se pegaba al worktree y parecía quedar adentro. Devuelve false si es de ese tipo y no se puede saber a qué
// carpeta real apunta (hay que tratarla como afuera).
func nativePath(p string) (string, bool) {
	if runtime.GOOS != "windows" {
		return p, true
	}
	if m := msysDriveRe.FindStringSubmatch(p); m != nil {
		return strings.ToUpper(m[1]) + `:` + filepath.FromSlash(p[2:]), true
	}
	if strings.HasPrefix(p, "/") || strings.HasPrefix(p, `\`) {
		return p, false
	}
	return p, true
}
