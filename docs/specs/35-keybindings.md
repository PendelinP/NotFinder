# 35 — Keybindings, shortcut reference and menu bar

Behavioural spec for every rebindable action, its default shortcut and
category, the fixed keys, how recording and conflict detection work, reset,
presets, persistence, the F1 shortcut reference and the macOS menu bar.

App module `keymap/` (`mod.rs` registry + dispatch helpers, `presets.rs`,
`record.rs`); UI in `settings/keybindings.rs`; actions in `actions.rs`;
menus in `app/menus.rs`.

---

## 1. Model [core]

### Behaviour

* Every user command is an **action** with: a stable id (used for
  persistence; NotFinder's own dotted ids are suggested below), a label, a
  category, a **context** (Browser or Palette-editing), an optional built-in
  hint, and a default keystroke per preset.
* Each action has **at most one** keystroke. "Unbound" is a valid state.
  Several actions are unbound by default.
* Two contexts:
  * **Browser** — all ordinary actions; dispatched from the main window.
  * **Palette editing** — text-editing actions that only act while the
    command palette is open. They may share keystrokes with Browser actions
    (⌘A selects all files in the browser and the whole query in the palette)
    without conflicting.
* **Presets** [important]: **macOS** (default) and **Windows Explorer**
  (section 3). The user picks a preset at the top of the Keybinds page
  (segmented control) and can override single actions on top of it. Switching
  presets keeps the user's overrides.
* Changes apply immediately in all windows and are persisted at once.

### Keystroke format

* Canonical form: modifiers in the fixed order **⌘ ⌃ ⌥ ⇧**, then the key as
  GPUI reports it (lowercase letters/digits, `enter`, `escape`, `backspace`,
  `delete` (forward delete), `tab`, `space`, arrows `up/down/left/right`,
  `home`, `end`, `pageup`, `pagedown`, `f1`…`f12`, punctuation such as `/`,
  `[`, `]`, `=`, `-`).
* GPUI reports shifted punctuation as the shifted character without a ⇧
  modifier: ⇧⌘. arrives as ⌘ + `>`. Bindings must be stored the way they
  arrive so they match.
* **Display**: modifier symbols ⌘ ⌃ ⌥ ⇧ followed by the key, with key
  symbols ↩ (enter), ⎋ (escape), ⌫ (backspace), ⌦ (forward delete), ↑ ↓ ← →,
  ⇥ (tab), and `Space` spelled out (⇧Space); anything else upper-cased (`F1`,
  `P`, `/`). A key that is itself `-` must display correctly (`⌘-`, and a bare
  `-`).
  NotFinder addition [nice]: show shifted punctuation the way the user typed
  it (⇧⌘.) rather than ⌘>.

### Typed keys

The settings search (34 §3) finds a shortcut by its keys, because ⌘ is hard to
type (`keymap/typed.rs`):

* Modifiers in any order, as words or symbols: `cmd`/`command`,
  `ctrl`/`control`, `alt`/`opt`/`option`, `shift`, `fn`, then the key. Between
  them a space, "+", "-" or nothing after a symbol: "cmd shift n", "cmd+shift+n",
  "⇧⌘N".
* Keys without a character have names: `enter`/`return`, `esc`, `space`, `tab`,
  `up`, `home`, `pgup`, `f5`, …. `delete` is ⌫ and ⌦, because keyboards
  disagree. In another language its words work as well ("befehl umschalt n").
* Shifted punctuation is found either way: "cmd shift ." and "cmd >".
* A letter or digit alone is the start of a word, not a key.

---

## 2. Actions and default shortcuts [core]

Canonical order = table order (used for runtime precedence, section 6). The
Keybinds page groups rows under the category headings in this order.
"Hint" = an additional fixed key shown in small muted text under the label.

### Palette & search

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `palette.toggle` | Command palette | ⌘P | Opens/closes the palette (30) |
| `palette.search` | Search… | ⌘F | NotFinder addition: opens the palette (never closes it); same as View › Search… |
| `find.files` | Find Files… | ⌥⌘F | Opens a Find Files tab on the current folder (40 F32) |
| `filter.open` | Filter current folder | / | Opens the in-place filter (31) |
| `search.save` | Save Search… | — | Saves the tab's filter or search (40 F14) |
| `search.edit` | Edit Search… | — | Changes what a results tab searches for, or where (40 F14) |

### Tabs & panes

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `window.new` | New window | ⌘N | Another main window on the same folder (10) |
| `window.close` | Close window | ⇧⌘W | With all its tabs, as the red button (10) |
| `window.close_all` | Close all windows | ⌥⇧⌘W | They come back together (10) |
| `window.open_folder` | Open folder in new window | ⇧⌘↩ | Focused item, if it is a folder |
| `tab.new` | New tab | ⌘T | New tab in the active pane, same folder |
| `tab.close` | Close tab | ⌘W | Closing a pane's last tab removes the pane; the very last tab closes the window |
| `tab.close_others` | Close other tabs | ⌥⌘W | Those of the active pane (11). Hint: "With a single tab: closes all windows": in a window with a single tab and in the Settings window its key runs `window.close_all`, as in Finder |
| `tab.next` | Next tab | ⌃⇥ | Cycles within the active pane, wraps |
| `tab.prev` | Previous tab | ⌃⇧⇥ | Cycles backwards, wraps |
| `pane.switch` | Switch split pane | ⌥⇥ | Activates the other pane when split |
| `tab.open_folder` | Open folder in new tab | ⌘↩ | Focused item, if it is a folder |

### Navigation

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `nav.open` | Open | ⌘O | Folder: enter; file: open with default app. Extra key ⌘↓ (section 4), as in Finder |
| `nav.parent` | Enclosing folder | ⌘↑ | Hint: "Also ⌫". Goes to the parent and selects the folder you came from |
| `nav.back` | Back | ⌘[ | Pane history |
| `nav.forward` | Forward | ⌘] | |
| `nav.goto` | Go to folder… | ⇧⌘G | Turns the path bar into an editable field |
| `nav.home` | Go to Home | ⇧⌘H | |
| `nav.desktop` | Go to Desktop | ⇧⌘D | |
| `nav.downloads` | Go to Downloads | ⌥⌘L | |
| `nav.documents` | Go to Documents | ⇧⌘O | |
| `nav.applications` | Go to Applications | ⇧⌘A | `/Applications` |
| `nav.recents` | Go to Recents | ⇧⌘F | The files opened lately (spec 40 F27) |
| `nav.trash` | Go to Trash | — (unbound) | What is in the Trash (spec 40 F33) |
| `nav.refresh` | Refresh (syncs cloud folders) | ⌘R | Re-lists the folder; inside a cloud-provider folder, also asks the provider to sync |

### Selection & clipboard

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `sel.all` | Select all | ⌘A | All displayed items (filtered ones only, when filtering) |
| `clip.copy_files` | Copy files | ⌘C | Selection (or focused item) to the system pasteboard as files |
| `clip.cut_files` | Cut files (paste moves them) | ⌘X | Marks for move; the next paste of the same items moves them |
| `clip.paste` | Paste files | ⌘V | Copies, or moves after a cut |
| `clip.paste_move` | Move pasted files here | ⌥⌘V | Always moves |
| `clip.copy_path` | Copy path | — (unbound) | Focused item's absolute path as text |
| `stack.add` | Add to Drop Stack | ⌘S | Selection (or focused item) onto the Drop Stack (spec 43) |
| `stack.move_here` | Move Drop Stack here | ⇧⌘V | Everything on the stack into the current folder |
| `stack.copy_here` | Copy Drop Stack here | — | The same as copies |
| `stack.move_next_here` | Move next Drop Stack group here | ⌃⌘V | Only the group whose turn it is (spec 43) |
| `stack.copy_next_here` | Copy next Drop Stack group here | — | The same as a copy |
| `stack.clear` | Clear Drop Stack | — | Touches no file |

### File operations

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `file.new_file` | New file | — | Creates an empty file and starts renaming it |
| `file.new_folder` | New folder | ⇧⌘N | Creates a folder and starts renaming it |
| `file.rename` | Rename | F2 | Inline rename of the focused item |
| `file.batch_rename` | Rename selected items… | ⇧⌘R | Batch rename dialog (a single item falls back to inline rename) |
| `file.duplicate` | Duplicate | ⌘D | |
| `file.alias` | Make alias | — | |
| `file.symlink` | Make symlink (in the other pane when split) | — | Links for the selection |
| `file.compress` | Compress | — | Zip of the focused item |
| `file.edit_tags` | Edit tags | ⌃T | The tag picker for the selection (40 F38) |
| `file.trash` | Move to Trash | ⌘⌫ | Hint: "Also ⌦ (forward delete, fn⌫)"; in the Trash: delete immediately, after asking |
| `file.delete_now` | Delete immediately… | ⌥⌘⌫ | Asks for confirmation, then deletes permanently |
| `file.empty_trash` | Empty Trash… | ⇧⌘⌫ | Asks for confirmation, then deletes everything in the Trash (spec 40 F33) |
| `file.undo` | Undo last file operation | ⌘Z | |
| `file.redo` | Redo | ⇧⌘Z | |
| `file.reveal` | Reveal in Finder | — | |
| `file.share` | Share… | ⇧⌘S | macOS share picker at the mouse position (local items) |
| `file.info` | Get Info | ⌘I | Get Info dialog (32 §7) |

### View

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `view.icons` | View as Icons | ⌘1 | ⌘1–⌘4 as in Finder |
| `view.list` | View as List | ⌘2 | |
| `view.columns` | View as Columns | ⌘3 | |
| `view.gallery` | View as Gallery | ⌘4 | |
| `view.hidden` | Show / hide hidden files | ⇧⌘. | Toggles the preference, re-lists all panes, shows a transient notice "Showing hidden files" / "Hiding hidden files" |
| `view.sidebar` | Hide / show sidebar | ⌃⌘S | As in Finder; same as View › Hide/Show Sidebar |
| `view.folder_view` | Remember / forget this folder's view | — | Spec 40 F41 |
| `compare.folders` | Compare folders | — | Compares the folders of a split, or ends that (spec 44) |
| `compare.swap` | Compare folders: swap sides | — | The copy becomes the master |
| `compare.only_differences` | Compare folders: only differences | — | Hides what is the same |
| `compare.subfolders` | Compare folders: subfolders | — | Lists the items in the folders on both sides |
| `compare.contents` | Compare folders: by contents | — | Reads the files instead of going by date and size |
| `compare.select` | Compare folders: select to copy | — | What the copy lacks, in the master's list |
| `compare.copy` | Compare folders: copy what is selected | — | From the master to the copy, each item into its folder |

### Preview

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `preview.quicklook` | Quick Look | ⌘Y | System Quick Look panel; on servers and phones the preview (32 §5). Hint: "Also Space" while Space is its extra key (section 4) |
| `preview.toggle` | Show / hide preview | ⇧⌘P | The preview pane (32 §5). Hint: "Also ⇧Space" while ⇧Space is its extra key. Its default gives way to any other action on it (section 4) |
| `preview.scroll_up` | Scroll preview up | ⌥↑ | 120 px |
| `preview.scroll_down` | Scroll preview down | ⌥↓ | 120 px |
| `preview.zoom_in` | Zoom in | ⌘=, ⌘+ | The PDF in the preview; without one, the icons in Icon view (12) |
| `preview.zoom_out` | Zoom out | ⌘- | Likewise |
| `preview.zoom_fit` | Reset zoom | ⌘0 | The PDF to 100 % = fit width, or the default icon size |

### Help

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `help.shortcuts` | Keyboard shortcuts | F1 | Shortcut reference overlay (section 9) |

### Palette text editing (Palette context)

| Suggested id | Label | macOS default | Notes |
|---|---|---|---|
| `palette.cursor_start` | Palette: cursor to start | ⌘← | |
| `palette.cursor_end` | Palette: cursor to end | ⌘→ | |
| `palette.select_all` | Palette: select all | ⌘A | |
| `palette.delete_to_start` | Palette: delete to start | ⌃U | |
| `palette.history_prev` | Palette: previous history | ↑ | Only when palette history is on |
| `palette.history_next` | Palette: next history | ↓ | Only when palette history is on |

The macOS defaults above are conflict-free (a unit test must assert this for
every preset).

---

## 3. Windows Explorer preset [important]

NotFinder-specific preset for people coming from Windows (ARCHITECTURE).
Every action not listed keeps its macOS default. ⌘ stands in for Ctrl.

| Action | Windows Explorer preset |
|---|---|
| Open | ↩ (Return opens the focused item instead of renaming), ⌘↓, extra key ⌘O (section 4) |
| Rename | F2 |
| Move to Trash | ⌦ (forward delete / fn⌫) |
| Delete immediately… | ⇧⌦ |
| Enclosing folder | ⌥↑ (and fixed ⌫ still goes up) |
| Back / Forward | ⌥← / ⌥→ |
| Refresh | F5 |
| Go to folder… | ⌘L |
| Search… | ⌘F (palette) |
| Scroll preview up / down | unbound (⌥↑ is taken by Enclosing folder) |
| Show / hide preview | Space |
| Quick Look | ⌘Y, extra key ⇧Space (section 4) |

* Copy/Cut/Paste stay ⌘C/⌘X/⌘V (with cut-then-paste moving, as in Explorer).
* A preset default that deliberately takes over a fixed key (↩, ⌦) replaces
  that fixed behaviour and is **not** reported as a conflict.
* The "Return opens items" toggle (34 §4.1) still exists; under this preset
  Return opens regardless of the toggle because the binding takes precedence.

---

## 4. Fixed (non-rebindable) keys [core]

### In the file browser

| Key | Effect |
|---|---|
| ↑ ↓ ← → | Move the selection (grid-aware in Icons; across columns in Column view) |
| ⇧ + arrows | Extend the selection from a pivot (not in Column view) |
| Home / End / PgUp / PgDn | First / last item, page up / down (⇧ extends); not in Column view |
| Space, ⇧Space | Quick Look and the preview, unless another action is bound to them (see below) |
| ↩ | Rename: the item **under the mouse pointer** if it belongs to that pane's current folder and still exists, else the focused item. With "Return opens items" on: open the focused item (never the hovered one) |
| ⌫ | Enclosing folder |
| ⌦ (fn⌫) | Move the selection to the Trash (same confirmation flow as ⌘⌫) |
| Esc | Clear the selection |
| any printable character (no ⌃/⌥/⌘, not space) | Type-to-filter (31 §1) |

Keyboard navigation takes over from the mouse: after an arrow/Home/End/Page
key, ↩ acts on the keyboard selection, not on a row the pointer happens to
rest on, until the pointer moves onto a row again.

**Space and ⇧Space.** The macOS preset follows Finder: Space and ⌘Y are Quick
Look, ⇧⌘P is the preview, which also gets ⇧Space. The Windows Explorer preset
keeps Space for the preview:

| Preset | Quick Look | Show / hide preview |
|---|---|---|
| macOS | ⌘Y, extra key **Space** | ⇧⌘P, extra key **⇧Space** |
| Windows Explorer | ⌘Y, extra key **⇧Space** | Space |

* An **extra key** stays with its action when the action gets another shortcut
  or is cleared. A default belongs to its action only until the user changes
  that shortcut.
* The extra keys and the preview's defaults give way to **any** other action
  bound to them, wherever it stands in the canonical order.
* The hint, the shortcut reference (section 9), the menus (section 10) and the
  Preview setting's description (34 §4.2) show the keys that really work: a
  key that gave way is not shown for its old action. Only the chip keeps
  showing the binding, marked as a conflict (section 7).

**⌘O and ⌘↓.** Both open the focused item, as in Finder, whose menu shows ⌘O
too ([#148](https://github.com/PendelinP/NotFinder/issues/148)). ⌘↓ is the
extra key in the macOS preset, ⌘O in the Windows Explorer preset. The defaults
of Open give way like the preview's, so whoever had put something else on ⌘O
keeps it.

In the macOS preset:

| Changed | Space | ⇧Space | Conflict |
|---|---|---|---|
| nothing | Quick Look (and ⌘Y) | Preview (and ⇧⌘P) | — |
| Quick Look → Space (also from before Space was its key) | Quick Look | Preview (and ⇧⌘P) | — |
| Preview → Space | Preview | Preview | Preview: built-in Space |
| Quick Look → ⇧Space | Quick Look | Quick Look | Quick Look: built-in ⇧Space |
| Preview → Space, Quick Look → ⇧Space | Preview | Quick Look | — |

In the Windows Explorer preset:

| Changed | Space | ⇧Space | Conflict |
|---|---|---|---|
| nothing | Preview | Quick Look (and ⌘Y) | — |
| Quick Look → Space | Quick Look | Quick Look | Both rows: both are bound to Space |
| Preview → ⇧Space | nothing | Preview (Quick Look keeps ⌘Y) | Preview: built-in ⇧Space |
| both (swapped) | Quick Look | Preview | — |

### App level (always, not listed on the Keybinds page)

| Key | Effect |
|---|---|
| ⌘, | Open Settings |
| ⌘Q | Quit NotFinder |

### Inside overlays

The palette (30 §10), the in-place filter (31 §1), rename fields, the path
editor, dialogs and the context menu handle their own keys while open and
swallow everything else (modal), so shortcuts never fire underneath them.

---

## 5. Recording a new shortcut [core]

### Behaviour

* Each row on the Keybinds page and in the settings search (34 §3): label (primary) with the optional hint
  (small, muted) and, when conflicting, a red note; on the right a **chip**
  (min 150 px, small text, surface background) showing the binding, or a
  muted **Unbound**.
* Clicking a chip starts recording for that action: the chip gets an accent
  border and reads "Press keys… (⌫ clear, esc cancel)"; keyboard focus moves
  to the Settings view. Only one action records at a time (clicking another
  chip switches to it).
* While recording, the next key press decides:

  | Key press | Result |
  |---|---|
  | Esc with no modifiers | Cancel; binding unchanged |
  | ⌫ with no modifiers | Clear: the action becomes Unbound |
  | a lone modifier (⌘, ⌃, ⌥, ⇧, fn) | Ignored; keep waiting |
  | anything else (including ⇧⌫, ⌥⌘⌫, ⇧Esc, F-keys, bare letters) | Recorded as the new binding |

* A recorded binding is applied and saved immediately; conflicts are shown
  right away (section 7) but the binding is kept.
* Keys pressed while recording never reach the file browser (relevant for
  the Settings tab).

---

## 6. Dispatch precedence [core]

1. Modal states first (open dialogs, rename, path editing, in-place filter,
   focused terminal bar except ⌘P, open context menu).
2. Palette closed: the keystroke is looked up among **Browser** actions; if
   bound, that action runs and the key is consumed. When the palette is open,
   only the Command palette toggle is looked up here.
3. Fixed browser keys (section 4).
4. Palette open: palette-editing actions (history ones only when history is
   on), then ⌘K, then the palette's fixed keys.

* A binding beats a fixed key: binding Esc to Get Info makes Esc open Get
  Info instead of clearing the selection (this is what the conflict warning is
  for).
* If several actions in the same context share a keystroke, **only the first
  in canonical order runs**. The preview's defaults come last
  (section 4).
* In a Settings tab only a few actions run (34 §2).

---

## 7. Conflict detection [core]

### Behaviour

* An action conflicts when it has a binding and either:
  * another action **in the same context** has the identical keystroke; or
  * it is a Browser action bound to one of the fixed browser keys: ↩, ⌫, ⌦,
    Esc, ↑, ↓, ←, →, Home, End, PgUp, PgDn (unless the active preset itself
    assigned that key, section 3); or
  * it is a Browser action bound to an extra key of another action (Space and
    ⇧Space, section 4). That no longer counts once the user has changed or
    cleared the other action's own shortcut, so giving Quick Look and the
    preview each other's keys is not a conflict.
* Conflicting rows: the chip border turns red (`#ef4444`) and a red note
  under the label reads like "Also used by Copy files, built-in ↩ (rename /
  open) — only one will run". Fixed keys are named descriptively (e.g. "Space
  (Quick Look)", "⌫ (enclosing folder)", "fn⌫ (Move to Trash)", "Esc (clear
  selection)").
* A red-outlined banner above the list states how many shortcuts conflict
  (every row involved counts) and asks the user to rebind or clear one of
  each pair. No banner when there are none.
* The row being recorded is not marked as conflicting while recording.

---

## 8. Reset and persistence [core]

* **Reset Shortcuts to Default** (bottom of the page; destructive-red hover,
  no confirmation): stops any recording and removes all user overrides, so
  every action returns to the **current preset's** default.
* Persisted in `keymap.json`: the chosen preset and the user's overrides
  (action id → keystroke, or explicitly unbound). Loading starts from the
  preset's defaults and applies overrides; unknown ids are ignored; a broken
  file means "preset defaults" (logged). New actions added in later versions
  automatically get their default binding.

---

## 9. Shortcut reference overlay (F1) [important]

### Behaviour

* Opened by **F1** (rebindable "Keyboard shortcuts") or by clicking
  "F1 · Shortcuts" at the left of the status bar.
* Modal card 520 × 560 px over a black ~40 % backdrop; title "Keyboard
  Shortcuts", a muted note on the right ("Rebind in Settings · F1 / Esc to
  close").
* A filter field below the title: typing filters (case-insensitive) by action
  label or key text; placeholder "Type to filter…"; ⌫ deletes; IME
  composition works.
* The list (26 px rows, scrollable; hover background): every **bound Browser
  action** with the keystrokes that run it (live — reflects rebinding; Quick
  Look and the preview with their extra keys, section 4), plus the fixed keys
  described as:
  Move the selection (↑ ↓ ← →), Extend the selection (⇧ + arrows), First /
  last item (Home / End), Page up / down (PgUp / PgDn), Rename (↩) — or "Open
  the selection (↩)" when "Return opens items" is on, Enclosing folder (⌫), Move
  to Trash (fn ⌫), Clear the selection (Esc), Filter this folder (type any
  letter), Palette actions for a result (⌘K in the palette), Save the
  palette's search (⌘S in the palette).
  Palette-editing actions are not listed.
* Sorted alphabetically by description. Keys are shown in small muted chips
  on a hover-coloured background, right-aligned.
* Closes with F1, Esc or a click on the backdrop.

---

## 10. Menu bar [core]

NotFinder installs these menus. Menu items trigger the same actions as the
shortcuts and act on the focused main window's active pane.

| Menu | Item | Action | Shortcut shown |
|---|---|---|---|
| **NotFinder** | Settings… | open Settings (34 §1) | ⌘, |
| | — separator — | | |
| | Quit NotFinder | quit | ⌘Q |
| **File** | New Window | `window.new` | ⌘N |
| | New Tab | `tab.new` | ⌘T |
| | New Folder | `file.new_folder` | ⇧⌘N |
| | — separator — | | |
| | Close Tab | `tab.close` | ⌘W |
| | with ⌥: Close Other Tabs | `tab.close_others` | ⌥⌘W |
| | Close Window | `window.close` | ⇧⌘W |
| | with ⌥: Close All | `window.close_all` | ⌥⇧⌘W |
| | Move to Trash | `file.trash` | ⌘⌫ |
| | Empty Trash… | `file.empty_trash` | ⇧⌘⌫ |
| **Edit** | Add to Drop Stack | `stack.add` | ⌘S |
| | Drop Stack › Move Next Group Here | `stack.move_next_here` | ⌃⌘V |
| | Drop Stack › Copy Next Group Here | `stack.copy_next_here` | — |
| | Drop Stack › Move Everything Here | `stack.move_here` | ⇧⌘V |
| | Drop Stack › Copy Everything Here | `stack.copy_here` | — |
| | Drop Stack › Clear Drop Stack | `stack.clear` | — |
| **View** | as Icons | `view.icons` | ⌘1 |
| | as List | `view.list` | ⌘2 |
| | as Columns | `view.columns` | ⌘3 |
| | as Gallery | `view.gallery` | ⌘4 |
| | Remember/Forget This Folder's View | `view.folder_view` | — |
| | — separator — | | |
| | Compare Folders | `compare.folders` | — |
| | — separator — | | |
| | Zoom In | `preview.zoom_in` | ⌘= |
| | Zoom Out | `preview.zoom_out` | ⌘- |
| | Reset Zoom | `preview.zoom_fit` | ⌘0 |
| | — separator — | | |
| | Hide/Show Sidebar | `view.sidebar`: toggles the sidebar between full width and the icon-only rail (persisted) | ⌃⌘S |
| | Search… | `palette.search` (opens the palette if closed) | ⌘F |
| **Go** | Back | `nav.back` | ⌘[ |
| | Forward | `nav.forward` | ⌘] |
| | — separator — | | |
| | Recents | `nav.recents` | ⇧⌘F |
| | Home | `nav.home` | ⇧⌘H |
| | Applications | `nav.applications` | ⇧⌘A |
| | Computer | `nav.computer`: go to `/Volumes`, the Mac's drives (spec 25) | ⇧⌘C |
| | Trash | `nav.trash` | — |

### Details & edge cases

* Only ⌘, and ⌘Q are true menu key equivalents. For every other item the
  shortcut column shows the **current** keymap binding of its action (updated
  when the user rebinds or switches preset; nothing shown when unbound); the
  key press itself is still dispatched by the keymap (section 6), so a menu
  key equivalent must not also fire the action a second time.
* **Items with ⌥**: while ⌥ is held in the open menu, Close Other Tabs takes the
  place of Close Tab, and Close All that of Close Window, as in Finder. AppKit
  does this for an item whose shortcut is that of the item above plus ⌥, or if
  neither has one. When the user changes one of the shortcuts so that they no
  longer match, the item is always shown below the other.
* Clicking the Dock icon when no window is open reopens the main window, or all
  windows after Close All (10).
* The Dock icon's right-click menu has **New Window** (`window.new`). It works
  from any Space and app, and brings NotFinder to the front once the window
  is open.
* NotFinder additions [nice], optional: an Edit menu (Undo/Redo file
  operation, Copy/Cut/Paste files, Select All), a Window menu (Minimize,
  Zoom) and a Help menu with "Keyboard Shortcuts" (F1).
