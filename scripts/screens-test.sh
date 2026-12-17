#!/usr/bin/env bash
# Tarea 1.4: ¿la ventana aparece en el monitor del puntero y sin cortarse? En tu sesión REAL.
#   scripts/screens-test.sh
# Usa la instancia DEV (no toca la Canela instalada ni tu historial). Mueve el puntero a puntos
# difíciles de cada monitor (centro, 4 esquinas, y fuera de todo monitor si tu disposición deja
# huecos), abre Canela, mide su ventana y la cierra. Sin clics ni teclas. Al final devuelve el
# puntero adonde estaba.
set -uo pipefail
cd "$(dirname "$0")/.."

BIN="$PWD/target/debug/canela"
OUT="$PWD/target/screens"; mkdir -p "$OUT"
for t in xdotool xrandr; do command -v "$t" >/dev/null || { echo "Falta '$t'"; exit 2; }; done
[ -n "${DISPLAY:-}" ] || { echo "Sin DISPLAY: esto se corre en tu sesión gráfica"; exit 2; }
[ -x "$BIN" ] || cargo build -q || exit 2

eval "$(xdotool getmouselocation --shell)"; HOME_X=$X; HOME_Y=$Y
started=0
if ! pgrep -f "^$BIN\$" >/dev/null; then "$BIN" >"$OUT/dev.log" 2>&1 & started=1; sleep 1.5; fi
PID=$(pgrep -f "^$BIN\$" | head -1)
cleanup() { xdotool mousemove "$HOME_X" "$HOME_Y"; [ $started -eq 1 ] && "$BIN" --quit; }
trap cleanup EXIT

# Monitores: "nombre x y ancho alto" (de xrandr --listmonitors).
mapfile -t MONS < <(xrandr --listmonitors | awk 'NR>1 {split($3,g,/[\/x+]/); print $4, g[5], g[6], g[1], g[3]}')
echo "Monitores:"; printf '  %s\n' "${MONS[@]}"

# Monitor que contiene el punto (o "-" si cae en un hueco).
monitor_of() { local m n x y w h
  for m in "${MONS[@]}"; do read -r n x y w h <<<"$m"
    if [ "$1" -ge "$x" ] && [ "$1" -lt $((x + w)) ] && [ "$2" -ge "$y" ] && [ "$2" -lt $((y + h)) ]; then echo "$n"; return; fi
  done; echo "-"; }
# Monitor que contiene la ventana completa (o "-" si queda cortada o entre dos).
monitor_containing() { local m n x y w h # wx wy ww wh
  for m in "${MONS[@]}"; do read -r n x y w h <<<"$m"
    if [ "$1" -ge "$x" ] && [ "$2" -ge "$y" ] && [ $(($1 + $3)) -le $((x + w)) ] && [ $(($2 + $4)) -le $((y + h)) ]; then echo "$n"; return; fi
  done; echo "-"; }

POINTS=()
for m in "${MONS[@]}"; do read -r n x y w h <<<"$m"
  POINTS+=("$((x + w / 2)) $((y + h / 2))" "$x $y" "$((x + w - 1)) $y" "$x $((y + h - 1))" "$((x + w - 1)) $((y + h - 1))")
done
# Huecos: esquinas de la pantalla completa que no caen en ningún monitor.
read -r SW SH < <(xdpyinfo | awk '/dimensions/ {split($2,d,"x"); print d[1], d[2]}')
for p in "0 0" "$((SW - 1)) 0" "0 $((SH - 1))" "$((SW - 1)) $((SH - 1))"; do
  [ "$(monitor_of $p)" = "-" ] && POINTS+=("$p")
done

fails=0; n=0
printf '\n%-12s %-14s %-24s %s\n' "puntero" "su monitor" "ventana (x,y ancho×alto)" "resultado"
for p in "${POINTS[@]}"; do read -r px py <<<"$p"
  xdotool mousemove "$px" "$py"; sleep 0.2
  # Muffin no deja el puntero en los huecos entre monitores: se compara con donde quedó de verdad.
  eval "$(xdotool getmouselocation --shell)"; [ "$X,$Y" != "$px,$py" ] && { px=$X; py=$Y; }
  "$BIN" --clipboard; sleep 0.5
  W=$(xdotool search --onlyvisible --pid "$PID" --name '^Canela$' 2>/dev/null | head -1)
  pm=$(monitor_of "$px" "$py"); n=$((n + 1))
  if [ -z "$W" ]; then printf '%-12s %-14s %-24s ✗ no se abrió\n' "$px,$py" "$pm" "-"; fails=$((fails + 1)); continue; fi
  eval "$(xdotool getwindowgeometry --shell "$W")"
  wm=$(monitor_containing "$X" "$Y" "$WIDTH" "$HEIGHT")
  res="✓ en $wm"
  if [ "$wm" = "-" ]; then res="✗ cortada o entre monitores"; fails=$((fails + 1))
  elif [ "$pm" != "-" ] && [ "$wm" != "$pm" ]; then res="✗ en $wm, no en el del puntero"; fails=$((fails + 1)); fi
  printf '%-12s %-14s %-24s %s\n' "$px,$py" "$pm" "$X,$Y ${WIDTH}×${HEIGHT}" "$res"
  "$BIN" --clipboard; sleep 0.3
done
echo
if [ $fails -eq 0 ]; then echo "MONITORES OK: $n aperturas, 0 fallos"; else echo "MONITORES: $fails fallo(s) en $n aperturas"; fi
exit $fails
