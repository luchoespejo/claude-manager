package activity

import (
	"testing"
	"time"
)

var t0 = time.Date(2026, 10, 24, 12, 0, 0, 0, time.UTC)

func apply(tr *Tracker, at time.Time, name string) Effect { return tr.Apply(Event{Name: name}, at) }

func TestStateTransitions(t *testing.T) {
	var tr Tracker
	apply(&tr, t0, "SessionStart")
	if tr.State != Idle {
		t.Fatalf("SessionStart: %q", tr.State)
	}
	apply(&tr, t0, "UserPromptSubmit")
	if tr.State != Working {
		t.Fatalf("UserPromptSubmit: %q", tr.State)
	}
	if e := apply(&tr, t0, "Stop"); tr.State != Done || e.AlertKind != "done" {
		t.Fatalf("Stop: %q %+v", tr.State, e)
	}
	if e := apply(&tr, t0, "StopFailure"); tr.State != Error || e.AlertKind != "error" {
		t.Fatalf("StopFailure: %q %+v", tr.State, e)
	}
	apply(&tr, t0, "SessionEnd")
	if tr.State != Ended {
		t.Fatalf("SessionEnd: %q", tr.State)
	}
}

// "waiting for your input" llega un minuto después de terminar: no hay nada que atender. Un permiso o un aviso real sí.
func TestNotifications(t *testing.T) {
	var tr Tracker
	tr.Set(Done, "terminó")
	for _, ev := range []Event{
		{Name: "Notification", NotificationType: "idle_prompt", Message: "x"},
		{Name: "Notification", Message: "Claude is Waiting For Your Input"},
	} {
		if e := tr.Apply(ev, t0); tr.State != Done || e.AlertKind != "" {
			t.Fatalf("%+v no debía cambiar nada: %q %+v", ev, tr.State, e)
		}
	}
	e := tr.Apply(Event{Name: "Notification", Message: "necesita permiso"}, t0)
	if tr.State != Attention || tr.Detail != "necesita permiso" || e.AlertKind != "attention" || e.AlertText != "necesita permiso" {
		t.Fatalf("aviso real: %q %q %+v", tr.State, tr.Detail, e)
	}
	apply(&tr, t0, "PostToolUse") // si siguió trabajando, ya no espera
	if tr.State != Working {
		t.Fatalf("PostToolUse tras atención: %q", tr.State)
	}
}

func TestQuietPingsAtMostEvery5Seconds(t *testing.T) {
	var tr Tracker
	tr.Set(Working, "trabajando…")
	if e := apply(&tr, t0, "PostToolUse"); e.Quiet {
		t.Fatal("el primero avisa: nunca hubo aviso")
	}
	if e := apply(&tr, t0.Add(2*time.Second), "PostToolUse"); !e.Quiet {
		t.Fatal("a los 2 s sin cambios es silencioso")
	}
	if e := apply(&tr, t0.Add(6*time.Second), "PostToolUse"); e.Quiet {
		t.Fatal("a los 6 s vuelve a avisar")
	}
	if e := apply(&tr, t0.Add(7*time.Second), "Stop"); e.Quiet {
		t.Fatal("un cambio de estado siempre avisa")
	}
}

// Los subagentes se cuentan por sesión: empiezan con SubagentStart, terminan con SubagentStop y el fin del turno o de la
// sesión los pone en cero, porque un hook de fin que no llegó dejaría el contador clavado para siempre.
func TestSubagents(t *testing.T) {
	var tr Tracker
	tr.Set(Working, "")
	n := func(at time.Time) int { return len(tr.Snapshot(at).Agents) }
	tr.Apply(Event{Name: "SubagentStart", AgentID: "a1", AgentType: "Explore"}, t0)
	tr.Apply(Event{Name: "SubagentStart", AgentID: "a2", AgentType: "general-purpose"}, t0.Add(time.Second))
	if n(t0) != 2 {
		t.Fatalf("esperaba 2, hay %d", n(t0))
	}
	if first := tr.Snapshot(t0).Agents[0]; first.ID != "a1" || first.Type != "Explore" {
		t.Fatalf("el más viejo va primero: %+v", first)
	}
	if e := tr.Apply(Event{Name: "SubagentStop", AgentID: "a1"}, t0); e.Quiet || n(t0) != 1 {
		t.Fatalf("tras terminar a1 debía quedar 1 y avisar: %d %+v", n(t0), e)
	}
	apply(&tr, t0, "Stop")
	if n(t0) != 0 {
		t.Fatal("al terminar el turno el contador vuelve a cero")
	}

	// Sin agent_id el fin no se puede emparejar: se saca el más viejo del mismo tipo.
	tr.Apply(Event{Name: "SubagentStart", AgentType: "Explore"}, t0)
	tr.Apply(Event{Name: "SubagentStart", AgentType: "Explore"}, t0.Add(time.Millisecond))
	tr.Apply(Event{Name: "SubagentStop", AgentType: "Explore"}, t0.Add(2*time.Millisecond))
	if n(t0) != 1 {
		t.Fatalf("sin id debía quedar 1, hay %d", n(t0))
	}
	apply(&tr, t0, "SessionEnd")
	if n(t0) != 0 {
		t.Fatal("al cerrar la sesión el contador vuelve a cero")
	}
}

