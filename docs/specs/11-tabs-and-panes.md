# 11 — Tabs, split panes, history and session

NotFinder's canvas holds one pane, or two panes side by side. Each pane has its
own stack of tabs. Each tab is an independent folder view with its own
history, view mode, sort, selection, filter and scroll position.

Related specs: window layout (10), listing views (12), path bar (14), drag and
drop (15).

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## Tab model [core]

### Behaviour
Each tab owns:
- its current folder (or, for a remote tab, a server and remote path),
- its back/forward history,
- its view mode (List, Icons, Columns, Gallery) — new tabs start in **List**,
  or in the default view of the Settings (spec 40 F41),
- its sort key and direction — new tabs start with the default order
  ("None": folders first, then by name, unless changed there); a folder with its own remembered
  view shows that one instead, and the tab takes its own up again in the next
  folder without one (spec 40 F41),
- its selection and focused item, its active filter, its Column-view chain,
  and its scroll position.

Column widths of the List view are per **pane**, not per tab.

### Details & edge cases
- Background tabs are not watched for changes; selecting a tab re-reads its
  folder (spec 17). The old rows stay visible while the re-read runs.
- Icons for the newly shown tab's file types are prepared in the background
  when a tab is selected.

---

## Tab strip [core]

### Behaviour
- Every pane starts with a **30 px** tab strip in the sidebar background colour
  with a 1 px hairline border along its bottom. Chips are laid out left to
  right with 4 px gaps and 4 px side padding, followed by a **+** button
  (22 × 22 px, rounded, muted, hover background).
- A tab chip is 24 px high, rounded, at most **180 px** wide. Its title is
  12 px. With a larger Text size (spec 12) the title is 1 px smaller than the
  rows and chip and strip grow with the row height (chip = row height, strip =
  row height + 6 px). It shows the tab
  title (truncated with an ellipsis) and a small **×** close button on the
  right, always visible, dim until hovered.
- Tab title:
  - the current folder's name;
  - the startup disk's root shows as "Macintosh HD" (the boot volume name);
  - a remote tab at the server root shows the server's display name;
  - a Settings tab shows a gear followed by "Settings".
- The chip of the active tab **of the active pane** has the surface background
  and primary text. All other chips are transparent with muted text; hover
  shows the hover background, pressing shows the selection background.

### Details & edge cases
- In the baseline the inactive pane's own active tab is not highlighted, so in a
  split only one chip in the whole window looks active. *Recommended [nice]:*
  give the inactive pane's active chip a subtler highlight so each pane shows
  which of its tabs is current.
- In the baseline the strip does not scroll or shrink chips when there are many tabs;
  overflowing chips are clipped. *Recommended [important]:* let chips shrink
  down to about 80 px and then let the strip scroll horizontally.
- There are no tooltips on chips, no middle-click-to-close, and no
  double-click-on-empty-strip action in the baseline.

---

## Opening, duplicating and closing tabs [core]

### Behaviour
- **New tab** (⌘T, the + button, the File menu, or the tab/path-bar context
  menu): adds a tab at the end of that pane, opened on the **same folder** the
  pane currently shows, in the default view and sort order (Settings, spec 40
  F41; List and None unless changed) or in the folder's own view, and selects
  it. The pane becomes active.
- **Duplicate Tab** (tab context menu): inserts a new tab right after the
  clicked one, on the same folder (and same server for remote tabs), and
  selects it. History, view and sort are not copied.
- **Open folder in new tab** (⌘↩ on a focused folder): opens a new tab in the
  same pane and navigates it to that folder. Does nothing when the focused item
  is a file.
