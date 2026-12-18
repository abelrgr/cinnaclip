#!/usr/bin/env bash
# Task 1.2: automatic pasting into real apps, in a virtual X (Xvfb + Openbox) with its own D-Bus bus.
#   scripts/paste-test.sh [path-to-binary] [app ...]
#   apps: xed gnome-terminal code firefox chrome nemo firefox-img chrome-img onlyoffice onlyoffice-img
#         (default: those installed)
# Your session, history and profiles are not touched: temporary HOME, new profiles and no network
# (proxy to 127.0.0.1:9). Reads the real result: saved file, page title or what the terminal
# receives. Leaves the table in target/paste/results.md.
# What depends on Muffin (the previous app getting the focus back in time) is tested by hand.
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CINNACLIP_PASTE_INNER:-}" ]; then
  for t in Xvfb openbox xdotool xclip convert dbus-run-session; do
    command -v "$t" >/dev/null || { echo "Missing '$t'. Run: make setup"; exit 2; }
  done
  DISP=":$(( 80 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CINNACLIP_PASTE_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/cinnaclip}")"; shift || true
OUT="$PWD/target/paste"; mkdir -p "$OUT"; rm -f "$OUT"/*.png
SB="$(mktemp -d /tmp/cinnaclip-paste.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config" XDG_CACHE_HOME="$SB/cache"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/cinnaclip-dev/history.db" ;; *) DB="$XDG_DATA_HOME/cinnaclip/history.db" ;; esac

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
CINNACLIP_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
# "command []" is logged when the startup ends; the DB exists before that (slow machines).
for _ in $(seq 1 600); do grep -qF 'command []' "$OUT/daemon.log" && break; sleep 0.1; done
[ -f "$DB" ] || { echo "CinnaClip did not start; see $OUT/daemon.log"; exit 3; }
sleep 0.5

RESULTS="$OUT/results.md"
printf '| App | Test | Result | Detail |\n|---|---|---|---|\n' >"$RESULTS"
fails=0
record() { # app test ok|fail detail
  local mark="✓"; [ "$3" = ok ] || { mark="✗"; fails=$((fails + 1)); }
  printf '  %s %-15s %-8s %s\n' "$mark" "$1" "$2" "$4"
  printf '| %s | %s | %s | %s |\n' "$1" "$2" "$mark" "$4" >>"$RESULTS"
}

# Waits for a visible window of that class and activates it. Returns its id.
wait_win() { # class seconds
  local w=""
  for _ in $(seq 1 $(( $2 * 5 ))); do
    w=$(xdotool search --onlyvisible --class "$1" 2>/dev/null | tail -1)
    [ -n "$w" ] && break; sleep 0.2
  done
  [ -n "$w" ] && xdotool windowactivate --sync "$w" 2>/dev/null
  echo "$w"
}
copy_text() { printf '%s' "$1" | xclip -selection clipboard -i; sleep 0.5; }
# Opens CinnaClip, chooses the first item (the most recent) with Enter and lets it paste.
paste_latest() { "$BIN" --clipboard; sleep 0.7; xdotool key Return; sleep 1.2; }
close_win() { xdotool windowclose "$1" 2>/dev/null || xdotool windowkill "$1" 2>/dev/null; sleep 0.5; }

# Test text: accents, ñ and emoji (multi-byte UTF-8), no line breaks.
token() { printf 'cinnaclip-%s-ñandú-🌮' "$1"; }

test_editor() { # app class command...
  local app=$1 cls=$2; shift 2
  local f="$SB/$app.txt"; : >"$f"
  "$@" "$f" >/dev/null 2>&1 &
  local w; w=$(wait_win "$cls" 40)
  [ -n "$w" ] || { record "$app" text fail "the app did not open"; return; }
  sleep 2; xdotool windowactivate --sync "$w"; sleep 0.5
  # VS Code with a new profile opens a welcome modal: close it and go back to the editor.
  if [ "$app" = code ]; then sleep 3; xdotool key Escape; sleep 0.5; xdotool key ctrl+1; sleep 0.5; fi
  local t; t=$(token "$app"); copy_text "$t"
  paste_latest
  import -window root "$OUT/$app.png" 2>/dev/null
  xdotool key ctrl+s; sleep 1.5
  local got; got=$(cat "$f")
  if [ "$got" = "$t" ]; then record "$app" text ok ""; else record "$app" text fail "file: [$got]"; fi
  close_win "$w"
}

test_terminal() {
  local f="$SB/term.out" t; t=$(token terminal)
  local n; n=$(printf '%s' "$t" | wc -c)
  /usr/libexec/gnome-terminal-server --app-id io.github.abelrgr.PasteTest >/dev/null 2>&1 &
  sleep 1
  gnome-terminal --app-id io.github.abelrgr.PasteTest -- bash -c "stty -icanon -echo; head -c $n > '$f'" >/dev/null 2>&1 &
  local w; w=$(wait_win gnome-terminal 20)
  [ -n "$w" ] || { record gnome-terminal text fail "the terminal did not open"; return; }
  sleep 1; copy_text "$t"
  paste_latest
  import -window root "$OUT/gnome-terminal.png" 2>/dev/null
  sleep 0.5
  local got; got=$(cat "$f" 2>/dev/null)
  if [ "$got" = "$t" ]; then record gnome-terminal text ok "Ctrl+Shift+V"; else record gnome-terminal text fail "received: [$got]"; fi
  close_win "$w"
}

# Page that puts in its title what was pasted (text) or how many images there are (image).
cat >"$SB/text.html" <<'HTML'
<!doctype html><meta charset="utf-8"><title>READY</title>
<textarea id="t" autofocus style="width:90%;height:200px"></textarea>
<script>const t=document.getElementById('t');t.focus();t.addEventListener('input',()=>document.title='P:'+t.value);</script>
HTML
cat >"$SB/image.html" <<'HTML'
<!doctype html><meta charset="utf-8"><title>READY</title>
<div id="d" contenteditable="true" style="width:90%;height:300px;border:1px solid #888"></div>
<script>const d=document.getElementById('d');d.focus();
new MutationObserver(()=>document.title='IMG:'+d.querySelectorAll('img').length).observe(d,{childList:true,subtree:true});</script>
HTML

start_browser() { # firefox|chrome page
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
# Returns the window's title.
title_of() { xdotool getwindowname "$1" 2>/dev/null; }

test_browser() { # firefox|chrome
  local b=$1 t; t=$(token "$b")
  start_browser "$b" text
  local w; w=$(wait_win "$(browser_class "$b")" 60)
  [ -n "$w" ] || { record "$b" text fail "did not open"; return; }
  for _ in $(seq 1 50); do title_of "$w" | grep -q READY && break; sleep 0.2; done
  sleep 1.5; xdotool windowactivate --sync "$w"; sleep 0.5
  copy_text "$t"
  paste_latest
  import -window root "$OUT/$b.png" 2>/dev/null
  local title; title=$(title_of "$w")
  if [[ "$title" == "P:$t"* ]]; then record "$b" text ok ""; else record "$b" text fail "title: [$title]"; fi
  close_win "$w"; pkill -f "$SB/(ff|chrome)-text" 2>/dev/null; sleep 1
}

test_browser_img() { # firefox|chrome
  local b=$1
  start_browser "$b" image
  local w; w=$(wait_win "$(browser_class "$b")" 60)
  [ -n "$w" ] || { record "$b" image fail "did not open"; return; }
  for _ in $(seq 1 50); do title_of "$w" | grep -q READY && break; sleep 0.2; done
  sleep 1.5; xdotool windowactivate --sync "$w"; sleep 0.5
  convert -size 120x80 "gradient:#e01b24-#3584e4" "$SB/g-$b.png"
  xclip -selection clipboard -t image/png -i "$SB/g-$b.png"; sleep 0.8
  paste_latest
  import -window root "$OUT/$b-image.png" 2>/dev/null
  local title; title=$(title_of "$w")
  if [[ "$title" == IMG:1* ]]; then record "$b" image ok ""; else record "$b" image fail "title: [$title]"; fi
  close_win "$w"; pkill -f "$SB/(ff|chrome)-image" 2>/dev/null; sleep 1
}

test_nemo() {
  local src="$SB/source/report cinnaclip.txt" dst="$SB/target"
  mkdir -p "$SB/source" "$dst"; echo hello >"$src"
  printf 'file://%s\n' "$(python3 -c 'import sys,urllib.parse;print(urllib.parse.quote(sys.argv[1]))' "$src")" \
    | xclip -selection clipboard -t text/uri-list -i; sleep 0.6
  nemo --no-desktop "$dst" >/dev/null 2>&1 &
  local w; w=$(wait_win nemo 30)
  [ -n "$w" ] || { record nemo files fail "did not open"; return; }
  sleep 2; xdotool windowactivate --sync "$w"; sleep 0.5
  paste_latest; sleep 1
  import -window root "$OUT/nemo.png" 2>/dev/null
  if [ -f "$dst/report cinnaclip.txt" ]; then record nemo files ok "copies the file"; else
    record nemo files fail "target: [$(ls "$dst")]"; fi
  close_win "$w"; pkill -f "nemo --no-desktop $dst" 2>/dev/null
}

# Closes only the OnlyOffice instances that were not in $1 (yours are left alone).
kill_new_flatpaks() {
  local inst
  for inst in $(flatpak ps --columns=instance,application 2>/dev/null | awk '$2 == "org.onlyoffice.desktopeditors" {print $1}'); do
    grep -qx "$inst" <<<"$1" || flatpak kill "$inst" 2>/dev/null
  done
}

# OnlyOffice (Flatpak), new text document, no network. The result is read by copying everything
# (Ctrl+A, Ctrl+C) inside the virtual X and looking at the clipboard.
test_onlyoffice() { # text|image
  local kind=$1 name="onlyoffice"; [ "$kind" = image ] && name="onlyoffice-img"
  local before; before=$(flatpak ps --columns=instance 2>/dev/null)
  flatpak run --unshare=network org.onlyoffice.desktopeditors --new:word >"$OUT/$name.log" 2>&1 &
  local w=""
  for _ in $(seq 1 300); do
    w=$(xdotool search --onlyvisible --name 'Document' 2>/dev/null | tail -1)
    [ -n "$w" ] && break; sleep 0.2
  done
  if [ -z "$w" ]; then
    record onlyoffice "$kind" fail "did not open"; import -window root "$OUT/$name.png" 2>/dev/null
    kill_new_flatpaks "$before"; return
  fi
  sleep 6; xdotool windowactivate --sync "$w"; sleep 0.5
  local t=""
  if [ "$kind" = text ]; then
    t=$(token onlyoffice); copy_text "$t"
  else
    convert -size 120x80 "gradient:#e01b24-#3584e4" "$SB/g-oo.png"
    xclip -selection clipboard -t image/png -i "$SB/g-oo.png"; sleep 0.8
  fi
  paste_latest; sleep 1
  import -window root "$OUT/$name.png" 2>/dev/null
  xdotool key ctrl+a; sleep 0.3; xdotool key ctrl+c; sleep 1
  if [ "$kind" = text ]; then
    local got; got=$(xclip -selection clipboard -o 2>/dev/null | tr -d '\r' | sed -e 's/[[:space:]]*$//')
    if [ "$got" = "$t" ]; then record onlyoffice text ok "instead of LibreOffice"; else record onlyoffice text fail "document: [$got]"; fi
  else
    local tg html
    tg=$(xclip -selection clipboard -t TARGETS -o 2>/dev/null | tr '\n' ' ')
    html=$(xclip -selection clipboard -t text/html -o 2>/dev/null)
    if [[ "$tg" == *image/* ]] || [[ "$html" == *"<img"* ]]; then record onlyoffice image ok ""; else
      record onlyoffice image fail "clipboard: [$tg]"; fi
  fi
  kill_new_flatpaks "$before"; sleep 1
}

echo "Pasting into real apps (Xvfb + Openbox)"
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
    onlyoffice) test_onlyoffice text ;;
    onlyoffice-img) test_onlyoffice image ;;
    *) echo "  ? unknown app: $app" ;;
  esac
done

"$BIN" --quit; sleep 0.3
rm -rf "$SB"
echo
if [ $fails -eq 0 ]; then echo "PASTE OK — table in $RESULTS"; else echo "PASTE: $fails failure(s) — see $RESULTS and the screenshots in $OUT/"; fi
exit $fails
