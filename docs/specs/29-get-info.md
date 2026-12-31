# 29 · Get Info and the Information panel

Two ways to see an item's details: the **Get Info** card (a modal, on demand)
and the **Information** section of the inspector side panel (live, follows the
focused item). Both are local-only.

Spec 32 (preview and inspector) describes the same card and section from the
inspector's point of view, including the full **Kind label table**; the two
specs must agree. This file is the authority for the card's actions and
lifecycle.

---

## Get Info card [important]

**Behaviour**
- Opens with **⌘I** (first target: selection sorted by path, else the focused
  item) or the item context menu's **Get Info** (single target). Not available
  on SFTP tabs.
- A centred modal card (about 420 px wide) over a dimmed backdrop:
  - **Header**: the item's icon at 48 px and its name.
  - **Rows** (fixed-width muted label column on the left, value on the right):
    - **Kind** — the human-readable kind from the Kind label table (spec 32):
      e.g. "PDF Document", "PNG Image", "Application"; folders show
      "Directory".
    - **Size**
      - file: human size plus the exact byte count with thousands separators,
        e.g. "1.2 MB (1,234,567 bytes)"; human sizes use decimal units
        (1 KB = 1,000 B) with one decimal;
      - folder: "Calculating…" at first, then the summed size of all regular
        files inside (recursively, symlinks not followed) and the number of
        entries inside (files, folders and links, recursively), shown as
        "<size> on disk · <N> items" (e.g. "1.2 GB on disk · 3,456 items").
    - **Where** — the full path of the containing folder, never cut off: a long
      one takes several lines.
    - **Created**, **Modified**, **Last opened** (access time) — local date and
      time like "Mar 4, 2026 9:41 AM"; "--" when unknown.
    - **Dimensions** — images only: "width × height" in pixels, read from the
      image header without decoding the whole image.
    - **Color** — images only: Grayscale, Grayscale + Alpha, RGB, RGB + Alpha,
      or Other.
    - **Signed** — when a code signature applies: the first signing authority
      (e.g. "Developer ID Application: …"), or "Signed" if none is named; app
      bundles without a valid signature show "Not signed"; other unsigned
      items and plain folders omit the row.
    - **Owner** — "user (group)"; shows "…" until it has been looked up.
    - **Permissions** — `ls -l` style plus octal, e.g. "drwxr-xr-x (755)" (a
      leading `d` for folders, `-` otherwise; taken from the item itself, a
      symlink is not followed).
    - **Tags** — always the last row: all Finder tags of the item, each with its
      coloured dot, in the order they were added and over several lines if
      needed; "…" until they have been read, "--" without any. Shown, not
      changed here: the tag picker would be a second overlay, and only one shows
      at a time. The inspector is the place to change them (spec 40 F38).
    The rows scroll when the window is too low for all of them, so that the
    buttons stay in reach.
  - **Buttons** (right-aligned): **Copy Path** (puts the absolute path on the
    pasteboard as text and shows the notice "Path copied"), **Reveal in Finder**
    (spec 22), **Done**.
- Closing: Done, Escape, Return, ⌘I again, or a click on the backdrop. While the
  card is open, other keys are swallowed (no shortcuts fire underneath).

**Details & edge cases**
- The card appears instantly with the cheap information; the folder total and
  the owner are computed in the background and filled in when ready. If the
  user has meanwhile closed the card or opened it for another item, late
  results are discarded.
- The folder walk can be long for huge trees; it never blocks the UI, and
  unreadable subfolders are skipped (they don't stop the walk).
- The signature check uses the system `codesign` tool, runs only for app
  bundles and non-folder items, and must never block the UI thread.
- An item that no longer exists shows "--" for unknown values.

**Shortcuts**: Get Info ⌘I (rebindable).

---

## Information panel (inspector) [important]

**Behaviour**
- When **Information** is enabled (Settings › General › Inspector, default
  **off**), the inspector side panel shows an "Information" section below the
  preview for the focused item. Without the preview there is no inspector and
  so no section (spec 32 §1).
- Rows: **Kind**, **Size** (files: human size; folders: "--"), **Created**,
  **Modified**, **Last opened**, and when applicable **Dimensions**, **Color**
  and **Signature** — same meanings and formats as in Get Info — and, always as
  the last row, **Tags**. Pointing at that row shows a ▾ button that opens the
  tag picker for the item (spec 40 F38).
- Shows "Loading…" until the information for the newly focused item has been
  gathered in the background.
- Results are cached per path together with a cheap fingerprint (size and
  modification time), so moving back and forth between items is instant and a
  changed file is re-read. In-place edits made by NotFinder (e.g. rotating an
  image) drop the cached entry immediately.
- **The tags are not part of that cache**: a change of tags changes neither the
  size nor the modification time. The row always shows the item's current tags
  (spec 32 §2).
- Information is only gathered while the section is visible. Not shown for
  remote (SFTP) items.

**Settings/persistence**
- "Information" in the inspector — default off (stored with the other General
  prefs).
