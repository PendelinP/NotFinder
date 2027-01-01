# 13 — Sidebar

The sidebar on the left edge of the main window: its sections, their order and
contents, how items are added, removed and reordered, icons, right-click
menus, the current-folder highlight, and the collapsed icon rail.

Related specs: window layout (10, widths), tabs and panes (11), live refresh
(17). The Connect to Server dialog, SFTP servers and cloud actions have their
own specs.

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## Sidebar frame and toggle [core]

### Behaviour
- Expanded: **220 px** wide (default; resizable per spec 40 F02). Collapsed
  ("icon rail"): **52 px** wide. Sidebar background colour, 1 px hairline border on the
  right, scrolls vertically when its content is taller than the window, 12 px
  bottom padding.
- The **Drop Stack** (spec 43) sits below the scrolling part, behind a hairline,
  and is always in view. Folded it is one line, which opens its panel while the
  pointer is over it.
- The first row is a **collapse / expand chevron**: « right-aligned when
  expanded (tooltip "Collapse sidebar"), » centred when collapsed (tooltip
  "Expand sidebar"). Dim, primary colour on hover.
- The View menu's "Hide/Show Sidebar" (⌃⌘S) toggles the same state.

### Settings/persistence
- Collapsed state: persisted preference, default **expanded**.

---

## Section order and headers [core]

> **Extended by spec 40.** F11 adds a Devices section (boot disk, local
> drives, phones), F14 Saved Searches, F01 an Explorer-style tree with a
> This Mac section, F25 removable Favorites, F37 Favorites in the user's own
> order, F02 a resizable sidebar, F34 a Network section below Servers. The
> combined order is listed in spec 40 ("Combined sidebar order") and wins over
> the baseline order below. F40 lets the user drag the sections into an order
> of their own. F43 adds Finder's Smart Folders below Saved Searches.

### Behaviour
Baseline order, top to bottom:

1. **Favorites**
2. **Bookmarks**
3. **Groups** — one section per group, only when the "Sidebar groups" setting
   is on
4. **Recent Folders** — only when the "Recent folders" count setting is
   above 0 (recently opened *files* are Recents in Favorites, spec 40 F27)
5. **Cloud** — only when at least one cloud location exists
6. **Servers**
7. **Waterfall** — only when the "Waterfall folder tree" setting is on, the
   sidebar is expanded, and the active tab is local

