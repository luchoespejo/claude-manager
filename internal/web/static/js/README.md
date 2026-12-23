# Interfaz de la PC: cómo está armada

Sin paso de compilación: `index.html` es solo el esqueleto y carga estos archivos con `<script src>` y `<link>` en el
orden en que aparecen ahí. Todos comparten el mismo ámbito global (no son módulos): una función o constante de un
archivo se usa desde otro sin importarla. Por eso **el orden importa solo para lo que se ejecuta al cargar** (crear una
constante, registrar un `addEventListener`); las funciones se resuelven recién cuando se las llama.

| Carpeta | Qué hay |
|---|---|
| `nucleo/` | `util` (helpers `h`, `$`, `api`, iconos, avisos), `estado` (el objeto `S`, `refresh`, eventos del servidor, `select`), `render` (armado general y árbol de workspaces) |
| `sesion/` | `actividad` (indicador de actividad y subagentes), `escenario` (la zona central: pestañas, grilla, modo foco) |
| `terminal/` | `terminales` (xterm por sesión y selección con teclado), `links` (rutas y URLs clicables), `conexion` (WebSocket de la terminal, ajuste de tamaño, WebGL) |
| `paneles/` | Panel derecho: `derecho` (pestañas), `git`, `git-estado`, `archivos`, `tareas`, `visor`, `prs` |
| `ui/` | `menu` (contextual), `acciones` (crear, mover, cerrar sesiones), `dialogos`, `apariencia` (temas y ajustes visuales) |
| `ajustes/` (incluye `otras-pcs`, la sección «Otras PCs»), `apariencia/`, `consumo/`, `jira/`, `orquestador/` | Una pantalla o función por carpeta, cada una con su propio dibujo |
| `arranque.js` | Enlaza los botones y atajos de teclado y llama a `boot()`. Va **siempre al final** |

Para agregar un archivo: crealo en la carpeta que corresponda, sumalo a `index.html` antes de `arranque.js` y corré
`go test ./internal/web` (verifica que todo lo referenciado exista y que no se pida nada a internet).
