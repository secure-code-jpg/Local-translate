#!/usr/bin/env bash
set -euo pipefail

app_id=org.localtranslate.Feasibility

check_permissions() {
    local source="$1"
    local metadata="$2"
    if ! awk '
        /^\[(Session Bus Policy|System Bus Policy|A11y Bus Policy|USB Devices|Policy .*)\]$/ {
            unexpected = 1
        }
        /^\[Context\]$/ { context = 1; sections++; next }
        /^\[/ { context = 0 }
        context && /^sockets=wayland;$/ { wayland++; next }
        context && /^devices=dri;$/ { dri++; next }
        context && NF && $0 !~ /^#/ { unexpected = 1 }
        END { exit !(sections == 1 && wayland == 1 && dri == 1 && !unexpected) }
    ' <<< "$metadata"; then
        printf '%s permissions differ from Wayland and DRI. Inspect the package and Flatpak overrides.\n' "$source" >&2
        return 1
    fi
    printf '%s permissions verified (Wayland and DRI).\n' "$source"
}

uname -srm
flatpak --version
flatpak info --user --show-runtime --show-commit "$app_id"

manifest_metadata=$(flatpak info --user --show-permissions "$app_id")
check_permissions "Declared" "$manifest_metadata"

sandbox_metadata=$(flatpak run --user --command=cat "$app_id" /.flatpak-info)
check_permissions "Effective sandbox" "$sandbox_metadata"

exec flatpak run --user \
    --env=LD_LIBRARY_PATH=/app/lib \
    --env=OPENVINO_TELEMETRY_OPTOUT=1 \
    --env=OCL_ICD_VENDORS=/app/etc/OpenCL/vendors \
    "$app_id" compare /app/share/hy-mt2
