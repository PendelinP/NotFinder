---
title: Mac Finder tags: how to use them, and where they get lost
description: How to color-code files with Finder tags, the shortcuts worth knowing, and a test of what survives a USB stick, a zip archive or git.
date: 2027-02-02
related: find-files-mac-spotlight, cut-and-paste-on-a-mac
---

In December 2026 someone who had switched from Windows to a Mac [asked me](https://github.com/PendelinP/NotFinder/discussions/29) whether NotFinder works with Mac tags. They found tags useful and Finder's way of handling them clunky. NotFinder had a Tags menu at that point, and when I took a proper look at it, it turned out to be broken.

Fixing it meant finding out how tags work underneath. Some of that is worth knowing even if you never leave Finder, above all this: a tag can disappear without anyone telling you.

## Tag a file

Right-click a file in Finder and click one of the colored dots. For a tag with a name of your own, choose **Tags…** below the dots, type the name and press Return. A file can have as many tags as you like.

It's faster from the keyboard:

- [[⌃1]] to [[⌃7]] add one of your seven favorite tags, or take it off again.
- [[⌃0]] removes all tags.

Which seven those are is up to you. Open Finder › Settings › Tags and drag the ones you use into the Favorite Tags area at the bottom. You can also rename tags there, and I'd start with that. "Red" says nothing. "Unpaid" does.

That's also how I'd split the work between folders and tags. The folder says where a file belongs, and that rarely changes. The tag says what state it's in: unpaid, to review, approved.

## Find it again

- Click a tag in Finder's sidebar to see everything that has it.
- Type the tag's name into the search field and pick it from the suggestions.
- In List view, Control-click a column header and turn on the Tags column. Click its header to sort.

In Terminal, Spotlight does the same:

```sh
mdfind 'kMDItemUserTags == "Unpaid"'
```

## Why your folders changed color

Since macOS 26 Tahoe, a tag doesn't only put a dot next to a folder, it colors the whole folder icon. If you'd rather keep them all blue, turn off **Tint folders based on tags** at the bottom of Finder › Settings › Tags ([Eclectic Light](https://eclecticlight.co/2025/09/18/customising-folders-in-tahoe/) has more on folder colors).

## Where tags get lost

A tag isn't part of the file's name or its contents. macOS keeps it in an extended attribute, a little note attached to the file, called `com.apple.metadata:_kMDItemUserTags`. Whatever copies only the contents leaves the note behind, and nothing warns you.

This is what happened to a text file with two tags on macOS 27.3:

| How the file traveled | Its tags |
| --- | --- |
| `cp` in Terminal | kept |
| `rsync -a`, the version that comes with macOS | gone |
| Zip archive with a `__MACOSX` folder, as Finder's Compress makes it | kept when unpacked on the Mac |
| `zip` and `unzip` in Terminal | gone |
| Committed to git and cloned | gone |
| USB stick, exFAT or FAT | kept, in a hidden second file |

The last row explains something you may have seen on a Windows PC. exFAT and FAT have no place for extended attributes, so macOS writes them into a second file next to the first: `report.txt` gets a companion called `._report.txt`. On Windows those files look like junk, and people delete them. Do that, and the tags are gone.

So use tags for things you can afford to lose. If "approved" has to survive a trip through someone else's computer, put it in the file name.

## Red isn't always Red

There's one more trap, and I can see it on my own Mac, because its Finder runs in German. A tag is a name plus a color, and the name is what counts. Finder names the seven colors in its own language, so the red tag on my Mac is called "Rot".

Share tagged files between a German and an English Mac, and you can end up with a Red and a Rot: the same dot, but two different tags, and a search for one doesn't find the other. Tags you named yourself don't have that problem.

## What NotFinder does with tags

Since version 0.1.20, NotFinder reads and writes the same tags as Finder. Right-click › **Tags** lists the seven colors and your own tags, with a check mark on the ones a file already has. **New Tag…** creates one with a name and a color. The dots sit next to the names in every view, List view has a **Tags** column you can sort by, and [[⌘Z]] undoes all of it.

![NotFinder showing a folder of client files with colored tag dots next to the names and a Tags column right after Name](/img/screenshot-tags-light.png "Tags in NotFinder: dots next to the names, and the column dragged next to Name.")

Up to 0.1.19 it did less than it claimed. The menu only set the color label, which macOS stores in a second place next to the list of tags. If a file already had tags, Finder went on showing the old ones, and "None" removed nothing. Now both change together.

The dots could easily have made big folders slower. Instead, they got faster. NotFinder already asked every file whether it had a custom icon, and asking a file for an attribute it doesn't have is surprisingly slow. Now it asks once which attributes there are and reads only those. A folder with 30,000 files takes 48 milliseconds to list, tags included, instead of 118 without them.

Since version 0.1.26 you can search by tag as well: type `tag:red` or `tag:"Client A"` in the filter for one folder, or in the command palette ([[⌘P]]) for your whole home folder.

What's missing, as of version 0.1.33: tagged folders keep their normal color, and SFTP servers and Android phones have no tags at all. If you use tags in a way NotFinder doesn't cover, [tell me about it](https://github.com/PendelinP/NotFinder/discussions/29).
