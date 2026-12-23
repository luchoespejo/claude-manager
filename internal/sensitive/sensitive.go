// Package sensitive decide qué archivos no se muestran ni se tocan: claves, tokens y credenciales. Es la única fuente de
// esa regla: la usan el acceso remoto (lo que se ve desde el celular) y los permisos de los workers (lo que un worker no
// puede leer ni escribir). Tenerla en un solo lugar evita que dos copias se desfasen y una quede más floja que la otra.
package sensitive

import (
	"bytes"
	"errors"
	"path/filepath"
	"regexp"
	"strings"
)

// Re junta lo que no se muestra aunque esté dentro del HOME: claves, tokens y credenciales.
var Re = regexp.MustCompile(`(?i)(^|/)(\.ssh|\.gnupg|\.aws|\.kube|privado|\.password-store)(/|$)|(^|/)(\.env[^/]*|token|remote-key|\.credentials\.json|credentials[^/]*|id_[a-z0-9]+|[^/]*\.(pem|key|p12|pfx|kdbx))$`)

// Err es el error que se devuelve cuando se pide un archivo sensible por el acceso remoto.
var Err = errors.New("archivo sensible: solo se ve desde la PC")

// For dice si el contenido de rel (dentro de root) no debe salir por el acceso remoto. Se mira el nombre pedido y
// también el destino real: un enlace llamado "notas.txt" que apunta a un .env no sirve para esquivar el filtro.
func For(root, rel string) bool {
	if Re.MatchString(filepath.ToSlash(rel)) {
		return true
	}
	if real, err := filepath.EvalSymlinks(filepath.Join(root, rel)); err == nil {
		return Re.MatchString(filepath.ToSlash(real))
	}
	return false
}

// DropDiffs saca de un diff las secciones de archivos sensibles: un commit entero (`git show`) puede traer un
// .env que alguien subió, y por el acceso remoto no tiene que verse su contenido.
func DropDiffs(diff []byte) []byte {
	var out bytes.Buffer
	skip := false
	for _, l := range bytes.SplitAfter(diff, []byte("\n")) {
		if bytes.HasPrefix(l, []byte("diff --git ")) {
			skip = false
			f := strings.Fields(string(l))
			if len(f) >= 4 && (Re.MatchString(strings.TrimPrefix(f[2], "a/")) || Re.MatchString(strings.TrimPrefix(f[3], "b/"))) {
				skip = true
				out.WriteString("diff --git " + f[2] + " " + f[3] + "\n(contenido sensible: solo se ve desde la PC)\n")
			}
		}
		if !skip {
			out.Write(l)
		}
	}
	return out.Bytes()
}
