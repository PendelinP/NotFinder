---
title: Finder column width: how to stop cut-off file names
description: Finder’s Column view shortens long names until they all look alike. How to fit the columns with a double-click, and how to make macOS do it for you.
date: 2027-02-09
related: mac-finder-tags, folder-sizes-on-mac
---

Column view is the best view Finder has for deep folders: every level stays on screen, and you always see how you got there. Then you open a folder with long file names, and there's `Riverside_Lib…evel_1_v1.pdf`, twice. One is the electrical plan, the other the ceiling plan. Good luck.

You don't have to live with that. Finder can fit its columns to the names, and since macOS 26.1 it can do so by itself. It just doesn't advertise it.

## The quick fix: double-click the divider

Every column has a divider on its right edge. It does more than you'd think:

| What you do | What happens |
| --- | --- |
| Drag it | changes this column |
| Double-click it | fits this column to the longest name |
| Hold [[⌥]] and double-click | fits every column, each to its own names |
| Hold [[⌥]] and drag | gives every column the same width |
| Control-click it | shows the three "Right Size" commands as a menu |

If you remember one of these, make it the double-click with [[⌥]]. It fixes the whole window at once.

## Make it automatic

On macOS 26.1 or later:

1. Open a Finder window in Column view ([[⌘3]]).
2. Choose View › Show View Options ([[⌘J]]).
3. Tick **Resize columns to fit filenames**.

That applies to every window in Column view, not just the one in front.

Older versions can do it too, but Apple hid the switch. [TidBITS](https://tidbits.com/2026/01/29/make-finder-window-columns-resize-to-fit-filenames/) has the Terminal command:

```sh
defaults write com.apple.finder _FXEnableColumnAutoSizing -bool YES; killall Finder
```

It restarts Finder, so let any copying finish first. To go back, run it again with `NO`.

## What the automatic mode doesn't do

It only looks at the names you can see at that moment. Scroll down to a longer one, and it's cut off again. It also makes columns narrower when the names are short, so every column ends up with a different width. John Gruber [wished](https://daringfireball.net/2026/01/resize_columns_to_fit_filenames) it would only ever widen them. And a really long name still gets shortened.

If that's too restless for you, leave the option off and use the double-click.

## Can you set a default width?

Not with a setting. The View Options window has a **Use as Defaults** button in the other views, but Apple [says](https://support.apple.com/guide/mac-help/mchldaafb302) it isn't available for Column view.

Older guides recommend holding [[⌥]] while you drag a divider, because new windows then open with that width. There are [reports](https://discussions.apple.com/thread/256218342) that this no longer sticks on macOS 26. It costs nothing to try, but don't count on it.

## When you can't grab the divider

If your Mac is on a macOS 26 version before 26.3 and scroll bars are set to always show, the horizontal scroll bar can cover the handle at the bottom of the column. Jeff Johnson found the bug, and [Michael Tsai](https://mjtsai.com/blog/2026/01/15/tahoe-broke-resizing-finder-columns-view/) has collected the details. Updating to 26.3 fixes it. Until then, hiding the path bar and the status bar in the View menu helps.

## The same mistake in my own app

I can't point at Finder without admitting that NotFinder was worse. Until December 2026, every column in its Column view was exactly 230 pixels wide, with nothing to drag. Long names were cut at the end, so a folder of drawings showed `Riverside_Library_Floor_Pl…` three times, and the version number, the one part that differed, was gone.

On December 21 someone opened [issue #20](https://github.com/PendelinP/NotFinder/issues/20) and asked for adjustable columns. Version 0.1.17 came out the same day with them.

![NotFinder in Column view with the default column width: the long PDF names keep their beginning and their end](/img/screenshot-columns-default.png "The default width. Names lose their middle, so the version stays readable.")

The first change was where a name gets cut. NotFinder now takes out the middle, as Finder does, because the end of a file name usually matters more: the version, the date, the extension.

The second was the divider. Dragging, double-clicking and [[⌥]] work as in Finder. A width belongs to the column's place in the window, not to the folder in it, so nothing jumps while you click through folders.

![NotFinder in Column view with fitted columns: every PDF name is readable in full](/img/screenshot-columns-fit.png "The same folder with “Resize columns to fit filenames” turned on.")

The automatic mode is under Settings › General › Explorer, also called **Resize columns to fit filenames**. It measures every name in the folder, not just the visible ones. It's off by default, because some people prefer columns that stay where they are.

Two limits, as of version 0.1.23. A fitted column stops at 460 pixels, so one absurdly long name doesn't push everything else out of the window; you can drag it wider yourself. And widths you set by hand last as long as the tab does. After a restart you start over.

## And in List view?

There it's simpler. In Finder you drag the edge of a column header to change its width, and drag the header itself to move the column. Only Name always stays first. NotFinder lets you move that one as well, because [somebody asked](https://github.com/PendelinP/NotFinder/issues/23).
