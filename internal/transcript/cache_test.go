package transcript

import (
	"os"
	"path/filepath"
	"testing"
)

func escribirTranscript(t *testing.T, lineas ...string) string {
	t.Helper()
	p := filepath.Join(t.TempDir(), "c.jsonl")
	s := ""
	for _, l := range lineas {
		s += l + "\n"
	}
	if err := os.WriteFile(p, []byte(s), 0o600); err != nil {
		t.Fatal(err)
	}
	return p
}

func TestReadCacheUsaLaUltimaRespuestaYLaDuracionDeLaQueEscribio(t *testing.T) {
	p := escribirTranscript(t,
		`{"type":"user","message":{"content":"hola"}}`,
		`{"timestamp":"2026-10-24T03:00:00.000Z","message":{"usage":{"cache_read_input_tokens":0,"cache_creation_input_tokens":900,"cache_creation":{"ephemeral_1h_input_tokens":900,"ephemeral_5m_input_tokens":0}}}}`,
		`{"timestamp":"2026-10-24T03:10:00.000Z","message":{"usage":{"cache_read_input_tokens":900,"cache_creation_input_tokens":0,"cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0}}}}`,
	)
	c := ReadCache(p)
	if c == nil {
		t.Fatal("debía haber caché")
	}
	if c.Tokens != 900 || c.TTL != 3600 {
		t.Fatalf("tokens/ttl mal: %+v", c)
	}
	if c.At != 1792811400000 {
		t.Fatalf("debía tomar la hora de la última respuesta (03:10): %d", c.At)
	}
}

func TestReadCacheSinDatosOSinArchivo(t *testing.T) {
	if ReadCache(filepath.Join(t.TempDir(), "no-existe.jsonl")) != nil {
		t.Fatal("sin archivo no hay caché")
	}
	if ReadCache(escribirTranscript(t, `{"type":"user"}`)) != nil {
		t.Fatal("sin uso no hay caché")
	}
}

func TestReadCacheAsumeElPlazoCortoSiNoSabeLaDuracion(t *testing.T) {
	p := escribirTranscript(t,
		`{"timestamp":"2026-10-24T03:10:00Z","message":{"usage":{"cache_read_input_tokens":500,"cache_creation_input_tokens":0,"cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0}}}}`)
	if c := ReadCache(p); c == nil || c.TTL != 300 {
		t.Fatalf("debía asumir 300 s: %+v", c)
	}
}
