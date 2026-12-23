package baul

import (
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
)

func TestSaveKeepsFilesPrivateAndListHidesText(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "baul")
	s := New(dir)
	id, err := s.Save(Item{Titulo: "Clave de Groq", Texto: "gsk_NOSALE", Secreto: true, Cuenta: "work"})
	if err != nil || !ValidID(id) || !strings.Contains(id, "clave-de-groq") {
		t.Fatalf("guardar: %q %v", id, err)
	}
	// Windows no tiene modos Unix: ahí el archivo queda protegido por la ACL del perfil del usuario y Perm() siempre da 0666.
	if runtime.GOOS != "windows" {
		if st, err := os.Stat(filepath.Join(dir, id)); err != nil || st.Mode().Perm() != 0o600 {
			t.Fatalf("el archivo debía ser 0600: %v %v", st, err)
		}
		if d, _ := os.Stat(dir); d.Mode().Perm() != 0o700 {
			t.Fatalf("la carpeta debía ser 0700, es %v", d.Mode().Perm())
		}
	}
	l := s.List()
	if len(l) != 1 || !l[0].Secreto || l[0].Titulo != "Clave de Groq" || l[0].Bytes == 0 {
		t.Fatalf("lista: %+v", l)
	}
}

func TestSaveRejectsEmptyAndKeepsTitleInsideTheFolder(t *testing.T) {
	s := New(filepath.Join(t.TempDir(), "baul"))
	if _, err := s.Save(Item{Titulo: "x", Texto: "   "}); err != ErrEmpty {
		t.Errorf("texto vacío: %v", err)
	}
	id, err := s.Save(Item{Titulo: "../../etc/passwd", Texto: "x"})
	if err != nil || strings.ContainsAny(id, "/\\") {
		t.Fatalf("id inválido: %q %v", id, err)
	}
}

func TestDeleteOnlyAcceptsValidNames(t *testing.T) {
	s := New(filepath.Join(t.TempDir(), "baul"))
	id, _ := s.Save(Item{Titulo: "a", Texto: "b"})
	for _, bad := range []string{"..", "x.json", "20260101-101010-a-..json"} {
		if err := s.Delete(bad); err != ErrBadName {
			t.Errorf("%q: %v", bad, err)
		}
	}
	if err := s.Delete(id); err != nil {
		t.Fatal(err)
	}
	if err := s.Delete(id); err != ErrNotFound {
		t.Errorf("borrar dos veces: %v", err)
	}
}

func TestListWithoutFolderIsEmpty(t *testing.T) {
	if l := New(filepath.Join(t.TempDir(), "nada")).List(); l == nil || len(l) != 0 {
		t.Errorf("esperaba una lista vacía no nula, dio %#v", l)
	}
}
