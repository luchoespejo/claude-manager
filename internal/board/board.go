// Package board es el tablero de la ventana: los workspaces (cómo se agrupan las sesiones) y las tareas de cada uno. Son las
// reglas de qué se puede crear, cambiar y borrar; no sabe de sesiones ni de disco. No tiene candado: lo protege quien lo
// contiene (hoy, el Store de app, que además lo cambia a la vez que las sesiones).
package board

import (
	"errors"
	"sort"
	"strings"
	"time"
)

// DefaultColor es el color de un workspace que se crea sin elegir uno.
const DefaultColor = "#7aa2f7"

// TaskMax es el largo máximo del texto de una tarea, en caracteres.
const TaskMax = 200

var (
	ErrNoName           = errors.New("falta el nombre")
	ErrLastWorkspace    = errors.New("no se puede borrar el último workspace")
	ErrEmptyTask        = errors.New("la tarea está vacía")
	ErrUnknownWorkspace = errors.New("workspace desconocido")
)

// Workspace agrupa sesiones. Cada sesión trabaja en su carpeta; el workspace es solo cómo se ordenan.
type Workspace struct {
	ID        string `json:"id"`
	Name      string `json:"name"`
	Color     string `json:"color"`
	Collapsed bool   `json:"collapsed"`
	Notes     string `json:"notes"`
	Order     int    `json:"order"`
}

// Task es una tarea de un workspace. Las etiquetas (#algo) se leen del texto en la interfaz.
type Task struct {
	ID        string `json:"id"`
	Workspace string `json:"workspace"`
	Text      string `json:"text"`
	Done      bool   `json:"done"`
	Created   int64  `json:"created"`
}

// Patch son los cambios a un workspace; un campo nil queda como estaba.
type Patch struct {
	Name      *string
	Color     *string
	Collapsed *bool
	Notes     *string
	Order     *int
}

// Board guarda los workspaces y las tareas (en orden de creación).
type Board struct {
	newID      func() string
	now        func() time.Time
	workspaces map[string]*Workspace
	tasks      []*Task
}

// New arma un tablero vacío. newID genera los ids de lo que se cree.
func New(newID func() string) *Board {
	return &Board{newID: newID, now: time.Now, workspaces: map[string]*Workspace{}}
}

// Load carga lo guardado. Si no hay ningún workspace crea "General": una sesión siempre tiene dónde caer.
func (b *Board) Load(ws []*Workspace, tasks []*Task) {
	for _, w := range ws {
		b.workspaces[w.ID] = w
	}
	b.tasks = tasks
	if len(b.workspaces) == 0 {
		w := &Workspace{ID: b.newID(), Name: "General", Color: DefaultColor}
		b.workspaces[w.ID] = w
	}
}

func (b *Board) Has(id string) bool { _, ok := b.workspaces[id]; return ok }

// First es el workspace de menor orden (a igual orden, el de menor id): donde caen las sesiones huérfanas.
func (b *Board) First() string {
	first, best := "", int(^uint(0)>>1)
	for _, w := range b.workspaces {
		if w.Order < best || (w.Order == best && w.ID < first) {
			first, best = w.ID, w.Order
		}
	}
	return first
}

// MaxOrder es el mayor orden de los workspaces (0 si no hay): el siguiente que se asigne tiene que superarlo.
func (b *Board) MaxOrder() int {
	n := 0
	for _, w := range b.workspaces {
		if w.Order > n {
			n = w.Order
		}
	}
	return n
}

// Create agrega un workspace con el orden que se le dé.
func (b *Board) Create(name, color string, order int) (*Workspace, error) {
	name = strings.TrimSpace(name)
	if name == "" {
		return nil, ErrNoName
	}
	if color == "" {
		color = DefaultColor
	}
	w := &Workspace{ID: b.newID(), Name: name, Color: color, Order: order}
	b.workspaces[w.ID] = w
	return w, nil
}

