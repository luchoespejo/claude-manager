package app

import (
	"runtime/debug"
	"testing"
)

func TestCompiled(t *testing.T) {
	for in, want := range map[string]string{
		"v0.3.0":                               "v0.3.0",
		"v0.3.0-beta.1":                        "v0.3.0-beta.1",
		"v0.2.3-0.20261223170312-43b08dc93cf1": "",
		"v0.2.3-0.20261223170312-43b08dc93cf1+dirty": "",
		"(devel)": "",
	} {
		info := &debug.BuildInfo{Main: debug.Module{Version: in}, Settings: []debug.BuildSetting{{Key: "vcs.revision", Value: "43b08dc93cf1"}}}
		if got := compiled(info); got.Version != want || got.Commit != "43b08dc" {
			t.Errorf("%s: dio %+v, quería la versión %q", in, got, want)
		}
	}
	if got := compiled(nil); got.Version != "" || got.Sistema == "" {
		t.Errorf("sin datos de compilación dio %+v", got)
	}
}
