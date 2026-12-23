// Package library es la biblioteca del orquestador: los bloques de reglas, los roles y las plantillas (flows) que se
// editan en los ajustes. Solo datos y su validación; guardarlos y servirlos es cosa de app.
package library

import (
	"errors"
	"fmt"

	"github.com/luchoespejo/claude-manager/internal/model"
	"github.com/luchoespejo/claude-manager/internal/orch"
)

// Block es un conjunto de reglas en texto. "General" va siempre en todo worker.
type Block struct {
	Name string `json:"name"`
	Text string `json:"text"`
}

// Role vive en internal/model: lo comparten varios dominios y es solo datos.
type Role = model.Role

// Validate revisa los bloques y roles que llegan de la interfaz. "General" es obligatorio: es
// lo que todo worker lleva siempre, y sin él un rol quedaría sin reglas base.
func Validate(blocks []Block, roles []Role, flows []Flow) error {
	if len(blocks) > 30 || len(roles) > 30 {
		return errors.New("demasiados bloques o roles (máximo 30 de cada uno)")
	}
	seen := map[string]bool{}
	for _, b := range blocks {
		if !orch.NameRe.MatchString(b.Name) {
			return fmt.Errorf("bloque %q: el nombre va de 1 a 40 caracteres (letras, números, espacio, . _ -)", b.Name)
		}
		if seen[b.Name] {
			return fmt.Errorf("bloque %q repetido", b.Name)
		}
		if len([]rune(b.Text)) > 6000 {
			return fmt.Errorf("bloque %q: máximo 6000 caracteres", b.Name)
		}
		seen[b.Name] = true
	}
	if !seen["General"] {
		return errors.New("falta el bloque General: lo llevan todos los workers")
	}
	if len(flows) > 12 {
		return errors.New("demasiadas plantillas (máximo 12)")
	}
	flowNames := map[string]bool{}
	for i := range flows {
		f := &flows[i]
		if !orch.NameRe.MatchString(f.Name) || flowNames[f.Name] {
			return fmt.Errorf("plantilla %q: nombre inválido o repetido", f.Name)
		}
		flowNames[f.Name] = true
		f.Config.Accounts = []string{} // las cuentas dependen de la máquina; las carpetas y reglas por repo sí viajan en la plantilla
		f.Config.NormalizeShape()
	}
	roleNames := map[string]bool{}
	for _, r := range roles {
		switch {
		case !orch.NameRe.MatchString(r.Name):
			return fmt.Errorf("rol %q: el nombre va de 1 a 40 caracteres (letras, números, espacio, . _ -)", r.Name)
		case roleNames[r.Name]:
			return fmt.Errorf("rol %q repetido", r.Name)
		case r.Mode != "edit" && r.Mode != "read" && r.Mode != "test":
			return fmt.Errorf("rol %q: el modo es edit, read o test", r.Name)
		case len([]rune(r.Description)) > 300:
			return fmt.Errorf("rol %q: la descripción pasa de 300 caracteres", r.Name)
		case r.Model != "" && !model.ValidModel(r.Model):
			return fmt.Errorf("rol %q: modelo inválido", r.Name)
		case r.Effort != "" && !model.ValidEffort(r.Effort):
			return fmt.Errorf("rol %q: esfuerzo inválido", r.Name)
		case r.TimeoutSec != 0 && (r.TimeoutSec < 30 || r.TimeoutSec > 3600):
			return fmt.Errorf("rol %q: el tiempo va de 30 a 3600 s", r.Name)
		case r.MaxTurns != 0 && (r.MaxTurns < 5 || r.MaxTurns > 200):
			return fmt.Errorf("rol %q: los pasos van de 5 a 200", r.Name)
		}
		for _, b := range r.Blocks {
			if !seen[b] {
				return fmt.Errorf("rol %q usa el bloque %q, que no existe", r.Name, b)
			}
		}
		roleNames[r.Name] = true
	}
	return nil
}

