# Funciones

Qué hace Claude Manager, por área. Para cómo está armado por dentro, ver [ARQUITECTURA.md](ARQUITECTURA.md).

## Interfaz de la PC

Una sola ventana, nativa (Rust + GPUI), que reúne todas las sesiones de Claude Code de todas las cuentas. La anterior, en Chromium, queda de
respaldo donde la nativa no esté instalada.

En **Ajustes › Acerca de** se ve qué versión corre la ventana, cuál el servidor y con qué está hecho todo.

Cuando se publica una versión nueva, su número aparece al lado de «Ajustes» en la ventana, y en el celular un punto en el engranaje y una fila arriba
de Ajustes con la descarga. No se instala sola. Para saberlo, el servidor le pregunta a GitHub como mucho dos veces por día, sin mandar datos tuyos;
si compilaste el programa vos, no pregunta.

  - Izquierda: workspaces con sus sesiones. Cada sesión tiene su carpeta y su cuenta. Se pueden
    arrastrar entre workspaces, y el estado (trabajando, terminó, te espera) se ve en el punto de color.
  - Derecha: Git, Archivos, Notas por workspace y la ficha de la sesión (modelo y contexto usado).
  - Git con el diseño de Alethe: rama con ↑/↓, caja de commit, cambios en árbol por grupo,
    entrantes y salientes, y grafo de commits con detalle. Escribe solo **stage, unstage y commit**
    (con los hooks del repo). Push, pull, discard y reset quedan afuera: el push se hace en la terminal.
  - Cada sesión tiene su barra de iconos (grilla o foco, VS Code, carpeta, git, bifurcar, reiniciar,
    cerrar). El clic derecho queda corto: renombrar, reiniciar, bifurcar, otra cuenta, mover y cerrar.
  - URLs y rutas de la terminal son clicables: navegador, vista previa en la app, VS Code en la
    línea, carpeta. "Abrir en la app" muestra el archivo al frente aunque esté fuera de la carpeta de la
    sesión, siempre que esté en tu carpeta personal y no sea una clave o credencial.
  - Arriba: menú, sesiones recientes, pestañas o grilla, y cada cuenta con sus sesiones abiertas y el uso
    de los límites de 5 h y semanal (lo informa la statusline de claude).
  - Nueva sesión: los modelos son los mismos que muestra `/model` para la cuenta elegida, con su
    descripción, contexto, salida máxima y nivel de esfuerzo. Salen del catálogo que Claude Code deja en
    `<cuenta>/cache/model-catalog/` (no se leen credenciales ni se llama a la API) y se recargan al
    cambiar de cuenta. Una cuenta que nunca abrió claude cae a los alias `opus`, `sonnet` y `haiku`.
  - Retomar un chat: "Nueva sesión" (PC y celular) tiene **Retomar un chat anterior**. Lista las conversaciones de
    todas las cuentas y carpetas, las más recientes primero (20 por vez, con "Ver más"), con un filtro por cuenta.
    Al elegir una se abre **una sola** sesión con `--resume`, en la carpeta y con la cuenta que la crearon (el archivo
    vive en la carpeta de esa cuenta, así que solo ella puede retomarla). Los datos salen de los `.jsonl` que ya guarda
    Claude Code: no hay base propia que se desincronice, y el título se lee solo de las 20 que se muestran.
    Además, al elegir una carpeta, si ya tiene conversaciones de cualquier cuenta aparece el aviso "Esta carpeta ya tiene N
    conversaciones" con **Retomar…**, que abre la misma lista recortada a esa carpeta: no hace falta crear una sesión vacía y
    buscarla después en el historial. Con **Crear** se sigue abriendo una sesión nueva.
  - Worktrees: si la carpeta elegida es un repo de git, "Nueva sesión" (en la PC y en el celular) ofrece
    **Crear un worktree nuevo**. El nombre pasa a ser obligatorio y de ahí salen la carpeta y la rama:
    `<repo>-worktrees/<nombre>-<5 dígitos al azar>`, una carpeta hermana del repo, creada desde su `HEAD`. Así se
    trabaja en dos cosas del mismo repo a la vez. Al cerrar la sesión se pregunta si se borra el worktree
    (y su rama); antes se mira si hay archivos sin commitear o commits que no están en ningún remoto, y con algo
    pendiente el borrado pide confirmación aparte. Se frena si otra sesión abierta usa esa carpeta. Los
    orquestadores arman sus propios worktrees y no se combinan con este. La carpeta nueva es una que Claude no
    conoce y pregunta si confía en ella: si la cuenta ya confía en el repo, el servidor contesta ese diálogo solo.
  - Idioma: español o inglés. Sigue al sistema (inglés si no está en español) y se puede fijar en Ajustes › Apariencia.
    El celular tiene su propio ajuste. La interfaz anterior, la que se abre en el navegador, está solo en español.
  - Apariencia extra: zoom de la interfaz, estilo limpio, sin animaciones y paletas de terminal (Dracula,
    Solarized, Gruvbox, Nord, Tokyo Night, monocromo).
  - Tareas por workspace con etiquetas (`#algo`) y filtros, y Ajustes: tema (oscuro, medianoche, grafito,
    claro), color de acento, fuente, tamaño, cursor, historial y **carpeta por defecto** para las
    sesiones nuevas. Se guardan en el servidor, no en el navegador.

