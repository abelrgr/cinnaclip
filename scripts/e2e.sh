#!/usr/bin/env bash
# Prueba de punta a punta en un X11 virtual (Xvfb), sin tocar tu sesión real ni tu historial.
#   scripts/e2e.sh [ruta-al-binario]      (por defecto target/release/canela)
# Deja capturas en target/e2e/*.png. Sale con código ≠ 0 si algo falla.
# Requiere: xvfb openbox xdotool xclip imagemagick zenity dbus-x11 sqlite3 (make setup)
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CANELA_E2E_INNER:-}" ]; then
  for t in Xvfb openbox xdotool xclip import zenity dbus-run-session sqlite3 python3; do
    command -v "$t" >/dev/null || { echo "Falta '$t'. Ejecuta: make setup"; exit 2; }
  done
  DISP=":$(( 90 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CANELA_E2E_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2> >(grep -v "fd limit" >&2)
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/canela}")"
OUT="$PWD/target/e2e"
SANDBOX="$(mktemp -d /tmp/canela-e2e.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile  # sin bus de accesibilidad (el bus de prueba no activa servicios)
export HOME="$SANDBOX" XDG_DATA_HOME="$SANDBOX/data" XDG_CONFIG_HOME="$SANDBOX/config"
# Directorio de ejecución propio: ahí van los archivos temporales de las acciones ({file}).
export XDG_RUNTIME_DIR="$SANDBOX/run"
export CANBERRA_DRIVER=null  # los sonidos de prueba (6.6) nunca llegan a los altavoces
# Idioma "auto" → español, aunque la sesión esté en inglés: los checks buscan textos en español.
export LANGUAGE=es
mkdir -p "$OUT" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
case "$BIN" in
  */debug/*) DB="$XDG_DATA_HOME/canela-dev/history.db"; CFG="$XDG_CONFIG_HOME/canela-dev/config.toml" ;;
  *) DB="$XDG_DATA_HOME/canela/history.db"; CFG="$XDG_CONFIG_HOME/canela/config.toml" ;;
esac

fails=0
ok()   { echo "  ✓ $1"; }
fail() { echo "  ✗ $1"; fails=$((fails + 1)); }
check() { if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (esperado: [$3], obtenido: [$2])"; fi; }
shot() { import -window root -crop 470x560+250+150 +repage "$OUT/$1.png"; }
copy() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.4; }
clip() { xclip -selection clipboard -o 2>/dev/null; }

openbox >/dev/null 2>&1 &
# Bus de accesibilidad propio (AT-SPI), para abrir junto al cursor de texto (6.3).
ATSPI=/usr/libexec/at-spi-bus-launcher
[ -x "$ATSPI" ] && { "$ATSPI" --launch-immediately >/dev/null 2>&1 & sleep 0.8; }
# "Panel" falso (StatusNotifierWatcher) para el icono de la Fase 4: tiene que estar antes que Canela.
SNI="$SANDBOX/sni-items"
scripts/e2e/sni.py watcher "$SNI" >/dev/null 2>&1 &
sleep 0.5
# Icono propio (7.3), donde lo deja install.sh.
mkdir -p "$XDG_DATA_HOME/icons"; cp -r packaging/icons/hicolor "$XDG_DATA_HOME/icons/"
CANELA_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
# Esperar a que la instancia termine de arrancar (crea la BD en el arranque).
t0=$(date +%s%N)
for _ in $(seq 1 300); do [ -f "$DB" ] && break; sleep 0.1; done
[ -f "$DB" ] || { echo "La instancia no arrancó en 30 s; ver $OUT/daemon.log"; exit 3; }
echo "Instancia lista en $(( ($(date +%s%N) - t0) / 1000000 )) ms"
sleep 0.5

# ---- Atajos de Cinnamon (Fase 2), en GSettings de prueba: GSETTINGS_BACKEND=keyfile en el HOME
# temporal, nunca el dconf real. Se omite si el sistema no tiene los esquemas de Cinnamon.
KB=org.cinnamon.desktop.keybindings
# (sin grep -q: con pipefail, cortar la tubería mataría a gsettings con SIGPIPE y contaría como fallo)
if gsettings list-schemas 2>/dev/null | grep -x "$KB" >/dev/null; then
  echo "Atajos (GSettings de prueba)"
  entry() { echo "$KB.custom-keybinding:/org/cinnamon/desktop/keybindings/custom-keybindings/$1/"; }
  ids() { gsettings get "$KB" custom-list | sed "s/^@as //; s/[][',]//g"; }
  ours() { local n=0 id; for id in $(ids); do gsettings get "$(entry "$id")" command | grep canela >/dev/null && n=$((n + 1)); done; echo $n; }
  case "$BIN" in
    */debug/*) check "primer arranque en dev no registra atajos" "$(ours)" "0" ;;
    *) check "primer arranque registra los 4 atajos" "$(ours)" "4"
       check "portapapeles en Super+V" "$(for id in $(ids); do gsettings get "$(entry "$id")" command | grep -- '--clipboard' >/dev/null && gsettings get "$(entry "$id")" binding; done)" "['<Super>v']" ;;
  esac
  # Un atajo ajeno que ocupa Super+Ctrl+C (el del mapa de caracteres).
  gsettings set "$(entry custom9)" name "Notas"
  gsettings set "$(entry custom9)" command "xed"
  gsettings set "$(entry custom9)" binding "['<Super><Control>c']"
  gsettings set "$KB" custom-list "[$(for id in $(ids); do printf "'%s', " "$id"; done)'custom9']"
  out=$("$BIN" --setup-shortcuts /opt/canela/canela)
  check "no pisa un atajo ajeno y avisa" "$(grep -c 'NO registrado' <<<"$out")" "1"
  check "registra los otros 3" "$(ours)" "3"
  "$BIN" --setup-shortcuts /opt/canela/canela >/dev/null
  check "volver a registrar no duplica" "$(ours)" "3"
  check "el ajeno sigue intacto" "$(gsettings get "$(entry custom9)" command)" "'xed'"
  "$BIN" --remove-shortcuts >/dev/null
  check "--remove-shortcuts deja solo el ajeno" "$(ids | xargs)" "custom9"
  # Conflicto con un atajo del propio Cinnamon: "mostrar escritorio" en Super+V.
  gsettings set "$KB.wm" show-desktop "['<Super>v']"
  out=$("$BIN" --setup-shortcuts /opt/canela/canela)
  check "no pisa un atajo de Cinnamon y avisa" "$(grep -c 'NO registrado, ya lo usa «show-desktop»' <<<"$out")" "1"
  gsettings reset "$KB.wm" show-desktop; "$BIN" --remove-shortcuts >/dev/null
else
  echo "Atajos: sin esquemas de Cinnamon, se omite"
fi

echo "Historial"
copy "Texto normal con acentos: café, ñandú."
copy "https://github.com/supSugam/glyphous"
copy "#ff7800"
copy $'fn main() {\n    let x = 5;\n    println!("{}", x);\n}'
printf 'file:///etc/hostname\n' | xclip -selection clipboard -t text/uri-list -i; sleep 0.4
convert -size 120x80 gradient:'#e01b24-#3584e4' "$SANDBOX/g.png" && xclip -selection clipboard -t image/png -i "$SANDBOX/g.png"; sleep 0.6
kinds=$(sqlite3 "$DB" "select group_concat(kind, ',') from (select kind from items order by created)")
check "tipos detectados" "$kinds" "text,link,color,code,file,image"

xdotool mousemove 300 200
"$BIN" --clipboard; sleep 0.7; shot 01-portapapeles
# Filtro con el ratón: el tercer botón es «Código»; Enter copia lo único que queda en la lista.
eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^Canela$' | head -1)")"
xdotool mousemove $((X + 135)) $((Y + 108)) click 1; sleep 0.5; shot 01b-filtro
xdotool key Return; sleep 0.5
check "clic en el filtro «Código»" "$(clip | head -1)" "$(sqlite3 "$DB" "select content from items where kind='code' limit 1" | head -1)"
# El filtro se conserva al reabrir: volver a «Todo» para el resto de la prueba.
"$BIN" --clipboard; sleep 0.6
eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^Canela$' | head -1)")"
xdotool mousemove $((X + 30)) $((Y + 108)) click 1; sleep 0.4
xdotool type --delay 20 "glyph"; sleep 0.5; shot 02-busqueda
xdotool key Return; sleep 0.5
check "Enter copia el resultado" "$(clip)" "https://github.com/supSugam/glyphous"
"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "glphus"; sleep 0.5; xdotool key Return; sleep 0.5
check "búsqueda difusa: «glphus» encuentra «glyphous» (6.5)" "$(clip)" "https://github.com/supSugam/glyphous"
sed -i 's/^search_mode = .*/search_mode = "words"/' "$CFG"; sleep 1.2
copy "marca"
"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "glphus"; sleep 0.5; xdotool key Return; sleep 0.5
check "search_mode = words: «glphus» ya no encuentra nada" "$(clip)" "marca"
xdotool key Escape Escape; sleep 0.3
"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "glyph"; sleep 0.5; xdotool key Return; sleep 0.5
check "y «glyph» sí (la palabra tal cual)" "$(clip)" "https://github.com/supSugam/glyphous"
sed -i 's/^search_mode = .*/search_mode = "fuzzy"/' "$CFG"; sleep 1.2

