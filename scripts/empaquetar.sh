#!/usr/bin/env bash
# Arma en esta PC todo lo que lleva un release, dentro de contenedores, y lo deja en dist/. No publica nada.
#
#   scripts/empaquetar.sh           linux, windows y apk a la vez
#   scripts/empaquetar.sh windows   solo esa parte (linux | windows | apk)
#   scripts/empaquetar.sh pruebas-windows   los tests de la ventana, para correrlos en Windows (windows.yml); no van en el release
#
# Arma lo COMMITEADO, desde un clon aparte: lo que esté a medio escribir no entra, y la versión sale del tag del commit.
# Lo descargado y lo ya compilado queda en ~/.cache/claude-manager-empaquetado: la segunda vez es mucho más rápida.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
REPO=$PWD
CACHE="$HOME/.cache/claude-manager-empaquetado" # nunca /tmp: Docker recrea como root los mounts que faltan
SRC="$CACHE/src"
RUST=$(sed -n 's/^channel = "\(.*\)"/\1/p' escritorio/rust-toolchain.toml)
FLUTTER=3.47.7
INNO=amake/innosetup@sha256:d2cbee59d65d6f3d93b590d16116b0f0494dca5cba527b944fac5f4a29aff26f # innosetup6-bookworm
PARTES=("$@"); [ $# -gt 0 ] || PARTES=(linux windows apk)
mkdir -p "$CACHE"/{go,cargo-linux,cargo-windows,target-linux,target-windows,xwin,registros} dist

[ -d "$SRC/.git" ] || git clone -q --no-checkout "$REPO" "$SRC"
git -C "$SRC" fetch -q --tags --force "$REPO" HEAD
git -C "$SRC" checkout -q --force --detach FETCH_HEAD
git -C "$SRC" clean -fdq
TAG=$(git -C "$SRC" describe --tags --exact-match --match 'v[0-9]*' 2>/dev/null || true)
VERSION=${TAG#v}; VERSION=${VERSION:-0.0.0}
echo "Armando ${TAG:-sin versión} ($(git -C "$SRC" rev-parse --short HEAD)): ${PARTES[*]}"

# Como el usuario de esta PC, así nada queda de root. RUSTUP_TOOLCHAIN evita bajar clippy y rustfmt, que acá no se usan. Cada parte usa la mitad de los núcleos: van dos compilaciones de Rust a la vez.
correr() { # imagen, comando
  docker run --rm --user "$(id -u):$(id -g)" -e HOME=/cache/home -e CARGO_BUILD_JOBS=$(($(nproc) / 2)) \
    -e RUSTUP_TOOLCHAIN="$RUST" \
    -v "$SRC:/src:ro" -v "$CACHE:/cache" -v "$REPO/dist:/dist" -w /src "$1" bash -euc "$2"
}
imagen() { docker build -q --build-arg RUST="$RUST" -t "claude-manager-$1" -f "empaquetado/$1.Dockerfile" empaquetado >/dev/null; }

linux() {
  imagen linux
  correr claude-manager-linux '
    export GOPATH=/cache/go GOCACHE=/cache/go/build GOTOOLCHAIN=local CARGO_HOME=/cache/cargo-linux CARGO_TARGET_DIR=/cache/target-linux
    mkdir -p /cache/home /cache/sale-linux
    go build -o /cache/sale-linux/claude-manager ./cmd/claude-manager
    GOOS=windows go build -o /dist/claude-manager.exe ./cmd/claude-manager
    (cd escritorio && cargo build --release --locked)
    cp /cache/target-linux/release/claude-manager-escritorio /cache/sale-linux/claude-manager-nativa
    tar czf /dist/claude-manager-linux-amd64.tar.gz -C /cache/sale-linux claude-manager claude-manager-nativa'
}

ventana_windows() {
  imagen windows
  correr claude-manager-windows '
    export CARGO_HOME=/cache/cargo-windows CARGO_TARGET_DIR=/cache/target-windows XWIN_CACHE_DIR=/cache/xwin
    export GPUI_SHADERS_DIR=/src/escritorio/recursos/sombreadores
    mkdir -p /cache/home
    cd escritorio
    cargo fetch --locked --target x86_64-pc-windows-msvc
    # Los sombreadores se compilan solo en Windows y van en el repo: tienen que ser los de esta versión del motor gráfico.
    sha256sum $CARGO_HOME/registry/src/*/gpui_renderer_d3d11-$(sed -n "/name = \"gpui_renderer_d3d11\"/{n;s/.*\"\(.*\)\"/\1/p}" Cargo.lock)/src/shaders.hlsl |
      grep -q "^$(cat recursos/sombreadores/origen.sha256)" || { echo "Cambió el motor gráfico: hay que regenerar los sombreadores (windows.yml)"; exit 1; }
    cargo xwin build --release --locked --target x86_64-pc-windows-msvc
    cp /cache/target-windows/x86_64-pc-windows-msvc/release/claude-manager-escritorio.exe /dist/claude-manager-nativa.exe'
}

pruebas_windows() {
  imagen windows
  correr claude-manager-windows '
    export CARGO_HOME=/cache/cargo-windows CARGO_TARGET_DIR=/cache/target-windows XWIN_CACHE_DIR=/cache/xwin
    export GPUI_SHADERS_DIR=/src/escritorio/recursos/sombreadores
    cd escritorio
    exe=$(cargo xwin test --no-run --release --locked --target x86_64-pc-windows-msvc --message-format=json | sed -n "s/.*\"executable\":\"\([^\"]*\)\".*/\1/p" | tail -1)
    mkdir -p /cache/pruebas && cp "$exe" /cache/pruebas/pruebas-ventana.exe'
}

apk() { # Flutter ya está en la PC. Firmado con la clave de debug de acá: siempre la misma, y así una versión se instala sobre la otra.
  local con=(); command -v mise >/dev/null && con=(mise x "flutter@$FLUTTER" --)
  # Sin tag queda la versión de pubspec.yaml. El número tiene que crecer siempre: Android no instala encima uno menor.
  local ver=() a b c
  if [ -n "$TAG" ]; then
    IFS=. read -r a b c <<< "${VERSION%%-*}"
    ver=("--build-name=$VERSION" "--build-number=$((a * 10000 + b * 100 + c))" "--dart-define=CM_VERSION=$TAG")
  fi
  (cd "$SRC/movil" && "${con[@]}" flutter pub get && "${con[@]}" flutter build apk --release "${ver[@]}")
  cp "$SRC/movil/build/app/outputs/flutter-apk/app-release.apk" dist/claude-manager.apk
}

# Inno Setup es un programa de Windows: corre con Wine dentro de su imagen. Va al final porque lleva los dos .exe.
instalador() {
  local d="$CACHE/instalador"; rm -rf "$d"; mkdir -p "$d/escritorio/recursos" "$d/instalador" "$d/dist"
  cp dist/claude-manager.exe dist/claude-manager-nativa.exe "$d/"
  cp "$SRC/escritorio/recursos/app.ico" "$d/escritorio/recursos/"; cp "$SRC/instalador/claude-manager.iss" "$d/instalador/"
  chmod -R a+rwX "$d" # la imagen corre con otro usuario
  docker run --rm -v "$d:/work" "$INNO" "/DAppVersion=$VERSION" /Q instalador/claude-manager.iss
  cp "$d/dist/Claude-Manager-Setup-$VERSION.exe" dist/
}

declare -A PID
for p in "${PARTES[@]}"; do
  case $p in linux | apk) f=$p ;; windows) f=ventana_windows ;; pruebas-windows) f=pruebas_windows ;; *) echo "no conozco «$p»: linux, windows o apk" >&2; exit 2 ;; esac
  "$f" > "$CACHE/registros/$p.log" 2>&1 & PID[$p]=$!
done
mal=0
for p in "${PARTES[@]}"; do
  if wait "${PID[$p]}"; then echo "listo: $p"; else mal=1; echo "falló: $p (registro en $CACHE/registros/$p.log)" >&2; tail -20 "$CACHE/registros/$p.log" >&2; fi
done
[ $mal = 0 ] || exit 1
if [[ " ${PARTES[*]} " == *" windows "* ]] && [ -f dist/claude-manager.exe ]; then instalador > "$CACHE/registros/instalador.log" 2>&1 || { tail -20 "$CACHE/registros/instalador.log" >&2; exit 1; }; echo "listo: instalador"; fi
(cd dist && find . -maxdepth 1 -type f ! -name SHA256SUMS.txt -printf '%f\n' | sort | xargs sha256sum > SHA256SUMS.txt)
ls -lh dist
