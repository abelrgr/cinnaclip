#!/usr/bin/env bash
# Prepares Linux Mint / Ubuntu for developing CinnaClip.
set -euo pipefail
PKGS=(build-essential pkg-config libgtk-3-dev          # build
      xvfb openbox xdotool xclip imagemagick x11-utils dbus-x11 sqlite3 python3-gi   # e2e
      fonts-noto-color-emoji python3 npm)               # runtime / emoji data
missing=()
for p in "${PKGS[@]}"; do dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p"); done
if [ ${#missing[@]} -gt 0 ]; then
  echo "Installing: ${missing[*]}"
  sudo apt-get install -y "${missing[@]}"
fi
if ! command -v rustup >/dev/null 2>&1; then
  echo "Install Rust: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"; exit 1
fi
rustup component add clippy rustfmt
command -v cargo-deb >/dev/null 2>&1 || echo "Optional, for 'make deb': cargo install cargo-deb"
echo "Done. Try: make check && make e2e"
