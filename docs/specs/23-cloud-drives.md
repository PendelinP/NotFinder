# 23 · Cloud drives

How NotFinder finds iCloud Drive, Dropbox, Google Drive, OneDrive, Box and
other File Provider stores, shows which files are online-only, and lets the
user download files, free up space and nudge a provider to sync. The
provider-specific work is done by a small bundled Swift helper.

---

## Detection and the sidebar section [important]

**Behaviour**
- The sidebar has a **CLOUD** section listing every synced cloud location found
  on this Mac. The section is hidden when there are none.
- Locations, in this order:
  1. **iCloud Drive**: `~/Library/Mobile Documents/com~apple~CloudDocs`, if it
     exists.
  2. Every folder directly inside `~/Library/CloudStorage` (where macOS puts
     File Provider stores such as `Dropbox-…`, `GoogleDrive-<account>`,
     `OneDrive-Personal`, `Box-…`), sorted alphabetically by label,
     case-insensitively.
  3. A legacy `~/Dropbox` folder, if it exists and no location is labelled
     "Dropbox" yet.
- **Labels**: the folder name up to the first "-" (`OneDrive-Personal` →
  "OneDrive"), with "GoogleDrive" shown as "Google Drive". When two locations
  would get the same label (two accounts of one provider), append the rest of
  the folder name to tell them apart ("OneDrive — Personal",
  "OneDrive — Contoso").
- Each row shows the location's real macOS icon (from NSWorkspace) and a
  tooltip with the label and full path; clicking navigates the active pane
  there. These rows have no context menu of their own.
- The list is cached and re-scanned in the background every couple of seconds
  (and immediately when `/Volumes` changes, see spec 25), so a newly signed-in
  provider appears without a restart. Scanning never runs on the UI thread.

**Which paths count as "cloud"**
- Anything under `~/Library/Mobile Documents` is iCloud (including app
  containers there).
- Anything under `~/Library/CloudStorage` is a third-party File Provider store.
- Everything else is local, and costs nothing extra in listings.

---

## Sync badges [important]

**Behaviour**
- Files that are **online-only** (their contents aren't on disk; the kernel
  marks such placeholders with the "dataless" file flag) get a small round
  badge at the bottom-right corner of their icon: a blue disc with a small
  downward arrow ("download this").
- Files that NotFinder is currently **downloading or evicting** get the same
  badge in amber ("working").
- Fully local files and folders get no badge. Folders never show the
  online-only badge themselves.
- Badges appear wherever file icons are drawn in the file area (List rows,
  Icon and Column cells, the Gallery filmstrip); the badge scales with the
  icon (about 11 px for 16 px list icons, about 16 px for large icons) and has
  a thin ring in the background colour to separate it from the icon.

**Details & edge cases**
- Only files under a cloud root are checked. The flag is read with a plain
  local stat (placeholders live on disk; only their bytes are remote), cached
  per path for about 3 seconds, at most ~20,000 cached paths (expired entries
  are dropped first, everything if still over the cap).
- Reading the flag lazily at draw time is intentional: it is not reliably
  captured during bulk directory enumeration.

---

## Download Now / Download Contents [important]

**Behaviour**
- Context menu on a single cloud item (spec 21): **Download Now** for an
  online-only file, **Download Contents** for a folder that contains at least
  one online-only file (anywhere below it).
- NotFinder collects the online-only files to fetch: the file itself, or the
  folder's online-only descendants, at most **2,000** files.
- Each of them immediately shows the amber badge. The helper is run for one
  file at a time in the background; each file's badge clears as soon as its
  request finishes, so the user sees progress file by file.
- Each request has a generous deadline enforced by NotFinder as a backstop
  (about 330 s; the helper's own limit is 300 s for third-party providers and
  30 s for iCloud), so one stuck file can't block the rest; on expiry the
  helper is killed and reaped and the file counts as failed with a "timed out
  talking to the cloud provider" reason.
- When everything has been tried: failures are reported in the error toast —
  one file: "Couldn't download “name”: reason"; several: "Couldn't download N
  files (e.g. “name”: reason)". If the pane still shows the same folder it is
  reloaded so freshly downloaded files lose their badge.

**Details & edge cases**
- iCloud downloads are asynchronous in the system daemon: the helper returns
  once the request is accepted, so a large iCloud file may still show the blue
  badge after the reload until the system finishes; the next refresh shows the
  real state.
- Third-party downloads only work while the provider's app is running.

---

## Free Up Space [important]

**Behaviour**
- Context menu on a single **iCloud Drive** item: **Free Up Space** (file) or
  **Free Up Space in Folder** (folder), shown only when at least one file
  there is downloaded.
- Evicts the local copies (keeping the items online-only): the file itself or
  up to **5,000** downloaded descendants. They show the amber badge while
  working; the pane reloads when done.