## Orquestador (en progreso)

Una sesión de Claude que reparte trabajo entre otras, cada una en su worktree, con roles y límites. **Todavía no está en la ventana nativa.** El
servidor ya lo tiene y se crea desde la ventana anterior; el celular avisa en Atención cuando uno espera una respuesta. En Windows está apagado.

## Hablar entre sesiones

Cada sesión de Claude que arranca recibe un servidor MCP propio, `sesiones`, con tres herramientas:

- `sesiones`: lista las sesiones abiertas (id, nombre, workspace, carpeta, estado, cuál es la propia).
- `leer`: devuelve las últimas líneas de la terminal de otra sesión (hasta 300).
- `enviar`: le escribe un mensaje a otra sesión de Claude. Llega marcado con el nombre de la sesión de origen y avisando que no
  lo escribió la persona.

`sesiones` y `leer` solo miran y van permitidas. `enviar` no está permitida de antemano: pasa por el permiso de siempre, que le
llega a la persona en la PC o en el celular, así una sesión no empuja texto a otra sin que alguien lo apruebe. No se puede enviar a
la propia sesión, a una terminal común ni a una sesión que no está corriendo. La ruta es solo de este equipo (`/mcp/s/<sesión>`, fuera
del acceso remoto) y cada sesión tiene su clave, derivada de la de la app. Las sesiones ya abiertas la reciben al reiniciarse.

## Jira

Una pantalla por cuenta de Jira, siempre a mano arriba a la izquierda (Atlassian Cloud, con un token de API que se guarda fuera del repo).

- **Lista y tablero:** tus tarjetas, lo que reportaste, todo lo abierto o lo hecho, agrupadas por estado. Se busca por texto, clave o número, y se
  eligen los proyectos que se ven. En el tablero, soltar una tarjeta en otra columna pregunta antes de cambiarla en Jira.
- **Workspaces de cada cuenta:** una cuenta de Jira solo se ve en los workspaces que se le asignan (Ajustes → Cuentas de Jira →
  **Workspaces**; una cuenta nueva queda asignada al workspace donde se crea). En un workspace sin ninguna cuenta asignada no hay
  Panel de Jira ni se activa la pestaña «Tarjeta» del panel derecho: queda atenuada. Nada se deduce de otras sesiones.
- **Pestaña «Tarjeta» de una sesión:** con una tarjeta vinculada la muestra; sin ella, ofrece las tarjetas activas de las cuentas
  asignadas a ese workspace (y la que figura en el nombre de la sesión).
- **Detalle de tarjeta** sin salir de la app, y desde ahí **Abrir sesión con esta tarjeta**: elige carpeta, lee el repo (rama actual, cambios sin guardar, rama base), sugiere la rama `feat/<CLAVE>-<título>` (o `fix/` si es un Bug) y arma el primer mensaje con el contexto de la tarjeta.
- **Sprint:** para proyectos Scrum con sprint activo, tres vistas: Panorama (avance, tiempo contra trabajo, qué mirar), Ritmo (burndown) y Equipo (carga por persona y módulo). Los story points se usan solo si el sprint los tiene.
- **Novedades:** el servidor consulta Jira cada pocos minutos y avisa cuando te asignan o te sacan una tarjeta, cambia de estado o te mencionan en un comentario. Clic en una novedad abre la tarjeta; clic derecho ofrece abrir sesión, abrir en Jira o marcarla como vista.
- **Escritura:** cambiar estado y reasignar, siempre con confirmación.

