package jira

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"os"
)

// Ayudas chicas copiadas de app a propósito: un poco de copia sale más barato que un paquete «util» del que dependa todo.

// readJSONFile lee un JSON si el archivo existe; si no, deja v como estaba.
func readJSONFile(path string, v any) {
	if b, err := os.ReadFile(path); err == nil {
		json.Unmarshal(b, v)
	}
}

// newID arma un id corto al azar para una cuenta nueva.
func newID() string {
	b := make([]byte, 4)
	rand.Read(b)
	return hex.EncodeToString(b)
}
