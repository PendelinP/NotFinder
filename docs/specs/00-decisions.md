# Product decisions (read first)

These decisions settle open questions and conflicts between the specs. When a
spec and this file disagree, this file wins.

The specs were first written with
[Shuffle](https://github.com/WizenPainter/shuffle) by Jaime Guzman, the file
manager NotFinder started from, as the reference. "The reference" below means
Shuffle, including the pull requests to it that
[40-extended-features.md](40-extended-features.md#where-these-features-come-from)
and [41-android-phones.md](41-android-phones.md) are based on.

1. **Extended features win.** `40-extended-features.md` and `41-android-phones.md`
   describe features that change the base behaviour described in `1x`–`3x`.
   Where they disagree, the 4x spec wins. For example:
   * Paste conflicts always use the **Replace / Keep Both / Skip** dialog. It's
     a core feature, not optional.
   * A copy pasted into its own folder is named "name copy", then "name copy 2".
2. **Drag and drop follows the platform convention**, which Finder and Windows
   Explorer share. A drop on the same volume moves; a drop on another volume
   copies. Holding ⌥ forces a copy, and holding ⌘ forces a move. The drag
   badge shows which one will happen.
3. **Move to Trash doesn't ask by default.** Not from the keyboard, the
   toolbar or the context menu. It's undoable with ⌘Z, and a notice says what
   happened. Turning on "Ask before moving to Trash" (General › Explorer)
   adds a confirmation in every one of those places.
   Deleting immediately (and deleting on a server or phone) always asks, with
   honest "can't be undone" wording.
4. **Conflicts are never skipped silently.** Every skipped or failed item is
   reported.
5. **Updater:** builds that aren't signed with a Developer ID can't replace
   themselves. They show "Download manually" (which opens the release page)
   instead of "Install & Relaunch". Releases come from GitHub
   `PendelinP/NotFinder`, with the stable asset name `NotFinder.dmg`.
6. **Windows Explorer keymap preset** is a first-class feature (see the README).
   Every action has a binding in both presets, and the keybindings spec lists
   both.
7. **Helper tools** are named `nf-cloud` (cloud download/evict) and
   `nf-cutout` (remove background). They're written from scratch in Swift in
   `helpers/`.
8. **Get Info** (spec 29) and the inspector's Information section (spec 32)
   are one feature: one data model and two presentations.
9. **Theme defaults:** the default theme is **NotFinder Dark**. With "Match
   macOS appearance" on, the defaults are **GitHub Light** for light mode and
   **NotFinder Dark** for dark mode.
10. **Better-than-reference choices in the specs are accepted.** Examples: remote
    delete says it's permanent, downloads are named "a 2.jpg", the results tab
    caps at 2,000 everywhere, flat view says when its cap cut the list short,
    and symlink loops are guarded.
11. **The explorer tree hides dot-folders** unless "Show hidden files" is on.
    (This deliberately differs from spec F01.)
12. **Minimum Rust version is 1.90**, which mtp-rs requires.
13. **The Windows Explorer preset** maps Explorer's keys onto a Mac keyboard.
    Every other action keeps its macOS default.

    | Action | Key |
    | :-- | :-- |
    | Open the selection | Return |
    | Rename | F2 |
    | Move to Trash | ⌦ (forward delete, fn+⌫ on laptops), ⌘⌫ still works |
    | Back / Forward | ⌫ (Backspace), or ⌥← / ⌥→ |
    | Parent folder | ⌥↑ |
    | Refresh | F5 |
    | Edit the path | ⌘L |
    | Get Info | ⌥Return |
    | Search | ⌘F, or F3 |
    | Show / hide preview | Space |
    | Quick Look | ⇧Space, or ⌘Y |

    Cut, copy and paste are ⌘X / ⌘C / ⌘V in both presets, and cut-and-paste
    moves files.
14. **Recommendations in specs 10–17 are accepted.**
    * ⇧-click keeps the original anchor, as in Finder and Explorer.
    * A newly opened folder starts scrolled to the top.
    * Inline rename works in every view.
    * Terminal-bar commands run in the background.
    * Window position and size are restored, and the window has a minimum
      size.
    * The tab strip scrolls when it overflows.
    * Pressing ⌘, again focuses the open Settings window.
    * Sorting by Size uses a folder's computed total once it's known.
    * An unreadable or deleted folder shows an error state, not an empty
      list.
    * The waterfall tree shows dot-folders only when hidden files are shown.
15. **The interface speaks German as well** (issue #70). English stays the
    language of the code, the specs and the search operators; German follows
    macOS or the choice in Settings, says **du**, and uses macOS's words.
    New items get a German name ("Neuer Ordner"), the file list shows the
    real names of folders. Every other language is one file that anyone can
    add without code. `42-languages.md` has the details.
16. **The first start asks "What are you used to?"** Windows Explorer or Finder
    sets the folder tree, the shortcuts, the double-click and the colours at
    once (40 F42). Skipping leaves the defaults of these specs, and nobody is
    asked after an update.
