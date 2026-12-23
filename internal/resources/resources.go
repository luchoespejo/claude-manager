package resources

import (
	"sync"
	"time"
)

// Consumo por sesión: cuánta RAM y CPU usa cada sesión de claude sumando su proceso y todos los que cuelgan de él
// (node, MCP, tests, lo que haya lanzado). Se mide bajo demanda leyendo /proc, no hay nada corriendo en segundo plano:
// si nadie mira el panel, esto no cuesta nada. Solo Linux; en las demás plataformas responde `supported: false`.

// Root es la raíz de una sesión viva: el proceso del que cuelga todo lo que esa sesión lanza.
type Root struct {
	ID, Name string
	PID      int
}

type Session struct {
	ID    string  `json:"id"`
	Name  string  `json:"name"`
	MB    int     `json:"mb"`
	CPU   float64 `json:"cpu"`   // % de un núcleo desde la medición anterior
	Procs int     `json:"procs"` // procesos de la sesión, ella incluida
	MCP   int     `json:"mcp"`   // procesos cuyo comando nombra «mcp»: es una aproximación
}

type Whisper struct {
	Loaded bool `json:"loaded"`
	MB     int  `json:"mb"`
}

type View struct {
	Supported bool      `json:"supported"`
	At        int64     `json:"at"`
	Sessions  []Session `json:"sessions"`
	TotalMB   int       `json:"totalMb"`
	ManagerMB int       `json:"managerMb"`
	FreeMB    int       `json:"freeMb"`
	Whisper   Whisper   `json:"whisper"`
}

// Monitor guarda la última medición (varias ventanas que preguntan juntas comparten una sola) y los ticks de CPU de la
// anterior, que es contra lo que se calcula el porcentaje.
type Monitor struct {
	mu        sync.Mutex
	last      View
	lastAt    time.Time
	prevTicks map[string]uint64
	prevAt    time.Time
}

func New() *Monitor { return &Monitor{} }

const ttl = 5 * time.Second

// Snapshot devuelve la medición vigente o, si pasaron más de 5 segundos, mide de nuevo. collect entrega las raíces de las
// sesiones vivas y el pid del proceso de dictado (0 si no hay): solo se llama cuando hay que medir, y quien lo pasa decide
// cómo juntarlas, así este paquete no conoce las sesiones.
func (m *Monitor) Snapshot(collect func() ([]Root, int)) View {
	m.mu.Lock()
	defer m.mu.Unlock()
	if !m.lastAt.IsZero() && time.Since(m.lastAt) < ttl {
		return m.last
	}
	roots, whisperPID := collect()
	m.last = measure(m, roots, whisperPID)
	m.lastAt = time.Now()
	return m.last
}
