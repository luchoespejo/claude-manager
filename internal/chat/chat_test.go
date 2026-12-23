package chat

import (
	"bufio"
	"context"
	"encoding/json"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

// fakeProc es un claude en memoria: lo que la sesión escribe a stdin llega por in; lo que el test escribe en out lo lee la sesión.
type fakeProc struct {
	inR  *io.PipeReader
	inW  *io.PipeWriter
	outR *io.PipeReader
	outW *io.PipeWriter
}

func newFake() *fakeProc {
	f := &fakeProc{}
	f.inR, f.inW = io.Pipe()
	f.outR, f.outW = io.Pipe()
	return f
}

func (f *fakeProc) Stdin() io.WriteCloser { return f.inW }
func (f *fakeProc) Stdout() io.Reader     { return f.outR }
func (f *fakeProc) Wait() error           { return nil }
func (f *fakeProc) Kill()                 { f.outW.Close() }

func start(t *testing.T, prev []Event) (*Session, *fakeProc) {
	f := newFake()
	s, err := Start(context.Background(), func(context.Context, Options) (Proc, error) { return f, nil }, Options{}, prev, nil)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { f.outW.Close(); <-s.Done() })
	return s, f
}

func next(t *testing.T, c <-chan Event) Event {
	select {
	case e, ok := <-c:
		if !ok {
			t.Fatal("el canal se cerró")
		}
		return e
	case <-time.After(2 * time.Second):
		t.Fatal("no llegó el evento")
	}
	return Event{}
}

func TestEnviarPublicaElPromptYAbreElTurno(t *testing.T) {
	prev := []Event{{Seq: 1, Kind: "prompt", Data: json.RawMessage(`{"texto":"antes"}`)}}
	s, f := start(t, prev)
	_, sub, cancel, err := s.Subscribe(1)
	if err != nil {
		t.Fatal(err)
	}
	defer cancel()
	stdin := bufio.NewReader(f.inR)
	go s.Send("hola")
	if e := next(t, sub); e.Seq != 2 || e.Kind != "prompt" || !strings.Contains(string(e.Data), "hola") {
		t.Fatalf("primero el prompt, numerado después del historial: %+v", e)
	}
	ln, _ := stdin.ReadString('\n')
	if !strings.Contains(ln, `"type":"user"`) || !strings.Contains(ln, `"hola"`) {
		t.Fatalf("a claude le llega el mensaje: %s", ln)
	}
	if !s.Working() {
		t.Fatal("con el mensaje mandado, el turno está abierto")
	}
	io.WriteString(f.outW, `{"type":"system","subtype":"hook_started"}`+"\n"+`{"type":"result","session_id":"abc","is_error":false}`+"\n")
	if e := next(t, sub); e.Kind != "result" || e.Seq != 3 {
		t.Fatalf("el ruido no se publica y el result sí: %+v", e)
	}
	if s.Working() || s.ClaudeID() != "abc" {
		t.Fatalf("el result cierra el turno y deja el id: %v %q", s.Working(), s.ClaudeID())
	}
}

func TestSuscribirFueraDelBuffer(t *testing.T) {
	s, _ := start(t, []Event{{Seq: 10, Kind: "prompt"}})
	if _, _, _, err := s.Subscribe(3); err != ErrOutOfSync {
		t.Fatalf("desde 3 con el buffer en 10 hay que recargar: %v", err)
	}
	late, _, cancel, err := s.Subscribe(0)
	if err != nil || len(late) != 1 || late[0].Seq != 10 {
		t.Fatalf("desde 0 con el buffer en 10 es pedir todo: %v %v", late, err)
	}
	cancel()
}

func TestAlTerminarSeCierranLasSuscripciones(t *testing.T) {
	s, f := start(t, nil)
	_, sub, _, _ := s.Subscribe(0)
	f.outW.Close()
	select {
	case _, ok := <-sub:
		if ok {
			t.Fatal("no debía llegar nada")
		}
	case <-time.After(2 * time.Second):
		t.Fatal("el canal debía cerrarse")
	}
	if err := s.Send("x"); err != ErrClosed {
		t.Fatalf("con claude terminado no se puede mandar: %v", err)
	}
}

const sample = `{"type":"user","message":{"role":"user","content":"arreglá el test"},"uuid":"a"}
{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"text","text":"Miro."}]}}
{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"go test"}}]}}
{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"ok"}]}}
{"type":"user","isMeta":true,"message":{"role":"user","content":"interno"}}
{"type":"user","message":{"role":"user","content":"<command-name>/clear</command-name>"}}
{"type":"assistant","isSidechain":true,"message":{"id":"s","role":"assistant","content":[{"type":"text","text":"subagente"}]}}
{"type":"assistant","message":{"id":"m2","role":"assistant","content":[{"type":"text","text":"Listo."}]}}
{"type":"user","message":{"role":"user","content":"a medio escribir"`

func TestHistorialDelTranscript(t *testing.T) {
	p := filepath.Join(t.TempDir(), "s.jsonl")
	os.WriteFile(p, []byte(sample), 0o600)
	evs, err := History(p, 100)
	if err != nil {
		t.Fatal(err)
	}
	var kinds []string
	for i, e := range evs {
		kinds = append(kinds, e.Kind)
		if e.Seq != uint64(i+1) {
			t.Fatalf("numerados desde 1: %+v", evs)
		}
	}
	if strings.Join(kinds, ",") != "prompt,asistente,user,asistente" {
		t.Fatalf("tipos: %v", kinds)
	}
	if !strings.Contains(string(evs[1].Data), `"Miro."`) || !strings.Contains(string(evs[1].Data), `"tool_use"`) {
		t.Fatalf("los bloques del mismo mensaje van juntos: %s", evs[1].Data)
	}
	if evs, _ = History(p, 2); len(evs) != 2 || evs[0].Kind != "user" || evs[0].Seq != 1 {
		t.Fatalf("con tope quedan los últimos, renumerados: %+v", evs)
	}
	if evs, err = History(filepath.Join(t.TempDir(), "no.jsonl"), 10); err != nil || evs != nil {
		t.Fatalf("sin transcript no hay historial ni error: %v %v", evs, err)
	}
}
