#!/bin/sh
# Renders mockups to out/ as 2360 x 1480 PNGs with transparent corners.
#
#   docs/mockups/shoot.sh drop-stack                # every frame
#   docs/mockups/shoot.sh drop-stack A5-result      # only these frames
#
# Needs Google Chrome (or CHROME=/path/to/chromium) and Xcode's command line
# tools. build/ holds the icons; delete it to make them again.
set -eu
cd "$(dirname "$0")"
page=${1:?"usage: shoot.sh <page> [frame...]"}
page=${page%.html}
shift
[ -f "$page.html" ] || { echo "No $page.html in docs/mockups" >&2; exit 1; }
chrome=${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}

mkdir -p build out
if [ ! -d build/icons ]; then
    mkdir build/icons.new
    swift icons.swift build/icons.new
    mv build/icons.new build/icons
fi
# The app's own SVG icons, inlined so they take the text color.
{
    echo 'const GLYPHS = {'
    for svg in ../../crates/notfinder/icons/*.svg; do
        printf '"%s": `%s`,\n' "$(basename "$svg" .svg)" "$(sed 's/#000/currentColor/g' "$svg")"
    done
    echo '};'
} > build/glyphs.js

profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT
run_chrome() {
    "$chrome" --headless=new --disable-gpu --hide-scrollbars --user-data-dir="$profile" \
        --virtual-time-budget=2000 "$@" 2>/dev/null
}
url="file://$(pwd | sed 's/ /%20/g')/$page.html"
if [ $# -eq 0 ]; then
    # shellcheck disable=SC2046 # frame names have no spaces
    set -- $(run_chrome --dump-dom "$url" | grep -o 'data-frame="[A-Za-z0-9_-]*"' | cut -d'"' -f2)
    [ $# -gt 0 ] || { echo "$page.html has no frames" >&2; exit 1; }
fi
for frame; do
    file="out/$page-$frame.png"
    rm -f "$file"
    run_chrome --default-background-color=00000000 --force-device-scale-factor=2 \
        --window-size=1180,740 --screenshot="$PWD/$file" "$url?frame=$frame" > /dev/null || true
    [ -f "$file" ] || { echo "Chrome made no $file" >&2; exit 1; }
    echo "docs/mockups/$file"
done
