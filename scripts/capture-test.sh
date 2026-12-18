#!/usr/bin/env bash
# Task 1.3: does CinnaClip save correctly what real apps copy? In Xvfb + Openbox with its own bus.
#   scripts/capture-test.sh [path-to-binary] [case ...]
#   cases: gnome-screenshot firefox-img nemo onlyoffice (default: those available)
# Flameshot is NOT tested here: it is single-instance per user (shared memory and a socket in /tmp),
# so the command could reach your session's Flameshot. It is tested by hand.
# Temporary HOME and profiles, no network; your session and history are not touched. Checks in the
# test DB which kind of item was saved. Leaves the table in target/capture/results.md.
# KeePassXC (not saving passwords) is covered by make e2e (scripts/e2e/copy-secret.py) and by hand.
set -uo pipefail
cd "$(dirname "$0")/.."

if [ -z "${CINNACLIP_CAPTURE_INNER:-}" ]; then
  for t in Xvfb openbox xdotool xclip convert sqlite3 dbus-run-session; do
    command -v "$t" >/dev/null || { echo "Missing '$t'. Run: make setup"; exit 2; }
  done
  DISP=":$(( 70 + RANDOM % 9 ))"
  Xvfb "$DISP" -screen 0 1280x800x24 >/dev/null 2>&1 &
  XPID=$!
  sleep 1
  CINNACLIP_CAPTURE_INNER=1 DISPLAY="$DISP" dbus-run-session --config-file="$PWD/scripts/e2e/session-bus.conf" \
    -- "$0" "$@" 2>/dev/null
  code=$?
  kill "$XPID" 2>/dev/null
  exit $code
fi

