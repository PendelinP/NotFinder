#!/bin/bash
# Sets up Developer ID signing and notarization for the release workflow
# (docs/RELEASING.md "Signing and notarization"). Run it yourself, in a
# terminal, from the repository:
#
#   ./packaging/setup_signing.sh
#
# What it does:
#   1. Creates a private key and a certificate request, opens Apple's page for
#      a new "Developer ID Application" certificate, and checks the
#      certificate you download.
#   2. Opens App Store Connect for a notary API key and checks it with Apple.
#   3. Stores everything as GitHub repository secrets and, if you like,
#      starts a dry run of the release workflow.
#
# Secrets are never printed. The key and the .p12 live only in dist/signing/
# (private, git-ignored) and are deleted at the end. A copy of the identity
# goes into your login keychain, so you can sign locally and the key is never
# lost. If you stop halfway, run the script again: it reuses the key and the
# request it already made, and finds the matching certificate in Downloads.
#
# Needs: gh (logged in, admin on the repository), Xcode Command Line Tools.
# Self-test hooks (not for real use): NF_GH, NF_OPEN, NF_DEVID_CA_FILE,
# NF_SIGNING_SELFTEST=1 (accept a chain macOS can't verify).

. "$(dirname "$0")/lib.sh"

REPO="${NOTFINDER_REPO:-PendelinP/NotFinder}"
GH="${NF_GH:-gh}"
OPEN="${NF_OPEN:-open}"
# LibreSSL from macOS writes .p12 files that every macOS version imports.
SSL=/usr/bin/openssl
STATE="$NF_DIST/signing"
KEY="$STATE/developer-id.key"
CSR="$STATE/NotFinder.certSigningRequest"
CERT_PAGE="https://developer.apple.com/account/resources/certificates/add"
API_PAGE="https://appstoreconnect.apple.com/access/integrations/api"
CA_BASE="https://www.apple.com/certificateauthority"

TEMP_KEYCHAIN=""
TEMP_KEYCHAIN_PASSWORD=""

cleanup() {
    rm -f "$STATE/identity.p12" "$STATE/certificate.pem" "$STATE/chain.pem"
    if [ -n "$TEMP_KEYCHAIN" ]; then
        security delete-keychain "$TEMP_KEYCHAIN" >/dev/null 2>&1 || true
    fi
}
trap cleanup EXIT

say() { printf '%s\n' "$*"; }
heading() { printf '\n\033[1m%s\033[0m\n' "$*"; }

# ask "Question" default(y|n): true for yes.
ask() {
    local answer hint="[y/N]"
    [ "$2" = y ] && hint="[Y/n]"
    while :; do
        read -r -p "$1 $hint " answer || answer="$2"
        [ -z "$answer" ] && answer="$2"
        case "$answer" in
            [yY] | [yY][eE][sS] | [jJ] | [jJ][aA]) return 0 ;;
            [nN] | [nN][oO] | [nN][eE][iI][nN]) return 1 ;;
        esac
        say "Please answer y or n."
    done
}

# read_path "Prompt" default: a path typed or dragged into the terminal.
read_path() {
    local path
    # No -r: a path dragged into Terminal arrives with "\ " escapes.
    read -e -p "$1${2:+ [$2]}: " path || path=""
    path="${path%"${path##*[![:space:]]}"}"
    path="${path#\'}"
    path="${path%\'}"
    path="${path#\"}"
    path="${path%\"}"
    [ -z "$path" ] && path="$2"
    case "$path" in "~/"*) path="$HOME/${path#\~/}" ;; esac
    printf '%s\n' "$path"
}

newest() { ls -t "$@" 2>/dev/null | head -n 1 || true; }

# The public key of a certificate file (DER or PEM).
cert_pubkey() {
    "$SSL" x509 -inform DER -in "$1" -noout -pubkey 2>/dev/null ||
        "$SSL" x509 -in "$1" -noout -pubkey 2>/dev/null || true
}

