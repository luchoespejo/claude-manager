package notify

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/url"
	"os/exec"
	"regexp"
	"runtime"
	"strings"
	"time"

	"github.com/luchoespejo/claude-manager/internal/idioma"
)

// Avisos cuando una sesión termina, falla o te necesita: notificación del escritorio y aviso al celular por ntfy. Se
// configuran en Ajustes y solo se cambian desde la PC. Este paquete no sabe de sesiones ni de ajustes: recibe la
// configuración y el texto ya armado.

type Config struct {
	Native        bool   `json:"native"`        // notificación del escritorio
	OnDone        bool   `json:"onDone"`        // avisar cuando termina
	OnAttention   bool   `json:"onAttention"`   // avisar cuando te necesita
	OnError       bool   `json:"onError"`       // avisar cuando falla
	MemMB         int    `json:"memMb"`         // avisar si una sesión pasa de estos MB; 0 = no avisar
	OnlyUnfocused bool   `json:"onlyUnfocused"` // la notificación del escritorio solo si no estás mirando la ventana
	Phone         bool   `json:"phone"`         // aviso al celular por ntfy
	NtfyServer    string `json:"ntfyServer"`
	NtfyTopic     string `json:"ntfyTopic"`   // es el "secreto": quien lo sepa ve los avisos
	PhoneDetail   bool   `json:"phoneDetail"` // false: el aviso del celular no dice cuál sesión ni qué pasó
}

// Defaults es la configuración inicial: avisos del escritorio activos y el celular apagado.
func Defaults() Config {
	return Config{Native: true, OnDone: true, OnAttention: true, OnError: true, MemMB: 2560, OnlyUnfocused: true,
		NtfyServer: "https://ntfy.sh", PhoneDetail: true}
}

var ntfyTopicRe = regexp.MustCompile(`^[A-Za-z0-9_-]{0,64}$`)

// Validate normaliza y valida la configuración: la URL de ntfy tiene que ser http o https y el tema solo admite letras, números, guion y guion bajo.
func (c *Config) Validate() error {
	c.NtfyServer = strings.TrimRight(strings.TrimSpace(c.NtfyServer), "/")
	c.NtfyTopic = strings.TrimSpace(c.NtfyTopic)
	if u, err := url.Parse(c.NtfyServer); err != nil || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
		return errors.New("el servidor de ntfy tiene que ser una URL http o https")
	}
	if !ntfyTopicRe.MatchString(c.NtfyTopic) {
		return errors.New("el tema de ntfy solo admite letras, números, guion y guion bajo")
	}
	if c.MemMB != 0 && (c.MemMB < 256 || c.MemMB > 1<<20) {
		return errors.New("el tope de memoria va de 256 MB a 1 TB, o 0 para no avisar")
	}
	if c.Phone && c.NtfyTopic == "" {
		return errors.New("falta el tema de ntfy")
	}
	return nil
}

// Wants dice si el tipo de aviso (done, attention, error, memory) está activado.
func (c Config) Wants(kind string) bool {
	switch kind {
	case "done":
		return c.OnDone
	case "attention":
		return c.OnAttention
	case "error":
		return c.OnError
	case "memory":
		return c.MemMB > 0
	}
	return true
}

var (
	phoneTags    = map[string]string{"done": "white_check_mark", "attention": "warning", "error": "x", "jira": "ticket", "memory": "warning"}
	phoneGeneric = map[string]string{"done": "Una sesión de Claude terminó", "attention": "Una sesión de Claude te necesita", "error": "Una sesión de Claude falló", "jira": "Hay novedades en Jira", "memory": "Una sesión de Claude usa mucha memoria"}
)

// Desktop usa la notificación del sistema. Una que falla nunca tira el servidor.
func Desktop(title, msg string) {
	if r := []rune(msg); len(r) > 200 {
		msg = string(r[:200])
	}
	var cmd *exec.Cmd
	switch runtime.GOOS {
	case "linux":
		cmd = exec.Command("notify-send", "-a", "Claude Manager", title, msg)
	case "darwin":
		cmd = exec.Command("osascript", "-e", fmt.Sprintf("display notification %q with title %q", msg, title))
	default:
		desktopOther(title, msg) // Windows; el resto no tiene aviso del sistema
		return
	}
	cmd.Run()
}

// Phone publica en ntfy en JSON (no en cabeceras) para que los acentos y emojis lleguen bien.
func Phone(cfg Config, msg, kind string, ingles bool) error {
	if cfg.NtfyTopic == "" {
		return errors.New("falta el tema de ntfy")
	}
	if !cfg.PhoneDetail {
		msg = phoneGeneric[kind]
		if msg == "" {
			msg = "Aviso de Claude Manager"
		}
		msg = idioma.Decir(ingles, msg)
	}
	prio := 3
	if kind == "attention" {
		prio = 4
	}
	body, _ := json.Marshal(map[string]any{"topic": cfg.NtfyTopic, "title": "Claude Manager", "message": msg,
		"priority": prio, "tags": []string{phoneTags[kind]}})
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, "POST", cfg.NtfyServer, bytes.NewReader(body))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return fmt.Errorf("no pude contactar a ntfy: %w", err)
	}
	resp.Body.Close()
	if resp.StatusCode >= 300 {
		return fmt.Errorf("ntfy respondió %d", resp.StatusCode)
	}
	return nil
}
