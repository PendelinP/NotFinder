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
7. **English everywhere** in code, comments, UI strings, and docs.

## Workspace layout

```
Cargo.toml                 workspace; shared versions in [workspace.dependencies]
crates/
  notfinder/               the app binary: GPUI views, actions, keymap, settings
  nf-core/                 files & folders: listing, entries, sorting, naming,
                           file operations + undo journal, sizes, volumes, vfs trait
  nf-search/               file index, fuzzy matching, query operators, frecency
  nf-theme/                theme model (plain RGBA), presets, persistence
  nf-macos/                safe wrappers for AppKit/Foundation/LaunchServices/
                           QuickLook/statfs/pasteboard/trash/appearance
  nf-remote/               SFTP via the system `ssh`/`sftp`, implements nf_core::vfs::Vfs
  nf-mtp/                  Android phones over USB (MTP), implements nf_core::vfs::Vfs
vendor/                    published third-party crates patched in via [patch.crates-io]
                           (nusb, for a gpui/core-foundation version clash; see vendor/README.md)
helpers/                   small Swift command-line helpers bundled into the app
packaging/                 make_app.sh, make_dmg.sh, Info.plist template, icons
assets/                    logo and screenshots for the README
docs/specs/                behavioural feature specs (what to build, not how)
.github/workflows/         ci.yml (build + test on PRs), release.yml (tag → DMG)
```

Dependency direction: `notfinder` → (`nf-*`). Library crates never depend on
`notfinder` or on `gpui`. `nf-remote` and `nf-mtp` depend on `nf-core` only.

## The app crate (`crates/notfinder/src`)

What exists today (✓) and where planned features go (·):

```
main.rs                    tiny: declare modules, init logging, call app::run()
app/                       ✓ startup (globals, keymap, menus, window), app commands
  mod.rs  menus.rs           menus.rs: one function per menu (NotFinder, File, Edit,
  window.rs  logging.rs      View, Go, Window); window.rs: 1100×720, min 640×400,
  smoke.rs                   transparent titlebar; smoke.rs: NF_SMOKE_KEYS (below)
actions/                   ✓ every GPUI action, one file per area, each with its
  mod.rs  app.rs  tabs.rs    `key_actions()` list for the keymap registry
  navigation.rs  selection.rs  file_ops.rs  view.rs
keymap/                    ✓ KeyAction registry model, presets, keymap.json overrides,
  mod.rs  registry.rs        fixed keys, keystroke normalize/display, conflict
  fixed.rs  keystroke.rs     detection (pure, tested), GPUI binding registration
  conflicts.rs  store.rs     · record.rs (recording new shortcuts, Settings)
prefs/                     ✓ Prefs (prefs.json), one struct per section:
  mod.rs  explorer.rs        explorer.rs (General › Explorer), listing.rs,
  listing.rs  sidebar.rs     sidebar.rs; prefs::update() is the one setter
paths.rs                   ✓ Application Support locations, atomic writes, JSON reads
theme.rs                   ✓ nf_theme roles → gpui colors; ThemeGlobal; cx.theme()
icons.rs                   ✓ NSWorkspace icons rendered off-thread, cached by IconKey
notices.rs                 ✓ notice banner (6 s / sticky) and red error banner
status_bar.rs              ✓ 24 px bar; selection summary (spec 14)
title_strip.rs             ✓ the empty 34 px strip behind the traffic lights
ui/                        ✓ shared widgets: icon_button, tooltip, TextInput (one-line
                             field with IME, selection, clipboard; key context TextInput)
workspace/                 ✓ root view of the main window
  mod.rs  layout.rs          sidebar | panes | right panel, banners, status bar
  actions.rs                 routes commands to the active pane/tab/listing
  overlays.rs                overlay layer: Modal / Top (palette) / At(point) (menus)
  session.rs  about.rs       session format + capture (· restore); About panel
  go_to_folder.rs            ⇧⌘G overlay (stand-in for the path-bar editor, spec 14)
pane/                      ✓ a pane = tab strip + the active tab
  mod.rs  tab.rs             Pane (tabs, active tab), Tab (location, history, content)
  location.rs  history.rs    TabLocation enum; History<T> (tested)
  content.rs                 which view a location gets
  tab_bar.rs  path_bar.rs    chrome: chips, back/forward + breadcrumb, toolbar
  toolbar.rs                 · split.rs (second pane, divider, tab drag)
listing/                   ✓ the folder content of one tab
  mod.rs  load.rs            state, events; off-thread two-pass loading, arranging,
  selection.rs               FSEvents live refresh; pure selection model (tested)
  keyboard.rs  mouse.rs      list keys, type-to-select; clicks
  view_mode.rs               ViewMode enum + dispatch to one file per view
  list_view.rs  columns.rs   virtualized List view (uniform_list), column rules
  scrollbar.rs  states.rs    overlay scrollbar; empty / loading / error states
  type_select.rs             · icon_view.rs column_view.rs gallery_view.rs
                             · rename.rs drag_drop.rs swipe.rs filter
sidebar/                   ✓ one file per section behind the SidebarSection trait
  mod.rs  item.rs            frame, headers, folding, icon rail; shared row
  favorites.rs  devices.rs   · bookmarks.rs recents.rs cloud.rs servers.rs tree.rs …
palette/  preview/  inspector.rs  terminal_bar.rs  context_menu/  dialogs/
ops/  settings/  updater.rs  ·  planned; see the extension points below
```

