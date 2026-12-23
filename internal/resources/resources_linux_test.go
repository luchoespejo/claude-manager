//go:build linux

package resources

import (
	"os"
	"testing"
)

func TestParseStat(t *testing.T) {
	// comm con espacios y un «)» adentro: no tiene que correr los campos.
	line := "4242 (mi (raro) proc) S 100 4242 4242 0 -1 4194560 10 0 0 0 30 12 0 0 20 0 5 0 777 1000000 2560 18446744073709551615"
	p, ok := parseStat(line)
	if !ok || p.ppid != 100 || p.ticks != 42 || p.rssKB != 2560*pageSize/1024 {
		t.Errorf("parseStat: %+v ok=%v", p, ok)
	}
	if _, ok := parseStat("basura sin paréntesis"); ok {
		t.Error("una línea rota no debería leerse")
	}
	if _, ok := parseStat("1 (x) S 0"); ok {
		t.Error("una línea corta no debería leerse")
	}
}

func TestReadProcsVeAlPropioProceso(t *testing.T) {
	p, ok := readProcs()[os.Getpid()]
	if !ok || p.rssKB <= 0 {
		t.Errorf("no se leyó el proceso propio: %+v ok=%v", p, ok)
	}
}
