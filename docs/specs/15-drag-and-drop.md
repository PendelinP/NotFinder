# 15 — Drag and drop

How files, tabs and bookmarks are dragged inside NotFinder, out to other apps
and in from other apps.

Related specs: tabs and panes (11, tab drags and split creation), listing
views (12), sidebar (13, bookmark reordering), file operations (moves, undo,
conflict rules), remote (uploads).

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## Dragging files out of the listing [core]

### Behaviour
- A file drag starts from:
  - the **Name cell** of a List-view row (pressing the Kind / Date / Size part
    of a row starts a marquee instead, spec 12), or
  - any **Icon-view cell**.
- The press becomes a drag once the pointer has moved **6 px** or more on
  either axis; below that it is an ordinary click.
- What is dragged: the **whole selection** if the pressed item is selected,
  otherwise **only the pressed item** (the selection is not changed).
- Every file drag, even one that ends inside NotFinder, is a **native macOS
  drag session** (NSDraggingSession) carrying the items as file URLs, so it can
  be dropped into Finder, Mail, Messages, editors, chat apps, the Desktop, or
  back into NotFinder.
- Drag image: each item's real Finder icon at 48 × 48 px under the pointer,
  successive items offset by 6 px down-right so a multi-item drag reads as a
  stack.
- To other apps NotFinder offers **copy only**: dropping into Finder or any
  other app copies (or attaches); NotFinder never deletes the originals as a
  result of a drag out.

### Details & edge cases
- A row whose name is being edited (inline rename) can't be dragged.
- Starting a drag cancels any marquee that the same press might have begun.
- The ".." row is not draggable.
- Column view and the Gallery filmstrip don't start file drags in the baseline.
  *Recommended [important]:* allow dragging from both.
