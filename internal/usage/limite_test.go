package usage

import (
	"testing"
	"time"
)

func TestReachedLimit(t *testing.T) {
	casos := []struct {
		before float64
		had    bool
		now    float64
		want   bool
	}{
		{80, true, 100, true},   // llegó al tope
		{0, false, 100, true},   // no se conocía y ya está agotado
		{100, true, 100, false}, // ya estaba agotado: no se repite
		{50, true, 99.9, false}, // casi, pero no
		{100, true, 20, false},  // se renovó
	}
	for _, c := range casos {
		if got := ReachedLimit(c.before, c.had, c.now); got != c.want {
			t.Errorf("ReachedLimit(%v, %v, %v) = %v, quería %v", c.before, c.had, c.now, got, c.want)
		}
	}
}

func TestResetClock(t *testing.T) {
	at := time.Date(2026, 11, 9, 18, 30, 0, 0, time.Local)
	if got := ResetClock(float64(at.Unix())); got != "18:30" {
		t.Errorf("ResetClock = %q, quería 18:30", got)
	}
	for _, v := range []any{nil, "mañana", float64(0)} {
		if got := ResetClock(v); got != "" {
			t.Errorf("ResetClock(%v) = %q, quería vacío", v, got)
		}
	}
}

func TestPctPorClave(t *testing.T) {
	s := Open(t.TempDir())
	s.Record("w", map[string]Reading{"five_hour": {Used: f(30)}, "seven_day": {Used: f(75.5)}})
	if p, ok := s.Pct("w", "seven_day"); !ok || p != 75.5 {
		t.Fatalf("seven_day: %v %v", p, ok)
	}
	if _, ok := s.Pct("w", "otro"); ok {
		t.Fatal("un límite que no existe no tiene porcentaje")
	}
}
