package app

import (
	"context"
	"encoding/json"
	"errors"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"

	"github.com/coder/websocket"
	"github.com/luchoespejo/claude-manager/internal/activity"
	"github.com/luchoespejo/claude-manager/internal/attach"
	"github.com/luchoespejo/claude-manager/internal/chat"
	"github.com/luchoespejo/claude-manager/internal/idioma"
	"github.com/luchoespejo/claude-manager/internal/launch"
	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

// Modo chat (como el de Orca): la misma conversación de claude, sin terminal, con una vista de mensajes. Una sesión está en un
// modo o en el otro, nunca en los dos: dos claude sobre la misma conversación la pisarían. Al cambiar, se corta el que la tiene
// y el otro la retoma con --resume. Los permisos y el estado siguen viniendo de los hooks, igual que en la terminal.
//
// Todas estas rutas son de la PC: no están en remoteAllowed. El celular sigue con su vista de chat (/ws/chat), que lee el
// transcript y manda con sendText, que en modo chat va a este claude.

func (a *App) registerChatRoutes(mux *http.ServeMux) {
	mux.HandleFunc("POST /api/sessions/{id}/mode", a.apiSessionMode)
	mux.HandleFunc("GET /api/sessions/{id}/convo", a.apiConvo)
	mux.HandleFunc("POST /api/sessions/{id}/convo/send", a.apiConvoSend)
	mux.HandleFunc("POST /api/sessions/{id}/convo/interrupt", a.apiConvoInterrupt)
	mux.HandleFunc("POST /api/sessions/{id}/convo/settings", a.apiConvoSettings)
	mux.HandleFunc("GET /api/sessions/{id}/pegado/{name}", a.apiPastedImage)
	mux.HandleFunc("GET /api/sessions/{id}/convo/context", a.apiConvoContext)
	mux.HandleFunc("GET /api/sessions/{id}/convo/commands", a.apiConvoCommands)
	mux.HandleFunc("GET /ws/convo/{id}", a.wsConvo)
}

// Códigos de cierre del WebSocket que entiende la isla (los mismos que en el IDE).
const (
	closeReload = 4000 // el «desde» pedido salió del buffer: pedir todo de nuevo
	closeLate   = 4001 // la pantalla se atrasó: reconectar desde el último seq
	closeEnded  = 4002 // claude terminó
)

var errNotChat = errors.New("la sesión no está en modo chat")

// chatIdleMax: un chat sin movimiento por este tiempo se cierra solo. claude ocupa cientos de MB aunque no haga nada, y volver
// no cuesta nada: el próximo mensaje lo arranca de nuevo con --resume. Un turno abierto (incluido uno esperando un permiso)
// nunca se corta. Es variable para los tests.
var chatIdleMax = 30 * time.Minute

// inChat dice si la sesión está en modo chat.
func (s *Session) inChat() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.Kind == "claude" && s.Mode == "chat"
}

// liveChat devuelve el claude del chat si está corriendo.
func (s *Session) liveChat() *chat.Session {
	s.mu.Lock()
	defer s.mu.Unlock()
	if c := s.chat; c != nil {
		select {
		case <-c.Done():
		default:
			return c
		}
	}
	return nil
}

// chatHistory es lo hablado antes, sacado del transcript de la conversación.
func (a *App) chatHistory(s *Session) []chat.Event {
	p, err := a.profile(s.Profile)
	s.mu.Lock()
	conv, cwd := s.ClaudeSession, s.Cwd
	s.mu.Unlock()
	if err != nil || conv == "" || !transcript.ValidChatID(conv) {
		return nil
	}
	evs, err := chat.History(transcript.Path(p.ConfigDir, cwd, conv), chat.MaxHistory)
	if err != nil {
		log.Printf("sesión %s: no pude leer el transcript: %v", s.ID, err)
	}
	return evs
}

