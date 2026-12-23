package app

import (
	"encoding/json"
	"fmt"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/orch"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

func TestApiStateLite(t *testing.T) {
	app, _ := testApp(t)
	// Un job ya existente, como queda tras un reinicio: se escribe donde orch.New lo lee.
	os.WriteFile(filepath.Join(app.Runtime, "jobs.json"), []byte(`{"jobs":[{"id":"j1","name":"worker"}]}`), 0o600)
	app.Orch = orch.New(appHost{app})
	app.State.board.Load([]*Workspace{{ID: "w", Name: "W"}}, nil)

	leer := func(query string) map[string]json.RawMessage {
		w := httptest.NewRecorder()
		app.apiState(w, httptest.NewRequest("GET", "/api/state"+query, nil))
		var m map[string]json.RawMessage
		if err := json.Unmarshal(w.Body.Bytes(), &m); err != nil {
			t.Fatal(err)
		}
		return m
	}
	completo := leer("")
	if string(completo["jobs"]) == "[]" || !strings.Contains(string(completo["jobs"]), "worker") {
		t.Fatalf("sin lite debía traer los jobs: %s", completo["jobs"])
	}
	lite := leer("?lite=1")
	// Las tareas son texto corto y la app las usa: van también en el estado liviano.
	app.State.board.AddTask("w", "hacer algo")
	if l := leer("?lite=1"); !strings.Contains(string(l["tasks"]), "hacer algo") {
		t.Errorf("lite debía traer las tareas: %s", l["tasks"])
	}
	for _, k := range []string{"jobs", "runs"} {
		if string(lite[k]) != "[]" {
			t.Errorf("lite: %s debía ir vacío, vino %s", k, lite[k])
		}
	}
	// Lo que usa el celular no cambia.
	for _, k := range []string{"boot", "workspaces", "sessions"} {
		if string(lite[k]) != string(completo[k]) {
			t.Errorf("lite cambió %s", k)
		}
	}
}

// El historial leído desde el final tiene que dar lo mismo que leer todo el archivo.
func TestReadHistoryDesdeElFinal(t *testing.T) {
	linea := func(i int) string {
		return fmt.Sprintf(`{"type":"user","uuid":"u%d","message":{"content":"mensaje número %d %s"}}`, i, i, strings.Repeat("x", 3000))
	}
	completa := func(path string) []transcript.Item {
		data, _ := os.ReadFile(path)
		var items []transcript.Item
		for _, l := range strings.Split(string(data), "\n") {
			items = append(items, transcript.ParseLine([]byte(l))...)
		}
		if len(items) > transcript.HistoryItems {
			items = items[len(items)-transcript.HistoryItems:]
		}
		return items
	}
	escribir := func(n int) string {
		p := filepath.Join(t.TempDir(), "c.jsonl")
		var b strings.Builder
		for i := 0; i < n; i++ {
			b.WriteString(linea(i) + "\n")
			if i%7 == 0 { // líneas que no son mensajes: no cuentan
				b.WriteString(`{"type":"summary","summary":"x"}` + "\n")
			}
		}
		os.WriteFile(p, []byte(b.String()), 0o644)
		return p
	}
	for _, n := range []int{0, 5, 150, 400, 2000} { // 2000 líneas de ~3 KB = ~6 MB: pide varios bloques
		p := escribir(n)
		got, pos := transcript.ReadHistory(p)
		want := completa(p)
		if !reflect.DeepEqual(got, want) && !(len(got) == 0 && len(want) == 0) {
			t.Errorf("n=%d: distinto (%d vs %d mensajes)", n, len(got), len(want))
		}
		st, _ := os.Stat(p)
		if pos != st.Size() {
			t.Errorf("n=%d: pos %d, tamaño %d: el seguimiento arrancaría en otro lado", n, pos, st.Size())
		}
	}
	if got, pos := transcript.ReadHistory(filepath.Join(t.TempDir(), "no-existe.jsonl")); got != nil || pos != 0 {
		t.Error("un archivo que no existe debía dar vacío")
	}
}
