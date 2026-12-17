#!/usr/bin/env bash
# Desinstala Canela. Con --purge borra también el historial y la configuración.
set -euo pipefail
cd "$(dirname "$0")"
"$HOME/.local/bin/canela" --quit 2>/dev/null || pkill -x canela 2>/dev/null || true
[ -x "$HOME/.local/bin/canela" ] && "$HOME/.local/bin/canela" --remove-shortcuts || true
rm -f "$HOME/.local/bin/canela" \
      "$HOME/.local/share/applications/io.github.canela.Canela.desktop" \
      "$HOME/.config/autostart/canela.desktop"
if [ "${1:-}" = "--purge" ]; then
  rm -rf "$HOME/.local/share/canela" "$HOME/.config/canela"
  echo "Historial y configuración borrados."
fi
echo "Canela desinstalado."
