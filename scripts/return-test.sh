#!/usr/bin/env bash
# El foco vuelve a la ventana de origen al cerrar Canela, y ahí se pega, aunque haya una ventana
# «siempre encima» (un video flotante). Usa Muffin en Xvfb: Openbox no elige igual (ADR-029).
#   scripts/return-test.sh [ruta-al-binario]
set -uo pipefail
cd "$(dirname "$0")/.."
command -v muffin >/dev/null || { echo "Foco al cerrar: sin muffin, se omite"; exit 0; }
BIN="$(realpath "${1:-target/release/canela}")"
if [ -z "${CANELA_RETURN_INNER:-}" ]; then
  DISP=":$(( 80 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 +extension GLX >/dev/null 2>&1 & XPID=$!
  sleep 1
  CANELA_RETURN_INNER=1 DISPLAY="$DISP" timeout 90 dbus-run-session \
    --config-file="$PWD/scripts/e2e/session-bus.conf" -- "$0" "$BIN" 2>/dev/null
  code=$?; kill "$XPID" 2>/dev/null; exit $code
fi
echo "Foco al cerrar, con una ventana siempre encima (Muffin)"
SB="$(mktemp -d /tmp/canela-return.XXXXXX)"
export HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config" XDG_RUNTIME_DIR="$SB/run"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile CANBERRA_DRIVER=null LIBGL_ALWAYS_SOFTWARE=1 CANELA_DEBUG=1
mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
fails=0
check() { if [ "$2" = "$3" ]; then echo "  ✓ $1"; else echo "  ✗ $1 (esperado: [$3], obtenido: [$2])"; fails=$((fails + 1)); fi; }
win() { xdotool search --onlyvisible --name "^$1\$" | tail -1; }
muffin --x11 >/dev/null 2>&1 & sleep 5
"$BIN" >"$SB/log" 2>&1 & sleep 2
printf 'hola' | xclip -selection clipboard -i; sleep 0.6
python3 -c '
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
w = Gtk.Window(title="Flotante"); w.set_keep_above(True); w.stick(); w.add(Gtk.Entry()); w.show_all()
Gtk.main()' & FPID=$!
sleep 1.5
for how in Enter clic Esc; do
  zenity --entry --title=Destino --text=x >"$SB/out" & ZPID=$!
  sleep 1.5; xdotool windowactivate "$(win Destino)"; sleep 0.5; xdotool mousemove 800 200
  "$BIN" --clipboard; sleep 1
  eval "$(xdotool getwindowgeometry --shell "$(win Canela)")"
  case $how in
    Enter) xdotool key Return ;;
    clic) xdotool mousemove $((X + 200)) $((Y + 155)); sleep 0.3; xdotool click 1 ;;
    Esc) xdotool key Escape ;;
  esac
  sleep 0.8
  check "$how: el foco vuelve a la ventana de origen" "$(xdotool getactivewindow getwindowname)" "Destino"
  if [ $how != Esc ]; then
    xdotool windowactivate "$(win Destino)"; sleep 0.3; xdotool key Return; sleep 0.5
    check "$how: y pega ahí" "$(cat "$SB/out")" "hola"
  fi
  kill "$ZPID" 2>/dev/null; sleep 0.4
done
"$BIN" --quit; kill "$FPID" 2>/dev/null; rm -rf "$SB"
exit $((fails > 0))
