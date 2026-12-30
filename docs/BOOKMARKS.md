# Bookmarks in a file

NotFinder keeps the Bookmarks of the sidebar in a small file that you can
write yourself, with an editor or a script:

```
~/Library/Application Support/NotFinder/bookmarks.json
```

```json
{
  "paths": [
    "~/some-user",
    { "path": "~/Library/CloudStorage/Dropbox/some-user", "name": "Dropbox/some-user" }
  ]
}
```

* **An entry** is a path, or a path with a `name` of its own for the sidebar.
  Any text works, also with a `/`. Without a name, or with an empty one, the
  bookmark is called like its folder or file.
* **Spaces at the start of a name** stay, so you can indent bookmarks with them.
  Spaces at its end are left out.
* **Paths** start with `/` or `~/`. `~` is your home folder, so the same file
  fits Macs with different user names.
* **The order** in the file is the order in the sidebar.
* **Changes** show up right away, NotFinder can stay open.
* **A folder that isn't there yet** keeps its bookmark. It is pale until the
  folder appears.
* A path that is listed twice is one bookmark, at its first place.

## Good to know for scripts

* Pinning, renaming or moving a bookmark in NotFinder writes to the file. Only
  the entries you change are written anew, all others stay as they are,
  including fields that NotFinder doesn't know. New entries start with `~` if
  another one in the file does.
* If the file has a mistake, the sidebar says that `bookmarks.json` can't be
  read (hover over it for the line). NotFinder keeps showing the last good
  list and doesn't touch the file until it is fixed.
* The file may be a symbolic link, for example into your dotfiles. The link
  stays, and changes behind it show up within 3 seconds.
* Names, and paths with `~`, need a NotFinder newer than 0.1.29. Older versions
  show no bookmarks if the file has a name in it, and drop entries with `~`.
  Keep a copy if you go back to one.
* Versions up to 0.1.32 show names without the spaces at their start.
