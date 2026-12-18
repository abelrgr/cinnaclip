#!/usr/bin/env bash
# Tries the apt repository in a clean Ubuntu 24.04 with Docker, with a throwaway key: installs one
# version from its .deb, publishes a newer one, updates, and checks that tampering is rejected.
#   scripts/apt-repo-test.sh [path-to.deb]      (default: the newest in target/debian)
set -uo pipefail
cd "$(dirname "$0")/.."
if [ "${1:-}" != --inside ]; then
  command -v docker >/dev/null || { echo "Missing docker"; exit 2; }
  DEB="$(realpath "${1:-$(ls -t target/debian/*.deb | head -1)}")"
  echo "apt repository in a clean Ubuntu 24.04: $(basename "$DEB")"
  exec docker run --rm -v "$DEB:/tmp/built.deb:ro" -v "$PWD:/src:ro" ubuntu:24.04 /src/scripts/apt-repo-test.sh --inside
fi

export DEBIAN_FRONTEND=noninteractive GNUPGHOME=/tmp/gpg
fails=0
check() { if [ "$2" = "$3" ]; then echo "  ✓ $1"; else echo "  ✗ $1 (expected: [$3], got: [$2])"; fails=$((fails + 1)); fi; }
version() { dpkg-query -W -f '${Version}' cinnaclip 2>/dev/null; }
apt-get update -qq >/dev/null; apt-get install -y -qq --no-install-recommends apt-utils gnupg python3 >/dev/null 2>&1
mkdir -m 700 "$GNUPGHOME"
gpg --batch --quiet --passphrase '' --quick-generate-key "Test <test@example.org>" ed25519 sign 1d 2>/dev/null
gpg --armor --export >/tmp/test.asc
export CINNACLIP_APT_KEYRING=/tmp/test.asc

# The same package with the test key and address, as versions 1 and 2.
check "the package brings the source and the key" "$(dpkg-deb -c /tmp/built.deb | grep -cE 'sources.list.d/cinnaclip.list|keyrings/cinnaclip-archive-keyring.asc')" "2"
repack() { # version
  rm -rf /tmp/p; dpkg-deb -R /tmp/built.deb /tmp/p
  sed -i "s/^Version: .*/Version: $1/" /tmp/p/DEBIAN/control
  cp /tmp/test.asc /tmp/p/usr/share/keyrings/cinnaclip-archive-keyring.asc
  sed -i 's#https://abelrgr.github.io/cinnaclip#http://localhost:8000#' /tmp/p/etc/apt/sources.list.d/cinnaclip.list
  rm -f /tmp/p/DEBIAN/md5sums; dpkg-deb -b /tmp/p "/tmp/cinnaclip_$1_amd64.deb" >/dev/null
}
repack 9.0.1-1; repack 9.0.2-1
/src/scripts/apt-repo.sh /tmp/www /tmp/cinnaclip_9.0.1-1_amd64.deb >/dev/null 2>&1 || fails=$((fails + 1))
python3 -m http.server 8000 -d /tmp/www >/dev/null 2>&1 & sleep 1

apt-get install -y -qq --no-install-recommends /tmp/cinnaclip_9.0.1-1_amd64.deb >/dev/null 2>&1
check "installs version 1 from the .deb" "$(version)" "9.0.1-1"
check "apt update has no warnings" "$(apt-get update 2>&1 | grep -E '^(W|E):')" ""
check "nothing to update yet" "$(apt list --upgradable 2>/dev/null | grep -c cinnaclip)" "0"

/src/scripts/apt-repo.sh /tmp/www2 /tmp/cinnaclip_9.0.1-1_amd64.deb /tmp/cinnaclip_9.0.2-1_amd64.deb >/dev/null 2>&1
rm -rf /tmp/www/*; cp -r /tmp/www2/* /tmp/www/
apt-get update -qq 2>/dev/null
check "version 2 shows up as an update" "$(apt list --upgradable 2>/dev/null | grep -c 'cinnaclip.*9.0.2')" "1"
apt-get upgrade -y -qq >/dev/null 2>&1
check "and apt upgrade installs it" "$(version)" "9.0.2-1"
check "comes from the repository" "$(apt-cache policy cinnaclip | grep -c 'localhost:8000 stable/main')" "2"

# Someone without the key swaps the package, or edits the signed index.
echo x >>/tmp/www/pool/cinnaclip_9.0.2-1_amd64.deb
check "a swapped package is rejected" "$(mkdir /tmp/dl; cd /tmp/dl; apt-get clean; apt-get download cinnaclip 2>&1 | grep -ciE 'mismatch|unexpected size|failed' | sed 's/^[1-9].*/yes/')" "yes"
sed -i 's/^Label: .*/Label: Tampered/' /tmp/www/dists/stable/InRelease; rm /tmp/www/dists/stable/Release.gpg
rm -rf /var/lib/apt/lists/localhost*
check "a tampered index is rejected" "$(apt-get update 2>&1 | grep -ciE 'BADSIG|not signed|invalid' | sed 's/^[1-9].*/yes/')" "yes"

apt-get purge -y -qq cinnaclip >/dev/null 2>&1
check "purging removes the source and the key" "$(ls /etc/apt/sources.list.d/cinnaclip.list /usr/share/keyrings/cinnaclip* 2>/dev/null)" ""
[ $fails -eq 0 ] && echo "APT REPOSITORY OK" || echo "APT REPOSITORY: $fails failure(s)"
exit $((fails > 0))
