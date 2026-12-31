# 30 — File index and command palette

Behavioural spec for NotFinder's home-folder file index and the command
palette (⌘P). Query operators (`kind:`, `ext:`, `size:`, `date:`, `tag:`,
`content:`) are specified in `31-filter-and-query-operators.md`; this file only
says how the palette uses them.

Crate: `nf-search` (index, matching, ranking, frecency — all pure and
unit-testable), app module `palette/` (UI).

Terms used below:

* **Folded text**: lowercased and Unicode-composed (NFC), so the decomposed
  (NFD) names that macOS file systems return compare equal to what the user
  types. "Café" typed with a precomposed é must match a file stored as
  `Cafe` + combining acute.
* **Basename**: the last path component (file or folder name).
* **Home-relative path**: the path with the home folder prefix removed
  (`Documents/Work/plan.pdf`).
* **Depth**: number of path components below home (an item directly in home
  has depth 1).

---

## 1. The file index [core]

### Behaviour

* NotFinder keeps an in-memory, flat index of every file and folder under the
  user's home folder. The palette's fuzzy file search runs against it, so
  search is instant (target: a few milliseconds per keystroke on ~1 M entries).
* The first build starts as soon as the main window opens, on background
  threads. Until it lands, file search falls back to Spotlight (section 8) and
  the palette footer says **Indexing…**.
* Each entry records: absolute path, whether it is a folder, the folded
  home-relative path (precomputed once at build time so no per-keystroke
  folding or allocation is needed), where the basename starts inside it, and
  its depth.
* The previous index keeps answering searches while a rebuild runs; the new
  one is swapped in atomically when complete. Only one build runs at a time.

### What is indexed and what is skipped

* **Root**: the home folder. The root itself is not an entry.
* **Hidden items are never indexed**: any file or folder whose name starts
  with `.` is skipped, and hidden folders are not descended into (this removes
  `.git`, `.cache`, `.cargo`, `.npm`, `.venv`, `.Trash`, …). This is
  independent of the "show hidden files" toggle.
* **Noise folders are never descended into** (matched by exact folder name at
  any depth; the folder itself is also not an entry):
  `node_modules`, `Library`, `target`, `build`, `dist`, `DerivedData`, `Pods`,
  `Carthage`, `__pycache__`, `vendor`, `bower_components`, `venv`,
  `site-packages`.
* A folder named `pkg` is skipped only when its parent folder is named `go`
  (the Go module cache), because `pkg` is a normal source folder name elsewhere.
* **Cloud drives inside `~/Library` are indexed.** The home-level `Library`
  folder is the one exception to the skip list: the walk enters it but only
  descends into `CloudStorage` (Dropbox, Google Drive, OneDrive, …) and
  `Mobile Documents`; inside `Mobile Documents` it only descends into
  `com~apple~CloudDocs` (iCloud Drive). Nothing else in `~/Library` is indexed.
  `Library` folders anywhere else are skipped normally.
* Unreadable entries (permission errors, vanished files) are silently skipped.
* Symlinks are not followed into (they appear as entries of their own kind).

### Limits

| Limit | Value | Effect |
|---|---|---|
| Max entries per build | 1,000,000 | Walk stops; index marked **partial** |
| Max wall time per build | 300 s (checked every ~4,096 entries) | Walk stops; index marked **partial** |
| Walker threads | logical cores − 2, minimum 2 | Leaves cores for the UI so ⌘P never freezes |

* When a build stops early, the partial index is published immediately; the
  remaining walk is wound down on a detached thread (draining in-flight
  directory reads on slow cloud drives must not delay publishing).
* A partial index shows **Partial index** in the palette footer.

### When the index is refreshed

* There is no file-system watching for the index. Freshness is checked **only
  when the palette opens** or a results tab searches the home folder (spec 40
  F19); nothing re-walks the disk while nobody searches.
* Then a background rebuild starts if the current index is older
  than its maximum age:
  * normally: max(60 s, 10 × the duration of the last build);
  * after any in-app file operation (anything that creates an undo entry: copy,
    move, rename, trash, new folder, …): max(10 s, 2 × the duration of the last
    build).
  The build-duration factor keeps rebuilds of huge trees (big cloud drives)
  from running most of the time.
