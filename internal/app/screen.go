package app

import (
	"errors"
	"time"

	"github.com/luchoespejo/claude-manager/internal/screen"
)

// Envoltorios sobre la sesión: sacan el final de la salida bajo el candado y le piden el análisis a internal/screen.

// flatTail devuelve el final de la salida sin colores ni espacios.
func (s *Session) flatTail(n int) string {
	return screen.Flat(string(s.term.Tail(n)))
}

// screenPrompt dice si la sesión está parada en un diálogo de arranque. Solo vale antes de que haya conversación.
func (s *Session) screenPrompt() string {
	s.mu.Lock()
	kind, conv, cwd := s.Kind, s.ClaudeSession, s.Cwd
	s.mu.Unlock()
	if kind != "claude" || conv != "" {
		return ""
	}
	return screen.Prompt(s.flatTail(6000), cwd)
}

// trustSelection dice qué opción del diálogo de confianza está marcada ahora ("yes" o "no").
func (s *Session) trustSelection() string { return screen.TrustSelection(s.flatTail(6000)) }

// screenText devuelve lo que se ve ahora en la terminal como texto plano.
func (s *Session) screenText(lines int) string {
	data := string(s.term.Tail(60_000))
	rows, cols := s.term.Size()
	return screen.Text(data, int(rows), int(cols), lines)
}

// acceptTrust elige «Yes, I trust this folder» en el diálogo de confianza, mirando qué opción está marcada (mandar Enter a
// ciegas haría salir a claude cuando lo marcado es «No, exit»).
func (s *Session) acceptTrust() error {
	sel := s.trustSelection()
	if sel == "" {
		return errors.New("no pude ver qué opción está marcada; contestá desde la terminal")
	}
	if sel == "no" { // lo marcado es "No, exit": bajar a "Yes, I trust this folder" antes de confirmar
		s.term.Write([]byte("\x1b[B"))
		time.Sleep(300 * time.Millisecond)
	}
	s.term.Write([]byte("\r"))
	return nil
}

// autoTrust contesta solo el diálogo de confianza de una sesión abierta en un worktree nuevo: la carpeta es un clon del repo
// que la persona ya había aceptado, y esperarla a mano dejaba la sesión «esperando» sin que se viera por qué. Solo se llama
// cuando la cuenta ya confía en el repo; si el diálogo no aparece en un rato (o la sesión empezó), deja de mirar.
func (s *Session) autoTrust() {
	for i := 0; i < 80; i++ { // unos 40 s
		time.Sleep(500 * time.Millisecond)
		s.mu.Lock()
		empezo := s.ClaudeSession != ""
		s.mu.Unlock()
		if empezo || !s.term.Alive() {
			return
		}
		if s.screenPrompt() == "trust" && s.acceptTrust() == nil {
			return
		}
	}
}