"$BIN" --clipboard; sleep 0.6
xdotool key Down ctrl+s; sleep 0.3
check "Ctrl+S fija" "$(sqlite3 "$DB" "select count(*) from items where pinned=1")" "1"
PIN=$(sqlite3 "$DB" "select content from items where pinned=1"); LAST=$(sqlite3 "$DB" "select content from items where pinned=0 order by created desc limit 1")
xdotool key Escape; sleep 0.3; "$BIN" --clipboard; sleep 0.6; shot 03b-fijado-primero
xdotool key ctrl+1 Return; sleep 0.5
check "el fijado va primero en la lista" "$(clip)" "$PIN"
"$BIN" --clipboard; sleep 0.6; xdotool key Return; sleep 0.5
check "y Enter al abrir sigue pegando lo último copiado" "$(clip)" "$LAST"
"$BIN" --clipboard; sleep 0.6; xdotool key ctrl+1; sleep 0.2
xdotool key ctrl+grave; sleep 0.3
check "Ctrl+\` etiqueta" "$(sqlite3 "$DB" "select count(*) from items where tag is not null")" "1"
shot 03-fijar-etiquetar
xdotool key Escape; sleep 0.3

"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "hostname"; sleep 0.5; xdotool key shift+Return; sleep 0.8
check "Shift+Enter pega un archivo como su ruta (6.2)" "$(clip)" "/etc/hostname"
check "y la ruta no entra al historial como texto nuevo" "$(sqlite3 "$DB" "select count(*) from items where content = '/etc/hostname'")" "0"

