package screen

import (
	"path/filepath"
	"regexp"
	"strings"
)

// Lectura de la pantalla de claude para la app del celular. Este paquete trabaja sobre el texto que le pasan (el final de la
// salida de la terminal): no conoce sesiones ni procesos. Hay pantallas que NO pasan por hooks ni
// quedan en el archivo de la conversación pero bloquean la sesión: el diálogo de confianza de una
// carpeta nueva, el de tema o login. Se reconocen por el texto reciente de la terminal.

var ansiRe = regexp.MustCompile(`\x1b\[[0-9;?<>]*[A-Za-z]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()][A-Za-z0-9]|\x1b[78=>]`)

// Flat devuelve el final de la salida sin colores ni espacios. Claude dibuja moviendo el cursor, así que las palabras quedan
// pegadas; por eso las marcas de abajo se buscan sin espacios.
func Flat(raw string) string {
	raw = ansiRe.ReplaceAllString(raw, "")
	return strings.Join(strings.Fields(raw), "")
}

// Prompt dice si la pantalla (ya aplanada con Flat) está parada en un diálogo de arranque: "trust" (confianza de la carpeta),
// "exited" (claude se cerró antes de empezar), "other" (otro diálogo que no se reconoce) o "". cwd es la carpeta de la sesión.
// Solo vale antes de que haya conversación: después las pantallas llegan por hooks.
func Prompt(flat, cwd string) string {
	// El texto del diálogo queda en el historial aunque ya lo hayas contestado: cuenta como ACTIVO solo
	// si después de su última línea casi no se dibujó nada (si dijiste Sí aparece la bienvenida; si
	// dijiste No, claude sale y vuelve el prompt del shell).
	const cancel = "Esctocancel"
	if end := strings.LastIndex(flat, cancel); end > 0 && strings.Contains(flat[:end], "Itrustthisfolder") {
		after := flat[end+len(cancel):]
		if len(after) < 12 {
			return "trust"
		}
		hayBienvenida := strings.Contains(after, "ClaudeCode")
		if !hayBienvenida && strings.Contains(after, strings.ReplaceAll(filepath.Base(cwd), " ", "")) {
			return "exited"
		}
		// Después del diálogo puede dibujarse algo suelto (avisos de arranque, un MCP que se conecta) sin que se haya contestado:
		// mientras no aparezca la bienvenida ni el prompt del shell, el diálogo sigue en pantalla.
		if !hayBienvenida && len(after) < 400 {
			return "trust"
		}
		return ""
	}
	for _, mark := range []string{"Entertoconfirm", "Entertoselect", "Entertocontinue", "Esctocancel", "Esctoexit"} {
		if i := strings.LastIndex(flat, mark); i > 0 && len(flat)-i-len(mark) < 12 {
			return "other"
		}
	}
	return ""
}

// TrustSelection dice qué opción del diálogo de confianza está MARCADA ahora ("yes" o "no"). Cambia según la versión de
// claude y la carpeta: en el aviso de "esta carpeta pre-aprueba permisos" lo marcado por defecto es "No, exit", y mandar
// Enter a ciegas hace salir a claude.
func TrustSelection(flat string) string {
	marked := func(label string) bool {
		i := strings.LastIndex(flat, label)
		if i <= 0 {
			return false
		}
		before := []rune(flat[:i]) // runas, no bytes: la flecha ❯ ocupa 3
		if len(before) > 4 {
			before = before[len(before)-4:]
		}
		return strings.ContainsAny(string(before), ">❯")
	}
	yes, no := marked("Yes,Itrustthisfolder"), marked("No,exit")
	switch {
	case yes && !no:
		return "yes"
	case no && !yes:
		return "no"
	}
	return ""
}

var ruleRe = regexp.MustCompile(`^[\s─╌━═\-_]+$`)

// Text devuelve lo que se ve AHORA en la terminal como texto plano (las últimas lines líneas), para mostrar en el celular
// un diálogo que la app no reconoce. Claude no escribe de corrido sino moviendo el cursor: sacar los colores no alcanza,
// hay que emular una pantalla de rows por cols (si el tamaño no es válido se asume 30 por 110).
func Text(data string, rows, cols, lines int) string {
	if rows < 2 || cols < 10 {
		rows, cols = 30, 110
	}
	out := []string{}
	for _, r := range Render(data, rows, cols) {
		r = strings.TrimRight(r, " ")
		if strings.TrimSpace(r) != "" && !ruleRe.MatchString(r) {
			out = append(out, r)
		}
	}
	if len(out) > lines {
		out = out[len(out)-lines:]
	}
	return strings.Join(out, "\n")
}