* If the palette is open with a non-empty query when a new index lands, the
  query is re-run automatically — but only if the user has not moved the
  result selection off the first row and the ⌘K actions panel is closed
  (never yank results out from under someone who is arrowing through them).

### Developer aids [nice]

* A hidden command-line flag that builds the index, runs one query, and prints
  entry count, build time, query time and the top hits is useful for tuning.

---

## 2. Opening and closing the palette [core]

### Behaviour

* **⌘P** (rebindable "Command palette") toggles the palette. The
  View › Search… menu item and the magnifier button in each pane's toolbar
  (tooltip "Search (⌘P)") open it (no-op if already open).
* Clicking the **current folder's crumb** in a pane's breadcrumb (the last
  segment, which would otherwise navigate to where you already are) opens the
  palette pre-targeted at that folder: the query is empty, the result list
  contains exactly one row (the folder: name as title, full path as subtitle),
  and the ⌘K actions panel (section 9) is already open on it. Typing still
  searches normally. Tooltip on that crumb: "Actions for this folder…".
* On open: the query is cleared, cursor at 0, no text selection, history
  position reset, result selection on row 0, results show the empty-query
  content (section 4.1), the stale-index check of section 1 runs, and keyboard
  focus moves to the palette.
* The palette closes on **Esc** (when the ⌘K panel is not open), on ⌘P, and
  after any activation (Enter, click, ⌘K action).
* While the palette is open, the native media player of the preview pane is
  hidden (a native view would draw over it), and no other global shortcut
  runs except the palette toggle itself.
* The palette cannot be opened while the in-place filter of the active tab is
  being edited (the filter field consumes ⌘-combinations it does not handle).

### Details & edge cases

* The dim backdrop covers the whole window and swallows clicks and scroll so
  nothing reaches the file list beneath. (NotFinder addition, optional:
  clicking the backdrop closes the palette.)

---

## 3. Layout and visuals [core]

* Floating panel, 680 px wide, horizontally centred, 90 px below the top of
  the window, height hugging its content.
* Backdrop: black at ~20 % opacity over the whole window.
* Panel: theme **surface** colour at the user's palette opacity (Settings ›
  General › Command Palette, 20–100 %, default 92 %; opaque with "Increase contrast", spec 33 §9),
  rounded corners, 1 px
  **strong border**, large shadow.
* **Input line** (top): an accent-coloured `›` prompt glyph, then the query.
  Empty query shows a dim placeholder along the lines of "Type a path, or a
  file or folder name…". A thin caret is drawn at the cursor; a text selection
  is drawn as a highlighted span (accent at ~40 % opacity). A strong-border
  hairline separates it from the results.
* **Results**: rows 26 px tall; the list shows at most 7 rows and scrolls
  beyond that, with an overlay scrollbar thumb. With fewer results, the list
  shrinks (no empty space). Each row: an 18 px icon cell, the **title**
  (primary text colour), then the **subtitle** (smaller, muted, truncated with
  an ellipsis). Selected row: theme **selected** background; other rows show
  the **hover** background under the mouse.
  * Icon: the real macOS file-type icon (folder icon for folders and for
    "Copy current directory"); the Settings command shows a ⚙ glyph.
  * Matched characters (fuzzy file search only) are drawn **bold in the accent
    colour**, in the title for terms that matched the basename and in the
    subtitle (full path) for terms that matched only the path.
* **Footer**: see section 12.
* The ⌘K actions panel drops down from the panel's bottom-right corner
  (section 9); it is positioned outside the panel's clipping so it is never
  cut off.
* Arrow keys keep the selected row scrolled into view. Mouse hover highlights
  but does not change the selection; a click selects **and activates** the row.

---

## 4. Palette modes [core]

The trimmed query decides the mode. Checks happen in this order.

### 4.1 Empty query — commands

* Shows one row: **Copy current directory** (folder icon), subtitle = the
  active tab's current folder path. Activating it copies that path (plain
  text) to the clipboard and closes the palette.

### 4.2 Path browsing (query starts with `/` or `~`)

