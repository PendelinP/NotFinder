# 12 — The file listing and its views

What a pane shows for a folder: how the listing is read, the four view modes,
columns, sorting and grouping, icons, selection, keyboard navigation, opening
items, inline rename, scrolling and empty states. A complete keyboard and
mouse summary is at the end.

Related specs: tabs and panes (11), path bar and status bar (14), drag and drop
(15), live refresh (17). File operations (trash, copy/paste, duplicate, undo),
the context menu, the filter (`/`) query syntax, the preview/inspector and
remote (SFTP) browsing have their own specs.

Sizes are in px; "row" means a 24 px list row unless stated otherwise.

**Text size** (Settings › General › Explorer, 11–20 px, default 13): the
font size of the rows in List and Column view, section headers included.
Rows stay 24 px up to 13 px text and then grow with it (text size + 11 px),
so 16 px text gives 27 px rows. The same setting sizes the sidebar rows
(spec 13) and the tab titles (spec 11). Icons stay 16 px; the column header,
the path bar, Icon and Gallery view keep their own sizes. The sizes below are for the default.

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## Reading a folder [core]

### Behaviour
- Folders are read **off the main thread** in two passes:
  1. a cheap pass that reads only names and whether each entry is a folder
     (from the directory entry type; symlinks are resolved with one stat so a
     link to a folder counts as a folder);
  2. a full pass that stats every entry in parallel to fill in size,
     modification date and creation date (following symlinks), and reads its
     Finder tags (spec 40 F38).
- When navigating to a **different** folder, NotFinder waits up to **12 ms**
  for the cheap pass so local folders appear in the same frame without
  flashing empty. If it takes longer (slow or network volume), the list shows
  empty and fills in as soon as the pass lands.
- Until the full pass lands, the Date Modified and Size cells show `--`.
- **Re-listing the folder already shown** (refresh, live change, tab switch)
  keeps the current rows on screen until the new rows are ready, and carries
  over already-known sizes and dates for unchanged names so cells don't blank
  to `--` and size/date sorts don't jump.
- Every load is tagged; results from an older load (the user navigated away
  meanwhile) are discarded.
- A listing holds at most **500,000** entries; anything beyond is cut off.

### Details & edge cases
- **Hidden files:** names starting with "." are hidden by default. ⇧⌘. toggles
  showing them for all panes and tabs, re-lists every pane, and shows a notice
  ("Showing hidden files" / "Hiding hidden files"). Only the dot-prefix rule is
  used in the baseline; the macOS "hidden" file flag is not consulted.
- An entry whose stat fails (e.g. a broken symlink) is listed as a file with
  size 0 and no date (`--`).
- A folder that cannot be read (no permission, vanished) lists as empty; see
  "Empty and error states".
- ⌘R refreshes the active pane (for cloud folders it triggers a provider sync
  instead — cloud spec). Refresh also invalidates cached Column-view listings.

### Settings/persistence
- "Show hidden files": persisted preference, default **off**. No Settings
  toggle in the baseline; only the shortcut.

### Shortcuts
- ⇧⌘. show/hide hidden files; ⌘R refresh (both rebindable).

---

## View modes [core]

### Behaviour
- Four views per tab: **List**, **Icons**, **Columns**, **Gallery**.
- There is no outline/tree mode in the listing itself (no disclosure triangles
  on List rows). Folder trees live in the sidebar (spec 13 "Waterfall", and
  spec 40 F01). Spec 40 F22 adds a "flat view" (files of all subfolders) and
  F19 a search-results tab; both reuse the List view described here.
- Switch with ⌘1–⌘4, the toolbar buttons (or the folded view menu in narrow
  panes, spec 10), or the View menu.
- The view is remembered per tab and restored with the session. New tabs open
  in List view. A folder can have a view and sort of its own, which win over
  the tab's while it is shown (spec 40 F41).
- Switching to Gallery focuses the current focused item, or, if there is none,
  the first **file** in the folder, and starts loading its large preview.

### Shortcuts
- ⌘1 Icons, ⌘2 List, ⌘3 Columns, ⌘4 Gallery, as in Finder (rebindable).

---

## List view [core]

### Behaviour
- A column header row, then a virtualised list of 24 px rows (only visible
  rows are built, so 100,000-item folders scroll smoothly).
- Each row: 12 px padding left and right, then four cells:
  1. **Name** — an 18 px icon slot holding a 16 px icon, 8 px gap, the name
     (single line, ellipsis when too long; spec 40 F35 puts the ellipsis in
     the middle). Baseline: folder names use the
     accent colour and file names the primary text colour; **spec 40 F06**
     changes folder names to the normal text colour (follow F06; this applies
     to every view below that mentions accent-coloured folder names).
  2. **Kind** — muted text, ellipsis.
  3. **Date Modified** — muted text, ellipsis.
  4. **Size** — muted text, right-aligned.
  The rest of the row width is empty slack, so hover and selection colour the
  full width.
- Row states: hover → hover background; selected → selection background;
  pressed → selection background immediately (the action happens on release);
  the row targeted by an open right-click menu keeps the hover look while the
  menu is open. With **Alternate row colors** on, every second row has
  another colour (spec 40 F39).
- **".." row:** when the setting "Show '..'" is on (default), the folder has a
  parent, and no filter is active, the first row is "..": parent-folder icon,
  Kind "Directory", no size. Clicking it once goes up to the parent (always a
  single click, regardless of the double-click setting). Files can be dropped
  on it (moves them to the parent). Right-clicking it opens the background
  (empty-space) menu. It cannot be selected, dragged or renamed and is skipped
  by keyboard navigation, marquee and Select All.

### Column header
- Labels: **Name**, **Kind**, **Date Modified**, **Size**; small (12 px) muted
  text, 4 px vertical / 12 px horizontal padding, hairline border below. The
  Name label is indented to line up with the names (past the icon). Size is
  right-aligned.
