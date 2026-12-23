// Package chat maneja el modo chat de una sesión: claude sin terminal, en modo stream-json, con una vista de conversación en la
// pantalla (como el chat de Orca). Portado del paquete agente del IDE, sin lo que en el manager ya resuelve otra cosa: los
// permisos siguen yendo por el hook PermissionRequest (internal/perms) y el estado de la sesión por los hooks de siempre, así
// que acá no se deducen. Tampoco hay base de datos: el historial anterior sale del transcript de claude (ver History).
//
// Cada línea que emite claude se numera (Seq) y se guarda en un buffer. Una pantalla que se cae y vuelve pide «desde N» y
// recibe lo que se perdió; si N ya salió del buffer se le avisa para que recargue.
package chat

import (
	"bufio"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"
	"sync"
	"time"
)

const (
	// MaxHistory es cuántos eventos se guardan en memoria y cuántos del transcript se cargan al abrir: un turno largo tiene
	// cientos y la pantalla no necesita más que los últimos.
	MaxHistory = 5000
	subBuffer  = 512 // eventos pendientes por pantalla antes de considerarla atrasada
)

var (
	ErrClosed    = errors.New("el chat está cerrado")
	ErrOutOfSync = errors.New("el evento pedido ya salió del buffer: hay que recargar la conversación")
)

// Event es lo que va a la pantalla: el JSON crudo de claude más un número de secuencia. Los nombres de los campos son los que
// espera la isla de la conversación (portada del IDE).
type Event struct {
	Seq  uint64          `json:"seq"`
	Kind string          `json:"tipo"`
	Data json.RawMessage `json:"dato"`
}

// Proc es lo mínimo que el chat necesita de un claude en marcha. Con esta frontera los tests usan uno falso en memoria.
type Proc interface {
	Stdin() io.WriteCloser
	Stdout() io.Reader
	Wait() error
	Kill()
}

// Options dicen cómo lanzar claude: carpeta, argumentos (launch.ChatArgs) y entorno (el de la cuenta de la sesión).
type Options struct {
	Bin  string // ruta de claude ("" = buscarlo en el PATH)
	Dir  string
	Args []string
	Env  []string
}

// Launcher arranca un Proc. El real ejecuta claude; los tests inyectan otro.
type Launcher func(ctx context.Context, o Options) (Proc, error)

type execProc struct {
	cmd *exec.Cmd
	in  io.WriteCloser
	out io.Reader
}

func (p *execProc) Stdin() io.WriteCloser { return p.in }
func (p *execProc) Stdout() io.Reader     { return p.out }
func (p *execProc) Wait() error           { return p.cmd.Wait() }
func (p *execProc) Kill() {
	if p.cmd.Process != nil {
		_ = p.cmd.Process.Kill()
	}
}

// LaunchClaude ejecuta claude con los argumentos dados. stderr se descarta: con --verbose escribe mucho y nada que la pantalla use.
func LaunchClaude(ctx context.Context, o Options) (Proc, error) {
	bin := o.Bin
	if bin == "" {
		var err error
		if bin, err = exec.LookPath("claude"); err != nil {
			return nil, fmt.Errorf("no se encontró claude en el PATH: %w", err)
		}
	}
	// CommandContext mata el proceso si ctx se cancela; WaitDelay le da tiempo a cerrar los pipes antes del kill duro.
	cmd := exec.CommandContext(ctx, bin, o.Args...)
	cmd.Dir = o.Dir
	cmd.Env = o.Env // profiles.Env: el del servidor (limpio de variables de otro claude) más el de la cuenta
	if cmd.Env == nil {
		cmd.Env = os.Environ()
	}
	cmd.WaitDelay = 3 * time.Second
	in, err := cmd.StdinPipe()
	if err != nil {
		return nil, err
	}
	out, err := cmd.StdoutPipe()
	if err != nil {
		return nil, err
	}
	if err := cmd.Start(); err != nil {
		return nil, err
	}
	return &execProc{cmd: cmd, in: in, out: out}, nil
}

