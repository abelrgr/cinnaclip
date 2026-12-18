#!/usr/bin/env bash
# Prints the CHANGELOG.md section of the version in Cargo.toml; fails if there is none.
set -euo pipefail
cd "$(dirname "$0")/.."
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
notes="$(awk -v v="## $version" '/^## /{on = ($0 == v || index($0, v " ") == 1); next} on' CHANGELOG.md)"
[ -n "${notes//[[:space:]]/}" ] || { echo "CHANGELOG.md has no section for $version" >&2; exit 1; }
printf '%s\n' "$notes" | sed '/./,$!d'
