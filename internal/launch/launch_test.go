package launch

import (
	"encoding/json"
	"os"
	"runtime"
	"strings"
	"testing"
	"time"
)

func TestCommandMinimal(t *testing.T) {
	got := Command(Spec{HooksFile: "/r/hooks.json"})
	if got != "claude --settings '/r/hooks.json'" {
		t.Fatalf("dio %q", got)
	}
}

func TestCommandFull(t *testing.T) {
	got := Command(Spec{Resume: "abc", Fork: true, Name: "mi sesión", Model: "opus", Effort: "high",
		MCPFiles: []string{"/a.json", "/b c.json"}, OrchestratorMCP: "/o.json", OrchestratorGuide: "guía", Diagnostic: true, SkipPermissions: true,
		HooksFile: "/h.json", FirstArg: `"$(cat 'x')"`})
	want := `claude --resume 'abc' --fork-session --name 'mi sesión' --model 'opus' --effort high --mcp-config '/a.json' '/b c.json' ` +
		`--mcp-config '/o.json' --allowedTools 'mcp__cpm__*' --append-system-prompt 'guía' --safe-mode --dangerously-skip-permissions --settings '/h.json' "$(cat 'x')"`
	if got != want {
		t.Fatalf("dio\n%s\nquería\n%s", got, want)
	}
}

// Un valor raro nunca llega a la línea de comandos: el fork sin resume se ignora, y modelo o esfuerzo inválidos se descartan.
func TestCommandDropsUnsafeValues(t *testing.T) {
	got := Command(Spec{Fork: true, Model: "x; rm -rf ~", Effort: "high; ls", HooksFile: "h"})
	if strings.Contains(got, "--fork-session") || strings.Contains(got, "--model") || strings.Contains(got, "--effort") {
		t.Fatalf("no debía pasar nada de eso: %q", got)
	}
}

func TestQuote(t *testing.T) {
	if got := Quote(`it's`); got != `'it'\''s'` {
		t.Fatalf("dio %q", got)
	}
}

func TestRuntime(t *testing.T) {
	if !ValidRuntime("") || !ValidRuntime("lean") || ValidRuntime("raro") {
		t.Fatal("perfiles de arranque")
	}
	if RuntimeEnv("shell", "lean") != nil || RuntimeEnv("claude", "") != nil || len(RuntimeEnv("claude", "lean")) != 3 {
		t.Fatal("entorno del perfil")
	}
}

func TestHooksConfig(t *testing.T) {
	var cfg struct {
		Hooks map[string][]struct {
			Hooks []struct {
				URL     string `json:"url"`
				Timeout int    `json:"timeout"`
			} `json:"hooks"`
		} `json:"hooks"`
		StatusLine struct {
			Command string `json:"command"`
		} `json:"statusLine"`
		TUI string `json:"tui"`
	}
	if err := json.Unmarshal(HooksConfig(8790, "tok", "s1", true, 10*time.Minute), &cfg); err != nil {
		t.Fatal(err)
	}
	if len(cfg.Hooks) != len(hookEvents) || cfg.TUI != "fullscreen" {
		t.Fatalf("eventos o tui: %d %q", len(cfg.Hooks), cfg.TUI)
	}
	if h := cfg.Hooks["PermissionRequest"][0].Hooks[0]; h.Timeout != 630 || h.URL != "http://127.0.0.1:8790/hook" {
		t.Fatalf("el permiso espera a una persona: %+v", h)
	}
	if cfg.Hooks["Stop"][0].Hooks[0].Timeout != 5 {
		t.Fatal("los demás hooks son rápidos")
	}
	if !strings.Contains(cfg.StatusLine.Command, "Bearer tok") || !strings.Contains(cfg.StatusLine.Command, "X-Session: s1") {
		t.Fatalf("statusline: %s", cfg.StatusLine.Command)
	}
	if strings.Contains(string(HooksConfig(1, "t", "s", false, time.Second)), `"tui"`) {
		t.Fatal("sin fullscreen no va tui")
	}
}

func TestFirstMessageArg(t *testing.T) {
	dir := t.TempDir() + "/first"
	arg, err := FirstMessageArg(dir, "  -hola 'mundo'\nlínea 2  ")
	if err != nil {
		t.Fatal(err)
	}
	if !strings.HasPrefix(arg, `"$(cat '`) || !strings.HasSuffix(arg, `')"`) {
		t.Fatalf("arg: %s", arg)
	}
	path := strings.TrimSuffix(strings.TrimPrefix(arg, `"$(cat '`), `')"`)
	b, _ := os.ReadFile(path)
	if string(b) != "· -hola 'mundo'\nlínea 2" {
		t.Fatalf("contenido: %q", b)
	}
}

