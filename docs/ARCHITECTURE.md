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

```
main.rs                    tiny: init logging, App::new(), call app::run()
app/                       startup, globals, menus, window creation, open-folder events
  mod.rs  menus.rs  globals.rs
actions.rs                 every GPUI action (actions! macro), grouped by area
keymap/                    KeyAction registry, default bindings, presets
  mod.rs                   (macOS default, Windows Explorer style), user overrides,
  presets.rs  record.rs    conflict detection, recording new shortcuts
prefs/                     Prefs struct (serde), load/save, defaults, reset per section
paths.rs                   ~/Library/Application Support/NotFinder/... locations
theme.rs                   bridge nf_theme::Theme → gpui colors; ThemeGlobal
workspace/                 the main window's root view: layout of sidebar, panes,
  mod.rs  layout.rs        overlays (palette, dialogs, context menu, notices)
  overlays.rs  session.rs  session save/restore (tabs, split, widths)
pane/                      a pane = tab bar + the active tab's content
  mod.rs  tab_bar.rs  tab.rs  history.rs  split.rs
listing/                   the folder content of one tab
  mod.rs                   state: entries, selection, sort, filter, view mode
  list_view.rs  icon_view.rs  column_view.rs  gallery_view.rs
  selection.rs  sort.rs  rename.rs  drag_drop.rs  swipe.rs  columns.rs
sidebar/                   one file per section
  mod.rs  favorites.rs  devices.rs  servers.rs  cloud.rs  bookmarks.rs
  groups.rs  recents.rs  saved_searches.rs  tree.rs  resize.rs
palette/                   command palette (⌘P / ⌘F): files, paths, commands
  mod.rs  results_tab.rs  commands.rs
filter_bar.rs              in-place filter (/)
preview/                   preview pane: image, text/code, markdown, csv, pdf, media
  mod.rs  text.rs  markdown.rs  media.rs  pdf.rs  quicklook.rs
inspector.rs               information panel
status_bar.rs              item counts, sizes, free space, flash messages
title_strip.rs             the path above the toolbar
terminal_bar.rs            optional shell-like command bar
context_menu/              right-click menus and their actions
dialogs/                   replace/keep both/skip, connect to server, batch rename,
                           get info, confirm delete, ...
ops/                       UI glue for file operations (jobs, progress, undo, paste)
settings/                  Settings window and tab, one file per page
  mod.rs  general.rs  appearance.rs  keybindings.rs  updates.rs  about.rs
updater.rs                 GitHub release check + self-update
notices.rs                 transient banners/toasts
```

Treat this as the target shape: create modules as features land. If a module
outgrows the plan, split it further, never merge it into something bigger.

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

* Every user command is a GPUI action in `actions.rs` **and** a `KeyAction`
  entry in `keymap/` with an id, a label, a category, and default bindings
  for each preset. Settings › Keybindings lists every `KeyAction` and lets
  the user rebind it; conflicts are detected.
* Two presets ship: **macOS** (default) and **Windows Explorer** (for
  switchers: Return opens, F2 renames, Delete moves to the Trash, Backspace
  goes up, ⌘X/⌘V cut and paste, and so on). Users can override single
  bindings on top of either preset.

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
