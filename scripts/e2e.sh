#!/usr/bin/env bash
# End-to-end test in a virtual X11 (Xvfb); your real session and history are never touched.
#   scripts/e2e.sh [path-to-binary]      (default: target/release/cinnaclip)
# Leaves screenshots in target/e2e/*.png. Exits with a code ≠ 0 if anything fails.
# Requires: xvfb openbox xdotool xclip imagemagick python3-gi dbus-x11 sqlite3 (make setup)
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CINNACLIP_E2E_INNER:-}" ]; then
  for t in Xvfb openbox xdotool xclip import dbus-run-session sqlite3 python3; do
    command -v "$t" >/dev/null || { echo "Missing '$t'. Run: make setup"; exit 2; }
  done
  DISP=":$(( 90 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CINNACLIP_E2E_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2> >(grep -v "fd limit" >&2)
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/cinnaclip}")"
OUT="$PWD/target/e2e"
SANDBOX="$(mktemp -d /tmp/cinnaclip-e2e.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile  # no accessibility bus (the test bus doesn't activate services)
export HOME="$SANDBOX" XDG_DATA_HOME="$SANDBOX/data" XDG_CONFIG_HOME="$SANDBOX/config"
# Own runtime directory: the actions' temporary files ({file}) go there.
export XDG_RUNTIME_DIR="$SANDBOX/run"
export CANBERRA_DRIVER=null  # the test sounds (6.6) never reach the speakers
# Language "auto" → English, whatever the session uses: the checks look for English texts.
export LANGUAGE=en XDG_CURRENT_DESKTOP=X-Cinnamon
mkdir -p "$OUT" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
case "$BIN" in
  */debug/*) DB="$XDG_DATA_HOME/cinnaclip-dev/history.db"; CFG="$XDG_CONFIG_HOME/cinnaclip-dev/config.toml" ;;
  *) DB="$XDG_DATA_HOME/cinnaclip/history.db"; CFG="$XDG_CONFIG_HOME/cinnaclip/config.toml" ;;
esac

# First emoji of the grid, from the corner of the window (right click in the emoji menu test).
EMOJI_X=40 EMOJI_Y=150
fails=0
ok()   { echo "  ✓ $1"; }
fail() { echo "  ✗ $1"; fails=$((fails + 1)); }
check() { if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected: [$3], got: [$2])"; fi; }
shot() { import -window root -crop 470x560+250+150 +repage "$OUT/$1.png"; }
copy() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.4; }
# Waits (up to 15 s) until the window with that title is shown and focused.
wait_win() {
  for _ in $(seq 1 75); do
    [ "$(xdotool getactivewindow getwindowname 2>/dev/null)" = "$1" ] && break; sleep 0.2
  done
  sleep 0.3
}
clip() { xclip -selection clipboard -o 2>/dev/null; }

openbox >/dev/null 2>&1 &
# Own accessibility bus (AT-SPI), to open next to the text cursor (6.3).
ATSPI=/usr/libexec/at-spi-bus-launcher
[ -x "$ATSPI" ] && { "$ATSPI" --launch-immediately >/dev/null 2>&1 & sleep 0.8; }
# Fake "panel" (StatusNotifierWatcher) for the Phase 4 icon: it has to be there before CinnaClip.
SNI="$SANDBOX/sni-items"
scripts/e2e/sni.py watcher "$SNI" >/dev/null 2>&1 &
sleep 0.5
# Own icon (7.3), where install.sh puts it.
mkdir -p "$XDG_DATA_HOME/icons"; cp -r packaging/icons/hicolor "$XDG_DATA_HOME/icons/"
CINNACLIP_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
# Wait for the instance to finish starting.
t0=$(date +%s%N)
# "command []" is logged when the startup ends; the DB exists before that (slow machines).
for _ in $(seq 1 600); do grep -qF 'command []' "$OUT/daemon.log" && break; sleep 0.1; done
grep -qF 'command []' "$OUT/daemon.log" || { echo "The instance did not start within 60 s; see $OUT/daemon.log"; exit 3; }
echo "Instance ready in $(( ($(date +%s%N) - t0) / 1000000 )) ms"
sleep 0.5

# ---- Cinnamon shortcuts (Phase 2), in test GSettings: GSETTINGS_BACKEND=keyfile in the temporary
# HOME, never the real dconf. Skipped if the system doesn't have the Cinnamon schemas.
KB=org.cinnamon.desktop.keybindings
# (no grep -q: with pipefail, closing the pipe early would kill gsettings with SIGPIPE and count as a failure)
if gsettings list-schemas 2>/dev/null | grep -x "$KB" >/dev/null; then
  echo "Shortcuts (test GSettings)"
  entry() { echo "$KB.custom-keybinding:/org/cinnamon/desktop/keybindings/custom-keybindings/$1/"; }
  ids() { gsettings get "$KB" custom-list | sed "s/^@as //; s/[][',]//g"; }
  ours() { local n=0 id; for id in $(ids); do gsettings get "$(entry "$id")" command | grep cinnaclip >/dev/null && n=$((n + 1)); done; echo $n; }
  case "$BIN" in
    */debug/*) check "first start in dev registers no shortcuts" "$(ours)" "0" ;;
    *) check "first start registers the 4 shortcuts" "$(ours)" "4"
       check "clipboard on Super+V" "$(for id in $(ids); do gsettings get "$(entry "$id")" command | grep -- '--clipboard' >/dev/null && gsettings get "$(entry "$id")" binding; done)" "['<Super>v']" ;;
  esac
  # Someone else's shortcut that takes Super+Ctrl+C (the character map's).
  gsettings set "$(entry custom9)" name "Notes"
  gsettings set "$(entry custom9)" command "xed"
  gsettings set "$(entry custom9)" binding "['<Super><Control>c']"
  gsettings set "$KB" custom-list "[$(for id in $(ids); do printf "'%s', " "$id"; done)'custom9']"
  out=$("$BIN" --setup-shortcuts /opt/cinnaclip/cinnaclip)
  check "doesn't overwrite someone else's shortcut and reports it" "$(grep -c 'NOT registered' <<<"$out")" "1"
  check "registers the other 3" "$(ours)" "3"
  list0=$(gsettings get "$KB" custom-list)
  "$BIN" --setup-shortcuts /opt/cinnaclip/cinnaclip >/dev/null
  check "reinstalling changes the list, so that Cinnamon reads the commands again" \
    "$([ "$(gsettings get "$KB" custom-list)" != "$list0" ] && echo yes)" "yes"
  check "registering again doesn't duplicate" "$(ours)" "3"
  check "the other shortcut is untouched" "$(gsettings get "$(entry custom9)" command)" "'xed'"
  "$BIN" --remove-shortcuts >/dev/null
  check "--remove-shortcuts leaves only the other one" "$(ids | xargs)" "custom9"
  # Conflict with one of Cinnamon's own shortcuts: "show desktop" on Super+V.
  gsettings set "$KB.wm" show-desktop "['<Super>v']"
  out=$("$BIN" --setup-shortcuts /opt/cinnaclip/cinnaclip)
  check "doesn't overwrite a Cinnamon shortcut and reports it" "$(grep -c 'NOT registered, already used by Cinnamon.s “show-desktop”' <<<"$out")" "1"
  gsettings reset "$KB.wm" show-desktop; "$BIN" --remove-shortcuts >/dev/null
else
  echo "Shortcuts: no Cinnamon schemas, skipped"
fi

echo "History"
copy "Plain text with accents: café, ñandú."
copy "https://github.com/supSugam/glyphous"
copy "#ff7800"
copy $'fn main() {\n    let x = 5;\n    println!("{}", x);\n}'
printf 'file:///etc/hostname\n' | xclip -selection clipboard -t text/uri-list -i; sleep 0.4
convert -size 120x80 gradient:'#e01b24-#3584e4' "$SANDBOX/g.png" && xclip -selection clipboard -t image/png -i "$SANDBOX/g.png"; sleep 0.6
kinds=$(sqlite3 "$DB" "select group_concat(kind, ',') from (select kind from items order by created)")
check "detected kinds" "$kinds" "text,link,color,code,file,image"

xdotool mousemove 300 200
"$BIN" --clipboard; sleep 0.7; shot 01-clipboard
# Filter with the mouse: the third button is "Code"; Enter copies the only thing left in the list.
eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)")"
xdotool mousemove $((X + 105)) $((Y + 108)) click 1; sleep 0.5; shot 01b-filter
xdotool key Return; sleep 0.5
check "click on the \"Code\" filter" "$(clip | head -1)" "$(sqlite3 "$DB" "select content from items where kind='code' limit 1" | head -1)"
# The filter is kept when reopening: go back to "All" for the rest of the test.
"$BIN" --clipboard; sleep 0.6
eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)")"
xdotool mousemove $((X + 30)) $((Y + 108)) click 1; sleep 0.4
xdotool type --delay 20 "glyph"; sleep 0.5; shot 02-search
xdotool key Return; sleep 0.5
check "Enter copies the result" "$(clip)" "https://github.com/supSugam/glyphous"
"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "glphus"; sleep 0.5; xdotool key Return; sleep 0.5
check "fuzzy search: 'glphus' finds 'glyphous' (6.5)" "$(clip)" "https://github.com/supSugam/glyphous"
sed -i 's/^search_mode = .*/search_mode = "words"/' "$CFG"; sleep 1.2
copy "marker"
"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "glphus"; sleep 0.5; xdotool key Return; sleep 0.5
check "search_mode = words: 'glphus' no longer finds anything" "$(clip)" "marker"
xdotool key Escape Escape; sleep 0.3
"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "glyph"; sleep 0.5; xdotool key Return; sleep 0.5
check "and 'glyph' does (the word as written)" "$(clip)" "https://github.com/supSugam/glyphous"
sed -i 's/^search_mode = .*/search_mode = "fuzzy"/' "$CFG"; sleep 1.2

