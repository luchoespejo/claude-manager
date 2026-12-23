package gitx

import (
	"strings"
	"testing"
	"time"
)

func TestIsHash(t *testing.T) {
	for _, ok := range []string{"abcd", "0123456789abcdef", strings.Repeat("a", 64)} {
		if !IsHash(ok) {
			t.Errorf("%q debía ser hash", ok)
		}
	}
	for _, bad := range []string{"", "abc", "ABCD", "--help", "abcg", "a b c d", strings.Repeat("a", 65)} {
		if IsHash(bad) {
			t.Errorf("%q no debía ser hash", bad)
		}
	}
}

func TestRunReportsStderrAndTimeout(t *testing.T) {
	dir := t.TempDir()
	if _, err := Run(dir, 5*time.Second, nil, "init", "-q"); err != nil {
		t.Fatal(err)
	}
	_, err := Run(dir, 5*time.Second, nil, "rev-parse", "--verify", "no-existe")
	if err == nil || err.Error() == "" {
		t.Errorf("debía devolver el motivo de git, no un error vacío: %v", err)
	}
	if _, err := Run(dir, time.Nanosecond, nil, "status"); err == nil || !strings.Contains(err.Error(), "tardó más de") {
		t.Errorf("timeout: %v", err)
	}
}

func TestCleanEnvDropsManagerVars(t *testing.T) {
	t.Setenv("CPM3_SECRETO", "x")
	t.Setenv("CPM_OTRO", "y")
	for _, kv := range cleanEnv() {
		if strings.HasPrefix(kv, "CPM") {
			t.Errorf("no debía heredar %s", strings.SplitN(kv, "=", 2)[0])
		}
	}
}
