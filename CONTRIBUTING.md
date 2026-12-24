# Cómo contribuir

Gracias por querer sumar. Si el cambio es grande, abrí primero un issue para acordar el rumbo antes de escribir código.

## Flujo

1. Una rama por frente de trabajo, con el formato `tipo/descripcion-corta` (por ejemplo `feat/consumo-por-sesion`). Si el
   trabajo tiene un ticket, la rama lleva su clave: `tipo/CLAVE-descripcion-corta`.
2. Nunca se trabaja sobre `main`. El cambio entra por pull request.
3. Los commits siguen Conventional Commits.
4. Las descripciones (ticket, PR, commits) hablan del caso y del comportamiento, sin nombres de personas.

## Antes de abrir el pull request

```
go vet ./... && go test ./...
cd escritorio && cargo clippy --all-targets -- -D warnings && cargo test
cd movil && flutter analyze && flutter test
```

Si el cambio toca la interfaz de la PC, probala en una instancia aparte (`./claude-manager -port 8791 -no-window`):
la interfaz va embebida en el binario, así que hay que recompilar para verla. No pruebes sobre el servicio instalado, porque
reiniciarlo corta todas las sesiones abiertas.

## Qué no se sube

Cuentas y claves (`profiles.json`, `settings.json`, `token`, `remote-key`), la carpeta de estado de cada instancia
(`.runtime-*/`), binarios, APK y cualquier archivo `*.local.*`. El `.gitignore` los cubre; si dudás, mirá `git status` antes de
agregar y usá siempre rutas explícitas en `git add`, nunca `git add -A`.

## Textos en dos idiomas

Lo que lee una persona va en español y en inglés. Se escribe en español en el código y se agrega su inglés; si falta, fallan los
tests o no compila. Cada parte lo hace a su manera: ver «Los dos idiomas» en [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md).

## Endpoints nuevos

Un endpoint nuevo arranca cerrado para pedidos remotos. Si el celular lo necesita, se agrega a `remoteAllowed` en `internal/remote/remote.go`
con su caso en `internal/app/remote_test.go`. Cualquier cambio en `internal/remote/` o en `internal/app/security.go` se valida con `internal/remote/remote_test.go` y `internal/app/remote_test.go`.

## Otras plataformas

Un cambio que toque terminales, procesos, notificaciones, ventana o arranque automático tiene que contemplar Linux, macOS y
Windows, o decir cuál deja afuera. Ver [docs/WINDOWS.md](docs/WINDOWS.md).

## Licencia de lo que aportás

Al mandar un cambio aceptás publicarlo con la licencia del proyecto, AGPL-3.0-or-later ([LICENSE](LICENSE)).
