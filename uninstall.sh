#!/usr/bin/env bash
# Uninstalls Canela. With --purge it also deletes the history and the configuration.
set -euo pipefail
cd "$(dirname "$0")"
"$HOME/.local/bin/canela" --quit 2>/dev/null || pkill -x canela 2>/dev/null || true
[ -x "$HOME/.local/bin/canela" ] && "$HOME/.local/bin/canela" --remove-shortcuts || true
rm -f "$HOME/.local/bin/canela" \
      "$HOME/.local/share/applications/io.github.canela.Canela.desktop" \
      "$HOME/.config/autostart/canela.desktop" \
      "$HOME"/.local/share/icons/hicolor/{scalable,16x16}/apps/io.github.canela.Canela.svg \
      "$HOME/.local/share/icons/hicolor/symbolic/apps/io.github.canela.Canela-symbolic.svg"
if [ "${1:-}" = "--purge" ]; then
  rm -rf "$HOME/.local/share/canela" "$HOME/.config/canela"
  echo "History and configuration deleted."
fi
echo "Canela uninstalled."