- Clicking a label sorts by it (see Sorting). The active sort column shows its
  label in primary text with ▲ (ascending) or ▼ (descending) appended.
- Each label has a resize handle on its right edge: an 11 px wide grab zone
  centred on a 1 px strong-border line, resize cursor, selection-colour hover.
- Right-clicking the header offers the optional columns Date Created, Date
  Added, Date Taken, Dimensions, Duration and Pages (spec 40 F30) and Tags
  (F38), which follow Size.
- Dragging a label sideways moves its column; the header's menu puts the
  columns back (spec 40 F36).

### Column widths and fitting
- Preferred widths (per pane): Kind **165**, Date Modified **185**,
  Size **90**. **Name has no width of its own: it fills what is left**, unless
  the user makes the columns wider than the pane (below).
- Fitting into the available row width (pane width minus the 24 px row
  padding):
  - if Name would get at least **180 px** with the preferred widths, use them;
  - otherwise shrink Kind, Date and Size proportionally toward their minimums
    (**70**, **110**, **60**, or the preferred width if that is smaller) until
    Name reaches 180 px;
  - if even the minimums leave Name under 180 px, every column sits at its
    minimum (Name 180) and the list scrolls sideways.
- Dragging handles (widths start from what is on screen, so a squeezed column
  doesn't jump), described for the default order; spec 40 F36 has the rules
  for columns the user moved:
  - Name's right edge: trades width with Kind (dragging right widens Name by
    narrowing Kind);
  - Kind's or Date's right edge: the boundary follows the pointer; the column
    grows and its right neighbour shrinks by the same amount;
  - Size's right edge (the last column): dragging **left** widens Size (Name
    gives up the space), dragging right narrows it.
  - No preferred width can go below **50 px**, and Name not below 180 px.
- **Wider than the pane** ([#161](https://github.com/PendelinP/NotFinder/issues/161)):
  when the neighbour on the right has nothing left to give, dragging further
  right pushes it and the columns after it out of view, and the list scrolls
  sideways. So a long name can be read in full in a small window.
  - From then on Name has a width of its own, and no column is squeezed: a
    narrower pane only hides more of the row. In a pane with room to spare
    Name still fills what is left.
  - While the columns are wider than the pane, an edge changes only its own
    column and follows the pointer, as in Finder; also the last one, which
    then widens its column when dragged right.
  - Dragging left first brings the hidden columns back into view. Once
    everything fits, the neighbour gets the space again, and Name fills what
    is left, as before.
  - While a column gets narrower, a list that is scrolled sideways stays where
    it is until the button is released, so the edge stays under the pointer.
  - Compared folders never get wider than their pane (spec 44).
- Widths are per pane (resizing in one half of a split leaves the other alone).
  A new pane created by a split copies its source pane's widths. Widths are not
  persisted (each launch starts from the defaults).
- Columns are not reorderable and cannot be hidden in the baseline. "Date Created"
  exists as a sort key but not as a column. (Spec 40 F36 makes them
  reorderable, F30 and F38 add optional columns.)

### Horizontal scrolling
- Only when the columns are wider than the pane. Then a mostly-horizontal
  gesture (|dx| > 1.5 × |dy|) or ⇧ + wheel scrolls the header and rows
  sideways together; ordinary vertical scrolling never nudges them sideways.
- A horizontal scrollbar appears along the bottom of the list: a 12 px track,
  an 8 px tall rounded thumb (minimum 28 px long) 2 px above the bottom, in the
  text colour at low opacity (stronger while dragged or hovered). Drag the
  thumb; pressing the track jumps the thumb's centre to the pointer and keeps
  dragging.
- When the pane grows so that nothing overflows, the offset snaps back.

### Details & edge cases
- Pressing on a row's Kind/Date/Size area behaves like pressing empty space
  for marquee purposes (see Marquee); only the Name cell starts a file drag or
  accepts a drop into a folder.
- A filter replaces the rows with the filtered results (no ".." row, no group
  headers).

---

## Cell contents [core]

### Kind
Folder → "Directory". Files by extension (case-insensitive):

| Extensions | Kind |
|---|---|
| xlsx, xls, xlsm, xlsb | Microsoft Excel |
| docx, doc | Microsoft Word |
| pptx, ppt | Microsoft PowerPoint |
| pdf | PDF Document |
| txt, md, rtf, log | Text Document |
| csv, tsv | CSV File |
| jpg, jpeg | JPEG Image |
| png, gif, bmp, tiff, heic, webp, svg | `<EXT> Image` (extension upper-cased) |
| mp4, mov, avi, mkv, webm, m4v | `<EXT> Video` |
| mp3, wav, flac, aac, m4a, ogg | `<EXT> Audio` |
| zip, tar, gz, 7z, rar, bz2, xz, dmg | `<EXT> Archive` |
| rs, py, js, ts, tsx, jsx, c, cpp, h, hpp, go, java, rb, swift, zig, sh, json, toml, yaml, yml, html, css | Source Code |
| app (when it is a file, not a bundle) | Application |
| any other extension | `<EXT> File` |
| no extension | Document |

### Date Modified
- Local time, abbreviated month, day, four-digit year, 12-hour clock with
  AM/PM, day and hour not zero-padded, e.g. `Nov 7, 2026 9:05 AM`.
- `--` while metadata is loading or when the date is unknown.

### Size
- Files: decimal units (1 KB = 1000 bytes). Under 1000 bytes: whole bytes
  (`0 B`, `512 B`). Otherwise one decimal and the unit `KB`, `MB`, `GB` or
  `TB` (e.g. `2.5 KB`, `661.2 KB`, `1.0 GB`).
- Folders: the **total size of all regular files inside, recursively**:
  - computed in the background, only for local folders, only in List view, and
    only when the folder's row is first drawn (so only visible rows trigger
    work);
  - the walk includes hidden files, does not follow symlinks, and gives up
    after **400,000** entries (the folder then shows `--`);
  - `--` while computing; an empty folder shows `0 B`;
  - results are cached for up to 4,096 folders together with the folder's
    modification time; a total is dropped when that time changes or when a
    live change is seen anywhere inside the folder (spec 17), and recomputed
    when the row is drawn again.

---

## Sorting [core]

### Behaviour
- Sort keys: **None** (default), **Name**, **Kind**, **Date Modified**,
  **Date Created**, **Date Added** (spec 40 F30), **Size**; ascending or
  descending. Per tab, persisted with the session, or remembered for the
  folder (spec 40 F41).
- **None** = folders first, then files, each group by natural name ascending.
  It has no direction.
- **Name** = natural name order, **folders and files mixed**.
  **Keep Folders on Top** (off by default, for every tab; also in Settings ›
  General › Explorer) puts the folders before the files for this and every
  other key; both groups keep the order of the key.
- **Kind** = by the Kind label (case-insensitive), folders and files mixed
  (folders sort under "Directory").
- **Date Modified / Date Created / Date Added / Size** = by that value; items
  without a value sort first when ascending. Size sorts by each item's own byte size
  (folders by their small on-disk entry size, not by the computed total).
- Ties are always broken by natural name **A→Z**, even when the main order is
  descending, so equal items keep one stable order across reloads.
- **Changing the sort:**
  - clicking a column header: if it is already the sort key, flip the
    direction; otherwise switch to it, ascending;
  - the toolbar's Sort button opens a "Sort By" menu at the pointer (minimum
    180 px wide): None, Name, Kind, Date Modified, Date Created, Date
    Added, Size. The current key is marked (• for None, ▲/▼ for the others,
    accent colour).
    Choosing the current key flips its direction; choosing another selects it
    ascending. Below a separator: **Keep Folders on Top** and **Group by
    Kind**, each with a check mark when on.
  - there is no way back to None from the header; use the menu.
