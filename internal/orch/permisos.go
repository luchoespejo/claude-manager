package orch

import (
	"os"
	"path/filepath"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/safepath"
)

// Este archivo decide qué pedidos de permiso de un worker se resuelven solos. La regla de fondo: lo que se
// aprueba sin preguntar sale de reglas fijas del servidor, nunca del criterio de un modelo, porque un texto
// metido en un archivo podría convencerlo de aprobar algo peligroso.

// confinedCmds son comandos que solo cambian archivos y que, con todas sus rutas dentro del worktree del
// worker, no pueden hacer daño fuera de esa copia.
var confinedCmds = map[string]int{"mkdir": 1, "touch": 1, "cp": 2, "mv": 2} // mínimo de rutas que llevan

// confinedCmd dice si un tramo es mkdir/touch/cp/mv con todas sus rutas dentro de dir. Sin comodines ni
// variables: no se sabe a qué rutas se expanden.
func confinedCmd(seg, dir string) bool {
	f := strings.Fields(seg)
	if len(f) < 2 {
		return false
	}
	min, ok := confinedCmds[f[0]]
	if !ok {
		return false
	}
	paths := 0
	for _, a := range f[1:] {
		if strings.HasPrefix(a, "-") {
			if strings.Contains(a, "=") {
				return false
			}
			continue
		}
		if strings.ContainsAny(a, "$~*?[]{}%") || !insideDir(a, dir) {
			return false
		}
		paths++
	}
	return paths >= min
}

// insideDir resuelve p contra dir y confirma que queda adentro, siguiendo enlaces simbólicos: un worktree
// puede traer un symlink del repo que apunte afuera.
func insideDir(p, dir string) bool {
	p, ok := nativePath(p)
	if !ok {
		return false
	}
	if !filepath.IsAbs(p) {
		p = filepath.Join(dir, p)
	}
	p = filepath.Clean(p)
	if strings.Contains(p, string(os.PathSeparator)+".git"+string(os.PathSeparator)) || strings.HasSuffix(p, string(os.PathSeparator)+".git") {
		return false
	}
	realDir, err := filepath.EvalSymlinks(dir)
	if err != nil {
		return false
	}
	// el destino puede no existir todavía: se resuelve el ancestro que sí existe
	probe, rest := p, ""
	for {
		if r, err := filepath.EvalSymlinks(probe); err == nil {
			probe = filepath.Join(r, rest)
			break
		}
		parent := filepath.Dir(probe)
		if parent == probe {
			return false
		}
		rest = filepath.Join(filepath.Base(probe), rest)
		probe = parent
	}
	rel, err := filepath.Rel(realDir, probe)
	return err == nil && !safepath.Escapes(rel)
}

// simpleCommand dice si c es un solo comando, sin encadenados, sustituciones ni redirecciones, y sin nada de
// lo que el hook de reglas prohíbe. Solo un comando así puede quedar permitido «siempre».
func simpleCommand(c string) bool {
	c = strings.TrimSpace(c)
	return c != "" && !unsafeBitsRe.MatchString(c) && !cmdSplitRe.MatchString(c) && !strings.Contains(c, "&") &&
		!gitBlockRe.MatchString(c) && !badCmdRe.MatchString(c) && !winBadCmd(c)
}

const maxPatternTokens = 4

// allowPattern arma el prefijo que se recuerda al elegir «permitir siempre»: el comando hasta el primer
// argumento que parece un valor (con guion, ruta, punto, mayúscula o número), con tope de 4 palabras. Así
// «dotnet ef migrations add AgregarReportes» queda en «dotnet ef migrations add», y no en «dotnet ef».
// Devuelve false si el comando no es simple.
func allowPattern(c string) (string, bool) {
	if !simpleCommand(c) {
		return "", false
	}
	f := strings.Fields(c)
	n := 1
	for n < len(f) && n < maxPatternTokens && !looksLikeValue(f[n]) {
		n++
	}
	return strings.Join(f[:n], " "), true
}

func looksLikeValue(t string) bool {
	if strings.ContainsAny(t, "-./\\:=@") {
		return true
	}
	for _, r := range t {
		if r >= 'A' && r <= 'Z' || r >= '0' && r <= '9' {
			return true
		}
	}
	return false
}

// matchAllow dice si el comando c cae bajo alguno de los prefijos aprobados.
func matchAllow(patterns []string, c string) bool {
	if !simpleCommand(c) {
		return false
	}
	c = strings.TrimSpace(c)
	for _, p := range patterns {
		if c == p || strings.HasPrefix(c, p+" ") {
			return true
		}
	}
	return false
}

const maxAllowPerOrch = 50

// allowAdd recuerda un prefijo aprobado para un orquestador.
func (m *Service) allowAdd(orch, pattern string) {
	m.mu.Lock()
	for _, p := range m.allow[orch] {
		if p == pattern {
			m.mu.Unlock()
			return
		}
	}
	if len(m.allow[orch]) < maxAllowPerOrch {
		m.allow[orch] = append(m.allow[orch], pattern)
	}
	m.mu.Unlock()
	m.saveSoon()
}

func (m *Service) allowed(orch, c string) bool {
	m.mu.Lock()
	defer m.mu.Unlock()
	return matchAllow(m.allow[orch], c)
}
