package app

import (
	"os"
	"path/filepath"
	"testing"
)

func TestMigrateRuntime(t *testing.T) {
	dir := t.TempDir()
	viejo := filepath.Join(dir, ".runtime-v3-8790")
	nuevo := filepath.Join(dir, ".runtime-8790")

	// Sin nada: devuelve la ruta nueva y no crea nada.
	if got := migrateRuntime(dir, 8790); got != nuevo || fileExists(nuevo) || fileExists(viejo) {
		t.Fatalf("sin estado previo debía devolver %q sin crear nada, dio %q", nuevo, got)
	}

	// Con la carpeta de antes: se renombra y conserva lo que tenía.
	os.MkdirAll(viejo, 0o700)
	os.WriteFile(filepath.Join(viejo, "token"), []byte("clave"), 0o600)
	if got := migrateRuntime(dir, 8790); got != nuevo {
		t.Fatalf("dio %q", got)
	}
	if b, err := os.ReadFile(filepath.Join(nuevo, "token")); err != nil || string(b) != "clave" {
		t.Fatal("la carpeta nueva debía tener el token de la vieja")
	}
	if fileExists(viejo) {
		t.Error("la vieja debía haberse movido")
	}

	// Si ya existen las dos, no se pisa nada.
	os.MkdirAll(viejo, 0o700)
	if migrateRuntime(dir, 8790); !fileExists(viejo) || !fileExists(nuevo) {
		t.Error("con las dos presentes no debía tocar ninguna")
	}
}
