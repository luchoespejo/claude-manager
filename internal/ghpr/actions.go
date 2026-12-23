package ghpr

import (
	"errors"
	"os"
	"strconv"
	"strings"
)

// Acciones que escriben en GitHub: dejar una revisión (comentar, aprobar, pedir cambios) y mergear. Las dispara la persona
// desde el panel, después de un cuadro de confirmación; un agente revisor no las llama, propone y la persona decide.
// GitHub hace cumplir sus propias reglas (protección de rama, revisiones obligatorias, permisos): si algo no se puede,
// el error de gh vuelve tal cual.

var (
	ErrBadEvent  = errors.New("acción de revisión inválida")
	ErrNeedBody  = errors.New("falta el texto: comentar y pedir cambios lo necesitan")
	ErrBadMethod = errors.New("método de merge inválido")
	ErrLongBody  = errors.New("el texto es demasiado largo")
)

// reviewBodyMax es un tope propio, holgado: GitHub acepta comentarios de hasta 65536 caracteres.
const reviewBodyMax = 60000

// reviewArgs arma el pedido de una revisión. El texto va como argumento de -b, sin shell: no hay forma de que se
// interprete como otra opción.
func reviewArgs(repo string, n int, event, body string) ([]string, error) {
	if !ValidRepo(repo) {
		return nil, ErrBadRepo
	}
	if n <= 0 {
		return nil, ErrBadNumber
	}
	flag := map[string]string{"comment": "--comment", "approve": "--approve", "request_changes": "--request-changes"}[event]
	if flag == "" {
		return nil, ErrBadEvent
	}
	body = strings.TrimSpace(body)
	if body == "" && event != "approve" {
		return nil, ErrNeedBody
	}
	if len([]rune(body)) > reviewBodyMax {
		return nil, ErrLongBody
	}
	args := []string{"pr", "review", strconv.Itoa(n), "-R", repo, flag}
	if body != "" {
		args = append(args, "-b", body)
	}
	return args, nil
}

// mergeArgs arma el merge. --delete-branch con -R borra solo la rama remota: no hay checkout local que tocar.
func mergeArgs(repo string, n int, method string, deleteBranch bool) ([]string, error) {
	if !ValidRepo(repo) {
		return nil, ErrBadRepo
	}
	if n <= 0 {
		return nil, ErrBadNumber
	}
	flag := map[string]string{"merge": "--merge", "squash": "--squash", "rebase": "--rebase"}[method]
	if flag == "" {
		return nil, ErrBadMethod
	}
	args := []string{"pr", "merge", strconv.Itoa(n), "-R", repo, flag}
	if deleteBranch {
		args = append(args, "--delete-branch")
	}
	return args, nil
}

// Review deja una revisión en el PR. Después se olvida la bandeja guardada, así la próxima consulta muestra el estado nuevo.
func (s *Service) Review(repo string, n int, event, body string) error {
	args, err := reviewArgs(repo, n, event, body)
	if err != nil {
		return err
	}
	return s.write(args)
}

// Merge mergea el PR con el método elegido.
func (s *Service) Merge(repo string, n int, method string, deleteBranch bool) error {
	args, err := mergeArgs(repo, n, method, deleteBranch)
	if err != nil {
		return err
	}
	return s.write(args)
}

func (s *Service) write(args []string) error {
	// Carpeta neutra, igual que la bandeja: gh no tiene que tomar el repo en el que esté parado el servidor.
	_, err := runGh(os.TempDir(), args...)
	s.mu.Lock()
	s.inboxAt = s.inboxAt.AddDate(-1, 0, 0)
	s.mu.Unlock()
	if err != nil {
		return &GhError{err}
	}
	return nil
}
