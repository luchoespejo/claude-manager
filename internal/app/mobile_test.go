package app

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/luchoespejo/claude-manager/internal/attach"
	"github.com/luchoespejo/claude-manager/internal/transcript"
)

func TestTrustPromptDetection(t *testing.T) {
	app, _ := testApp(t)
	dialog := "\x1b[1m Do you trust the files in this folder?\x1b[0m\r\n ❯ 1. Yes, I trust this folder\r\n   2. No, exit\r\n Enter to confirm · Esc to cancel"
	s := &Session{app: app, SessionInfo: SessionInfo{ID: "t", Kind: "claude", Cwd: "/tmp/proyecto-x"}}
	s.term.Reset([]byte(dialog))
	if s.screenPrompt() != "trust" || s.trustSelection() != "yes" {
		t.Fatalf("prompt=%q sel=%q", s.screenPrompt(), s.trustSelection())
	}
	marcado := strings.Replace(dialog, "❯ 1. Yes", "  1. Yes", 1)
	s.term.Reset([]byte(strings.Replace(marcado, "  2. No, exit", "❯ 2. No, exit", 1)))
	if s.trustSelection() != "no" {
		t.Fatalf("debía ver marcado 'No, exit', dio %q", s.trustSelection())
	}
	// Ya contestado: se dibujó la bienvenida después del diálogo.
	s.term.Reset(append([]byte(dialog), []byte("\r\n Claude Code v2.1.302 Welcome back")...))
	if s.screenPrompt() != "" {
		t.Fatalf("con la bienvenida ya no hay diálogo, dio %q", s.screenPrompt())
	}
	// Con conversación en marcha las pantallas llegan por hooks.
	s.term.Reset([]byte(dialog))
	s.ClaudeSession = "abc"
	if s.screenPrompt() != "" {
		t.Fatal("con conversación no se mira la pantalla")
	}
}

func TestLastTextAndCommands(t *testing.T) {
	dir := t.TempDir()
	f := filepath.Join(dir, "c.jsonl")
	os.WriteFile(f, []byte(`{"type":"user","uuid":"u","message":{"content":"pregunta"}}`+"\n"+`{"type":"assistant","uuid":"a","message":{"content":[{"type":"text","text":"respuesta  larga"}]}}`+"\n"), 0o644)
	if got := transcript.LastText(f, 160); got != "respuesta larga" {
		t.Fatalf("dio %q", got)
	}
}

func TestImageExtByMagicBytes(t *testing.T) {
	for want, b := range map[string][]byte{
		".png":  []byte("\x89PNG\r\n\x1a\nxxxx"),
		".jpg":  []byte("\xff\xd8\xff\xe0xxxx"),
		".gif":  []byte("GIF89a.."),
		".webp": []byte("RIFF\x00\x00\x00\x00WEBPxxxx"),
		"":      []byte("<svg onload=alert(1)>"),
	} {
		if got := attach.ImageExt(b); got != want {
			t.Errorf("%q: esperaba %q, dio %q", b[:4], want, got)
		}
	}
}

func TestDesktopText(t *testing.T) {
	d := desktopText("/opt/cm/claude-manager", 8790, "/x/icon.png", "una-clase")
	for _, want := range []string{"Exec=/opt/cm/claude-manager -abrir -port 8790", "Icon=/x/icon.png", "StartupWMClass=una-clase", "Terminal=false"} {
		if !strings.Contains(d, want) {
			t.Errorf("falta %q en:\n%s", want, d)
		}
	}
}
