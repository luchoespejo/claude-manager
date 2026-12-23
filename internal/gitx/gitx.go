// Package gitx corre git de forma segura. Es lo único que el servidor necesita saber de «cómo se ejecuta git»: sin shell,
// con timeout, sin editor ni pedido de credenciales. Lo que se hace CON git (el panel, las ramas de los workers, las
// tarjetas de Jira) vive en cada dominio y llama a Run.
package gitx

import (
	"bytes"
	"context"
	"errors"
	"os"
	"os/exec"
	"strings"
	"time"
)

// Run corre git sin shell, con timeout, y devuelve stderr como error legible.
func Run(dir string, timeout time.Duration, stdin []byte, args ...string) ([]byte, error) {
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()
	cmd := exec.CommandContext(ctx, "git", args...)
	cmd.Dir = dir
	// Sin locks opcionales: leer el estado no le pelea el index.lock a un git que corra claude.
	// Sin editor ni pedido de credenciales: nada puede quedar esperando una respuesta.
	cmd.Env = append(cleanEnv(), "GIT_OPTIONAL_LOCKS=0", "GIT_TERMINAL_PROMPT=0", "GIT_EDITOR=true", "LC_ALL=C.UTF-8")
	if stdin != nil {
		cmd.Stdin = bytes.NewReader(stdin)
	}
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	out, err := cmd.Output()
	if ctx.Err() != nil {
		return out, errors.New("git tardó más de " + timeout.String())
	}
	if err != nil {
		msg := strings.TrimSpace(stderr.String())
		if msg == "" {
			msg = strings.TrimSpace(string(out))
		}
		if msg == "" {
			msg = err.Error()
		}
		return out, errors.New(msg)
	}
	return out, nil
}

// cleanEnv es el entorno del proceso sin las variables propias del manager (CPM_ y CPM3_): un git que arranca desde acá
// no tiene por qué heredar la clave ni el puerto. Se copia de app a propósito, para que este paquete no dependa de nadie.
func cleanEnv() []string {
	var env []string
	for _, kv := range os.Environ() {
		if !strings.HasPrefix(kv, "CPM_") && !strings.HasPrefix(kv, "CPM3_") {
			env = append(env, kv)
		}
	}
	return env
}

// IsHash dice si el texto parece el hash de un commit (4 a 64 caracteres hexadecimales en minúscula). Sirve para no
// pasarle a git como «revisión» algo que podría leerse como opción.
func IsHash(h string) bool {
	if len(h) < 4 || len(h) > 64 {
		return false
	}
	for _, c := range h {
		if !strings.ContainsRune("0123456789abcdef", c) {
			return false
		}
	}
	return true
}
