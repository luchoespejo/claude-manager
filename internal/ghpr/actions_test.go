package ghpr

import (
	"strings"
	"testing"
)

func TestReviewArgs(t *testing.T) {
	got, err := reviewArgs("org/api", 7, "request_changes", "  falta el test  ")
	if err != nil || strings.Join(got, " ") != "pr review 7 -R org/api --request-changes -b falta el test" {
		t.Fatalf("%q %v", got, err)
	}
	// Aprobar sin texto vale; un texto que parece una opción sigue siendo el valor de -b.
	if got, err = reviewArgs("org/api", 7, "approve", ""); err != nil || strings.Join(got, " ") != "pr review 7 -R org/api --approve" {
		t.Fatalf("%q %v", got, err)
	}
	if got, _ = reviewArgs("org/api", 7, "comment", "--approve"); got[len(got)-2] != "-b" || got[len(got)-1] != "--approve" {
		t.Fatalf("%q", got)
	}
	for _, c := range []struct {
		repo, event, body string
		n                 int
		want              error
	}{
		{"org/api", "comment", "", 7, ErrNeedBody},
		{"org/api", "request_changes", " ", 7, ErrNeedBody},
		{"org/api", "merge", "x", 7, ErrBadEvent},
		{"org/api --web", "approve", "", 7, ErrBadRepo},
		{"org/api", "approve", "", 0, ErrBadNumber},
		{"org/api", "comment", strings.Repeat("x", reviewBodyMax+1), 7, ErrLongBody},
	} {
		if _, err := reviewArgs(c.repo, c.n, c.event, c.body); err != c.want {
			t.Errorf("%+v: %v", c, err)
		}
	}
}

func TestMergeArgs(t *testing.T) {
	got, err := mergeArgs("org/api", 3, "squash", true)
	if err != nil || strings.Join(got, " ") != "pr merge 3 -R org/api --squash --delete-branch" {
		t.Fatalf("%q %v", got, err)
	}
	if _, err := mergeArgs("org/api", 3, "--admin", false); err != ErrBadMethod {
		t.Fatal(err)
	}
	if _, err := mergeArgs("-R/x", 3, "merge", false); err != ErrBadRepo {
		t.Fatal(err)
	}
}
