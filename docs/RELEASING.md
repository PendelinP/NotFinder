# Releasing NotFinder

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when a
tag `vX.Y.Z` is pushed. Each release has these assets:

| Asset | What it is |
|---|---|
| `NotFinder-X.Y.Z.dmg` | Universal (Apple silicon + Intel) app in a DMG with an Applications link |
| `NotFinder.dmg` | The same file under a stable name |
| `NotFinder-X.Y.Z.zip` | The app as a zip (for the updater and for scripts) |
| `checksums.txt` | SHA-256 of the three files above |

The stable name makes this link always point at the newest release:
<https://github.com/PendelinP/NotFinder/releases/latest/download/NotFinder.dmg>

Every published asset also gets a signed
[build provenance attestation](https://docs.github.com/en/actions/security-guides/using-artifact-attestations-to-establish-provenance-for-builds).

## Cutting a release

1. Make sure `main` is green in CI and pull it. Check that every text has its
   German translation, and fill in what this lists:

   ```sh
   cargo run -p nf-i18n --example untranslated
   ```

2. Bump the version. This rewrites `[workspace.package] version` in the root
   `Cargo.toml`, refreshes `Cargo.lock`, and commits. It never tags or pushes.

   ```sh
   ./packaging/bump_version.sh 0.2.0      # or: patch | minor | major
   ```

3. Tag and push. The script prints these commands for you:

   ```sh
   git tag -a v0.2.0 -m "NotFinder 0.2.0"
   git push origin main v0.2.0
   ```

4. Watch **Actions › Release**. The workflow:
   - fails at once if the tag isn't `v` plus the workspace version
   - builds `aarch64-apple-darwin` and `x86_64-apple-darwin` in release mode
     and merges them with `lipo`
   - runs `packaging/make_app.sh` and `packaging/make_dmg.sh`, zips the app,
     and writes the checksums
   - mounts the DMG and verifies it
   - attests provenance and publishes the release with generated notes,
     marked **Latest**
   - points the Homebrew cask at the new version (see [Homebrew](#homebrew))

   The run summary shows whether the shaders were precompiled, and whether the
   app was signed and notarized.

5. Write the release notes: add "What's new" at the top of the published
   release, above the part the workflow wrote. [CLAUDE.md](../CLAUDE.md)
   ("Release notes") says how.

6. Tell the people who asked: comment on the issues whose topic is now
   released. [CLAUDE.md](../CLAUDE.md) ("Issues after a release") says how.

A version with a pre-release suffix (`0.3.0-beta.1`, tag `v0.3.0-beta.1`)
becomes a GitHub pre-release and is not marked Latest, and the Homebrew cask
stays at the last final version. Run
`bump_version.sh patch` on a pre-release to get its final version (`0.3.0`).

If a run fails after the release was created, re-run it: the existing release
keeps its notes and its assets are replaced. To throw away a broken release:
`gh release delete v0.2.0 --cleanup-tag`.

### Dry run

**Actions › Release › Run workflow** (or `gh workflow run release.yml --ref main`)
builds everything without publishing a release or creating attestations. The
DMGs, zip, and checksums are uploaded as a workflow artifact for 14 days:

```sh
gh run download --name NotFinder-0.2.0
```

## Building a release locally

```sh
# Host architecture only. With full Xcode, add --no-default-features to
# precompile the Metal shaders; with only the Command Line Tools, leave it out.
cargo build --release
./packaging/make_app.sh          # -> dist/NotFinder.app (ad-hoc signed)
./packaging/make_dmg.sh          # -> dist/NotFinder-X.Y.Z.dmg and dist/NotFinder.dmg

# Universal, like CI:
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
NOTFINDER_UNIVERSAL=1 ./packaging/make_app.sh
```

`make_app.sh` merges the two `--target` builds when both exist and neither is
older than `target/release/notfinder`; otherwise it packages the host build.
Swift helpers in `helpers/*.swift` are compiled for both architectures and
bundled into `Contents/MacOS` (a helper that fails to compile is skipped with
a warning). If `packaging/NotFinder.entitlements` exists, it is applied when
signing the app.

Set `MACOSX_DEPLOYMENT_TARGET=12.0` (CI does) so the binary's minimum macOS
matches `LSMinimumSystemVersion`.

### Metal shaders

GPUI either precompiles its Metal shaders at build time (needs the `metal`
compiler from Xcode) or compiles them at launch (the `runtime-shaders` feature,
on by default). Release builds use `--no-default-features` to precompile. On
Xcode 26 and later the compiler is a separate component, and the workflow
installs it with `xcodebuild -downloadComponent MetalToolchain`. If that isn't
possible on the runner, the release falls back to runtime shaders with a
warning instead of failing.

### The app icon

`packaging/AppIcon.icns` and `assets/logo.png` are generated from
`packaging/icon/make_icon.swift` and committed. After changing the drawing,
regenerate both:

```sh
./packaging/icon/build_icon.sh
```

## Signing and notarization

With the secrets below, the workflow signs with a Developer ID and the
hardened runtime and notarizes with a stapled ticket. They are set for
`PendelinP/NotFinder`, so its releases from 0.1.2 on are signed and notarized,
and the updater can install them in place. The certificate is valid until
January 2028; renew it by running the quick setup again.

Without the secrets (in a fork, say), the app is ad-hoc signed. Gatekeeper
then blocks the first launch, so the release notes explain how to open the app
(right-click › Open, **System Settings › Privacy & Security › Open Anyway**, or
`xattr -dr com.apple.quarantine /Applications/NotFinder.app`), and the updater
offers "Download manually" instead of installing.

### Quick setup

Run this in a terminal and follow it:

```sh
./packaging/setup_signing.sh
```

It does steps 1 and 2 below for you, except the two that need your Apple
account. It creates the key and the certificate request, opens the Apple pages
and checks what you download, including the notary key with Apple. Then it
stores all secrets with `gh` and offers to start a dry run. It never prints a
secret, and it keeps a copy of the identity in your login keychain. If you stop
halfway, run it again: it reuses its key.

The manual steps follow.

### 1. Developer ID certificate (signing)

1. Join the Apple Developer Program. In Xcode (Settings › Accounts › Manage
   Certificates) or at developer.apple.com, create a **Developer ID
   Application** certificate.
2. In Keychain Access, export the certificate together with its private key as
   a `.p12` file and give it a password.
3. Store it as repository secrets:

   ```sh
   base64 -i DeveloperID.p12 | gh secret set MACOS_CERTIFICATE_P12 -R PendelinP/NotFinder
   gh secret set MACOS_CERTIFICATE_PASSWORD -R PendelinP/NotFinder     # prompts for the value
   # Optional: the workflow finds the identity in the .p12 if this is unset.
   gh secret set MACOS_SIGN_IDENTITY -R PendelinP/NotFinder --body "Developer ID Application: Your Name (TEAMID)"
   ```

### 2. Notary credentials (notarization)

These are only used when signing is configured. The App Store Connect API key
is the recommended option:

1. In App Store Connect › Users and Access › Integrations › App Store Connect
   API, create a team key with the **Developer** role and download
   `AuthKey_XXXXXXXXXX.p8`. You can download it only once.
2. Store it:

   ```sh
   gh secret set NOTARY_API_KEY_P8 -R PendelinP/NotFinder < AuthKey_XXXXXXXXXX.p8
   gh secret set NOTARY_API_KEY_ID -R PendelinP/NotFinder --body XXXXXXXXXX
   gh secret set NOTARY_API_ISSUER_ID -R PendelinP/NotFinder --body <issuer-uuid>
   ```

Alternatively, use an Apple ID with an app-specific password
(appleid.apple.com › Sign-In and Security › App-Specific Passwords) by setting
`NOTARY_APPLE_ID`, `NOTARY_APP_PASSWORD` and `NOTARY_TEAM_ID`.

The secret names are also listed at the top of `release.yml`. Run a dry run
afterwards. Its summary should say *Developer ID signed: true* and
*Notarized: true*.

### Signing and notarizing locally

```sh
export NOTFINDER_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)"
./packaging/make_app.sh
xcrun notarytool store-credentials notfinder     # once; saves to the keychain
NOTARY_KEYCHAIN_PROFILE=notfinder ./packaging/make_dmg.sh
```

`make_dmg.sh` also accepts `NOTARY_API_KEY_PATH` + `NOTARY_API_KEY_ID`
(+ `NOTARY_API_ISSUER_ID`) or `NOTARY_APPLE_ID` + `NOTARY_PASSWORD` +
`NOTARY_TEAM_ID`. It notarizes the DMG, then staples the ticket to the DMG and
to `dist/NotFinder.app`.

## Homebrew

`brew install --cask pendelinp/tap/notfinder` installs NotFinder from our own
tap, [PendelinP/homebrew-tap](https://github.com/PendelinP/homebrew-tap). Its
`Casks/notfinder.rb` holds the version and the SHA-256 of
`NotFinder-X.Y.Z.dmg`.

After publishing a final release, the job **Update the Homebrew cask** in
`release.yml` rewrites those two lines with `packaging/update_cask.sh` and
pushes to the tap. The tap's own workflow then audits the cask and installs it
on a clean Mac. If the job fails, the release itself is out already: use
**Re-run failed jobs**, or update the cask by hand from a clone of the tap:

```sh
./packaging/update_cask.sh ../homebrew-tap/Casks/notfinder.rb 0.2.0 <sha256 from checksums.txt>
```

The job pushes with a deploy key that can write to the tap and nothing else.
Its private half is the secret `HOMEBREW_TAP_DEPLOY_KEY`; without it (in a
fork, say) the job leaves the cask alone. To replace the key:

```sh
ssh-keygen -t ed25519 -N '' -C "NotFinder release workflow" -f tap-key
gh repo deploy-key add tap-key.pub -R PendelinP/homebrew-tap --title "NotFinder release workflow" --allow-write
gh secret set HOMEBREW_TAP_DEPLOY_KEY -R PendelinP/NotFinder < tap-key
rm tap-key tap-key.pub
```

The cask says `auto_updates true`, since NotFinder updates itself:
`brew upgrade` only steps in when the installed app is older than the cask.

**The official catalogue** (`brew install --cask notfinder`) needs a repository
at least 30 days old with 75 stars, 30 forks or 30 watchers, or three times as
many if we submit the cask ourselves
([policy](https://docs.brew.sh/Package-Acceptance-Policy)).

## Verifying a download

Check that a file was built by this repository's release workflow:

```sh
gh attestation verify NotFinder.dmg -R PendelinP/NotFinder
```

Check it against the published checksums:

```sh
grep ' NotFinder.dmg$' checksums.txt | shasum -a 256 -c
```

Inspect the signature of the installed app:

```sh
codesign -dv --verbose=2 /Applications/NotFinder.app
spctl --assess --type execute -vv /Applications/NotFinder.app   # "accepted" once notarized
```
