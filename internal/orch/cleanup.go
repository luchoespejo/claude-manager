package orch

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/gitx"
)

// cleanup borra el worktree y la rama del worker. Solo toca lo que creó esta app (dentro del runtime).
func (m *Service) cleanup(j Job) {
	if j.Worktree == "" || !strings.HasPrefix(j.Worktree, filepath.Join(m.host.Runtime(), "worktrees")+string(os.PathSeparator)) {
		return
	}
	removeWorktree(j.Repo, j.Worktree)
	if j.Branch != "" {
		gitx.Run(j.Repo, 30*time.Second, nil, "branch", "-D", j.Branch)
	}
	os.Remove(filepath.Join(m.host.Runtime(), "workers", j.ID+".mcp.json"))
	os.Remove(filepath.Join(m.host.Runtime(), "workers", j.ID+".settings.json"))
}

// Errores de DiscardJob: el handler HTTP los traduce a 404 y 409.
var (
	ErrJobNotFound = errors.New("worker inexistente")
	ErrJobBusy     = errors.New("el worker sigue trabajando: cancelalo primero")
	ErrJobMerged   = errors.New("este worker ya está integrado en el run: descartá o aplicá el run completo")
)

// DiscardJob descarta el trabajo de un worker que ya terminó: borra su worktree y su rama y lo marca como descartado. No
// toca los que siguen trabajando ni los que ya se integraron a un run (esos se descartan o aplican con el run entero).
func (m *Service) DiscardJob(id string) error {
	j, ok := m.Get(id)
	if !ok {
		return ErrJobNotFound
	}
	if j.Status == JobQueued || IsActive(j.Status) {
		return ErrJobBusy
	}
	if j.Integrated {
		return ErrJobMerged
	}
	m.cleanup(j)
	m.mutate(func() {
		jj := m.jobs[j.ID]
		jj.Discarded = true
		m.eventLocked(jj, "note", "descartado")
	})
	return nil
}

// removeWorktree borra un worktree. En Windows el borrado falla mientras un proceso (claude, node, el antivirus) tenga un
// archivo abierto, y suele soltarlo un instante después: se reintenta, y si la carpeta sigue ahí se borra a mano y se le pide a
// git que olvide el registro. En Linux el primer intento alcanza.
func removeWorktree(repo, dir string) {
	for i := 0; i < 6; i++ {
		gitx.Run(repo, 60*time.Second, nil, "worktree", "remove", "--force", dir)
		if _, err := os.Stat(dir); os.IsNotExist(err) {
			return
		}
		time.Sleep(500 * time.Millisecond)
	}
	os.RemoveAll(dir)
	gitx.Run(repo, 30*time.Second, nil, "worktree", "prune")
}
