#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "$0")/.."
binary=${1:-target/release/local-translate}
app_id=org.localtranslate.LocalTranslate
if [[ -e flatpak/payload ]]; then
    echo 'Move the previous flatpak/payload before staging a new build.' >&2
    exit 1
fi
scratch=$(mktemp -d flatpak/.stage.XXXXXX)
trap 'rm -rf -- "$scratch"' EXIT
payload="$scratch/payload"
data="$payload/share/local-translate"
install -Dm755 "$binary" "$payload/bin/local-translate"
install -Dm644 "flatpak/$app_id.desktop" "$payload/share/applications/$app_id.desktop"
install -Dm644 "flatpak/$app_id.metainfo.xml" "$payload/share/metainfo/$app_id.metainfo.xml"
install -Dm644 "assets/$app_id.svg" "$payload/share/icons/hicolor/scalable/apps/$app_id.svg"
mkdir -p "$data/licenses"
install -m644 THIRD_PARTY_NOTICES.md "$data/"
install -m644 LICENSE vendor/egui-winit/LICENSE-* licenses/Plain-RSS-GPL-3.0.txt "$data/licenses/"
mkdir -p "$data/wordnet-2025"
for part in noun verb adj adv; do
    install -m644 assets/wordnet-2025/{index."$part",data."$part","$part".exc} "$data/wordnet-2025/"
done
install -m644 assets/wordnet-2025/{NOTICE.txt,LICENSE.md} "$data/wordnet-2025/"
firefox="$data/firefox"
install -Dm644 tools/translate.mjs "$firefox/translate.mjs"
while read -r digest file path; do
    # The clean CI workspace keeps these immutable through export. Local
    # builds keep an independent snapshot even if assets are later changed.
    if [[ ${GITHUB_ACTIONS:-} == true ]]; then
        mkdir -p "$firefox/${file%/*}"
        ln "assets/firefox/$file" "$firefox/$file"
    else
        install -Dm644 "assets/firefox/$file" "$firefox/$file"
    fi
done < tools/firefox-models.lock
while read -r digest file; do
    install -Dm644 "assets/firefox/$file" "$firefox/$file"
done < tools/firefox-runtime.sha256
chmod 755 "$firefox/node"
(
    cd "$firefox"
    sha256sum --check --quiet < "$OLDPWD/tools/firefox-runtime.sha256"
    awk '{print $1 "  " $2}' "$OLDPWD/tools/firefox-models.lock" | sha256sum --check --quiet
)
mv -T "$payload" flatpak/payload
