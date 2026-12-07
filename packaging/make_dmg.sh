#!/usr/bin/env bash
# Package dist/NotFinder.app into a compressed DMG with an /Applications link:
#   dist/NotFinder-<version>.dmg   versioned file name
#   dist/NotFinder.dmg             identical copy with a stable name, so
#                                  .../releases/latest/download/NotFinder.dmg works
#
# Run ./packaging/make_app.sh first.
#
# Optional signing and notarization (all skipped cleanly when unset):
#   NOTFINDER_SIGN_IDENTITY   Developer ID Application identity; also signs the
#                             DMG. Notarization requires it.
#   Notary credentials, first complete set wins:
#     NOTARY_KEYCHAIN_PROFILE                 profile saved with
#                                             `xcrun notarytool store-credentials`
#     NOTARY_API_KEY_PATH + NOTARY_API_KEY_ID [+ NOTARY_API_ISSUER_ID]
#                                             App Store Connect API key (.p8);
#                                             the issuer is required for team keys
#     NOTARY_APPLE_ID + NOTARY_PASSWORD + NOTARY_TEAM_ID
#                                             Apple ID with an app-specific password
# After a successful notarization the ticket is stapled to the DMG and to
# dist/NotFinder.app (so a zip of the app made afterwards carries it too).

. "$(dirname "$0")/lib.sh"

VERSION="$(workspace_version)"
APP="$NF_DIST/$NF_APP_NAME.app"
DMG="$NF_DIST/$NF_APP_NAME-$VERSION.dmg"
STABLE_DMG="$NF_DIST/$NF_APP_NAME.dmg"
IDENTITY="$(sign_identity)"

[ -d "$APP" ] || die "$APP not found; run packaging/make_app.sh first"
APP_VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
[ "$APP_VERSION" = "$VERSION" ] ||
    die "$APP is version $APP_VERSION but the workspace is $VERSION; rerun packaging/make_app.sh"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/notfinder-dmg.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

# --- Build the image --------------------------------------------------------

log "Staging DMG contents"
STAGE="$WORK/stage"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/$NF_APP_NAME.app"
ln -s /Applications "$STAGE/Applications"

log "Creating ${DMG#"$NF_ROOT"/}"
rm -f "$DMG" "$STABLE_DMG"
# hdiutil occasionally fails with "Resource busy" on CI runners; retry.
attempt=1
until hdiutil create -quiet -volname "$NF_APP_NAME" -srcfolder "$STAGE" \
    -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$DMG"; do
    [ "$attempt" -lt 3 ] || die "hdiutil create failed $attempt times"
    attempt=$((attempt + 1))
    warn "hdiutil create failed; retrying ($attempt/3)"
    sleep 5
done

if [ "$IDENTITY" != "-" ]; then
    log "Signing the DMG with \"$IDENTITY\""
    codesign --force --sign "$IDENTITY" --timestamp "$DMG"
fi

# --- Notarization -------------------------------------------------------------

NOTARY=()
if [ -n "${NOTARY_KEYCHAIN_PROFILE:-}" ]; then
    NOTARY=(--keychain-profile "$NOTARY_KEYCHAIN_PROFILE")
elif [ -n "${NOTARY_API_KEY_PATH:-}" ] && [ -n "${NOTARY_API_KEY_ID:-}" ]; then
    [ -f "$NOTARY_API_KEY_PATH" ] || die "NOTARY_API_KEY_PATH does not exist: $NOTARY_API_KEY_PATH"
    NOTARY=(--key "$NOTARY_API_KEY_PATH" --key-id "$NOTARY_API_KEY_ID")
    if [ -n "${NOTARY_API_ISSUER_ID:-}" ]; then
        NOTARY+=(--issuer "$NOTARY_API_ISSUER_ID")
    fi
elif [ -n "${NOTARY_APPLE_ID:-}" ] && [ -n "${NOTARY_PASSWORD:-}" ] && [ -n "${NOTARY_TEAM_ID:-}" ]; then
    NOTARY=(--apple-id "$NOTARY_APPLE_ID" --password "$NOTARY_PASSWORD" --team-id "$NOTARY_TEAM_ID")
elif [ -n "${NOTARY_API_KEY_PATH:-}${NOTARY_API_KEY_ID:-}${NOTARY_APPLE_ID:-}${NOTARY_PASSWORD:-}${NOTARY_TEAM_ID:-}" ]; then
    warn "incomplete notary credentials; skipping notarization (see the header of $0)"
fi

if [ "${#NOTARY[@]}" -eq 0 ]; then
    log "Notarization skipped (no notary credentials)"
elif [ "$IDENTITY" = "-" ]; then
    warn "notary credentials found but NOTFINDER_SIGN_IDENTITY is unset; an ad-hoc signed app cannot be notarized, skipping"
else
    log "Submitting to the Apple notary service (this can take a few minutes)"
    xcrun notarytool submit "$DMG" "${NOTARY[@]}" --wait --timeout 1h \
        --output-format json >"$WORK/notary.json" || true
    STATUS="$(plutil -extract status raw -o - "$WORK/notary.json" 2>/dev/null || echo unknown)"
    SUBMISSION="$(plutil -extract id raw -o - "$WORK/notary.json" 2>/dev/null || echo)"
    log "Notary status: $STATUS${SUBMISSION:+ (submission $SUBMISSION)}"
    if [ "$STATUS" != "Accepted" ]; then
        cat "$WORK/notary.json" >&2 || true
        if [ -n "$SUBMISSION" ]; then
            xcrun notarytool log "$SUBMISSION" "${NOTARY[@]}" >&2 || true
        fi
        die "notarization failed"
    fi
    xcrun stapler staple "$DMG"
    xcrun stapler validate "$DMG"
    # The ticket also covers the app inside; staple the loose copy for the zip.
    xcrun stapler staple "$APP" || warn "could not staple $APP"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG" ||
        warn "spctl did not accept the DMG"
fi

# --- Stable copy --------------------------------------------------------------

hdiutil verify -quiet "$DMG"
cp "$DMG" "$STABLE_DMG"
log "Built $DMG"
log "Built $STABLE_DMG"
