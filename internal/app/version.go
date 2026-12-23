package app

import "runtime/debug"

// Version identifica el binario que está corriendo: el commit con el que se compiló, si tenía cambios sin commitear y cuándo
// fue ese commit. Go lo deja dentro del binario al compilar en un repositorio git, así que no hace falta pasar nada a mano ni
// acordarse de subir un número: sirve para saber, mirando la interfaz, si lo instalado trae lo último que se mergeó.
type Version struct {
	Commit   string `json:"commit"`             // corto; "dev" si el binario no trae datos de git (go run, tests)
	Modified bool   `json:"modified,omitempty"` // se compiló con cambios sin commitear
	Time     string `json:"time,omitempty"`     // fecha del commit, RFC 3339
}

var buildVersion = readVersion()

func readVersion() Version {
	info, ok := debug.ReadBuildInfo()
	if !ok {
		return Version{Commit: "dev"}
	}
	return versionFrom(info.Settings)
}

// versionFrom arma la versión desde los ajustes de compilación (vcs.revision, vcs.modified, vcs.time).
func versionFrom(settings []debug.BuildSetting) Version {
	v := Version{Commit: "dev"}
	for _, s := range settings {
		switch s.Key {
		case "vcs.revision":
			v.Commit = s.Value
			if len(v.Commit) > 7 {
				v.Commit = v.Commit[:7]
			}
		case "vcs.modified":
			v.Modified = s.Value == "true"
		case "vcs.time":
			v.Time = s.Value
		}
	}
	return v
}