* Resolved **synchronously** on every keystroke (no debounce).
* `~` alone means the home folder with a trailing slash; a leading `~/` is
  expanded to the home folder.
* The query is split into a **base folder** and a **partial name**:
  * if it ends with `/`, the base is the whole query (trailing slashes
    trimmed; an empty base means `/`) and the partial is empty;
  * otherwise the base is everything before the last `/` (empty → `/`) and the
    partial is everything after it.
* If the base is not an existing folder: a single inert row **Path not found**
  with the base path as subtitle (Enter does nothing).
* Otherwise the base folder's direct children are listed — **including hidden
  (dot) entries** — with title = name, subtitle = full path. Symlinks count as
  folders when they point at a folder.
  * Empty partial: folders first, then case-insensitive alphabetical.
  * Non-empty partial: **every child is still listed** (the partial only
    re-orders, it does not filter), best match first; ties → folders first,
    then alphabetical. Match score (higher is better, case-insensitive):

    | Signal | Points |
    |---|---|
    | Name equals partial | +10,000 |
    | Name starts with partial | +4,000 |
    | Name contains partial | +1,500 |
    | Partial is a subsequence of name | +800 + subsequence quality (below) |
    | Bigram similarity (Sørensen–Dice, 0…1) | + 2,000 × similarity |
    | Name length | − length / 4 |

  * At most **50** rows.
* Activating a folder row navigates the active pane there; a file row opens
  the file with its default app.

**Subsequence quality** (shared with the in-place filter, see 31): walk the
name left to right greedily matching each query character (case-insensitive).
Not a subsequence → no score. Each matched character earns +6 if it directly
follows the previous matched character, +10 if it is at the start of the name
or right after one of `/`, space, `_`, `-`, `.`, and loses (its index ÷ 4).
Finally subtract (name length ÷ 8). Integer arithmetic.

### 4.3 Operator search (query contains a recognised operator)

* If the query contains any valid `content:`, `kind:`, `ext:`, `size:`,
  `date:`, `in:`, `name:` or `tag:` operator, a metadata operator (`taken:`,
  `duration:`, `pages:`, `width:`, `height:`), or an exclusion such as
  `!ext:tmp` (grammar in 31), the palette runs a global operator search
  instead of fuzzy file search. Details in section 4.5.

### 4.4 Fuzzy file search (everything else)

* Searching starts from the first character.
* Matching **built-in commands** (section 13) appear immediately, above the
  file results, before the async file search returns.
* File search is debounced by **40 ms**; every keystroke bumps a generation
  counter and results from an older generation are discarded.
* Uses the index (section 5) once built, otherwise Spotlight (section 8).
* Returns at most **40** file results. Title = basename, subtitle = full
  absolute path, with match highlighting.

### 4.5 Operator search details

* Debounced 40 ms, stale results discarded. The list is cleared when the
  search starts; one that takes longer than 250 ms shows its first hits
  meanwhile, and "searching…" at the right end of the input. Later hits are
  added below, so the selection stays where it is. Another query ends it.
* Candidate set:
  * with `content:`: Spotlight full-text search scoped to the home folder
    (first 4,000 hits; Spotlight's scope means hidden/Library files can appear
    here even though the index skips them);
  * with `tag:`: Spotlight again, scoped to the home folder (first 20,000
    hits), as the index doesn't know tags. Together with `content:` it is one
    query for both. Spotlight answers with each item's tags, so no file is
    opened. It is less strict than NotFinder ("Grun" finds "Grün"), so its
    hits are compared once more, by the rules of the filter;
  * otherwise: every index entry (if the index is not built yet, there are no
    results).
* `!tag:` drops what Spotlight knows to have the tag, from any of these
  candidates.
* Cheap predicates first (no disk I/O): `kind:`, `ext:`, `name:`, the tags,
  the name terms below and the exclusions; then, if free text remains, the
  in-place-filter name score of 31 §2 against the basename (non-matches
  dropped); then `in:` and `!in:`, so the paths these need are built only
  for the items left.
* Order: with free text, best score first, ties → shorter name; without free
  text, case-insensitive alphabetical by name.
