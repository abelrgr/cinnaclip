#!/usr/bin/env bash
# Task 1.5: CinnaClip with Mint's themes (light and dark), in an isolated Xvfb.
#   scripts/themes-test.sh [path-to-binary] [theme ...]
# For each theme: measures the contrast (scripts/themes/contrast.py; fails if anything misses WCAG AA)
# and leaves screenshots of the 3 tabs with tagged, pinned and selected rows:
#   target/themes/<theme>-{clipboard,emoji,characters}.png  and  target/themes/summary.png
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CINNACLIP_THEMES_INNER:-}" ]; then
  DISP=":$(( 50 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CINNACLIP_THEMES_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/cinnaclip}")"; shift || true
THEMES=("$@")
[ ${#THEMES[@]} -gt 0 ] || THEMES=(Mint-Y-Dark-Aqua Mint-Y-Dark Mint-Y Mint-X Mint-L-Dark Mint-L-Darker Adwaita-dark)
ICONS="${CINNACLIP_ICONS:-Mint-Y-Sand}"
OUT="$PWD/target/themes"; mkdir -p "$OUT"; rm -f "$OUT"/*.png
SB="$(mktemp -d /tmp/cinnaclip-themes.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME/gtk-3.0"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/cinnaclip-dev/history.db" ;; *) DB="$XDG_DATA_HOME/cinnaclip/history.db" ;; esac

openbox >/dev/null 2>&1 &
start() { CINNACLIP_DEBUG=1 "$BIN" >>"$OUT/daemon.log" 2>&1 & for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done; sleep 0.8; }

# Sample content (only once): 9 texts with the 9 tags, a pinned item, color, image, code.
start
copy() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.35; }
for i in 8 7 6 5 4 3 2 1 0; do copy "Item with tag $i: sample text"; done
copy $'fn main() {\n    println!("hello");\n}'
copy "#e66100"
copy "https://linuxmint.com"
convert -size 160x90 "gradient:#e01b24-#3584e4" "$SB/g.png"
xclip -selection clipboard -t image/png -i "$SB/g.png"; sleep 0.6
for i in 0 1 2 3 4 5 6 7 8; do
  sqlite3 "$DB" "update items set tag=$i where content='Item with tag $i: sample text'"
done
sqlite3 "$DB" "update items set pinned=1 where content='https://linuxmint.com'"
"$BIN" --quit; sleep 0.5

fails=0
for t in "${THEMES[@]}"; do
  [ -d "/usr/share/themes/$t" ] || { echo "  ? $t is not installed, skipped"; continue; }
  printf '[Settings]\ngtk-theme-name=%s\ngtk-icon-theme-name=%s\n' "$t" "$ICONS" >"$XDG_CONFIG_HOME/gtk-3.0/settings.ini"
  if python3 scripts/themes/contrast.py "$t" src/ui/mod.rs >"$OUT/$t-contrast.txt" 2>/dev/null; then
    echo "  ✓ $t: AA contrast"
  else
    echo "  ✗ $t: insufficient contrast"; grep '✗' "$OUT/$t-contrast.txt" | sed 's/^/      /'; fails=$((fails + 1))
  fi
  start
  xdotool mousemove 300 120
  "$BIN" --clipboard; sleep 0.8
  W=$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)
  xdotool key Down; sleep 0.3   # second row selected: both states are visible
  import -window "$W" "$OUT/$t-clipboard.png"
  "$BIN" --emoji; sleep 0.8; import -window "$W" "$OUT/$t-emoji.png"
  "$BIN" --chars; sleep 0.8; import -window "$W" "$OUT/$t-characters.png"
  "$BIN" --quit; sleep 0.5
done
# Summary: the clipboard tab in each theme, side by side.
montage "$OUT"/*-clipboard.png -tile x2 -geometry 330x+6+6 -title "CinnaClip by theme" "$OUT/summary.png" 2>/dev/null \
  || convert "$OUT"/*-clipboard.png -resize 330x +append "$OUT/summary.png"
rm -rf "$SB"
echo "Screenshots in $OUT/ (summary.png)"
exit $fails
