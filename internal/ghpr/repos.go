package ghpr

import (
	"encoding/json"
	"os"
	"slices"
	"strings"
	"time"
)

// Repos de un dueño para el selector del panel de PRs: con qué repos se puede armar «solo los tildados» u ocultar alguno
// que todavía no tiene PRs abiertos. Cambian poco: se guardan reposTTL por dueño.

const (
	reposTTL = 10 * time.Minute
	reposMax = 500
)

type RepoItem struct {
	Name   string `json:"name"`   // dueño/nombre
	Pushed string `json:"pushed"` // último push, para ordenar los activos arriba
}

type reposEntry struct {
	at   time.Time
	list []RepoItem
}

// Repos lista los repos no archivados de un dueño, los de push más reciente primero. refresh salta el caché.
func (s *Service) Repos(owner string, refresh bool) ([]RepoItem, error) {
	if !ValidOwner(owner) {
		return nil, ErrBadRepo
	}
	k := strings.ToLower(owner)
	s.mu.Lock()
	e, hit := s.repos[k]
	s.mu.Unlock()
	if hit && !refresh && time.Since(e.at) < reposTTL {
		return e.list, nil
	}
	raw, err := runGh(os.TempDir(), "repo", "list", owner, "--no-archived", "--limit", "500", "--json", "nameWithOwner,pushedAt")
	if err != nil {
		return nil, err
	}
	var rows []struct{ NameWithOwner, PushedAt string }
	if err := json.Unmarshal(raw, &rows); err != nil {
		return nil, err
	}
	list := make([]RepoItem, 0, len(rows))
	for _, r := range rows {
		if ValidRepo(r.NameWithOwner) && len(list) < reposMax {
			list = append(list, RepoItem{Name: r.NameWithOwner, Pushed: r.PushedAt})
		}
	}
	slices.SortStableFunc(list, func(a, b RepoItem) int { return strings.Compare(b.Pushed, a.Pushed) })
	s.mu.Lock()
	s.repos[k] = reposEntry{at: time.Now(), list: list}
	s.mu.Unlock()
	return list, nil
}
