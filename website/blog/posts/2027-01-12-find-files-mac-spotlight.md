---
title: Spotlight can’t find your file? Searching a Mac when the index fails
description: Where Spotlight doesn’t look, how to rebuild its index, and how to search a folder without it: Finder, Terminal, and NotFinder’s search operators.
date: 2027-01-12
related: folder-sizes-on-mac, what-is-taking-up-space-on-my-mac
---

Most of my searches are unglamorous: a quote I sent a customer, last month's invoice, a source file whose name I only half remember. Spotlight often finds them. But it shows a handful of hits, mixed with mails, websites and contacts, and when there are twenty candidates I want to see all of them at once, with their folders and dates, and sort them.

Spotlight is an index: macOS reads your files in the background and remembers what's in them, so a search doesn't have to look through the disk. That makes it fast, and it means Spotlight can only find what made it into the index. Most of the time when it "can't find" something, the file was never indexed.

## Where Spotlight doesn't look

- **Folders on the Search Privacy list.** System Settings › Spotlight › Search Privacy. Anything listed there is skipped, and it's easy to forget you added something years ago.
- **Hidden folders.** Folders whose names start with a dot (`.config`, `.ssh`) and folders whose names end in `.noindex` aren't indexed.
- **Library folders.** Since macOS Sequoia, Spotlight [leaves results from Library folders out](https://eclecticlight.co/2024/11/29/using-and-troubleshooting-spotlight-in-sequoia-summary/), except /Library/Application Support.
- **Network shares.** SMB shares from a NAS are usually not searchable through Spotlight.
- **iCloud files that aren't downloaded.** If "Optimize Mac Storage" removed the local copy, the contents can't be searched until you download the file again.
- **Inside archives.** A file inside a .zip or .dmg only turns up once you open the archive.

## When the index itself is broken

If Spotlight misses files it should find, rebuild the index. Apple's [documented way](https://support.apple.com/en-us/102321) is a little odd but works: add your disk to the Search Privacy list, wait a few seconds, remove it again and click Done. macOS then indexes the disk from scratch, which takes a while.

In Terminal, the same thing is:

```sh
sudo mdutil -E /
```

## Searching without the index

**Finder.** Press [[⌘F]] in a Finder window and click the current folder's name instead of "This Mac" to search only there. Finder's search still asks Spotlight, though, so it has the same blind spots. For system files, click the + button, choose "Other…" as the criterion, and add "System files" set to "are included".

**Terminal.** `find` doesn't use the index at all. It walks the folders and checks every name:

```sh
find ~/Projects -iname "*invoice*"
```

It finds hidden files and everything Spotlight skips. It's also slow on big folders and has a syntax only a mother could love.

## How I search in NotFinder

In NotFinder I wanted search to work the way my head does: start typing, narrow it down, and leave out the noise. There are three ways in.

**The command palette** ([[⌘P]]) searches your home folder by name as you type, with typo tolerance: "dcouments" still finds Documents. The part I use most comes next: [[⇧↩]] opens every hit in a results tab of its own, with sortable columns, including the folder each file was found in. That's the overview I was missing when I went looking for quotes, invoices and source files: all candidates in one list, sorted by date or folder, instead of the top few.

**The filter** narrows the folder you're in. Press [[/]] or just start typing. On its own it matches names; add operators to get specific:

| You type | It finds |
| --- | --- |
| `kind:image` | images only (also `video`, `audio`, `pdf`, `document`, `archive`, `code`, `folder`, `app`) |
| `ext:pdf ext:docx` | PDFs or Word files |
| `size:>500mb` | files of at least 500 MB |
| `date:7d` | files modified in the last 7 days |
| `name:IMG_????.jpg` | names that match the pattern |
| `in:Projects` | anything inside a folder called Projects |
| `!in:node_modules` | everything except what's in node_modules |
| `content:invoice` | files that contain the word (through Spotlight) |

The operators combine, so `kind:pdf date:30d !in:Archive` means PDFs from the last 30 days that aren't in an Archive folder. In the palette, the same operators search your whole home folder.

**Find Files** ([[⌥⌘F]]) is a search form in its own tab, for the searches Spotlight can't do. It doesn't rely on Spotlight's index: it walks the folder you choose, as deep as you tell it to. You can look for name patterns (`*.log;*.tmp`), text inside files, dates, sizes, and even photo dimensions or video length, and leave out folders like `node_modules` entirely.

Credit where it's due: the operators `in:`, `name:` and the exclusions, and the whole Find Files form, are pull requests by [marcelkb](https://github.com/marcelkb). That's what I hoped for when I made NotFinder open source.

One honest limit: `content:` asks Spotlight, so it only finds text in files Spotlight has indexed. For text in a folder Spotlight skips, use Find Files.
