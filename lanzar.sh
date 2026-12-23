#!/usr/bin/env bash
# Lanzador: compila, arranca y mantiene viva la instancia.
#
#   ./lanzar.sh            compila y corre; si el proceso muere, lo levanta de nuevo
#   ./lanzar.sh --vigilar  además, si cambia el código (cmd/ o internal/), recompila y reinicia solo
#   ./lanzar.sh --sin-ventana   no abre Chromium (la URL con la clave sale por consola)
#
# Puerto: CPM3_PORT (8790 por defecto). Para probar sin tocar la instancia real: CPM3_PORT=8791.
#
# Por qué recompila antes de reiniciar: si el código nuevo no compila, se deja corriendo la versión
# anterior en vez de dejarte sin app. Reiniciar corta las sesiones (las terminales viven en
# este proceso).
set -u

cd "$(dirname "$(readlink -f "$0")")" || exit 1

VIGILAR=0
EXTRA=()
for a in "$@"; do
  case "$a" in
    --vigilar) VIGILAR=1 ;;
    --sin-ventana) EXTRA+=(-no-window) ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) echo "opción desconocida: $a" >&2; exit 2 ;;
  esac
done

PUERTO="${CPM3_PORT:-8790}"

# Cuentas: la variable, un profiles.json junto al binario, o el de la carpeta de configuración del usuario (el servidor
# lo busca solo ahí). El clon viejo de la v2 (~/apps/claude-manager) queda como último recurso.
if [ -z "${CPM3_PROFILES:-}" ] && [ ! -f profiles.json ] && [ ! -f "${XDG_CONFIG_HOME:-$HOME/.config}/claude-manager/profiles.json" ] && [ -f "$HOME/apps/claude-manager/profiles.linux.json" ]; then
  export CPM3_PROFILES="$HOME/apps/claude-manager/profiles.linux.json"
fi

BIN=./claude-manager
PID=""
INICIO=0

compilar() {
  # Se compila aparte y se mueve: renombrar es atómico y no pisa un binario que está corriendo.
  if go build -o "$BIN.next" ./cmd/claude-manager ; then
    mv -f "$BIN.next" "$BIN"
    return 0
  fi
  rm -f "$BIN.next"
  return 1
}

# Huella del código: cambia si cambia cualquier .go (cmd/ e internal/, incluida la interfaz embebida) o go.mod (fecha + tamaño).
huella() {
  find cmd internal -type f -not -name '*_test.go' -printf '%p %T@ %s\n'
  find . -maxdepth 1 \( -name go.mod -o -name go.sum \) -printf '%p %T@ %s\n'
}

arrancar() {
  "$BIN" -port "$PUERTO" "${EXTRA[@]}" &
  PID=$!
  INICIO=$SECONDS
  echo "[lanzar] servidor en 127.0.0.1:$PUERTO (pid $PID)"
}

parar() {
  if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
    kill -TERM "$PID" 2>/dev/null
    for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$PID" 2>/dev/null || break; sleep 0.5; done
    kill -KILL "$PID" 2>/dev/null
    wait "$PID" 2>/dev/null
  fi
  PID=""
}

salir() { echo "[lanzar] apagando"; parar; exit 0; }
trap salir INT TERM

compilar || { echo "[lanzar] no compila; no hay nada que correr" >&2; exit 1; }
arrancar
ULTIMA=$(huella | sha1sum)
CAIDAS=0

while true; do
  sleep 2

  if ! kill -0 "$PID" 2>/dev/null; then
    wait "$PID" 2>/dev/null
    # Solo cuenta como caída "en bucle" si duró poco; una que corrió horas no suma.
    if [ $((SECONDS - INICIO)) -lt 20 ]; then CAIDAS=$((CAIDAS + 1)); else CAIDAS=1; fi
    # Si cae en bucle (puerto ocupado, error de arranque) no tiene sentido insistir para siempre.
    if [ "$CAIDAS" -ge 5 ]; then echo "[lanzar] cayó 5 veces seguidas; me rindo" >&2; exit 1; fi
    echo "[lanzar] el proceso cayó; reintento en 3 s ($CAIDAS/5)"
    sleep 3
    arrancar
    continue
  fi
  if [ "$VIGILAR" = 1 ]; then
    AHORA=$(huella | sha1sum)
    if [ "$AHORA" != "$ULTIMA" ]; then
      # Se espera a que termine de guardar (varios archivos seguidos) antes de compilar.
      sleep 2
      AHORA=$(huella | sha1sum)
      ULTIMA=$AHORA
      echo "[lanzar] cambió el código; compilo"
      if compilar; then
        echo "[lanzar] reinicio con la versión nueva"
        parar
        arrancar
      else
        echo "[lanzar] no compila; sigue corriendo la versión anterior" >&2
      fi
    fi
  fi
done