"$BIN" --clipboard; sleep 0.6
xdotool key Down ctrl+s; sleep 0.3
check "Ctrl+S pins" "$(sqlite3 "$DB" "select count(*) from items where pinned=1")" "1"
PIN=$(sqlite3 "$DB" "select content from items where pinned=1"); LAST=$(sqlite3 "$DB" "select content from items where pinned=0 order by created desc limit 1")
xdotool key Escape; sleep 0.3; "$BIN" --clipboard; sleep 0.6; shot 03b-pinned-first
xdotool key ctrl+1 Return; sleep 0.5
check "the pinned item comes first in the list" "$(clip)" "$PIN"
"$BIN" --clipboard; sleep 0.6; xdotool key Return; sleep 0.5
check "and Enter right after opening still pastes the last copied item" "$(clip)" "$LAST"
"$BIN" --clipboard; sleep 0.6; xdotool key ctrl+1; sleep 0.2
xdotool key ctrl+grave; sleep 0.3
check "Ctrl+\` tags" "$(sqlite3 "$DB" "select count(*) from items where tag is not null")" "1"
shot 03-pin-tag
xdotool key Escape; sleep 0.3

"$BIN" --clipboard; sleep 0.6
xdotool type --delay 20 "hostname"; sleep 0.5; xdotool key shift+Return; sleep 0.8
check "Shift+Enter pastes a file as its path (6.2)" "$(clip)" "/etc/hostname"
check "and the path doesn't enter the history as a new text" "$(sqlite3 "$DB" "select count(*) from items where content = '/etc/hostname'")" "0"

