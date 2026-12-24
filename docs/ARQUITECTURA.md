# Arquitectura

Cómo está armado Claude Manager y por qué. Para qué hace cada cosa, ver [FUNCIONES.md](FUNCIONES.md).

## Idea general

Son dos programas en la PC y una app en el celular:

- **El servidor** (Go, `cmd/` e `internal/`) es el dueño de todo. Cada sesión de Claude Code corre dentro de una terminal que él mantiene viva, y
  también son suyas las cuentas, Jira, GitHub, el orquestador y lo que se guarda.
- **La ventana** (Rust, `escritorio/`) y **la app del celular** (Flutter, `movil/`) son clientes: se conectan y se desconectan sin afectar a la
  sesión.

Por eso cerrar la ventana no corta nada, y reiniciar el servidor sí corta las sesiones: viven dentro de ese proceso.

```
  ventana de la PC (Rust + GPUI)           app del celular (Flutter)
        │  HTTP + WebSocket                      │  HTTPS por Tailscale
        └────────────────┬───────────────────────┘
                         ▼
              servidor Go (127.0.0.1:8790)
   ┌───────────┬─────────┼────────────┬─────────────┐
   ▼           ▼         ▼            ▼             ▼
 sesiones    estado    Jira y     orquestador    dictado
 (pty +      (JSON en  GitHub     (workers       (Whisper
 claude)     disco)               claude -p)     o Groq)
```

### Por qué dos lenguajes

El servidor pasa el tiempo esperando: a Claude, al disco, a Jira. Go alcanza de sobra, compila en segundos y da un solo archivo para cada sistema.
La ventana, en cambio, redibuja terminales enteras muchas veces por segundo. La primera versión era una página dentro de Chromium y ahí estaba la
lentitud. En Rust, con GPUI, dibuja con la placa de video y no carga un navegador.

Pasar también el servidor a Rust no se notaría: el cuello no está ahí.

## El servidor

El programa es `cmd/claude-manager/main.go`, que solo llama a `app.Main()`. La regla es que **cada paquete de `internal/` sabe de una sola cosa** y no
conoce a `app`: recibe lo que necesita y devuelve datos o errores tipificados. `internal/app/` es el pegamento: rutas HTTP, sesiones y arranque.

**Sesiones**

| Paquete | Qué hace |
|---|---|
| `term` | Una terminal viva: el proceso, su historial reciente y las ventanas conectadas. No sabe de Claude |
| `launch` | La línea de comandos de `claude`, sus hooks y el primer mensaje |
| `activity` | En qué está una sesión (trabajando, terminó, te espera), a partir de los hooks |
| `chat` | El modo chat: `claude` sin terminal, con mensajes en JSON |
| `transcript`, `screen` | Leen la conversación que Claude guarda en disco y lo que hay en la pantalla de la terminal |
| `procgroup` | Corta un árbol de procesos entero |
| `board`, `hub` | Los workspaces y sus tareas, y el aviso a las ventanas de que algo cambió |

**Cuentas de Claude**

| Paquete | Qué hace |
|---|---|
| `profiles` | De dónde salen las cuentas y qué entorno lleva cada terminal |
| `models`, `usage` | Qué modelos ofrece una cuenta y cuánto lleva gastado de sus límites. Solo leen lo que Claude Code ya dejó |
| `recent`, `commands` | Dónde se usó Claude, y qué skills y comandos hay |

**Git, GitHub y Jira**

| Paquete | Qué hace |
|---|---|
| `gitx` | Lo único que sabe cómo se corre git: sin shell, con límite de tiempo y sin pedir credenciales |
| `gitpanel`, `repoinfo`, `worktree` | Estado y grafo; a qué repo pertenece una carpeta; crear y borrar worktrees |
| `ghpr` | Pull requests, con `gh`: la bandeja, el detalle, revisar y mergear |
| `jira` | Cuentas, tarjetas, sprint y novedades |

**Orquestador** (en progreso: todavía no está en la ventana nativa)

| Paquete | Qué hace |
|---|---|
| `orch` | Workers, runs y su protocolo MCP. Habla con `app` solo por la interfaz `orch.Host` |
| `library` | Reglas, roles y plantillas de fábrica |