// Session es un claude en modo chat.
type Session struct {
	proc    Proc
	onEvent func() // avisa que llegó algo (para despertar a las pantallas); puede ser nil

	mu      sync.Mutex
	stdinMu sync.Mutex // un solo escritor a stdin: dos líneas JSON mezcladas rompen el protocolo
	seq     uint64
	buf     []Event
	subs    map[chan Event]struct{}
	working bool // hay un turno abierto: se mandó un mensaje y todavía no llegó su result
	closing bool
	claude  string                       // id de la conversación que informa claude
	waits   map[string]chan controlReply // control_request esperando su respuesta, por request_id
	last    time.Time                    // último movimiento (mensaje mandado o evento de claude): para cerrar el chat que nadie usa
	done    chan struct{}
	exitErr error
}

// Start lanza claude y empieza a leer su salida. prev es el historial anterior (History): la numeración sigue desde ahí y
// queda disponible para la pantalla que se conecte.
func Start(ctx context.Context, launch Launcher, o Options, prev []Event, onEvent func()) (*Session, error) {
	p, err := launch(ctx, o)
	if err != nil {
		return nil, err
	}
	s := &Session{proc: p, onEvent: onEvent, subs: map[chan Event]struct{}{}, done: make(chan struct{}), last: time.Now(), waits: map[string]chan controlReply{}}
	if n := len(prev); n > 0 {
		s.buf = append([]Event(nil), prev...)
		s.seq = prev[n-1].Seq
	}
	go s.read()
	return s, nil
}

// Done se cierra cuando claude termina.
func (s *Session) Done() <-chan struct{} { return s.done }

// Err es cómo terminó claude (nil si se lo cerró o salió bien). Solo vale después de Done.
func (s *Session) Err() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.exitErr
}

// Working dice si hay un turno en curso.
func (s *Session) Working() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.working
}

// IdleFor es cuánto pasó desde el último movimiento de la conversación.
func (s *Session) IdleFor() time.Duration {
	s.mu.Lock()
	defer s.mu.Unlock()
	return time.Since(s.last)
}

// ClaudeID es el id de la conversación según claude ("" hasta que lo informa).
func (s *Session) ClaudeID() string {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.claude
}

// noise son mensajes internos de claude que la pantalla no usa; los de hooks pueden traer texto de la persona.
func noise(kind, sub string) bool {
	if kind != "system" {
		return false
	}
	switch sub {
	case "hook_started", "hook_response", "ui_invalidate", "thinking_tokens", "status":
		return true
	}
	return false
}

func (s *Session) read() {
	defer close(s.done)
	sc := bufio.NewScanner(s.proc.Stdout())
	sc.Buffer(make([]byte, 1<<20), 1<<24) // las líneas de init y de herramientas pueden ser muy largas
	for sc.Scan() {
		ln := append([]byte(nil), sc.Bytes()...) // el scanner reutiliza su buffer
		var h struct {
			Type      string `json:"type"`
			Subtype   string `json:"subtype"`
			SessionID string `json:"session_id"`
			Response  *struct {
				Subtype   string          `json:"subtype"`
				RequestID string          `json:"request_id"`
				Error     string          `json:"error"`
				Data      json.RawMessage `json:"response"`
			} `json:"response"`
		}
		if json.Unmarshal(ln, &h) != nil || h.Type == "" || noise(h.Type, h.Subtype) {
			continue
		}
		if h.Type == "control_response" { // respuesta a un pedido nuestro: no es parte de la conversación
			if r := h.Response; r != nil {
				s.mu.Lock()
				if c, ok := s.waits[r.RequestID]; ok {
					c <- controlReply{ok: r.Subtype == "success", err: r.Error, data: r.Data}
					delete(s.waits, r.RequestID)
				}
				s.mu.Unlock()
			}
			continue
		}
		s.mu.Lock()
		if h.SessionID != "" {
			s.claude = h.SessionID
		}
		if h.Type == "result" {
			s.working = false
		}
		s.publish(h.Type, ln)
		s.mu.Unlock()
		s.ping()
	}
	err := s.proc.Wait()
	s.mu.Lock()
	if !s.closing {
		s.exitErr = err
	}
	s.working = false
	for c := range s.subs {
		close(c)
		delete(s.subs, c)
	}
	s.mu.Unlock()
	s.ping()
}

