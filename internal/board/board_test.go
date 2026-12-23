package board

import (
	"fmt"
	"strings"
	"testing"
	"time"
)

func newBoard() *Board {
	n := 0
	b := New(func() string { n++; return fmt.Sprintf("id%d", n) })
	b.now = func() time.Time { return time.Unix(1000, 0) }
	return b
}

func TestLoadCreatesGeneralWhenEmpty(t *testing.T) {
	b := newBoard()
	b.Load(nil, nil)
	ws, _ := b.View()
	if len(ws) != 1 || ws[0].Name != "General" || ws[0].Color != DefaultColor {
		t.Fatalf("workspaces: %+v", ws)
	}
	b2 := newBoard()
	b2.Load([]*Workspace{{ID: "w", Name: "W"}}, nil)
	if ws, _ := b2.View(); len(ws) != 1 || ws[0].ID != "w" {
		t.Fatal("con datos guardados no se crea General")
	}
}

func TestCreateAndPatch(t *testing.T) {
	b := newBoard()
	if _, err := b.Create("   ", "", 1); err != ErrNoName {
		t.Fatalf("nombre vacío: %v", err)
	}
	w, _ := b.Create("  Casa  ", "", 5)
	if w.Name != "Casa" || w.Color != DefaultColor || w.Order != 5 {
		t.Fatalf("creado: %+v", w)
	}
	empty, collapsed, order := "  ", true, 9
	if !b.Patch(w.ID, Patch{Name: &empty, Collapsed: &collapsed, Order: &order}) {
		t.Fatal("debía existir")
	}
	if w.Name != "Casa" || !w.Collapsed || w.Order != 9 {
		t.Fatalf("un nombre vacío se ignora y lo demás cambia: %+v", w)
	}
	if b.Patch("no-existe", Patch{}) {
		t.Fatal("un id desconocido da false")
	}
}

func TestFirstAndMaxOrder(t *testing.T) {
	b := newBoard()
	b.Load([]*Workspace{{ID: "b", Order: 2}, {ID: "a", Order: 2}, {ID: "c", Order: 7}}, nil)
	if b.First() != "a" {
		t.Fatalf("a igual orden gana el menor id: %s", b.First())
	}
	if b.MaxOrder() != 7 {
		t.Fatalf("MaxOrder: %d", b.MaxOrder())
	}
}

func TestDeleteMovesOrDropsTasks(t *testing.T) {
	setup := func() *Board {
		b := newBoard()
		b.Load([]*Workspace{{ID: "a", Order: 1}, {ID: "b", Order: 2}}, []*Task{{ID: "t1", Workspace: "b"}, {ID: "t2", Workspace: "a"}})
		return b
	}
	b := setup()
	target, err := b.Delete("b", false)
	if err != nil || target != "a" {
		t.Fatalf("destino: %q %v", target, err)
	}
	if _, tasks := b.View(); len(tasks) != 2 || tasks[0].Workspace != "a" {
		t.Fatalf("las tareas pasan al destino: %+v", tasks)
	}
	b = setup()
	b.Delete("b", true)
	if _, tasks := b.View(); len(tasks) != 1 || tasks[0].ID != "t2" {
		t.Fatalf("con dropTasks se pierden las suyas: %+v", tasks)
	}
	if _, err := b.Delete("a", false); err != ErrLastWorkspace {
		t.Fatalf("el último no se borra: %v", err)
	}
	if _, err := setup().Delete("nada", false); err != ErrLastWorkspace {
		t.Fatalf("uno que no existe da el mismo error: %v", err)
	}
}

func TestTasks(t *testing.T) {
	b := newBoard()
	b.Load([]*Workspace{{ID: "w"}}, nil)
	if _, err := b.AddTask("w", "  "); err != ErrEmptyTask {
		t.Fatalf("vacía: %v", err)
	}
	if _, err := b.AddTask("otro", "hacer"); err != ErrUnknownWorkspace {
		t.Fatalf("workspace desconocido: %v", err)
	}
	long := strings.Repeat("ñ", TaskMax+50)
	task, _ := b.AddTask("w", long)
	if len([]rune(task.Text)) != TaskMax || task.Created != 1000 {
		t.Fatalf("se recorta por caracteres, no por bytes: %d %d", len([]rune(task.Text)), task.Created)
	}
	done, blank := true, "  "
	if !b.PatchTask(task.ID, &blank, &done) || !task.Done || len(task.Text) == 0 {
		t.Fatal("hecha sí, texto vacío se ignora")
	}
	if b.PatchTask("no", nil, nil) {
		t.Fatal("id desconocido")
	}
	b.DeleteTask(task.ID)
	if _, tasks := b.View(); len(tasks) != 0 {
		t.Fatal("no se borró")
	}
}