- Errors: the last helper error is shown in the error toast.
- Not offered for third-party providers: their eviction is driven by the
  provider's own app.

---

## Sync Now [important]

**Behaviour**
- Offered as **Sync Now** on a cloud folder's context menu, **Sync Now with
  <Provider>** on the background menu of a cloud folder, and by **Refresh (⌘R)**
  while the pane shows a cloud folder (elsewhere ⌘R just reloads).
- Purpose: providers often apply remote changes without updating the folder's
  modification date, so the normal folder watcher misses them; and a File
  Provider store only syncs while its app runs.
- Flow:
  1. A persistent notice "Syncing changes with <Provider>…" appears.
  2. NotFinder snapshots the folder (each visible entry's size, modification
     date and online-only state; dotfiles and the custom-icon file are
     ignored because providers never sync them).
  3. The helper is asked to sync the folder. For Dropbox, OneDrive, Google
     Drive and Box, if the provider's app isn't running it is launched in the
     background without stealing focus; the notice then becomes "Started
     <Provider> — syncing changes…". The helper then does a coordinated read
     of the folder so the File Provider daemon re-enumerates it (bounded to
     about 15 s).
  4. NotFinder polls once a second: a fresh snapshot, plus the helper's count
     of items in the folder still downloading or uploading. The notice shows
     " N items transferring" or " N so far" while this runs.
  5. It finishes when nothing is transferring and the listing has been stable
     for 2 seconds after a change ("settled"); or when nothing changed and
     nothing transferred for a quiet period (8 s, or 30 s if the provider app
     had to be started); or after a hard cap of 5 minutes.
  6. The folder is reloaded and an auto-dismissing notice says: "Up to date
     with <Provider>." (no changes), "Synced N change(s) from <Provider> —
     folder updated.", or, at the cap, that the provider is still syncing in
     the background and the folder shows what has arrived so far.
- Leaving the folder, closing the pane, or starting another Sync Now ends the
  watch and removes its notice.
- If the provider's app isn't installed, or starting it fails, the error toast
  says the folder can't sync because the app isn't installed / couldn't be
  started.

---

## Availability rules [important]

- All cloud actions are hidden when the helper isn't bundled (development
  builds without the Swift toolchain); Refresh then just reloads.
- Cloud actions are only offered for single targets (not multi-selections) and
  never on SFTP tabs.
- `<Provider>` names used in labels/notices: the sidebar label of the store
  containing the folder, or "iCloud Drive".

---

## The cloud helper (`nf-cloud`) [important]

A small Swift command-line tool in `helpers/`, compiled as a universal binary
(arm64 + x86_64, deployment target macOS 12) and bundled next to the app's main
executable, signed before the app bundle is sealed. NotFinder runs it as a
subprocess with stdin closed, stdout read, and stderr captured (drained on a
separate thread so a chatty helper can't block). It is a separate process
because these Foundation/File Provider calls can block for a long time.

**Commands** (one path argument each):
- `download <file>`
  - iCloud: ask Foundation to start downloading the ubiquitous item.
  - Third-party: perform a coordinated read (NSFileCoordinator) of the file and
    read its contents (memory-mapped if safe), which makes the File Provider
    extension materialise it.
- `evict <file>`
  - iCloud: ask Foundation to evict the ubiquitous item.
  - Third-party: refuse with a clear message that freeing space is only
    supported for iCloud Drive here and to use the provider's app.
- `sync <folder>`
  - For a `~/Library/CloudStorage/<Provider>-…` store whose provider is known
    (Dropbox, OneDrive, Google Drive, Box — matched by the folder-name prefix
    and checked against the provider's bundle identifiers), launch the provider
    app in the background if no instance is running. Fail with a message if it
    isn't installed or can't be started.
  - Then a coordinated read of the folder listing, waited for at most ~15 s.
  - Report whether the app had to be launched (and which).
- `status <folder>`
  - Count the folder's direct, non-hidden children (ignoring the custom-icon
    file) whose ubiquitous resource values say they are downloading or
    uploading; report the count.

**Contract**
- Success: exit status 0 and a single line on stdout (a small JSON object is
  recommended, e.g. ok / launched app name / busy count).
- Failure: one line on stderr and a non-zero exit status. The line is JSON
  with an English text and its values, which NotFinder translates (spec 42),
  or a message of macOS as it is. NotFinder shows the last non-empty line.
- The blocking provider calls run on a worker thread while the main thread
  enforces a deadline: 300 s for third-party downloads, 30 s otherwise. On
  expiry the helper prints a timeout message and exits non-zero. An
  environment variable (e.g. `NOTFINDER_CLOUD_TIMEOUT`, seconds) overrides the
  deadline for tests.
- The helper treats a path as iCloud when it contains `/Library/Mobile
  Documents/`.

**Settings/persistence**: none. All state (busy set, sync session) is in memory.
