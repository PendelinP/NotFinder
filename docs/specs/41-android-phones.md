# 41 · Android phones over USB (MTP)

**Priority:** P1

**Origin:** began as a pull request to
[Shuffle](https://github.com/WizenPainter/shuffle) by
[marcelkb](https://github.com/marcelkb),
[WizenPainter/shuffle#65](https://github.com/WizenPainter/shuffle/pull/65),
and was re-implemented for NotFinder from this spec.

A phone plugged into the Mac over USB shows up under **Devices** in the
sidebar and opens in a tab, the same way an SFTP server does. The user can
browse its storages, preview files, rename, delete, create folders and files,
and copy files and whole folders in both directions: by drag and drop, with
⌘C / ⌘V, and through context-menu downloads. Nothing has to be installed: no
Android File Transfer, no libmtp, no driver, and no macOS permission prompt.

This document also specifies a handful of fixes that apply to **every remote
tab** (SFTP servers and phones), because the phone work exposed them.

Related: [40-extended-features.md](40-extended-features.md) F11 (Devices
section), F20 (title strip), F09/F10 (Mac-side paste behaviour). The library
contract is the `nf_core::vfs::Vfs` trait (kind *Phone*), implemented by the
`nf-mtp` crate.

## What the user needs to do

* Plug the phone in with a data-capable cable, **unlock** it, and choose
  **File transfer** (MTP) in Android's USB mode prompt or notification.
* In "charging only" mode the phone exposes no MTP interface and does not
  appear under Devices. Once the user switches to File transfer it appears
  within a couple of seconds.
* If the phone is locked or not ready when NotFinder first talks to it, the
  error toast says so and suggests unlocking and choosing File transfer
  (see *Errors*). Refresh retries.

---

## 1 · Discovery and polling

### Behaviour

* A background task lists the connected MTP devices **every 2 seconds** (the
  same cadence as the sidebar's drive rescan). It runs entirely off the main
  thread.
* Listing reads the USB device registry only. It **never starts an MTP
  session**, so polling doesn't grab the phone away from anything else and
  doesn't wake it.
* The sidebar is redrawn only when the set of phones actually changes (a phone
  appears, disappears, or reports a different name or identity).
* For each device NotFinder keeps:
  * a **name**: the USB product string as the device reports it ("Pixel 9");
    if it has none, the manufacturer string; if neither, "Phone";
  * an **identity**: its USB **serial number** when it has one, which finds it
    again after it is unplugged and replugged into any port; otherwise its USB
    **location** (port), so a serial-less device replugged into a different
    port counts as a new device.

### Details & edge cases

* Any device that speaks MTP is listed: Android phones and tablets, and also
  some e-readers and cameras. They all use the phone row and phone wording.
* Device matching (by USB class, interface descriptors, or MTP endpoint
  layout) is the library's job. For composite devices the library may briefly
  open the USB device to read its full descriptors; that is not an MTP
  session.
* If enumeration fails (for example a transient IOKit error), the poll yields
  an empty list for that round; it must not show an error.

---

## 2 · In the sidebar

### Behaviour

* Each phone gets a row in the **Devices** section, after the boot disk and
  the local drives.
* The row shows a phone glyph (📱) as its icon and the phone's name as its
  label. Its tooltip gives the name and says it is an Android phone (MTP) on
  USB.
* **Clicking** the row opens a **new tab** in the active pane showing the
  phone's root (its storages). Each click opens another tab, like connecting
  to a server.
* Phone rows are **never highlighted** as the active location, have **no
  eject button**, and **no right-click menu**.
* In the collapsed icon rail the row shows its glyph only.
* With the Explorer folder tree on (40 · F01) the row gets an empty
  disclosure spacer, never a triangle.
* When the phone is unplugged its row disappears within about 2 seconds.

---

## 3 · Phone tabs and the path model

### Paths

* A phone tab's location is a `/`-separated path **inside the phone**, never a
  Mac path.
* **`/`** is the phone's root. It lists the phone's **storages as folders**,
  named by the description each storage reports, for example "Internal shared
  storage" or an SD card's label.
* Below that, a path names a storage and then folders and files by name:
  `/Internal shared storage/DCIM/Camera/IMG_0001.jpg`.
* MTP itself addresses objects by numeric handles. NotFinder resolves a path
  **name by name**: find the storage whose description matches the first
  component, then, starting at that storage's root, list each level and pick
  the child whose file name matches the next component exactly. A missing
  component is a "not found" error.
* If two storages report the same description, or a folder holds two objects
  with the same name (MTP allows both), the first match wins.

### Tabs

* A new phone tab starts at `/` with a one-entry history; Back and Forward
  work within the phone.
* The **tab label** is the phone's name at `/`, otherwise the current folder's
  name. The **breadcrumb** starts with a root segment showing the phone's name
  (where a Mac tab shows "Macintosh HD"), followed by the storage and folders.
* The **title strip** (40 · F20) shows the phone's display URL,
  `mtp://<phone name>/<path inside the phone>`; clicking copies that string.
* While a phone tab is active, **no sidebar row is highlighted**. In
  particular a phone at `/` must not light up the boot disk's row.
* The **status bar** shows the item count (and the usual selection summary
  with sizes from the listing). Folder sizes (F12) and drive space (F13) are
  not computed for phones.
* Phone tabs are **not saved** in the session and don't come back at the next
  launch (same as SFTP tabs).
* Several tabs may show the same phone; they share one session (section 10).

---

## 4 · Listing

### Behaviour

* At `/`: one folder per storage.
* Inside a storage: the folder's files and subfolders with name, kind (from
  the file extension, like Mac files), date modified, date created where the
  phone reports it, and size for files. Folders have no size ("--").
* Phone timestamps carry no time zone; they are read as the **Mac's local
  time**. Missing or invalid dates show as empty.
* The list is sorted by the tab's sort settings and can be filtered with the
  in-place filter, as in any tab.
* Icons come from the file extension; NotFinder does not download files just
  to draw thumbnails in the listing.
* The listing runs in the background. While it loads, the tab shows an empty
  list; a newer navigation wins over an older, slower listing.

### Details & edge cases

* Listing a path that resolves to a **file** is a "not found" error.
* On a listing error the list stays empty and the error toast shows the
  reason (section 9).
* Dot-files on the phone: apply NotFinder's "show hidden files" preference as
  for Mac folders (phones have no hidden flag; the name decides).

---

## 5 · Operations

| Operation | How the user starts it | What happens on a phone |
| :-- | :-- | :-- |
| Go into a folder or storage | double-click; **Open** (⌘↓, or Return when "Return opens items" / the Windows preset is active); context menu **Open** | navigates the tab into it |
| Open a file | double-click; Open; context menu **Open (Download)** | downloads it to `~/Downloads` under a free name, then opens it with its default Mac app |
| Preview | select it with the preview pane on | images and PDFs up to 40 MiB are fetched and previewed |
| Download to Downloads | context menu | copies the file **or whole folder** to `~/Downloads` under a free name; doesn't open it |
| Rename | inline rename (Return / F2 / context menu **Rename**) | renamed in place on the phone |
| Delete | ⌘⌫ (Delete in the Windows preset); context menu **Delete from Phone** | after confirmation, deleted **for good** (recursively for folders) |
| New Folder / New File | context menu or their shortcuts | creates "untitled folder" / "untitled file" in the current phone folder |
| Copy Path | context menu | copies the phone-internal path as text |
| Upload | drop Mac files on the tab or on a folder row; ⌘V with Mac files on the clipboard | copies files and whole folders onto the phone |
| Download into a Mac folder | drag phone items onto a Mac pane; ⌘C in the phone tab, then ⌘V in a Mac folder | copies files and whole folders into that Mac folder |

### Open and preview

* Open on a folder **goes into it**; whether an item is a folder is taken
  from the tab's own listing (the Mac can't stat phone paths).
* Opening a file always works on a fresh copy downloaded to `~/Downloads`.
  The name follows the Mac's keep-both rule (`photo.jpg`, then `photo 2.jpg`;
  see 40 · F08); nothing in Downloads is ever overwritten.
* Preview fetches only **images and PDFs**, and only files of at most
  **40 MiB**, into a temporary cache, then builds the preview from that local
  copy (for PDFs, the first page and the page count). Larger files, other
  types and failed fetches show the file's icon; such an outcome is remembered
  for that path during the session so it isn't retried on every selection.
  Nothing is fetched while the preview pane is off.

### Rename

* Inline rename works as in any remote tab and runs on the phone in the
  background; the listing reloads afterwards.
* A phone item can only be renamed **within its folder**. Any attempt to give
  it a path in another folder is refused with a message saying so.
* Storages can't be renamed.
* NotFinder should refuse a new name that an item in the same folder already
  has (checked against the listing), since MTP would happily create
  duplicates.

### Delete

* Always asks first. The confirmation must say the items are deleted from the
  phone **permanently** (there is no Trash on a phone) and can't be undone; it
  must not use the Mac's "move to the Trash" wording.
* Folders are deleted with everything in them, **children first**, because
  not every device deletes a non-empty folder by itself.
* Several selected items are deleted one after another; the first failure
  stops the rest and shows its error. The listing reloads afterwards.
* Storages can't be deleted.

### New Folder / New File

* Names: "untitled folder" / "untitled file", then " 2", " 3", … (checked
  against the current listing) until a free name is found.
* An empty file is created as a zero-byte upload.
* After success the listing reloads with the new item selected, ready to be
  renamed with the rename key. (Starting inline rename automatically, as in
  Mac folders, is a welcome refinement.)
* At the phone's root (the storage list) there is no folder to create in:
  refuse with a message asking the user to open one of the phone's storages
  first.

### Upload (Mac → phone)

* Triggered by dropping Mac files (from Finder or from a Mac pane) onto a
  phone tab's background (into the current folder) or onto a folder row (into
  that folder), or by ⌘V in a phone tab while Mac files are on the clipboard.
