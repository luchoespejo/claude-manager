package jira

import (
	"context"
	"encoding/json"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
)

func TestDiffJira(t *testing.T) {
	old := map[string]jiraSnap{
		"PROY-1": {Status: "Por hacer", Category: "todo", Summary: "uno"},
		"PROY-2": {Status: "En QA", Category: "doing", Summary: "dos"},
		"PROY-3": {Status: "Listo", Category: "done", Summary: "tres"},
		"PROY-9": {Status: "En QA", Category: "doing", Summary: "nueve"},
	}
	now := []Issue{
		{Key: "PROY-1", Summary: "uno", Status: "En desarrollo", Category: "doing"}, // cambió de estado
		{Key: "PROY-2", Summary: "dos", Status: "En QA", Category: "doing"},         // igual
		{Key: "PROY-3", Summary: "tres", Status: "Listo", Category: "done"},         // ya estaba hecha
		{Key: "PROY-4", Summary: "cuatro", Status: "Por hacer", Category: "todo"},   // nueva
		{Key: "PROY-5", Summary: "cinco", Status: "Listo", Category: "done"},        // aparece ya hecha: no avisa
	}
	all := diffJira(old, now, Alerts{Assigned: true, Status: true, Removed: true})
	got := map[string]string{}
	for _, e := range all {
		got[e.Key] = e.Kind
	}
	want := map[string]string{"PROY-1": "status", "PROY-4": "assigned", "PROY-9": "removed"}
	if len(got) != len(want) {
		t.Fatalf("eventos: %v", got)
	}
	for k, v := range want {
		if got[k] != v {
			t.Errorf("%s: %q, quería %q", k, got[k], v)
		}
	}
	if only := diffJira(old, now, Alerts{Assigned: true}); len(only) != 1 || only[0].Key != "PROY-4" {
		t.Errorf("con solo «asignadas» debía quedar PROY-4: %v", only)
	}
	if none := diffJira(old, now, Alerts{}); len(none) != 0 {
		t.Errorf("sin avisos activados no debía haber eventos: %v", none)
	}
}

func TestPollFirstTimeIsQuietThenAnnounces(t *testing.T) {
	var searches atomic.Int32
	srv := fakeJira(t, &searches)
	defer srv.Close()
	j, _ := testJira(t)
	var notified atomic.Int32
	j.notify = func(e []Event) { notified.Add(int32(len(e))) }
	tk := "tok-secreto"
	v, err := j.CreateAccount(Body{Name: "Acme", Site: srv.URL, Email: "ana@mail.com", Token: &tk})
	if err != nil {
		t.Fatal(err)
	}

	if evs := j.Poll(context.Background()); len(evs) != 0 {
		t.Fatalf("la primera consulta solo toma la foto, dio %v", evs)
	}
	// Una tarjeta que ya no está (te la sacaron) y un cambio de estado: se simula editando la foto guardada.
	j.mu.Lock()
	j.snap[v.ID]["PROY-1"] = jiraSnap{Status: "Abierta", Category: "todo", Summary: "Vieja"}
	delete(j.snap[v.ID], "PROY-2")
	j.mu.Unlock()
	evs := j.Poll(context.Background())
	if len(evs) != 2 || notified.Load() != 2 {
		t.Fatalf("debían ser 2 novedades, hubo %v (avisadas %d)", evs, notified.Load())
	}
	view := j.eventsView()
	if view.Unseen != 2 || view.Events[0].AccountName != "Acme" {
		t.Errorf("lista de avisos: %+v", view)
	}
	// Persisten: otra instancia sobre el mismo runtime ve lo mismo y no repite la «primera vez».
	j2 := New(filepath.Dir(j.file), Deps{})
	if len(j2.events) != 2 || len(j2.snap[v.ID]) == 0 {
		t.Errorf("no se guardó el estado: %d eventos, foto %v", len(j2.events), j2.snap)
	}
	j.MarkSeen([]string{view.Events[0].ID}, false)
	if j.eventsView().Unseen != 1 {
		t.Error("marcar uno como visto debía dejar 1 sin ver")
	}
}

func TestAdfAndBranchAndPrompt(t *testing.T) {
	doc := `{"type":"doc","content":[
	  {"type":"paragraph","content":[{"type":"text","text":"Hoy se ve un error genérico."}]},
	  {"type":"bulletList","content":[
	    {"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"Mostrar mensaje"}]}]},
	    {"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"Botón para volver"}]}]}]}]}`
	got := adfText(json.RawMessage(doc))
	if !strings.Contains(got, "Hoy se ve un error genérico.") || !strings.Contains(got, "• Mostrar mensaje") || !strings.Contains(got, "• Botón para volver") {
		t.Errorf("adf: %q", got)
	}
	if adfText(json.RawMessage(`"texto plano"`)) != "texto plano" || adfText(nil) != "" {
		t.Error("adf: texto plano o vacío")
	}
	for _, c := range []struct{ typ, key, sum, want string }{
		{"Bug", "PROY-707", "Mensaje claro cuando la sesión se revoca", "fix/PROY-707-mensaje-claro-cuando-la-sesion-se-revoca"},
		{"Story", "PROY-1", "Gráfico de ranking", "feat/PROY-1-grafico-de-ranking"},
		{"Task", "OP-2", "¡¡Revisar!!", "feat/OP-2-revisar"},
		{"Bug", "PROY-3", "???", "fix/PROY-3"},
	} {
		if g := suggestBranch(c.typ, c.key, c.sum); g != c.want {
			t.Errorf("rama: %q, quería %q", g, c.want)
		}
	}
	long := suggestBranch("Task", "PROY-9", strings.Repeat("palabra ", 30))
	if len(long) > 70 || strings.HasSuffix(long, "-") {
		t.Errorf("rama larga: %q", long)
	}
}
