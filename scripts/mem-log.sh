#!/usr/bin/env bash
# Tarea 1.6: registro de un día de uso real de la Canela instalada.
#   scripts/mem-log.sh [minutos=5]     anota cada N minutos en target/mem/real.csv (déjalo corriendo)
#   scripts/mem-log.sh --report        resume el registro
# Solo lee /proc y cuenta archivos: no abre el contenido del historial. Cuenta las filas de la BD
# con sqlite3 en modo solo lectura.
set -uo pipefail
cd "$(dirname "$0")/.."
OUT="$PWD/target/mem"; mkdir -p "$OUT"
CSV="$OUT/real.csv"
D="${XDG_DATA_HOME:-$HOME/.local/share}/canela"

if [ "${1:-}" = "--report" ]; then
  [ -s "$CSV" ] || { echo "No hay registro todavía ($CSV)"; exit 1; }
  awk -F, 'NR == 2 {t0 = $1; p0 = $4; a0 = $5}
    NR > 1 {n++; last = $0; if ($4 > maxp) maxp = $4; if ($3 > maxr) maxr = $3; t = $1; p = $4; a = $5; it = $6; im = $7; sz = $8; pid = $2; if (pid != pid0 && NR > 2) restarts++; pid0 = pid}
    END {
      printf "Muestras: %d, durante %.1f h (reinicios de Canela: %d)\n", n, (t - t0) / 3600, restarts + 0
      printf "PSS (costo real): %.1f → %.1f MB, máximo %.1f MB\n", p0/1024, p/1024, maxp/1024
      printf "RAM propia:       %.1f → %.1f MB\n", a0/1024, a/1024
      printf "RSS (con compartidas): máximo %.1f MB\n", maxr/1024
      printf "Historial: %d elementos, %d imágenes, images/ = %.1f MB\n", it, im, sz/1024
      print (maxp <= 80 * 1024 ? "OK: por debajo de 80 MB" : "REVISAR: pasó de 80 MB") }' "$CSV"
  exit 0
fi

MIN="${1:-5}"
[ -s "$CSV" ] || echo "epoch,pid,rss_kb,pss_kb,anon_kb,items,imagenes,images_kb" >"$CSV"
echo "Registrando cada $MIN min en $CSV (Ctrl+C para parar; resumen: $0 --report)"
while true; do
  P=$(pgrep -x canela | head -1)
  if [ -n "$P" ] && [ -r "/proc/$P/smaps_rollup" ]; then
    read -r rss pss anon < <(awk '/^Rss:/ {r=$2} /^Pss:/ {p=$2} /^Anonymous:/ {a=$2} END {print r, p, a}' "/proc/$P/smaps_rollup")
    items=$(sqlite3 "file:$D/history.db?mode=ro" "select count(*) from items" 2>/dev/null || echo "")
    imgs=$(sqlite3 "file:$D/history.db?mode=ro" "select count(*) from items where kind='image'" 2>/dev/null || echo "")
    kb=$(du -sk "$D/images" 2>/dev/null | cut -f1)
    echo "$(date +%s),$P,$rss,$pss,$anon,$items,$imgs,${kb:-0}" >>"$CSV"
  fi
  sleep $((MIN * 60))
done
