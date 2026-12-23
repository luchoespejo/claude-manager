package usage

import "testing"

func f(v float64) *float64 { return &v }

func TestRecordPersistsOnlyOnChange(t *testing.T) {
	dir := t.TempDir()
	s := Open(dir)
	acc, changed := s.Record("w", map[string]Reading{"five_hour": {Used: f(41.26)}, "seven_day": {}})
	if !changed || acc["five_hour"].(Limit).Pct != 41.3 {
		t.Fatalf("debía anotar 41.3: %+v %v", acc, changed)
	}
	if _, ok := acc["seven_day"]; ok {
		t.Fatal("un límite sin porcentaje no se anota")
	}
	if _, changed := s.Record("w", map[string]Reading{"five_hour": {Used: f(41.3)}}); changed {
		t.Fatal("mismo valor: no es un cambio")
	}
	// Tras un reinicio los valores vuelven del disco como mapas, no como Limit.
	again := Open(dir)
	if pct, ok := again.FiveHourPct("w"); !ok || pct != 41.3 {
		t.Fatalf("FiveHourPct tras reabrir: %v %v", pct, ok)
	}
	if _, ok := again.FiveHourPct("otra"); ok {
		t.Fatal("cuenta sin datos")
	}
}

func TestText(t *testing.T) {
	ctx := 12
	got := Text(map[string]any{"five_hour": Limit{Pct: 41.3}, "seven_day": map[string]any{"pct": 7.0}}, &ctx)
	if got != "5h 41% | sem 7% | ctx 12%" {
		t.Fatalf("texto: %q", got)
	}
	if Text(map[string]any{}, nil) != "" {
		t.Fatal("sin datos el texto va vacío")
	}
}