**Seguridad y acceso remoto**

| Paquete | Qué hace |
|---|---|
| `remote` | Quién entra desde afuera y a qué rutas. Decide; la respuesta la escribe `app` |
| `perms` | Los permisos que Claude pide y se contestan desde el celular |
| `safepath`, `sensitive` | Qué rutas se pueden mostrar y qué archivos no se tocan nunca |
| `remoto` | Trabajar sobre otra PC, por un túnel SSH |

**Sistema**

| Paquete | Qué hace |
|---|---|
| `window`, `service` | Abrir o enfocar la ventana, y el servicio de usuario |
| `notify`, `dictation`, `attach`, `baul` | Avisos, dictado, archivos adjuntos y el buzón del celular |
| `settings`, `model`, `resources`, `httpgzip` | Ajustes, tipos comunes, consumo por sesión y compresión de respuestas |
| `web` | La ventana anterior, embebida en el servidor. Queda de respaldo donde no está la nativa |

Los archivos de `internal/app/` se agrupan así:

| Tema | Archivos | Qué hace |
|---|---|---|
| Arranque | `app.go`, `http.go`, `install.go`, `open.go`, `system.go`, `about.go`, `latest.go` | Flags, rutas HTTP, instalación como servicio, abrir la ventana, reinicio, versión y aviso de versión nueva |
| Sesiones | `session.go`, `store.go`, `sessions_api.go`, `workspaces.go`, `ws.go` | La sesión (une `term`, `activity` y `launch`), el estado guardado, su API y los WebSocket |
| Hooks de Claude | `hook.go`, `statusline.go`, `perms.go`, `alerts.go` | Eventos que Claude manda al servidor: estado, permisos y avisos |
| Cuentas | `profiles.go`, `models_http.go`, `settings.go`, `library.go` | Cuentas, modelos, ajustes y valores de fábrica |
| Git y archivos | `git.go`, `prs_http.go`, `tools.go`, `screen.go` | Panel de git, pull requests, archivos de solo lectura y pantalla de la terminal |
| Jira | `jira_http.go`, `jira_glue.go`, `jira_open.go` | Rutas de Jira, enganche con los avisos y sesión desde una tarjeta |
| Orquestador | `orch_handlers.go`, `orchapi.go`, `orch_host.go` | Las rutas y el adaptador; la lógica está en `internal/orch/` |
| Celular y remoto | `mobile.go`, `remote_api.go`, `security.go`, `chats.go`, `transcript.go` | Rutas del celular, acceso remoto y lectura del chat |
| Entrada | `input.go` | Dictado, imágenes y archivos adjuntos |
| Recursos | `recursos.go` | Consumo por sesión |
| Plataforma | `tray_linux.go`, `tray_other.go`, `install_windows.go`, `shell_windows.go` | Lo que cambia según el sistema |

## La ventana

`escritorio/` es un programa aparte, con su mapa y sus reglas en [escritorio/README.md](../escritorio/README.md). Tres ideas la ordenan:

- **No guarda nada que importe.** Solo cómo quedó acomodada y lo que estabas escribiendo. El resto lo pide al servidor.
- **La interfaz nunca espera.** La red y el disco van al ejecutor de fondo, y cada conexión se rehace sola.
- **Las pantallas se arman con piezas comunes** (`piezas.rs`), para que un mismo control mida y se vea igual en todos lados.

El servidor la busca al lado suyo (`claude-manager-nativa`), después en el `PATH` y en `~/.local/bin`. Si no la encuentra, abre la anterior.

**La ventana anterior** está en `internal/web/static/`: HTML y JS sueltos, sin compilación ni frameworks, embebidos en el servidor. El mapa está en
`js/README.md` y lo de terceros en `vendor/`. El chat es la excepción: es React, en `web/chat/`, y su resultado compilado se versiona. Un cambio en
`static/` exige volver a compilar el servidor.

## Cómo viaja la información

- **Terminales:** un WebSocket por sesión lleva los bytes en los dos sentidos. Al reconectar se repite el último 1 MB de salida (`scrollbackBytes`).
- **Avisos de cambio:** `/ws/events` es un canal sin datos. Cuando algo cambia, el servidor manda un pulso y la ventana vuelve a pedir `/api/state`. Los
  pulsos se juntan, y no se avisa por eventos de Claude que no cambian nada.
