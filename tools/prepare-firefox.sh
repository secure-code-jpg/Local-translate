#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "$0")/.." && pwd)
destination="$root/assets/firefox"
scratch=$(mktemp -d "$root/assets/.firefox.XXXXXX")
trap 'rm -rf -- "$scratch"' EXIT

download() {
    curl -fsSL --retry 3 --max-time 180 --max-filesize 134217728 "$1" -o "$scratch/download"
    printf '%s  %s\n' "$2" "$scratch/download" | sha256sum --check --status
}

if [[ ! -e "$destination" ]]; then
    mkdir -p "$scratch/runtime/bergamot"
    cd "$scratch/runtime"
    download https://registry.npmjs.org/node-linux-x64/-/node-linux-x64-24.22.3.tgz \
        6d747cda21df616c78e9ed4f8a816cbacd25f24c1abb4d9aa26773d000e24bd9
    tar -xzf "$scratch/download" --strip-components=1 package/bin/node package/LICENSE
    mv bin/node node
    mv LICENSE NODE-LICENSE
    download https://registry.npmjs.org/@browsermt/bergamot-translator/-/bergamot-translator-0.4.9.tgz \
        9011be93222d839d7448ffdf00549d53ce8f541fd782ffc79779d1756397c41f
    tar -xzf "$scratch/download" --strip-components=1 -C bergamot \
        package/package.json package/worker/translator-worker.js \
        package/worker/bergamot-translator-worker.js package/worker/bergamot-translator-worker.wasm
    # The package exports ESM but the worker uses CommonJS require().
    echo '{"type":"commonjs"}' > bergamot/worker/package.json
    download https://raw.githubusercontent.com/mozilla/firefox-translations-models/e7957fc407441a5e3e35bbcbf9d60d9b35764618/LICENSE \
        1f256ecad192880510e84ad60474eab7589218784b9a50bc7ceee34c2b91f1d5
    cp "$scratch/download" MPL-2.0
    mv -T "$scratch/runtime" "$destination"
fi

cd "$destination"
install -m644 "$root/tools/translate.mjs" translate.mjs
base=https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data
# Opposite directions sometimes share a vocabulary. Only reuse verified bytes.
declare -A verified
while read -r digest file path; do
    if [[ -f "$file" ]] && printf '%s  %s\n' "$digest" "$file" | sha256sum --check --status; then
        verified[$digest]=$file
        continue
    fi
    mkdir -p "${file%/*}"
    if [[ -v verified[$digest] ]]; then
        cp --reflink=auto -- "${verified[$digest]}" "$scratch/model"
    else
        echo "Preparing $file"
        curl -fsSL --retry 3 --max-time 180 --max-filesize 134217728 "$base/$path" -o "$scratch/download"
        gzip -dc "$scratch/download" | head -c 134217728 > "$scratch/model"
    fi
    printf '%s  %s\n' "$digest" "$scratch/model" | sha256sum --check --status
    mv -T "$scratch/model" "$file"
    verified[$digest]=$file
done < "$root/tools/firefox-models.lock"
sha256sum --check "$root/tools/firefox-runtime.sha256"