// Patch cambia un workspace. Un nombre vacío se ignora. Devuelve false si no existe.
func (b *Board) Patch(id string, p Patch) bool {
	w := b.workspaces[id]
	if w == nil {
		return false
	}
	if p.Name != nil && strings.TrimSpace(*p.Name) != "" {
		w.Name = strings.TrimSpace(*p.Name)
	}
	if p.Color != nil {
		w.Color = *p.Color
	}
	if p.Collapsed != nil {
		w.Collapsed = *p.Collapsed
	}
	if p.Notes != nil {
		w.Notes = *p.Notes
	}
	if p.Order != nil {
		w.Order = *p.Order
	}
	return true
}

// Delete borra un workspace y devuelve a cuál pasan sus sesiones. Con dropTasks se borran sus tareas; si no, pasan al mismo
// destino: nunca se pierde nada por ordenar la lista. El último workspace no se puede borrar.
func (b *Board) Delete(id string, dropTasks bool) (target string, err error) {
	if !b.Has(id) || len(b.workspaces) == 1 {
		return "", ErrLastWorkspace
	}
	delete(b.workspaces, id)
	target = b.First()
	kept := b.tasks[:0]
	for _, t := range b.tasks {
		if t.Workspace != id {
			kept = append(kept, t)
		} else if !dropTasks {
			t.Workspace = target
			kept = append(kept, t)
		}
	}
	b.tasks = kept
	return target, nil
}

func clip(text string) string {
	if r := []rune(text); len(r) > TaskMax {
		return string(r[:TaskMax])
	}
	return text
}

// AddTask agrega una tarea al final. El texto se recorta a TaskMax caracteres.
func (b *Board) AddTask(workspace, text string) (*Task, error) {
	text = strings.TrimSpace(text)
	if text == "" {
		return nil, ErrEmptyTask
	}
	if !b.Has(workspace) {
		return nil, ErrUnknownWorkspace
	}
	t := &Task{ID: b.newID(), Workspace: workspace, Text: clip(text), Created: b.now().Unix()}
	b.tasks = append(b.tasks, t)
	return t, nil
}

// PatchTask marca una tarea como hecha o le cambia el texto (uno vacío se ignora). Devuelve false si no existe.
func (b *Board) PatchTask(id string, text *string, done *bool) bool {
	var task *Task
	for _, t := range b.tasks {
		if t.ID == id {
			task = t
		}
	}
	if task == nil {
		return false
	}
	if done != nil {
		task.Done = *done
	}
	if text != nil && strings.TrimSpace(*text) != "" {
		task.Text = clip(strings.TrimSpace(*text))
	}
	return true
}

// DeleteTask borra una tarea (si no existe, no pasa nada).
func (b *Board) DeleteTask(id string) {
	kept := b.tasks[:0]
	for _, t := range b.tasks {
		if t.ID != id {
			kept = append(kept, t)
		}
	}
	b.tasks = kept
}

// Workspaces devuelve los workspaces tal cual están, para guardarlos.
func (b *Board) Workspaces() []*Workspace {
	out := make([]*Workspace, 0, len(b.workspaces))
	for _, w := range b.workspaces {
		out = append(out, w)
	}
	return out
}

// Tasks devuelve las tareas tal cual están, para guardarlas.
func (b *Board) Tasks() []*Task { return append([]*Task(nil), b.tasks...) }

// View devuelve copias ordenadas, para mostrar: ni quien las lee ni un cambio posterior se pisan.
func (b *Board) View() ([]*Workspace, []Task) {
	ws := make([]*Workspace, 0, len(b.workspaces))
	for _, w := range b.workspaces {
		c := *w
		ws = append(ws, &c)
	}
	sort.Slice(ws, func(i, j int) bool { return ws[i].Order < ws[j].Order })
	tasks := make([]Task, 0, len(b.tasks))
	for _, t := range b.tasks {
		tasks = append(tasks, *t)
	}
	return ws, tasks
}
