package settings

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestDefaultsAreValid(t *testing.T) {
	s := Defaults()
	if err := Validate(&s); err != nil {
		t.Fatal(err)
	}
}

func TestValidateRejects(t *testing.T) {
	cases := map[string]func(*Settings){
		"tema":          func(s *Settings) { s.Theme = "inexistente" },
		"acento":        func(s *Settings) { s.Accent = "rojo" },
		"fuente":        func(s *Settings) { s.FontSize = 40 },
		"familia":       func(s *Settings) { s.FontFamily = "comic" },
		"zoom":          func(s *Settings) { s.UIZoom = 200 },
		"remoto":        func(s *Settings) { s.Remote.Enabled = true },
		"carpeta":       func(s *Settings) { s.DefaultCwd = "/no/existe/seguro" },
		"tema terminal": func(s *Settings) { s.TermTheme = "x" },
	}
	for name, mut := range cases {
		t.Run(name, func(t *testing.T) {
			s := Defaults()
			mut(&s)
			if err := Validate(&s); err == nil {
				t.Fatal("debía rechazarlo")
			}
		})
	}
}

// Las familias que ofrece el selector de la interfaz (FONTS en apariencia.js) tienen que pasar la validación.
func TestFontFamiliesOfferedAreValid(t *testing.T) {
	for _, f := range []string{"meslo", "jetbrains", "iawriter", "cascadia", "fira", "hack", "sourcecode", "plex", "geist", "ubuntu", "victor", "roboto", "inconsolata", "commit", "maple", "system"} {
		s := Defaults()
		s.FontFamily = f
		if err := Validate(&s); err != nil {
			t.Errorf("%s debía ser válida: %v", f, err)
		}
	}
}

// Un pedido parcial conserva lo que no trae, un ajuste inválido no cambia nada y lo guardado sobrevive a un reinicio.
func TestUpdatePersistsAndKeepsOnInvalid(t *testing.T) {
	dir := t.TempDir()
	st := Open(dir)
	if _, err := st.Update(func(s *Settings) error { s.FontSize = 16; return nil }); err != nil {
		t.Fatal(err)
	}
	var in *InputError
	if _, err := st.Update(func(s *Settings) error { s.FontSize = 99; return nil }); !errors.As(err, &in) {
		t.Fatalf("debía ser InputError: %v", err)
	}
	if _, err := st.Update(func(s *Settings) error { return errors.New("json roto") }); !errors.As(err, &in) {
		t.Fatalf("un pedido ilegible también es InputError: %v", err)
	}
	if got := st.Get(); got.FontSize != 16 || got.Theme != "dark" {
		t.Fatalf("tras el rechazo debía quedar igual: %+v", got)
	}
	if again := Open(dir).Get(); again.FontSize != 16 {
		t.Fatalf("no se guardó: %d", again.FontSize)
	}
	if _, err := os.Stat(filepath.Join(dir, "settings.json.tmp")); err == nil {
		t.Fatal("el temporal debía renombrarse")
	}
}

func TestGetIsIndependentCopy(t *testing.T) {
	st := Open(t.TempDir())
	got := st.Get()
	got.Roles[0].Name = "cambiado"
	if st.Get().Roles[0].Name == "cambiado" {
		t.Fatal("Get debía devolver una copia")
	}
}

func TestUpdateFailedDoesNotLeakIntoState(t *testing.T) {
	st := Open(t.TempDir())
	antes := st.Get().Roles[0].Name
	_, err := st.Update(func(s *Settings) error {
		s.Roles[0].Name = "a medias"
		return errors.New("falla después de tocar")
	})
	if err == nil {
		t.Fatal("debía fallar")
	}
	if got := st.Get().Roles[0].Name; got != antes {
		t.Fatalf("un Update fallido cambió el estado: %q", got)
	}
}

func TestRulesForPutsGeneralFirst(t *testing.T) {
	st := Open(t.TempDir())
	r, ok := st.Role("Back")
	if !ok {
		t.Fatal("falta Back")
	}
	txt := st.RulesFor(r)
	if !strings.HasPrefix(txt, "## General") || !strings.Contains(txt, "## Backend") || strings.Contains(txt, "## Frontend") {
		t.Fatalf("reglas mal armadas:\n%s", txt)
	}
}

// La aceleración por GPU de las terminales viene apagada, también para unos ajustes guardados que no traen el campo.
func TestNoWebglPorDefecto(t *testing.T) {
	dir := t.TempDir()
	if !Open(dir).Get().NoWebgl {
		t.Error("de fábrica debe venir apagada")
	}
	os.WriteFile(filepath.Join(dir, "settings.json"), []byte(`{"theme":"dark"}`), 0o600)
	if !Open(dir).Get().NoWebgl {
		t.Error("un archivo viejo sin el campo debe quedar apagada")
	}
}

// Un dueño o repo oculto con forma rara se descarta sin error: no puede hacer que se pierdan los demás ajustes al arrancar.
func TestPRsOcultosSeNormalizan(t *testing.T) {
	s := Defaults()
	s.PRs.Owners = []string{"Org", "org", "-mal"}
	s.PRs.Repos = []string{"org/api", "x user:y"}
	if err := Validate(&s); err != nil {
		t.Fatal(err)
	}
	if len(s.PRs.Owners) != 1 || s.PRs.Owners[0] != "Org" || len(s.PRs.Repos) != 1 || s.PRs.Repos[0] != "org/api" {
		t.Fatalf("%+v", s.PRs)
	}
}

// Un revisor con campos raros se arregla campo por campo y uno sin nombre o repetido se descarta, sin error.
func TestRevisoresDePRsSeNormalizan(t *testing.T) {
	s := Defaults()
	s.PRReviewers = []PRReviewer{
		{Name: " Senior .NET ", Prompt: " Sos senior ", Skill: "review-pr", Model: "x y", Effort: "turbo", Profile: "../x"},
		{Name: "senior .net", Skill: "/otra"},
		{Name: "  "},
		{Name: "Seguridad", Skill: "/rm -rf"},
	}
	if err := Validate(&s); err != nil {
		t.Fatal(err)
	}
	r := s.PRReviewers
	if len(r) != 2 || r[0].Name != "Senior .NET" || r[0].Prompt != "Sos senior" || r[0].Skill != "/review-pr" ||
		r[0].Model != "" || r[0].Effort != "" || r[0].Profile != "" || r[1].Skill != "" {
		t.Fatalf("%+v", r)
	}
}
