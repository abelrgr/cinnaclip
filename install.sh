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

# 1) Binario: siempre se compila desde el código (release), para no instalar un binario viejo.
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
cargo build --profile dist   # release con LTO completo (Cargo.toml)
SRC=./target/dist/canela

# Fuente de emoji a color (viene con Mint, pero por si acaso).
dpkg -s fonts-noto-color-emoji >/dev/null 2>&1 || sudo apt-get install -y fonts-noto-color-emoji || true

pkill -x canela 2>/dev/null || true
install -Dm755 "$SRC" "$BIN"
echo "==> Instalado en $BIN"

# Icono (tema hicolor del usuario). El touch hace que las apps abiertas vuelvan a leer la carpeta.
ICONS="$PREFIX/share/icons/hicolor"
(cd packaging/icons/hicolor && find . -name '*.svg' -exec install -Dm644 {} "$ICONS/{}" \;)
touch "$PREFIX/share/icons" "$ICONS"
if [ -f "$ICONS/icon-theme.cache" ]; then gtk-update-icon-cache -qtf "$ICONS" || true; fi

# 2) Entrada de menú (también la usa el sistema para las notificaciones).
install -d "$PREFIX/share/applications"
cat > "$PREFIX/share/applications/$APP_ID.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Canela
GenericName=Portapapeles y emoji
Comment=Historial del portapapeles, selector de emoji y mapa de caracteres
Exec=$BIN --clipboard
Icon=$APP_ID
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
Icon=$APP_ID
X-GNOME-Autostart-enabled=true
NoDisplay=true
DESK

# 4) Atajos de teclado de Cinnamon.
echo "==> Atajos de teclado:"
"$BIN" --setup-shortcuts "$BIN" || true   # no pisa atajos que ya existan: avisa

# 5) Arrancar ahora.
nohup "$BIN" >/dev/null 2>&1 &
disown || true
echo
echo "Listo. Canela ya está corriendo en segundo plano."
echo "Prueba Super+V. Los atajos se cambian en Configuración del sistema → Teclado → Atajos → Personalizados."