func TestRuntimeEnvLean(t *testing.T) {
	got := strings.Join(RuntimeEnv("claude", "lean"), " ")
	for _, want := range []string{"CLAUDE_CODE_MAX_TOOL_USE_CONCURRENCY=4", "MCP_SERVER_CONNECTION_BATCH_SIZE=1", "ENABLE_TOOL_SEARCH=true"} {
		if !strings.Contains(got, want) {
			t.Errorf("lean sin %s: %s", want, got)
		}
	}
}

// La app cuenta subagentes a partir de estos dos eventos: si no se registran, el contador queda en cero.
func TestHooksConfigRegistersSubagentEvents(t *testing.T) {
	b := string(HooksConfig(1, "t", "s", false, time.Second))
	for _, ev := range []string{"SubagentStart", "SubagentStop"} {
		if !strings.Contains(b, `"`+ev+`"`) {
			t.Errorf("falta el hook %s", ev)
		}
	}
}

// Entre sesiones: su MCP va con --mcp-config y solo las herramientas de lectura se permiten sin preguntar.
func TestCommandSessionsMCP(t *testing.T) {
	got := Command(Spec{SessionsMCP: "/s.json", AllowedTools: []string{"mcp__sesiones__leer"}, HooksFile: "/h.json"})
	want := `claude --mcp-config '/s.json' --allowedTools 'mcp__sesiones__leer' --settings '/h.json'`
	if got != want {
		t.Fatalf("dio\n%s\nquería\n%s", got, want)
	}
}

// El modo chat usa las mismas opciones que la terminal, como argv (sin comillas de shell) y en stream-json, sin primer mensaje.
func TestChatArgs(t *testing.T) {
	args := ChatArgs(Spec{Resume: "abc", Name: "mi sesión", OrchestratorMCP: "/o.json", HooksFile: "/h.json", FirstArg: `"$(cat x)"`})
	got := strings.Join(args, "|")
	for _, want := range []string{"-p|--input-format|stream-json|--output-format|stream-json", "--resume|abc", "--name|mi sesión",
		"--allowedTools|mcp__cpm__*", "--settings|/h.json"} {
		if !strings.Contains(got, want) {
			t.Errorf("falta %q en %s", want, got)
		}
	}
	if strings.Contains(got, "'") || strings.Contains(got, "cat x") {
		t.Fatalf("sin comillas de shell ni primer mensaje: %s", got)
	}
}

func TestModoDePermisos(t *testing.T) {
	cmd := func(sp Spec) string { return strings.Join(ChatArgs(sp), " ") }
	if got := cmd(Spec{HooksFile: "h"}); !strings.Contains(got, "--allow-dangerously-skip-permissions") || !strings.Contains(got, "--permission-mode auto") ||
		strings.Contains(got, "--dangerously-skip-permissions ") {
		t.Fatalf("sin modo elegido el chat arranca en automático, como la terminal, y deja pasar a Acceso total: %s", got)
	}
	if got := Command(Spec{HooksFile: "h"}); strings.Contains(got, "--permission-mode") {
		t.Fatalf("la terminal sin modo elegido arranca como siempre: %s", got)
	}
	if got := Command(Spec{PermMode: "default", HooksFile: "h"}); !strings.Contains(got, "--permission-mode default") {
		t.Fatalf("pedir aprobación elegido a mano se respeta al reiniciar: %s", got)
	}
	if got := cmd(Spec{PermMode: "acceptEdits", HooksFile: "h"}); !strings.Contains(got, "--permission-mode acceptEdits") {
		t.Fatalf("arranca en el modo elegido: %s", got)
	}
	if got := cmd(Spec{PermMode: "bypassPermissions", HooksFile: "h"}); !strings.Contains(got, "--dangerously-skip-permissions") || strings.Contains(got, "--permission-mode") {
		t.Fatalf("Acceso total es --dangerously-skip-permissions: %s", got)
	}
	if got := Command(Spec{PermMode: "plan; rm -rf", HooksFile: "h"}); strings.Contains(got, "--permission-mode") || strings.Contains(got, "allow-dangerously") {
		t.Fatalf("un modo inválido no pasa, y la terminal no lleva el permiso para Acceso total: %s", got)
	}
}

func TestHooksConfigDejaLeerLoPegado(t *testing.T) {
	var cfg struct {
		Permissions struct {
			Allow []string `json:"allow"`
		} `json:"permissions"`
	}
	json.Unmarshal(HooksConfig(1, "t", "s", false, time.Second, "/rt/pegado", "relativa"), &cfg)
	if runtime.GOOS == "windows" {
		return
	}
	if len(cfg.Permissions.Allow) != 1 || cfg.Permissions.Allow[0] != "Read(//rt/pegado/**)" {
		t.Fatalf("solo lectura de la carpeta, anclada en la raíz: %v", cfg.Permissions.Allow)
	}
	if strings.Contains(string(HooksConfig(1, "t", "s", false, time.Second)), "permissions") {
		t.Fatal("sin carpetas no agrega permisos")
	}
}
