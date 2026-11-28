#!/usr/bin/env bash
# Packs/unpacks the raw EDA extraction output between data/<version>/ (the
# working copy tools/generate_openapi.py reads, gitignored) and
# data/<version>.tar.zst (the tracked, compressed form -- roughly 50x smaller
# than the ~30 MB of JSON/text each version produces).
#
# Usage:
#   scripts/data_archive.sh unpack [version...]   # default: every *.tar.zst present
#   scripts/data_archive.sh pack   [version...]   # default: every data/<version>/ dir
#
# `unpack` skips a version whose data/<version>/ already exists, so it is
# safe to call unconditionally before generation. Requires `zstd` and `tar`.

set -euo pipefail
cd "$(dirname "$0")/.."

command -v zstd >/dev/null 2>&1 || { echo "error: zstd is required" >&2; exit 1; }

mode="${1:-}"
shift || true

versions=("$@")
if [ ${#versions[@]} -eq 0 ]; then
  case "$mode" in
    unpack) for f in data/*.tar.zst; do [ -e "$f" ] && versions+=("$(basename "$f" .tar.zst)"); done ;;
    pack) for d in data/*/; do [ -d "$d" ] && versions+=("$(basename "$d")"); done ;;
  esac
fi

case "$mode" in
  unpack)
    for v in "${versions[@]}"; do
      if [ -d "data/$v" ]; then
        echo "data/$v already present, skipping"
        continue
      fi
      echo "unpacking data/$v.tar.zst"
      zstd -dc "data/$v.tar.zst" | tar -xf - -C data
    done
    ;;
  pack)
    for v in "${versions[@]}"; do
      echo "packing data/$v -> data/$v.tar.zst"
      # COPYFILE_DISABLE/--no-xattrs keep macOS metadata (._* files,
      # quarantine xattrs) out of the archive so it is byte-stable across hosts.
      COPYFILE_DISABLE=1 tar --no-xattrs -cf - -C data "$v" | zstd -q -19 -T0 -f -o "data/$v.tar.zst"
    done
    ;;
  *)
    echo "usage: $0 {pack|unpack} [version...]" >&2
    exit 2
    ;;
esac
