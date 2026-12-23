package app

import (
	"bytes"
	"encoding/json"
	"net/http/httptest"
	"path/filepath"
	"testing"
)

func TestApiMkdir(t *testing.T) {
	a := &App{}
	base := t.TempDir()
	post := func(parent, name string) (int, string) {
		b, _ := json.Marshal(map[string]string{"parent": parent, "name": name})
		w := httptest.NewRecorder()
		a.apiMkdir(w, httptest.NewRequest("POST", "/api/mkdir", bytes.NewReader(b)))
		return w.Code, w.Body.String()
	}
	if c, _ := post(base, "nueva"); c != 200 || !isDir(filepath.Join(base, "nueva")) {
		t.Fatalf("no creó la carpeta: %d", c)
	}
	if c, _ := post(base, "nueva"); c != 400 {
		t.Fatalf("una carpeta que ya existe debe rechazarse, dio %d", c)
	}
	for _, n := range []string{"", "..", ".", "a/b", `a\b`, "../fuera"} {
		if c, _ := post(base, n); c != 400 {
			t.Fatalf("nombre %q debía rechazarse, dio %d", n, c)
		}
	}
	if c, _ := post(filepath.Join(base, "no-existe"), "x"); c != 400 {
		t.Fatalf("padre inexistente debe rechazarse, dio %d", c)
	}
}
