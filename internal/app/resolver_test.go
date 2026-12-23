package app

import (
	"os"
	"path/filepath"
	"reflect"
	"testing"
)

func TestResolveLink(t *testing.T) {
	root := t.TempDir()
	for _, f := range []string{
		"README.md",
		"docs/plan/README.md",
		"docs/plan/FASE-0.md",
		"docs/otro/FASE-0.md",
		"docs/plan/unico.md",
		"node_modules/pkg/escondido.md",
		".git/oculto.md",
	} {
		p := filepath.Join(root, f)
		if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(p, nil, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	at := func(rel string) string { return filepath.Join(root, rel) }

	casos := []struct {
		nombre     string
		path       string
		hints      []string
		found      string
		candidates []string
	}{
		{"nombre suelto con pista: la carpeta nombrada antes gana a la raíz", "README.md", []string{"docs/plan/"}, at("docs/plan/README.md"), nil},
		{"nombre suelto sin pista: la raíz", "README.md", nil, at("README.md"), nil},
		{"pista que no lo tiene: sigue con la siguiente", "FASE-0.md", []string{"docs/nada/", "docs/plan"}, at("docs/plan/FASE-0.md"), nil},
		{"ruta con carpetas: primero la raíz de la sesión", "docs/plan/FASE-0.md", []string{"docs/otro/"}, at("docs/plan/FASE-0.md"), nil},
		{"sin pista y una sola coincidencia: la busca", "unico.md", nil, at("docs/plan/unico.md"), nil},
		{"final de ruta: la busca", "plan/unico.md", nil, at("docs/plan/unico.md"), nil},
		{"varias coincidencias: las devuelve para elegir", "FASE-0.md", nil, "", []string{at("docs/otro/FASE-0.md"), at("docs/plan/FASE-0.md")}},
		{"no recorre dependencias ni ocultas", "escondido.md", nil, "", nil},
		{"no recorre ocultas", "oculto.md", nil, "", nil},
		{"absoluta inexistente: no busca", "/no/existe/unico.md", nil, "", nil},
		{"absoluta existente", at("docs/plan/unico.md"), nil, at("docs/plan/unico.md"), nil},
		{"pista absoluta", "FASE-0.md", []string{at("docs/otro")}, at("docs/otro/FASE-0.md"), nil},
	}
	for _, c := range casos {
		found, candidates := resolveLink(root, c.path, c.hints)
		if found != c.found {
			t.Errorf("%s: encontró %q, se esperaba %q", c.nombre, found, c.found)
		}
		if len(candidates) > 0 || len(c.candidates) > 0 {
			if !reflect.DeepEqual(candidates, c.candidates) {
				t.Errorf("%s: coincidencias %v, se esperaba %v", c.nombre, candidates, c.candidates)
			}
		}
	}
}
