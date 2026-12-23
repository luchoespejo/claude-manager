package app

import (
	"runtime/debug"
	"testing"
)

func TestVersionFrom(t *testing.T) {
	got := versionFrom([]debug.BuildSetting{
		{Key: "vcs.revision", Value: "5339f6d1234567890"},
		{Key: "vcs.modified", Value: "true"},
		{Key: "vcs.time", Value: "2026-10-25T20:00:00Z"},
	})
	if got.Commit != "5339f6d" || !got.Modified || got.Time != "2026-10-25T20:00:00Z" {
		t.Fatalf("versión: %+v", got)
	}
	if got := versionFrom(nil); got.Commit != "dev" || got.Modified {
		t.Fatalf("sin datos de git tiene que ser dev: %+v", got)
	}
}
