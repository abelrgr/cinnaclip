#!/usr/bin/env bash
# Regenerates data/emoji.tsv from the latest version of emojibase-data (npm).
#   scripts/update-emoji-data.sh [version]    e.g. 18.0.0
set -euo pipefail
cd "$(dirname "$0")/.."
VER="${1:-latest}"
WORK=target/emojibase
rm -rf "$WORK" && mkdir -p "$WORK"
(cd "$WORK" && npm pack "emojibase-data@$VER" --silent >/dev/null && tar xzf emojibase-data-*.tgz)
python3 tools/gen_emoji.py "$WORK/package" data/emoji.tsv
echo "Check 'emoji_max_version' in the config if the dataset has emoji your font can't draw yet."
