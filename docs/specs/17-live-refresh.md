# 17 — Live refresh

How NotFinder notices changes made on disk (by other apps, downloads, the
shell, NotFinder itself) and updates what is on screen without losing the
user's place.

Related specs: listing views (12, how a folder is read), sidebar (13, volume
and cloud lists, waterfall tree), tabs and panes (11).

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## What is watched [core]

### Behaviour
- NotFinder watches exactly what is on screen:
  - the current folder of each pane's **active** tab (local tabs only), and
  - in Column view, every folder shown as a column.
- Hidden (background) tabs are not watched. When a tab is selected, its folder
  is re-listed (old rows stay visible until the new listing arrives).
- The watched set is updated whenever it changes (navigation, tab switch, view
  change, split/close); re-targeting is cheap when nothing changed.
- Watching uses **FSEvents** (through a file-watching library), one
  **non-recursive** watch per folder: only changes to the folder's direct
  entries count. Changes deep inside a subfolder do not re-list the parent.
- The watcher runs on its own thread; re-targeting the FSEvents stream happens
  there, never on the UI thread.

### Details & edge cases
- FSEvents reports real paths (e.g. `/private/tmp/x` for `/tmp/x`). Watched
  folders are therefore registered under their canonical path and events are
  matched against it, while the pane keeps the spelling the user navigated to.
- Two panes may show the same folder (possibly spelled differently); both are
  updated, and the underlying watch is shared and only removed when neither
  shows it any more.
- If the watcher cannot be started at all, the poller below covers every
  folder.

---

## Event handling [core]

### Behaviour
- Events are **coalesced**: the first event starts a **100 ms** window; all
  events in that window form one batch, which is then handed to the UI. A
  constant stream of events cannot postpone a batch beyond its window.
- Ignored: pure access events, and changes to `.DS_Store` files.
- An event counts for a watched folder when the changed path is the folder
  itself or a direct child of it.
- For each batch:
  - cached data about every changed path is dropped: the computed folder size
    of the path and **all its ancestors** (spec 12), cached file info for the
    path and its parent, cached cloud placeholder state;
  - every pane whose current folder is in the batch is re-listed; if that pane
    is already loading, a single follow-up re-list is queued to run right after
    the current load finishes (instead of restarting, which a constantly
    written folder would starve);
  - every Column-view column whose folder is in the batch is marked stale and
    re-read in the background (the old column contents stay visible
    meanwhile).

---

## Polling fallback [core]

### Behaviour
- Once per second, off the UI thread, NotFinder checks a **signature** for
  every on-screen local folder that FSEvents does not cover:
  - folders on **network volumes** (only paths under `/Volumes`, `/Network`
    or `/net` are tested; a volume counts as network when statfs says it is not
    local, or when statfs fails) — FSEvents only reports changes made from this
    Mac, so these are never watched, only polled;
  - **cloud** folders (iCloud Drive, `~/Library/CloudStorage/*`, legacy
    Dropbox) — watched **and** polled, because providers can add files without
    events;
  - anything that failed to be watched.
- The signature is the folder's modification time; for cloud folders it also
  includes an order-independent hash of all entry names plus their count.
- A pane is skipped for that tick if it navigated in the meantime or is
  currently loading. A changed signature re-lists the pane (and marks its
  Column-view listing stale); in Column view each open column is checked the
  same way.
- The signature is taken just **before** a folder is read, so a change that
  races the read is still caught on the next tick.
- The same one-second tick also refreshes the sidebar's waterfall tree
  (spec 13) and saves the session layout if it changed (spec 11).

### Details & edge cases
- Remote (SFTP) tabs are never watched or polled; they refresh on navigation,
  ⌘R and after NotFinder's own remote operations.
- A slow network mount must never stall a frame: every stat and read for
  polling runs in the background.

---

## How changes appear [core]

### Behaviour
- A re-list uses the normal two-pass load (spec 12) but, because it is the
  same folder:
  - the existing rows stay on screen until the new listing arrives (no blank
    flash);
  - sizes and dates already known for names that are still present (and still
    of the same type) are carried over into the cheap pass, so cells don't
    flash `--` and size/date sorts don't jump around;
  - the tab's sort order (and Group by Kind) is re-applied, so a new file lands
    directly in its sorted position;
  - an active filter is re-applied to the new listing;
  - after the full pass, cached folder sizes and file info for entries whose
    size or modification time changed are discarded.
- New items simply appear in place; removed items disappear. There is no
  animation and no "new" badge in the baseline.
- Typical latency: about 100 ms after the change for watched local folders,
  up to about 1 s for polled folders.

---

## Selection and scroll preservation [core]

### Behaviour
- **Selection:** selected items that still exist stay selected. Items that
  disappeared are removed from the selection. Selected items that live in a
  different folder (deeper Column-view columns) are left alone.
- **Focused item:** if the focused item still exists, it stays focused. If it
  disappeared, the focus moves to the **nearest surviving item above it** in
  the previous display order, or, if there is none, the nearest surviving item
  below it; if nothing survived, the focus is cleared. When the focus moves and
  the selection became empty, the new focused item is also selected. (This
  makes deleting items one after another from the keyboard walk up the list.)
- **Scroll position:** a re-list of the same folder keeps the scroll offset
  (clamped if the list got shorter).
- **Inline rename** in progress is not interrupted by a re-list of the same
  folder; if the item being renamed disappears, the rename should be
  cancelled.
- **Pending reveal:** when NotFinder itself creates an item (new folder, new
  file, duplicate, paste…) and wants to reveal it before the folder has been
  re-listed, the reveal is remembered and performed (select + scroll to the
  middle) as soon as a listing containing it arrives.
- The inspector keeps showing the focused item; if it changed on disk its
  cached preview/info is invalidated and rebuilt.

### Details & edge cases
- FSEvents doesn't report that a folder's drive was unplugged. While two folders
  are compared, that is checked every 1.5 s, because an old result would be wrong
  then (spec 44).
- A comparison also follows what is inside of its folders, at any depth, and
  reads only the folder that changed. On network drives macOS reports only what
  this Mac changes there; Refresh reads everything again.
- If the pane's current folder itself is deleted or unmounted, the baseline shows an
  empty listing. *Recommended [important]:* navigate the tab to the nearest
  existing ancestor folder (and show a notice).
- After NotFinder's own operations (trash, move, copy, rename, undo, terminal
  commands), the affected panes re-list immediately rather than waiting for
  events.

---

## Sidebar and other live data [important]

### Behaviour
- Mounted volumes: `/Volumes` names are compared every 1.5 s; a change
  rescans the volume and cloud lists in the background and redraws the sidebar
  (spec 13).
- Waterfall tree: cached subfolder lists are validated against their folders'
  modification times every second (spec 13).
- Folder size totals and the cloud placeholder badges are refreshed as
  described above (cache invalidation on change, recomputed when the row is
  drawn).
