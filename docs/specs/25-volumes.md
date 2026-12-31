# 25 · Volumes and network shares

Mounted external drives, disk images and network shares: how NotFinder finds
them, shows them in the sidebar, keeps the list current and ejects them.

---

## Detection [core]

**Behaviour**
- A volume is any directory directly inside `/Volumes`, with these exclusions:
  - the boot volume (the `/Volumes` entry that resolves to `/`);
  - mounts flagged **nobrowse** (mounted installer disk images, simulator
    runtimes, cryptexes and similar system mounts that Finder also hides).
    Read the flags from the kernel's mount table (`getfsstat`, "don't browse"
    flag); compare both the `/Volumes` path and its resolved target.
- Label: the entry's name in `/Volumes`. Sorted alphabetically,
  case-insensitively.
- Network shares mounted through Connect to Server (spec 24) or Finder land in
  `/Volumes` too and are listed the same way.
- Each volume uses its real macOS icon (NSWorkspace), so USB sticks, external
  disks, disk images and servers look like they do in Finder.

**Details & edge cases**
- Detection must never run on the UI thread: a stale network mount can block a
  stat for a long time.
- Network paths (under `/Volumes/`, `/Network/` or `/net/` and on a file system
  that isn't local according to `statfs`) are treated as slow: the folder
  watcher polls them instead of relying on file-system events (live refresh
  spec), and all their I/O stays off the UI thread.

---

## Sidebar entries [core]

**Behaviour**
- Volumes appear at the top of the sidebar's **SERVERS** section (followed by
  saved SFTP servers and **Connect to Server…**, spec 24). The boot disk and the
  home folder are not repeated here (they live in Favorites).
- Each row: icon, name (truncated), and on the right an **eject button** (⏏)
  with the tooltip "Eject “name”". The tooltip of the row itself shows the name
  and the full path.
- Click on the row: navigate the active pane to the volume. The row is
  highlighted when the active pane is at the volume's root.
- Click on ⏏: eject (the row's own navigation must not fire).
- Right-click: **Open** and **Eject** (spec 21).
- In the collapsed (icon-only) sidebar only the icon is shown.

---

## Go to Computer [core]

**Behaviour**
- Go › Computer (⇧⌘C) shows the Mac's drives, as in Finder: the folder
  `/Volumes`, with the startup disk and every mounted volume (issue #101).
- The startup disk is only a link to `/` in there. Going to it leads to `/`
  itself, not to "/Volumes/Macintosh HD": the tab, the breadcrumb and
  bookmarks have the short path. The same goes for folders below it and for
  typed paths ("/Volumes/Macintosh HD/Users" is `/Users`).
- Volumes flagged **nobrowse** (see "Detection") count as hidden items: they
  appear dimmed while hidden files are shown.

**Details & edge cases**
- It is a normal folder, so its tab is called "Volumes" and the folder above
  it is `/`. Finder's view is a place of its own, named after the Mac, and
  also holds Network.
- Only places to go to are shortened. Commands on the startup disk's row work
  on the link, so that deleting it can never mean the disk.
- Delete Immediately leaves the drives in there alone and points to Eject
  (spec 20).

---

## Refresh [core]

**Behaviour**
- Plugging in or ejecting a drive (in NotFinder, Finder or the system) shows
  up within about 1.5 seconds: a background loop lists the names in
  `/Volumes` every ~1.5 s and, when the set changed, rescans volumes and cloud
  locations (spec 23) and redraws the sidebar.
- In addition the sidebar's cached list of volumes and cloud locations is
  considered stale after ~2 s and is refreshed in the background the next time
  the sidebar draws; the old list is shown until the new one is ready (no
  blocking, no flicker).
- (Optionally, NSWorkspace mount/unmount notifications may trigger the rescan
  immediately; the polling stays as a fallback.)

---

## Eject [important]

**Behaviour**
- Eject from the ⏏ button or the row's context menu.
- First, in every window, every pane whose current *local* tab is inside the volume navigates
  to the home folder (so NotFinder itself doesn't keep the volume busy); the
  active pane stays the active pane.
- A persistent notice "Ejecting “name”…" appears.
- In the background NotFinder asks the system to **eject** the volume (Disk
  Arbitration / `diskutil eject`), which, like Finder, takes the whole physical
  disk with all its partitions offline. If eject fails and the mount still
  exists, it falls back to **unmount** (needed for network shares and some disk
  images). If the mount is already gone, that counts as success.
- The sidebar is rescanned immediately afterwards (not waiting for the next
  poll).
- Result notice (auto-dismissing): "Ejected “name”" or "Couldn't eject “name”:
  <reason>", where the reason is the last line of the system's error output
  (typically that the volume is in use by some process).

**Details & edge cases**
- Column caches and anything else holding paths inside the volume are
  dropped.
- Ejecting never deletes or moves data.

---

## Settings/persistence

- None. Volumes are discovered live.