- An active filter is re-applied after a sort change.

### Natural name order
- Case-insensitive (the name is case-folded first).
- Runs of digits compare by numeric value: `file2` < `file10`.
- Leading zeros only break ties between otherwise equal names: `a01` < `a1`,
  yet `a1b` < `a01c`.
- Everything else compares by character code point; accents are not folded
  (`é` sorts after `z`).
- Names that fold to the same text (`Readme` / `README`) are ordered by their
  exact original spelling so the order is deterministic.

### Details & edge cases
- Column view ignores the tab's sort (always None order) and the Sort button
  is disabled there (spec 10).

---

## Group by Kind [nice]

### Behaviour
- A global toggle (Sort By menu › Group by Kind) that applies to every tab and
  pane, in **List view only**, and only while no filter is active.
- Items are split into sections in this fixed order: **Folders, Images,
  Videos, Audio, Office, PDF, Text & Code, Archives, Apps & Installers,
  Other**. Empty sections are omitted. Inside a section the current sort order
  is kept.
- When sorting by Kind descending, the section order is reversed.
- Each section starts with a 24 px header row: the section name in primary
  text, then "N item(s)" in muted text, small font, on a faint band (border
  colour at about 33 % opacity). Sections after the first are preceded by one
  empty 24 px spacer row.
- Header and spacer rows can't be selected, are skipped by the marquee, and
  are not drop targets.

### Details & edge cases
Section membership by extension (case-insensitive); all folders go to
Folders. (With spec 40 F23, packages are files, so `.app` bundles land in
Apps & Installers and `.pages`/`.numbers`/`.key` documents in Office.)
- Images: jpg, jpeg, png, gif, bmp, tiff, tif, heic, heif, webp, svg, ico
- Videos: mp4, mov, avi, mkv, webm, m4v, wmv, flv
- Audio: mp3, wav, flac, aac, m4a, ogg, aiff, wma, opus
- Office: doc, docx, xls, xlsx, xlsm, xlsb, ppt, pptx, odt, ods, odp, pages,
  numbers, key
- PDF: pdf
- Text & Code: txt, md, rtf, log, csv, tsv, rs, py, js, ts, tsx, jsx, c, cpp,
  h, hpp, go, java, rb, swift, zig, sh, json, toml, yaml, yml, html, css
- Archives: zip, tar, gz, 7z, rar, bz2, xz
- Apps & Installers: app, dmg, pkg (files)
- Other: everything else

### Settings/persistence
- Persisted preference, default **off**.

---

## Icon view [core]

### Behaviour
- A virtualised grid. Each cell is **108 px** wide with 8 px padding, rounded
  corners: a **52 px** icon centred in a 56 px tall area, 4 px gap, then the
  name in small (12 px) text on a single line with an ellipsis. Folder names
  are accent-coloured. These are the sizes for the default icon size; see
  "Icon size" below.
- Columns = floor(list width / cell width), at least 1 (width treated as at
  least 240 px). Each grid row has 8 px side padding.
- Cell states match list rows (hover, selected, pressed, menu target).
- Click, ⌘-click, ⇧-click, double-click and right-click behave as in List
  view. Pressing a cell and moving starts a file drag (spec 15). Folder cells
  accept drops (highlighted with the selection colour while hovered by a drag).
- No ".." cell, no column header, no group sections.

### Details & edge cases
- Icons are file-type icons (see Icons), not content thumbnails, in the baseline.
- No marquee selection in Icon view in the baseline; pressing empty space does
  nothing (selection is kept). Right-clicking empty space does nothing in the
  baseline. *Recommended [important]:* support the marquee and the background
  menu here as in List view.
- Inline rename has no visible field in this view in the baseline (see Inline
  rename).

