// Package model tiene los tipos de datos y las reglas de validación que comparten varios dominios del servidor. Sin
// dependencias: lo que tenga comportamiento propio se queda en el dominio que lo usa.
package model

// Profile es una cuenta de Claude. El formato es el mismo de la v2, así se reutiliza su archivo.
type Profile struct {
	Name      string            `json:"name"`
	Label     string            `json:"label"`
	ConfigDir string            `json:"configDir"`
	Color     string            `json:"color"`
	ExtraEnv  map[string]string `json:"extraEnv"`
	EnvFiles  map[string]string `json:"envFiles"`
	MCPConfig []string          `json:"mcpConfig"`
}

// Role es el preset de un worker. Cuando el orquestador delega con un rol, el rol fija modo, modelo,
// esfuerzo y tiempo: no se aceptan sueltos, para que el rol sea la única fuente (igual que en MA).
type Role struct {
	Name        string   `json:"name"`
	Description string   `json:"description"` // lo lee el orquestador para elegir
	Mode        string   `json:"mode"`        // edit | read | test
	Blocks      []string `json:"blocks"`
	Model       string   `json:"model,omitempty"`
	Effort      string   `json:"effort,omitempty"`
	TimeoutSec  int      `json:"timeoutSec,omitempty"` // 0 usa el del orquestador
	MaxTurns    int      `json:"maxTurns,omitempty"`   // pasos del worker (vueltas con el modelo); 0 usa el del orquestador
}
