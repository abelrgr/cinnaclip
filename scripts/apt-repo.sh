#!/usr/bin/env bash
# Builds the signed apt repository with the given packages (ADR-034). It is static: any web server will do.
#   scripts/apt-repo.sh OUTPUT-DIR package.deb...
# Signs with the secret key of packaging/apt/cinnaclip-archive-keyring.asc, which must be in the gpg
# keyring (or with the key in CINNACLIP_APT_KEYRING, for the tests).
# Requires: apt-utils gnupg
set -euo pipefail
OUT="$(realpath -m "$1")"; shift
debs=(); for d in "$@"; do debs+=("$(realpath "$d")"); done
cd "$(dirname "$0")/.."
KEYRING="${CINNACLIP_APT_KEYRING:-packaging/apt/cinnaclip-archive-keyring.asc}"
[ ${#debs[@]} -gt 0 ] || { echo "No packages given" >&2; exit 2; }
FPR="$(gpg --show-keys --with-colons "$KEYRING" | awk -F: '$1 == "fpr" {print $10; exit}')"
gpg --list-secret-keys "$FPR" >/dev/null 2>&1 || { echo "The secret key of $KEYRING ($FPR) is not in gpg" >&2; exit 1; }

# The output folder is emptied: never one of the project's.
git ls-files --error-unmatch "$OUT" >/dev/null 2>&1 && { echo "$OUT has files of the project" >&2; exit 2; }
rm -rf "$OUT"; mkdir -p "$OUT/pool" "$OUT/dists/stable/main/binary-amd64"
cp "${debs[@]}" "$OUT/pool/"
cp "$KEYRING" "$OUT/cinnaclip-archive-keyring.asc"
# The project's web page (site/) lives at the same address.
cp -r site/. "$OUT/"
sed -i "s/@FINGERPRINT@/$(sed 's/..../& /g; s/ $//' <<<"$FPR")/" "$OUT/index.html"
cd "$OUT"
apt-ftparchive packages pool >dists/stable/main/binary-amd64/Packages
gzip -9nk dists/stable/main/binary-amd64/Packages
apt-ftparchive -o APT::FTPArchive::Release::Origin=CinnaClip \
  -o APT::FTPArchive::Release::Label=CinnaClip \
  -o APT::FTPArchive::Release::Suite=stable \
  -o APT::FTPArchive::Release::Codename=stable \
  -o APT::FTPArchive::Release::Architectures=amd64 \
  -o APT::FTPArchive::Release::Components=main \
  release dists/stable >"$OUT/../release.tmp" && mv "$OUT/../release.tmp" dists/stable/Release
gpg --batch --yes --local-user "$FPR" --clearsign -o dists/stable/InRelease dists/stable/Release
gpg --batch --yes --local-user "$FPR" --armor --detach-sign -o dists/stable/Release.gpg dists/stable/Release
echo "Repository: $(grep -c '^Package:' dists/stable/main/binary-amd64/Packages) package(s), signed by $FPR"
