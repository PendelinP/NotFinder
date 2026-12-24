#!/usr/bin/env bash
# Point a Homebrew cask at a new release: rewrites its `version` and `sha256`.
#
#   packaging/update_cask.sh path/to/homebrew-tap/Casks/notfinder.rb 0.2.0 <sha256 of NotFinder-0.2.0.dmg>
#
# The release workflow runs it on PendelinP/homebrew-tap; see docs/RELEASING.md.

. "$(dirname "$0")/lib.sh"

[ $# -eq 3 ] || die "usage: $0 <cask.rb> <version> <sha256>"
cask="$1" version="$2" sha256="$3"

[ -f "$cask" ] || die "no such cask: $cask"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "not a final version: $version"
[[ "$sha256" =~ ^[0-9a-f]{64}$ ]] || die "not a SHA-256: $sha256"

updated="$(sed -E \
    -e "s/^(  version )\"[^\"]*\"$/\1\"$version\"/" \
    -e "s/^(  sha256 )\"[^\"]*\"$/\1\"$sha256\"/" "$cask")"
grep -qxF "  version \"$version\"" <<<"$updated" || die "no version line in $cask"
grep -qxF "  sha256 \"$sha256\"" <<<"$updated" || die "no sha256 line in $cask"
printf '%s\n' "$updated" >"$cask"
log "$cask: NotFinder $version"
