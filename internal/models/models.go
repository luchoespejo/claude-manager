// Package models arma la lista de modelos que ofrece una cuenta de Claude. Lee solo archivos que Claude Code ya dejó en la
// carpeta de la cuenta (sin credenciales y sin llamadas a la API); los handlers están en app.
package models

import (
	"encoding/json"
	"github.com/luchoespejo/claude-manager/internal/model"
	"os"
	"path/filepath"
	"strings"
)

func readJSONFile(path string, v any) {
	if b, err := os.ReadFile(path); err == nil {
		json.Unmarshal(b, v)
	}
}

type Option struct {
	Value         string   `json:"value"` // lo que va en --model ("" = el de la cuenta)
	Label         string   `json:"label"`
	Description   string   `json:"description"`
	Section       string   `json:"section,omitempty"` // main | overflow, como en /model
	Context       int      `json:"context,omitempty"`
	MaxOutput     int      `json:"maxOutput,omitempty"`
	Efforts       []string `json:"efforts,omitempty"`
	DefaultEffort string   `json:"defaultEffort,omitempty"`
	Fast          bool     `json:"fast,omitempty"`
	Family        string   `json:"family,omitempty"`
}

// catalogFile es lo que Claude Code guarda en <cuenta>/cache/model-catalog/<id>-cc.json: el mismo
// catálogo que muestra /model. Se lee solo lo que sirve; el resto del archivo ni se carga.
type catalogFile struct {
	FetchedAt int64 `json:"fetchedAt"`
	Catalog   struct {
		Config struct {
			Models []struct {
				ID          string `json:"id"`
				Name        string `json:"name"`
				Description string `json:"description"`
				Section     string `json:"section"`
				FastMode    *struct {
					Type string `json:"type"`
				} `json:"fast_mode"`
				Runtime struct {
					MaxInput      int      `json:"max_input_tokens"`
					MaxOutput     int      `json:"max_output_tokens"`
					EffortLevels  []string `json:"effort_levels"`
					DefaultEffort string   `json:"default_effort"`
					Family        string   `json:"family"`
				} `json:"runtime"`
			} `json:"models"`
		} `json:"config"`
		State struct {
			Model string `json:"model"`
		} `json:"state"`
	} `json:"catalog"`
}

// Catalog devuelve los modelos de la cuenta según el catálogo más reciente que dejó claude.
// Sin credenciales y sin red: si la cuenta nunca abrió claude, no hay archivo y devuelve ok=false.
func Catalog(configDir string) (models []Option, current string, fetched int64, ok bool) {
	files, _ := filepath.Glob(filepath.Join(configDir, "cache", "model-catalog", "*-cc.json"))
	for _, f := range files {
		var c catalogFile
		readJSONFile(f, &c)
		if len(c.Catalog.Config.Models) == 0 || c.FetchedAt <= fetched {
			continue
		}
		fetched, current, models, ok = c.FetchedAt, c.Catalog.State.Model, nil, true
		for _, m := range c.Catalog.Config.Models {
			if !model.ValidModel(m.ID) {
				continue
			}
			var efforts []string
			for _, e := range m.Runtime.EffortLevels {
				if model.ValidEffort(e) {
					efforts = append(efforts, e)
				}
			}
			de := m.Runtime.DefaultEffort
			if !model.ValidEffort(de) {
				de = ""
			}
			models = append(models, Option{Value: m.ID, Label: m.Name, Description: m.Description, Section: m.Section,
				Context: m.Runtime.MaxInput, MaxOutput: m.Runtime.MaxOutput, Efforts: efforts, DefaultEffort: de,
				Fast: m.FastMode != nil && m.FastMode.Type != "", Family: m.Runtime.Family})
		}
	}
	return
}

// Aliases es la lista de una cuenta que nunca abrió claude (sin catálogo): los alias base más los modelos extra que la
// cuenta guarda en .claude.json, limitados por availableModels del settings.json si existe. También devuelve el modelo
// que la cuenta tiene elegido.
func Aliases(configDir string) (models []Option, current string) {
	var settings struct {
		Model           string   `json:"model"`
		AvailableModels []string `json:"availableModels"`
	}
	readJSONFile(filepath.Join(configDir, "settings.json"), &settings)
	var state struct {
		Extra []Option `json:"additionalModelOptionsCache"`
	}
	readJSONFile(filepath.Join(configDir, ".claude.json"), &state)

	list := []Option{
		{Value: "opus", Label: "Opus", Description: "La última versión de Opus", Section: "main"},
		{Value: "sonnet", Label: "Sonnet", Description: "La última versión de Sonnet", Section: "main"},
		{Value: "haiku", Label: "Haiku", Description: "La última versión de Haiku, la más rápida", Section: "main"},
	}
	seen := map[string]bool{}
	for _, m := range list {
		seen[m.Value] = true
	}
	for _, m := range state.Extra {
		if m.Value != "" && model.ValidModel(m.Value) && !seen[m.Value] {
			seen[m.Value] = true
			list = append(list, Option{Value: m.Value, Label: m.Label, Description: m.Description, Section: "main"})
		}
	}
	if len(settings.AvailableModels) > 0 {
		allowed := map[string]bool{}
		for _, m := range settings.AvailableModels {
			allowed[strings.ToLower(m)] = true
		}
		kept := list[:0]
		for _, m := range list {
			if allowed[strings.ToLower(m.Value)] || allowed[strings.ToLower(strings.TrimSuffix(m.Value, "[1m]"))] {
				kept = append(kept, m)
			}
		}
		list = kept
	}
	return list, settings.Model
}
