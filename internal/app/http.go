package app

import (
	"encoding/json"
	"net/http"

	"github.com/coder/websocket"
	"github.com/luchoespejo/claude-manager/internal/remote"
)

func writeJSON(w http.ResponseWriter, v any) {
	w.Header().Set("Content-Type", "application/json")
	json.NewEncoder(w).Encode(v)
}

func httpErr(w http.ResponseWriter, err error, code int) {
	http.Error(w, err.Error(), code)
}

func readJSON(r *http.Request, v any) error {
	return json.NewDecoder(http.MaxBytesReader(nil, r.Body, 1<<20)).Decode(v)
}

// wsOptions arma las opciones del WebSocket. Lo que llega por el proxy de Tailscale ya pasó por
// guardRemote, que comparó el Origin con el nombre de la tailnet; la librería compara contra el Host
// que ve el servidor, que según cómo configure el proxy puede no ser el mismo.
func wsOptions(r *http.Request, noCompress bool) *websocket.AcceptOptions {
	o := &websocket.AcceptOptions{InsecureSkipVerify: remote.IsProxied(r)}
	if noCompress {
		o.CompressionMode = websocket.CompressionDisabled
	}
	return o
}