### Icon size [nice]
- Icons can be **32 to 128 px**, 52 by default. A cell is 56 px wider than its
  icon but never narrower than 108 px, so names have at least the room they
  have at the default size, and 40 px taller. The name stays 12 px; the cloud
  badge grows with the icon (11 to 24 px).
- Ways to change it:
  - the slider in the status bar (spec 14), in steps of 4 px;
  - ⌘= (or ⌘+) and ⌘−, or View › Zoom In and Zoom Out: through 32, 40, 52,
    64, 80, 96, 112 and 128 px;
  - ⌘0, View › Reset Zoom or a double-click on the slider: back to 52 px.
- The zoom shortcuts are shared with the PDF preview (spec 32 §4.2): while the
  inspector shows a PDF they zoom that. Only without one, and in Icon view,
  they change the icon size.
- What the user looks at stays in its place: the focused item if it is in
  view, else the first item in view. Moving the slider back and forth ends
  where it started. A marquee in progress ends.
- Marquee, arrow and page keys, inline rename, file drags and the tag picker
  work the same at every size. The picture under the pointer during a file
  drag stays 48 px.
- There is no pinch-to-zoom: GPUI 0.2 doesn't pass the gesture on.
- Persisted preference (`listing.icon_size`), one for all folders, tabs and
  panes.

---

## Column view [important]

### Behaviour
- Cascading (Miller) columns, left to right. The first column lists the tab's
  current folder; each further column lists the folder selected in the column
  before it.
- Each column is **230 px** wide with a hairline border on its right, 4 px
  vertical padding, scrolls vertically on its own (with a slim, non-interactive
  scroll indicator), and rows of 24 px: 16 px icon, 8 px gap, name (folders in
  accent, ellipsis), and a dim "›" at the right end of folder rows.
  **Spec 40 F35** makes the columns resizable (drag or double-click their
  right edge; optionally fitted to their names) and shortens long names in
  the middle.
- **Click a folder:** columns to its right are discarded, a new column for it
  opens to the right, it becomes the selected and focused item.
- **Click a file:** columns to its right are discarded, it becomes the only
  selection and the focused item (preview/inspector update).
- **Double-click a folder:** makes it the tab's current folder (a normal
  navigation; history entry; the columns restart from it).
- **Double-click a file:** opens it.
- **⌘-click:** toggles the item in the selection without opening columns or
  closing columns to its right.
- **⇧-click:** selects the range between the focused item and the clicked item
  **within that column**; columns to the right of that column close.
- **Preview column:** when "Preview in Column view" is on (the default, as in
  Finder; ⇧⌘P toggles it in this view) and the focused item is a local file, a
  last column fills the remaining width (at least 320 px) with that file's
  preview, sidebar background, 16 px padding; the side inspector is hidden in
  this view.
- The row of columns scrolls horizontally when wider than the pane.

### Keyboard
- ↑ / ↓ move within the focused column (selecting a folder opens its column).
- → moves into the selected folder's column and selects its first item.
- ← moves focus back to the previous column (selection unchanged).
- Home/End/PgUp/PgDn and ⇧-arrow extension do not apply in Column view.

### Details & edge cases
- Always sorted folders-first by natural name; the Sort button is disabled.
- Columns show names, icons and tag dots (spec 40 F38), so they use the cheap
  (no-stat) listing. The tags follow in a second pass; re-reading a column
  waits for both, so its dots don't blink.
  Listings are cached for up to 64 folders; a cached column stays visible while
  it is re-read after a change.
- Every open column folder is watched for live changes (spec 17).
- Paste targets the folder of the focused column; New Folder targets the
  tab's current (first-column) folder.
- In the baseline the view does not scroll automatically to reveal a newly opened
  column. *Recommended [important]:* scroll so the newest column (or the
  preview column) is fully visible. The preview column scrolls into view when
  it appears, but not in a pane too narrow to show it next to the column with
  the file.
- No ".." row, no marquee, no file drag from columns, no drop targets, and no
  visible inline-rename field in the baseline. The filter does not affect columns.
- The status bar counts refer to the first column's folder.

---

## Gallery view [important]

### Behaviour
- Top area (fills the height above the filmstrip, 16 px padding): the focused
  item's large preview, centred on a white rounded card (8 px padding, at most
  600 × 600 px) so documents stay readable; the image is fitted inside
  560 × 560 px keeping its aspect ratio.
  - The preview is a Quick Look thumbnail (QuickLookThumbnailing, in process)
    up to 1200 px on its long side, requested about 120 ms after the focus
    settles (so holding an arrow key doesn't render every item) and cached.
  - Until it is ready, or if Quick Look can't produce one, the item's 128 px
    file-type icon is shown.
  - With nothing focused, muted text "Select an item".
- **Filmstrip** along the bottom: 108 px tall, sidebar background, hairline
  border on top, scrolls horizontally. Each item is 80 px wide: a 44 px icon
  (with the cloud badge, see Icons) above the name in small muted text,
  ellipsis. Selected items have the selection background; hover background.
- Filmstrip clicks: click selects and focuses; ⌘-click toggles; ⇧-click range;
  double-click opens (folders navigate).
- ↑ / ↓ (and Home/End/PgUp/PgDn) move the focus through the items in folder
  order.

### Details & edge cases
- The filmstrip shows at most the first **400** items of the folder.
- In the baseline the filmstrip ignores the filter and does not scroll to keep the
  focused item visible. *Recommended [important]:* keep the focused item
  scrolled into view, and let ← / → move the focus (they do nothing in the
  baseline).
- No context menu, drag or drop in Gallery in the baseline.
- The inspector's preview part is suppressed in Gallery (with Preview on,
  Information can still show).

---

## Icons and badges [important]

### Behaviour
- File icons are the real macOS icons from NSWorkspace, fetched **once per
  file extension** (all `.png` files share one icon) and cached. Files without
  an extension use the generic document icon. All folders use the generic
  folder icon (baseline: packages too; spec 40 F23 gives apps and other
  packages their own icons, cached per app path).
