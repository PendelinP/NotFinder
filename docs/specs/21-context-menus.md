# 21 · Context menus

Every right-click menu in NotFinder: on items and on the empty area of the file
list (local and SFTP tabs), on sidebar rows, on tabs and on the path bar; how
they look, behave and are navigated. The actions themselves are specified in
the referenced specs; this file defines *which* entries appear, *when*, in what
*order*, and what they target.

---

## General menu behaviour (file-area menu) [core]

**Behaviour**
- Right-clicking in a pane makes that pane active and cancels any inline
  rename in progress, then opens the menu at the pointer. The rename field has
  a menu of its own (spec 20 "Inline rename").
- **Targets.** Right-clicking an item that is part of a multi-selection acts
  on the whole selection (sorted by path). Right-clicking an item outside the
  selection acts on just that item; the selection itself is not changed, but
  the clicked row keeps a highlighted "menu target" look while the menu is
  open. Right-clicking empty space opens the background menu for the pane's
  folder.
- The whole menu tree is built once when it opens (including the pasteboard
  count, cloud state, matching scripts, Open With apps), so it doesn't change
  while open.
- **Modal**: while open, every key goes to the menu; global shortcuts don't
  fire. Any left or right click outside the menu closes it. Choosing an entry
  closes the menu and runs the action.
- **Keyboard navigation**: ↓/↑ move the highlight, wrapping around and
  skipping separators and disabled rows (from nothing highlighted, ↓ starts at
  the top and ↑ at the bottom); moving in the root closes an open submenu.
  → on a submenu parent opens it and highlights its first entry; ← closes the
  submenu; Return runs the highlighted entry, or opens the submenu when on a
  submenu parent; Escape closes the menu.
- **Mouse**: hovering a row highlights it. Hovering a submenu parent opens its
  flyout immediately. If a flyout is already open and the pointer crosses a
  different row (typically while travelling diagonally towards the flyout),
  the highlight moves at once but the flyout only switches if the pointer is
  still there after a short grace period (about 260 ms); reaching the flyout
  cancels the switch. Clicking a submenu parent just opens it.
- **Layout**: fixed row height (about 26 px; separators about 9 px), minimum
  width about 210 px. The root panel is placed at the click point and clamped
  inside the window with an 8 px margin, based on its own size only. A flyout
  opens beside its parent row, aligned to it and slid up just enough to fit in
  the window; it opens to the left instead when there isn't room on the right.
  Opening or closing a flyout must never move the root panel (otherwise the
  pointer can lose its row near the window bottom and the menu oscillates).
- **Row kinds**: normal entries; entries with a right-aligned fainter hint (spec 33 §4; only
  for *fixed* keys such as ↩ for Rename, the Quick Look key, ⌫ for Trash, never
  for rebindable shortcuts); entries with a leading colour dot (tags); entries
  with a leading ✓ (already a member of a group); destructive entries drawn
  in red (Move to Trash, Delete from Server); submenu parents with a trailing
  "›"; disabled explanatory rows in dim text ("No applications"); separators.
- Separators are only inserted between non-empty groups: never at the top,
  never two in a row.
