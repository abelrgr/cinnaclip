#!/usr/bin/env bash
# Tarea 1.3: ¿Canela guarda bien lo que copian las apps reales? En Xvfb + Openbox con bus propio.
#   scripts/capture-test.sh [ruta-al-binario] [caso ...]
#   casos: gnome-screenshot firefox-img nemo onlyoffice (por defecto, los disponibles)
# Flameshot NO se prueba aquí: es instancia única por usuario (memoria compartida y socket en /tmp),
# así que la orden podría llegar al Flameshot de tu sesión. Se prueba a mano.
# HOME y perfiles temporales, sin red; no toca tu sesión ni tu historial. Comprueba en la BD de
# prueba qué tipo de elemento se guardó. Deja la tabla en target/capture/resultados.md.
# KeePassXC (no guardar contraseñas) está en make e2e (scripts/e2e/copy-secret.py) y a mano.
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CANELA_CAPTURE_INNER:-}" ]; then
  for t in Xvfb openbox xdotool xclip convert sqlite3 dbus-run-session; do
    command -v "$t" >/dev/null || { echo "Falta '$t'. Ejecuta: make setup"; exit 2; }
  done
  DISP=":$(( 70 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CANELA_CAPTURE_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/canela}")"; shift || true
OUT="$PWD/target/capture"; mkdir -p "$OUT"; rm -f "$OUT"/*.png
SB="$(mktemp -d /tmp/canela-capture.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile LANG=C.UTF-8 HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config" XDG_CACHE_HOME="$SB/cache"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/canela-dev/history.db" ;; *) DB="$XDG_DATA_HOME/canela/history.db" ;; esac

CASES=("$@")
if [ ${#CASES[@]} -eq 0 ]; then
  command -v gnome-screenshot >/dev/null && CASES+=(gnome-screenshot)
  command -v firefox >/dev/null && CASES+=(firefox-img)
  command -v nemo >/dev/null && CASES+=(nemo)
  flatpak info org.onlyoffice.desktopeditors >/dev/null 2>&1 && CASES+=(onlyoffice)
fi

openbox >/dev/null 2>&1 &
# Gestor del portapapeles de Cinnamon (dueño de CLIPBOARD_MANAGER): guarda lo que copian las apps
# que terminan enseguida (gnome-screenshot). Sin él, en Xvfb esa imagen se pierde.
if [ -x /usr/bin/csd-clipboard ]; then /usr/bin/csd-clipboard >"$OUT/csd-clipboard.log" 2>&1 & sleep 1; fi
CANELA_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done
[ -f "$DB" ] || { echo "Canela no arrancó; ver $OUT/daemon.log"; exit 3; }
sleep 0.5

RESULTS="$OUT/resultados.md"
printf '| Origen | Esperado | Resultado | Detalle |\n|---|---|---|---|\n' >"$RESULTS"
fails=0
record() { # origen esperado ok|fail detalle
  local mark="✓"; [ "$3" = ok ] || { mark="✗"; fails=$((fails + 1)); }
  printf '  %s %-17s %-7s %s\n' "$mark" "$1" "$2" "$4"
  printf '| %s | %s | %s | %s |\n' "$1" "$2" "$mark" "$4" >>"$RESULTS"
}
q() { sqlite3 "$DB" "$1"; }
count() { q "select count(*) from items"; }
# Tras copiar: ¿entró un elemento nuevo del tipo esperado? (espera hasta 10 s)
expect_new() { # origen tipo antes [condición sql extra]
  local n="" last=""
  for _ in $(seq 1 50); do
    n=$(count); [ "$n" -gt "$3" ] && break; sleep 0.2
  done
  last=$(q "select kind || ' · ' || substr(content, 1, 60) from items order by created desc limit 1")
  local kind=${last%% · *}
  if [ "$n" -le "$3" ]; then record "$1" "$2" fail "no se guardó nada (último: [$last])"; return; fi
  if [ "$kind" != "$2" ]; then record "$1" "$2" fail "se guardó como [$last]"; return; fi
  if [ -n "${4:-}" ] && [ "$(q "select count(*) from items where $4")" = 0 ]; then
    record "$1" "$2" fail "contenido inesperado: [$last]"; return; fi
  if [ "$2" = image ]; then
    local f; f=$(q "select content from items where kind='image' order by created desc limit 1")
    [ -s "$f" ] || { record "$1" "$2" fail "falta el PNG [$f]"; return; }
    last="image · $(identify -format '%wx%h' "$f" 2>/dev/null) PNG"
  fi
  record "$1" "$2" ok "$last"
}
wait_win() { # patrón-de-clase segundos
  local w=""
  for _ in $(seq 1 $(( $2 * 5 ))); do
    w=$(xdotool search --onlyvisible --class "$1" 2>/dev/null | tail -1)
    [ -n "$w" ] && break; sleep 0.2
  done
  [ -n "$w" ] && xdotool windowactivate --sync "$w" 2>/dev/null
  echo "$w"
}

# Un fondo con contenido para que las capturas no sean una imagen vacía.
xsetroot -solid '#3584e4' 2>/dev/null

test_gnome_screenshot() {
  local before; before=$(count)
  gnome-screenshot -c >"$OUT/gnome-screenshot.log" 2>&1 &
  local pid=$!
  expect_new "gnome-screenshot" image "$before"
  kill "$pid" 2>/dev/null
}

# Firefox: clic derecho sobre una imagen → "Copy Image" (tecla de acceso "y" en inglés).
test_firefox_img() {
  convert -size 200x120 "gradient:#e01b24-#3584e4" "$SB/foto.png"
  printf '<!doctype html><meta charset="utf-8"><title>IMG</title><body style="margin:0"><img src="foto.png" width="200" height="120">' >"$SB/img.html"
  local p="$SB/ff"; mkdir -p "$p"
  cat >"$p/user.js" <<'JS'
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
user_pref("app.update.disabledForTesting", true);
user_pref("intl.locale.requested", "en-US");
user_pref("network.proxy.type", 1);
user_pref("network.proxy.http", "127.0.0.1"); user_pref("network.proxy.http_port", 9);
user_pref("network.proxy.ssl", "127.0.0.1"); user_pref("network.proxy.ssl_port", 9);
JS
  firefox --no-remote --new-instance --profile "$p" "file://$SB/img.html" >/dev/null 2>&1 &
  local w; w=$(wait_win firefox 60)
  [ -n "$w" ] || { record "firefox: copiar imagen" image fail "no abrió"; return; }
  for _ in $(seq 1 50); do xdotool getwindowname "$w" | grep -q '^IMG' && break; sleep 0.2; done
  sleep 2; xdotool windowactivate --sync "$w"
  # Posición de la imagen: esquina superior izquierda del contenido de la página.
  local geo; geo=$(xdotool getwindowgeometry --shell "$w"); eval "$geo"
  local before; before=$(count)
  xdotool mousemove $((X + 100)) $((Y + 160)) click 3; sleep 1
  import -window root "$OUT/firefox-menu.png" 2>/dev/null
  xdotool key y
  expect_new "firefox: copiar imagen" image "$before"
  xdotool key Escape; xdotool windowclose "$w" 2>/dev/null; pkill -f "$SB/ff" 2>/dev/null; sleep 1
}

# Nemo: seleccionar dos archivos (uno con espacio y tilde) y Ctrl+C.
test_nemo() {
  local d="$SB/carpeta"; mkdir -p "$d"
  echo uno >"$d/informe año.txt"; echo dos >"$d/notas.md"
  nemo --no-desktop "$d" >/dev/null 2>&1 &
  local w; w=$(wait_win nemo 30)
  [ -n "$w" ] || { record "nemo: copiar archivos" file fail "no abrió"; return; }
  sleep 2; xdotool windowactivate --sync "$w"; sleep 0.3
  local before; before=$(count)
  xdotool key ctrl+a; sleep 0.3; xdotool key ctrl+c
  expect_new "nemo: copiar archivos" file "$before" "content like '%informe%' and content like '%notas.md%'"
  import -window root "$OUT/nemo.png" 2>/dev/null
  local n; n=$(q "select content from items where kind='file' order by created desc limit 1" | wc -l)
  [ "$n" = 2 ] || record "nemo: copiar archivos" "2 URIs" fail "se guardaron $n"
  xdotool windowclose "$w" 2>/dev/null; pkill -f "nemo --no-desktop $d" 2>/dev/null
}

# OnlyOffice (en lugar de LibreOffice): texto con formato (negrita) → se guarda como texto.
kill_new_onlyoffice() {
  local inst
  for inst in $(flatpak ps --columns=instance,application 2>/dev/null | awk '$2 == "org.onlyoffice.desktopeditors" {print $1}'); do
    grep -qx "$inst" <<<"$1" || flatpak kill "$inst" 2>/dev/null
  done
}
test_onlyoffice() {
  local before_inst; before_inst=$(flatpak ps --columns=instance 2>/dev/null)
  flatpak run --unshare=network org.onlyoffice.desktopeditors --new:word >"$OUT/onlyoffice.log" 2>&1 &
  local w=""
  for _ in $(seq 1 300); do
    w=$(xdotool search --onlyvisible --name 'Document' 2>/dev/null | tail -1); [ -n "$w" ] && break; sleep 0.2
  done
  if [ -z "$w" ]; then record "onlyoffice: texto con formato" text fail "no abrió"; kill_new_onlyoffice "$before_inst"; return; fi
  sleep 6; xdotool windowactivate --sync "$w"; sleep 0.5
  xdotool key ctrl+b; xdotool type --delay 30 "Texto con formato canela"; xdotool key ctrl+b; sleep 0.5
  local before; before=$(count)
  xdotool key ctrl+a; sleep 0.3; xdotool key ctrl+c
  expect_new "onlyoffice: texto con formato" text "$before" "content like 'Texto con formato canela%'"
  local tg; tg=$(xclip -selection clipboard -t TARGETS -o 2>/dev/null | tr '\n' ' ')
  echo "targets OnlyOffice: $tg" >>"$OUT/onlyoffice.log"
  import -window root "$OUT/onlyoffice.png" 2>/dev/null
  kill_new_onlyoffice "$before_inst"; sleep 1
}

echo "Captura desde apps reales (Xvfb + Openbox)"
for c in "${CASES[@]}"; do
  case "$c" in
    gnome-screenshot) test_gnome_screenshot ;;
    firefox-img) test_firefox_img ;;
    nemo) test_nemo ;;
    onlyoffice) test_onlyoffice ;;
    *) echo "  ? caso desconocido: $c" ;;
  esac
done

"$BIN" --quit; sleep 0.3
rm -rf "$SB"
echo
if [ $fails -eq 0 ]; then echo "CAPTURA OK — tabla en $RESULTS"; else echo "CAPTURA: $fails fallo(s) — ver $RESULTS, $OUT/daemon.log y capturas"; fi
exit $fails
