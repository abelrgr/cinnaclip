#!/usr/bin/env bash
# Tarea 1.1: ¿la ventana recibe el foco al abrirse, en el escritorio REAL (Muffin)?
#   scripts/focus-test.sh [veces=20] [clase ...]       (por defecto: nemo gnome-terminal code xed firefox libreoffice)
# Usa la instancia DEV (target/debug/canela, io.github.canela.Canela.Devel): no toca la Canela instalada,
# ni tu historial, ni tus atajos. NO envía teclas: solo activa ventanas y lee propiedades X.
# Por cada app abierta: activa su ventana, abre Canela, comprueba ventana activa + foco de teclado +
# que no quede "pidiendo atención" (la notificación "está lista" de Muffin), y la vuelve a cerrar.
set -uo pipefail
cd "$(dirname "$0")/.."

N="${1:-20}"; shift || true
CLASSES=("$@"); [ ${#CLASSES[@]} -gt 0 ] || CLASSES=(nemo gnome-terminal code xed firefox libreoffice)
BIN="$PWD/target/debug/canela"
OUT="$PWD/target/focus"; mkdir -p "$OUT"

for t in xdotool xprop; do command -v "$t" >/dev/null || { echo "Falta '$t' (make setup)"; exit 2; }; done
[ -n "${DISPLAY:-}" ] || { echo "Sin DISPLAY: esto se corre en tu sesión gráfica"; exit 2; }
[ -x "$BIN" ] || cargo build -q || exit 2

# Instancia dev: reutilizar si ya corre, si no arrancarla.
started=0
if ! pgrep -f "^$BIN\$" >/dev/null; then
  "$BIN" >"$OUT/dev.log" 2>&1 &
  started=1
  sleep 1.5
fi
PID=$(pgrep -f "^$BIN\$" | head -1)

canela_win() { xdotool search --onlyvisible --pid "$PID" --name '^Canela$' 2>/dev/null | head -1; }
# Ventana "normal" visible de una clase (descarta el escritorio de Nemo y otras de tipo DESKTOP/DOCK).
app_win() {
  for w in $(xdotool search --onlyvisible --class "$1" 2>/dev/null); do
    xprop -id "$w" _NET_WM_WINDOW_TYPE 2>/dev/null | grep -q 'NORMAL' && { echo "$w"; return; }
  done
}
demands_attention() { xprop -id "$1" _NET_WM_STATE 2>/dev/null | grep -q DEMANDS_ATTENTION; }

total=0; fails=0
for cls in "${CLASSES[@]}"; do
  W=$(app_win "$cls")
  if [ -z "$W" ]; then echo "$cls: no hay ventana abierta, se omite"; continue; fi
  ok=0; f=0; why=""
  for _ in $(seq 1 "$N"); do
    xdotool windowactivate --sync "$W" 2>/dev/null; sleep 0.3
    "$BIN" --clipboard; sleep 0.4
    C=$(canela_win)
    A=$(xdotool getactivewindow 2>/dev/null)
    F=$(xdotool getwindowfocus 2>/dev/null)
    if [ -n "$C" ] && [ "$A" = "$C" ] && [ "$F" = "$C" ] && ! demands_attention "$C"; then
      ok=$((ok + 1))
    else
      f=$((f + 1))
      why="canela=${C:-oculta} activa=$A foco=$F atención=$( [ -n "$C" ] && demands_attention "$C" && echo sí || echo no)"
    fi
    [ -n "$(canela_win)" ] && "$BIN" --clipboard   # cerrar (toggle)
    sleep 0.3
  done
  total=$((total + N)); fails=$((fails + f))
  printf '%-16s %2d/%d con foco%s\n' "$cls" "$ok" "$N" "${why:+  · último fallo: $why}"
done

[ $started -eq 1 ] && "$BIN" --quit
echo
[ $total -gt 0 ] || { echo "No había ninguna de esas apps abierta."; exit 2; }
if [ $fails -eq 0 ]; then echo "FOCO OK: $total aperturas, 0 fallos"; else echo "FOCO: $fails fallo(s) en $total aperturas"; fi
exit $fails
