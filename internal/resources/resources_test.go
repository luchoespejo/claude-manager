package resources

import (
	"slices"
	"testing"
)

// avisa pasa las mediciones de a una y anota en cuáles se avisó.
func avisa(limit int, mbs ...int) (en []int) {
	var t trail
	for i, mb := range mbs {
		var si bool
		if t, si = t.next(mb, limit); si {
			en = append(en, i)
		}
	}
	return en
}

func TestAvisaCuandoSeQuedaArriba(t *testing.T) {
	for nombre, c := range map[string]struct {
		limit int
		mbs   []int
		en    []int
	}{
		"un pico no avisa":                 {1000, []int{500, 1500, 500, 1500, 500}, nil},
		"dos seguidas avisan una sola vez": {1000, []int{500, 1100, 1200, 1300, 1400}, []int{2}},
		"oscilar cerca no repite":          {1000, []int{1100, 1100, 950, 1100, 1100}, []int{1}},
		"si bajó, vuelve a avisar":         {1000, []int{1100, 1100, 500, 1100, 1100}, []int{1, 4}},
		"sin tope no avisa":                {0, []int{9000, 9000, 9000}, nil},
	} {
		if en := avisa(c.limit, c.mbs...); !slices.Equal(en, c.en) {
			t.Errorf("%s: avisó en %v, quería %v", nombre, en, c.en)
		}
	}
}

func TestLaHistoriaEsDeUnaHora(t *testing.T) {
	var tr trail
	for i := range 90 {
		tr, _ = tr.next(i, 0)
	}
	if len(tr.hist) != histMax || tr.hist[0] != 30 || tr.hist[histMax-1] != 89 {
		t.Errorf("tenían que quedar las últimas %d: %v", histMax, tr.hist)
	}
}

func TestWatchOlvidaLoCerrado(t *testing.T) {
	m := New()
	m.seen = map[string]trail{"cerrada": {hist: []int{1}}}
	m.Watch(func() ([]Root, int) { return nil, 0 }, 1000)
	if len(m.seen) != 0 {
		t.Errorf("una sesión cerrada no se recuerda: %v", m.seen)
	}
}

func TestSinHistoriaVaUnaListaVacia(t *testing.T) {
	v := New().withTrails(View{Sessions: []Session{{ID: "nueva"}}})
	if v.Sessions[0].Hist == nil {
		t.Error("null en el JSON deja a la ventana sin el panel")
	}
}
