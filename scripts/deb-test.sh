#!/usr/bin/env bash
# Installs the .deb in a clean Ubuntu 24.04 (the base of Linux Mint 22) with Docker, starts the app for
# the first time there and removes the package. Your system is not touched.
#   scripts/deb-test.sh [path-to.deb]      (default: the newest in target/debian)
set -uo pipefail
cd "$(dirname "$0")/.."
if [ "${1:-}" != --inside ]; then
  command -v docker >/dev/null || { echo "Missing docker"; exit 2; }
  DEB="$(realpath "${1:-$(ls -t target/debian/*.deb | head -1)}")"
  echo "Package in a clean Ubuntu 24.04: $(basename "$DEB")"
  exec docker run --rm -v "$DEB:/tmp/cinnaclip.deb:ro" -v "$PWD/scripts:/src/scripts:ro" \
    ubuntu:24.04 /src/scripts/deb-test.sh --inside
fi

export DEBIAN_FRONTEND=noninteractive
fails=0
check() { if [ "$2" = "$3" ]; then echo "  ✓ $1"; else echo "  ✗ $1 (expected: [$3], got: [$2])"; fails=$((fails + 1)); fi; }
files() { find / -xdev -iname "*cinnaclip*" -not -path "/proc/*" -not -path "/tmp/*" -not -path "/root/*" 2>/dev/null; }

apt-get update -qq >/dev/null
# Only the package and what it declares: a missing dependency must show up here.
apt-get install -y -qq --no-install-recommends /tmp/cinnaclip.deb >/tmp/apt.log 2>&1
check "installs with apt" "$?" "0"
check "no missing libraries" "$(ldd /usr/bin/cinnaclip | grep -c 'not found')" "0"
check "version matches the package" "$(cinnaclip --version)" "CinnaClip $(dpkg-query -W -f '${Version}' cinnaclip | sed 's/-.*//')"

# Read from the package: the Ubuntu image doesn't install /usr/share/doc.
licenses="$(dpkg-deb --fsys-tarfile /tmp/cinnaclip.deb | tar -xO ./usr/share/doc/cinnaclip/THIRD-PARTY-LICENSES 2>/dev/null)"
check "includes the licenses of what it contains" \
  "$(grep -cE '^(nucleo-matcher|gtk|rusqlite|ksni) [0-9]|^emojibase' <<<"$licenses")" "5"

# The screen, the bus and Cinnamon's shortcut schemas: what a Mint desktop already has.
apt-get install -y -qq --no-install-recommends xvfb xauth dbus cinnamon-desktop-data libglib2.0-bin \
  desktop-file-utils librsvg2-common adwaita-icon-theme >/tmp/apt2.log 2>&1 || { tail -5 /tmp/apt2.log; exit 1; }
for f in /usr/share/applications/*CinnaClip.desktop /etc/xdg/autostart/cinnaclip.desktop; do
  check "valid: $(basename "$f")" "$(desktop-file-validate "$f" 2>&1)" ""
  check "  and its program exists" "$(command -v "$(sed -n 's/^Exec=\([^ ]*\).*/\1/p' "$f")")" "/usr/bin/cinnaclip"
done
export HOME=/root GSETTINGS_BACKEND=keyfile NO_AT_BRIDGE=1 CINNACLIP_DEBUG=1 XDG_RUNTIME_DIR=/tmp/run LANGUAGE=en
mkdir -p -m 700 "$XDG_RUNTIME_DIR"
xvfb-run -a dbus-run-session --config-file=/src/scripts/e2e/session-bus.conf -- bash -c '
  cinnaclip >/tmp/app.log 2>&1 & sleep 4; cinnaclip --clipboard; sleep 1; kill -0 $! && touch /tmp/alive
  KB=org.cinnamon.desktop.keybindings
  for id in $(gsettings get $KB custom-list | tr -d "[],\047" | sed "s/^@as //"); do
    gsettings get "$KB.custom-keybinding:/org/cinnamon/desktop/keybindings/custom-keybindings/$id/" command
  done >/tmp/shortcuts
  cinnaclip --quit' 2>/dev/null
check "starts and keeps running" "$([ -f /tmp/alive ] && echo yes)" "yes"
check "opens its window" "$(grep -c 'position: pointer' /tmp/app.log)" "1"
check "finds its own icon" "$(grep -c 'icon: own' /tmp/app.log)" "1"
check "first run: registers the 4 shortcuts" "$(grep -c '/usr/bin/cinnaclip --' /tmp/shortcuts)" "4"

apt-get purge -y -qq cinnaclip >/dev/null 2>&1
check "purging leaves no files" "$(files)" ""
[ $fails -eq 0 ] && echo "PACKAGE OK" || { echo "PACKAGE: $fails failure(s)"; tail -5 /tmp/apt.log /tmp/app.log; }
exit $((fails > 0))