func TestStaleSubagentsAreDropped(t *testing.T) {
	var tr Tracker
	tr.Apply(Event{Name: "SubagentStart", AgentID: "viejo"}, t0)
	if len(tr.Snapshot(t0.Add(maxAgentAge+time.Minute)).Agents) != 0 {
		t.Fatal("un subagente sin fin tras 3 horas se da por perdido")
	}
}

// La sesión informa cuánto hace que se mueve: lo más reciente entre un evento de claude y la salida de la terminal.
func TestIdleMs(t *testing.T) {
	var tr Tracker
	if tr.Snapshot(t0).IdleMs != nil {
		t.Fatal("sin movimiento todavía no hay tiempo de inactividad")
	}
	tr.SetMarks(t0.Add(-5*time.Second), t0.Add(-40*time.Second))
	if got := tr.Snapshot(t0).IdleMs; got == nil || *got != 5000 {
		t.Fatalf("debía tomar el evento más reciente (5 s), dio %v", got)
	}
	tr.SetMarks(t0.Add(-5*time.Second), t0.Add(-time.Second))
	if got := tr.Snapshot(t0).IdleMs; got == nil || *got != 1000 {
		t.Fatalf("la salida más reciente manda (1 s), dio %v", got)
	}
	var onlyOut Tracker
	onlyOut.Output(t0.Add(-3 * time.Second))
	if got := onlyOut.Snapshot(t0).IdleMs; got == nil || *got != 3000 {
		t.Fatalf("con solo salida de la terminal también cuenta: %v", got)
	}
}

func TestOutputPingsOnlyWhileWorking(t *testing.T) {
	var tr Tracker
	if tr.Output(t0) {
		t.Fatal("una sesión que no trabaja no despierta a las ventanas")
	}
	tr.Set(Working, "")
	if !tr.Output(t0.Add(time.Second)) {
		t.Fatal("trabajando, el primer movimiento avisa")
	}
	if tr.Output(t0.Add(3 * time.Second)) {
		t.Fatal("a los 2 s del aviso anterior, no")
	}
	if !tr.Output(t0.Add(7 * time.Second)) {
		t.Fatal("pasados 5 s vuelve a avisar")
	}
}

func TestActiveAtFollowsEvents(t *testing.T) {
	var tr Tracker
	if tr.Snapshot(t0).ActiveAt != 0 {
		t.Fatal("sin eventos no hay marca")
	}
	apply(&tr, t0, "UserPromptSubmit")
	if tr.Snapshot(t0).ActiveAt != t0.UnixMilli() {
		t.Fatal("el evento marca la actividad")
	}
}

// Un comando en segundo plano sobrevive al fin del turno y se da por terminado con el aviso de Claude, o al cortarlo.
func TestBackgroundCommands(t *testing.T) {
	var tr Tracker
	apply(&tr, t0, "UserPromptSubmit")
	tr.Apply(Event{Name: "PostToolUse", BackgroundID: "bk1", BackgroundDesc: "Correr e2e"}, t0)
	apply(&tr, t0, "Stop")
	if bg := tr.Snapshot(t0).Background; len(bg) != 1 || bg[0].ID != "bk1" || bg[0].Desc != "Correr e2e" {
		t.Fatalf("debía seguir tras el Stop: %+v", bg)
	}
	// otro comando: cortarlo con una herramienta lo saca
	tr.Apply(Event{Name: "PostToolUse", BackgroundID: "bk2"}, t0)
	tr.Apply(Event{Name: "PostToolUse", TargetID: "bk2"}, t0)
	if bg := tr.Snapshot(t0).Background; len(bg) != 1 {
		t.Fatalf("bk2 debía salir: %+v", bg)
	}
	// un aviso de otro comando no saca a bk1
	tr.Apply(Event{Name: "UserPromptSubmit", Prompt: "<task-notification>\n<task-id>otro</task-id>\n</task-notification>"}, t0)
	if len(tr.Snapshot(t0).Background) != 1 {
		t.Fatal("el aviso de otro id no debía sacar a bk1")
	}
	tr.Apply(Event{Name: "UserPromptSubmit", Prompt: "<task-notification>\n<task-id>bk1</task-id>\n<status>completed</status>\n</task-notification>"}, t0)
	if len(tr.Snapshot(t0).Background) != 0 {
		t.Fatal("el aviso de fin debía sacar a bk1")
	}
	// uno que nunca avisa se da por perdido; y cerrar la sesión limpia todo
	tr.Apply(Event{Name: "PostToolUse", BackgroundID: "bk3"}, t0)
	if len(tr.Snapshot(t0.Add(maxBgAge+time.Minute)).Background) != 0 {
		t.Fatal("debía caducar")
	}
	tr.Apply(Event{Name: "PostToolUse", BackgroundID: "bk4"}, t0)
	apply(&tr, t0, "SessionEnd")
	if len(tr.Snapshot(t0).Background) != 0 {
		t.Fatal("SessionEnd debía limpiar")
	}
}

func TestTaskDone(t *testing.T) {
	if TaskDone("hola") != "" || TaskDone("<task-notification>sin id") != "" {
		t.Fatal("no es un aviso de fin")
	}
	if got := TaskDone("<task-notification>\n<task-id> abc </task-id>"); got != "abc" {
		t.Fatalf("id: %q", got)
	}
}
