# 43 · Drop Stack

**Priority:** P1

**Origin:** [#34](https://github.com/PendelinP/NotFinder/issues/34), asked for
by [blip33](https://github.com/blip33). The mockups are in
`docs/mockups/drop-stack.html`; variant A was chosen, and E for the folded
section.

A place at the bottom of the sidebar where files from many folders wait until
they are delivered to one. The user collects first and opens the destination
later, without a second window, a split view or a chain of ⌘C and ⌘V.

Related: sidebar (13), drag and drop (15), transfers, conflicts and undo (20,
40 F10), 00-decisions #2 (move or copy) and #4 (report what was left out).

---

## The stack [core]

### Behaviour
- **Files stay where they are** until they are delivered. The stack only
  remembers their paths.
- There is **one stack** for all windows, tabs and panes. What one window adds
  or delivers shows in the others at once, and a group can be dragged from one
  window into another.
- **Each selection that is added becomes a group.** Its files are sorted like
  a folder (natural order, by folder first), the groups by age, oldest first.
- **A file is on the stack once.** Adding it again leaves it in the group it is
  in, so adding the same selection twice changes nothing. A selection with new
  and known files makes a group of the new ones.
- Folders can be added like files, and move as a whole.
- **Removing** a file, removing a group and clearing the stack never touch a
  file. They need no confirmation and can't be undone.

### Details & edge cases
- A folder and a file inside it can both be on the stack. The file is delivered
  first, then the folder.
- Drives and `/` can't be added: "This can't go on the Drop Stack".

### Settings/persistence
- The stack is saved in `drop_stack.json` in the support folder after every
  change, and is there again after a restart. A file that can't be read is an
  empty stack; unknown fields are ignored.
- Whether the section is folded: `sidebar.collapsed_sections`, id
  `drop-stack`.

---

## In the sidebar [core]

### Behaviour
- The Drop Stack sits **below the scrolling sections**, behind a hairline. It is
  always in view, also when it is empty, and can't be moved among the sections
  (spec 40 F40).
- **Header:** triangle, title, the number of files, and **Clear** while there is
  something on it. A click folds the section to one line (see "Folded" below).
- **Empty:** a dashed box, "Drop files here / or press ⌘S" (the current shortcut
  of `stack.add`; the second line is left out when it has none).
- **A group** shows the icons of its first two files, their names, the folder
  they come from ("Downloads", or "Pictures › Receipts" with its parent) and
  their number.
  - A click opens it and lists its files; a group of one has nothing to open.
    An opened group lists at most 200 files, then "… and N more".
  - While the pointer is over a group or a file, **✕** removes it.
  - The tooltip has the full folder, or the file's full path.
- **Below the groups:** "9 items → Taxes 2026", where the name is the current
  folder of the active pane, and the buttons **Move here** and **Copy here**.
  When the active tab has no folder to deliver to (search results, Recents, the
  Trash, a server), it says "Open a folder to deliver to" and the buttons are
  off.
- **Right-click** on a group or a file: Move to “folder” / Copy to “folder” (the
  same folder as above), Open “folder” in New Tab (where it comes from), Remove
  from Drop Stack.

### Details & edge cases
- The list of groups takes at most 40 % of the window's height and scrolls
  within that. The header and the buttons always stay in view.
- In a sidebar narrower than 190 px the buttons read **Move** and **Copy**, and
  the header drops the number, which is also above the buttons.
- **Collapsed sidebar (icon rail):** a button at the bottom of the rail, with the
  number on it ("99+" above 99). It takes drops like the section. A click opens
  the same panel beside it, 290 px wide. The panel closes on Esc, on a click
  elsewhere, when a delivery starts and when something is dragged out of it.

---

## Folded [core]

The compact view: one line, and the rest while the pointer is over it.

### Behaviour
- The section is **one line**: triangle, title, and "9 items" or "Empty". A click
  on it unfolds the section. There is no setting for this.
- **Pointing at the line opens the panel** beside it, with the groups, the
  destination, **Move here** and **Copy here**: the same panel as for the icon
  rail. Everything in it works as in the unfolded section.
- It opens after the pointer has been on the line for **250 ms**, so nothing
  opens when it only passes by.
- It closes when the pointer has been off both the line and the panel for
  **300 ms**. The gap between them belongs to the panel. As long as the pointer
  is getting nearer to the panel, it stays open, however slow and slanted the
  way is.
- **A menu of a group or file** keeps it open, wherever the pointer is. When the
  menu closes, the pointer counts again.
- **Dragging a group or file out of it** closes it at once, so that it isn't in
  the way of the panes.
- **Files dragged onto the line** are added as a new group. The line says "Add 4
  items" and is highlighted; the panel stays closed.
- It **doesn't take the keyboard focus**: arrow keys, shortcuts and typing still
  go to the list. The destination follows when the folder changes.

### Details & edge cases
- **Empty stack:** nothing opens. The line has a tooltip instead, "Drop files
  here / or press ⌘S". When the last file leaves the stack, the panel closes.
- **A click on the line** while the panel is open closes it and unfolds the
  section.
- **Esc** closes the panel and does nothing else; the next Esc is for the list
  again. With a menu open, Esc closes the menu.
- **When a delivery starts**, by button, menu or shortcut, the panel closes. So
  it does when a dialog or the palette opens.
- **Opening again:** when it was closed by Esc, a delivery, a dialog or a drag, or
  files were dropped on the line, the pointer has to leave the line and come back
  first. The same goes for a pointer that rests on the line when the section is
  folded or ⌘S puts the first files on the stack.
- **While a mouse button is down or something is dragged** (files, a tab, a
  section, the sidebar's edge), nothing opens.
- **Scrolling:** the groups scroll in the panel as in the section. The list under
  the panel doesn't scroll along. The line itself never scrolls away.
- **Removing groups** makes the panel smaller, maybe away from under the pointer.
  The place it had still counts as the panel until the pointer is back on it.
- **Several windows:** each opens its own panel, and only the active window does.
  It closes when the window is no longer the active one.
- **Narrow sidebar:** when "9 items" doesn't fit beside the title, the line says
  only "9". When "Add 4 items" doesn't, it goes without the title.
- **Small window:** the panel is 290 px wide and fits beside the widest sidebar in
  the smallest window. If there isn't enough height, it stays inside the window.
- **A video** in a preview gives way where the panel covers it, as it does for
  menus: the player is a native view and would be drawn over the panel.

---

## Adding [core]

### Behaviour
- **Drag** files onto the section, from NotFinder or any other app. The section
  is highlighted and says "Add 3 items".
- **⌘S** (`stack.add`), or **Add to Drop Stack** in the Edit menu, adds the
  selection, or else the focused item. Without either: "Select the files for the
  Drop Stack first".
- **Add to Drop Stack** / **Add N Items to Drop Stack** in the context menu.
- The status bar confirms it: "Added 4 items to the Drop Stack", "Already on the
  Drop Stack", "Added 2 items to the Drop Stack, 1 was already on it".
- ⌘D stays Duplicate.

### Details & edge cases
- While files are dragged over the section, the pointer has no **+**: nothing is
  copied. Files dragged out of the stack aren't added again, and the section
  isn't highlighted for them.

---

## Delivering [core]

### Behaviour
- **Everything:** **Move here**, **Copy here**, ⇧⌘V (`stack.move_here`), or the
  Edit menu, into the current folder of the active pane. These say what they do,
  so they do it on any drive.
- **Group after group:** ⌃⌘V (`stack.move_next_here`) moves only the group whose
  turn it is into the current folder: the first one from the top, so the one that
  was added first. It leaves the stack, and the next ⌃⌘V takes the one after it,
  to the same folder or another one. A group whose files are all missing or on
  their way is passed over.
- **One group or one file:** drag it onto a folder, a pane or ".." like a file of
  the list, or onto a folder in the sidebar (spec 15), or use its menu. A drag follows 00-decisions #2: the same
  drive moves, another one copies, ⌥ always copies, ⌘ always moves.
- **What was delivered leaves the stack**, moved or copied. What was skipped,
  failed, is missing or wasn't reached before a cancel stays on it.
- **Nothing is overwritten without a question.** A name that is taken goes
  through the Replace / Keep Both / Skip dialog (spec 40 F10).
- **One ⌘Z takes back a whole delivery**, from however many folders: the files go
  back, and their groups are on the stack again where they were. ⇧⌘Z delivers
  them again.
- Afterwards the files that arrived are selected in the panes that show the
  folder, and the status bar says "Moved 9 items".

### Two files with the same name
Files from different folders can have the same name, so a name also counts as
taken when an earlier file of the same delivery gets it. The dialog says so:
"Another item named “scan.pdf” is on its way to “Taxes 2026”."
- **Replace** delivers this one instead. The other one stays on the stack,
  untouched, so nothing goes to the Trash.
- **Keep Both** numbers it, **Skip** leaves it on the stack.
- "Apply to all" only answers questions of the same kind: Replace for files that
  wait on the stack doesn't also replace files in the folder.

### Into the folder a file is in
- **Move:** the file stays where it is, and on the stack.
- **Copy:** makes "name copy", like Duplicate.

### Summary
When something stayed, a notice says what and why (00-decisions #4). It is an
error notice when it wasn't the user's own choice.
- One: "Moved 8 of 9 items. “IMG_3284.jpg” isn't in “Pictures › Receipts” any
  more, so it stayed on the Drop Stack."
- Several for the same reason: "Moved 5 of 7 items. 2 items were skipped and
  stayed on the Drop Stack."
- Several reasons, kept short so that it fits: "Moved 5 of 9 items. Still on the
  Drop Stack: 3 already there, 1 skipped."

### Details & edge cases
- Stop, Esc or a click beside the dialog cancels the delivery before anything
  has moved.
- Files that are on their way are faded and aren't taken a second time.
- Closing the window during a delivery doesn't stop it: what arrived leaves the
  stack and can be undone from any other window.
- **Into itself:** a folder can't be delivered into itself or a folder in it. It
  stays.
- **The Trash:** a group or file dragged there from the stack goes to the Trash
  and leaves the stack; ⌘Z brings both back. A file that is put in the Trash from
  the list, or elsewhere, stays on the stack as missing.
- **Other apps** get copies, as with every drag out of NotFinder (spec 15). The
  files stay on the stack.

---

## Files that are gone [core]

### Behaviour
- **The path counts.** Many apps save by writing a new file under the old name,
  and that is still the file the user meant.
- A file that isn't at its path any more (renamed, moved or deleted, in
  NotFinder or elsewhere) is **missing**: struck through and in the error colour.
  Its group says "Missing · was in Receipts" or "1 of 4 missing · Receipts". On a
  drive or share that isn't there, it says "“Backup” isn't connected".
- Missing files stay on the stack until the user removes them. They are never
  removed on their own, and nothing is searched for or guessed. If there is a
  file at the path again, it is no longer missing.
- A delivery takes the files that are there and leaves the missing ones.

### Details & edge cases
- While anything is on the stack, the paths are looked at every 3 s in the
  background, and after every file operation. A delivery looks again itself.
- A drag only takes files that are there. A group without any can't be dragged.

---

## Servers and phones [core]

Not in this version, in either direction. Both are refused with a notice, never
silently:
- **Adding** from a server or phone tab: "The Drop Stack only takes files that
  are on this Mac". Such a file has no path on this Mac (see "Remote entries" in
  ARCHITECTURE.md), so it would need a download at delivery, with its own
  progress, errors and lost connections, long after it was added.
- **Delivering** to a server or phone tab: "The Drop Stack only delivers to
  folders on this Mac". An upload can't be undone, doesn't move, and has no
  Replace / Keep Both / Skip dialog, so it would break three promises of the
  stack.

Network shares that macOS has mounted are ordinary folders and work.

---

## Shortcuts

| Action | macOS and Windows preset |
| :-- | :-- |
| `stack.add` Add to Drop Stack | ⌘S |
| `stack.move_here` Move Drop Stack here | ⇧⌘V |
| `stack.copy_here` Copy Drop Stack here | unbound |
| `stack.move_next_here` Move next Drop Stack group here | ⌃⌘V |
| `stack.copy_next_here` Copy next Drop Stack group here | unbound |
| `stack.clear` Clear Drop Stack | unbound |

All can be changed in Settings › Keybinds. None of the defaults was taken in
either preset.

Like every file shortcut, they do nothing while a text field has the focus. ⇧⌘V is
"paste without formatting" in many apps and must never move files there.

In the menu bar: Edit › Add to Drop Stack, and Edit › Drop Stack with the others.

---

## Later

- Selecting several groups with ⌘-click or ⇧-click, and using the panel from the
  keyboard.

---

## Tests worth writing

- Adding: groups, the same selection twice, an overlap, sorting.
- Taking files off and putting them back, also into a group that is gone.
- Whose turn it is: from the top, past groups that can't go.
- Planning: same and other drive, forced modes, missing, into itself, the origin
  folder, a file and its folder.
- Same names: in the folder, between two files, both at once; every answer.
- Undo and redo: the files and the stack, from several folders.
- Folded: when the panel opens and closes (passing by, the way to the panel, a
  menu, a click, Esc, a drag, a group taken off), and what fits on the line.
- The summary's wording.
- `drop_stack.json`: round trip, damaged file, unknown fields.
