#!/usr/bin/env bash
# The focus goes back to the source window when CinnaClip closes, and the paste lands there, even with an
# "always on top" window (a floating video). Uses Muffin in Xvfb: Openbox doesn't choose the same way (ADR-029).
#   scripts/return-test.sh [path-to-binary]
set -uo pipefail
cd "$(dirname "$0")/.."
command -v muffin >/dev/null || { echo "Focus on close: no muffin, skipped"; exit 0; }
BIN="$(realpath "${1:-target/release/cinnaclip}")"
if [ -z "${CINNACLIP_RETURN_INNER:-}" ]; then
  DISP=":$(( 80 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 +extension GLX >/dev/null 2>&1 & XPID=$!
  sleep 1
  CINNACLIP_RETURN_INNER=1 DISPLAY="$DISP" timeout 90 dbus-run-session \
    --config-file="$PWD/scripts/e2e/session-bus.conf" -- "$0" "$BIN" 2>/dev/null
  code=$?; kill "$XPID" 2>/dev/null; exit $code
fi
echo "Focus on close, with an always-on-top window (Muffin)"
SB="$(mktemp -d /tmp/cinnaclip-return.XXXXXX)"
export HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config" XDG_RUNTIME_DIR="$SB/run"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile CANBERRA_DRIVER=null LIBGL_ALWAYS_SOFTWARE=1 CINNACLIP_DEBUG=1
mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
fails=0
check() { if [ "$2" = "$3" ]; then echo "  ✓ $1"; else echo "  ✗ $1 (expected: [$3], got: [$2])"; fails=$((fails + 1)); fi; }
win() { xdotool search --onlyvisible --name "^$1\$" | tail -1; }
muffin --x11 >"$SB/muffin.log" 2>&1 & MPID=$!
# Ready when it announces itself as the window manager (slow without a GPU).
wm() { xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | grep "window id" >/dev/null; }
for _ in $(seq 1 100); do wm && break; kill -0 "$MPID" 2>/dev/null || break; sleep 0.2; done
if ! wm; then
  echo "  ✗ Muffin did not start:"; tail -15 "$SB/muffin.log" | sed 's/^/      /'; exit 1
fi
sleep 1
"$BIN" >"$SB/log" 2>&1 & sleep 2
printf 'hello' | xclip -selection clipboard -i; sleep 0.6
python3 -c '
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
w = Gtk.Window(title="Floating"); w.set_keep_above(True); w.stick(); w.add(Gtk.Entry()); w.show_all()
Gtk.main()' & FPID=$!
sleep 1.5
for how in Enter click Esc; do
  scripts/e2e/entry.py Target >"$SB/out" & ZPID=$!
  for _ in $(seq 1 50); do [ -n "$(win Target)" ] && break; sleep 0.2; done; sleep 0.3
  xdotool windowactivate "$(win Target)"; sleep 0.5; xdotool mousemove 800 200
  "$BIN" --clipboard; sleep 1
  eval "$(xdotool getwindowgeometry --shell "$(win CinnaClip)")"
  case $how in
    Enter) xdotool key Return ;;
    click) xdotool mousemove $((X + 200)) $((Y + 155)); sleep 0.3; xdotool click 1 ;;
    Esc) xdotool key Escape ;;
  esac
  sleep 0.8
  check "$how: the focus goes back to the source window" "$(xdotool getactivewindow getwindowname)" "Target"
  if [ $how != Esc ]; then
    xdotool windowactivate "$(win Target)"; sleep 0.3; xdotool key Return; sleep 0.5
    check "$how: and pastes there" "$(cat "$SB/out")" "hello"
  fi
  kill "$ZPID" 2>/dev/null; sleep 0.4
done
"$BIN" --quit; kill "$FPID" 2>/dev/null; rm -rf "$SB"
exit $((fails > 0))
