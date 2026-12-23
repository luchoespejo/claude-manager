// Package worktree arma y desarma los worktrees de git que el manager crea junto con una sesión: así se puede trabajar en
// dos cosas del mismo repo a la vez, cada una con su carpeta y su rama. Todo corre por gitx (sin shell, con timeout).
//
// Los worktrees viven en una carpeta hermana del repo, «<repo>-worktrees/<nombre>-<id>», y no suelta al lado de los demás
// proyectos: el `git status` del repo queda limpio y no hace falta tocar el .gitignore.
package worktree

import (
	"crypto/rand"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
)

const timeout = 30 * time.Second

// Info es lo que se guarda en la sesión para poder cerrarla (y borrar el worktree) aunque el servidor se reinicie.
type Info struct {
	Root   string `json:"root"`   // carpeta del repo principal
	Path   string `json:"path"`   // carpeta del worktree
	Branch string `json:"branch"` // rama que se creó para él
	Base   string `json:"base"`   // commit desde el que se creó: lo anterior no es culpa del worktree al contar lo que falta subir
}

// Estado es lo que hay que mirar antes de ofrecer borrar el worktree.
type Estado struct {
	Existe    bool   `json:"exists"`
	Branch    string `json:"branch"`
	Dirty     int    `json:"dirty"`    // archivos con cambios sin commitear (o sin trackear)
	Unpushed  int    `json:"unpushed"` // commits que no están en ningún remoto
	Pendiente bool   `json:"pending"`  // hay algo que se perdería al borrar
}

// RepoRoot devuelve la carpeta raíz del repo que contiene a dir y la subcarpeta de dir dentro de él, con barras de la
// plataforma y sin barra final («src/app»; vacía si dir es la raíz). ok es false si dir no está dentro de un repo.
// La subcarpeta la da git y no se calcula restando rutas: en Windows git devuelve la ruta larga y con otra mayúscula
// que la que se escribió (RUNNER~1 contra runneradmin, c: contra C:), y esa resta daba una ruta inventada.
func RepoRoot(dir string) (root, prefix string, ok bool) {
	out, err := gitx.Run(dir, timeout, nil, "rev-parse", "--show-toplevel", "--show-prefix")
	if err != nil {
		return "", "", false
	}
	lines := strings.SplitN(strings.TrimRight(string(out), "\r\n"), "\n", 2)
	root = strings.TrimSpace(lines[0])
	if root == "" {
		return "", "", false
	}
	if len(lines) > 1 {
		prefix = strings.Trim(strings.TrimSpace(lines[1]), "/")
	}
	return filepath.FromSlash(root), filepath.FromSlash(prefix), true
}

// Slug deja el nombre apto para carpeta y rama: minúsculas, letras y números, el resto un guion. Vacío si no queda nada.
func Slug(name string) string {
	var b strings.Builder
	guion := false
	for _, r := range strings.ToLower(strings.TrimSpace(name)) {
		switch {
		case r >= 'a' && r <= 'z', r >= '0' && r <= '9':
			b.WriteRune(r)
			guion = false
		default:
			if !guion && b.Len() > 0 {
				b.WriteByte('-')
			}
			guion = true
		}
	}
	s := strings.Trim(b.String(), "-")
	if len(s) > 40 {
		s = strings.Trim(s[:40], "-")
	}
	return s
}

// newID da cinco dígitos al azar: alcanza para que dos worktrees con el mismo nombre no choquen (Crear además verifica que
// la carpeta y la rama estén libres) y se lee como un número, no como una palabra rara.
func newID() string {
	b := make([]byte, 5)
	if _, err := rand.Read(b); err != nil {
		return fmt.Sprintf("%05d", time.Now().UnixNano()%100000)
	}
	for i := range b {
		b[i] = '0' + b[i]%10
	}
	return string(b)
}