# Vista previa grande (6.4): Espacio mantenido. Ctrl+Tab ×5 = solo imágenes (todos, texto,
# código, enlace, color, imagen); luego ×2 para volver a "todos".
"$BIN" --clipboard; sleep 0.6
xdotool key ctrl+Tab ctrl+Tab ctrl+Tab ctrl+Tab ctrl+Tab; sleep 0.4
xdotool keydown space; sleep 0.6; shot 09-vista-previa-imagen
check "Espacio mantenido: vista previa de la imagen (6.4)" "$(grep -c 'vista previa: image' "$OUT/daemon.log")" "1"
xdotool keyup space; sleep 0.3
check "al soltar Espacio se oculta" "$(grep -c 'vista previa: oculta' "$OUT/daemon.log")" "1"
xdotool key ctrl+Tab ctrl+Tab; sleep 0.3
xdotool keydown space; sleep 0.6; shot 10-vista-previa-texto; xdotool keyup space; sleep 0.3
check "y de un texto" "$(grep -cE 'vista previa: (text|code|link|color|file)' "$OUT/daemon.log")" "1"
xdotool key Escape; sleep 0.3

echo "Emoji"
"$BIN" --emoji; sleep 0.7; shot 04-emoji
xdotool type --delay 20 "taco"; sleep 0.5; xdotool key Return; sleep 0.5
check "busca 'taco' y copia" "$(clip)" "🌮"
check "el emoji no entra al historial" "$(sqlite3 "$DB" "select count(*) from items where content='🌮'")" "0"
"$BIN" --emoji; sleep 0.6
xdotool type --delay 20 "corazon"; sleep 0.5; xdotool key Return; sleep 0.5
check "ranking: «corazon» → ❤️ primero (6.8)" "$(clip)" "❤️"
"$BIN" --emoji; sleep 0.6
xdotool type --delay 20 "taco"; sleep 0.5; xdotool key Down; sleep 0.2; xdotool key ctrl+s; sleep 0.3
check "Ctrl+S marca el emoji como favorito (6.7)" "$(sqlite3 "$DB" "select group_concat(value) from favorites where kind = 'emoji'")" "🌮"
xdotool key ctrl+s; sleep 0.3
check "Ctrl+S otra vez lo quita" "$(sqlite3 "$DB" "select count(*) from favorites")" "0"
xdotool key ctrl+s; sleep 0.2; xdotool key Escape Escape; sleep 0.3

