//go:build windows

package procgroup

import (
	"os"
	"os/exec"
	"sync"
	"unsafe"

	"golang.org/x/sys/windows"
)

// En Windows no hay grupos de procesos como en Unix: el equivalente es el Job Object. Cada proceso que lanzamos se mete en
// uno propio (Adopt) con «matar al cerrar»: terminar el job (Stop) o cerrar su manejador (Release, o el fin de este servidor)
// mata también todo lo que el proceso lanzó. Sin esto, cancelar una sesión o un worker dejaba subprocesos vivos gastando API.
//
// Un job por proceso y no uno solo para todos: así Stop corta el árbol de una sesión sin tocar las demás. Los jobs anidados
// existen desde Windows 8, así que no molesta que el servidor ya corra dentro de uno.

var (
	mu   sync.Mutex
	jobs = map[int]windows.Handle{}
)

// Own no hace nada: no hay grupo que crear al lanzar. El árbol se asegura después, con Adopt.
func Own(cmd *exec.Cmd) {}

// Adopt mete el proceso pid (ya lanzado) en un job propio. Es mejor esfuerzo: si algo falla, Stop sigue cortando el proceso solo.
// Lo que el proceso alcance a lanzar entre su arranque y esta llamada queda fuera del job; en la práctica son microsegundos.
func Adopt(pid int) {
	job, err := windows.CreateJobObject(nil, nil)
	if err != nil {
		return
	}
	var info windows.JOBOBJECT_EXTENDED_LIMIT_INFORMATION
	info.BasicLimitInformation.LimitFlags = windows.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
	if _, err := windows.SetInformationJobObject(job, windows.JobObjectExtendedLimitInformation,
		uintptr(unsafe.Pointer(&info)), uint32(unsafe.Sizeof(info))); err != nil {
		windows.CloseHandle(job)
		return
	}
	proc, err := windows.OpenProcess(windows.PROCESS_SET_QUOTA|windows.PROCESS_TERMINATE, false, uint32(pid))
	if err != nil {
		windows.CloseHandle(job)
		return
	}
	defer windows.CloseHandle(proc)
	if err := windows.AssignProcessToJobObject(job, proc); err != nil {
		windows.CloseHandle(job)
		return
	}
	mu.Lock()
	jobs[pid] = job
	mu.Unlock()
}

// Release cierra el job de pid cuando el proceso ya terminó: por «matar al cerrar», se lleva lo que haya quedado vivo.
func Release(pid int) {
	mu.Lock()
	job, ok := jobs[pid]
	delete(jobs, pid)
	mu.Unlock()
	if ok {
		windows.CloseHandle(job)
	}
}

// signal no tiene equivalente suave en Windows (no hay SIGHUP/SIGTERM para procesos sin ventana): el corte es kill.
func signal(pid int, hangup bool) {}

func kill(pid int) {
	mu.Lock()
	job, ok := jobs[pid]
	delete(jobs, pid)
	mu.Unlock()
	if ok {
		windows.TerminateJobObject(job, 1)
		windows.CloseHandle(job)
		return
	}
	if p, err := os.FindProcess(pid); err == nil {
		p.Kill()
	}
}
