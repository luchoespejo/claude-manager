// Package commands lista los skills y comandos que una sesión de Claude puede invocar: los de la cuenta y los del proyecto.
package commands

import (
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

// Info es un skill o comando que se puede invocar desde el chat del celular.
type Info struct {
	Name string `json:"name"`
	Desc string `json:"desc"`
	Hint string `json:"hint,omitempty"`
	Kind string `json:"kind"`
}

var fmLine = regexp.MustCompile(`^(name|description|argument-hint):\s*(.*)$`)

// frontmatter: name / description / argument-hint de la cabecera `---` de un SKILL.md o de un comando.
func frontmatter(path string) map[string]string {
	b, err := os.ReadFile(path)
	if err != nil {
		return nil
	}
	head := string(b)
	if len(head) > 3000 {
		head = head[:3000]
	}
	if !strings.HasPrefix(head, "---") {
		return nil
	}
	parts := strings.SplitN(head, "---", 3)
	if len(parts) < 3 {
		return nil
	}
	meta := map[string]string{}
	for _, line := range strings.Split(parts[1], "\n") {
		if m := fmLine.FindStringSubmatch(strings.TrimSpace(line)); m != nil {
			meta[m[1]] = strings.Trim(strings.TrimSpace(m[2]), `"'`)
		}
	}
	return meta
}

// List: skills y comandos de una sesión, los de la cuenta y los del proyecto (.claude/ en la carpeta).
func List(configDir, cwd string) []Info {
	found := map[string]Info{
		"clear":   {Name: "clear", Desc: "Empezar una conversación nueva (borra el contexto)", Kind: "claude"},
		"compact": {Name: "compact", Desc: "Resumir la conversación para liberar contexto", Kind: "claude"},
	}
	for _, root := range []struct{ base, origin string }{{configDir, "cuenta"}, {filepath.Join(cwd, ".claude"), "proyecto"}} {
		if dirs, err := os.ReadDir(filepath.Join(root.base, "skills")); err == nil {
			for _, d := range dirs {
				f := filepath.Join(root.base, "skills", d.Name(), "SKILL.md")
				if st, err := os.Stat(f); err != nil || st.IsDir() {
					continue
				}
				meta := frontmatter(f)
				name := meta["name"]
				if name == "" {
					name = d.Name()
				}
				found[name] = Info{Name: name, Desc: meta["description"], Kind: "skill · " + root.origin}
			}
		}
		cmdRoot := filepath.Join(root.base, "commands")
		filepath.WalkDir(cmdRoot, func(path string, d fs.DirEntry, err error) error {
			if err != nil || d.IsDir() || !strings.HasSuffix(path, ".md") {
				return nil
			}
			rel, _ := filepath.Rel(cmdRoot, path)
			name := strings.ReplaceAll(strings.TrimSuffix(rel, ".md"), string(os.PathSeparator), ":")
			meta := frontmatter(path)
			found[name] = Info{Name: name, Desc: meta["description"], Hint: meta["argument-hint"], Kind: "comando · " + root.origin}
			return nil
		})
	}
	out := make([]Info, 0, len(found))
	for _, c := range found {
		out = append(out, c)
	}
	sort.Slice(out, func(i, j int) bool { return strings.ToLower(out[i].Name) < strings.ToLower(out[j].Name) })
	return out
}