# Large preview (6.4): Space held down. Ctrl+Tab ×5 = images only (all, text,
# code, link, color, image); then ×2 to go back to "all".
"$BIN" --clipboard; sleep 0.6
xdotool key ctrl+Tab ctrl+Tab ctrl+Tab ctrl+Tab ctrl+Tab; sleep 0.4
xdotool keydown space; sleep 0.6; shot 09-image-preview
check "Space held down: image preview (6.4)" "$(grep -c 'preview: image' "$OUT/daemon.log")" "1"
xdotool keyup space; sleep 0.3
check "releasing Space hides it" "$(grep -c 'preview: hidden' "$OUT/daemon.log")" "1"
xdotool key ctrl+Tab ctrl+Tab; sleep 0.3
xdotool keydown space; sleep 0.6; shot 10-text-preview; xdotool keyup space; sleep 0.3
check "and of a text" "$(grep -cE 'preview: (text|code|link|color|file)' "$OUT/daemon.log")" "1"
xdotool key Escape; sleep 0.3

echo "Emoji"
"$BIN" --emoji; sleep 0.7; shot 04-emoji
xdotool type --delay 20 "taco"; sleep 0.5; xdotool key Return; sleep 0.5
check "searches 'taco' and copies" "$(clip)" "🌮"
check "the emoji doesn't enter the history" "$(sqlite3 "$DB" "select count(*) from items where content='🌮'")" "0"
"$BIN" --emoji; sleep 0.6
xdotool type --delay 20 "corazon"; sleep 0.5; xdotool key Return; sleep 0.5
check "ranking: Spanish 'corazon' → ❤️ first (6.8)" "$(clip)" "❤️"
"$BIN" --emoji; sleep 0.6
xdotool type --delay 20 "taco"; sleep 0.5; xdotool key Down; sleep 0.2; xdotool key ctrl+s; sleep 0.3
check "Ctrl+S marks the emoji as a favorite (6.7)" "$(sqlite3 "$DB" "select group_concat(value) from favorites where kind = 'emoji'")" "🌮"
xdotool key ctrl+s; sleep 0.3
check "Ctrl+S again removes it" "$(sqlite3 "$DB" "select count(*) from favorites")" "0"
xdotool key ctrl+s; sleep 0.2; xdotool key Escape Escape; sleep 0.3
# Emoji menu: Menu key on the selected one; the focus starts on "Paste", Tab goes to "Copy without
# pasting".
copy "before the menu"
"$BIN" --emoji; sleep 0.6
xdotool type --delay 20 "taco"; sleep 0.5; xdotool key Down; sleep 0.2; xdotool key Menu; sleep 0.5
shot 04b-emoji-menu
check "Menu key: emoji menu" "$(grep -c 'menu: emoji 🌮' "$OUT/daemon.log")" "1"
xdotool key Tab Return; sleep 0.6
check "menu: copy without pasting" "$(clip)|$(xdotool search --onlyvisible --name '^CinnaClip$' | wc -l)" "🌮|0"
# Right click on the first emoji of a search: menu, and the tone row for one that has tones.
"$BIN" --emoji; sleep 0.6
xdotool type --delay 20 "thumbs up"; sleep 0.6
EW=$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)
eval "$(xdotool getwindowgeometry --shell "$EW")"
xdotool mousemove $((X + EMOJI_X)) $((Y + EMOJI_Y)) click 3; sleep 0.5; shot 04c-emoji-tones
check "right click: emoji menu" "$(grep -c 'menu: emoji 👍' "$OUT/daemon.log")" "1"
# Paste, Copy, then the six tones: the third one is the first light tone.
xdotool key Tab Tab Tab Return; sleep 0.6
check "menu: paste in another skin tone (only this time)" "$(clip)|$(grep '^skin_tone' "$CFG")" "👍🏻|skin_tone = 0"
"$BIN" --emoji; sleep 0.6; xdotool type --delay 20 "thumbs up"; sleep 0.5; xdotool key Down Menu; sleep 0.4
xdotool key Tab Tab Tab Tab Tab Tab Tab Tab Return; sleep 0.4
check "menu: add to favorites" "$(sqlite3 "$DB" "select count(*) from favorites where kind = 'emoji' and value = '👍'")" "1"
xdotool key Escape Escape; sleep 0.3