- Icons are prepared in the background for the file types in every visible
  pane's current listing, one type at a time, so scrolling stays smooth. Until
  a type's icon is ready, the generic document icon is shown. The generic
  folder and document icons are prepared synchronously at startup so the first
  paint never shows placeholders.
- An optional icon pack (appearance spec) overrides icons by extension, plus
  the generic folder and document icons.
- **Cloud badge** (List view and Gallery filmstrip): files inside a cloud
  storage folder that are online-only placeholders (the kernel's "dataless"
  file flag) get a small circular badge at the icon's bottom-right corner
  (11 px in List view, 16 px in the filmstrip): a white ▾ on blue; while a
  download or eviction is in progress, on amber. A ring in the background
  colour separates it from the icon. Local files have no badge.

### Details & edge cases
- Sizes: 16 px in List and Column view, 32 to 128 px in Icon view (52 px by
  default), 44 px in the filmstrip, 128 px as the Gallery fallback.
- Icon view's icons are rendered at 32, 52, 72, 96 and 128 px (twice that in
  pixels). Sizes in between are scaled down from the next larger one, so
  moving the slider doesn't render every icon for every step. Until a size is
  ready, the closest one there is stands in.
- Icons above 16 px have a budget of 96 MB: beyond it, those not drawn for the
  longest time are dropped, but never one that is on screen.
- Content thumbnails in the listing (Icon view showing image contents) are not
  in the baseline. *Recommended [nice]:* Quick Look thumbnails for images, videos
  and PDFs in Icon view, generated off-thread and cached.

---

## Selection model (mouse) [core]

### Behaviour
Each tab has a **selection** (a set of items) and a **focused item** (the
anchor used for ⇧-ranges, keyboard movement, rename, Open, and what the
inspector shows).

- **Click a file:** it becomes the only selected item and the focused item.
  Any inline rename is cancelled.
- **Click a folder:** by default opens it immediately (navigates the tab).
  With the setting "Double-click to open folders" on, a single click selects
  and focuses it like a file, and a double-click opens it.
- **Double-click a file:** opens it (see Opening items).
- **⌘-click:** toggles the item in or out of the selection. If it was added it
  becomes the focused item; removing it leaves the focus where it was.
- **⇧-click:** selects the contiguous range (in display order) between the
  focused item and the clicked item, replacing the selection. If there is no
  focused item in the current list, only the clicked item is selected. After a
  ⇧-click the clicked item becomes the focused item (so a second ⇧-click ranges
  from it).
- **Click empty space** (List view): clears the selection and the focused item
  (this is the start of a marquee, see below).
- **Right-click** an item: opens the context menu without changing the
  selection. If the item is part of a multi-selection the menu acts on the
  whole selection, otherwise on that item only.
- **Right-click empty space** (List view): opens the background menu (New
  Folder, Paste, …; context-menu spec).
- Selection and focus are kept when the folder is re-listed (spec 17) and
  cleared on navigation.

### Details & edge cases
- *Edge case to guard:* with single-click-opens-folders, the second click of a
  double-click on a folder lands on whatever row of the newly opened folder is
  now under the pointer. That second click must not open, navigate or select
  that row. (The baseline does not guard against this.)
- *Edge case:* ⇧-click in the baseline moves the focused item to the clicked item;
  Finder keeps the original anchor. Either is acceptable; the baseline behaviour is
  described above.
- The focused item can exist without a selection (after Esc).

### Settings/persistence
- "Double-click to open folders": persisted, default **off** (a single click
  opens folders).

---

## Marquee (rubber-band) selection [important]

### Behaviour
- **List view only.** Pressing the left button on empty list space, or on a
  row's Kind / Date / Size area (anywhere except the Name cell), starts a
  marquee. Presses with ⌘ or ⇧ held do not start one.
- On press the selection and the focused item are cleared and any rename is
  cancelled.
- While dragging, a rectangle with a 1 px accent border and accent fill at
  about 13 % opacity is drawn between the press point and the pointer.
- Selected = every item row whose vertical extent intersects the rectangle's
  vertical span; the horizontal position does not matter. The ".." row and
  group header/spacer rows are never selected.
- The press point is anchored to the **content**, not the window: if the list
  scrolls under the marquee (wheel, trackpad, auto-scroll) the anchored edge
  scrolls with the content and the selection is recomputed against the live
  scroll position.
- **Auto-scroll:** once the pointer has moved more than 8 px from the press
  point, holding it within **28 px** of the list's top or bottom edge (or
  beyond) scrolls the list in that direction, about every 16 ms, at a speed
  proportional to the distance into or past the edge zone: from 2 px per step
  at the zone boundary up to 28 px per step far past it. It keeps scrolling
  while the pointer is still. It stops at either end of the list.
- On release, if no item is focused, the last selected item in display order
  becomes the focused item (so Return, the inspector and ⇧-extension have a
  target).

### Details & edge cases
- A marquee that moved more than 6 px swallows the row click that would
  otherwise fire on the same mouse-up, so the fresh multi-selection is not
  replaced by the row under the pointer. A press and release without movement
  still clicks through (e.g. on the ".." row it navigates up).
- Starting a file drag (spec 15) cancels a pending marquee.
- Updating the selection must only touch the rows covered by the rectangle,
  not the whole folder, so marquees stay fast in huge folders.

---

## Keyboard navigation and selection [core]

### Behaviour
These keys act on the active pane when no text field, dialog or menu has the
keyboard:

- **↑ / ↓** (List, Gallery): move the focus one item up/down and make it the
  only selection. **← / →** do nothing in these views.
