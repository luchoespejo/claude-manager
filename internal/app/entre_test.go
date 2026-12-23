package app

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/orch"
)

// entreApp arma una app con dos sesiones de Claude (a y b) y una terminal común (sh). La de b es una tubería para ver lo que recibe.
func entreApp(t *testing.T) (*App, func() string) {
	t.Helper()
	app, _ := testApp(t)
	r, w, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	b := &Session{SessionInfo: SessionInfo{ID: "b", Name: "Destino", Kind: "claude"}, app: app}
	b.term.UseFile(w)
	sh := &Session{SessionInfo: SessionInfo{ID: "sh", Name: "Shell", Kind: "shell"}, app: app}
	sh.term.UseFile(w)
	app.State.mu.Lock()
	app.State.sessions["a"] = &Session{SessionInfo: SessionInfo{ID: "a", Name: "Origen", Kind: "claude"}, app: app}
	app.State.sessions["b"], app.State.sessions["sh"] = b, sh
	app.State.mu.Unlock()
	return app, func() string {
		w.Close()
		out, _ := io.ReadAll(r)
		return string(out)
	}
}

func llamar(t *testing.T, a *App, self, tool string, args map[string]any) (string, bool) {
	t.Helper()
	params, _ := json.Marshal(map[string]any{"name": tool, "arguments": args})
	resp := a.entreRPC(self, orch.RPCReq{ID: json.RawMessage("1"), Method: "tools/call", Params: params})
	res := resp["result"].(map[string]any)
	return res["content"].([]any)[0].(map[string]any)["text"].(string), res["isError"].(bool)
}

func TestEntreClavePorSesion(t *testing.T) {
	app, _ := entreApp(t)
	pedido := func(id, clave string) *http.Request {
		r := httptest.NewRequest("POST", "/mcp/s/"+id, nil)
		r.Header.Set("Authorization", "Bearer "+clave)
		return r
	}
	if !app.mcpAuthOK(pedido("a", app.entreTok("a"))) {
		t.Fatal("la clave de la sesión tiene que valer para su ruta")
	}
	if app.mcpAuthOK(pedido("b", app.entreTok("a"))) {
		t.Fatal("la clave de una sesión no vale para otra")
	}
	if app.mcpAuthOK(pedido("a", app.Token)) || app.mcpAuthOK(pedido("a", "")) || app.mcpAuthOK(pedido("", app.entreTok(""))) {
		t.Fatal("ni la clave de la app, ni vacía, ni sin id")
	}
	// La clave del orquestador no abre esta ruta.
	h := hmac.New(sha256.New, []byte(app.Token))
	h.Write([]byte("o:a"))
	if app.mcpAuthOK(pedido("a", hex.EncodeToString(h.Sum(nil)))) {
		t.Fatal("la clave del orquestador no vale acá")
	}
}

func TestEntreSesionesMarcaLaPropia(t *testing.T) {
	app, _ := entreApp(t)
	txt, isErr := llamar(t, app, "a", "sesiones", nil)
	if isErr {
		t.Fatal(txt)
	}
	var rows []map[string]any
	if err := json.Unmarshal([]byte(txt), &rows); err != nil || len(rows) != 3 {
		t.Fatalf("tres sesiones: %v %s", err, txt)
	}
	for _, r := range rows {
		if (r["id"] == "a") != (r["yo"] == true) {
			t.Fatalf("solo la propia lleva yo: %v", r)
		}
	}
}

func TestEntreEnviarLlegaMarcadoYRechazaLoQueNoCorresponde(t *testing.T) {
	app, leer := entreApp(t)
	for caso, args := range map[string]map[string]any{
		"a sí misma":         {"id": "a", "mensaje": "hola"},
		"terminal común":     {"id": "sh", "mensaje": "rm -rf ~"},
		"sesión inexistente": {"id": "zzz", "mensaje": "hola"},
		"mensaje vacío":      {"id": "b", "mensaje": "  "},
		"demasiado largo":    {"id": "b", "mensaje": strings.Repeat("x", entreMaxText+1)},
	} {
		if txt, isErr := llamar(t, app, "a", "enviar", args); !isErr {
			t.Errorf("%s: debía rechazarse, dio %q", caso, txt)
		}
	}
	if txt, isErr := llamar(t, app, "a", "enviar", map[string]any{"id": "b", "mensaje": "pasame el diff"}); isErr {
		t.Fatal(txt)
	}
	got := leer()
	if !strings.Contains(got, "«Origen»") || !strings.Contains(got, "no de la persona") || !strings.Contains(got, "pasame el diff") || !strings.HasSuffix(got, "\r") {
		t.Fatalf("el mensaje tiene que llegar marcado, con el texto y Enter: %q", got)
	}
	if strings.Contains(got, "rm -rf") {
		t.Fatal("a la terminal común no se le escribe nada")
	}
}

func TestEntreLeerLimitaLineas(t *testing.T) {
	app, _ := entreApp(t)
	if txt, isErr := llamar(t, app, "a", "leer", map[string]any{"id": "nada"}); !isErr {
		t.Fatalf("una sesión inexistente es un error: %q", txt)
	}
	if _, isErr := llamar(t, app, "a", "leer", map[string]any{"id": "b", "lineas": float64(100000)}); isErr {
		t.Fatal("un pedido enorme se recorta, no falla")
	}
}

// Solo las dos herramientas que leen van sin preguntar: enviar pasa por el permiso de la persona.
func TestEntrePermisos(t *testing.T) {
	if strings.Join(entreAllowed, " ") != "mcp__sesiones__sesiones mcp__sesiones__leer" {
		t.Fatalf("permitidas: %v", entreAllowed)
	}
}

// Por la ruta completa (con el guard): con la clave de la sesión responde el MCP, sin clave o con la de otra da 401.
func TestEntreRutaConGuard(t *testing.T) {
	app, _ := entreApp(t)
	h := app.routes()
	llamada := func(clave string) *httptest.ResponseRecorder {
		r := httptest.NewRequest("POST", "/mcp/s/a", strings.NewReader(`{"jsonrpc":"2.0","id":1,"method":"tools/list"}`))
		r.Host = "127.0.0.1:18992"
		if clave != "" {
			r.Header.Set("Authorization", "Bearer "+clave)
		}
		w := httptest.NewRecorder()
		h.ServeHTTP(w, r)
		return w
	}
	if w := llamada(app.entreTok("a")); w.Code != 200 || !strings.Contains(w.Body.String(), `"enviar"`) {
		t.Fatalf("con su clave: %d %s", w.Code, w.Body.String())
	}
	if w := llamada(""); w.Code != 401 {
		t.Fatalf("sin clave: %d", w.Code)
	}
	if w := llamada(app.entreTok("b")); w.Code != 401 {
		t.Fatalf("con la clave de otra: %d", w.Code)
	}
}