echo "Characters"
"$BIN" --chars; sleep 0.7; shot 05-characters
xdotool type --delay 20 "u+2192"; sleep 0.5; xdotool key ctrl+Return; sleep 0.5
check "Ctrl+Enter copies the code" "$(clip)" "U+2192"
# Opening the block list must not close the window (the list grabs the keyboard: focus loss).
"$BIN" --chars; sleep 0.7
CW=$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)
eval "$(xdotool getwindowgeometry --shell "$CW")"
xdotool mousemove $((X + 100)) $((Y + 112)) click 1; sleep 0.8; shot 05b-blocks
check "click on the block list: the window stays open" "$(xdotool search --onlyvisible --name '^CinnaClip$' | grep -c "^$CW$")" "1"
xdotool key Down Return; sleep 0.5; shot 05c-chosen-block
check "choosing a block with the keyboard" "$(grep -c 'characters: block 4' "$OUT/daemon.log")" "1"
check "and also after the list closes" "$(xdotool search --onlyvisible --name '^CinnaClip$' | grep -c "^$CW$")" "1"
xdotool key Escape; sleep 0.3
# Fixed row with the last 5 characters used: Ctrl+1 is the latest (→, from U+2192).
"$BIN" --chars; sleep 0.7; xdotool key ctrl+1; sleep 0.5
check "Ctrl+1 copies the last character used" "$(clip)" "→"
# Favorite characters: Ctrl+S, and the "Favorites" row of the block list shows them.
"$BIN" --chars; sleep 0.7
xdotool type --delay 20 "u+20ac"; sleep 0.5; xdotool key Down ctrl+s; sleep 0.3
check "Ctrl+S marks the character as a favorite" "$(sqlite3 "$DB" "select group_concat(value) from favorites where kind = 'char'")" "€"
xdotool key Escape Escape; sleep 0.3
"$BIN" --chars; sleep 0.7
eval "$(xdotool getwindowgeometry --shell "$CW")"
xdotool mousemove $((X + 100)) $((Y + 112)) click 1; sleep 0.8
xdotool key Home Down Return; sleep 0.5; shot 05d-favorite-chars
check "the Favorites row shows them" "$(grep -c 'characters: block 1' "$OUT/daemon.log")" "1"
xdotool key Down Return; sleep 0.5
check "and pastes from there" "$(clip)" "€"
# Character menu (Menu key): Paste, Copy, Favorite, Remove from recent, Name, Code.
"$BIN" --chars; sleep 0.7
xdotool type --delay 20 "u+20ac"; sleep 0.5; xdotool key Down Menu; sleep 0.5; shot 05e-char-menu
check "Menu key: character menu" "$(grep -c 'menu: character U+20AC' "$OUT/daemon.log")" "1"
xdotool key Tab Tab Tab Tab Return; sleep 0.6
check "menu: paste its name" "$(clip)" "EURO SIGN"
"$BIN" --chars; sleep 0.7
xdotool type --delay 20 "u+20ac"; sleep 0.5; xdotool key Down Menu; sleep 0.4; xdotool key Tab Tab Tab Return; sleep 0.4
check "menu: remove from recent" "$(sqlite3 "$DB" "select count(*) from recents where kind = 'char' and value = '€'")" "0"
xdotool key Escape Escape; sleep 0.3

