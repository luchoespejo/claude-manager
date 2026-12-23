//go:build !windows

package term

import (
	"os"
	"os/exec"

	"github.com/creack/pty"
)

// startPTY lanza cmd con un pty de Unix del tamaño pedido.
func startPTY(cmd *exec.Cmd, rows, cols uint16) (ptyConn, error) {
	f, err := pty.StartWithSize(cmd, &pty.Winsize{Rows: rows, Cols: cols})
	if err != nil {
		return nil, err
	}
	return filePTY{File: f, cmd: cmd}, nil
}

func setWinsize(f *os.File, rows, cols uint16) {
	pty.Setsize(f, &pty.Winsize{Rows: rows, Cols: cols})
}
