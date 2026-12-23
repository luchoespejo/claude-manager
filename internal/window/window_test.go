package window

import (
	"strings"
	"testing"
)

func TestFind(t *testing.T) {
	clients := []byte(`[{"address":"0xaaa","title":"Otra cosa"},{"address":"0xbbb","title":"Claude Manager"}]`)
	if got := find(clients, nil); got != "0xbbb" {
		t.Fatalf("debía elegir la ventana de Claude Manager, dio %q", got)
	}
	// Con el título cambiado, igual se reconoce la ventana del Chromium propio.
	if find([]byte(`[{"address":"0xccc","title":"No se puede acceder","pid":42}]`), func(pid int) bool { return pid == 42 }) != "0xccc" {
		t.Error("debería reconocer la ventana por el pid del navegador propio")
	}
	if find([]byte(`[{"address":"0xaaa","title":"Otra cosa"}]`), nil) != "" || find([]byte(`basura`), nil) != "" {
		t.Fatal("sin ventana de Claude Manager debía dar vacío")
	}
}

func TestLightFlagsLeaveGPUAlone(t *testing.T) {
	for _, f := range lightFlags {
		if strings.Contains(f, "gpu") {
			t.Fatalf("%s: la GPU no se toca, ayuda al dibujado de las terminales", f)
		}
	}
}