echo "Caracteres"
"$BIN" --chars; sleep 0.7; shot 05-caracteres
xdotool type --delay 20 "u+2192"; sleep 0.5; xdotool key ctrl+Return; sleep 0.5
check "Ctrl+Enter copia el código" "$(clip)" "U+2192"
# Abrir la lista de bloques no debe cerrar la ventana (la lista toma el teclado: pérdida de foco).
"$BIN" --chars; sleep 0.7
CW=$(xdotool search --onlyvisible --name '^Canela$' | head -1)
eval "$(xdotool getwindowgeometry --shell "$CW")"
xdotool mousemove $((X + 100)) $((Y + 112)) click 1; sleep 0.8; shot 05b-bloques
check "clic en la lista de bloques: la ventana sigue abierta" "$(xdotool search --onlyvisible --name '^Canela$' | grep -c "^$CW$")" "1"
xdotool key Down Return; sleep 0.5; shot 05c-bloque-elegido
check "elegir un bloque con el teclado" "$(grep -c 'caracteres: bloque 3' "$OUT/daemon.log")" "1"
check "y al cerrar la lista también" "$(xdotool search --onlyvisible --name '^Canela$' | grep -c "^$CW$")" "1"
xdotool key Escape; sleep 0.3
# Fila fija con los últimos 5 caracteres usados: Ctrl+1 es el último (→, de U+2192).
"$BIN" --chars; sleep 0.7; xdotool key ctrl+1; sleep 0.5
check "Ctrl+1 copia el último carácter usado" "$(clip)" "→"

echo "Pegado automático"
copy "pegado ok"
zenity --entry --title=Destino --text=Destino >"$SANDBOX/zenity.out" 2>/dev/null &
sleep 1.5
"$BIN" --clipboard; sleep 0.6; xdotool key Return; sleep 0.8
xdotool key Return; sleep 0.5
check "pega en la ventana anterior" "$(cat "$SANDBOX/zenity.out")" "pegado ok"
# Terminal con Shift+Insert: zenity hace de "terminal" (sus entradas GTK pegan con Shift+Insert).
cp "$CFG" "$SANDBOX/config.bak"
sed -i '/^terminal_classes = \[/,/^\]/c terminal_classes = ["zenity"]' "$CFG"
sed -i 's/^terminal_paste = .*/terminal_paste = "shift+insert"/' "$CFG"; sleep 1.2
copy "pegado con shift insert"
zenity --entry --title=Terminal --text=Terminal >"$SANDBOX/zenity.out" 2>/dev/null &
sleep 1.5
"$BIN" --clipboard; sleep 0.6; xdotool key Return; sleep 0.8
xdotool key Return; sleep 0.5
check "terminal_paste = shift+insert: pega en una «terminal»" "$(cat "$SANDBOX/zenity.out")" "pegado con shift insert"
check "y llena también la selección primaria" "$(xclip -selection primary -o 2>/dev/null)" "pegado con shift insert"
check "con las teclas Shift+Insert" "$(grep -c 'terminal=true (shift+insert)' "$OUT/daemon.log")" "1"
cp "$SANDBOX/config.bak" "$CFG"; sleep 1.2