func (s *Session) ping() {
	if s.onEvent != nil {
		s.onEvent()
	}
}

// publish numera el evento, lo guarda y lo reparte. Se llama con s.mu tomado.
func (s *Session) publish(kind string, data []byte) {
	s.seq++
	s.last = time.Now()
	ev := Event{Seq: s.seq, Kind: kind, Data: data}
	if len(s.buf) >= MaxHistory {
		s.buf = append(s.buf[:0:0], s.buf[len(s.buf)-MaxHistory+1:]...)
	}
	s.buf = append(s.buf, ev)
	for c := range s.subs {
		select {
		case c <- ev:
		default:
			// Pantalla atrasada: se la corta en vez de frenar a claude. Reconecta con «desde» y recupera del buffer.
			close(c)
			delete(s.subs, c)
		}
	}
}

// Events devuelve una copia de lo que hay en memoria.
func (s *Session) Events() []Event {
	s.mu.Lock()
	defer s.mu.Unlock()
	return append([]Event(nil), s.buf...)
}

// Subscribe devuelve los eventos con Seq > from y un canal con los siguientes. El canal se cierra si la pantalla se atrasa o
// claude termina. cancel libera la suscripción.
func (s *Session) Subscribe(from uint64) ([]Event, <-chan Event, func(), error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if from > 0 && len(s.buf) > 0 && from+1 < s.buf[0].Seq { // 0 es «todo lo que haya»
		return nil, nil, nil, ErrOutOfSync
	}
	var late []Event
	for _, e := range s.buf {
		if e.Seq > from {
			late = append(late, e)
		}
	}
	c := make(chan Event, subBuffer)
	select {
	case <-s.done:
		close(c) // ya terminó: se mandan los atrasados y se avisa el fin
		return late, c, func() {}, nil
	default:
	}
	s.subs[c] = struct{}{}
	cancel := func() {
		s.mu.Lock()
		defer s.mu.Unlock()
		if _, ok := s.subs[c]; ok {
			delete(s.subs, c)
			close(c)
		}
	}
	return late, c, cancel, nil
}

func (s *Session) write(v any) error {
	b, err := json.Marshal(v)
	if err != nil {
		return err
	}
	s.stdinMu.Lock()
	defer s.stdinMu.Unlock()
	if _, err := fmt.Fprintf(s.proc.Stdin(), "%s\n", b); err != nil {
		return fmt.Errorf("%w: %v", ErrClosed, err)
	}
	return nil
}

// Send manda un mensaje de la persona.
//
// El orden importa: el prompt y el turno abierto se registran ANTES de escribir a stdin. Si fuera después, un claude rápido
// podría responder (y hasta terminar el turno) antes de que se registre lo que se le mandó: el result quedaría numerado antes
// que el prompt y el turno figuraría abierto para siempre.
func (s *Session) Send(text string) error { return s.SendWith(text, nil) }

// Image es una imagen adjunta a un mensaje: va dentro del mensaje (bloque image en base64), como en el SDK. Name es el nombre
// del archivo en la carpeta de lo pegado, para que la pantalla muestre la miniatura.
type Image struct {
	Name, MediaType string
	Data            []byte
}

// SendWith manda un mensaje con imágenes adjuntas. Ver Send para el orden de lo que se registra.
func (s *Session) SendWith(text string, images []Image) error {
	select {
	case <-s.done:
		return ErrClosed
	default:
	}
	// claude no devuelve por el stream lo que le escribimos: se publica como evento propio para que el mensaje se vea y quede
	// en el historial que recibe una pantalla que se conecta después.
	names := make([]string, len(images))
	for i, im := range images {
		names[i] = im.Name
	}
	pr := map[string]any{"type": "prompt", "texto": text}
	if len(images) > 0 {
		pr["imagenes"] = names
	}
	prompt, _ := json.Marshal(pr)
	s.mu.Lock()
	s.publish("prompt", prompt)
	s.working = true
	s.mu.Unlock()
	s.ping()
	var content any = text
	if len(images) > 0 {
		blocks := []map[string]any{}
		if strings.TrimSpace(text) != "" {
			blocks = append(blocks, map[string]any{"type": "text", "text": text})
		}
		for _, im := range images {
			blocks = append(blocks, map[string]any{"type": "image", "source": map[string]any{"type": "base64", "media_type": im.MediaType,
				"data": base64.StdEncoding.EncodeToString(im.Data)}})
		}
		content = blocks
	}
	return s.write(map[string]any{"type": "user", "message": map[string]any{"role": "user", "content": content}})
}

