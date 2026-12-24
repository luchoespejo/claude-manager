// Package idioma pasa al inglés lo que el servidor le dice a una persona. En el código los textos están en español; la traducción se
// hace al salir, así quien arma un error no tiene que saber en qué idioma se va a leer, y los registros quedan siempre igual.
package idioma

import (
	_ "embed"
	"encoding/json"
	"net/http"
	"regexp"
	"sort"
	"strings"
	"sync"
)

// Cabecera es la que mandan la ventana y el celular con el idioma en el que están. No se usa Accept-Language porque el navegador la manda
// solo, y la interfaz que se abre ahí está únicamente en español.
const Cabecera = "Cm-Idioma"

// marca es la cabecera de la respuesta: con ella quien contesta sabe el idioma sin tener el pedido a mano.
const marca = "Content-Language"

//go:embed en.json
var catalogo []byte

type molde struct {
	busca *regexp.Regexp
	en    string
	fijo  int // letras que no son hueco: cuantas más, más seguro es que sea este
}

var hueco = regexp.MustCompile(`%[sdqvw]`)

var cargar = sync.OnceValues(func() (map[string]string, []molde) {
	todo := map[string]string{}
	if err := json.Unmarshal(catalogo, &todo); err != nil {
		panic("en.json viene en el binario: " + err.Error())
	}
	fijos, moldes := map[string]string{}, []molde{}
	for es, en := range todo {
		if !hueco.MatchString(es) {
			fijos[es] = en
			continue
		}
		partes := hueco.Split(es, -1)
		for i := range partes {
			partes[i] = regexp.QuoteMeta(partes[i])
		}
		moldes = append(moldes, molde{regexp.MustCompile(`(?s)^` + strings.Join(partes, `(.*?)`) + `$`), en, len(hueco.ReplaceAllString(es, ""))})
	}
	sort.Slice(moldes, func(i, j int) bool {
		if moldes[i].fijo != moldes[j].fijo {
			return moldes[i].fijo > moldes[j].fijo
		}
		return moldes[i].en < moldes[j].en
	})
	return fijos, moldes
})

// Ingles pasa un texto al inglés. Si es uno armado con datos («no existe: %s»), los datos se copian, y si alguno es a su vez un error
// nuestro también se traduce. Lo que no está en el catálogo vuelve como vino: ahí llegan los mensajes de git, de Jira o del sistema.
func Ingles(texto string) string {
	fijos, moldes := cargar()
	if en, ok := fijos[texto]; ok {
		return en
	}
	for _, m := range moldes {
		datos := m.busca.FindStringSubmatch(texto)
		if datos == nil {
			continue
		}
		i := 0
		return hueco.ReplaceAllStringFunc(m.en, func(string) string {
			i++
			return Ingles(datos[i])
		})
	}
	return texto
}

// Decir deja el texto como está o lo pasa al inglés.
func Decir(ingles bool, texto string) string {
	if ingles {
		return Ingles(texto)
	}
	return texto
}

// Pedido dice si quien pide está en inglés.
func Pedido(r *http.Request) bool { return r.Header.Get(Cabecera) == "en" }

// Middleware anota en la respuesta el idioma del pedido.
func Middleware(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if Pedido(r) {
			w.Header().Set(marca, "en")
		}
		next.ServeHTTP(w, r)
	})
}

// Respuesta dice si hay que contestar en inglés.
func Respuesta(w http.ResponseWriter) bool { return w.Header().Get(marca) == "en" }

// Van los que escribe el servidor. `description` queda afuera: es texto de una persona (una tarjeta de Jira, un modelo, un rol).
var campos = regexp.MustCompile(`"(error|note|desc|detail)":"((?:[^"\\]|\\.)*)"`)

// JSON pasa al inglés los campos de una respuesta que lee una persona. Solo cambia lo que está en el catálogo.
func JSON(b []byte) []byte {
	return campos.ReplaceAllFunc(b, func(x []byte) []byte {
		p := campos.FindSubmatch(x)
		var es string
		if json.Unmarshal([]byte(`"`+string(p[2])+`"`), &es) != nil {
			return x
		}
		en := Ingles(es)
		if en == es {
			return x
		}
		nuevo, err := json.Marshal(en)
		if err != nil {
			return x
		}
		return []byte(`"` + string(p[1]) + `":` + string(nuevo))
	})
}

// Elegido resuelve el ajuste de idioma para lo que no contesta un pedido: avisos, menú de la bandeja, instalación.
func Elegido(ajuste string) bool { return elegir(ajuste, delSistema()) }

// elegir: sin ajuste, español si el sistema está en español e inglés en cualquier otro caso. Es la misma regla de la ventana.
func elegir(ajuste, sistema string) bool {
	switch ajuste {
	case "es":
		return false
	case "en":
		return true
	}
	return !strings.HasPrefix(strings.ToLower(sistema), "es")
}
