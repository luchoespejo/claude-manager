package app

import (
	"io"
	"os"
	"testing"
)

// conPty arma una sesión cuya «terminal» es una tubería, para ver los bytes exactos que se le escriben.
func conPty(t *testing.T) (*Session, func() string) {
	t.Helper()
	r, w, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	s := &Session{}
	s.term.UseFile(w)
	return s, func() string {
		w.Close()
		b, _ := io.ReadAll(r)
		return string(b)
	}
}

func TestSendTextFin(t *testing.T) {
	t.Run("normal: el texto y Enter", func(t *testing.T) {
		s, leer := conPty(t)
		s.sendText("hola", false)
		if got := leer(); got != "hola\r" {
			t.Fatalf("got %q", got)
		}
	})
	t.Run("enviar ya: el texto y Ctrl+X Ctrl+S, sin Enter", func(t *testing.T) {
		s, leer := conPty(t)
		s.sendText("urgente", true)
		if got := leer(); got != "urgente\x18\x13" {
			t.Fatalf("got %q", got)
		}
	})
	t.Run("varias líneas va pegado y se cierra igual", func(t *testing.T) {
		s, leer := conPty(t)
		s.sendText("a\nb", true)
		if got := leer(); got != "\x1b[200~a\nb\x1b[201~\x18\x13" {
			t.Fatalf("got %q", got)
		}
	})
}
