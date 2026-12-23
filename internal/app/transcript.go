package app

import (
	"bytes"
	"context"
	"encoding/json"
	"log"
	"net/http"
	"os"
	"strings"
	"time"

	"github.com/coder/websocket"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

// Modo chat (para el celular): la conversación de Claude como mensajes en vez de terminal.
//
// Fuente: el archivo que Claude Code ya escribe por cada conversación,
//
//	<cuenta>/projects/<carpeta codificada>/<session_id>.jsonl
//
// una línea por mensaje. El session_id de cada sesión llega por los hooks. Se lee el archivo a medida
// que crece (como `tail -f`) y cada mensaje nuevo se manda al celular. Para escribir, el texto va al
// mismo proceso de la terminal, como si lo tipearas.

const chatPoll = 400 * time.Millisecond

var chatKeys = map[string]string{"enter": "\r", "esc": "\x1b", "ctrlc": "\x03", "stab": "\x1b[Z", "up": "\x1b[A", "down": "\x1b[B"}

// Cómo se cierra un mensaje escrito en claude. Enter lo manda y, si claude está trabajando, queda en su cola y lo lee al
// terminar el paso. «Enviar ya» es Ctrl+X Ctrl+S (acción chat:sendNow, desde Claude Code 2.1.275): manda lo que hay en cola
// y el borrador enseguida. Se usa el acorde con Ctrl+X porque funciona en cualquier terminal; Ctrl+Enter llega como Enter
// común en las que no informan teclas extendidas.
const (
	finEnter   = "\r"
	finSendNow = "\x18\x13"
)

// sendText escribe el mensaje en claude como si lo tipearas y lo manda. Si tiene varias líneas va como "pegado"
// (bracketed paste) para que los saltos de línea no lo manden antes de tiempo. `now` lo manda ya, sin esperar su turno.
// stateNow es el estado actual de la sesión, leído con el candado, para anotarlo en el registro.
func (s *Session) stateNow() string {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.act.State
}

func (s *Session) sendText(text string, now bool) {
	// En modo chat no hay claude en la terminal: el mensaje va al del chat (lo arranca si hace falta). `now` no aplica: claude
	// encola lo que llega mientras trabaja y lo toma al terminar el turno.
	if s.inChat() {
		if err := s.app.chatSend(s, text); err != nil {
			log.Printf("sesión %s: no pude mandar al chat: %v", s.ID, err)
		}
		return
	}
	if strings.Contains(text, "\n") {
		s.term.Write([]byte("\x1b[200~" + text + "\x1b[201~"))
	} else {
		s.term.Write([]byte(text))
	}
	time.Sleep(80 * time.Millisecond) // que la interfaz de claude procese el texto antes de cerrarlo
	if now {
		s.term.Write([]byte(finSendNow))
		return
	}
	s.term.Write([]byte(finEnter))
}

func (a *App) wsChat(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	p, err := a.profile(s.Profile)
	if err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	opts := wsOptions(r, false)
	// El historial inicial pesa ~110 KB y comprimido ~40 KB (medido con conversaciones reales). Los mensajes que llegan
	// después son chicos y la librería no comprime lo que pasa de 128 bytes hacia abajo. Sin recordar el contexto entre
	// mensajes, usa poca memoria por conexión.
	opts.CompressionMode = websocket.CompressionNoContextTakeover
	c, err := websocket.Accept(w, r, opts)
	if err != nil {
		return
	}
	defer c.CloseNow()
	c.SetReadLimit(1 << 20)
	ctx, cancel := context.WithCancel(r.Context())
	defer cancel()

	send := func(v any) bool {
		b, _ := json.Marshal(v)
		wctx, done := context.WithTimeout(ctx, 5*time.Second)
		defer done()
		return c.Write(wctx, websocket.MessageText, b) == nil
	}

	// Historial y después los mensajes nuevos. Si la conversación cambia (por /clear o --resume),
	// se cambia de archivo sola.
	go func() {
		defer cancel()
		current, pos, pending := "\x00", int64(0), []byte(nil) // "\x00": distinto de cualquier id, así también se manda "wait"
		for ctx.Err() == nil {
			s.mu.Lock()
			conv := s.ClaudeSession
			s.mu.Unlock()
			if conv != current {
				current, pending = conv, nil
				if conv == "" {
					if !send(map[string]any{"t": "wait"}) {
						return
					}
				} else {
					var items []transcript.Item
					items, pos = transcript.ReadHistory(transcript.Path(p.ConfigDir, s.Cwd, conv))
					if items == nil {
						items = []transcript.Item{}
					}
					if !send(map[string]any{"t": "reset", "items": items}) {
						return
					}
				}
			}
			if conv != "" {
				path := transcript.Path(p.ConfigDir, s.Cwd, conv)
				if st, err := os.Stat(path); err == nil && st.Size() > pos {
					if f, err := os.Open(path); err == nil {
						buf := make([]byte, st.Size()-pos)
						n, _ := f.ReadAt(buf, pos)
						f.Close()
						pos += int64(n)
						chunk := append(pending, buf[:n]...)
						lines := bytes.Split(chunk, []byte("\n"))
						pending = append([]byte(nil), lines[len(lines)-1]...) // línea incompleta: se completa en la próxima lectura
						var add []transcript.Item
						for _, l := range lines[:len(lines)-1] {
							add = append(add, transcript.ParseLine(l)...)
						}
						if len(add) > 0 && !send(map[string]any{"t": "add", "items": add}) {
							return
						}
					}
				}
			}
			select {
			case <-ctx.Done():
				return
			case <-time.After(chatPoll):
			}
		}
	}()

	for {
		_, data, err := c.Read(ctx)
		if err != nil {
			return
		}
		var m struct {
			T    string `json:"t"`
			Text string `json:"text"`
			K    string `json:"k"`
			Now  bool   `json:"now"` // en «send»: mandarlo ya (Ctrl+X Ctrl+S) en vez de esperar su turno
		}
		if json.Unmarshal(data, &m) != nil {
			continue
		}
		switch {
		case m.T == "send" && strings.TrimSpace(m.Text) != "":
			// Si claude todavía no arrancó (diálogo abierto) o ya se cerró, lo que se escriba iría al
			// diálogo o al shell como comandos. Se rechaza y se avisa.
			// Se anota qué pasó con cada mensaje (nunca el texto): cuando uno «no se confirma» en el celular, esto dice si
			// llegó al servidor, si lo frenó un diálogo o si salió hacia la terminal.
			if why := s.screenPrompt(); why != "" {
				log.Printf("chat %s: mensaje de %d bytes frenado por diálogo (%s)", s.ID, len(m.Text), why)
				send(map[string]any{"t": "blocked", "reason": why})
				continue
			}
			if len(m.Text) > 20000 {
				m.Text = m.Text[:20000]
			}
			log.Printf("chat %s: mensaje de %d bytes a la terminal (ya=%t, estado=%s)", s.ID, len(m.Text), m.Now, s.stateNow())
			s.sendText(m.Text, m.Now)
		case m.T == "key" && chatKeys[m.K] != "":
			s.term.Write([]byte(chatKeys[m.K]))
		}
	}
}
