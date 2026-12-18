#!/usr/bin/env bash
# Task 1.1: does the window get the focus when it opens, on the REAL desktop (Muffin)?
#   scripts/focus-test.sh [times=20] [class ...]       (default: nemo gnome-terminal code xed firefox libreoffice)
# Uses the DEV instance (target/debug/cinnaclip, io.github.abelrgr.CinnaClip.Devel): the installed CinnaClip, your
# history and your shortcuts are not touched. It sends NO keys: it only activates windows and reads X properties.
# For each open app: activates its window, opens CinnaClip, checks active window + keyboard focus +
# that it isn't left "demanding attention" (Muffin's "is ready" notification), and closes it again.
set -uo pipefail
cd "$(dirname "$0")/.."

N="${1:-20}"; shift || true
CLASSES=("$@"); [ ${#CLASSES[@]} -gt 0 ] || CLASSES=(nemo gnome-terminal code xed firefox libreoffice)
BIN="$PWD/target/debug/cinnaclip"
OUT="$PWD/target/focus"; mkdir -p "$OUT"

for t in xdotool xprop; do command -v "$t" >/dev/null || { echo "Missing '$t' (make setup)"; exit 2; }; done
[ -n "${DISPLAY:-}" ] || { echo "No DISPLAY: run this in your graphical session"; exit 2; }
[ -x "$BIN" ] || cargo build -q || exit 2

# Dev instance: reuse it if already running, otherwise start it.
started=0
if ! pgrep -f "^$BIN\$" >/dev/null; then
  "$BIN" >"$OUT/dev.log" 2>&1 &
  started=1
  sleep 1.5
fi
PID=$(pgrep -f "^$BIN\$" | head -1)

cinnaclip_win() { xdotool search --onlyvisible --pid "$PID" --name '^CinnaClip$' 2>/dev/null | head -1; }
# Visible "normal" window of a class (skips Nemo's desktop and others of type DESKTOP/DOCK).
app_win() {
  for w in $(xdotool search --onlyvisible --class "$1" 2>/dev/null); do
    xprop -id "$w" _NET_WM_WINDOW_TYPE 2>/dev/null | grep -q 'NORMAL' && { echo "$w"; return; }
  done
}
demands_attention() { xprop -id "$1" _NET_WM_STATE 2>/dev/null | grep -q DEMANDS_ATTENTION; }

total=0; fails=0
for cls in "${CLASSES[@]}"; do
  W=$(app_win "$cls")
  if [ -z "$W" ]; then echo "$cls: no open window, skipped"; continue; fi
  ok=0; f=0; why=""
  for _ in $(seq 1 "$N"); do
    xdotool windowactivate --sync "$W" 2>/dev/null; sleep 0.3
    "$BIN" --clipboard; sleep 0.4
    C=$(cinnaclip_win)
    A=$(xdotool getactivewindow 2>/dev/null)
    F=$(xdotool getwindowfocus 2>/dev/null)
    if [ -n "$C" ] && [ "$A" = "$C" ] && [ "$F" = "$C" ] && ! demands_attention "$C"; then
      ok=$((ok + 1))
    else
      f=$((f + 1))
      why="cinnaclip=${C:-hidden} active=$A focus=$F attention=$( [ -n "$C" ] && demands_attention "$C" && echo yes || echo no)"
    fi
    [ -n "$(cinnaclip_win)" ] && "$BIN" --clipboard   # close (toggle)
    sleep 0.3
  done
  total=$((total + N)); fails=$((fails + f))
  printf '%-16s %2d/%d with focus%s\n' "$cls" "$ok" "$N" "${why:+  · last failure: $why}"
done

[ $started -eq 1 ] && "$BIN" --quit
echo
[ $total -gt 0 ] || { echo "None of those apps was open."; exit 2; }
if [ $fails -eq 0 ]; then echo "FOCUS OK: $total openings, 0 failures"; else echo "FOCUS: $fails failure(s) in $total openings"; fi
exit $fails
