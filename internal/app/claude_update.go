package app

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

// Actualizar Claude Code desde Ajustes. Solo cubre la instalación con mise (la que usa esta máquina): con otro instalador
// la interfaz muestra la versión pero no ofrece el botón, porque no sabríamos qué comando correr.
// Actualizar no toca las sesiones abiertas: siguen con el binario viejo hasta que se reinician. Eso lo decide la interfaz,
// que primero muestra cuáles están trabajando y pide confirmación.

// ClaudeVersion es lo que ve Ajustes: qué hay instalado y si hay algo más nuevo.
type ClaudeVersion struct {
	Installed string `json:"installed"`
	Latest    string `json:"latest,omitempty"` // vacío si no hay nada más nuevo (o no se pudo consultar)
	CanUpdate bool   `json:"canUpdate"`        // claude lo instaló mise y mise está disponible
}

var claudeUpdateMu sync.Mutex

// parseMiseOutdated saca la versión instalada y la última de la salida de `mise outdated claude --json`. Sin nada
// desactualizado mise imprime {}.
func parseMiseOutdated(out []byte) (current, latest string) {
	var m map[string]struct {
		Current string `json:"current"`
		Latest  string `json:"latest"`
	}
	if json.Unmarshal(out, &m) != nil {
		return "", ""
	}
	if t, ok := m["claude"]; ok {
		return t.Current, t.Latest
	}
	return "", ""
}

// versionNumber toma el número de «2.1.319 (Claude Code)».
func versionNumber(out string) string {
	f := strings.Fields(out)
	if len(f) == 0 {
		return ""
	}
	return f[0]
}

func claudeViaMise() bool {
	if _, err := exec.LookPath("mise"); err != nil {
		return false
	}
	p, err := exec.LookPath("claude")
	if err != nil {
		return false
	}
	if r, err := filepath.EvalSymlinks(p); err == nil {
		p = r
	}
	return strings.Contains(filepath.ToSlash(p), "/mise/")
}

func installedClaude(ctx context.Context) string {
	out, err := exec.CommandContext(ctx, "claude", "--version").Output()
	if err != nil {
		return ""
	}
	return versionNumber(string(out))
}

func (a *App) apiClaudeVersion(w http.ResponseWriter, r *http.Request) {
	ctx, cancel := context.WithTimeout(r.Context(), 30*time.Second)
	defer cancel()
	v := ClaudeVersion{Installed: installedClaude(ctx), CanUpdate: claudeViaMise()}
	if v.CanUpdate {
		if out, err := exec.CommandContext(ctx, "mise", "outdated", "claude", "--json").Output(); err == nil {
			if _, latest := parseMiseOutdated(out); latest != "" && latest != v.Installed {
				v.Latest = latest
			}
		}
	}
	writeJSON(w, v)
}

func (a *App) apiClaudeUpdate(w http.ResponseWriter, r *http.Request) {
	if !claudeViaMise() {
		httpErr(w, errors.New("Claude Code no está instalado con mise: actualizalo con el mismo instalador que usaste"), http.StatusConflict)
		return
	}
	if !claudeUpdateMu.TryLock() {
		httpErr(w, errors.New("ya hay una actualización en curso"), http.StatusConflict)
		return
	}
	defer claudeUpdateMu.Unlock()
	ctx, cancel := context.WithTimeout(r.Context(), 5*time.Minute)
	defer cancel()
	if out, err := exec.CommandContext(ctx, "mise", "upgrade", "claude").CombinedOutput(); err != nil {
		msg := strings.TrimSpace(string(out))
		if msg == "" {
			msg = err.Error()
		}
		httpErr(w, errors.New(msg), http.StatusInternalServerError)
		return
	}
	writeJSON(w, ClaudeVersion{Installed: installedClaude(ctx), CanUpdate: true})
}
