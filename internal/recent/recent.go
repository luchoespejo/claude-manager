// Package recent responde "¿dónde usé claude?": las carpetas más recientes de todas las cuentas y con qué cuenta se usó cada
// una. Lee solo lo que Claude Code ya guarda en la carpeta de cada cuenta.
package recent

import (
	"encoding/json"
	"os"
	"path/filepath"
	"sort"

	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

// Folder es una carpeta donde se usó claude, con la cuenta y el momento del último uso.
type Folder struct {
	Path    string  `json:"path"`
	Name    string  `json:"name"`
	Profile string  `json:"profile"`
	Last    float64 `json:"last"`
}

func isDir(p string) bool {
	st, err := os.Stat(p)
	return err == nil && st.IsDir()
}

// knownDirs son las carpetas que la cuenta ya conoce (las de sus proyectos) y que todavía existen.
func knownDirs(p model.Profile) []string {
	b, err := os.ReadFile(filepath.Join(p.ConfigDir, ".claude.json"))
	if err != nil {
		return nil
	}
	var known struct {
		Projects map[string]json.RawMessage `json:"projects"`
	}
	if json.Unmarshal(b, &known) != nil {
		return nil
	}
	var dirs []string
	for path := range known.Projects {
		if isDir(path) {
			dirs = append(dirs, path)
		}
	}
	return dirs
}

// Chat es una conversación de cualquier cuenta y carpeta, con lo necesario para retomarla: la carpeta y la cuenta que la creó
// (el archivo vive en la carpeta de esa cuenta, así que solo ella puede retomarla).
type Chat struct {
	transcript.Chat
	Path    string `json:"path"`
	Name    string `json:"name"`
	Profile string `json:"profile"`
}

// Chats devuelve las conversaciones más recientes de todas las cuentas (o solo de la cuenta profile, si no está vacía),
// saltando offset y hasta limit. Primero ordena por fecha de archivo y recién después lee el título de las que devuelve:
// abrir cada conversación de todas las carpetas sería lo caro.
func Chats(ps []model.Profile, profile string, offset, limit int) []Chat {
	return ChatsIn(ps, profile, "", offset, limit)
}

// ChatsIn es Chats limitada a una carpeta (cwd, si no está vacía): para avisar, al elegirla en «Nueva sesión», que ya tiene
// conversaciones. Mira esa carpeta de cada cuenta aunque ninguna la tenga en su lista de proyectos conocidos.
func ChatsIn(ps []model.Profile, profile, cwd string, offset, limit int) []Chat {
	var all []Chat
	for _, p := range ps {
		if profile != "" && p.Name != profile {
			continue
		}
		dirs := knownDirs(p)
		if cwd != "" {
			dirs = []string{cwd}
		}
		for _, path := range dirs {
			for _, c := range transcript.Scan(p.ConfigDir, path) {
				all = append(all, Chat{Chat: c, Path: filepath.Clean(path), Name: filepath.Base(path), Profile: p.Name})
			}
		}
	}
	sort.Slice(all, func(i, j int) bool { return all[i].At > all[j].At })
	if offset >= len(all) {
		return []Chat{}
	}
	all = all[offset:]
	if len(all) > limit {
		all = all[:limit]
	}
	for i := range all {
		for _, p := range ps {
			if p.Name == all[i].Profile {
				all[i].Title = transcript.Title(p.ConfigDir, all[i].Path, all[i].ID)
			}
		}
	}
	return all
}

// Folders devuelve hasta limit carpetas, las más recientes primero, de los proyectos que cada cuenta ya conoce. Si una carpeta
// la usaron varias cuentas, queda la del uso más reciente.
func Folders(ps []model.Profile, limit int) []Folder {
	found := map[string]Folder{}
	for _, p := range ps {
		for _, path := range knownDirs(p) {
			last := transcript.LatestAt(transcript.ProjectDir(p.ConfigDir, path))
			if last == 0 {
				continue
			}
			key := filepath.Clean(path)
			if cur, ok := found[key]; !ok || last > cur.Last {
				found[key] = Folder{Path: key, Name: filepath.Base(path), Profile: p.Name, Last: last}
			}
		}
	}
	out := make([]Folder, 0, len(found))
	for _, f := range found {
		out = append(out, f)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Last > out[j].Last })
	if len(out) > limit {
		out = out[:limit]
	}
	return out
}

// SuggestProfile es la cuenta con la que se usó esa carpeta más recientemente ("" si ninguna).
func SuggestProfile(ps []model.Profile, cwd string) string {
	cwd = filepath.Clean(cwd)
	best, bestAt := "", 0.0
	for _, p := range ps {
		if at := transcript.LatestAt(transcript.ProjectDir(p.ConfigDir, cwd)); at > bestAt {
			best, bestAt = p.Name, at
		}
	}
	return best
}

// Trusted dice si Claude Code ya tiene aceptado el diálogo de confianza para esa carpeta o alguna de las de arriba, según lo
// que guarda en la carpeta de la cuenta. Lee solo ese dato de cada proyecto.
func Trusted(configDir, dir string) bool {
	b, err := os.ReadFile(filepath.Join(configDir, ".claude.json"))
	if err != nil {
		return false
	}
	var known struct {
		Projects map[string]struct {
			Trusted bool `json:"hasTrustDialogAccepted"`
		} `json:"projects"`
	}
	if json.Unmarshal(b, &known) != nil {
		return false
	}
	for d := filepath.Clean(dir); ; d = filepath.Dir(d) {
		// En Windows Claude puede guardar la ruta con barras comunes.
		if known.Projects[d].Trusted || known.Projects[filepath.ToSlash(d)].Trusted {
			return true
		}
		if filepath.Dir(d) == d {
			return false
		}
	}
}
