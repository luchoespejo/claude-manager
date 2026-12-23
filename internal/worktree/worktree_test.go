package worktree

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// repo arma un repo con un commit en una carpeta temporal y devuelve su ruta real (sin symlinks, como la da git).
func repo(t *testing.T, nombre string) string {
	t.Helper()
	dir, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	root := filepath.Join(dir, nombre)
	if err := os.Mkdir(root, 0o755); err != nil {
		t.Fatal(err)
	}
	git(t, root, "init", "-q", "-b", "main")
	git(t, root, "config", "user.email", "t@t")
	git(t, root, "config", "user.name", "t")
	os.WriteFile(filepath.Join(root, "a.txt"), []byte("a"), 0o644)
	git(t, root, "add", "a.txt")
	git(t, root, "commit", "-q", "-m", "uno")
	return root
}

func git(t *testing.T, dir string, args ...string) {
	t.Helper()
	cmd := exec.Command("git", args...)
	cmd.Dir = dir
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("git %v: %v\n%s", args, err, out)
	}
}

func TestSlug(t *testing.T) {
	for in, want := range map[string]string{
		"bugs":                  "bugs",
		"  Arreglar Login! ":    "arreglar-login",
		"ñandú/rápido":          "and-r-pido",
		"---":                   "",
		"":                      "",
		strings.Repeat("a", 60): strings.Repeat("a", 40),
	} {
		if got := Slug(in); got != want {
			t.Errorf("Slug(%q) = %q, quería %q", in, got, want)
		}
	}
}

func TestRepoRoot(t *testing.T) {
	root := repo(t, "mi-app")
	sub := filepath.Join(root, "src")
	os.Mkdir(sub, 0o755)
	if got, pre, ok := RepoRoot(sub); !ok || got != root || pre != "src" {
		t.Errorf("RepoRoot(subcarpeta) = %q, %q, %v", got, pre, ok)
	}
	if got, pre, ok := RepoRoot(root); !ok || got != root || pre != "" {
		t.Errorf("RepoRoot(raíz) = %q, %q, %v", got, pre, ok)
	}
	if _, _, ok := RepoRoot(t.TempDir()); ok {
		t.Error("una carpeta sin git no es un repo")
	}
}

func TestCrearVaEnCarpetaHermanaConIdUnico(t *testing.T) {
	root := repo(t, "mi-app")
	a, err := Crear(root, "bugs")
	if err != nil {
		t.Fatal(err)
	}
	b, err := Crear(root, "bugs")
	if err != nil {
		t.Fatal(err)
	}
	if a.Path == b.Path || a.Branch == b.Branch {
		t.Errorf("dos worktrees con el mismo nombre no pueden chocar: %v %v", a, b)
	}
	hermana := filepath.Join(filepath.Dir(root), "mi-app-worktrees")
	if filepath.Dir(a.Path) != hermana {
		t.Errorf("el worktree va dentro de %s, quedó en %s", hermana, a.Path)
	}
	if !strings.HasPrefix(filepath.Base(a.Path), "bugs-") || a.Branch != filepath.Base(a.Path) {
		t.Errorf("nombre y rama: %v", a)
	}
	if _, err := os.Stat(filepath.Join(a.Path, "a.txt")); err != nil {
		t.Errorf("el worktree debía traer los archivos del HEAD: %v", err)
	}
	// El repo principal no se ensucia: el worktree queda afuera.
	if st := Mirar(Info{Root: root, Path: root}); st.Dirty != 0 {
		t.Errorf("el repo principal debía seguir limpio: %+v", st)
	}
}

func TestCrearRechazaNombreSinLetras(t *testing.T) {
	if _, err := Crear(repo(t, "p"), "***"); err == nil {
		t.Error("debía rechazar un nombre que no deja nada utilizable")
	}
}

func TestMirarYQuitar(t *testing.T) {
	root := repo(t, "p")
	w, err := Crear(root, "tarea")
	if err != nil {
		t.Fatal(err)
	}
	if st := Mirar(w); !st.Existe || st.Pendiente {
		t.Fatalf("recién creado debía estar limpio: %+v", st)
	}

	os.WriteFile(filepath.Join(w.Path, "nuevo.txt"), []byte("x"), 0o644)
	if st := Mirar(w); st.Dirty != 1 || !st.Pendiente {
		t.Errorf("un archivo sin trackear cuenta como cambio: %+v", st)
	}
	if _, err := Quitar(w, false); err == nil {
		t.Error("sin force, git no debía borrar un worktree con cambios")
	}
	if _, err := os.Stat(w.Path); err != nil {
		t.Fatal("el worktree con cambios no se borra sin force")
	}

	git(t, w.Path, "add", "nuevo.txt")
	git(t, w.Path, "commit", "-q", "-m", "dos")
	if st := Mirar(w); st.Dirty != 0 || st.Unpushed != 1 || !st.Pendiente {
		t.Errorf("un commit propio sin subir cuenta como pendiente: %+v", st)
	}

	// Con force se borra todo, incluida la rama con su commit sin integrar.
	if nota, err := Quitar(w, true); err != nil || nota != "" {
		t.Fatalf("Quitar(force) = %q, %v", nota, err)
	}
	if _, err := os.Stat(w.Path); err == nil {
		t.Error("la carpeta debía desaparecer")
	}
	if st := Mirar(w); st.Existe {
		t.Errorf("ya no existe: %+v", st)
	}
}

func TestQuitarLimpioBorraCarpetaYRama(t *testing.T) {
	root := repo(t, "p")
	w, _ := Crear(root, "limpio")
	if nota, err := Quitar(w, false); err != nil || nota != "" {
		t.Fatalf("Quitar = %q, %v", nota, err)
	}
	if _, err := os.Stat(w.Path); err == nil {
		t.Error("la carpeta debía desaparecer")
	}
	if _, err := os.Stat(filepath.Dir(w.Path)); err == nil {
		t.Error("el último worktree se lleva también la carpeta «-worktrees» vacía")
	}
	cmd := exec.Command("git", "rev-parse", "--verify", "-q", "refs/heads/"+w.Branch)
	cmd.Dir = root
	if cmd.Run() == nil {
		t.Error("la rama debía borrarse")
	}
}

func TestQuitarConCommitsSinIntegrarDejaLaRama(t *testing.T) {
	root := repo(t, "p")
	w, _ := Crear(root, "conmits")
	os.WriteFile(filepath.Join(w.Path, "n.txt"), []byte("x"), 0o644)
	git(t, w.Path, "add", "n.txt")
	git(t, w.Path, "commit", "-q", "-m", "dos")
	nota, err := Quitar(w, false)
	if err != nil {
		t.Fatalf("la carpeta está limpia, debía borrarse: %v", err)
	}
	if !strings.Contains(nota, w.Branch) {
		t.Errorf("debía avisar que la rama quedó: %q", nota)
	}
	cmd := exec.Command("git", "rev-parse", "--verify", "-q", "refs/heads/"+w.Branch)
	cmd.Dir = root
	if cmd.Run() != nil {
		t.Error("la rama con commits sin integrar no se pierde")
	}
}

func TestQuitarSiLaCarpetaYaNoEsta(t *testing.T) {
	root := repo(t, "p")
	w, _ := Crear(root, "huerfano")
	os.RemoveAll(w.Path)
	if _, err := Quitar(w, false); err != nil {
		t.Errorf("con la carpeta ya borrada solo se limpia el registro: %v", err)
	}
}
