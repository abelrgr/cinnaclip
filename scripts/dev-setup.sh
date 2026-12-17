#!/usr/bin/env bash
# Prepara Linux Mint / Ubuntu para desarrollar Canela.
set -euo pipefail
PKGS=(build-essential pkg-config libgtk-3-dev          # compilar
      xvfb openbox xdotool xclip imagemagick zenity dbus-x11 sqlite3 python3-gi   # e2e
      fonts-noto-color-emoji python3 npm)               # runtime / datos de emoji
missing=()
for p in "${PKGS[@]}"; do dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p"); done
if [ ${#missing[@]} -gt 0 ]; then
  echo "Instalando: ${missing[*]}"
  sudo apt-get install -y "${missing[@]}"
fi
if ! command -v rustup >/dev/null 2>&1; then
  echo "Instala Rust: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"; exit 1
fi
rustup component add clippy rustfmt
command -v cargo-deb >/dev/null 2>&1 || echo "Opcional, para 'make deb': cargo install cargo-deb"
echo "Listo. Prueba: make check && make e2e"
