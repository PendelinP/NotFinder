#!/usr/bin/env bash
# Regenerate packaging/AppIcon.icns and assets/logo.png from make_icon.swift.
#
#   ./packaging/icon/build_icon.sh
#
# Needs only the Xcode Command Line Tools (swift, sips, iconutil). Set
# ICON_WORK_DIR=<dir> to keep the rendered PNGs and the .iconset for inspection.

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"

if [ -n "${ICON_WORK_DIR:-}" ]; then
    WORK="$ICON_WORK_DIR"
    rm -rf "$WORK/AppIcon.iconset"
    mkdir -p "$WORK"
else
    WORK="$(mktemp -d "${TMPDIR:-/tmp}/notfinder-icon.XXXXXX")"
    trap 'rm -rf "$WORK"' EXIT
fi

echo "==> Rendering the 1024 px master and the README logo"
swift "$HERE/make_icon.swift" "$WORK/icon_1024.png"
swift "$HERE/make_icon.swift" "$WORK/logo_512.png" --logo --size 512

echo "==> Building the iconset"
ICONSET="$WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
    d=$((s * 2))
    sips -z "$s" "$s" "$WORK/icon_1024.png" --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
    if [ "$d" -eq 1024 ]; then
        cp "$WORK/icon_1024.png" "$ICONSET/icon_${s}x${s}@2x.png"
    else
        sips -z "$d" "$d" "$WORK/icon_1024.png" --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
    fi
done

iconutil --convert icns --output "$ROOT/packaging/AppIcon.icns" "$ICONSET"
mkdir -p "$ROOT/assets"
cp "$WORK/logo_512.png" "$ROOT/assets/logo.png"

echo "==> Wrote packaging/AppIcon.icns and assets/logo.png"
