<div align="center">

<img src="assets/logo.png" width="128" alt="NotFinder logo" />

# NotFinder

**The file manager macOS forgot to ship.**

Fast, GPU-rendered, open source, and built for people who expect more from a
file manager, especially those who just moved over from Windows.

**[notfinder.app](https://notfinder.app)** · [Download](https://github.com/PendelinP/NotFinder/releases/latest/download/NotFinder.dmg) · [Suggest a feature](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml)

[![Release](https://img.shields.io/github/v/release/PendelinP/NotFinder?sort=semver)](https://github.com/PendelinP/NotFinder/releases/latest)
[![CI](https://github.com/PendelinP/NotFinder/actions/workflows/ci.yml/badge.svg)](https://github.com/PendelinP/NotFinder/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Ideas welcome](https://img.shields.io/badge/ideas-welcome-ff69b4.svg)](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml)

</div>

<p align="center">
  <img src="assets/screenshot.png" alt="NotFinder showing a folder in List view with folder sizes, the sidebar with Disk Usage, Recents and Trash under Favorites, Devices, Recent Folders and Cloud, and a Markdown preview in the inspector" width="900" />
</p>

<h3 align="center">⭐ Does NotFinder make your Mac feel a little more like home?</h3>

<p align="center">
  Then a star for this repo is a lovely way to say thanks. It does some good,
  too: we'd like NotFinder to be officially listed in Homebrew, and stars are
  one of the things Homebrew looks at.
</p>

---

> **Yes, it's a pun.** NotFinder is *not* Finder. It's what you reach for when
> Finder can't find a way to do what you need.

## 💡 Your ideas are explicitly welcome

This is the most important section of this README, so it comes first.

NotFinder is a **community-driven** project. If you have an idea, we want to
hear it, whether it's polished or half-baked, a tiny paper cut or a big
feature.

* **[Suggest a feature →](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml)**
  "In Windows Explorer I could just…" is a great way to start.
* **Every idea gets an answer.** New ideas are triaged regularly and labelled
  `accepted`, `needs-discussion`, or `not-planned` with a reason. Nothing
  disappears into silence.
* **Pull requests are welcome.** We'd rather merge a good idea than let it
  rot. Small, focused PRs get reviewed quickly, and if yours is close,
  maintainers may push the last fixups for you.
* **👍 reactions on issues** decide what gets built next.

See [CONTRIBUTING.md](CONTRIBUTING.md) to get going.

## 🪟 Coming from Windows? Welcome home.

> I've been a software developer for over 20 years, almost all of it on
> Windows. I love Apple's hardware, especially Apple Silicon and the
> performance it brings, so I work on a Mac more and more. But as a die-hard
> Windows user I never got along with Finder, so I built an alternative. Ideas
> and contributions are very welcome!
>
> — [Philipp Pendelin](https://github.com/PendelinP), creator of NotFinder

Switching to a Mac is great right up until you open Finder. No cut and paste,
no folder tree, no "This PC", no way to plug in your Android phone and just
copy your photos. NotFinder is built to pick up Windows switchers (welcome,
defectors 👋) right where Explorer left them. At the first start it asks what
you're used to: pick **Windows Explorer**, and the folder tree and the shortcuts
you know are there. You can change your mind any time in Settings.

| You're used to… | NotFinder |
| :-- | :-- |
| Explorer's keyboard shortcuts | A **Windows Explorer keymap preset**: Return opens, F2 renames, Delete moves to the Trash, Backspace goes back, F5 refreshes, and Cut + Paste moves files. One switch in Settings. |
| The folder tree in the navigation pane | An optional **Explorer-style folder tree** in the sidebar, with a **This Mac** section and the open folder revealed automatically. |
| "This PC" with all your drives | A **Devices** section with the system disk and every USB stick and external drive, each with an eject button. |
| Network in the navigation pane | A **Network** section lists the Windows PCs, NAS drives and Macs on your network. Click one, sign in, and its shared folders open in a tab. |
| Plugging in your Android phone | **Android phones over USB (MTP)** show up under Devices. Browse, copy both ways, rename, delete. Nothing extra to install. |
| Replace / Skip / Keep both | A **conflict dialog** for every taken name. Replacing never destroys anything: the old file goes to the Trash and one ⌘Z brings it back. |
| Free space shown on the drive | **Free and total space** in the status bar at a drive's root, and the folder's size everywhere else. |
| The address bar | The **full path in the title strip**: one click copies it. |
| The Up arrow next to Back and Forward | An **Up button** in the path bar that goes to the enclosing folder and selects the one you came from. |
| The blue selection | **Windows-blue row selection** in every theme that doesn't bring its own. |

<p align="center">
  <img src="assets/screenshot-palette.png" alt="NotFinder with the Explorer-style folder tree in the sidebar, a USB volume with an eject button under Devices, and the command palette finding a PDF by fuzzy search" width="900" />
</p>

## 🗺️ See what fills your disk

Disk full again? Click **Disk Usage** at the top of Favorites. NotFinder scans
your home folder (or the whole drive) in seconds and draws it as a map of
rectangles: the bigger the rectangle, the more space it takes. Colors tell
videos, photos, disk images and developer clutter apart, so the forgotten
installer and the bloated `node_modules` stand out at a glance.

<p align="center">
  <img src="assets/screenshot-disk-usage.png" alt="NotFinder's Disk Usage view: a home folder drawn as nested rectangles sized by how much space Movies, Pictures, Library, Developer and Downloads take, colored by kind, above a list of the largest files with where they are, their size and when they were last opened" width="900" />
</p>

* **Double-click** a folder to zoom in. Back, the breadcrumb and `⌘[` take
  you out again.
* Under the map, the **largest files** (or folders) anywhere inside the
  folder you're looking at, with where they are and when you last opened
  them.
* Select anything and press `⌘⌫`: it goes to the Trash and the map shrinks
  right away. One `⌘Z` brings it back.
* Right-click any folder or drive and choose **Show Disk Usage**. Nothing is
  indexed in the background: the scan runs when you ask and stays in memory.
* **Find Duplicates** (right-click a folder, **Go › Duplicates**, or the
  palette) lists the files whose contents are the same byte for byte, the
  ones that free the most space first. **Select Duplicates** keeps one copy
  of each (the oldest, the newest, or the one with the shortest path) and
  one `⌘⌫` moves the rest to the Trash. Apps, libraries, `Library` and
  developer folders are never touched, and NotFinder asks before the last
  copy of anything would go.

## ✨ Features

**Fast by design**
* GPU-rendered with [GPUI](https://www.gpui.rs/) (Metal), with fully virtualized
  lists: 100,000 items scroll as smoothly as 10.
* Native. No Electron, no web view.
* Folders refresh live (FSEvents): new downloads appear instantly.

**Navigate your way**
* Tabs and **split panes**: drag a tab to an edge to split, and drag between
  panes.
* **Several windows** (`⌘N`), each with its own tabs and split view. Drag files
  from one to another; all of them come back after a restart.
* List, icon, column, and gallery views, with sorting, grouping by kind, and
  folder sizes. In list view, drag Name as wide as your longest file name; what
  no longer fits scrolls sideways. In column view, drag a column's edge to set
  its width, or let every column fit its longest name.
* **Folders remember their view** if you like (**View › Remember This Folder's
  View**), so Photos opens as a gallery and Downloads as a list by date. One
  switch in Settings does it for every folder.
* **Metadata columns** (right-click the column header): Date Added,
  Date Taken, Dimensions, Duration and Pages, sortable and filterable
  (`duration:>10m`, `width:>=1920`, `taken:>2024-01-01`). Drag a header
  sideways to put the columns in your own order.
* **Flat view:** every file in all subfolders in one sortable list.
* Back and forward, also with the **side buttons of your mouse**, go up, and
  **two-finger swipes** on the trackpad.
* **A path bar that remembers how deep you were.** The highlighted folder is the
  one you're in. When you go up, the folders you came from stay in the path,
  dimmed, and one click takes you back down, however many levels it was.
* A resizable sidebar with Favorites (drag them into your own order, hide the
  ones you never use), Devices, cloud drives, bookmarks, recent folders, and
  **saved searches** with names of your own. Drag a section by its title to move it, say Bookmarks
  to the top.
* **Drop files on any folder in the sidebar.** With the Explorer folder tree on,
  folders open while you hover over them, so you get as deep as you like.
* **Bookmarks with names of your own**, kept in a
  [small file](docs/BOOKMARKS.md) that your setup scripts can write.

**Find anything**
* **Command palette** (`⌘P` / `⌘F`): millisecond fuzzy search over your home
  folder, with typo tolerance and path browsing.
* `⇧↩` opens **all hits in a results tab** with sortable columns, and `⌘↩`
  jumps to the file's folder. `⌘S` **saves the search** in the sidebar, for one
  folder, a folder with its subfolders, or your whole home folder, and
  **Edit…** changes it later.
* **Recents** (`⇧⌘F`, or at the top of Favorites): every file you opened
  lately, from any folder, grouped into Today, Yesterday, Previous 7 Days and
  so on, the same list Finder shows.
* **Your Smart Folders from Finder** are in the sidebar, too: a click lists what
  they find, the newest first. **Edit in Finder…** changes what they search for.
* **In-place filter** (`/`, or just start typing) with operators like
  `kind:image`, `ext:rs`, `size:>10mb`, `date:7d`, `tag:red`, and
  `content:todo`. The command palette knows them too and searches your whole
  home folder.
* **Find Files** (`⌥⌘F`): a form that searches any folder or drive without
  Spotlight, by name pattern, text, date, size, or photo dimensions. The
  operators work there too, and `Save Search…` keeps the whole form in the
  sidebar.
* **Disk Usage** (at the top of Favorites): a map of rectangles sized by
  what each folder and file takes up, with a list of the largest files
  below it. Zoom in with a double-click, move the space hogs to the Trash
  right there. Your home folder scans in seconds.
* **Find Duplicates**: identical files below any folder, set by set, with
  one click to keep one copy of each and select the rest.

**Work with files safely**
* Copy, move, duplicate, rename, and batch rename, with full **undo / redo**.
* Replace goes to the Trash first, so nothing is ever silently overwritten.
* **Trash** in the sidebar: see what's in it on every drive, take things
  out, delete single items, or empty it (`⇧⌘⌫`).
* **Finder tags** (right-click › **Tags**): add several to a file, create your
  own with a name and a color, and undo it all with `⌘Z`. Colored dots sit next
  to the names in every view, and `tag:red` or `tag:"Client A"` finds them, in a
  folder or everywhere. A **Tags** column sorts by them and lets you edit them
  right there, for one file or the whole selection (`⌃T`). The inspector shows
  and edits them, too. They're the same tags Finder uses.
* **Drop Stack** at the bottom of the sidebar: collect files from many folders
  (`⌘S`, or drag them there), open the destination, and move or copy everything
  at once (`⇧⌘V`) or group after group (`⌃⌘V`), or drag each one to where it
  belongs. One `⌘Z` takes back a whole delivery. Folded, it is a single line that
  shows its files when you point at it.
* **Compare Folders:** show two folders side by side, such as your photos and
  their backup, and see what is missing, newer or different, also inside of their
  subfolders (**View › Compare Folders**, or select two folders and
  right-click). One click selects what the copy lacks, a second one copies each
  file into the subfolder where it belongs. To be sure, compare the contents of
  the files: that also finds damaged copies and renamed files.
* Pasting a copy into the same folder names it "name copy", the way it should.
* **The sounds you know from Finder** when files go to the Trash, are deleted,
  or are done copying. One switch in Settings turns them off.
* Native drag and drop to and from other apps.
* Preview pane and inspector: images, PDFs, code with syntax highlighting,
  Markdown, CSV, archives, audio, and video, plus Get Info and Quick Look.

**Connect everything**
* **Android phones over USB** and **SFTP servers** open in tabs like any
  folder: browse, preview, rename, and copy both ways. Server passwords stay
  in the macOS Keychain.
* **Computers on your network** in the sidebar: Macs and NAS drives (Bonjour)
  and Windows PCs (WS-Discovery). Click one, sign in with macOS's own dialog,
  and its shares open in a tab.
* iCloud Drive, Dropbox, Google Drive, and OneDrive in the sidebar, with
  sync badges, Download, and Free Up Space.
* **Script actions:** drop your own shell scripts into the Scripts folder
  and run them from the right-click menu.
* **Quick Actions:** rotate and convert images, create PDFs, and remove an
  image's background in one click (macOS 14+).
* An optional **terminal bar** for people who think in `cd`.

**Make it yours**
* 30 built-in themes (Catppuccin, Dracula, Nord, Gruvbox, Solarized, Tokyo
  Night, Finder Light/Dark, …) with per-color customization, including a
  sidebar in the color you like.
* **Matches macOS appearance:** one theme for light mode, one for dark.
* **Alternate row colors** in List view, following your theme or in two
  colors you pick.
* Every shortcut is rebindable, with macOS and Windows Explorer presets.
* Apps and bundles behave like files, the way you expect.
* **In English and German**, following macOS or your choice in Settings. Yours
  is missing? [Adding a language](CONTRIBUTING.md#translate-notfinder) takes
  one file and no code.

## 📦 Install

Download **[NotFinder.dmg](https://github.com/PendelinP/NotFinder/releases/latest/download/NotFinder.dmg)**
from the [latest release](https://github.com/PendelinP/NotFinder/releases/latest)
and drag NotFinder into Applications. It's a universal app for Apple Silicon
and Intel Macs running macOS 12 or later.

Or install it with [Homebrew](https://brew.sh):

```sh
brew install --cask pendelinp/tap/notfinder
```

Releases are signed with a Developer ID and notarized by Apple, so NotFinder
opens like any other app. It also keeps itself up to date: when a new version
is out, a toast offers to install it and relaunch.

> **Still on 0.1.0 or 0.1.1?** Those early builds weren't signed yet and can't
> update themselves. Download the latest version once by hand; from then on,
> updates install with one click.

> **Still on macOS 10.15 Catalina?** Have a look at
> [NotFinderCE](https://github.com/Thermoptic/NotFinderCE), an early, unofficial
> experiment by Thermoptic that you build yourself. It isn't tested or
> supported here.

Every release is built in CI from a tagged commit, and you can verify where a
download came from:

```sh
gh attestation verify NotFinder.dmg -R PendelinP/NotFinder
```

## 🛠️ Build from source

```sh
xcode-select --install            # Command Line Tools (full Xcode is optional)
git clone https://github.com/PendelinP/NotFinder.git
cd NotFinder
cargo run                         # debug build
cargo build --release             # optimized build
./packaging/make_app.sh           # assemble NotFinder.app in dist/
```

The code is split into small crates (UI, core file operations, search, themes,
macOS bindings, SFTP, MTP). [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
explains the layout.

## ⌨️ Keyboard shortcuts

| Action | macOS preset | Windows Explorer preset |
| :-- | :-- | :-- |
| Command palette / search | `⌘P` / `⌘F` | `⌘P` / `⌘F` or `F3` |
| Filter this folder | `/` or just start typing | `/` or just start typing |
| Open | `⌘O` or `⌘↓` | `Return` or `⌘O` |
| Rename | `Return` or `F2` | `F2` |
| Go up | `⌘↑` or `⌫` | `⌥↑` |
| Back / Forward | `⌘[` / `⌘]` | `⌫` or `⌥←` / `⌥→` |
| Move to Trash | `⌘⌫` or `⌦` | `⌦` (fn+⌫) or `⌘⌫` |
| Copy / Cut / Paste | `⌘C` / `⌘X` / `⌘V` | `⌘C` / `⌘X` / `⌘V` |
| Add to Drop Stack / Move it here | `⌘S` / `⇧⌘V` | `⌘S` / `⇧⌘V` |
| Undo / Redo | `⌘Z` / `⇧⌘Z` | `⌘Z` / `⇧⌘Z` |
| Get Info | `⌘I` | `⌥Return` or `⌘I` |
| Quick Look | `Space` or `⌘Y` | `⇧Space` or `⌘Y` |
| Show / hide the preview | `⇧⌘P` or `⇧Space` | `Space` |
| Refresh | `⌘R` | `F5` |
| Edit the path | `⌘L` or `⇧⌘G` | `⌘L` or `⇧⌘G` |
| New tab / Close tab | `⌘T` / `⌘W` | `⌘T` / `⌘W` |
| New window / Close window | `⌘N` / `⇧⌘W` | `⌘N` / `⇧⌘W` |
| Close other tabs / Close all windows | `⌥⌘W` / `⌥⇧⌘W` | `⌥⌘W` / `⌥⇧⌘W` |
| Add to Drop Stack | `⌘S` | `⌘S` |
| Move the Drop Stack here / only its next group | `⇧⌘V` / `⌃⌘V` | `⇧⌘V` / `⌃⌘V` |
| Show hidden files | `⇧⌘.` | `⇧⌘.` |
| All shortcuts | `F1` | `F1` |
| Settings | `⌘,` | `⌘,` |

Every action can be rebound in **Settings › Keybinds**.

## 🚧 Status

NotFinder is young and moving fast. The core is covered by more than 1,300
unit tests, but some paths haven't met real hardware yet: Android phones,
SFTP servers, and trackpad gestures in particular. If something breaks,
[tell us](https://github.com/PendelinP/NotFinder/issues/new?template=bug_report.yml).
That's how it gets better.

## 🗺️ Roadmap

The roadmap is whatever the community upvotes. Browse the
[ideas](https://github.com/PendelinP/NotFinder/issues?q=is%3Aissue+label%3Aidea+sort%3Areactions-%2B1-desc)
sorted by 👍, or add yours.

## 🙏 Acknowledgements

NotFinder started from **[Shuffle](https://github.com/WizenPainter/shuffle)**
by [Jaime Guzman](https://github.com/WizenPainter). Shuffle's behaviour was the
reference for NotFinder's specs, and NotFinder keeps its ideas, much of its
feature set and some of its texts. Shuffle is MIT-licensed; its copyright
notice is in [NOTICE](NOTICE).

Most of the extended features (F03–F26 in the
[feature specs](docs/specs/40-extended-features.md#where-these-features-come-from))
and the Android phone support began as
[pull requests to Shuffle by marcelkb](https://github.com/WizenPainter/shuffle/pulls?q=is%3Apr+author%3Amarcelkb):
the Replace / Keep Both / Skip dialog, the Devices section, folder sizes and
free space in the status bar, saved searches, the results tab, flat view and
many more. NotFinder re-implements them, but the ideas and the design work are
marcelkb's. Thank you both.

## License

[MIT](LICENSE)

NotFinder is an independent project and isn't affiliated with or endorsed by
Apple Inc. Finder and macOS are trademarks of Apple Inc.
