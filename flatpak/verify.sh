#!/usr/bin/env bash
# Run on a clean runner with the matching Freedesktop platform already installed.
set -euo pipefail

cd -- "$(dirname -- "$0")/.."
app=org.localtranslate.LocalTranslate
flatpak install --user --noninteractive --no-deps --no-related --bundle flatpak/Plain-Translate-x86_64.flatpak
permissions=$(flatpak info --user --show-permissions "$app")
printf '%s\n' "$permissions"
diff -u <(printf '%s\n' '[Context]' 'sockets=wayland;' | sort) \
    <(printf '%s\n' "$permissions" | sed '/^$/d' | sort)

# Verify the effective installed sandbox does not expose DRM device nodes.
flatpak run --user --command=sh "$app" -c 'test ! -e /dev/dri'

files=$(flatpak info --user --show-location "$app")/files
du -sb "$files"
stat -c 'installed_binary_bytes=%s' "$files/bin/local-translate"
data="$files/share/local-translate"
# Flatpak Builder strips both ELFs after staging. Check the installed Node
# against the exported ELF and every other pinned resource against the locks.
cmp flatpak/build/files/share/local-translate/firefox/node "$data/firefox/node"
cmp tools/translate.mjs "$data/firefox/translate.mjs"
diff -qr flatpak/payload/share/local-translate/wordnet-2025 "$data/wordnet-2025"
(
    cd "$data/firefox"
    awk '$2 != "node"' "$OLDPWD/tools/firefox-runtime.sha256" | sha256sum --check --quiet
    awk '{print $1 "  " $2}' "$OLDPWD/tools/firefox-models.lock" | sha256sum --check --quiet
)
result=$(dbus-run-session -- flatpak run --user --unshare=network "$app" --benchmark offline)
printf '%s\n' "$result"
grep -Fq '14:35' <<< "$result"
grep -Fq 'Wo ist der Bahnhof?' <<< "$result"
grep -Fq 'WordNet mice -> mouse' <<< "$result"