* Only for `size:` and `date:` the survivors are `stat`ed, and read for the
  metadata operators; entries failing those are dropped. That goes in this
  order, in batches, until there are enough hits, so that a file isn't missing
  because many others come first. The metadata operators open each file whose
  kind can have such values, and stop after 20,000 of them.
* At most **40** results; title = name, subtitle = path with the home prefix
  shown as `~`; no match highlighting.
* fzf syntax (section 5) works next to operators too: `'abc`, `^abc`,
  `abc$`, `!abc` and `"a phrase"` are matched against the **name** (not the
  path); all must pass, and `!` drops names that contain the term. The
  remaining plain words are the free text, scored as above
  (`^img ext:jpg !draft holiday`).

---

## 5. Fuzzy matching and ranking (index search) [core]

### Query syntax (fzf extended syntax)

* The folded query is split on whitespace into **terms** that may appear in
  any order; a double-quoted part stays one term (an unclosed quote runs to
  the end).
* Term forms:

  | Form | Meaning |
  |---|---|
  | `abc` | fuzzy (letters in order, gaps allowed) |
  | `'abc` | exact substring |
  | `^abc` | must start with |
  | `abc$` | must end with |
  | `!abc` | exclusion: drop any entry whose home-relative path matches `abc` |
  | `"a b"` | exact substring with spaces (also `!"a b"`) |

* Matching is case-insensitive. Diacritics: a query without accents matches
  accented names ("cafe" finds "café"); a query with accents matches both NFC
  and NFD spellings.
* A query consisting only of exclusions returns nothing.
* Use a proper fzf/skim-style scorer with path-aware bonuses (the
  `nucleo-matcher` crate in path-matching mode fits). Note: with that crate,
  ask for case-insensitive matching even though both sides are pre-folded —
  its case-sensitive ASCII path mishandles anchored atoms.

### Per-term matching

* Each term is first tried against the **basename**. If it matches there it
  is a **name term**. Otherwise it must match the **home-relative path**
  ("path term"); if it matches neither, the entry is rejected.
* **Tightness rule** for fuzzy terms: a fuzzy match only counts if all its
  letters can be found inside some window of at most 2·n + 3 characters
  (n = term length). Terms of one character, haystacks no longer than the
  window, and non-fuzzy forms always pass. This stops "matches" made of a few
  letters strewn across a long name or path (e.g. `ab3` must not match a long
  book title that happens to contain a, b and 3 far apart). If a plain
  character scan cannot find the letters at all but the scorer matched
  (normalisation cases), trust the scorer.

### Score

Entries are ranked by a single integer score:

* **Tier**: the number of name terms. Each name term is worth a whole tier —
  any entry with more name terms outranks every entry with fewer, regardless
  of the signals below or frecency. For `lib app`, the file
  `app/src/lib.rs` (`lib` matches its name, `app` only its path → 1 tier)
  ranks above a file such as `lib/app/notes.txt` that merely sits under
  folders called `lib` and `app` (0 tiers).
