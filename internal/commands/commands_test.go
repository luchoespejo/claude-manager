package commands

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestListSkillsAndCommands(t *testing.T) {
	dir := t.TempDir()
	os.MkdirAll(filepath.Join(dir, "skills", "mi-skill"), 0o755)
	os.WriteFile(filepath.Join(dir, "skills", "mi-skill", "SKILL.md"), []byte("---\nname: mi-skill\ndescription: \"Hace algo\"\n---\ncuerpo"), 0o644)
	os.MkdirAll(filepath.Join(dir, "commands", "grupo"), 0o755)
	os.WriteFile(filepath.Join(dir, "commands", "grupo", "cmd.md"), []byte("---\ndescription: Un comando\nargument-hint: [x]\n---\n"), 0o644)
	var names []string
	for _, c := range List(dir, t.TempDir()) {
		names = append(names, c.Name)
	}
	if strings.Join(names, ",") != "clear,compact,grupo:cmd,mi-skill" {
		t.Fatalf("dio %v", names)
	}
}

// El skill del proyecto pisa al de la cuenta con el mismo nombre, y un SKILL.md sin cabecera igual aparece con el nombre de su carpeta.
func TestProjectOverridesAccountAndNameFallsBackToDir(t *testing.T) {
	account, project := t.TempDir(), t.TempDir()
	write := func(path, body string) {
		os.MkdirAll(filepath.Dir(path), 0o755)
		os.WriteFile(path, []byte(body), 0o644)
	}
	write(filepath.Join(account, "skills", "x", "SKILL.md"), "---\nname: x\ndescription: de la cuenta\n---\n")
	write(filepath.Join(project, ".claude", "skills", "x", "SKILL.md"), "---\nname: x\ndescription: del proyecto\n---\n")
	write(filepath.Join(project, ".claude", "skills", "sin-cabecera", "SKILL.md"), "solo cuerpo")
	got := map[string]Info{}
	for _, c := range List(account, project) {
		got[c.Name] = c
	}
	if got["x"].Desc != "del proyecto" || !strings.Contains(got["x"].Kind, "proyecto") {
		t.Fatalf("debía ganar el del proyecto: %+v", got["x"])
	}
	if _, ok := got["sin-cabecera"]; !ok {
		t.Fatal("falta el skill sin cabecera")
	}
}
