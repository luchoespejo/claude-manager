package app

import (
	"net/http"
	"regexp"
	"runtime"
	"runtime/debug"
)

// Compilado es lo que muestra «Acerca de». La versión la pone Go al compilar dentro del repo (sale del tag), no hay que escribirla a mano.
type Compilado struct {
	Version string `json:"version"` // vacía si no es una versión publicada
	Commit  string `json:"commit"`
	Sistema string `json:"sistema"`
}

// published reconoce un tag nuestro (v0.3.0, v0.3.0-beta.1). Un commit cualquiera Go lo nombra v0.3.1-0.<fecha>-<commit>, y con cambios
// sin commitear le agrega +dirty: ninguno de los dos es una versión publicada.
var published = regexp.MustCompile(`^v\d+\.\d+\.\d+(-[a-z]+(\.\d+)?)?$`)

func compiled(info *debug.BuildInfo) Compilado {
	c := Compilado{Sistema: runtime.GOOS + "/" + runtime.GOARCH}
	if info == nil {
		return c
	}
	if published.MatchString(info.Main.Version) {
		c.Version = info.Main.Version
	}
	for _, s := range info.Settings {
		if s.Key == "vcs.revision" && len(s.Value) >= 7 {
			c.Commit = s.Value[:7]
		}
	}
	return c
}

func (a *App) apiAbout(w http.ResponseWriter, r *http.Request) {
	info, _ := debug.ReadBuildInfo()
	writeJSON(w, compiled(info))
}
