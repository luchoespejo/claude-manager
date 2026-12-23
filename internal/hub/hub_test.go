package hub

import "testing"

// Los cambios que llegan juntos se juntan en un solo aviso: la cola de 1 nunca bloquea a quien avisa.
func TestChangedCoalescesAndNeverBlocks(t *testing.T) {
	h := New()
	ch := h.Subscribe()
	for i := 0; i < 5; i++ {
		h.Changed()
	}
	<-ch
	select {
	case <-ch:
		t.Fatal("los cinco avisos debían juntarse en uno")
	default:
	}
	h.Unsubscribe(ch)
	h.Changed() // sin suscriptores no pasa nada
}

func TestFocusedWindows(t *testing.T) {
	h := New()
	h.AddFocus(1)
	h.AddFocus(1)
	h.AddFocus(-1)
	if h.FocusedWindows() != 1 {
		t.Fatalf("esperaba 1, hay %d", h.FocusedWindows())
	}
}
