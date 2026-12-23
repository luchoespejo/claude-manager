# Windows y macOS

Estado: **Linux es el único de uso diario**. En Windows andan el servidor, las terminales (ConPTY), la ventana nativa, la bandeja, el inicio
automático y los avisos. Falta usarlo todos los días y probar a mano una sesión de Claude de punta a punta. El orquestador está apagado a
propósito y el micrófono de la ventana todavía no graba. macOS compila, pero nunca se corrió.

## La ventana nativa en Windows

- Dibuja con Direct3D 11. Va al lado del servidor (`claude-manager-nativa.exe`), que la abre o la trae al frente.
- Las rutas `C:\...` se muestran con `/`: el servidor acepta las dos y así el resto de la ventana conoce una sola forma.
- La terminal de abajo usa ConPTY, con Git Bash si está o PowerShell. ConPTY no avisa cuando hay algo para leer, así que se mira cada 10 ms
  mientras esa terminal está abierta.
- `scripts/empaquetar.sh` arma los dos `.exe` y el instalador en Linux, dentro de contenedores. Lo único que se compila en Windows son los
  sombreadores (`escritorio/recursos/sombreadores`), y solo al cambiar de versión de GPUI.
- El workflow `windows.yml` prueba esos `.exe` en un Windows de GitHub, en dos minutos: tests, ventana con capturas (`scripts/probar-windows.ps1`),
  instalar, actualizar y desinstalar. Se lanza a mano.

## Instalador

`Claude-Manager-Setup-<versión>.exe` sale de `scripts/empaquetar.sh windows` (Inno Setup con Wine, script en `instalador/claude-manager.iss`).
Instala por usuario (sin administrador) en `%LocalAppData%\Programs\Claude Manager`, crea el
acceso directo del menú Inicio y el inicio automático (lo hace el propio `.exe` con `-instalar`), y al desinstalar los quita. El estado
(`.runtime-*`) y los logins quedan junto al `.exe` y no se borran. No está firmado: Windows SmartScreen avisa la primera vez
(`Más información` → `Ejecutar de todas formas`).

## Qué falta para macOS

macOS necesita bastante menos: el pty de `creack/pty` ya funciona, y falta sobre todo probar la instalación (launchd), la bandeja y la ventana.
