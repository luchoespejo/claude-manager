//go:build windows

package resources

import (
	"strings"
	"unsafe"

	"golang.org/x/sys/windows"
)

// El tiempo de CPU de Windows viene en intervalos de 100 ns: 10 millones por segundo.
const ticksPorSegundo = 1e7

var (
	psapi            = windows.NewLazySystemDLL("psapi.dll")
	procMemoryInfo   = psapi.NewProc("GetProcessMemoryInfo")
	kernel32         = windows.NewLazySystemDLL("kernel32.dll")
	procGlobalMemory = kernel32.NewProc("GlobalMemoryStatusEx")
)

type procMemoryCounters struct {
	cb, PageFaultCount                                 uint32
	PeakWorkingSetSize, WorkingSetSize                 uintptr
	QuotaPeakPagedPoolUsage, QuotaPagedPoolUsage       uintptr
	QuotaPeakNonPagedPoolUsage, QuotaNonPagedPoolUsage uintptr
	PagefileUsage, PeakPagefileUsage                   uintptr
}

type memoryStatusEx struct {
	Length, MemoryLoad                                                             uint32
	TotalPhys, AvailPhys, TotalPageFile, AvailPageFile, TotalVirtual, AvailVirtual uint64
	AvailExtendedVirtual                                                           uint64
}

// exeNames guarda el nombre del ejecutable de cada proceso de la última lectura: es lo único barato que Windows da para
// reconocer un MCP (la línea de comando exigiría leer la memoria de cada proceso).
var exeNames = map[int]string{}

// readProcs toma una foto de la tabla de procesos (pid, padre, nombre) y le suma, de cada uno, la CPU y la memoria. Los
// procesos que no se dejan abrir (de sistema, de otro usuario) quedan con CPU y memoria en cero.
func readProcs() map[int]procInfo {
	snap, err := windows.CreateToolhelp32Snapshot(windows.TH32CS_SNAPPROCESS, 0)
	if err != nil {
		return nil
	}
	defer windows.CloseHandle(snap)
	var e windows.ProcessEntry32
	e.Size = uint32(unsafe.Sizeof(e))
	out := map[int]procInfo{}
	names := map[int]string{}
	for err = windows.Process32First(snap, &e); err == nil; err = windows.Process32Next(snap, &e) {
		pid := int(e.ProcessID)
		p := procInfo{ppid: int(e.ParentProcessID)}
		names[pid] = windows.UTF16ToString(e.ExeFile[:])
		if pid != 0 {
			if h, err := windows.OpenProcess(windows.PROCESS_QUERY_LIMITED_INFORMATION, false, e.ProcessID); err == nil {
				var c, x, k, u windows.Filetime
				if windows.GetProcessTimes(h, &c, &x, &k, &u) == nil {
					p.ticks = filetime(k) + filetime(u)
				}
				var m procMemoryCounters
				m.cb = uint32(unsafe.Sizeof(m))
				if r, _, _ := procMemoryInfo.Call(uintptr(h), uintptr(unsafe.Pointer(&m)), uintptr(m.cb)); r != 0 {
					p.rssKB = int64(m.WorkingSetSize / 1024)
				}
				windows.CloseHandle(h)
			}
		}
		out[pid] = p
	}
	exeNames = names
	return out
}

func filetime(f windows.Filetime) uint64 { return uint64(f.HighDateTime)<<32 | uint64(f.LowDateTime) }

func memAvailableMB() int {
	var s memoryStatusEx
	s.Length = uint32(unsafe.Sizeof(s))
	if r, _, _ := procGlobalMemory.Call(uintptr(unsafe.Pointer(&s))); r == 0 {
		return 0
	}
	return int(s.AvailPhys / 1024 / 1024)
}

// isMCP: el ejecutable nombra «mcp». Un servidor MCP lanzado con `node server.js` no se reconoce; es una aproximación, igual que
// en Linux, donde se mira el comando entero.
func isMCP(pid int) bool { return strings.Contains(strings.ToLower(exeNames[pid]), "mcp") }

func measure(r *Monitor, roots []Root, whisperPID int) View {
	procs := readProcs()
	if procs == nil {
		return View{Supported: false, Sessions: []Session{}}
	}
	return medir(r, roots, whisperPID, procs, ticksPorSegundo, isMCP, memAvailableMB())
}