* **Within a tier**, add up:

  | Signal | Points |
  |---|---|
  | Scorer quality for each term (on the basename for name terms, on the path for path terms) | as returned by the scorer |
  | Name term equals the whole basename | +100,000 |
  | otherwise: name term equals the basename without its last extension (and the name doesn't start with that dot) | +60,000 |
  | Basename starts with the name term | +5,000 |
  | otherwise: name term occurs later inside the basename | +1,500 |
  | Coverage: basename length minus total length of name-term needles (if positive) | − 4 per character |
  | Depth | − 8 per level |
  | Entry is a folder | +40 |

* **Frecency bias** (section 7) is added after collecting candidates.
* Collect the best **4 × limit** candidates (limit = 40) first, apply the
  typo fallback (section 6) and frecency, then sort and keep the top 40.
* Sort: score descending, then **shorter basename**, then index order — fully
  deterministic.
* Implementation technique: score index chunks (~4,096 entries) in parallel
  (rayon), keeping a bounded best-k heap per chunk and merging, instead of
  sorting every match. Keep one matcher instance per worker thread and reuse
  it across keystrokes.

### Highlighting

* Only for the displayed hits, re-run each term with match-index tracking:
  name terms light up characters in the **title** (basename); path terms light
  up characters in the **subtitle** (full path; offsets shifted by the home
  prefix). Indices are mapped back from folded characters to the original
  string's byte ranges so that an NFD "é" (two code points) is highlighted as
  one unit. Adjacent ranges are merged.

### Details & edge cases

* `report` must rank a file named exactly `report.pdf` deep in a tree above
  `report-final.pdf` closer to home (stem signal), and a folder named
  `reports` first for the query `reports` (exact name).
* A file whose basename matches beats one that only sits under a matching
  folder, even if it is much deeper.
* A path-shaped single term (`work/app/src`) matches against the path and
  ranks that folder first.
* Abbreviations still work when tight: `fndr2` finds a folder `finder2`.

---

## 6. Typo tolerance [important]

* Applies only when the query is a **single plain fuzzy term containing no
  `/`** (a name, not a path or fzf operator).
* Trigger: after the normal pass, count the "solid" candidates — those whose
  basename equals, starts with, or contains the term. If there are fewer than
  the result limit (40), run the typo pass.
* Typo pass: for every index entry, compute the Sørensen–Dice coefficient
  over character bigrams between the term and the folded basename (each query
  bigram can be consumed once; only the first 64 query bigrams are
  considered). Entries with similarity ≥ 0.5 qualify (exclusions still apply).
* Typo score sits **inside the one-name-term tier**: similarity × 1,500, minus
  the same coverage (4/char beyond the term length) and depth (8/level)
  penalties, +40 for folders. This places typo hits above letter-by-letter
  subsequence matches but below any name that actually contains the query
  (+1,500 and up).
* Typo hits are merged with the normal candidates; an entry found by both
  keeps the higher score.
* Examples that must work: `dcouments` → Documents, `dwnloads` → Downloads,
  `musc` → Music, `documnets` → Documents.

---

## 7. Frecency (visit history) [important]

### Behaviour

* Every time a pane navigates to a **local** folder (any navigation: click,
  history, palette, sidebar, Go menu), that folder gets a visit: its rank
  increases by 1 and its last-visit time becomes now. Remote (SFTP/MTP)
  navigation is never recorded.
* **Aging**: when the sum of all ranks exceeds 2,000, every rank is multiplied
  by 0.9 × 2,000 / sum, and folders whose rank drops below 0.5 are forgotten.
* **Cap**: at most 500 folders; when over, the folders with the lowest
  frecency are dropped.
* **Frecency** of a folder = rank × recency multiplier:

  | Last visit | Multiplier |
  |---|---|
  | < 1 hour ago | 4 |
  | < 1 day | 2 |
  | < 1 week | 0.5 |
  | older | 0.25 |

* At search time, a read-only snapshot of frecencies for folders strictly
  inside home is handed to the search workers.
* **Bias for a hit**: start at the hit itself if it is a folder, else at its
  parent; walk up through ancestors (stopping before home — home itself and
  anything above would bias every result equally) and take the first visited
  one, halving its frecency for each level climbed. Bias =
  min(48, 12 × ln(1 + f)). No visited ancestor → 0.
* The cap of 48 points means frecency only reorders near-ties; it can never
  lift a path-only match over a name match (a tier is worth far more).

### Settings/persistence

* The visit log (folder, rank, last visit) is persisted in the app support
  folder and rewritten on every recorded visit; unreadable lines are skipped;
  a missing or broken file means an empty log.

---

## 8. Spotlight fallback while indexing [important]

* While the index has not been built yet, fuzzy file search asks Spotlight
  for name matches (`mdfind -name <query>`, global scope) and reads at most
  4,000 result lines (the child process is killed afterwards).
* Each result is scored on its basename: subsequence quality as in 4.2 (query
  must be a subsequence, else dropped) plus exact name +100,000, else stem
  +60,000; starts-with +5,000, else contains +1,500; coverage −4 per character
  beyond the query length; −8 per path component; folder status is unknown at
  this point (no +40).
* Top 40 by score; folder status resolved afterwards for icons; no match
  highlighting. Footer shows **Indexing…**.

---

## 9. Activation and the ⌘K actions panel [core]

### Activation (Enter or click)

| Row | Effect |
|---|---|
| Folder | Close palette; navigate the active pane into the folder |
| File | Close palette; open the file with its default macOS app (like `open`) |
| Copy current directory | Copy the active tab's folder path; close |
| Settings | Close; open Settings (as a tab if "Open Settings in a tab" is on, else the Settings window) |
| Path not found | Nothing |

Activation records the query into palette history (section 11).

### ⌘K actions panel

* **⌘K** toggles a small dropdown (240 px wide, 6 px below the palette's
  bottom-right corner, surface colour ~97 % opaque, strong border, shadow) of
  actions for the selected file/folder row. Command rows have no actions, and
  ⌘K does nothing for them; the footer only advertises ⌘K when the selected
  row has actions.
* Folder actions: **Open folder**, **Open in new tab**, **Reveal in Finder**,
  **Copy path**.
* File actions: **Open file**, **Show in enclosing folder**, **Open folder in
  new tab**, **Reveal in Finder**, **Copy path**.
* Semantics:
  * Open folder / Open file — as activation.
  * Show in enclosing folder — navigate the active pane to the file's parent,
    then select and scroll to the file.
  * Open in new tab / Open folder in new tab — new tab in the active pane at
    the folder (or the file's parent, with the file selected and revealed).
  * Reveal in Finder — show the item selected in a Finder window
    (`open -R`).
  * Copy path — copy the absolute path as plain text.
  * Each action closes the palette and records history.
* While the panel is open: ↑/↓ move its highlight (clamped), Enter runs the
  highlighted action, Esc closes only the panel, ⌘K closes it; **any other
  key closes the panel and is then processed normally** (so typing continues
  the query). Clicking an action runs it. Highlighted action uses the
  **selected** background.

---

## 10. Keys inside the palette [core]

Rebindable palette-only actions (category "Palette text editing" in 35); they
act only while the palette is open and never collide with browsing shortcuts.

| Action | Default | Effect |
|---|---|---|
| Cursor to start | ⌘← | Caret to start, clear selection |
| Cursor to end | ⌘→ | Caret to end, clear selection |
| Select all | ⌘A | Select the whole query (no-op on empty query) |
| Delete to start | ⌃U | Delete everything before the caret, keep the rest; re-run search |
| Previous history | ↑ | Only when palette history is on (section 11) |
| Next history | ↓ | Only when palette history is on |

Fixed keys:

| Key | Effect |
|---|---|
| ↑ / ↓ | Move result selection (clamped, no wrap), keep it in view |
| Enter | Activate selected row |
| Esc | Close (or close the ⌘K panel first) |
| ← / → | Move caret one character; collapses a selection to its left/right edge |
| ⌥← / ⌥→ | Move by word; a word is a run of alphanumeric characters, so `_ - . /` and spaces are boundaries ("alpha_beta" → jumps land on "beta") |
| ⇧ + any of the above | Extend the selection (⌥⇧ selects a word at a time) |
| ⌫ | Delete selection, else the character before the caret; re-run search |
| ⌘V | Insert clipboard text (trimmed), replacing the selection; re-run search |
| ⌘K | Actions panel (section 9) |
| ⇧↩ | All hits in a results tab (spec 40 F19) |
| ⌘S | Save the query as a saved search (spec 40 F14) |
| other ⌘-combos | Ignored |

* Typed characters arrive through the macOS text input system so dead keys,
  press-and-hold accents and IMEs (e.g. Japanese) compose correctly; typing
  replaces any selection and re-runs the search.

---

## 11. Query history [nice]

### Behaviour

* Off by default (Settings › General › Command Palette › "Command palette
  history").
* When on, every activation (Enter, click, ⌘K action) with a non-empty query
  stores the trimmed query as the newest history entry; an identical older
  entry is removed first (no duplicates). At most **50** entries; oldest
  dropped.
* Previous history (default ↑): first press recalls the newest entry, further
  presses go older and stop at the oldest. Next history (default ↓) goes newer;
  stepping past the newest returns to an empty query. Recalling sets the
  query, puts the caret at its end and re-runs the search. Typing anything
  leaves history navigation (next ↑ starts from the newest again).
* History keys take precedence over result navigation when they share a key.
  NotFinder refinement (recommended): let ↑/↓ recall history only while the
  query is empty or still exactly the recalled entry; otherwise they move the
  result selection — so history doesn't make the result list un-navigable.

### Settings/persistence

* History is persisted in the app support folder and loaded at launch (even
  when the toggle is off, it is only recorded while on).

---

## 12. Footer [core]

* Left to right, small muted text, each hint a key cap (muted text on a faint
  chip) followed by a label:
  * **↩** + what Enter will do: "Open folder", "Open file", "Run" (commands),
    or "Open" (no selection).
  * **⇧↩ All results** and **⌘S Save** — only for a query that isn't blank or
    a path (spec 40 F19, F14).
  * **⌘K Actions** — only when the selected row has actions.
  * **↑↓ Navigate**
  * **esc Close**
* A hint that doesn't fit is left out, the last one first: labels are longer in
  other languages. The status always shows.
* Right-aligned status: **Indexing…** while no index exists yet, **Partial
  index** when the last build hit a limit, nothing otherwise.

---

## 13. Built-in commands [important]

* Commands are matched by name and shown above file results in fuzzy mode.
* Currently one command: **Settings** (⚙ icon, subtitle "Open NotFinder
  settings"). It matches when any alias — `settings`, `preferences`,
  `config` — starts with the lowercased query, or when the query's bigram
  similarity to an alias is ≥ 0.6 (typos like `setings`).
* The empty-query list (4.1) is the other command surface ("Copy current
  directory").
* The command list is designed to grow; new commands follow the same rule
  (aliases, prefix or Dice ≥ 0.6, shown first).

---

## 14. Acceptance examples [core]

Use a synthetic index (no disk) for unit tests in `nf-search`.

| Index (home-relative) | Query | Expected |
|---|---|---|
| `Code/app/src/lib.rs`, `Code/other/lib.rs`, `Code/app/README.md` | `lib app`, `app lib`, `src ap lib` | only `Code/app/src/lib.rs` |
| `x/y/z/plan/todo.txt`, `deep/er/still/plan.txt` | `plan` | `deep/er/still/plan.txt` first (name tier beats depth) |
| same | `plan todo` | only `x/y/z/plan/todo.txt` |
| `w/notes.md`, `w/notes.txt`, `w/old-notes.md`, `old/todo.md` | `notes !old` | `w/notes.md`, `w/notes.txt` |
| same | `^notes` | `w/notes.md`, `w/notes.txt` |
| same | `notes md$` | `w/notes.md`, `w/old-notes.md` |
| same | `'d-no` | `w/old-notes.md` |
| same | `!old` | nothing |
| `Docs/cafe`+U+0301`.txt`, `Docs/Me`+U+0301`xico` (folder) | `café`, `CAFÉ`, NFD `café`, `cafe` | the café file first |
| same | `méx` | the México folder first |
| `x/plan-final.pdf`, `x/y/plan.pdf`, `x/plans` (folder) | `plan` | `x/y/plan.pdf` first; `plan-final.pdf` not first |
| same | `plans` | `x/plans` first |
| `Documents`, `Downloads`, `Music` (folders), `Documents/a/DocumentSummary` | `dcouments` / `dwnloads` / `musc` | Documents / Downloads / Music first |
| `Docs/Report.pdf` | `rep` | title highlight on "Rep"; no subtitle highlight |
| same | `docs rep` | title "Rep" + subtitle highlight on "Docs" in the full path |
| `a/notes.txt`, `b/notes.txt`; folder `b` has frecency 10 | `notes` | `b/notes.txt` first (index order otherwise); bias ≤ 48 |
| `b/notes/x.txt`, `a/notes.txt`; `b` visited | `notes` | `a/notes.txt` first (frecency never beats a name match) |
| A very long PDF name containing f, i, n, d, e, r, 2 far apart; `Documents/Projects/finder2/src/main.rs` | `finder2 main.rs` | only the `main.rs` |
