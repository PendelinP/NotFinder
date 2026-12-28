#!/usr/bin/env bash
# Assemble dist/NotFinder.app from a release build.
#
#   cargo build --release                       # host only, or:
#   cargo build --release --target aarch64-apple-darwin
#   cargo build --release --target x86_64-apple-darwin
#   ./packaging/make_app.sh
#
# Binary selection: if target/aarch64-apple-darwin/release/notfinder and
# target/x86_64-apple-darwin/release/notfinder both exist and neither is older
# than the plain host build (target/release/notfinder), they are merged into a
# universal binary with lipo. Otherwise the newest host build is used.
#
# Environment:
#   NOTFINDER_SIGN_IDENTITY  codesign identity, e.g. "Developer ID Application:
#                            Jane Doe (TEAMID)". Signs with the hardened runtime
#                            and a secure timestamp. Unset: ad-hoc signature.
#   NOTFINDER_UNIVERSAL      1 = require a universal binary (fail otherwise),
#                            0 = always use the host build. Default: automatic.
#   NOTFINDER_BUILD_NUMBER   CFBundleVersion (default: the numeric version).
#   CARGO_TARGET_DIR         honoured like cargo does (default: ./target).
#   NF_DIST                  output directory (default: ./dist).
#
# Swift helpers (helpers/*.swift, optional) are compiled for both
# architectures, best-effort, and placed next to the main executable in
# Contents/MacOS.

. "$(dirname "$0")/lib.sh"

VERSION="$(workspace_version)"
BUILD="${NOTFINDER_BUILD_NUMBER:-${VERSION%%[-+]*}}"
TARGET_DIR="${CARGO_TARGET_DIR:-$NF_ROOT/target}"
APP="$NF_DIST/$NF_APP_NAME.app"
ICON="$NF_ROOT/packaging/AppIcon.icns"
ENTITLEMENTS="$NF_ROOT/packaging/NotFinder.entitlements"
UNIVERSAL="${NOTFINDER_UNIVERSAL:-auto}"

case "$(uname -m)" in
    arm64 | aarch64) HOST_TRIPLE="aarch64-apple-darwin" ;;
    x86_64) HOST_TRIPLE="x86_64-apple-darwin" ;;
    *) die "unsupported host architecture $(uname -m)" ;;
esac

ARM_BIN="$TARGET_DIR/aarch64-apple-darwin/release/$NF_BIN_NAME"
X86_BIN="$TARGET_DIR/x86_64-apple-darwin/release/$NF_BIN_NAME"

# Newest host-architecture build, from either `cargo build --release` or
# `cargo build --release --target <host>`.
HOST_BIN=""
for candidate in "$TARGET_DIR/release/$NF_BIN_NAME" "$TARGET_DIR/$HOST_TRIPLE/release/$NF_BIN_NAME"; do
    [ -f "$candidate" ] || continue
    if [ -z "$HOST_BIN" ] || [ "$candidate" -nt "$HOST_BIN" ]; then
        HOST_BIN="$candidate"
    fi
done

slices_current() {
    [ -f "$ARM_BIN" ] && [ -f "$X86_BIN" ] || return 1
    local plain="$TARGET_DIR/release/$NF_BIN_NAME"
    if [ -f "$plain" ] && { [ "$plain" -nt "$ARM_BIN" ] || [ "$plain" -nt "$X86_BIN" ]; }; then
        return 1
    fi
    return 0
}

WORK="$(mktemp -d "${TMPDIR:-/tmp}/notfinder-app.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

MAIN_BIN="$WORK/$NF_BIN_NAME"
if [ "$UNIVERSAL" != "0" ] && slices_current; then
    log "Merging aarch64 + x86_64 slices into a universal binary"
    lipo -create -output "$MAIN_BIN" "$ARM_BIN" "$X86_BIN"
elif [ "$UNIVERSAL" = "1" ]; then
    die "NOTFINDER_UNIVERSAL=1 but these slices are missing or older than target/release/$NF_BIN_NAME:
  $ARM_BIN
  $X86_BIN
Build them with: cargo build --release --target aarch64-apple-darwin && cargo build --release --target x86_64-apple-darwin"
elif [ -n "$HOST_BIN" ]; then
    log "Using host build (not universal): ${HOST_BIN#"$NF_ROOT"/}"
    cp "$HOST_BIN" "$MAIN_BIN"
else
    die "no release binary found; run: cargo build --release"
fi
ARCHS="$(lipo -archs "$MAIN_BIN")"

# --- Bundle layout ----------------------------------------------------------

