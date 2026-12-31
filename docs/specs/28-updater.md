# 28 · Updater

NotFinder checks GitHub for a newer release, offers it in a toast and in
Settings, and can replace itself in place and relaunch — verifying the download
first and keeping the user's macOS privacy permissions intact.

Releases come from the GitHub repository **PendelinP/NotFinder**. The release
workflow (tag `vX.Y.Z` → signed, notarized DMG) must attach a DMG under a
stable asset name, `NotFinder.dmg`, in addition to any versioned name, and the
DMG must contain `NotFinder.app` at its top level.

---

## Update check [important]

**Behaviour**
- **Automatic**: once per launch, quietly in the background when the main
  window opens. No periodic re-checks while running.
- Asks GitHub's REST API for the repository's *latest* release (which excludes
  drafts and pre-releases) and reads its tag (`v0.6.1`). Use a short timeout
  (about 8 s); any failure (offline, rate limit, unexpected response) is
  silent for the automatic check.
- **Version comparison**: strip a leading `v`/`V`, split on dots, read the
  leading digits of each part as a number (non-numeric parts count as 0), and
  compare component-wise. Only a strictly greater version than the running one
  counts.
- **Dismissed versions**: if the user dismissed the update toast for exactly this
  tag before, the automatic check stays quiet. A still-newer release shows the
  update toast again.
- Networking uses the system `curl` (or NSURLSession); no credentials, no
  telemetry, a plain GitHub API request.

**Settings/persistence**
- The dismissed (skipped) version tag, as a small file in the support folder.
  Default: none.

---

## Update toast [important]

**Behaviour**
- The topmost card of the toast column in the main window's bottom-right
  corner (spec 14 "Toasts"), in three states:
  - **Available**: up-arrow glyph, "NotFinder <tag> is available." and, on
    a line of its own, "You have v<current>.", **Later** and **Update**
    buttons and a ✕. Later hides the toast until the next launch (the
    automatic check runs once per launch).
    ✕ hides the toast and remembers the tag as dismissed.
  - **Downloading**: down-arrow glyph, "Downloading NotFinder <tag>… the app
    will relaunch itself." No buttons.
  - **Failed**: warning glyph, "Update failed: <short reason>.", a **Download
    manually** button (opens the release's DMG link in the browser and hides
    the toast) and a ✕ (hides it, does not mark the version as dismissed).
- Buttons react on mouse-down (no accidental double triggers).

---

## Settings › Software Update [important]

**Behaviour**
- Shows "Version <x.y.z> (<build id>)" — the build id is the short git commit
  baked in at build time, or "dev" for local builds — and a caption explaining
  that it checks GitHub for a newer release and installs it in place, swapping
  the app and relaunching.
- A status text and one button, by state:
  - idle: no status; button **Check for Updates**
  - checking: "Checking…"; no button
  - up to date: "You're up to date."; button **Check Again**
  - failed: couldn't reach GitHub, try again; button **Try Again**
  - available: "<tag> is available." (accent colour); accent button
    **Install & Relaunch**
  - installing: "Installing <tag>… the app will relaunch."; no button
- The state is shared app-wide: Settings (window or tab) and the main window
  observe it. A manual check that finds a newer version also shows the main
  window's update toast, **even for a previously dismissed version**. Install &
  Relaunch starts the same install flow as the update toast's Update button (unless
  a download is already running).

---

## Install and relaunch [important]

**Behaviour**
1. The update toast switches to Downloading.
2. Locate the running app bundle (the nearest ancestor of the executable whose
   name ends in `.app`). Running outside a bundle (e.g. `cargo run`) fails with
   "couldn't locate the app bundle".
3. Download the DMG of **the tag that was found** (the stable asset name under
   that tag), following redirects, failing on HTTP errors, with a time cap
   (about 3 minutes), into a temporary folder.
4. Mount it read-only, hidden from Finder, without the slow image verification
   (`hdiutil attach`), and find the mount point.
5. Check that `NotFinder.app` exists on the image.
6. **Verify** the app before touching anything:
   - its code signature is valid, deep and strict (`codesign --verify`);
   - Gatekeeper accepts it for execution, i.e. it is notarized (`spctl`
     assessment);
   - it is signed by the **same Apple Developer Team** as the running app (the
     expected Team ID is read from the running app's own signature; a build
     without a team identity, e.g. ad-hoc signed, cannot self-update and
     offers "Download manually" instead).
   Any failure unmounts the image and fails with a short reason (invalid
   signature / not notarized by Apple / signed by an unexpected developer /
   didn't contain the app / couldn't download / couldn't mount).
7. Start a small **detached helper process** that will do the swap, passing it
   the installed bundle path, the verified app on the image, the mount point,
   the DMG path, NotFinder's process id and the manual-download URL. Then
   NotFinder quits itself so the helper can replace it. (A running app cannot
   safely overwrite its own executable.)
8. The helper:
   - waits up to ~20 s for NotFinder's process to exit;
   - copies the new app next to the installed one under a temporary sibling
     name, preserving everything (`ditto`), and removes any quarantine
     attribute from that copy (so it doesn't launch translocated and
     re-prompt);
   - moves the **old app into the user's Trash** (fallback: rename it to a
     sibling "old" name). It **never hard-deletes** the old bundle: deleting an
     app looks like an uninstall to macOS, which revokes its privacy (TCC)
     grants, so the updated app would have to ask for every folder permission
     again. Renames keep the identity alive.
   - moves the new copy into the original location; if that fails, it puts
     the old app back;
   - on success: unmounts the image, deletes the DMG, makes sure the old app
     ended up in the Trash, and launches the new app;
   - on failure: removes the temporary copy, unmounts the image, and opens the
     DMG (or, failing that, the download URL) so the user can install by hand.
9. If the helper can't be started, the image is unmounted and the update toast
   shows Failed.

**Details & edge cases**
- All network and disk work runs off the UI thread.
- The update never runs without the user clicking Update / Install &
  Relaunch.
- If the installed location isn't writable, the helper's fallback (open the
  DMG) applies; NotFinder doesn't ask for admin rights.

**Settings/persistence**: only the dismissed version (see above). The build id
is compiled in.

*Implementation note:* the build id is read at compile time from
`NOTFINDER_BUILD_ID` if set, else the first 7 characters of `GITHUB_SHA`
(which GitHub Actions sets in every job, so the release workflow stamps it
without changes), else "dev" (`updater::version::build_id`). Debug builds
skip the automatic launch check unless `NF_UPDATE_CHECK=1`.
