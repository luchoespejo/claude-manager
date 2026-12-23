#!/usr/bin/env bash
# Instala Claude Manager en esta PC: compila, la deja como servicio de usuario (sigue viva al cerrar la terminal y
# arranca con la sesión) y agrega "Claude Manager" al menú de aplicaciones.
#
#   ./instalar.sh              compila e instala (o actualiza)
#   ./instalar.sh --reiniciar  además reinicia el servicio para tomar la versión nueva
#   ./instalar.sh --quitar     saca el servicio y la entrada del menú (no toca el estado ni los logins)
#
# Puerto: CPM3_PORT (8790 por defecto). Actualizar NO reinicia solo: reiniciar corta las terminales (se
# reabren y cada claude retoma su conversación). También se puede desde Ajustes → Sistema → Reiniciar.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

PUERTO="${CPM3_PORT:-8790}"

if [ "${1:-}" = "--quitar" ]; then
  [ -x ./claude-manager ] || { echo "no hay binario compilado: nada que quitar" >&2; exit 1; }
  exec ./claude-manager -desinstalar -port "$PUERTO"
fi

# Se compila aparte y se mueve: renombrar es atómico y no pisa un binario que está corriendo.
go build -o claude-manager.next ./cmd/claude-manager
mv -f claude-manager.next claude-manager

# Primero se reescribe el servicio (flags nuevos) y recién después se reinicia: al revés, el reinicio tomaría el
# archivo viejo.
#
# Si todavía corre el servicio con el nombre de antes (claude-manager-v3), -instalar lo reemplaza por el nuevo (y
# mueve .runtime-v3-* a .runtime-*): ese cambio ya deja corriendo la versión nueva, no hace falta reiniciar.
WAS_ACTIVE=0
LEGACY=0
systemctl --user is-active --quiet claude-manager && WAS_ACTIVE=1
systemctl --user is-active --quiet claude-manager-v3 && LEGACY=1
./claude-manager -instalar -port "$PUERTO"
if [ "$LEGACY" = 1 ]; then
  echo "Migrado del nombre anterior: el servicio nuevo ya corre con la versión nueva (las terminales se reabrieron una vez)."
elif [ "$WAS_ACTIVE" = 1 ]; then
  if [ "${1:-}" = "--reiniciar" ]; then
    systemctl --user restart claude-manager
    echo "Servicio reiniciado con la versión nueva."
  else
    echo "Versión nueva compilada. El servicio sigue con la anterior: reinicialo desde Ajustes → Sistema, o con ./instalar.sh --reiniciar"
  fi
fi
