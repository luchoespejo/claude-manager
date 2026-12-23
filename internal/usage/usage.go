// Package usage guarda, por cuenta, cuánto lleva gastado del límite de 5 horas y del semanal. Es el dato que Claude Code
// le pasa a la statusline: no se leen credenciales ni se consulta nada por fuera.
package usage

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

type Limit struct {
	Pct      float64 `json:"pct"`
	ResetsAt any     `json:"resets_at,omitempty"`
}

// Reading es un límite tal como lo manda claude: puede venir sin porcentaje (antes de la primera respuesta o sin plan).
type Reading struct {
	Used     *float64
	ResetsAt any
}

// Store lleva los límites de todas las cuentas y los persiste en usage.json.
type Store struct {
	mu   sync.Mutex
	path string
	data map[string]map[string]any // cuenta -> {"five_hour": Limit, "seven_day": Limit, "at": unix}
}

func Open(dir string) *Store {
	s := &Store{path: filepath.Join(dir, "usage.json"), data: map[string]map[string]any{}}
	if b, err := os.ReadFile(s.path); err == nil {
		json.Unmarshal(b, &s.data)
	}
	return s
}

func (s *Store) Snapshot() map[string]map[string]any {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := map[string]map[string]any{}
	for k, v := range s.data {
		out[k] = v
	}
	return out
}

// FiveHourPct es el porcentaje gastado del límite de 5 horas de la cuenta, si se conoce.
func (s *Store) FiveHourPct(profile string) (float64, bool) { return s.Pct(profile, "five_hour") }

// Pct es el porcentaje gastado de un límite de la cuenta ("five_hour" o "seven_day"), si se conoce.
func (s *Store) Pct(profile, key string) (float64, bool) {
	switch l := s.Snapshot()[profile][key].(type) {
	case Limit:
		return l.Pct, true
	case map[string]any: // leído de usage.json
		if p, ok := l["pct"].(float64); ok {
			return p, true
		}
	}
	return 0, false
}

// Record anota los límites que mandó la statusline de esa cuenta. Devuelve los de la cuenta tras anotar (para armar el texto) y
// si alguno cambió. Solo se escribe el disco si cambió algo.
func (s *Store) Record(profile string, readings map[string]Reading) (acc map[string]any, changed bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	acc = s.data[profile]
	if acc == nil {
		acc = map[string]any{}
	}
	for _, key := range []string{"five_hour", "seven_day"} {
		r, ok := readings[key]
		if !ok || r.Used == nil {
			continue
		}
		nl := Limit{Pct: math.Round(*r.Used*10) / 10, ResetsAt: r.ResetsAt}
		if old, ok := acc[key].(Limit); !ok || old.Pct != nl.Pct {
			changed = true
		}
		acc[key] = nl
	}
	if changed {
		acc["at"] = time.Now().Unix()
		s.data[profile] = acc
		b, _ := json.Marshal(s.data)
		os.WriteFile(s.path, b, 0o600)
	}
	return acc, changed
}

// Text es lo que claude muestra abajo de su caja de texto: los límites de la cuenta y el % de contexto de la sesión.
func Text(acc map[string]any, context *int) string {
	var parts []string
	for _, k := range [][2]string{{"five_hour", "5h"}, {"seven_day", "sem"}} {
		switch l := acc[k[0]].(type) {
		case Limit:
			parts = append(parts, fmt.Sprintf("%s %.0f%%", k[1], l.Pct))
		case map[string]any: // leído de usage.json
			if pct, ok := l["pct"].(float64); ok {
				parts = append(parts, fmt.Sprintf("%s %.0f%%", k[1], pct))
			}
		}
	}
	if context != nil {
		parts = append(parts, fmt.Sprintf("ctx %d%%", *context))
	}
	return strings.Join(parts, " | ")
}

// ReachedLimit dice si un límite acaba de llegar al tope: antes estaba por debajo (o no se conocía) y ahora está al 100 %.
// Con el límite ya agotado cada lectura nueva lo repite, por eso solo cuenta el paso.
func ReachedLimit(before float64, had bool, now float64) bool {
	return now >= 100 && !(had && before >= 100)
}

// ResetClock es la hora local de reinicio de un límite ("15:04") a partir de lo que manda claude (segundos Unix).
// Vacío si el dato no viene o no se entiende.
func ResetClock(v any) string {
	var sec int64
	switch x := v.(type) {
	case float64:
		sec = int64(x)
	case int64:
		sec = x
	default:
		return ""
	}
	if sec <= 0 {
		return ""
	}
	return time.Unix(sec, 0).Format("15:04")
}
