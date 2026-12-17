#!/usr/bin/env bash
# Tarea 1.2: pegado automático en apps reales, en un X virtual (Xvfb + Openbox) con bus D-Bus propio.
#   scripts/paste-test.sh [ruta-al-binario] [app ...]
#   apps: xed gnome-terminal code firefox chrome nemo firefox-img chrome-img onlyoffice onlyoffice-img
#         (por defecto, las instaladas)
# No toca tu sesión, tu historial ni tus perfiles: HOME temporal, perfiles nuevos y sin red
# (proxy a 127.0.0.1:9). Lee el resultado real: archivo guardado, título de la página o lo que
# recibe la terminal. Deja la tabla en target/paste/resultados.md.
# Lo que depende de Muffin (que la app anterior recupere el foco a tiempo) se prueba a mano.
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CANELA_PASTE_INNER:-}" ]; then
  for t in Xvfb openbox xdotool xclip convert dbus-run-session; do
    command -v "$t" >/dev/null || { echo "Falta '$t'. Ejecuta: make setup"; exit 2; }
  done
  DISP=":$(( 80 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CANELA_PASTE_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/canela}")"; shift || true
OUT="$PWD/target/paste"; mkdir -p "$OUT"; rm -f "$OUT"/*.png
SB="$(mktemp -d /tmp/canela-paste.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config" XDG_CACHE_HOME="$SB/cache"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/canela-dev/history.db" ;; *) DB="$XDG_DATA_HOME/canela/history.db" ;; esac

APPS=("$@")
if [ ${#APPS[@]} -eq 0 ]; then
  command -v xed >/dev/null && APPS+=(xed)
  command -v gnome-terminal >/dev/null && APPS+=(gnome-terminal)
  command -v code >/dev/null && APPS+=(code)
  command -v firefox >/dev/null && APPS+=(firefox firefox-img)
  command -v google-chrome >/dev/null && APPS+=(chrome chrome-img)
  command -v nemo >/dev/null && APPS+=(nemo)
  flatpak info org.onlyoffice.desktopeditors >/dev/null 2>&1 && APPS+=(onlyoffice onlyoffice-img)
fi

openbox >/dev/null 2>&1 &
CANELA_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done
[ -f "$DB" ] || { echo "Canela no arrancó; ver $OUT/daemon.log"; exit 3; }
sleep 0.5

RESULTS="$OUT/resultados.md"
printf '| App | Prueba | Resultado | Detalle |\n|---|---|---|---|\n' >"$RESULTS"
fails=0
record() { # app prueba ok|fail detalle
  local mark="✓"; [ "$3" = ok ] || { mark="✗"; fails=$((fails + 1)); }
  printf '  %s %-15s %-8s %s\n' "$mark" "$1" "$2" "$4"
  printf '| %s | %s | %s | %s |\n' "$1" "$2" "$mark" "$4" >>"$RESULTS"
}

# Espera a que haya una ventana visible de esa clase y la activa. Devuelve su id.
wait_win() { # clase segundos
  local w=""
  for _ in $(seq 1 $(( $2 * 5 ))); do
    w=$(xdotool search --onlyvisible --class "$1" 2>/dev/null | tail -1)
    [ -n "$w" ] && break; sleep 0.2
  done
  [ -n "$w" ] && xdotool windowactivate --sync "$w" 2>/dev/null
  echo "$w"
}
copy_text() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.5; }
# Abre Canela, elige el primer elemento (el más reciente) con Enter y deja que pegue.
paste_latest() { "$BIN" --clipboard; sleep 0.7; xdotool key Return; sleep 1.2; }
close_win() { xdotool windowclose "$1" 2>/dev/null || xdotool windowkill "$1" 2>/dev/null; sleep 0.5; }

# Texto de prueba: acentos, ñ y emoji (UTF-8 de varios bytes), sin saltos de línea.
token() { printf 'canela-%s-ñandú-🌮' "$1"; }

test_editor() { # app clase comando...
  local app=$1 cls=$2; shift 2
  local f="$SB/$app.txt"; : >"$f"
  "$@" "$f" >/dev/null 2>&1 &
  local w; w=$(wait_win "$cls" 40)
  [ -n "$w" ] || { record "$app" texto fail "la app no abrió"; return; }
  sleep 2; xdotool windowactivate --sync "$w"; sleep 0.5
  # VS Code con perfil nuevo abre un modal de bienvenida: cerrarlo y volver al editor.
  if [ "$app" = code ]; then sleep 3; xdotool key Escape; sleep 0.5; xdotool key ctrl+1; sleep 0.5; fi
  local t; t=$(token "$app"); copy_text "$t"
  paste_latest
  import -window root "$OUT/$app.png" 2>/dev/null
  xdotool key ctrl+s; sleep 1.5
  local got; got=$(cat "$f")
  if [ "$got" = "$t" ]; then record "$app" texto ok ""; else record "$app" texto fail "archivo: [$got]"; fi
  close_win "$w"
}

test_terminal() {
  local f="$SB/term.out" t; t=$(token terminal)
  local n; n=$(printf '%s' "$t" | wc -c)
  /usr/libexec/gnome-terminal-server --app-id io.github.canela.PasteTest >/dev/null 2>&1 &
  sleep 1
  gnome-terminal --app-id io.github.canela.PasteTest -- bash -c "stty -icanon -echo; head -c $n > '$f'" >/dev/null 2>&1 &
  local w; w=$(wait_win gnome-terminal 20)
  [ -n "$w" ] || { record gnome-terminal texto fail "la terminal no abrió"; return; }
  sleep 1; copy_text "$t"
  paste_latest
  import -window root "$OUT/gnome-terminal.png" 2>/dev/null
  sleep 0.5
  local got; got=$(cat "$f" 2>/dev/null)
  if [ "$got" = "$t" ]; then record gnome-terminal texto ok "Ctrl+Shift+V"; else record gnome-terminal texto fail "recibido: [$got]"; fi
  close_win "$w"
}

# Página que pone en el título lo pegado (texto) o cuántas imágenes hay (imagen).
cat >"$SB/texto.html" <<'HTML'
<!doctype html><meta charset="utf-8"><title>LISTO</title>
<textarea id="t" autofocus style="width:90%;height:200px"></textarea>
<script>const t=document.getElementById('t');t.focus();t.addEventListener('input',()=>document.title='P:'+t.value);</script>
HTML
cat >"$SB/imagen.html" <<'HTML'
<!doctype html><meta charset="utf-8"><title>LISTO</title>
<div id="d" contenteditable="true" style="width:90%;height:300px;border:1px solid #888"></div>
<script>const d=document.getElementById('d');d.focus();
new MutationObserver(()=>document.title='IMG:'+d.querySelectorAll('img').length).observe(d,{childList:true,subtree:true});</script>
HTML

start_browser() { # firefox|chrome pagina
  if [ "$1" = firefox ]; then
    local p="$SB/ff-$2"; mkdir -p "$p"
    cat >"$p/user.js" <<'JS'
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
user_pref("app.update.disabledForTesting", true);
user_pref("network.proxy.type", 1);
user_pref("network.proxy.http", "127.0.0.1"); user_pref("network.proxy.http_port", 9);
user_pref("network.proxy.ssl", "127.0.0.1"); user_pref("network.proxy.ssl_port", 9);
JS
    firefox --no-remote --new-instance --profile "$p" "file://$SB/$2.html" >/dev/null 2>&1 &
  else
    google-chrome --user-data-dir="$SB/chrome-$2" --no-first-run --no-default-browser-check \
      --password-store=basic --disable-background-networking --disable-sync --disable-component-update \
      --proxy-server=127.0.0.1:9 --new-window "file://$SB/$2.html" >/dev/null 2>&1 &
  fi
}
browser_class() { [ "$1" = firefox ] && echo firefox || echo google-chrome; }
# Espera a que el título de la ventana empiece por $2 y lo devuelve.
title_of() { xdotool getwindowname "$1" 2>/dev/null; }

test_browser() { # firefox|chrome
  local b=$1 t; t=$(token "$b")
  start_browser "$b" texto
  local w; w=$(wait_win "$(browser_class "$b")" 60)
  [ -n "$w" ] || { record "$b" texto fail "no abrió"; return; }
  for _ in $(seq 1 50); do title_of "$w" | grep -q LISTO && break; sleep 0.2; done
  sleep 1.5; xdotool windowactivate --sync "$w"; sleep 0.5
  copy_text "$t"
  paste_latest
  import -window root "$OUT/$b.png" 2>/dev/null
  local title; title=$(title_of "$w")
  if [[ "$title" == "P:$t"* ]]; then record "$b" texto ok ""; else record "$b" texto fail "título: [$title]"; fi
  close_win "$w"; pkill -f "$SB/(ff|chrome)-texto" 2>/dev/null; sleep 1
}

test_browser_img() { # firefox|chrome
  local b=$1
  start_browser "$b" imagen
  local w; w=$(wait_win "$(browser_class "$b")" 60)
  [ -n "$w" ] || { record "$b" imagen fail "no abrió"; return; }
  for _ in $(seq 1 50); do title_of "$w" | grep -q LISTO && break; sleep 0.2; done
  sleep 1.5; xdotool windowactivate --sync "$w"; sleep 0.5
  convert -size 120x80 "gradient:#e01b24-#3584e4" "$SB/g-$b.png"
  xclip -selection clipboard -t image/png -i "$SB/g-$b.png"; sleep 0.8
  paste_latest
  import -window root "$OUT/$b-imagen.png" 2>/dev/null
  local title; title=$(title_of "$w")
  if [[ "$title" == IMG:1* ]]; then record "$b" imagen ok ""; else record "$b" imagen fail "título: [$title]"; fi
  close_win "$w"; pkill -f "$SB/(ff|chrome)-imagen" 2>/dev/null; sleep 1
}

test_nemo() {
  local src="$SB/origen/informe canela.txt" dst="$SB/destino"
  mkdir -p "$SB/origen" "$dst"; echo hola >"$src"
  printf 'file://%s\n' "$(python3 -c 'import sys,urllib.parse;print(urllib.parse.quote(sys.argv[1]))' "$src")" \
    | xclip -selection clipboard -t text/uri-list -i; sleep 0.6
  nemo --no-desktop "$dst" >/dev/null 2>&1 &
  local w; w=$(wait_win nemo 30)
  [ -n "$w" ] || { record nemo archivos fail "no abrió"; return; }
  sleep 2; xdotool windowactivate --sync "$w"; sleep 0.5
  paste_latest; sleep 1
  import -window root "$OUT/nemo.png" 2>/dev/null
  if [ -f "$dst/informe canela.txt" ]; then record nemo archivos ok "copia el archivo"; else
    record nemo archivos fail "destino: [$(ls "$dst")]"; fi
  close_win "$w"; pkill -f "nemo --no-desktop $dst" 2>/dev/null
}

# Cierra solo las instancias de OnlyOffice que no estaban en $1 (las tuyas no se tocan).
kill_new_flatpaks() {
  local inst
  for inst in $(flatpak ps --columns=instance,application 2>/dev/null | awk '$2 == "org.onlyoffice.desktopeditors" {print $1}'); do
    grep -qx "$inst" <<<"$1" || flatpak kill "$inst" 2>/dev/null
  done
}

# OnlyOffice (Flatpak), documento nuevo de texto, sin red. El resultado se lee copiando todo
# (Ctrl+A, Ctrl+C) dentro del X virtual y mirando el portapapeles.
test_onlyoffice() { # texto|imagen
  local kind=$1 name="onlyoffice"; [ "$kind" = imagen ] && name="onlyoffice-img"
  local before; before=$(flatpak ps --columns=instance 2>/dev/null)
  flatpak run --unshare=network org.onlyoffice.desktopeditors --new:word >"$OUT/$name.log" 2>&1 &
  local w=""
  for _ in $(seq 1 300); do
    w=$(xdotool search --onlyvisible --name 'Document' 2>/dev/null | tail -1)
    [ -n "$w" ] && break; sleep 0.2
  done
  if [ -z "$w" ]; then
    record onlyoffice "$kind" fail "no abrió"; import -window root "$OUT/$name.png" 2>/dev/null
    kill_new_flatpaks "$before"; return
  fi
  sleep 6; xdotool windowactivate --sync "$w"; sleep 0.5
  local t=""
  if [ "$kind" = texto ]; then
    t=$(token onlyoffice); copy_text "$t"
  else
    convert -size 120x80 "gradient:#e01b24-#3584e4" "$SB/g-oo.png"
    xclip -selection clipboard -t image/png -i "$SB/g-oo.png"; sleep 0.8
  fi
  paste_latest; sleep 1
  import -window root "$OUT/$name.png" 2>/dev/null
  xdotool key ctrl+a; sleep 0.3; xdotool key ctrl+c; sleep 1
  if [ "$kind" = texto ]; then
    local got; got=$(xclip -selection clipboard -o 2>/dev/null | tr -d '\r' | sed -e 's/[[:space:]]*$//')
    if [ "$got" = "$t" ]; then record onlyoffice texto ok "en lugar de LibreOffice"; else record onlyoffice texto fail "documento: [$got]"; fi
  else
    local tg html
    tg=$(xclip -selection clipboard -t TARGETS -o 2>/dev/null | tr '\n' ' ')
    html=$(xclip -selection clipboard -t text/html -o 2>/dev/null)
    if [[ "$tg" == *image/* ]] || [[ "$html" == *"<img"* ]]; then record onlyoffice imagen ok ""; else
      record onlyoffice imagen fail "portapapeles: [$tg]"; fi
  fi
  kill_new_flatpaks "$before"; sleep 1
}

echo "Pegado en apps reales (Xvfb + Openbox)"
for app in "${APPS[@]}"; do
  case "$app" in
    xed) test_editor xed xed xed ;;
    code) mkdir -p "$SB/code-data/User"
          cat >"$SB/code-data/User/settings.json" <<'JSON'
{ "telemetry.telemetryLevel": "off", "update.mode": "none", "workbench.startupEditor": "none",
  "security.workspace.trust.enabled": false, "http.proxy": "http://127.0.0.1:9",
  "extensions.autoCheckUpdates": false, "workbench.enableExperiments": false, "files.insertFinalNewline": false }
JSON
          test_editor code code code --proxy-server=127.0.0.1:9 --user-data-dir "$SB/code-data" --extensions-dir "$SB/code-ext" \
            --disable-extensions --disable-workspace-trust --new-window ;;
    gnome-terminal) test_terminal ;;
    firefox | chrome) test_browser "$app" ;;
    firefox-img) test_browser_img firefox ;;
    chrome-img) test_browser_img chrome ;;
    nemo) test_nemo ;;
    onlyoffice) test_onlyoffice texto ;;
    onlyoffice-img) test_onlyoffice imagen ;;
    *) echo "  ? app desconocida: $app" ;;
  esac
done

"$BIN" --quit; sleep 0.3
rm -rf "$SB"
echo
if [ $fails -eq 0 ]; then echo "PEGADO OK — tabla en $RESULTS"; else echo "PEGADO: $fails fallo(s) — ver $RESULTS y capturas en $OUT/"; fi
exit $fails
