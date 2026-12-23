package baul

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"time"
)

// El baúl es un buzón de una sola vía: el celular deja notas o datos y quedan en una carpeta de la PC que no está en
// ningún repositorio (por defecto ~/privado/baul, permisos 700). Quien lee el contenido es la persona (o Claude) mirando
// la carpeta; el celular NO tiene ninguna ruta para leerlo de vuelta, solo para guardar, ver la lista de títulos y
// borrar. Así, aunque alguien se hiciera pasar por el celular, no podría sacar lo que ya se guardó. Por eso este paquete
// ofrece Save, List y Delete y ninguna operación que devuelva el texto de un ítem.
//
// Los ítems marcados como «secreto» (claves, tokens) los usa Claude por variable de entorno o por archivo sin leerlos
// ni mostrarlos, para que no queden en el historial de la conversación.

const (
	MaxBytes = 256 << 10 // por ítem: es texto, no un almacén de archivos
	maxItems = 200       // tope para que no se llene el disco
)

var (
	ErrEmpty    = errors.New("el ítem está vacío")
	ErrFull     = errors.New("el baúl está lleno: borrá ítems viejos")
	ErrBadName  = errors.New("nombre inválido")
	ErrNotFound = errors.New("ese ítem ya no existe")
)

// idRe es el único formato de nombre que se acepta al borrar: impide salir de la carpeta (nada de «..» ni «/»).
var idRe = regexp.MustCompile(`^[0-9]{8}-[0-9]{6}-[a-z0-9-]{1,60}\.json$`)

// ValidID dice si un nombre tiene la forma de un ítem del baúl.
func ValidID(id string) bool { return idRe.MatchString(id) }

type Item struct {
	Titulo  string `json:"titulo"`
	Texto   string `json:"texto,omitempty"`
	Secreto bool   `json:"secreto"`
	Cuenta  string `json:"cuenta,omitempty"`
	Creado  string `json:"creado"`
}

// Summary es lo único que sale del baúl: metadatos, nunca el texto.
type Summary struct {
	ID      string `json:"id"`
	Titulo  string `json:"titulo"`
	Secreto bool   `json:"secreto"`
	Cuenta  string `json:"cuenta,omitempty"`
	Creado  string `json:"creado"`
	Bytes   int64  `json:"bytes"`
}

// Store es el baúl de una carpeta.
type Store struct{ dir string }

func New(dir string) *Store { return &Store{dir: dir} }

// DefaultDir es la carpeta de siempre: ~/privado/baul.
func DefaultDir() (string, error) {
	home, err := os.UserHomeDir()
	if err != nil {
		return "", err
	}
	return filepath.Join(home, "privado", "baul"), nil
}

func slug(s string) string {
	var b strings.Builder
	guion := true
	for _, r := range strings.ToLower(s) {
		if (r >= 'a' && r <= 'z') || (r >= '0' && r <= '9') {
			b.WriteRune(r)
			guion = false
		} else if !guion {
			b.WriteByte('-')
			guion = true
		}
	}
	out := strings.Trim(b.String(), "-")
	if len(out) > 40 {
		out = strings.Trim(out[:40], "-")
	}
	if out == "" {
		return "nota"
	}
	return out
}

// Save guarda un ítem en un archivo nuevo (permisos 600, la carpeta 700) y devuelve su nombre. Devuelve ErrEmpty o ErrFull
// cuando corresponde; cualquier otro error es de disco.
func (s *Store) Save(in Item) (string, error) {
	if strings.TrimSpace(in.Texto) == "" {
		return "", ErrEmpty
	}
	if err := os.MkdirAll(s.dir, 0o700); err != nil {
		return "", err
	}
	if n, _ := os.ReadDir(s.dir); len(n) >= maxItems {
		return "", ErrFull
	}
	now := time.Now()
	in.Titulo = strings.TrimSpace(in.Titulo)
	if in.Titulo == "" {
		in.Titulo = "nota"
	}
	if len(in.Titulo) > 120 {
		in.Titulo = in.Titulo[:120]
	}
	if len(in.Cuenta) > 60 {
		in.Cuenta = in.Cuenta[:60]
	}
	in.Creado = now.Format(time.RFC3339)
	suf := make([]byte, 2)
	rand.Read(suf)
	id := fmt.Sprintf("%s-%s-%s.json", now.Format("20060102-150405"), slug(in.Titulo), hex.EncodeToString(suf))
	data, _ := json.MarshalIndent(in, "", "  ")
	f, err := os.OpenFile(filepath.Join(s.dir, id), os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o600)
	if err != nil {
		return "", err
	}
	defer f.Close()
	if _, err := f.Write(data); err != nil {
		return "", err
	}
	return id, nil
}

// List devuelve los metadatos de los ítems, el más nuevo primero. Sin carpeta es un baúl vacío.
func (s *Store) List() []Summary {
	out := []Summary{}
	entries, _ := os.ReadDir(s.dir)
	for _, e := range entries {
		if !idRe.MatchString(e.Name()) {
			continue
		}
		raw, err := os.ReadFile(filepath.Join(s.dir, e.Name()))
		if err != nil {
			continue
		}
		var it Item
		if json.Unmarshal(raw, &it) != nil {
			continue
		}
		out = append(out, Summary{ID: e.Name(), Titulo: it.Titulo, Secreto: it.Secreto, Cuenta: it.Cuenta, Creado: it.Creado, Bytes: int64(len(raw))})
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID > out[j].ID })
	return out
}

// Delete borra un ítem por nombre. ErrBadName si el nombre no tiene la forma esperada, ErrNotFound si ya no existe.
func (s *Store) Delete(id string) error {
	if !idRe.MatchString(id) {
		return ErrBadName
	}
	if err := os.Remove(filepath.Join(s.dir, id)); err != nil {
		return ErrNotFound
	}
	return nil
}
