// Package safepath decide qué rutas del disco se pueden mostrar. Es la barrera contra salirse de la carpeta de la sesión (también
// con enlaces simbólicos) y contra leer claves o credenciales. Es de seguridad: cualquier cambio acá se prueba con safepath_test.go.
package safepath

import (
	"errors"
	"os"
	"path/filepath"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/profiles"
	"github.com/luchoespejo/claude-manager/internal/sensitive"
)

// Escapes dice si una ruta relativa (la que devuelve filepath.Rel) sale de su base. Mira el separador del sistema: en Windows
// Rel devuelve «..\x», y comparar solo contra «../» dejaba pasar justo lo que esta barrera tiene que frenar.
func Escapes(rel string) bool {
	return rel == ".." || strings.HasPrefix(rel, ".."+string(filepath.Separator))
}

// Rel valida que la ruta pedida quede dentro de la carpeta de la sesión, también después de
// resolver enlaces simbólicos (un enlace a /etc no sirve para salir de la carpeta).
func Rel(root, rel string) (string, error) {
	rel = filepath.ToSlash(filepath.Clean("/" + rel)[1:]) // siempre con «/»: es el formato que se intercambia con la interfaz
	if rel == "" {
		return ".", nil
	}
	realRoot, err := filepath.EvalSymlinks(root)
	if err != nil {
		return "", err
	}
	full := filepath.Join(root, rel)
	real, err := filepath.EvalSymlinks(full)
	if err != nil {
		// Un archivo borrado (aparece en git status) no se puede resolver: alcanza con la ruta limpia.
		if os.IsNotExist(err) {
			return rel, nil
		}
		return "", err
	}
	if back, err := filepath.Rel(realRoot, real); err != nil || Escapes(back) {
		return "", errors.New("la ruta sale de la carpeta de la sesión")
	}
	return rel, nil
}

// Readable valida una ruta absoluta para /api/read: dentro del HOME o de la carpeta de la
// sesión, ya con los enlaces simbólicos resueltos (un enlace no puede apuntar afuera), archivo
// común y fuera de la lista de rutas sensibles. Devuelve la ruta real.
func Readable(cwd, path string) (string, error) {
	real, err := filepath.EvalSymlinks(filepath.Clean(profiles.Expand(path)))
	if err != nil || !filepath.IsAbs(real) {
		return "", errors.New("la ruta no existe")
	}
	home, _ := os.UserHomeDir()
	in := func(root string) bool {
		r, err := filepath.EvalSymlinks(root)
		if err != nil || r == "" {
			return false
		}
		rel, err := filepath.Rel(r, real)
		return err == nil && !Escapes(rel)
	}
	if !in(home) && !in(cwd) {
		return "", errors.New("solo se muestran archivos de tu carpeta personal")
	}
	if sensitive.Re.MatchString(filepath.ToSlash(real)) { // la regla está escrita con «/»
		return "", errors.New("archivo reservado (claves o credenciales): no se muestra")
	}
	if st, err := os.Stat(real); err != nil || !st.Mode().IsRegular() {
		return "", errors.New("no es un archivo común")
	}
	return real, nil
}
