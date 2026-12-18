#!/usr/bin/env bash
# Task 1.6: accelerated heavy use (days of use in minutes), in an isolated Xvfb.
#   scripts/soak-test.sh [rounds=30] [path-to-binary]
# Each round: 20 new texts and 2 new images copied, open/search/close the clipboard, right-click
# menu, emoji and characters. Measures the RAM (VmRSS and RssAnon) and checks images/: no orphan
# PNGs (without a row in the DB) and no rows without a PNG. With the default history (300) the limit
# is exceeded around round 14, so the deletion of the oldest items is tested too.
# Leaves target/soak/mem.csv. Fails if the anonymous RAM grows in the second half or there are orphans.
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CINNACLIP_SOAK_INNER:-}" ]; then
  DISP=":$(( 40 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CINNACLIP_SOAK_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

ROUNDS="${1:-30}"
BIN="$(realpath "${2:-target/release/cinnaclip}")"
OUT="$PWD/target/soak"; mkdir -p "$OUT"
SB="$(mktemp -d /tmp/cinnaclip-soak.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"
case "$BIN" in */debug/*) D="$XDG_DATA_HOME/cinnaclip-dev" ;; *) D="$XDG_DATA_HOME/cinnaclip" ;; esac
DB="$D/history.db"

openbox >/dev/null 2>&1 &
"$BIN" >"$OUT/daemon.log" 2>&1 &
PID=$!
for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done
sleep 0.5

mem() { awk '/^VmRSS/ {r=$2} /^RssAnon/ {a=$2} END {print r, a}' "/proc/$PID/status"; }
q() { sqlite3 "$DB" "$1"; }
copy() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.3; }

echo "round,items,images_db,pngs,orphans,missing,rss_kb,anon_kb" >"$OUT/mem.csv"
echo "Heavy use: $ROUNDS rounds"
for r in $(seq 1 "$ROUNDS"); do
  for i in $(seq 1 20); do copy "round $r, text $i: $(head -c 24 /dev/urandom | base64)"; done
  for i in 1 2; do
    convert -size 640x400 "plasma:" -seed $((r * 10 + i)) "$SB/img.png" 2>/dev/null \
      || convert -size 640x400 "xc:rgb($((r * 7 % 255)),$((i * 90)),120)" "$SB/img.png"
    xclip -selection clipboard -t image/png -i "$SB/img.png"; sleep 0.7
  done
  xdotool mousemove 300 120
  "$BIN" --clipboard; sleep 0.5
  xdotool type --delay 5 "text 1"; sleep 0.3; xdotool key Escape; sleep 0.2
  W=$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)
  if [ -n "$W" ]; then  # right click on the first row → menu → close
    eval "$(xdotool getwindowgeometry --shell "$W")"
    xdotool mousemove $((X + 200)) $((Y + 155)) click 3; sleep 0.3; xdotool key Escape; sleep 0.2
  fi
  xdotool key Escape; sleep 0.2
  "$BIN" --emoji; sleep 0.4; xdotool type --delay 5 "face"; sleep 0.3; xdotool key Escape Escape; sleep 0.2
  "$BIN" --chars; sleep 0.4; xdotool type --delay 5 "arrow"; sleep 0.3; xdotool key Escape Escape; sleep 0.2

  items=$(q "select count(*) from items")
  imgs=$(q "select count(*) from items where kind='image'")
  pngs=$(find "$D/images" -name '*.png' | wc -l)
  orphans=0
  for f in "$D"/images/*.png; do
    [ -e "$f" ] || continue
    [ "$(q "select count(*) from items where content='$f'")" = 0 ] && orphans=$((orphans + 1))
  done
  missing=0
  while IFS= read -r f; do [ -n "$f" ] && [ ! -e "$f" ] && missing=$((missing + 1)); done < <(q "select content from items where kind='image'")
  read -r rss anon < <(mem)
  echo "$r,$items,$imgs,$pngs,$orphans,$missing,$rss,$anon" >>"$OUT/mem.csv"
  printf '  round %2d: %3d items, %2d images (%2d PNG, %d orphans, %d missing), RAM %d MB (own %d MB)\n' \
    "$r" "$items" "$imgs" "$pngs" "$orphans" "$missing" $((rss / 1024)) $((anon / 1024))
done

"$BIN" --quit; sleep 0.3
rm -rf "$SB"

# Verdict: in the second half (history already full and stable) the own (anonymous) RAM must not
# grow more than 3 MB or exceed 80 MB, and there must be no orphans or missing files. The total RSS
# is reported but not enforced: in Xvfb almost nothing else shares the libraries and fonts, so
# they count in full (in a real session, CinnaClip's cost is its PSS: see scripts/mem-log.sh).
awk -F, -v half=$((ROUNDS / 2)) 'NR > 1 {
    if ($1 == half) a0 = $8; last = $8; if ($7 > maxrss) maxrss = $7; if ($8 > maxanon) maxanon = $8; bad += $5 + $6 }
  END {
    grow = (last - a0) / 1024
    printf "\nOwn RAM: %.1f MB in round %d → %.1f MB at the end (%+.1f MB); maximum %.1f MB (max RSS %.0f MB)\n", a0/1024, half, last/1024, grow, maxanon/1024, maxrss/1024
    ok = grow <= 3 && maxanon <= 80 * 1024 && bad == 0
    print (ok ? "SOAK OK" : "SOAK: check target/soak/mem.csv")
    exit !ok }' "$OUT/mem.csv"
