#!/usr/bin/env bash
# Tarea 1.6: uso intensivo acelerado (días de uso en minutos), en Xvfb aislado.
#   scripts/soak-test.sh [rondas=30] [ruta-al-binario]
# Cada ronda: 20 textos y 2 imágenes nuevas copiadas, abrir/buscar/cerrar el portapapeles, menú de
# clic derecho, emoji y caracteres. Mide la RAM (VmRSS y RssAnon) y revisa images/: que no queden
# PNG huérfanos (sin fila en la BD) ni filas sin PNG. Con el historial por defecto (300) el límite
# se supera hacia la ronda 14, así que también se prueba el borrado de los más antiguos.
# Deja target/soak/mem.csv. Falla si la RAM anónima crece en la segunda mitad o hay huérfanos.
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CANELA_SOAK_INNER:-}" ]; then
  DISP=":$(( 40 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CANELA_SOAK_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

ROUNDS="${1:-30}"
BIN="$(realpath "${2:-target/release/canela}")"
OUT="$PWD/target/soak"; mkdir -p "$OUT"
SB="$(mktemp -d /tmp/canela-soak.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"
case "$BIN" in */debug/*) D="$XDG_DATA_HOME/canela-dev" ;; *) D="$XDG_DATA_HOME/canela" ;; esac
DB="$D/history.db"

openbox >/dev/null 2>&1 &
"$BIN" >"$OUT/daemon.log" 2>&1 &
PID=$!
for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done
sleep 0.5

mem() { awk '/^VmRSS/ {r=$2} /^RssAnon/ {a=$2} END {print r, a}' "/proc/$PID/status"; }
q() { sqlite3 "$DB" "$1"; }
copy() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.3; }

echo "ronda,items,imagenes_bd,pngs,huerfanos,faltantes,rss_kb,anon_kb" >"$OUT/mem.csv"
echo "Uso intensivo: $ROUNDS rondas"
for r in $(seq 1 "$ROUNDS"); do
  for i in $(seq 1 20); do copy "ronda $r, texto $i: $(head -c 24 /dev/urandom | base64)"; done
  for i in 1 2; do
    convert -size 640x400 "plasma:" -seed $((r * 10 + i)) "$SB/img.png" 2>/dev/null \
      || convert -size 640x400 "xc:rgb($((r * 7 % 255)),$((i * 90)),120)" "$SB/img.png"
    xclip -selection clipboard -t image/png -i "$SB/img.png"; sleep 0.7
  done
  xdotool mousemove 300 120
  "$BIN" --clipboard; sleep 0.5
  xdotool type --delay 5 "texto 1"; sleep 0.3; xdotool key Escape; sleep 0.2
  W=$(xdotool search --onlyvisible --name '^Canela$' | head -1)
  if [ -n "$W" ]; then  # clic derecho sobre la primera fila → menú → cerrar
    eval "$(xdotool getwindowgeometry --shell "$W")"
    xdotool mousemove $((X + 200)) $((Y + 155)) click 3; sleep 0.3; xdotool key Escape; sleep 0.2
  fi
  xdotool key Escape; sleep 0.2
  "$BIN" --emoji; sleep 0.4; xdotool type --delay 5 "cara"; sleep 0.3; xdotool key Escape Escape; sleep 0.2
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
  printf '  ronda %2d: %3d elementos, %2d imágenes (%2d PNG, %d huérfanos, %d faltantes), RAM %d MB (propia %d MB)\n' \
    "$r" "$items" "$imgs" "$pngs" "$orphans" "$missing" $((rss / 1024)) $((anon / 1024))
done

"$BIN" --quit; sleep 0.3
rm -rf "$SB"

# Veredicto: en la segunda mitad (historial ya lleno y estable) la RAM propia (anónima) no debe
# crecer más de 3 MB ni pasar de 80 MB, y no debe haber huérfanos ni faltantes. La RSS total se
# informa pero no se exige: en Xvfb casi nadie comparte las bibliotecas y las fuentes, así que
# las cuenta enteras (en una sesión real, el costo de Canela es su PSS: ver scripts/mem-log.sh).
awk -F, -v half=$((ROUNDS / 2)) 'NR > 1 {
    if ($1 == half) a0 = $8; last = $8; if ($7 > maxrss) maxrss = $7; if ($8 > maxanon) maxanon = $8; bad += $5 + $6 }
  END {
    grow = (last - a0) / 1024
    printf "\nRAM propia: %.1f MB en la ronda %d → %.1f MB al final (%+.1f MB); máxima %.1f MB (RSS máx. %.0f MB)\n", a0/1024, half, last/1024, grow, maxanon/1024, maxrss/1024
    ok = grow <= 3 && maxanon <= 80 * 1024 && bad == 0
    print (ok ? "USO INTENSIVO OK" : "USO INTENSIVO: revisar target/soak/mem.csv")
    exit !ok }' "$OUT/mem.csv"
