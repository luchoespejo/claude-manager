# Claude Manager

App local para usar varias cuentas de Claude Code en una sola ventana y desde el celular. Servidor en Go de un solo
binario que es dueño de las terminales, interfaz de la PC en HTML y JS plano embebida en el binario, y una app Flutter
para el celular.

- Qué hace: `README.md` y `docs/FUNCIONES.md`.
- Cómo está armado y por qué: `docs/ARQUITECTURA.md`.
- Qué viene: `docs/ROADMAP.md`. Otras plataformas: `docs/WINDOWS.md`.
- Cómo contribuir y qué no subir: `CONTRIBUTING.md`.

## Reglas para trabajar en el código

- **Nunca hagas commit sobre `main`.** Cada cambio va en una rama con el número del ítem de Jira, si tiene
  (`tipo/CLAVE-descripcion-corta`), y se une directo con `git merge --no-ff`, sin pull request: hay un solo mantenedor.
  Unir y subir, solo cuando te lo pidan. Antes, corré todos los chequeos en la PC: el CI recién corre con el cambio ya en `main`.
- **Nunca reinicies el servicio sin que te lo pidan.** Las sesiones de Claude viven dentro del proceso del servidor: reiniciar
  corta todas, la tuya incluida si corrés dentro de la app. Probá en una instancia aparte (`-port 8791 -no-window`, con su
  propia carpeta de estado) y al terminar apagala y borrá esa carpeta.
- **Nada de cada máquina entra al repositorio:** cuentas (`profiles.json`), `settings.json`, `.runtime-*/`, binarios, APK.
  No leas ni muestres `token`, `remote-key` ni las credenciales de las cuentas.
- **Seguridad primero:** el servidor escucha solo en `127.0.0.1`. El acceso remoto pasa por un único filtro (`internal/remote/remote.go`) con una
  lista de rutas permitidas: un endpoint nuevo nace cerrado, y abrirlo es una decisión explícita con su test.
- **Plataforma:** lo que depende del sistema va en archivos `_linux.go` / `_other.go` o se decide con `runtime.GOOS`. Un cambio
  que toque terminales, procesos, ventana o arranque automático tiene que decir qué sistemas contempla.
- **Sin paso de compilación en la interfaz:** `internal/web/static/` es HTML y JS sueltos, sin bundlers ni frameworks.
- Comentarios en español, y explican el porqué, no el qué.
- **Todo texto que lea una persona va en español y en inglés.** Se escribe en español y lleva su inglés al lado o en el
  catálogo de cada parte; los tests avisan si falta. Cómo se hace: «Los dos idiomas» en `docs/ARQUITECTURA.md`.

## Comandos

```
go build -o claude-manager ./cmd/claude-manager   # compilar
go vet ./... && go test ./...     # chequeos (no cuestan nada ni tocan tu configuración)
./lanzar.sh                       # desarrollar: compila, corre y vigila (Windows: `.\lanzar.ps1`)
./instalar.sh                     # instalar como servicio de usuario
```

App del celular: `cd movil && flutter analyze && flutter test`.
