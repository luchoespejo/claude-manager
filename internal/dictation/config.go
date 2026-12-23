package dictation

import (
	"errors"
	"regexp"
)

// Config es la parte de los ajustes que decide cómo se transcribe: con qué proveedor, qué modelo local y en qué idioma.
// Vive en settings.json (Settings.Voice); la key de Groq no: va aparte, en ~/privado/voz (ver groq.go).
type Config struct {
	Provider  string `json:"provider"`  // local | groq
	Model     string `json:"model"`     // modelo local, uno del catálogo (Catalog)
	Lang      string `json:"lang"`      // código ISO-639-1 (es, en…) o auto
	Fallback  bool   `json:"fallback"`  // si Groq falla, transcribir con el modelo local
	GroqModel string `json:"groqModel"` // whisper-large-v3-turbo | whisper-large-v3
}

// Defaults es lo que había antes de que existiera la configuración: local con large-v3 en español.
func Defaults() Config {
	return Config{Provider: "local", Model: "large-v3", Lang: "es", Fallback: true, GroqModel: "whisper-large-v3-turbo"}
}

var langRe = regexp.MustCompile(`^[a-z]{2,3}$`)

// groqModels son los modelos de transcripción que ofrece Groq (console.groq.com, API de audio).
var groqModels = map[string]bool{"whisper-large-v3-turbo": true, "whisper-large-v3": true}

// Validate revisa la configuración. Un ajuste viejo sin la sección de voz llega vacío: se completa con los valores de fábrica.
func (c *Config) Validate() error {
	d := Defaults()
	if c.Provider == "" {
		c.Provider = d.Provider
	}
	if c.Model == "" {
		c.Model = d.Model
	}
	if c.Lang == "" {
		c.Lang = d.Lang
	}
	if c.GroqModel == "" {
		c.GroqModel = d.GroqModel
	}
	switch {
	case c.Provider != "local" && c.Provider != "groq":
		return errors.New("proveedor de voz inválido (local o groq)")
	case findModel(c.Model) == nil:
		return errors.New("modelo de voz desconocido")
	case c.Lang != "auto" && !langRe.MatchString(c.Lang):
		return errors.New("idioma de dictado inválido")
	case !groqModels[c.GroqModel]:
		return errors.New("modelo de Groq desconocido")
	}
	return nil
}