* Files are streamed in chunks of about 1 MiB; the file size is declared up
  front, as MTP requires.
* Folders are uploaded **recursively**, children in name order.
* **Never overwrites:**
  * a **file** whose name is already taken on the phone is refused with an
    error naming it (already on the phone) and the upload stops there;
  * a **folder** whose name is taken by a folder is **merged**: its contents
    are uploaded into the existing folder (files inside still follow the rule
    above);
  * a folder whose name is taken by a **file** is refused with an error
    saying the name is already on the phone as a file.
* At the phone's root (the storage list) uploads are refused with the "open
  one of the phone's storages first" message.
* Uploads are **always copies**: the Mac originals stay, even if they were cut
  with ⌘X.
* When the upload finishes, the phone tab reloads; errors go to the error
  toast.

### Download (phone → Mac folder)

* Triggered by dragging phone items onto a Mac pane (its background means its
  current folder; a folder row means that folder), or by ⌘C in a phone tab
  followed by ⌘V in a Mac tab (into the paste destination: the current
  folder, or in Column view the active column's folder).
* Each item is downloaded, folders **recursively**, into the destination
  under a **free name** (keep-both rule; nothing is overwritten).
* Runs in the background; the Mac pane updates through the folder watcher.
  It should show in the progress panel (the Vfs reports transferred bytes).
* Errors appear in the error toast, prefixed to say the download failed.
* Downloads are not recorded in the undo journal.

### Refused operations

| Attempt | Response |
| :-- | :-- |
| ⌘X in a phone (or SFTP) tab | notice: cut only works for Mac files; copy, paste, then delete instead |
| ⌘V of items copied in a phone/SFTP tab into a phone/SFTP folder (also the same phone) | notice: paste them in a Mac folder; phone-to-phone or server-to-phone copies aren't supported |
| dropping phone items onto a phone or SFTP pane (including the same tab) | nothing is transferred; show the same notice as the paste above |
| upload over an existing file | error toast naming the file; nothing overwritten |
| upload a folder where a file of that name exists | error toast |
| upload or New Folder / New File at the storage list | message: open one of the phone's storages first |
| rename into another folder | message: phone items can only be renamed within their folder |
| create, rename or delete a storage | refused (storages are fixed by the phone) |
| adding phone (or SFTP) items to the Drop Stack, or delivering it there | notice: it only works with files and folders on this Mac (spec 43) |
| ⌘V with nothing usable anywhere | notice: nothing to paste |

The phone tab's context menu offers only what works there: **Open** /
**Open (Download)**, **Download to Downloads**, **Rename**, **Copy Path**,
**Delete from Phone**, and on the background **New Folder** and **New File**.
Mac-only items (Show Package Contents, Get Info, Tags, Open With, Services,
compress, …) are not offered. Phone operations are not undoable.

---

## 6 · Copy and paste in both directions

### Behaviour

* **⌘C in a phone or SFTP tab** with items selected:
  * NotFinder remembers those items together with the phone (or server) they
    belong to;
  * it **empties the system file clipboard** and forgets any pending Mac cut,
    because phone paths mean nothing to Finder and a later copy in Finder must
    be able to take over;
  * a notice confirms how many items were copied and that they can be pasted
    into a Mac folder.
* **⌘C in a Mac tab** forgets any remembered phone/server items and works as
  before (Mac paths on the system clipboard).
* **⌘V** decides what to do from the destination and the two sources:

| Mac files on the system clipboard? | Items remembered from a phone/server tab? | Destination | Result |
| :-- | :-- | :-- | :-- |
| yes | any | Mac folder | normal Mac copy, or move after ⌘X / ⌥⌘V (F08, F10, F09) |
| yes | any | phone or server folder | **upload** the Mac files |
| no | yes | Mac folder | **download** the remembered items |
| no | yes | phone or server folder | refused: paste them in a Mac folder |
| no | no | any | "Nothing to paste" |

* Mac files on the clipboard win over remembered phone items, because copying
  in Finder after copying on the phone replaces them (and copying on the phone
  clears the clipboard for exactly that reason).
* Remembered items are fetched from their phone wherever its tabs are by
  then, even if the tab they were copied in has been closed, as long as the
  phone is still connected.

---

## 7 · Drag and drop

### Behaviour

* **Phone → Mac pane:** dropping items dragged out of a phone tab onto a Mac
  pane (background or folder row) **downloads** them there (section 5).
  Before this feature such a drop silently did nothing.
* **Mac → phone pane:** dropping Mac files (from Finder or a Mac pane) onto a
  phone tab **uploads** them.
* **Phone → phone or server pane:** nothing is transferred; show the
  refusal notice (section 5).
* **Phone → outside NotFinder** (Finder, the Desktop, another app): not
  supported in the first version, since the paths don't exist on the Mac.
  Users copy out with ⌘C/⌘V, a drag onto a NotFinder Mac pane, or Download to
  Downloads. (Native file promises are a possible later improvement.)

### Details & edge cases

* When a drag starts in a phone or SFTP tab, NotFinder remembers the dragged
  set of items and their source. A later drop is treated as that remote drag
  only if it carries **exactly the same set of items** (in any order); any
  other drop (for example files dragged in from Finder in the meantime) is
  treated as Mac files.
* The remembered drag is used up by the drop it matches.

---

## 8 · Fixes for all remote tabs (SFTP and phones)

These change behaviour for SFTP tabs as well.

1. **Navigating to a Mac location from a remote tab turns it into a Mac tab.**
   Clicking a sidebar entry (a Favorite, Home, a drive, a bookmark, a recent
   folder, a saved search, …), using a toolbar or palette action that goes to a
   Mac folder, while a remote tab is active, used to look up that Mac path *on
   the remote* ("not found"). Now the tab becomes a Mac tab showing that
   folder:
   * view mode and sort order (key and direction) are kept;
   * history starts fresh, so Back can never lead to remote paths;
   * selection is cleared and the remote error toast is dismissed;
   * if the Mac folder doesn't exist, nothing happens.
2. **Open goes into remote folders.** Open (⌘↓, or Return when "Return opens
   items" is on or in the Windows preset) on a remote folder used to try to
   download it. It now navigates into it; folder-ness comes from the tab's
   listing.
3. **Remote tabs highlight no sidebar row.** A remote path such as `/` or
   `/Users` must never match a Mac row.
4. **Drag from a remote tab to a Mac pane downloads** (section 7).
5. **⌘C / ⌘V work in both directions** (section 6), including uploads into SFTP
   folders by paste.
6. **⌘X in a remote tab** is refused with a notice (section 5).

SFTP-specific notes: SFTP downloads by paste or drag are for **files**; an
SFTP folder can't be downloaded this way and reports an error. "Download to
Downloads" stays files-only for SFTP but takes whole folders on a phone.

---

## 9 · Errors and messages

### Behaviour

* Remote failures appear in the red **error toast** with a ✕ to dismiss. It
  is cleared by the next successful remote operation, by a successful listing,
  and when the tab turns into a Mac tab.
* **Phone can't be opened** (locked, not in File transfer mode, or another app
  holds the phone's only MTP session): the error toast names the phone, includes the
  reason the device gave, and tells the user to unlock the phone and choose
  File transfer for USB. The listing stays empty; Refresh tries again.
* **Phone unplugged** while a tab is open: the tab stays with its last
  listing; the next operation fails with a disconnection error in the error toast.
  That failure discards the phone's session, so once the phone is back, the
  next operation (for example Refresh) opens a new session automatically.
* **Not found** (an item deleted on the phone meanwhile, or a stale path):
  the error toast shows the device's not-found error; Refresh shows the current
  state.
* **Mac-side failures** during transfers (a local file can't be read, the
  destination can't be written): the system's error text.
* Upload refusals, rename refusals and storage-level refusals use the
  wording intents in section 5.
* All messages name items in curly quotes and avoid jargon such as "object
  handle"; "MTP" may appear only in tooltips and the open-failure message.

---

## 10 · Sessions, threading and performance

* **Sessions are opened lazily**: not on discovery, but at the first
  operation, normally the root listing when a tab opens. Opening takes a
  moment.
* A phone allows **only one MTP session** at a time, so NotFinder keeps **one
  session per phone**, shared by every tab and operation, and keeps it open
  until the phone goes away (an operation reports a disconnection). Dropping
  the session as soon as the phone vanishes from the 2-second poll is a
  sensible refinement.
* The session is found again by serial number (or by USB location for devices
  without one).
* Every phone call is **blocking USB I/O** and runs on a background thread,
  never on the main thread (ARCHITECTURE rule 4).
* MTP handles one transaction at a time: NotFinder must **serialize**
  operations per phone (for example, a per-phone lock or queue), so a preview
  fetch, a listing and an upload never interleave on the wire.
* Path resolution lists one folder per path component. Caching resolved
  handles per path for the session (invalidated on any change or error) is an
  optional speed-up for deep folders.

---

## 11 · Technical constraints

### Library

* **`mtp-rs`** (version 0.41, MIT/Apache-2.0): a pure-Rust, async MTP/PTP
  library built on **`nusb`** 0.2, which talks to IOKit directly on macOS. It
  needs no C libraries, no libusb, no system package, and no Android File
  Transfer. It provides device listing without a session, opening by serial
  number or USB location, storages with their descriptions, folder listing,
  streamed download and upload, folder creation, rename and delete.
* Its API is **async** while NotFinder's `Vfs` contract is blocking: each call
  drives the library's futures to completion on the worker thread with a
  minimal executor (the `futures` crate's blocking executor). No async runtime
  such as tokio is needed.
* Uploads take a stream of byte chunks (the `bytes` crate) plus the size.
* `mtp-rs` 0.41 declares a **minimum Rust version of 1.90**. The workspace
  currently declares 1.85, so its `rust-version` (and CI's toolchain) must be
  raised accordingly.
* Implementation home: the `nf-mtp` crate, implementing `nf_core::vfs::Vfs`
  with kind *Phone* (display name = phone name; display URL as in section 3;
  `download` / `upload` never overwrite, and the UI picks free local names).

### The core-foundation version conflict and its solution

* GPUI 0.2.2 pins **`core-foundation` to exactly 0.10.0**. Every `nusb` 0.2
  release requires **`core-foundation` 0.10.1 or newer** (within 0.10). Cargo
  allows only one semver-compatible version of a crate in the dependency
  graph, so no version satisfies both and the build fails to resolve as soon
  as `mtp-rs` is added.
* Solution: **vendor `nusb`**. A copy of the published `nusb` release that
  `mtp-rs` needs (0.2.5) is checked into the repository (for example a
  `vendor/nusb` folder at the workspace root) **unchanged except for lowering
  that one requirement** to accept `core-foundation` 0.10.0; it builds and
  finds devices with it. The workspace's root manifest then redirects the
  crates.io `nusb` to this local copy with a `[patch.crates-io]` entry.
* The copy is roughly 14,000 lines of third-party code but **no new code**:
  keep its licence files, don't edit anything else, and note in the manifest
  why the patch exists. The patched version must still satisfy `mtp-rs`'s own
  `nusb` requirement, or Cargo ignores the patch.
* **Remove the patch** as soon as either side relaxes its requirement (GPUI
  loosening its exact pin, or `nusb` accepting 0.10.0). Rejected alternatives:
  forking GPUI (far larger), or a git dependency on a `nusb` fork (same idea,
  but an external moving part).

### Testing without hardware

* `mtp-rs` offers a **virtual device** feature: an in-process MTP device whose
  storage is backed by a temp folder. Enable it **only as a dev-dependency
  feature**, so release builds don't include it. A test can register a
  virtual phone in place of a real one (with a storage described as "Internal
  shared storage") and exercise every operation end to end.

---

## Settings/persistence

* None. Phones, their sessions and phone tabs are not persisted. Nothing to
  configure, and no macOS permission is requested.

## Shortcuts

No new shortcuts; phone tabs use the existing remote-tab bindings:

| Action | macOS preset | Windows Explorer preset |
| :-- | :-- | :-- |
| Open (go into a folder / download and open a file) | ⌘↓ | Return |
| Rename | Return | F2 |
| Delete (with confirmation, permanent) | ⌘⌫ | Delete |
| Copy items (to paste into a Mac folder) | ⌘C | ⌘C |
| Paste (upload Mac files / download phone items) | ⌘V | ⌘V |
| Cut (refused in phone tabs) | ⌘X | ⌘X |
| Refresh (also retries a failed open) | the Refresh binding | the Refresh binding |

---

## Tests worth writing

Against the virtual device (no hardware):

* The root lists exactly one folder, "Internal shared storage"; inside it a
  folder and a 5-byte text file are listed with the right kinds and sizes; a
  subfolder lists its 3-byte image; a missing subfolder is an error.
* Create a folder, upload a Mac folder tree (a large file of a few hundred KB
  plus a nested file) into it, and find identical bytes in the backing folder.
* Uploading the same file again is refused with an "already there" error and
  leaves the phone copy untouched.
* Uploading a folder whose name exists as a folder merges; as a file, it is
  refused.
* Downloading a phone folder recreates the whole tree on the Mac with
  identical bytes.
* Creating an empty file yields a zero-byte file; renaming it within its
  folder works; renaming to another folder is refused.
* Deleting a folder with contents removes it entirely; the parent then lists
  only what is left.
* Creating, deleting or uploading at `/` (the storage list) is refused.

Pure logic (no device):

* Device name falls back from product to manufacturer to "Phone".
* A phone tab is labelled with the phone's name at its root.
* A phone tab at `/` highlights no sidebar row; a Mac tab at `/` does.
* Turning a phone tab into a Mac tab keeps the view mode and sort order,
  clears selection and starts history with the Mac folder only.
* In a phone tab, an item counts as a folder when the listing says so, even
  though the Mac has no such path; a Mac tab asks the disk.
* A drop is recognised as the phone drag that started it when it carries the
  same items in another order, and not when it carries a subset or Mac paths.
* The paste decision table: Mac→Mac, Mac→phone upload, phone→Mac download,
  Finder files win over remembered phone items, phone→phone refused, nothing
  → "Nothing to paste".
* Phone dates convert from the phone's naive local time to the Mac's local
  time; an invalid date gives no date.
* A disconnection error drops the cached session; the next call opens a new
  one.
* The poller only triggers a redraw when the device set changes.
* For SFTP servers, the connection options include an explicit key only when
  the server is configured to use one in-app (an internal refactor that must
  not change SFTP behaviour).

By hand: a real Android phone and an Android tablet appear under Devices,
browse, preview, copy both ways (paste and drag), rename and delete; a locked
phone shows the unlock / File transfer hint; unplugging and replugging
recovers after Refresh.

---

## Known limitations and open points

* No phone-to-phone or server-to-phone transfers, no moves within a phone,
  no cut, no undo, no Trash.
* Dragging phone items out to Finder isn't supported yet.
* Downloads by paste or drag don't select the new items or flash in the status
  bar (40 · F09 covers Mac copy/move jobs only); doing so would be a nice
  touch.
* Storage free space (MTP reports it) could be shown in the status bar at a
  storage's root, like 40 · F13 for drives; optional.
* Showing the same phone in several tabs relies on per-phone serialization
  (section 10); without it, concurrent operations could fail.
