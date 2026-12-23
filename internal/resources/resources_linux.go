//go:build linux

package resources

import (
	"bufio"
	"os"
	"strconv"
	"strings"
)

const (
	clkTck   = 100 // ticks de CPU por segundo en Linux (sysconf(_SC_CLK_TCK) es 100 en todas las distribuciones comunes)
	pageSize = 4096
)

// parseStat lee una línea de /proc/<pid>/stat. «pid (comm) estado ppid …»: comm puede traer espacios y paréntesis, así que
// se corta en el ÚLTIMO «)».
func parseStat(s string) (procInfo, bool) {
	i := strings.LastIndexByte(s, ')')
	if i < 0 {
		return procInfo{}, false
	}
	f := strings.Fields(s[i+1:])
	if len(f) < 22 {
		return procInfo{}, false
	}
	ppid, _ := strconv.Atoi(f[1])
	ut, _ := strconv.ParseUint(f[11], 10, 64)
	st, _ := strconv.ParseUint(f[12], 10, 64)
	rss, _ := strconv.ParseInt(f[21], 10, 64)
	return procInfo{ppid: ppid, ticks: ut + st, rssKB: rss * pageSize / 1024}, true
}

// readProcs lee pid → (padre, CPU, RSS) de todo /proc/<pid>/stat en una sola pasada.
func readProcs() map[int]procInfo {
	ents, err := os.ReadDir("/proc")
	if err != nil {
		return nil
	}
	out := make(map[int]procInfo, len(ents))
	for _, e := range ents {
		pid, err := strconv.Atoi(e.Name())
		if err != nil {
			continue
		}
		b, err := os.ReadFile("/proc/" + e.Name() + "/stat")
		if err != nil {
			continue
		}
		p, ok := parseStat(string(b))
		if !ok {
			continue
		}
		out[pid] = p
	}
	return out
}

func memAvailableMB() int {
	f, err := os.Open("/proc/meminfo")
	if err != nil {
		return 0
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	for sc.Scan() {
		if v, ok := strings.CutPrefix(sc.Text(), "MemAvailable:"); ok {
			kb, _ := strconv.Atoi(strings.Fields(v)[0])
			return kb / 1024
		}
	}
	return 0
}

// isMCP: el comando del proceso nombra «mcp» (p. ej. `npx @modelcontextprotocol/...` o `mcp-server-x`).
func isMCP(pid int) bool {
	b, err := os.ReadFile("/proc/" + strconv.Itoa(pid) + "/cmdline")
	return err == nil && strings.Contains(strings.ToLower(string(b)), "mcp")
}

func measure(r *Monitor, roots []Root, whisperPID int) View {
	return medir(r, roots, whisperPID, readProcs(), clkTck, isMCP, memAvailableMB())
}
