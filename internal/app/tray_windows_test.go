//go:build windows

package app

import (
	"bytes"
	"testing"
)

func TestTrayIconEsICOConPNG(t *testing.T) {
	ico, err := trayIcon()
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(ico[:6], []byte{0, 0, 1, 0, 1, 0}) {
		t.Fatalf("encabezado ICO: % x", ico[:6])
	}
	if !bytes.Equal(ico[22:26], []byte{0x89, 'P', 'N', 'G'}) {
		t.Fatal("la imagen del icono tiene que ser el PNG")
	}
}