echo "Automatic pasting"
copy "pasted ok"
scripts/e2e/entry.py Target >"$SANDBOX/entry.out" 2>/dev/null &
wait_win Target
"$BIN" --clipboard; sleep 0.6; xdotool key Return; sleep 0.8
xdotool key Return; sleep 0.5
check "pastes into the previous window" "$(cat "$SANDBOX/entry.out")" "pasted ok"
# Terminal with Shift+Insert: the test entry plays the "terminal" (GTK entries paste with it).
cp "$CFG" "$SANDBOX/config.bak"
sed -i '/^terminal_classes = \[/,/^\]/c terminal_classes = ["testentry"]' "$CFG"
sed -i 's/^terminal_paste = .*/terminal_paste = "shift+insert"/' "$CFG"; sleep 1.2
copy "pasted with shift insert"
scripts/e2e/entry.py Terminal >"$SANDBOX/entry.out" 2>/dev/null &
wait_win Terminal
"$BIN" --clipboard; sleep 0.6; xdotool key Return; sleep 0.8
xdotool key Return; sleep 0.5
check "terminal_paste = shift+insert: pastes into a 'terminal'" "$(cat "$SANDBOX/entry.out")" "pasted with shift insert"
check "and also fills the primary selection" "$(xclip -selection primary -o 2>/dev/null)" "pasted with shift insert"
check "with the Shift+Insert keys" "$(grep -c 'terminal=true (shift+insert)' "$OUT/daemon.log")" "1"
cp "$SANDBOX/config.bak" "$CFG"; sleep 1.2

echo "Keep copied content when the app closes (6.1)"
# xclip in the foreground (-quiet): its PID is exact and it can be closed as if it were the source app.
printf '%s' "keep on close" | xclip -selection clipboard -quiet -i >/dev/null 2>&1 & XC=$!
sleep 0.6; kill "$XC"; sleep 1
check "when the source app closes, what was copied is still available" "$(clip)" "keep on close"
sed -i 's/^keep_clipboard = .*/keep_clipboard = false/' "$CFG"; sleep 1.2
printf '%s' "do not keep" | xclip -selection clipboard -quiet -i >/dev/null 2>&1 & XC=$!
sleep 0.6; kill "$XC"; sleep 1
check "with keep_clipboard = false it is not restored" "$(clip)" ""
sed -i 's/^keep_clipboard = .*/keep_clipboard = true/' "$CFG"; sleep 1.2

echo "Text formatting"
html() { xclip -selection clipboard -t text/html -o 2>/dev/null | sed 's/<meta[^>]*>//'; }
rich() { scripts/e2e/rich.py "$1" "$2" 2>/dev/null & sleep 1; }
saved_html() { sqlite3 "$DB" "select count(*) from items where content = '$1' and html is not null"; }
rich "piñata bold" "<p>piñata <b>bold</b></p>"
check "the formatting is saved with the text" "$(saved_html 'piñata bold')" "1"
copy "something else"
"$BIN" --clipboard; sleep 0.6; shot 15-formatting; xdotool key Down Return; sleep 0.8
check "Enter: pastes with formatting" "$(html)" "<p>piñata <b>bold</b></p>"
check "and as text for the apps that want text" "$(clip)" "piñata bold"
check "pasting it keeps its formatting in the history" "$(saved_html 'piñata bold')" "1"
"$BIN" --clipboard; sleep 0.6; xdotool key shift+Return; sleep 0.8
check "Shift+Enter: without formatting" "$(clip)|$(html)" "piñata bold|"
check "and the item still has it" "$(saved_html 'piñata bold')" "1"
copy "piñata bold"
check "copied again as plain text: it loses it" "$(saved_html 'piñata bold')" "0"
sed -i 's/^keep_formatting = .*/keep_formatting = false/' "$CFG"; sleep 1.2
rich "no format" "<b>no format</b>"
check "with keep_formatting = false only the text is saved" "$(saved_html 'no format') $(clip)" "0 no format"
sed -i 's/^keep_formatting = .*/keep_formatting = true/' "$CFG"; sleep 1.2

echo "Incognito"
"$BIN" --incognito; sleep 0.3
copy "secret incognito"
check "saves nothing in incognito" "$(sqlite3 "$DB" "select count(*) from items where content like 'secret%'")" "0"
"$BIN" --incognito; sleep 0.3

echo "Password managers"
# Like KeePassXC: the text carries the x-kde-passwordManagerHint hint and must not be saved.
scripts/e2e/copy-secret.py "ultra-secret-key-123" & s1=$!; sleep 1
check "doesn't save what is marked as secret" "$(sqlite3 "$DB" "select count(*) from items where content='ultra-secret-key-123'")" "0"
# Control: the same without the hint is saved (otherwise the test above would prove nothing).
scripts/e2e/copy-secret.py "control-without-hint" --no-hint & s2=$!; sleep 1
check "without the hint it is saved" "$(sqlite3 "$DB" "select count(*) from items where content='control-without-hint'")" "1"
copy "end of the hidden ones"; wait "$s1" "$s2" 2>/dev/null  # they exit when they lose the clipboard

