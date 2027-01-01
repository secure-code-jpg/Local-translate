#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "$0")/.." && pwd)
destination="$root/assets/wordnet-2026"
scratch=$(mktemp -d "$root/assets/.wordnet.XXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
archive="$scratch/english-wordnet-2026.zip"
if [[ $# -gt 1 ]]; then
    echo "Usage: $0 [english-wordnet-2026.zip]" >&2
    exit 2
elif [[ $# -eq 1 ]]; then
    archive=$(realpath -- "$1")
else
    curl -fsSL --retry 2 https://en-word.net/static/english-wordnet-2026.zip -o "$archive"
fi

digest=8a53511788bc8c93192bb4abb27a9a0bc257cebe09bfece2a1f6b364d350fb20
printf '%s  %s\n' "$digest" "$archive" | sha256sum --check -
unzip -q "$archive" oewn2026/{index,data}.{noun,verb,adj,adv} oewn2026/{noun,verb,adj,adv}.exc -d "$scratch"
{
    printf '%s\n' 'Open English WordNet 2026, standard WNDB edition' \
        'Source: https://en-word.net/static/english-wordnet-2026.zip' \
        'License: https://creativecommons.org/licenses/by/4.0/' \
        'Original notice from data.noun follows.'
    awk '/^[0-9]/{exit} {print}' "$scratch/oewn2026/data.noun"
} > "$scratch/oewn2026/NOTICE.txt"
install -m644 "$root/assets/wordnet-2026-license.md" "$scratch/oewn2026/LICENSE.md"
if [[ -e "$destination" ]]; then
    echo "WordNet data already exists at $destination. Move the existing directory before preparing it again." >&2
    exit 1
fi
mv -T -- "$scratch/oewn2026" "$destination"
