package ghpr

import (
	"encoding/json"
	"testing"
)

func TestSummarizeChecks(t *testing.T) {
	cases := map[string]struct {
		json string
		want string
	}{
		"sin checks":    {`[]`, "none"},
		"todo verde":    {`[{"status":"COMPLETED","conclusion":"SUCCESS"},{"state":"SUCCESS"}]`, "success"},
		"saltado ok":    {`[{"status":"COMPLETED","conclusion":"SKIPPED"},{"status":"COMPLETED","conclusion":"NEUTRAL"}]`, "success"},
		"uno corriendo": {`[{"status":"COMPLETED","conclusion":"SUCCESS"},{"status":"IN_PROGRESS"}]`, "pending"},
		"falla gana":    {`[{"status":"IN_PROGRESS"},{"status":"COMPLETED","conclusion":"FAILURE"}]`, "failure"},
		"status ctx":    {`[{"state":"ERROR"}]`, "failure"},
		"timeout":       {`[{"status":"COMPLETED","conclusion":"TIMED_OUT"}]`, "failure"},
	}
	for name, c := range cases {
		var g ghPR
		if err := json.Unmarshal([]byte(`{"statusCheckRollup":`+c.json+`}`), &g); err != nil {
			t.Fatal(err)
		}
		if got := summarizeChecks(g); got != c.want {
			t.Errorf("%s: %q, quería %q", name, got, c.want)
		}
	}
}

func TestPRView(t *testing.T) {
	var g ghPR
	raw := `{"number":7,"title":"feat: x","body":"desc","url":"https://github.com/o/r/pull/7","isDraft":true,
		"headRefName":"feat/x","baseRefName":"main","additions":10,"deletions":2,"changedFiles":3,
		"mergeStateStatus":"DIRTY","reviewDecision":"CHANGES_REQUESTED","author":{"login":"ana"}}`
	if err := json.Unmarshal([]byte(raw), &g); err != nil {
		t.Fatal(err)
	}
	v := g.view(false)
	if v.Number != 7 || v.Author != "ana" || !v.Draft || !v.Conflicts || v.Review != "changes" || v.Checks != "none" || v.Files != 3 {
		t.Fatalf("vista mal armada: %+v", v)
	}
	if v.Body != "" {
		t.Fatal("el listado no debe traer la descripción")
	}
	if g.view(true).Body != "desc" {
		t.Fatal("el detalle sí trae la descripción")
	}
}

// Un número que no es un entero positivo no llega a gh: se rechaza con un error propio, sin ejecutar nada.
func TestGetRejectsBadNumber(t *testing.T) {
	s := New()
	for _, n := range []int{0, -1} {
		if _, err := s.Get(t.TempDir(), n); err != ErrBadNumber {
			t.Errorf("%d debía dar ErrBadNumber, dio %v", n, err)
		}
	}
}
