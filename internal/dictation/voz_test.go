package dictation

import (
	"context"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func testTranscriber(t *testing.T) *Transcriber {
	t.Setenv("CPM_WHISPER_PY", filepath.Join(t.TempDir(), "no-hay-python"))
	t.Setenv("CPM_WHISPER_MODELS", t.TempDir())
	t.Setenv("CPM_VOZ_SECRETS", filepath.Join(t.TempDir(), "voz"))
	return New(t.TempDir(), nil)
}

func TestConfigValidate(t *testing.T) {
	// Campos vacíos (una sección de voz a medias) se completan. Fallback no: un false puede ser elegido, y un settings.json
	// sin la sección entera ya se lee sobre Defaults() (settings.Open), que lo trae prendido.
	var c Config
	want := Defaults()
	want.Fallback = false
	if err := c.Validate(); err != nil || c != want {
		t.Fatalf("vacío debía quedar en los valores de fábrica: %+v, %v", c, err)
	}
	for name, bad := range map[string]Config{
		"proveedor":   {Provider: "otro"},
		"modelo":      {Model: "../../etc"},
		"idioma":      {Lang: "es; rm"},
		"modelo groq": {GroqModel: "gpt"},
	} {
		if err := bad.Validate(); err == nil {
			t.Errorf("%s inválido debía fallar", name)
		}
	}
	ok := Config{Provider: "groq", Model: "large-v3-turbo", Lang: "auto"}
	if err := ok.Validate(); err != nil {
		t.Fatal(err)
	}
}

func TestGroqKeyNoSeMuestraYQuedaEn600(t *testing.T) {
	tr := testTranscriber(t)
	if tr.HasGroqKey() {
		t.Fatal("no debía haber key")
	}
	if err := tr.SetGroqKey("gsk_con espacio"); err == nil {
		t.Fatal("una key con espacios debía rechazarse")
	}
	if err := tr.SetGroqKey(" gsk_abc123 "); err != nil {
		t.Fatal(err)
	}
	st, err := os.Stat(tr.keyPath())
	if err != nil || st.Mode().Perm() != 0o600 {
		t.Fatalf("la key debía quedar con permisos 600: %v %v", st.Mode(), err)
	}
	if !tr.HasGroqKey() || tr.groqKey() != "gsk_abc123" {
		t.Fatal("la key no se leyó bien")
	}
	if err := tr.DeleteGroqKey(); err != nil || tr.HasGroqKey() {
		t.Fatal("la key debía borrarse")
	}
}

func audio(t *testing.T) string {
	p := filepath.Join(t.TempDir(), "a.webm")
	os.WriteFile(p, []byte("audio"), 0o600)
	return p
}

func TestTranscribeConGroq(t *testing.T) {
	var got struct{ auth, model, lang, file string }
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		got.auth = r.Header.Get("Authorization")
		r.ParseMultipartForm(1 << 20)
		got.model, got.lang = r.FormValue("model"), r.FormValue("language")
		if f, _, err := r.FormFile("file"); err == nil {
			b, _ := io.ReadAll(f)
			got.file = string(b)
		}
		io.WriteString(w, `{"text":" hola mundo "}`)
	}))
	defer srv.Close()
	old := groqURL
	groqURL = srv.URL
	defer func() { groqURL = old }()

	tr := testTranscriber(t)
	tr.SetGroqKey("gsk_abc")
	c := Defaults()
	c.Provider = "groq"
	text, err := tr.Transcribe(context.Background(), audio(t), c)
	if err != nil || text != "hola mundo" {
		t.Fatalf("dio %q, %v", text, err)
	}
	if got.auth != "Bearer gsk_abc" || got.model != "whisper-large-v3-turbo" || got.lang != "es" || got.file != "audio" {
		t.Fatalf("pedido a Groq inesperado: %+v", got)
	}
}

