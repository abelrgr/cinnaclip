#!/usr/bin/env bash
# Task 1.6: log of a day of real use of the installed CinnaClip.
#   scripts/mem-log.sh [minutes=5]     records every N minutes in target/mem/real.csv (leave it running)
#   scripts/mem-log.sh --report        summarizes the log
# It only reads /proc and counts files: it doesn't open the history's content. The DB rows are
# counted with sqlite3 in read-only mode.
set -uo pipefail
cd "$(dirname "$0")/.."
OUT="$PWD/target/mem"; mkdir -p "$OUT"
CSV="$OUT/real.csv"
D="${XDG_DATA_HOME:-$HOME/.local/share}/cinnaclip"

if [ "${1:-}" = "--report" ]; then
  [ -s "$CSV" ] || { echo "No log yet ($CSV)"; exit 1; }
  awk -F, 'NR == 2 {t0 = $1; p0 = $4; a0 = $5}
    NR > 1 {n++; last = $0; if ($4 > maxp) maxp = $4; if ($3 > maxr) maxr = $3; t = $1; p = $4; a = $5; it = $6; im = $7; sz = $8; pid = $2; if (pid != pid0 && NR > 2) restarts++; pid0 = pid}
    END {
      printf "Samples: %d, over %.1f h (CinnaClip restarts: %d)\n", n, (t - t0) / 3600, restarts + 0
      printf "PSS (real cost): %.1f → %.1f MB, maximum %.1f MB\n", p0/1024, p/1024, maxp/1024
      printf "Own RAM:         %.1f → %.1f MB\n", a0/1024, a/1024
      printf "RSS (with shared): maximum %.1f MB\n", maxr/1024
      printf "History: %d items, %d images, images/ = %.1f MB\n", it, im, sz/1024
      print (maxp <= 80 * 1024 ? "OK: below 80 MB" : "CHECK: went over 80 MB") }' "$CSV"
  exit 0
fi

MIN="${1:-5}"
[ -s "$CSV" ] || echo "epoch,pid,rss_kb,pss_kb,anon_kb,items,images,images_kb" >"$CSV"
echo "Recording every $MIN min in $CSV (Ctrl+C to stop; summary: $0 --report)"
while true; do
  P=$(pgrep -x cinnaclip | head -1)
  if [ -n "$P" ] && [ -r "/proc/$P/smaps_rollup" ]; then
    read -r rss pss anon < <(awk '/^Rss:/ {r=$2} /^Pss:/ {p=$2} /^Anonymous:/ {a=$2} END {print r, p, a}' "/proc/$P/smaps_rollup")
    items=$(sqlite3 "file:$D/history.db?mode=ro" "select count(*) from items" 2>/dev/null || echo "")
    imgs=$(sqlite3 "file:$D/history.db?mode=ro" "select count(*) from items where kind='image'" 2>/dev/null || echo "")
    kb=$(du -sk "$D/images" 2>/dev/null | cut -f1)
    echo "$(date +%s),$P,$rss,$pss,$anon,$items,$imgs,${kb:-0}" >>"$CSV"
  fi
  sleep $((MIN * 60))
done