- Remote (SFTP) items are not draggable out as files in the baseline.
- When the native drag session ends, NotFinder must not be left with a stuck
  hover, pressed state or marquee (the session swallows the mouse-up; make sure
  the app's own pointer state is reset).

---

## Drop targets inside NotFinder [core]

### Behaviour
Files dragged from NotFinder itself or from another app can be dropped on:

| Where | Destination |
|---|---|
| A **folder row's Name cell** (List view) | that folder |
| A **folder cell** (Icon view) | that folder |
| The **".." row** (List view) | the parent folder |
| Anywhere else in a List or Icon view pane body (empty space, file rows, Kind/Date/Size cells) | the pane's current folder |
| A **folder in the sidebar** (see "The sidebar" below) | that folder |
| The **Drop Stack** in the sidebar (spec 43) | none: the files are added to the stack and stay where they are |

- Dropping on a file row's name never targets the file; it falls through to
  the pane's folder.
- In a **remote** pane, the dropped local files are **uploaded** into the
  destination (remote spec).

### Details & edge cases
- Not drop targets in the baseline: Column view, Gallery view, tab chips, the
  breadcrumb, the status bar.
  *Recommended [nice]:* breadcrumb segments as drop targets, and dropping on a
  tab chip to move into that tab's folder.
- The drop target is computed from the pointer position on every drag movement
  (one source of truth for the whole window), so the highlight cannot flicker
  between the source pane and the destination pane.
- While a drag NotFinder started is running, only the drag itself reports where
  the pointer is. (GPUI repeats the last mouse move while a button is down.
  These repeats must stop when the drag begins, or they put the highlight back
  to where the drag started, again and again.)
- The horizontal hit test of a pane uses the visible viewport, not the full
  (possibly wider) column width, so a scrolled-sideways list never captures
  drops meant for the neighbouring pane.

---

## The sidebar [important]

Asked for in [#91](https://github.com/PendelinP/NotFinder/issues/91).

### Behaviour
- **Every folder in the sidebar takes files:** Favorites, drives, bookmarks,
  members of groups, recent folders, cloud drives, This Mac, mounted shares and
  the Waterfall tree, with the folders listed below them (spec 40 F01). It works
  with the Explorer folder tree on or off, and in the icon rail.
- A drop does the same as one on a folder in the file list, badge included
  ("What a drop does"). The active pane stays where it is.
- The row under the pointer gets an accent tint (20 % opacity), like the Trash,
  which puts the files in the Trash (spec 40 F33). No tooltips meanwhile.
- **Resting on a closed folder of a tree opens it**, with the cascade (spec 13),
  so a drop can go deeper. It takes as long as "Spring-loading" is set to in
  macOS (System Settings › Accessibility › Pointer Control, 0.5 s by default);
  if that is off, folders stay closed.
- Folders opened this way **stay open** afterwards, as in Windows Explorer.
- **Near the top or bottom edge the sidebar scrolls along**, as for a section
  that is dragged (spec 40 F40).

### Details & edge cases
- A drop on a **bookmark** goes into its folder; it doesn't pin the files.
- Not drop targets: files and packages (an app among the bookmarks), missing
  bookmarks, Disk Usage, Recents, saved searches, section headers, and for now
  phones, SFTP servers and computers in Network.
- Items dragged out of a phone or SFTP tab are an in-app drag; the sidebar
  doesn't take them yet.
- An opened folder doesn't close when the files rest on it.
- Moving to another row, or off the rows, starts the wait anew.
- Whether the files are on the folder's volume is looked up in the background:
  a server that doesn't answer never freezes the drag. Until then the badge is
  the plain arrow.
- What is hit comes from the same hit test as the highlight and the drop, so
  rows that are scrolled away or still folding don't react.

### Tests
- Coming to a row, resting on it, leaving it and coming back; a folder doesn't
  go into itself (`sidebar/tree/files.rs`).
- The badge for keys and volumes (`nf-macos/src/drag.rs`), the delay of
  "Spring-loading" (`nf-macos/src/finder.rs`), packages among the bookmarks
  (`sidebar/store/mod.rs`).
- By hand: `NF_SMOKE_KEYS` with `file-enter:`, `file-move:` and `file-drop:`
  (docs/ARCHITECTURE.md) logs which sidebar folder is lit up.

---

## What a drop does [core]

### Behaviour
Per 00-decisions #2, a drop onto a local folder follows the platform
convention:
- source and destination on the **same volume** → **move**;
- on **different volumes** → **copy**;
- **⌥** held at the moment of the drop → always copy; **⌘** held → always move;
- the drag shows the standard macOS cursor badge (+ while it will copy, the
  plain arrow otherwise), and it updates as modifiers are pressed or released
  during the drag.

(The simpler baseline, "every drop moves, no modifiers", is not acceptable
here.)

- Nothing is ever overwritten. An item is left out when:
  - it is already directly in the destination folder (a no-op move; for a
    copy see the file-operations spec, which names copies "name copy"),
  - a folder would be moved or copied into itself or one of its own
    subfolders,
  - the destination is not an existing folder.
- Name conflicts in the destination go through the **Replace / Keep Both /
  Skip** dialog (spec 40 F10, file-operations spec); per 00-decisions #4 every
  skipped or failed item is reported, never dropped silently.
- If nothing is left to do, nothing happens.
- Otherwise the transfer runs as a background job ("Moving N items to
  <folder>" / "Copying N items to <folder>", shown in the progress panel after
  500 ms, spec 14), all panes re-list when it finishes, and it can be undone
  with ⌘Z.

### Details & edge cases
- Drops onto a remote pane upload (copy) instead, and show the +.
- The + shows only over a place that would copy. Where a drop does nothing or is
  refused with a notice (the space around search results, the toolbar), the
  arrow stays plain, and the drop still arrives, so the notice can appear.
- What the window answers macOS is always something the drag's source allows:
  while ⌘ is held that is only the "generic" operation, not "move", and macOS
  doesn't deliver a drop after any other answer. An app that lets its files only
  be copied always gets the +.
- A drop whose items come from several volumes decides per item (same volume
  as the destination → move, else copy) unless a modifier forces one mode.
- **From the Drop Stack:** a group or a file dragged out of it follows the same
  targets, modifiers and badges. What arrives leaves the stack (spec 43). Over a
  remote pane there is no +, because the stack isn't delivered there.

---

## Modifier keys [important]

### Behaviour
- Drops inside NotFinder: **⌥** forces copy, **⌘** forces move (see above);
  without modifiers the volume rule decides.
- Dragging out to other apps always offers **copy** only; NotFinder never
  deletes originals because of a drag out.
- *Optional [nice]:* ⌥⌘ at drop makes aliases, like Finder.

---

## Drop highlighting [important]

### Behaviour
- While files are dragged over a pane:
  - over a **folder target** (folder row Name cell or ".." row in List view):
    that row's Name cell gets the selection background;
  - over a **folder cell** in Icon view: the cell gets the selection
    background;
  - anywhere else in a List/Icon pane: the whole pane body gets an accent tint
    (about 13 % opacity), meaning "drop into this folder".
- Highlights appear only while a file drag is in progress and disappear when it
  ends (drop, cancel, or leaving the window). They go right when the pointer
  leaves the window, not with the next thing that redraws it.
- Over the Drop Stack: its section gets the accent tint and says "Add 3 items";
  in the icon rail its button does.
- File-drop highlights are never shown while a **tab** is being dragged.

---

## Drops from other apps [core]

### Behaviour
- Files and folders dragged from Finder or any other app onto a NotFinder pane
  follow the same targets and rules as internal drops (same volume moves,
  another volume copies, ⌥ / ⌘ override).
- Items dropped on the **Dock icon** (or opened with NotFinder) are not moved:
  they open as tabs (spec 11, "Opening folders from outside").

### Details & edge cases
- **Files that don't exist yet:** some apps only promise a file and write it
  once it is dropped, such as Mail for a message or Photos for a picture.
  They follow the same targets, but are always **copied**, as the badge says.
  The app writes them into a temporary folder first, with its own entry in
  the activity list, and from there they go to the folder like any copy: a
  taken name is asked about, and ⌘Z takes them back. What the app can't
  deliver is named in a notice.
- **Web addresses** ([#167](https://github.com/PendelinP/NotFinder/issues/167)):
  a link, a tab, a bookmark or the page's address dragged from a browser
  becomes a `.webloc` file, as in Finder, which opens the page again. It takes
  the same way as a promised file, but NotFinder writes it itself, also when
  the browser promises one (Safari does for its address bar, and then fails to
  write it).
  - Its name is the title of the page, with "-" for "/" and ":", without dots
    in front, and cut after 200 bytes. Without a title it is the server
    ("example.com").
  - Only `http` and `https`. Others, such as `mailto:`, are ignored.
  - A picture dragged from a page also brings an address; what arrives is the
    picture.
- Such files can only be dropped into a folder on this Mac. The Trash, the
  Drop Stack, servers and phones say so and take nothing.
- Other drags (text, images without a file) are ignored, and the pointer
  shows that nothing happens there.

---

## Spring-loaded folders [nice]

### Behaviour (baseline)
- In the sidebar's trees, resting on a closed folder opens it (see "The
  sidebar").
- Elsewhere none: hovering a folder during a drag does not open it.

### Recommended [nice]
- Hovering a folder row/cell, a tab chip, or a breadcrumb segment during a file
  drag opens it (spring-loading), so a drop can go deeper; moving away does not
  go back automatically. Use the delay and the setting the sidebar uses.

---

## Dragging tabs [important]

### Behaviour
- Tab chips are dragged with an in-app drag (not a native file drag); a
  floating chip with the tab title (surface background, accent border, shadow)
  follows the pointer.
- Targets: another chip (insert at its position, accent tint), empty tab-strip
  space (append, hover tint), the split zone on the right 32 % of the canvas
  (create the right pane, or append to it if already split). Full rules in
  spec 11.
- While a tab drag is in progress, file-drop highlights and file drop targets
  are inactive.

---

## Reordering bookmarks and Favorites [nice]

### Behaviour
- A row of Bookmarks or Favorites in the sidebar can be dragged up or down
  within its section; a floating chip with its name follows the pointer and a
  2 px line in the accent colour shows where it lands. Details in spec 40 F37;
  Bookmarks also in spec 13.
- A whole section is dragged by its header in the same way (spec 40 F40).
