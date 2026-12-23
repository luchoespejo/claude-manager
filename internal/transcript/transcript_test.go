package transcript

import (
	"strings"
	"testing"
)

// Dos formas en que un mensaje del celular llegaba al historial y la app lo daba por perdido.
func TestParseLineMensajesDelCelular(t *testing.T) {
	// 1) Texto largo: Claude Code lo guarda envuelto en <pasted_content>.
	largo := `{"type":"user","uuid":"u1","message":{"content":"\n\n<pasted_content id=\"f421\">\nAna, gracias.\nTe dejo comentarios.\n</pasted_content>\n"}}`
	it := ParseLine([]byte(largo))
	if len(it) != 1 || it[0].Role != "user" || it[0].Text != "Ana, gracias.\nTe dejo comentarios." {
		t.Fatalf("texto largo mal leído: %+v", it)
	}
	// 2) Mensaje mandado mientras Claude trabaja: queda como adjunto «queued_command».
	cola := `{"type":"attachment","uuid":"a1","attachment":{"type":"queued_command","prompt":"seguí con lo otro"}}`
	it = ParseLine([]byte(cola))
	if len(it) != 1 || it[0].Role != "user" || it[0].Text != "seguí con lo otro" || it[0].ID != "a1" {
		t.Fatalf("mensaje en cola mal leído: %+v", it)
	}
	// Otros adjuntos y etiquetas internas siguen sin mostrarse.
	for _, l := range []string{
		`{"type":"attachment","uuid":"a2","attachment":{"type":"hook_success"}}`,
		`{"type":"user","uuid":"u2","message":{"content":"<system-reminder>x</system-reminder>"}}`,
		`{"type":"queue-operation","operation":"enqueue","content":"seguí con lo otro"}`,
	} {
		if it := ParseLine([]byte(l)); len(it) != 0 {
			t.Fatalf("no debía mostrarse: %s -> %+v", l, it)
		}
	}
}

func TestParseLineFiltraLoInterno(t *testing.T) {
	lines := []string{
		`{"type":"user","uuid":"u1","message":{"content":"hola"}}`,
		`{"type":"user","uuid":"u2","isMeta":true,"message":{"content":"interno"}}`,
		`{"type":"user","uuid":"u3","message":{"content":[{"type":"text","text":"<system-reminder>x</system-reminder>"}]}}`,
		`{"type":"user","uuid":"u4","message":{"content":"<command-name>/clear</command-name>"}}`,
		`{"type":"assistant","uuid":"a1","message":{"content":[{"type":"text","text":"dale"},{"type":"tool_use","name":"Bash","input":{"command":"ls   -la"}}]}}`,
		`{"type":"assistant","uuid":"a2","isSidechain":true,"message":{"content":[{"type":"text","text":"subagente"}]}}`,
		`basura`,
	}
	var got []string
	for _, l := range lines {
		for _, it := range ParseLine([]byte(l)) {
			got = append(got, it.Role+":"+it.Name+":"+it.Text)
		}
	}
	want := "user::hola|user::/clear|assistant::dale|tool:Bash:ls -la"
	if strings.Join(got, "|") != want {
		t.Fatalf("esperaba %s, dio %s", want, strings.Join(got, "|"))
	}
}
