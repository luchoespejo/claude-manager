# Roadmap

Lo que viene, en orden de prioridad. Es una guía, no una promesa: se reordena según lo que duela.

## Ahora

- **Interfaz en inglés**, además del español: hoy es lo que más limita a quien quiera probarlo.
- **Windows de todos los días:** micrófono en la ventana y una sesión larga de Claude probada de punta a punta.
- **Orquestador, en progreso:** una sesión que reparte trabajo entre otras. El servidor ya lo tiene; falta definir cómo se usa en la ventana nativa.
- **Retirar la ventana en Chromium**, que quedó de respaldo. Antes hay que decidir qué pasa con el orquestador, que solo se crea ahí.

## Corto plazo: liviano y estable

- **`/api/state` más chico.** Hoy lleva unos 290 KB por los workers del orquestador. Mandar un resumen y pedir el detalle de un job solo cuando se abre.
- **Consumo por sesión con historial corto** (últimas horas), para ver qué sesión crece de a poco.
- **Aviso de consumo alto** (una sesión pasa de un tope) como notificación.
- **Dictado del celular:** mostrar «la PC está transcribiendo» con botón de cancelar cuando Groq falla y se cae al Whisper local, y bajar el modelo local por defecto a uno más liviano para CPU.

## Mediano plazo: ordenar el código

- Separar `internal/app` en paquetes por dominio (jira, orquestador, sesiones, remoto, plataforma), con constructores a mano e interfaces definidas del lado de quien las usa, de a un dominio por vez. Hecho: `cmd/claude-manager`, `internal/{app,web}`, `internal/jira`, `internal/gitx`, `internal/remote`, `internal/orch`, `internal/model`, `internal/sensitive`, `internal/ghpr`, `internal/baul`, `internal/transcript`, `internal/resources` e `internal/notify`. Falta lo que está entrelazado con las sesiones: `store`, `session`, `screen`, `input` y `api` (terminales y estado), y los ajustes y cuentas (`settings`, `profiles`, `accounts`), los permisos (`perms`) y la parte de plataforma (`install`, `system`, tray).
- Mover los permisos y avisos del celular a un solo lugar, con la lista de rutas remotas y su test.
- Revisar los JSON de estado: si crecen o hay escrituras concurrentes, pasar a SQLite.

## Largo plazo: más plataformas y distribución

- **macOS:** compila, pero nunca se corrió. Falta probar la instalación (launchd), la bandeja y la ventana.
- Actualización asistida desde la propia app (hoy se recompila con `instalar.sh`).
- Notificaciones push reales al celular, más allá del ntfy actual.

## Ideas sin decidir

- Elegir a mano el color de cada sesión (hoy es automático) y mostrarlo en la lista lateral.
- Interruptor de menciones de Jira en los ajustes de avisos.
- Avisos de las tarjetas que se siguen («watching»).
- Crear carpetas nuevas desde el celular.