func Blocks() []Block {
	return []Block{
		{"General", `- Entendé antes de cambiar: leé el código alrededor y seguí los patrones del archivo, no tus preferencias.
- Hacé el cambio más chico que resuelva la tarea. Nada de limpiezas que no se pidieron.
- Buscá un helper o componente existente antes de escribir otro.
- Validá en el borde y fallá rápido. No agregues una defensa que oculte un valor que sabés que está.
- Sin textos ni números mágicos: un valor de dominio es una constante con nombre.
- Evitá el anidado: cláusulas de guarda y return temprano.
- Los comentarios explican el porqué que no es obvio, con la densidad que ya usa el archivo.
- No dejes prints de depuración. Los secretos nunca entran en código ni en logs.
- Un resultado verde no prueba que ande: ejercitalo como lo va a usar la persona antes de darlo por terminado.
- Terminá con un resumen corto: qué hiciste, qué archivos tocaste y qué quedó pendiente.`},
		{"Backend", `- Respetá los límites de capas del proyecto; la lógica de negocio no va en controladores ni en acceso a datos.
- Todo cambio de datos pasa por migración, nunca a mano.
- Validá la entrada en el borde; no confíes en lo que manda el cliente.
- Los errores son explícitos y con mensaje útil. No tragues excepciones.`},
		{"Frontend", `- Reutilizá los componentes y estilos existentes antes de crear otros.
- Manejá los estados de carga, vacío y error en cada pantalla que toques.
- Accesibilidad básica: etiquetas, foco por teclado y contraste.
- No dupliques lógica del backend: consumila.`},
		{"Planificación", `- Leé el código y las instrucciones del proyecto antes de proponer nada; no modifiques ningún archivo.
- Devolvé un plan corto: qué hay que cambiar, en qué archivos y en qué orden, y qué depende de qué.
- Separá lo que verificaste (lo leíste) de lo que suponés, y marcá los riesgos y las preguntas abiertas.
- Cada paso lleva un criterio de aceptación que se pueda comprobar, para que Tester y Revisor sepan qué mirar.`},
		{"Auditoría", `- Revisá sin modificar nada. Tu trabajo es encontrar problemas, no arreglarlos.
- Cada hallazgo lleva archivo y línea, qué pasa, por qué importa y cómo se arregla.
- Separá lo que verificaste (lo leíste o lo corriste) de lo que sospechás.
- Priorizá: seguridad y pérdida de datos primero, después correctitud, después estilo.
- Terminá con una sola línea de veredicto: APPROVED, NEEDS_CHANGES o CRITICAL_ISSUES.`},
		{"Documentación", `- Escribí para quien llega sin contexto: qué es, cómo se usa y por qué se decidió así.
- Verificá cada comando, ruta y nombre contra el código antes de documentarlo; no copies de memoria.
- Actualizá el documento existente antes de crear otro, y borrá lo que quedó falso.
- Solo tocás archivos de documentación (.md y similares). El código de la aplicación no se modifica.`},
		{"Testing", `- Escribí o ajustá pruebas; no cambies el código de la aplicación para que pasen.
- Primero la prueba que falla, por el motivo correcto. Nombrala por el criterio de aceptación.
- Cubrí un camino feliz y uno de error.
- Corré la suite y confirmá que cubrió los archivos cambiados.
- Si el código está mal, no lo toques: reportá qué falla, dónde y con qué entrada.`},
	}
}

func Roles() []Role {
	return []Role{
		// Modelo, esfuerzo y pasos van en el rol: planificar y revisar pide el modelo fuerte (el que hereda del
		// orquestador), ejecutar un plan ya decidido alcanza con uno más barato, y eso cuida la ventana del plan.
		// Los alias (sonnet, haiku) los resuelve claude según la cuenta.
		{Name: "Planner", Description: "Lee el proyecto y arma el plan: qué tocar, en qué orden y cómo se comprueba. No modifica nada.", Mode: "read", Blocks: []string{"General", "Planificación"}, Effort: "medium", MaxTurns: 15},
		{Name: "Back", Description: "Programa el backend: API, servicios, datos y migraciones.", Mode: "edit", Blocks: []string{"General", "Backend"}, Model: "sonnet", Effort: "low", MaxTurns: 40},
		{Name: "Front", Description: "Programa el frontend: pantallas, componentes y consumo de la API.", Mode: "edit", Blocks: []string{"General", "Frontend"}, Model: "sonnet", Effort: "low", MaxTurns: 40},
		{Name: "Tester", Description: "Escribe y corre pruebas. No modifica el código de la aplicación; reporta lo que falla.", Mode: "test", Blocks: []string{"General", "Testing"}, Model: "haiku", Effort: "low", MaxTurns: 25},
		{Name: "Docs", Description: "Escribe y actualiza documentación. No toca el código de la aplicación.", Mode: "edit", Blocks: []string{"General", "Documentación"}, Model: "haiku", Effort: "low", MaxTurns: 20},
		{Name: "Revisor", Description: "Revisa lo hecho sin modificar nada y da un veredicto.", Mode: "read", Blocks: []string{"General", "Auditoría"}, Effort: "medium", MaxTurns: 15},
	}
}

// Flow es una plantilla de orquestador: etapas, roles y límites, sin carpetas ni cuentas (esas son de cada máquina).
type Flow struct {
	Name   string      `json:"name"`
	Config orch.Config `json:"config"`
}

func Flows() []Flow {
	full := orch.Config{Stages: [][]string{{"Back", "Front"}, {"Tester"}, {"Revisor"}}, MaxRounds: 2}
	full.Roles = []string{"Back", "Front", "Tester", "Revisor"}
	full.NormalizeShape()
	audit := orch.Config{Mode: "read", Roles: []string{"Revisor"}}
	audit.NormalizeShape()
	// Coordinador: pocos workers por área y sin etapas fijas; el orquestador reparte, verifica los criterios de
	// aceptación y reenvía los hallazgos (ver CoordinatorGuide).
	coord := orch.Config{Coordinator: true, MaxParallel: 3, MaxTotal: 4, MaxRounds: 2, Roles: []string{"Planner", "Back", "Front", "Tester", "Docs", "Revisor"}}
	coord.NormalizeShape()
	return []Flow{{Name: "Desarrollo completo", Config: full}, {Name: "Solo auditoría", Config: audit}, {Name: "Orquestador 2", Config: coord}}
}