// openChat arranca el claude del chat (o devuelve el que ya corre), retomando la conversación de la sesión.
func (a *App) openChat(s *Session) (*chat.Session, error) {
	if !s.inChat() {
		return nil, errNotChat
	}
	if c := s.liveChat(); c != nil {
		return c, nil
	}
	p, err := a.profile(s.Profile)
	if err != nil {
		return nil, err
	}
	sp, err := s.claudeSpec(p)
	if err != nil {
		return nil, err
	}
	s.mu.Lock()
	runtime := s.Runtime
	s.mu.Unlock()
	o := chat.Options{Dir: s.Cwd, Args: launch.ChatArgs(sp), Env: append(a.sessionEnv(p, s.ID), launch.RuntimeEnv("claude", runtime)...)}
	launcher := a.chatLaunch
	if launcher == nil {
		launcher = chat.LaunchClaude
	}
	// El historial se lee antes de lanzar: claude --resume vuelve a escribir en el mismo transcript.
	prev := a.chatHistory(s)
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.chat != nil { // otro pedido lo arrancó mientras tanto
		select {
		case <-s.chat.Done():
		default:
			return s.chat, nil
		}
	}
	c, err := chat.Start(context.Background(), launcher, o, prev, a.Hub.Changed)
	if err != nil {
		return nil, err
	}
	s.chat = c
	s.act.Set(activity.Idle, "en el chat")
	go func() {
		<-c.Done()
		s.mu.Lock()
		if id := c.ClaudeID(); id != "" && transcript.ValidChatID(id) {
			s.ClaudeSession = id
		}
		if err := c.Err(); err != nil && s.chat == c {
			s.act.Set(activity.Idle, "el chat se cerró: "+err.Error())
		}
		s.mu.Unlock()
		a.State.save()
		a.Hub.Changed()
	}()
	go s.closeWhenIdle(c)
	return c, nil
}

// closeWhenIdle cierra el chat c cuando pasa chatIdleMax sin movimiento y sin un turno abierto.
func (s *Session) closeWhenIdle(c *chat.Session) {
	t := time.NewTicker(max(chatIdleMax/10, 10*time.Millisecond))
	defer t.Stop()
	for {
		select {
		case <-c.Done():
			return
		case <-t.C:
			if c.Working() || c.IdleFor() < chatIdleMax {
				continue
			}
			s.mu.Lock()
			mine := s.chat == c // si ya lo reemplazó otro (cambio de modo), no es de este vigilante
			if mine {
				s.chat = nil
			}
			s.mu.Unlock()
			if mine {
				c.Close()
			}
			return
		}
	}
}

// closeChat termina el claude del chat, si corre.
func (s *Session) closeChat() {
	s.mu.Lock()
	c := s.chat
	s.chat = nil
	s.mu.Unlock()
	if c != nil {
		c.Close()
	}
}

// chatSend manda un mensaje al chat, arrancando claude si hace falta. Lo usan la pantalla, el celular y otras sesiones.
func (a *App) chatSend(s *Session, text string) error { return a.chatSendWith(s, text, nil) }

func (a *App) chatSendWith(s *Session, text string, images []chat.Image) error {
	c, err := a.openChat(s)
	if err != nil {
		return err
	}
	return c.SendWith(text, images)
}

// pastedName es el nombre que apiPasteImage les da a las imágenes. Solo se aceptan esos: el nombre viene de la pantalla y no
// puede salir de la carpeta de lo pegado.
var pastedName = regexp.MustCompile(`^img-[0-9a-f]{8}\.(png|jpg|gif|webp)$`)

var imageTypes = map[string]string{".png": "image/png", ".jpg": "image/jpeg", ".gif": "image/gif", ".webp": "image/webp"}

// pastedImage lee una imagen pegada por su nombre.
func (a *App) pastedImage(name string) (chat.Image, error) {
	if !pastedName.MatchString(name) {
		return chat.Image{}, errors.New("nombre de imagen inválido")
	}
	dir, err := attach.Dir(a.Runtime)
	if err != nil {
		return chat.Image{}, err
	}
	data, err := os.ReadFile(filepath.Join(dir, name))
	if err != nil {
		return chat.Image{}, errors.New("la imagen ya no está (las pegadas se borran después de un tiempo): pegala de nuevo")
	}
	return chat.Image{Name: name, MediaType: imageTypes[filepath.Ext(name)], Data: data}, nil
}