BIN="$(realpath "${1:-target/release/cinnaclip}")"; shift || true
OUT="$PWD/target/capture"; mkdir -p "$OUT"; rm -f "$OUT"/*.png
SB="$(mktemp -d /tmp/cinnaclip-capture.XXXXXX)"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile LANG=C.UTF-8 HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config" XDG_CACHE_HOME="$SB/cache"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
case "$BIN" in */debug/*) DB="$XDG_DATA_HOME/cinnaclip-dev/history.db" ;; *) DB="$XDG_DATA_HOME/cinnaclip/history.db" ;; esac

CASES=("$@")
if [ ${#CASES[@]} -eq 0 ]; then
  command -v gnome-screenshot >/dev/null && CASES+=(gnome-screenshot)
  command -v firefox >/dev/null && CASES+=(firefox-img)
  command -v nemo >/dev/null && CASES+=(nemo)
  flatpak info org.onlyoffice.desktopeditors >/dev/null 2>&1 && CASES+=(onlyoffice)
fi

openbox >/dev/null 2>&1 &
# Cinnamon's clipboard manager (owner of CLIPBOARD_MANAGER): keeps what is copied by apps that
# exit right away (gnome-screenshot). Without it, that image is lost in Xvfb.
if [ -x /usr/bin/csd-clipboard ]; then /usr/bin/csd-clipboard >"$OUT/csd-clipboard.log" 2>&1 & sleep 1; fi
CINNACLIP_DEBUG=1 "$BIN" >"$OUT/daemon.log" 2>&1 &
# "command []" is logged when the startup ends; the DB exists before that (slow machines).
for _ in $(seq 1 600); do grep -qF 'command []' "$OUT/daemon.log" && break; sleep 0.1; done
[ -f "$DB" ] || { echo "CinnaClip did not start; see $OUT/daemon.log"; exit 3; }
sleep 0.5

RESULTS="$OUT/results.md"
printf '| Source | Expected | Result | Detail |\n|---|---|---|---|\n' >"$RESULTS"
fails=0
record() { # source expected ok|fail detail
  local mark="✓"; [ "$3" = ok ] || { mark="✗"; fails=$((fails + 1)); }
  printf '  %s %-17s %-7s %s\n' "$mark" "$1" "$2" "$4"
  printf '| %s | %s | %s | %s |\n' "$1" "$2" "$mark" "$4" >>"$RESULTS"
}
q() { sqlite3 "$DB" "$1"; }
count() { q "select count(*) from items"; }
# After copying: did a new item of the expected kind arrive? (waits up to 10 s)
expect_new() { # source kind before [extra sql condition]
  local n="" last=""
  for _ in $(seq 1 50); do
    n=$(count); [ "$n" -gt "$3" ] && break; sleep 0.2
  done
  last=$(q "select kind || ' · ' || substr(content, 1, 60) from items order by created desc limit 1")
  local kind=${last%% · *}
  if [ "$n" -le "$3" ]; then record "$1" "$2" fail "nothing was saved (latest: [$last])"; return; fi
  if [ "$kind" != "$2" ]; then record "$1" "$2" fail "saved as [$last]"; return; fi
  if [ -n "${4:-}" ] && [ "$(q "select count(*) from items where $4")" = 0 ]; then
    record "$1" "$2" fail "unexpected content: [$last]"; return; fi
  if [ "$2" = image ]; then
    local f; f=$(q "select content from items where kind='image' order by created desc limit 1")
    [ -s "$f" ] || { record "$1" "$2" fail "missing PNG [$f]"; return; }
    last="image · $(identify -format '%wx%h' "$f" 2>/dev/null) PNG"
  fi
  record "$1" "$2" ok "$last"
}
wait_win() { # class-pattern seconds
  local w=""
  for _ in $(seq 1 $(( $2 * 5 ))); do
    w=$(xdotool search --onlyvisible --class "$1" 2>/dev/null | tail -1)
    [ -n "$w" ] && break; sleep 0.2
  done
  [ -n "$w" ] && xdotool windowactivate --sync "$w" 2>/dev/null
  echo "$w"
}

# A background with some content so the screenshots aren't an empty image.
xsetroot -solid '#3584e4' 2>/dev/null

test_gnome_screenshot() {
  local before; before=$(count)
  gnome-screenshot -c >"$OUT/gnome-screenshot.log" 2>&1 &
  local pid=$!
  expect_new "gnome-screenshot" image "$before"
  kill "$pid" 2>/dev/null
}

# Firefox: right click on an image → "Copy Image" (access key "y" in English).
test_firefox_img() {
  convert -size 200x120 "gradient:#e01b24-#3584e4" "$SB/photo.png"
  printf '<!doctype html><meta charset="utf-8"><title>IMG</title><body style="margin:0"><img src="photo.png" width="200" height="120">' >"$SB/img.html"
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
  [ -n "$w" ] || { record "firefox: copy image" image fail "did not open"; return; }
  for _ in $(seq 1 50); do xdotool getwindowname "$w" | grep -q '^IMG' && break; sleep 0.2; done
  sleep 2; xdotool windowactivate --sync "$w"
  # Position of the image: top left corner of the page content.
  local geo; geo=$(xdotool getwindowgeometry --shell "$w"); eval "$geo"
  local before; before=$(count)
  xdotool mousemove $((X + 100)) $((Y + 160)) click 3; sleep 1
  import -window root "$OUT/firefox-menu.png" 2>/dev/null
  xdotool key y
  expect_new "firefox: copy image" image "$before"
  xdotool key Escape; xdotool windowclose "$w" 2>/dev/null; pkill -f "$SB/ff" 2>/dev/null; sleep 1
}

# Nemo: select two files (one with a space and an ñ) and press Ctrl+C.
test_nemo() {
  local d="$SB/folder"; mkdir -p "$d"
  echo one >"$d/report año.txt"; echo two >"$d/notes.md"
  nemo --no-desktop "$d" >/dev/null 2>&1 &
  local w; w=$(wait_win nemo 30)
  [ -n "$w" ] || { record "nemo: copy files" file fail "did not open"; return; }
  sleep 2; xdotool windowactivate --sync "$w"; sleep 0.3
  local before; before=$(count)
  xdotool key ctrl+a; sleep 0.3; xdotool key ctrl+c
  expect_new "nemo: copy files" file "$before" "content like '%report%' and content like '%notes.md%'"
  import -window root "$OUT/nemo.png" 2>/dev/null
  local n; n=$(q "select content from items where kind='file' order by created desc limit 1" | wc -l)
  [ "$n" = 2 ] || record "nemo: copy files" "2 URIs" fail "$n were saved"
  xdotool windowclose "$w" 2>/dev/null; pkill -f "nemo --no-desktop $d" 2>/dev/null
}

# OnlyOffice (instead of LibreOffice): formatted text (bold) → saved as text.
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
  if [ -z "$w" ]; then record "onlyoffice: formatted text" text fail "did not open"; kill_new_onlyoffice "$before_inst"; return; fi
  sleep 6; xdotool windowactivate --sync "$w"; sleep 0.5
  xdotool key ctrl+b; xdotool type --delay 30 "Formatted text cinnaclip"; xdotool key ctrl+b; sleep 0.5
  local before; before=$(count)
  xdotool key ctrl+a; sleep 0.3; xdotool key ctrl+c
  expect_new "onlyoffice: formatted text" text "$before" "content like 'Formatted text cinnaclip%'"
  local tg; tg=$(xclip -selection clipboard -t TARGETS -o 2>/dev/null | tr '\n' ' ')
  echo "OnlyOffice targets: $tg" >>"$OUT/onlyoffice.log"
  import -window root "$OUT/onlyoffice.png" 2>/dev/null
  kill_new_onlyoffice "$before_inst"; sleep 1
}

echo "Capture from real apps (Xvfb + Openbox)"
for c in "${CASES[@]}"; do
  case "$c" in
    gnome-screenshot) test_gnome_screenshot ;;
    firefox-img) test_firefox_img ;;
    nemo) test_nemo ;;
    onlyoffice) test_onlyoffice ;;
    *) echo "  ? unknown case: $c" ;;
  esac
done

"$BIN" --quit; sleep 0.3
rm -rf "$SB"
echo
if [ $fails -eq 0 ]; then echo "CAPTURE OK — table in $RESULTS"; else echo "CAPTURE: $fails failure(s) — see $RESULTS, $OUT/daemon.log and the screenshots"; fi
exit $fails
