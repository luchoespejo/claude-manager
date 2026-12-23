package app

import (
	"github.com/luchoespejo/claude-manager/internal/orch"
)

// appHost es el orch.Host de verdad: traduce cada pedido a lo que ya tiene la App.
type appHost struct{ a *App }

func (h appHost) Runtime() string { return h.a.Runtime }
func (h appHost) Port() int       { return h.a.Port }
func (h appHost) Secret() string  { return h.a.Token }
func (h appHost) Changed()        { h.a.Hub.Changed() }

func (h appHost) Session(id string) (orch.HostSession, bool) {
	s := h.a.State.session(id)
	if s == nil {
		return orch.HostSession{}, false
	}
	return orch.HostSession{Cwd: s.Cwd, Profile: s.Profile, Config: s.Orchestrator}, true
}

func (h appHost) Profile(name string) (Profile, error) { return h.a.profile(name) }
func (h appHost) SessionEnv(p Profile) []string        { return h.a.sessionEnv(p, "") }

func (h appHost) FiveHourPct(profile string) (float64, bool) { return h.a.Usage.FiveHourPct(profile) }

func (h appHost) GlobalWorkers() int            { return h.a.Settings.GlobalWorkers() }
func (h appHost) Role(name string) (Role, bool) { return h.a.Settings.Role(name) }
func (h appHost) RulesFor(r Role) string        { return h.a.Settings.RulesFor(r) }

// Roles devuelve una copia: quien la recibe la recorre sin tener tomado el candado de los ajustes.
func (h appHost) Roles() []Role {
	return h.a.Settings.Roles()
}
