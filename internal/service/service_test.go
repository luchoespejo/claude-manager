package service

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestUnitText(t *testing.T) {
	u := UnitText("/opt/cm/claude-manager", 8790, func(k string) string {
		if k == "CPM3_PROFILES" {
			return "/home/x/profiles.json"
		}
		return ""
	})
	for _, want := range []string{"ExecStart=/opt/cm/claude-manager -port 8790 -no-window -tray", "Environment=CPM3_PROFILES=/home/x/profiles.json", "After=graphical-session.target", "WantedBy=graphical-session.target", "Restart=on-failure"} {
		if !strings.Contains(u, want) {
			t.Errorf("falta %q en:\n%s", want, u)
		}
	}
	if strings.Contains(u, "CPM_WHISPER_PY") {
		t.Error("no debía incluir variables vacías")
	}
}

func TestMigrateLegacy(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	t.Setenv("USERPROFILE", home) // Windows resuelve ~ por aquí, no por HOME
	// Nunca el systemd real: pararía el servicio de esta máquina.
	orig := systemctl
	systemctl = func(...string) error { return nil }
	t.Cleanup(func() { systemctl = orig })
	dir := filepath.Dir(UnitPath())
	os.MkdirAll(dir, 0o755)
	// La unidad vieja (claude-manager-v3) y la de la versión en Python, que ocupa el nombre nuevo, con su carpeta .d.
	os.WriteFile(filepath.Join(dir, "claude-manager-v3.service"), []byte("[Service]\nExecStart=/x/claude-manager-v3\n"), 0o644)
	os.WriteFile(UnitPath(), []byte("[Service]\nExecStart=/py/bin/python /apps/claude-manager/server.py\n"), 0o644)
	os.MkdirAll(UnitPath()+".d", 0o755)

	if len(MigrateLegacy()) != 3 {
		t.Fatal("debía contar tres movimientos: unidad v3, unidad Python y su .d")
	}
	if fileExists(filepath.Join(dir, "claude-manager-v3.service")) || fileExists(UnitPath()) || fileExists(UnitPath()+".d") {
		t.Error("debían haberse quitado o apartado")
	}
	if !fileExists(UnitPath()+".bak-python") || !fileExists(UnitPath()+".d.bak-python") {
		t.Error("lo de Python no se borra: queda como .bak-python")
	}

	// Una unidad nueva propia no se toca, y repetir no hace nada.
	os.WriteFile(UnitPath(), []byte(UnitText("/opt/cm/claude-manager", 8790, func(string) string { return "" })), 0o644)
	if len(MigrateLegacy()) != 0 || !fileExists(UnitPath()) {
		t.Error("la unidad nueva debía quedar donde está")
	}
}