- **Hooks:** cada sesión arranca con hooks de Claude Code que le avisan al servidor (`SessionStart`, `UserPromptSubmit`, `PostToolUse`, `Stop`,
  `Notification`, permisos). De ahí salen los estados *trabajando*, *terminó* y *te espera*.
- **Chat del celular:** `/ws/chat` lee en vivo el `.jsonl` de la conversación que Claude escribe en disco.
- **Estado liviano:** la ventana y el celular piden `/api/state?lite=1`, sin los workers del orquestador, que pesan cientos de KB.

## Los dos idiomas

Los textos se escriben en español en el código y llevan su inglés. La regla es la misma en todos lados: sin elegir nada, español si el
sistema está en español e inglés en cualquier otro caso. Lo que escribe la persona, y lo que viene de git, Jira o GitHub, no se traduce.

| Parte | Cómo se escribe | Dónde está el inglés | Qué avisa si falta |
|---|---|---|---|
| Ventana | `tr!("texto")`, o `trf!("{} de {}", "{} of {}", …)` si lleva datos | `escritorio/recursos/en.json` | `cargo test` |
| Servidor | Normal: el error se arma en español | `internal/idioma/en.json`, con `%s` donde va un dato | `go test ./internal/idioma` |
| Celular | `tr('texto', 'text')`, casi todo en `lib/textos.dart` | Al lado | No compila |

El servidor traduce al salir, no al armar el mensaje: la ventana y el celular mandan la cabecera `Cm-Idioma: en` y el paquete `idioma` pasa
al inglés los errores y las notas de la respuesta. Así los registros quedan siempre igual y quien escribe un error no piensa en idiomas. No
se usa `Accept-Language` porque el navegador la manda solo, y la interfaz anterior está únicamente en español. Tampoco están en inglés el
orquestador ni las herramientas MCP, que las lee Claude.

## Qué se guarda y dónde

El estado de una instancia vive en `.runtime-<puerto>/`, junto al servidor: `token`, `state.json` (workspaces, sesiones y tareas, con escritura atómica),
la copia de lo último de Jira, y las imágenes y adjuntos, que vencen a las 24 h. Son archivos JSON; no hay base de datos. Las cuentas de Claude viven
aparte, en `~/.config/claude-manager/profiles.json`. Nada de esto entra al repositorio.

## Seguridad

- El servidor escucha solo en `127.0.0.1`. La ventana entra con una clave que queda en una cookie `HttpOnly` y `SameSite=Strict`.
- Se rechazan pedidos con un `Host` ajeno (DNS rebinding) y cambios o WebSocket desde otro `Origin` (CSRF).
- El acceso desde afuera pasa por un único filtro (`Check` en `internal/remote/policy.go`, llamado desde `security.go`) que solo deja rutas de una **lista
  permitida** (`remoteAllowed` en `internal/remote/remote.go`). Un endpoint nuevo nace cerrado; abrirlo es una decisión explícita, con su test.
- Archivos y git trabajan sobre una carpeta elegida por el id de la sesión, nunca por una ruta del pedido, y no salen de ella ni siquiera con enlaces
  simbólicos.
- Los adjuntos del celular pasan por una lista de extensiones, validación del contenido real, tope de tamaño y nombre saneado.

## Plataformas

El uso diario es en Linux; el estado de Windows y macOS está en [WINDOWS.md](WINDOWS.md). Toda diferencia entre sistemas se resuelve con archivos
`_linux.go` / `_other.go` o con `runtime.GOOS`, nunca con rutas escritas a mano. En la ventana, eso vive en `escritorio/src/sistema.rs` y
`escritorio/src/local/`.

## Tests

- **Servidor:** `go test ./...` no cuesta nada ni toca tu configuración. Cubre el filtro remoto, la seguridad, Jira, GitHub y el orquestador. La prueba
  con Claude de verdad (`CPM_E2E=1`) usa una cuenta real y no corre sola.
- **Ventana:** `cargo test` en `escritorio/`. Los mismos tests se corren en Windows antes de cada release.
- **Celular:** `flutter test` en `movil/`.