echo "Conservar lo copiado al cerrar la app (6.1)"
# xclip en primer plano (-quiet): su PID es exacto y se puede cerrar como si fuera la app de origen.
printf '%s' "conservar al cerrar" | xclip -selection clipboard -quiet -i >/dev/null 2>&1 & XC=$!
sleep 0.6; kill "$XC"; sleep 1
check "al cerrarse la app de origen, lo copiado sigue disponible" "$(clip)" "conservar al cerrar"
sed -i 's/^keep_clipboard = .*/keep_clipboard = false/' "$CFG"; sleep 1.2
printf '%s' "no conservar" | xclip -selection clipboard -quiet -i >/dev/null 2>&1 & XC=$!
sleep 0.6; kill "$XC"; sleep 1
check "con keep_clipboard = false no se restaura" "$(clip)" ""
sed -i 's/^keep_clipboard = .*/keep_clipboard = true/' "$CFG"; sleep 1.2

echo "Incógnito"
"$BIN" --incognito; sleep 0.3
copy "secreto incógnito"
check "no guarda en incógnito" "$(sqlite3 "$DB" "select count(*) from items where content like 'secreto%'")" "0"
"$BIN" --incognito; sleep 0.3

echo "Gestores de contraseñas"
# Como KeePassXC: el texto lleva la pista x-kde-passwordManagerHint y no debe guardarse.
scripts/e2e/copy-secret.py "clave-ultrasecreta-123" & s1=$!; sleep 1
check "no guarda lo marcado como secreto" "$(sqlite3 "$DB" "select count(*) from items where content='clave-ultrasecreta-123'")" "0"
# Control: lo mismo sin la pista sí se guarda (si no, la prueba de arriba no probaría nada).
scripts/e2e/copy-secret.py "control-sin-pista" --no-hint & s2=$!; sleep 1
check "sin la pista sí se guarda" "$(sqlite3 "$DB" "select count(*) from items where content='control-sin-pista'")" "1"
copy "fin de secretos"; wait "$s1" "$s2" 2>/dev/null  # al perder el portapapeles terminan

echo "Icono del panel (Fase 4)"
sni() { scripts/e2e/sni.py "$1" "$SNI" "${@:2}" 2>/dev/null; }
check "el icono se registra en el panel" "$([ -s "$SNI" ] && echo sí)" "sí"
check "icono normal" "$(sni prop IconName)" "io.github.canela.Canela-symbolic"
check "menú completo" "$(sni menu | grep -cE '^(\[x\] )?(Portapapeles|Emoji|Caracteres|Modo incógnito|Limpiar|Preferencias|Salir)')" "7"
sni activate; sleep 0.7
check "clic en el icono abre el portapapeles" "$([ -n "$(xdotool search --onlyvisible --name '^Canela$' | head -1)" ] && echo sí)" "sí"
"$BIN" --clipboard; sleep 0.3
sni click "Modo incógnito"; sleep 0.5
check "incógnito desde el menú: cambia el icono" "$(sni prop IconName)" "view-conceal-symbolic"
check "y marca la casilla" "$(sni menu | grep -c '^\[x\] Modo incógnito')" "1"
copy "copiado en incógnito por el panel"
check "y no guarda" "$(sqlite3 "$DB" "select count(*) from items where content like 'copiado en incógnito%'")" "0"
sni click "Modo incógnito"; sleep 0.5
check "incógnito desactivado desde el menú" "$(sni prop IconName)" "io.github.canela.Canela-symbolic"
sed -i 's/^show_tray_icon = .*/show_tray_icon = false/' "$CFG"; sleep 1.5
check "show_tray_icon = false quita el icono (en caliente)" "$(sni prop IconName || echo quitado)" "quitado"
sed -i 's/^show_tray_icon = .*/show_tray_icon = true/' "$CFG"; sleep 1.5
check "show_tray_icon = true lo vuelve a poner" "$(sni prop IconName)" "io.github.canela.Canela-symbolic"

echo "Configuración en vivo (Fase 3)"
cp "$CFG" "$SANDBOX/config.bak"
for i in $(seq 1 15); do copy "relleno $i"; done
# sed -i reemplaza el archivo (como muchos editores): la recarga debe verlo igual.
sed -i 's/^max_history = .*/max_history = 10/' "$CFG"; sleep 1.2
check "recarga en caliente: max_history = 10 recorta el historial" \
  "$(sqlite3 "$DB" "select count(*) from items where pinned = 0 and tag is null")" "10"
