#!/usr/bin/env bash
# Tarea 1.5: Canela con los temas de Mint (claros y oscuros), en Xvfb aislado.
#   scripts/themes-test.sh [ruta-al-binario] [tema ...]
# Por cada tema: mide el contraste (scripts/themes/contrast.py; falla si algo no llega a WCAG AA)
# y deja capturas de las 3 pestañas con filas etiquetadas, fijadas y seleccionadas:
#   target/themes/<tema>-{portapapeles,emoji,caracteres}.png  y  target/themes/resumen.png
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CANELA_THEMES_INNER:-}" ]; then
  DISP=":$(( 50 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CANELA_THEMES_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/canela}")"; shift || true
THEMES=("$@")
[ ${#THEMES[@]} -gt 0 ] || THEMES=(Mint-Y-Dark-Aqua Mint-Y-Dark Mint-Y Mint-X Mint-L-Dark Mint-L-Darker Adwaita-dark)
ICONS="${CANELA_ICONS:-Mint-Y-Sand}"
OUT="$PWD/target/themes"; mkdir -p "$OUT"; rm -f "$OUT"/*.png
SB="$(mktemp -d /tmp/canela-themes.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME/gtk-3.0"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/canela-dev/history.db" ;; *) DB="$XDG_DATA_HOME/canela/history.db" ;; esac

openbox >/dev/null 2>&1 &
start() { CANELA_DEBUG=1 "$BIN" >>"$OUT/daemon.log" 2>&1 & for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done; sleep 0.8; }

# Contenido de muestra (una sola vez): 9 textos con las 9 etiquetas, uno fijado, color, imagen, código.
start
copy() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.35; }
for i in 8 7 6 5 4 3 2 1 0; do copy "Elemento con la etiqueta $i: texto de ejemplo"; done
copy $'fn main() {\n    println!("hola");\n}'
copy "#e66100"
copy "https://linuxmint.com"
convert -size 160x90 "gradient:#e01b24-#3584e4" "$SB/g.png"
xclip -selection clipboard -t image/png -i "$SB/g.png"; sleep 0.6
for i in 0 1 2 3 4 5 6 7 8; do
  sqlite3 "$DB" "update items set tag=$i where content='Elemento con la etiqueta $i: texto de ejemplo'"
done
sqlite3 "$DB" "update items set pinned=1 where content='https://linuxmint.com'"
"$BIN" --quit; sleep 0.5

fails=0
for t in "${THEMES[@]}"; do
  [ -d "/usr/share/themes/$t" ] || { echo "  ? $t no está instalado, se omite"; continue; }
  printf '[Settings]\ngtk-theme-name=%s\ngtk-icon-theme-name=%s\n' "$t" "$ICONS" >"$XDG_CONFIG_HOME/gtk-3.0/settings.ini"
  if python3 scripts/themes/contrast.py "$t" src/ui/mod.rs >"$OUT/$t-contraste.txt" 2>/dev/null; then
    echo "  ✓ $t: contraste AA"
  else
    echo "  ✗ $t: contraste insuficiente"; grep '✗' "$OUT/$t-contraste.txt" | sed 's/^/      /'; fails=$((fails + 1))
  fi
  start
  xdotool mousemove 300 120
  "$BIN" --clipboard; sleep 0.8
  W=$(xdotool search --onlyvisible --name '^Canela$' | head -1)
  xdotool key Down; sleep 0.3   # segunda fila seleccionada: se ven ambos estados
  import -window "$W" "$OUT/$t-portapapeles.png"
  "$BIN" --emoji; sleep 0.8; import -window "$W" "$OUT/$t-emoji.png"
  "$BIN" --chars; sleep 0.8; import -window "$W" "$OUT/$t-caracteres.png"
  "$BIN" --quit; sleep 0.5
done
# Resumen: el portapapeles de cada tema, lado a lado.
montage "$OUT"/*-portapapeles.png -tile x2 -geometry 330x+6+6 -title "Canela por tema" "$OUT/resumen.png" 2>/dev/null \
  || convert "$OUT"/*-portapapeles.png -resize 330x +append "$OUT/resumen.png"
rm -rf "$SB"
echo "Capturas en $OUT/ (resumen.png)"
exit $fails