- Every entry that targets several items says so in its label ("Copy 3
  Items", "Move 3 Items to Trash").

---

## Item menu on a local tab [core]

Order and conditions (n = number of targets; "single" means n = 1).
Groups are separated by separators. Items in the Trash have a shorter menu
(spec 40 F33).

**Group 1 – open / look**
- **Open** (single) / **Open N Items** — spec 22.
- **Open in New Tab** (single folder) — opens the folder in a new tab at the
  end of the active pane. For a single file listed away from its folder
  (search results, Recents, flat view) it reads **Open Enclosing Folder in New
  Tab** and selects the file there. Absent otherwise.
- **Open in New Window** (single folder) — spec 10.
- **Open With ›** (single only) — apps that can open the item, alphabetical;
  "No applications" when none (spec 22).
- **Quick Look** / **Quick Look N Items** — the system Quick Look panel for the
  targets; hint shows the fixed Quick Look key (spec 22).

**Compare 2 Folders** — a group of its own, exactly two folders (spec 44).

**Group 2 – cloud, type-specific, scripts**
- Cloud entries (single target inside a cloud store, and only when the cloud
  helper is installed; spec 23):
  - **Sync Now** — folders only.
  - **Download Now** (file) / **Download Contents** (folder) — only if the file
    is online-only or the folder contains at least one online-only file.
  - **Free Up Space** (file) / **Free Up Space in Folder** (folder) — iCloud
    Drive only, and only if there is at least one downloaded file.
- **Extract Here** — single target that is a supported archive (spec 20).
- **Show Package Contents** — single target that is an app bundle; browses
  inside it in the same pane.
- **User scripts** — when Script Actions are enabled (spec 26): every script
  whose type filter matches the *right-clicked* item, alphabetically, at most
  12; each receives all targets.

**Group 3 – clipboard**
- **Copy** / **Copy N Items** — files to the pasteboard (spec 20).
- **Add to Drop Stack** / **Add N Items to Drop Stack** — collects the targets
  for a later delivery (spec 43); hint shows the current shortcut (⌘S).
- **Copy Path** / **Copy Paths** — newline-separated absolute paths as text.
- **Paste 1 Item Into Folder** / **Paste N Items Into Folder** — single folder
  target and the pasteboard holds files; pastes into that folder (spec 20).

**Group 4 – file operations**
- **Rename** (single; hint ↩ unless "Return opens items" is on).
- **Duplicate** / **Duplicate N Items**.
- **Make Alias** (single).
- **Make Symlink** / **Make N Symlinks** — or **Make Symlink in Other Pane** /
  **Make N Symlinks in Other Pane** when split view shows another local folder
  in the other pane.
- **Compress** / **Compress N Items**.
- **Share…** — the native macOS share popover (AirDrop, Mail, Messages,
  Notes, …) anchored where the menu was opened.
- **Get Info** (single; spec 29) — or, when n > 1, **Rename N Items…** (batch
  rename, spec 20).
- In split view, when the other pane shows a local folder:
  **Copy to “<folder name>”** and **Move to “<folder name>”** (spec 20), or
  **Copy to Other Pane** and **Move to Other Pane** when both folders have the
  same name and while they are compared (spec 44; then without the move).
- Single target only:
  - **Reveal in Finder** (spec 22).
  - **Add to Bookmarks** / **Remove Bookmark** depending on whether the item is
    already bookmarked (files and folders can be bookmarked).
  - **Add to Group ›** — only when sidebar groups are enabled and at least one
    group exists: one row per group, with ✓ where the item is already a
    member; choosing a group adds the item (choosing a checked one does
    nothing).

**Group 5 – tags and actions**
- **Tags ›** — the seven colour tags under the names Finder uses, the user's
  own tags, then New Tag… and Remove All Tags, each tag with its colour dot.
  Applies to all targets; ✓ on a tag all of them have, and choosing it takes
  it off. An item can have several tags. The rules are in spec 40 F38. The
  pane refreshes afterwards.
- **Quick Actions ›** (single) — image/PDF tools (spec 26), or "No quick
  actions".
- **Services ›** (single) — Set Desktop Picture (images) and "Open in
  <Terminal app>" entries (spec 26), or "No services".

**Group 6 – destructive**
- **Move to Trash** / **Move N Items to Trash** — red, hint ⌫; acts
  immediately and is undoable, or asks first when "Ask before moving to
  Trash" is on (spec 20).

**Group 7 – always last**
- **New Folder** and **New File** in the pane's current folder (spec 20). They
  appear at the bottom of every local menu, item or background.

---

## Background menu on a local tab [core]

- **Paste 1 Item** / **Paste N Items** — only when the pasteboard holds files;
  pastes into the pane's folder (same semantics as ⌘V, spec 20).
- **Sync Now with <Provider>** — only when the pane's folder is inside a cloud
  store and the cloud helper is installed (spec 23).
- **New Folder**, **New File**.
- separator
- **Remember This Folder's View**, or **Forget This Folder's View** when it has
  its own (spec 40 F41), below the entries of the filter and flat view (F14,
  F22). With "Remember the view of every folder" on there is only "Forget".

---

## Menus on an SFTP tab [important]

Only actions that work over the network are offered (spec 24).

**Item menu**
- **Open** (folder) / **Open (Download)** (file: downloads to ~/Downloads and
  opens it).
- **Download to Downloads** (files only; downloads without opening).
- separator
- **Rename** (hint ↩ as above).
- **Copy Path** (the remote path as text).
- separator
- **Delete from Server** — red; asks for confirmation; permanent.
- separator
- **New Folder**, **New File** (created on the server).

The SFTP item menu acts on the right-clicked item only.

**Background menu**: **New Folder**, **New File**.

---

## Sidebar menus [important]

Small menus anchored at the pointer (snapped inside the window, min width
about 180 px). Any click outside closes them. They use the same menu
appearance settings as the file-area menu. When a target has no actions, a
single disabled "No actions" row is shown.

- **Bookmark row**: **Open in New Tab**, **Open in New Window** and a
  separator (folders only),
  **Move Up** (unless first), **Move Down** (unless last), a separator (when
  there is more than one bookmark), **Rename Bookmark…** (spec 13), **Remove
  Bookmark**.
- **Group header** (groups enabled): **New Group**, separator, **Delete
  Group**.
- **Group member row**: **Open in New Tab**, **Open in New Window** and a
  separator (folders only),
  **Remove from Group**.
- **Empty sidebar space** (only when groups are enabled): **New Group**.
- **Mounted volume / network share row**: **Open**, **Open in New Tab**,
  **Open in New Window**,
  **Show Disk Usage**, **Find Duplicates**, separator, **Eject** (not on the
  startup disk) (spec 25).
- **Saved SFTP server row**: **Connect**, **Edit…** (opens the Connect to
  Server dialog pre-filled), **Remove** (also deletes its Keychain password)
  (spec 24).
- **Computer row in Network** (spec 40 F34): **Open**, **Connect As…**
  (computers that share files), **Open over SFTP** (computers that share
  files and offer SSH), separator, **Copy Address**, **Add to Servers**
  (SSH computers that aren't saved yet).
- **Favorites row** (including Recents and Disk Usage): **Open**, **Open in
  New Tab**, **Open in New Window**, separator, **Remove from Favorites** (spec 40 F25, F27, F28).
  The Trash row adds **Empty Trash…** (F33).
- **Group or file on the Drop Stack** (spec 43): **Move to “<folder>”** and
  **Copy to “<folder>”** (the active pane's folder; left out when it has none),
  separator, **Open “<folder>” in New Tab** (where the files are, when they share
  a folder), separator, **Remove from Drop Stack**.
- **Saved search row** (spec 40 F14): **Open in New Tab**, separator,
  **Edit Saved Search…**, **Rename Saved Search…**, **Remove Saved Search**.
- **Smart Folder row** (spec 40 F43): **Open in New Tab**, separator,
  **Edit in Finder…**, **Reveal in Finder**. The empty-area menu of its tab has
  **Edit in Finder…**, too.
- Recent Folders and Cloud rows have no menu of their own.

---

## Tab menu [important]

Right-click on a tab chip:
- **New Tab** (in that pane)
- **Duplicate Tab** — a new tab inserted right after this one, showing the same
  folder (with a fresh history), which becomes the active tab; works for SFTP
  tabs too (same server and folder)
- separator
- **Close Tab** — closing a pane's last tab removes that pane (the split
  collapses); the last tab of the only pane closes the window (spec 11)
- **Close Other Tabs** (only when the pane has more than one tab) — keeps the
  clicked tab; ⌥⌘W and the File menu keep the active one (spec 11)

---

## Path bar menu [important]

Right-click on a pane's path/navigation bar:
- **New Tab**
- **Copy Path** — the pane's current folder as text (the remote path on SFTP
  tabs).
- **Reveal in Finder** — opens the current folder in a Finder window (local
  tabs only).
- separator
- **Remember This Folder's View** / **Forget This Folder's View** — as in the
  background menu (local tabs only).

---

## Menu appearance [nice]

**Behaviour**
- Settings › Customization › Menu controls the look of all right-click menus
  (file area, sidebar, tabs, path bar) and should also apply to toolbar
  dropdowns:
  - **Menu color** (background) — swatches from the theme or a hex value.
  - **Letter color** (text) — swatches or hex.
  - **Opacity** of the background, 0–100 % in steps of 10.
  - **Text size**, 9–24 px in steps of 1.
- A live preview shows a small sample menu (Open, Rename, Add to Bookmarks,
  separator, Move to Trash).
- Until the user picks explicit menu colours, background and text follow the
  active theme (so switching to a light theme lightens menus too). Opacity and
  size are always user-controlled. Picking a colour switches the menu to
  "custom colours".
- "Reset Customization to Default" (with theme, app icon and icon pack) also
  resets the menu style.

**Settings/persistence**
- Persisted in its own JSON file in the app's support folder. Defaults: colours
  follow the theme (surface and text colours), opacity 100 %, text size 14 px,
  custom = off.
