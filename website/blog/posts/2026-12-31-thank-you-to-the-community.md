---
title: One screenshot, five people’s ideas: thank you
description: In NotFinder’s first three weeks, 22 people wrote in with ideas, bug reports and code. What came of it, what I turned down, and who is still waiting.
date: 2026-12-31
related: where-the-github-stars-came-from, why-im-building-a-finder-replacement
---

This is a folder of made-up client files in NotFinder. Five things in it weren't my idea.

![NotFinder showing a folder of client files: Bookmarks above Favorites in the sidebar, striped rows, colored tag dots and a Tags column right after Name](/img/screenshot-tags-light.png "Made-up files, real requests.")

- **Bookmarks sit above Favorites** because John wanted the most-used folders [at the top of the sidebar](https://github.com/PendelinP/NotFinder/issues/25).
- **The rows are striped** because erolsavas found it hard to see [which size and date belong to which file](https://github.com/PendelinP/NotFinder/issues/33).
- **The colored dots and the Tags column** are there because CuylerD asked whether NotFinder knew [Finder's tags](https://github.com/PendelinP/NotFinder/discussions/29).
- **That column is right next to Name** because koliofl-ops wanted to [drag columns around](https://github.com/PendelinP/NotFinder/issues/23), as in Windows Explorer.
- **There's a Trash in the sidebar** because 3wade3 [couldn't find it](https://github.com/PendelinP/NotFinder/issues/18). It wasn't hidden: there was no way to get there. And if you went to the folder by hand, Move to Trash moved your files from the Trash to the Trash.

## 22 people in three weeks

NotFinder came out on December 8, 2026. By the morning of December 28, 19 people other than me had opened 23 issues on GitHub. With the discussions, that makes 22 people who sat down and wrote something. Most of them came on Christmas Eve or later, after a YouTube video that has [its own post](/blog/where-the-github-stars-came-from/).

Only four of the 23 issues were bug reports. I don't believe for a second that there are only four bugs, so please keep them coming. The other 19 were ideas.

Sixteen of the 23 were done by then, the latest of them in version 0.1.30. That's how NotFinder got [columns that fit their names](https://github.com/PendelinP/NotFinder/issues/20) (JosephTLyons), [an install with Homebrew](https://github.com/PendelinP/NotFinder/issues/26) (md2perpe), [Finder's sounds](https://github.com/PendelinP/NotFinder/issues/37) (davidscheidt2) and [a slider for the icon size](https://github.com/PendelinP/NotFinder/issues/60) (moeen-4262).

## You changed my mind, too

In Finder, the space bar opens Quick Look. In NotFinder it opened the preview pane. caltorix [asked for a way to change that](https://github.com/PendelinP/NotFinder/issues/64) and kindly added that the default could stay as it was. jimratliff was more direct: "Space is the standard Quick Look keystroke. So the preview shouldn't usurp that."

They were right. Since 0.1.30, Space opens Quick Look, unless you use the Windows shortcuts.

jimratliff had opened four issues by then, more than anyone else (more have come in since), and knows Finder better than I do. [⌘1 and ⌘2 were the wrong way round](https://github.com/PendelinP/NotFinder/issues/72), for example. The request for a [Date Added column](https://github.com/PendelinP/NotFinder/issues/79) even named the place where the file system keeps that date, and that's where NotFinder now reads it.

Then there's the language. I live in Austria and speak German, the website was available in German, and the app wasn't. It took [a friendly message from Germany](https://github.com/PendelinP/NotFinder/issues/70), by gauraharinama-jpg, to get well over a thousand texts translated. NotFinder has spoken German since version 0.1.29.

## Bug reports that did half the work

Hoogmade couldn't [move a folder to a network share](https://github.com/PendelinP/NotFinder/issues/67): "permission denied", at the very end. The report also said what did work: copying to the share, and moving back from it. That narrowed it down so far that the fix was out the same day.

jaimemiguel had already sent [a fix for another error](https://github.com/PendelinP/NotFinder/pull/61) with moves to Windows shares. Then one of our tests failed on their Mac. Instead of shrugging it off, they [posted a table](https://github.com/PendelinP/NotFinder/issues/73) of what macOS writes to each unpacked file. It led to a real bug: files from a downloaded zip lost the note about which app had downloaded them, and when.

And some people sent the code right away. Fifteen pull requests from three people are part of NotFinder. Twelve are by marcelkb: if you've ever used Find Files, the search in Settings or a larger text size, that's their work. birklbauerjonas replaced the banners that pushed your files down with small cards in the corner, and added Open in New Tab to the context menus.

## The one I turned down

Thermoptic has old Intel MacBooks and [asked for macOS Catalina](https://github.com/PendelinP/NotFinder/issues/62). I said no: I have no Mac with Catalina to test on, and Apple's current Xcode only builds for macOS 12 or later.

By the time I said it, Thermoptic had it running. The port is called [NotFinderCE](https://github.com/Thermoptic/NotFinderCE), and NotFinder's README links to it. It's an early experiment for now: Thermoptic wants to test more before making a proper port of it.

## Who is still waiting

When I [started this blog](/blog/why-im-building-a-finder-replacement/), I wrote that every idea gets an answer. An answer isn't a feature yet, and on December 28, six issues were still open. Five of them have made it into NotFinder since:

- [Several windows](https://github.com/PendelinP/NotFinder/issues/65) (jimratliff), in version 0.1.32.
- [A view for each folder](https://github.com/PendelinP/NotFinder/issues/59) that NotFinder remembers (Olli0073), in 0.1.32 as well.
- [Saved searches](https://github.com/PendelinP/NotFinder/issues/63) (caltorix). They have names and cover whole folder trees since 0.1.30, and since 0.1.33 Find Files understands `kind:` and `date:`, too.
- [A Drop Stack](https://github.com/PendelinP/NotFinder/issues/34) to collect files from several folders (blip33), in 0.1.33. The more compact view of it, also blip33's idea, followed in 0.1.34.
- [Comparing two folders](https://github.com/PendelinP/NotFinder/issues/52), in 0.1.34. It took two rounds of mockups, because 5hzfh6fnkn-maker's feedback was better than my first draft. Comparing by contents is still to come.

One is still waiting: [dates in your Mac's own format](https://github.com/PendelinP/NotFinder/issues/71). 0such has offered to send the code.

I can't promise dates. I also owe erolsavas an apology: I had promised to write as soon as the striped rows were out. They came out that same evening, and I wrote four days later. There's a written rule now: after every release, everyone whose request is in it hears from me.

## About the pizza

On December 28, robinkaty asked in a discussion:

> How in the world does someone send cash, coffee, pizza? I love this app?

You can't. There's no tip jar, and nobody owes me anything. I suggested that robinkaty have the pizza and think of NotFinder while eating it. What I got was a post about NotFinder on Facebook, and that's worth more to me than a pizza. Almost.

So here are the credits, in order of appearance:

[marcelkb](https://github.com/marcelkb), [birklbauerjonas](https://github.com/birklbauerjonas), [3wade3](https://github.com/3wade3), [JosephTLyons](https://github.com/JosephTLyons), [koliofl-ops](https://github.com/koliofl-ops), [JmInMx](https://github.com/JmInMx) (that's John), [md2perpe](https://github.com/md2perpe), [CuylerD](https://github.com/CuylerD), [erolsavas](https://github.com/erolsavas), [blip33](https://github.com/blip33), [davidscheidt2](https://github.com/davidscheidt2), [jimratliff](https://github.com/jimratliff), [5hzfh6fnkn-maker](https://github.com/5hzfh6fnkn-maker), [Olli0073](https://github.com/Olli0073), [moeen-4262](https://github.com/moeen-4262), [jaimemiguel](https://github.com/jaimemiguel), [Thermoptic](https://github.com/Thermoptic), [caltorix](https://github.com/caltorix), [Hoogmade](https://github.com/Hoogmade), [gauraharinama-jpg](https://github.com/gauraharinama-jpg), [0such](https://github.com/0such) and [robinkaty](https://github.com/robinkaty).

**Thank you, all of you.** And thank you to everyone behind the 63 stars NotFinder had on December 28.

If you'd like to be in the next credits, [tell me what's missing](https://github.com/PendelinP/NotFinder/issues/new/choose). Happy New Year!
