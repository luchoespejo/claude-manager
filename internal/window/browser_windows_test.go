//go:build windows

package window

import "testing"

func TestFindBrowserIn(t *testing.T) {
	env := map[string]string{"ProgramFiles(x86)": `C:\Program Files (x86)`, "ProgramFiles": `C:\Program Files`, "LocalAppData": `C:\Users\x\AppData\Local`}
	getenv := func(k string) string { return env[k] }
	edge := `C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe`
	chrome := `C:\Program Files\Google\Chrome\Application\chrome.exe`

	if got := findBrowserIn(getenv, func(p string) bool { return p == edge || p == chrome }); got != edge {
		t.Fatalf("con Edge y Chrome debía elegir Edge, dio %q", got)
	}
	if got := findBrowserIn(getenv, func(p string) bool { return p == chrome }); got != chrome {
		t.Fatalf("solo con Chrome debía elegir Chrome, dio %q", got)
	}
}

func TestPlatformArgsAbreMaximizada(t *testing.T) {
	if got := sizeArgs(); len(got) != 1 || got[0] != "--start-maximized" {
		t.Fatalf("en Windows debía abrir maximizada: %v", got)
	}
}