// Render es una pantalla mínima: texto, retorno de carro, saltos y los movimientos de cursor y
// borrados que usa claude. Ignora colores y todo lo demás. No pretende ser un emulador completo.
func Render(data string, rows, cols int) []string {
	grid := make([][]rune, rows)
	blank := func() []rune {
		r := make([]rune, cols)
		for i := range r {
			r[i] = ' '
		}
		return r
	}
	for i := range grid {
		grid[i] = blank()
	}
	row, col := 0, 0
	clamp := func() {
		if row < 0 {
			row = 0
		}
		if row >= rows {
			row = rows - 1
		}
		if col < 0 {
			col = 0
		}
		if col >= cols {
			col = cols - 1
		}
	}
	newline := func() {
		row++
		if row >= rows {
			copy(grid, grid[1:])
			grid[rows-1] = blank()
			row = rows - 1
		}
	}
	rs := []rune(data)
	for i := 0; i < len(rs); i++ {
		c := rs[i]
		switch {
		case c == 0x1b && i+1 < len(rs) && rs[i+1] == '[':
			j := i + 2
			for j < len(rs) && (rs[j] < 0x40 || rs[j] > 0x7e) {
				j++
			}
			if j >= len(rs) {
				i = len(rs)
				break
			}
			params := strings.Split(strings.TrimLeft(string(rs[i+2:j]), "?<>="), ";")
			n := func(k, def int) int {
				if k >= len(params) || params[k] == "" {
					return def
				}
				v := 0
				for _, d := range params[k] {
					if d < '0' || d > '9' {
						return def
					}
					v = v*10 + int(d-'0')
				}
				if v == 0 {
					return def
				}
				return v
			}
			switch rs[j] {
			case 'H', 'f':
				row, col = n(0, 1)-1, n(1, 1)-1
			case 'A':
				row -= n(0, 1)
			case 'B':
				row += n(0, 1)
			case 'C':
				col += n(0, 1)
			case 'D':
				col -= n(0, 1)
			case 'G':
				col = n(0, 1) - 1
			case 'd':
				row = n(0, 1) - 1
			case 'J':
				switch n(0, 0) {
				case 2, 3:
					for r := range grid {
						grid[r] = blank()
					}
				default:
					for c2 := col; c2 < cols; c2++ {
						grid[row][c2] = ' '
					}
					for r := row + 1; r < rows; r++ {
						grid[r] = blank()
					}
				}
			case 'K':
				switch strings.TrimSpace(params[0]) {
				case "1":
					for c2 := 0; c2 <= col && c2 < cols; c2++ {
						grid[row][c2] = ' '
					}
				case "2":
					grid[row] = blank()
				default:
					for c2 := col; c2 < cols; c2++ {
						grid[row][c2] = ' '
					}
				}
			}
			clamp()
			i = j
		case c == 0x1b && i+1 < len(rs) && rs[i+1] == ']': // título u otro: hasta BEL o ESC \
			j := i + 2
			for j < len(rs) && rs[j] != 0x07 && !(rs[j] == 0x1b && j+1 < len(rs) && rs[j+1] == '\\') {
				j++
			}
			if j < len(rs) && rs[j] == 0x1b {
				j++
			}
			i = j
		case c == 0x1b: // ESC (, ESC 7, ESC = ...: se salta el carácter siguiente
			if i+1 < len(rs) && (rs[i+1] == '(' || rs[i+1] == ')') {
				i++
			}
			i++
		case c == '\r':
			col = 0
		case c == '\n':
			newline()
		case c == '\b':
			if col > 0 {
				col--
			}
		case c == '\t':
			col = (col/8 + 1) * 8
			if col >= cols {
				col = cols - 1
			}
		case c < 0x20:
		default:
			if col >= cols {
				col = 0
				newline()
			}
			grid[row][col] = c
			col++
		}
	}
	out := make([]string, rows)
	for i, r := range grid {
		out[i] = string(r)
	}
	return out
}
