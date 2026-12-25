---
title: 25 GitHub stars in a day, and I had no idea why
description: On December 24, NotFinder suddenly got more stars and feature requests than ever. X knew nothing. Then John mentioned a YouTube video in an issue.
date: 2026-12-25
related: why-im-building-a-finder-replacement, finder-alternatives-mac
---

NotFinder collected 13 stars on GitHub in its first 16 days. Eight of them came on launch day, and after that most days brought none at all. Then, between midday on December 24 and the next morning, it got 25 more.

For a big project that's nothing. For mine it was three times launch day, on Christmas Eve, and I had no idea what had set it off.

The stars came with feature requests. Someone wanted to drag Favorites into their own order. Someone else asked for Homebrew. Then it was Finder tags, striped rows, a Drop Stack and Finder's sounds: five issues and a discussion from six people, in under three hours. In the 16 days before, there had been four issues from other people in total.

I answered, built what I could, and still didn't know where everyone was coming from.

## X knew nothing

I figured someone must have posted about NotFinder, so I searched X. Nothing.

The answer turned up in [an issue about reordering Favorites](https://github.com/PendelinP/NotFinder/issues/25). John, who had opened it that afternoon, [wrote back in the evening](https://github.com/PendelinP/NotFinder/issues/25#issuecomment-8041712404) to say some very kind things about the app, and then added:

> By the way, i learned about your app from a youtube video this morning.

After that came the video's title and the name of the channel. The comment came in by mail, and the link itself didn't survive the trip to GitHub. The title did, and that's how I finally found it.

## The video

It's called [A Mac File Manager That Gets It Right?](https://www.youtube.com/watch?v=aW8aXYxDZtg), and it's by Mike, who runs the YouTube channel [Let Mike Help](https://www.youtube.com/@LetMikeHelp). It had gone online at 11:45 that morning, Vienna time. The first of those requests arrived a good three hours later.

In a little over eight minutes, Mike installs NotFinder and goes through the folder tree, the Windows shortcuts, split panes, Disk Usage, the filter and the themes. The video isn't sponsored, and I didn't know it existed. In the description he calls NotFinder "a relatively young app under active development" and says he's "encouraged by what its developers have accomplished so far". The plural is generous: it's mostly me, plus a few contributors.

He also noticed something that was missing. At [2:20](https://www.youtube.com/watch?v=aW8aXYxDZtg&t=140s) he says:

> While I wish there were a brief animation when opening a folder tree, having the folder tree is really nice.

He's right. The subfolders just popped in, and everything below them jumped. So I turned his sentence into [an issue](https://github.com/PendelinP/NotFinder/issues/44), and the animation shipped the same evening in version 0.1.25: folders in the sidebar now open as a short cascade. There's a recording of it in the issue.

## What became of the requests

Seven versions of NotFinder came out on December 24. Most of what's in them started with somebody's message that day:

- [Dragging Favorites](https://github.com/PendelinP/NotFinder/issues/25) into your own order, and later whole sidebar sections. Both were John's ideas.
- [Installing with Homebrew](https://github.com/PendelinP/NotFinder/issues/26), from our own tap for now: `brew install --cask pendelinp/tap/notfinder`.
- [Finder tags](https://github.com/PendelinP/NotFinder/discussions/29) as colored dots next to the names, with a Tags column and tags of your own.
- [Alternating row colors](https://github.com/PendelinP/NotFinder/issues/33) in List view.
- [Finder's sounds](https://github.com/PendelinP/NotFinder/issues/37) when you trash or copy something.

Not everything goes that fast. The [Drop Stack](https://github.com/PendelinP/NotFinder/issues/34), a place to collect files from several folders, exists only as mockups so far. Two more requests came in later that evening, for [a sidebar you can set up from a file](https://github.com/PendelinP/NotFinder/issues/45) and for [comparing two folders](https://github.com/PendelinP/NotFinder/issues/52), and both are still open.

## Thank you, Mike

I can't prove that all of this came from one video. John is the only one who mentioned it, and that same afternoon I'd made the request for a star easier to see on the website, which may have helped too. But I have no better explanation for that afternoon.

So, Mike: thank you very much. You gave an app that was 16 days old eight minutes of your channel, showed people what it can do, and told them what you were missing. That brought me more ideas in one day than the two weeks before.

To everyone else: if you want practical help with your Mac, have a look at [Mike's channel](https://www.youtube.com/@LetMikeHelp).

Thank you to John as well, for that "by the way". And to everyone who left a star or wrote down an idea on Christmas Eve.

If you ever mention NotFinder somewhere, whether you like it or not, [tell me about it](https://github.com/PendelinP/NotFinder/discussions). My detective work on X clearly isn't good enough.
