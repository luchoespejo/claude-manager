// Package hub avisa a las ventanas conectadas que el estado cambió. No sabe qué cambió ni de quién es.
package hub

import "sync"

// Hub avisa a las ventanas que el estado cambió. Manda solo un aviso; la ventana pide el estado.
// Si llegan muchos cambios juntos, la cola de 1 los junta en uno.
type Hub struct {
	mu      sync.Mutex
	subs    map[chan struct{}]struct{}
	focused int // ventanas que hoy están enfocadas: con alguna, la notificación del escritorio sobra
}

// New arma un Hub sin ventanas conectadas.
func New() *Hub { return &Hub{subs: map[chan struct{}]struct{}{}} }

// Subscribe registra una ventana: recibe un valor cada vez que algo cambia.
func (h *Hub) Subscribe() chan struct{} {
	ch := make(chan struct{}, 1)
	h.mu.Lock()
	h.subs[ch] = struct{}{}
	h.mu.Unlock()
	return ch
}

func (h *Hub) Unsubscribe(ch chan struct{}) {
	h.mu.Lock()
	delete(h.subs, ch)
	h.mu.Unlock()
}

// FocusedWindows dice cuántas ventanas están enfocadas ahora.
func (h *Hub) FocusedWindows() int {
	h.mu.Lock()
	defer h.mu.Unlock()
	return h.focused
}

// AddFocus suma o resta ventanas enfocadas.
func (h *Hub) AddFocus(d int) {
	h.mu.Lock()
	h.focused += d
	h.mu.Unlock()
}

// Changed avisa a todas las ventanas que el estado cambió.
func (h *Hub) Changed() {
	h.mu.Lock()
	defer h.mu.Unlock()
	for ch := range h.subs {
		select {
		case ch <- struct{}{}:
		default:
		}
	}
}
