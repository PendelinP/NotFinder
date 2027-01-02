# 44 · Compare Folders

**Priority:** P1

**Origin:** [#52](https://github.com/PendelinP/NotFinder/issues/52). The mockups
are in `docs/mockups/compare-folders.html`; variant A was chosen.

Two folders next to each other, such as the photos on the Mac and their backup,
and between them what is the same, what is different and what is missing. The
user sees at a glance what the copy lacks, and copies it over.

Keeping two folders in sync is an idea of its own and not part of it.

Related: split canvas (11), List view (12), live refresh (17), transfers,
conflicts and undo (20, 40 F10), context menus (21), filter (31),
00-decisions #1 (conflicts always ask) and #4 (report what was left out).

---

## The rules [core]

1. **Comparing only reads.** It never changes a file or a folder.
2. **Nothing is called missing unless the other folder was read to its end.**
   After a read error, a lost connection or Stop it is "Unknown".
3. **Nothing is called the same unless it was compared.** A folder that is on
   both sides is "Not checked" until NotFinder has looked at everything in it.
   Only files whose contents were read are called "Identical".
4. **The left folder is the master, the right one the copy.** The words describe
   the copy: "Missing" is missing there.

---

## Starting and ending [core]

### Behaviour
- **Compare Folders** (`compare.folders`) compares the folders the two panes
  show. It is in the View menu, the command palette, and the toolbar of both
  panes, after Sort. The button is only there while the canvas is split. The
  same command, or **✕** at the right end of the totals, ends it.
- **Compare 2 Folders** in the context menu, for exactly two selected folders.
  They open in new tabs, side by side, and are compared right away. The first
  one in the list becomes the master. The canvas is split if it wasn't yet.
- When there is nothing to compare, the command says why, and the button is
  dimmed with the same reason as its tooltip:

  | Situation | Text |
  |---|---|
  | One pane | "To compare two folders, show them side by side first: drag a tab to the right. Or select two folders and choose Compare 2 Folders in the right-click menu." |
  | A server or a phone | "Folders on servers and phones can't be compared yet" |
  | Search results, Recents, the Trash, Settings, … | "To compare them, both sides must show a folder" |
  | The same folder twice | "Both sides show the same folder" |

- There are no default shortcuts. All seven commands can get one in Settings
  (spec 35): Compare folders, swap sides, only differences, subfolders, by
  contents, select to copy, copy what is selected.

### Details & edge cases
- Two paths can lead to the same folder, for example over a link. That turns out
  while reading: the comparison ends with the same notice.
- Ejecting, unmounting and everything else about drives works as always. A
  comparison keeps no file open.

---

## Layout [core]

### Behaviour
- The two lists stay ordinary lists: selection, keys, context menus, renaming,
  dragging and Quick Look work as before.
- **The inspector makes room.** A comparison starts without it, also when
  Preview is on: in a new window (1100 px) the lists would show only names
  beside it. ⇧⌘P and View › Show/Hide Information bring it back for this
  comparison. The Preview setting stays as it is, and applies again when the
  comparison ends or waits.
- **Between them is a column with one result per row**, 160 px wide (134 px when
  panes and column have less than 720 px). From top to bottom it has the
  progress, a bold arrow from the master to the copy, **Swap Sides**, and the
  results. Both edges of the column drag like the divider of the split.
- **Above each list** a strip says MASTER or COPY, the folder's name, and where
  it is: "on this Mac", "on Backup". The master's strip has the button that
  selects what to copy and the one that copies it (below).
- **The same item is at the same height on both sides.** Where one side doesn't
  have it, there is a hatched gap. Gaps can't be selected or clicked, and the
  arrow keys pass over them.
- **The three lists scroll as one**, whichever of them is scrolled, with the
  wheel, the keyboard or a scrollbar.
- **Columns:** Name, Date Modified and Size, in the user's order. A narrow pane
  leaves out the date, then the size. There is no horizontal scrollbar and no
  menu for the columns; Kind and the optional columns come back afterwards.
- **Below the lists** are **Compare by**, the totals, **Only Differences**,
  **Subfolders** and ✕. With less than 860 px the words "Compare by" are left
  out; the menu stays.

### Details & edge cases
- Very narrow panes of a split (< 260 px) drop Share and Move to Trash from
  their toolbar, so that the button stays in reach.
- The ".." row is in both lists or in neither.
- Toasts stay above the totals, so that they never cover Only Differences.

---

## Results [core]

### Behaviour
- Files are compared by **date and size**, unless the user chooses their
  contents (see "By contents"). Dates up to 2 seconds apart are the same: FAT,
  HFS+ and many copying tools store them less precisely.

  | Result | Colour | When | Explanation while pointing at it |
  |---|---|---|---|
  | ✓ **Same** | green | date and size match | date and size match |
  | ⊖ **Missing** | red | only in the master | in the master, but not in the copy |
  | ⊕ **Extra** | red | only in the copy | in the copy, but not in the master |
  | ≠ **Newer** | yellow | another size, and the copy was changed later | the copy is newer than the master |
  | ≠ **Older** | yellow | another size, and the master was changed later | the copy is older than the master |
  | **≠ Size** | yellow | another size, the same date | the sizes are different |
  | **≠ Date** | yellow | another date, the same size | only the dates are different |
  | ≠ **Differs** | yellow | a folder on one side, a file on the other | a folder on one side, a file on the other |
  | ? **Unknown** | gray, dashed | it couldn't be read | couldn't be read, so not compared |

- **A folder on both sides** has the result of what is inside, at any depth:

  | Result | When | Explanation while pointing at it |
  |---|---|---|
  | ✓ **Same** | everything inside is the same | everything inside is the same |
  | ≠ **Differs** | something inside is different or only on one side | 3 items inside are different or only on one side |
  | **≠ Date** | the files differ in their dates only | only dates inside are different |
  | ? **Unknown** | nothing known is different, but something couldn't be read | something inside couldn't be read |
  | ⋯ **Not checked** | nobody has looked at all of it yet, and nothing known is different | the folder is on both sides, but nobody has looked inside yet |

  Its own date and size don't matter. While Subfolders is off, the explanation
  adds "Turn on Subfolders below to see what is inside." Hidden items inside
  count, too: the folder isn't the same without them.

- **Never by colour alone:** a result always has its mark and its word, too.
- **Same is quieter than the rest:** a tinted field with a border, as for what
  differs, and not a solid one as for Missing and Extra. Most of a good copy is
  the same, and that must not drown out what is missing.
- The colours are the same in every theme, one set for dark and one for light
  surfaces. Words have a contrast of at least 4.5:1 (tested for every preset).
- **Totals:** "2 same", "4 different", "2 missing", "1 extra", "2 folders not
  checked", "3 unknown". Those that are zero are left out. They count the rows
  of the list: with Subfolders on, the files.
- **Only Differences** hides what is the same. The total then says "2 same
  (hidden)". Not checked and Unknown stay. With nothing left the lists say "No
  differences". It is off whenever a comparison starts.

### Which items belong together
- Names match although drives store them differently: composed and decomposed
  accents are the same, and so are upper and lower case unless both drives tell
  them apart. With several candidates the closest spelling wins.
- A link counts as what it leads to, like in the list.
- **Left out entirely:** the files that macOS, Windows and network drives keep
  for themselves (`.DS_Store`, `._` companions, `Thumbs.db`, `@eaDir`, …), and
  the hidden `.nf-staging-…` items of copies that NotFinder hasn't finished
  (spec 20). A copy without them is complete. They aren't in the lists while
  comparing.
- **Hidden files** follow "Show hidden files". While they are hidden, the totals
  don't count them, but say that they are there: "1 hidden item differs".

---

## Subfolders [core]

### Behaviour
- **NotFinder always looks into the folders that are on both sides**, at any
  depth and in the background, so that each folder gets a result.
- **Subfolders**, next to Only Differences (`compare.subfolders`), lists the
  items in them instead of the folders. Each is named by its path, with the
  folders in gray: "Videos/beach.mov". A path that is too long loses the middle
  of its folders first, not the file's name.
- The choice is remembered for the next comparison
  (`listing.compare_subfolders`). At first it is off.
- These still have one row of their own with Subfolders on:
  - **a folder on one side only:** it is missing or extra as a whole, and copied
    as a whole,
  - a folder nobody has looked into yet, or that can't be opened,
  - packages such as apps, which are one item to the user.
- Everything works on the files inside as on any other row: selecting, renaming,
  Quick Look, moving to the Trash, copying to the other pane. A renamed file
  keeps its folder.
- **Show/Hide Files in Subfolders** (the flat view, spec 40 F22) switches
  Subfolders while comparing, instead of ending the comparison.

### Details & edge cases
- Links to folders aren't followed: they can lead in circles. They stay "Not
  checked".
- The folders that the system and network drives keep for themselves (`@eaDir`,
  `.Trashes`, …) are skipped, as in the compared folders themselves.
- An empty folder on both sides has no row with Subfolders on.
- Items in a folder that is hidden on both sides count as hidden.
- After 500,000 items on one side NotFinder looks no further; the folders that
  are left stay "Not checked".

---

## By contents [core]

Copying to a network drive often gives files a new date, and a damaged copy has
the date and the size of the original. Only reading the files tells.

### Behaviour
- **Compare by**, at the left end of the bar below the lists, is a menu with
  **Date & Size** and **Contents** ("reads the files"). `compare.contents`
  switches between them. By contents the button stands out in the accent color.
- **Every comparison starts with Date & Size.** Reading all files can take
  hours on a shared drive, so it only ever happens when the user asks for it.
- NotFinder reads the files of both sides that have a counterpart of the same
  size. The others are never read: another size is another file.
- These results are different from those by date and size:

  | Result | Colour | When | Explanation while pointing at it |
  |---|---|---|---|
  | ✓ **Identical** | green | the contents match, whatever the dates say | the contents were compared and match |
  | ≠ **Renamed** | yellow | the same contents under another name | the same contents under another name |
  | ≠ **Newer**, **Older** | yellow | other contents, and one file was changed later | as above |
  | ≠ **Differs** | yellow | other contents, the same size and date | the contents are different |
  | ⋯ **Not checked** | gray, dashed | the contents weren't read yet | the contents weren't compared yet |
  | ? **Unknown** | gray, dashed | a file couldn't be read, or is only in the cloud | couldn't be read, or is only in the cloud, so not compared |

- **The date still says which of two different files is newer.** It doesn't make
  a file different, but Select to Copy must never replace a newer version.
- **Renamed:** the two files share one row, each with its own name.
  - Both are in the same folder, and neither name is on the other side.
  - Of several files with the same contents, each belongs to one other.
  - Empty files and links are never called renamed.
  - Until the files were read, one that may be there under another name is "Not
    checked" instead of Missing or Extra. So Select to Copy doesn't take it.
- **Select to Copy** then also takes files with other contents, and leaves out
  what is identical or renamed.
- **The totals** say "3 identical", "2 renamed" and "5 not checked".

### Reading the files
- It begins when all folders were read. The results follow about every second,
  from top to bottom.
- The column says **"4.1 GB of 8.3 GB"**, with **Stop**. When a drive brings
  nothing new for 3 s, it says "Waiting for Backup".
- **Stop** keeps every result so far; the other files stay "Not checked".
  **Continue** goes on where it ended.
- Going back to Date & Size stops it, too. What was read stays known: choosing
  Contents again shows it at once and reads only the rest.
- **Nothing is read twice, unless it changed.** After a change in a folder, a
  file there counts as read only if its inode, its size, its date and the time
  of its last change are still those from before. So other contents are noticed
  even if a file got back its old date.
- **Refresh (⌘R)** reads all files again: changes on a shared drive, and damage
  on a disk, aren't reported by macOS.

### Details & edge cases
- Files that are only in the cloud aren't downloaded for it.
- Nothing but ordinary files is read. Opening a pipe would wait forever.
- A file that changes while it is read has no result until it was read again.
- What was read isn't kept in the system's cache, which would push out
  everything else.
- A folder that is on one side only isn't read: it is missing or extra as a
  whole.

---

## Selecting what to copy [core]

### Behaviour
- **Select 4 to Copy** in the master's strip (`compare.select`) selects in the
  master, and puts the focus there:
  - what the copy is missing, folders included,
  - files that are older in the copy,
  - different files where the dates don't say which one is newer.
- **Below it is what it leaves out:** "Left out: 1 newer in the copy, 1 with
  another date, 2 folders on both sides". The tooltip has the reason for each:

  | Left out | Reason |
  |---|---|
  | newer in the copy | copying would replace the newer version with the older one |
  | with another date | the size is the same, so it is probably the same file |
  | folders on both sides | a folder is replaced as a whole, together with what is only in the copy. Subfolders lists the files inside, which can be copied one by one. |
  | both folder and file | the name belongs to a folder on one side and to a file on the other |
  | renamed | the copy has the same file under another name. Copying would store it twice. |
  | not compared | it wasn't compared, so nobody knows whether it is the same |
  | not in the list | it is hidden, or the filter leaves it out |

- Without room for the whole line it ends with "…"; the tooltip has it all.
- With nothing to select it is off: "Nothing to Copy".
- There is no "Select All Differences": it would also take newer files and whole
  folders, and copying those can lose something.

---

## Copying [core]

### Behaviour
- **Copy 4 Items →**, next to the button that selects, copies what is selected
  in the master (`compare.copy`). Comparing alone copies nothing, and this
  button shows what comes next.
  - It counts what the copy doesn't have yet: what is the same on both sides is
    neither counted nor copied. So it is off again once everything is there.
  - With nothing to copy it says **Copy**, is off, and the tooltip has
    "Nothing has been copied yet."
- **Copy to Other Pane** in the context menu does the same for the selection of
  either side. It is the command of every split view (spec 20, 21). It is named
  this way, instead of after the folder, while comparing and whenever both
  folders have the same name.
- **Move to Other Pane isn't in the menu while comparing:** it would be right
  below Copy, and a slip would take files out of the master.
- Everything about it is as always: a taken name asks Replace / Keep Both / Skip
  with "Apply to all", replaced files go to the Trash, one job shows the
  progress, and one ⌘Z takes it all back.
- **Each item goes into the folder it belongs to:** a file in "Videos" into the
  "Videos" of the other side, the very folder it is compared with, even if that
  one is spelled differently (`nf_core::compare::counterparts`). It is still one
  job, and one ⌘Z.
- Afterwards the results follow, and the copies are selected in the other pane.
  Copies in several subfolders aren't.
- **Drives without a Trash:** nothing is replaced there, because the old version
  would be gone for good. One message for all folders says so and names the
  drive; everything else is copied (spec 20 "Replacing without a Trash").

---

## Reading [core]

### Behaviour
- Both folders are read at the same time, in the background, each with threads
  of its own: a slow drive holds up neither the app nor the other folder.
  Meanwhile the lists show what they showed before.
- **Then the folders inside**, several at once. The lists are there already and
  can be used. The results of the folders follow about every second; when
  everything is read within 0.3 s, they are there from the start.
- **After 0.3 s** the column says "Comparing…" with the number of items so far,
  and has a **Stop** button. When a drive brings nothing new for 3 s, it says
  "Waiting for Backup".
- **Stop** shows what was read until then; the rest is "Unknown". A drive that
  doesn't answer at all is given up after half a second.
- **Stop while NotFinder looks inside** keeps the lists and every result so far;
  the other folders stay "Not checked". The column then says "Stopped" and has a
  **Continue** button, which goes on where it ended. A folder that was about to be
  read once more becomes "Not checked", too: its old result may be wrong by now.
- **Try Again**, above the arrow next to "10 not compared", reads what is
  missing, also in subfolders. Until then changes from outside don't start reading again; what the
  user does in the folder does (New Folder, copying, Refresh, …), or it wouldn't
  show up.
- **A folder that can't be read** isn't empty: its rows say "Couldn't be read",
  the items are "Unknown", and a toast has the reason and "10 items couldn't be
  compared. That doesn't mean that they are missing."
- Single items that can't be read are "Unknown"; the others are compared.

### Details & edge cases
- A folder that disappears while it is being read counts as an error, even if
  something else is in its place by then, such as the empty folder a drive was
  mounted on.
- Folders have the limit of a listing, 500,000 items. A larger one isn't read to
  its end: what is left is "Unknown".
- An item that is listed but then can't be found was deleted in between, unless
  the folder still lists it. Then it is "Unknown", not missing: some network
  drives do that to names with accents.
- When the comparison ends or waits without having read all of a folder, the
  list reads it again by itself: it must not look complete, or empty.
- Up to 5,000 items are arranged at once, more in the background. The more there
  are, the longer the steps between two updates while NotFinder looks inside.

---

## While it goes on [core]

What happens when something changes in between:

| What | Then |
|---|---|
| A file changes, in NotFinder or another app | The folder it is in is read again, at any depth, and only on that side (spec 17). Selection and position stay. |
| A file changes on a shared drive, from another computer | macOS doesn't report that for folders inside. Refresh finds it. |
| Something is copied while NotFinder looks inside | It looks at what changed first, and then goes on. |
| Refresh (⌘R), on either side | Both folders are read again with everything in them, by contents also the files. The results so far stay until then. |
| A drive goes away | macOS doesn't report that for a folder, so it is checked every 1.5 s. The items become "Unknown", with the toast and Try Again. When the drive is back, the folder is read again by itself. |
| One side goes elsewhere: another folder, another tab in front | The comparison waits. Both lists are ordinary ones. Going back compares again, with the item that had the focus. The results from before are shown at once, while everything is read again. |
| Both sides go elsewhere | It is over. |
| One of the two tabs is closed or moved to the other pane | It is over. So is it when the split closes. |
| The sorting changes, on either side | Both lists and the results follow. A row sorts by the master's item, a row without one by the copy's. |
| Another view is chosen (Icons, Columns, Gallery) | It is over, and that view is shown. Choosing List changes nothing. |
| A filter is typed, on either side | It concerns both lists, or the rows wouldn't match. A row stays if one of its two items matches; with two filters it must pass both. `content:` and `width:` look into the files of both folders. Totals and the button follow. |
| "Show hidden files", "Folders first", text size, row colours | As always, for both lists. |
| "Group by kind" | No groups while comparing. |
| **Swap Sides** | The two tabs change places, so the master is still on the left. Selection, filter and sorting stay. |
| The window is closed or the app restarted | The split is there again, the comparison isn't. |

The tab's own view, sorting and columns aren't changed by a comparison and are
back when it ends or waits. It isn't saved as a folder's own view (spec 40 F41)
either.

---

## Later

Not planned yet: servers (SFTP) and phones, and finding a file that was moved to
another folder. No switch is shown for any of this before it works.

---

## Code

- `nf_core::compare`: the rules, without a UI (reading a folder, matching names,
  results, what to copy, where it belongs). `walk.rs` looks into the folders on
  both sides, `inside.rs` keeps what was found and lays out the rows.
  `contents.rs` reads the files and keeps their SHA-256; `file_hash.rs` is shared
  with the search for duplicates.
- `nf_core::watch::TreeWatch`: changes at any depth.
- `crates/notfinder/src/compare/`: the comparison of a window and what is drawn
  for it; its `mod.rs` lists the files.
- `listing/compared.rs`: a list that is one side of a comparison.
- `workspace/compare.rs`: starting, waiting, ending, Swap Sides, and the
  commands.

By hand, because macOS and drives can't be simulated in a test: ejecting a disk
image while it is compared and attaching it again, a folder without permission
(also a subfolder), stopping with 300,000 files, stopping and going on while it
looks inside, and copying to a drive whose Trash can't be used.