Treat this as the target shape: create modules as features land. If a module
outgrows the plan, split it further, never merge it into something bigger.

## Extension points

Each kind of addition has one place to go. Adding something should touch the
area's own file plus at most one registration line elsewhere.

| To add… | Do this |
|---|---|
| A command | Declare it in `actions/<area>.rs` (`actions!`, or `#[derive(Action)]` with `#[action(no_json)]` for data). If it is rebindable, add a `KeyAction` line to that file's `key_actions()` with macOS defaults and, where they differ, `.windows(&[…])`. A new area file: one line in `actions::registry()`. |
| Its handler | Workspace-wide commands (they act on the active pane/tab): `workspace/actions.rs`, or your own `register(div, cx)` called from there. Keys of the focused list: `listing/keyboard.rs`. App-level: `app/mod.rs`. |
| A fixed key | One line in `keymap/fixed.rs` (contexts: `Listing`, `!TextInput`, or global). |
| A menu item | The menu's function in `app/menus.rs`. Shortcuts are shown automatically. |
| A preference | A field with a default in the section struct (`prefs/<section>.rs`); a new section is one field in `Prefs`. Change it with `prefs::update(cx, \|p\| …)`; react with `cx.observe_global::<PrefsGlobal>`. |
| A color role | `nf_theme::roles::ThemeColors` (derived from the 11-color palette) and the list in `theme.rs`'s `colors!`. A preset: one file in `nf-theme/src/presets/` plus one line in `presets::builtin()`. Switch themes with `theme::set_theme`. |
| A sidebar section | `sidebar/<name>.rs` implementing `SidebarSection` (copy `favorites.rs`, draw rows with `render_item`), plus one `self.add(…)` line in `Sidebar::new`. Emit `SidebarEvent`s. |
| A view mode | The variants exist in `listing/view_mode.rs`; write `listing/<mode>_view.rs` with `render(listing, window, cx)` and switch its arm in `view_mode::render`. |
| A list column | `listing/columns.rs`: a `Column` variant, its match arms, and `LIST_COLUMNS`. |
| A sort key | `nf_core::sort::SortKey` plus its arm in `compare_key`. |
| A kind of tab location | `pane/location.rs` (`Local`, `Remote`, `SearchResults` and `Settings` exist) and its arm in `pane/content.rs`. Remote folders already list through `nf_core::vfs::Vfs`. |
| An overlay (dialog, palette, menu) | Any `ManagedView` entity: `workspace.show_overlay(entity, Placement::…, window, cx)`; emit `DismissEvent` to close it. |
| A context menu | Listings emit `ListingEvent::ContextMenu { position, item }`, which arrives as `PaneEvent::ContextMenu` in `Workspace::on_pane_event`; build the menu there as an overlay at `Placement::At(position)`. |
| A text field | `cx.new(\|cx\| ui::TextInput::new(cx).with_text(…))`, render it as a child, subscribe to `TextInputEvent::{Changed, Submit, Cancel}`. Its editing keys live in `keymap/fixed.rs` (context `TextInput`); `workspace/go_to_folder.rs` is a complete example. |
| A right-hand panel | `workspace.set_right_panel(Some(view.into()), cx)`. |
| A notice | `notices::show(cx, "…")`, `notices::show_sticky`, `notices::show_error`. |
| A status-bar flash ("Copied 3 items") | `status_bar::flash(cx, "…", status_bar::FLASH_DURATION)`. |
| Menu contents | Build a `Vec<ui::MenuEntry>` (see `ui/menu_model.rs`) in your own module; the shared menu view renders it, shows shortcuts, and dispatches the actions. |
| Folder totals | `nf_core::dir_size::dir_size(path, DEFAULT_WALK_CAP, &cancel)` (blocking, capped). |
| Free space, local vs. network, drive roots | `nf_core::space::{space_info, is_volume_root}` (blocking statfs). |
| Work on the disk or a timer | `cx.background_executor().spawn(…)` plus `cx.spawn(async move \|this, cx\| …)`; never block in `render` or a handler. |

