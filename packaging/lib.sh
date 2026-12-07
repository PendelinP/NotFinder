# shellcheck shell=bash
# Shared helpers for the packaging scripts. Source it, don't run it:
#   . "$(dirname "$0")/lib.sh"

set -euo pipefail

# Repository root (the directory that holds the workspace Cargo.toml).
NF_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NF_DIST="${NF_DIST:-$NF_ROOT/dist}"
NF_APP_NAME="NotFinder"
NF_BIN_NAME="notfinder"
NF_BUNDLE_ID="io.github.pendelinp.notfinder"
NF_MIN_MACOS="12.0"

log()  { printf '==> %s\n' "$*" >&2; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die()  { printf 'error: %s\n' "$*" >&2; exit 1; }

# Print `version` from the [workspace.package] table of the root Cargo.toml.
workspace_version() {
    local v
    v="$(awk '
        /^\[/ { in_pkg = ($0 ~ /^\[workspace\.package\][[:space:]]*$/) ; next }
        in_pkg && /^[[:space:]]*version[[:space:]]*=/ {
            line = $0
            sub(/^[^"]*"/, "", line)
            sub(/".*$/, "", line)
            print line
            exit
        }
    ' "$NF_ROOT/Cargo.toml")"
    [ -n "$v" ] || die "could not read [workspace.package] version from $NF_ROOT/Cargo.toml"
    printf '%s\n' "$v"
}

# Name of the signing identity, or "-" for ad-hoc signing.
sign_identity() {
    printf '%s\n' "${NOTFINDER_SIGN_IDENTITY:--}"
}
