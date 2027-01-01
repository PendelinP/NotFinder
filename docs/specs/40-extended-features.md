# 40 · Extended features

Behavioural specifications for 26 features that sit on top of NotFinder's
core browser (tabs, panes, sidebar, palette, file operations, themes,
Settings). Each section briefly restates the baseline it changes, so it can be
read and implemented on its own. Android phones over USB are large enough to
get their own document: see [41-android-phones.md](41-android-phones.md).

## Where these features come from

F01–F26 began as pull requests to
[Shuffle](https://github.com/WizenPainter/shuffle) by Jaime Guzman, the file
manager NotFinder started from, and were re-implemented for NotFinder from
these specs. F03–F26 and the Android phone support
([41-android-phones.md](41-android-phones.md),
[#65](https://github.com/WizenPainter/shuffle/pull/65)) are the ideas and
design work of [marcelkb](https://github.com/marcelkb).

| ID | Shuffle pull request | By |
| :-- | :-- | :-- |
| F01 | [#41](https://github.com/WizenPainter/shuffle/pull/41) | [Philipp Pendelin](https://github.com/PendelinP) |
| F02 | [#42](https://github.com/WizenPainter/shuffle/pull/42) | [Philipp Pendelin](https://github.com/PendelinP) |
| F03 | [#44](https://github.com/WizenPainter/shuffle/pull/44) | [marcelkb](https://github.com/marcelkb) |
| F04 | [#45](https://github.com/WizenPainter/shuffle/pull/45) | [marcelkb](https://github.com/marcelkb) |
| F05 | [#46](https://github.com/WizenPainter/shuffle/pull/46) | [marcelkb](https://github.com/marcelkb) |
| F06 | [#47](https://github.com/WizenPainter/shuffle/pull/47) | [marcelkb](https://github.com/marcelkb) |
| F07 | [#48](https://github.com/WizenPainter/shuffle/pull/48) | [marcelkb](https://github.com/marcelkb) |
| F08 | [#49](https://github.com/WizenPainter/shuffle/pull/49) | [marcelkb](https://github.com/marcelkb) |
| F09 | [#50](https://github.com/WizenPainter/shuffle/pull/50) | [marcelkb](https://github.com/marcelkb) |
| F10 | [#51](https://github.com/WizenPainter/shuffle/pull/51) | [marcelkb](https://github.com/marcelkb) |
| F11 | [#52](https://github.com/WizenPainter/shuffle/pull/52) | [marcelkb](https://github.com/marcelkb) |
| F12 | [#53](https://github.com/WizenPainter/shuffle/pull/53) | [marcelkb](https://github.com/marcelkb) |
| F13 | [#54](https://github.com/WizenPainter/shuffle/pull/54) | [marcelkb](https://github.com/marcelkb) |
| F14 | [#55](https://github.com/WizenPainter/shuffle/pull/55) | [marcelkb](https://github.com/marcelkb) |
| F15 | [#56](https://github.com/WizenPainter/shuffle/pull/56) | [marcelkb](https://github.com/marcelkb) |
| F16 | [#57](https://github.com/WizenPainter/shuffle/pull/57) | [marcelkb](https://github.com/marcelkb) |
| F17 | [#58](https://github.com/WizenPainter/shuffle/pull/58) | [marcelkb](https://github.com/marcelkb) |
| F18 | [#59](https://github.com/WizenPainter/shuffle/pull/59) | [marcelkb](https://github.com/marcelkb) |
| F19 | [#60](https://github.com/WizenPainter/shuffle/pull/60) | [marcelkb](https://github.com/marcelkb) |
| F20 | [#61](https://github.com/WizenPainter/shuffle/pull/61) | [marcelkb](https://github.com/marcelkb) |
| F21 | [#62](https://github.com/WizenPainter/shuffle/pull/62) | [marcelkb](https://github.com/marcelkb) |
| F22 | [#63](https://github.com/WizenPainter/shuffle/pull/63) | [marcelkb](https://github.com/marcelkb) |
| F23 | [#66](https://github.com/WizenPainter/shuffle/pull/66) | [marcelkb](https://github.com/marcelkb) |
| F24 | [#67](https://github.com/WizenPainter/shuffle/pull/67) | [marcelkb](https://github.com/marcelkb) |
| F25 | [#68](https://github.com/WizenPainter/shuffle/pull/68) | [marcelkb](https://github.com/marcelkb) |
| F26 | [#69](https://github.com/WizenPainter/shuffle/pull/69) | [marcelkb](https://github.com/marcelkb) |

**Priority legend**

* **P0**: safety or data-integrity behaviour; ship with the feature it guards.
* **P1**: important for the product promise (Windows switchers, Finder parity).
* **P2**: polish; worth doing, can follow later.

**Terms used below**

* *Notice*: the app's transient, auto-dismissing notice toast (spec 14).
* *Error toast*: the sticky toast with a red ⚠ and a ✕ used for remote
  (SFTP/phone) failures; it stays until dismissed or until the next successful
  remote action.
* *Status flash*: a short-lived badge in the status bar (new in F09).
* *Friendly path*: a path with the home folder shown as `~`.
* *Local tab*: a tab showing a Mac folder (not an SFTP server, not a phone, not
  Settings, not a search-results tab).

## Overview

| ID | Feature | Priority | Areas touched |
| :-- | :-- | :-- | :-- |
| F01 | Explorer-style folder tree in the sidebar | P1 | sidebar, Settings › General, folder watcher |
| F02 | Resizable sidebar | P1 | sidebar, workspace layout, session |
| F03 | Say why New Folder / New File failed | P1 | file operations, notices |
| F04 | Explain the macOS refusal to become the folder app | P2 | Settings › General, LaunchServices |
| F05 | Esc closes the Settings window | P2 | Settings window, keyboard |
| F06 | Folder names in the normal text colour | P2 | list / icon / column views, theme |
| F07 | Open With suggests text editors for unclaimed text files | P2 | context menu, LaunchServices / UTType |
| F08 | A copy pasted into its own folder is named "name copy" | P1 | paste planning, naming rules |
| F09 | Select pasted items and flash "Copied N items" | P1 | file operations, selection, status bar |
| F10 | Replace / Keep Both / Skip dialog for taken names | P0 | paste and move, dialogs, Trash, undo |
| F11 | Devices section (boot disk and local drives) | P1 | sidebar, volumes |
| F12 | Folder total size in the status bar | P1 | status bar, folder-size walk |
| F13 | Free and total space at a drive's root | P1 | status bar, statfs |
| F14 | Saved searches in the sidebar | P2 | filter bar, context menu, sidebar, persistence |
| F15 | Finder Light / Finder Dark themes and selected-row colours | P2 | nf-theme, all file views |
| F16 | Explorer-blue selection for themes without their own | P1 | nf-theme |
| F17 | ⌘F as a rebindable Search shortcut | P1 | keymap, palette, menus |
| F18 | ⌘↩ in the palette shows a file in its folder | P2 | palette |
| F19 | All hits of a search in a results tab (⇧↩) | P1 | palette, tabs, list view, status bar |
| F20 | Full path in the title strip, click to copy | P1 | title strip, clipboard, window |
| F21 | Two-finger trackpad swipes go up and back down | P2 | panes, history, input |
| F22 | Flat view: files in all subfolders | P2 | listing, context menu, keymap |
| F23 | Apps and other packages behave like files | P1 | listing, icons, open, preview, sizes |
| F24 | Match the macOS light / dark appearance | P2 | nf-theme, Settings › Appearance, window |
| F25 | Remove default Favorites and bring them back | P2 | sidebar, Settings › General, persistence |
| F26 | About NotFinder panel with version and build ID | P2 | app menu, AppKit |
| F27 | Recents: the files opened lately | P1 | sidebar, tabs, list view, Spotlight, keymap |
| F28 | Disk Usage: what takes up the space | P1 | sidebar, tabs, nf-core scan, Trash, inspector, menus |
| F29 | Find Duplicates | P1 | tabs, nf-core search, Trash, inspector, menus, palette |
| F30 | Metadata columns: Date Taken, Dimensions, Duration, Pages | P2 | List view, Spotlight, ImageIO, sorting, filter, palette, prefs |
| F31 | Folder picker | P2 | Settings (Customization), sidebar places, scripts |
| F32 | Find Files | P1 | tabs, results listing (F19), folder picker (F31), menus, palette, keymap |
| F33 | Trash: see it, delete from it, empty it | P1 | sidebar, tabs, file operations, menus, toolbar, keymap, palette |
| F34 | Network: computers on the local network | P1 | sidebar, servers, mounting, Settings › General |
| F35 | Column widths and names shortened in the middle | P1 | Column view, List and Icon view names, Settings › General |
| F36 | Reorder the List view's columns | P1 | List view header, prefs |
| F37 | Reorder Favorites | P1 | sidebar, folder picker, prefs |
| F38 | Finder tags: several per item, own names, undo, dots, a column | P1 | context menu, file operations, listing views, sorting, Spotlight |
| F40 | Reorder the sidebar's sections | P1 | sidebar, folder picker, prefs |
| F41 | Folders with their own view | P1 | tabs, listing views, sorting, toolbar, menus, keymap, session |
| F43 | Finder's Smart Folders | P1 | sidebar, tabs, list view, path bar, Spotlight, opening files, menus |

### Combined sidebar order

With F01, F11, F14, F25 and the phone feature in place, the expanded sidebar
reads top to bottom, unless the user dragged the sections into another order
(F40):

1. collapse / expand toggle
2. **Favorites**: Disk Usage (F28), Recents (F27), Trash (F33), then the
   default folders the user hasn't removed (F25), or the order the user
   dragged them into (F37)
3. **Devices**: boot disk, local drives, then plugged-in phones (F11, doc 41)
4. **Bookmarks**
5. **Groups** (when that feature is on)
6. **Recent Folders** (spec 13; titled "Recents" before F27)
7. **Saved Searches** (only once one exists, F14)
8. **Smart Folders** (only once Finder saved one, F43)
9. **Cloud** (only when a provider is present)
10. **This Mac** (only while the Explorer folder tree is on, F01)
11. **Servers**: mounted network shares, saved SFTP servers, Connect to Server…
12. **Network**: the computers on the local network (F34; on by default)
13. the optional bottom-of-sidebar folder tree, if that preference is on

Below all of these, outside the scrolling part, sits the **Drop Stack** (doc 43).

---

## F01 · Explorer-style folder tree in the sidebar

**Priority:** P1

**Baseline.** Sidebar rows are flat links: clicking a row opens that folder in
the active pane, and the row of the folder currently shown is highlighted.

### Behaviour

* A new switch, **Explorer folder tree**, in Settings › General › Sidebar, off
  by default. Its description says it turns the sidebar into a navigation tree
  like Windows Explorer, adds a This Mac section, and reveals the open folder.
  Changing it takes effect immediately in every window.
* With the switch **off**, the sidebar is exactly as before.
* With the switch **on** (and the sidebar expanded, not the icon rail):
  * Every folder row in Favorites, Devices (drives), Bookmarks, Groups,
    Recents, Cloud, Servers (mounted shares) and This Mac gets a disclosure
    slot to the left of its icon: **▸** when collapsed, **▾** when expanded.
    The triangle appears only when the folder has at least one visible
    subfolder; otherwise the slot is an empty spacer of the same width, so all
    names stay aligned. Rows that are not folders (files in Bookmarks or
    Groups, SFTP servers, Connect to Server…, phones, saved searches) also get
    the spacer.
  * Clicking the triangle only expands or collapses; it never navigates.
    Clicking the icon or name opens the folder, as before.
  * Folders expand and collapse with the cascade (spec 13 "Opening and
    closing").
  * An expanded folder lists its subfolders directly below it as indented rows
    (one indent step of about 16 px per level), recursively. Each child row has
    its own triangle or spacer, a folder icon, its name on one line, and a
    tooltip with the friendly path. Clicking a child row opens that folder.
  * **Double-click** on any folder row, top level or child, toggles that
    folder's expansion, as in Explorer. The first click of the double-click
    has already opened the folder; the second click does not navigate again.
    The toggle applies to the row the *first* click hit, even if opening the
    folder moved the rows in between (Recents reorders on open; This Mac may
    expand to reveal the folder). Double-clicking a folder with no subfolders
    just opens it.
  * A new section, **This Mac**, plays the role of Explorer's "This PC". It
    has two roots: the home folder (labelled with its folder name, home icon)
    and the boot disk (labelled with its volume name, normally "Macintosh HD",
    disk icon). It appears after Cloud and before Servers, and only while the
    switch is on.
  * **The open folder is revealed.** Whenever the active tab moves to a
    different local folder, that folder's ancestors expand under This Mac:
    from the home folder down when the folder is inside home, otherwise from
    the disk root down. The folder itself is not expanded. Its row is
    highlighted and the sidebar scrolls the minimum needed to bring it into
    view.
  * Revealing happens **once per navigation**: if the user collapses the path
    afterwards, it stays collapsed until the active folder changes again.
  * When the navigation was started by clicking a sidebar row, the ancestors
    still expand but the sidebar **does not scroll**, so the clicked row stays
    under the pointer.
  * The row of the active folder is highlighted wherever it appears, including
    child rows in any section.
  * Expansion is **per section**: the same folder under Favorites and under
    This Mac expands independently. Each user group counts as its own section.

### Details & edge cases

* Subfolder lists contain folders and symbolic links that point to folders.
  Hidden (dot) folders are never listed in the tree. Names are sorted
  case-insensitively.
* Subfolder lists load in the background and never block a frame. To know
  whether a row gets a triangle, NotFinder loads one level ahead of what is
  visible: every top-level row's subfolders, and for each expanded folder, the
  subfolders of its children. Until a list arrives the row shows the spacer;
  the triangle appears once it is known.
* Live refresh: when the folder watcher reports a change, cached subfolder
  lists whose folder changed on disk are re-read. A folder that no longer
  exists is dropped from the cache and its expanded state is removed in every
  section.
* Remote tabs (SFTP, phone) do not trigger a reveal; the tree keeps showing
  Mac folders.
* Icon rail (collapsed sidebar): no triangles, no child rows. This Mac's two
  roots appear as icons. Expanded state is kept in memory and comes back when
  the sidebar is expanded again.
* Expanding a slow network share only delays its triangle; nothing freezes.
* Child rows have no context menu. They take files like the other folders, and
  resting on a closed one while dragging opens it (spec 15 "The sidebar").
* If NotFinder also has the optional bottom-of-sidebar folder tree, both share
  one subfolder cache and the same live refresh.
* Interactions: F02 gives deep trees room (all labels clip on one line).
  F11 drive rows get triangles; phone rows (doc 41) get the spacer. F25's
  right-click menu still works on Favorites rows that carry a triangle.

### Settings/persistence

* One boolean preference in `prefs.json`, default **off**, reset by "Reset
  General to Default".
* Expanded nodes are session-only (not saved across launches).

### Tests worth writing

* Switch off: no triangles, no spacers, no This Mac section.
* A folder with subfolders shows ▸; one with only hidden subfolders, or none,
  shows the spacer.
* Clicking the triangle expands without changing the active folder; clicking
  it again collapses.
* Double-clicking a Recents row toggles the folder that was clicked first,
  even though opening it moved it to the top of Recents.
* Navigating to `~/a/b/c` expands `~`, `~/a` and `~/a/b` under This Mac, but
  not `~/a/b/c`. Navigating to `/usr/local/bin` expands `/`, `/usr` and
  `/usr/local`.
* After a reveal, collapsing `~/a` and redrawing does not re-expand it;
  navigating elsewhere and back does.
* The same folder expanded under Favorites stays collapsed under This Mac.
* Deleting an expanded folder on disk removes its row and its expanded state.
* With the sidebar collapsed to the icon rail, no triangles are drawn.
* With a phone or SFTP tab active, nothing is revealed.

---

## F02 · Resizable sidebar

**Priority:** P1

**Baseline.** The expanded sidebar is a fixed 220 px wide; it can be
collapsed to a narrow icon rail.

### Behaviour

* Drag the sidebar's **right edge** to make it wider or narrower. The width
  follows the pointer live.
* The grip is a thin hit area (about 6 px) straddling the border, drawn above
  the content it overlaps. On hover the cursor becomes the left-right resize
  cursor and the grip shows a faint accent tint; while dragging the tint is
  stronger. The resize cursor stays on during fast drags even when the pointer
  runs ahead of the grip, and the drag continues until the mouse button is
  released anywhere in the window.
* **Limits:** at least 160 px, at most 480 px, and never more than 40 % of the
  window width (that share-based cap itself never drops below 160 px).
* If the window is made narrower, the sidebar shrinks with it to respect the
  40 % cap, but the width the user chose is remembered and comes back when the
  window grows. A new drag starts from the width currently shown.
* **Double-click the grip** to go back to the default 220 px.
* The width is remembered across restarts.
* The collapsed icon rail keeps its fixed width and has no grip. Expanding the
  sidebar again restores the dragged width.
* Every sidebar label stays on **one line** and is clipped at the right edge
  at narrow widths, instead of wrapping: favorites, devices, bookmarks, group
  headers, tree rows, server rows, "Connect to Server…".

### Details & edge cases

* Clipping without an ellipsis is acceptable (GPUI 0.2.2's text truncation
  clips); an ellipsis is a welcome refinement.
* The grip must not steal clicks from the listing beyond its few pixels.
* Interaction with F01: the two features are independent, but together they
  are what makes the Explorer tree usable. Tree rows, their triangles and
  spacers share the same single-line, clipped label rule, and widening the
  sidebar is how users make room for deep branches. A row's leading slot
  (F01's triangle or spacer) and trailing slot (a drive's ⏏) must both survive
  narrow widths: the label shrinks first.

### Settings/persistence

* Stored with the window session (`session.json`) as the expanded width.
  On load it is clamped to 160–480 px; a missing or invalid value (not a
  number, infinite) falls back to 220 px.

### Tests worth writing

* Displayed width for a stored 400 px: 320 px in an 800 px window, 400 px in
  a 1200 px window; a 300 px window shows 160 px (cap floor).
* Dragging past the limits stops at 160 px and at the current cap.
* Double-click resets to 220 px and persists it.
* Session round trip of the width; NaN, negative and huge values are clamped
  or ignored.
* Collapsed rail: no grip, width unchanged by stored value.

---

## F03 · Say why New Folder / New File failed

**Priority:** P1

**Baseline.** New Folder and New File create "untitled folder" / "untitled
file" (adding " 2", " 3", … if taken) in the current folder, record the
creation for undo, select the new item and start inline rename. When creation
failed (for example at the read-only top level of the system disk), nothing
happened at all.

### Behaviour

* A failed creation shows a notice that says what could not be created, where
  (the folder's display name in curly quotes), and why:
  * at the boot disk's root and the file system is read-only: macOS keeps the
    top level of the system disk read-only;
  * any other read-only file system: the disk is read-only;
  * permission denied: the user doesn't have permission to write there;
  * anything else: the operating system's own error text.
* The folder's display name is its last path component; the disk root shows
  the boot volume name ("Macintosh HD").

### Details & edge cases

* Phone and SFTP tabs keep their own path: failures appear in the error toast
  (see doc 41).
* Search-results tabs refuse creation with their own notice (F19).

### Tests worth writing

* Creating a folder at `/` on macOS fails and yields the read-only-system-disk
  explanation naming "Macintosh HD".
* Synthetic errors map correctly: read-only on `/Volumes/STICK` names "STICK"
  and says the disk is read-only; permission denied says so; another error
  shows its system text.

---

## F04 · Explain the macOS refusal to become the folder app

**Priority:** P2

**Baseline.** Settings › General has an "Open folders in NotFinder" switch that
asks LaunchServices to make NotFinder the default handler for the folder
content type. When macOS refuses, the row showed a bare "refused (error N)".

### Behaviour

* If LaunchServices answers with status **-50** (`paramErr`), the row explains
  that this version of macOS doesn't let apps replace Finder for folders, and
  that Open With and dropping folders on NotFinder's Dock icon still work.
  (macOS 26 returns -50 for every app that asks, Finder included.)
* Any other non-zero status keeps the generic wording and includes the code.

### Details & edge cases

* After a refusal, the switch must show the real state (not on).

### Tests worth writing

* -50 maps to the explanation; another code (for example -10814) maps to the
  generic text containing that number.

---

## F05 · Esc closes the Settings window

**Priority:** P2

**Baseline.** Settings opens either as its own window or as a tab (a
preference). The window could only be closed with ⌘W or the mouse.

### Behaviour

* A bare **Esc** (no modifier keys) closes the Settings **window**.
* Exceptions where Esc keeps its existing meaning and the window stays open:
  a Settings text field is being edited (a typed number, a hex colour, …):
  Esc cancels the edit; a shortcut is being recorded in Keybindings: Esc
  cancels the recording.
* Settings shown **as a tab** is unchanged: Esc belongs to the file browser.

### Shortcuts

* Esc (fixed, not rebindable).

### Tests worth writing

* A small decision rule (key, modifiers, editing?, recording?, window or tab)
  returns "close" only for bare Esc, no edit, no recording, in the window.

---

## F06 · Folder names in the normal text colour

**Priority:** P2

**Baseline.** In list, icon and column views folder names were drawn in the
theme's accent colour, so folder-heavy listings read like a page of links.

### Behaviour

* Folder and file names use the normal primary text colour in the list, icon
  and column views, as in Finder. The folder icon tells folders apart.
* Selected rows are unchanged: they follow the selected-row colours (F15).
* The accent colour stays in use for carets and active highlights.

### Tests worth writing

* The name colour chosen for a folder row equals the one for a file row, for
  unselected rows in all three views.

---

## F07 · Open With suggests text editors for unclaimed text files

**Priority:** P2

**Baseline.** The Open With submenu lists the apps LaunchServices offers for
the file (up to 16, de-duplicated by app name, sorted case-insensitively). For
a text file whose extension no installed app claims (for example `.rs` on a
Mac without an IDE) the list was empty ("No applications").

### Behaviour

* When LaunchServices offers no app for the file **and** the file looks like
  text, Open With lists the apps that open **plain text** (for example
  TextEdit), with the same limit, de-duplication and sorting.
* Files some app claims are unchanged.

### Details & edge cases

* "Looks like text": the first 4 KiB of the file are valid UTF-8 (a
  multi-byte character cut off at the 4 KiB boundary still counts as valid)
  and contain no NUL byte. An empty file counts as text. A file that can't be
  read does not.
* Uses the `objc2-uniform-type-identifiers` crate (the plain-text UTType) and
  NSWorkspace's "applications to open content type" call; `objc2-app-kit`
  needs its matching feature enabled.
* If the fallback is also empty, the submenu keeps its disabled "No
  applications" row.

### Tests worth writing

* A `.rs` file in a temp folder gets at least one app.
* The text check: plain UTF-8 yes; UTF-8 cut mid-character at 4 KiB yes;
  invalid UTF-8 no; a NUL byte no; empty file yes; missing file no.

---

## F08 · A copy pasted into its own folder is named "name copy"

**Priority:** P1

**Baseline.** Duplicate names a copy "name copy" (then "name copy 2", …).
Copy and paste into the folder the item already sits in produced "name 2",
"name 3" instead.

### Behaviour

* Pasting a **copy** of an item into the folder it already sits in names it
  **"name copy"**, keeping the extension: `report.pdf` → `report copy.pdf`,
  `photos` → `photos copy`. If that name is taken, the usual keep-both
  numbering continues: `report copy 2.pdf`, `report copy 3.pdf`, …
* This case never asks (no F10 dialog).
* **Moving** an item into the folder it is already in (cut and paste, drag)
  does nothing for that item.
* A folder is never copied or moved into itself or one of its own subfolders;
  such sources are silently left out.
* Pastes into other folders keep their behaviour, now governed by F10 for
  taken names.

### Details & edge cases

* The "copy" suffix goes before the last extension: `archive.tar.gz` →
  `archive.tar copy.gz`. A dot-file such as `.env` has no extension and
  becomes `.env copy`.
* Keep-both numbering (shared with F10 and Duplicate): insert " N" before the
  extension, starting at 2; a name that already ends in " N" (N ≥ 2, no
  leading zero) continues from N+1 (`alpha 2.txt` → `alpha 3.txt`);
  `x copy` → `x copy 2`; `v 01.txt` → `v 01 2.txt`; `.hidden` → `.hidden 2`.
  The free name is picked at the moment the item lands, so several same-named
  sources in one paste and concurrent writers never collide.
* The naming logic used by Duplicate and by this paste case must be one shared
  rule.

### Tests worth writing

* The copy-name rule: `report.txt` → `report copy.txt`; `photos` →
  `photos copy`.
* Paste planning sorts sources into: copies beside their original, free names,
  taken names; and drops the destination's own ancestors.
* Moving into the item's own folder plans nothing for it.
* Pasting the same file twice into its folder yields `x copy.txt` then
  `x copy 2.txt`.

---

## F09 · Select pasted items and flash "Copied N items"

**Priority:** P1

**Baseline.** A finished copy or move gave no sign that it happened; in a long
folder the user had to look for the new items.

### Behaviour

* When a copy or move job finishes, **every pane whose active tab shows the
  destination folder** selects the items that were placed there and scrolls
  to the first one, as Finder and Explorer do. If the item is not in the
  listing yet (the refresh is still on its way), the scroll happens as soon as
  it appears.
* The status bar shows a small badge, **"Copied 3 items"** / **"Moved 1
  item"**, for **two seconds**. A newer flash replaces an older one, and an old
  timer never clears a newer flash.
* Undo and redo do not select or flash.
* Applies to every copy/move job: paste, drag-and-drop moves, Duplicate, Copy
  to / Move to the other pane.

### Details & edge cases

* The count is the number of items actually placed (skipped or failed items
  are not counted). If nothing was placed, nothing is selected or flashed.
* Only items placed directly in the destination folder are selected.
* Downloads from phones or servers are not copy/move jobs and do not flash
  (doc 41).

### Tests worth writing

* Label: copy of 3 → "Copied 3 items"; move of 1 → "Moved 1 item".
* After a paste into a folder shown in both split panes, both panes select the
  new items.
* Undo of a paste does not change the selection or flash.
* The flash disappears after two seconds; a second flash within that time
  stays its full two seconds.

---

## F10 · Replace / Keep Both / Skip dialog for taken names

**Priority:** P0

**Baseline.** Copying onto a taken name silently added " 2"; moving onto a
taken name silently skipped the item. Neither asked. NotFinder's ground rule
is that file operations never overwrite silently.

### Behaviour

Combined with F08, a paste or move into folder D plans each source like this:

| Source | Copy | Move |
| :-- | :-- | :-- |
| is D, or an ancestor of D | left out | left out |
| already sits in D | "name copy" (F08), no question | nothing happens |
| name free in D | placed under its own name | placed under its own name |
| name taken in D | **asked** | **asked** |

* If any names are taken, a modal dialog asks about them **one at a time**, in
  the order the sources were given:
  * message: an item with that name already exists in that folder (both names
    in curly quotes);
  * a smaller line explaining that replacing sends the existing item to the
    Trash, and that Undo restores it;
  * buttons **Stop**, **Skip**, **Keep Both**, **Replace** (Replace is the
    primary, accent-coloured button);
  * an **Apply to all (N items)** checkbox, shown only while more than one
    question is left; N counts the remaining questions including the current
    one. With it checked, the next answer decides every remaining question.
* **Replace** never overwrites: the existing item is moved to the **Trash**
  first, then the new item lands under the name. One ⌘Z undoes the whole
  paste: the placed items are removed (copies) or moved back (moves), then the
  replaced items come back from the Trash to where they were.
* **Keep Both** places the item under the next free name (F08 numbering).
* **Skip** leaves that item out.
* **Stop** cancels the **whole** paste: nothing happens, including items whose
  names were free.
* Keyboard: **Enter = Replace**, **Esc = Stop**. While the dialog is open,
  other keys are ignored and the rest of the window can't be clicked (dimmed
  backdrop).
* The job runs in the background with the usual progress panel, labelled
  "Copying N items to Folder" / "Moving N items to Folder", where N is the
  number of items that will be placed at most.

### Details & edge cases

* Names that become taken *after* the dialog (another program wrote there in
  the meantime): a copy takes the next free name; a move leaves the item where
  it is and reports it.
* If an existing item can't be moved to the Trash, it is left in place, that
  source is not transferred, and the job's status note says the item couldn't
  be moved to the Trash and was left in place.
* A destination that **contains its own source** is never trashed (for
  example copying `D/x/x` into `D`, where `D/x` holds the source): a copy is
  kept beside it under a free name instead; a move of that item is dropped.
* Several notes from one job are joined into one status line.
* Undo and redo of transfers never ask.
* Applies to ⌘V (copy, or move after ⌘X / ⌥⌘V), drag-and-drop between
  folders and panes, and Copy to / Move to the other pane. Duplicate is not
  affected (it always picks a new "name copy" name).
* Finishing the paste triggers F09 (selection and flash).

### Shortcuts

* In the dialog: Enter (Replace), Esc (Stop). Fixed, not rebindable.

### Tests worth writing

* A job mixing "skip if taken" and "keep both" groups: the keep-both item
  becomes `b 2.txt`, the skipped one is reported, the existing file is
  untouched.
* Replace: the old file is in a test Trash, the new content is in place; undo
  restores the old content to the original path.
* Replace never trashes the folder that holds the source; the copy lands as
  `x 2`.
* Two conflicts: answering Replace then Skip produces one replace pair, the
  free item in keep-both, and nothing for the skipped one.
* Apply to all with Keep Both decides every remaining conflict in one step.
* Stop leaves the file system untouched.

---

## F11 · Devices section (boot disk and local drives)

**Priority:** P1

**Baseline.** USB sticks, external disks and disk images were listed at the
bottom of the sidebar under Servers, next to network shares, and the boot disk
had no row of its own.

### Behaviour

* A **Devices** section directly under Favorites, like Finder's Locations or
  Explorer's This PC:
  * first row: the **boot disk**, labelled with its volume name ("Macintosh
    HD"), disk icon, opens `/`; no eject button;
  * then every **local** mounted volume: USB sticks, external disks, disk
    images, each with its ⏏ eject button and its right-click menu (Open,
    Eject), exactly as volume rows already behave;
  * then plugged-in Android phones (doc 41).
* **Servers** keeps network shares, saved SFTP servers and Connect to Server….
* A volume is local when the file system it lives on is flagged local by the
  kernel (`statfs`'s local-mount flag). A mount point that can't be stat'd is
  treated as not local (Servers).

### Details & edge cases

* The volume list itself is unchanged: entries of `/Volumes` that are real
  folders, minus the boot disk's alias and mounts flagged as not browsable
  (installer images, simulator runtimes, …), sorted case-insensitively.
* The list is refreshed in the background every couple of seconds (it can
  stall on a dead network mount, so it never runs on the main thread); the
  first scan at launch may run synchronously so the sidebar is complete on the
  first paint.
* The section can be collapsed like the others; in the icon rail its rows
  show as icons.
* The `statfs` helper is shared with F13.

### Tests worth writing

* The boot-disk row is labelled "Macintosh HD", points at `/`, uses the disk
  icon.
* `/` is local; a missing path is not.
* Splitting a volume list puts a local stick in Devices and a share in
  Servers, keeping order.

---

## F12 · Folder total size in the status bar

**Priority:** P1

**Baseline.** With nothing selected, the status bar showed only the item
count, for example "12 items". List view already sums folder sizes in a cached
background walk for its Size column.

### Behaviour

* In a local folder with nothing selected, the status bar reads **"12 items,
  3.4 GB"**: the item count and the total size of everything below the
  folder.
* Until the size is known, and when the folder tree is larger than the walk's
  entry cap, only the count shows.
* The size comes from the same cached background walk as List view's folder
  sizes (no second walk). Showing the status bar starts the walk if needed.

### Details & edge cases

* Sizes use decimal units with one decimal (1 KB = 1000 bytes), the same
  formatting as the Size column.
* The walk cap is the one List view uses (currently 400,000 entries). Past it
  the total is unknown and must not be shown as a wrong number.
* The cached total is dropped when the folder (or something below it)
  changes, so the status bar updates after a fresh walk.
* Not shown for remote tabs, Settings, or search-results tabs (F19 has its own
  status text). At a drive's root F13 takes over.

### Tests worth writing

* (3 items, 2,500,000 bytes) → "3 items, 2.5 MB"; (1 item, unknown) → "1
  item"; (5 items, over the cap) → "5 items".

---

## F13 · Free and total space at a drive's root

**Priority:** P1

**Baseline.** F12 (status bar shows the folder size). At the top of a drive a
folder size is meaningless and would walk the whole disk.

### Behaviour

* At a drive's root, with nothing selected, the status bar reads **"16 items,
  7.7 GB available of 494.4 GB"**: the numbers `df` shows (space available to
  the user, and total capacity).
* Combined status rule for a local folder with nothing selected:
  1. the folder may be a drive root and its space is known → count + available
     of total;
  2. the folder may be a drive root but its space hasn't been read yet →
     count only;
  3. otherwise (including a path that turned out not to be a mount point) →
     F12's count + folder size.

### Details & edge cases

* Candidates (no I/O to decide): `/` and direct children of `/Volumes`. A
  candidate is confirmed in the background with `statfs`: it is a drive root
  when its canonical path equals the mount point `statfs` reports. A
  `/Volumes` entry that links to the boot disk counts.
* The value is read **off the main thread** (a stalled network share must not
  freeze a frame) and cached for **5 seconds**; while the status bar keeps
  showing it, it is re-read in the background whenever it is older than that,
  so it stays current roughly every 5 seconds.
* Units as in F12.

### Tests worth writing

* (4 items, 7.7e9 available, 494.4e9 total) → "4 items, 7.7 GB available of
  494.4 GB".
* `/` is a mount point with total > 0 and available ≤ total; `/usr` and a
  missing path are not.
* Only `/` and `/Volumes/<name>` are candidates; `/Volumes/STICK/photos` and
  `/Users` are not.

---

## F14 · Saved searches in the sidebar

**Priority:** P2

**Baseline.** The in-place filter (`/`) narrows the current folder with a query
that may use operators (`ext:rs main`, `kind:image`, …), and the palette runs
such a query over the whole home folder; Find Files (F32) has a whole form. A
search used often had to be typed again each time.

### Behaviour

* A saved search is a query, **where it looks**, and an optional **name**:

  | Search in | Clicking it opens |
  |---|---|
  | Only the folder | the folder, with the query in its filter |
  | The folder and its subfolders | a results tab (F19) |
  | The whole home folder | a results tab, the same as ⇧↩ in the palette |

  or a whole **Find Files form** (F32), which opens in a Find Files tab and
  searches at once.
* **Save Search…** is offered
  * in the palette as **⌘S**, when ⇧↩ is (F19); it closes the palette. The
    choice starts at the whole home folder;
  * in a results tab as a button at the right end of the breadcrumb, until its
    search is saved, and in the empty-area menu. Below 640 px the button is
    called Save…; a narrow pane (F19's toolbar hides New Folder) has only the
    menu;
  * in a Find Files tab in the same places, once it has searched. For a form
    that can't be searched the action says why instead;
  * in the empty-area menu of a local folder while its filter has a non-blank
    query. The choice starts at the folder alone, or at the folder and its
    subfolders in flat view (F22);
  * as a rebindable action without a default shortcut (`search.save`), which
    says so in a notice when there is nothing to save.
* The **Save Search dialog** asks for the name (may stay empty), shows the
  query and lets the user choose where to look; ↑ and ↓ choose, too. Return
  saves, Esc cancels. It offers only places that make sense: the folder the
  search was typed in, if there was one; not the subfolders of the home folder
  next to the whole home folder; not the folder alone for a palette query with
  fzf syntax (`^img`, `!draft`), which the filter doesn't know. A notice
  confirms; the current tab stays as it is.
* For a Find Files form it asks for the name only: the form says where to
  look. In a tab that shows a saved search, whose form was changed since, the
  button is back and the dialog offers **Change “Name”** (chosen) or **Save as
  another search**, which empties the name field. If the form was changed after
  its last search, saving searches again, so that the hits fit the name.
* **Editing.** Every results tab has **Edit…** beside Save Search…, and the
  empty-area menu **Edit Search…** (`search.edit`, a rebindable action without
  a default shortcut). The dialog has the query (*Search for*, focused, the
  caret at the end) and the places (*Search in*); **Search** shows the new
  search in the same tab, and Back returns to the one before. A search of the
  home folder can be limited to the folder the tab showed last, or else to the
  one of the nearest tab to its left, where the search was opened from.
* **Edit Saved Search…** in the row's right-click menu, and in place of Edit
  Search… once the search is saved, is the same dialog with the **Name** above;
  Edit… opens it, too. **Save** changes the saved search in its place in the
  list. The active tab follows if it shows that search; other tabs keep the old
  one, which is then no longer saved. Tab switches between the two fields. An
  empty name field shows what the sidebar will say. Nothing to search for: the
  button is off. If another saved search already looks for the same, the two
  become one.
* A saved Find Files search is edited in its form: Edit Saved Search… opens it
  in the active tab, and Save Search… keeps the changes. Its tabs have no
  Edit….
* The same query for the same place exists once. Saving it again keeps its
  place in the list and takes the new name, if one was typed.
* A **Saved Searches** sidebar section appears once at least one search
  exists, after Recent Folders and before Smart Folders (F43). Rows are listed in the order
  they were saved. Each shows its name, or else "query" in Folder, "query" in
  all of Folder, or "query" in Home (query in curly quotes, folder by display
  name). A Find Files search without a name goes by its file name field, or
  else its contained text, or else Find Files in “Folder”. The icon is a folder
  for a search of one folder and a magnifier for the others. The tooltip has the name, what it stands for, and the folder's
  friendly path.
* Clicking a row uses the active tab, like any sidebar navigation. For a
  search of one folder the caret is at the end of the filter. The row of a
  results tab is highlighted while the tab shows it; clicking it again runs the
  search again.
* **Right-click** on a row: **Open in New Tab**, separator, **Edit Saved
  Search…**, **Rename Saved Search…**, **Remove Saved Search**. The last three
  also replace Save Search… in the empty-area menu once the search is saved
  (without Edit in a Find Files tab). Removing needs no
  confirmation; a notice names the search.
* The **Rename dialog** has the shown name selected and says what the search
  finds. **Use Search Text**, there while the search has a name, gives the name
  up; so does an empty field.
* A results tab of a search with a name is called by it: tab, title strip and
  window title show the name, the breadcrumb the name and, dimmed, what it
  looks for (Find Files in “Folder” for a form). Renaming or removing changes
  them at once. A Find Files tab keeps the name while its form is changed, like
  an edited document, but its row in the sidebar is no longer highlighted.

### Details & edge cases

* The row of a search of one folder is never highlighted: the folder's own
  rows are.
* If the folder no longer exists, a search of it alone shows a notice and
  changes nothing; a search with its subfolders shows Folder Not Found in the
  results tab.
* A search with subfolders reads the folder from the disk each time, so it is
  up to date and works on other drives. It skips what the index skips (hidden
  files, `node_modules`, `build`, … — doc 30 §1), and plain words match names
  as in the filter, not paths as in the palette.
* Not offered for remote tabs, Settings, Recents or the Trash.
* A saved form keeps relative dates (`date:60d`) as typed, so it always counts
  from today. Two forms are the same whatever blanks they have and however the
  folder is written (`~/Work` or the full path).
* Queries are stored exactly as typed and may contain any character
  (including tabs); blanks around them don't make another search.
* With a phone or SFTP tab active, clicking a saved search turns the tab into
  a Mac tab first (doc 41, remote-tab fixes).

### Settings/persistence

* `saved_searches.json` in the app's support folder: an ordered list of
  `folder`, `query` and, only where they are set, `name` and `scope`
  (`subfolders` or `home`; missing means the folder alone). Files written
  before names and scopes load unchanged. A search of the home folder has the
  home folder as `folder`, so older versions list it, too: they open the home
  folder with the filter, and drop names and scopes when they save.
* A Find Files search has its form in `find`, as typed, and an empty `query`:
  versions that don't know `find` leave the entry out instead of searching for
  something else (and drop it when they save). Fields missing in `find` are as
  in a new form.
* Entries with neither a query nor a form are dropped on load; a broken file
  loads as an empty list.

### Tests worth writing

* Round trip of a list with every scope and a query with a tab character; a
  file of an older version loads and is written back the same.
* Broken entries (missing folder or empty query) are skipped.
* Saving twice, renaming and removing go by query and place, not by name.
* The places offered for a query from the palette, the filter and a results
  tab.
* The search a results tab shows is found again among the saved ones.
* Changing one keeps its place; a twin goes and leaves its name.
* A form comes back from the file; a tab opened from it searches once, and
  stays that search while the form is changed.

---

## F15 · Finder Light / Finder Dark themes and selected-row colours

**Priority:** P2

**Baseline.** Themes have one "selected" colour used for every highlight, and
no way to colour selected file rows separately, so a Finder-style blue
selection with white text was impossible.

### Behaviour

* Themes gain two colours:
  * **selected-row background**: the background of selected items in the
    list, icon, column and gallery views;
  * an optional **selected-row text** colour: when set, the name and the
    secondary columns (kind, date, size; the column view's › chevron) of
    selected rows use it; when unset, selected rows keep their normal text
    colours.
* Other highlights (sidebar, menus, …) keep using the general selected colour.
* Two new presets that look like macOS Finder:
  * **Finder Light**: white background, light grey sidebar (about `#f0f0f0`),
    near-black text (about `#1d1d1f`), Finder's folder blue as accent (about
    `#1f8ff0`), selection **blue (about `#0064e1`) with white text**;
  * **Finder Dark**: very dark grey background (about `#1e1e1e`), slightly
    lighter sidebar (about `#262626`), light grey text (about `#dfdfdf`), blue
    accent (about `#3b9cf5`), selection **blue (about `#0a5fd0`) with white
    text**.
  The remaining colours (surface, hover, borders, muted and dim text) are
  tuned greys that match Finder. Finder Dark sits with the dark presets,
  Finder Light with the light ones.
* Every other hand-tuned preset looks exactly as before: its selected-row
  background equals its existing selected colour and it has no selected-row
  text colour. (Generated presets: see F16.)

### Details & edge cases

* With F06, unselected folder and file names share the normal text colour;
  the selected-row text colour overrides it only on selected rows.
* The theme file stores both new colours; "no selected-row text colour" must
  be representable. A theme file written before these fields existed loads
  without error (F16 decides its selection colour).

### Settings/persistence

* `theme.json`: two more colour fields, tolerant of their absence.

### Tests worth writing

* Every preset survives a save/load round trip unchanged, including an absent
  selected-row text colour.
* Finder Light and Finder Dark give white text on selected rows and normal
  colours on unselected ones.

---

## F16 · Explorer-blue selection for themes without their own

**Priority:** P1

**Baseline.** F15. Presets generated from a (background, text, accent) triple
and theme files from before F15 selected rows in a pale grey that is easy to
miss on light backgrounds.

### Behaviour

* Themes that don't define a selected-row colour select in **Windows
  Explorer's blue**:
  * **`#cce8ff`** on light backgrounds,
  * **`#264f78`** on dark backgrounds,
  with no selected-row text colour (normal text stays readable on both).
* Light or dark is decided by the background's perceived brightness:
  (299·R + 587·G + 114·B) / 1000 on 0–255 channels; below 128 is dark,
  otherwise light. Use the same rule everywhere NotFinder asks "is this theme
  dark?" (code highlighting, F24).
* Applies to every generated preset (Dracula, Nord, Solarized, GitHub Light,
  …) and to theme files that lack the field. Hand-tuned presets and Finder
  Light/Dark keep their own colours (F15).

### Tests worth writing

* A generated light preset selects in `#cce8ff`, a generated dark one in
  `#264f78`.
* Old-format theme data with a dark background loads with `#264f78` and no
  text override; one with a white background loads with `#cce8ff`.

---

## F17 · ⌘F as a rebindable Search shortcut

**Priority:** P1

**Baseline.** ⌘F did nothing. Search was on ⌘P (Command palette) and View ›
Search…, while ⌘F is where every Mac app puts it.

### Behaviour

* A new key action, **Search**, labelled in Settings › Keybindings to make
  clear it opens and closes the palette. Default **⌘F** in both keymap
  presets; it can be rebound like any action.
* Pressing it opens the palette; pressing it again while the palette is open
  **closes** it. It acts even while the palette has keyboard focus.
* It also works while a Settings tab is active (like the other tab and window
  shortcuts that work there).
* **View › Search…** toggles the same way (it used to only open).
* ⌘P (Command palette) is unchanged.

### Shortcuts

* Search: ⌘F (macOS and Windows Explorer presets), rebindable.

### Tests worth writing

* Default keymap maps ⌘F to Search and still maps ⌘P to Command palette.
* The default bindings of both presets stay conflict-free.

---

## F18 · ⌘↩ in the palette shows a file in its folder

**Priority:** P2

**Baseline.** ↩ on a file in the palette opens the file. Getting to the folder
that holds it took ⌘K and "Show in enclosing folder".

### Behaviour

* **⌘↩** on a **file** closes the palette, navigates the active pane to the
  file's folder and selects (and scrolls to) the file.
* ⌘↩ on a folder or a command does the same as ↩ (go into the folder / run
  the command).
* While a file is the palette's selected item, the palette footer shows the
  hint **⌘↩ Show in folder**.

### Details & edge cases

* The global keymap's ⌘↩ (Open in New Tab) and ⇧⌘↩ (Open in New Window)
  never act while the palette is open, so nothing is shadowed.
* If the active tab is a phone or SFTP tab, it becomes a Mac tab first (doc
  41, remote-tab fixes).

### Shortcuts

* ⌘↩ inside the palette (fixed).

### Tests worth writing

* With a file selected, ⌘↩ leaves the active tab in the file's folder with the
  file selected; the hint is visible. With a folder selected, ⌘↩ enters it
  and the hint is hidden.

---

## F19 · All hits of a search in a results tab (⇧↩)

**Priority:** P1

**Baseline.** The palette shows only a handful of hits; there was no way to see
everything a search finds, as a Commander-style search window does.

### Behaviour

* **⇧↩** in the palette opens a new tab in the active pane, titled
  **"Search: query"**, listing **every hit** of the current query, and makes
  it active. The palette closes and the query goes into the palette history.
* Offered only when the query is not blank and is not a path being browsed
  (does not start with `/` or `~`). The palette footer shows the hint
  **⇧↩ All results** in that case.
* The tab uses List view columns **Name / Found in / Date Modified / Size**:
  Name shows the file name only, Found in shows the friendly path of the
  containing folder. All four columns sort when their header is clicked.
* Hits stay in the **search's ranking** until a column header is clicked.
  Sorting by Name sorts by file name, then by full path; Found in sorts by the
  folder path in natural order.
* Where the breadcrumb normally is, the tab shows **Search results for
  "query"**, with "in all of Folder" for a search with subfolders (F14). At its
  right end are **Edit…**, which changes the query or the place, and **Save
  Search…** until the search is saved (F14).
* Status bar with nothing selected: **"Searching…"** while the search runs or
  waits for the first index, then **"N items found"**, or **"First 2,000 items
  found"** when it stopped at the cap. With a selection, the usual selection
  summary. An empty list says **Nothing found**.
* Open, select, copy, drag out, Quick Look and the preview work as in a
  folder. Dropping onto a **folder row** in the results moves into that
  folder as usual.
* Refused with a notice (results aren't a folder; paste or create files in a
  real folder): paste (⌘V and the context menu), dropping onto the results'
  background, New Folder and New File.
* **Refresh** re-runs the search.
* A search of the home folder brings the index up to date (doc 30 §1) when it
  is opened or refreshed. It answers from the index there is and runs once more
  when the new one is built, keeping selection and scroll position.
* Opening a folder from the results navigates that tab into the folder and it
  becomes a normal folder tab from then on.

### Details & edge cases

* Hit sources: queries with operators (`content:`, `kind:`, `ext:`, `size:`,
  `date:`, `tag:`) go through the existing operator search; plain queries use the
  fuzzy name match over the file index, or Spotlight's name search before the
  index is built. Fuzzy name matches are capped at **2,000** hits. The results
  tab should use that same cap for operator and Spotlight results (the
  palette's own small display limit must not apply here).
* `size:` and `date:` look at **every** candidate until the cap is reached, as
  the palette does (doc 30 §4.5). 80,000 files take about a tenth of a second.
  The metadata operators, which open each file, stop after 20,000.
* Size and dates are read when the list is built; hits that no longer exist
  (a stale index) are dropped.
* The search runs in the background; a newer reload wins over an older one.
* The results tab is **not saved** in the session.
* Other features treat a results tab as "not a folder": it is never the
  target of Copy to / Move to the other pane or Make Symlink in the other
  pane; revealing a file from elsewhere (palette, Open With location) opens a
  new tab instead of reusing the results tab; F12/F13 don't apply; F20 shows the tab title instead of a path.
* Back from a folder opened out of the results should return to the results
  (re-running the search is fine). A simpler fallback where Back leads to the
  disk root is acceptable for a first version but is a known rough edge.
* Inline rename of a hit renames the file in its own folder.

### Shortcuts

* ⇧↩ inside the palette (fixed).

### Tests worth writing

* Building entries from hits names each by its full path, fills size and
  dates, and drops a vanished path.
* Splitting `Users/me/a.txt` gives folder `Users/me` and file `a.txt`; a bare
  name has an empty folder.
* Ranking is kept with no sort key; Name sort orders by file name; Found in
  sort orders by folder.
* Paste, background drop and New Folder in a results tab show the refusal
  notice and change nothing.
* The results tab is absent from a saved session.

---

## F20 · Full path in the title strip, click to copy

**Priority:** P1

**Baseline.** The slim strip above the toolbar, next to the traffic lights,
was empty (app background colour only).

### Behaviour

* The strip shows the **active tab's folder as a full path**, centred, in muted
  text, clear of the traffic lights (about 80 px of padding on each side).
  * Local folder: the absolute path (no `~` abbreviation).
  * SFTP folder: `sftp://user@host:port/path` (`user@` only when a user is
    set, `:port` only when a non-default port is set).
  * Phone folder: the phone's display URL (doc 41).
  * Settings tab: nothing. Search-results tab: its title ("Search: query").
* A path too long for the window **loses leading folders first**, shown as
  `…/src/app`; the folder's **own name always stays**, even if it alone is too
  long (then it is clipped at the end). Fitting is measured in the strip's
  actual font.
* **Click** the path: the **whole** path (never the shortened form) is copied
  to the clipboard as plain text and a small **"Copied"** badge appears next
  to it for **1.5 seconds**. Hovering the path brightens it and shows a "Click
  to copy path" tooltip.
* **Double-click** anywhere on the strip does what macOS's "double-click a
  window's title bar" setting says (zoom by default, or minimize), like a
  native title bar.

### Details & edge cases

* A double-click on the path text copies once (first click) and then performs
  the title-bar action.
* A newer copy restarts the badge timer; an old timer never hides a newer
  badge.

### Tests worth writing

* Title text for a local folder is the plain path; for an SFTP server with
  user and port 2222 it is the full `sftp://` URL.
* Shortening `/Users/me/Code/notfinder/crates/app` with a character budget: a
  generous budget keeps the whole path; a budget of about 25 characters gives
  `…/notfinder/crates/app`; a budget of 3 still gives `…/app` (the folder's own
  name always stays); an `sftp://` URL shortens to a `…/srv/www` style tail,
  never cutting inside `sftp://`.

---

## F21 · Two-finger trackpad swipes go up and back down

**Priority:** P2

**Baseline.** macOS delivers "swipe between pages" (two fingers, the default)
to apps as plain horizontal scrolling, and GPUI forwards only true swipe
gestures, so swipes did nothing.

### Behaviour

* Over a pane, a two-finger **swipe left** (fingers moving left) goes **up to
  the parent folder**, exactly like Go to Parent (⌘↑): the folder you came from
  is selected in the parent.
* A **swipe right** goes **back down** into the subfolder the tab just came up
  from: it performs Back, but only when the previous history entry lies
  directly inside the current folder. Otherwise it does nothing.
* At the top of Disk Usage (the scanned folder itself, which has no folder
  to go up to), a **swipe left** goes back to where Disk Usage was opened
  from, past every visit inside that scan, and a **swipe right** goes
  **Forward** when it doesn't go back down.
* The swiped pane becomes the active pane.

### Details & edge cases

* A stroke counts as a swipe once it has moved **80 px** sideways in total and
  at least **twice as far sideways as vertically**. It fires **once** per
  stroke.
* Only real trackpad strokes count: events must arrive inside a began → ended
  phase sequence. Mouse wheels (no phases) and the momentum scrolling after
  the fingers lift never trigger it.
* A list that is scrolled sideways (its horizontal offset is not at the left
  edge) keeps the gesture for its own scrolling; the swipe is consumed without
  navigating.
* Directions assume macOS's default natural scrolling (fingers moving left
  give a positive horizontal delta). With natural scrolling turned off the
  directions invert; reading the system setting to correct this is optional.
* Scroll events from every view inside a pane must reach the swipe detector.

### Tests worth writing

* A stroke that crosses 80 px sideways over several small moves fires exactly
  once, on the move that crosses the threshold; later moves in the same stroke
  and moves after the stroke ended (momentum) don't fire.
* Moves that never had a "started" phase (a mouse wheel) never fire; a
  diagonal stroke whose sideways distance is less than twice its vertical
  distance does not fire.
* A leftward finger movement reports "left", a rightward one "right".
* "Came up from": after going from `/p/q/r` up to `/p/q`, the tab reports
  `/p/q/r`; after jumping from an unrelated folder, or with no earlier history
  entry, it reports nothing.

---

## F22 · Flat view: files in all subfolders

**Priority:** P2

**Baseline.** There was no way to see every file below a folder in one list,
for example to sort a project's files by date across subfolders.

### Behaviour

* A **per-tab** toggle lists **every file below the current folder** in one
  list, each named by its **relative path** (`sub/file.txt`).
* Turned on and off with **Show Files in Subfolders** / **Hide Files in
  Subfolders** in the empty-area context menu of a local folder, or with a
  rebindable key action (no default key).
* Turning it on shows a notice that the flat view lists files in all
  subfolders, up to the cap. Toggling clears the selection.
* Opening, selecting, copying, dragging and previewing work as in a normal
  folder (each entry resolves to its real file).
* **Leaving the folder** (any navigation, including Back and Forward) turns it
  off. Refresh keeps it on.

### Details & edge cases

* Only files are listed, not folders.
* Capped at **20,000 files**. When the cap cuts the list short, tell the user
  that the list is incomplete (status bar or notice).
* Hidden files and hidden folders are skipped unless hidden files are shown.
* Packages (apps, `.rtfd`, … see F23) are not descended into; they are listed
  as single files.
* Symbolic links to folders must not cause endless walks (do not follow them,
  or guard against cycles); unreadable folders are skipped.
* The walk runs off the main thread; the result uses the tab's sort order.
* Known limit: the folder watcher only watches the top folder, so changes
  deeper down appear after a manual refresh.
* Only for local folder tabs (not remote, Settings or search results). The
  state is not saved in the session.
* While the folder is compared with another one, the command switches the
  comparison's Subfolders instead (spec 44).
* Inline rename of a nested entry renames the file in its own subfolder.

### Shortcuts

* "Flat view on / off": no default binding in either preset; rebindable.

### Tests worth writing

* A temp folder with one file at the top, one a level down, one two levels
  down, and an app bundle holding a file lists exactly the three ordinary
  files, each by its relative path (the bundle's inner file is not listed).
* A cap smaller than the number of files returns exactly the cap and reports
  that the list was cut.
* A file inside a hidden folder (such as a VCS metadata folder) is not listed
  while hidden files are hidden.
* Every listed name resolves to an existing file under the root.
* A missing folder gives an empty, uncut list.

---

## F23 · Apps and other packages behave like files

**Priority:** P1

**Baseline.** Apps and other packages (`.app`, `.bundle`, `.rtfd`, Pages and
Keynote documents, …) were listed as folders: folder styling, kind "Folder",
one shared icon, and a click went inside them.

### Behaviour

* Packages are listed **as files**:
  * their own icon (each app its own icon; other packages the icon of their
    document type);
  * their kind (for example "Application", or the document type);
  * their **total size** in the Size column, summed in the background like
    folder sizes, "--" until known or when the walk cap is exceeded.
* **Opening** one launches it (or opens the document) through LaunchServices,
  like Finder.
* Right-click → **Show Package Contents** browses inside it as a folder, now
  for every package type, not only apps.
* The preview pane shows the package's **Quick Look thumbnail**.
* Plain folders with a dot in their name (`release.v2`) stay folders.

### Details & edge cases

* A folder is a package when macOS says so (the file URL's "is package"
  resource value). Folders without an extension skip the system call, since
  packages practically always have one.
* Package detection applies in both the fast first listing pass and the full
  metadata pass, so a package never flickers as a folder.
* The preview, Get Info, flat view, the sidebar's folder tree, Find Files,
  Find Duplicates and Open in the context menu ask macOS, too. Only where
  there is just a name, or where asking for each folder takes too long (the
  command palette, the Disk Usage scan, naming copies), a list of known
  extensions decides (`nf_core::kind`).
* Remote tabs (SFTP, phones) don't detect packages; their folders stay
  folders.
* Any code path that opens a path after a plain "is it a folder?" check must
  still launch packages instead of entering them.
* Flat view (F22) treats packages as files.
* Icons for apps are cached per app path; for other files per extension.

### Tests worth writing

* In a temp folder, a minimal app bundle and a minimal `.rtfd` document are
  listed as packages (files), a folder with a dot in its name and a plain
  folder as folders, and a text file as a file, in both listing passes.
* A path ending in `.app` that doesn't exist is not a package.
* Two different apps get different icon cache keys; two PDFs in different
  folders, one with an upper-case extension, share one.

---

## F24 · Match the macOS light / dark appearance

**Priority:** P2

**Baseline.** One theme is active at a time; switching macOS between light and
dark mode did not change NotFinder.

### Behaviour

* A switch, **Match macOS appearance**, at the top of the Theme section in
  Settings › Appearance (above the preset cards). Its description names the two
  presets in use: the light one and the dark one.
* While it is **on**:
  * clicking a preset card **assigns** it to light or dark mode, decided by
    its background brightness (F16's rule), then applies whichever assigned
    preset matches the current system appearance;
  * the two assigned cards show a small label, **Light mode** / **Dark mode**;
  * NotFinder applies the matching preset **at launch** (once the main window
    exists) and **whenever the window's appearance changes** (macOS switching
    modes, including Auto).
* **Turning it on** keeps the preset currently in use for its own mode (if the
  current colours are an unmodified preset).
* Defaults: the switch is **on** (a new install and "Reset Customization to
  Default"), so NotFinder is dark while macOS is dark and light while it is
  light. Light = **GitHub Light**, dark = NotFinder's own default dark preset.
  A saved `theme.json` keeps its stored value, so turning it off sticks.
* With the switch **off**, presets work exactly as before.

### Details & edge cases

* The system appearance counts as dark for both the dark and the vibrant-dark
  appearance.
* If an assigned preset no longer exists (renamed or removed), nothing is
  switched for that mode.
* Custom edits of the theme's colours are overwritten the next time the
  appearance switches; the colour editor says so while the switch is on. The
  picked sidebar colour (spec 33 §3) and row colours (F39) stay.
* The applied preset also becomes the persisted current theme, as when picked
  by hand.

### Settings/persistence

* Three values: enabled (default off), light preset name, dark preset name.
  Stored with the theme settings; missing keys keep their defaults; a garbage
  file loads as the defaults.

### Tests worth writing

* Defaults: off; both default presets exist.
* Assigning Nord then Mint puts Mint in light and Nord in dark; assigning an
  unknown name changes nothing.
* Every preset named "Dark" or "Night" has a dark background; every preset
  named "Light", "Dawn" or "Latte" a light one.
* Round trip of the three values; a file with only "enabled" keeps the default
  names; unparseable content gives the defaults.

---

## F25 · Remove default Favorites and bring them back

**Priority:** P2

**Baseline.** Applications, Desktop, Documents, Downloads, Pictures, Music and
Movies were always listed under Favorites (each only if the folder exists).

### Behaviour

* **Right-click a default Favorite**: a small menu with **Open** and **Remove
  from Favorites**.
* Removing only hides the row; nothing on disk changes.
* Settings › General › Sidebar gets one switch per default folder, **Show
  <Name> in Favorites**, with the folder's friendly path as its description.
  Turning a switch back on shows the row again.
* A re-shown folder returns to its place, also in an order of the user's own
  (F37).
* Changes apply immediately in the main window and the Settings window.

### Details & edge cases

* Hiding the same folder twice keeps a single entry.
* Other sidebar rows (Recent Folders, Cloud, …) don't get this menu. The
  Recents row (F27) has its own: Open, Remove from Favorites.
* With F01 on, Favorites rows carry both the triangle and this menu.
* "Reset General to Default" should show all default Favorites again.

### Settings/persistence

* The set of hidden default Favorites, by stable identifier (not by label),
  in `prefs.json` or a small list file; default empty.

### Tests worth writing

* With nothing hidden, all seven show in order.
* Hiding Music and Movies (Music twice) leaves Applications, Desktop,
  Documents, Downloads, Pictures, and stores two entries.
* Showing Music again brings it back in its original position.

---

## F26 · About NotFinder panel with version and build ID

**Priority:** P2

**Baseline.** The version and build stamp were only visible in Settings
(Software Update / About page).

### Behaviour

* The app menu gets **About NotFinder** as its first item, followed by a
  separator, then Settings… and Quit.
* It opens the **standard macOS About panel**, showing the app name and icon
  from the bundle and a version line like **"Version 0.3.0 (1a2b3c4)"**: the
  crate version and the build ID.
* The build ID is the short git commit hash that release builds stamp in at
  compile time (through an environment variable read at build time). Builds
  without the stamp say **"dev"**, exactly as Settings does.

### Details & edge cases

* One helper provides the build ID for both the About panel and Settings.
* The panel is AppKit's own (`orderFrontStandardAboutPanelWithOptions` with
  the application version and the version options); it must be called on the
  main thread. `objc2-foundation` needs its dictionary feature.

### Tests worth writing

* Build ID falls back to "dev" when the stamp is absent (unit-testable); the
  panel itself is checked by hand.

---

## F27 · Recents: the files opened lately

**Priority:** P1

**Baseline.** Finder's sidebar starts with **Recents**: every document the
user opened lately, from any folder, newest first. NotFinder had only a list
of recently visited *folders* (spec 13), so a file opened yesterday had to be
found again by name.

### How Finder does it

Finder's Recents is not a folder but a saved Spotlight query
(`Finder.app/Contents/Resources/MyLibraries/myDocuments.cannedSearch`):

```
(kMDItemLastUsedDate = "*") && ((kMDItemContentTypeTree = public.content)
  || (kMDItemContentTypeTree = "com.microsoft.*"cdw)
  || (kMDItemContentTypeTree = public.archive))
```

in the user's own files (home folder, iCloud Drive included). Every file with
a "last used" date that is a document, image, media file, Office file or
archive matches; folders and apps never do. macOS sets that date when a file
is opened through LaunchServices (a double-click in Finder or NotFinder,
`open`, an app's Open dialog), not when a file is only copied, changed, or
opened by a terminal tool. NotFinder runs the same query with `mdfind -0
-onlyin ~ -attr kMDItemLastUsedDate`, so both apps list the same files.

### Behaviour

* **Recents** is the first row of **Favorites**: a clock icon in the accent
  colour and the label "Recents". Clicking it shows Recents in the active
  tab; the row is highlighted while the tab shows it.
* **Go › Recents** and the rebindable **Go to Recents** (`nav.recents`,
  **⇧⌘F**, as in Finder) do the same.
* The tab and the breadcrumb read **Recents**; the title strip (F20) shows
  "Recents". It is a list of Mac files, not a folder: like a results tab
  (F19) it refuses paste, background drops, New Folder and New File with the
  notice "Recents isn't a folder: paste or create files in a real folder".
  Open, Quick Look, the preview, Get Info, copy, drag out, rename and Move
  to Trash work as in a folder.
* List view columns **Name / Found in / Date Last Opened / Size**. Found in
  is the friendly path of the file's folder (as in F19).
* Recents starts sorted by **Date Last Opened, newest first**. While it is
  sorted by that date, List view splits it into Finder's date groups, each
  with the usual section header and item count: **Today**, **Yesterday**,
  **Previous 7 Days** (2–7 days ago), **Previous 30 Days** (8–30 days ago),
  then the earlier months of this year by name ("October"), then earlier
  years ("2024"). Clicking another column header sorts by it and shows one
  list without groups (Group by Kind applies there when it is on).
* The toolbar's Sort menu offers **Date Last Opened** in Recents (also the
  action `view.sort_last_opened`, unbound by default); the menu bar's Sort By
  doesn't list it.
* While Recents is the active tab it is **read again every 5 seconds**, so a
  file opened in another app appears without a refresh; selection and scroll
  are kept (the selection follows each item by path). Refresh re-reads it at
  once. A background Recents tab isn't read until it comes to the front.
* Status bar with nothing selected: "N items".

### Details & edge cases

* At most the **5,000** most recently opened files are listed.
* Files that no longer exist are dropped; so are paths that became folders.
* Hidden files follow "Show hidden files" as everywhere.
* Volumes Spotlight doesn't index, and files that were never opened through
  LaunchServices, never appear. When Spotlight is off the list is empty.
* Choosing Recents in a server or phone tab turns it into a Mac tab at once
  (spec 41), with a fresh history.
* The old sidebar section of recently visited folders is now titled **Recent
  Folders** (spec 13); its setting is unchanged.
* Right-click on the Recents row: **Open** and **Remove from Favorites**.
  Settings › General › Sidebar lists **Show Recents in Favorites** above the
  folder switches; it is stored with the hidden Favorites (F25) under the id
  `recents`.
* Recents is not saved in the session (like results tabs).

### Tests worth writing

* An `mdfind -attr` record gives the path and the date (any UTC offset);
  `(null)` dates and records without a path are skipped.
* Only the newest N files are kept, newest first.
* Entries carry their last-opened date; folders and vanished files are
  dropped.
* Date sections: today, a future date, yesterday, 2 and 7 days ago, 8 and 30
  days ago, an earlier month this year, last December seen from early
  January, an earlier year, no date.
* Date runs follow a date-sorted order and carry the right labels.
* Recents offers Date Last Opened in the Sort menu; folders don't.
* The Recents columns are Name / Found in / Date Last Opened / Size.

---

## F28 · Disk Usage: what takes up the space

**Priority:** P1

**Baseline.** When the disk fills up, Finder offers nothing to find out
why: System Settings › Storage shows a few categories, and folder sizes only
appear one folder at a time. Users install a separate storage analyser
(DaisyDisk, GrandPerspective) to see where the space went and to find big
files they can delete.

### Where the sizes come from

macOS keeps no folder totals: APFS doesn't store them, Finder's "Calculate
all sizes" walks the folders itself, and Spotlight skips most of
`~/Library`, hidden folders and system files and knows no folder sizes.
NotFinder's own search index skips developer folders on purpose (spec 30).
So Disk Usage **scans** the folder itself, on demand, and keeps the result
in memory for the session. Nothing is written to disk.

### Behaviour

* **Disk Usage** is the first row of **Favorites**, above Recents: a
  treemap glyph and the label "Disk Usage". Clicking it shows the disk usage
  of the home folder in the active tab; the row is highlighted while the tab
  shows any disk usage. **Go › Disk Usage** and the rebindable **Go to Disk
  Usage** (`nav.disk_usage`, unbound) do the same; so does the palette
  command "Disk Usage" (aliases *disk usage*, *storage*, *space*, *large
  files*, *treemap*).
* **Show Disk Usage** in the right-click menu of a single folder (listing)
  and of a volume (Devices, the startup disk included) shows that folder's
  or volume's disk usage in the active tab.
* The tab reads **Disk Usage: <folder>**, the title strip "Disk Usage:
  <path>". The path bar shows Back, Forward, Up and a breadcrumb from the
  scanned folder down to the one shown (plain folder names); it has no
  toolbar.
* **Header**: a switch **Home | Macintosh HD** (plus the scanned folder's
  name when it is neither) to scan the other one; what the shown folder
  holds ("412.3 GB in 1,234,567 files · scanned 2 min ago in 8.1 s") or,
  while scanning, the progress ("Scanning… 345,678 files · 120.4 GB");
  "N folders not readable" when some couldn't be read (click: System
  Settings › Privacy & Security › Full Disk Access; tooltip explains);
  "Changed since the scan" when file operations made the totals unreliable;
  **Rescan** (**Stop** while scanning).
* **The map**: the shown folder's items as a squarified treemap, each
  rectangle's area in proportion to its size. A folder big enough
  (64 × 44 pt) is drawn as a frame with a header band (name, size) and its
  own items inside, down to two levels; smaller folders and files are
  coloured tiles with the name and, where it fits whole, the size.
  Packages (apps, Photos libraries) are one tile. A folder's files that
  aren't kept one by one (see below) share an "N smaller files" tile; past
  300 items per folder the rest share an "N more items" tile. At a
  volume's root, a **System and other** tile shows the volume's used space
  the scan can't see (other volumes of the container, snapshots, purgeable
  space, unreadable folders).
* **Colours** by what the data is: Videos, Images, Audio, Documents,
  Archives and disk images, Apps, Developer, Other, with a legend under the
  map. Everything inside a developer folder (`node_modules`, `target`,
  `.git`, `DerivedData`, `CoreSimulator`, `venv`, `.cargo`, …) counts as
  Developer; packages count as what they hold (a Photos library as Images,
  a Final Cut library as Videos). Light tints with dark text in light
  themes, deep tones with light text in dark themes.
* Mouse: hover outlines a tile and shows its path relative to the shown
  folder and its size at the right of the legend; click selects it (accent
  outline); double-click zooms into a folder (a navigation of the tab, so
  Back returns) or opens a file; double-click on "smaller files" / "more
  items" zooms into their folder.
* **The list** under the map, resizable by dragging the divider:
  **Largest files in “<folder>”**, the 100 largest files anywhere below the
  shown folder (packages count as files, empty files don't), with Name,
  Where (the folder, relative to the shown one), Size, Last Opened (access
  time, as in Get Info) and Date Modified. **Folders** switches to the
  largest folders below; a folder that is mostly (≥ 80 %) one subfolder is
  left out in favour of that subfolder, so `a/b/c/big` appears once.
  Narrow lists drop Date Modified, then Last Opened, then Where. A thin
  thumb on the right shows where the list is scrolled, as in Settings.
* The selection is shared by the map and the list. ↑ / ↓ move it in the
  list, Return zooms into a folder or opens a file, Esc clears it. The
  inspector (spec 32) shows the selected item.
* File commands act on the selection: **Move to Trash** (⌘⌫), Delete
  Immediately, Reveal in Finder, Copy Path, Share, Show Context Menu.
* Right-click on an item: folders **Show Disk Usage**, **Open Disk Usage
  in New Tab**, **Open Folder**; files **Open**, **Quick Look**; then
  **Show in Enclosing Folder** (lists the folder with the item selected),
  **Reveal in Finder**, **Get Info**, **Copy Path**, and **Move to Trash**.
* Moving items to the Trash or deleting them takes them out of every scan
  at once: tiles, list and totals shrink without a rescan. Other file
  operations on scanned items (copies, moves, renames, an undone Trash)
  only mark the scan "Changed since the scan".

### Scanning

* One scan per folder per session, shared by all tabs: zooming, Back and a
  second tab never scan again; a folder inside a scanned one uses that scan.
  The last four finished scans are kept.
* A parallel walk on its own threads (cores − 2, at least 2), reading each
  folder with `getattrlistbulk` (a few hundred entries per system call).
  About 170,000 files take 0.2 s on an M2 Max (`du` needs 1 s).
* The map fills in while the walk runs: each subfolder of the scanned folder
  joins when its own walk is done; the list follows.
* Sizes are **bytes allocated on disk**: cloud placeholders count 0,
  compressed files what they take. Hard-linked files count once. APFS clones
  share their blocks but can't be told apart, so they count fully.
* The walk doesn't follow symlinks and stays on the scanned volume: mount
  points and automounter triggers are skipped, and so are folders that are
  cloud placeholders (listing one would download it).
* Folders it can't read count as "not readable" (without Full Disk Access,
  macOS keeps Mail, Messages, Safari and other apps' data private; the
  first scan of the home folder may ask for access to Desktop, Documents,
  Downloads and other apps' data).
* What a scan keeps: every folder with its total, file count and bytes per
  category, the 24 largest files of each folder and every file of at least
  8 MiB; the other files are only summed. A million files take a few MB.

### Details & edge cases

* Disk Usage is not saved in the session.
* Choosing it in a server or phone tab turns the tab into a Mac tab, as
  Recents does (spec 41).
* A shown folder that was moved to the Trash says "“name” is no longer
  there."; a failed scan says why; a stopped one offers Rescan.
* Settings › General › Sidebar lists **Show Disk Usage in Favorites** first;
  it is stored with the hidden Favorites (F25) under the id `disk-usage`.
  Right-click on the row: **Open** and **Remove from Favorites**.

### Tests worth writing

* `getattrlistbulk` records: names (Unicode), types, allocated size equal to
  `st_blocks × 512`, dates, link counts, file ids; mount points under `/`.
* A scan: totals, hard links counted once, developer folders, packages as
  one item without details, unreadable folders counted, a missing folder
  fails.
* The tree: totals add up, lookups by path, largest files across folders,
  largest folders without wrappers, removals update every ancestor, small
  files summed, large files always kept.
* Squarified layout: areas follow sizes, tiles stay inside and don't
  overlap, equal sizes make squares, zero sizes give empty tiles.
* Tiles: folders frame their contents below a header, small areas don't
  frame, the System tile, long folders cut off at 300 items, hits find the
  deepest tile.
* Locations stay inside their scan; breadcrumb labels; the item menus; the
  list's columns for a width.

---

## F29 · Find Duplicates

**Priority:** P1

**Baseline.** Finder can't find duplicate files. The same photos, PDFs and
installers pile up in Downloads, in exported folders and in old backups,
and users install a separate duplicate finder (Gemini, dupeGuru) to find
them and win the space back.

### Behaviour

* **Find Duplicates** in the right-click menu of a single folder (listing)
  and of a volume (Devices) shows the duplicates below that folder in the
  active tab. **Go › Duplicates** and the rebindable **Find Duplicates**
  (`nav.duplicates`, unbound) do the same for the home folder; so does the
  palette command "Find Duplicates" (aliases *duplicates*, *find
  duplicates*, *dupes*, *identical files*, *same files*).
* The tab reads **Duplicates: <folder>** ("Duplicates: Macintosh HD" for
  `/`), the title strip "Duplicates: <path>". The path bar shows Back,
  Forward and one segment, "Duplicates in “<folder>”"; Up does nothing
  and it has no toolbar. Two-finger swipes go Back and Forward, as at the
  top of Disk Usage.
* Two files are duplicates when their contents are the same byte for
  byte: same size, then the same SHA-256 of the whole file. Names and
  dates don't matter. Only the data is compared (not extended attributes
  or resource forks).
* **Header**: what was found ("63 sets · 142 files · 4.3 GB could be
  freed · searched 2 min ago in 8.1 s"; "No duplicates among 9,876 files
  · …" when there are none, "No duplicates left · …" once the last extra
  copies went to the Trash) or, while searching, how far the search is
  ("Looking for files… 12,345 files", then "Comparing… 1.2 GB of 8.4 GB ·
  12 sets found"); "N folders not readable" as in F28 (click: Full Disk
  Access); "Changed since the search" when an undo put files back;
  **Select Duplicates** (a menu, below); **Move to Trash** with the count
  and size while files are selected ("Move 57 to Trash · 1.2 GB");
  **Search Again** (**Stop** while searching).
* **The list**: one block per set of identical files, the sets that free
  the most space first (size × (copies − 1)). A set's header row names
  it by the shortest of its copies' names ("photo.jpg" rather than "photo
  (1).jpg") and says "3 copies · 12.4 MB each · 24.8 MB to free";
  below it one row per copy with its icon, Name, Where (its folder,
  relative to the searched one) and Date Modified. Narrow lists drop
  Date Modified, then Where. Sets join the list while the search runs,
  the largest files first. A thin thumb shows where the list is
  scrolled.
* **Selection** (files only): click selects one file, ⌘-click adds or
  removes one, ⇧-click selects the range from the last click; ↑ / ↓ move
  it, ⇧↑ / ⇧↓ extend it; Return opens the focused file; Esc clears the
  selection. The inspector (spec 32) shows the focused file.
* **Select Duplicates** keeps one copy in each set and selects all the
  others, so one Move to Trash frees the space:
  * **Keep the Oldest**: the earliest modified copy stays (the original).
  * **Keep the Newest**: the latest modified copy stays.
  * **Keep the Shortest Path**: the copy nearest the searched folder
    stays (fewest folders deep, then the shortest name: "photo.jpg"
    rather than "Backup/photo copy.jpg").
  Ties go to the shortest path, then to the path that sorts first.
* File commands act on the selection: **Move to Trash** (⌘⌫), Delete
  Immediately, Reveal in Finder, Copy Path, Share, Show Context Menu.
* Right-click on a copy: **Open**, **Quick Look**; **Keep This One**
  (selects the other copies of its set and nothing else); **Show in
  Enclosing Folder**, **Reveal in Finder**, **Get Info**, **Copy Path**;
  **Move to Trash**. A right-click on a selected copy keeps the selection,
  and the file commands act on all of it; on any other copy it selects
  that copy alone first.
* **Never every copy by accident** (P0): moving to the Trash (or deleting)
  a selection that holds *every* copy of a set always asks first, even
  with "Ask before moving to Trash" off: "Move every copy of “IMG_1.jpg”
  to the Trash?" (or "of 2 files") — "No copy would be left outside the
  Trash. Undo puts them back." Delete Immediately, which always asks,
  adds "and no copy of 2 files would be left".
* Files moved to the Trash or deleted leave the list at once, and a set
  with only one copy left disappears; the header's totals follow. An
  undone Trash only marks the search "Changed since the search".

### Searching

* One search per folder per session, shared by all tabs; the last four
  finished searches are kept. Nothing is written to disk.
* A parallel walk on its own threads (cores − 2, at least 2), reading each
  folder with `getattrlistbulk` as in F28. Then files are compared size
  group by size group, the largest first: first the SHA-256 of the first
  16 KB, then of the whole file for those that still match. Files that
  are alone in their size are never read. Reads bypass the file cache, so
  a search doesn't push out what other apps keep there.
* What is left out, so that nothing is offered for deletion that would
  break an app, a library or a project:
  * files under 1 KB, symlinks, and everything that isn't a plain file;
  * hidden files and folders (dot names, `UF_HIDDEN`);
  * packages (apps, Photos and Music libraries, bundles): neither they
    nor their insides are compared;
  * developer folders (`node_modules`, `.git`, `target`, `DerivedData`,
    … as in F28);
  * the home folder's `Library`, and at the disk's root `System`,
    `Library`, `private`, `usr`, `bin`, `sbin`, `cores`, `opt` and
    `Volumes`. Searching such a folder directly does compare it;
  * cloud placeholders (files and folders whose data isn't on this Mac:
    reading them would download them), mount points and other volumes.
* Hard links to one file are one file (deleting a link frees nothing).
  APFS clones share their data but can't be told apart, so they are
  shown as duplicates; trashing one frees less than it says.
* A file that changed or vanished since the walk, or can't be read, is
  left out of the result.

### Details & edge cases

* Duplicates are not saved in the session.
* Choosing it in a server or phone tab turns the tab into a Mac tab, as
  Disk Usage does (spec 41).
* A folder that can't be searched says why ("Couldn't search: …"); a
  stopped search shows what it found so far and offers Search Again.
* "No duplicates in “<folder>”." when the search found none.

### Tests worth writing

* The walk: sizes, hidden files, packages, developer folders, system
  folders, small files and symlinks left out; hard links once; a missing
  folder fails.
* The comparison: same content found across folders; same size but
  different content (at the start or only at the end) kept apart; a set
  of three; an empty result.
* Sets: wasted bytes, ordering, removals (a set with one copy left goes),
  sets whose every copy is selected.
* Select Duplicates: oldest, newest, shortest path, ties.
* The list's rows for sets, its columns for a width; the item menu.

---

## F30 · Metadata columns: Date Taken, Dimensions, Duration, Pages

**Priority:** P2

**Baseline.** The List view shows Name, Kind, Date Modified and Size.
Finder adds a few more columns (Date Created, Date Added, Version), but
none for what photos, videos, music and documents are about: when a photo
was taken, how big it is, how long a video runs, how many pages a PDF has.
That is only in Get Info, one file at a time.

### Behaviour

* **Right-click the List view's column header** for a menu of optional
  columns, the ones shown checked: **Date Created**, **Date Added**,
  **Date Taken**, **Dimensions**, **Duration**, **Pages**. Choosing one
  shows or hides it in every List view of every window (folders, search
  results, Recents). They are off by default and remembered in `prefs.json` (`listing.columns`, by
  id: `date_created`, `date_added`, `date_taken`, `dimensions`, `duration`,
  `pages`; unknown ids are ignored).
* F38 adds **Tags** (`tags`) to them, after Pages.
* The optional columns follow Size, in that order, unless the user moved
  them (F36). They resize, shrink and overflow like the others (spec 12
  "Column widths and fitting"): preferred / minimum widths Date Created,
  Date Added and Date Taken 185 / 110,
  Dimensions 110 / 70, Duration 80 / 55, Pages 60 / 45. The last column's
  edge widens it, as Size's did. Dimensions, Duration and Pages are
  right-aligned.
* Cells, `--` when unknown or not applicable (folders, other kinds):
  * **Date Created**: the file's creation date.
  * **Date Added**: when the item came into the folder it is in, folders
    included (issue #79). Moving it to another folder sets it again,
    renaming it doesn't. Read from the file system with the other dates
    (`ATTR_CMN_ADDEDTIME`), not from Spotlight, which lags behind and knows
    nothing about folders it doesn't index. A symlink has its own. `--` on
    disks that don't keep it (FAT, exFAT) and in server and phone tabs.
  * **Date Taken**: when a photo or video was taken (images: EXIF
    `DateTimeOriginal`, else Spotlight; videos: Spotlight). Images and
    videos only; a document's "content created" date is not shown here.
  * **Dimensions**: "4032 × 3024" (as displayed, EXIF rotations applied)
    for images and videos.
  * **Duration**: "3:25", "1:02:03" for audio and video.
  * **Pages**: PDFs and office documents (Pages, Word, …) whose page count
    Spotlight knows.
* Clicking a column's label sorts by it (▲/▼ as for the others); the Sort
  By menu offers Date Taken, Dimensions (by pixel count), Duration and
  Pages while their column shows. Date Created and Date Added are always in
  it, as the Icon view has no columns to turn on. Items without a value sort first
  ascending, like other unknown dates.

### Where the values come from

* Spotlight's index first: one in-process lookup per file
  (`NSMetadataItem`), no file access. Then the file itself where Spotlight
  knows nothing (a volume or folder that isn't indexed, a file just
  created): images read their header (ImageIO: size and EXIF date),
  audio and video their length (AVFoundation), PDFs their page count.
  Video dimensions come only from Spotlight.
* A cloud-only file (iCloud or a File Provider, its contents not on this
  Mac) is never read: it shows what Spotlight knows, else `--`. Reading it
  would download it.
* Read in the background, only for Mac files of a kind that has them
  (images, videos, audio, PDF and office documents), only while one of
  these columns shows, and only once a row is drawn; the newest rows
  first, in batches of 24, two batches at a time. Server and phone tabs
  show `--`.
* Sorting by one of these columns, or filtering with a metadata operator
  (below), reads every file of the list; the order follows as values
  arrive.
* Values are cached app-wide for up to 20,000 files with the file's
  modification date (a changed file is read again), and written into the
  listing's entries. Leaving the folder drops what is still queued.

### Filter and palette operators (spec 31)

* `taken:` takes the values of `date:` and filters on Date Taken.
* `duration:` (also `length:`): `>10m`, `<30s`, `1m..5m`, `>=3:25`; a bare
  number is seconds; units `s`, `m`, `h`.
* `pages:`, `width:`, `height:`: whole numbers (`pages:>10`,
  `width:>=1920`, `height:1080..2160`).
* Comparators work as for `size:` (`>` and `>=` both include the value); a
  bare value means "at least". The last valid token of a key wins.
* Items without the value never match: folders, other kinds, and files
  whose metadata isn't read yet. In the in-place filter a metadata
  operator reads every file of the folder, and the count says
  "searching…" until it is done. The palette reads the candidates one after
  the other until there are enough hits (doc 30 §4.5).

### Tests worth writing

* Values follow the kind (no Date Taken for a PDF, no Pages for a video);
  EXIF dates win over Spotlight's; bad values are unknown.
* EXIF date parsing; class by extension (packages such as `.pages` too).
* Column cells and `--`; optional columns in their order after Size;
  fitting and resizing with optional columns; a hidden column keeps its
  width; prefs round trip and unknown ids.
* Sorting by duration and dimensions; unknown values first.
* Operator parsing (`10m`, `3:25`, ranges), matching, unknown values never
  match; the Sort By and column menus.
* The cache follows the file date and drops the least recently used.

---

## F31 · Folder picker

**Priority:** P2

**Baseline.** Where NotFinder asked for a folder or a file it showed the
macOS open panel, which looks like Finder and leaves the app's own places,
keys and look behind.

### Behaviour

* A dialog with its own title, opened at a given folder. Left: the
  sidebar's Favorites folders (those that exist and aren't hidden there,
  F25), Devices, Bookmarks that are folders (with their own names, spec
  13), and the 5 newest Recent folders, in the sidebar's order (F40). A place is tinted while it is the
  selected folder.
* Right: Up (dim at `/`), the path of the selected folder (`~` for home)
  and a **folder tree** that moves like the sidebar's Explorer tree (F01).
  * The tree starts at home for a folder in it, at the volume for a
    folder on another volume, else at the disk root (`/`, labelled with
    the startup disk's name). Its root row is expanded.
  * Opening the dialog, or clicking a place on the left, reveals that
    folder: the folders down to it expand, it is selected and scrolled
    into view. A clicked place (and in file mode the start folder) also
    expands. If the folder isn't listed (gone, hidden, a package), the
    nearest folder above it is selected.
  * Rows: indented 16 px per level, a triangle slot (▸ collapsed, ▾
    expanded; empty for a folder that lists nothing or isn't read yet),
    the icon, the name. Subfolders sorted by name, without hidden folders
    and packages. An expanded folder still being read shows "Reading…";
    an empty root shows "No folders here".
  * A click selects. A click on the triangle only expands or collapses. A
    double-click on a folder expands or collapses it.
  * ↑/↓ move; → expands, or goes to the first row inside an expanded
    folder; ← collapses, or goes to the folder above, and at the root
    starts the tree one folder higher; ⌘↓ is →. **Up** and ⌘↑ start the
    tree one folder higher with the old root expanded in it.
  * Collapsing a folder that holds the selection selects the folder.
  * Folder lists are read in the background; to know which rows get a
    triangle, each visible folder is checked for anything to list (one
    level ahead, as in F01).
* The dialog is a text-field key context, so the browser's keys (⌘↑, ⌘↓,
  Space) don't reach the window behind it.
* **Folder mode:** Choose or Return picks the selected folder, else the
  root. The hint reads "Click selects · double-click or → expands · Return
  chooses".
* **File mode:** files of the wanted types follow the subfolders in each
  folder, with their type icons. A double-click picks a file; Return
  expands or collapses a folder and picks a file. Choose stays dim until a
  file is selected; an empty root shows "Nothing to choose here". The hint
  reads "Double-click expands a folder or picks a file · ← collapses".
* Cancel, Esc or a click outside closes it without a choice.
* Used by Settings › Customization (spec 33): **Icon Pack › Choose
  Folder…** (folder mode) and **App Icon › Upload Background…** (file mode,
  PNG and JPG), and **Choose…** of Find Files (F32, folder mode). In the
  Settings window, which has no overlays of its own,
  the dialog sits on a dimmed backdrop over Settings.
* **Open Scripts Folder** (spec 26) no longer leaves for Finder either: it
  opens the folder in a new NotFinder tab with the README selected.

### Tests

* The listing: visible subfolders sorted, without files, hidden folders
  and packages; in file mode the wanted files after them; an unreadable
  folder lists nothing; the one-level-ahead check counts only what would
  be listed.
* The tree (`folder_picker/tree.rs`): the root for home, a volume and the
  disk; revealing expands down to the folder and selects it, or the
  nearest listed folder; triangles only for folders that list something;
  "Reading…" and the empty root; collapsing moves the selection out;
  arrows expand, collapse and move; Up starts higher with the old root
  expanded; Choose in folder and file mode; each folder read once.

---

## F32 · Find Files

**Priority:** P1

**Baseline.** Finder's search (⌘F) searches the Spotlight index: it can't
search a folder Spotlight skips, doesn't limit how deep it looks, and
can't leave out folders like `node_modules`. File managers such as
FreeCommander have a search form for this: name patterns, contained text,
a folder and its subfolders down to a level, a date range, a size range,
and a table of hits.

### Behaviour

* **Find Files…** (`find.files`, ⌥⌘F), **Go › Find Files…** and the
  palette command "Find Files…" (aliases *find files*, *search files*,
  *file search*, *search folder*, *find in folder*) open a new tab with the
  form, "Search in" set to the active tab's folder (home when the active
  tab is not a local folder). The file name field has the focus.
* The tab reads **Find Files**, the title strip "Find Files in <folder>".
  The path bar shows Back, Forward and one segment, "Find Files in
  “<folder>”".
* The form has three pages, switched above it; a page with a criterion
  set shows a dot after its name, as its criteria count while another page
  shows:
  * **Location:** *File name*, *Look for* = Files and folders / Files /
    Folders, *Contained text*, the switch *Download
    cloud-only files to search their text* (off), *Search in* with
    **Choose…** (the folder picker, F31), the switch *Search subfolders
    down to level* with a level field (empty or 0 = all levels; off = only
    the folder itself), and *Exclude*.
  * **Date & Size:** *Date* = Any / Modified / Created / Last Opened /
    Taken, and for a date "between" two days (`2026-12-31`, `31.12.2026`
    or `31.12.26`; either may stay empty, the second day counts whole);
    *Size* from / to in bytes, KB, MB or GB (decimals with `.` or `,`).
  * **Media:** *Dimensions* from width × height to width × height in
    pixels, *Duration* from / to (`3:25`, `1:02:03`, `90` or `90s`, `10m`,
    `1.5h`), *Pages* from / to. Every field may stay empty; a bound is
    inclusive.
* **Calendar:** the calendar button in each date field opens a month at
  the click (the field's day, else today's month): weeks from Monday,
  days of the next and last month dimmed, the field's day filled, today
  outlined. ‹ › or Page Up / Page Down change the month; arrows move a
  day or a week. A click on a day or Return writes it as `2026-12-31`;
  Today writes today; Clear empties the field; Esc or a click outside
  leaves it. Typing a date still works.
* **Choose…** opens the folder picker (F31) titled "Search in" at the
  folder typed so far (home if there is none); the chosen folder goes into
  Search in.
* File name and Exclude take patterns separated by `;`, case ignored:
  `*` any run of characters, `?` one character; a pattern without either
  matches names containing it (`report` = `*report*`). A name matches if
  any pattern matches. Excluded folders are not searched.
* **Operators** (spec 31 §3) work in File name, next to the patterns:
  `invoice kind:pdf date:60d`, `*.pdf; report* size:>1mb`. They mean the same
  as in the filter and the palette, and add to the form's other criteria. The
  field's label turns to the accent colour once an operator is understood; what
  isn't one (`re:invent`, `kind:spaceship`) is part of the pattern, blanks as
  typed. A `;` next to an operator separates nothing. `content:` is looked for
  like Contained text (both have to be there), `tag:` reads the items' own
  tags, `!in:` leaves folders out without entering them. No index and no
  Spotlight are needed, so it all works on any drive.
* Contained text: files are read, case ignored; files over 100 MB and
  binary files (a NUL byte in the first 8 KB) are skipped. Folders never
  match a contained text or a size.
* **Cloud-only files** (iCloud or a File Provider such as Dropbox or
  OneDrive, the contents not on this Mac) are found by name, date, size
  and what Spotlight knows of their metadata like any file. Their contained
  text is searched only with the switch on, which downloads each one read;
  with it off they are not hits, and the status adds "N cloud-only files
  not searched". Cloud folders are entered (that lists their names, it
  downloads nothing).
* **Taken** and the **Media** criteria are the values of the metadata
  columns (F30), read the same way (Spotlight first, a cloud-only file
  never read), only for files that pass every other criterion but the
  contained text. A file without the value (another kind, a photo without
  a date) never matches; folders never do.
* An unknown date (a file system without creation or access dates) never
  matches a date filter.
* **Look for** filters the list, not the search: the search finds files
  and folders, and a switch shows only files, only folders or both again
  at once, while it runs too, without searching again. Packages such as
  apps count as files and a symbolic link as what it points to, as the
  list shows them. The status counts what the list shows. A switch clears
  the selection, as a new filter query does, so no command acts on an item
  that was never picked.
* **Search** (or Return in any field) starts the search; a running search
  is replaced. While it runs the button reads **Stop**, the status beside
  it "Searching… N items found · M items looked at", and the hits appear
  below as they are found (every 400 ms; only the new hits are read).
  Afterwards it reads "N items found", or "Stopped · N items found", and
  every hit is read once more (what was moved or deleted meanwhile goes).
* Closing the tab stops its search.
* A form that can't be searched (no or no such folder, a level, date or
  size that is not one, a first date after the second, a minimum above the
  maximum) shows what is wrong below the form and doesn't search.
* The hits are a results listing (F19): columns Name, Found in, Date
  Modified, Size; all file operations, Quick Look and drag work, nothing can
  be pasted or created there.
* Opening a found folder (double-click, ⌘↓) opens it in a new tab
  right of the Find Files tab, which stays as it is; files open in their
  app as anywhere else.
* Symbolic links are listed but not followed. Hidden items (names
  starting with `.`, `chflags hidden`) are searched only while hidden
  files are shown (⇧⌘.). Packages (apps, libraries, bundles) can be hits
  but are not entered. Another volume mounted below the folder is not
  entered (so a search of `/` doesn't go through `/Volumes` or list the
  data volume twice); firmlinks such as `/Users` are.
* Going Back to the tab brings the form and its hits back; a search still
  running goes on.
* **Save Search…** keeps the whole form in the sidebar (F14).

### Tests

* Patterns, `;` lists and contained-text matching across read chunks, the
  binary and size skips (`nf_search::find`).
* The walk: depth limit, excluded folders not entered, Stop; hidden items
  (dot names, the hidden flag) and packages not entered; metadata read
  only for files that pass the rest; hits handed out from a start.
* Look for: files only shows packages, folders only hides them
  (`find/form.rs`).
* Taken and the media criteria tested after reading; closing the tab (the
  last handle) stops the search, a new search stops the one before.
* The calendar's six-week grid from Monday and month steps that clamp the
  day (31 January + 1 month = 28 February).
* The form: levels, both date spellings and the whole end day, sizes with
  units and decimal commas, folder errors, media ranges and their errors,
  the cloud switch (`find/form.rs`).
* Operators next to patterns and `;` lists, text that only looks like one;
  what they find in a tree: kinds, dates, links, tags, folders left out
  (`nf_search::find`).

---

## F33 · Trash: see it, delete from it, empty it

**Priority:** P1

**Baseline.** Items could be moved to the Trash, but there was no way to see
it: `~/.Trash` is a hidden folder. Someone who went there by hand couldn't
delete anything either, because Move to Trash moved a file that was already
in the Trash into the Trash again.

### What the Trash is

macOS keeps one Trash per place, and Finder shows them as one:

* `~/.Trash` for the startup disk,
* iCloud Drive's own (`~/Library/Mobile Documents/.Trash`, or `.Trash` in
  the iCloud Drive folder, depending on the macOS version),
* `/Volumes/<drive>/.Trashes/<user id>` on every other local drive. Network
  shares have none.

NotFinder joins them too. Which folders count, and whether an item lies in
one, is decided from the path alone (`nf_core::trash`).

### Behaviour

* **Trash** is a row of **Favorites**, below Recents, shown by default: the
  toolbar's Trash icon in the accent colour. Clicking it shows the Trash in
  the active tab. **Go › Trash**, the rebindable **Go to Trash**
  (`nav.trash`, unbound) and the palette command "Trash" (aliases *trash*,
  *empty trash*, *deleted files*, *recycle bin*) do the same.
* The tab, the title strip and the breadcrumb read **Trash**. It is a list
  of Mac files, not a folder: like Recents (F27) it refuses paste, New Folder
  and New File with a notice. The columns are those of a folder, folder sizes
  included.
* Going to one of the Trash folders by path (⇧⌘G `~/.Trash`, the terminal
  bar) shows the Trash. A folder in it opens like any folder; its breadcrumb
  is **Trash / <folder>**, and Enclosing Folder leads back to the Trash.
* A bar above the list says how much there is ("6 items · 1.2 GB"; the size
  follows once it is measured) and has a red **Empty Trash…** button. An
  empty Trash has no bar and reads "The Trash is empty".
* **Everything in the Trash is listed**, names that start with a dot
  included, whatever "Show hidden files" says: what you see is what Empty
  Trash deletes. Only Finder's `.DS_Store` is left out, and stays.
* **Deleting from it.** For items in the Trash, every Move to Trash (⌘⌫, ⌦,
  the toolbar button, the File menu) asks "Delete “name” immediately?" and
  deletes them for good. This goes for items in the Trash wherever they are
  listed (a folder in the Trash, search results, Disk Usage). When only some
  of the targets are in the Trash, the others go to the Trash and a notice
  says "2 items are already in the Trash".
  The toolbar button's tooltip reads "Delete Immediately…" there.
* **Empty Trash…** (`file.empty_trash`, **⇧⌘⌫** as in Finder; the bar, the
  File menu, right-click in the Trash and on its row) reads the Trash of every
  drive and always asks: "Empty the Trash?", "6 items (1.2 GB) will be
  deleted. This can't be undone." The size is left out when measuring takes
  more than 0.6 s. It deletes exactly the items it counted: what arrives
  while the question is open stays. It runs as a job that can be cancelled,
  and works from any tab.
* **Right-click on an item** in the Trash: Open, Open in New Tab and Open in
  New Window (folders), Open With ›, Quick Look, Get Info; Copy, Cut, Copy
  Path, Move to “<other pane>” (split view), Reveal in Finder; **Delete
  Immediately…** and **Empty Trash…** in red. Right-click on the empty space:
  Empty Trash….
* **Taking items out:** cut and paste, drag them to a folder, or Move to the
  other pane. ⌘Z still undoes a Move to Trash of this session. Finder's
  **Put Back** is not part of this feature yet.
* **Dropping files** on the row or anywhere on the list moves them to the
  Trash (undoable; with a question when "Ask before moving to Trash" is on).
  Items that are in the Trash already stay: a drop never deletes.
* The open Trash follows changes by itself.

### Permission

macOS lets only apps with **Full Disk Access** read `~/.Trash`. Without it the
tab shows the usual "macOS Blocked Access" state with **Open Privacy
Settings** and **Try Again**; Empty Trash… opens that tab instead of asking.
Moving items to the Trash, and undoing that, needs no permission.

### Details & edge cases

* No Trash folder yet counts as an empty Trash. The Trash of another drive
  that can't be read is left out and logged.
* Reading the list of drives doesn't wait for a share that stopped answering.
* An item that can't be deleted is reported like in Delete Immediately; the
  rest is deleted.
* Folders in the Trash aren't added to Recent Folders.
* Right-click on the row: **Open**, **Open in New Tab**, **Open in New
  Window**, **Empty Trash…**,
  **Remove from Favorites**. Settings › General › Sidebar lists **Show Trash
  in Favorites** below Recents; it is stored with the hidden Favorites (F25)
  under the id `trash`.
* Choosing the Trash in a server or phone tab turns it into a Mac tab at once
  (spec 41). Items of a server or phone can't be dropped on it.
* The Trash is not saved in the session (like Recents).

### Tests

* Which paths are Trash folders and which items lie in one, at any depth;
  look-alikes (`~/.Trash copy`, another user's, `.Trashes` itself) don't
  count (`nf_core::trash`).
* The joined list: several folders, missing ones, dot names shown,
  `.DS_Store` left out; only the startup disk's Trash decides about errors.
* `~/.Trash` becomes the Trash, and is the parent of the folders in it
  (`pane/location.rs`, `pane/trail.rs`).
* The menu for items in the Trash offers no Move to Trash
  (`workspace/trash_menu.rs`); the texts (`ops/messages.rs`).

---

## F34 · Network: computers on the local network

**Priority:** P1

**Baseline.** A network share could only be reached by typing its address
into Connect to Server…, which handed it to macOS, so the share then opened
in Finder. The Macs, NAS drives and Windows PCs on the network were not
listed anywhere. (Asked for in Shuffle's discussion
[#5](https://github.com/WizenPainter/shuffle/discussions/5).)

### Behaviour

* A **Network** section sits below Servers (see "Combined sidebar order").
* **Nothing is searched until the user asks.** On macOS 15 and later,
  looking at the local network makes macOS ask for Local Network access.
  That question should come when the user wants to find computers, not at
  launch. So the section first holds a single row, **Find Computers…**,
  with a radar glyph and the tooltip "Find Macs, file servers, NAS drives and
  Windows PCs on your network". A click starts the search and remembers the
  choice: from then on NotFinder looks at every launch.
* While nothing is found yet, the section shows the dim hint
  "Searching…". If nothing turns up within 4 s, it shows "No computers
  found". Computers appear and disappear by themselves as they come and go.
* **Each computer is a row** with its icon and name:
  * The icon is macOS's icon for its model, for Macs and devices that tell
    their model (a Synology NAS reports itself as an Xserve). Other
    computers get the generic PC icon.
  * The tooltip shows the name, then the address, "Windows" for PCs found
    over WS-Discovery, and what the computer offers: "SMB", "SFTP" or
    "SMB, SFTP".
  * Rows are sorted by name, ignoring case. They are never highlighted as
    the current folder.
* **What is found:**
  * **Bonjour:** file sharing (`_smb._tcp`) and Remote Login
    (`_sftp-ssh._tcp`, `_ssh._tcp`). `_device-info._tcp` adds the model for
    the icon. All services of one host make one computer. Its name is the
    file-sharing service's name, else the SFTP or SSH service's name.
  * **Windows PCs, over WS-Discovery:**
    * NotFinder sends a probe to the multicast group
      239.255.255.250:3702. Windows PCs answer it, and so do Samba servers
      that run wsdd.
    * Only answers that call themselves a computer (`pub:Computer`) count.
      Printers, scanners and other devices are left out.
    * The name comes from the device's metadata: the `pub:Computer` value
      without its "/Workgroup:…" part, else the friendly name. NotFinder
      fetches the metadata from the address that answered.
    * The probe repeats every 30 s. A computer that misses two rounds is
      removed. Such PCs are taken to share files (SMB).
    * A computer that Bonjour also found under the same name is listed once,
      as the Bonjour one.
  * This Mac itself is not listed. Nor are devices that offer neither file
    sharing nor SSH (printers, TVs, phones).

### Opening a computer

* **Click** (or **Open** in the menu) on a computer that shares files:
  * NotFinder asks macOS to mount `smb://<address>`, and macOS shows its own
    dialogs. First comes the sign-in (Guest or Registered User, with the
    password from the keychain). Then, because the address names no share,
    the list of shares to choose from.
  * While that runs, a sticky notice reads "Connecting to “NAS”…".
  * The first mounted share opens in the active tab. All mounted shares
    appear under Servers, like any network share (spec 25).
  * Cancelling does nothing. An error shows the error toast "Couldn’t
    connect to “NAS”: <reason>".
* If a share of that computer is mounted already, it opens directly without
  any dialog (the first one by name).
* **A computer that only offers SSH** opens as a server tab (spec 24) with
  the user's SSH configuration and keys, without being saved. If that fails,
  the Connect to Server dialog opens for it, as for any server.
* If the computer has left the network in the meantime, a notice reads
  "That computer isn’t on the network any more."

### Right-click on a computer

* **Open**.
* **Connect As…** (computers that share files): macOS's sign-in dialog in a
  new session, even when a share is mounted, to sign in as someone else.
* **Open over SFTP** (computers that offer both file sharing and SSH).
* A separator.
* **Copy Address**: copies `smb://NAS.local`, or `sftp://host[:port]` for
  SSH-only computers. A notice reads "Address copied".
* **Add to Servers** (SSH computers that aren't saved yet): saves the
  computer as an SFTP server (spec 24), named after it. A notice reads
  "Added “Mac mini” to Servers".

### Local Network access

* On macOS 15 and later, macOS asks once whether NotFinder may find devices
  on the local network. The app gives the reason
  (`NSLocalNetworkUsageDescription`) and declares the Bonjour services it
  looks for (`NSBonjourServices`).
* If access is refused, the section shows the hint "Network access is off"
  and a row **Open System Settings…** (Privacy & Security › Local Network).
  While access is refused, NotFinder tries again every 15 s, so allowing it
  takes effect without a relaunch.

### Connect to Server

Addresses other than `sftp://` and `ssh://` (smb, afp, ftp, …) are now
mounted the same way, with macOS's dialogs, and open in NotFinder instead
of Finder (spec 24).

### Settings

* Settings › General › Sidebar has **Show computers on the network**, on by
  default. Its description: "A Network section lists the Macs, file servers,
  NAS drives and Windows PCs on your local network. Click one to open its
  shared folders." Off: no Network section and no searching.
* Stored as `sidebar.network`. Whether Find Computers… was clicked is stored
  as `sidebar.find_computers`, with no control of its own.

### Details & edge cases

* Discovery runs on background threads. Mounting runs on a thread of its
  own, because macOS's call blocks while its dialogs are open.
* A computer that leaves the network while one of its shares is mounted
  keeps that share under Servers until it is ejected.
* Mounted shares are matched to a computer by their mount source
  (`//anna@NAS._smb._tcp.local/Photos`, `//192.168.0.20/Share`): the name,
  the `.local` name or the address must match.
* IPv6 addresses are written in brackets.
* In the icon rail the computers show only their icons, and the hints are
  hidden. Find Computers… shows its glyph.
* Not part of this feature yet:
  * listing a computer's shares without mounting them (Finder's
    "Shared"),
  * finding WebDAV or NFS servers,
  * searching network shares in the index.

### Tests

* Bonjour services merge into computers: name priority, ports, this Mac and
  model-only hosts left out, services that go away, Windows PCs that Bonjour
  also found listed once, sorting, and the refused state
  (`nf_discovery::hosts`).
* WS-Discovery: the Probe and Get messages, reading ProbeMatches, computers
  vs printers, names from the metadata, metadata fetched from the address
  that answered, HTTP bodies (chunked too), and rounds that forget silent
  computers (`nf_discovery::wsd`, `xml`).
* Addresses: smb and sftp URLs with ports and IPv6, mount sources read as
  servers, and shares matched to computers (`nf_discovery::address`).
* Bonjour TXT records (`nf_discovery::bonjour`), NetFS outcomes and error
  texts (`nf_macos::netfs`), model icons (`nf_macos::icons`), and the boot
  volume's mount source (`nf_core::volumes`).
* The menu for each kind of computer (`network/menu.rs`), and the server
  entry an SSH computer becomes (`network/open.rs`).

## F35 · Column widths and names shortened in the middle

**Priority:** P1

**Baseline.** Every Column view column was 230 px wide, and a name too long
for its row was cut at the end. Names that differ only near the end (a
version, a date, the extension) looked the same:
"Riverside_Library_Floor_Pl…" three times. (Asked for in
[#20](https://github.com/PendelinP/NotFinder/issues/20).)

### Behaviour

* **Dragging a column's right edge** sets that column's width; **⌥-dragging**
  sets every column's. The grab zone is 11 px wide, centred on the edge,
  over the column's whole height, with the resize cursor; hovering or
  dragging it shows a 3 px line in the accent colour. Widths stay between
  **120 and 900 px**, and start from what is on screen.
* **Double-clicking the edge** fits the column to its longest name (the
  folder "›" included); **⌥-double-click** fits every column. Fitted widths
  stay between **140 and 460 px**, so one very long name doesn't take the
  whole pane.
* **A width belongs to the column's position**, not to its folder: clicking
  another folder in the column before it keeps the width, so nothing jumps
  while clicking through folders. Columns without a width of their own use
  the default: 230 px, or the width of the last ⌥-drag, which columns
  opened later get too.
* **Settings › General › Explorer › Resize columns to fit filenames**
  (`listing.fit_column_widths`, off by default): each column is as wide as
  its longest name when it shows a folder, within 140–460 px. Dragging and
  double-clicking still work; such a width lasts until the column shows
  another folder. Switching the setting starts over, so the new mode shows
  at once.
* **Names lose their middle, not their end**, as in Finder:
  "Riverside_Libr…Level_1_v4.pdf". This applies to file and folder names in
  every view; the List view's other columns (Kind, dates, …) are still cut at
  the end, except for folders (next point). A letter and its accents are never split (macOS often stores "ü" as
  "u" + "¨"), nor are joined emoji.
* **Folders lose their middle too**: Found in (F19, F27) and Where in Disk
  Usage (F28) and Duplicates (F29). Similar folders often differ only at the
  end: "~/business/…/version_1.1". While something is missing, pointing at the
  folder shows all of it as a tooltip, over several lines if it is wider than
  480 px. A folder that fits has no tooltip. (Asked for in
  [#144](https://github.com/PendelinP/NotFinder/issues/144).)
* The preview column still fills the rest of the row (at least 320 px).
  When the columns grow, it moves right and the row of columns scrolls
  sideways.

### Details & edge cases

* Every tab keeps its own widths; they are not persisted. A new tab (or
  the second pane of a split) starts from the last ⌥-drag's default, like
  the List view's column widths. Widths survive switching views and going
  to another folder in the same tab.
* A name's width is the sum of its characters' widths, each laid out on
  its own in the UI font at the current text size (as GPUI's line wrapper
  measures), cached per text size. Kerning only makes the real text
  narrower, so a shortened name never overflows its row.
* A folder's fitted width is measured once per listing of it (and again
  after a change or a new text size), stopping early once a name reaches
  the upper bound, so a folder of 100,000 items stays fast. A column still
  being read keeps the default width until its names arrive.
* The grab zones are drawn above the columns and clipped to the pane, so in
  a split none reaches into the other pane.

### Tests

* Shortening in the middle: names that fit are kept, both ends stay, the
  result never exceeds the width, uneven character widths, accents and
  joined emoji stay whole, folders that differ deep down stay apart
  (`nf_core::truncate`).
* The room for Where next to the other columns (`disk_usage/list.rs`,
  `duplicates/rows.rs`).
* The width rules: default, widths by position, bounds, ⌥-drag as the new
  default, fitting per folder, a set width lasting until the folder changes
  while fitting, switching the setting, the fitted width and the room for a
  name (`listing/column_widths.rs`).
* The smoke test's mouse steps (`press:`, `drag:`, `release:`, `opt-`), used
  to try dragging and ⌥-double-clicking in the app (`app/smoke.rs`).

## F36 · Reorder the List view's columns

**Priority:** P1

**Baseline.** The List view's columns had a fixed order: Name, Kind, Date
Modified, Size, then the optional ones (F30). Windows Explorer lets you drag
them into the order you read them in. (Asked for in
[#23](https://github.com/PendelinP/NotFinder/issues/23).)

### Behaviour

* **Drag a column's header label sideways** to move the column. A copy of
  the label follows the pointer along the header, the label itself fades,
  and a 2 px line in the accent colour runs down the header and the rows
  where the column would land. No line means it stays where it is.
* A column moves past another one once the pointer passes that one's middle.
* **Every column can move, Name included**, as in Explorer. (Finder keeps
  Name first.)
* A press that moves less than 6 px is still a click and sorts. A drag
  never sorts.
* **Esc**, or letting go above the header or below the rows, leaves the
  columns alone. Going past the left or right end of the pane counts as
  that end.
* The order applies to **every List view of every window** (folders, search
  results, Recents, the Trash) and is remembered in `prefs.json`
  (`listing.column_order`: `name`, `kind`, `date_modified`, `size` and the
  ids of F30 and F38, left to right; empty for the default order). Unknown
  ids are ignored; columns it doesn't name come last, in the default order.
* Columns that stand in for each other share a place, as they share a width:
  Found in takes Kind's, Date Last Opened takes Date Modified's.
* An optional column that is turned off keeps its place and comes back there.
* **Reset Column Order** at the end of the header's right-click menu (F30)
  puts every column back in the default order. The columns shown and their
  widths stay. It is dimmed while the order is the default one.

### Details & edge cases

* Name still fills what the others leave, wherever it is. After another
  column its icon gets the 8 px gap the other cells have. Right-aligned
  columns (Size, Dimensions, Duration, Pages) keep 8 px off the column after
  them.
* Resizing follows the new neighbours: between two columns the boundary
  follows the pointer; beside Name, the other column changes and Name makes
  up for it; the last column's edge widens it when dragged left. When Name
  is last, its right edge is the end of the row: dragging it right makes the
  row wider than the pane (spec 12 "Column widths and fitting"), dragging it
  left only takes that back.
* Files are dragged from, dropped on and renamed in the Name cell, and a
  marquee starts outside it, wherever Name is.
* While a label is dragged nothing under the pointer lights up; the wheel
  still scrolls, also sideways when the columns overflow.

### Tests

* The saved order: default, unknown and missing ids, moving to every edge,
  stand-in columns, a hidden column coming back, moving a column back by
  hand; where a column lands for a pointer position
  (`listing/header_order.rs`).
* Reset Column Order is dimmed only while there is nothing to reset
  (`listing/view_actions.rs`).
* Fitting and resizing with Name in the middle and at the end
  (`listing/columns.rs`).

---

## F37 · Reorder Favorites

**Priority:** P1

**Baseline.** Favorites had a fixed order: Disk Usage, Recents, Trash, then
the folders. Finder lets you drag them into your own. (Asked for in
[#25](https://github.com/PendelinP/NotFinder/issues/25).)

### Behaviour

* **Drag a row of Favorites up or down** to move it. A chip with its name
  follows the pointer, the row itself fades, and a 2 px line in the accent
  colour shows where it would land. No line means it stays where it is.
* A row moves past another one once the pointer passes that one's middle.
* **Every row can move**, Disk Usage, Recents and the Trash included.
* A press that moves less than 6 px is still a click and opens the row. A
  drag never opens anything.
* **Esc**, or letting go more than 24 px outside the section, leaves the
  order alone. The first Esc only ends the drag: it doesn't clear the
  listing's selection.
* It works the same in the icon rail.
* The order is remembered in `prefs.json` (`sidebar.favorite_order`: the ids
  of F25 plus `disk-usage`, `recents` and `trash`, top to bottom; empty for
  the default order). Unknown ids are ignored; Favorites it doesn't name come
  last, in the default order.
* A removed Favorite (F25) keeps its place and comes back there.
* The folder picker (F31) lists the folders in the same order. The switches
  in Settings › General › Sidebar keep the default one.
* "Reset General to Default" restores the default order.

### Details & edge cases

* With the Explorer folder tree on (F01), a folder moves together with its
  expanded subfolders; the line runs above or below all of them. Subfolder
  rows themselves can't be dragged.
* While a row is dragged nothing under the pointer lights up; the wheel still
  scrolls the sidebar.
* Files dragged onto the Trash row (F33) still go to the Trash.
* Bookmarks (spec 13) are dragged the same way, each section within itself: a
  Favorite can't be dropped in Bookmarks, nor a bookmark in Favorites. Whole
  sections are dragged by their headers (F40).

### Tests

* The saved order: default, unknown, missing and repeated ids, moving to
  every kind of edge, moving a row back by hand, a removed Favorite coming
  back (`sidebar/order.rs`).
* Where a row lands for a pointer position, next to an expanded folder and
  outside the section; where the line runs (`sidebar/reorder.rs`).
* A bookmark dropped on every kind of edge (`sidebar/store/bookmarks/mod.rs`).
* The rows shown: hidden ones, folders that don't exist; the folder picker's
  order (`sidebar/favorites.rs`).

---

## F38 · Finder tags

**Priority:** P1

**Baseline.** Tags › in the item menu set one of seven colours through the
old colour label. That didn't change the tag list of a file that already had
tags: Finder went on showing the old ones, and None removed nothing. Own tags
weren't possible. (Asked for in
[discussion #29](https://github.com/PendelinP/NotFinder/discussions/29).)

This section covers adding, removing and showing tags. Searching for them
(`tag:`, asked for in
[#48](https://github.com/PendelinP/NotFinder/issues/48)) is an operator of
the filter and the palette: spec 31 §3.

### Behaviour

* **An item has any number of tags**, each a name with one of seven colours or
  none. They are macOS's own tags: Finder, Spotlight and other apps see them.
* **Tags ›** (spec 21, group 5) lists:
  1. the seven colour tags in Finder's order: red, orange, yellow, green,
     blue, purple, gray;
  2. the user's own: all that are on the targets, then those in Finder's
     Settings › Tags, then the most used on this Mac, up to 12;
  3. **New Tag…** and **Remove All Tags** (disabled when no target has any).
* Each tag has its colour dot, a tag without a colour an outlined one. **✓
  means every target has it**; choosing it then removes it from all of them.
  Without ✓ it is added to those that don't have it. Other tags stay.
* **New Tag…** asks for a name and a colour (none at first). Return adds it to
  the targets, Esc cancels. A name that exists already means that tag, with
  its spelling and colour.
* A status flash says what happened: "Added the tag “Red” to 3 items",
  "Removed all tags". Items that can't be changed are an error toast.
* **Undo and redo** (⌘Z, "Tag Change of 3 items") give every item back exactly
  the tags it had. An item whose tags changed again since is left alone.

### In the listing

* **Coloured dots beside the name** in every view, as in Finder: at most
  three, overlapping, those of the tags added last, the newest on the left and
  on top. A tag without a colour has no dot. They follow the name in List and
  Column view and stand before it in Icon view and Gallery, where names are
  centred.
* The name makes room for the dots and loses its middle earlier (F35). On a
  selected item the dots have a thin ring in the colour of its name, so blue
  shows on blue. Otherwise overlapping dots are kept apart by a ring in the
  colour of the row behind them (F39).
* An optional **Tags** column in List view (right-click the header, F30): the
  names in the order they were added, separated by commas, `--` without any.
  Preferred / minimum width 140 / 60; id `tags` in `listing.columns`.
* **Sorting by Tags** (the column's label, or Sort By while the column shows)
  compares the first tags' names, then the second ones', and so on. Items
  without tags stay below the others in both directions.
* Dots and column follow changes made in Finder or another app right away, like
  other changes in a folder. On network volumes, which are polled (spec 17),
  they show with the next refresh.
* Servers and phones show no dots, and `--` in the column.

### Editing in the Tags column

Asked for in [#49](https://github.com/PendelinP/NotFinder/issues/49): tagging
file after file took the context menu each time.

* The row under the pointer shows a **▾ button** in its Tags cell, also without
  tags. A click opens the **tag picker** at the cell. If the row is part of the
  selection, the picker is for the whole selection, else for that item, as with
  the context menu. The selection stays, and the press neither starts a marquee
  nor opens a folder.
* **⌃T** (`file.edit_tags`, in both presets, File › Edit Tags…) opens it for the
  selection, else for the focused item: at the Tags cell of the focused item,
  without the column at its name, in Icon view at its icon, elsewhere at the
  pointer.
* The list: the tags on the items, then the user's own (all of them, not only
  12 as in the menu, and those in the listing, which Spotlight may not know),
  then the other colour tags. **✓** all items have it, **–** some do ("1 of
  3"). A click on – gives it to all, the next one takes it off all. Tags that
  aren't clicked stay as they are on every item.
* **Typing filters** the list, names that start with the text first. A text that
  is no tag's name adds a **New Tag “…”** row with the colours (none at first).
  Tab goes to them, ← and → choose, a click does too.
* **Return** ticks the highlighted tag after typing or ↑ / ↓, and empties the
  field. Otherwise it closes the picker. The foot of the panel says which.
* **Return and a click elsewhere keep the changes, only Esc drops them.** Inline
  rename does the opposite on a click elsewhere: there a half-typed name is
  lost, here ticks that were already made.
* The List view shows every tick right away, in the cell and as dots. **The
  files are written once, when the picker closes**: so one ⌘Z takes back
  everything, and a list sorted by Tags moves only then.
* The panel opens below the cell, or above it when there is no room, and stays
  inside the window.
* Not in the Trash (⌃T says so), and not on servers and phones.

### In the inspector and Get Info

Asked for in [#66](https://github.com/PendelinP/NotFinder/issues/66): seeing an
item's tags without the Tags column, and changing them right there.

* **Tags is the last row** of the inspector's Information section, also in the
  preview column of Column view, and of Get Info (specs 29 and 32 §6). It names
  all tags with their colours, not only three, over several lines if needed.
  **Without tags the row is there too**, with `--`.
* **In the inspector the row can be changed:** pointing at it shows the same
  ▾ button as in the Tags column, and a click opens the same tag picker at the
  row, above it when there is no room below. Every tick shows in the row right
  away. When the row gets another line, the picker makes room for it at its
  lower end; its list stays under the pointer.
* **The button is for the item the inspector shows, and only for that one**, also
  when several are selected: the inspector shows only one. ⌃T and the Tags
  column change the whole selection.
* **Get Info only shows them**, because the app has one overlay at a time.
* The row follows every change like the dots do: the picker, ⌃T, the menu, the
  Tags column, undo and redo, Finder and other apps.
* The same applies to Disk Usage and Duplicates, whose lists have no tags. There
  the picker offers the tags on the item, the user's own and the colour tags.
* The row is there for items in the Trash as well, but without the button. Not on
  servers and phones, which have no Information section.

### Names

* Names are the same tag regardless of case and of how accents are stored, as
  in macOS.
* **A colour tag is stored under its name in Finder's language**: "Rot", not
  "Red", on a German Mac. AppKit answers in the app's language, so the names
  come from Finder's tag list (`FavoriteTagNames` in `com.apple.finder`),
  matched against a table of Finder's names in every language
  (`nf_core::tags::ColorNames`). Without a list, the Mac's preferred language
  decides.
* Searching takes the English name as well: `tag:red` finds "Rot" (spec 31
  §3).

### Details & edge cases

* On the file: `com.apple.metadata:_kMDItemUserTags` (binary property list,
  `name\ncolour` per tag) and the colour label in `com.apple.FinderInfo`, which
  is the colour of the last tag that has one. Both change together; the rest
  of the Finder info stays.
* An item with only a colour label (older macOS, or tagged by NotFinder up to
  0.1.19) has that colour's tag.
* **iCloud Drive turns every stored colour gray**, in the list and in the
  label, seconds after it was set; a copy outside iCloud stays gray. It is a
  bug in macOS (Apple's FB21946632, see the
  [developer forum](https://developer.apple.com/forums/thread/815556)).
  Finder shows the right colours, because it goes by its own list. So a gray
  tag, and only a gray one, is looked up (`nf_core::tags::colors`):
  1. **Finder's colour.** macOS writes it when an app sets a tag by name, so
     an empty temporary file gets the tag and tells it. An answer is good for
     a minute.
  2. For a colour tag, **the colour it is named after**, in any language.
  3. For the user's own, the colour **it was added with in NotFinder**
     (`tags.colors` in `prefs.json`), then the one other files still have
     (Spotlight). Both also count more than gray from Finder, which may have
     it from a file in iCloud Drive.

  If nothing tells it, the tag is gray. Changing an item's tags writes the
  right colours, and undo doesn't take the gray for a change made since.
* The tags of a symlink are those of its original, as in macOS.
* A tag list that can't be read is never replaced: the change fails with an
  error.
* A listing asks once per item which attributes it has, and reads only those:
  most items have no tags, and asking for an attribute that isn't there costs
  several times more than the list of names. That one call also answers
  whether the item has a custom icon.
* The tags in use come from Spotlight (`mdfind -attr`), asked in the
  background at launch and again when a menu opens and the answer is older
  than a minute. No file is opened for it, so macOS doesn't ask for access to
  Documents, Downloads and so on.
* The menu waits at most 150 ms for the targets' tags (many items, slow
  network drives). Without them it opens without ✓.
* Servers and phones have no tags; the menu isn't offered there.

### Tests

* Adding, removing, choices and their order, colours told by the label
  (`nf-core/src/tags/mod.rs`); names per language (`tags/names.rs`).
* What is on the file: round trip, label, other Finder info, label only,
  unreadable list, symlinks, what a listing sees (`tags/store.rs`);
  gray from iCloud Drive (`tags/colors.rs`, undo in `ops/tagging.rs`);
  attributes that are long, many or missing (`nf-core/src/xattr.rs`).
* Which dots (`tags/mod.rs`) and their room (`listing/tag_dots.rs`); tags in
  each pass (`nf-core/src/listing.rs`); the column (`listing/columns.rs`);
  sorting in both directions (`nf-core/src/sort.rs`).
* Undo and redo per item, items changed or gone since (`ops/tagging.rs`).
* Spotlight's answer: quoting, accents, emoji, label only
  (`nf-search/src/tags.rs`).
* `tag:`: names, wildcards, colour names, the question for Spotlight
  (`nf-search/src/query/tag.rs`); its answer compared, exclusions over the
  index (`nf-search/src/operators.rs`); the filter (`listing/filter.rs`).
* ✓ and the action behind it, Remove All Tags (`workspace/file_ops_tags.rs`);
  a known name in the dialog (`dialogs/new_tag.rs`).
* The picker's rows, ticks and the change they make
  (`dialogs/tag_picker/model.rs`), its place, also at a cell that grows
  (`dialogs/tag_picker/place.rs`); several tags in one undo step
  (`ops/tagging.rs`).
* The row in both presentations, with and without tags (`nf-core/src/info`);
  a change of tags is no other item, no button in the Trash
  (`preview/info.rs`); ticks show on the edited items only
  (`listing/tag_edit.rs`).

---

## F39 · Alternate row colors

**Priority:** P2

**Baseline.** All rows of the List view had the same background, so it was
hard to follow a long row from the name across to its date and size. Finder
shades every second row. (Asked for in
[#33](https://github.com/PendelinP/NotFinder/issues/33).)

### Behaviour

* **Settings › General › Explorer › Alternate row colors**
  (`listing.alternate_row_colors`, off by default) paints every second row of
  the List view in another colour: folders, search results, Recents and the
  Trash. It applies at once, in every window.
* **By default the colours follow the theme**: plain rows have its
  background, the ones in between a shade of it, **5 % of the text colour**
  over the background. That is about Finder's own step, in light and in dark.
* The first row is plain; the ".." row counts as one. When the list is
  grouped, each section starts over with a plain row below its header.
* Only rows are painted: not section headers, the empty rows between sections
  or the space below the last row.
* **Settings › Customization › List Rows** picks the two colours, each with a
  hex field and swatches (spec 33 §3): **Row color** for the plain rows,
  **Alternate row color** for the others. A colour that isn't picked goes on
  following the theme; the alternate one is then a shade of the picked Row
  color. **Reset** makes both follow the theme again.
* **Light and dark themes each keep their own picked colours.** A pick counts
  for all themes as light or dark as the current one (the rule of F16), so
  "Match macOS appearance" (F24) never puts dark rows behind dark text, and
  the colours are back when the appearance is. Choosing a preset keeps them.
* While the switch is off, the section says so and where to turn it on.

### Details & edge cases

* Selected rows look exactly as without the setting.
* The theme's hover colour gets the same 5 % on shaded rows, also while the
  row is the target of an open right-click menu. Without it the shade would
  swallow the hover: in themes such as Tokyo Night or Forest the two are
  almost the same colour. A picked colour that can't be told from the hover
  colour gets a hover of its own, 8 % of the text colour over it.
* The colour lies behind the row, so hidden files, whose rows are faded, have
  the same one as the others.
* The tint of a drop into the folder also covers rows with a colour of their
  own.
* Rows are painted by their place in the list, so the pattern doesn't move
  while scrolling. When the columns overflow, the colour covers the row's
  full width.

### Settings/persistence

* `theme.json`: `row_colors`, with `plain` and `alternate` for `light` and
  `dark`; `null` follows the theme. A missing or unreadable one follows the
  theme without affecting the others.
* "Reset Customization to Default" clears all four; "Reset General to
  Default" turns the switch off and keeps them.

### Tests

* Which rows alternate: with and without "..", grouped (`listing/rows.rs`).
* In every built-in theme the shade is visible but faint, and the hover shows
  on shaded rows as well as on plain ones and on rows in the hover colour;
  picked colours belong to light or dark themes, each on its own; reading
  stored ones (`nf-theme/src/list_rows.rs`).
* Picking a row colour leaves the theme alone
  (`settings/customization/colors.rs`).
* Off by default, also for a `prefs.json` from before the setting
  (`prefs/listing.rs`).

---

## F40 · Reorder the sidebar's sections

**Priority:** P1

**Baseline.** The sections had a fixed order ("Combined sidebar order"). Own
folders live in Bookmarks, below all of Favorites and Devices. (Asked for in
[#39](https://github.com/PendelinP/NotFinder/issues/39).)

### Behaviour

* **Drag a section by its header, up or down,** to move it. It works like
  dragging a Favorite (F37): a chip with its title follows the pointer, the
  section fades, and a line in the accent colour shows where it would land, in
  the space above the headers. No line means it stays where it is.
* A section moves past another one once the pointer passes that one's middle,
  rows included.
* A press that moves less than 6 px is still a click and folds the section.
  Pressing Bookmarks' **+** never moves it.
* **Esc**, or letting go more than 24 px outside the sections, leaves the
  order alone.
* **Near the top or bottom edge the sidebar scrolls along**, faster the
  closer the pointer gets, as the sections are often taller than the window.
* **Groups** (spec 13) are one section: any group's header moves all of them.
* The **Waterfall folder tree** always stays at the bottom and can't be
  dragged: its height changes with every folder that is opened.
* The order is remembered in `prefs.json` (`sidebar.section_order`: the ids in
  `sidebar/sections.rs`, top to bottom; empty for the default order). Unknown
  ids are ignored; sections it doesn't name come last, in the default order.
* The folder picker (F31) lists its places in the same order.
* "Reset General to Default" restores the default order.

### Details & edge cases

* A section that isn't shown for now (Cloud without a cloud drive, Saved
  Searches without one, Groups or This Mac while they are off) keeps its place
  and comes back there: right below the section it followed.
* The icon rail shows the sections in the same order. It has no headers, so
  they can't be dragged there.
* Folded sections can be dragged too, and stay folded.

### Tests

* Bookmarks above Favorites while other sections are hidden, a section the
  order doesn't name (`sidebar/sections.rs`); the saved order in general
  (`sidebar/order.rs`).
* The line in the space above the headers (`sidebar/reorder.rs`).
* `prefs.json` with and without an order (`prefs/sidebar.rs`).

---

## F41 · Folders with their own view

**Priority:** P1

**Baseline.** View mode and sort belong to the tab and go along into every
folder (specs 11 and 12). Someone who wants photos in Gallery and Downloads by
date has to switch each time. (Asked for in
[#59](https://github.com/PendelinP/NotFinder/issues/59).)

### Behaviour

* **Remember This Folder's View** keeps the view mode, sort key and direction
  that are on screen for the folder shown. From then on the folder opens like
  that, in every tab and pane and after a restart. Only folders the user picks
  have a view of their own; nothing is remembered by itself, unless the
  setting below is on.
* It is in the View menu ("Remember/Forget This Folder's View"), in the menus
  of a pane's empty area and of its path bar, and a rebindable key action
  without a default key. A notice confirms it: Remembering the view of
  “Photos”.
* **The tab keeps its own view** while it shows such a folder, and takes it up
  again in the next folder without one. Its own view is the one it came with:
  what was set up in the folder before "Remember" belongs to the folder. So a
  photo folder's gallery never wanders on to the next folder.
* **Changes are remembered too.** Another view or sort in a folder with its
  own view becomes that folder's view, without asking.
* **Every tab that shows the folder follows** at once: remembering, changing
  and forgetting.
* **Forget This Folder's View** takes the place of "Remember" in such a
  folder. The tab goes back to its own view, and so does every other tab that
  shows the folder. It isn't called "Reset to Default View": the tab's own
  view needn't be List.
* **How to tell:** the current view's button in the toolbar has a small dot in
  the accent colour, and its tooltip says "Gallery view, remembered for this
  folder" (spec 10).
* A folder that opens in Gallery this way focuses its first file, as when
  switching to Gallery (spec 12). So does a new tab with Gallery as the default
  view.

### Every folder, and the default view

Four rows in Settings › General › Explorer (spec 34 §4.1):

* **Remember the view of every folder** (off by default): another view or sort
  in any folder on this Mac becomes that folder's view, without "Remember". It
  is off by default because the view then no longer goes along with the tab:
  whoever wants icons everywhere would have to switch in each folder.
  * A folder without its own view opens in the **default view**, not in the
    tab's. So nothing wanders from folder to folder.
  * Turning it on keeps what is on screen: a folder that an open tab shows
    differently from the default view gets that as its own.
  * Turning it off keeps the views remembered so far. In all other folders the
    tab's own view is back.
  * The menus offer only "Forget This Folder's View", in folders that have
    one; the folder is then in the default view again.
  * Places that can't have their own view (servers, phones, results, Recents,
    the Trash) stay with the tab's.
* **Default view** and **Default sort order** (List, None): how new tabs on a
  folder start, whether every view is remembered or not. The sort order works
  like the Sort By menu: the chosen key again reverses it. Results, Recents and
  the Trash start in List view and with their own order as ever; a folder
  opened from there is in the default view, unless the view was changed there.
* **Remembered views** says how many folders have their own view. **Forget
  All…** forgets them after a confirmation.

### Details & edge cases

* **Subfolders don't inherit** the view; they are shown in the tab's own.
  Columns, their order and Group by Kind stay the same for all folders.
* **Back and Forward** show each folder as it opens now: in its own view, or
  in the tab's.
* **Session:** the tab's own view is saved and restored, not the folder's. On
  restore the folder's own view wins (spec 11).
* **New Tab and Duplicate Tab** on such a folder start in the folder's view;
  the new tab's own is the default view.
* **Flat view** (F22) is a passing look at a folder: view and sort chosen in
  it aren't remembered, the dot is hidden, and turning it off goes back to the
  folder's view.
* **Column view:** the folder of the tab counts, which is the first column.
  Folders opened in further columns don't switch the view.
* **Folders on this Mac only,** mounted drives and network shares included.
  In SFTP and phone tabs, search results, Recents and the Trash the menus
  don't offer it, and the key action says "Only folders on this Mac can have
  their own view".
* **Folders are told apart by the path the tab shows.** The disk is never
  asked. So a symbolic link is a folder of its own; a deleted folder or an
  ejected drive keeps its view until it is back.
* Known limit: a folder that is renamed or moved loses its view, as a bookmark
  does its folder. The entry of the old path stays.

### Settings/persistence

* `folder_views.json`: `folders`, by absolute path, each with `view` and
  `sort` (`key`, `direction`), written the way the session writes them. It is
  saved in the background with every change.
* A missing or broken file means no remembered views. An entry that can't be
  read is skipped, and is gone with the next save.
* More settings can join an entry as optional fields; without one, the setting
  for all folders applies.
* `prefs.json`: `listing.remember_views` and `listing.default_view` (`view`,
  `sort`). A default view this version doesn't know counts as List, None and
  leaves the other settings alone.
* "Reset General to Default" turns the setting off and brings back List, None.
  The remembered views stay; "Forget All…" is for them.

### Shortcuts

* "Remember / forget this folder's view" (`view.folder_view`): no default key
  in either preset; rebindable.

### Tests

* Without remembered views the tab's view goes everywhere; a folder's view
  stays behind, also from one such folder straight to the next; what was set
  up before "Remember" belongs to the folder; tabs on the same folder follow,
  and forgetting brings back the tab's own (`listing/folder_view.rs`).
* With every view remembered: other folders open in the default view, a new
  default view shows at once, and turning it on keeps what is on screen (same
  file).
* The settings' defaults, a round trip and an odd default view
  (`prefs/listing.rs`).
* `folder_views.json`: a round trip, unknown fields, unreadable entries, a
  broken file (`folder_views.rs`).
* The menu entry and its two labels, and where there is none
  (`listing/view_actions.rs`, `workspace/file_ops_menu.rs`).

---

## Cross-feature interactions (summary)

* **Paste pipeline:** F08 (naming beside the original) → F10 (questions for
  taken names, Replace via Trash, single undo) → F09 (select placed items,
  status flash). Search-results tabs refuse pastes (F19); phone and SFTP tabs
  route pastes to upload/download (doc 41).
* **Status bar text** with nothing selected, in priority order: Settings tab →
  search-results tab or Smart Folder (Searching… / N items found, F19, F43) → Recents, the Trash
  and remote tabs (count only, F27, F33) → drive root (F13) → local folder (F12).
* **Selection colours:** F06 (unselected names in normal text) + F15
  (selected-row background and optional text colour) + F16 (blue fallback);
  F24 picks among presets using the same brightness rule as F16. F39 never
  paints selected rows.
* **Sidebar:** F01 tree slots appear on F11 drives, F25 favorites, bookmarks,
  groups, recent folders, cloud, shares; F02 lets the tree grow; F14 and F43 add a section each;
  F34 adds Network below Servers, and its shares mount into Servers; F37
  reorders the rows of Favorites, F40 the sections;
  phones (doc 41) sit in F11's Devices section.
* **Title strip (F20)** shows SFTP and phone URLs (doc 41) and the results
  tab's title (F19).
* **View and sort:** a folder's own view (F41) wins over the tab's; flat view
  (F22) leaves it alone.
* **Navigation from outside the listing** (sidebar, palette, F14, F18) while a
  phone or SFTP tab is active turns that tab into a Mac tab (doc 41).

---

## F42 · What are you used to? (the first start)

**Priority:** P1

**Baseline.** The folder tree, Explorer's shortcuts, the double-click and
Finder's colours are all there, but off, in four different places in Settings.
Newcomers don't find them and take NotFinder for something it isn't. (From the
comments on a [video about NotFinder](https://www.youtube.com/watch?v=aW8aXYxDZtg);
mockups in `docs/mockups/first-start.html`.)

### Behaviour

* **At the very first start** a question lies over the main window: "Welcome to
  NotFinder. What are you used to?", with two cards, **Windows Explorer** and
  **Finder**, and a small picture on each.
* **Picking a card changes the window behind it at once.** Below the cards
  four switches appear, set to match, and each works right away, too:

  | Switch | Windows Explorer | Finder | Setting |
  | :-- | :-- | :-- | :-- |
  | Folder tree in the sidebar | on | off | General › Sidebar › Explorer folder tree |
  | Windows shortcuts | on | off | The preset on the Keybinds page |
  | Double-click to open folders | on | on | General › Explorer |
  | Finder's colors | off | on | Finder Light and Finder Dark, matching macOS (F24) |

* **Start** keeps it. A notice says where to change it later, and which key
  shows all shortcuts.
* **Skip** and Esc go back to how it was before the first card was picked. So
  whoever skips has the defaults: no tree, macOS shortcuts, a single click opens
  folders, NotFinder's own colours.
* **Keys:** ← picks Windows Explorer, → Finder, ↩ is Start, Esc is Skip.
* **Asking again:** Settings › General › Explorer › **Set up like Explorer or
  Finder** has a button, **Choose…**. It asks the same in the front main window,
  without the welcome; the buttons are "Done" and "Cancel", and no notice
  follows.

### Details & edge cases

* **Only once, and never after an update.** It is asked by itself when none of
  `session.json`, `prefs.json`, `theme.json` and `keymap.json` exists. Everyone
  who used an earlier version has at least the session. Whoever quits while it is
  open isn't asked again; the button in Settings remains.
* **A click beside it doesn't close it**, unlike other dialogs, and doesn't
  reach what is behind it. After a stray click it would be gone for good.
* **The backdrop is as light as the palette's**, so that the changes behind it
  can be seen.
* **One at a time.** "Choose…" while it is open brings its window to the front.
* **Another overlay in its place** (such as the shortcut reference from the
  menu) or closing the window counts as Skip.
* **Own colours stay.** "Finder's colors" off leaves the colours as they were.
  Only if those were Finder's, the default themes come (00-decisions #9). Menu
  style, sidebar colour, icons and own shortcuts are never touched.
* **macOS changes between light and dark** while it is open: the colours follow,
  also after Skip.
* **A low window:** the cards and switches scroll, the buttons stay in view.
* Turning the folder tree off scrolls the sidebar back to the top: the row in
  This Mac that it had scrolled to is gone.

### Settings/persistence

* No setting of its own. What was picked is saved with Start, in `prefs.json`,
  `keymap.json` and `theme.json`; while trying out, nothing is.

### Tests

* What each card sets, in light and dark mode; that each switch changes only its
  own setting; own colours stay, and Finder's give way to the defaults
  (`setup.rs`).
* It is only asked while none of the four files exists (same file).

---

## F43 · Finder's Smart Folders

**Priority:** P1

**Origin:** [issue #110](https://github.com/PendelinP/NotFinder/issues/110)
(mockups in `docs/mockups/smart-folders.html`).

**Baseline.** Finder saves a search as a Smart Folder, a `.savedSearch` file,
usually in `~/Library/Saved Searches`. NotFinder showed such a file as any
other and handed it to Finder.

### Behaviour

* A **Smart Folders** sidebar section appears once Finder saved one, after Saved
  Searches (F14) and before Cloud. Rows are sorted by name, as in Finder, and
  have the icon macOS gives the file. The tooltip is the name.
* **At most six rows**, then **Show All N**. It shows them all, with **Show
  Fewer** below; the choice is remembered.
* **Clicking a row** shows what the Smart Folder finds in the active tab, like
  any sidebar navigation. The row is highlighted while the tab shows it; clicking
  it again searches again.
* **The results** look like a results tab (F19): Name, Found in, Date Modified,
  Size, but the **newest first**. At most 2,000 items (00-decisions #10), those
  changed last; the status bar says "6 items found", or "First 2,000 items found".
* **Path bar:** the name and, dimmed, where it looks: "Tax receipts · Smart
  Folder, searches Documents and Downloads" ("this Mac", "your home folder",
  "Documents and 2 more folders"). At the right **Edit in Finder…**, called
  Edit… below 640 px; a narrow pane has it only in the empty-area menu.
* **Edit in Finder…** opens the Smart Folder in Finder, and a notice says how to
  go on there: Show Search Criteria in the ⋯ menu. `search.edit` (F14) does the
  same. NotFinder never changes, renames or deletes the file, and doesn't turn it
  into a search of its own: Finder's criteria have no equal among the operators.
* **Right-click** on a row: **Open in New Tab**, separator, **Edit in Finder…**,
  **Reveal in Finder**.
* **A `.savedSearch` file anywhere else** opens the same way: double-click, Open
  in the menu, ↩ in the palette, a bookmark. Open With › Finder still opens it in
  Finder. Its kind is "Smart Folder".

### How it searches

* The file has the search as a raw Spotlight query (`RawQueryDict` › `RawQuery`;
  older files `RawQuery`). `mdfind` runs it as it is, so NotFinder finds what
  Spotlight finds, and nothing Spotlight doesn't know.
* **Where it looks** is in `SearchCriteria` › `FXScopeArrayOfPaths`, which Finder
  goes by. `RawQueryDict` › `SearchScopes` counts only if that is missing.
* **`-literal` is needed.** Without it `mdfind` reads the query as if it was
  typed, and dates such as `InRange(…)` find nothing, without an error.
* `mdfind` doesn't know `UserFilesOnly` and `FinderFilesOnly`. The first one adds
  `kMDItemSupportFileType != "MDSystemFile"`, Spotlight's own mark for the files
  of macOS; the second leaves out hidden files and the insides of packages. Both
  count as on when the file doesn't say.
* **When it searches:** when the tab opens or comes back to the front, on
  Refresh, and when the Smart Folder's file changes. Not every few seconds like
  Recents: it may search the whole Mac.
* **Spotlight can hang**, for every app on the Mac and for minutes. So the tab
  waits 20 seconds and then says so, and doesn't try again by itself. `mdfind` is
  never stopped halfway through its answer.
* A Smart Folder without criteria (the query is `true`) finds nothing, without
  asking Spotlight: every file on the Mac is no help.

### Details & edge cases

* What can go wrong, each with the buttons that help:

  | | Says | Buttons |
  | :-- | :-- | :-- |
  | Spotlight refuses the query, or the file has none | Can't Run This Smart Folder | Edit in Finder…, Try Again |
  | The file may not be read | No Permission | Reveal in Finder, Try Again |
  | macOS keeps NotFinder out | as for a folder (00-decisions #14) | Open Privacy Settings, Try Again |
  | The file is gone | Smart Folder Not Found | Try Again |
  | No answer in time | Spotlight Doesn't Answer | Try Again |
  | Nothing found, and the startup disk isn't indexed | Spotlight Is Turned Off | Open Spotlight Settings, Try Again |
  | Nothing found, and one of its places is on a drive that isn't indexed | “Photo Drive” Isn't Indexed | Open Find Files (in that place), Open Spotlight Settings |

* Spotlight answers for a drive it doesn't index as if it was empty, so
  `mdutil -s` is asked when nothing was found. If it found something elsewhere,
  the drive isn't mentioned.
* A place that no longer exists, or is on a drive that isn't connected, finds
  nothing.
* New, renamed and deleted Smart Folders show within two seconds, also when
  `~/Library/Saved Searches` didn't exist before.
* The results aren't a folder: pasting and new items are refused (F19).
* Tabs of a Smart Folder aren't restored at the next start, like results tabs.

### Settings/persistence

* `prefs.json`, `sidebar.all_smart_folders`: all are shown (default off).

### Tests

* Reading files of today's and of older versions of Finder, broken ones, and
  ones without criteria; the arguments for `mdfind`.
* The newest are kept; hidden files and the insides of packages go.
* A command that doesn't end isn't waited for; an error isn't an empty answer.
* Order and number of the rows; what the path bar says; which files open as a
  Smart Folder; which buttons an error has.
