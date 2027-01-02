# 10 — Main window and layout

How the NotFinder main window is put together: the custom titlebar, the
regions from top to bottom and left to right, the per-pane header with its
toolbar, the sidebar width modes, the inspector pane, overlays, sizes and what
happens when the window is closed and reopened.

Related specs: tabs and panes (11), listing views (12), sidebar (13), path bar
and status bar (14), drag and drop (15), terminal mode (16).

Colour names below refer to theme roles (app background, sidebar background,
surface, hover, selection, hairline border, strong border, primary text, muted
text, dim text, accent). The theme spec defines them.

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## Main window [core]

### Behaviour
- NotFinder opens with one main explorer window, centred on the main display
  at **1100 × 720 px**, or with the windows of the last session (spec 11).
- The window has no visible title text. The OS titlebar is transparent and the
  content runs underneath it ("full size content view"), so NotFinder draws its
  own titlebar strip (see next feature).
- The standard macOS traffic lights (close, minimise, zoom/full screen) stay
  where macOS puts them, in the top-left corner over the titlebar strip.
- The window gets keyboard focus as soon as it opens, so shortcuts such as ⌘P
  work at once without a click.
- Closing the window with the red traffic light does not quit the app. Clicking
  the Dock icon while no main window is open opens a fresh one, which
  restores the last saved tab and split layout (see spec 11, session restore);
  after Close All, all windows come back.
- ⌘Q quits. While files are copied or moved, NotFinder asks first (spec 20
  "Progress and cancellation").

### Details & edge cases
- In the baseline the window frame (position and size) is **not** remembered between
  launches; every launch uses the centred 1100 × 720 default. *Recommended for
  NotFinder [nice]:* remember the frame and restore it when it still fits on a
  connected display, else fall back to the centred default.
- No minimum window size is enforced in the baseline. *Recommended [important]:* set a
  minimum of about **640 × 400 px** so the sidebar rail, one pane with its
  toolbar, and the status bar stay usable.
