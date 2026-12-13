#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "$0")/.." && pwd)
destination="$root/assets/wordnet-2025"
scratch=$(mktemp -d "$root/assets/.wordnet.XXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
archive="$scratch/english-wordnet-2025.zip"
if [[ $# -gt 1 ]]; then
    echo "Usage: $0 [english-wordnet-2025.zip]" >&2
    exit 2
elif [[ $# -eq 1 ]]; then
    archive=$(realpath -- "$1")
else
    curl -fsSL --retry 2 https://en-word.net/downloads/english-wordnet-2025.zip -o "$archive"
fi

digest=38b16326159f51853626b7d24a44c453fa88ab33f06fce5ec8fc5996d1c2be93
printf '%s  %s\n' "$digest" "$archive" | sha256sum --check -
unzip -q "$archive" oewn2025/{index,data}.{noun,verb,adj,adv} oewn2025/{noun,verb,adj,adv}.exc -d "$scratch"
install -m644 "$root/assets/wordnet-2025-notice.txt" "$scratch/oewn2025/NOTICE.txt"
install -m644 "$root/assets/wordnet-2025-license.md" "$scratch/oewn2025/LICENSE.md"
if [[ -e "$destination" ]]; then
    echo "WordNet data already exists at $destination. Move the existing directory before preparing it again." >&2
    exit 1
fi
mv -T -- "$scratch/oewn2025" "$destination"
