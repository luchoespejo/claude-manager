package gitpanel

import "testing"

func TestParseStatus(t *testing.T) {
	out := "# branch.oid abc\x00# branch.head main\x00# branch.upstream origin/main\x00# branch.ab +2 -1\x00" +
		"1 .M N... 100644 100644 100644 aaa bbb src/a.go\x00" +
		"2 R. N... 100644 100644 100644 aaa bbb R100 nuevo.go\x00viejo.go\x00" +
		"u UU N... 100644 100644 100644 100644 aaa bbb ccc choque.go\x00" +
		"? sin seguir.txt\x00"
	st := ParseStatus([]byte(out))
	if st.Branch != "main" || st.Detached || st.Upstream != "origin/main" || !st.HasAB || st.Ahead != 2 || st.Behind != 1 {
		t.Fatalf("cabecera: %+v", st)
	}
	want := []File{
		{Path: "src/a.go", X: ".", Y: "M", Kind: "change"},
		{Path: "nuevo.go", X: "R", Y: ".", Orig: "viejo.go", Kind: "rename"},
		{Path: "choque.go", X: "U", Y: "U", Kind: "conflict"},
		{Path: "sin seguir.txt", X: "?", Y: "?", Kind: "untracked"},
	}
	if len(st.Files) != len(want) {
		t.Fatalf("archivos: %+v", st.Files)
	}
	for i := range want {
		if st.Files[i] != want[i] {
			t.Errorf("archivo %d: %+v, quería %+v", i, st.Files[i], want[i])
		}
	}
}

func TestParseStatusDetachedWithoutUpstream(t *testing.T) {
	st := ParseStatus([]byte("# branch.head (detached)\x00"))
	if !st.Detached || st.HasAB || st.Upstream != "" || st.Files == nil {
		t.Fatalf("detached: %+v", st)
	}
}

func TestParseLog(t *testing.T) {
	out := "h1\x1fp1 p2\x1fAna\x1f1700000000\x1fHEAD -> main\x1fmerge\x1e\nh2\x1f\x1fLuis\x1f1600000000\x1f\x1fprimero\x1e" + "roto\x1e"
	cs := ParseLog([]byte(out))
	if len(cs) != 2 || cs[0].Hash != "h1" || len(cs[0].Parents) != 2 || cs[0].At != 1700000000 || cs[1].Parents == nil || len(cs[1].Parents) != 0 {
		t.Fatalf("log: %+v", cs)
	}
}