- **Arrows in Icon view:** ← / → move by one cell, ↑ / ↓ by one grid row.
- **Arrows in Column view:** see Column view.
- With no focused item, the first arrow press selects the first item.
- Movement stops at the first/last item (no wrap-around).
- **Home / End:** first / last item. **Page Up / Page Down:** one page, where a
  page is the number of rows that fit in the viewport minus one (at least 1);
  in Icon view a page is that many grid rows times the column count.
- **⇧ + arrows / Home / End / Page keys:** extend the selection. The item
  focused when the extension started is the pivot; the selection becomes the
  contiguous range from the pivot to the new focus position (so going back
  toward the pivot shrinks it). Any plain arrow press or mouse action forgets
  the pivot. (Not in Column view.)
- After every keyboard move the focused item is scrolled to the middle of the
  view, the overlay scrollbar flashes, and the inspector/preview follow.
- **Esc:** clears the selection (the focused item stays).
- **⌘A:** selects every item currently displayed (respecting the filter;
  never the ".." row).
- Keyboard navigation takes over from the mouse: after an arrow/Home/End/Page
  key, Return no longer targets the item under the pointer until the pointer
  enters a row again (see Point-and-rename).

### Details & edge cases
- In a filtered list, keyboard movement walks the filtered results in their
  displayed order.
- In grouped List view, movement follows display order across sections.

### Shortcuts
- See the summary at the end.

---

## Type-to-filter [important]

### Behaviour
- Typing a printable character (no ⌃/⌥/⌘; ⇧ allowed) in the listing opens the
  pane's filter with that character already typed and narrows the list at
  once. Space is never captured this way. Keys bound to commands (for example
  F2, or `/` which opens an empty filter) run their command instead.
- NotFinder has no Finder-style "type to jump to name" selection; typing
  always filters.
- While the filter is open:
  - the filter box replaces the "Filter" pill in the pane's bottom-right
    corner and receives all typing;
  - **Return** opens the top result (navigates into a folder, opens a file)
    and closes the filter;
  - **Esc** closes the filter and shows the full listing again;
  - ↑/↓ do not move through results in the baseline. *Recommended [important]:* let
    ↑/↓ move the focus through the filtered results without leaving the filter
    field.
- Navigating to another folder closes the filter.

### Details & edge cases
- Query syntax (operators such as kind:, ext:, size:, date:, tag:, content:),
  matching and ranking are in the filter spec. Ranking: with the default sort
  and plain text, results are ordered by match quality; with a column sort or
  operators only, the list order is kept.

### Settings/persistence
- "Filter button" (show the always-visible "Filter" pill): persisted, default
  on. `/` and typing work either way.

### Shortcuts
- `/` open filter; any printable character opens it pre-filled.

---

## Opening items [core]

### Behaviour
- **Folder:** navigates the same tab into it (history entry).
- **File:** opened with its default application through Launch Services
  (equivalent to `open <path>`).
