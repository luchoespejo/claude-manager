package remoto

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os/exec"
	"strings"
	"time"
)

// cliente son las opciones comunes del cliente SSH: sin preguntas (si hace falta una contraseña, falla en vez de colgarse sin
// terminal), con un límite al conectar y aceptando la huella de un host nuevo (y rechazando si cambia).
var cliente = []string{"-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "StrictHostKeyChecking=accept-new"}

// comando arma la llamada al cliente SSH. Es una variable para que las pruebas no necesiten un servidor.
var comando = func(ctx context.Context, args ...string) *exec.Cmd {
	return exec.CommandContext(ctx, "ssh", append(append([]string{}, cliente...), args...)...)
}

// Token lee el token de la otra PC por SSH. No se guarda: cada conexión lo vuelve a pedir.
func Token(ctx context.Context, pc PC) (string, error) {
	out, err := comando(ctx, "--", pc.SSH, "cat -- "+pc.Runtime+"/token").Output()
	if err != nil {
		return "", fmt.Errorf("no pude leer el token de %s por SSH (¿la clave está cargada y la carpeta %s es la correcta?): %w", pc.SSH, pc.Runtime, err)
	}
	tok := strings.TrimSpace(string(out))
	if len(tok) < 24 {
		return "", errors.New("el archivo token de la otra PC está vacío o es muy corto")
	}
	return tok, nil
}

// freePort pide al sistema un puerto libre de loopback.
func freePort() (int, error) {
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		return 0, err
	}
	defer ln.Close()
	return ln.Addr().(*net.TCPAddr).Port, nil
}

// waitDial espera a que algo escuche en addr o a que se cancele el contexto.
func waitDial(ctx context.Context, addr string) bool {
	for ctx.Err() == nil {
		if c, err := net.DialTimeout("tcp", addr, 300*time.Millisecond); err == nil {
			c.Close()
			return true
		}
		time.Sleep(150 * time.Millisecond)
	}
	return false
}

// Proxy es un proxy inverso hacia el túnel que reescribe Host y Origin como los espera el servidor de la otra PC. Ese servidor
// solo acepta Host 127.0.0.1:<su puerto> (corta el DNS rebinding) y el mismo Origin en los pedidos que cambian algo y en los
// WebSocket. El navegador, en cambio, entra por otra dirección y otro puerto: sin esta reescritura no habría forma de usar el
// puerto de la otra PC si acá ya hay un Claude Manager en el mismo.
func Proxy(tunnel string, remotePort int) http.Handler {
	target := &url.URL{Scheme: "http", Host: tunnel}
	host := fmt.Sprintf("127.0.0.1:%d", remotePort)
	return &httputil.ReverseProxy{
		Rewrite: func(r *httputil.ProxyRequest) {
			r.SetURL(target)
			r.Out.Host = host
			if r.In.Header.Get("Origin") != "" {
				r.Out.Header.Set("Origin", "http://"+host)
			}
		},
	}
}

// Conn es una conexión abierta: la dirección a la que apuntar la ventana y cómo cerrarla.
type Conn struct {
	URL  string          // con el token: entra una vez y el servidor lo cambia por una cookie
	Done <-chan struct{} // se cierra si el túnel se cae
	stop context.CancelFunc
	srv  *http.Server
}

// Close corta el túnel y el proxy.
func (c *Conn) Close() {
	c.stop()
	c.srv.Close()
}

// Connect abre el túnel hacia el servidor de la otra PC y deja un proxy local. El proxy escucha en 127.0.0.2 cuando se puede:
// así la cookie de esta ventana no se mezcla con la del Claude Manager local (las cookies son por host, no por puerto).
func Connect(ctx context.Context, pc PC) (*Conn, error) {
	tok, err := Token(ctx, pc)
	if err != nil {
		return nil, err
	}
	tp, err := freePort()
	if err != nil {
		return nil, err
	}
	tctx, stop := context.WithCancel(ctx)
	tunnel := comando(tctx, "-N", "-o", "ExitOnForwardFailure=yes", "-o", "ServerAliveInterval=30",
		"-L", fmt.Sprintf("127.0.0.1:%d:127.0.0.1:%d", tp, pc.Port), "--", pc.SSH)
	if err := tunnel.Start(); err != nil {
		stop()
		return nil, fmt.Errorf("no pude abrir el túnel: %w", err)
	}
	done := make(chan struct{})
	go func() { tunnel.Wait(); close(done) }()
	addr := fmt.Sprintf("127.0.0.1:%d", tp)
	dialCtx, cancel := context.WithTimeout(tctx, 15*time.Second)
	defer cancel()
	ready := make(chan bool, 1)
	go func() { ready <- waitDial(dialCtx, addr) }()
	select {
	case ok := <-ready:
		if !ok {
			stop()
			return nil, errors.New("el túnel no llegó a abrirse")
		}
	case <-done:
		stop()
		return nil, errors.New("el túnel se cerró al abrir (revisá usuario, host y que el servidor de la otra PC esté prendido)")
	}

	bind := "127.0.0.2"
	ln, err := net.Listen("tcp", bind+":0")
	if err != nil {
		bind = "127.0.0.1" // sin 127.0.0.2 (macOS): funciona igual, solo comparte cookies con el local
		if ln, err = net.Listen("tcp", bind+":0"); err != nil {
			stop()
			return nil, err
		}
	}
	srv := &http.Server{Handler: Proxy(addr, pc.Port), ReadHeaderTimeout: 10 * time.Second}
	go srv.Serve(ln)
	return &Conn{
		URL:  fmt.Sprintf("http://%s:%d/?k=%s", bind, ln.Addr().(*net.TCPAddr).Port, tok),
		Done: done, stop: stop, srv: srv,
	}, nil
}