// Crear arma el worktree desde el HEAD del repo con una rama nueva y devuelve dónde quedó. Si algo sale mal no deja nada a medias.
func Crear(root, name string) (Info, error) {
	slug := Slug(name)
	if slug == "" {
		return Info{}, errors.New("el nombre de la sesión no sirve para armar un worktree: usá letras o números")
	}
	for intento := 0; intento < 5; intento++ {
		id := slug + "-" + newID()
		path := filepath.Join(filepath.Dir(root), filepath.Base(root)+"-worktrees", id)
		if _, err := os.Stat(path); err == nil {
			continue
		}
		if _, err := gitx.Run(root, timeout, nil, "rev-parse", "--verify", "-q", "refs/heads/"+id); err == nil {
			continue
		}
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			return Info{}, err
		}
		base, err := gitx.Run(root, timeout, nil, "rev-parse", "HEAD")
		if err != nil {
			return Info{}, fmt.Errorf("el repo no tiene ningún commit todavía: %w", err)
		}
		if _, err := gitx.Run(root, timeout, nil, "worktree", "add", "-b", id, path, "HEAD"); err != nil {
			return Info{}, fmt.Errorf("no se pudo crear el worktree: %w", err)
		}
		return Info{Root: root, Path: path, Branch: id, Base: strings.TrimSpace(string(base))}, nil
	}
	return Info{}, errors.New("no se pudo elegir un nombre libre para el worktree")
}

// Mirar cuenta lo que se perdería al borrar el worktree. Si la carpeta ya no existe, Existe es false.
func Mirar(w Info) Estado {
	e := Estado{Branch: w.Branch}
	if st, err := os.Stat(w.Path); err != nil || !st.IsDir() {
		return e
	}
	e.Existe = true
	if out, err := gitx.Run(w.Path, timeout, nil, "status", "--porcelain"); err == nil {
		for _, l := range strings.Split(strings.TrimSpace(string(out)), "\n") {
			if l != "" {
				e.Dirty++
			}
		}
	}
	// Commits propios de la rama (los que no estaban en la base) que no alcanza ningún remoto: lo que se perdería si la
	// rama se borra sin haberla subido.
	args := []string{"rev-list", "--count", "HEAD", "--not", "--remotes"}
	if gitx.IsHash(w.Base) {
		args = append(args, w.Base)
	}
	if out, err := gitx.Run(w.Path, timeout, nil, args...); err == nil {
		e.Unpushed, _ = strconv.Atoi(strings.TrimSpace(string(out)))
	}
	e.Pendiente = e.Dirty > 0 || e.Unpushed > 0
	return e
}

// Quitar borra la carpeta del worktree y su rama. Sin force, git se niega si hay cambios sin commitear; la rama se borra
// con -d, que se niega si tiene commits sin integrar: en ese caso la rama queda y se avisa en el segundo valor.
func Quitar(w Info, force bool) (rama string, err error) {
	if _, serr := os.Stat(w.Path); serr == nil {
		args := []string{"worktree", "remove", w.Path}
		if force {
			args = append(args, "--force")
		}
		if _, err = gitx.Run(w.Root, timeout, nil, args...); err != nil {
			return "", err
		}
	} else {
		// La carpeta ya no está (se borró a mano): se limpia el registro que git guarda del worktree.
		gitx.Run(w.Root, timeout, nil, "worktree", "prune")
	}
	// La carpeta «<repo>-worktrees» se va con el último worktree: Remove falla si todavía tiene algo, y eso está bien.
	if filepath.Base(filepath.Dir(w.Path)) == filepath.Base(w.Root)+"-worktrees" {
		os.Remove(filepath.Dir(w.Path))
	}
	flag := "-d"
	if force {
		flag = "-D"
	}
	if _, derr := gitx.Run(w.Root, timeout, nil, "branch", flag, w.Branch); derr != nil {
		return "se dejó la rama " + w.Branch + ": " + derr.Error(), nil
	}
	return "", nil
}
