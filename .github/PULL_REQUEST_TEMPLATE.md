## Qué cambia y por qué

## Cómo se probó

- [ ] `go vet ./...` y `go test ./...`
- [ ] `cd escritorio && cargo clippy --all-targets -- -D warnings && cargo test` (si toca la ventana)
- [ ] `cd movil && flutter analyze && flutter test` (si toca la app)
- [ ] Si toca la interfaz, probado en una instancia aparte (`-port 8791 -no-window`)

## Plataformas

Linux / macOS / Windows: cuáles contempla este cambio y cuáles deja afuera (ver `CONTRIBUTING.md`).

## Seguridad

- [ ] No agrega claves, cuentas ni archivos de cada máquina
- [ ] Si agrega un endpoint, nace cerrado al acceso remoto (o se abre con su test)