# Reescritura en el mismo archivo (como un editor que guarda en el sitio).
new=$(sed 's/^excluded_apps = .*/excluded_apps = ["zenity"]/' "$CFG"); printf '%s\n' "$new" >"$CFG"; sleep 1.2
zenity --entry --title=Excluida --text=Excluida >/dev/null 2>&1 & ZPID=$!
sleep 1.5
copy "copiado con zenity activa"
check "no guarda lo copiado desde una app excluida" "$(sqlite3 "$DB" "select count(*) from items where content = 'copiado con zenity activa'")" "0"
kill "$ZPID" 2>/dev/null; sleep 0.5
copy "copiado sin zenity"
check "sí guarda lo copiado desde otra app" "$(sqlite3 "$DB" "select count(*) from items where content = 'copiado sin zenity'")" "1"
sed -i 's/^sounds = .*/sounds = true/' "$CFG"; sleep 1.2
copy "suena al copiar algo nuevo"; copy "suena al copiar algo nuevo"
check "sonido al guardar algo nuevo, una sola vez (6.6)" "$(grep -c 'sonido: message (ok)' "$OUT/daemon.log")" "1"
sed -i 's/^sounds = .*/sounds = false/' "$CFG"; sleep 1.2
sed -i 's/^show_tab_labels = .*/show_tab_labels = false/' "$CFG"; sleep 1.2
check "show_tab_labels = false: pestañas solo con icono (en caliente)" "$(grep -c 'pestañas: solo iconos' "$OUT/daemon.log")" "1"
sed -i 's/^show_tab_labels = .*/show_tab_labels = true/' "$CFG"; sleep 1.2
printf 'max_history = "muchos"\n' >"$CFG"; sleep 1.2
copy "tras config rota"
check "config con error: se conserva la anterior" \
  "$(grep -q 'se conserva la configuración actual' "$OUT/daemon.log" && sqlite3 "$DB" "select count(*) from items where content = 'tras config rota'")" "1"
cp "$SANDBOX/config.bak" "$CFG"; sleep 1.2

echo "Acciones personalizadas (Fase 5)"
cp "$CFG" "$SANDBOX/config.bak"
JSONCMD=$(grep -A3 'name = "Formatear JSON"' "$SANDBOX/config.bak" >/dev/null && echo ok)
cat >"$CFG" <<TOML
[[actions]]
name = "Mayúsculas"
kinds = ["text"]
matches = "^hola"
command = ["tr", "a-z", "A-Z"]
stdin = true
output = "copy"
default = true

[[actions]]
name = "Guardar en archivo"
kinds = ["text"]
matches = "^guardar"
command = ["cp", "{file}", "$SANDBOX/accion.txt"]
default = true

[[actions]]
name = "Tal cual"
kinds = ["text"]
matches = "^inj"
command = ["printf", "%s", "{text}"]
output = "copy"
default = true

[[actions]]
name = "Formatear JSON"
kinds = ["text", "code"]
matches = '^\s*[\[{]'
command = ["python3", "-c", "import json,sys; print(json.dumps(json.load(sys.stdin), indent=2, ensure_ascii=False))"]
stdin = true
output = "paste"
default = true
TOML
sleep 1.2
ctrl_enter() { copy "$1"; "$BIN" --clipboard; sleep 0.6; xdotool key ctrl+Return; sleep 1.2; }
ctrl_enter "hola mundo"
check "Ctrl+Enter: acción con stdin y salida copiada" "$(clip)" "HOLA MUNDO"
ctrl_enter "adiós"
check "si no cumple 'matches', usa la del tipo (copiar)" "$(clip)" "adiós"
ctrl_enter "guardar esto en un archivo"
check "{file}: el texto llega al programa" "$(cat "$SANDBOX/accion.txt" 2>/dev/null)" "guardar esto en un archivo"
ctrl_enter "inj \$(touch $SANDBOX/pwned); touch $SANDBOX/pwned2"
check "sin shell: el contenido llega tal cual" "$(clip)" "inj \$(touch $SANDBOX/pwned); touch $SANDBOX/pwned2"
check "y no ejecuta nada" "$(ls "$SANDBOX"/pwned* 2>/dev/null | wc -l)" "0"
ctrl_enter '{"nombre":"Canela","tipos":[1,2]}'
check "Formatear JSON (acción de ejemplo)" "$(clip | head -2 | tr -d '\n')" '{  "nombre": "Canela",'
check "la config por defecto trae las acciones de ejemplo" "$JSONCMD" "ok"
cp "$SANDBOX/config.bak" "$CFG"; sleep 1.2
# Menú del elemento con el teclado (Shift+F10): Copiar, Buscar en la web, Abrir en el editor,
# Formatear JSON… → tres veces Tab y Enter. (En la 0.1.0 el menú nunca se abría.)
copy '{"menu":true}'
"$BIN" --clipboard; sleep 0.6
xdotool key shift+F10; sleep 0.6; shot 08-menu-elemento
xdotool key Tab Tab Tab Return; sleep 1.5
check "menú del elemento (Shift+F10): «Formatear JSON» formatea" "$(clip | sed -n 2p)" '  "menu": true' 

