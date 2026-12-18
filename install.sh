#!/usr/bin/env bash
# CinnaClip installer for Linux Mint / Cinnamon (installs only for your user, without root
# except for missing dependencies).
set -euo pipefail
cd "$(dirname "$0")"

APP_ID="io.github.abelrgr.CinnaClip"
PREFIX="$HOME/.local"
BIN="$PREFIX/bin/cinnaclip"

echo "==> CinnaClip: installation"
if [ "${XDG_SESSION_TYPE:-x11}" = "wayland" ]; then
  echo "WARNING: Wayland session detected. CinnaClip is designed for Cinnamon on X11 (Mint's"
  echo "         default). On Wayland it will run through XWayland with limitations."
fi

# 1) Binary: always built from source (release), so that an old binary is never installed.
echo "==> Building from source"
missing=()
for p in build-essential pkg-config libgtk-3-dev; do
  dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p")
done
if [ ${#missing[@]} -gt 0 ]; then
  echo "    Missing packages: ${missing[*]}"
  sudo apt-get install -y "${missing[@]}"
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "    Rust is missing. Install it with:  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  echo "    and run ./install.sh again"
  exit 1
fi
cargo build --profile dist   # release with full LTO (Cargo.toml)
SRC=./target/dist/cinnaclip

# Color emoji font (comes with Mint, but just in case).
dpkg -s fonts-noto-color-emoji >/dev/null 2>&1 || sudo apt-get install -y fonts-noto-color-emoji || true

pkill -x cinnaclip 2>/dev/null || true

# The app used to be called Canela: close it and remove its files. CinnaClip adopts the history and
# the configuration by itself, and --setup-shortcuts (below) replaces the old shortcuts.
if [ -x "$PREFIX/bin/canela" ] || pgrep -x canela >/dev/null; then
  echo "==> Replacing Canela (the app's old name); your history and settings are kept"
  "$PREFIX/bin/canela" --quit 2>/dev/null || true
  sleep 1
  pkill -x canela 2>/dev/null || true
  OLD=io.github.canela.Canela
  rm -f "$PREFIX/bin/canela" "$PREFIX/share/applications/$OLD.desktop" \
        "$HOME/.config/autostart/canela.desktop" \
        "$PREFIX"/share/icons/hicolor/{scalable,16x16}/apps/$OLD.svg \
        "$PREFIX/share/icons/hicolor/symbolic/apps/$OLD-symbolic.svg"
fi
install -Dm755 "$SRC" "$BIN"
echo "==> Installed at $BIN"

# Icon (user's hicolor theme). The touch makes open apps read the folder again.
ICONS="$PREFIX/share/icons/hicolor"
(cd packaging/icons/hicolor && find . -name '*.svg' -exec install -Dm644 {} "$ICONS/{}" \;)
touch "$PREFIX/share/icons" "$ICONS"
if [ -f "$ICONS/icon-theme.cache" ]; then gtk-update-icon-cache -qtf "$ICONS" || true; fi

# 2) Menu entry (the system also uses it for notifications).
install -d "$PREFIX/share/applications"
cat > "$PREFIX/share/applications/$APP_ID.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=CinnaClip
GenericName=Clipboard and emoji
GenericName[es]=Portapapeles y emoji
Comment=Clipboard history, emoji picker and character map
Comment[es]=Historial del portapapeles, selector de emoji y mapa de caracteres
Exec=$BIN --clipboard
Icon=$APP_ID
Categories=Utility;
Keywords=clipboard;emoji;unicode;characters;
Keywords[es]=clipboard;portapapeles;emoji;unicode;caracteres;
StartupNotify=false
DESK

# 3) Autostart at login.
install -d "$HOME/.config/autostart"
cat > "$HOME/.config/autostart/cinnaclip.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=CinnaClip
Comment=Clipboard manager
Comment[es]=Gestor de portapapeles
Exec=$BIN
Icon=$APP_ID
X-GNOME-Autostart-enabled=true
NoDisplay=true
DESK

# 4) Cinnamon keyboard shortcuts.
echo "==> Keyboard shortcuts:"
"$BIN" --setup-shortcuts "$BIN" || true   # doesn't overwrite existing shortcuts: it reports them

# 5) Start now.
nohup "$BIN" >/dev/null 2>&1 &
disown || true
echo
echo "Done. CinnaClip is now running in the background."
echo "Try Super+V. Change the shortcuts in System Settings → Keyboard → Shortcuts → Custom Shortcuts."
