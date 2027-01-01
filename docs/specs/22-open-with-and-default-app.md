# 22 · Open, Open With, Reveal, Quick Look and the default folder app

How NotFinder opens items, hands files to other apps, shows them in Finder or
Quick Look, and how it can become the system's default app for folders so that
`open .`, Dock drops and "show in folder" requests from other apps land in
NotFinder.

---

## Open [core]

**Behaviour**
- **Folders** open inside NotFinder: the pane navigates into them (how many
  clicks that takes is defined in the navigation spec: a single click by
  default, a double click with "Double-click to open folders").
- **Files** open with their default application through LaunchServices
  (NSWorkspace open), exactly like a double-click in Finder.
- **Smart Folders** (`.savedSearch`) show what they find in the tab (spec 40
  F43); Open With › Finder opens them in Finder.
- A **Finder alias of a folder** opens like that folder, in the pane, and as a
  new tab when several items are opened together (spec 12 "Opening items").
- **App bundles** (`.app`) are launched, not browsed: opening one (double-click,
  ⌘↓, Return-open, context menu Open) starts the app. A single click only
  selects it. Browsing inside is available through the context menu's **Show
  Package Contents**. Other package types follow the folder rules of spec 12
  ("Package handling").
- Ways to open: double-click a file; ⌘O or ⌘↓ (opens the focused item); Return when
  "Return opens items" is on; the context menu's **Open**; the command palette
  (Return on a result opens a file in its app, navigates to a folder).
- **Open N Items** (context menu on a multi-selection): every file opens with
  its default app via LaunchServices; folders in the selection open as new tabs
  in the same pane.
- **Open folder in new tab** (⌘Return): opens the focused folder in a new tab of
  the same pane (files: no action). ⇧⌘Return: in a new window (spec 10).
- **SFTP tabs**: opening a file downloads it to ~/Downloads (free name, see
  spec 20 numbering) in the background and then opens the local copy with its
  default app. Failure shows "Download failed: <reason>" in the error toast
  (spec 24).

**Details & edge cases**
- A file that no longer exists or has no app: LaunchServices shows its own
  system alert; NotFinder does not add one.

**Shortcuts**: Open ⌘O or ⌘↓, Open folder in new tab ⌘Return (rebindable); Return
(fixed, only when the setting is on).

---

## Open With [important]

**Behaviour**
- Context menu **Open With ›** for a single item lists the applications that
  can open it, as reported by NSWorkspace for that file URL.
- Each app appears once (de-duplicated by its display name, i.e. the bundle
  name without ".app"); at most 16 apps; sorted alphabetically,
  case-insensitively. The system default app is marked "(default)".
- Choosing an app opens the item with exactly that app (NSWorkspace open with a
  specific application) and closes the menu.
- No apps: a disabled "No applications" row.
- Not offered for multi-selections or on SFTP tabs.

---

## Reveal in Finder [important]

**Behaviour**
- Selects the item in a Finder window (NSWorkspace "activate file viewer
  selecting URLs", Finder's own reveal).
- Available from: the item context menu (single), the Get Info card's button,
  the command palette's ⌘K actions, and a keyboard action that is unbound by
  default (acts on the focused item).
- The path bar's context menu has **Reveal in Finder** for the current folder,
  which opens that folder in Finder.
- Local items only.

**Related: Show in enclosing folder (inside NotFinder)**
- From the command palette (⌘K on a file result), NotFinder navigates the
  active pane to the file's folder, selects the file and scrolls it to the
  middle of the list. If the folder is still loading, the reveal happens as
  soon as the item appears.

**Shortcuts**: Reveal in Finder unbound by default (rebindable).

---

## Quick Look [important]

**Behaviour**
- **⌘Y** (rebindable) and **Space** (until another action gets it; ⇧Space in
  the Windows Explorer preset) open the system Quick Look viewer for the
  targets (selection, else focused item), sorted by path; with several
  items the user can page through them in the viewer.
- Context menu: **Quick Look** / **Quick Look N Items**.
- **⇧⌘P** and **⇧Space** toggle NotFinder's own preview pane instead (preview
  spec). All of these can be changed (35 §4).
- Uses the system Quick Look panel (QLPreviewPanel). Launching the system
  `qlmanage -p` previewer as a detached process (output discarded) is an
  acceptable implementation.
- Local items only; on servers and phones the shortcuts show or hide the
  preview pane instead.

---

## Share [important]

**Behaviour**
- **Share…** (⇧⌘S, the toolbar's share button, and the context menu) shows the
  native macOS share popover (NSSharingServicePicker: AirDrop, Mail, Messages,
  Notes, …) for the targets.
- From the context menu it is anchored where the menu was opened; from the
  keyboard at the mouse pointer; from the toolbar at the button.
- The toolbar button is dimmed with a "select an item first" tooltip when
  nothing is selected. Not available on SFTP tabs.

**Shortcuts**: Share ⇧⌘S (rebindable).

---

## "Open folders in NotFinder" — default folder app [important]

**Behaviour**
- Settings › General › Explorer has a toggle **Open folders in NotFinder**.
  Its description explains that it makes NotFinder the default app for
  folders, so `open .` in Terminal and folders opened from other apps show up
  in NotFinder instead of Finder; Finder itself keeps working; turning it off
  hands folders back to Finder.
- **On**: register NotFinder's bundle id (`io.github.pendelinp.notfinder`) as
  the default handler for the content type `public.folder` for all roles
  (LaunchServices default role handler; the NSWorkspace "set default
  application to open content type" API on macOS 12+ is equivalent).
- **Off**: register Finder (`com.apple.finder`) as the handler again.
- The toggle's state reflects the *actual* system setting: it is read from
  LaunchServices (current default handler for `public.folder`) once, cached,
  and re-read after each change — not stored in NotFinder's prefs.
- If macOS refuses, the toggle keeps its real state and its description is
  replaced by a warning that the default folder app couldn't be changed, with
  the system's reason/error code.
- Finder's own windows, the Desktop and Finder's sidebar are unaffected either
  way.

**Details & edge cases**
- The app bundle must declare folders as a document type it can view
  (content type `public.folder`, role Viewer, handler rank Alternate), so it
  is eligible as a handler but never takes over by itself.
- `open -a NotFinder <dir>` works regardless of the toggle.

**Settings/persistence**: system-level (LaunchServices), default off.

---

## Folders and files handed to NotFinder by macOS [important]

**Behaviour**
- NotFinder accepts "open" requests from the system: `open <dir>` once it is
  the default folder app, `open -a NotFinder <path>`, folders or files dropped
  on its Dock icon, "Open With › NotFinder", and other apps asking to show a
  folder.
- Each received path is handled like this:
  - **Folder**: open it in a **new tab** of the active pane and navigate there
    — unless the active pane's current tab already shows exactly that folder
    (and is a local, non-Settings tab), in which case nothing new is opened.
  - **File**: open its parent folder by the same rule, then select the file,
    scroll it into view and focus it.
- Only `file://` URLs are accepted; they are percent-decoded via the system URL
  APIs. Other URL schemes are ignored.
- If the main window was closed, it is opened first. NotFinder is brought to
  the front.
- Requests that arrive while the app is still starting (before the window
  exists) are queued and handled as soon as the window is ready, in order.

---

## Reopening from the Dock [core]

**Behaviour**
- Clicking NotFinder's Dock icon while it is running with no main window open
  creates the main window again (restoring the session like a launch) and
  activates the app. With a window open, the click just activates it.
