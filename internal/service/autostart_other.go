//go:build !windows

package service

import "errors"

func winAutostartEnabled() bool { return false }

func winSetAutostart(bool, int) error { return errors.New("solo Windows") }
