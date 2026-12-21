---
title: How to see folder sizes on a Mac
description: Finder shows “--” where a folder’s size should be. Four ways to get the number anyway, why macOS doesn’t simply know it, and what Explorer does.
date: 2027-01-26
related: what-is-taking-up-space-on-my-mac, cut-and-paste-on-a-mac
---

Open any folder in Finder's List view and look at the Size column: every file has a size, and every folder has two dashes. That's not a bug. It's a decision, and once you know why it was made, the workarounds make more sense.

## Why the size isn't just there

macOS doesn't keep a running total for folders. APFS, the Mac's file system, knows how big each file is, but a folder is just a list of names. To know how big a folder is, something has to walk through everything inside it and add it up, every subfolder included. For your Downloads folder that's quick. For a folder with half a million files, it isn't, so Finder doesn't do it unless you ask.

In fairness, Windows Explorer doesn't do it either. Its Size column is empty for folders too; you only get the number from Properties.

That's how 300 GB of drone footage hid on my own Mac. It wasn't lost in some cache: it sat in a sensibly named folder in my home folder, sorted and all. I had simply forgotten about it, and a column of dashes doesn't remind you of anything. I only noticed when I [looked at the disk as a map](/blog/what-is-taking-up-space-on-my-mac/).

## 1. Turn on "Calculate all sizes"

1. Open the folder in List view.
2. Choose View › Show View Options ([[⌘J]]).
3. Tick **Calculate all sizes**.

The option only exists in List view, and it applies to the folder you're in. To get it everywhere, click **Use as Defaults** at the bottom of the same window; every folder you open in List view then shows sizes. Finder works them out in the background, so in big folders the numbers trickle in.

## 2. Get Info for a single folder

Select the folder and press [[⌘I]]. The Info window shows the size and the number of items. For a large folder the number takes a moment to appear.

## 3. The Inspector for several folders in a row

Press [[⌥⌘I]] instead. That opens the Inspector, a single Info window that follows your selection: click one folder after another and it shows each one's size, without opening a new window every time.

## 4. Terminal

```sh
du -sh ~/Downloads
```

prints the size of one folder, and

```sh
du -hd 1 . | sort -h
```

lists the size of every folder inside the current one, sorted, the biggest at the bottom. I explain these in more detail in the post about [what's taking up space on a Mac](/blog/what-is-taking-up-space-on-my-mac/).

## What NotFinder does

In NotFinder, folder sizes are simply on. The Size column in List view shows them for every folder, worked out in the background while you look at the files, and cached, so going back to a folder doesn't start over. When something inside changes, the size updates. With nothing selected, the status bar shows the total for the folder you're in ("12 items, 3.4 GB"), and at the top of a drive it shows the free space instead.

Two honest limits. A folder with more than 400,000 items inside it keeps its dashes, because walking it would take too long to be useful. And the column adds up file sizes the way Finder does, while Disk Usage counts what is actually on the disk, so for an iCloud folder that isn't downloaded the two numbers can be far apart.

When the question isn't "how big is this folder" but "where did all my space go", a column of numbers is the wrong tool. That's what [Disk Usage](/blog/what-is-taking-up-space-on-my-mac/) is for.
