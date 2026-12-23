// Package attach guarda lo que el navegador o el celular no pueden resolver solos: imágenes pegadas y archivos adjuntos.
// Valida el tipo por el contenido (no por lo que declara el cliente) y deja el nombre seguro; los handlers están en app.
package attach

import (
	"bytes"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"
	"unicode/utf8"
)

// El navegador no puede meter una imagen en la terminal: se guarda acá y la ventana escribe la RUTA; claude la adjunta sola.
const pastedTTL = 24 * time.Hour

// ImageExt devuelve la extensión según los primeros bytes ("" si no es PNG, JPG, GIF ni WebP).
func ImageExt(b []byte) string {
	switch {
	case bytes.HasPrefix(b, []byte("\x89PNG\r\n\x1a\n")):
		return ".png"
	case bytes.HasPrefix(b, []byte("\xff\xd8\xff")):
		return ".jpg"
	case bytes.HasPrefix(b, []byte("GIF8")):
		return ".gif"
	case len(b) >= 12 && string(b[:4]) == "RIFF" && string(b[8:12]) == "WEBP":
		return ".webp"
	}
	return ""
}

// Dir devuelve la carpeta de lo pegado o adjuntado y borra de ahí lo que tiene más de un día: no se acumula.
func Dir(runtime string) (string, error) {
	dir := filepath.Join(runtime, "pegado")
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return "", err
	}
	if old, _ := os.ReadDir(dir); old != nil {
		for _, e := range old {
			if st, err := e.Info(); err == nil && time.Since(st.ModTime()) > pastedTTL {
				os.Remove(filepath.Join(dir, e.Name()))
			}
		}
	}
	return dir, nil
}

// MaxAttach: tope de un archivo adjuntado desde el celular. Alcanza para un PDF o un export; un video no es el caso.
const MaxAttach = 15 << 20

// exts: lo que se acepta adjuntar. Es una lista corta de documentos y texto que Claude puede leer. Nada ejecutable ni
// comprimido: el archivo queda en disco y solo sirve para que la sesión lo lea.
var exts = map[string]bool{
	".pdf": true, ".txt": true, ".md": true, ".csv": true, ".tsv": true, ".json": true, ".xml": true, ".yml": true, ".yaml": true,
	".log": true, ".sql": true, ".html": true, ".htm": true, ".docx": true, ".xlsx": true, ".pptx": true,
}

// ContentOK confirma que el contenido es lo que dice la extensión. Un ejecutable renombrado a .pdf no pasa: el PDF debe
// empezar con %PDF, los de Office son un zip (PK) y los de texto no pueden tener bytes nulos ni UTF-8 roto.
func ContentOK(ext string, data []byte) bool {
	switch ext {
	case ".pdf":
		return bytes.HasPrefix(data, []byte("%PDF-"))
	case ".docx", ".xlsx", ".pptx":
		return bytes.HasPrefix(data, []byte("PK\x03\x04"))
	}
	head, cut := data, false
	if len(head) > 64<<10 {
		head, cut = head[:64<<10], true
	}
	if bytes.IndexByte(head, 0) >= 0 {
		return false
	}
	// El corte del bloque puede partir una letra a la mitad: se recorta el final antes de validar.
	for i := 0; cut && i < 3 && !utf8.Valid(head); i++ {
		head = head[:len(head)-1]
	}
	return utf8.Valid(head)
}

var unsafeChars = regexp.MustCompile(`[^A-Za-z0-9._-]+`)

// Name deja un nombre seguro: sin carpetas, sin caracteres raros y con la extensión en minúscula. "" si la extensión no
// está permitida.
func Name(raw string) string {
	base := filepath.Base(strings.ReplaceAll(raw, "\\", "/"))
	ext := strings.ToLower(filepath.Ext(base))
	if !exts[ext] {
		return ""
	}
	stem := strings.TrimSuffix(base, filepath.Ext(base))
	stem = strings.Trim(unsafeChars.ReplaceAllString(stem, "_"), "._-")
	if len([]rune(stem)) > 60 {
		stem = string([]rune(stem)[:60])
	}
	if stem == "" {
		stem = "archivo"
	}
	return stem + ext
}
