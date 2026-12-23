package app

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

// Límites de la búsqueda de un link que no aparece donde se esperaba. El menú del link se abre al hacer clic,
// así que la búsqueda tiene que contestar en milisegundos aun en un repo grande.
const (
	resolveMaxHints   = 5
	resolveMaxDepth   = 8
	resolveMaxEntries = 20000
	resolveMaxMatches = 10
)

// Carpetas que no se recorren: dependencias, salidas de compilación y ocultas (.git, .venv...). Ahí casi nunca
// está el archivo que nombró Claude, y son lo que más tarda en recorrerse.
var resolveSkipDirs = map[string]bool{
	"node_modules": true, "vendor": true, "dist": true, "build": true, "target": true,
	"bin": true, "obj": true, "__pycache__": true,
}

var errResolveDone = errors.New("búsqueda terminada")

// resolveLink busca el archivo al que apunta una ruta escrita en la terminal.
//
// Claude suele nombrar una carpeta en un renglón y listar abajo solo los nombres de los archivos
// («quedó en docs/plan/:» y después «- FASE-0.md»). Por eso:
//   - las pistas son las carpetas mencionadas más arriba en la terminal, de la más cercana a la más lejana;
//   - un nombre suelto se prueba primero en las pistas y después en la carpeta de la sesión, porque un
//     README.md suelto casi siempre es el de la carpeta recién nombrada, no el de la raíz;
//   - una ruta con carpetas se prueba primero contra la carpeta de la sesión, que es lo habitual;
//   - si nada coincide, se busca dentro de la carpeta de la sesión un archivo cuya ruta termine igual.
//
// Devuelve la ruta encontrada, o "" y las coincidencias de la búsqueda cuando hay más de una
// (el usuario elige). Si no hay nada, devuelve "" y ninguna coincidencia.
func resolveLink(cwd, path string, hints []string) (string, []string) {
	path = filepath.Clean(path)
	if filepath.IsAbs(path) {
		if exists(path) {
			return path, nil
		}
		return "", nil
	}
	var bases []string
	for _, h := range hints {
		if h = filepath.Clean(h); !filepath.IsAbs(h) {
			if cwd == "" {
				continue
			}
			h = filepath.Join(cwd, h)
		}
		bases = append(bases, h)
	}
	if cwd != "" {
		if filepath.Base(path) == path {
			bases = append(bases, cwd)
		} else {
			bases = append([]string{cwd}, bases...)
		}
	}
	for _, b := range bases {
		if p := filepath.Join(b, path); exists(p) {
			return p, nil
		}
	}
	if cwd == "" || strings.HasPrefix(path, "..") {
		return "", nil
	}
	matches := searchSuffix(cwd, path)
	if len(matches) == 1 {
		return matches[0], nil
	}
	return "", matches
}

func exists(p string) bool { _, err := os.Stat(p); return err == nil }

// searchSuffix recorre root buscando archivos cuya ruta relativa sea suffix o termine en "/"+suffix.
// Las coincidencias salen de la menos profunda a la más profunda.
func searchSuffix(root, suffix string) []string {
	want := filepath.ToSlash(suffix)
	var out []string
	seen := 0
	filepath.WalkDir(root, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return nil // una carpeta sin permiso no corta la búsqueda
		}
		if seen++; seen > resolveMaxEntries {
			return errResolveDone
		}
		rel, _ := filepath.Rel(root, p)
		rel = filepath.ToSlash(rel)
		if d.IsDir() {
			if p != root && (strings.HasPrefix(d.Name(), ".") || resolveSkipDirs[d.Name()] || strings.Count(rel, "/") >= resolveMaxDepth) {
				return filepath.SkipDir
			}
			return nil
		}
		if rel == want || strings.HasSuffix(rel, "/"+want) {
			out = append(out, p)
			if len(out) >= resolveMaxMatches {
				return errResolveDone
			}
		}
		return nil
	})
	sort.SliceStable(out, func(i, j int) bool {
		return strings.Count(out[i], string(filepath.Separator)) < strings.Count(out[j], string(filepath.Separator))
	})
	return out
}
