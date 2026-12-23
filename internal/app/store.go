package app

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"log"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"

	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/board"
	"github.com/luchoespejo/claude-manager/internal/orch"
)

// Workspace y Task viven en internal/board; los alias dejan intactos los nombres acá.
type (
	Workspace = board.Workspace
	Task      = board.Task
)

// Store es el estado de la app: el tablero (workspaces y tareas) y las sesiones. Se guarda en state.json dentro del
// runtime, así al reiniciar el servidor (o la PC) se reabren las sesiones con --resume. Un solo candado cubre las dos
// cosas porque se cambian juntas (borrar un workspace mueve o cierra sus sesiones).
type Store struct {
	app      *App
	path     string
	mu       sync.Mutex
	board    *board.Board
	sessions map[string]*Session
}

type stateFile struct {
	Workspaces []*Workspace   `json:"workspaces"`
	Sessions   []*SessionInfo `json:"sessions"`
	Tasks      []*Task        `json:"tasks"`
}

func openStore(a *App) *Store {
	return &Store{app: a, path: filepath.Join(a.Runtime, "state.json"),
		board: board.New(newID), sessions: map[string]*Session{}}
}

// restore relanza las sesiones guardadas. Una que no arranca (carpeta borrada, cuenta que ya no
// existe) queda en la lista como terminada, para que se vea y se pueda cerrar a mano.
func (st *Store) restore() {
	var f stateFile
	if b, err := os.ReadFile(st.path); err == nil {
		if err := json.Unmarshal(b, &f); err != nil {
			log.Printf("state.json inválido, arranco vacío: %v", err)
		}
	}
	st.mu.Lock()
	st.board.Load(f.Workspaces, f.Tasks)
	for _, info := range f.Sessions {
		if !st.board.Has(info.Workspace) {
			info.Workspace = st.board.First()
		}
		st.sessions[info.ID] = &Session{SessionInfo: *info, app: st.app, act: activity.Tracker{State: activity.Ended}}
	}
	list := make([]*Session, 0, len(st.sessions))
	for _, s := range st.sessions {
		list = append(list, s)
	}
	st.mu.Unlock()

	for _, s := range list {
		if err := s.start(); err != nil {
			log.Printf("no pude reabrir %s (%s): %v", s.ID, s.Cwd, err)
			s.setState("error", err.Error())
		}
	}
	st.save()
}

func (st *Store) save() {
	st.mu.Lock()
	f := stateFile{Workspaces: st.board.Workspaces(), Tasks: st.board.Tasks()}
	for _, s := range st.sessions {
		s.mu.Lock()
		info := s.SessionInfo
		s.mu.Unlock()
		f.Sessions = append(f.Sessions, &info)
	}
	st.mu.Unlock()
	sort.Slice(f.Workspaces, func(i, j int) bool { return f.Workspaces[i].Order < f.Workspaces[j].Order })
	sort.Slice(f.Sessions, func(i, j int) bool { return f.Sessions[i].Order < f.Sessions[j].Order })

	b, _ := json.MarshalIndent(f, "", "  ")
	// Escritura atómica: se escribe aparte y se renombra. Si se corta a la mitad, no queda un
	// state.json roto que haga perder todas las sesiones.
	tmp := st.path + ".tmp"
	if err := os.WriteFile(tmp, b, 0o600); err == nil {
		os.Rename(tmp, st.path)
	}
	st.app.Hub.Changed()
}

// bootID cambia en cada arranque del proceso: la interfaz lo compara para saber que el servidor se reinició.
var bootID = newID()

type StateView struct {
	Boot       string        `json:"boot"`
	Workspaces []*Workspace  `json:"workspaces"`
	Sessions   []SessionView `json:"sessions"`
	Tasks      []Task        `json:"tasks"`
	Jobs       []orch.Job    `json:"jobs"`
	Runs       []orch.Run    `json:"runs"`
	Version    Version       `json:"version"`
	OrchOff    string        `json:"orchOff,omitempty"` // motivo por el que no se pueden crear orquestadores acá
}

func (st *Store) view() StateView {
	st.mu.Lock()
	v := StateView{Boot: bootID, Sessions: []SessionView{}, Jobs: st.app.Orch.View(), Runs: st.app.Orch.RunsView(), OrchOff: orchOff, Version: buildVersion}
	v.Workspaces, v.Tasks = st.board.View()
	sessions := make([]*Session, 0, len(st.sessions))
	for _, s := range st.sessions {
		sessions = append(sessions, s)
	}
	st.mu.Unlock()
	for _, s := range sessions {
		v.Sessions = append(v.Sessions, s.view())
	}
	sort.Slice(v.Sessions, func(i, j int) bool { return v.Sessions[i].Order < v.Sessions[j].Order })
	marcarRepetidas(v.Sessions)
	return v
}

// marcarRepetidas le pone el id corto a las sesiones que comparten nombre dentro del mismo workspace.
func marcarRepetidas(ss []SessionView) {
	cuenta := map[string]int{}
	clave := func(s SessionView) string { return s.Workspace + "\x00" + strings.ToLower(strings.TrimSpace(s.Name)) }
	for _, s := range ss {
		cuenta[clave(s)]++
	}
	for i, s := range ss {
		if cuenta[clave(s)] > 1 {
			ss[i].Tag = shortID(s.ID)
		}
	}
}

func (st *Store) session(id string) *Session {
	st.mu.Lock()
	defer st.mu.Unlock()
	return st.sessions[id]
}

// liveByConversation devuelve la sesión viva de claude que ya tiene abierta esa conversación (nil si ninguna). Dos
// procesos sobre la misma conversación escriben el mismo archivo y las dos sesiones muestran lo mismo.
func (st *Store) liveByConversation(conv string) *Session {
	if conv == "" {
		return nil
	}
	st.mu.Lock()
	all := make([]*Session, 0, len(st.sessions))
	for _, s := range st.sessions {
		all = append(all, s)
	}
	st.mu.Unlock()
	for _, s := range all {
		v := s.view()
		if v.Kind == "claude" && v.ClaudeSession == conv && v.Alive {
			return s
		}
	}
	return nil
}

// nextOrderLocked es el orden que sigue: workspaces y sesiones comparten la misma numeración.
func (st *Store) nextOrderLocked() int {
	n := st.board.MaxOrder()
	for _, s := range st.sessions {
		if s.Order > n {
			n = s.Order
		}
	}
	return n + 1
}

func newID() string {
	b := make([]byte, 4)
	rand.Read(b)
	return hex.EncodeToString(b)
}
