// Package repoinfo dice a qué repo de git pertenece la carpeta de una sesión, en qué rama está y si es un worktree. Con eso
// el panel agrupa por repo, como Orca: un worktree en tienda-worktrees/… cae dentro de tienda aunque viva en otra carpeta.
//
// El dueño de un worktree sale de git, no de la ruta: `git rev-parse --git-common-dir` apunta al .git del repo principal.
//
// La lectura nunca espera a git: Get devuelve lo último que se supo y, si es viejo, lo refresca en segundo plano. Así el
// estado de la app (que se pide seguido y con el lock de cada sesión tomado) no se frena por un disco lento o un repo enorme.
package repoinfo

import (
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
)

// Info es lo que ve la interfaz. Sin repo (carpeta sin git, o todavía no se sabe), Root queda vacío.
type Info struct {
	Root     string `json:"root,omitempty"`     // carpeta del repo principal (la del .git común)
	Name     string `json:"name,omitempty"`     // nombre del repo: la última parte de Root
	Branch   string `json:"branch,omitempty"`   // rama actual; vacía si HEAD está suelto
	Worktree bool   `json:"worktree,omitempty"` // la carpeta es un worktree, no el repo principal
}

const (
	vigencia   = 20 * time.Second // las ramas cambian poco: alcanza con mirar cada tanto
	timeoutGit = 5 * time.Second
)

type entrada struct {
	info     Info
	visto    time.Time
	buscando bool
}

// Cache guarda la info por carpeta.
type Cache struct {
	mu    sync.Mutex
	datos map[string]*entrada
	leer  func(dir string) Info // para las pruebas
	ahora func() time.Time
	// alCambiar se llama cuando git dice algo distinto de lo que se sabía (otra rama, o la primera lectura): la interfaz
	// refresca con los eventos del servidor, y una sesión quieta no generaría ninguno.
	alCambiar func()
}

// New arma la caché; alCambiar puede ser nil.
func New(alCambiar func()) *Cache {
	return &Cache{datos: map[string]*entrada{}, leer: Leer, ahora: time.Now, alCambiar: alCambiar}
}

// Get devuelve lo último que se sabe de dir y, si falta o es viejo, lo pide de nuevo sin esperar. La primera vez devuelve
// Info vacía: el panel muestra la sesión sin agrupar hasta el próximo estado (un segundo después).
func (c *Cache) Get(dir string) Info {
	if dir == "" {
		return Info{}
	}
	c.mu.Lock()
	defer c.mu.Unlock()
	e := c.datos[dir]
	if e == nil {
		e = &entrada{}
		c.datos[dir] = e
	}
	if !e.buscando && c.ahora().Sub(e.visto) > vigencia {
		e.buscando = true
		go func() {
			i := c.leer(dir)
			c.mu.Lock()
			cambio := i != e.info
			e.info, e.visto, e.buscando = i, c.ahora(), false
			c.mu.Unlock()
			if cambio && c.alCambiar != nil {
				c.alCambiar()
			}
		}()
	}
	return e.info
}

// Leer pregunta a git, de una vez, por el .git común, la raíz de esta carpeta y la rama.
func Leer(dir string) Info {
	out, err := gitx.Run(dir, timeoutGit, nil, "rev-parse", "--path-format=absolute", "--git-common-dir", "--show-toplevel", "--abbrev-ref", "HEAD")
	if err != nil {
		return Info{}
	}
	l := strings.Split(strings.TrimSpace(string(out)), "\n")
	if len(l) < 3 {
		return Info{}
	}
	comun, raiz, rama := filepath.Clean(l[0]), filepath.Clean(l[1]), strings.TrimSpace(l[2])
	// El .git común es <repo>/.git en un repo normal. Un repo «bare» (sin carpeta de trabajo principal) no termina en .git:
	// ahí el repo es la carpeta bare misma.
	root := comun
	if filepath.Base(comun) == ".git" {
		root = filepath.Dir(comun)
	}
	if rama == "HEAD" {
		rama = ""
	}
	return Info{Root: root, Name: strings.TrimSuffix(filepath.Base(root), ".git"), Branch: rama, Worktree: raiz != root}
}
