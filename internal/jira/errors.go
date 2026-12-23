package jira

import "errors"

// Errores que el servicio devuelve para que quien lo llame (el handler HTTP, por ejemplo) decida qué hacer con cada uno
// sin mirar el texto. Este paquete no sabe de códigos HTTP: solo dice qué pasó.
var (
	ErrNotFound = errors.New("cuenta inexistente")
	ErrNoToken  = errors.New("esta cuenta no tiene token")
)

// InputError es un error en los datos que mandó quien llama (un campo inválido, una confirmación que falta).
type InputError struct{ Err error }

func (e *InputError) Error() string { return e.Err.Error() }
func (e *InputError) Unwrap() error { return e.Err }

func inputErr(msg string) error { return &InputError{errors.New(msg)} }

// IsNotFoundUpstream dice si Jira respondió que lo pedido no existe (404). Lo usa quien traduce errores a códigos.
func IsNotFoundUpstream(err error) bool {
	var je *APIError
	return errors.As(err, &je) && je.status == 404
}

var errNoSaveToken = errors.New("no se pudo guardar el token")
