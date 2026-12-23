package app

import (
	"bufio"
	"context"
	"encoding/base64"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/luchoespejo/claude-manager/internal/attach"
	"github.com/luchoespejo/claude-manager/internal/chat"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

// fakeClaude hace de claude en modo chat: guarda con qué se lo lanzó y deja leer lo que se le escribe.
type fakeClaude struct {
	mu    sync.Mutex
	opts  []chat.Options
	lines chan string
	out   []*io.PipeWriter
}

type fakeChatProc struct {
	in  *io.PipeWriter
	out *io.PipeReader
	ow  *io.PipeWriter
}

func (p *fakeChatProc) Stdin() io.WriteCloser { return p.in }
func (p *fakeChatProc) Stdout() io.Reader     { return p.out }
func (p *fakeChatProc) Wait() error           { return nil }
func (p *fakeChatProc) Kill()                 { p.ow.Close() }

func (f *fakeClaude) launch(_ context.Context, o chat.Options) (chat.Proc, error) {
	inR, inW := io.Pipe()
	outR, outW := io.Pipe()
	f.mu.Lock()
	f.opts = append(f.opts, o)
	f.out = append(f.out, outW)
	f.mu.Unlock()
	go func() {
		sc := bufio.NewScanner(inR)
		for sc.Scan() {
			f.lines <- sc.Text()
		}
		outW.Close() // stdin cerrado: claude termina
	}()
	return &fakeChatProc{in: inW, out: outR, ow: outW}, nil
}

const convID = "11111111-2222-3333-4444-555555555555"

func chatSession(t *testing.T) (*App, *Session, *fakeClaude) {
	a, _ := testApp(t)
	cfg, cwd := t.TempDir(), t.TempDir()
	base := filepath.Join(t.TempDir(), "profiles.json")
	os.WriteFile(base, []byte(`{"profiles":[{"name":"work","label":"W","configDir":"`+cfg+`","color":"#f80"}]}`), 0o600)
	t.Setenv("CPM3_PROFILES", base)
	tp := transcript.Path(cfg, cwd, convID)
	os.MkdirAll(filepath.Dir(tp), 0o700)
	os.WriteFile(tp, []byte(`{"type":"user","message":{"role":"user","content":"hola de la terminal"}}`+"\n"+
		`{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"text","text":"Hola."}]}}`+"\n"), 0o600)
	f := &fakeClaude{lines: make(chan string, 10)}
	a.chatLaunch = f.launch
	s := &Session{app: a, SessionInfo: SessionInfo{ID: "chat1", Workspace: a.State.board.First(), Name: "x", Profile: "work", Cwd: cwd,
		Kind: "claude", Mode: "chat", ClaudeSession: convID}}
	a.State.mu.Lock()
	a.State.sessions[s.ID] = s
	a.State.mu.Unlock()
	if err := s.start(); err != nil { // en modo chat solo abre el shell: claude no se escribe en la terminal
		t.Fatal(err)
	}
	t.Cleanup(func() {
		s.closeChat()
		s.term.Kill()
		time.Sleep(200 * time.Millisecond) // al cerrarse, el chat guarda el estado desde otra goroutine: que termine antes de borrar la carpeta
	})
	return a, s, f
}

func TestChatMuestraElHistorialSinArrancarClaude(t *testing.T) {
	a, s, f := chatSession(t)
	rec := httptest.NewRecorder()
	req := httptest.NewRequest("GET", "/api/sessions/chat1/convo", nil)
	req.SetPathValue("id", s.ID)
	a.apiConvo(rec, req)
	var out struct {
		Eventos []chat.Event `json:"eventos"`
		Viva    bool         `json:"viva"`
	}
	json.Unmarshal(rec.Body.Bytes(), &out)
	if len(out.Eventos) != 2 || out.Eventos[0].Kind != "prompt" || out.Viva {
		t.Fatalf("debía traer lo hablado en la terminal, sin claude vivo: %s", rec.Body)
	}
	if len(f.opts) != 0 {
		t.Fatal("mirar el chat no debía lanzar claude")
	}
}

func TestChatMandaYRetomaLaConversacion(t *testing.T) {
	_, s, f := chatSession(t)
	s.sendText("seguí", false) // lo que manda el celular u otra sesión va al chat, no a la terminal
	select {
	case ln := <-f.lines:
		if !strings.Contains(ln, `"seguí"`) || !strings.Contains(ln, `"type":"user"`) {
			t.Fatalf("a claude le llega el mensaje: %s", ln)
		}
	case <-time.After(3 * time.Second):
		t.Fatal("no se lanzó el chat")
	}
	o := f.opts[0]
	if !slices.Contains(o.Args, "-p") || !slices.Contains(o.Args, "stream-json") || o.Args[slices.Index(o.Args, "--resume")+1] != convID {
		t.Fatalf("debía retomar la conversación en stream-json: %v", o.Args)
	}
	if !slices.ContainsFunc(o.Env, func(e string) bool { return e == "CPM_SESSION=chat1" }) || o.Dir != s.Cwd {
		t.Fatalf("con el entorno de la sesión (para los hooks) y en su carpeta: %v %s", o.Env, o.Dir)
	}
	evs := s.liveChat().Events()
	if len(evs) != 3 || evs[2].Kind != "prompt" || evs[2].Seq != 3 {
		t.Fatalf("lo nuevo sigue la numeración del historial: %+v", evs)
	}
}

func TestPasarALaTerminalCierraElChat(t *testing.T) {
	a, s, f := chatSession(t)
	if err := a.chatSend(s, "hola"); err != nil {
		t.Fatal(err)
	}
	<-f.lines
	c := s.liveChat()
	f.out[0].Write([]byte(`{"type":"result","session_id":"` + convID + `"}` + "\n")) // termina el turno
	for i := 0; i < 50 && c.Working(); i++ {
		time.Sleep(20 * time.Millisecond)
	}
	rec := httptest.NewRecorder()
	req := httptest.NewRequest("POST", "/api/sessions/chat1/mode", strings.NewReader(`{"mode":"terminal"}`))
	req.SetPathValue("id", s.ID)
	a.apiSessionMode(rec, req)
	if rec.Code != http.StatusOK || s.inChat() {
		t.Fatalf("debía pasar a la terminal: %d %s", rec.Code, rec.Body)
	}
	select {
	case <-c.Done():
	case <-time.After(3 * time.Second):
		t.Fatal("el claude del chat debía cerrarse: dos sobre la misma conversación la pisan")
	}
	if err := a.chatSend(s, "x"); err != errNotChat {
		t.Fatalf("en la terminal el chat no manda: %v", err)
	}
}

func TestNoSeCambiaDeModoConElTurnoAbierto(t *testing.T) {
	a, s, f := chatSession(t)
	a.chatSend(s, "hacé algo largo")
	<-f.lines
	rec := httptest.NewRecorder()
	req := httptest.NewRequest("POST", "/api/sessions/chat1/mode", strings.NewReader(`{"mode":"terminal"}`))
	req.SetPathValue("id", s.ID)
	a.apiSessionMode(rec, req)
	if rec.Code != http.StatusConflict || !s.inChat() {
		t.Fatalf("con claude trabajando no se cambia: %d", rec.Code)
	}
}

// chipSettings llama al endpoint de los chips del chat.
func chipSettings(a *App, s *Session, body string) *httptest.ResponseRecorder {
	rec := httptest.NewRecorder()
	req := httptest.NewRequest("POST", "/api/sessions/chat1/convo/settings", strings.NewReader(body))
	req.SetPathValue("id", s.ID)
	a.apiConvoSettings(rec, req)
	return rec
}

// endTurn hace que el claude falso cierre el turno en curso.
func endTurn(t *testing.T, f *fakeClaude, c *chat.Session) {
	t.Helper()
	f.out[len(f.out)-1].Write([]byte(`{"type":"result","session_id":"` + convID + `"}` + "\n"))
	for i := 0; i < 50 && c.Working(); i++ {
		time.Sleep(20 * time.Millisecond)
	}
}

func TestChatCambiaElModeloEnCaliente(t *testing.T) {
	a, s, f := chatSession(t)
	a.chatSend(s, "hola")
	<-f.lines
	c := s.liveChat()
	if rec := chipSettings(a, s, `{"model":"opus"}`); rec.Code != http.StatusConflict {
		t.Fatalf("con el turno abierto no se cambia: %d", rec.Code)
	}
	endTurn(t, f, c)
	if rec := chipSettings(a, s, `{"model":"opus"}`); rec.Code != http.StatusOK {
		t.Fatalf("debía cambiarlo: %d %s", rec.Code, rec.Body)
	}
	select {
	case ln := <-f.lines:
		if !strings.Contains(ln, `"set_model"`) || !strings.Contains(ln, `"opus"`) {
			t.Fatalf("a claude le llega set_model: %s", ln)
		}
	case <-time.After(3 * time.Second):
		t.Fatal("no se mandó set_model")
	}
	if s.liveChat() != c || s.Model != "opus" {
		t.Fatal("el modelo se cambia sin cortar a claude y queda guardado en la sesión")
	}
	if rec := chipSettings(a, s, `{"model":"rm -rf"}`); rec.Code != http.StatusBadRequest {
		t.Fatalf("un modelo inválido se rechaza: %d", rec.Code)
	}
}

func TestChatCambiarElEsfuerzoReiniciaClaude(t *testing.T) {
	a, s, f := chatSession(t)
	a.chatSend(s, "hola")
	<-f.lines
	c := s.liveChat()
	endTurn(t, f, c)
	if rec := chipSettings(a, s, `{"effort":"high"}`); rec.Code != http.StatusOK || s.Effort != "high" {
		t.Fatalf("debía guardarlo: %d %s", rec.Code, rec.Body)
	}
	select {
	case <-c.Done():
	case <-time.After(3 * time.Second):
		t.Fatal("el esfuerzo no se cambia en caliente: claude se cierra")
	}
	a.chatSend(s, "seguí")
	<-f.lines
	if o := f.opts[1].Args; o[slices.Index(o, "--effort")+1] != "high" {
		t.Fatalf("el próximo claude arranca con el esfuerzo nuevo: %v", o)
	}
}

func TestChatSinUsoSeCierraSolo(t *testing.T) {
	old := chatIdleMax
	chatIdleMax = 100 * time.Millisecond
	t.Cleanup(func() { chatIdleMax = old })
	a, s, f := chatSession(t)
	a.chatSend(s, "algo largo")
	<-f.lines
	c := s.liveChat()
	time.Sleep(300 * time.Millisecond)
	if s.liveChat() != c {
		t.Fatal("un turno abierto nunca se corta por inactividad")
	}
	endTurn(t, f, c)
	select {
	case <-c.Done():
	case <-time.After(3 * time.Second):
		t.Fatal("sin uso, el chat debía cerrarse")
	}
	if s.liveChat() != nil || !s.inChat() {
		t.Fatal("se cierra el proceso, la sesión sigue en modo chat")
	}
}

func TestSesionNuevaArrancaEnElChat(t *testing.T) {
	a, s, f := chatSession(t) // trae la cuenta y el lanzador falso
	v, code, err := a.createSession(createIn{Profile: "work", Cwd: s.Cwd, Kind: "claude", Mode: "chat", First: "arrancá por acá"})
	if err != nil {
		t.Fatal(code, err)
	}
	n := a.State.session(v.ID)
	t.Cleanup(func() { n.closeChat(); n.term.Kill(); time.Sleep(200 * time.Millisecond) })
	if !n.inChat() {
		t.Fatal("debía nacer en modo chat")
	}
	select {
	case ln := <-f.lines:
		if !strings.Contains(ln, "arrancá por acá") {
			t.Fatalf("el primer mensaje va al chat: %s", ln)
		}
	case <-time.After(3 * time.Second):
		t.Fatal("el primer mensaje no salió por el chat")
	}
	if _, _, err := a.createSession(createIn{Profile: "work", Cwd: s.Cwd, Kind: "shell", Mode: "chat"}); err == nil {
		t.Fatal("una terminal suelta no tiene modo chat")
	}
}

func TestChatCambiaElModoDePermisosAunTrabajando(t *testing.T) {
	a, s, f := chatSession(t)
	a.chatSend(s, "hacé algo largo")
	<-f.lines
	// claude contesta el control_request: el endpoint espera esa respuesta.
	go func() {
		ln := <-f.lines
		var req struct {
			ID      string `json:"request_id"`
			Request struct {
				Subtype, Mode string
			} `json:"request"`
		}
		json.Unmarshal([]byte(ln), &req)
		if req.Request.Subtype != "set_permission_mode" || req.Request.Mode != "acceptEdits" {
			t.Errorf("a claude le llega set_permission_mode: %s", ln)
		}
		f.out[0].Write([]byte(`{"type":"control_response","response":{"subtype":"success","request_id":"` + req.ID + `"}}` + "\n"))
	}()
	if rec := chipSettings(a, s, `{"permMode":"acceptEdits"}`); rec.Code != http.StatusOK || s.PermMode != "acceptEdits" {
		t.Fatalf("con el turno abierto el modo de permisos sí se cambia: %d %s", rec.Code, rec.Body)
	}
	// Si claude lo rechaza, no se guarda.
	go func() {
		ln := <-f.lines
		var req struct {
			ID string `json:"request_id"`
		}
		json.Unmarshal([]byte(ln), &req)
		f.out[0].Write([]byte(`{"type":"control_response","response":{"subtype":"error","request_id":"` + req.ID + `","error":"no disponible"}}` + "\n"))
	}()
	if rec := chipSettings(a, s, `{"permMode":"auto"}`); rec.Code != http.StatusBadGateway || s.PermMode != "acceptEdits" {
		t.Fatalf("rechazado por claude no se guarda: %d %s", rec.Code, s.PermMode)
	}
	if rec := chipSettings(a, s, `{"permMode":"plan"}`); rec.Code != http.StatusBadRequest {
		t.Fatalf("plan no es un modo del menú: %d", rec.Code)
	}
}

func TestChatAccesoTotalEsElPermisoTotalDeLaSesion(t *testing.T) {
	a, s, _ := chatSession(t) // sin claude corriendo: se guarda y vale para el próximo arranque
	if rec := chipSettings(a, s, `{"permMode":"bypassPermissions"}`); rec.Code != http.StatusOK || !s.SkipPermissions {
		t.Fatalf("Acceso total prende el permiso total: %d", rec.Code)
	}
	if rec := chipSettings(a, s, `{"permMode":"default"}`); rec.Code != http.StatusOK || s.SkipPermissions || s.PermMode != "default" {
		t.Fatalf("volver a pedir aprobación lo apaga: %d %v %q", rec.Code, s.SkipPermissions, s.PermMode)
	}
}

func TestChatMandaImagenesDentroDelMensaje(t *testing.T) {
	a, s, f := chatSession(t)
	dir, _ := attach.Dir(a.Runtime)
	png := []byte("\x89PNG\r\n\x1a\nresto")
	os.WriteFile(filepath.Join(dir, "img-0a1b2c3d.png"), png, 0o600)
	send := func(body string) *httptest.ResponseRecorder {
		rec := httptest.NewRecorder()
		req := httptest.NewRequest("POST", "/api/sessions/chat1/convo/send", strings.NewReader(body))
		req.SetPathValue("id", s.ID)
		a.apiConvoSend(rec, req)
		return rec
	}
	if rec := send(`{"text":"","images":["../../token"]}`); rec.Code != http.StatusBadRequest {
		t.Fatalf("un nombre que sale de la carpeta se rechaza: %d", rec.Code)
	}
	if rec := send(`{"text":"mirá [Imagen #1]","images":["img-0a1b2c3d.png"]}`); rec.Code != http.StatusNoContent {
		t.Fatalf("debía mandarlo: %d %s", rec.Code, rec.Body)
	}
	ln := <-f.lines
	if !strings.Contains(ln, `"type":"image"`) || !strings.Contains(ln, `"media_type":"image/png"`) || !strings.Contains(ln, base64.StdEncoding.EncodeToString(png)) || !strings.Contains(ln, "mirá [Imagen #1]") {
		t.Fatalf("la imagen va adentro del mensaje, en base64: %s", ln)
	}
	evs := s.liveChat().Events()
	if last := string(evs[len(evs)-1].Data); !strings.Contains(last, `"imagenes":["img-0a1b2c3d.png"]`) {
		t.Fatalf("el prompt lleva el nombre para la miniatura: %s", last)
	}
}

func TestElModoDeLosHooksQuedaEnLaSesion(t *testing.T) {
	_, s, _ := chatSession(t)
	for _, c := range []struct {
		modo    string
		cambia  bool
		guarda  string
		permiso bool
	}{
		{"acceptEdits", true, "acceptEdits", false},
		{"", false, "acceptEdits", false}, // evento sin el campo: no toca nada
		{"plan", false, "acceptEdits", false},
		{"bypassPermissions", true, "bypassPermissions", true},
		{"default", true, "default", false}, // elegido a mano: se guarda, no vuelve al automático
	} {
		if got := s.notePermMode(c.modo); got != c.cambia || s.PermMode != c.guarda || s.SkipPermissions != c.permiso {
			t.Fatalf("%q: cambió=%v modo=%q total=%v", c.modo, got, s.PermMode, s.SkipPermissions)
		}
	}
}

func TestChatDesgloseDelContexto(t *testing.T) {
	a, s, f := chatSession(t)
	get := func() *httptest.ResponseRecorder {
		rec := httptest.NewRecorder()
		req := httptest.NewRequest("GET", "/api/sessions/chat1/convo/context", nil)
		req.SetPathValue("id", s.ID)
		a.apiConvoContext(rec, req)
		return rec
	}
	if rec := get(); rec.Code != http.StatusConflict {
		t.Fatalf("sin claude corriendo no se arranca uno para mirar: %d", rec.Code)
	}
	a.chatSend(s, "hola")
	<-f.lines
	go func() {
		ln := <-f.lines
		var req struct {
			ID string `json:"request_id"`
		}
		json.Unmarshal([]byte(ln), &req)
		if !strings.Contains(ln, "get_context_usage") {
			t.Errorf("pide get_context_usage: %s", ln)
		}
		f.out[0].Write([]byte(`{"type":"control_response","response":{"subtype":"success","request_id":"` + req.ID + `","response":{"categories":[{"name":"Messages","tokens":120,"kind":"used","color":"x"}],"totalTokens":120,"maxTokens":1000,"percentage":12,"gridRows":[[1]]}}}` + "\n"))
	}()
	rec := get()
	if rec.Code != http.StatusOK || !strings.Contains(rec.Body.String(), `"name":"Messages"`) || !strings.Contains(rec.Body.String(), `"maxTokens":1000`) || strings.Contains(rec.Body.String(), "gridRows") {
		t.Fatalf("pasa las categorías y el total, sin la grilla: %d %s", rec.Code, rec.Body)
	}
}

func TestChatComandosDeBarra(t *testing.T) {
	a, s, f := chatSession(t)
	get := func() *httptest.ResponseRecorder {
		rec := httptest.NewRecorder()
		req := httptest.NewRequest("GET", "/api/sessions/chat1/convo/commands", nil)
		req.SetPathValue("id", s.ID)
		a.apiConvoCommands(rec, req)
		return rec
	}
	if rec := get(); rec.Code != http.StatusConflict {
		t.Fatalf("sin claude corriendo no se arranca uno para mirar: %d", rec.Code)
	}
	a.chatSend(s, "hola")
	<-f.lines
	go func() {
		ln := <-f.lines
		var req struct {
			ID string `json:"request_id"`
		}
		json.Unmarshal([]byte(ln), &req)
		if !strings.Contains(ln, `"initialize"`) {
			t.Errorf("pide initialize: %s", ln)
		}
		f.out[0].Write([]byte(`{"type":"control_response","response":{"subtype":"success","request_id":"` + req.ID + `","response":{"commands":[{"name":"review","description":"Revisa la rama (project)","argumentHint":"[rama]","descriptionEnding":" (project)"}],"models":[]}}}` + "\n"))
	}()
	rec := get()
	want := `[{"name":"review","description":"Revisa la rama","origin":"project","args":"[rama]"}]`
	if rec.Code != http.StatusOK || strings.TrimSpace(rec.Body.String()) != want {
		t.Fatalf("lista con el origen aparte: %d %s", rec.Code, rec.Body)
	}
}
