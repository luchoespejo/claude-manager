package app

import (
	"math"
	"net/http"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/transcript"
	"github.com/luchoespejo/claude-manager/internal/usage"
)

// LineStatus es lo que la statusline cuenta de una sesión.
type LineStatus struct {
	Model   string            `json:"model,omitempty"`
	Context *int              `json:"context,omitempty"` // % de la ventana de contexto usado
	Cache   *transcript.Cache `json:"cache,omitempty"`   // caché de prompt según la última respuesta (ver cache.go)
}

// apiStatusline recibe lo que Claude Code le pasa a la statusline (modelo, contexto y límites) y devuelve el texto que
// va abajo de su caja. Los límites de la cuenta los lleva internal/usage; lo de la sesión queda en Session.status.
func (a *App) apiStatusline(w http.ResponseWriter, r *http.Request) {
	s := a.State.session(r.Header.Get("X-Session"))
	var p struct {
		SessionID string `json:"session_id"`
		Model     struct {
			DisplayName string `json:"display_name"`
		} `json:"model"`
		Context struct {
			Used *float64 `json:"used_percentage"`
		} `json:"context_window"`
		Limits map[string]struct {
			Used     *float64 `json:"used_percentage"`
			ResetsAt any      `json:"resets_at"`
		} `json:"rate_limits"`
	}
	if s == nil || readJSON(r, &p) != nil {
		return
	}
	st := &LineStatus{Model: p.Model.DisplayName}
	if p.Context.Used != nil {
		c := int(math.Round(*p.Context.Used))
		st.Context = &c
	}

	// La caché sale del transcript, que se lee fuera del candado: es un archivo y puede tardar.
	s.mu.Lock()
	profile, cwd, conv := s.Profile, s.Cwd, s.ClaudeSession
	s.mu.Unlock()
	if conv == "" && !strings.ContainsAny(p.SessionID, `/\.`) {
		conv = p.SessionID // la statusline lo trae aunque la sesión todavía no lo haya anotado
	}
	if conv != "" {
		if pr, err := a.profile(profile); err == nil {
			st.Cache = transcript.ReadCache(transcript.Path(pr.ConfigDir, cwd, conv))
		}
	}

	changed := false
	s.mu.Lock()
	if s.status == nil || s.status.Model != st.Model || (s.status.Context == nil) != (st.Context == nil) ||
		(st.Context != nil && *s.status.Context != *st.Context) || (s.status.Cache == nil) != (st.Cache == nil) ||
		(st.Cache != nil && *s.status.Cache != *st.Cache) {
		s.status, changed = st, true
	}
	s.mu.Unlock()

	// Los límites no vienen hasta la primera respuesta de claude, ni en cuentas sin plan.
	readings := make(map[string]usage.Reading, len(p.Limits))
	for k, l := range p.Limits {
		readings[k] = usage.Reading{Used: l.Used, ResetsAt: l.ResetsAt}
	}
	// Lo que había antes de anotar, para detectar el paso al tope.
	before := map[string]float64{}
	for k := range readings {
		if v, ok := a.Usage.Pct(profile, k); ok {
			before[k] = v
		}
	}
	acc, limitChanged := a.Usage.Record(profile, readings)
	if limitChanged {
		a.limitAlert(s, profile, acc, before)
	}

	if changed || limitChanged {
		a.Hub.Changed()
	}
	w.Write([]byte(usage.Text(acc, st.Context)))
}

func (a *App) apiUsage(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, a.Usage.Snapshot())
}
