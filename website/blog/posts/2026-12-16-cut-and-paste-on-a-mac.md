---
title: Cut and paste on a Mac: what Windows switchers need to know
description: Finder can’t cut files, but it can move them. How ⌥⌘V works, why a drag sometimes copies instead, and how to get ⌘X back.
date: 2026-12-16
related: why-im-building-a-finder-replacement, finder-alternatives-mac
---

After years on Windows, Ctrl+X isn't a shortcut for me, it's a reflex. So on my first MacBook Pro I selected a folder, pressed [[⌘X]], went to where it belonged and pressed [[⌘V]]. Nothing happened. No error, no folder, and nothing in the Edit menu that looked like it would help.

Finder isn't broken. It doesn't cut files, it never has, and Apple doesn't seem to think anything is missing. You can move files from the keyboard. Finder just wants you to decide at the other end.

## Copy first, decide at the destination

Select the file and press [[⌘C]], same as on Windows. Then, in the folder where it should go, press [[⌥⌘V]] instead of [[⌘V]]. The file moves.

You can see what's going on in the menu bar. Open the Edit menu in the destination folder and hold the Option key: "Paste Item" turns into "Move Item Here". It has been there since OS X Lion came out in 2011.

The real difference is when you commit. On Windows, Ctrl+X says this file is leaving, and Explorer fades its icon until you paste. On a Mac, [[⌘C]] commits to nothing. You decide at the destination whether you wanted a copy or a move, and until then the file sits where it was and looks exactly the same.

That's a reasonable design. It also makes it easy to forget the Option key and end up with two copies of a 4 GB video.

## Why dragging sometimes copies

Dragging trips people up more than the shortcut does, and here Windows actually behaves the same way. Drop a file into another folder on the same disk and it moves. Drop it on a USB stick or an external drive and it's copied, and the original stays behind.

You can override that while you drag:

- Hold [[⌘]] to move, even to another disk.
- Hold [[⌥]] to copy, even on the same disk. A green plus appears next to the pointer.

Keep the key down until you've let go of the mouse button. They're the Mac's versions of Shift and Ctrl in Explorer.

## When the name is already taken

If the destination already has an item with that name, Finder asks whether to keep both, replace the one that's there, or stop. When you're moving a whole batch, tick "Apply to All" before you answer, or you'll get the same question for every file.

## Getting ⌘X back

If you move a file once a week, [[⌥⌘V]] is fine and you don't need to install anything. Six years on a Mac haven't changed how I think about moving files, though: cut here, paste there. It was one of the two things that made me [start building my own file manager](/blog/why-im-building-a-finder-replacement/).

So in NotFinder, cut and paste work the way Windows taught me:

- [[⌘X]] and [[⌘V]] work on files. After [[⌘X]] the status bar says "✂ 3 items to move", so you can see that a cut is waiting.
- Copy something else before you paste and the paste becomes an ordinary copy. Nothing moves by accident.
- [[⌥⌘V]] works too, in case your fingers have already learned the Mac way.
- When a name is taken you choose Replace, Keep Both or Skip. Replace puts the old file in the Trash, so [[⌘Z]] brings it back.
- Dragging follows Finder's rules: same disk moves, another disk copies, [[⌘]] and [[⌥]] override.

Coming from Windows? Turn on the Windows Explorer keymap in Settings while you're at it. Then Return opens files, [[F2]] renames, [[Delete]] (fn + delete on a MacBook) moves to the Trash and Backspace goes back.

## Cheat sheet

| | Windows | Finder | NotFinder |
| --- | --- | --- | --- |
| Move | Ctrl+X, Ctrl+V | [[⌘C]], [[⌥⌘V]] | [[⌘X]], [[⌘V]] |
| Copy | Ctrl+C, Ctrl+V | [[⌘C]], [[⌘V]] | [[⌘C]], [[⌘V]] |
| Drag: always move | Shift | [[⌘]] | [[⌘]] |
| Drag: always copy | Ctrl | [[⌥]] | [[⌥]] |
| Undo | Ctrl+Z | [[⌘Z]] | [[⌘Z]] |

Something else still works differently from what your fingers expect? [Tell me on GitHub](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml). Most of NotFinder's Windows habits started as exactly that kind of complaint, usually my own.
