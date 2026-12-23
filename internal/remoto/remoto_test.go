package remoto

import (
	"context"
	"net"
	"net/http"
	"net/http/httptest"
	"os/exec"
	"strings"
	"testing"
)

func TestNormalizeRechazaLoQueLlegaAlShell(t *testing.T) {
	ok := PC{Name: "Escritorio", SSH: "beto@escritorio", Runtime: "~/code/claude-manager-v3/.runtime-8790"}
	if p, err := ok.Normalize(); err != nil || p.Port != 8790 {
		t.Fatalf("válida, con el puerto por defecto: %+v %v", p, err)
	}
	malos := map[string]PC{
		"opción de ssh como destino": {Name: "x", SSH: "-oProxyCommand=algo", Runtime: "~/r"},
		"espacio en el destino":      {Name: "x", SSH: "beto@host -p 1", Runtime: "~/r"},
		"punto y coma en la carpeta": {Name: "x", SSH: "u@h", Runtime: "~/r; rm -rf ~"},
		"comillas en la carpeta":     {Name: "x", SSH: "u@h", Runtime: "~/r'x"},
		"sustitución en la carpeta":  {Name: "x", SSH: "u@h", Runtime: "$(id)/r"},
		"nombre vacío":               {Name: "", SSH: "u@h", Runtime: "~/r"},
		"puerto privilegiado":        {Name: "x", SSH: "u@h", Runtime: "~/r", Port: 80},
		"carpeta vacía":              {Name: "x", SSH: "u@h"},
		"barra en el nombre":         {Name: "a/b", SSH: "u@h", Runtime: "~/r"},
	}
	for caso, pc := range malos {
		if _, err := pc.Normalize(); err == nil {
			t.Errorf("%s: debía rechazarse", caso)
		}
	}
}

func TestStoreGuardaListaYRechazaRepetidos(t *testing.T) {
	s := NewStore(t.TempDir())
	if l, err := s.List(); err != nil || len(l) != 0 {
		t.Fatalf("sin archivo, lista vacía: %v %v", l, err)
	}
	a := PC{Name: "b", SSH: "u@h", Runtime: "~/r"}
	c := PC{Name: "a", SSH: "u@h2", Runtime: "~/r", Port: 9000}
	if err := s.Save([]PC{a, c}); err != nil {
		t.Fatal(err)
	}
	l, _ := s.List()
	if len(l) != 2 || l[0].Name != "a" || l[1].Port != 8790 {
		t.Fatalf("ordenadas por nombre y con el puerto completado: %+v", l)
	}
	if p, ok := s.Get("a"); !ok || p.Port != 9000 {
		t.Fatalf("Get: %+v %v", p, ok)
	}
	if err := s.Save([]PC{a, a}); err == nil {
		t.Fatal("nombres repetidos deben rechazarse")
	}
	if l, _ := s.List(); len(l) != 2 {
		t.Fatal("un guardado rechazado no pisa el anterior")
	}
}

func TestProxyReescribeHostYOrigin(t *testing.T) {
	var host, origin string
	back := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		host, origin = r.Host, r.Header.Get("Origin")
	}))
	defer back.Close()
	front := httptest.NewServer(Proxy(strings.TrimPrefix(back.URL, "http://"), 8790))
	defer front.Close()

	req, _ := http.NewRequest("POST", front.URL+"/api/x", nil)
	req.Header.Set("Origin", front.URL)
	if _, err := http.DefaultClient.Do(req); err != nil {
		t.Fatal(err)
	}
	if host != "127.0.0.1:8790" || origin != "http://127.0.0.1:8790" {
		t.Fatalf("el servidor remoto tiene que ver su propio host y origen: host=%q origin=%q", host, origin)
	}

	host, origin = "", ""
	if _, err := http.Get(front.URL + "/"); err != nil {
		t.Fatal(err)
	}
	if host != "127.0.0.1:8790" || origin != "" {
		t.Fatalf("sin Origin no se inventa uno: host=%q origin=%q", host, origin)
	}
}

func TestTokenLeeYValida(t *testing.T) {
	defer func(f func(context.Context, ...string) *exec.Cmd) { comando = f }(comando)
	var llamada []string
	comando = func(ctx context.Context, args ...string) *exec.Cmd {
		llamada = args
		return exec.Command("printf", "%s\n", "abcdefghijklmnopqrstuvwxyz0123")
	}
	pc := PC{Name: "x", SSH: "u@h", Runtime: "~/r", Port: 8790}
	tok, err := Token(context.Background(), pc)
	if err != nil || tok != "abcdefghijklmnopqrstuvwxyz0123" {
		t.Fatalf("token: %q %v", tok, err)
	}
	if llamada[0] != "--" || llamada[1] != "u@h" || llamada[2] != "cat -- ~/r/token" {
		t.Fatalf("el destino va después de `--` para que nunca sea una opción: %v", llamada)
	}

	comando = func(ctx context.Context, args ...string) *exec.Cmd { return exec.Command("printf", "corto") }
	if _, err := Token(context.Background(), pc); err == nil {
		t.Fatal("un token corto no sirve")
	}
	comando = func(ctx context.Context, args ...string) *exec.Cmd { return exec.Command("false") }
	if _, err := Token(context.Background(), pc); err == nil {
		t.Fatal("si ssh falla, se informa")
	}
}

func TestWaitDial(t *testing.T) {
	ln, _ := net.Listen("tcp", "127.0.0.1:0")
	defer ln.Close()
	if !waitDial(context.Background(), ln.Addr().String()) {
		t.Fatal("hay alguien escuchando")
	}
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	if waitDial(ctx, "127.0.0.1:1") {
		t.Fatal("con el contexto cancelado no espera")
	}
}
