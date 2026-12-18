#!/usr/bin/env bash
# Uninstalls CinnaClip. With --purge it also deletes the history and the configuration.
set -euo pipefail
cd "$(dirname "$0")"
"$HOME/.local/bin/cinnaclip" --quit 2>/dev/null || pkill -x cinnaclip 2>/dev/null || true
[ -x "$HOME/.local/bin/cinnaclip" ] && "$HOME/.local/bin/cinnaclip" --remove-shortcuts || true
rm -f "$HOME/.local/bin/cinnaclip" \
      "$HOME/.local/share/applications/io.github.abelrgr.CinnaClip.desktop" \
      "$HOME/.config/autostart/cinnaclip.desktop" \
      "$HOME"/.local/share/icons/hicolor/{scalable,16x16}/apps/io.github.abelrgr.CinnaClip.svg \
      "$HOME/.local/share/icons/hicolor/symbolic/apps/io.github.abelrgr.CinnaClip-symbolic.svg"
if [ "${1:-}" = "--purge" ]; then
  rm -rf "$HOME/.local/share/cinnaclip" "$HOME/.config/cinnaclip"
  echo "History and configuration deleted."
fi
echo "CinnaClip uninstalled."