echo "Panel icon (Phase 4)"
sni() { scripts/e2e/sni.py "$1" "$SNI" "${@:2}" 2>/dev/null; }
check "the icon registers in the panel" "$([ -s "$SNI" ] && echo yes)" "yes"
check "normal icon" "$(sni prop IconName)" "io.github.abelrgr.CinnaClip-symbolic"
check "full menu" "$(sni menu | grep -cE '^(\[x\] )?(Clipboard|Emoji|Characters|Incognito mode|Clear|Preferences|Quit)')" "7"
sni activate; sleep 0.7
check "click on the icon opens the clipboard" "$([ -n "$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)" ] && echo yes)" "yes"
"$BIN" --clipboard; sleep 0.3
sni click "Incognito mode"; sleep 0.5
check "incognito from the menu: the icon changes" "$(sni prop IconName)" "view-conceal-symbolic"
check "and the box is checked" "$(sni menu | grep -c '^\[x\] Incognito mode')" "1"
copy "copied in incognito via the panel"
check "and nothing is saved" "$(sqlite3 "$DB" "select count(*) from items where content like 'copied in incognito%'")" "0"
sni click "Incognito mode"; sleep 0.5
check "incognito turned off from the menu" "$(sni prop IconName)" "io.github.abelrgr.CinnaClip-symbolic"
sed -i 's/^show_tray_icon = .*/show_tray_icon = false/' "$CFG"; sleep 1.5
check "show_tray_icon = false removes the icon (live)" "$(sni prop IconName || echo removed)" "removed"
sed -i 's/^show_tray_icon = .*/show_tray_icon = true/' "$CFG"; sleep 1.5
check "show_tray_icon = true brings it back" "$(sni prop IconName)" "io.github.abelrgr.CinnaClip-symbolic"

echo "Live configuration (Phase 3)"
cp "$CFG" "$SANDBOX/config.bak"
for i in $(seq 1 15); do copy "filler $i"; done
# sed -i replaces the file (like many editors): the reload must notice it all the same.
sed -i 's/^max_history = .*/max_history = 10/' "$CFG"; sleep 1.2
check "live reload: max_history = 10 trims the history" \
  "$(sqlite3 "$DB" "select count(*) from items where pinned = 0 and tag is null")" "10"
# Rewriting the same file (like an editor that saves in place).
new=$(sed 's/^excluded_apps = .*/excluded_apps = ["testentry"]/' "$CFG"); printf '%s\n' "$new" >"$CFG"; sleep 1.2
scripts/e2e/entry.py Excluded >/dev/null 2>&1 & ZPID=$!
wait_win Excluded
copy "copied with the excluded app active"
check "doesn't save what is copied from an excluded app" "$(sqlite3 "$DB" "select count(*) from items where content = 'copied with the excluded app active'")" "0"
kill "$ZPID" 2>/dev/null; sleep 0.5
copy "copied from elsewhere"
check "saves what is copied from another app" "$(sqlite3 "$DB" "select count(*) from items where content = 'copied from elsewhere'")" "1"
if command -v canberra-gtk-play >/dev/null; then
  sed -i 's/^sounds = .*/sounds = true/' "$CFG"; sleep 1.2
  copy "plays when copying something new"; copy "plays when copying something new"
  check "sound when saving something new, only once (6.6)" "$(grep -c 'sound: message (ok)' "$OUT/daemon.log")" "1"
  sed -i 's/^sounds = .*/sounds = false/' "$CFG"; sleep 1.2
else
  echo "  (no canberra-gtk-play: sound check skipped)"
fi
sed -i 's/^show_tab_labels = .*/show_tab_labels = false/' "$CFG"; sleep 1.2
check "show_tab_labels = false: icon-only tabs (live)" "$(grep -c 'tabs: icons only' "$OUT/daemon.log")" "1"
sed -i 's/^show_tab_labels = .*/show_tab_labels = true/' "$CFG"; sleep 1.2
printf 'max_history = "many"\n' >"$CFG"; sleep 1.2
copy "after broken config"
check "config with an error: the previous one is kept" \
  "$(grep -q 'keeping the current configuration' "$OUT/daemon.log" && sqlite3 "$DB" "select count(*) from items where content = 'after broken config'")" "1"
cp "$SANDBOX/config.bak" "$CFG"; sleep 1.2

echo "Custom actions (Phase 5)"
cp "$CFG" "$SANDBOX/config.bak"
JSONCMD=$(grep -A3 'name = "Format JSON"' "$SANDBOX/config.bak" >/dev/null && echo ok)
cat >"$CFG" <<TOML
[[actions]]
name = "Uppercase"
kinds = ["text"]
matches = "^hello"
command = ["tr", "a-z", "A-Z"]
stdin = true
output = "copy"
default = true

