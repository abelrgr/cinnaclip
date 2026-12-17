#!/usr/bin/env bash
# Instalador de Canela para Linux Mint / Cinnamon (instala solo para tu usuario, sin root
# salvo para dependencias que falten).
set -euo pipefail
cd "$(dirname "$0")"

APP_ID="io.github.canela.Canela"
PREFIX="$HOME/.local"
BIN="$PREFIX/bin/canela"

echo "==> Canela: instalación"
if [ "${XDG_SESSION_TYPE:-x11}" = "wayland" ]; then
  echo "AVISO: sesión Wayland detectada. Canela está pensado para Cinnamon en X11 (el modo"
  echo "       por defecto de Mint). En Wayland funcionará por XWayland con limitaciones."
fi

# 1) Binario: usar el precompilado si funciona en este sistema; si no, compilar.
if [ -x ./bin/canela ] && ./bin/canela --version >/dev/null 2>&1 && [ "${1:-}" != "--build" ]; then
  echo "==> Usando el binario precompilado (Mint 22.x / Ubuntu 24.04)"
  SRC=./bin/canela
else
  echo "==> Compilando desde el código fuente"
  missing=()
  for p in build-essential pkg-config libgtk-3-dev; do
    dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p")
  done
  if [ ${#missing[@]} -gt 0 ]; then
    echo "    Faltan paquetes: ${missing[*]}"
    sudo apt-get install -y "${missing[@]}"
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    echo "    Falta Rust. Instálalo con:  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    echo "    y vuelve a ejecutar ./install.sh"
    exit 1
  fi
  cargo build --release
  SRC=./target/release/canela
fi

# Fuente de emoji a color (viene con Mint, pero por si acaso).
dpkg -s fonts-noto-color-emoji >/dev/null 2>&1 || sudo apt-get install -y fonts-noto-color-emoji || true

pkill -x canela 2>/dev/null || true
install -Dm755 "$SRC" "$BIN"
echo "==> Instalado en $BIN"

# 2) Entrada de menú (también la usa el sistema para las notificaciones).
install -d "$PREFIX/share/applications"
cat > "$PREFIX/share/applications/$APP_ID.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Canela
GenericName=Portapapeles y emoji
Comment=Historial del portapapeles, selector de emoji y mapa de caracteres
Exec=$BIN --clipboard
Icon=edit-paste
Categories=Utility;
Keywords=clipboard;portapapeles;emoji;unicode;caracteres;
StartupNotify=false
DESK

# 3) Arranque automático al iniciar sesión.
install -d "$HOME/.config/autostart"
cat > "$HOME/.config/autostart/canela.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Canela
Comment=Gestor de portapapeles
Exec=$BIN
Icon=edit-paste
X-GNOME-Autostart-enabled=true
NoDisplay=true
DESK

# 4) Atajos de teclado de Cinnamon.
echo "==> Atajos de teclado:"
python3 ./packaging/shortcuts.py install "$BIN"

# 5) Arrancar ahora.
nohup "$BIN" >/dev/null 2>&1 &
disown || true
echo
echo "Listo. Canela ya está corriendo en segundo plano."
echo "Prueba Super+Shift+V. Los atajos se cambian en Configuración del sistema → Teclado → Atajos → Personalizados."