# The newest certificate in Downloads that Apple made from our request.
matching_download() {
    local want
    want="$("$SSL" req -in "$CSR" -noout -pubkey)"
    ls -t "$HOME"/Downloads/*.cer 2>/dev/null | while IFS= read -r f; do
        if [ "$(cert_pubkey "$f")" = "$want" ]; then
            printf '%s\n' "$f"
            break
        fi
    done || true
}

# --- Preconditions ---------------------------------------------------------

command -v "$GH" >/dev/null || die "gh isn't installed (brew install gh)"
[ "$("$GH" api "repos/$REPO" --jq .permissions.admin 2>/dev/null)" = true ] ||
    die "gh isn't logged in as an admin of $REPO (gh auth login)"
xcrun --find notarytool >/dev/null 2>&1 ||
    die "notarytool is missing: install the Xcode Command Line Tools (xcode-select --install)"

mkdir -p "$STATE"
chmod 700 "$STATE"
umask 077

say "This sets up Developer ID signing and notarization for $REPO."
say "You need an Apple Developer Program membership. The certificate shows"
say "the account's name (a company account shows the company) on every release."

# --- 1. Developer ID certificate --------------------------------------------

heading "1/3  Developer ID Application certificate"

# A request can be uploaded any number of times, so a key, once made, is
# reused until the setup succeeds. To start over, delete dist/signing.
if [ -f "$KEY" ]; then
    [ -f "$CSR" ] || "$SSL" req -new -key "$KEY" -out "$CSR" \
        -subj "/CN=NotFinder Developer ID" 2>/dev/null ||
        die "couldn't create the certificate request"
    say "Reusing the key and request from your earlier run (dist/signing)."
else
    "$SSL" req -new -newkey rsa:2048 -nodes -keyout "$KEY" -out "$CSR" \
        -subj "/CN=NotFinder Developer ID" 2>/dev/null ||
        die "couldn't create the key and certificate request"
    say "Created a key and the request $CSR"
fi

say ""
say "In the browser:"
say "  1. Sign in with the Apple account that publishes NotFinder."
say "  2. Choose \"Developer ID\", then \"Developer ID Application\", Continue."
say "     (Only the Account Holder of a team can create this certificate.)"
say "  3. Profile Type \"G2 Sub-CA\". Upload NotFinder.certSigningRequest from the"
say "     Finder window that opens now, Continue, then Download."
say "  Already made one from this request? Click it in the list of certificates"
say "  and Download it again."
cer_default="$(matching_download)"
if [ -n "$cer_default" ]; then
    say ""
    say "Found the matching certificate in Downloads: press Return to use it."
else
    "$OPEN" "$CERT_PAGE" || true
    "$OPEN" -R "$CSR" || true
fi
say ""

cer="$(read_path "Downloaded certificate (drag it here)" "$cer_default")"
[ -f "$cer" ] || die "no certificate at \"$cer\". Run the script again when you have it; the key is kept."
case "$cer" in
    *.certSigningRequest) die "that's the request you upload to Apple. Give the .cer file Apple lets you download." ;;
esac

"$SSL" x509 -inform DER -in "$cer" -out "$STATE/certificate.pem" 2>/dev/null ||
    "$SSL" x509 -in "$cer" -out "$STATE/certificate.pem" 2>/dev/null ||
    die "\"$cer\" isn't a certificate"

[ "$("$SSL" x509 -noout -pubkey -in "$STATE/certificate.pem")" = "$("$SSL" pkey -pubout -in "$KEY" 2>/dev/null)" ] ||
    die "this certificate belongs to another key. Upload $CSR and download the certificate Apple makes from it."

# Apple's intermediate, so the identity is complete wherever it's imported.
: >"$STATE/chain.pem"
if [ -n "${NF_DEVID_CA_FILE:-}" ]; then
    cp "$NF_DEVID_CA_FILE" "$STATE/chain.pem"
else
    ca=DeveloperIDCA
    "$SSL" x509 -noout -issuer -nameopt multiline -in "$STATE/certificate.pem" |
        grep -Eq 'organizationalUnitName *= *G2' && ca=DeveloperIDG2CA
    if curl -fsSL --max-time 20 "$CA_BASE/$ca.cer" -o "$STATE/$ca.cer"; then
        "$SSL" x509 -inform DER -in "$STATE/$ca.cer" -out "$STATE/chain.pem" 2>/dev/null || : >"$STATE/chain.pem"
    fi
    rm -f "$STATE/$ca.cer"
    [ -s "$STATE/chain.pem" ] || warn "couldn't fetch Apple's $ca intermediate; the release workflow adds it itself"
fi

P12_PASSWORD="$("$SSL" rand -base64 24)"
export P12_PASSWORD
chain_args=()
[ -s "$STATE/chain.pem" ] && chain_args=(-certfile "$STATE/chain.pem")
"$SSL" pkcs12 -export -inkey "$KEY" -in "$STATE/certificate.pem" ${chain_args[@]+"${chain_args[@]}"} \
    -name "NotFinder Developer ID" -passout env:P12_PASSWORD -out "$STATE/identity.p12" ||
    die "couldn't build the .p12"

# Import it the way the release workflow does, to check that macOS takes it
# and to read the identity's name, then check the certificate's chain.
TEMP_KEYCHAIN="$STATE/check.keychain-db"
TEMP_KEYCHAIN_PASSWORD="$("$SSL" rand -hex 16)"
security delete-keychain "$TEMP_KEYCHAIN" >/dev/null 2>&1 || true
security create-keychain -p "$TEMP_KEYCHAIN_PASSWORD" "$TEMP_KEYCHAIN"
security import "$STATE/identity.p12" -k "$TEMP_KEYCHAIN" -f pkcs12 -P "$P12_PASSWORD" >/dev/null ||
    die "macOS didn't accept the .p12"
identity="$(security find-identity -p codesigning "$TEMP_KEYCHAIN" |
    sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -n 1)"
[ -n "$identity" ] ||
    die "this isn't a \"Developer ID Application\" certificate. Create that type and run the script again."
verify_args=(-c "$STATE/certificate.pem")
[ -s "$STATE/chain.pem" ] && verify_args+=(-c "$STATE/chain.pem")
if ! security verify-cert "${verify_args[@]}" -p codeSign >/dev/null 2>&1; then
    if [ "${NF_SIGNING_SELFTEST:-}" = 1 ]; then
        warn "self-test: macOS can't verify this certificate's chain; going on"
    else
        die "macOS can't verify this certificate (expired, revoked or incomplete chain)"
    fi
fi
security delete-keychain "$TEMP_KEYCHAIN" >/dev/null 2>&1 || true
TEMP_KEYCHAIN=""

say ""
say "Releases will be signed as:"
say "    $identity"
ask "Continue?" n || die "stopped; nothing was stored"

# --- 2. Notary API key ------------------------------------------------------

heading "2/3  Notarization key"
notary=true
say "In the browser (App Store Connect › Users and Access › Integrations):"
say "  1. Under \"Team Keys\", click + (the first time, the Account Holder has to"
say "     click \"Request Access\" once)."
say "  2. Name it \"NotFinder notarization\", Access \"Developer\", Generate."
say "  3. Download the key (Apple lets you download it only once) and note the"
say "     Issuer ID shown above the list."
say "Type \"skip\" to leave notarization for later."
"$OPEN" "$API_PAGE" || true
say ""

p8_default="$(newest "$HOME"/Downloads/AuthKey_*.p8)"
p8="$(read_path "Downloaded key (drag it here)" "$p8_default")"
if [ -z "$p8" ] || [ "$p8" = skip ]; then
    notary=false
    warn "skipping notarization: macOS will still warn on first launch"
else
    [ -f "$p8" ] || die "no key at \"$p8\""
    grep -q "BEGIN PRIVATE KEY" "$p8" || die "\"$p8\" isn't an App Store Connect API key"
    key_id="$(basename "$p8" .p8)"
    key_id="${key_id#AuthKey_}"
    if ! printf '%s' "$key_id" | grep -Eq '^[A-Z0-9]{10}$'; then
        read -r -p "Key ID (10 characters, shown next to the key): " key_id
    fi
    printf '%s' "$key_id" | grep -Eq '^[A-Z0-9]{10}$' || die "\"$key_id\" isn't a key ID"
    say "Key ID: $key_id"
    while :; do
        read -r -p "Issuer ID (the long ID above the list of keys): " issuer ||
            die "no issuer ID; run the script again"
        issuer="$(printf '%s' "$issuer" | tr -d '[:space:]')"
        printf '%s' "$issuer" | grep -Eqi '^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$' && break
        if [ "$issuer" = "$key_id" ]; then
            say "That's the key ID. The issuer ID is the long one, like 69a6de7f-1234-..."
        else
            say "\"$issuer\" isn't an issuer ID. It looks like 69a6de7f-1234-..."
        fi
    done
    say "Checking the key with Apple..."
    xcrun notarytool history --key "$p8" --key-id "$key_id" --issuer "$issuer" >/dev/null 2>&1 ||
        die "Apple didn't accept this key, key ID and issuer ID"
    say "Apple accepted the key."
fi

# --- 3. GitHub secrets ------------------------------------------------------

heading "3/3  GitHub secrets for $REPO"
existing="$("$GH" secret list -R "$REPO" --json name --jq '.[].name' 2>/dev/null || true)"
if printf '%s\n' "$existing" | grep -Eq '^(MACOS_CERTIFICATE_P12|NOTARY_API_KEY_P8)$'; then
    ask "Signing secrets already exist. Replace them?" n || die "stopped; nothing was changed"
fi

set_secret() { "$GH" secret set "$1" -R "$REPO" >/dev/null || die "couldn't store $1"; }
base64 -i "$STATE/identity.p12" | set_secret MACOS_CERTIFICATE_P12
printf '%s' "$P12_PASSWORD" | set_secret MACOS_CERTIFICATE_PASSWORD
printf '%s' "$identity" | set_secret MACOS_SIGN_IDENTITY
say "Stored the certificate."
if [ "$notary" = true ]; then
    set_secret NOTARY_API_KEY_P8 <"$p8"
    printf '%s' "$key_id" | set_secret NOTARY_API_KEY_ID
    printf '%s' "$issuer" | set_secret NOTARY_API_ISSUER_ID
    say "Stored the notary key."
fi

# --- Keep a copy, clean up --------------------------------------------------

if ask "Add the identity to your login keychain (to sign locally and keep the key)?" y; then
    security import "$STATE/identity.p12" -f pkcs12 -P "$P12_PASSWORD" \
        -T /usr/bin/codesign >/dev/null && say "Added to your login keychain." ||
        warn "couldn't add it to the login keychain"
else
    warn "the private key now exists only in the GitHub secret, which can't be read back"
fi
rm -f "$KEY" "$CSR"
[ "$notary" = true ] && say "Keep $p8 somewhere safe (a password manager) and delete it from Downloads."

say ""
if ask "Start a dry run of the release workflow now?" y; then
    "$GH" workflow run release.yml -R "$REPO" --ref main >/dev/null &&
        say "Started: https://github.com/$REPO/actions/workflows/release.yml" ||
        warn "couldn't start it; start it under Actions › Release › Run workflow"
fi
say "Done. The next release is signed$([ "$notary" = true ] && printf ' and notarized')."
