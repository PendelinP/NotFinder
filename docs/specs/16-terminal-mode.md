# 16 — Terminal mode (command bar)

An optional shell-like command bar at the bottom of the main window. It lets
the user move through folders with `cd`, complete paths with Tab, and run
simple shell commands in the active pane's folder.

Related specs: window layout (10), tabs and panes (11, navigation and
history), live refresh (17).

Conventions: notes about "the baseline" describe the simpler behaviour this
spec starts from (acceptable unless a note says it is a bug or must change).
*Recommended* items improve on it; build them when their priority allows.
Where `00-decisions.md` or spec 40 says otherwise, they win.

---

## Enabling and placement [important]

### Behaviour
- Off by default. Turned on in Settings › General › "Terminal mode". A second
  toggle, "Terminal history", adds a scrollback area above the input (off by
  default).
- When on, the bar sits at the very bottom of the window, below the status bar,
  spanning the full window width (also under the sidebar).
- Look: sidebar background, monospace font, 1 px top border (border colour;
  **accent while the bar has keyboard focus**).
- Layout, top to bottom:
  1. **Scrollback** (only when "Terminal history" is on and there is output):
     grows with the output, at most **140 px** tall unless the user dragged it
     to another height (see "Height"), scrolls vertically (see "Scrolling"),
     12 px horizontal / 4 px vertical padding, one line per entry in small
     (12 px) muted text.
  2. **Prompt line**: 12 px horizontal / 8 px vertical padding, hairline border
     on top. On the left, in accent: the active pane's folder name followed by
     " ❯". Then the input.
- Input display:
  - not focused and empty: a dim placeholder explaining that commands can be
    typed, `cd` navigates and Tab completes;
  - focused: the typed text followed by a thin vertical bar as the caret;
  - not focused but non-empty: the typed text.

### Settings/persistence
- "Terminal mode": persisted, default off.
- "Terminal history" (scrollback visible): persisted, default off.
- The scrollback's height: persisted (`terminal.history_height` in
  `prefs.json`), default 140 px. On load a height below 60 px becomes 60 px; a
  missing or invalid one falls back to 140 px. It has no control in Settings.
- Typed input and scrollback are not persisted.

---

## Height [important]

### Behaviour
- While the scrollback is shown, drag the bar's **top edge** to make it taller
  or smaller. The height follows the pointer live. Without a scrollback there
  is nothing to resize, and no grip.
- The grip works like the sidebar's (spec 40 F02): a 6 px hit area straddling
  the border, up-down resize cursor, accent tint on hover and a stronger one
  while dragging. The hover tint is the inspector's, because the border below
  it already has the accent colour while the bar has the keyboard. The drag
  continues until the mouse button is released anywhere in the window.
- **Limits:** at least 60 px (about three lines). At most so tall that the file
  list keeps 200 px, column header included, below the tabs and the path bar;
  in small windows up to 140 px always fit.
- In a smaller window the scrollback shrinks to respect that limit, but the
  height the user chose is remembered and comes back when the window grows.
- **Double-click the edge** to go back to 140 px.
- **The chosen height is a maximum.** After `clear` and after a restart the
  scrollback starts small and grows with the output up to that height, so a
  short command (`mkdir`) doesn't cover the file list with an empty area. From
  a drag until the next `clear` or double-click it is exactly as tall as
  dragged, even with less output.

### Details & edge cases
- Pressing the edge or the scrollbar doesn't give the bar the keyboard.
- Several windows share the saved height; "exactly as dragged" belongs to the
  window it was dragged in.

---

## Scrolling [important]

- A scrollbar shows on the right while there is more output than fits: an 8 px
  thumb, at least 28 px long, that can be dragged. Its length and place show
  how much of the output is visible, and where.
- When the last line is visible it stays visible while the height changes, by a
  drag or with the window. After scrolling up, the text stays where it is.
- New output always scrolls to the bottom.

---

## Focus [important]

### Behaviour
- Clicking anywhere on the bar gives it keyboard focus, except on its top edge
  (see "Height") and the scrollbar.
