#!/usr/bin/env bash
# Outside Cinnamon, CinnaClip listens for its own global shortcuts (ADR-035): tries it with every window
# manager installed, in Xvfb, saying that the desktop is another one.
#   scripts/desktops-test.sh [path-to-binary]
set -uo pipefail
cd "$(dirname "$0")/.."
BIN="$(realpath "${1:-target/release/cinnaclip}")"
if [ -z "${CINNACLIP_WM:-}" ]; then
  code=0
  for wm in openbox metacity muffin xfwm4 marco kwin_x11; do
    command -v $wm >/dev/null || continue
    echo "Own shortcuts with $wm"
    DISP=":$(( 60 + RANDOM % 9 ))"
    Xvfb "$DISP" -screen 0 1280x800x24 +extension GLX >/dev/null 2>&1 & XPID=$!
    sleep 1
    CINNACLIP_WM=$wm DISPLAY="$DISP" timeout 120 dbus-run-session \
      --config-file="$PWD/scripts/e2e/session-bus.conf" -- "$0" "$BIN" 2>/dev/null || code=1
    kill "$XPID" 2>/dev/null; wait "$XPID" 2>/dev/null
  done
  exit $code
fi
SB="$(mktemp -d /tmp/cinnaclip-desktops.XXXXXX)"
export HOME="$SB" XDG_DATA_HOME="$SB/data" XDG_CONFIG_HOME="$SB/config" XDG_RUNTIME_DIR="$SB/run"
export NO_AT_BRIDGE=1 GSETTINGS_BACKEND=keyfile CANBERRA_DRIVER=null LIBGL_ALWAYS_SOFTWARE=1
export CINNACLIP_DEBUG=1 LANGUAGE=en XDG_CURRENT_DESKTOP=Other
mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
CFG="$XDG_CONFIG_HOME/cinnaclip/config.toml"
fails=0
check() { if [ "$2" = "$3" ]; then echo "  ✓ $1"; else echo "  ✗ $1 (expected: [$3], got: [$2])"; fails=$((fails + 1)); fi; }
visible() { [ -n "$(xdotool search --onlyvisible --name '^CinnaClip$' 2>/dev/null)" ] && echo yes || echo no; }
case $CINNACLIP_WM in muffin) muffin --x11 >/dev/null 2>&1 & ;; *) $CINNACLIP_WM >/dev/null 2>&1 & ;; esac
for _ in $(seq 1 100); do xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | grep "window id" >/dev/null && break; sleep 0.2; done
sleep 1
# Another program that already has Ctrl+Super+C (the character map).
python3 -c '
import ctypes, time
x = ctypes.CDLL("libX11.so.6"); x.XOpenDisplay.restype = ctypes.c_void_p
d = ctypes.c_void_p(x.XOpenDisplay(None)); root = x.XDefaultRootWindow(d)
x.XGrabKey(d, x.XKeysymToKeycode(d, ctypes.c_ulong(0x63)), 4 | 64, ctypes.c_ulong(root), 0, 1, 1); x.XSync(d, 0)
time.sleep(100)' & OTHER=$!
sleep 1
"$BIN" >"$SB/log" 2>&1 & sleep 2.5
check "registers the free ones and reports the taken one" "$(grep -o 'grab: .*' "$SB/log" | head -1)" "grab: 3 shortcuts, 1 taken"
check "doesn't touch Cinnamon's settings" "$(grep -c cinnaclip "$XDG_CONFIG_HOME/glib-2.0/settings/keyfile" 2>/dev/null || true)" "$([ -f "$XDG_CONFIG_HOME/glib-2.0/settings/keyfile" ] && echo 0)"
printf 'hello' | xclip -selection clipboard -i; sleep 0.6
scripts/e2e/entry.py Target >"$SB/out" & EPID=$!
for _ in $(seq 1 50); do [ "$(xdotool getactivewindow getwindowname 2>/dev/null)" = Target ] && break; sleep 0.2; done; sleep 0.5

xdotool key super+v; sleep 1
check "Super+V opens the clipboard" "$(visible)" "yes"
xdotool key Return; sleep 1; xdotool key Return; sleep 0.5
check "and it pastes into the previous window" "$(cat "$SB/out")" "hello"
xdotool key super+v; sleep 0.8; xdotool key super+v; sleep 0.6
check "Super+V again closes it" "$(visible)" "no"
xdotool keydown super keydown v; sleep 1.6; xdotool keyup v keyup super; sleep 0.5
check "held down, it counts as one press" "$(visible)" "yes"
xdotool key Escape; sleep 0.4; xdotool key Num_Lock; sleep 0.2; xdotool key super+v; sleep 0.8
check "also with Num Lock on" "$(visible)" "yes"
xdotool key Escape; sleep 0.4; xdotool key Num_Lock; sleep 0.2

"$BIN" --preferences shortcuts; sleep 1.2
xdotool windowactivate --sync "$(xdotool search --onlyvisible --name 'CinnaClip Preferences' | head -1)"; sleep 0.3
xdotool key Return; sleep 0.4; xdotool key ctrl+alt+h; sleep 0.8
check "a new combination is saved" "$(grep -cE -- '^"?--clipboard"? = "<Primary><Alt>h"' "$CFG")" "1"
xdotool key alt+F4; sleep 0.6; xdotool key ctrl+alt+h; sleep 0.8
check "and works right away" "$(visible)" "yes"
xdotool key Escape; sleep 0.4; xdotool key super+v; sleep 0.6
check "the old one no longer does" "$(visible)" "no"
check "--setup-shortcuts explains it" "$("$BIN" --setup-shortcuts | grep -c "isn't a Cinnamon session")" "1"
"$BIN" --quit; kill "$OTHER" "$EPID" 2>/dev/null; [ $fails -gt 0 ] && grep -E "grab|command" "$SB/log" | tail -12
rm -rf "$SB"; exit $((fails > 0))
