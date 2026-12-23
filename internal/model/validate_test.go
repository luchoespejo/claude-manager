package model

import "testing"

func TestValidModel(t *testing.T) {
	for _, ok := range []string{"opus", "claude-sonnet-5-5", "opus[1m]", "a.b_c"} {
		if !ValidModel(ok) {
			t.Errorf("%q debía valer", ok)
		}
	}
	for _, bad := range []string{"", "a b", "x;rm", "--flag ", "$(x)", string(make([]byte, 61))} {
		if ValidModel(bad) {
			t.Errorf("%q no debía valer", bad)
		}
	}
}

func TestValidEffort(t *testing.T) {
	if !ValidEffort("xhigh") || ValidEffort("") || ValidEffort("ultra") {
		t.Fatal("solo low, medium, high, xhigh y max")
	}
}
