package attach

import "testing"

func TestName(t *testing.T) {
	for in, want := range map[string]string{
		"informe final.PDF":    "informe_final.pdf",
		"../../etc/paswd.txt":  "paswd.txt",
		`C:\Users\x\datos.csv`: "datos.csv",
		"run.sh":               "",
		"sin_extension":        "",
		"..json":               "archivo.json",
		"ñandú ¿qué?.md":       "and_qu.md",
	} {
		if got := Name(in); got != want {
			t.Errorf("Name(%q) = %q, quería %q", in, got, want)
		}
	}
}

func TestContentOK(t *testing.T) {
	elf := []byte("\x7fELF\x02\x01\x01\x00")
	for _, c := range []struct {
		ext  string
		data []byte
		ok   bool
	}{
		{".pdf", []byte("%PDF-1.7 ..."), true},
		{".pdf", elf, false},
		{".docx", []byte("PK\x03\x04rest"), true},
		{".xlsx", []byte("MZ\x90\x00"), false},
		{".txt", []byte("hola ñandú"), true},
		{".csv", []byte("a,b\n1,\x00"), false},
		{".json", []byte("\xff\xfe\xfa"), false},
		{".md", elf, false},
	} {
		if got := ContentOK(c.ext, c.data); got != c.ok {
			t.Errorf("%s %q: %v, quería %v", c.ext, c.data[:min(len(c.data), 6)], got, c.ok)
		}
	}
}