[[actions]]
name = "Save to file"
kinds = ["text"]
matches = "^save"
command = ["cp", "{file}", "$SANDBOX/action.txt"]
default = true

[[actions]]
name = "As is"
kinds = ["text"]
matches = "^inj"
command = ["printf", "%s", "{text}"]
output = "copy"
default = true

[[actions]]
name = "Format JSON"
kinds = ["text", "code"]
matches = '^\s*[\[{]'
command = ["python3", "-c", "import json,sys; print(json.dumps(json.load(sys.stdin), indent=2, ensure_ascii=False))"]
stdin = true
output = "paste"
default = true
TOML
sleep 1.2
ctrl_enter() { copy "$1"; "$BIN" --clipboard; sleep 0.6; xdotool key ctrl+Return; sleep 1.2; }
ctrl_enter "hello world"
check "Ctrl+Enter: action with stdin and copied output" "$(clip)" "HELLO WORLD"
ctrl_enter "goodbye"
check "if 'matches' doesn't apply, uses the kind's default (copy)" "$(clip)" "goodbye"
ctrl_enter "save this to a file"
check "{file}: the text reaches the program" "$(cat "$SANDBOX/action.txt" 2>/dev/null)" "save this to a file"
ctrl_enter "inj \$(touch $SANDBOX/pwned); touch $SANDBOX/pwned2"
check "no shell: the content arrives as is" "$(clip)" "inj \$(touch $SANDBOX/pwned); touch $SANDBOX/pwned2"
check "and nothing is executed" "$(ls "$SANDBOX"/pwned* 2>/dev/null | wc -l)" "0"
ctrl_enter '{"name":"CinnaClip","kinds":[1,2]}'
check "Format JSON (example action)" "$(clip | head -2 | tr -d '\n')" '{  "name": "CinnaClip",'
check "the default config includes the example actions" "$JSONCMD" "ok"
cp "$SANDBOX/config.bak" "$CFG"; sleep 1.2
# Item menu with the keyboard (Shift+F10): Copy, Search the web, Open in the text editor,
# Format JSON… → Tab three times and Enter. (In 0.1.0 the menu never opened.)
copy '{"menu":true}'
"$BIN" --clipboard; sleep 0.6
xdotool key shift+F10; sleep 0.6; shot 08-item-menu
xdotool key Tab Tab Tab Return; sleep 1.5
check "item menu (Shift+F10): 'Format JSON' formats" "$(clip | sed -n 2p)" '  "menu": true' 

echo "Next to the text cursor (6.3)"
if [ -x "$ATSPI" ]; then
  sed -i 's/^open_at = .*/open_at = "caret"/' "$CFG"; sleep 1.2
  # The test entry with accessibility (no NO_AT_BRIDGE), at a known position, with some text typed.
  env -u NO_AT_BRIDGE scripts/e2e/entry.py Cursor >/dev/null 2>&1 & ZC=$!
  wait_win Cursor; sleep 0.5; ZW=$(xdotool search --onlyvisible --name '^Cursor$' | head -1)
  xdotool windowmove "$ZW" 100 100; sleep 0.5; xdotool type --delay 20 "hello cursor"; sleep 0.3
  xdotool mousemove 1200 780; sleep 0.2
  "$BIN" --clipboard; sleep 0.8
  eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)")"
  check "opens next to the text cursor, not next to the pointer" "$([ "$X" -lt 400 ] && [ "$Y" -lt 400 ] && echo yes || echo "no ($X,$Y)")" "yes"
  "$BIN" --clipboard; kill "$ZC" 2>/dev/null; sleep 0.5
  # Without a focused, accessible text control: next to the pointer, as usual.
  xdotool mousemove 900 500; sleep 0.2
  "$BIN" --clipboard; sleep 0.8
  eval "$(xdotool getwindowgeometry --shell "$(xdotool search --onlyvisible --name '^CinnaClip$' | head -1)")"
  check "no accessible text cursor: next to the pointer" "$([ "$X" -gt 600 ] && echo yes || echo "no ($X,$Y)")" "yes"
  "$BIN" --clipboard; sed -i 's/^open_at = .*/open_at = "pointer"/' "$CFG"; sleep 1.2
else
  echo "  (no at-spi-bus-launcher, skipped)"
fi