// apiConvoContext devuelve el desglose del contexto del claude del chat (lo que muestra /context): categorías con sus tokens,
// el total y la ventana. Solo con claude corriendo: arrancarlo para mirar costaría un proceso. Se pasa solo lo que usa la
// pantalla (el pedido trae también la grilla de /context, los MCP y los skills uno por uno).
func (a *App) apiConvoContext(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	c := s.liveChat()
	if c == nil {
		httpErr(w, errors.New("Claude no está corriendo: el detalle se ve después del próximo mensaje"), http.StatusConflict)
		return
	}
	raw, err := c.ContextUsage()
	if err != nil {
		httpErr(w, err, http.StatusBadGateway)
		return
	}
	var u struct {
		Categories []struct {
			Name   string `json:"name"`
			Tokens int    `json:"tokens"`
			Kind   string `json:"kind"`
		} `json:"categories"`
		TotalTokens int     `json:"totalTokens"`
		MaxTokens   int     `json:"maxTokens"`
		Percentage  float64 `json:"percentage"`
		Model       string  `json:"model"`
	}
	if err := json.Unmarshal(raw, &u); err != nil {
		httpErr(w, errors.New("claude devolvió un desglose que no entiendo"), http.StatusBadGateway)
		return
	}
	writeJSON(w, u)
}

// comando es lo que la isla necesita para el buscador de «/»: nombre, para qué sirve, de dónde viene (user, project,
// plugin…) y qué argumentos espera.
type comando struct {
	Name        string `json:"name"`
	Description string `json:"description"`
	Origin      string `json:"origin,omitempty"`
	Args        string `json:"args,omitempty"`
}

// apiConvoCommands lista los comandos de barra del claude del chat. Como el desglose del contexto, no arranca un claude solo
// para mirar: sin claude corriendo responde 409.
func (a *App) apiConvoCommands(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	c := s.liveChat()
	if c == nil {
		httpErr(w, errors.New("Claude no está corriendo: los comandos aparecen después del próximo mensaje"), http.StatusConflict)
		return
	}
	raw, err := c.Commands()
	if err != nil {
		httpErr(w, err, http.StatusBadGateway)
		return
	}
	var in struct {
		Commands []struct {
			Name        string `json:"name"`
			Description string `json:"description"`
			ArgHint     string `json:"argumentHint"`
			Ending      string `json:"descriptionEnding"`
		} `json:"commands"`
	}
	if err := json.Unmarshal(raw, &in); err != nil {
		httpErr(w, errors.New("claude devolvió una lista de comandos que no entiendo"), http.StatusBadGateway)
		return
	}
	out := make([]comando, 0, len(in.Commands))
	for _, c := range in.Commands {
		// claude agrega el origen al final de la descripción (« (user)»): va aparte, para mostrarlo como etiqueta.
		out = append(out, comando{
			Name:        c.Name,
			Description: strings.TrimSpace(strings.TrimSuffix(c.Description, c.Ending)),
			Origin:      strings.Trim(strings.TrimSpace(c.Ending), "()"),
			Args:        c.ArgHint,
		})
	}
	writeJSON(w, out)
}

// apiPastedImage sirve una imagen pegada, para las miniaturas del chat.
func (a *App) apiPastedImage(w http.ResponseWriter, r *http.Request) {
	if a.State.session(r.PathValue("id")) == nil {
		http.NotFound(w, r)
		return
	}
	im, err := a.pastedImage(r.PathValue("name"))
	if err != nil {
		http.NotFound(w, r)
		return
	}
	w.Header().Set("Content-Type", im.MediaType)
	w.Header().Set("Cache-Control", "private, max-age=3600")
	w.Write(im.Data)
}

