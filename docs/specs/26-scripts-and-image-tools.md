# 26 · Script actions, Quick Actions and Services

User shell-script actions in the context menu, the built-in image/PDF Quick
Actions (including background removal through a bundled Vision helper), and the
small Services submenu.

---

## Script actions [important]

**Behaviour**
- Users can drop their own executable scripts into NotFinder's **Scripts
  folder**; matching scripts then appear in the item context menu (spec 21,
  group 2) and run on the targeted items. The feature is **off by default**.
- **Location**: `~/Library/Application Support/NotFinder/actions/`.
- **Discovery** happens each time an item context menu opens (the folder is
  small, so this is cheap) — no restart needed after adding a script. A file
  counts as a script action when it is a regular file the user can execute.
  Skipped: dot-files, a `README.md` (any case), non-executables, folders.
- **Metadata header** (optional): within the first 40 lines, comment lines
  starting with `#` may contain
  - `@notfinder.name: <display name>` — label in the menu; default: the file
    name without its extension;
  - `@notfinder.types: <list>` — comma-separated, case-insensitive type
    filters; default `any`.
  Keys are case-insensitive; empty values are ignored.
- **Type filters** (an item matches if *any* filter matches):
  - `any`, `*`, `all` → everything;
  - `folder`, `dir`, `directory` → folders; `file` → anything that isn't a
    folder;
  - a kind word as used by the filter's `kind:` operator (search/filter spec):
    image, video, audio, pdf, doc/text, archive, code, app (and their
    synonyms);
  - otherwise a bare file extension (`png`, `md`), compared case-insensitively.
- **Menu**: scripts matching the *right-clicked* item, sorted by display name
  (case-insensitive), at most 12. Every script receives the whole target set
  (the selection when right-clicking inside it).
- **Running**: in the background, the script is executed directly (it needs a
  shebang) with:
  - the target paths as arguments, in path order;
  - the same paths in the environment variable `NOTFINDER_PATHS`, one per line;
  - `NOTFINDER_DIR` = the pane's current folder, which is also the working
    directory;
  - stdin closed, stdout and stderr discarded (or captured for the error
    message, see below).
- When the script exits, the pane refreshes (scripts often create, rename or
  delete files). A non-zero exit status shows the error toast with the
  script's name and the last line it wrote to stderr.
- Scripts are not undoable and are never run without the user choosing them
  from the menu.

**Scripts folder**
- Settings › General › **Script Actions**: toggle **Run script actions**
  (description: shows your own scripts for matching files and runs them with
  the selected paths; only scripts you put there run — treat it like your
  `~/bin`), and a row "Scripts folder" with the number of scripts found
  ("N scripts loaded — the README there explains the format") and a button
  **Open Scripts Folder** that opens it in a new NotFinder tab of the main
  window (brought to the front) with the README selected; without a main
  window it reveals the folder in Finder.
- Turning the toggle on, or pressing Open Scripts Folder, creates the folder
  if needed. When the folder is created for the first time it is seeded with:
  - a README explaining: drop an executable script here; arguments and the two
    environment variables; the header keys and their defaults; the list of
    type words; that the file must be made executable (`chmod +x`); and that
    the feature is enabled in Settings;
  - two small example scripts (made executable): "Copy Path" (any item: puts
    the first path on the pasteboard) and "Open in Terminal" (folders: opens the
    folder in Terminal).
  The folder is never re-seeded after that (deleted examples stay deleted).

**Settings/persistence**
- "Run script actions" — default **off**.

---

## Quick Actions submenu [important]

Shown for a single local item (spec 21). Entries depend on the file type; when
none apply, a disabled "No quick actions" row is shown.

Image types: jpg, jpeg, png, gif, heic, heif, tiff, tif, bmp, webp
(case-insensitive extension).

**Behaviour**
- **Rotate Left** / **Rotate Right** (images): rotates the image file in place
  by 90° (using the system `sips` tool or ImageIO), then drops the cached
  thumbnail, preview and information for that file and refreshes the pane so
  the new orientation shows immediately.
- **Markup** (images and PDFs): opens the file in Preview.
- **Create PDF** (images): writes "<stem>.pdf" beside the image (free name,
  Finder-style numbering).
- **Convert to JPEG**, **Convert to PNG**, **Convert to HEIC** (images):
  writes "<stem>.jpg" / ".png" / ".heic" beside the original (free name); the
  original is untouched.
- **Remove Background** (images; only when the background-removal helper is
  bundled): see below.
- Conversions and rotation run off the UI thread; the pane refreshes when they
  finish. Failures (tool error, unsupported format) are shown in the error
  toast. Created files are recorded for undo as created items; in-place
  rotation is not undoable.

---

## Remove Background [nice]

**Behaviour**
- Creates "<stem> (no background).png" beside the image (free name), a PNG with
  a transparent background containing only the detected foreground subject(s),
  at the original image size (not cropped). The original is untouched.
- Runs in the background (the Vision request can take a second); the pane
  refreshes when it succeeds. Failure shows the helper's message in the error
  toast (e.g. no subject found, unsupported macOS version).

**The background-removal helper (`nf-cutout`)**
- A small Swift command-line tool in `helpers/`, bundled next to the main
  executable, universal binary, deployment target **macOS 14** (the Vision API
  it uses requires it). If it can't be built, the menu entry simply doesn't
  appear.
- Usage: input image path, output PNG path.
- It loads the image (Core Image), runs Vision's *foreground instance mask*
  request (the same technology as macOS's own "Remove Background"), generates
  the masked image for all detected instances without cropping to their
  extent, renders it and writes it as PNG.
- Exit 0 on success; otherwise one line on stderr (cannot read the input,
  needs macOS 14 or later, no foreground subject found, could not
  render/encode, Vision error) and a non-zero exit. The line is JSON with an
  English text and its values, which NotFinder translates (spec 42).

---

## Services submenu [nice]

Shown for a single local item (spec 21). When nothing applies, a disabled
"No services" row is shown.

**Behaviour**
- **Set Desktop Picture** (images): sets the image as the desktop picture on
  every display (NSWorkspace desktop image API; no Finder/System Events
  scripting).
- **Open in <Terminal>** for every terminal app found installed: Terminal,
  iTerm, Ghostty, kitty, WezTerm, Warp, Alacritty (looked up by their standard
  locations in `/Applications` and `/System/Applications/Utilities`; resolving
  by bundle identifier is preferred so apps installed elsewhere are found too).
  Opens the folder itself, or for a file its parent folder, in that terminal.
