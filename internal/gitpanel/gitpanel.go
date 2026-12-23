// Package gitpanel interpreta la salida de git que muestra el panel (estado y grafo de commits). Solo texto de entrada y datos
// de salida: correr git es cosa de gitx y los handlers HTTP están en app.
package gitpanel

import (
	"strconv"
	"strings"
)

// File es una entrada de `git status`.
type File struct {
	Path string `json:"path"`
	X    string `json:"x"` // estado en el stage
	Y    string `json:"y"` // estado en la carpeta
	Orig string `json:"orig,omitempty"`
	Kind string `json:"kind"` // change | rename | conflict | untracked
}

// Status es el estado del repo según `git status --porcelain=v2 --branch -z`.
type Status struct {
	Branch   string
	Detached bool
	Upstream string
	HasAB    bool // git informó adelanto/atraso respecto del remoto
	Ahead    int  // commits para subir
	Behind   int  // commits para bajar
	Files    []File
}

// ParseStatus lee la salida de `git status --porcelain=v2 --branch -z --untracked-files=all`.
func ParseStatus(out []byte) Status {
	st := Status{Files: []File{}}
	parts := strings.Split(string(out), "\x00")
	for i := 0; i < len(parts); i++ {
		p := parts[i]
		switch {
		case strings.HasPrefix(p, "# branch.head "):
			st.Branch = p[len("# branch.head "):]
			st.Detached = st.Branch == "(detached)"
		case strings.HasPrefix(p, "# branch.upstream "):
			st.Upstream = p[len("# branch.upstream "):]
		case strings.HasPrefix(p, "# branch.ab "):
			// "# branch.ab +2 -1": 2 commits para subir, 1 para bajar.
			f := strings.Fields(p)
			if len(f) == 4 {
				st.HasAB = true
				st.Ahead, _ = strconv.Atoi(strings.TrimPrefix(f[2], "+"))
				st.Behind, _ = strconv.Atoi(strings.TrimPrefix(f[3], "-"))
			}
		case strings.HasPrefix(p, "1 "):
			f := strings.SplitN(p, " ", 9)
			if len(f) == 9 {
				st.Files = append(st.Files, File{Path: f[8], X: f[1][:1], Y: f[1][1:], Kind: "change"})
			}
		case strings.HasPrefix(p, "2 "):
			// Renombre: la ruta vieja viene en la entrada siguiente.
			f := strings.SplitN(p, " ", 10)
			if len(f) == 10 {
				gf := File{Path: f[9], X: f[1][:1], Y: f[1][1:], Kind: "rename"}
				if i+1 < len(parts) {
					gf.Orig = parts[i+1]
					i++
				}
				st.Files = append(st.Files, gf)
			}
		case strings.HasPrefix(p, "u "):
			f := strings.SplitN(p, " ", 11)
			if len(f) == 11 {
				st.Files = append(st.Files, File{Path: f[10], X: f[1][:1], Y: f[1][1:], Kind: "conflict"})
			}
		case strings.HasPrefix(p, "? "):
			st.Files = append(st.Files, File{Path: p[2:], X: "?", Y: "?", Kind: "untracked"})
		}
	}
	return st
}

// LogFormat es el formato de `git log` que lee ParseLog.
const LogFormat = "--pretty=format:%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s%x1e"

// Commit es un nodo del grafo: sus padres permiten dibujar las líneas.
type Commit struct {
	Hash    string   `json:"hash"`
	Parents []string `json:"parents"`
	Author  string   `json:"author"`
	At      int64    `json:"at"`
	Refs    string   `json:"refs"`
	Subject string   `json:"subject"`
}

// ParseLog lee la salida de `git log` con LogFormat. Los registros mal formados se saltean.
func ParseLog(out []byte) []Commit {
	commits := []Commit{}
	for _, rec := range strings.Split(string(out), "\x1e") {
		f := strings.Split(strings.TrimLeft(rec, "\n"), "\x1f")
		if len(f) != 6 {
			continue
		}
		at, _ := strconv.ParseInt(f[3], 10, 64)
		commits = append(commits, Commit{Hash: f[0], Parents: strings.Fields(f[1]), Author: f[2], At: at, Refs: f[4], Subject: f[5]})
	}
	return commits
}