- **Section header** (expanded sidebar): a disclosure triangle (▾ open, ▸
  collapsed) in a 10 px slot, then the title in small (11 px) upper-case muted
  text; 12 px horizontal padding, 16 px above, 4 px below; text turns primary
  on hover. Clicking the header collapses or expands the section's items;
  dragging it moves the section (spec 40 F40).
  Some headers carry a trailing control on the right (Bookmarks' **+**).
- Group section titles are the group name in upper case.

### Details & edge cases
- In the collapsed rail, headers are replaced by a 1 px horizontal divider
  (border colour, 8 px side margin, 4 px vertical margin) between sections, and
  every section's items are shown regardless of their collapsed state.

### Settings/persistence
- Which sections are collapsed is persisted (keyed by section, and by group
  name for groups). Default: all expanded.

---

## Opening and closing [nice]

Sections, groups, and folders in the trees (spec 40 F01, Waterfall) open and
close with the same short animation, the **cascade**. Idea: Mike of Let Mike
Help ([#44](https://github.com/PendelinP/NotFinder/issues/44)).

### Behaviour
- **Opening:** everything below moves down over 260 ms (ease-out). The rows
  fade in one after the other, 25 ms apart, each sliding 14 px from the left
  over 165 ms. From the eighth row on they arrive together, so opening never
  takes longer than 340 ms.
- **Closing:** the rows are folded away over 140 ms, without the cascade.
- The triangle makes its quarter turn in 150 ms.
- Clicking again halfway turns the motion around from where it is.

### Details & edge cases
- Only the user's own clicks are animated. Folders that open by themselves
  (the open folder's ancestors under This Mac) are open at once, because the
  sidebar scrolls to the row.
- With **Reduce motion** on in macOS's Accessibility settings, everything opens
  and closes at once.
- The rows move by at most the window's height, so that a folder with hundreds
  of subfolders opens as calmly as a small one.

---

## Sidebar item rows [core]

### Behaviour
- Expanded row: rounded, 8 px horizontal margin, 8 px horizontal padding, 4 px
  vertical padding, a 16 px icon, 8 px gap, the label (single line, clipped,
  in the Text size of Settings › General › Explorer, 13 px by default, spec
  12; the row grows with it), and an optional trailing control (the ⏏ eject
  button on volumes).
- Rail row: icon only, centred, 4 px horizontal margin; trailing controls and
  labels are hidden.
- Colours: muted text normally; hover background on hover; selection
  background while pressed.
- **Current-folder highlight:** the row whose path is exactly the active
  pane's active tab's current folder is drawn with the surface background and
  primary text (and gets no hover effect). Only exact matches highlight, not
  ancestors. Bookmark and group rows that point at files never highlight.
- **Tooltips** show the path with the home folder abbreviated to `~`. In the
  rail (or when the label equals the path) the tooltip shows the label on the
  first line and the path on the second.
- Clicking a folder row navigates the **active pane** to it (a normal history
  navigation, spec 11).

### Details & edge cases
- The sidebar never touches the disk while drawing: whether a bookmark or group
  member is a folder comes from a small cache that is filled on first sight
  (one synchronous check) and refreshed in the background every few seconds,
  so a dead network path can't freeze the UI.

---

## Favorites [core]

### Behaviour
- Baseline: a fixed list (spec 40 F25 lets the user remove and restore entries,
  F37 drag them into another order), in this order, each shown only if that
  folder exists: Applications (`/Applications`), Desktop, Documents, Downloads,
  Pictures, Music, Movies (the latter six in the home folder).
- Icons are the real macOS special-folder icons for those paths (an icon pack
  may override them).
- Click navigates. No right-click menu, no add/remove/reorder.

### Details & edge cases
- The home folder and the startup disk are not listed in Favorites in the baseline
  (they are reachable from the Go menu, ⇧⌘H and the breadcrumb root).

---

## Bookmarks [core]

### Behaviour
- User-pinned files and folders.
- **Add:**
  - the **+** at the right end of the Bookmarks header (tooltip "Pin current
    folder") pins the active tab's current folder;
  - the listing's context menu › "Add to Bookmarks" pins any single file or
    folder;
  - pinning something already pinned does nothing; new bookmarks go to the
    end.
- **Rows:** label = the bookmark's own name if it has one, else the item's name;
  icon = its file-type icon (folders get the folder icon). Clicking a folder
  bookmark navigates; clicking a file bookmark opens it in its default app.
  The tooltip shows the real path.
- **Empty state:** muted hint "Click + to pin a folder" (not shown in the rail).
- **Right-click menu** (minimum 180 px wide):
  - Move Up (unless first), Move Down (unless last),
  - a separator (when there is more than one bookmark),
  - Rename Bookmark…,
  - Remove Bookmark.
- **Rename Bookmark…** gives the bookmark a name of its own, so that two
  folders called "Website" can be told apart. (Asked for in
  [#45](https://github.com/PendelinP/NotFinder/issues/45); the mockups are in
  `docs/mockups/rename-bookmark.html`, variant B.)
  - A modal dialog (360 px wide, dimmed backdrop) with a field holding the
    current name, selected. Any text goes, also with a `/`. Below it: `Only the
    name in the sidebar changes. The folder is still called "Website".` ("The
    file …" for a file.)
  - Rename or Return renames, Cancel, Esc or a click on the backdrop doesn't.
  - **Use Folder Name** ("Use File Name"), at the left end of the buttons and
    only while the bookmark has its own name, brings the item's back with one
    click. So does an empty field, whose placeholder is the item's name, and
    typing exactly that name.
  - Blanks at the start of a name stay, those at its end don't: people indent
    bookmarks with them to show a hierarchy
    ([#98](https://github.com/PendelinP/NotFinder/issues/98)).
  - The buttons always stand side by side: where they need more than 360 px, as
    in German, the dialog is wider.
  - The own name shows wherever the bookmark does: the row, the chip while it is
    dragged, the rail's tooltip and the folder picker (spec 40). Tabs, the path
    bar and other sections show the folder, so they keep its real name.
- The listing's context menu shows "Remove Bookmark" instead of "Add to
  Bookmarks" for an item that is already pinned.
- **Reorder by drag:** drag a bookmark row up or down; a floating chip with
  its name follows the pointer and a line in the accent colour shows where it
  lands. It works exactly like dragging Favorites (spec 40 F37): the 6 px
  before a press becomes a drag, Esc, letting go outside the section, folders
  moving with their expanded subfolders, the icon rail.

### Details & edge cases
- In the rail, the **+** appears as its own centred row under the divider
  that precedes the Bookmarks section.
- **A bookmark whose item doesn't exist stays**, in the sidebar and in the file:
  its folder may still come, such as one in a cloud drive that hasn't synced
  yet on a new Mac. The row is pale (60 % opacity) with the plain folder icon,
  and its tooltip adds "Doesn't exist at the moment". Clicking it looks again:
  it opens if the item is there by now, else a notice says `"<path>" doesn't
  exist at the moment`. Its menu has everything but Open in New Tab. The row
  turns normal within 3 s of the item appearing.
- Files dropped on a bookmark go into its folder, as on every folder of the
  sidebar (spec 15 "The sidebar"). Dropping doesn't pin anything in the
  baseline. *Recommended [nice]:* pin folders dropped between two bookmarks or
  on the section's header.

### Settings/persistence
- The ordered bookmark list is persisted in `bookmarks.json` (below).

### The bookmarks file

`bookmarks.json` in the support folder is made to be written by scripts and kept
under version control ([docs/BOOKMARKS.md](../BOOKMARKS.md) explains it to
users):

```json
{
  "paths": [
    "~/some-user",
    { "path": "~/Library/CloudStorage/Dropbox/some-user", "name": "Dropbox/some-user" }
  ]
}
```

- **Entries:** a path, or an object with `path` and maybe `name`. Paths start
  with `/`, or with `~` for the home folder. A blank name means none; blanks of
  any kind at the start of a name are shown, those at its end aren't. Files from
  before names (up to 0.1.26) are lists of paths and load as they are.
- **Writing keeps what is there.** Only entries the user changes are written
  anew. All others keep their text (`~`, the order of their fields), and so do
  line breaks, indentation and other fields. A renamed path becomes an object, an
  object that loses its name a path again (unless it has other fields).
  New entries are written with `~` if another entry has one, else in full.
- **Repeated paths** (`~/a` and `/Users/anna/a/` are the same) are one bookmark,
  at the first place and with the first name given. The next change in the app
  tidies them up in the file.
- **Entries NotFinder doesn't understand**, such as a relative path or one from a
  newer version, aren't shown. They stay in the file, and the log names them.
- **Changes from outside** show up right away: the support folder is watched,
  so replacing the file by renaming counts too. Reading never writes, so
  NotFinder's own writes can't cause a loop.
- **Both at once:** a change in the app is made to what the file says at that
  moment, so it doesn't undo what a script has just written.
- **A broken or half-written file** neither empties the list nor is overwritten.
  The last good list stays, with the hint "bookmarks.json can't be read" below it
  (tooltip: the mistake and its line). NotFinder looks a second time after 0.6 s
  before it says so. Changes in the app are refused with an error toast until
  the file is fixed.
- **A deleted or blank file** leaves the list as it is until NotFinder quits; the
  next change writes it anew.
- If the file can't be written, the change is taken back and an error toast
  says why.
- The file may be a **symbolic link**. It stays one, and the file behind it is
  written. That one isn't watched but read every 3 s.

### Tests
- Reading and writing the file, byte for byte; names; repeated and unknown
  entries (`sidebar/store/bookmarks/`).
- Changes by the app and by a script in any order, broken, missing and
  write-protected files, links (`sidebar/store/bookmarks/sync.rs`).
- What a typed name means (`sidebar/bookmark_dialog.rs`).

---

## Groups [nice]

### Behaviour
- Optional feature, enabled by the setting "Sidebar groups" (default **off**).
  A group is a named collection of files and folders shown as its own sidebar
  section.
- **Create:** right-click empty sidebar space (or a group header) › "New
  Group". A modal dialog (360 px wide, dimmed backdrop) titled "New Group" has
  a single name field (placeholder "Group name") and Cancel / Create buttons.
  Return creates, Esc or a click on the backdrop cancels. Blank names and names
  that already exist are ignored (the dialog closes without creating).
- **Add members:** the listing's context menu shows "Add to Group ▸" with one
  entry per group (a check mark on groups that already contain the item);
  choosing a group adds the item. Adding an existing member does nothing. The
  submenu appears only when groups are enabled and at least one exists; with no
  groups it shows a disabled "No groups".
- **Member rows** look like bookmark rows (file-type icon, name). Clicking a
  folder navigates; clicking a file opens it.
- **Right-click a member** › "Remove from Group".
- **Right-click a group header** › "New Group", separator, "Delete Group".
  Deleting is immediate (no confirmation) and does not touch the files.
- **Empty group:** muted hint "Right-click a file to add it".
- In the rail, each group is a divider followed by its members' icons.

### Details & edge cases
- Members that no longer exist stay in the group (they are not pruned in the
  baseline); clicking one shows the same notice as for a bookmark.
- Right-clicking empty sidebar space does nothing when groups are disabled.

### Settings/persistence
- "Sidebar groups" toggle: persisted, default off.
- Groups (name and ordered members) are persisted.

---

## Recent Folders [important]

Titled "Recents" before spec 40 F27 brought Finder's Recents (recently opened
files) into Favorites; this section lists folders and is titled **Recent
Folders**.

### Behaviour
- The most recently visited **local** folders, newest first, without
  duplicates. Every local navigation (including back/forward) moves the folder
  to the top. Remote folders are never recorded.
- Up to **12** are remembered; the sidebar shows the first N, where N is the
  "Recent folders" setting (0–12, default **3**). With 0 the section is hidden.
- Rows use the generic folder icon and the folder's name ("Macintosh HD" for
  the root). Clicking navigates.
- **Empty state:** muted hint "No recent folders".

### Details & edge cases
- No right-click menu and no way to remove a single entry in the baseline.
- Entries whose folders no longer exist are dropped at startup.

### Settings/persistence
- "Recent folders" count: persisted, default 3, stepper 0–12 ("Off" at 0).
- The recents list is persisted.

---

## Cloud [important]

### Behaviour
- Lists cloud-storage folders that macOS syncs to disk:
  - **iCloud Drive** (the user's iCloud Drive documents folder in the home
    Library), first, if present;
  - every provider folder inside `~/Library/CloudStorage` (Dropbox, Google
    Drive, OneDrive, Box, …), sorted case-insensitively by label. The label is
    the part of the folder name before the first "-" (so an account suffix is
    dropped); "GoogleDrive" is shown as "Google Drive";
  - a legacy `~/Dropbox` folder, if present and no "Dropbox" entry exists yet.
- Icons are the real macOS icons of those folders. Clicking navigates.
- The whole section is hidden when there are no cloud locations.

### Details & edge cases
- The list is rescanned in the background at most every ~2 s (the first scan
  at startup is synchronous so the sidebar is complete on first paint), and
  immediately when a volume is mounted or unmounted (see Live updates).
- Cloud sync actions (download, free up space, sync now) live in the listing's
  context menu; see the cloud spec.

---

## Servers [important]

### Behaviour
The section contains, in order:

1. **Mounted volumes** (baseline; with spec 40 F11, local drives move to the
   Devices section and only network shares stay here) — every entry in
   `/Volumes` that is a folder, except the startup volume and mounts flagged
   `nobrowse` (installer disk images,
   simulator runtimes and similar, which Finder hides too). Sorted
   case-insensitively by name. Icon: the volume's real macOS icon. Click
   navigates. Each row has a **⏏** eject button at its right end (tooltip
   `Eject "<name>"`), dim, highlighted on hover; clicking it ejects without
   navigating.
   Right-click › **Open**, separator, **Eject**.
2. **Saved SFTP servers** — a network glyph and the server's name; tooltip
   shows the name and its `sftp://` address. Click connects and opens the
   server in a new tab. Right-click › **Connect**, **Edit…**, **Remove**
   (remote spec).
3. **Connect to Server…** — a globe glyph and that label; opens the Connect to
   Server dialog (remote spec).

### Eject
- Before ejecting, every pane of every window currently showing a folder on that volume is
  navigated to the home folder (so NotFinder itself doesn't keep the volume
  busy); the active pane stays active.
- A sticky notice shows `Ejecting "<name>"…` (spec 14). The eject runs in the
  background using the system disk utility: first a full eject of the disk
  (all its partitions, like Finder), falling back to an unmount (network shares
  and some images only support that).
- Then the notice changes to `Ejected "<name>"` or, on failure,
  `Couldn't eject "<name>": <reason>` (the reason is the tool's last error
  line, e.g. which process is using the volume); both auto-hide after 6 s.
- The sidebar list is rescanned right away.

### Details & edge cases
- The boot disk and home folder are intentionally not repeated here.
- In the rail, volume rows show only their icon (no eject button); eject is
  still available from their right-click menu.

---

## Waterfall folder tree [nice]

### Behaviour
- Optional (setting "Waterfall folder tree", default **off**). Shown at the
  bottom of the expanded sidebar under a "WATERFALL" header, only for local
  tabs.
- An expandable tree of the **active tab's current folder's** subfolders
  (subfolders only; sorted case-insensitively by name). Folder symlinks count
  as folders. Dot-folders are hidden; for consistency with 00-decisions #11
  they should appear when "Show hidden files" is on (the baseline always hides
  them).
- This bottom-of-sidebar tree is separate from spec 40 F01's Explorer-style
  tree; both can exist.
- Each row: indentation 8 px + 12 px per depth level, a 12 px disclosure slot,
  the 16 px folder icon, the name (clipped). Rows look like other sidebar rows;
  the row for the active folder is highlighted.
- The disclosure triangle (▸ collapsed, ▾ expanded) appears only on folders
  that themselves contain subfolders; others get an empty slot of the same
  width so names line up. Clicking the triangle expands/collapses that folder
  in place; clicking the row (name/icon) navigates the active pane there.
- **Empty state:** muted hint "No subfolders".

### Details & edge cases
- Subfolder lists are read off the main thread. To know which rows need a
  triangle, NotFinder reads one level beyond what is visible (each visible
  folder's own subfolders). While a level is still loading, rows show the empty
  slot rather than a triangle that might disappear.
- Expanded state is kept while navigating (by path) but not persisted.
- The tree refreshes live: about once a second the cached folders'
  modification times are checked off-thread; a changed folder is re-read, a
  vanished one is forgotten (and collapsed).
- Hidden in the rail and for remote tabs.

### Settings/persistence
- "Waterfall folder tree": persisted, default off.

---

## Sidebar context menus [important]

### Behaviour
- Right-click menus open at the pointer, kept inside the window, at least
  180 px wide, using the app's menu style (background, text colour and font
  size from Settings), with a strong-border outline and shadow.
- Contents per target:
  - empty sidebar space: New Group (only when groups are enabled);
  - bookmark: Move Up / Move Down / Rename Bookmark… / Remove Bookmark;
  - group header: New Group / Delete Group;
  - group member: Remove from Group;
  - volume: Open / Eject;
  - SFTP server: Connect / Edit… / Remove;
  - group or file on the Drop Stack: spec 43;
  - computer in Network (spec 40 F34): Open / Connect As… / Open over SFTP /
    Copy Address / Add to Servers (spec 21).
- If a menu would be empty it shows a single disabled "No actions" row.
- A left or right click anywhere outside the menu closes it.
- Favorites, Recent Folders, Cloud rows and the waterfall have no right-click menu in the
  baseline.

---

## Collapsed icon rail [important]

### Behaviour
- Same sections and order as the expanded sidebar, but:
  - icons only, centred, each with a tooltip of label + path;
  - section headers replaced by 1 px dividers;
  - collapsed sections still show their items;
  - empty-state hints, eject buttons and the Waterfall tree are hidden;
  - the Bookmarks **+** becomes a centred row of its own (tooltip "Pin current
    folder");
  - SFTP servers and Connect to Server show just their glyphs;
  - the Drop Stack is a button with the number of files on it at the bottom of
    the rail (spec 43).
- The current-folder highlight works the same way.

---

## Live updates [important]

### Behaviour
- Plugging in or ejecting a drive (in NotFinder or elsewhere) updates the
  Servers section without user action: the names in `/Volumes` are checked
  every **1.5 s**; on a change the cloud and volume lists are rescanned in the
  background and the sidebar redraws.
- Cloud and volume lists are otherwise refreshed in the background at most
  every ~2 s while the sidebar is being drawn; folder/file checks for bookmarks
  and group members every ~3 s.
- Changes to `bookmarks.json` show up right away (see Bookmarks).
- Real macOS icons for newly appeared volumes and cloud folders are fetched
  when they first show up (on navigation or startup, never while drawing).
