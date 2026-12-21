---
title: What’s taking up space on my Mac? Finding out without a cleaner app
description: Storage settings, Finder’s folder sizes and du in Terminal each answer part of the question. How they work, and the 450 GB I found on my own Mac.
date: 2026-12-12
related: why-im-building-a-finder-replacement, folder-sizes-on-mac
---

The first time I pointed NotFinder's new Disk Usage view at my own home folder, three rectangles filled most of the screen:

- about **300 GB of raw video** from a drone flight,
- **50 GB** in CapCut,
- and close to **100 GB of old Docker images**.

That's roughly 450 GB I didn't need on the internal SSD. It taught me, once again, that I don't actually need a terabyte. I need to look more often.

If your Mac says the disk is almost full, here's what macOS gives you to find the culprit, from the friendly overview to Terminal, and then the view I built because none of them showed me the whole picture.

## Storage settings: the overview

On macOS 13 Ventura and later, open the Apple menu › **System Settings › General › Storage**. On macOS 12 it's Apple menu › **About This Mac › Storage › Manage**.

You get a colored bar by category (Applications, Documents, Photos, Developer and so on), a few recommendations, and an ⓘ button next to each category that lists what's in it. Documents, for example, shows your largest files.

It answers "what kind of stuff", not "where". And there's always the big gray block called **System Data**. Apple describes it as files that don't fit any of the other categories; older versions of the help page name logs, caches, virtual machine files, temporary files, fonts and app support files. You can't open it or manage it from there, which is exactly when people start downloading cleaner apps.

## Finder: folder sizes, one folder at a time

Finder doesn't show folder sizes by default: the Size column says "--" for every folder. To change that:

1. Open a folder in List view.
2. Choose View › Show View Options ([[⌘J]]).
3. Tick **Calculate all sizes**.

The setting applies to that one folder. Click **Use as Defaults** in the same window to apply it to every folder you open in List view.

Finder then walks each folder to add up its contents, so big folders take a while. And you still have to hunt: sort by size, open the biggest folder, sort again, open the next one. It works, but it's slow detective work. For a single folder, Get Info ([[⌘I]]) shows its size too.

## Terminal: du

If you don't mind Terminal, `du` (disk usage) gives the most honest numbers, because it counts the space files actually take on disk:

```sh
du -hd 1 ~ 2>/dev/null | sort -h
```

That lists every folder directly inside your home folder, hidden ones included, sorted by size with the biggest at the bottom (the very last line is the total). `-h` prints sizes like 12G instead of block counts, `-d 1` stops one level down, and `2>/dev/null` hides the "Operation not permitted" lines for folders macOS keeps private. Then you run it again inside the biggest folder, and again.

It's accurate and it's free. It's also a lot of typing when the culprit sits five levels down.

## Seeing it all at once

What I wanted was all of that in one picture, so I built it into NotFinder this week. Click **Disk Usage** at the top of Favorites, and NotFinder scans your home folder (or the whole drive) and draws it as a map: the bigger the rectangle, the more space it takes.

![NotFinder's Disk Usage view: a home folder drawn as nested rectangles sized by how much space Movies, Pictures, Library, Developer and Downloads take, colored by kind, above a list of the largest files](/img/screenshot-disk-usage.png "Disk Usage: the map on top, the largest files underneath.")

- **Colors tell kinds apart**: videos, photos, disk images and developer clutter. My drone footage was one big block of video color, which made it hard to miss.
- **Double-click** a folder to zoom in. Back, the breadcrumb or <kbd>⌘[</kbd> take you out again.
- Under the map you get the **largest files** anywhere inside the folder you're looking at, with where they are and when you last opened them.
- Select something and press [[⌘⌫]]: it goes to the Trash and the map shrinks right away. [[⌘Z]] brings it back.
- Right-click any folder or drive and choose **Show Disk Usage** to start there.

Like `du`, it counts what's allocated on disk, so files in iCloud that aren't downloaded count as zero, and a sparse file like Docker's disk image shows the space it really uses, not the maximum it could grow to. Nothing is indexed in the background: the scan runs when you ask and the result stays in memory. On my M2 Max, a folder with about 170,000 files takes 0.2 seconds, where `du` needs about a second.

## The usual suspects

What filled my disk is pretty typical, so here's what to do about each.

**Raw video.** Footage from drones, action cams and phones adds up fast, and most of it is never looked at again once the edit is done. Keep the finished video and move the raw files to an external drive, if you think you might need them again.

**Video editors.** CapCut, like most editors, keeps projects, caches and copies of imported media. Look in the app's own settings for a way to clear its cache before you delete folders by hand, so the app doesn't lose track of a project you still want.

**Docker.** Docker Desktop keeps all images and containers inside a single disk image at `~/Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw`, so in Finder it looks like one mysterious huge file. Don't delete it in Finder. Instead:

```sh
docker system df         # what takes the space
docker system prune -a   # remove every image no container uses
```

`prune -a` keeps your volumes unless you add `--volumes`. According to Docker, it can take a few minutes until macOS gets the space back.

In my case it was three things, and none of them was System Data.