echo "Preferences"
"$BIN" --preferences; sleep 1
PW=$(xdotool search --onlyvisible --name 'CinnaClip Preferences' | head -1)
check "--preferences opens the window" "$([ -n "$PW" ] && echo yes)" "yes"
# Editable actions: create one with the keyboard (focus on "Add action"), edit it and delete it.
n0=$(grep -c '^\[\[actions\]\]' "$CFG")
"$BIN" --preferences actions; sleep 0.8; xdotool windowactivate --sync "$PW"; sleep 0.3
xdotool key Return; sleep 0.5; xdotool key Return; sleep 0.4
check "action without a name: not saved" "$(grep -c 'actions: not saved' "$OUT/daemon.log")" "1"
import -window "$PW" "$OUT/14-action-error.png"
xdotool type --delay 20 "Marks"; xdotool key Tab; xdotool type --delay 20 "printf '%s !' {text}"; sleep 0.2
import -window "$PW" "$OUT/12-action-form.png"
xdotool key Return; sleep 1
import -window "$PW" "$OUT/13-actions.png"
check "new action from Preferences: it is in config.toml" "$(grep -c '^\[\[actions\]\]' "$CFG")" "$((n0 + 1))"
check "with the quoted parts split into arguments" \
  "$(python3 -c 'import sys,tomllib; a=tomllib.load(open(sys.argv[1],"rb"))["actions"][-1]; print(a["name"], a["kinds"], a["command"])' "$CFG")" \
  "Marks ['text'] ['printf', '%s !', '{text}']"
# The focus stays on its Edit button: opening and saving without changes leaves the file as it was.
sum0=$(md5sum <"$CFG"); xdotool key Return; sleep 0.5; xdotool key Return; sleep 0.8
check "editing and saving without changes leaves it the same" "$(md5sum <"$CFG")" "$sum0"
xdotool key Tab; sleep 0.2; xdotool key Return; sleep 0.3; xdotool key Return; sleep 0.8
check "deleting it (two presses)" "$(grep -c '^\[\[actions\]\]' "$CFG") $(grep -c Marks "$CFG")" "$n0 0"
"$BIN" --preferences about; sleep 0.8; import -window "$PW" "$OUT/11-about.png"
check "--preferences about: 'About' page" "$(grep -c 'preferences: page about' "$OUT/daemon.log")" "1"
if [ -n "$PW" ] && [ -n "${KB:-}" ] && gsettings list-schemas 2>/dev/null | grep -x "$KB" >/dev/null && [[ "$BIN" != */debug/* ]]; then
  "$BIN" --setup-shortcuts "$BIN" >/dev/null
  clip_binding() { for id in $(ids); do gsettings get "$(entry "$id")" command | grep -- '--clipboard' >/dev/null && gsettings get "$(entry "$id")" binding; done; }
  # Open on the shortcuts page: the focus lands on the first button (clipboard).
  "$BIN" --preferences shortcuts; sleep 0.8
  xdotool windowactivate --sync "$PW"; sleep 0.3
  import -window "$PW" "$OUT/06-preferences-shortcuts.png"
  xdotool key Return; sleep 0.3; xdotool key super+alt+v; sleep 1
  check "shortcut changed from the preferences (GSettings)" "$(clip_binding)" "['<Alt><Super>v']"
  check "and saved in config.toml" "$(grep -cE -- '^"?--clipboard"? = "<Alt><Super>v"' "$CFG")" "1"
  xdotool key Return; sleep 0.3; xdotool key ctrl+super+v; sleep 1
  check "rejects a shortcut already used by another one (emoji)" "$(clip_binding)" "['<Alt><Super>v']"
  import -window "$PW" "$OUT/07-preferences-conflict.png"
  "$BIN" --remove-shortcuts >/dev/null
fi
[ -n "$PW" ] && { xdotool windowactivate --sync "$PW"; xdotool key alt+F4; sleep 0.5; }
check "the preferences window closes" "$(xdotool search --onlyvisible --name 'CinnaClip Preferences' | head -1)" ""

echo "Language"
# language = "es" and --restart: the new instance (the panel shows its menu) is in Spanish.
sed -i 's/^language = .*/language = "es"/' "$CFG"; sleep 1.2
OLD=$(pgrep -f "^$BIN\$" | head -1)
"$BIN" --restart; sleep 3
check "--restart: the previous instance exited" "$(kill -0 "$OLD" 2>/dev/null && echo alive || echo exited)" "exited"
check "language = es: panel menu in Spanish" "$(sni menu | grep -cE '^(\[x\] )?(Portapapeles|Emoji|Caracteres|Modo incógnito|Limpiar|Preferencias|Salir)')" "7"
check "and the help too" "$("$BIN" --help | head -1)" "CinnaClip — portapapeles, emoji y caracteres para Cinnamon"
sed -i 's/^language = .*/language = "en"/' "$CFG"; sleep 1.2
"$BIN" --restart; sleep 3
check "language = en: back to English" "$(sni menu | grep -c '^Clipboard$')" "1"

echo "Clear"
"$BIN" --clear; sleep 0.3
check "--clear keeps the pinned+tagged item" "$(sqlite3 "$DB" "select count(*) from items")" "1"

"$BIN" --quit; sleep 0.3
rm -rf "$SANDBOX"
echo
if [ $fails -eq 0 ]; then echo "E2E OK — screenshots in target/e2e/"; else echo "E2E: $fails failure(s) — see target/e2e/"; fi
exit $fails
