// Package procgroup corta árboles de procesos: el shell o claude y todo lo que lancen. Un proceso solo no alcanza,
// porque lo que cuelga de él seguiría vivo. En Unix es el grupo de procesos; ver procgroup_windows.go para el otro caso.
package procgroup

import "time"

// Grace es lo que se espera entre la señal suave y el corte duro.
const Grace = 2 * time.Second

// Stop pide cortar el grupo del proceso `pid` (que arrancó con Own): primero la señal suave —`hangup` es la que recibe
// un proceso cuando se cierra su terminal; si no, terminate— y, si a los Grace sigue vivo, el corte duro.
func Stop(pid int, hangup bool) {
	signal(pid, hangup)
	go func() {
		time.Sleep(Grace)
		kill(pid)
	}()
}
