package app

import (
	"net/http"

	"github.com/luchoespejo/claude-manager/internal/remote"
)

// Handlers del acceso remoto que consultan o cambian los ajustes de la PC. La lógica del acceso (claves, sesiones, lista
// de rutas permitidas) vive en internal/remote.

// remoteCfg lee del ajuste la configuración del acceso remoto. Es lo único que remote.Guard necesita de los ajustes, y se
// la pasa app en cada pedido: así el paquete remote no conoce Settings.
func (a *App) remoteCfg() remote.Config {
	return a.Settings.Remote()
}

// apiRemote informa el estado del acceso remoto. No está en remoteAllowed: solo se ve desde la PC.
func (a *App) apiRemote(w http.ResponseWriter, r *http.Request) {
	ts := remote.TailscaleStatus(a.Port)
	cfg := a.remoteCfg()
	link := ""
	if ts.DNSName != "" {
		link = "https://" + ts.DNSName + "/login?k=" + a.Remote.Key()
	}
	writeJSON(w, map[string]any{"settings": cfg, "linkUrl": link, "tailscale": ts, "port": a.Port})
}

func (a *App) apiRemoteRotate(w http.ResponseWriter, r *http.Request) {
	a.Remote.Rotate()
	a.apiRemote(w, r)
}
