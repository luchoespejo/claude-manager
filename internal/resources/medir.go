//go:build linux || windows

package resources

import (
	"os"
	"sort"
	"time"
)

// procInfo es lo que se sabe de un proceso: quién es su padre, cuánta CPU gastó (en la unidad del sistema, ver ticksPorSeg) y
// su memoria residente.
type procInfo struct {
	ppid  int
	ticks uint64
	rssKB int64
}

// medir arma la vista sumando, por sesión, su proceso y todos los descendientes. Lo que cambia entre sistemas (leer la tabla de
// procesos, la unidad de CPU, la memoria libre, reconocer un MCP) llega por parámetro.
func medir(r *Monitor, roots []Root, whisperPID int, procs map[int]procInfo, ticksPorSeg float64, isMCP func(pid int) bool, freeMB int) View {
	now := time.Now()
	kids := make(map[int][]int, len(procs))
	for pid, p := range procs {
		kids[p.ppid] = append(kids[p.ppid], pid)
	}
	v := View{Supported: true, At: now.UnixMilli(), Sessions: []Session{}}
	elapsed := now.Sub(r.prevAt).Seconds()
	ticks := make(map[string]uint64, len(roots))
	for _, rt := range roots {
		var kb int64
		var tk uint64
		procsN, mcp := 0, 0
		seen := map[int]bool{}
		stack := []int{rt.PID}
		for len(stack) > 0 {
			pid := stack[len(stack)-1]
			stack = stack[:len(stack)-1]
			p, ok := procs[pid]
			if !ok || seen[pid] { // en Windows un pid puede reciclarse y cerrar un ciclo de padres
				continue
			}
			seen[pid] = true
			kb += p.rssKB
			tk += p.ticks
			procsN++
			if pid != rt.PID && isMCP(pid) {
				mcp++
			}
			stack = append(stack, kids[pid]...)
		}
		ticks[rt.ID] = tk
		cpu := 0.0
		if prev, ok := r.prevTicks[rt.ID]; ok && elapsed > 0.5 && tk >= prev {
			cpu = float64(tk-prev) / ticksPorSeg / elapsed * 100
		}
		v.Sessions = append(v.Sessions, Session{ID: rt.ID, Name: rt.Name, MB: int(kb / 1024), CPU: cpu, Procs: procsN, MCP: mcp})
		v.TotalMB += int(kb / 1024)
	}
	sort.Slice(v.Sessions, func(i, j int) bool { return v.Sessions[i].MB > v.Sessions[j].MB })
	r.prevTicks, r.prevAt = ticks, now

	v.ManagerMB = int(procs[os.Getpid()].rssKB / 1024)
	v.FreeMB = freeMB
	if pid := whisperPID; pid > 0 {
		v.Whisper = Whisper{Loaded: true, MB: int(procs[pid].rssKB / 1024)}
	}
	return v
}
