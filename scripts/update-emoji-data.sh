#!/usr/bin/env bash
# Regenera data/emoji.tsv desde la última versión de emojibase-data (npm).
#   scripts/update-emoji-data.sh [versión]    ej.: 18.0.0
set -euo pipefail
cd "$(dirname "$0")/.."
VER="${1:-latest}"
WORK=target/emojibase
rm -rf "$WORK" && mkdir -p "$WORK"
(cd "$WORK" && npm pack "emojibase-data@$VER" --silent >/dev/null && tar xzf emojibase-data-*.tgz)
python3 tools/gen_emoji.py "$WORK/package" data/emoji.tsv
echo "Revisa 'emoji_max_version' en config si el dataset trae emoji que tu fuente aún no dibuja."
