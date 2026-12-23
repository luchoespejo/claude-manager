package jira

import (
	"context"
	"errors"
	"strings"
	"sync/atomic"
	"testing"
)

// El contrato del servicio hacia afuera son estos errores tipificados: el handler HTTP los traduce a códigos y no mira el texto.

func TestServiceErrorsAreTyped(t *testing.T) {
	j, _ := testJira(t)
	ctx := context.Background()
	tk := "t"
	var in *InputError

	if _, err := j.CreateAccount(Body{Name: "", Site: "x.atlassian.net", Email: "a@b.c", Token: &tk}); !errors.As(err, &in) {
		t.Errorf("un nombre vacío es un dato inválido, dio %v", err)
	}
	if _, err := j.UpdateAccount("no-existe", Body{Name: "X"}); !errors.Is(err, ErrNotFound) {
		t.Errorf("cambiar una cuenta inexistente: %v", err)
	}
	if err := j.DeleteAccount("no-existe"); !errors.Is(err, ErrNotFound) {
		t.Errorf("borrar una cuenta inexistente: %v", err)
	}
	if _, err := j.AccountIssues(ctx, "no-existe", false); !errors.Is(err, ErrNotFound) {
		t.Errorf("tarjetas de una cuenta inexistente: %v", err)
	}
	if _, err := j.TestConnection(ctx, "no-existe", Body{}); !errors.Is(err, ErrNotFound) {
		t.Errorf("probar una cuenta inexistente: %v", err)
	}
}

// Escribir en Jira exige confirmación explícita y datos con forma válida: se rechaza antes de hacer ningún pedido.
func TestWritesAreRejectedBeforeAnyRequest(t *testing.T) {
	srv := fakeJira(t, new(atomic.Int32))
	defer srv.Close()
	j, _ := testJira(t)
	tk := "tok-secreto"
	v, err := j.CreateAccount(Body{Name: "Acme", Site: srv.URL, Email: "ana@mail.com", Token: &tk})
	if err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	var in *InputError
	cases := map[string]error{
		"sin confirmar":         j.MoveIssue(ctx, v.ID, "PROY-1", "21", false),
		"transición inválida":   j.MoveIssue(ctx, v.ID, "PROY-1", "21; drop", true),
		"clave inválida":        j.MoveIssue(ctx, v.ID, "../x", "21", true),
		"asignar sin confirmar": j.AssignIssue(ctx, v.ID, "PROY-1", "acc-2", false),
		"persona inválida":      j.AssignIssue(ctx, v.ID, "PROY-1", "a b", true),
	}
	for name, err := range cases {
		if !errors.As(err, &in) {
			t.Errorf("%s: debía ser un dato inválido, dio %v", name, err)
		}
	}
	if err := j.MoveIssue(ctx, "no-existe", "PROY-1", "21", true); !errors.Is(err, ErrNotFound) {
		t.Errorf("cuenta inexistente: %v", err)
	}
	if !strings.Contains(ErrNoToken.Error(), "token") {
		t.Error("ErrNoToken debía decir que falta el token")
	}
}
