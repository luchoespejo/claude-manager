package orch

import (
	"os"
	"path/filepath"
	"testing"
)

func TestConfinedCmd(t *testing.T) {
	dir := t.TempDir()
	outside := t.TempDir()
	if err := os.Symlink(outside, filepath.Join(dir, "enlace")); err != nil {
		t.Skip("sin symlinks:", err)
	}
	ok := []string{"mkdir -p src/nuevo", "touch a.txt", "cp a.txt b.txt", "mv -f a.txt carpeta/b.txt", "cp -r src copia"}
	for _, c := range ok {
		if !confinedCmd(c, dir) {
			t.Errorf("debería aprobarse: %q", c)
		}
	}
	bad := []string{
		"mkdir ../afuera",      // sale del worktree
		"cp a.txt /etc/passwd", // ruta absoluta de afuera
		"mv a.txt ~/x",         // ~ no se resuelve acá
		"touch *.go",           // comodín: no se sabe a qué rutas expande
		"mkdir $HOME/x",        // variable
		"touch enlace/x",       // symlink que apunta afuera
		"cp a.txt",             // faltan rutas
		"mkdir -p .git/hooks",  // .git no se toca
		"mkdir --mode=777 x",   // opciones con valor
		"rm -r src",            // otro comando
	}
	for _, c := range bad {
		if confinedCmd(c, dir) {
			t.Errorf("no debería aprobarse: %q", c)
		}
	}
}

func TestSafeCompoundConfined(t *testing.T) {
	dir := t.TempDir()
	if !safeCompound("mkdir -p out && cp a.txt out/a.txt", dir) {
		t.Error("un encadenado de archivos dentro del worktree debería aprobarse")
	}
	if safeCompound("mkdir -p out && cp a.txt /tmp/a.txt", dir) {
		t.Error("un tramo que escribe afuera tiene que frenar todo el encadenado")
	}
}

func TestAllowPattern(t *testing.T) {
	cases := map[string]string{
		"dotnet ef migrations add AgregarReportes": "dotnet ef migrations add",
		"npm install lodash":                       "npm install lodash",
		"dotnet ef database drop --force":          "dotnet ef database drop",
		"make":                                     "make",
		"docker compose up -d":                     "docker compose up",
	}
	for in, want := range cases {
		got, ok := allowPattern(in)
		if !ok || got != want {
			t.Errorf("%q: dio %q (%v), esperaba %q", in, got, ok, want)
		}
	}
	for _, c := range []string{"a && b", "echo $(whoami)", "cat x > y", "git push origin main", "sudo ls", "a | b"} {
		if _, ok := allowPattern(c); ok {
			t.Errorf("no se puede dejar permitido siempre: %q", c)
		}
	}
}

func TestMatchAllow(t *testing.T) {
	p := []string{"dotnet ef migrations add"}
	if !matchAllow(p, "dotnet ef migrations add Otra") {
		t.Error("mismo prefijo con otro argumento debería pasar")
	}
	for _, c := range []string{"dotnet ef migrations remove", "dotnet ef migrations addx", "dotnet ef migrations add X && rm y", "dotnet ef migrations add $(x)"} {
		if matchAllow(p, c) {
			t.Errorf("no debería pasar: %q", c)
		}
	}
}
