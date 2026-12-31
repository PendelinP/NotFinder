# 31 — In-place filter and query operators

Behavioural spec for the per-tab in-place filter ("/") and the query operator
language shared by the filter, the command palette and Find Files (40 F32).

Crate: `nf-search` (operator parsing, size/date parsing, kind classes, name
scoring — all pure and unit-tested); app module `filter_bar.rs` (UI) and
`palette/` (palette use, see 30 §4.3/4.5).

---

## 1. The in-place filter [core]

### Behaviour

* Narrows the **current folder of the active tab** to the items that match a
  query, live on every keystroke. Each tab has its own filter state; switching
  tabs shows that tab's filter (or none).
* Ways to open it (on the active pane):
  * **/** (rebindable "Filter current folder");
  * **type-to-filter**: in the file list, pressing any single printable
    character that is not whitespace, with no ⌃/⌥/⌘ held, opens the filter
    pre-filled with that character (caret after it). Space is never captured
    (it toggles the preview). A key that is bound to a shortcut runs the
    shortcut instead;
  * clicking the **Filter pill** in the pane's bottom-right corner (shown when
    Settings › General › "Filter button" is on; default on).
* Opening starts with an empty query (or the typed character), which shows
  every item.
* The filter closes and clears when:
  * **Esc** is pressed in it;
  * **Enter** opens the top match (see below);
  * the tab navigates to another folder (any navigation clears the filter and
    any pending content search).

### UI

* A floating box anchored 16 px from the bottom-right corner of the pane,
  above whatever view is shown: rounded, surface colour ~95 % opaque, 1 px
  **accent** border, large shadow.
* Contents, left to right:
  * the label **Filter** — accent coloured when any operator is active, muted
    otherwise;
  * the editable query with a 1.5 px caret, or a highlighted selection span
    (accent ~40 %); when empty, a dim placeholder that advertises the
    operators: "kind: ext: size: date: tag: content:" (it has to fit beside
    the count);
  * at the right, small muted text: the **number of matching items**, or
    **searching…** while a `content:` search for the current term has not
    returned yet.
* Filter pill (when the filter is closed and the setting is on): a small
  rounded chip with a magnifier glyph and "Filter", surface ~90 % opaque,
  strong border; hover turns its text primary and its border accent. Clicking
  it makes that pane active, opens the filter and focuses it.

While two folders are compared, a filter concerns both lists (spec 44).

### Keys while the filter is open

| Key | Effect |
|---|---|
| typed characters | Insert at caret (replacing selection); dead keys / IME compose |
| ⌫ | Delete selection, else the character before the caret |
| ← / → | Caret by character (collapses a selection to its edge) |
| ⌥← / ⌥→ | Caret by word (alphanumeric runs) |
| ⌘← / ⌘→ | Caret to start / end |
| ⇧ + the above | Extend the selection |
| ⌘A | Select the whole query |
| ⌘C | Copy the selection, or the whole query if nothing is selected |
| ⌘V | Paste clipboard text (trimmed) |
| Enter | Open the **top** match (folder → navigate into it, file → open with default app) and close the filter; no match → nothing |
| Esc | Close and clear the filter |
| other ⌘-combos | Ignored (including ⌘P: the palette cannot open while the filter has focus) |

* All other keys (including ↑/↓) are swallowed while the filter is open.
  NotFinder addition [important] (same recommendation as 12-listing-views):
  let ↑/↓ move the focus within the filtered results without leaving the
  filter field, and let Enter open the focused match when there is one (the
  top match otherwise).

### What the filtered view shows

* List and Icons views show only the matching items, in filter order
  (below). The `..` (up one level) row is hidden while filtering, and
  "Group by Kind" section headers are suppressed.
* Selection operations work on what is displayed: Select All selects the
  filtered items; ⇧-click ranges, ⇧-arrow extension, marquee selection,
  Home/End/PgUp/PgDn and scroll-to-item all count filtered rows only.
* Column view columns and the Gallery filmstrip are **not** filtered (the
  filter box still shows and counts).
* When the folder's listing reloads (outside change picked up by the folder
  watcher, manual refresh, sort change), the filter is re-applied.

### Ordering

* Empty query, or a column sort is active (any sort other than "None"), or the
  query has no free text (operators only): matching items keep the list's
  current order.
* Otherwise: best name score (§2) first; ties → folders first, then
  case-insensitive alphabetical.

---

## 2. Name matching for the filter (and operator search) [core]

* Case-insensitive. Each candidate name gets a score, or is excluded:

  | Case | Score |
  |---|---|
  | Name equals the query | 100,000 |
  | Name starts with the query | 50,000 − L/4 |
  | Query is a subsequence of the name | 10,000 + subsequence quality − L/4 |
  | Bigram similarity (Sørensen–Dice) ≥ 0.5 | similarity × 5,000 − L/4 |
  | otherwise | excluded |

  L = name length in bytes of the lowercased name; first matching case wins.
* Subsequence quality is defined in 30 §4.2 (+6 contiguous, +10 at a word
  start after `/`, space, `_`, `-`, `.` or the name start, −index/4 per
  matched char, −length/8 once).
* The free text is matched as one string (spaces included) against the
  item's name; multiple words are not split into separate terms.
* Typo tolerance comes from the Dice fallback: "dcouments" still finds
  "Documents".

---

## 3. Query operator language [core]

Shared by the in-place filter and the palette's operator search.

### Tokenising

* The query is split on whitespace into tokens; a double-quoted part
  (quotes included) stays inside one token, so a phrase keeps its
  spaces. An unclosed quote runs to the end.
* A token of the form `key:value` with a **non-empty value** is an operator
  candidate. Keys are case-insensitive. The value is everything after the
  **first** colon (so values cannot contain spaces).
* A token with an unknown key, an empty value, or a value that does not parse
  is kept as **plain text** — a stray colon never swallows the query
  (`re:invent` stays text).
* The **free text** is the plain-text tokens joined with single spaces.
* All operators combine with AND. Within `kind:`, `ext:` and `in:`, repeated
  tokens combine with OR: an item has only one kind, extension and place. It
  can have many tags, so repeated `tag:` tokens combine with AND.

### `kind:` / `type:` [core]

Value (case-insensitive) must be one of the words below; anything else →
plain text.

| Class | Words | Matches |
|---|---|---|
| Folder | folder, folders, dir, directory | folders only |
| Image | image, images, img, picture, photo, pic | files: jpg jpeg png gif heic heif tiff tif bmp webp svg ico raw |
| Video | video, videos, movie, movies, film | files: mp4 mov avi mkv webm m4v mpg mpeg wmv flv |
| Audio | audio, music, sound, song | files: mp3 wav flac aac m4a ogg aiff aif opus |
| PDF | pdf, pdfs | files: pdf |
| Document | doc, docs, document, documents, text | files: doc docx txt md rtf pages key numbers xls xlsx ppt pptx odt csv tsv log |
| Archive | archive, archives, zip, compressed | files: zip tar gz tgz bz2 tbz xz txz 7z rar |
| Code | code, source, src | files: rs go py js ts tsx jsx c cpp cc h hpp java swift zig rb php sh json toml yaml yml html css sql lua kt scala |
| App | app, apps, application | anything (file or folder) whose extension is `app` |

* Extension = the part after the last dot of the name, lowercased. Except for
  Folder and App, every class matches files only.

### `ext:` / `extension:` [core]

* Value: an extension, leading dots stripped, lowercased (`ext:.PNG` =
  `ext:png`). Matches items whose last extension equals it
  (case-insensitive). Items without an extension never match. Applies to
  folders too (a folder `Foo.app` matches `ext:app`).
* Several `ext:` tokens OR together (`ext:jpg ext:png`).

### `size:` [core]

| Syntax | Meaning |
|---|---|
| `size:>N` or `size:>=N` | at least N (inclusive in both cases) |
| `size:<N` or `size:<=N` | at most N (inclusive in both cases) |
| `size:A..B` | between A and B inclusive |
| `size:N` (bare) | at least N |

* N: a number (decimals allowed) with an optional unit, case-insensitive:
  none or `b` = bytes, `k`/`kb` = ×1,024, `m`/`mb` = ×1,048,576, `g`/`gb` =
  ×1,073,741,824. Negative or unparseable → the token is plain text.
  Examples: `500`, `10k`, `2mb`, `1.5g`, `1mb..5mb`.
* Folders **never** match a `size:` filter (folder sizes are not computed for
  filtering).
* If several `size:` tokens are given, the last valid one wins.

### `date:` / `modified:` / `mtime:` [core]

Filters on the modification time, in the local time zone. "Midnight N days
ago" means 00:00 local time on the calendar day N days before today.

| Value | Matches modification time |
|---|---|
| `today` | ≥ midnight today |
| `yesterday` | ≥ midnight yesterday and < midnight today |
| `week`, `thisweek` | ≥ midnight 7 days ago |
| `month`, `thismonth` | ≥ midnight 30 days ago |
| `year` | ≥ midnight 365 days ago |
| `Nd`, `Nw`, `Nm`, `Ny` (`60d`, `3w`, `6m`, `2y`) | ≥ midnight N days ago; a week, month and year count as 7, 30 and 365 days |
| `>YYYY-MM-DD` or `>=YYYY-MM-DD` | ≥ midnight of that date (both forms inclusive) |
| `<YYYY-MM-DD` or `<=YYYY-MM-DD` | < midnight of that date (both forms **exclusive** of that day) |

* A bare date without a comparator, or an invalid date, makes the token plain
  text. Dates before 1970 are invalid.
* A lower bound and an upper bound can be combined from two tokens
  (`date:>2024-01-01 date:<2024-02-01` = January 2024). A later token setting
  the same bound overrides an earlier one (`yesterday` sets both bounds).
* Items whose modification time is unknown never match a date filter.

### `content:` / `text:` / `contains:` [important]

* Value: a single word or token (no spaces; case preserved as typed).
* Matches items whose **text content** contains the value, using Spotlight's
  full-text index: case- and diacritic-insensitive substring match on the
  indexed text content attribute, scoped with Spotlight's "only in" folder
  option. Double quotes in the value are removed before querying.
* Only files Spotlight has indexed can match (excluded volumes, unindexed
  folders and unsupported formats return nothing).
* If several `content:` tokens are given, the last one wins.

### Metadata operators [nice]

`taken:`, `duration:` / `length:`, `pages:`, `width:` and `height:` filter
on the values of the List view's metadata columns (spec 40 F30): `taken:`
takes the values of `date:`; `duration:` takes lengths (`>10m`, `<30s`,
`1m..5m`, `>=3:25`; a bare number is seconds); the others take whole
numbers. Comparators work as for `size:`. Items without the value
(folders, other kinds, metadata not read yet) never match. The filter
reads every file's metadata and shows "searching…" meanwhile.

### `in:` [important]

* Value: a folder. With a leading `/` or `~` it is a **path**: items
  anywhere below that folder match (`in:~/Documents`, `in:/Volumes/Backup`).
  Otherwise it is a **folder name**, or several names joined with `/`, that
  must appear as whole folders, in that order, somewhere in the item's path
  (`in:Projects`, `in:work/app`). Case-insensitive; quotes allow spaces
  (`in:"My Files"`); a trailing `/` is ignored.
* The folder itself is not "in" itself; only what lies below it matches.
* Several `in:` tokens OR together.
* Items whose path is unknown never match. The palette searches the home
  index, so a path outside home finds nothing there.

### `name:` [important]

* Value: a wildcard pattern for the **whole** name: `*` is any run of
  characters (also none), `?` exactly one (`name:IMG_????.jpg`,
  `name:*backup*`). Case-insensitive; quotes allow spaces
  (`name:"my *.txt"`). No other characters are special.
* Several `name:` tokens must all match.

### `tag:` / `tags:` [important]

* Value: the name of a Finder tag (spec 40 F38). Matches files and folders
  that have it (`tag:invoice`); quotes allow spaces (`tag:"Client A"`). Case
  and how accents are stored don't matter; `tag:grun` doesn't find "Grün".
* The **whole** name has to match, as for `name:` and `ext:`. The same
  wildcards help with parts of it: `tag:cli*` finds "Client A" and
  "Client B". Without them `!tag:a` would drop every tag that starts with an
  a.
* `tag:*` matches every item with a tag, `!tag:*` every one without.
* Several `tag:` tokens must **all** be on the item
  (`tag:invoice tag:open`).
* **A colour tag is found by its English name and by the one Finder uses on
  this Mac**: on a German Mac both `tag:red` and `tag:rot` find "Rot", and
  also "Red" on files from an English Mac. "Gray" and "Grey" are the same.
  Names in other languages don't count, because they are also words and
  people: `tag:purple` doesn't find the tag "Viola", which is purple in
  Italian. Values with wildcards go by the names as they are.
* Only the name counts, not the colour: `tag:red` doesn't find the tag
  "Work" because its dot is red.
* Servers and phones have no tags: there `tag:` matches nothing and `!tag:`
  drops nothing.
* The filter goes by the tags in the listing. The palette asks Spotlight
  (30 §4.5), as for `content:`, so it finds only what Spotlight has indexed,
  and a new tag after a few seconds.
* No tags are suggested while typing, as no other operator suggests its
  values.

### Exclusions: `!kind:`, `!ext:`, `!in:`, `!name:`, `!tag:` [important]

* A `!` before one of these operators drops the items it would match
  (`!ext:tmp`, `!kind:folder`, `!in:node_modules`, `!name:*backup*`,
  `!tag:done`); the value is read as for the operator itself.
* `!in:` drops the folder itself as well as everything below it
  (`!in:node_modules` leaves out the `node_modules` folders too).
* Exclusions combine with AND with everything else: an item is kept only
  if no exclusion matches it. An item whose path is unknown is not ruled
  out by `!in:`.
* `!` before any other key (`!size:`, `!date:`, `!content:`, the metadata
  operators), or before a value that doesn't parse, leaves the token plain
  text.

### Other keys

* There are no other operators. Any other `key:value` token is plain text.

---

## 4. Content search in the filter [important]

### Behaviour

* Whenever the filter text changes, NotFinder checks the parsed `content:`
  term:
  * no `content:` → drop any previous content results;
  * same term as the results already held → nothing to do;
  * new term → run a Spotlight content query **scoped to the tab's current
    folder** on a background thread. A generation counter makes sure only the
    latest query's results are applied.
* Until results for the **current** term arrive, the filtered list is empty
  and the count shows **searching…**. When they arrive, an item matches only
  if its full path (current folder + name) is among the hits; the other
  operators and the free text apply on top.
* Hits in subfolders are ignored by the filter (only direct children of the
  current folder are listed).

### Details & edge cases

* Clearing the filter (Esc, navigation) discards content results.
* An empty term after trimming returns no hits.
* Content search never blocks the UI; a slow Spotlight just leaves
  "searching…" showing.

---

## 5. How the palette uses operators [core]

* The palette parses the trimmed query with the same tokeniser. If it
  contains any **valid** operator (`content:`, `kind:`, `ext:`, `size:`,
  `date:`, `tag:`, or a metadata operator), it switches to operator search over the home index (or
  Spotlight content search across home) — full rules in 30 §4.5.
* Differences from the filter:

| | In-place filter | Palette operator search |
|---|---|---|
| Scope | Current folder's listing (direct children, respects "show hidden") | Home index (hidden & noise folders excluded); `content:` and `tag:` use Spotlight over all of home |
| `content:` | Spotlight scoped to the folder; "searching…" until done | Spotlight scoped to home, first 4,000 hits |
| `tag:` | The tags in the listing | Spotlight scoped to home, first 20,000 hits |
| Free text | Name score §2, ranks unless a sort is active | Name score §2; ranks; alphabetical when no free text |
| size/date metadata | From the listing | `stat` of the candidates, best first, until there are enough hits |
| `taken:`, `duration:`, `pages:`, `width:`, `height:` | Every file's metadata read (spec 40 F30) | The same, for at most 20,000 files |
| Result cap | none | 40 |
| fzf syntax (`!x`, `^x`, `x$`, `'x`) | not supported (plain text) | not supported in operator mode |

* A query with no valid operator goes to the palette's fuzzy file search
  (30 §5) instead, where fzf syntax applies.
* The third place is the *File name* field of Find Files, which reads the
  folder from the disk and needs no index (40 F32).

---

## 6. Acceptance examples [core]

Synthetic entries (name, folder?, size, modified now) for parser tests:
`report.pdf` (2,000,000 B), `photo.png` (500,000 B), `notes.txt` (1,000 B),
`Projects` (folder), `archive.zip` (50,000,000 B).

| Query | Free text | Matches |
|---|---|---|
| `kind:pdf` | — | report.pdf |
| `kind:image kind:pdf` | — | report.pdf, photo.png |
| `kind:folder` | — | Projects |
| `ext:.TXT` | — | notes.txt |
| `size:>1mb` | — | report.pdf, archive.zip |
| `size:<1k` | — | notes.txt (1,000 ≤ 1,024) |
| `size:100k..3mb` | — | report.pdf, photo.png |
| `size:big` | `size:big` | (plain text; name match only) |
| `date:today kind:doc` | — | notes.txt |
| `kind:spaceship notes` | `kind:spaceship notes` | (unknown kind → plain text) |
| `report kind:pdf` | `report` | report.pdf |
| `content:invoice` | — | items in the folder whose text contains "invoice" (after Spotlight returns) |
| `TODO:` | `TODO:` | (empty value → plain text) |
| `tag:""` | `tag:""` | (empty value → plain text) |
| `date:2024-05-01` | `date:2024-05-01` | (no comparator → plain text) |

With tags, `invoice.pdf` (Red, Client A), `offer.pdf` (Client B) and
`notes.txt` (none):

| Query | Matches |
|---|---|
| `tag:RED` | invoice.pdf |
| `tag:"client a" inv` | invoice.pdf |
| `tag:client` | nothing (whole names) |
| `tag:client*` | invoice.pdf, offer.pdf |
| `tag:red tag:"client b"` | nothing (all of them) |
| `tag:* !tag:red` | offer.pdf |
| `!tag:*` | notes.txt |

Name-score cases: `Documents` vs query `documents` → exact (100,000);
`doc` → prefix; `dcm` → subsequence; `dcouments` → Dice ≥ 0.5 fallback;
`xyz` vs `Documents` → excluded.
