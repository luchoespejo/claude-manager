package app

import (
	"context"
	"encoding/json"
	"net/http"
	"time"

	"github.com/coder/websocket"
)

// wsEvents avisa a la ventana cada vez que cambia el estado. La ventana pide /api/state.
func (a *App) wsEvents(w http.ResponseWriter, r *http.Request) {
	c, err := websocket.Accept(w, r, wsOptions(r, false)) // verifica que el Origin sea esta misma página
	if err != nil {
		return
	}
	defer c.CloseNow()
	ch := a.Hub.Subscribe()
	defer a.Hub.Unsubscribe(ch)
	ctx, cancel := context.WithCancel(r.Context())
	defer cancel()
	// La ventana avisa cuando gana o pierde el foco: con una enfocada no hace falta notificar al escritorio.
	go func() {
		defer cancel()
		focused := false
		defer func() {
			if focused {
				a.Hub.AddFocus(-1)
			}
		}()
		for {
			_, data, err := c.Read(ctx)
			if err != nil {
				return
			}
			var m struct {
				T  string `json:"t"`
				On bool   `json:"on"`
			}
			if json.Unmarshal(data, &m) == nil && m.T == "focus" && m.On != focused {
				focused = m.On
				if focused {
					a.Hub.AddFocus(1)
				} else {
					a.Hub.AddFocus(-1)
				}
			}
		}
	}()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ch:
			wctx, cancel := context.WithTimeout(ctx, 5*time.Second)
			err := c.Write(wctx, websocket.MessageText, []byte(`{"t":"changed"}`))
			cancel()
			if err != nil {
				return
			}
			// Agrupa ráfagas (varios hooks juntos) en un solo pedido de la ventana.
			time.Sleep(50 * time.Millisecond)
		}
	}
}

// wsTerm conecta una ventana a una terminal. La salida va en mensajes binarios (bytes tal cual,
// xterm.js arma el UTF-8 aunque un carácter quede partido entre dos lecturas). El control va en
// mensajes de texto JSON.
func (a *App) wsTerm(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.PathValue("id"))
	if s == nil {
		http.NotFound(w, r)
		return
	}
	c, err := websocket.Accept(w, r, wsOptions(r, true))
	if err != nil {
		return
	}
	defer c.CloseNow()
	c.SetReadLimit(1 << 20)
	ctx, cancel := context.WithCancel(r.Context())
	defer cancel()

	client, replay, rows, cols := s.term.Attach()
	defer s.term.Detach(client)

	size, _ := json.Marshal(map[string]any{"t": "size", "rows": rows, "cols": cols})
	if c.Write(ctx, websocket.MessageText, size) != nil {
		return
	}
	if len(replay) > 0 && c.Write(ctx, websocket.MessageBinary, replay) != nil {
		return
	}

	go func() {
		defer cancel()
		for {
			select {
			case <-ctx.Done():
				return
			case data, ok := <-client.Out:
				if !ok {
					return
				}
				if c.Write(ctx, websocket.MessageBinary, data) != nil {
					return
				}
			case msg := <-client.Ctrl:
				if c.Write(ctx, websocket.MessageText, []byte(msg)) != nil {
					return
				}
			}
		}
	}()

	for {
		typ, data, err := c.Read(ctx)
		if err != nil {
			return
		}
		if typ != websocket.MessageText {
			continue
		}
		var m struct {
			T    string `json:"t"`
			D    string `json:"d"`
			Rows uint16 `json:"rows"`
			Cols uint16 `json:"cols"`
		}
		if json.Unmarshal(data, &m) != nil {
			continue
		}
		switch m.T {
		case "i":
			s.term.Write([]byte(m.D))
		case "r":
			s.term.Resize(m.Rows, m.Cols, client)
		}
	}
}
