package screen

import (
	"strings"
	"testing"
)

func TestRenderCursorMoves(t *testing.T) {
	// Claude dibuja moviendo el cursor: la segunda escritura pisa la primera.
	data := "\x1b[2J\x1b[1;1HElegí una opción\x1b[3;3H❯ Sí\x1b[4;3H  No\x1b[3;3H\x1b[K  Sí (marcado)\x1b[31m!\x1b[0m"
	got := Render(data, 6, 40)
	if strings.TrimSpace(got[0]) != "Elegí una opción" || strings.TrimSpace(got[2]) != "Sí (marcado)!" || strings.TrimSpace(got[3]) != "No" {
		t.Fatalf("pantalla mal armada: %q", got)
	}
}

// El diálogo de confianza cuenta como activo solo mientras casi no se dibujó nada después de su última línea.
func TestPromptDetectsTrustDialogOnlyWhileActive(t *testing.T) {
	dialog := Flat("Do you trust the files in this folder?\n ❯ Yes, I trust this folder\n   No, exit\n Esc to cancel")
	if got := Prompt(dialog, "/home/x/proj"); got != "trust" {
		t.Fatalf("diálogo activo: %q", got)
	}
	if got := TrustSelection(Flat("❯ Yes, I trust this folder\n  No, exit")); got != "yes" {
		t.Fatalf("lo marcado era Sí: %q", got)
	}
	if got := TrustSelection(Flat("  Yes, I trust this folder\n❯ No, exit")); got != "no" {
		t.Fatalf("lo marcado era No: %q", got)
	}
	welcome := dialog + Flat("Welcome to Claude Code! cwd /home/x/proj")
	if got := Prompt(welcome, "/home/x/proj"); got == "trust" {
		t.Fatalf("con la bienvenida ya no hay diálogo: %q", got)
	}
}

// Algo suelto después del diálogo (un aviso de arranque, un MCP que se conecta) no quiere decir que se haya contestado: sin la
// bienvenida ni el prompt del shell, el diálogo sigue ahí.
func TestPromptTrustSigueActivoConRuidoDespues(t *testing.T) {
	dialog := Flat("Do you trust the files in this folder?\n ❯ Yes, I trust this folder\n   No, exit\n Esc to cancel")
	if got := Prompt(dialog+Flat("\n connecting to MCP servers: ejemplo-mcp"), "/home/x/proj"); got != "trust" {
		t.Fatalf("con ruido después sigue activo: %q", got)
	}
	if got := Prompt(dialog+Flat("\n$ \nlucho@pc:~/proj$"), "/home/x/proj"); got != "exited" {
		t.Fatalf("si volvió el shell, claude salió: %q", got)
	}
}

func TestTextDropsRulesAndKeepsTheLastLines(t *testing.T) {
	data := "\x1b[2J\x1b[1;1Hprimera\x1b[2;1H────────\x1b[3;1Hsegunda\x1b[4;1Htercera"
	got := Text(data, 6, 40, 2)
	if got != "segunda\ntercera" {
		t.Fatalf("esperaba las dos últimas líneas sin la regla, dio %q", got)
	}
	if !strings.Contains(Text(data, 0, 0, 10), "primera") {
		t.Fatal("con un tamaño inválido debía asumir uno por defecto")
	}
}
