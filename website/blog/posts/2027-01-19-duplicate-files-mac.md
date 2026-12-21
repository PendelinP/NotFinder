---
title: Finding duplicate files on a Mac without deleting the wrong copy
description: macOS finds duplicate photos and songs, but not duplicate files. How to find the rest, and the APFS trap that makes some duplicates free no space at all.
date: 2027-01-19
related: what-is-taking-up-space-on-my-mac, folder-sizes-on-mac
---

Duplicates pile up without anyone deciding to keep them: the same PDF downloaded three times, a photo export that ran twice, a "Backup" folder copied into another backup folder. Finding them sounds easy. Deleting them safely is where it gets interesting.

On my Mac, two places produce the most. The first one every developer knows: `node_modules`. npm puts a full copy of every package into every project, so ten projects with the same libraries hold ten copies. I've moved most of my projects to pnpm, which keeps one copy in a shared store and links it into each project. The second is music. I produce music in my spare time, and I keep finding samples I've stored twice.

## What macOS can already do

macOS has no duplicate finder for files in general, but two apps handle their own:

- **Photos** has a Duplicates collection since macOS Ventura. In current versions it's under Utilities in the sidebar. You can merge the copies, and the extras go to Recently Deleted for 30 days.
- **Music** has File › Library › **Show Duplicate Items**. Hold Option to get "Show Exact Duplicate Items", which only lists songs that match in name, artist and album.

For everything else, Downloads, Documents, project folders, old backups, you need a tool.

## The trap: duplicates that take no space

Here's the part that's easy to miss. On APFS, the Mac's file system since 2017, copying a file on the same disk usually doesn't copy the data. Finder makes a clone: a second file that shares the first one's data blocks. Apple's own documentation says a clone [occupies no additional space](https://developer.apple.com/documentation/foundation/about-apple-file-system) on disk.

So if you press [[⌘D]] on a 4 GB video, you have two 4 GB files and the free space barely changed. A duplicate finder sees two identical files and tells you that deleting one frees 4 GB. It frees nothing. Only when both are gone does the space come back.

Hard links are similar: two names for one file. Deleting one name frees nothing. And remember pnpm? On a Mac, [it clones](https://pnpm.io/settings/node-modules#packageimportmethod) packages from its store into your projects by default, so a pnpm project's `node_modules` looks full of duplicates and costs almost nothing.

None of that makes duplicates harmless. Clones drift apart the moment you edit one, and two copies of a file still mean two places to look. But if your goal is free space, a big "could be freed" number can be less than it seems.

## Finding duplicates with NotFinder

Right-click a folder and choose **Find Duplicates**, or use Go › Duplicates for your home folder. NotFinder compares the files byte for byte: first by size, then by a checksum of the whole file. Names and dates don't matter, so `photo.jpg` and `photo (1).jpg` are found as the same file if their contents match.

The results come as sets, the ones that free the most space at the top, with where each copy lives and when it was last changed. Then:

- **Select Duplicates** keeps one copy of every set and selects the rest. You choose which one stays: the oldest, the newest, or the one with the shortest path (`photo.jpg` rather than `Backup/photo copy.jpg`).
- **Keep This One** in a copy's context menu keeps exactly the copy you picked.
- [[⌘⌫]] moves the selection to the Trash, and [[⌘Z]] brings it back.

A few safety rails I care about: apps, libraries, your `Library` folder and developer folders (`node_modules`, `.git`, build output) are never compared unless you search them directly, because cleaning those up is the package manager's job, and if a selection would send every copy of something to the Trash, NotFinder asks first, even when you've turned off the confirmation for the Trash. Hard-linked files count once.

**The honest limit:** NotFinder can't tell APFS clones apart from real copies yet. They show up as duplicates, and trashing one frees less than the header says. It's a known gap. Until it's fixed, check the free space afterwards instead of trusting the estimate.

## A routine that works

1. Run [Disk Usage](/blog/what-is-taking-up-space-on-my-mac/) first. Duplicates rarely explain a full disk; one forgotten folder of raw video usually does.
2. Search for duplicates in the folders where they collect: Downloads, Desktop, exports, old backups.
3. Keep the oldest copy (usually the original) or the one with the shortest path, and look at the biggest sets before you trash anything.
4. Empty the Trash only after a day or two of not missing anything.
