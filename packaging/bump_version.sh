#!/usr/bin/env bash
# Bump the workspace version, refresh Cargo.lock and commit. Never tags or pushes;
# it prints the commands for that.
#
#   ./packaging/bump_version.sh 0.2.0          # explicit version
#   ./packaging/bump_version.sh 0.2.0-beta.1   # pre-release
#   ./packaging/bump_version.sh patch          # or minor / major
#
# All crates inherit `version.workspace = true`, so only the [workspace.package]
# version in the root Cargo.toml changes.

. "$(dirname "$0")/lib.sh"

usage() {
    sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
}

[ $# -eq 1 ] || usage
case "$1" in -h | --help) usage ;; esac

cd "$NF_ROOT"
CURRENT="$(workspace_version)"

case "$1" in
    major | minor | patch)
        IFS=. read -r MAJ MIN PAT <<EOF
${CURRENT%%[-+]*}
EOF
        case "$1" in
            major) NEW="$((MAJ + 1)).0.0" ;;
            minor) NEW="$MAJ.$((MIN + 1)).0" ;;
            # A pre-release (0.2.0-beta.1) bumps to its final version (0.2.0).
            patch) if [ "$CURRENT" != "${CURRENT%%[-+]*}" ]; then NEW="${CURRENT%%[-+]*}"; else NEW="$MAJ.$MIN.$((PAT + 1))"; fi ;;
        esac
        ;;
    *) NEW="${1#v}" ;;
esac

printf '%s\n' "$NEW" | grep -Eq '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?$' ||
    die "\"$NEW\" is not a semantic version like 1.2.3 or 1.2.3-beta.1"
[ "$NEW" != "$CURRENT" ] || die "the workspace is already at $CURRENT"

git diff --quiet && git diff --cached --quiet ||
    die "the working tree has uncommitted changes; commit or stash them first"
if git rev-parse -q --verify "refs/tags/v$NEW" >/dev/null; then
    die "tag v$NEW already exists"
fi
BRANCH="$(git rev-parse --abbrev-ref HEAD)"
[ "$BRANCH" = "main" ] || warn "you are on \"$BRANCH\", not main"

log "Bumping $CURRENT -> $NEW"
TMP="$(mktemp "${TMPDIR:-/tmp}/notfinder-cargo.XXXXXX")"
awk -v new="$NEW" '
    /^\[/ { in_pkg = ($0 ~ /^\[workspace\.package\][[:space:]]*$/) }
    in_pkg && !done && /^[[:space:]]*version[[:space:]]*=/ {
        sub(/"[^"]*"/, "\"" new "\"")
        done = 1
    }
    { print }
' Cargo.toml >"$TMP"
cat "$TMP" >Cargo.toml
rm -f "$TMP"
[ "$(workspace_version)" = "$NEW" ] || die "failed to rewrite the version in Cargo.toml"

# Record the new member versions in Cargo.lock without touching dependencies.
cargo update --workspace --offline --quiet ||
    cargo metadata --format-version 1 --offline >/dev/null ||
    die "could not refresh Cargo.lock"

git add Cargo.toml Cargo.lock
git commit --quiet -m "Bump version to $NEW"
log "Committed $(git rev-parse --short HEAD): Bump version to $NEW"

cat <<EOF

Next, tag and push to start the release workflow:

  git tag -a v$NEW -m "NotFinder $NEW"
  git push origin $BRANCH v$NEW

EOF