- Folders that macOS asks NotFinder to open (see spec 11, "Opening folders from
  outside") reopen the main window first if it was closed.
- Full screen works through the green traffic light like any macOS window.

### Settings/persistence
- None for the frame in the baseline (see recommendation above).

---

## Several windows [important]

### Behaviour
- **File › New Window** (⌘N, rebindable) or **New Window** in the right-click
  menu of the Dock icon opens another main window in the current Space. It
  shows one tab on the folder of the front window's active tab, like ⌘T; the
  home folder if that tab shows something else (Settings, search results,
  Recents). Tabs, split and history are not copied; the inspector keeps its
  width.
- The new window has the size of the front one and sits 24 px further down and
  to the right, further on if a window already starts there. At the edge of the
  display it starts over at the left or top; next to a window that fills the
  display it is smaller instead.
- Without an open main window, New Window does what a click on the Dock icon
  does: the last window comes back, or all that Close All closed.
- **Open in New Window** opens a folder in a window of its own, with the same
  size and place as New Window: **File › Open in New Window** (⇧⌘↩, rebindable)
  the focused folder, the context menus the folder clicked on (spec 21). It
  works with folders on servers too.
- **File › Close Window** (⇧⌘W, rebindable) closes the window with all its
  tabs, as the red button does. ⌘W closes the active tab, and with the last one
  the window (spec 11), as in Finder. Both close the Settings window.
- **File › Close All** (⌥⇧⌘W, rebindable) closes every window: the main windows,
  minimized ones and those in other Spaces too, the Settings window and Quick
  Look. NotFinder keeps running and remembers **all** main windows with their
  tabs, splits, sizes and places. They come back together with a click on the
  Dock icon, with New Window or at the next launch. Finder's ways in work as
  well: ⌥⌘W in a window with a single tab (spec 11) or in the Settings window,
  and a click on the red button with ⌥ held.
- Windows that are closed one by one are forgotten, except the last one.
- There is no limit. Every window has its own tabs, panes, sidebar, inspector,
  terminal bar, palette and dialogs. The Window menu lists them all (macOS adds
  the list).
- **Front window**: the main window used last. It stays the front one while
  the Settings window or another app is active. Toasts and job progress show
  there (spec 14), and folders from outside open there (spec 11).
- Shared by all windows, because there is one of each in the app: undo and redo
  (spec 20), the clipboard and what was cut, running jobs, the Settings tab
  (spec 11), and every setting, including those with a button in the window
  (sidebar rail, inspector, terminal bar, hidden files).

### Details & edge cases
- Files can be dragged from one window to another. Tabs can't.
- A running copy or move goes on when its window is closed, also after Close
  All; its result shows in the front window and can be undone there. Without a
  window an error waits for the next one. Questions about existing files don't
  come up in between: they are asked before a copy starts.
- Close All doesn't ask. Like the red button, it cancels an open dialog in any
  window.
- Close All writes the session with all windows before it closes the first one,
  and nothing shorter until a window is open again. So no window is lost when
  the app is ended in between.
- Close All is grey while no window is open.
- A folder that macOS asks NotFinder to open after Close All (spec 11, "Opening
  folders from outside") brings all windows back and opens in a new tab of the
  front one. A window for the folder alone would make NotFinder forget the
  others.
- The Settings window isn't remembered and doesn't come back.
- Restored windows all open in the current Space. macOS puts windows back into
  their Spaces only through its own window restoration, which GPUI doesn't
  offer.

---

## Custom titlebar strip [core]

### Behaviour
- A **34 px** high strip spans the full window width at the very top, filled
  with the app background colour. It sits behind the traffic lights and keeps
  all content clear of them.
- Baseline: the strip is empty (no title, no buttons). **Spec 40 F20 extends
  it** to show the active tab's full path, centred, click to copy; follow F20
  for its contents.
- Dragging the strip moves the window; double-clicking it performs the
  system's titlebar double-click action (zoom or minimise, per System
  Settings). If the UI toolkit does not provide this natively, NotFinder must
  implement it.
- Everything else (sidebar, panes, inspector) starts below the strip.

### Details & edge cases
- In full screen the strip remains (keeps layout stable).
- The window's accessibility / Mission Control title is empty in the baseline.
  *Recommended [nice]:* set the (invisible) window title to the active tab's
  folder name so the Window menu, Mission Control and screen readers show
  something meaningful.

---

## Region layout [core]

### Behaviour
Top to bottom, every row spans the full window width:

1. Titlebar strip (34 px).
2. **Main row** (fills the remaining height):
   `sidebar | canvas (one or two panes) | inspector (optional)`.
3. **Status bar** (24 px), full width, also under the sidebar. See spec 14.
4. **Terminal bar** (optional, only when Terminal mode is on). See spec 16.

Floating over the main row, in the bottom-right corner: the toast column
(update, error and notice toasts above the job progress panel). It never
moves the layout. See spec 14 "Toasts".

The canvas takes all horizontal space the sidebar and inspector leave. Inside
the canvas, each pane is a column made of:

1. Tab strip (30 px) — spec 11.
2. Path bar with toolbar — spec 14 for the breadcrumb, this spec for toolbar.
3. Pane body — the current view (List, Icons, Columns, Gallery; spec 12), with
   floating elements anchored inside it: the filter pill / filter box
   (bottom-right, 16 px inset) and the rename error pill (bottom-centre, 16 px
   from the bottom).

### Details & edge cases
- When the canvas is split, a 6 px divider separates the two panes (spec 11).
- The active pane is marked with a 2 px accent rule along its top edge, only
  while the canvas is split. The inactive pane has a transparent rule of the
  same thickness so nothing shifts when activation changes.
- Any mouse press anywhere inside a pane (rows, header, buttons, scrollbars,
  empty space) makes that pane active before the press is handled, so keyboard
  shortcuts afterwards target the pane the user clicked. The same press also
  takes focus away from the terminal bar.
- Scrolling a pane's list with the wheel or trackpad also makes it active.

---

## Pane toolbar [core]

The right end of each pane's path bar holds a compact toolbar. Left of it sit
the back/forward arrows and the breadcrumb (spec 14).

### Behaviour
Buttons, left to right (each 24 × 22 px, rounded, dim icon, hover background,
4 px gap, with a tooltip):

| Button | Action | Tooltip (short) |
|---|---|---|
| New Folder | Creates "untitled folder" in this pane's folder and starts inline rename on it | New Folder (⇧⌘N) |
| Share | Opens the macOS share popover (NSSharingServicePicker) anchored at the button for the selection | Share… (⇧⌘S) |
| Move to Trash | Moves the selection to the Trash without asking (undoable with ⌘Z, a notice says what happened; see 00-decisions #3 and the file-operations spec) | Move to Trash |
| Search | Opens the command palette | Search (⌘P) |
| Icons / List / Columns / Gallery | Switches this pane's active tab to that view | Icon view, List view, Column view, Gallery view |
| Sort | Opens the Sort By menu at the pointer (spec 12) | Sort By |
| Compare Folders | Only in a split: compares the folders of the two panes, or ends that (spec 44) | Compare Folders |

- The button for the current view mode has the surface background and primary
  text colour; the others are dim. In a folder with its own view (spec 40 F41)
  it has a 6 px dot in the accent colour at the icon's bottom right corner, and
  its tooltip says so: "Gallery view, remembered for this folder".
- Share and Move to Trash are dimmed (about 40 % opacity) and inert while
  nothing is selected or focused in the pane; their tooltips then say that an
  item must be selected first.
- Sort is dimmed and inert in Column view (Column view is always folders
  first, by name); its tooltip says it is not available there.
- Clicking any toolbar button also makes its pane active.

### Details & edge cases
- **Responsive folding** based on the pane's measured width:
  - Pane narrower than **640 px**: the four view buttons fold into a single
    view-menu button that shows the current view's icon plus a small ▾. Pressing
    it opens a small menu with "as Icons", "as List", "as Columns",
    "as Gallery", the current one checked. It gets the same dot and tooltip in
    a folder with its own view.
  - Pane narrower than **470 px**: additionally the New Folder and Search
    buttons are hidden.
  - Pane of a split narrower than **260 px**: additionally Share and Move to
    Trash are hidden, so that Compare Folders stays in reach.
  - Before the pane has been measured (first frame) the full toolbar is shown.
- **Remote (SFTP) tabs:** New Folder, Share and Move to Trash are hidden (the
  remote spec covers remote-specific actions).
- The breadcrumb shrinks and scrolls; the toolbar never shrinks, so on narrow
  panes the path gives way first.

### Shortcuts
- ⌘1 / ⌘2 / ⌘3 / ⌘4 switch view; ⌃⌘S hide/show sidebar; ⇧⌘N new folder;
  ⇧⌘S share; ⌘⌫ move to Trash; ⌘P palette. All rebindable (keybindings spec).

---

## Sidebar width modes [core]

### Behaviour
- Expanded sidebar: fixed **220 px** wide. Collapsed sidebar ("icon rail"):
  **52 px** wide, icons only. Content is described in spec 13.
- A chevron at the top of the sidebar toggles the mode: « (right-aligned) when
  expanded, » (centred) when collapsed. The View menu item "Hide/Show Sidebar"
  does the same.
- The sidebar has the sidebar background, a 1 px hairline border on its right
  edge, scrolls vertically when its content is taller than the window, and has
  12 px of padding at the bottom.

### Details & edge cases
- The sidebar is never hidden completely; the rail is the smallest form.
- Baseline width is fixed; **spec 40 F02 makes the expanded sidebar
  resizable** (follow F02 for limits and persistence).
- Toggling the mode resizes the canvas immediately (no animation in the baseline).

### Settings/persistence
- Collapsed/expanded state is a preference, persisted, default **expanded**.

---

## Inspector pane [important]

The inspector is the optional right-hand panel that shows a preview of the
focused item and, if wanted, its details. Its contents are defined in the
preview/inspector spec; this feature covers placement and sizing.

### Behaviour
- Placed at the right end of the main row, after the canvas, full main-row
  height, sidebar background, 1 px hairline border on its left edge, 16 px
  inner padding.
- Shown only when **all** of these hold:
  - the Preview feature is enabled (off by default); the Information feature
    only adds the details below the preview, and
  - the active pane's active tab shows files (not Settings), and
  - the view does not already show the preview itself: in **Gallery** view the
    preview part is suppressed (only Information can show), and in **Column**
    view the inspector is hidden entirely because the preview becomes the last
    column (spec 12), and
  - the folder isn't being compared: a comparison needs the room, so there
    ⇧⌘P shows the inspector for that comparison only (spec 44), and
  - an item is focused, or **Keep open without a selection** is on.
- That setting is on by default: the inspector doesn't come and go with the
  focused item, so the canvas keeps its width. Without one it shows the folder
  the tab is in (spec 32 §1).
- Default width **380 px**. Drag the 6 px grip on its left edge (it overlaps
  the border, cursor shows resize-left-right, tinted accent on hover and while
  dragging) to resize: dragging left widens. Width is clamped to
  **260–1100 px**. Double-clicking the grip resets it to 380 px.
- ⇧⌘P (rebindable) toggles the Preview feature on and off (spec 12, keyboard),
  which shows or hides the whole inspector. In Column view it shows or
  hides the preview column instead (spec 32 §9).

### Details & edge cases
- The inspector follows the **active pane** only; with a split canvas, clicking
  in the other pane switches what it shows.
- The drag keeps working when the pointer leaves the grip (the drag is tracked
  window-wide until the mouse button is released).

### Settings/persistence
- Inspector width is saved with the session (spec 11) and restored, clamped to
  260–1100 px.
- Preview on/off and Information on/off are persisted preferences.

---

## Overlays and floating elements [important]

### Behaviour
Drawn above the main layout, in roughly this stacking order:
- Job progress panel: bottom-right of the window, 16 px inset, 340 px wide
  (spec 14).
- Command palette (palette spec).
- Right-click context menus, the Sort By menu, sidebar menus (anchored at the
  pointer, kept inside the window).
- Modal dialogs (confirm delete, Get Info, batch rename, shortcut reference,
  Connect to Server, New Group, …) on a dimmed full-window backdrop; clicking
  the backdrop dismisses most of them. The question of the first start (spec 40
  F42) stays, on a lighter backdrop that shows what its answers change.
- Developer frame-rate meter (when enabled in Settings › Developer): a small
  pill at the top-right, 8 px below the titlebar strip and 12 px from the right
  edge, coloured green (≥ 55 fps), yellow (≥ 30) or red.

### Details & edge cases
- While a context menu, Sort menu or sidebar menu is open, a transparent
  full-window layer catches clicks: a click outside the menu closes it and is
  not passed on.
- While a text field is active (rename, path edit, filter, terminal, palette,
  dialogs) keystrokes go through the macOS text input system so dead keys,
  accents and input methods compose correctly.

---

## Menu bar [important]

### Behaviour
- App menu: "Settings…" (⌘,), separator, "Quit NotFinder" (⌘Q).
- File: New Window, New Tab, New Folder, separator, Close Tab, Close Window,
  Move to Trash.
- View: as Icons, as List, as Columns, as Gallery, separator, Zoom In, Zoom Out,
  Reset Zoom, separator, Hide/Show Sidebar, Search… (opens the palette).
- Go: Back, Forward, separator, Home, Applications, Computer (the Mac's
  drives, spec 25).
- Menu commands act on the active pane.

### Details & edge cases
- In the baseline only ⌘, and ⌘Q are attached to the menu items as key equivalents;
  every other shortcut lives in NotFinder's own rebindable keymap. *Recommended
  [nice]:* show the current keymap's shortcut next to each menu item.

---

## Settings window vs Settings tab [nice]

### Behaviour
- ⌘, opens Settings. By default it is a separate **760 × 560 px** window
  titled "Settings" with a standard titlebar, centred.
- With the preference "Open Settings in a tab" on, ⌘, instead shows Settings as
  a tab inside the main window (spec 11, "Settings as a tab").

### Details & edge cases
- In the baseline each ⌘, opens another Settings window if one is already open.
  *Recommended:* bring the existing window to the front instead.

### Settings/persistence
- "Open Settings in a tab": persisted preference, default off.

### Shortcuts
- ⌘, (fixed).
