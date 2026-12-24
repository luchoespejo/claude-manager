<div align="center">

# Claude Manager

**Todas tus cuentas de Claude Code en una sola ventana, y en tu bolsillo.**

Un servidor en Go mantiene vivas tus sesiones. Una ventana nativa en Rust y una app de Android las muestran.<br>
Cerrás la ventana, cambiás de cuenta o seguís desde el celular, y Claude sigue trabajando.

[![Descargar](https://img.shields.io/badge/descargar-v0.5.0-2ea44f)](https://github.com/luchoespejo/claude-manager/releases/latest)
![Servidor](https://img.shields.io/badge/servidor-Go-00ADD8?logo=go&logoColor=white)
![Ventana](https://img.shields.io/badge/ventana-Rust%20%2B%20GPUI-B7410E?logo=rust&logoColor=white)
![Celular](https://img.shields.io/badge/celular-Flutter-02569B?logo=flutter&logoColor=white)
[![Licencia](https://img.shields.io/badge/licencia-AGPL--3.0-blue)](LICENSE)

[**Instalar**](#instalar) · [Qué hace](#qué-hace) · [Cómo está hecho](#cómo-está-hecho) · [Documentación](#documentación) · [English](README.en.md)

![Claude Manager: los workspaces a la izquierda y la conversación con Claude en el centro](docs/img/pantalla-principal.png)

</div>

## Por qué existe

Si usás Claude Code con más de una cuenta (trabajo, personal, un cliente), terminás con terminales sueltas, sesiones que se pierden al cerrar
una ventana y ninguna idea de qué está haciendo cada una. Y alrededor quedan el tablero de Jira, los pull requests y el celular, cada uno por
su lado. Claude Manager junta todo eso:

- **Una ventana, varias cuentas.** Cada sesión sabe con qué cuenta corre y en qué carpeta, y muestra si trabaja, si terminó o si te espera.
- **Las sesiones no dependen de la ventana.** Viven en el servidor. Cerrás todo, volvés, y siguen ahí.
- **De la tarjeta al pull request sin cambiar de programa.** Abrís una sesión desde Jira y revisás un PR con Claude, en la misma ventana.
- **Corre en tu máquina.** Sin nube propia ni cuentas nuevas: usa los inicios de sesión de Claude Code que ya tenés.

## Qué hace

### Jira: de la tarjeta a la sesión

Tus tarjetas, en lista o en tablero, con todas tus cuentas de Jira a mano. Desde una tarjeta abrís una sesión de Claude en su repo, con la
rama sugerida y el contexto ya escrito. Las vistas del sprint cuentan cómo viene: qué falta, qué está trabado y a qué ritmo se cierra.

![Ritmo de un sprint: tarjetas sin cerrar día por día, con la proyección](docs/img/escritorio-jira.png)

Cambiar el estado o reasignar siempre pide confirmación.

### GitHub: revisar con Claude, publicar vos

Los pull requests que esperan tu revisión y los tuyos, de todos tus repos, con sus checks. Elegís uno y leés la descripción y los cambios
ahí mismo. **Revisar con Claude** abre una sesión con el revisor que hayas definido: su rol, su skill y su cuenta.

![Un pull request abierto al lado de la lista, con su descripción y sus cambios](docs/img/escritorio-prs.png)

Al revisor se le indica que no publique nada sin mostrarte antes el texto. Comentar, aprobar, pedir cambios y mergear los hacés vos desde la
ventana.

### Conversación o terminal

La misma sesión se ve como chat o como la terminal de siempre. En el chat se abren con un clic las rutas que Claude menciona, y se puede
dictar. En Linux hay además un modo conversación: hablás, Claude contesta y se vuelve a escuchar.

![Claude revisando un pull request, en uno de los temas claros](docs/img/escritorio-tema-claro.png)

### En el celular

Una app de Android para seguir tus sesiones desde cualquier lado: avisa cuando Claude te necesita, responde permisos y preguntas, dicta y manda
archivos. Llega a tu PC por [Tailscale](https://tailscale.com), sin abrir nada a internet.

<p align="center">
  <img src="docs/img/movil-codigo.png" width="190" alt="Lista de sesiones">
  <img src="docs/img/movil-chat.png" width="190" alt="Conversación con Claude">
  <img src="docs/img/movil-prs.png" width="190" alt="Pull requests">
  <img src="docs/img/movil-visor-marfil.png" width="190" alt="Un documento, en tema claro">
</p>

### Y además

| | |
|---|---|
| **Git y archivos** | Cambios, stage, commit con los hooks del repo, grafo de commits y visor de archivos. El push queda en la terminal, a propósito. |
| **Worktrees** | Una sesión nueva puede ir en su propia carpeta y rama, para trabajar en dos cosas del mismo repo a la vez. |
| **Saltar a…** | `Ctrl+Shift+P` y un par de letras para llegar a cualquier sesión, carpeta o pantalla. |
| **Otras PCs** | La ventana de otra de tus máquinas, por un túnel SSH. |
| **Límites y consumo** | Cuánto te queda de la ventana de 5 horas y de la semanal en cada cuenta, y la memoria y CPU de cada sesión. |
| **Temas** | 17, claros y oscuros, con vista previa. |

<table>
<tr>
<td><img src="docs/img/escritorio-jira-tablero.png" alt="Tablero de Jira"></td>
<td><img src="docs/img/escritorio-sesion-git.png" alt="Una terminal con el panel de git"></td>
</tr>
<tr>
<td><img src="docs/img/escritorio-grilla.png" alt="Dos sesiones a la vez"></td>
<td><img src="docs/img/escritorio-buscador.png" alt="Saltar a"></td>
</tr>
<tr>
<td><img src="docs/img/escritorio-nueva-sesion.png" alt="Sesión nueva"></td>
<td><img src="docs/img/escritorio-ajustes.png" alt="Temas"></td>
</tr>
</table>

Todas las capturas son de una instancia de prueba, con datos inventados. El detalle de cada parte está en [docs/FUNCIONES.md](docs/FUNCIONES.md).

## Cómo está hecho

Son dos programas en la PC, y una app en el celular. La división es lo que hace que cerrar la ventana no corte nada:

```mermaid
flowchart LR
    V["<b>Ventana</b><br/>Rust + GPUI"] -- "HTTP y WebSocket<br/>en 127.0.0.1" --> S
    C["<b>App del celular</b><br/>Flutter"] -- "Tailscale" --> S
    subgraph S["<b>Servidor</b> · Go"]
        direction TB
        T["Sesiones de Claude Code<br/>(una terminal cada una)"]
        I["Jira · GitHub · git"]
        O["Avisos · dictado"]
    end
    S --> CC["Claude Code<br/>con tus cuentas"]
```

| | Servidor | Ventana |
|---|---|---|
| **Qué es** | El dueño de todo: las terminales, las cuentas, Jira, GitHub y lo que se guarda | Lo que ves. Pide datos al servidor y dibuja |
| **Lenguaje** | Go | Rust, con [GPUI](https://www.gpui.rs), el motor del editor Zed, y el motor de terminal de Alacritty |
| **Por qué ese** | Pasa el tiempo esperando a Claude, al disco y a la red, y tiene que seguir vivo por días. Compila rápido y sale en un solo archivo | Tiene que dibujar terminales sin trabarse. Usa la placa de video y no carga un navegador |
| **Dónde está** | [`cmd/`](cmd/claude-manager) e [`internal/`](internal) | [`escritorio/`](escritorio) |
| **Si se cierra** | Se cortan las sesiones | No pasa nada: siguen en el servidor |

El servidor escucha solo en `127.0.0.1`. El celular entra por un único filtro con una lista cerrada de rutas: un endpoint nuevo nace cerrado. Más
en [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md).

## Instalar

Necesitás [Claude Code](https://claude.com/claude-code) instalado. Todo está en la
[última versión](https://github.com/luchoespejo/claude-manager/releases/latest).

**Linux.** Descomprimilo en una carpeta fija, porque el servicio corre desde ahí:

```bash
mkdir -p ~/apps/claude-manager && tar xzf claude-manager-linux-amd64.tar.gz -C ~/apps/claude-manager
~/apps/claude-manager/claude-manager -instalar
```

**Windows.** Instalá [Git para Windows](https://git-scm.com/download/win) y ejecutá `Claude-Manager-Setup-<versión>.exe`. No está firmado: la primera
vez SmartScreen avisa, y se sigue con **Más información → Ejecutar de todas formas**.

**Android.** Instalá `claude-manager.apk` y vinculalo desde **Ajustes › Celular y remoto** en la PC.

Al abrirla ya está la cuenta que usás con Claude Code. Las demás se agregan en **Ajustes › Cuentas de Claude**.

Si preferís declararlas en un archivo, va en `~/.config/claude-manager/profiles.json` (en Windows, `%AppData%\claude-manager\profiles.json`):

```json
{ "profiles": [
  { "name": "trabajo",  "label": "Trabajo",  "configDir": "~/.claude",          "color": "#ff8a3d" },
  { "name": "personal", "label": "Personal", "configDir": "~/.claude-personal", "color": "#4fb3ff" }
] }
```

Para los pull requests hace falta [GitHub CLI](https://cli.github.com) con la sesión iniciada. Para Jira, un token de API de Atlassian, que se carga en
Ajustes.

| Sistema | Estado |
|---|---|
| Linux | De uso diario. |
| Windows | En prueba. Cada versión se instala y se abre en un Windows de verdad antes de publicarse. El micrófono de la ventana todavía no graba. |
| macOS | Compila, pero nunca se corrió. |

## Compilar

Con Go 1.25 o más nuevo y Rust:

```bash
git clone https://github.com/luchoespejo/claude-manager.git && cd claude-manager
go build -o claude-manager ./cmd/claude-manager                      # el servidor
(cd escritorio && cargo build --release)                             # la ventana
install -m755 escritorio/target/release/claude-manager-escritorio claude-manager-nativa
./claude-manager                                                     # abre la ventana que tiene al lado
```

Sin la ventana nativa, el servidor abre la anterior en Chromium o Chrome. `scripts/empaquetar.sh` arma en contenedores todo lo que lleva un release.

## El repositorio

| Carpeta | Qué hay |
|---|---|
| [`cmd/`](cmd/claude-manager), [`internal/`](internal) | El servidor, en Go, con un paquete por tema |
| [`escritorio/`](escritorio) | La ventana, en Rust |
| [`movil/`](movil) | La app del celular, en Flutter |
| [`web/chat/`](web/chat) | El chat de la ventana anterior, que quedó de respaldo |
| [`docs/`](docs) | Qué hace, cómo está armado, instalación y lo que viene |
| [`scripts/`](scripts), [`empaquetado/`](empaquetado), [`instalador/`](instalador) | Cómo se arma y se prueba un release |

Lo cuidan 304 tests de Go, 123 de Rust y 402 de Flutter.

## Documentación

- [Funciones](docs/FUNCIONES.md): qué hace cada parte, en detalle.
- [Arquitectura](docs/ARQUITECTURA.md): cómo está armado y por qué.
- [Instalación y uso](docs/INSTALACION.md): cada sistema, tus cuentas, Jira, GitHub, celular, ajustes y actualizar.
- [Windows y macOS](docs/WINDOWS.md): en qué estado están.
- [Lo que viene](docs/ROADMAP.md).

## Contribuir

Los pull requests son bienvenidos; [CONTRIBUTING.md](CONTRIBUTING.md) explica cómo. Lo que más ayudaría hoy es probarlo en Windows,
correrlo por primera vez en macOS y que alguien de habla inglesa corrija las traducciones.

Si encontrás una vulnerabilidad, leé [SECURITY.md](SECURITY.md) antes de abrir un issue.

## Licencia

[AGPL-3.0-or-later](LICENSE): podés usarlo, estudiarlo y cambiarlo. Si distribuís una versión modificada, o la ofrecés por red, tenés que compartir
también su código. Lo que viene de otros proyectos está en [TERCEROS.md](TERCEROS.md).

Claude y Claude Code son marcas de Anthropic. Este proyecto es independiente y no está avalado por Anthropic.
