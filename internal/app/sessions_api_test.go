package app

import (
	"errors"
	"net/http"
	"os"
	"path/filepath"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/orch"
)

func TestValidateCreate(t *testing.T) {
	a, _ := testApp(t)
	dir := t.TempDir()
	base := filepath.Join(t.TempDir(), "profiles.json")
	os.WriteFile(base, []byte(`{"profiles":[{"name":"work","label":"W","configDir":"~/.claude","color":"#f80"}]}`), 0o600)
	t.Setenv("CPM3_PROFILES", base)

	rechaza := map[string]createIn{
		"conversación inválida": {Profile: "work", Cwd: dir, Resume: "../x"},
		"carpeta inexistente":   {Profile: "work", Cwd: filepath.Join(dir, "no")},
		"modelo inválido":       {Profile: "work", Cwd: dir, Model: "x; ls"},
		"cuenta desconocida":    {Profile: "otra", Cwd: dir},
		"arranque inválido":     {Profile: "work", Cwd: dir, Runtime: "raro"},
		"esfuerzo inválido":     {Profile: "work", Cwd: dir, Effort: "extremo"},
	}
	for nombre, in := range rechaza {
		_, _, err := a.validateCreate(in)
		var he *httpError
		if !errors.As(err, &he) || he.code != http.StatusBadRequest {
			t.Errorf("%s: debía ser un 400, dio %v", nombre, err)
		}
	}

	got, cwd, err := a.validateCreate(createIn{Profile: "work", Cwd: dir + "/../" + filepath.Base(dir), Kind: "otra-cosa", Runtime: "full"})
	if err != nil {
		t.Fatal(err)
	}
	if cwd != dir || got.Kind != "claude" || got.Runtime != "" {
		t.Fatalf("normalización: cwd=%q kind=%q runtime=%q", cwd, got.Kind, got.Runtime)
	}
	if _, _, err := a.validateCreate(createIn{Profile: "work", Cwd: dir, Kind: "shell"}); err != nil {
		t.Fatalf("una shell es válida: %v", err)
	}
}

// Donde el orquestador está apagado (Windows en la primera versión) el servidor rechaza crearlo con el motivo, sin importar
// lo que muestre la interfaz; y una sesión común sigue creándose igual.
func TestOrchestratorOffRejectsCreate(t *testing.T) {
	a, _ := testApp(t)
	dir := t.TempDir()
	base := filepath.Join(t.TempDir(), "profiles.json")
	os.WriteFile(base, []byte(`{"profiles":[{"name":"work","label":"W","configDir":"~/.claude","color":"#f80"}]}`), 0o600)
	t.Setenv("CPM3_PROFILES", base)

	prev := orchOff
	orchOff = "Los orquestadores todavía no están disponibles en Windows."
	defer func() { orchOff = prev }()

	_, _, err := a.validateCreate(createIn{Profile: "work", Cwd: dir, Orchestrator: &orch.Config{}})
	var he *httpError
	if !errors.As(err, &he) || he.code != http.StatusBadRequest || he.err.Error() != orchOff {
		t.Fatalf("debía ser un 400 con el motivo, dio %v", err)
	}
	if _, _, err := a.validateCreate(createIn{Profile: "work", Cwd: dir}); err != nil {
		t.Fatalf("una sesión común no depende del orquestador: %v", err)
	}
}