Events flow upward: `Listing` → `Tab` → `Pane` → `Workspace` (and
`Sidebar` → `Workspace`). Commands flow downward through
`workspace/actions.rs`. Only the active tab's listing of each pane is watched
for changes.

## Developer tools

* `NF_LOG=debug cargo run` sets the log level (default `info`).
* `cargo run -- <folder>` starts in a folder.
* `NOTFINDER_SUPPORT_DIR=<dir>` uses another settings folder (tests, demos).
* `NF_SMOKE_KEYS="down,shift-down,cmd-t,ctrl-tab,cmd-w" cargo run -- <folder>`
  dispatches these keystrokes after launch like real key presses, logs the
  workspace state after each one (`Workspace::debug_state`), then quits.
  `NF_SMOKE_DELAY_MS` sets the pause between keys. Use it to check bindings
  and routing without a mouse.

## Shared state

* `PrefsGlobal`, `ThemeGlobal`, `KeymapGlobal` are `gpui::Global`s. Change
  them through one setter each that updates the global, persists to disk,
  and refreshes windows.
* Persisted files live in `~/Library/Application Support/NotFinder/`
  (`paths.rs`): `prefs.json`, `theme.json`, `keymap.json`, `session.json`,
  `bookmarks.json`, `saved_searches.json`, and so on. Use serde JSON, tolerate
  missing or unknown fields (`#[serde(default)]`), and never crash on a broken
  file: fall back to defaults and log.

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
* The app is a universal binary (arm64 + x86_64), minimum macOS 12. Bundle id
  `io.github.pendelinp.notfinder`. The GitHub repository is
  `PendelinP/NotFinder`. The updater reads releases from there.

## Building and testing

```sh
cargo build                 # debug, runtime shaders
cargo test --workspace      # all unit tests
cargo clippy --workspace    # keep it warning-free
cargo run                   # launch the app
./packaging/make_app.sh     # assemble NotFinder.app
```

When several people or agents work in separate checkouts on one machine, seed
a fresh checkout's `target/` with an APFS clone of a built one
(`cp -cR <built>/target ./target`) so the dependencies don't compile again.
