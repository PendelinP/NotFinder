# 14 — Title area, status bar, notices and progress

Everything NotFinder uses to tell the user where they are and what is going
on: the path bar (back/forward, breadcrumb, path editor), the status bar, the
toasts, the rename error pill and the job progress panel.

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
  folders, Reveal in Finder (shows the folder in Finder) and Remember / Forget
  This Folder's View (spec 40 F41).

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
  folder in **dim** text, on purpose fainter than anything else to read; they
  stay clickable to jump back down. Segments up to and including the current
  folder are in primary text. Navigating anywhere that is not an ancestor of the deepest folder resets the tail.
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
  top, 12 px horizontal padding, 12 px gaps, small (12 px) muted text.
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
  3. **Icon size slider**, only while the active tab is in Icon view: a 96 px
     long, 3 px thin track with an 11 px round knob (muted; primary text
     colour on hover and while dragged). See spec 12 "Icon size".
     - Dragging the knob changes the size live, also when the pointer leaves
       the status bar. A press beside the knob brings it there and starts a
       drag. A double-click goes back to the default size.
     - The size is saved when the knob is let go.
     - Tooltip: "Icon size" with the zoom shortcuts.
- In a narrow window the summary is cut off with an ellipsis; the slider keeps
  its width.

### Details & edge cases
- Folder sizes are not included in the selection total (only files).
- Selected items that are not in the current folder's listing (deeper Column
  view folders) are counted only as "N items selected".
- Baseline: no free space, folder total or loading indicator. Spec 40 adds the
  folder total size (F12), free/total space at a drive's root (F13), search
  results counts (F19) and a "Copied N items" flash after paste (F09); its
  "Cross-feature interactions" section gives the priority order of these texts.

---

## Toasts [important]

Notices, errors and update offers appear as **toasts**: floating cards in the
main window's bottom-right corner. There are three kinds (see `CONTEXT.md`):
the notice toast, the error toast and the update toast. Toasts appear only in
the main window, never in the Settings window. With several main windows the
toasts and the job progress panel show in the **front** one, the window used
last, and move along when the user switches; nothing shows twice. A toast that
comes up while no main window is open shows in the next one, if it is still
current by then.

### Behaviour
- **Column:** the toasts and the job progress panel share one column, 12 px
  from the window's right edge and 12 px above the status bar, **340 px**
  wide. It sits in the corner of the main row (sidebar | canvas | right
  panel), so it also stays clear of the terminal bar when that is shown. The job progress panel sits at the bottom, in the corner; toasts stack
  above it and the column grows upwards. From the corner upwards: the
  **notice toast**, the **error toast**, the **update toast**, 8 px apart.
- **One per kind:** at most one toast of each kind exists. A new notice
  replaces the current notice in place (and restarts its timer); a new error
  replaces the current error.
- Toasts float over the listing and never move the layout. While shown they
  may cover the right pane's Filter pill. The list, icon and column views add
  empty rows after their last row, as many as cover the column plus 12 px,
  so the last rows can scroll clear of it. Rows still fill the listing to
  its bottom edge; the room only shows once scrolled to the end. With
  nothing in the column there are no extra rows.