// control manda un control_request de claude (el mismo canal que usa el SDK) sin esperar la respuesta.
func (s *Session) control(prefix string, req map[string]any) error {
	return s.write(map[string]any{"type": "control_request", "request_id": fmt.Sprintf("%s-%d", prefix, time.Now().UnixNano()), "request": req})
}

type controlReply struct {
	ok   bool
	err  string
	data json.RawMessage
}

// controlWait manda un control_request y espera la respuesta de claude: así un pedido rechazado (por ejemplo un modo que la
// cuenta no tiene) llega como error y no se pierde en silencio.
func (s *Session) controlWait(prefix string, req map[string]any) error {
	_, err := s.controlData(prefix, req)
	return err
}

// controlData es controlWait devolviendo lo que contesta claude.
func (s *Session) controlData(prefix string, req map[string]any) (json.RawMessage, error) {
	id := fmt.Sprintf("%s-%d", prefix, time.Now().UnixNano())
	c := make(chan controlReply, 1)
	s.mu.Lock()
	s.waits[id] = c
	s.mu.Unlock()
	defer func() { s.mu.Lock(); delete(s.waits, id); s.mu.Unlock() }()
	if err := s.write(map[string]any{"type": "control_request", "request_id": id, "request": req}); err != nil {
		return nil, err
	}
	select {
	case r := <-c:
		if !r.ok {
			return nil, fmt.Errorf("claude lo rechazó: %s", r.err)
		}
		return r.data, nil
	case <-s.done:
		return nil, ErrClosed
	case <-time.After(20 * time.Second): // el desglose del contexto cuenta tokens con la API: puede tardar unos segundos
		return nil, errors.New("claude no contestó")
	}
}

// ContextUsage es el desglose del contexto que claude muestra con /context (get_context_usage).
func (s *Session) ContextUsage() (json.RawMessage, error) {
	return s.controlData("ctx", map[string]any{"subtype": "get_context_usage"})
}

// Commands pide a claude sus comandos de barra (skills, comandos propios y de plugins) con su descripción. Es el pedido
// initialize del protocolo, el mismo que usa el SDK para listarlos; claude lo acepta en cualquier momento de la sesión.
func (s *Session) Commands() (json.RawMessage, error) {
	return s.controlData("cmds", map[string]any{"subtype": "initialize"})
}

// SetPermissionMode cambia el modo de permisos en caliente: aplica desde la próxima herramienta, aun con un turno abierto.
func (s *Session) SetPermissionMode(m string) error {
	if m == "" {
		m = "auto" // sin modo elegido, el del arranque (ver launch.ChatArgs)
	}
	return s.controlWait("perm", map[string]any{"subtype": "set_permission_mode", "mode": m})
}

// Interrupt corta el turno en curso; claude lo cierra con un result.
func (s *Session) Interrupt() error { return s.control("int", map[string]any{"subtype": "interrupt"}) }

// SetModel cambia el modelo sin reiniciar claude (set_model, probado en el IDE). Aplica desde el próximo turno. "" vuelve al de
// la configuración.
func (s *Session) SetModel(m string) error {
	req := map[string]any{"subtype": "set_model"}
	if m != "" {
		req["model"] = m
	}
	return s.control("mod", req)
}

// Close pide a claude que termine (cierra stdin) y, si no lo hace a tiempo, lo mata.
func (s *Session) Close() {
	s.mu.Lock()
	s.closing = true
	s.mu.Unlock()
	_ = s.proc.Stdin().Close()
	select {
	case <-s.done:
	case <-time.After(3 * time.Second):
		s.proc.Kill()
		<-s.done
	}
}