// Si Groq falla y no hay modelo local listo, el error dice qué pasó con Groq y no inventa un texto.
func TestGroqFallaSinLocalDevuelveElError(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(401)
		io.WriteString(w, `{"error":{"message":"Invalid API Key"}}`)
	}))
	defer srv.Close()
	old := groqURL
	groqURL = srv.URL
	defer func() { groqURL = old }()

	tr := testTranscriber(t)
	tr.SetGroqKey("gsk_mala")
	c := Defaults()
	c.Provider = "groq"
	_, err := tr.Transcribe(context.Background(), audio(t), c)
	if err == nil || !strings.Contains(err.Error(), "401") || strings.Contains(err.Error(), "gsk_mala") {
		t.Fatalf("error inesperado (ni la key debe aparecer): %v", err)
	}
}

func TestLocalSinModeloAvisa(t *testing.T) {
	tr := testTranscriber(t)
	if _, err := tr.Transcribe(context.Background(), audio(t), Defaults()); err == nil || !strings.Contains(err.Error(), "Ajustes") {
		t.Fatalf("debía avisar que falta el modelo: %v", err)
	}
}

func TestModeloDescargadoYBorrado(t *testing.T) {
	tr := testTranscriber(t)
	m := findModel("small")
	snap := filepath.Join(tr.cacheDir(m), "snapshots", "abc")
	os.MkdirAll(snap, 0o700)
	os.WriteFile(filepath.Join(snap, "model.bin"), []byte("x"), 0o600)
	if !tr.downloaded(m) {
		t.Fatal("debía verse descargado")
	}
	if err := tr.DeleteModel("small", "small"); err == nil {
		t.Fatal("el modelo en uso no debía borrarse")
	}
	if err := tr.DeleteModel("small", "large-v3"); err != nil || tr.downloaded(m) {
		t.Fatalf("debía borrarse: %v", err)
	}
	if err := tr.DeleteModel("../x", ""); err == nil {
		t.Fatal("un id fuera del catálogo debía rechazarse")
	}
}

// Caché nueva de huggingface_hub: el modelo enlaza a blobs compartidos. Borrarlo libera los suyos y deja los que usa otro.
func TestBorrarSueltaBlobsCompartidos(t *testing.T) {
	tr := testTranscriber(t)
	m := findModel("small")
	dir := tr.cacheDir(m)
	repo := filepath.Base(dir)
	shared := filepath.Join(tr.models, "blobs", "42")
	os.MkdirAll(shared, 0o700)
	solo, ambos := filepath.Join(shared, "solo"), filepath.Join(shared, "ambos")
	os.WriteFile(solo, []byte("12345"), 0o600)
	os.WriteFile(solo+".refs", []byte(repo+"/blobs/a\n"), 0o600)
	os.WriteFile(ambos, []byte("123"), 0o600)
	os.WriteFile(ambos+".refs", []byte(repo+"/blobs/b\nmodels--otro--modelo/blobs/b\n"), 0o600)
	os.MkdirAll(filepath.Join(dir, "blobs"), 0o700)
	os.Symlink(solo, filepath.Join(dir, "blobs", "a"))
	os.Symlink(ambos, filepath.Join(dir, "blobs", "b"))
	snap := filepath.Join(dir, "snapshots", "x")
	os.MkdirAll(snap, 0o700)
	os.Symlink("../../blobs/a", filepath.Join(snap, "model.bin"))
	os.Symlink("../../blobs/b", filepath.Join(snap, "config.json"))

	if !tr.downloaded(m) || dirSize(dir) != 8 {
		t.Fatalf("debía verse descargado y pesar 8 bytes siguiendo los enlaces: %v %d", tr.downloaded(m), dirSize(dir))
	}
	if err := tr.DeleteModel("small", ""); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(solo); !os.IsNotExist(err) {
		t.Fatal("el blob propio debía borrarse")
	}
	b, err := os.ReadFile(ambos + ".refs")
	if _, e := os.Stat(ambos); e != nil || err != nil || string(b) != "models--otro--modelo/blobs/b\n" {
		t.Fatalf("el blob de otro modelo debía quedar con su ref: %q %v %v", b, err, e)
	}
}