- **Close tab** (⌘W, the chip's ×, the File menu, or the tab context menu):
  - if the pane has other tabs, the tab is removed and the selection moves to
    the tab that slides into its place (or the new last tab);
  - if it is the pane's last tab and the canvas is split, the whole pane closes
    and the split collapses (see "Closing a side");
  - if it is the last tab of the only pane, the window closes with it, as in
    Finder. That is the same as ⇧⌘W (spec 10): NotFinder keeps running, and
    the window closed last comes back at the next launch or Dock click.
- **Close Other Tabs**: the tab context menu, only shown when the pane has more
  than one tab, keeps the clicked tab only. **File › Close Other Tabs** (⌥⌘W)
  keeps the active tab of the active pane.
  - In a split, the "others" are the tabs of the same side. The other side
    keeps its tabs, and the split stays. If the active side has a single tab,
    there is nothing to close: the menu item is grey and ⌥⌘W does nothing.
  - If the window has a single tab, the menu item is grey as well, and ⌥⌘W is
    **Close All** (spec 10), as in Finder.

### Shortcuts
- ⌘T new tab, ⌘W close tab, ⌥⌘W close other tabs, ⌘↩ open focused folder in a
  new tab (all rebindable).

---

## Switching tabs [core]

### Behaviour
- Clicking a chip selects that tab and makes its pane active.
- ⌃⇥ selects the next tab, ⌃⇧⇥ the previous one, within the active pane,
  wrapping around at the ends. Nothing happens with a single tab.

### Shortcuts
- ⌃⇥ next tab, ⌃⇧⇥ previous tab (rebindable).

---

## Tab context menu [important]

### Behaviour
Right-clicking a tab chip opens a small menu (minimum width 180 px) at the
pointer:
- New Tab
- Duplicate Tab
- separator
- Close Tab
- Close Other Tabs (only when the pane has more than one tab)

Clicking outside the menu closes it.

---

## Reordering tabs and moving them between panes [important]

### Behaviour
- Tabs are dragged with the mouse. While dragging, a floating chip follows the
  pointer: the tab title on the surface colour, accent 1 px border, rounded,
  with a shadow.
- Drop targets while a tab is being dragged:
  - **another chip** (in the same or the other pane): it tints with the accent
    colour (about 20 % opacity) under the pointer; dropping inserts the dragged
    tab at that chip's position;
  - **empty tab-strip space** of a pane: the strip shows the hover colour;
    dropping appends the tab at the end of that pane;
  - the **split zone** on the right edge of the canvas (see "Creating a split").
- The moved tab becomes the active tab of its destination pane, and the
  destination pane becomes active.
- Moving a pane's last tab into the other pane closes the emptied pane; the
  split collapses with the closing animation.

### Details & edge cases
- Dropping a tab onto itself changes nothing.
- File drop highlights (spec 15) are suppressed while a tab is being dragged.

---

## Creating a split (split canvas) [important]

### Behaviour
- The canvas holds at most **two panes**, left and right.
- A split is created by dragging a tab to the right edge of the canvas: while
  any tab drag is in progress, a drop zone covering the right **32 %** of the
  canvas appears, with a 2 px border on its left edge in the border colour.
  Hovering it with the dragged tab tints it accent (about 20 %) and turns its
  border accent. Dropping there moves the tab into a **new right pane**.
- The new right pane starts with a copy of the source pane's column widths;
  the split ratio is set to 50 / 50 and the new pane becomes active.
- Opening animation: the left pane eases from full width down to its share of
  the canvas over **220 ms** (ease-out), so the right pane slides in from the
  right edge.

### Details & edge cases
- Dragging the **only** tab of the **only** pane to the split zone does
  nothing (there would be nothing left on the left).
- If the canvas is already split, dropping on the split zone appends the tab
  to the end of the **right** pane instead of creating a third pane.
- If the dragged tab was the last tab of its pane, that pane is removed after
  the move.
- The split zone exists only during tab drags; it never blocks normal clicks
  or file drags.
- *Not in the baseline, recommended [nice]:* a command / menu item to split the
  current tab without dragging.
- **Compare 2 Folders** (spec 44) splits the canvas, too, if it isn't yet.

---

## Divider resize [important]

### Behaviour
- Between the two panes sits a **6 px** wide divider with a 1 px line in the
  strong-border colour in its centre. The cursor shows resize-left-right over
  it; hovering shows the hover background.
- Dragging it changes the split ratio. The drag is relative: the divider keeps
  its offset from the pointer instead of jumping under it. The ratio is the
  left pane's share of the canvas, clamped to **0.2–0.8**.
- While dragging, the line becomes 2 px and accent-coloured and the divider is
  tinted accent (about 13 %).
- Double-clicking the divider resets the ratio to 0.5.
- While two folders are compared, the results are between the panes instead, and
  both edges of that column drag like the divider (spec 44).

### Details & edge cases
- The drag keeps tracking when the pointer leaves the divider until the mouse
  button is released.

### Settings/persistence
- The ratio is saved with the session.

---

## Closing a side [important]

### Behaviour
- A pane closes when its last tab is closed or moved away.
- The surviving pane animates from its old width to the full canvas over
  **220 ms** (ease-out). If the **left** pane was removed, the survivor stays
  anchored to the right edge and grows leftward; otherwise it grows rightward.
- After a collapse the split ratio is reset to 0.5 for the next split.
- If the active pane was removed, the remaining pane becomes active.

---

## Active pane [core]

### Behaviour
- Exactly one pane is active. Keyboard shortcuts, menu commands, the status
  bar summary, the inspector and the sidebar's current-folder highlight all
  refer to the active pane's active tab.
- A pane becomes active when the user presses the mouse anywhere inside it,
  scrolls its list, uses one of its toolbar buttons, or when a command
  (new tab, tab drop, navigation in it) targets it.
- ⌥⇥ toggles the active pane when the canvas is split.
- With a split canvas the active pane has a 2 px accent rule along its top
  edge.

### Shortcuts
- ⌥⇥ switch active pane (rebindable).

---

## Per-tab history [core]

### Behaviour
- Each tab keeps an ordered list of visited folders and a position in it.
- Navigating to a new folder (clicking a folder, breadcrumb, sidebar, palette,
  path editor, `cd`, Go shortcuts…) drops any forward entries after the current
  position and appends the new folder. Navigating to the folder the tab already
  shows does nothing (no duplicate entry).
- **Back** / **Forward** move one step through the list. The back/forward
  arrows in the path bar are dimmed and inert when there is nothing in that
  direction.
- The **back and forward buttons of a mouse** (buttons 4 and 5) do the same
  as the arrows, on press, for the active tab of the pane under the pointer,
  which becomes the active pane and gets the keyboard. Anywhere else in the
  window (sidebar, title strip, status bar) they act on the active pane.
  While a dialog, a menu or the palette is open they do nothing.
- **Enclosing folder** (⌘↑ or ⌫) navigates to the parent and then selects the
  folder you came from and scrolls it into the middle of the view. Clicking the
  ".." row navigates to the parent without that reveal.
- Every navigation (including back/forward) clears the tab's selection, focused
  item, filter, path editing state and Column-view chain, cancels an inline
  rename, and re-lists the folder.
- Navigating to something that is not an existing folder is ignored.

### Details & edge cases
- The history holds places, not views: going back or forward shows a folder in
  its own view if it has one (spec 40 F41), else in the tab's current one.
- History has no length limit in the baseline and is not persisted across launches
  (a restored tab starts with a one-entry history).
- Back/forward do not restore the previous selection or scroll position in the
  baseline. *Recommended [nice]:* remember the focused item and scroll offset per
  history entry and restore them on back/forward.
- Navigating to a different folder starts scrolled to the top. (Do not keep
  the previous folder's scroll offset, clamped to the new length; that is a
  known pitfall of reusing one scroll state per tab.)
- Two-finger trackpad swipes (left = up to the parent, right = back down into
  the folder you came up from) are specified in spec 40 F21.
- Some mice (Logitech's MX Master, for example) send their back and forward
  buttons as swipe gestures. These count as the buttons, and so does a real
  three-finger swipe between pages, if that is turned on in System Settings.
- A Settings tab has no arrows and ignores ⌘[ and ⌘] (spec 34 §2), but the
  mouse buttons still move through its tab's history.
- The breadcrumb's "forward tail" (spec 14) is derived from the deepest folder
  visited along the current path, not from the history list.
- Local navigation also records the folder in Recent Folders (spec 13), in the
  palette's visit ranking, and as the "last folder" used at launch.

### Shortcuts
- ⌘[ back, ⌘] forward, ⌘↑ enclosing folder, ⌫ enclosing folder (fixed key),
  ⇧⌘H home, ⇧⌘D Desktop, ⌥⌘L Downloads, ⇧⌘O Documents, ⇧⌘A Applications,
  ⇧⌘C Computer (the Mac's drives, spec 25), ⇧⌘G go to folder (opens the path
  editor, spec 14). All except ⌫ are rebindable.

---

## Settings as a tab [nice]

### Behaviour
- With "Open Settings in a tab" enabled, ⌘, (or the palette's Settings
  command) shows Settings as a tab in the main window. If a Settings tab is
  already open in either pane, ⌘, just selects it; otherwise a new one is added
  to the active pane. With several main windows there is one Settings tab for
  all of them: ⌘, brings the window that has it to the front.
- A Settings tab shows only its tab strip and the Settings content filling the
  pane (no path bar, no toolbar, no filter pill). Its chip reads "⚙ Settings".
- While a Settings tab is active, only these shortcuts work: close tab, close
  other tabs, close window, close all windows, new tab, next/previous tab,
  switch pane, command palette and the shortcut reference. All other listing shortcuts are ignored. Settings' own text fields
  consume their keys.
- Leaving the Settings tab returns keyboard focus to the explorer.
- The status bar shows "Settings" while it is active.

### Details & edge cases
- Settings tabs are never saved with the session.
- A Settings tab can be dragged, reordered and split like any tab.

### Settings/persistence
- "Open Settings in a tab": persisted, default off.

---

## Session save and restore [important]

### Behaviour
- NotFinder saves the tab layout and restores it on the next launch (and when
  the window is reopened after being closed).
- Saved: split ratio, which pane is active, inspector width, and for each pane
  the index of its active tab and, per tab, its folder path, view mode, sort
  key and sort direction: the tab's own ones, also while it shows a folder
  with its own view. That view wins on restore (spec 40 F41).
- Not saved: remote (SFTP) tabs, Settings tabs, history, selection, scroll
  position, filters, Column-view chains, List column widths.
- With several main windows all of this is saved for each of them, with their
  frames and their order. On launch they all come back, the front one in front.
  Those whose display is gone open in the middle of the main display, each a
  step further. A window that is closed leaves the session, except the last one: it comes
  back at the next launch or Dock click.
- **Close All** (spec 10) keeps every window in the session, front to back, as
  it was. They all come back at the next launch or Dock click. Once they are
  open again, the rule above applies: closed one by one, only the last stays.
- What isn't saved doesn't come back after Close All either, just as after
  quitting: tabs on servers and phones, Settings and search tabs. A window with
  only such tabs comes back on its last local folder. Servers marked "reconnect
  on launch" are connected again at launch, not on a Dock click.
- The layout is checked about once per second and written only when it
  changed; resetting the divider also saves immediately. Write it on quit too.
- On launch:
  - tabs whose folder no longer exists are dropped;
  - panes left without tabs are dropped; at most two panes are restored;
  - active indices are clamped to what is left; the ratio is clamped to
    0.2–0.8; the inspector width to 260–1100 px;
  - if nothing usable remains (or there is no saved session), NotFinder opens a
    single tab on the **last visited local folder** if it still exists,
    otherwise on the home folder;
  - every restored tab then loads its folder in the background;
  - saved SFTP servers marked "reconnect on launch" open as additional tabs in
    the active pane of the front window (remote spec).

### Details & edge cases
- In the session file the front window keeps the fields a single window had,
  the others follow in `more_windows`. An older NotFinder opens the front one.
  Close All needs no field of its own: the file just keeps all windows.
- A broken or unreadable session file must not crash NotFinder; fall back to
  the last folder / home and log.
- Remote tabs and Settings tabs in a pane are skipped when saving; a pane with
  only such tabs is not saved at all.

### Settings/persistence
- Session layout and "last visited local folder" are stored in NotFinder's
  Application Support folder (see ARCHITECTURE.md for file locations).

---

## Opening folders from outside [important]

### Behaviour
- NotFinder accepts folders and files handed to it by macOS: drops on the Dock
  icon, "Open With", and `open <folder>` from Terminal once NotFinder is the
  default folder app (Settings › General › "Open folders in NotFinder", which
  sets NotFinder as the Launch Services handler for the folder content type;
  turning it off hands folders back to Finder).
- For each path:
  - a **folder** opens in a **new tab** of the front window's active pane, unless the active
    pane's current tab already shows exactly that local folder (then nothing
    new opens);
  - a **file** opens its enclosing folder the same way and then selects the
    file and scrolls it to the middle of the view (if the listing has not
    loaded yet, the reveal happens as soon as it does).
- If the main window is closed, it is reopened first (all of them after Close
  All; the folder opens in the front one). NotFinder comes to the
  front.

### Details & edge cases
- Paths can arrive before the window exists at launch; they are queued and
  handled once it is up.
- A non-file URL is ignored.
