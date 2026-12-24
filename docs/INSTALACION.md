# Instalación y uso

Cómo instalar Claude Manager, conectarle tus cuentas y configurarlo.

- [Antes de empezar](#antes-de-empezar)
- [Instalar](#instalar): [Linux](#linux), [Windows](#windows), [Android](#android)
- [Tus cuentas de Claude](#tus-cuentas-de-claude)
- [Conectar lo demás](#conectar-lo-demás): Jira, GitHub, celular y dictado
- [Ajustes](#ajustes)
- [Actualizar y quitar](#actualizar-y-quitar)
- [Compilar y desarrollar](#compilar-y-desarrollar)
- [Dónde queda cada cosa](#dónde-queda-cada-cosa)
- [Si algo no anda](#si-algo-no-anda)
- [Abrir en VS Code los archivos de otra PC](#abrir-en-vs-code-los-archivos-de-otra-pc)

## Antes de empezar

| Qué | Para qué | ¿Hace falta? |
|---|---|---|
| [Claude Code](https://claude.com/claude-code) | Es lo que corre en cada sesión | Sí |
| [Git](https://git-scm.com) | El panel de git y los worktrees. En Windows, Claude Code además usa su `bash.exe` | Sí |
| [GitHub CLI](https://cli.github.com), con `gh auth login` hecho | Los pull requests | Solo para eso |
| Un token de API de Atlassian | Jira | Solo para eso |
| [Tailscale](https://tailscale.com/download), en la PC y en el celular | Entrar desde el celular | Solo para eso |

## Instalar

Los archivos están en la [última versión](https://github.com/luchoespejo/claude-manager/releases/latest).

### Linux

Descomprimilo en una carpeta fija: el servicio corre desde ahí y guarda su estado al lado.

```bash
mkdir -p ~/apps/claude-manager && tar xzf claude-manager-linux-amd64.tar.gz -C ~/apps/claude-manager
~/apps/claude-manager/claude-manager -instalar
```

Queda como servicio de usuario de systemd (`claude-manager.service`), que arranca con tu sesión, y **Claude Manager** aparece en el menú de
aplicaciones. Cerrar la ventana no apaga nada. El icono de la bandeja permite abrirla, reiniciar el servidor y salir; **Salir** sí corta las
terminales.

### Windows

Ejecutá `Claude-Manager-Setup-<versión>.exe`. Instala el servidor y la ventana, sin pedir administrador, y los deja en el menú Inicio. No está
firmado: la primera vez SmartScreen avisa, y se sigue con **Más información → Ejecutar de todas formas**.

Sin instalador: dejá `claude-manager.exe` y `claude-manager-nativa.exe` juntos en una carpeta fija y corré `claude-manager.exe -instalar`.

El micrófono de la ventana todavía no graba. Más en [WINDOWS.md](WINDOWS.md).

### Android

Instalá `claude-manager.apk`. Android pide permiso para instalar aplicaciones que no vienen de su tienda. Después hay que
[vincularlo con la PC](#conectar-lo-demás).

## Tus cuentas de Claude

Cada cuenta es una carpeta de configuración de Claude Code, con su propio inicio de sesión e historial. Para empezar no hay que configurar nada:
aparece sola la que ya usás con Claude Code, con el nombre «Claude». Las demás se agregan desde **Ajustes › Cuentas de Claude**, que crea la carpeta
y, si querés, comparte tus skills, agentes y comandos.

También se pueden declarar en un archivo, que reemplaza a la cuenta automática. Sirve para ponerles nombre y color a todas, o variables de entorno:

- Linux: `~/.config/claude-manager/profiles.json`
- Windows: `%AppData%\claude-manager\profiles.json`

```json
{ "profiles": [
  { "name": "trabajo",  "label": "Trabajo",  "configDir": "~/.claude",          "color": "#ff8a3d" },
  { "name": "personal", "label": "Personal", "configDir": "~/.claude-personal", "color": "#4fb3ff" }
] }
```

| Campo | Qué es |
|---|---|
| `name` | Con qué nombre la conoce Claude Manager. No lo cambies después: las sesiones guardadas lo usan |
| `label` | El nombre que se ve |
| `configDir` | La carpeta de esa cuenta. Si usás una sola, `~/.claude` |
| `color` | Con qué color se la reconoce |
| `extraEnv` | Opcional: variables de entorno para sus sesiones |

Una cuenta del archivo se abre con `CLAUDE_CONFIG_DIR`, y ahí Claude Code lee el `.claude.json` de adentro de esa carpeta, no `~/.claude.json`. Si
declarás `~/.claude` después de usarla suelta, vas a tener que volver a agregar los MCP de usuario. La cuenta automática no tiene ese problema.

El archivo no lleva contraseñas, pero es tuyo: no lo subas a ningún repositorio.

## Conectar lo demás

**Jira.** En **Ajustes › Cuentas de Jira**: la dirección del sitio (`https://empresa.atlassian.net`), tu correo y un token, que se crea en
id.atlassian.com, en **Seguridad › Tokens de API**. Se puede cargar una cuenta por empresa.

**GitHub.** Con `gh auth login` hecho alcanza. En **Ajustes › Revisores de PRs** se define quién revisa: su rol, su skill y su cuenta.

**Celular.** En **Ajustes › Celular y remoto**, la ventana va marcando qué falta:

1. Tailscale instalado y con la misma cuenta en los dos, y MagicDNS y HTTPS activados en su consola.
2. La puerta, que se crea una sola vez: `tailscale serve --bg 8790`.
3. Permitir la entrada. Queda tu usuario de Tailscale.
4. Escanear el código desde la app.

No uses Funnel: publica la PC en internet. Los pedidos que llegan por ahí se rechazan igual.

**Dictado.** En **Ajustes › Voz** se elige entre Groq, que contesta en alrededor de un segundo pero recibe el audio, y un modelo local, que no
manda nada afuera y tarda más. El local necesita un entorno de Python con `faster-whisper`, que se indica con `CPM_WHISPER_PY` y
`CPM_WHISPER_MODELS`.

## Ajustes

| Sección | Qué se configura |
|---|---|
| Apariencia | Los 17 temas |
| Terminal y sesiones | La letra, el cursor y dónde arrancan las sesiones nuevas |
| Cuentas de Claude | Agregar, quitar e iniciar sesión |
| Cuentas de Jira | Una por empresa, y qué proyectos se ven |
| Revisores de PRs | Quién revisa cuando elegís «Revisar con Claude» |
| Avisos | Cuándo y dónde enterarte de lo que pasa en una sesión |
| Voz | Con qué se pasa a texto lo que dictás |
| Celular y remoto | Quién puede entrar y qué dispositivos están vinculados |
| Sistema | Actualizar Claude Code, arrancar con la sesión y reiniciar el servidor |
| Acerca de | Qué versión estás usando |

### Atajos

| Tecla | Qué hace |
|---|---|
| `Ctrl+Shift+P` | Saltar a cualquier sesión, carpeta o pantalla |
| `Ctrl+Shift+N` | Sesión nueva |
| `Ctrl+Shift+↑` y `Ctrl+Shift+↓` | Sesión anterior y siguiente |
| `Ctrl+Shift+A` | Ir a la que te espera |
| `Ctrl+Shift+G` | Varias sesiones a la vez |
| `Ctrl+Shift+F` | Con varias a la vista, ver solo la elegida, y volver |
| `Ctrl+Shift+B` y `Ctrl+Shift+E` | Panel izquierdo y panel derecho |
| `Ctrl+Shift+J` | La terminal de abajo |
| `Ctrl+Shift+K` | Tarea nueva |
| `Ctrl+Shift+M` | Dictar |
| `Ctrl+Shift+C` | Copiar la selección |
| `Ctrl+,` | Ajustes |

### Variables de entorno

El servidor también mira estas variables al arrancar. Al servicio solo pasan `PATH`, `CPM3_PROFILES` y las dos de Whisper, con el valor que
tengan al correr `-instalar`; las otras se agregan con `systemctl --user edit claude-manager`:

| Variable | Qué cambia |
|---|---|
| `CPM3_PORT` | El puerto, 8790 si no se dice otro. También `-port` |
| `CPM3_PROFILES` | Dónde está el archivo de cuentas |
| `CPM3_JIRA` | La carpeta de los tokens de Jira |
| `CPM3_BAUL` | La carpeta del baúl, lo que se manda desde el celular |
| `CPM_VOZ_SECRETS` | La carpeta de la clave de Groq |
| `CPM_WHISPER_PY`, `CPM_WHISPER_MODELS` | El Python con `faster-whisper` y sus modelos |

## Actualizar y quitar

Reiniciar el servidor corta las terminales. Se reabren solas y cada Claude retoma su conversación, pero conviene hacerlo cuando ninguna está
trabajando.

- **Linux:** descomprimí la versión nueva en otra carpeta y mové los dos programas encima de los anteriores (`mv -f`; descomprimir encima falla
  mientras el servidor corre). Después reiniciá desde **Ajustes › Sistema**. Para quitarlo: `claude-manager -desinstalar`.
- **Windows:** corré el instalador nuevo encima; conserva las sesiones guardadas. Se quita desde Aplicaciones instaladas o, sin instalador, con
  `claude-manager.exe -desinstalar`.
- **Android:** instalá el APK nuevo encima.

Quitarlo no borra el estado ni los inicios de sesión de Claude.

## Compilar y desarrollar

Con Go 1.25 o más nuevo y, para la ventana, Rust. En Linux la ventana necesita las bibliotecas de desarrollo que lista
[`empaquetado/linux.Dockerfile`](../empaquetado/linux.Dockerfile).

```bash
go build -o claude-manager ./cmd/claude-manager
(cd escritorio && cargo build --release)
install -m755 escritorio/target/release/claude-manager-escritorio claude-manager-nativa
./claude-manager                            # puerto 8790, abre la ventana
./claude-manager -port 8791 -no-window      # una instancia de prueba, con su propio estado
```

El servidor busca `claude-manager-nativa` a su lado, en el `PATH` y en `~/.local/bin`. Si no está, abre la ventana anterior en Chromium o Chrome.

- `./instalar.sh` compila el servidor y lo instala como servicio desde el repositorio. No compila la ventana. Al actualizar no reinicia, salvo
  con `--reiniciar`; con `--quitar` lo saca.
- `./lanzar.sh` (en Windows, `.\lanzar.ps1`) compila, arranca y levanta de nuevo el servidor si se cae. Con `--vigilar` recompila al cambiar el
  código, y `--sin-ventana` no la abre (en Windows, `-Vigilar` y `-SinVentana`). No convive con el servicio en el mismo puerto.

## Dónde queda cada cosa

| Qué | Dónde |
|---|---|
| Cuentas | `profiles.json`: el de `CPM3_PROFILES`, si no el que esté junto al programa, y si no el de tu carpeta de configuración |
| Sesiones, workspaces, ajustes y dispositivos vinculados | `.runtime-<puerto>/`, junto al programa |
| Tokens de Jira | `~/privado/jira/` |
| Clave de Groq | `~/privado/voz/` |
| Baúl | `~/privado/baul/` |

## Si algo no anda

- **«no se pudo leer el archivo de cuentas»** o **«archivo de cuentas inválido»:** revisá el `profiles.json` de
  [más arriba](#tus-cuentas-de-claude). Si lo borrás, vuelve la cuenta automática.
- **No encuentra `claude`:** el servicio no hereda nada de tu terminal, y el instalador le copia el `PATH` de ese momento. Si cambiaste `claude`
  de lugar, volvé a correr `-instalar`.
- **Ver qué pasó, en Linux:** `journalctl --user -u claude-manager -f`.

## Abrir en VS Code los archivos de otra PC

Con la ventana trabajando en otra PC, el icono de VS Code abre el de esta máquina y lo conecta por SSH. Para eso VS Code necesita una
extensión, que se instala en la PC donde estás sentado:

- **VS Code de Microsoft:** `code --install-extension ms-vscode-remote.remote-ssh`. No hace falta nada más.
- **Code OSS** (el paquete `code` de Arch): la de Microsoft no funciona ahí. Se usa la libre:
  1. `code --install-extension jeanp413.open-remote-ssh`
  2. En `~/.vscode-oss/argv.json`: `"enable-proposed-api": ["jeanp413.open-remote-ssh"]`
  3. En los ajustes de VS Code, porque Code OSS no publica su propio servidor y se usa el de VSCodium:

     ```json
     "remote.SSH.serverBinaryName": "codium-server",
     "remote.SSH.serverDownloadUrlTemplate": "https://github.com/VSCodium/vscodium/releases/download/${version}${release}/vscodium-reh-${os}-${arch}-${version}${release}.tar.gz",
     "remote.SSH.serverVersion": "latest",
     "remote.SSH.serverValidation": "force"
     ```

  4. Cerrar VS Code del todo y volver a abrirlo.

La primera conexión descarga ese servidor en la otra PC (unos 280 MB, en `~/.vscode-server-oss`).

El icono de carpeta usa el programa de carpetas de esta máquina con una dirección `sftp://`. Necesita `gvfs` y un programa que la entienda,
como Nautilus o Folio. Por ahora, solo en Linux.