- **Esc** removes focus from the bar (the text stays).
- Pressing the mouse inside any pane also removes focus from the bar.
- While focused, all typing goes to the bar, except **⌘P**, which still opens
  the command palette. Other listing shortcuts do not fire.
- Text input goes through the macOS text input system (dead keys, accents,
  input methods compose).

---

## Editing [important]

### Behaviour
- Characters are appended at the end of the input; there is no caret movement
  in the baseline (no ←/→, no selection).
- **⌫** deletes the last character.
- **⌘V** pastes the clipboard text (trimmed) at the end.
- **Return** runs the command (see below) and clears the input.
- **Tab** completes (see below).

### Details & edge cases
- *Recommended [nice]:* full single-line editing like the other text fields
  (←/→, ⌥ word jumps, ⌘←/→, ⇧ selection, ⌘A/⌘C/⌘X).
- There is **no command history recall** (↑/↓) in the baseline; "Terminal history"
  only means the visible scrollback. *Recommended [nice]:* ↑/↓ recall earlier
  commands of this session.

---

## Running commands [important]

### Behaviour
- The command runs against the **active pane's current folder**.
- Leading/trailing whitespace is trimmed; an empty command does nothing.
- First, an echo line is added to the scrollback: the folder name, " ❯ ",
  and the command.
- **`clear`**: empties the scrollback.
- **`cd`** (alone or `cd <arg>`) navigates the active pane instead of running a
  shell:
  - no argument: stays in the current folder;
  - `~` → home; `~/x` → inside home;
  - an absolute path → that path; a relative path → relative to the current
    folder;
  - `.` and `..` are resolved textually (without touching the disk or
    resolving symlinks);
  - if the result is an existing folder, the pane navigates there (a normal
    history navigation); otherwise the scrollback gets
    `cd: no such directory: <arg>`.
- **Anything else** runs non-interactively through the user's login shell
  semantics (`sh -l -c <command>`) with the current folder as its working
  directory and no standard input (a program that reads input sees end of
  file). When it finishes, every line of standard output, then every line of
  standard error, is appended to the scrollback; if the shell can't be started,
  an "error: …" line is added. Then the pane re-lists (the command may have
  changed the folder) and the scrollback scrolls to the bottom.
- The exit status is not shown.

### Details & edge cases
- In the baseline the command runs **synchronously on the UI thread**, freezing the
  window until it exits. NotFinder must instead run it in the background,
  show the output when it finishes (or stream it), keep the UI responsive, and
  let **⌃C** or Esc-while-running cancel it. Only one command runs at a time;
  Return while one is running does nothing (or queues — implementer's choice,
  document it).
- The scrollback keeps at most **400** lines; older lines are dropped.
- Remote (SFTP) tabs: `cd` and commands are meant for local folders; on a
  remote tab NotFinder should say that terminal mode only works on local
  folders rather than run anything locally.

---

## Tab completion [important]

### Behaviour
- Completes the **last word** of the input (the text after the last space).
- If that word contains "/", the part up to and including the last "/" is the
  folder to look in (resolved like `cd`, relative to the current folder,
  `~` allowed) and the rest is the partial name; otherwise the folder is the
  current folder and the whole word is the partial name.
- Candidates: entries of that folder (files and folders, hidden ones
  included) whose names start with the partial name, case-insensitively. When
  the word is the **first word** of the input and contains no "/", the built-in
  command names `cd ls clear mkdir rm cp mv open cat grep git` that start with
  it are added.
- **No candidates:** nothing happens.
- **Exactly one:** the word is replaced by the completed name (keeping the
  typed folder part); a folder gets a trailing "/".
- **Several:** the word is extended to the longest common prefix of the
  candidates (if that is longer than what was typed), and up to **40**
  candidate names are printed on one scrollback line separated by four spaces
  (visible only when "Terminal history" is on).

### Details & edge cases
- Folder listings for completion are cheap reads (no per-file stat except for
  symlinks).
- Names containing spaces are inserted as-is in the baseline (not quoted or escaped).
  *Recommended [nice]:* escape spaces and shell metacharacters in completed
  names so the command line stays valid.
