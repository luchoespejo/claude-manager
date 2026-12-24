package app

import (
	"net/http"
	"net/http/httptest"
	"testing"
	"time"
)

func TestLatestRelease(t *testing.T) {
	pedidos, estado, cuerpo := 0, http.StatusOK, `{"tag_name":"v0.5.0"}`
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		pedidos++
		w.WriteHeader(estado)
		w.Write([]byte(cuerpo))
	}))
	defer srv.Close()

	var l latestRelease
	pedir := func(want string, n int) {
		t.Helper()
		if got := l.get(t.Context(), srv.URL); got != want || pedidos != n {
			t.Fatalf("dio %q con %d pedidos; esperaba %q con %d", got, pedidos, want, n)
		}
	}
	pedir("v0.5.0", 1)
	pedir("v0.5.0", 1) // la segunda sale de lo guardado

	// Un fallo no borra lo que se sabía ni hace insistir en cada pedido.
	l.next, estado = time.Time{}, http.StatusForbidden
	pedir("v0.5.0", 2)
	pedir("v0.5.0", 2)

	// Algo que no es un número de versión no llega a la interfaz.
	l.next, estado, cuerpo = time.Time{}, http.StatusOK, `{"tag_name":"<b>v9</b>"}`
	pedir("v0.5.0", 3)
}
