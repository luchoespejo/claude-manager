package notify

import (
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestAlertsValidate(t *testing.T) {
	ok := Defaults()
	if err := ok.Validate(); err != nil {
		t.Fatal(err)
	}
	for name, mut := range map[string]func(*Config){
		"servidor sin esquema": func(c *Config) { c.NtfyServer = "ntfy.sh" },
		"servidor file://":     func(c *Config) { c.NtfyServer = "file:///etc/passwd" },
		"tema con barra":       func(c *Config) { c.NtfyTopic = "a/b" },
		"tope negativo":        func(c *Config) { c.MemMB = -1 },
		"celular sin tema":     func(c *Config) { c.Phone = true },
	} {
		c := Defaults()
		mut(&c)
		if c.Validate() == nil {
			t.Errorf("%s debía fallar", name)
		}
	}
}

func TestPhoneNotifyBody(t *testing.T) {
	var got map[string]any
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		b, _ := io.ReadAll(r.Body)
		json.Unmarshal(b, &got)
	}))
	defer srv.Close()
	cfg := Defaults()
	cfg.Phone, cfg.NtfyServer, cfg.NtfyTopic = true, srv.URL, "tema-largo"
	if err := Phone(cfg, "❗ Personal · mproj: pide permiso", "attention", false); err != nil {
		t.Fatal(err)
	}
	if got["topic"] != "tema-largo" || got["priority"] != float64(4) || !strings.Contains(got["message"].(string), "mproj") {
		t.Fatalf("cuerpo inesperado: %v", got)
	}
	cfg.PhoneDetail = false
	Phone(cfg, "❗ Personal · mproj: pide permiso", "attention", false)
	if strings.Contains(got["message"].(string), "mproj") {
		t.Fatalf("sin detalle no debía decir la carpeta: %v", got["message"])
	}
}
