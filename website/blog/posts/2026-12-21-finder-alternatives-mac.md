---
title: Finder alternatives in 2026, compared by someone who makes one
description: Nine Mac file managers, what they cost in December 2026, and the catch with each. I make one of them, so I also say where the others are better.
date: 2026-12-21
related: why-im-building-a-finder-replacement, cut-and-paste-on-a-mac
---

I make NotFinder, one of the apps below, so read my picks with that in mind. NotFinder also started from Shuffle's code, and I've contributed to Shuffle myself. I've tried to be fair anyway: every app gets what it's good at and what the catch is, prices come from the vendors' own pages as of December 21, 2026, and where another app does something better than mine, I say so.

I haven't lived with every one of these for months. Where I mention a weakness I haven't run into myself, I link to the review or thread it comes from.

## Do you need one at all?

Whatever you install, Finder stays. It draws the desktop, "Show in Finder" in other apps still opens it, and macOS has no supported way to make another app the default file manager. Finder also does a few things well: Quick Look, tags, iCloud Drive and AirDrop are all built in.

If you open a file manager a few times a week, learn [[⌥⌘V]] (the Mac's way to [move a file without cut and paste](/blog/cut-and-paste-on-a-mac/)), try column view, and keep your money.

If you're in it all day, or you just came from Windows, read on.

## What to look at

- **The price model.** A one-time purchase, a subscription, or a license that includes updates for a year or two.
- **Whether it's still maintained.** Two apps on this list haven't had a release in over a year or have been declared finished.
- **Your macOS version.** Requirements range from macOS 10.13 to macOS 14.6.
- **Your habits.** Two panes side by side (if you grew up on Norton or Total Commander), a folder tree (if you're coming from Explorer), or something close to Finder.
- **Remote connections.** If you need S3, WebDAV or Google Drive inside the file manager, the list gets short.

## The field at a glance

| App | Price (December 2026) | Open source | Two panes | Needs macOS | Latest release |
| --- | --- | --- | --- | --- | --- |
| Finder | Built in | No | No | n/a | With macOS |
| Commander One | Free; PRO $29.99 once | No | Yes | 10.13 | Sep 2026 |
| Double Commander | Free | GPL-2.0 | Yes | 11 | Dec 2026 |
| ForkLift 4 | $19.95 with 1 year of updates | No | Yes | 14.6 | Dec 2026 |
| Marta | Free during beta | No | Yes | 11 | Jul 2024 |
| Nimble Commander | Free | GPL-3.0 | Yes | 12 | Nov 2026, the last one |
| NotFinder | Free | MIT | Yes (split panes) | 12 | Dec 2026 |
| Path Finder | $29.95/year, or $32.95 with 1 year of updates | No | Yes | 13 | Oct 2026 |
| QSpace Pro | $13.99 once (on sale) | No | Yes, up to 12 layouts | 10.15 | Dec 2026 |
| Shuffle | Free | MIT | Yes (split panes) | 12 | Dec 2026 |

## Commander One

A classic two-pane commander from Electronic Team (formerly Eltima). The free version is genuinely usable: two panes, unlimited tabs, a queue for file operations, a file viewer and search with regular expressions. [PRO](https://commander-one.com/pricing/) costs $29.99 once for one Mac and adds FTP, SFTP, WebDAV, S3 and cloud drives, mounts iPhones and Android phones, and brings a terminal and themes. It runs on macOS 10.13 or later, the widest range here, and it's on the Mac App Store and Setapp too.

**The catch:** the App Store version [can't do everything](https://mac.eltima.com/mas-vs-site-version-differences/) the direct download can, because of the sandbox. The latest release, 3.18, is from September 2026, and recent [Setapp reviews](https://setapp.com/apps/commander-one/customer-reviews) mention SMB problems and crashes.

## Double Commander

Free, open source, and the closest thing to Total Commander on a Mac: two panes, tabs, a proper tree view panel, and function-key shortcuts that Total Commander users will recognize. [Version 1.2](https://github.com/doublecmd/doublecmd/wiki/Changes-in-version-1.2.0) added iCloud and cloud drives, Finder tags and APFS cloning. It's actively developed; 1.2.12 came out on December 12, 2026.

**The catch:** it's built with Free Pascal and Lazarus for Windows, Linux and the Mac at once, and it looks like it. If you want an app that feels made for macOS, this isn't it. One Hacker News user found it ["a bit unstable"](https://news.ycombinator.com/item?id=41205119) on network operations.

## ForkLift 4

Probably the best-known Finder replacement, from BinaryNights. Two panes, tabs, and the widest set of remote connections on this list: SFTP, FTP, WebDAV, Amazon S3, Google Drive, Dropbox and SMB. Add one-way or two-way folder sync, batch renaming and an app deleter. It's a native Swift app with roughly monthly updates; [4.7.9](https://binarynights.com/versionhistory) came out on December 16, 2026.

You buy a [license with a period of updates](https://binarynights.com/store): $19.95 for one Mac with a year of updates, $34.95 with two. After that you keep using the last version you got. The trial has no limits apart from a reminder to buy.

**The catch:** it needs macOS 14.6 or later, the highest requirement here. In November 2026 some users [reported slowdowns on network shares](https://blog.binarynights.com/2026/11/18/forklift-4-7-8-is-available-a-smarter-app-deleter/), and the developer acknowledged a memory leak in list view.

## Marta

Keyboard-first, two panes, plugins in Lua, archives that open like folders, and a built-in terminal. It's native Swift, free while it's in beta and closed source, with a paid license planned after the beta.

**The catch:** the [last release](https://marta.sh/changelog/), 0.8.2, is from July 2024. The developer is still around and [showed screenshots of a big rework](https://github.com/marta-file-manager/marta-issues/issues/1161) in November 2026, but nothing has shipped in two and a half years.

## Nimble Commander

Fast, free and open source (GPL-3.0 since 2024), with a classic commander keyboard workflow, a viewer that copes with multi-gigabyte files, and a terminal. It's native and written mostly in C++.

**The catch:** on November 1, 2026, its author [announced that version 1.9.0 is the last one](https://github.com/mikekazakov/nimble-commander/discussions/756). There are community forks, but the original is finished.

## NotFinder

Mine. Free, MIT-licensed, written in Rust on GPUI and drawn on the GPU, like Shuffle, which it started from. It's built for people coming from Windows: a Windows Explorer keymap, a folder tree, real cut and paste, a Devices section with every drive, and Android phones over USB without extra software. On top of that come split panes, tabs, a fuzzy command palette, [Disk Usage](/blog/what-is-taking-up-space-on-my-mac/) (a map of what fills your disk), Find Duplicates, SFTP servers in tabs, a terminal bar and 30 themes. It needs macOS 12.

**The catch:** it's two weeks old. Android phones and SFTP servers have seen little real hardware so far, there's no FTP, WebDAV, S3 or folder sync, and it's mostly one developer plus a few generous contributors. New versions come out several times a week, which is great for fixes and less great if you like things to stay put.

## Path Finder

The veteran: Path Finder turned 25 in 2026. Two panes, tabs, and a set of modules you can dock (Terminal, Info, Preview, Processes), plus Drop Stack for collecting files, a size browser, batch renaming and folder sync. Version 26 added folder compare and a duplicate finder.

[It costs](https://cocoatech.io/pricing/) $29.95 a year or $2.95 a month as a subscription, or $32.95 for a license with a year of updates (more for two or five years). The trial lasts 30 days with every feature, and it needs macOS 13.

**The catch:** in 2022 Cocoatech [switched to a subscription](https://mjtsai.com/blog/2022/02/23/path-finder-subscriptions/) and dropped version numbers, which many long-time users didn't forgive. Licenses came back with version 26 in 2026. Recent [Setapp reviews](https://setapp.com/apps/path-finder/customer-reviews) complain about hangs and crashes.

## QSpace Pro

A native multi-pane manager with up to 12 layouts, tabs in every pane, a stash shelf, and more than 20 kinds of server and cloud connection. It runs on macOS 10.15 or later and is updated often; [7.1.2](https://qspace.awehunt.com/en-us/changelog.html) came out on December 7, 2026.

It's a [one-time purchase](https://qspace.awehunt.com/en-us/pricing.html): $13.99 from the developer with a 30-day trial (on sale at the time of writing; the regular price is $29.99), or $12.99 on the Mac App Store without a trial.

**The catch:** features are spread across editions and paid extensions. Stash Shelf, Batch Rename and Server Connections are sold separately, and the App Store version [lags behind and lacks some Pro features](https://qspace.awehunt.com/en-us/faq/differences-between-mas-and-pro.html).

## Shuffle

Jaime Guzman's open source file manager, MIT-licensed, written in Rust on GPUI, and the code NotFinder started from. Split panes, tabs, a fuzzy command palette, undoable file operations, a rich preview pane, themes and SFTP, and since version 0.5.6 an optional folder tree (my pull request). It moves fast: 23 releases since July 2026, the latest, [0.5.8](https://github.com/WizenPainter/shuffle/releases/tag/v0.5.8), on December 15.

**The catch:** like NotFinder, it's young; its README calls it "early but usable". There's no S3, WebDAV or folder sync, which Shuffle's own comparison says too.

## Others worth a look

- **[Folders File Manager](https://apps.apple.com/us/app/id1593644229)** is free on the Mac App Store and built around a Windows-style folder tree. If a tree is all you're missing, start here.
- **[Strata Files](https://github.com/cristipufu/strata-files)** is new in 2026: open source (MIT), native, two panes, and a sidebar that can switch to a folder tree. It needs macOS 26 and Apple silicon.
- **[yazi](https://github.com/sxyazi/yazi)** is for people who live in the terminal: a fast file manager that runs in it, written in Rust.

## Which one I'd pick

- **You need remote connections and sync in one app**, on macOS 14.6 or later: ForkLift.
- **You grew up on Total Commander:** Double Commander.
- **You want a free two-pane commander on an older Mac:** Commander One.
- **You want lots of panes and a one-time price:** QSpace Pro.
- **You just want a folder tree next to Finder:** Folders File Manager.
- **You came from Windows and want Explorer's habits, free and open source:** NotFinder, obviously. If you like the idea but not my choices, try Shuffle.
- **You open a file manager twice a week:** stay with Finder.
