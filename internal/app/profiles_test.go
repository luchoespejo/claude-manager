package app

import (
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
)

// Una cuenta nueva se guarda aparte del archivo base (que comparte la v2), valida el nombre y se puede quitar.
func TestAddAndDeleteProfile(t *testing.T) {
	a, _ := testApp(t)
	home := t.TempDir()
	t.Setenv("HOME", home)
	t.Setenv("USERPROFILE", home) // Windows resuelve ~ por aquí, no por HOME
	base := filepath.Join(t.TempDir(), "profiles.json")
	os.WriteFile(base, []byte(`{"profiles":[{"name":"work","label":"WORK","configDir":"~/.claude","color":"#f80"}]}`), 0o600)
	t.Setenv("CPM3_PROFILES", base)
	a.Runtime = t.TempDir()
	os.MkdirAll(filepath.Join(home, ".claude", "skills"), 0o700)

	post := func(body string) int {
		w := httptest.NewRecorder()
		a.apiAddProfile(w, httptest.NewRequest("POST", "/api/profiles", strings.NewReader(body)))
		return w.Code
	}
	if c := post(`{"name":"Mala Cuenta","label":"x","color":"#112233"}`); c != http.StatusBadRequest {
		t.Fatalf("nombre inválido: %d", c)
	}
	if c := post(`{"name":"work","label":"x","color":"#112233"}`); c != http.StatusConflict {
		t.Fatalf("nombre repetido: %d", c)
	}
	if c := post(`{"name":"tercera","label":"TERCERA","color":"#112233","share":true}`); c != http.StatusNoContent {
		t.Fatalf("alta: %d", c)
	}
	ps, _ := a.loadProfiles()
	if len(ps) != 2 || ps[1].Name != "tercera" {
		t.Fatalf("cuentas: %+v", ps)
	}
	// Crear un enlace simbólico en Windows pide modo desarrollador o permisos de administrador, y el alta de cuentas
	// compartidas todavía no usa junctions. Por eso ahí no se exige el enlace.
	if runtime.GOOS != "windows" {
		if _, err := os.Lstat(filepath.Join(home, ".claude-tercera", "skills")); err != nil {
			t.Fatalf("falta el enlace a skills: %v", err)
		}
	}
	if b, _ := os.ReadFile(base); strings.Contains(string(b), "tercera") {
		t.Fatal("el archivo base no se toca")
	}
	del := func(name string) int {
		w := httptest.NewRecorder()
		r := httptest.NewRequest("DELETE", "/api/profiles/"+name, nil)
		r.SetPathValue("name", name)
		a.apiDeleteProfile(w, r)
		return w.Code
	}
	if c := del("work"); c != http.StatusNotFound {
		t.Fatalf("la base no se quita: %d", c)
	}
	if c := del("tercera"); c != http.StatusNoContent {
		t.Fatalf("quitar: %d", c)
	}
	if ps, _ := a.loadProfiles(); len(ps) != 1 {
		t.Fatalf("tras quitar: %+v", ps)
	}
}