// apiSessionMode pasa la sesión de la terminal al chat o al revés. No mientras claude trabaja: cortarlo perdería el turno.
func (a *App) apiSessionMode(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	var in struct {
		Mode string `json:"mode"`
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	mode := in.Mode
	if mode == "terminal" {
		mode = ""
	}
	if mode != "" && mode != "chat" {
		httpErr(w, errors.New("modo inválido (terminal o chat)"), http.StatusBadRequest)
		return
	}
	s.mu.Lock()
	kind, cur, state := s.Kind, s.Mode, s.act.State
	s.mu.Unlock()
	if kind != "claude" {
		httpErr(w, errors.New("solo una sesión de Claude tiene modo chat"), http.StatusBadRequest)
		return
	}
	if cur == mode {
		writeJSON(w, s.view())
		return
	}
	if c := s.liveChat(); state == activity.Working || c != nil && c.Working() {
		httpErr(w, errors.New("claude está trabajando: esperá a que termine el turno (o cortalo) antes de cambiar de modo"), http.StatusConflict)
		return
	}
	s.closeChat()
	s.term.Kill()
	// Se espera a que muera: dos claude sobre la misma conversación la pisan.
	for i := 0; i < 30 && s.term.Alive(); i++ {
		time.Sleep(100 * time.Millisecond)
	}
	s.mu.Lock()
	s.Mode = mode
	s.mu.Unlock()
	msg := "\x1b[2J\x1b[H"
	if mode == "chat" {
		msg += "\x1b[2m" + idioma.Decir(idioma.Respuesta(w), "(La conversación sigue en el chat. Esta terminal queda en la carpeta de la sesión.)") + "\x1b[0m\r\n"
	}
	s.term.Append([]byte(msg))
	if err := s.start(); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	a.State.save()
	a.Hub.Changed()
	writeJSON(w, s.view())
}

// apiConvo devuelve la conversación SIN arrancar claude: mirar el chat no tiene que costar un proceso. Si corre, se sirve su
// memoria (va por delante del transcript); si no, el transcript. «live» le dice a la isla si tiene que conectarse al WebSocket.
func (a *App) apiConvo(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	var evs []chat.Event
	c := s.liveChat()
	if c != nil {
		evs = c.Events()
	} else {
		evs = a.chatHistory(s)
	}
	if evs == nil {
		evs = []chat.Event{}
	}
	writeJSON(w, map[string]any{"eventos": evs, "viva": c != nil, "trabajando": c != nil && c.Working()})
}

func (a *App) apiConvoSend(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	var in struct {
		Text   string   `json:"text"`
		Images []string `json:"images"` // nombres de imágenes pegadas (apiPasteImage)
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	text := strings.TrimSpace(in.Text)
	if text == "" && len(in.Images) == 0 {
		httpErr(w, errors.New("el mensaje está vacío"), http.StatusBadRequest)
		return
	}
	if len(in.Images) > 20 {
		httpErr(w, errors.New("demasiadas imágenes en un mensaje (máximo 20)"), http.StatusBadRequest)
		return
	}
	var images []chat.Image
	for _, n := range in.Images {
		im, err := a.pastedImage(n)
		if err != nil {
			httpErr(w, err, http.StatusBadRequest)
			return
		}
		images = append(images, im)
	}
	if err := a.chatSendWith(s, text, images); err != nil {
		code := http.StatusBadGateway
		if errors.Is(err, errNotChat) {
			code = http.StatusConflict
		}
		httpErr(w, err, code)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (a *App) apiConvoInterrupt(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	c := s.liveChat()
	if c == nil {
		w.WriteHeader(http.StatusNoContent) // no hay nada que cortar
		return
	}
	if err := c.Interrupt(); err != nil {
		httpErr(w, err, http.StatusBadGateway)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

// notePermMode guarda el modo de permisos que informa claude en sus hooks (permission_mode). Así el que se elige con Shift+Tab
// en la terminal también queda en la sesión y sobrevive a un reinicio, igual que el del menú del chat. plan y dontAsk no se
// guardan: son de un momento y la sesión vuelve al modo anterior. Dice si cambió algo.
func (s *Session) notePermMode(m string) bool {
	if m == "" { // no todos los eventos traen el modo: sin dato no se toca nada
		return false
	}
	if m == "plan" || m == "dontAsk" || !launch.ValidPermMode(m) {
		return false
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	skip := m == "bypassPermissions"
	if s.PermMode == m && s.SkipPermissions == skip {
		return false
	}
	s.PermMode, s.SkipPermissions = m, skip
	return true
}

// apiConvoSettings cambia el modelo o el esfuerzo desde los chips del chat. Quedan guardados en la sesión: valen también para la
// terminal y para el próximo arranque.
//
//   - El modelo se cambia en caliente (set_model): aplica desde el próximo turno, sin cortar a claude.
//
//   - El esfuerzo no tiene control en caliente: se cierra el claude del chat y el próximo mensaje lo arranca de nuevo con
//     --resume y el esfuerzo nuevo. La conversación no se pierde.
//
//   - El modo de permisos también es en caliente (set_permission_mode) y se puede cambiar con un turno abierto: es justamente
//     cuando sirve («dejá de preguntarme»). Si claude lo rechaza (un modo que la cuenta no tiene), no se guarda.
//
// Con un turno abierto no se cambian modelo ni esfuerzo: el modelo quedaría a mitad de camino y el esfuerzo cortaría el turno.
// Acceso total (bypassPermissions) es lo mismo que el «Permiso total» de la sesión: elegirlo lo prende y salir de él lo apaga.
// Como todas las rutas del chat, esta no está abierta al celular.
func (a *App) apiConvoSettings(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	var in struct {
		Model    *string `json:"model"`
		Effort   *string `json:"effort"`
		PermMode *string `json:"permMode"`
	}
	if err := readJSON(r, &in); err != nil {
		httpErr(w, err, http.StatusBadRequest)
		return
	}
	if !s.inChat() {
		httpErr(w, errNotChat, http.StatusConflict)
		return
	}
	if in.Model != nil && *in.Model != "" && !model.ValidModel(*in.Model) {
		httpErr(w, errors.New("modelo inválido"), http.StatusBadRequest)
		return
	}
	if in.Effort != nil && *in.Effort != "" && !model.ValidEffort(*in.Effort) {
		httpErr(w, errors.New("esfuerzo inválido (low, medium, high, xhigh o max)"), http.StatusBadRequest)
		return
	}
	if in.PermMode != nil && !launch.ValidPermMode(*in.PermMode) {
		httpErr(w, errors.New("modo de permisos inválido"), http.StatusBadRequest)
		return
	}
	c := s.liveChat()
	if c != nil && c.Working() && (in.Model != nil || in.Effort != nil) {
		httpErr(w, errors.New("claude está trabajando: esperá a que termine el turno (o cortalo) para cambiarlo"), http.StatusConflict)
		return
	}
	if in.PermMode != nil {
		mode := *in.PermMode // "default" se guarda tal cual: elegido a mano, no tiene que volver al automático al reiniciar
		if c != nil {
			if err := c.SetPermissionMode(mode); err != nil {
				httpErr(w, err, http.StatusBadGateway)
				return
			}
		}
		s.mu.Lock()
		s.PermMode = mode
		s.SkipPermissions = mode == "bypassPermissions"
		s.mu.Unlock()
	}
	s.mu.Lock()
	modelChanged := in.Model != nil && *in.Model != s.Model
	effortChanged := in.Effort != nil && *in.Effort != s.Effort
	if modelChanged {
		s.Model = *in.Model
	}
	if effortChanged {
		s.Effort = *in.Effort
	}
	s.mu.Unlock()
	switch {
	case c == nil: // nada corriendo: el próximo arranque ya sale con lo nuevo
	case effortChanged:
		s.closeChat()
	case modelChanged:
		if err := c.SetModel(*in.Model); err != nil {
			httpErr(w, err, http.StatusBadGateway)
			return
		}
	}
	a.State.save()
	a.Hub.Changed()
	writeJSON(w, s.view())
}

// wsConvo baja los eventos del claude del chat a la isla, desde el seq que pida. Solo baja: los comandos van por HTTP.
func (a *App) wsConvo(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	c := s.liveChat()
	if c == nil {
		httpErr(w, errors.New("el chat no está corriendo"), http.StatusConflict)
		return
	}
	var from uint64
	if v := r.URL.Query().Get("desde"); v != "" {
		n, err := strconv.ParseUint(v, 10, 64)
		if err != nil {
			httpErr(w, errors.New("«desde» tiene que ser un entero"), http.StatusBadRequest)
			return
		}
		from = n
	}
	late, live, cancel, err := c.Subscribe(from)
	ws, aerr := websocket.Accept(w, r, wsOptions(r, false)) // verifica que el Origin sea esta misma página
	if aerr != nil {
		if cancel != nil {
			cancel()
		}
		return
	}
	defer ws.CloseNow()
	if errors.Is(err, chat.ErrOutOfSync) {
		ws.Close(closeReload, "recargar la conversación")
		return
	}
	defer cancel()
	ctx := ws.CloseRead(r.Context()) // no se esperan mensajes de la isla; esto atiende el cierre
	send := func(ev chat.Event) bool {
		b, _ := json.Marshal(ev)
		wctx, done := context.WithTimeout(ctx, 10*time.Second)
		defer done()
		return ws.Write(wctx, websocket.MessageText, b) == nil
	}
	for _, ev := range late {
		if !send(ev) {
			return
		}
	}
	for {
		select {
		case ev, open := <-live:
			if !open {
				select {
				case <-c.Done():
					ws.Close(closeEnded, "claude terminó")
				default:
					ws.Close(closeLate, "pantalla atrasada: reconectar con el último seq")
				}
				return
			}
			if !send(ev) {
				return
			}
		case <-ctx.Done():
			return
		}
	}
}