- **Finder alias of a folder:** NotFinder goes to that folder, as with a
  symlink, wherever it is now ([#143](https://github.com/PendelinP/NotFinder/issues/143)).
  In the list it stays a file: it takes a double-click, and "Open folder in
  new tab" doesn't know it. Aliases of files and packages open in their app.
  If the folder is gone or on a drive that isn't connected, macOS takes over
  as before: it connects to the server or says that the original is missing.
- **Archive** (a suffix Extract Here understands, spec 20) on this Mac,
  when its default app is Archive Utility (or it has none): extracted in
  place with Extract Here instead; ⌘Z undoes it. The new folder is
  selected wherever a pane shows the archive's folder (in Column view, in
  the column that lists it). From Recents or search results, when no pane
  shows that folder, the tab goes to it with the new folder selected
  (Back returns). An encrypted zip asks for its password (spec 20). If
  extracting fails (a read-only folder), the archive goes to its default
  app after all. Another default
  app (Keka, The Unarchiver, …) opens it as before. File › Open in the
  menu bar is the same as ⌘O or ⌘↓; Context menu › Open always uses the default
  app. Opening the same archive again while it is extracted, or within a
  second after (the third click of a triple-click, key repeat), does
  nothing. An archive extracted this way doesn't count as opened for
  Recents (Spotlight's last-opened date only changes when an app opens it).
- **Application bundle (.app):** launched (see Package handling).
- **Remote file:** downloaded to ~/Downloads, then opened (remote spec).
- How to open:
  - **Double-click** a file (List, Icons, Gallery filmstrip, Columns).
  - **Click** a folder (single click by default; double-click when "Double-click
    to open folders" is on). In Column view a single click opens a column
    instead and a double-click navigates.
  - **⌘O** or **⌘↓** opens the focused item.
  - **Return**, only when the setting "Return opens items" is on: opens the
    focused item (never the item under the pointer). With the setting off,
    Return renames (see Inline rename).
  - **⌘↩** opens the focused folder in a new tab, **⇧⌘↩** in a new window.
  - Context menu › Open / "Open N Items" (multi-selection opens each item
    through Launch Services).
- **Quick Look:** Space or ⌘Y shows the system Quick Look panel for the
  selection (or the focused item), via the system Quick Look tool. Local items
  only; on servers and phones these keys show or hide the Preview.
- **⇧⌘P** or ⇧Space shows or hides the inspector, in Column view the preview
  column (it toggles the persisted setting of either), and loads the focused
  item's preview when turned on. The Windows Explorer preset has other keys for both (35 §4).

### Details & edge cases
- ⌘O / ⌘↓ / Return-open act on the focused item only, not on a multi-selection.
- Opening a folder that no longer exists does nothing.

### Settings/persistence
- "Return opens items": persisted, default **off** (Return renames, Finder
  style; F2 always renames).
- "Double-click to open folders": persisted, default **off**.

---

## Package handling [important]

> **Superseded by spec 40 F23 ("Apps and other packages behave like
> files").** Build F23. The text below records the baseline only, so the
> difference is clear.

### Behaviour (baseline)
- On disk, application bundles are folders, and NotFinder lists them like
  folders: generic folder icon, accent-coloured name, Kind "Directory", sorted
  and grouped with folders.
- **Open** (double-click as a file would, ⌘↓, Return when "Return opens
  items" is on, context menu Open) **launches** an `.app` instead of entering
  it.
- Context menu on an `.app`: **Show Package Contents** navigates into the
  bundle.
- Other package types (`.bundle`, `.pages`, `.rtfd`, `.photoslibrary`, …) are
  treated as plain folders.

### Details & edge cases
- In the baseline, a plain single click on an `.app` in List or Icon view (with the
  default single-click-opens-folders behaviour) navigates **into** the bundle,
  like any folder. *Recommended:* treat a single click on an `.app` as
  select-only and launch it on double-click, so the only way into a bundle is
  Show Package Contents.
- *Recommended [nice]:* show the bundle's own icon (NSWorkspace) for `.app`
  bundles and other packages instead of the generic folder icon, and Kind
  "Application".

---

## Inline rename [core]

### Behaviour
- **Start:** F2 (renames the focused item), Return (when "Return opens items"
  is off), context menu › Rename, or automatically after New Folder / New File
  (the new item is revealed, selected, and its name field opened).
- **Point-and-rename:** Return renames the item **under the mouse pointer**
  first, if the pointer is over a row of the active listing whose item still
  exists in that pane's current folder; otherwise the focused item. F2 always
  uses the focused item.
- The name cell turns into a text field: app background, 1 px accent border,
  4 px inner padding, the full name **selected** (including the extension),
  primary text. Selected text has an accent highlight at about 40 % opacity.
  With no selection a static 1.5 × 14 px caret is drawn (no blinking).
- The field stays inside the Name column; a name longer than the column
  scrolls so the caret stays visible (text before the caret clips first).
- **Editing keys:** ← / → by character; ⌥← / ⌥→ by word (only letters and
  digits form words; `_ - . /` and spaces are boundaries); ⌘← / ⌘→ to the
  start/end; ⇧ with any of these extends the selection; ⌘A selects all; ⌘C
  copies the selection (or the whole text); ⌘X cuts the selection; ⌘V pastes
  (trimmed); ⌫ / ⌦ delete; macOS text input (dead keys, accents, input
  methods) works.
- **Validation (live):** while the text is invalid, the field border and text
  turn red (#EF4444) and a pill appears at the bottom-centre of the pane, 16 px
  above the bottom edge (surface background, red border, shadow, a ⚠ and a
  short message). Reasons:
  - the name contains "/";
  - the name contains ":";
  - the name is "." or "..";
  - the name is longer than 255 bytes;
  - another item in the folder already has this name (a case-only change of
    the item's own name is allowed).
- **Commit:** Return. If the text is invalid, Return does nothing (the field
  stays open with the reason showing). If the trimmed text is empty or equal to
  the current name, the rename is simply closed. Otherwise the item is renamed
  without ever replacing an existing item (exclusive rename; case-only changes
  are handled), the action is added to Undo (⌘Z), the selection and focus
  follow the new name, and the folder re-lists.
- **Cancel:** Esc, or any click elsewhere (another row, empty space, starting a
  marquee), opening a context menu, or navigating. Cancelling discards the
  edit; for a just-created "untitled folder"/"untitled file" the default name
  stays.

### Details & edge cases
- A row being renamed can't be dragged.
- Only one rename is active at a time, and the field is shown only in the pane
  that started it.
- In the baseline the field is drawn **only in List view**; in Icon, Column and
  Gallery views the rename state exists (typing and Return still work, and the
  error pill shows) but no field is visible. *Recommended [important]:* show
  the same field in place of the item's label in Icon view (below the icon) and
  Column view, and switch Gallery to rename in the filmstrip.
- Remote (SFTP) renames run over the connection (remote spec).
- *Recommended [nice]:* select only the base name (without the extension) when
  the field opens, like Finder; the baseline selects the whole name.

### Shortcuts
- F2 rename (rebindable); Return rename (fixed, unless "Return opens items").

---

## Scrolling [core]

### Behaviour
- Vertical scrolling with wheel or trackpad (with momentum). The List view's
  list scrolls vertically only; sideways gestures go to the horizontal column
  scroller (see List view).
- **Overlay scrollbar** (List and Icon view), macOS style:
  - an 8 px wide fully rounded thumb, 2 px from the right edge, at least
    28 px tall, sized viewport/content;
  - coloured with the text colour at about 20 % opacity (about 33 % on hover,
    40 % while dragged), so it works on light and dark themes;
  - visible while scrolling and for **1.0 s** after the last scroll, then fades
    out over **0.35 s** (ease-out) and disappears;
  - keyboard navigation and marquee auto-scroll also show it;
  - dragging the thumb scrolls proportionally (the drag continues when the
    pointer leaves the thumb); releasing it counts as the last scroll for the
    fade timer;
  - hidden when everything fits.
  - There is no track-click paging in the baseline.
- Revealing an item (keyboard move, reveal after "enclosing folder", reveal of
  a newly created item, external open of a file) scrolls it to the **middle**
  of the view.
- Column view columns, the Gallery filmstrip and the breadcrumb scroll natively
  (static indicators only).

### Details & edge cases
- Navigating to another folder starts at the top (see spec 11 note).
- A refresh of the same folder keeps the scroll position.

---

## Point-and-rename hover tracking [nice]

### Behaviour
- NotFinder tracks which list row or icon cell the pointer is over (per pane).
  Return then renames that item (see Inline rename) even when nothing is
  selected.
- The hover target is ignored if it belongs to a different folder than the
  pane now shows, or the item no longer exists.
- Any arrow/Home/End/Page key clears the hover target until the pointer enters
  a row again.

---

## Empty and error states [important]

### Behaviour (baseline)
- An empty folder shows an empty list (only the ".." row when enabled). There
  is no placeholder text.
- A folder that cannot be read (no permission, removed) also shows an empty
  list with no message.
- No loading indicator is shown while a slow folder loads (the list stays empty
  or shows the previous rows).

### Recommended additions [nice]
- A centred muted hint in the pane body: "Folder is empty" for an empty readable
  folder; "Can't read this folder" (with the reason, e.g. permission denied)
  when listing fails.
- If the current folder disappears, navigate the tab to its nearest existing
  ancestor.

---

## Keyboard & mouse summary

Shortcuts marked *(R)* are rebindable in Settings › Keybindings (the macOS
preset's defaults are shown; the Windows Explorer preset is in the
keybindings spec and 00-decisions #13); the others are fixed. They act on the active pane's active tab when no
text field, dialog or menu has the keyboard. "Focused item" = the anchor item.

### Navigation
| Keys | Action |
|---|---|
| ↑ / ↓ | Move focus and selection (List, Gallery, Columns); one grid row in Icons |
| ← / → | One cell in Icons; previous/next column in Columns; nothing in List/Gallery |
| Home / End | First / last item (not Columns) |
| Page Up / Page Down | One page (not Columns) |
| ⇧ + ↑↓←→ / Home / End / PgUp / PgDn | Extend selection from the pivot (not Columns) |
| ⌘[ *(R)* | Back |
| ⌘] *(R)* | Forward |
| ⌘↑ *(R)* | Enclosing folder, then select the folder you came from |
| ⌫ | Enclosing folder (same as ⌘↑) |
| ⇧⌘G *(R)* | Go to folder (edit the path) |
| ⇧⌘H / ⇧⌘D / ⌥⌘L / ⇧⌘O / ⇧⌘A *(R)* | Home / Desktop / Downloads / Documents / Applications |
| ⌘O, ⌘↓ *(R)* | Open focused item |
| ⌘↩ / ⇧⌘↩ *(R)* | Open focused folder in a new tab / window |
| Return | Rename item under pointer, else focused item (or open, with "Return opens items") |

### Selection
| Keys | Action |
|---|---|
| ⌘A *(R)* | Select all displayed items |
| Esc | Clear selection |
| any printable character | Open the filter pre-filled with it |
| / *(R)* | Open the filter |

### Views, sort, display
| Keys | Action |
|---|---|
| ⌘1 / ⌘2 / ⌘3 / ⌘4 *(R)* | Icons / List / Columns / Gallery |
| ⇧⌘. *(R)* | Show / hide hidden files |
| ⌘R *(R)* | Refresh (sync for cloud folders) |
| Space, ⌘Y *(R)* | Quick Look |
| ⇧Space, ⇧⌘P *(R)* | Show / hide the Preview inspector |
| ⌥↑ / ⌥↓ *(R)* | Scroll the preview up / down |
| ⌘= / ⌘− / ⌘0 *(R)* | Zoom in / out / reset: the PDF in the preview, else the icons in Icon view |

### Items (details in the file-operations spec)
| Keys | Action |
|---|---|
| F2 *(R)* | Rename focused item |
| ⇧⌘R *(R)* | Rename selected items (batch) |
| ⇧⌘N *(R)* | New folder (then rename it) |
| — *(R, unbound)* | New file, Copy path, Make alias, Make symlink, Compress, Reveal in Finder |
| ⌘D *(R)* | Duplicate |
| ⌘C / ⌘X / ⌘V *(R)* | Copy / cut / paste files |
| ⌥⌘V *(R)* | Paste as move |
| ⌘⌫ *(R)*, ⌦ (fn⌫) | Move to Trash (never asks; undoable, see 00-decisions #3) |
| ⌥⌘⌫ *(R)* | Delete immediately (with confirmation) |
| ⌘Z / ⇧⌘Z *(R)* | Undo / redo last file operation |
| ⌘I *(R)* | Get Info |
| ⇧⌘S *(R)* | Share… |

### Tabs, panes, app
| Keys | Action |
|---|---|
| ⌘T / ⌘W *(R)* | New tab / close tab |
| ⌘N / ⇧⌘W *(R)* | New window / close window |
| ⌃⇥ / ⌃⇧⇥ *(R)* | Next / previous tab |
| ⌥⇥ *(R)* | Switch active pane |
| ⌘P *(R)* | Command palette |
| F1 *(R)* | Keyboard shortcut reference |
| ⌘, | Settings |
| ⌘Q | Quit |

### Mouse and trackpad
| Gesture | Action |
|---|---|
| Click file | Select it (only) and focus it |
| Click folder | Open it (or select, with "Double-click to open folders") |
| Double-click file / app | Open / launch |
| Double-click folder (Columns, or with the double-click setting) | Open |
| ⌘-click | Toggle in selection |
| ⇧-click | Select range from the focused item |
| Click ".." row | Go to parent |
| Press empty space / non-name cells and drag (List) | Marquee selection (auto-scrolls near edges) |
| Click empty space (List) | Clear selection |
| Press an item and move 6 px | Drag the item (or the whole selection if it is selected) to another folder, pane or app (spec 15) |
| Right-click item | Context menu for it (or the selection it belongs to) |
| Right-click empty space (List) | Background menu |
| Click column header | Sort by it / flip direction |
| Drag column header edge | Resize column |
| Drag column header label sideways | Move the column (spec 40 F36); Esc cancels |
| Back / forward button of the mouse | Back / forward in the tab's history (spec 11) |
| Two-finger vertical scroll | Scroll the list |
| Two-finger horizontal scroll, or ⇧ + wheel | Scroll the columns sideways (List view, only when they overflow) |
| Drag the scrollbar thumb | Scroll |
| Hover a row + Return | Rename that row |
