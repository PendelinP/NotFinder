# 32 — Preview pane and inspector

Behavioural spec for the right-hand inspector (Preview and Information), how
it follows the selection, every preview type, the Get Info dialog, and
QuickLook integration.

App modules: `preview/` (`mod.rs`, `text.rs`, `markdown.rs`, `media.rs`,
`pdf.rs`, `quicklook.rs`) and `inspector.rs`; platform calls in `nf-macos`.
All content building runs off the main thread.

---

## 1. The inspector panel [core]

### Behaviour

* A resizable panel on the right edge of the main window, beside the panes.
  It contains, top to bottom: a **header**, the **preview**, and the
  **Information** section (if Information is on).
* Two settings control it, both **off by default** (Settings › General ›
  Inspector). Column view has a preview switch of its own (section 9).
  * **Preview** — show the inspector with a preview of the focused item. It is
    the switch for the whole panel, so ⇧⌘P always shows or hides it;
  * **Information** — add the focused item's details below the preview. It
    never shows the panel on its own
    ([#100](https://github.com/PendelinP/NotFinder/issues/100)).
* **Preview folders** (on by default) decides what the preview of a folder is:
  a list of its contents, or only its icon (4.6). The panel stays either way,
  so the file list keeps its width between files and folders, ⇧⌘P always has
  something to show or hide, and a folder's details and tags stay in reach
  ([#128](https://github.com/PendelinP/NotFinder/issues/128)).
* **View › Show/Hide Information** hides the details if they show. Otherwise it
  shows them, and turns Preview on as well if that is off, so that the command
  always does something.
* The inspector is shown when all of these hold:
  * Preview is on;
  * the active tab shows files: every kind of tab but Settings;
  * the active tab is not in Column view — there the preview is shown as the
    last column instead (section 9);
  * the active tab's folder isn't being compared. A comparison starts without
    the inspector, and ⇧⌘P shows it for that comparison only (spec 44).
* It shows the **focused item** (the item last clicked or reached with the
  keyboard). **Without one it stays open** and shows the folder the tab is in:
  its header, its icon in place of the preview, whatever Preview folders says
  (its contents are right beside it), and its Information. A panel that came
  and went with the focus would change the width of the file list with every
  click into empty space and every folder that is opened; in Icon view the
  icons would wrap differently, so that the next click on the same spot hits
  another item
  ([#128](https://github.com/PendelinP/NotFinder/issues/128)).
  * **Keep open without a selection** (on by default) turned off closes the
    inspector instead, until an item is focused again, for everyone who would
    rather have the room
    ([#108](https://github.com/PendelinP/NotFinder/issues/108)). This goes for
    every view and for comparisons, too.
  * ⇧⌘P and Show/Hide Information have nothing to show or hide then while
    nothing is focused. A notice says what happened: "The preview is on.
    Select a file to see it." or "The preview is off."
  * A folder on a server or phone shows its name and icon only.
  * Where the tab is in no folder (search results, Recents, the Trash, Disk
    Usage, Duplicates), and when the folder can't be opened, the panel says
    **"Nothing selected"**, muted and centred.
* In Gallery view the Preview part is suppressed (Gallery shows its own large
  preview); the inspector still appears if Information is on as well.
* It follows the **active pane's active tab**. Navigating to another folder
  clears the focused item, so the inspector shows that folder until something
  is focused again.

### Layout

* Background: theme **sidebar** colour; 1 px **border** on its left edge;
  16 px padding; 12 px gaps between header, preview and Information.
* Width: default **380 px**. A 6 px grip straddles the left edge (resize
  cursor; accent tint on hover, stronger while dragging). Dragging resizes:
  moving left widens. Clamped to **260–1,100 px**. Double-clicking the grip
  resets to 380 px.
* **Header**: the item's 36 px icon, then its name (semibold, truncated) and,
  below it, a muted line "Kind · Size · Modified" (size omitted for folders).
  The name of the root folder is shown as "Macintosh HD".
* **Information section**: a small uppercase muted section title
  "INFORMATION", then label/value rows (section 6).

### Settings/persistence

* The Preview, Keep open without a selection, Preview folders, Preview in
  Column view and Information toggles: persisted preferences (34). Up to
  0.1.32 Information showed the panel without Preview, too. Settings from then
  with only Information on get Preview turned on once, so that the panel
  doesn't disappear with the update (`inspector.information_needs_preview`
  marks settings that are past this).
* Inspector width: persisted with the window session (restored on launch,
  clamped to 260–1,100).

---

## 2. How the preview follows the selection [core]

### Behaviour

* Focusing an item (click, ⌘-click that adds it, ⇧-click target, arrow keys,
  Home/End/PgUp/PgDn, reveal after a palette jump) makes it the inspector's
  subject immediately; the header updates at once.
* Preview content is built in the background:
  * A request is **debounced by 75 ms**; if another item is focused before it
    fires, only the newest request proceeds (holding an arrow key must not
    build a preview for every row passed).
  * Only the newest request's result is displayed; older results that finish
    later are still stored in the cache (so going back is instant) but not
    shown.
  * While a new preview loads, the **previous preview stays visible, dimmed
    to ~45 % opacity**. If loading takes longer than **120 ms**, a small
    centred pill "Loading preview…" appears over it.
  * If nothing was shown before and nothing is cached, the area stays blank
    until the result arrives.
* Switching to a new item resets the preview's scroll positions and PDF zoom.
* The code-highlighting palette is chosen from the theme at request time
  (section 4.3).

### Cache

* Built previews are kept in an LRU cache keyed by path and validated by the
  file's (modification time, size): an edited file never shows a stale
  preview.
* Limits: at most **48 entries** and roughly **160 MB** of estimated memory
  (images count width × height × 4; text counts characters plus a per-line
  overhead). The oldest entries are evicted first; the newest entry is always
  kept.

### Details & edge cases

* Information rows are gathered once per path in the background, only while
  the Information section is visible, and cached with a cheap fingerprint
  (size + modification time) so a changed file is re-read (29-get-info.md).
  While loading, the section shows "Loading…". The header's
  kind · size · modified line comes from the listing's own entry data, so it
  is filled even when the Information section is off.
* The folder the tab is in is read together with its contents, so its details
  and tags change with them, also while it is compared with another one (spec
  44). Until it is read, only its name is known.
* When the shown item itself changes, the old rows stay until the new ones are
  there.
* **Tags are not in that cache**, because a change of tags changes neither the
  size nor the modification time. The Tags row takes them from the listing's own
  entry data as well, which follows changes made in NotFinder, in Finder and in
  other apps (40 F38). So the row is there at once, and changing the tags
  neither reads the other rows again nor builds the preview anew. Disk Usage and
  Duplicates list items without their tags: there the inspector reads those of
  the focused item itself, in the background, and again when something changes
  in its folder.
* The preview never blocks the main thread; QuickLook calls time out after
  **8 s** (treated as "no preview").

---

## 3. Choosing the preview type [core]

Rules applied in order to the focused path:

1. Metadata unreadable → **No preview** placeholder.
2. Folder:
   * an app or another package (spec 40 F23), such as a Pixelmator Pro
     document → its QuickLook thumbnail (as an image), and rule 10 if there
     is none: what's inside a package is never listed;
   * any other folder → **folder listing**, or only its icon while "Preview
     folders" is off (4.6).
3. Name ends with a supported **archive** suffix → **archive listing** (4.7).
4. Extension is a known **video or audio** type → **media preview** (4.8).
5. Extension `md`, `markdown`, `mdown`, `mkd` → **Markdown** (4.4), if the file
   reads as text.
6. Extension `csv` / `tsv` → **table** (4.5), if the file reads as text.
7. Types QuickLook renders better (images, PDF, video/audio, Office and iWork
   documents, RTF/RTFD, PSD, AI, EPS, SVG, HEIC/HEIF, camera RAW (DNG, CR2,
   CR3, NEF, ARW, RAF, ORF), USDZ/OBJ/STL 3D files, TTF/OTF fonts, EPUB) skip
   the text attempt.
8. Otherwise, if the file reads as text (4.3) → **text/code preview**.
9. Otherwise → **QuickLook thumbnail** (longest side ≤ 1,280 px) as an image.
10. QuickLook fails → **No preview** placeholder.

PDFs with "Preview page controls" on use the continuous PDF view (4.2)
instead of rule 7.

---

## 4. Preview types

### 4.1 Images and QuickLook thumbnails [core]

* Generated **in-process** with the QuickLook Thumbnailing framework
  (best-representation request at Retina scale ×2, longest side 1,280 px; no
  `qlmanage` process). Covers images, video poster frames, PDFs, Office/iWork
  documents, fonts, 3D models and anything with a QuickLook generator.
* The returned image is rasterised to premultiplied BGRA on the worker
  thread. Images larger than 8,192 px on either side are rejected.
* Shown centred, scaled to fit ("contain") with 8 px padding, rounded frame.
* Document thumbnails of PDFs are drawn on a **white page** background so
  black-on-transparent pages stay readable on dark themes.

### 4.2 PDF — continuous view [core]

Used for local PDFs when Settings › Inspector › "Preview page controls" is on
(default **on**). When off, a PDF shows the QuickLook thumbnail of page 1.

* **All pages in one continuous vertical scroll**, lazily rendered (only rows
  near the viewport are rendered/requested).
* Page geometry: every page is laid out with the first page's aspect ratio
  (using the crop box and honouring the page's rotation: 90°/270° swap width
  and height). At 100 % zoom a page is as wide as the view minus 20 px; pages
  are separated by 10 px; each page is a white rectangle with a small shadow.
  The view's background is the text colour at ~6 % over the inspector.
* Rendering: Core Graphics PDF API, page drawn onto white into a BGRA bitmap
  on a worker thread (no AppKit). Rendered widths are bucketed to
  **700, 1,000, 1,400, 2,000, 2,800 px**: the smallest bucket ≥ 2 × the
  displayed width (Retina), else the largest. Bitmap height is capped at
  12,000 px. Page numbers out of range produce nothing.
* While a sharper bucket renders, the closest already-rendered width of that
  page is shown (zooming never flashes blank). Each (page, width) is
  requested once at a time.
* Page cache: rendered pages are kept most-recently-used, total ≤ ~220 MB.
  Page count and first-page size are read once per file modification time.
* **Zoom**: levels 50, 75, 100, 125, 150, 200, 250, 300, 400 %. "Fit" =
  100 % = fit width. Above 100 % the view scrolls horizontally; at or below
  100 % pages are centred.
* A floating **pill** centred near the bottom (black ~70 %, white text):
  `current / total` page indicator, **−**, the zoom percentage, **+**,
  **Fit**. The current page is the page whose slot (page + gap) contains the
  point lying 0.4 × one slot height below the top edge of the visible area.
* Keyboard: ⌘= (or ⌘+) zoom in, ⌘− zoom out, ⌘0 fit (rebindable, 35); ⌥↑/⌥↓
  scroll the preview (section 5). While no PDF is shown, the zoom keys change
  the icon size in Icon view (12 "Icon size").

### 4.3 Text and code [core]

* **Text detection**: read at most **1 MiB**. A file starting with a UTF-16
  byte-order mark (either endianness) is decoded as UTF-16. Otherwise it is
  binary if the first 8 KiB contain a NUL byte, or if decoding as UTF-8
  (lossy) yields more than 32 replacement characters within the first 8,192
  characters; else it is text.
* Display: a virtualised list of lines (17 px rows, small monospace font
  — Menlo), **line numbers** in a right-aligned muted gutter sized to the line
  count, no wrapping (long lines clip), tabs expanded to 4 spaces, trailing
  CR/LF stripped. Panel background = theme background, 1 px border, rounded.
  At most **20,000** lines are shown.
* **Syntax highlighting** with `syntect` using its pure-Rust regex engine
  (no Oniguruma) and its bundled default syntaxes and themes:
  * syntax chosen by extension, else by file name (e.g. `Makefile`,
    `Dockerfile`), else by the first line (shebang / modeline); "Plain Text"
    counts as no syntax;
  * highlight theme: `base16-ocean.dark` when the app theme is dark,
    `InspiredGitHub` when light. Dark = perceived luminance of the theme
    background (0.299 R + 0.587 G + 0.114 B) below 128;
  * only for files ≤ **256 KiB** and ≤ **4,000** lines; bigger files show
    plain text in the theme's text colour;
  * a line that fails to highlight is shown plain.
* If more than 1 MiB exists, a muted footnote under the panel reads
  "Showing the first 1 MB".

### 4.4 Markdown [important]

* Parsed with `pulldown-cmark` (CommonMark) into simple blocks, rendered in
  the theme's colours inside a scrollable rounded panel (theme background,
  border, 12 px padding, 8 px between blocks):
  * Headings: H1 extra large + bold with a hairline under it; H2 large bold;
    H3–H6 base size bold.
  * Paragraphs; soft line breaks become spaces, hard breaks newlines.
  * List items: indented 16 px per nesting level; bullet "•" or "N." for
    ordered lists (numbering continues from the list's start number); task
    list items show ☐ / ☑.
  * Block quotes: 12 px left padding, 2 px left bar in the strong border
    colour, muted text.
  * Code blocks: monospace, small, on a faint tint (text colour ~6 %),
    rounded, no wrapping, at most 400 lines.
  * Horizontal rules: 1 px border-coloured line.
  * Inline: **bold**, *italic*, `code` (faint tint background), links (accent
    colour, underlined, not clickable). Raw/inline HTML is shown as text.
    Images and tables are not rendered (their text content appears inline).
* Empty paragraphs are dropped; at most ~2,000 blocks.
* If the file isn't readable as text, falls through to the later rules.

### 4.5 CSV / TSV table [important]

* Separator: comma for `.csv`, tab for `.tsv`. Quoted fields are supported
  (a field starting with `"`; `""` inside quotes is a literal quote;
  separators and newlines inside quotes are part of the field). CR characters
  are ignored.
* At most **500 rows × 40 columns** are shown; extra columns are cut, extra
  rows are dropped.
* Rendered as a grid: every cell 120 px wide, truncated with an ellipsis,
  hairline right/bottom borders; the first row is the header (semibold,
  surface background). Scrolls both ways inside a rounded panel.
* Footnote "Showing the first rows" when rows or columns were cut, or the
  file exceeded 1 MiB.

### 4.6 Folder listing [core]

* Header line (muted): "N items" (with "1 item" singular), or **Empty
  folder**.
* Up to **300** entries, hidden (dot) entries skipped, **folders first**, then
  case-insensitive name order. Each row 22 px: 16 px icon + name. If more
  exist: "…and N more".
* With Settings › Inspector › **"Preview folders"** off: only the folder's
  96 px icon, centred, without a note. The folder isn't read then. The header
  and Information don't change.

### 4.7 Archive listing [important]

* Supported by name suffix: `.zip`; `.tar`, `.tar.gz`, `.tgz`, `.tar.bz2`,
  `.tbz`, `.tbz2`, `.tar.xz`, `.txz`. (A plain `.gz`/`.bz2`/`.7z`/`.rar` is not
  listed.)
* Contents listed without extracting, via the system tools (`zipinfo -1` for
  zip, `tar -tf` for tar variants). Entries under `__MACOSX/` are hidden.
* Header "Archive · N items"; up to **300** entries in archive order, each
  with an icon chosen by its name (entries ending in `/` are folders, shown
  without the slash); "…and N more" when longer.
* If the tool produces no output the listing is empty ("Archive · 0 items").

### 4.8 Audio and video [important]

* Video extensions: mov, mp4, m4v, avi, mkv, webm, 3gp, mts.
  Audio extensions: mp3, m4a, aac, wav, flac, aiff, aif, caf, opus, m4b, alac.
* **Playable** unless the extension is mkv, webm or opus (AVFoundation can't
  play these); unplayable files still get a poster/artwork and the note
  "This format can't play here — open it in its app".
* Poster/artwork: QuickLook thumbnail (≤ 1,280 px).
* **Player**: a native AVKit player view (inline controls: play/pause,
  scrubber, volume, AirPlay) placed as a native subview over the preview's
  media slot and repositioned to the slot's frame on every frame.
  * Video: slot takes the free height (min 120 px) on black; the poster is
    letterboxed inside ("contain") so portrait videos show whole. Playback
    **starts automatically, muted** (unmute from the controls).
  * Audio: artwork (≤ 320 × 320, or the 128 px file icon) above a 46 px player
    bar; playback waits for the user to press play.
  * Switching to a different file pauses the old player and loads the new one.
* The native player is shown only while: Preview is on, the media file is the
  active tab's focused item, the tab is local (not remote), the view isn't
  Gallery, and **no NotFinder overlay is open** (palette, context menu, sort
  menu, any dialog, sidebar menu, shortcut reference, server dialog, …),
  because a native view always draws above GPUI content. Otherwise it is
  paused and hidden.
* **Details** under the player (label column 84 px, muted; values truncated),
  read from Spotlight metadata (`mdls`), each row omitted when unknown:
  Title, Artist, Album, Duration (`m:ss`, or `h:mm:ss` from one hour, rounded
  to whole seconds), Dimensions (`W × H`), Codecs (comma-separated), Bit rate
  (`N kbps`), Sample rate (`N.N kHz`), Channels (Mono / Stereo / `N channels`).

### 4.9 No preview [core]

* The item's 96 px icon centred with a muted note "No preview".

---

## 5. Preview keyboard and Quick Look [core]

| Key | Effect |
|---|---|
| ⇧⌘P (rebindable "Show / hide preview"), ⇧Space | Show/hide the inspector: flips the **Preview** setting (persisted; in Column view **Preview in Column view**) and, when turning it on, loads the focused local item's preview |
| Space, ⌘Y (rebindable "Quick Look") | System **Quick Look** panel for the selection (or the focused item if nothing is selected). On servers and phones, where the panel can't show anything, the same as ⇧⌘P |
| ⌥↑ / ⌥↓ (rebindable) | Scroll the preview up/down by 120 px (text, Markdown, table, listing and PDF views alike) without moving the file-list focus |
| ⌘= / ⌘− / ⌘0 (rebindable) | PDF zoom in / out / fit |

* Quick Look is opened through the system panel (`qlmanage -p` with the
  selected paths, sorted) — the standard macOS preview window.
* These are the keys of the macOS preset, as in Finder. In the Windows
  Explorer preset Space is the preview and ⇧Space Quick Look. Both can be
  changed (35 §4).

---

## 6. Information section [important]

### Rows

| Label | Value |
|---|---|
| Kind | Kind label (table below) |
| Size | Decimal units (1 KB = 1,000 B): `N B`, or one decimal with KB/MB/GB/TB (`2.4 MB`); folders show `--` |
| Created | Local date/time, e.g. `Mar 4, 2025 9:07 AM` (month abbreviation, day, year, 12-hour time); `--` if unknown |
| Modified | same format |
| Last opened | access time, same format |
| Dimensions | images only: `W × H`, read from the image header (no full decode) |
| Color | images only: Grayscale, Grayscale + Alpha, RGB, RGB + Alpha, or Other |
| Signature | apps and files with a code signature: the first signing authority (e.g. "Developer ID Application: …"), "Signed" if no authority line, "Not signed" for unsigned `.app` bundles; omitted for other unsigned items and folders |
| Tags | always the last row: all Finder tags in the order they were added, each with its coloured dot (outlined for a tag without a colour); `--` without any |

* Tags wrap onto further lines; a tag is never split, and a name wider than the
  row is cut at the end. The row is there without tags as well, so that it can
  be used to add one.
* Pointing at the Tags row shows a **▾ button** at its right end that opens the
  tag picker (40 F38). It stays visible while the picker is open. There is no
  button in the Trash.
* Rows: label left (muted, fixed), value right (primary, truncated), small text.
* The code-signature check uses the system `codesign` tool and only runs on
  apps and non-folder items, off the main thread.

### Kind labels

| Item | Kind |
|---|---|
| Folder | Directory |
| `.app` | Application |
| xlsx, xls, xlsm, xlsb | Microsoft Excel |
| docx, doc | Microsoft Word |
| pptx, ppt | Microsoft PowerPoint |
| pdf | PDF Document |
| txt, md, rtf, log | Text Document |
| csv, tsv | CSV File |
| dwg / dxf | DWG File / DXF File |
| jpg, jpeg | JPEG Image |
| png, gif, bmp, tiff, heic, webp, svg | `<EXT> Image` (uppercase extension) |
| mp4, mov, avi, mkv, webm, m4v | `<EXT> Video` |
| mp3, wav, flac, aac, m4a, ogg | `<EXT> Audio` |
| zip, tar, gz, 7z, rar, bz2, xz, dmg | `<EXT> Archive` |
| rs, py, js, ts, tsx, jsx, c, cpp, h, hpp, go, java, rb, swift, zig, sh, json, toml, yaml, yml, html, css | Source Code |
| any other extension | `<EXT> File` |
| no extension | Document |

(The same labels feed the list view's Kind column; extension matching is
case-insensitive.)

---

## 7. Get Info dialog [important]

`29-get-info.md` is the authority for the card's actions and lifecycle; this
section summarises it so the two stay in agreement (same data and formats as
section 6).

### Behaviour

* Opened with **⌘I** (rebindable "Get Info") or the context menu, for the
  first item of the selection (sorted) or the focused item.
* Modal card 420 px wide, centred over a black ~40 % backdrop; surface
  background, strong border, shadow. Header: 48 px icon + name.
* Rows (label column 84 px, muted):
  Kind; Size; Where (parent folder path); Created; Modified; Last opened;
  Dimensions, Color, Signed (when applicable, as in section 6); Owner;
  Permissions; Tags (as in section 6, but only shown: no button).
  * Size, file: `2.4 MB (2,401,337 bytes)` (byte count with thousands
    separators).
  * Size, folder: `1.2 GB on disk · 3,456 items` — computed in the background
    by walking the folder (symlinks not followed; counts every entry below;
    sums regular file sizes); shows **Calculating…** until done.
  * Owner: `user (group)`; "…" while loading.
  * Permissions: symbolic plus octal, e.g. `drwxr-xr-x (755)`,
    `-rw-r----- (640)` (from the item itself, not a symlink's target).
* Buttons (right-aligned): **Copy Path** (copies the absolute path; shows the
  transient notice "Path copied"), **Reveal in Finder**, **Done**.
* Closes with Esc, Enter, ⌘I, Done, or a click on the backdrop. Other keys
  are swallowed while it is open.

---

## 8. Remote items (SFTP / phones) [important]

* For files in a remote tab, only **images and PDFs** are previewed, and only
  if they are ≤ **40 MB**. The file is downloaded to a per-file temporary copy
  (unique name derived from the remote path, original file name kept so the
  extension still drives the preview) and previewed like a local file. A
  fresh copy is fetched each time (the remote may have changed).
* Remote PDFs show page images with a **‹ N / M ›** pager pill at the bottom
  (black ~67 %, white; disabled arrows dimmed). The first two pages are
  rendered up front; flipping prefetches the neighbouring page. At most 12
  rendered pages are kept per file; when full, pages farther than 3 from the
  current page are evicted.
* Oversized, unsupported or failed downloads show the "No preview"
  placeholder (and are not retried for that path).
* Local metadata is not read for remote items: the Information section is not
  shown for them (the header still shows the listing's name, size and
  modified date), and Get Info is unavailable on remote tabs.
* Quick Look and the native media player are not available for remote items;
  the Quick Look shortcuts show or hide the preview there (section 5).

---

## 9. Column view and Gallery interplay [important]

* **Column view** has its own setting, **Preview in Column view**, which is
  **on by default**, because Finder shows the preview there too. ⇧⌘P and
  View › Show/Hide Preview flip this one while the active tab is in Column
  view, and Show/Hide Information goes by it. With it on, when the focused item
  is a **file** in a local tab, a preview column is appended after the last folder column. It
  fills the remaining width (minimum 320 px), uses the sidebar background and
  16 px padding, and contains the same header + preview + Information stack.
  Folders get no preview column (the next folder column shows their
  contents). The side inspector is never shown in Column view.
  While the section shows, the stack ends above the Filter pill or the filter
  box (14), which would otherwise cover the ▾ button of the Tags row.
* **Gallery view** shows its own large preview of the focused item (built via
  QuickLook thumbnails, generated even when the Preview setting is off, with
  a 120 ms debounce so only the item the selection settles on is built). The
  inspector's preview is suppressed there.

---

## 10. Limits at a glance

| Item | Limit |
|---|---|
| Inspector width | default 380 px, 260–1,100 px |
| Preview request debounce | 75 ms; spinner after 120 ms |
| Preview cache | 48 entries / ~160 MB |
| Text read | 1 MiB; 20,000 lines shown |
| Syntax highlighting | ≤ 256 KiB and ≤ 4,000 lines |
| Binary detection | NUL in first 8 KiB, or > 32 bad chars in first 8,192 |
| QuickLook image | ≤ 1,280 px longest side; 8 s timeout; reject > 8,192 px |
| PDF render widths | 700 / 1,000 / 1,400 / 2,000 / 2,800 px; height ≤ 12,000 px |
| PDF page cache | ~220 MB |
| PDF zoom | 50–400 % (9 steps) |
| CSV/TSV | 500 rows × 40 columns |
| Folder / archive listing | 300 entries |
| Markdown | ~2,000 blocks; 400 lines per code block |
| Remote preview download | images & PDFs ≤ 40 MB |
