package jira

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
)

func TestBuildJQL(t *testing.T) {
	cases := []struct {
		name     string
		f        Filter
		hidden   []string
		projects []string
		want     string
		ok       bool
	}{
		{"asignado por defecto", Filter{}, nil, nil, "assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC", true},
		{"reportado", Filter{Preset: PresetReported}, nil, nil, "reporter = currentUser() AND statusCategory != Done ORDER BY updated DESC", true},
		{"todo abierto", Filter{Preset: PresetAll}, nil, nil, "statusCategory != Done ORDER BY updated DESC", true},
		{"hecho", Filter{Preset: PresetDone}, nil, nil, "assignee = currentUser() AND statusCategory = Done ORDER BY updated DESC", true},
		{"proyectos ocultos, sprint y texto", Filter{Preset: PresetAll, Sprint: true, Text: ` saldo "dual" `}, []string{"OPS", "RRHH"}, nil,
			`statusCategory != Done AND project NOT IN (OPS,RRHH) AND sprint in openSprints() AND text ~ "saldo \"dual\"" ORDER BY updated DESC`, true},
		{"una clave busca dentro de lo filtrado", Filter{Preset: PresetDone, Sprint: true, Text: "web-874"}, []string{"OPS"}, nil,
			`assignee = currentUser() AND statusCategory = Done AND project NOT IN (OPS) AND sprint in openSprints() AND key = "WEB-874" ORDER BY updated DESC`, true},
		{"con sesión", Filter{Preset: PresetKeys, Keys: []string{"WEB-1", "web-22"}}, nil, nil, `key in ("WEB-1", "WEB-22") ORDER BY updated DESC`, true},
		{"con sesión sin ninguna", Filter{Preset: PresetKeys}, nil, nil, "", false},
		{"un número es esa tarjeta en cada proyecto, dentro del filtro", Filter{Preset: PresetAssigned, Text: " 896 "}, nil, []string{"WEB", "APP"},
			`assignee = currentUser() AND statusCategory != Done AND key in ("WEB-896", "APP-896") ORDER BY updated DESC`, true},
		{"un número sin la lista de proyectos es texto", Filter{Preset: PresetAll, Text: "896"}, nil, nil,
			`statusCategory != Done AND text ~ "896" ORDER BY updated DESC`, true},
		{"el principio de una clave filtra el proyecto", Filter{Preset: PresetAll, Sprint: true, Text: "web-"}, nil, []string{"WEB", "APP"},
			`statusCategory != Done AND sprint in openSprints() AND project = "WEB" ORDER BY updated DESC`, true},
		{"con número ya es una clave entera", Filter{Text: "web-89"}, nil, []string{"WEB"},
			`assignee = currentUser() AND statusCategory != Done AND key = "WEB-89" ORDER BY updated DESC`, true},
		{"un prefijo que no es proyecto es texto", Filter{Preset: PresetAll, Text: "zz-"}, nil, []string{"WEB"},
			`statusCategory != Done AND text ~ "zz-" ORDER BY updated DESC`, true},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			got, ok, err := buildJQL(c.f, c.hidden, c.projects)
			if err != nil {
				t.Fatal(err)
			}
			if got != c.want || ok != c.ok {
				t.Fatalf("got %q (ok=%v), want %q (ok=%v)", got, ok, c.want, c.ok)
			}
		})
	}
}

func TestBuildJQLRechazaLoInvalido(t *testing.T) {
	for name, f := range map[string]Filter{
		"preset desconocido": {Preset: "x"},
		"clave con JQL":      {Preset: PresetKeys, Keys: []string{`WEB-1") OR ("1`}},
		"texto largo":        {Text: string(make([]byte, maxTextLen+1))},
	} {
		var in *InputError
		if _, _, err := buildJQL(f, nil, nil); !errors.As(err, &in) {
			t.Errorf("%s: esperaba InputError, vino %v", name, err)
		}
	}
}

func TestNeedsProjects(t *testing.T) {
	for text, want := range map[string]bool{"896": true, " web- ": true, "WEB-89": false, "WEB-896": false, "saldo": false, "": false} {
		if got := NeedsProjects(text); got != want {
			t.Errorf("%q: got %v, want %v", text, got, want)
		}
	}
}

// El número solo y el principio de una clave usan la lista de proyectos visibles, que se pide una vez y se reusa.
func TestSearchPorNumeroUsaLosProyectos(t *testing.T) {
	var jqls []string
	var listas atomic.Int32
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/rest/api/3/search/jql":
			jqls = append(jqls, r.URL.Query().Get("jql"))
			w.Write([]byte(`{"issues":[]}`))
		case "/rest/api/3/project/search":
			listas.Add(1)
			w.Write([]byte(`{"isLast":true,"values":[{"key":"WEB"},{"key":"OPS"},{"key":"x\") OR (\"1"}]}`))
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	j, _ := testJira(t)
	tk := "t"
	v, err := j.CreateAccount(Body{Name: "S", Site: srv.URL, Email: "l@m.c", Token: &tk})
	if err != nil {
		t.Fatal(err)
	}
	hidden := []string{"OPS"}
	if _, err := j.UpdateAccount(v.ID, Body{Hidden: &hidden}); err != nil {
		t.Fatal(err)
	}
	for _, q := range []string{"896", "web-", "saldo"} {
		if r, err := j.Search(context.Background(), v.ID, Filter{Preset: PresetAll, Text: q}); err != nil || r.Error != "" {
			t.Fatalf("%s: %v %s", q, err, r.Error)
		}
	}
	want := []string{
		`statusCategory != Done AND project NOT IN (OPS) AND key in ("WEB-896") ORDER BY updated DESC`,
		`statusCategory != Done AND project NOT IN (OPS) AND project = "WEB" ORDER BY updated DESC`,
		`statusCategory != Done AND project NOT IN (OPS) AND text ~ "saldo" ORDER BY updated DESC`,
	}
	if strings.Join(jqls, "\n") != strings.Join(want, "\n") {
		t.Fatalf("consultas:\n%s", strings.Join(jqls, "\n"))
	}
	if listas.Load() != 1 {
		t.Fatalf("la lista de proyectos se pidió %d veces, debía reusarse", listas.Load())
	}
}
