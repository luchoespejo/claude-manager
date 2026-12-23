package profiles

import (
	"context"
	"encoding/json"
	"os"
	"os/exec"
	"sync"
	"time"
)

// AuthInfo es lo que se muestra de una cuenta en el selector: el plan y quién es. `claude auth status`
// no devuelve claves ni tokens; igual solo se guardan estos campos.
type AuthInfo struct {
	Plan   string `json:"plan"`
	Email  string `json:"email"`
	Org    string `json:"org"`
	Logged bool   `json:"loggedIn"`
	at     time.Time
}

var (
	authMu    sync.Mutex
	authCache = map[string]AuthInfo{}
)

// Auth pregunta a claude por la cuenta de esa carpeta. Tarda cerca de un segundo, así que se guarda 10 min.
func Auth(p Profile) (AuthInfo, error) {
	authMu.Lock()
	if c, ok := authCache[p.ConfigDir]; ok && time.Since(c.at) < 10*time.Minute {
		authMu.Unlock()
		return c, nil
	}
	authMu.Unlock()
	bin, err := exec.LookPath("claude")
	if err != nil {
		return AuthInfo{}, err
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, bin, "auth", "status", "--json")
	cmd.Env = append(os.Environ(), "CLAUDE_CONFIG_DIR="+p.ConfigDir)
	out, err := cmd.Output()
	if err != nil {
		return AuthInfo{}, err
	}
	var raw struct {
		LoggedIn bool   `json:"loggedIn"`
		Email    string `json:"email"`
		OrgName  string `json:"orgName"`
		Sub      string `json:"subscriptionType"`
	}
	if err := json.Unmarshal(out, &raw); err != nil {
		return AuthInfo{}, err
	}
	info := AuthInfo{Plan: raw.Sub, Email: raw.Email, Org: raw.OrgName, Logged: raw.LoggedIn, at: time.Now()}
	authMu.Lock()
	authCache[p.ConfigDir] = info
	authMu.Unlock()
	return info, nil
}
