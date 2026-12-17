#!/usr/bin/env bash
# Tarea 1.4: Canela con escalado 2× (GDK_SCALE=2), en Xvfb aislado. Comprueba el tamaño físico de
# la ventana y deja capturas para revisar a ojo la miniatura, la grilla de emoji y la de caracteres:
#   target/hidpi/{portapapeles,emoji,caracteres}.png
#   scripts/hidpi-test.sh [ruta-al-binario]
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CANELA_HIDPI_INNER:-}" ]; then
  DISP=":$(( 60 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 2560x1600x24 -dpi 192 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CANELA_HIDPI_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/canela}")"
OUT="$PWD/target/hidpi"; mkdir -p "$OUT"
SB="$(mktemp -d /tmp/canela-hidpi.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile GDK_SCALE=2 HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/canela-dev/history.db" ;; *) DB="$XDG_DATA_HOME/canela/history.db" ;; esac

fails=0
check() { if [ "$2" = "$3" ]; then echo "  ✓ $1"; else echo "  ✗ $1 (esperado: [$3], obtenido: [$2])"; fails=$((fails + 1)); fi; }

openbox >/dev/null 2>&1 &
CANELA_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done
sleep 0.5

# Una imagen con detalle fino (para ver si la miniatura sale borrosa), un color y texto.
convert -size 400x200 pattern:checkerboard -fill '#e01b24' -draw 'circle 200,100 200,20' \
  -fill black -pointsize 40 -annotate +130+115 'Canela' "$SB/detalle.png"
printf '%s' "#3584e4" | xclip -selection clipboard -i; sleep 0.4
printf '%s' "Texto de prueba con acentos: ñandú" | xclip -selection clipboard -i; sleep 0.4
xclip -selection clipboard -t image/png -i "$SB/detalle.png"; sleep 0.8

echo "Escala 2× (GDK_SCALE=2)"
xdotool mousemove 400 300
"$BIN" --clipboard; sleep 0.8
W=$(xdotool search --onlyvisible --name '^Canela$' | head -1)
eval "$(xdotool getwindowgeometry --shell "$W")"
# 440×540 lógicos = 880×1080 físicos como mínimo (GTK puede ensancharla si el contenido lo pide).
check "alto físico 2×540" "$HEIGHT" "1080"
check "ancho físico ≥ 2×440 y dentro de la pantalla" "$([ "$WIDTH" -ge 880 ] && [ $((X + WIDTH)) -le 2560 ] && echo sí || echo "no (${WIDTH} en x=$X)")" "sí"
import -window "$W" "$OUT/portapapeles.png"
"$BIN" --emoji; sleep 0.8; import -window "$W" "$OUT/emoji.png"
"$BIN" --chars; sleep 0.8; import -window "$W" "$OUT/caracteres.png"
"$BIN" --quit; sleep 0.3
rm -rf "$SB"
echo "Capturas en $OUT/"
exit $fails
