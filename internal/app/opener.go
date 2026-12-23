package app

import (
	"path/filepath"
	"runtime"
	"strings"
)

// openerCmd da el programa que abre una URL, una carpeta o un archivo con la aplicación predeterminada del escritorio.
// Nunca pasa por un shell: el destino viaja como un único argumento. Linux usa xdg-open, macOS open y Windows
// rundll32/explorer (que están en toda instalación; `start` no sirve porque es de cmd y obliga a armar una línea).
func openerCmd(goos, target string, folder bool) (string, []string) {
	switch goos {
	case "windows":
		if folder {
			return "explorer.exe", []string{target}
		}
		return "rundll32.exe", []string{"url.dll,FileProtocolHandler", target}
	case "darwin":
		return "open", []string{target}
	}
	return "xdg-open", []string{target}
}

func opener(target string, folder bool) (string, []string) {
	return openerCmd(runtime.GOOS, target, folder)
}

// winExecutables son las extensiones que Windows ejecuta al «abrirlas»: en Linux xdg-open abre por tipo de archivo, pero
// rundll32 FileProtocolHandler lanzaría un .exe o un .bat tal cual. Una ruta que sale de la terminal no debe poder ejecutar nada.
var winExecutables = map[string]bool{".exe": true, ".com": true, ".bat": true, ".cmd": true, ".ps1": true, ".msi": true,
	".vbs": true, ".vbe": true, ".js": true, ".jse": true, ".wsf": true, ".wsh": true, ".lnk": true, ".scr": true,
	".hta": true, ".reg": true, ".cpl": true, ".pif": true, ".jar": true}

// runsOnOpen dice si abrir ese archivo con la aplicación predeterminada lo ejecutaría en vez de mostrarlo.
func runsOnOpen(goos, path string) bool {
	return goos == "windows" && winExecutables[strings.ToLower(filepath.Ext(path))]
}