- **Card:** surface background, strong-border outline, rounded (8 px),
  shadow, 12 px padding, small primary text. On the left a glyph marks the
  kind: "↻" (accent) for a notice, "↑" / "↓" (accent) for an update, "⚠" (red,
  #EF4444) for an error or a failed update. The message wraps to at most two
  lines (four for an error or a failed update), then ends with an ellipsis. A "✕" sits at the top right (muted, hover
  background).
- **Motion:** a toast fades in and slides up 8 px over 150 ms when it appears.
  Notice and error toasts fade out over 150 ms when they are closed, taken
  down or hide themselves (a fading card no longer catches clicks); the update
  toast disappears at once. Replacing the
  message of a shown toast swaps the text without animation, so quick progress
  updates don't flicker.
- Clicking the body of a toast does nothing; toasts never take focus.

---

## Notice toast [important]

### Behaviour
- Used for short confirmations and progress of quick actions, for example:
  showing/hiding hidden files, files copied or cut to the clipboard, nothing to
  paste, undo / redo results ("Undid …", "Couldn't undo … — the items have
  moved since"), nothing to undo/redo, batch rename done, path copied, cloud
  sync status, ejecting / ejected / eject failed.
- The message wraps to at most four lines.
- A **timed** notice hides itself after **6 s**. While the pointer rests on
  it, the timer is paused; when the pointer leaves, the full 6 s start again.
- A **sticky** notice (e.g. "Ejecting …", "Syncing …") stays until another
  notice replaces it, or until its owner takes it down. Its owner can only
  take down its own notice: if another notice has replaced it, that one
  stays. Progress updates swap the text in place. If another notice has
  replaced the sticky one, progress doesn't cut it short: the latest
  progress text waits and shows once that notice has faded out (hidden or
  closed). Progress arriving while that notice is already fading shows at
  once. A newer notice drops waiting progress; the owner's next update
  queues it again. Once a newer sticky notice has been shown, an older
  sticky notice's progress no longer comes back (its result notice still
  shows).
- A new notice replaces the old one immediately and restarts the timer (an
  older pending auto-hide must not hide a newer notice). A new notice also
  cancels a fade-out in progress.
- ✕ closes the notice. For a sticky notice only the card goes away: the work
  carries on without it, its progress updates stay hidden, and the notice
  that reports the result (e.g. "Uploaded 3 items") shows as usual.

---

## Error toast [important]

### Behaviour
- The error message with a red "⚠" and a 1 px red (#EF4444) border, and a ✕
  that dismisses it.
- The message wraps to at most four lines; while the pointer rests on the
  toast it shows the whole message.
- Stays until dismissed or replaced by another error. Never hides by itself.
  An owner that takes down its own error (a remote failure, once the next
  remote operation succeeds) never takes down a newer error or one the user
  already closed.
- Used for: remote (SFTP) connection, listing or transfer failures; errors
  reported by copy/move jobs (e.g. a cleanup that failed after a cross-volume
  move); items that couldn't be deleted ("Couldn't delete N items"); failed
  cloud downloads; failed downloads of remote files.

---

## Update toast [nice]

### Behaviour
- The topmost toast. States:
  - **Available:** "↑", a message naming the new version and the installed
    version, a **✕**, and **Later** and **Update** buttons below the message.
    Later hides it until the next launch. ✕ hides it and remembers that
    version as skipped, so it doesn't come back until a newer one exists.
  - **Downloading:** "↓", a message that the update is downloading and the app
    will relaunch. No buttons.
  - **Failed:** "⚠", "Update failed: <reason>.", a **✕** (hides it), and a
    **Download manually** button (opens the release download in the browser).
- Buttons are small and right-aligned under the message. The main one is
  accent-filled; Later is outlined.
- Never hides by itself. Details of checking, verification and install are in
  the updater spec.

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
  panel at the **bottom-right of the window**, at the foot of the toast column
  (12 px from the right edge and 12 px above the status bar), **340 px** wide:
  surface background, strong-border outline, rounded, shadow, 12 px padding,
  8 px between jobs, small text. Toasts stack above it.
- A job appears only after it has been running for **500 ms** (quick jobs never
  flash the panel). The panel disappears when no visible job remains.
- Each job shows:
  - its label on one line, truncated (e.g. "Moving 3 items to Projects",
    "Copying 1 item to Desktop", "Undoing Move of 2 items"),
  - a small **Stop** button on the right that requests cancellation,
  - a 4 px progress bar (accent fill on a border-coloured track, fully
    rounded) for bytes done / total,
  - a muted detail line: "<done> of <total>" in the size format of spec 12, or
    "Preparing…" while the total is still being counted.
- The panel repaints about every 150 ms while any job runs.
- When a job finishes, all panes re-list, the operation goes on the undo stack,
  and any error is shown in the error toast.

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
- In Column view, the Information section of the preview column ends above it,
  so that it covers none of the rows (32 §9).
- Behaviour of the filter itself is in the filter spec and in spec 12
  (type-to-filter).

---

## Tooltips [nice]

### Behaviour
- Small floating labels (surface background at about 95 % opacity, hairline
  border, small text, shadow, 8 × 4 px padding) appear on hover for toolbar
  buttons, the sidebar chevron, sidebar rows (paths), the eject button, the
  current breadcrumb segment, the Bookmarks "+" and shortened folders in lists
  (spec 40 F35).
