#!/usr/bin/env bash
# Creates, once, the key that signs the apt repository (ADR-034). To be run by the maintainer:
#   - the secret key stays in your gpg keyring, and goes to GitHub as the secret APT_SIGNING_KEY;
#   - the public one is saved in packaging/apt/ and travels inside the .deb;
#   - a backup is left in your home folder. Without it, if you lose the key, whoever has CinnaClip
#     installed stops getting updates until they install a new .deb by hand.
set -euo pipefail
cd "$(dirname "$0")/.."
PUBLIC=packaging/apt/cinnaclip-archive-keyring.asc
BACKUP="$HOME/cinnaclip-apt-key-BACKUP.asc"
NAME="CinnaClip apt repository <$(git config user.email)>"
command -v gh >/dev/null && gh auth status >/dev/null 2>&1 || { echo "Log in first: gh auth login"; exit 2; }
if grep -q "BEGIN PGP" "$PUBLIC" 2>/dev/null || gpg --list-secret-keys "$NAME" >/dev/null 2>&1; then
  echo "There is already a key. Replacing it would leave the current users without updates: nothing done."
  exit 1
fi
umask 077
# No passphrase: GitHub has to sign by itself. Only used for this.
gpg --batch --quiet --passphrase '' --quick-generate-key "$NAME" ed25519 sign never
FPR="$(gpg --list-secret-keys --with-colons "$NAME" | awk -F: '$1 == "fpr" {print $10; exit}')"
gpg --batch --armor --export-secret-keys "$FPR" >"$BACKUP"
gh secret set APT_SIGNING_KEY --repo abelrgr/cinnaclip <"$BACKUP"
gpg --armor --export "$FPR" >"$PUBLIC"; chmod 644 "$PUBLIC"
echo
echo "Done. Fingerprint: $FPR"
echo "Move $BACKUP to a safe place outside this computer (a password manager, for example) and delete it here."
