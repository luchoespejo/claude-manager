package app

import (
	"context"
	"errors"
	"fmt"
	"log"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"regexp"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/remoto"
	"github.com/luchoespejo/claude-manager/internal/window"
)

// Trabajar en otra PC: abre una ventana con la interfaz completa del Claude Manager de otra máquina, por un túnel SSH (ver
// internal/remoto). Es de esta PC y nada más: no está en la lista de rutas permitidas del acceso remoto, así que desde el
// celular o desde otra PC vinculada esas rutas dan 403. Abrir una conexión lanza `ssh` con lo que haya guardado, algo que un
// dispositivo remoto no puede decidir.

// remotosDir es la carpeta de configuración propia de la app (la misma de profiles.json): ahí va la lista de PCs y el perfil de
// navegador de cada ventana remota.
func remotosDir() string {
	d, err := os.UserConfigDir()
	if err != nil {
		return ""
	}
	return filepath.Join(d, "claude-manager")
}

func (a *App) remotos() *remoto.Store { return remoto.NewStore(remotosDir()) }

var slugRe = regexp.MustCompile(`[^a-z0-9]+`)

// remotoPerfil es la carpeta del perfil de navegador de la ventana de esa PC: uno por PC, así no se mezclan cookies ni sesiones.
func remotoPerfil(name string) string {
	return filepath.Join(remotosDir(), "remoto-"+strings.Trim(slugRe.ReplaceAllString(strings.ToLower(name), "-"), "-"))
}

// openRemoto conecta con la PC y abre su ventana; vuelve cuando se cierra la ventana o se cae el túnel. connected, si no es nil,
// se llama apenas la conexión quedó lista (para avisar «ya abrió» antes de que termine todo).
func openRemoto(ctx context.Context, pc remoto.PC, connected func()) error {
	conn, err := remoto.Connect(ctx, pc)
	if err != nil {
		return err
	}
	defer conn.Close()
	if connected != nil {
		connected()
	}
	closed := make(chan error, 1)
	go func() { closed <- window.OpenSeparate(remotoPerfil(pc.Name), conn.URL, window.Class+"-remoto") }()
	select {
	case err := <-closed:
		return err
	case <-conn.Done:
		return errors.New("se cayó el túnel SSH")
	case <-ctx.Done():
		return nil
	}
}

// openRemotoNativa es openRemoto con la ventana nativa, que arma ella misma el túnel.
func openRemotoNativa(_ context.Context, pc remoto.PC, connected func()) error {
	return window.OpenNativaRemota(pc.Name, connected)
}

// remotoCmd es `claude-manager -remoto <nombre>`: abre la ventana de esa PC sin necesidad de tener un servidor local andando.
func remotoCmd(name string) int {
	pc, ok := remoto.NewStore(remotosDir()).Get(name)
	if !ok {
		fmt.Fprintf(os.Stderr, "no hay una PC llamada %q: agregala desde Claude Manager (Ajustes → Otras PCs) o en %s\n", name, filepath.Join(remotosDir(), "remotos.json"))
		return 1
	}
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	if err := openRemoto(ctx, pc, nil); err != nil {
		fmt.Fprintln(os.Stderr, err)
		return 1
	}
	return 0
}

func (a *App) apiRemotos(w http.ResponseWriter, r *http.Request) {
	list, err := a.remotos().List()
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	a.remotoMu.Lock()
	open := make([]string, 0, len(a.remotoOpen))
	for n := range a.remotoOpen {
		open = append(open, n)
	}
	a.remotoMu.Unlock()
	writeJSON(w, map[string]any{"pcs": list, "open": open})
}

func (a *App) apiPutRemotos(w http.ResponseWriter, r *http.Request) {
	var in []remoto.PC
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if err := a.remotos().Save(in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	a.apiRemotos(w, r)
}

// apiOpenRemoto conecta y abre la ventana. Contesta cuando la conexión quedó lista (o falló, con el motivo), no cuando se cierra la
// ventana: esa parte sigue en segundo plano. Una PC ya abierta no se abre dos veces.
// Lo que puede salir mal al abrir una PC, para que cada entrada (la API y la bandeja) lo muestre a su modo.
var (
	errRemotoDesconocido = errors.New("no hay ninguna PC con ese nombre")
	errRemotoAbierta     = errors.New("esa PC ya tiene una ventana abierta")
	errRemotoDemora      = errors.New("la conexión tardó demasiado")
)

// abrirRemoto arma el túnel a la PC y abre su ventana. Vuelve cuando la ventana está abierta o cuando falla; la ventana (y el
// túnel) siguen vivos después. Lo usan el botón de la interfaz (por la API) y el menú de la bandeja.
//
// open es con qué ventana: openRemoto u openRemotoNativa.
func (a *App) abrirRemoto(name string, open func(context.Context, remoto.PC, func()) error) error {
	pc, ok := a.remotos().Get(name)
	if !ok {
		return errRemotoDesconocido
	}
	a.remotoMu.Lock()
	if a.remotoOpen[name] {
		a.remotoMu.Unlock()
		return errRemotoAbierta
	}
	if a.remotoOpen == nil {
		a.remotoOpen = map[string]bool{}
	}
	a.remotoOpen[name] = true
	a.remotoMu.Unlock()

	// No cuelga de quien la pidió: la ventana tiene que seguir cuando este vuelve.
	ready, failed := make(chan struct{}), make(chan error, 1)
	go func() {
		err := open(context.Background(), pc, func() { close(ready) })
		a.remotoMu.Lock()
		delete(a.remotoOpen, name)
		a.remotoMu.Unlock()
		if err != nil {
			log.Printf("remoto %s: %v", name, err)
			select {
			case failed <- err:
			default:
			}
		}
	}()
	select {
	case <-ready:
		return nil
	case err := <-failed:
		return err
	case <-time.After(45 * time.Second):
		return errRemotoDemora
	}
}

// remotosAbiertos: los nombres de las PCs que tienen ventana abierta ahora.
func (a *App) remotosAbiertos() map[string]bool {
	a.remotoMu.Lock()
	defer a.remotoMu.Unlock()
	out := make(map[string]bool, len(a.remotoOpen))
	for n := range a.remotoOpen {
		out[n] = true
	}
	return out
}

func (a *App) apiOpenRemoto(w http.ResponseWriter, r *http.Request) {
	switch err := a.abrirRemoto(r.PathValue("name"), openRemoto); {
	case err == nil:
		w.WriteHeader(http.StatusNoContent)
	case errors.Is(err, errRemotoDesconocido):
		http.NotFound(w, r)
	case errors.Is(err, errRemotoAbierta):
		httpErr(w, err, http.StatusConflict)
	case errors.Is(err, errRemotoDemora):
		httpErr(w, err, http.StatusGatewayTimeout)
	default:
		httpErr(w, err, http.StatusBadGateway)
	}
}
