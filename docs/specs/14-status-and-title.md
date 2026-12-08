# 14 — Title area, status bar, notices and progress

Everything NotFinder uses to tell the user where they are and what is going
on: the path bar (back/forward, breadcrumb, path editor), the status bar, the
banners, the rename error pill and the job progress panel.

Related specs: window layout (10, placement and toolbar), tabs and panes (11,
tab titles and history), listing views (12).

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## Window and tab titles [core]

### Behaviour
- The window shows no OS title text (custom titlebar strip, spec 10). Spec 40
  F20 puts the active tab's full path into that strip.
- Each tab chip shows the tab's folder name; the disk root shows as
  "Macintosh HD"; a remote tab at its root shows the server name; a Settings
  tab shows "⚙ Settings" (spec 11).

---

## Path bar [core]

### Behaviour
- Each pane has a path bar directly under its tab strip: 8 px horizontal and
  4 px vertical padding, 4 px gaps, hairline border below. Contents, left to
  right:
  1. **Back** (‹) and **Forward** (›) arrows, 22 × 22 px, rounded. Enabled:
     primary text, hover background, clickable. Disabled (nothing in that
     direction of the tab's history): dim and inert.
     Then **Up** (↑), the same size: goes to the enclosing folder and selects
     the folder you came from, like "Enclosing folder" (⌘↑, ⌥↑ in the Windows
     preset). Its tooltip names the target ("Up to “Documents”"). Disabled at
     the top of a disk, a server or a phone, and in search results and
     Settings.
  2. The **breadcrumb**, or the **path editor** while editing (both fill the
     available width and shrink first when the pane is narrow).
  3. The pane toolbar (spec 10).
- **Right-click** anywhere on the path bar opens a small menu: New Tab, Copy
  Path (copies the pane's current folder as plain text), and, for local
  folders, Reveal in Finder (shows the folder in Finder).

### Shortcuts
- ⌘[ / ⌘] back/forward (rebindable).

---

## Breadcrumb [core]

### Behaviour
- One clickable segment per path component, separated by a dim "/" (2 px
  padding each side). The first segment is the disk root, labelled
  "Macintosh HD" (for remote tabs: the server name).
- Segments are 20 px tall, 4 px horizontal padding, rounded; hover shows the
  hover background and primary text.
- **Forward tail:** NotFinder remembers the deepest folder reached along the
  current path. After moving up to an ancestor (via the breadcrumb, ⌘↑, "..",
  back), the breadcrumb keeps showing the deeper segments after the current
  folder in **dim** text; they stay clickable to jump back down. Segments up to
  and including the current folder are in primary text. Navigating anywhere
  that is not an ancestor of the deepest folder resets the tail.
- **Click** a segment other than the current folder: navigates the pane there
  (history entry).
- **Click the current folder's segment** (local tabs): opens the command
  palette targeted at that folder, already showing its action list (copy path,
  reveal in Finder, open in new tab, …; palette spec). Tooltip: "Actions for
  this folder…". On remote tabs clicking this segment does nothing in the baseline
  (*recommended [nice]:* refresh the remote listing).
- **Click the empty space** to the right of the last segment: switches to the
  path editor. The cursor is a text cursor there.

### Details & edge cases
- A long path scrolls horizontally inside the breadcrumb (trackpad, or a mouse
  wheel, which scrolls sideways here) and is clipped so it never paints over
  the toolbar or the neighbouring pane.
- Whenever the shown path or the current folder changes, the breadcrumb scrolls
  so the current folder's segment is in view.

---

## Path editor ("Go to folder") [core]

### Behaviour
- Opened by clicking the empty part of the breadcrumb or with ⇧⌘G. The path
  bar shows a text field (22 px tall, surface background, 1 px accent border,
  rounded, 8 px padding) holding the current folder's full absolute path, caret
  at the end, nothing selected.
- **Return:** expands a leading `~` / `~/` to the home folder; if the result is
  an existing folder, navigates there. Either way the editor closes (an invalid
  path just closes it in the baseline — *recommended [nice]:* keep the editor open
  and flash the border red instead).
- **Esc:** closes without navigating.
- Editing: ← / → by character, ⌥← / ⌥→ by word, ⌘← / ⌘→ to start/end, ⇧
  extends a selection, ⌘A selects all, ⌘C copies the selection (or the whole
  path when nothing is selected), ⌘V pastes (trimmed), ⌫ deletes. macOS text
  input (dead keys, IMEs) works. Selected text has an accent highlight; a
  static caret otherwise.
- A long path scrolls inside the field to keep the caret visible.
- Navigating the pane by any other means closes the editor.

### Shortcuts
- ⇧⌘G (rebindable).

---

## Status bar [core]

### Behaviour
- A **24 px** bar across the full window width, under the panes and sidebar
  (above the terminal bar when that is on). App background, hairline border on
  top, 12 px horizontal padding, 12 px gaps, small (12 px) dim text.
- **Left:** "F1 · Shortcuts" — clickable (primary colour on hover), opens the
  keyboard shortcut reference.
- **Right:**
  1. **Cut indicator** (only while files have been cut with ⌘X and not yet
     pasted): a rounded pill with an accent tint (about 20 %) and primary
     text, "✂ N items to move" ("1 item" singular).
  2. **Summary** for the **active pane's active tab**, muted text:
     - Settings tab: "Settings".
     - Nothing selected: "N items" — the number of entries in the current
       folder (hidden files only when shown; the filter does not change it;
       the ".." row is not counted). "1 item" when singular.
     - Something selected: what is selected, then "selected", the byte total
       of the selected **files** in parentheses when above 0, then "of N".
       What is selected reads "X folders, Y files" (each part only when non-zero,
       singular "1 folder" / "1 file"). Examples:
       `2 folders, 3 files selected (1.2 MB) of 40`,
       `1 folder selected of 12`, `3 files selected (12 B) of 3`.
     - More than 5,000 items selected: the breakdown and size are skipped:
       `6000 items selected of 9000`.

### Details & edge cases
- Folder sizes are not included in the selection total (only files).
- Selected items that are not in the current folder's listing (deeper Column
  view folders) are counted only as "N items selected".
- Baseline: no free space, folder total or loading indicator. Spec 40 adds the
  folder total size (F12), free/total space at a drive's root (F13), search
  results counts (F19) and a "Copied N items" flash after paste (F09); its
  "Cross-feature interactions" section gives the priority order of these texts.

---

## Notice banner [important]

### Behaviour
- A full-width strip directly under the titlebar strip (below the update and
  error banners when those are shown): accent background, white text, 16 px
  horizontal / 6 px vertical padding, a "↻" glyph, then the message on one line
  (truncated with an ellipsis).
- Used for short confirmations and progress of quick actions, for example:
  showing/hiding hidden files, files copied or cut to the clipboard, nothing to
  paste, undo / redo results ("Undid …", "Couldn't undo … — the items have
  moved since"), nothing to undo/redo, batch rename done, path copied, cloud
  sync status, ejecting / ejected / eject failed.
- A normal notice hides itself after **6 s**. A **sticky** notice (e.g.
  "Ejecting …", "Syncing …") stays until another notice replaces it.
- Only one notice exists at a time; a new one replaces the old one immediately
  and restarts the timer (an older pending auto-hide must not hide a newer
  notice).

### Details & edge cases
- Notices never take focus and have no close button.

---

## Error banner [important]

### Behaviour
- A full-width red strip (#EF4444, white text) under the titlebar strip, above
  the notice banner: a "⚠", the message (single line, truncated), and a "✕"
  button on the right (hover: translucent white) that dismisses it.
- Stays until dismissed or replaced by another error.
- Used for: remote (SFTP) connection, listing or transfer failures; errors
  reported by copy/move jobs (e.g. a cleanup that failed after a cross-volume
  move); items that couldn't be deleted ("Couldn't delete N items"); failed
  cloud downloads; failed downloads of remote files.

---

## Update banner [nice]

### Behaviour
- Full-width accent strip under the titlebar strip (the topmost banner), small
  white text. States:
  - **Available:** "↑", a message naming the new version and the installed
    version, an **Update** button and a **✕**. ✕ hides it and remembers
    that version as skipped, so it doesn't come back until a newer one exists.
  - **Downloading:** "↓", a message that the update is downloading and the app
    will relaunch.
  - **Failed:** "⚠", "Update failed: <reason>.", a **Download manually** button
    (opens the release download in the browser) and **✕**.
- Details of checking, verification and install are in the updater spec.

---

## Rename error pill [important]

### Behaviour
- While an inline rename's text is invalid (spec 12), a pill floats at the
  bottom-centre of that pane, 16 px above the bottom edge: surface background
  at about 95 % opacity, 1 px red (#EF4444) border, rounded, shadow, a red "⚠"
  and the reason in primary text.
- Disappears as soon as the text becomes valid or the rename ends.

---

## Job progress panel [important]

### Behaviour
- Background copies, moves and undo/redo of transfers appear in a floating
  panel at the **bottom-right of the window**, 16 px from the bottom and right
  edges, **340 px** wide: surface background, strong-border outline, rounded,
  shadow, 12 px padding, 8 px between jobs, small text.
- A job appears only after it has been running for **500 ms** (quick jobs never
  flash the panel). The panel disappears when no visible job remains.
- Each job shows:
  - its label on one line, truncated (e.g. "Moving 3 items to Projects",
    "Copying 1 item to Desktop", "Undoing Move of 2 items"),
  - a **✕** on the right that requests cancellation,
  - a 4 px progress bar (accent fill on a border-coloured track, fully
    rounded) for bytes done / total,
  - a dim detail line: "<done> of <total>" in the size format of spec 12, or
    "Preparing…" while the total is still being counted.
- The panel repaints about every 150 ms while any job runs.
- When a job finishes, all panes re-list, the operation goes on the undo stack,
  and any error is shown in the error banner.

### Details & edge cases
- Cancelling stops the job at a safe point; what was already placed stays and
  is undoable (file-operations spec).

---

## Filter pill and filter box placement [important]

### Behaviour
- Each pane shows, at its bottom-right (16 px inset), either:
  - the **"Filter" pill** (magnifier glyph + "Filter", muted text, surface
    background at about 90 % opacity, strong-border outline, rounded, shadow;
    on hover primary text and accent border), which opens the filter when
    clicked; it is hidden when the "Filter button" setting is off; or
  - the **filter box** while a filter is active: surface background, accent
    border, a "Filter" label (accent when operators are in use, muted
    otherwise), the query field with caret/selection (placeholder lists the
    operators), and on the right the number of matches (or "searching…" while
    a content search runs).
- Behaviour of the filter itself is in the filter spec and in spec 12
  (type-to-filter).

---

## Tooltips [nice]

### Behaviour
- Small floating labels (surface background at about 95 % opacity, hairline
  border, small text, shadow, 8 × 4 px padding) appear on hover for toolbar
  buttons, the sidebar chevron, sidebar rows (paths), the eject button, the
  current breadcrumb segment and the Bookmarks "+".