echo "Junto al cursor de texto (6.3)"
if [ -x "$ATSPI" ]; then
  sed -i 's/^open_at = .*/open_at = "caret"/' "$CFG"; sleep 1.2
  # zenity con accesibilidad (sin NO_AT_BRIDGE), en un lugar conocido, con texto escrito.
  env -u NO_AT_BRIDGE zenity --entry --title=Cursor --text=Escribe >/dev/null 2>&1 & ZC=$!
  sleep 2; ZW=$(xdotool search --onlyvisible --name '^Cursor$' | head -1)
  xdotool windowmove "$ZW" 100 100; sleep 0.5; xdotool type --delay 20 "hola cursor"; sleep 0.3
  xdotool mousemove 1200 780; sleep 0.2
  "$BIN" --clipboard; sleep 0.8
  eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^Canela$' | head -1)")"
  check "se abre junto al cursor de texto, no junto al puntero" "$([ "$X" -lt 400 ] && [ "$Y" -lt 400 ] && echo sí || echo "no ($X,$Y)")" "sí"
  "$BIN" --clipboard; kill "$ZC" 2>/dev/null; sleep 0.5
  # Sin un control de texto enfocado con accesibilidad: junto al puntero, como siempre.
  xdotool mousemove 900 500; sleep 0.2
  "$BIN" --clipboard; sleep 0.8
  eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^Canela$' | head -1)")"
  check "sin cursor de texto accesible: junto al puntero" "$([ "$X" -gt 600 ] && echo sí || echo "no ($X,$Y)")" "sí"
  "$BIN" --clipboard; sed -i 's/^open_at = .*/open_at = "pointer"/' "$CFG"; sleep 1.2
else
  echo "  (sin at-spi-bus-launcher, se omite)"
fi

echo "Preferencias"
"$BIN" --preferences; sleep 1
PW=$(xdotool search --onlyvisible --name 'Preferencias de Canela' | head -1)
check "--preferences abre la ventana" "$([ -n "$PW" ] && echo sí)" "sí"
# Acciones editables: crear una con el teclado (foco en «Agregar acción»), usarla y borrarla.
n0=$(grep -c '^\[\[actions\]\]' "$CFG")
"$BIN" --preferences acciones; sleep 0.8; xdotool windowactivate --sync "$PW"; sleep 0.3
xdotool key Return; sleep 0.5; xdotool key Return; sleep 0.4
check "acción sin nombre: no se guarda" "$(grep -c 'acciones: no se guarda' "$OUT/daemon.log")" "1"
import -window "$PW" "$OUT/14-accion-error.png"
xdotool type --delay 20 "Signos"; xdotool key Tab; xdotool type --delay 20 "printf '%s !' {text}"; sleep 0.2
import -window "$PW" "$OUT/12-accion-formulario.png"
xdotool key Return; sleep 1
import -window "$PW" "$OUT/13-acciones.png"
check "acción nueva desde Preferencias: está en config.toml" "$(grep -c '^\[\[actions\]\]' "$CFG")" "$((n0 + 1))"
check "con las comillas separadas en argumentos" \
  "$(python3 -c 'import sys,tomllib; a=tomllib.load(open(sys.argv[1],"rb"))["actions"][-1]; print(a["name"], a["kinds"], a["command"])' "$CFG")" \
  "Signos ['text'] ['printf', '%s !', '{text}']"
