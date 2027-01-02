# NotFinder architecture

NotFinder is a GPU-rendered file manager for macOS, written in Rust on
[GPUI](https://www.gpui.rs/) 0.2.2. This document is the contract every
contributor (human or agent) works against. Read it before you write code.

## Ground rules

1. **Small files.** No source file over ~800 lines. If a file grows past that,
   split it into a module folder. A 3,000-line `main.rs` is exactly what this
   project exists to avoid.
2. **One concern per module.** UI views do not do file I/O directly; they call
   into `nf-core`, `nf-search`, `nf-macos`, and so on. Pure logic lives in the
   library crates where it can be unit-tested without a window.
3. **Several GPUI entities, not one god struct.** The workspace, sidebar,
   each pane, each tab's listing, the palette, the preview, and the settings
   window are separate `Entity<T>`s that talk through events
   (`EventEmitter`/`cx.subscribe`) and `WeakEntity` handles.
4. **Never block the main thread.** Directory listings, size walks, index
   builds, thumbnails, statfs, and remote/MTP calls run on
   `cx.background_executor()` (or a thread), and results come back via
   `cx.spawn`.
5. **File operations never overwrite silently.** Replacing goes to the Trash
   first and is undoable. Renames use exclusive semantics (`renamex_np` with
   `RENAME_EXCL`).
6. **Tests.** Every pure function that encodes a rule (naming, sorting,
   parsing, conflict planning, path shortening) gets a unit test next to it.
7. **English everywhere** in code, comments, and docs. The texts of the
   interface are English in the code too, inside `tr("…")` or `tf!("…")`,
   which look up the translation (spec 42). Never compare, parse or store a
   translated text.

## Workspace layout

```
Cargo.toml                 workspace; shared versions in [workspace.dependencies]
crates/
  notfinder/               the app binary: GPUI views, actions, keymap, settings
  nf-core/                 files & folders: listing, entries, sorting, naming,
                           file operations + undo journal, sizes, disk usage scans
                           and treemap layout, duplicate search, comparing two
                           folders, volumes, vfs trait, the Drop Stack's rules
  nf-search/               file index, fuzzy matching, query operators, frecency
  nf-theme/                theme model (plain RGBA), presets, persistence
  nf-macos/                safe wrappers for AppKit/Foundation/LaunchServices/
                           QuickLook/statfs/pasteboard/trash/appearance, NetFS mounts
  nf-remote/               SFTP via the system `ssh`/`sftp`, implements nf_core::vfs::Vfs
  nf-mtp/                  Android phones over USB (MTP), implements nf_core::vfs::Vfs
  nf-i18n/                 the language of the interface: tr, tf!, formats, and the
                           translations (languages/*.po, one file per language);
                           nf-i18n-macros/ has the tf! macro
  nf-process/              starts other programs so that none of them gets the
                           pipes of another
  nf-discovery/            computers on the local network (F34): Bonjour (dns_sd)
                           and WS-Discovery (Windows PCs) on background threads,
                           merged into one list of hosts
vendor/                    published third-party crates patched in via [patch.crates-io]
                           (nusb, for a gpui/core-foundation version clash; see vendor/README.md)
helpers/                   small Swift command-line helpers bundled into the app
packaging/                 make_app.sh, make_dmg.sh, Info.plist template, icons
assets/                    logo and screenshots for the README
docs/specs/                behavioural feature specs (what to build, not how)
.github/workflows/         ci.yml (build + test on PRs), release.yml (tag → DMG)
```

Dependency direction: `notfinder` → (`nf-*`). Library crates never depend on
`notfinder` or on `gpui`. `nf-remote` and `nf-mtp` depend on `nf-core`,
`nf-i18n` and `nf-process` only; `nf-i18n`, `nf-process` and `nf-discovery` on
none of ours (but the macro).

## The app crate (`crates/notfinder/src`)

What each module holds (`crates/notfinder/icons/` has the toolbar's SVGs):

```
main.rs                    tiny: declare modules, init logging, call app::run()
app/                       startup (globals, keymap, menus, window, assets), app commands
  mod.rs  menus.rs           menus.rs: one function per menu bar menu; window.rs:
  window.rs  logging.rs      1100×720, min 640×400, transparent titlebar;
  smoke.rs                   smoke.rs: NF_SMOKE_KEYS (Developer tools, below)
actions/                   every GPUI action, one file per area, each with its
  mod.rs  app.rs  tabs.rs    `key_actions()` list for the keymap registry
  navigation.rs  selection.rs  file_ops.rs  view.rs  listing.rs  preview.rs
  search.rs  sidebar.rs  chrome.rs  cloud.rs  help.rs  network.rs
  drop_stack.rs
keymap/                    KeyAction registry, presets, keymap.json overrides, fixed
  mod.rs  registry.rs        keys, keystroke normalize/display, conflict detection
  fixed.rs  keystroke.rs     (pure, tested), GPUI binding registration
  conflicts.rs  store.rs
prefs/                     Prefs (prefs.json), one struct per section: explorer,
  mod.rs  …                  listing, sidebar, palette, terminal, inspector,
                             interface, developer; prefs::update() is the one setter
                             (update_unsaved() + save() while dragging)
language.rs                the language chosen in Settings or in macOS (spec 42);
                             LanguageGlobal tells who keeps translated texts
paths.rs                   Application Support locations, atomic writes, JSON reads
folder_views.rs            the views remembered for folders (F41), folder_views.json
theme.rs  theme/           nf_theme roles → gpui colors; ThemeGlobal; cx.theme();
                             appearance (F24), Dock icon, icon packs
icons.rs                   NSWorkspace file icons rendered off-thread, cached by IconKey
notices.rs                 notice toasts (6 s / sticky) and error toasts, from anywhere
toasts/                    the bottom-right toast column above the job panel:
  mod.rs  card.rs  model.rs  view, card parts, replace/auto-hide/hover rules (tested)
status_bar/                24 px bar: selection summary, folder totals (F12), drive
                             space (F13), results text (F19), flashes (F09), the
                             slider for the icon size
title_strip.rs             34 px strip: the full path, click to copy (F20)
inspector.rs               the right-hand panel: header, preview, Information
ui/                        shared widgets: icon_button, tooltip, TextInput (one-line
  menu.rs  menu_model.rs     field, IME, selection, clipboard, text colour override),
  glyphs.rs  text_input.rs   the shared menu widget (ContextMenu renders any
                             Vec<MenuEntry>), monochrome SVG icons (glyphs.rs)
workspace/                 root view of the main window
  mod.rs  layout.rs          sidebar | panes | right panel, status bar, toast column
  actions.rs  panes.rs       routes commands to the active pane/tab/listing
  chrome.rs                  split canvas, tab/path bar menus, terminal bar,
                             Workspace::show_menu (opens the shared menu widget)
  overlays.rs                overlay layer: Modal / Top (palette) / At(point)
  file_ops*.rs               file commands, copy/move/paste, context menus (spec 21)
  drop_stack.rs              the Drop Stack's commands and deliveries (spec 43)
  compare.rs                 starts, pauses and ends comparing the panes (spec 44)
  session.rs                 what is saved of one window; restoring it
  session_store.rs           session.json: every main window
  windows.rs                 the open main windows, front to back
  about.rs                   About panel (F26)
  go_to_folder.rs            ⇧⌘G dialog (where a tab has no path bar)
  external.rs                folders and files handed over by macOS (Dock, open)
  settings_tab.rs  fps.rs    Settings as a tab; frame rate meter (spec 34 §4.8)
pane/                      a pane = tab strip + the active tab
  mod.rs  tab.rs             Pane (tabs, active tab), Tab (location, history, content)
  location.rs  history.rs    TabLocation enum; History<T> (tested)
  content.rs  trail.rs       which view a location gets; breadcrumb trail
  tab_bar.rs  path_bar.rs    tab strip; back/forward + breadcrumb + toolbar
  path_editor.rs  toolbar.rs the inline path editor; the pane toolbar
  trash_header.rs            the bar above the Trash (F33)
  split.rs  menus.rs         second pane, divider, tab drag; tab and path bar menus
listing/                   the folder content of one tab (its mod.rs lists the
  mod.rs  load.rs  …         files): loading, selection, keys, mouse; List, Icon,
                             Column (with its preview column) and Gallery views;
                             inline rename, drag and drop, marquee, folder sizes,
                             the filter (spec 31), flat view (F22), results (F19),
                             a folder's own view and the tab's (F41, folder_view.rs),
                             Recents (F27, polled Spotlight query), the Trash
                             (F33), metadata columns (F30, media.rs), the
                             columns' order (F36, header_order.rs), a list that is
                             compared (spec 44, compared.rs), the dots of
                             Finder tags (F38, tag_dots.rs) and editing them in the
                             Tags column (tag_edit.rs)
palette/                   ⌘P / ⌘F command palette, file index service, frecency
preview/                   preview types (text, markdown, table, image, PDF, media,
                             listings), the preview pane, Information, Quick Look
dialogs/                   conflict (F10), confirm, batch rename, Get Info, New Tag,
                             the tag picker (F38, tag_picker/), a zip's password,
                             Connect to Server (+ the first-run SSH choice), the
                             question of the first start (F42, welcome.rs)
setup.rs                   what that question changes, trying it out and going back,
                             and whether this is the first start
remote/                    servers (SFTP) and phones (MTP) in tabs: guard.rs and
  mod.rs  guard.rs  …        intercept.rs route every file command in a remote tab
                             to a remote operation or a refusal; transfer, paste,
                             drag (Mac ⇄ remote), menu, connect, servers, phones,
                             settings, dev (debug builds only)
network/                   computers on the network (F34): the Network model over
  mod.rs  open.rs  menu.rs   nf-discovery, opening them (NetFS mounts with macOS's
                             dialogs, or SFTP), Connect to Server's mounts, menus
scripts/                   script actions from the Scripts folder (spec 26)
image_tools/               Quick Actions and Services (spec 26), nf-cutout helper
ops/                       job runner and progress panel, file clipboard, undo history,
                             which operations make a sound (sounds.rs)
tags.rs                    Finder tags (F38): the tags in use (Spotlight), the menu's
                             facts, dot colours; the rules are in nf_core::tags
search/                    saved searches (F14): the list and its file (saved.rs), their
                             commands and dialogs; the search area's menu entries
smart_folders.rs           Finder's Smart Folders (F43): the ones in the sidebar, their
                             commands; nf_search::smart_folders reads and runs them
disk_usage/                the Disk Usage tab (F28): the session's scans (store.rs),
  mod.rs  view.rs  …         the view, the treemap canvas (map.rs), header, list,
                             item menu, category colours
duplicates/                the Duplicates tab (F29): the session's searches
  mod.rs  view.rs  …         (store.rs), the view and its selection, header, the
                             virtualized list of sets (list.rs, rows.rs), menus
sidebar/                   one file per section behind the SidebarSection trait;
  mod.rs  item.rs  …         tree/ (F01), store/ (bookmarks, groups, recents),
                             width.rs (F02), dragging Favorites (F37),
                             bookmarks and whole sections (F40, sections.rs)
                             into order (reorder.rs), how folders and sections
                             open and close (motion.rs), files dragged over it
                             (file_drag.rs, tree/files.rs), eject, menus
drop_stack/                the Drop Stack (spec 43); its rules are in
  mod.rs  store.rs  add.rs   nf_core::drop_stack. The one stack and
  panel.rs  rows.rs          drop_stack.json (store.rs), the panel below the
  drag_out.rs  popover.rs    sidebar's sections, dragging out of it, the rail's
  folded.rs  hover.rs        button and popover; folded to one line, and when
                             pointing at it opens the panel (hover.rs, tested)
compare/                   Compare Folders (spec 44); its rules are in
  mod.rs  reading.rs  …      nf_core::compare. The Comparison of a window, reading
                             both folders (reading.rs) and those inside
                             (inside.rs), aligned rows (rows.rs, show.rs),
                             words and colors, the column between the lists
                             (middle.rs), strips, totals, scrolling as one
settings/                  the Settings window or tab: General, Keybinds and
  mod.rs  general.rs  …      Customization pages; devtools.rs (NF_SETTINGS_*)
cloud/                     cloud drives: badges, sync, the nf-cloud helper (spec 23)
terminal_bar/              terminal mode (spec 16): commands and completion, the
  mod.rs  height.rs  …       scrollback's height and scrollbar
updater/                   GitHub release check, update toast, self-install (spec 28)
```

Keep it this way when features land: a new module per concern, and split a
file into a module folder before it passes ~800 lines.

**Remote entries never carry a usable local path.** Items listed in a server
or phone tab have `Entry::path` values under `/dev/null` (for example
`/dev/null/srv/x.txt`): nothing can exist, be read or be created below a
device, so Mac code that forgets to check the tab fails harmlessly. Use
`remote::guard::remote_path` to get the real remote path, and route new
file commands through `remote::intercept` (its `route` function is pure and
tested; every command must map to a remote operation or a refusal).

## Extension points

Each kind of addition has one place to go. Adding something should touch the
area's own file plus at most one registration line elsewhere.

| To add… | Do this |
|---|---|
| A text | `tr("New Tab")`, with values `tf!("Renamed “{old}”")`, where it is shown; a table keeps the English text and calls `tr` when it is drawn. Then paste what `cargo run -p nf-i18n --example untranslated` prints into `crates/nf-i18n/languages/de.po`; the German may stay empty (spec 42). |
| A language | A file in `crates/nf-i18n/languages`, made with `cargo run -p nf-i18n --example language -- fr`; no code (spec 42, section 5). |
| A date | `nf_core::format::format_date`, for a date field `format_day` and `parse_day`; never a format of your own (spec 42, "Dates"). |
| A command | Declare it in `actions/<area>.rs` (`actions!`, or `#[derive(Action)]` with `#[action(no_json)]` for data). If it is rebindable, add a `KeyAction` line to that file's `key_actions()` with macOS defaults and, where they differ, `.windows(&[…])`. A new area file: one line in `actions::registry()`. |
| Its handler | Workspace-wide commands (they act on the active pane/tab): `workspace/actions.rs`, or your own `register(div, cx)` called from there. Keys of the focused list: `listing/keyboard.rs`. App-level: `app/mod.rs`. |
| A fixed key | One line in `keymap/fixed.rs` (contexts: `Listing`, `!TextInput`, or global). A second key of a rebindable action that others may take: `.mac_extra(…)` / `.windows_extra(…)` on its `KeyAction` (Space for Quick Look). |
| A menu item | The menu's function in `app/menus.rs`. Shortcuts are shown automatically. |
| A preference | A field with a default in the section struct (`prefs/<section>.rs`); a new section is one field in `Prefs`. Change it with `prefs::update(cx, \|p\| …)`; react with `cx.observe_global::<PrefsGlobal>`. |
| A color role | `nf_theme::roles::ThemeColors` (derived from the 11-color palette) and the list in `theme.rs`'s `colors!`. A preset: one file in `nf-theme/src/presets/` plus one line in `presets::builtin()`. Switch themes with `theme::set_theme`. |
| A sidebar section | `sidebar/<name>.rs` implementing `SidebarSection` (copy `favorites.rs`, draw rows with `render_item` and return them through `context.column`, which animates opening the section), plus one `self.add(…)` line in `Sidebar::new` and its id in `sections::SECTIONS`. Emit `SidebarEvent`s. |
| A view mode | The variants exist in `listing/view_mode.rs`; write `listing/<mode>_view.rs` with `render(listing, window, cx)` and switch its arm in `view_mode::render`. |
| A list column | `listing/columns.rs`: a `Column` variant, its match arms and width slot, and `LIST_COLUMNS` (or `OPTIONAL_COLUMNS` for one the header's menu turns on). File metadata for a column: `nf_core::media::MediaMeta`, read by `listing/media.rs` (Spotlight, then ImageIO / AVFoundation / PDF via `nf_macos::file_meta`). |
| A sort key | `nf_core::sort::SortKey` plus its arm in `compare_key`. |
| A kind of tab location | `pane/location.rs` (`Local`, `Remote`, `SearchResults`, `Recents`, `Trash`, `Settings`, `DiskUsage` and `Duplicates` exist) and its arm in `pane/content.rs`. Remote folders already list through `nf_core::vfs::Vfs`; a list of Mac files from many folders (results, Recents, the Trash) answers `is_results()` and gets its reader in `listing/load.rs`. |
| An overlay (dialog, palette, menu) | Any `ManagedView` entity: `workspace.show_overlay(entity, Placement::…, window, cx)`; emit `DismissEvent` to close it. Native views drawn over the window check `overlays::overlay_open_in(window, cx)` and hide meanwhile (the media player does). A panel that floats over the panes without being an overlay says where it is with `overlays::note_floating`. |
| A context menu | Listings emit `ListingEvent::ContextMenu { position, item }`, which arrives as `PaneEvent::ContextMenu` in `Workspace::on_pane_event`; `workspace/file_ops_menu.rs` builds the file menus (other areas add entries through `MenuExtras`). Any other menu: build `Vec<ui::MenuEntry>` and call `workspace.show_menu(entries, position, window, cx)`. |
| A toolbar or button icon | A 16 × 16 stroke SVG in `crates/notfinder/icons/` plus a `ui::glyphs::Glyph` variant; draw it with `ui::glyphs::glyph(Glyph::…, size, color)`. Don't use emoji or font symbols for UI icons. |
| A text field | `cx.new(\|cx\| ui::TextInput::new(cx).with_text(…))`, render it as a child, subscribe to `TextInputEvent::{Changed, Submit, Cancel}`. Its editing keys live in `keymap/fixed.rs` (context `TextInput`); `workspace/go_to_folder.rs` is a complete example. |
| A right-hand panel | `workspace.set_right_panel(Some(view.into()), cx)`. |
| A notice or error toast | `notices::show(cx, "…")`, `notices::show_sticky` (returns an id: progress via `notices::update_sticky`, take it down with `notices::clear`), `notices::show_error` (`show_owned_error` + `dismiss_error` for one you take down yourself). |
| A status-bar flash ("Copied 3 items") | `status_bar::flash(cx, "…", status_bar::FLASH_DURATION)`. |
| Menu contents | Build a `Vec<ui::MenuEntry>` (see `ui/menu_model.rs`) in your own module; the shared menu widget (`ui/menu.rs`, opened with `Workspace::show_menu`) renders it with one level of flyouts and keyboard navigation, shows each action's current shortcut (or the item's `hint`), and dispatches the chosen action to the element that had focus. |
| Finder tags | In a listing: `Entry::tags`; their dots beside a name: `listing/tag_dots.rs`. Elsewhere read with `nf_core::tags::load(path)?.tags(&names)`, change with `nf_core::ops::tagging::change_tags` (blocking, gives the undo record); `names` is `crate::tags::color_names()`, never "Red" by hand: Finder stores tags in its own language (spec 40 F38). Find tagged items without opening files: `nf_search::tags::items` (Spotlight, blocking). |
| An extended attribute | `nf_core::xattr` (blocking). For many items ask `names` first: getting an attribute an item hasn't got is several times slower. |
| Folder totals | `nf_core::dir_size::dir_size(path, DEFAULT_WALK_CAP, &cancel)` (blocking, capped). |
| Everything below a folder, by size | `nf_core::disk_usage::Scan::start(path)` (its own threads; read `scan.tree()`); in the app, `disk_usage::store::scan_for(path, cx)` shares scans between tabs. |
| A picture of a copied document for other apps | `ops::picture` makes it with `nf_macos::thumbnail::thumbnail_png` (blocking), `nf_macos::pasteboard::add_picture` puts it next to the file URL. |
| The contents of files another app put on the pasteboard | `nf_macos::coordinate::with_contents(paths, &stop, work)` (blocking): asks the app to fill them and runs `work` while they are there. Pastes do it through `ops::on_request`. |
| Files with the same contents below a folder | `nf_core::duplicates::Search::start(path)` (its own threads; read `search.sets()`); in the app, `duplicates::store::search_for(path, cx)` shares searches between tabs. Report deleted paths with `duplicates::store::note_removed`. |
| Two folders side by side | `nf_core::compare`: `Side::read(dir)` for each folder (blocking; it notices a listing that breaks off, `list_dir` doesn't), then `compare(&left, &right, &Options)` for aligned pairs with a status, `look_inside` for the folders on both sides (blocking, passes each on as it is read) and `lay_out` for the rows with what is inside, `to_copy` for what brings the right one up to date and `counterparts` for where it belongs. In the app, `Workspace::comparison` is what the window compares (spec 44). |
| Changes anywhere below a folder | `nf_core::watch::TreeWatch::new(root, on_change)`: which folders changed, from FSEvents. `FolderWatch` is for one folder. |
| Free space, local vs. network, drive roots | `nf_core::space::{space_info, is_volume_root}` (blocking statfs). |
| Work on the disk or a timer | `cx.background_executor().spawn(…)` plus `cx.spawn(async move \|this, cx\| …)`; never block in `render` or a handler. |

Events flow upward: `Listing` → `Tab` → `Pane` → `Workspace` (and
`Sidebar` → `Workspace`). Commands flow downward through
`workspace/actions.rs`. Only the active tab's listing of each pane is watched
for changes.

## Developer tools

Environment variables (grep the code for `env::var("NF_` to find them):

* `NF_LOG=debug cargo run` sets the log level (default `info`).
* `cargo run -- <folder>` starts in a folder (opened in a new tab).
* `NOTFINDER_SUPPORT_DIR=<dir>` uses another settings folder. Always use a
  fresh `mktemp -d` one for tests and screenshots, so your real prefs,
  session and bookmarks are left alone.
* `NF_SMOKE_KEYS="down,shift-down,cmd-t,ctrl-tab,cmd-w" cargo run -- <folder>`
  dispatches these keystrokes after launch like real key presses, logs the
  workspace state after each one (`Workspace::debug_state`), then quits.
  `NF_SMOKE_DELAY_MS` sets the pause between keys (default 300). Besides
  keystrokes, a step can be `size:700x500` (resize the window),
  `action:file::NewFolder` (dispatch an action by name),
  `action:sort-menu` / `action:view-menu` (open the toolbar's menus),
  `action:eject:<mount point>` (eject that volume) or
  `click:x:y`, `dblclick:x:y` (left clicks at a point of the window, in
  points from its top left). `rightclick:x:y` opens a right-click menu; for
  the selected items there is also `action:file::ShowContextMenu`.
  `move:x:y` moves the pointer there without a button (hover). `back:x:y` and `forward:x:y` press the back and forward
  buttons of a mouse. `press:x:y`, `drag:x:y` and
  `release:x:y` make a drag, one step each so frames are drawn in between
  (`press:450:400,drag:480:400,drag:520:400,release:520:400`); `opt-` in
  front of any mouse step holds ⌥ (`opt-dblclick:450:400`).
  `file-enter:x:y`, `file-move:x:y` and `file-leave:x:y` drag a file over
  the window without dropping it; after `press:` and `drag:` on a name they
  continue that drag, which has no native session here. `file-move` rests
  for half a second and logs how often the drop highlight changed: once or
  never is right, more is a flicker. Keep the real pointer still
  meanwhile, its moves count too. `file-drop:x:y` lets go and really moves
  or copies the files, so use it with throwaway folders only;
  `NF_SMOKE_FILES` names files that come from another app, and
  `NF_SMOKE_PROMISES=Hello.eml:Bye.eml` files that another app only
  promises, as Mail does with a message (names that start with `broken`
  can't be delivered). `NF_SMOKE_LINK="https://example.com|Its title"` is a
  web address from a browser. `f19` is
  bound to nothing, so it works as a pause (for example to take a
  screenshot between steps); `pause:3000` waits without touching the window,
  to measure the app at rest. With several main windows, `window:2` sends
  the next steps to the second one opened and brings it to the front, and
  `window:close` closes it as its red button does. `menu:Window` logs the
  items of a menu and which of them are greyed. `open:<path>` hands over a
  folder or file as `open` and drops on the Dock icon do, `dock-click` clicks
  that icon, `dock-quit` quits as its menu does, `dock-menu` logs its
  right-click menu and `dock-menu:New Window` chooses an item of it.
  `contrast:on` and `contrast:off` turn "Increase contrast" of macOS on and
  off for this app only.
* `NF_FIRST_START=1` asks what the user is used to, as at the very first
  start (spec 40 F42), also with settings that exist. A run with
  `NF_SMOKE_KEYS` doesn't ask otherwise, since the question would take the
  keys.
* `NF_INCREASE_CONTRAST=1` (or `0`) starts as if "Increase contrast" were on
  (or off) in macOS, without changing the setting of your Mac.
* `NF_PASTEBOARD=<name>` copies, cuts and pastes with another pasteboard, so
  tests leave your clipboard alone.
* `NF_SETTINGS_PAGE=<page>[:<section>]` opens Settings on that page at
  launch (`general:3` is General › Sidebar). `NF_SETTINGS_STATE=record:<id>`
  or `hex:<target>` starts with a shortcut being recorded or a colour field
  being edited. `NF_SETTINGS_SCRIPT="wait:500;key:escape;log:"` runs steps
  in the Settings window; every step is `kind:arg` (also `about:`, `open:`,
  `reopen:`, `preset:<name>`, `record:<id>`, `search:<query>`; see
  `settings/devtools.rs`).
* `NF_DEV_ON_TOP=1` floats the main window above others, so it keeps
  drawing while screenshots are taken (macOS stops redrawing covered
  windows; with a locked screen only the first frame is drawn).
* `NF_INDEX_ROOT=<dir>` builds the file index of that folder instead of
  the home folder (fast, predictable palette and results tabs).
* `NF_FAKE_UPDATE=v9.9.9` (debug builds) pretends that release is
  available; `NF_UPDATE_CHECK=1` makes a debug build check GitHub at
  launch like a release build.
* `NOTFINDER_CLOUD_HELPER=<path>` / `NOTFINDER_CUTOUT_HELPER=<path>` use
  another `nf-cloud` / `nf-cutout` helper binary (development builds have
  no bundle to find them in).
* `NF_DEV_REMOTE=<folder>` (debug builds) opens a Mac folder as a server
  tab; `NF_DEV_REMOTE=sftp:<folder>` does the same through the real `sftp`
  and macOS's local `sftp-server` (no ssh, no network).
  `NF_DEV_CONNECT=1|quick|credentials` opens Connect to Server at launch.
* `NF_EJECT_TEST=/Volumes/X` (and `NF_EJECT_BUSY`) drive the ignored
  `nf-macos` eject test with a throwaway disk image.
* `cargo run -p nf-discovery --example browse [seconds]` prints what network
  discovery finds (events, then the merged computers). The Network section
  only searches once Find Computers… was clicked: put
  `{"sidebar":{"find_computers":true}}` in a test `prefs.json` to skip that.

Screenshots of your own window: find it by the app's PID with
`CGWindowListCopyWindowInfo` (the window with the app's size; layer 0, or
101 with `NF_DEV_ON_TOP`; the app also owns small offscreen helper windows)
and capture it with `screencapture -l <window id>`. Other NotFinder
processes may be running; never capture or kill those.

## Starting other programs

Use `nf_process::spawn`, `output` and `status`, not the methods of `Command`
with the same names. macOS has no way to create a pipe that other programs
don't inherit right away: one that starts at the same moment on another thread
keeps the pipe open until it ends, and whoever reads it waits for a stranger.
So only one program starts at a time, also those without pipes.

## Shared state

* `PrefsGlobal`, `ThemeGlobal`, `KeymapGlobal` are `gpui::Global`s. Change
  them through one setter each that updates the global, persists to disk,
  and refreshes windows.
* Persisted files live in `~/Library/Application Support/NotFinder/`
  (`paths.rs`): `prefs.json`, `theme.json`, `keymap.json`, `session.json`,
  `bookmarks.json`, `saved_searches.json`, `folder_views.json`, and so on.
  Use serde JSON, tolerate missing or unknown fields (`#[serde(default)]`),
  and never crash on a broken file: fall back to defaults and log.
* `bookmarks.json` is also written by users' scripts while the app runs, so it
  has its own rules (`sidebar/store/bookmarks/sync.rs`, spec 13 "The bookmarks
  file"): it is watched, keeps what NotFinder didn't change, and is never
  written while it is broken. Change it only with `store::update_bookmarks`.

## Actions and keybindings

* Every user command is a GPUI action in `actions/<area>.rs` **and**, if
  rebindable, a `KeyAction` entry next to it with an id (`nav.back`), a
  label, a category, and default bindings for each preset. Settings ›
  Keybindings lists every `KeyAction` and lets the user rebind it; conflicts
  are found by `keymap::conflicts` (pure and tested; a test asserts that both
  presets are conflict-free).
* Two presets ship: **macOS** (default) and **Windows Explorer**
  (`docs/specs/00-decisions.md` #13: Return opens, F2 renames, ⌫ goes back,
  ⌥↑ goes up, F5 refreshes, ⌘L edits the path, …). Users override single
  bindings on top of either preset; `keymap.json` stores the preset and the
  overrides.
* Rebindable actions are registered with the key context `!TextInput`, fixed
  list keys with `Listing`. Fixed keys are registered first, so a user binding
  on the same key wins (spec 35 §6). Text fields must put `TextInput` in their
  key context so that typing never triggers commands.

## Platform notes

* GPUI needs Metal shaders. With full Xcode installed they are precompiled at
  build time; without it (Command Line Tools only) the default
  `runtime-shaders` feature compiles them at launch. Release builds use
  `cargo build --release --no-default-features`.
* GPUI's own source and examples are your API reference:
  `~/.cargo/registry/src/index.crates.io-*/gpui-0.2.2/` (see `examples/` and
  `src/elements/`). Don't guess APIs; read them.
* GPUI 0.2.2 can freeze the app when a window comes to the front while
  another app is active ([zed#51035](https://github.com/zed-industries/zed/pull/51035)).
  `nf_macos::key_window` prevents it for GPUI's window classes; remove it
  once we use a GPUI with that fix. To see the freeze without it, launch with
  `NF_DEV_ON_TOP=1 NF_SETTINGS_PAGE=general`.
* The app is a universal binary (arm64 + x86_64), minimum macOS 12. Bundle id
  `io.github.pendelinp.notfinder`. The GitHub repository is
  `PendelinP/NotFinder`. The updater reads releases from there.

## Building and testing

```sh
cargo build                 # debug, runtime shaders
cargo test --workspace      # all unit tests
cargo clippy --workspace --all-targets -- -D warnings   # warning-free
cargo fmt --all --check     # formatted
cargo run                   # launch the app
./packaging/make_app.sh     # assemble NotFinder.app
```

When several people or agents work in separate checkouts on one machine, seed
a fresh checkout's `target/` with an APFS clone of a built one
(`cp -cR <built>/target ./target`) so the dependencies don't compile again.
