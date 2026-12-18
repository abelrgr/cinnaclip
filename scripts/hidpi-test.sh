#!/usr/bin/env bash
# Task 1.4: CinnaClip at 2× scaling (GDK_SCALE=2), in an isolated Xvfb. Checks the physical size of the
# window and leaves screenshots to review the thumbnail and the emoji and character grids by eye:
#   target/hidpi/{clipboard,emoji,characters}.png
#   scripts/hidpi-test.sh [path-to-binary]
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CINNACLIP_HIDPI_INNER:-}" ]; then
  DISP=":$(( 60 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 2560x1600x24 -dpi 192 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CINNACLIP_HIDPI_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/cinnaclip}")"
OUT="$PWD/target/hidpi"; mkdir -p "$OUT"
SB="$(mktemp -d /tmp/cinnaclip-hidpi.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile GDK_SCALE=2 HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/cinnaclip-dev/history.db" ;; *) DB="$XDG_DATA_HOME/cinnaclip/history.db" ;; esac

fails=0
check() { if [ "$2" = "$3" ]; then echo "  ✓ $1"; else echo "  ✗ $1 (expected: [$3], got: [$2])"; fails=$((fails + 1)); fi; }

openbox >/dev/null 2>&1 &
CINNACLIP_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
# "command []" is logged when the startup ends; the DB exists before that (slow machines).
for _ in $(seq 1 600); do grep -qF 'command []' "$OUT/daemon.log" && break; sleep 0.1; done
sleep 0.5

# An image with fine detail (to see whether the thumbnail is blurry), a color and text.
convert -size 400x200 pattern:checkerboard -fill '#e01b24' -draw 'circle 200,100 200,20' \
  -fill black -pointsize 40 -annotate +130+115 'CinnaClip' "$SB/detail.png"
printf '%s' "#3584e4" | xclip -selection clipboard -i; sleep 0.4
printf '%s' "Test text with accents: ñandú" | xclip -selection clipboard -i; sleep 0.4
xclip -selection clipboard -t image/png -i "$SB/detail.png"; sleep 0.8

echo "2× scale (GDK_SCALE=2)"
xdotool mousemove 400 300
"$BIN" --clipboard; sleep 0.8
W=$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)
eval "$(xdotool getwindowgeometry --shell "$W")"
# 440×540 logical = at least 880×1080 physical (GTK may widen it if the content needs it).
check "physical height 2×540" "$HEIGHT" "1080"
check "physical width ≥ 2×440 and within the screen" "$([ "$WIDTH" -ge 880 ] && [ $((X + WIDTH)) -le 2560 ] && echo yes || echo "no (${WIDTH} at x=$X)")" "yes"
import -window "$W" "$OUT/clipboard.png"
"$BIN" --emoji; sleep 0.8; import -window "$W" "$OUT/emoji.png"
"$BIN" --chars; sleep 0.8; import -window "$W" "$OUT/characters.png"
"$BIN" --quit; sleep 0.3
rm -rf "$SB"
echo "Screenshots in $OUT/"
exit $fails
