# La ventana

La ventana de Claude Manager en la PC, en Rust. Dibuja con [GPUI](https://www.gpui.rs) y usa el motor de terminal de Alacritty. **No es dueña de
nada:** las sesiones, las cuentas y lo que se guarda son del servidor (en Go, en la raíz del repo), y la ventana lo pide por HTTP y WebSocket en
`127.0.0.1`. Por eso se puede cerrar, actualizar o abrir de nuevo sin cortar una sesión.

## Compilar y probar

En Linux hacen falta las bibliotecas de desarrollo que lista [`empaquetado/linux.Dockerfile`](../empaquetado/linux.Dockerfile).

```bash
cargo run -- --puerto 8791 --runtime ../.runtime-8791     # contra un servidor de prueba
cargo clippy --all-targets -- -D warnings && cargo test
```

El servidor de prueba se levanta desde la raíz del repo, con su propio puerto y estado:

```bash
go build -o claude-manager ./cmd/claude-manager && ./claude-manager -port 8791 -no-window
```

## Mapa

| Dónde | Qué hay |
|---|---|
| `src/ventana/` | La ventana misma: panel izquierdo, pestañas, grilla, «Saltar a…», avisos, dictado y Ajustes |
| `src/chat/` | La sesión vista como conversación |
| `src/terminal.rs`, `src/elemento.rs` | Una terminal abierta, y cómo se dibuja |
| `src/local.rs`, `src/local/` | La terminal de abajo, que corre en la ventana y no en el servidor |
| `src/jira/`, `src/prs/` | Tarjetas, tablero y sprint; pull requests |
| `src/nueva/` | Sesión nueva |
| `src/derecho/`, `src/visor/` | Panel derecho (git, archivos, notas, tareas) y visor de archivos y cambios |
| `src/piezas.rs`, `src/tema.rs`, `src/tabla.rs`, `src/modal/` | Lo común: medidas, controles, temas, listas y diálogos |
| `src/api.rs`, `src/conexion.rs`, `src/remoto.rs` | Cómo se habla con el servidor, propio o de otra PC |
| `src/sistema.rs` | Lo que cambia según el sistema operativo |
| `src/tty7/` | Lo tomado de tty7, con su licencia |

## Reglas

- Una pantalla se arma con las piezas de `piezas.rs`. Un control nuevo se agrega ahí, no en la pantalla que lo necesita.
- Todo lo que sale a la red o al disco va al ejecutor de fondo: la interfaz nunca espera.
- `unwrap()` está prohibido fuera de los tests, porque uno que falla cierra la ventana entera.
- Los comentarios explican por qué, no qué.
- Al cambiar de versión de GPUI hay que regenerar los sombreadores de Windows (`recursos/sombreadores/`, ver
  [`windows.yml`](../.github/workflows/windows.yml)).
