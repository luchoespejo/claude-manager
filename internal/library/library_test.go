package library

import (
	"strings"
	"testing"
)

func TestDefaultsAreValid(t *testing.T) {
	if err := Validate(Blocks(), Roles(), Flows()); err != nil {
		t.Fatal(err)
	}
}

func TestValidateRejects(t *testing.T) {
	cases := map[string]struct {
		mut  func(b *[]Block, r *[]Role)
		want string
	}{
		"sin General":     {func(b *[]Block, r *[]Role) { *b = (*b)[1:] }, "General"},
		"bloque inexiste": {func(b *[]Block, r *[]Role) { (*r)[0].Blocks = []string{"NoExiste"} }, "NoExiste"},
		"rol repetido":    {func(b *[]Block, r *[]Role) { *r = append(*r, (*r)[0]) }, "repetido"},
		"modo inválido":   {func(b *[]Block, r *[]Role) { (*r)[0].Mode = "write" }, "modo"},
		"tiempo fuera":    {func(b *[]Block, r *[]Role) { (*r)[0].TimeoutSec = 5 }, "tiempo"},
		"pasos fuera":     {func(b *[]Block, r *[]Role) { (*r)[0].MaxTurns = 3 }, "pasos"},
	}
	for name, c := range cases {
		t.Run(name, func(t *testing.T) {
			b, r := Blocks(), Roles()
			c.mut(&b, &r)
			if err := Validate(b, r, Flows()); err == nil || !strings.Contains(err.Error(), c.want) {
				t.Fatalf("esperaba error con %q, dio %v", c.want, err)
			}
		})
	}
}

// Las plantillas viajan entre máquinas: las cuentas dependen de cada una y Validate las vacía.
func TestValidateClearsFlowAccounts(t *testing.T) {
	f := Flows()
	f[0].Config.Accounts = []string{"personal"}
	if err := Validate(Blocks(), Roles(), f); err != nil {
		t.Fatal(err)
	}
	if len(f[0].Config.Accounts) != 0 {
		t.Fatalf("las cuentas debían quedar vacías: %v", f[0].Config.Accounts)
	}
}
