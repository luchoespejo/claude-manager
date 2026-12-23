package orch

import "github.com/luchoespejo/claude-manager/internal/model"

// Host es todo lo que el orquestador necesita del resto del servidor. Lo define el orquestador (quien lo usa) y lo
// implementa appHost: así se ve de un vistazo de qué depende, y el orquestador se puede probar con un host de mentira sin
// armar una App entera. Esta lista es el contrato del paquete.
type Host interface {
	Runtime() string // carpeta de datos del servidor: ahí van los worktrees y los archivos de cada worker
	Port() int       // puerto local donde claude encuentra el servidor MCP
	Secret() string  // base de las claves derivadas de cada orquestador y worker
	Changed()        // avisa a las ventanas que el estado cambió

	Session(id string) (HostSession, bool)
	Profile(name string) (model.Profile, error)
	SessionEnv(p model.Profile) []string
	FiveHourPct(profile string) (float64, bool) // uso de la ventana de 5 h de una cuenta; false si no hay dato

	GlobalWorkers() int
	Role(name string) (model.Role, bool)
	Roles() []model.Role
	RulesFor(r model.Role) string
}

// HostSession es lo que el orquestador sabe de la sesión que lo lanzó: dónde trabaja, con qué cuenta y con qué límites.
type HostSession struct {
	Cwd, Profile string
	Config       *Config
}