## Pull requests de GitHub

Usa [GitHub CLI](https://cli.github.com) (`gh`) con la sesión que ya tengas iniciada: no se guarda ninguna clave de GitHub.

- **La bandeja** junta los pull requests abiertos de todos los repos que ves, en cuatro vistas: los que te piden revisar, los asignados a vos, los
  tuyos y todos. Se eligen los repos, las columnas y cómo se agrupan. Se actualiza al abrirla y con el botón, no sola, para no gastar la cuota de GitHub.
- **El detalle** se abre al lado: descripción, checks, revisores y los cambios completos.
- **Revisar con Claude** abre una sesión sobre ese PR. Los revisores se definen en **Ajustes › Revisores de PRs**: qué miran (un rol, una skill o las
  dos cosas) y con qué cuenta. Sin ninguno propio se usa la revisión estándar. Al revisor se le indica que no publique nada sin mostrarte el texto y
  esperar tu OK. También se le puede mandar un PR a una sesión ya abierta.
- **Responder** desde la ventana: comentar, aprobar o pedir cambios.
- **Mergear**, eligiendo de qué forma y si se borra la rama. Avisa si hay conflictos, checks que fallan o falta una aprobación, y valen las reglas que
  el repo tenga en GitHub.
- **PRs del repo**, en el panel derecho, muestra los de la carpeta de la sesión. Desde el celular también se ven y se responden.

## Dictado y conversación

- **Dictar:** con el micrófono del chat o de la terminal, o con `Ctrl+Shift+M`. El texto queda escrito sin mandarse, para corregirlo antes.
- **Conversación:** se habla, una pausa cierra el mensaje, y cuando Claude termina se vuelve a escuchar. Lo transcripto se muestra unos segundos antes de
  salir, así un ruido no llega solo. Los permisos no se contestan por voz, a propósito.
- **Con qué se transcribe:** Whisper en la propia PC, o Groq con tu clave. Se elige en **Ajustes › Voz**.
- La ventana graba, por ahora, solo en Linux.

## Recursos por sesión

Un botón en la barra superior muestra la RAM total de las sesiones. Abierto, lista cada sesión con su RAM, CPU y cuántos procesos (y MCP) tiene, marca las que pasan del tope y dice si Whisper está cargado. Las columnas muestran la última hora de cada una y, si viene creciendo, cuánto subió.

El servidor mide cuando alguien mira el panel y, además, una vez por minuto. Si una sesión se queda por encima del tope en dos mediciones seguidas,
avisa en la ventana, en el escritorio y en el celular, según lo elegido en **Ajustes › Avisos**. No repite el aviso hasta que baje del 90 % del tope. De
fábrica son 2,5 GB. La historia vive en memoria: se pierde al reiniciar el servidor. Linux y Windows. Ver `internal/resources` y `recursos.go`.

## App del celular (Flutter)

En `movil/`. Se vincula a la PC con un QR y habla con el servidor por Tailscale:
sesiones con su último mensaje, conversación en vivo, permisos y preguntas, tablero de Jira y de sprint, dictado por voz (directo a Groq con respaldo en el Whisper de la PC), y adjuntar archivos o imágenes a una sesión (PDF, texto, Office, con lista blanca de tipos y validación de contenido). Es de solo lectura sobre archivos y git: todo lo que cambia algo pasa por el chat de la sesión.

## Trabajar en otra PC (Ajustes → Otras PCs)

En **Ajustes → Otras PCs**, cada PC de la lista tiene un botón **Conectar** que abre la interfaz completa del Claude Manager de otra máquina en
una ventana aparte (`internal/remoto`, `internal/app/remotos.go`). Sirve para trabajar desde la notebook sobre las sesiones de la
PC de escritorio: las sesiones corren allá, esta máquina solo las muestra, con terminales, archivos y ajustes completos.

- **Cómo:** por SSH. Se lee el token de la otra PC (`cat <carpeta de estado>/token`, nunca se guarda), se abre un túnel
  (`-L`) a su puerto y un proxy local reescribe `Host` y `Origin` como los espera ese servidor (que solo acepta
  `127.0.0.1:<su puerto>`). Por eso no choca con el Claude Manager local aunque los dos usen el 8790. El proxy escucha en
  `127.0.0.2` (si el sistema lo permite) para que las cookies no se mezclen con las del local.
- **Lista de PCs:** `remotos.json` en la carpeta de configuración (`~/.config/claude-manager/`): nombre, destino SSH
  (`usuario@host` o un alias de `~/.ssh/config`), carpeta de estado de la otra PC (`.runtime-<puerto>`) y puerto. Sin secretos.
  Los campos se validan con listas cerradas de caracteres: terminan en la línea del cliente SSH y en el shell de la otra PC.
- **Requisitos:** el cliente `ssh` instalado, la clave de esta máquina autorizada en la otra (sin contraseña: corre con
  `BatchMode`) y el servidor de la otra PC prendido. Una huella de host nueva se acepta una vez (`accept-new`); si cambia, se rechaza.
- **Sin interfaz:** `claude-manager -remoto <nombre>` hace lo mismo desde la terminal y no necesita un servidor local.
- **Seguridad:** las rutas `/api/remotos*` son solo de esta PC (no están en la lista permitida del acceso remoto; hay prueba
  que lo verifica): lanzar el cliente SSH con lo guardado no puede decidirlo un celular. Reiniciar el servicio local corta el túnel.
- **Abrir afuera** (ventana nativa): los links, VS Code y la carpeta se abren en esta máquina, sobre los archivos de la otra. VS Code
  necesita una extensión de SSH (ver `docs/INSTALACION.md`); si falta, la ventana avisa y deja copiar el comando.
- **Qué no hace:** no sincroniza nada ni junta las sesiones de las dos máquinas; para retomar una conversación en la otra, su
  archivo `.jsonl` tiene que estar en esa máquina.

## Celular y acceso remoto

- **Remoto** (`internal/remote/remote.go`): dos capas. Tailscale hace de puerta HTTPS (`tailscale serve --bg 8790`,
  el servidor sigue en `127.0.0.1`) y la app exige usuario de Tailscale permitido, clave remota vinculada por QR
  (cookie `cpm_s` `HttpOnly`, `Secure`, `SameSite=Strict`, 30 días, revocable rotando la clave), control de `Origin`
  y bloqueo por intentos fallidos. Apagado por defecto: se activa en Ajustes > Acceso remoto, solo desde la PC.
  Desde afuera entra solo una **lista de rutas permitidas** (`remoteAllowed`); un endpoint
  nuevo nace cerrado. Ajustes, archivos, abrir cosas en la PC, `/hook`, `/mcp` y aplicar o descartar un run son
  solo de la PC.
- **App del celular** (`/m`, instalable como PWA): sesiones con su último mensaje, conversación en vivo
  (`/ws/chat`, lee el `.jsonl` de claude), permisos retenidos (el hook `PermissionRequest` queda abierto hasta que
  decidís desde el celular o en la terminal), preguntas con opciones, diálogo de confianza de carpeta, comandos y
  skills, carpetas recientes y dictado por voz con Whisper local.
- **Avisos**: notificación del escritorio (si no estás mirando la ventana) y aviso al celular por ntfy.
- **Entrada**: imagen pegada en la terminal (se guarda y se escribe la ruta) y dictado.
- **Sistema**: inicio con la sesión (servicio de usuario de systemd) y reinicio desde Ajustes.

## Seguridad

Escucha solo en `127.0.0.1`; el acceso remoto va por Tailscale y está descrito arriba. La ventana entra una vez con la clave en la URL y
queda una cookie `HttpOnly` y `SameSite=Strict`. Se rechazan los pedidos con un `Host` ajeno (DNS
rebinding) y los cambios o WebSocket que vengan de otro `Origin` (CSRF). Archivos trabaja sobre la
carpeta de la sesión y Git sobre la raíz de su repo. Las dos se eligen por el id de la sesión, nunca
por una ruta del pedido, y no dejan salir de esa carpeta ni siquiera con enlaces simbólicos. Abrir
afuera (navegador, VS Code, carpeta) no pasa por un shell: solo URL http/https y rutas que existen.