log "Assembling ${APP#"$NF_ROOT"/} (version $VERSION, build $BUILD, archs: $ARCHS)"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m 755 "$MAIN_BIN" "$APP/Contents/MacOS/$NF_BIN_NAME"
printf 'APPL????' >"$APP/Contents/PkgInfo"

if [ -f "$ICON" ]; then
    cp "$ICON" "$APP/Contents/Resources/AppIcon.icns"
else
    warn "missing $ICON; the app will have the generic icon (run packaging/icon/build_icon.sh)"
fi
# MIT asks for the copyright notices to travel with every copy, Shuffle's included.
cp "$NF_ROOT/LICENSE" "$NF_ROOT/NOTICE" "$APP/Contents/Resources/"

sed -e "s|@APP_NAME@|$NF_APP_NAME|g" \
    -e "s|@EXECUTABLE@|$NF_BIN_NAME|g" \
    -e "s|@BUNDLE_ID@|$NF_BUNDLE_ID|g" \
    -e "s|@VERSION@|$VERSION|g" \
    -e "s|@BUILD@|$BUILD|g" \
    -e "s|@MIN_MACOS@|$NF_MIN_MACOS|g" \
    "$NF_ROOT/packaging/Info.plist.in" >"$APP/Contents/Info.plist"
plutil -lint -s "$APP/Contents/Info.plist" || die "generated Info.plist is invalid"
if grep -q '@[A-Z_]*@' "$APP/Contents/Info.plist"; then
    die "unreplaced placeholder in Info.plist"
fi
# The languages macOS knows the app has, with the translations of Info.plist
# (from crates/nf-i18n/languages).
(cd "$NF_ROOT" && cargo run -q --locked -p nf-i18n --example infoplist -- "$APP/Contents/Resources") ||
    die "the translations of Info.plist could not be written"
plutil -lint -s "$APP"/Contents/Resources/*.lproj/InfoPlist.strings || die "generated InfoPlist.strings are invalid"

# --- Optional Swift helpers -------------------------------------------------

HELPERS=()
shopt -s nullglob
for src in "$NF_ROOT"/helpers/*.swift; do
    name="$(basename "$src" .swift)"
    if [ "$name" = "$NF_BIN_NAME" ]; then
        warn "helper $name would overwrite the main executable; skipped"
        continue
    fi
    slices=()
    for arch in arm64 x86_64; do
        out="$WORK/helper-$name-$arch"
        if xcrun swiftc -O -target "$arch-apple-macos$NF_MIN_MACOS" -o "$out" "$src" >"$out.log" 2>&1; then
            slices+=("$out")
        else
            warn "helper $name: $arch build failed (see below); continuing"
            sed 's/^/    /' "$out.log" >&2 || true
        fi
    done
    if [ "${#slices[@]}" -eq 0 ]; then
        warn "helper $name: no architecture built; not bundled"
        continue
    fi
    lipo -create -output "$APP/Contents/MacOS/$name" "${slices[@]}"
    chmod 755 "$APP/Contents/MacOS/$name"
    HELPERS+=("$name")
    log "Bundled helper $name ($(lipo -archs "$APP/Contents/MacOS/$name"))"
done
shopt -u nullglob
[ "${#HELPERS[@]}" -gt 0 ] || log "No Swift helpers to bundle"

# --- Code signing -----------------------------------------------------------

IDENTITY="$(sign_identity)"
xattr -cr "$APP"
if [ "$IDENTITY" = "-" ]; then
    log "Signing ad-hoc (set NOTFINDER_SIGN_IDENTITY for a Developer ID signature)"
    SIGN=(codesign --force --sign -)
else
    log "Signing with \"$IDENTITY\" (hardened runtime)"
    SIGN=(codesign --force --sign "$IDENTITY" --options runtime --timestamp)
fi
# Nested code first, the bundle last; --deep is deprecated for signing.
for name in ${HELPERS[@]+"${HELPERS[@]}"}; do
    "${SIGN[@]}" --identifier "$NF_BUNDLE_ID.$name" "$APP/Contents/MacOS/$name"
done
if [ -f "$ENTITLEMENTS" ]; then
    "${SIGN[@]}" --entitlements "$ENTITLEMENTS" "$APP"
else
    "${SIGN[@]}" "$APP"
fi
codesign --verify --strict --deep "$APP" || die "signature verification failed"

log "Built $APP"
codesign -dv "$APP" 2>&1 | grep -E '^(Identifier|Format|Signature|Authority|TeamIdentifier)=' | sed 's/^/    /' >&2 || true
