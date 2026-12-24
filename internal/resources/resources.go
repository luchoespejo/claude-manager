package resources

import (
	"slices"
	"sync"
	"time"
)

// Consumo por sesión: cuánta RAM y CPU usa cada sesión de claude sumando su proceso y todos los que cuelgan de él
// (node, MCP, tests, lo que haya lanzado). Se mide cuando alguien mira el panel y, para poder avisar aunque nadie lo mire, una
// vez por minuto (Watch). Linux y Windows; en las demás plataformas responde `supported: false`.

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
	Hist  []int   `json:"hist"`  // MB de la última hora, uno por minuto, del más viejo al más nuevo
	High  bool    `json:"high"`  // pasó el tope y todavía no bajó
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
	LimitMB   int       `json:"limitMb"` // desde cuánto se avisa; 0 = no se avisa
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
	seen      map[string]trail
}

func New() *Monitor { return &Monitor{} }

const ttl = 5 * time.Second

// Snapshot devuelve la medición vigente o, si pasaron más de 5 segundos, mide de nuevo. collect entrega las raíces de las
// sesiones vivas y el pid del proceso de dictado (0 si no hay): solo se llama cuando hay que medir, y quien lo pasa decide
// cómo juntarlas, así este paquete no conoce las sesiones.
func (m *Monitor) Snapshot(collect func() ([]Root, int)) View {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.snapshot(collect)
}

func (m *Monitor) snapshot(collect func() ([]Root, int)) View {
	if !m.lastAt.IsZero() && time.Since(m.lastAt) < ttl {
		return m.last
	}
	roots, whisperPID := collect()
	m.last = m.withTrails(measure(m, roots, whisperPID))
	m.lastAt = time.Now()
	return m.last
}

const (
	histMax   = 60 // una hora, a una medición por minuto
	overTimes = 2  // mediciones seguidas sobre el tope para avisar: una compilación que sube y baja no cuenta
)

// trail es lo que se recuerda de una sesión entre mediciones.
type trail struct {
	hist []int
	over int
	high bool
}

// next suma una medición y dice si con esta corresponde avisar. Se vuelve a armar recién al bajar del 90 % del tope: una sesión
// que oscila alrededor no avisa cada vez que lo cruza.
func (t trail) next(mb, limit int) (trail, bool) {
	t.hist = append(t.hist, mb)
	if len(t.hist) > histMax {
		t.hist = t.hist[len(t.hist)-histMax:]
	}
	if limit <= 0 || mb < limit {
		t.over = 0
	} else {
		t.over++
	}
	if limit <= 0 || mb < limit*9/10 {
		t.high = false
	}
	alert := t.over >= overTimes && !t.high
	t.high = t.high || alert
	return t, alert
}

// Watch toma la medición del minuto, la suma a la historia y devuelve las sesiones que acaban de pasar el tope. Lo que ya no está
// abierto se olvida.
func (m *Monitor) Watch(collect func() ([]Root, int), limit int) (alerts []Session, supported bool) {
	m.mu.Lock()
	defer m.mu.Unlock()
	v := m.snapshot(collect)
	seen := make(map[string]trail, len(v.Sessions))
	for _, s := range v.Sessions {
		t, alert := m.seen[s.ID].next(s.MB, limit)
		seen[s.ID] = t
		if alert {
			alerts = append(alerts, s)
		}
	}
	m.seen = seen
	m.last = m.withTrails(v)
	return alerts, v.Supported
}

// withTrails agrega la historia. Copia la lista: la anterior puede estar yéndose en una respuesta.
func (m *Monitor) withTrails(v View) View {
	v.Sessions = slices.Clone(v.Sessions)
	for i := range v.Sessions {
		t := m.seen[v.Sessions[i].ID]
		if t.hist == nil {
			t.hist = []int{} // en JSON, una lista vacía y no null: la ventana espera una lista
		}
		v.Sessions[i].Hist, v.Sessions[i].High = t.hist, t.high
	}
	return v
}