# El foco queda en su botón Editar: abrir y guardar sin tocar nada no cambia el archivo.
sum0=$(md5sum <"$CFG"); xdotool key Return; sleep 0.5; xdotool key Return; sleep 0.8
check "editar y guardar sin cambios la deja igual" "$(md5sum <"$CFG")" "$sum0"
xdotool key Tab; sleep 0.2; xdotool key Return; sleep 0.3; xdotool key Return; sleep 0.8
check "borrarla (dos pulsaciones)" "$(grep -c '^\[\[actions\]\]' "$CFG") $(grep -c Signos "$CFG")" "$n0 0"
"$BIN" --preferences acerca; sleep 0.8; import -window "$PW" "$OUT/11-acerca-de.png"
check "--preferences acerca: página «Acerca de»" "$(grep -c 'preferencias: página acerca' "$OUT/daemon.log")" "1"
if [ -n "$PW" ] && [ -n "${KB:-}" ] && gsettings list-schemas 2>/dev/null | grep -x "$KB" >/dev/null && [[ "$BIN" != */debug/* ]]; then
  "$BIN" --setup-shortcuts "$BIN" >/dev/null
  clip_binding() { for id in $(ids); do gsettings get "$(entry "$id")" command | grep -- '--clipboard' >/dev/null && gsettings get "$(entry "$id")" binding; done; }
  # Abrir en la página de atajos: el foco queda en el primer botón (portapapeles).
  "$BIN" --preferences atajos; sleep 0.8
  xdotool windowactivate --sync "$PW"; sleep 0.3
  import -window "$PW" "$OUT/06-preferencias-atajos.png"
  xdotool key Return; sleep 0.3; xdotool key super+alt+v; sleep 1
  check "atajo cambiado desde preferencias (GSettings)" "$(clip_binding)" "['<Alt><Super>v']"
  check "y guardado en config.toml" "$(grep -cE -- '^"?--clipboard"? = "<Alt><Super>v"' "$CFG")" "1"
  xdotool key Return; sleep 0.3; xdotool key ctrl+super+v; sleep 1
  check "no acepta un atajo que ya usa otro (emoji)" "$(clip_binding)" "['<Alt><Super>v']"
  import -window "$PW" "$OUT/07-preferencias-conflicto.png"
  "$BIN" --remove-shortcuts >/dev/null
fi
[ -n "$PW" ] && { xdotool windowactivate --sync "$PW"; xdotool key alt+F4; sleep 0.5; }
check "la ventana de preferencias se cierra" "$(xdotool search --onlyvisible --name 'Preferencias de Canela' | head -1)" ""

echo "Idioma"
# language = "en" y --restart: la instancia nueva (el panel muestra su menú) está en inglés.
sed -i 's/^language = .*/language = "en"/' "$CFG"; sleep 1.2
OLD=$(pgrep -f "^$BIN\$" | head -1)
"$BIN" --restart; sleep 3
check "--restart: la instancia anterior se cerró" "$(kill -0 "$OLD" 2>/dev/null && echo viva || echo cerrada)" "cerrada"
check "language = en: menú del panel en inglés" "$(sni menu | grep -cE '^(\[x\] )?(Clipboard|Emoji|Characters|Incognito mode|Clear|Preferences|Quit)')" "7"
check "y la ayuda también" "$("$BIN" --help | head -1)" "Canela — clipboard, emoji and characters for Cinnamon"
sed -i 's/^language = .*/language = "es"/' "$CFG"; sleep 1.2
"$BIN" --restart; sleep 3
check "language = es: de vuelta en español" "$(sni menu | grep -c '^Portapapeles$')" "1"

echo "Limpiar"
"$BIN" --clear; sleep 0.3
check "--clear conserva el fijado+etiquetado" "$(sqlite3 "$DB" "select count(*) from items")" "1"

"$BIN" --quit; sleep 0.3
rm -rf "$SANDBOX"
echo
if [ $fails -eq 0 ]; then echo "E2E OK — capturas en target/e2e/"; else echo "E2E: $fails fallo(s) — ver target/e2e/"; fi
exit $fails
