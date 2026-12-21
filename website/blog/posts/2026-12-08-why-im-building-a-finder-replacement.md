---
title: Why I’m building a Finder replacement after 20 years on Windows
description: Six years on a MacBook Pro and I never got along with Finder: no folder tree, no cut and paste. So I’m building the file manager I missed, free and open source.
date: 2026-12-08
related: cut-and-paste-on-a-mac, finder-alternatives-mac
---

I've been writing software for more than 20 years, almost all of it on Windows. These days I work as a software architect. Six years ago I bought my first MacBook Pro, mostly for the hardware: Apple Silicon had just arrived, and the performance was hard to argue with. I'm on an M2 Max now, and I spend more of my working day on the Mac every year.

Finder is a different story. I've never liked it, and six years of using it daily haven't changed my mind.

## The two things I missed most

The first is the folder tree. In Windows Explorer, the navigation pane shows your drives and folders as a tree, with the folder you're in highlighted. You always see where you are, and every other folder is a click or two away. Finder's sidebar is a list of favorites. Column view comes closest, but it only ever shows one path, and the moment you jump somewhere else, the context is gone.

The second is cut and paste. On Windows you select files, press Ctrl+X, go to the other folder and press Ctrl+V. Finder has no Cut for files at all. It can move them from the keyboard, with [[⌘C]] and then [[⌥⌘V]] at the destination, but that's a different habit, and after two decades of Ctrl+X my fingers weren't interested.

Neither sounds like much. But a file manager is the tool I open more often than almost any other, and an annoyance you run into all day stops being small.

## Why not just buy one?

There are file managers for the Mac that fix some of this. ForkLift, Path Finder, Commander One and QSpace have been around for years, and several of them are good. Most of them cost money, either once or every year.

That bothered me, maybe more than it should have. I'm a software architect. I know what it takes to build and maintain software, and I'm honestly not sure it's good for our industry that people expect everything to be free. But for something as basic as a file manager, paying simply isn't necessary anymore.

## Starting from Shuffle

The first code I wrote for this wasn't NotFinder at all. It was a folder tree for [Shuffle](https://github.com/WizenPainter/shuffle), an open source file manager by Jaime Guzman. Shuffle is written in Rust on [GPUI](https://www.gpui.rs/), the UI framework behind the Zed editor, and draws everything on the GPU with Metal. It's fast in a way Finder isn't.

On December 2 I sent Jaime two pull requests: an Explorer-style folder tree for the sidebar, and a sidebar you can resize by dragging its edge.

But my list was much longer than two pull requests: a Windows Explorer keymap, cut and paste, Android phones over USB, a Devices section like "This PC", and a dozen smaller Explorer habits. And I had a feeling that some of these wishes weren't things most of Shuffle's users would ask for. My colleagues at softaware and I have become rather demanding when it comes to file managers.

So I wanted to be independent: free to build what we need, and in charge of my own release cycle, shipping as often as I like. I started NotFinder from Shuffle's code. Shuffle is MIT-licensed, which allows exactly that.

Several features on my list had already begun as pull requests to Shuffle by [marcelkb](https://github.com/marcelkb), and he has sent NotFinder its first pull requests too. The README credits both of them, and it will stay that way.

## What's in 0.1.0

The first release is out today. For people coming from Windows:

- An optional **folder tree** in the sidebar, with a This Mac section that reveals the folder you're in.
- **Cut and paste** that moves files, and a **Windows Explorer keymap**: Return opens, [[F2]] renames, Delete moves to the Trash, Backspace goes back, [[F5]] refreshes. One switch in Settings.
- A **Devices** section with the system disk and every USB stick and external drive, each with an eject button.
- **Android phones over USB** under Devices: browse, copy both ways, rename, delete, with nothing extra to install.

And for everyone: tabs and split panes, folder sizes in List view, a command palette ([[⌘P]]) that fuzzy-searches your home folder, undo for every file operation, SFTP servers in tabs, and 30 themes. It's native, with no Electron and no web view, and lists of 100,000 files scroll as smoothly as 10.

## What it isn't yet

It's young, and I'd rather say so up front. Android phones and SFTP servers have barely seen real hardware, and some things will break. When they do, I want to hear about it.

## Ideas welcome

I'd like NotFinder to be built together with the people who use it. Every idea gets an answer, and thumbs-up reactions on GitHub issues decide what comes next. If there's something you miss from Explorer, or something Finder never did for you, [open an issue](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml). "In Explorer I could just…" is a perfectly good first line.
