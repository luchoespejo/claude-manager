//go:build !linux && !windows

package resources

// Sin /proc no hay de dónde leer el consumo: la interfaz muestra que no está disponible.
func measure(r *Monitor, roots []Root, whisperPID int) View {
	return View{Supported: false, Sessions: []Session{}}
}
