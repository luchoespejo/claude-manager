package dictation

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"mime/multipart"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"time"
)

// Groq transcribe con Whisper en su nube, por una API compatible con la de OpenAI. Es mucho más rápido que el modelo local en
// CPU, a cambio de que el audio salga de la PC. La key es un secreto: vive en ~/privado/voz/groq.env (permisos 600, fuera de
// ~/code), nunca en settings.json ni en lo que ve la pantalla, que solo sabe si hay una guardada.

// groqURL es variable solo para que los tests apunten a un servidor falso.
var groqURL = "https://api.groq.com/openai/v1/audio/transcriptions"

var groqClient = &http.Client{Timeout: 60 * time.Second}

func (t *Transcriber) keyPath() string { return filepath.Join(t.secrets, "groq.env") }

func (t *Transcriber) groqKey() string {
	b, err := os.ReadFile(t.keyPath())
	if err != nil {
		return ""
	}
	for _, ln := range strings.Split(string(b), "\n") {
		if v, ok := strings.CutPrefix(strings.TrimSpace(ln), "GROQ_API_KEY="); ok {
			return v
		}
	}
	return ""
}

// HasGroqKey dice si hay una key guardada, sin devolverla.
func (t *Transcriber) HasGroqKey() bool { return t.groqKey() != "" }

// SetGroqKey guarda la key. Se valida la forma, no que ande: para eso está TestGroq.
func (t *Transcriber) SetGroqKey(key string) error {
	key = strings.TrimSpace(key)
	if key == "" || len(key) > 300 || strings.ContainsAny(key, " \t\r\n=") {
		return errors.New("la key de Groq no tiene un formato válido")
	}
	if err := os.MkdirAll(t.secrets, 0o700); err != nil {
		return err
	}
	return os.WriteFile(t.keyPath(), []byte("GROQ_API_KEY="+key+"\n"), 0o600)
}

// DeleteGroqKey borra la key guardada.
func (t *Transcriber) DeleteGroqKey() error {
	if err := os.Remove(t.keyPath()); err != nil && !os.IsNotExist(err) {
		return err
	}
	return nil
}

// transcribeGroq manda el audio a Groq y devuelve el texto. El error nunca incluye la key.
func (t *Transcriber) transcribeGroq(ctx context.Context, path string, c Config) (string, error) {
	key := t.groqKey()
	if key == "" {
		return "", errors.New("no hay key de Groq guardada")
	}
	f, err := os.Open(path)
	if err != nil {
		return "", err
	}
	defer f.Close()
	var body bytes.Buffer
	w := multipart.NewWriter(&body)
	w.WriteField("model", c.GroqModel)
	w.WriteField("response_format", "json")
	if c.Lang != "auto" {
		w.WriteField("language", c.Lang)
	}
	part, err := w.CreateFormFile("file", filepath.Base(path))
	if err != nil {
		return "", err
	}
	if _, err := io.Copy(part, f); err != nil {
		return "", err
	}
	w.Close()
	req, err := http.NewRequestWithContext(ctx, "POST", groqURL, &body)
	if err != nil {
		return "", err
	}
	req.Header.Set("Authorization", "Bearer "+key)
	req.Header.Set("Content-Type", w.FormDataContentType())
	res, err := groqClient.Do(req)
	if err != nil {
		return "", fmt.Errorf("Groq no respondió: %w", err)
	}
	defer res.Body.Close()
	raw, _ := io.ReadAll(io.LimitReader(res.Body, 1<<20))
	var out struct {
		Text  string `json:"text"`
		Error struct {
			Message string `json:"message"`
		} `json:"error"`
	}
	json.Unmarshal(raw, &out)
	if res.StatusCode != http.StatusOK {
		msg := out.Error.Message
		if msg == "" {
			msg = http.StatusText(res.StatusCode)
		}
		return "", fmt.Errorf("Groq respondió %d: %s", res.StatusCode, msg)
	}
	return strings.TrimSpace(out.Text), nil
}
