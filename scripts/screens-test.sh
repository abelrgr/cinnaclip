#!/usr/bin/env bash
# Task 1.4: does the window appear on the pointer's monitor and without being cut off? In your REAL session.
#   scripts/screens-test.sh
# Uses the DEV instance (the installed CinnaClip and your history are not touched). Moves the pointer to
# tricky points of each monitor (center, 4 corners, and outside every monitor if your layout leaves
# gaps), opens CinnaClip, measures its window and closes it. No clicks or keys. At the end it puts the
# pointer back where it was.
set -uo pipefail
cd "$(dirname "$0")/.."

BIN="$PWD/target/debug/cinnaclip"
OUT="$PWD/target/screens"; mkdir -p "$OUT"
for t in xdotool xrandr; do command -v "$t" >/dev/null || { echo "Missing '$t'"; exit 2; }; done
[ -n "${DISPLAY:-}" ] || { echo "No DISPLAY: run this in your graphical session"; exit 2; }
[ -x "$BIN" ] || cargo build -q || exit 2

eval "$(xdotool getmouselocation --shell)"; HOME_X=$X; HOME_Y=$Y
started=0
if ! pgrep -f "^$BIN\$" >/dev/null; then "$BIN" >"$OUT/dev.log" 2>&1 & started=1; sleep 1.5; fi
PID=$(pgrep -f "^$BIN\$" | head -1)
cleanup() { xdotool mousemove "$HOME_X" "$HOME_Y"; [ $started -eq 1 ] && "$BIN" --quit; }
trap cleanup EXIT

# Monitors: "name x y width height" (from xrandr --listmonitors).
mapfile -t MONS < <(xrandr --listmonitors | awk 'NR>1 {split($3,g,/[\/x+]/); print $4, g[5], g[6], g[1], g[3]}')
echo "Monitors:"; printf '  %s\n' "${MONS[@]}"

# Monitor that contains the point (or "-" if it falls in a gap).
monitor_of() { local m n x y w h
  for m in "${MONS[@]}"; do read -r n x y w h <<<"$m"
    if [ "$1" -ge "$x" ] && [ "$1" -lt $((x + w)) ] && [ "$2" -ge "$y" ] && [ "$2" -lt $((y + h)) ]; then echo "$n"; return; fi
  done; echo "-"; }
# Monitor that contains the whole window (or "-" if it is cut off or between two).
monitor_containing() { local m n x y w h # wx wy ww wh
  for m in "${MONS[@]}"; do read -r n x y w h <<<"$m"
    if [ "$1" -ge "$x" ] && [ "$2" -ge "$y" ] && [ $(($1 + $3)) -le $((x + w)) ] && [ $(($2 + $4)) -le $((y + h)) ]; then echo "$n"; return; fi
  done; echo "-"; }

POINTS=()
for m in "${MONS[@]}"; do read -r n x y w h <<<"$m"
  POINTS+=("$((x + w / 2)) $((y + h / 2))" "$x $y" "$((x + w - 1)) $y" "$x $((y + h - 1))" "$((x + w - 1)) $((y + h - 1))")
done
# Gaps: corners of the full screen that don't fall on any monitor.
read -r SW SH < <(xdpyinfo | awk '/dimensions/ {split($2,d,"x"); print d[1], d[2]}')
for p in "0 0" "$((SW - 1)) 0" "0 $((SH - 1))" "$((SW - 1)) $((SH - 1))"; do
  [ "$(monitor_of $p)" = "-" ] && POINTS+=("$p")
done

fails=0; n=0
printf '\n%-12s %-14s %-24s %s\n' "pointer" "its monitor" "window (x,y width×height)" "result"
for p in "${POINTS[@]}"; do read -r px py <<<"$p"
  xdotool mousemove "$px" "$py"; sleep 0.2
  # Muffin doesn't leave the pointer in the gaps between monitors: compare with where it really ended up.
  eval "$(xdotool getmouselocation --shell)"; [ "$X,$Y" != "$px,$py" ] && { px=$X; py=$Y; }
  "$BIN" --clipboard; sleep 0.5
  W=$(xdotool search --onlyvisible --pid "$PID" --name '^CinnaClip$' 2>/dev/null | head -1)
  pm=$(monitor_of "$px" "$py"); n=$((n + 1))
  if [ -z "$W" ]; then printf '%-12s %-14s %-24s ✗ did not open\n' "$px,$py" "$pm" "-"; fails=$((fails + 1)); continue; fi
  eval "$(xdotool getwindowgeometry --shell "$W")"
  wm=$(monitor_containing "$X" "$Y" "$WIDTH" "$HEIGHT")
  res="✓ on $wm"
  if [ "$wm" = "-" ]; then res="✗ cut off or between monitors"; fails=$((fails + 1))
  elif [ "$pm" != "-" ] && [ "$wm" != "$pm" ]; then res="✗ on $wm, not on the pointer's"; fails=$((fails + 1)); fi
  printf '%-12s %-14s %-24s %s\n' "$px,$py" "$pm" "$X,$Y ${WIDTH}×${HEIGHT}" "$res"
  "$BIN" --clipboard; sleep 0.3
done
echo
if [ $fails -eq 0 ]; then echo "MONITORS OK: $n openings, 0 failures"; else echo "MONITORS: $fails failure(s) in $n openings"; fi
exit $fails
