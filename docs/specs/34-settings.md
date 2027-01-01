# 34 — Settings

Behavioural spec for the Settings window and the Settings-as-a-tab mode,
every page, section and control, their defaults and effects, persistence and
reset behaviour.

App module `settings/` (one file per page); preferences live in `prefs/`
(`PrefsGlobal`), theme in `ThemeGlobal`, keymap in `KeymapGlobal` (see
ARCHITECTURE "Shared state"). Every control applies **immediately and live**
(no Apply/OK button) and persists at once.

---

## 1. Opening Settings [core]

### Behaviour

* Ways to open: **⌘,** (fixed app-level shortcut, also shown on the app
  menu's "Settings…" item), the command palette's **Settings** command
  (aliases settings / preferences / config, see 30 §13).
* Where it opens depends on **General › Explorer › Open Settings in a tab**:
  * **off (default)** — a separate window titled "Settings", 760 × 560 px,
    centred on screen, with a standard title bar; the app is activated and the
    window gets keyboard focus. NotFinder rule: if a Settings window is
    already open, bring it to front instead of opening a second one.
  * **on** — a **Settings tab** in the front main window (section 2). If no main
    window exists, fall back to the window.
* Settings windows and tabs share the same live state; changes made in one
  are reflected everywhere.

---

## 2. Settings as a tab [important]

### Behaviour

* Opening Settings in tab mode: if any pane already has a Settings tab, that
  tab is selected (and its pane activated); otherwise a new tab is added at
  the end of the **active pane**'s tab strip and selected.
* There is at most one Settings view; every Settings tab shows it.
* Tab title: "⚙ Settings". The pane shows its normal tab strip above the
  embedded Settings page (no toolbar, path bar, filter or listing). In a split,
  clicking anywhere in the Settings pane makes it the active pane; the active
  pane's accent top border applies as usual.
* The status bar summary reads "Settings".
* Keyboard while a Settings tab is active (and the palette is closed): only
  these shortcuts work — Close tab, Close other tabs, Close window, Close all
  windows, New tab, Next tab, Previous tab, Switch split pane, Command palette,
  Keyboard shortcuts (F1). All other file
  shortcuts are ignored (there are no files to act on). Keys consumed by a
  Settings field (hex entry, opacity entry, shortcut recording) never reach
  the browser.
* Leaving the Settings tab (selecting another tab) returns keyboard focus to
  the file browser.
* Settings tabs are **not** saved in the window session (not restored at
  launch) and are never a target for file operations (e.g. "make symlink in
  the other pane" ignores a Settings pane).
* Closing it works like any tab (⌘W, close button).

---

## 3. Layout and controls [core]

### Structure

* Left **rail** (184 px, panel colour (33 §3), hairline right border): bold title
  "Settings", the **search field** (see Search below), then the pages, each
  with a glyph:
  * **General** (⚙)
  * **Keybinds** (⌘)
  * **Customization** (◐)
* Under the **active** page only, the rail lists that page's sections as
  indented, smaller links. Clicking a section link scrolls the content so that
  section's card is at the top and highlights the link (hover background).
  Clicking a page resets to its first section and scrolls to the top.
  * General sections: Explorer, Inspector, Command Palette, Sidebar,
    Connections, Script Actions, Software Update, Developer.
  * Customization sections: Theme, Colors, Menu, App Icon, Icon Pack.
  * Keybinds has no section links.
* Active page in the rail: surface background, primary text, accent glyph;
  inactive: muted text, dim glyph, hover background on hover.
* **Content** area: vertically scrollable (overlay scrollbar thumb), 20 px
  padding, 16 px between blocks: a page **header** (bold title + one muted
  line), then one **card** per section, then the page's **reset** button.
* (ARCHITECTURE plans `updates.rs` / `about.rs` pages; NotFinder may move
  "Software Update" into its own page and add an About page with version,
  licence and links. Content and behaviour stay as specified here.)

### Search

* A one-line field under the rail's title, placeholder "Search settings".
* While it holds text, the content area shows a "Search" header and a
  **Results** card instead of the page: one row per matching setting, its
  title and, dimmed below, where it lives ("General › Explorer",
  "Customization › Menu", "Keybinds"). Nothing found: "No settings match."
* A setting matches when every typed word occurs, ignoring case, in its
  title, its section or page name, or a few related words (for example
  "dark mode" finds Match macOS appearance, "fps" the Frame rate meter).
  Title matches come first, then rail order. In another language the
  English words find it too.
* Clicking a result clears the field, opens its page and scrolls its
  section's card to the top, as the section links do. Esc in the field
  clears it.
* **Shortcuts** that match follow in a card of their own, **Keybinds**, with
  the rows of the Keybinds page (35 §5) and, dimmed below the label, where
  they live ("Keybinds › View"). Commands without a shortcut are found, too.
  * A command matches when every typed word occurs in its label or its
    category, or when its **keys** are typed (35 §1): "cmd shift n" finds
    New folder. A whole shortcut finds only what has exactly these keys,
    modifiers alone find every shortcut with them. The keys in a row's hint
    ("Also ⌫") count. Matches in the label come first, then the canonical
    order.
  * A click on the shortcut records a new one right there; conflicts show as
    on the page. Afterwards the search field has the keyboard again, so Esc
    clears the search and doesn't close the window. The changed row stays
    until the query changes, even if it no longer matches.
  * Without a matching setting the Keybinds card stands alone; "No settings
    match." appears when there is neither.
* The results start at the top whenever the query changes.
* Every row of the General and Customization pages and the Keybinds page
  can be found. The index lives in `settings/search.rs`; a test fails when
  one of its titles no longer appears in the settings code. The shortcuts
  come from the registry of actions (`settings/keybind_search.rs`), so a new
  one needs no entry.
* The "Show <Name> in Favorites" switches are listed by the folder's
  standard name ("Show Home in Favorites" for the home folder); a test
  checks that every default Favorite has one.

### Card

* Full width, rounded, 1 px border, faint surface tint (~20 %). Header:
  semibold title + optional muted subtitle (below the title when it doesn't
  fit next to it, wrapped if needed); hairline; then rows separated by
  hairlines, each padded 16 × 12 px.
* Nothing sticks out of a card, down to the smallest window (600 px wide)
  and in every language: a row's control goes below its text when less than
  160 px would be left for the text, and buttons side by side wrap.

### Row types

* **Toggle row**: title (primary) + description (small, muted) on the left; a
  pill switch on the right (38 × 20 px, white 16 px knob; on = accent track,
  knob right; off = surface track, knob left). Clicking the switch flips the
  value.
* **Stepper row**: title + description; on the right a "−" button, the value
  label (40 px, centred), a "+" button (24 × 24 px buttons, surface, hover
  background).
* **Button row**: title + description; a button on the right.
* **Reset button**: hover-colour fill, border; on hover its border and text
  turn the destructive red (`#d9544f`). No confirmation dialog.

---

## 4. General page [core]

Header: "General" — how the explorer behaves and what the side panels show.

### 4.1 Explorer — "Navigation and the file list."

| Control | Type | Default | Effect |
|---|---|---|---|
| **Set up like Explorer or Finder** | button row | — | **Choose…** asks in the main window what the first start asked: folder tree, shortcuts, double-click and colours in one go (spec 40 F42) |
| **Language** | segments | Like macOS | "Like macOS (English)" names the language it stands for; then "English", "Deutsch" and every other language there is, in a second line if needed. Changes the whole interface at once (spec 42) |
| **Open Settings in a tab** | toggle | off | Settings opens as a main-window tab instead of its own window (⌘, switches to an existing Settings tab) |
| **Show ".." (up one level)** | toggle | on | List view shows a leading ".." row that navigates to the parent folder (never at `/`, never while filtering) |
| **Remember the view of every folder** | toggle | off | A folder opens the way it was last left: view, sort key and direction. Off: only folders chosen with "Remember This Folder's View" do, elsewhere the view stays with the tab (spec 40 F41) |
| **Default view** | segments | List | Icons, List, Columns, Gallery: how new tabs open, and folders without a view of their own while the toggle above is on |
| **Default sort order** | segments | None | What they are sorted by; the chosen key again reverses the order (▲ / ▼), as in the Sort By menu |
| **Keep folders on top** | toggle | off | Folders come before files for every sort key, also in the Sort By menus (spec 12) |
| **Remembered views** | button row | — | "N folders have their own view."; **Forget All…** forgets them after a confirmation. No button while there are none |
| **Text size** | stepper | 13 px (11–20) | Font size of file and folder names in List and Column view, the sidebar rows and the tab titles (1 px smaller); rows and tabs grow with it above 13 px (spec 12) |
| **Alternate row colors** | toggle | off | List view shades every second row; the colours follow the theme until picked in Customization › List Rows (spec 40 F39) |
| **Resize columns to fit filenames** | toggle | off | In Column view, each column gets as wide as its longest name (140–460 px) when it shows a folder; dragging a column's edge still works (spec 40 F35) |
| **Double-click to open folders** | toggle | off | A single click only selects a folder; double-click opens it (Finder-like). Off: a single click opens folders |
| **Return opens items** | toggle | off | Return enters the selected folder / opens the selected file. Off: Return renames (Finder-like); F2 always renames |
| **Open folders in NotFinder** | toggle | reflects the system | Makes NotFinder the default handler for folders (see below) |
| **Filter button** | toggle | on | Shows the always-visible "Filter" pill in each pane's bottom-right corner; "/" opens the filter either way |
| **Ask before moving to Trash** | toggle | off | Move to Trash shows a confirmation first, from every place it can be chosen (spec 20). Off: it acts at once and ⌘Z undoes it |
| **Sounds** | toggle | on | Plays Finder's sounds when items go to the Trash, are deleted, or are done copying or moving (spec 20 "Sounds"). macOS's own "Play user interface sound effects" switch silences them too |
| **Terminal mode** | toggle | off | Shows the command bar at the bottom of the window (terminal bar spec) |
| **Terminal history** | toggle | off | Shows the scrollback (typed commands and output) above the terminal input; otherwise only the input line |

**Open folders in NotFinder** [important]:

* Its state is read from the system (LaunchServices default role handler for
  the `public.folder` content type, all roles) once and cached; it is not a
  stored preference.
* Turning it on registers NotFinder's bundle id (`io.github.pendelinp.notfinder`)
  as the default handler for folders, so `open .` in Terminal and folders
  opened from other apps go to NotFinder; Finder itself keeps working.
  Turning it off hands folders back to Finder (`com.apple.finder`).
* On failure the description is replaced by a warning such as
  "⚠ Couldn't change the default folder app: macOS refused the change
  (error N)" and the switch keeps its old state.
* Not affected by "Reset General to Default".

### 4.2 Inspector — "The side panel that shows what you select."

| Control | Type | Default | Effect |
|---|---|---|---|
| **Preview** | toggle | off | Shows the inspector with a preview of the focused item; without one the next setting decides (32 §1). Also toggled by ⇧⌘P and ⇧Space in the file list; the description names the current shortcut, and none when there is none |
| **Keep open without a selection** | toggle | on | Without a focused item the inspector shows the current folder; off: it closes until an item is focused (32 §1) |
| **Preview folders** | toggle | on | Selecting a folder lists what is in it (32 §4.6); off: the inspector stays and shows only the folder's icon and its details. Column view and Gallery don't list folders anyway |
| **Preview in Column view** | toggle | on | Clicking/focusing a file in Column view shows its preview as the last column (32 §9). Also toggled by the same shortcut while the active tab is in Column view; the description names it likewise |
| **Preview page controls** | toggle | on | PDFs show every page in a continuous, zoomable scroll (local) or with ‹ › page arrows (remote); off: first page as a thumbnail |
| **Information** | toggle | off | Shows the focused item's details (kind, size, dates, dimensions, colour space, signature, tags) below the preview; nothing on its own |

### 4.3 Command Palette — "The ⌘P search and actions."

| Control | Type | Default | Effect |
|---|---|---|---|
| **Command palette history** | toggle | off | ⌘P keeps its own query history; ↑/↓ in the palette cycle through previous searches (30 §11) |
| **Search window opacity** | stepper + typable value | 92 % | Opacity of the palette panel, 20–100 % |
| live preview | — | — | A mock explorer backdrop with a miniature palette over it, repainting as the opacity changes |

**Search window opacity** details:

* "−" / "+" change the value by 1, clamped to 20–100; stepping also ends any
  typing in progress.
* Clicking the value turns it into a text field (accent border, caret,
  starts **empty**, "%" suffix). Up to 3 digits are accepted; every keystroke
  applies live (clamped to 20–100) so the preview updates as you type;
  ⌫ deletes a digit; Enter, Esc or Tab leave the field keeping what was typed
  (empty input keeps the previous value).
* Live preview: a 178 px tall box showing faux file rows (coloured icon
  chips and text bars on the theme background) under a miniature palette
  drawn exactly like the real one (surface at the chosen opacity, strong
  border, an input line "› Documents", a selected row and a plain row with
  folder chips and `~/…` subtitles, and a footer with "↩ Open" and
  "esc Close" hints).

### 4.4 Sidebar

| Control | Type | Default | Effect |
|---|---|---|---|
| **Sidebar groups** | toggle | off | Enables custom groups of files/folders in the sidebar (create via the sidebar's right-click menu, add items via their context menu) |
| **Show computers on the network** | toggle | on | Shows the Network section below Servers: the Macs, file servers, NAS drives and Windows PCs on the local network (spec 40 F34). Off: no section and no searching |
| **Waterfall folder tree** | toggle | off | Shows an expandable tree of the current folder's subfolders at the bottom of the sidebar |
| **Recent folders** | stepper | 3 | Number of recently visited folders listed in the sidebar's Recent Folders section, 0–12; 0 shows "Off" and hides the section |

### 4.5 Connections — "SFTP servers — browse remote hosts over SSH from the sidebar."

* **Use my ~/.ssh configuration** — toggle, default **on**. On: connect with
  the user's existing SSH keys, `~/.ssh/config` aliases and `known_hosts`;
  nothing is stored in the app. Off: use the private-key path configured per
  server. Changing it also records that the first-run SSH choice has been made
  (so the first-run prompt is not shown again).
* Then one row per saved server: its name, below it `sftp://user@host[:port]`
  (muted), and a **Remove** button (hover turns it red). Remove deletes the
  saved server immediately; if the server used password authentication, its
  password is also deleted from the Keychain.
* No saved servers: a muted hint explaining that servers are added from the
  sidebar's "Connect to Server…" by entering `sftp://user@host` or an SSH
  alias.

### 4.6 Script Actions — "Run your own shell scripts from the right-click menu."

* **Run script actions** — toggle, default **off**. Shows the user's
  executable scripts from the Scripts folder in the context menu for matching
  items and runs them with the selected paths. Turning it on creates the
  Scripts folder if needed (with a README and two sample scripts — see the
  script-actions spec).
* **Scripts folder** — button row. Description: "N script(s) loaded" (count
  of discovered scripts, singular/plural) and a pointer to the README.
  Button **Open Scripts Folder**: creates the folder if needed and opens it in
  a new NotFinder tab with the README selected (spec 26).

### 4.7 Software Update

(`28-updater.md` is the authority for checking, downloading and installing;
this is the Settings view of it.)

* One row. Left: "Version X.Y.Z (build)" where build is the short git commit
  hash baked in at compile time, or "dev" for local builds; below, a
  description: check GitHub for a newer release and install it in place (the
  app replaces itself and relaunches).
* Right: a status text and a button, driven by a shared update-check state
  (shared with the main window's update toast):

  | State | Status text | Button |
  |---|---|---|
  | Idle | — | **Check for Updates** |
  | Checking | "Checking…" | none |
  | Up to date | "You're up to date." | **Check Again** |
  | Available (vN) | "vN is available." (accent) | **Install & Relaunch** (accent fill, white text) |
  | Failed | "Couldn't reach GitHub — try again." | **Try Again** |
  | Installing (vN) | "Installing vN… the app will relaunch." | none |

* Check: queries the latest release tag of the GitHub repository
  (`PendelinP/NotFinder`) in the background; newer than the running version
  (numeric dot-separated comparison) → Available, otherwise Up to date; any
  failure → Failed.
* A check that finds a new version also makes the main window show its
  update toast, even if that version was dismissed there before.
* Install & Relaunch asks the main window to download, verify and install
  the update (updater spec); the update toast then shows progress.

### 4.8 Developer — "Diagnostics for checking performance."

* **Frame rate meter** — toggle, default **off**. Shows a live FPS readout in
  the top-right of the explorer window (8 px below the title strip, 12 px from
  the right): "N fps" on a dark pill, green at ≥ 55, yellow at ≥ 30, red
  below. N = frames rendered in the last second. While on, the window redraws
  continuously (costs some CPU — for checking smoothness only).

### 4.9 Reset General to Default

* Resets **every** preference in this file's preference set to its default
  (table in section 7), including the ones without a control on this page
  (sidebar collapsed, show hidden files, group by kind, first-run SSH choice).
* Does **not** touch: the default-folder-app registration, the remembered
  views of folders (spec 40 F41), saved SFTP servers, the Scripts folder, keybindings, theme/customisation.

---

## 5. Keybinds page [core]

Header: "Keybinds" — click a shortcut, then press the keys; ⌫ clears it,
Esc cancels. Full behaviour (list, recording, conflict banner, presets,
**Reset Shortcuts to Default**) is in `35-keybindings.md`.

---

## 6. Customization page [core]

Header: "Customization" — make NotFinder yours: palette, menus, app icon.
Sections and their behaviour are in `33-themes.md`:

* **Theme** — "Pick a starting palette, then fine-tune the colors below."
  (preset grid)
* **Colors** — Background, Sidebar (with Reset once a colour is picked), Text,
  Mouseover (hex + swatches)
* **List Rows** — Row color, Alternate row color (hex + swatches), Reset
  (spec 40 F39)
* **Menu** — live preview, Menu color, Letter color, Opacity (0–100 %, step
  10, default 100 %), Text size (9–24 px, step 1, default 14 px)
* **App Icon** — "The Dock icon." preview, Upload Background…, Reset, swatches
* **Icon Pack** — "Replace macOS file icons with your own image set."
* **Reset Customization to Default**

---

## 7. All preferences and defaults [core]

| Preference | Default | Where it is changed |
|---|---|---|
| Language | like macOS | General › Explorer |
| Open Settings in a tab | off | General › Explorer |
| Show ".." row | on | General › Explorer |
| Remember the view of every folder | off | General › Explorer |
| Default view and sort order | List, None | General › Explorer |
| Keep folders on top | off | General › Explorer, Sort By menus |
| Text size (lists, sidebar, tabs) | 13 px (11–20) | General › Explorer |
| Alternate row colors | off | General › Explorer |
| Double-click to open folders | off | General › Explorer |
| Return opens items | off | General › Explorer |
| Filter button | on | General › Explorer |
| Ask before moving to Trash | off | General › Explorer |
| Sounds | on | General › Explorer |
| Terminal mode | off | General › Explorer |
| Terminal history | off | General › Explorer |
| Terminal history height | 140 px (from 60) | drag the terminal bar's top edge (no own control, spec 16) |
| Preview | off | General › Inspector; ⇧⌘P (rebindable) in the file list |
| Keep open without a selection | on | General › Inspector |
| Preview folders | on | General › Inspector |
| Preview in Column view | on | General › Inspector; the same shortcut in Column view |
| Preview page controls (PDF) | on | General › Inspector |
| Information | off | General › Inspector |
| Command palette history | off | General › Command Palette |
| Search window (palette) opacity | 92 % (20–100) | General › Command Palette |
| Sidebar groups | off | General › Sidebar |
| Show computers on the network | on | General › Sidebar |
| Find Computers… clicked | no | set by the Network section's first row (no own control, spec 40 F34) |
| Waterfall folder tree | off | General › Sidebar |
| Recent folders shown | 3 (0–12) | General › Sidebar |
| Use my ~/.ssh configuration | on | General › Connections |
| First-run SSH choice made | no | set by the first-run prompt or the toggle above (no own control) |
| Run script actions | off | General › Script Actions |
| Frame rate meter | off | General › Developer |
| Sidebar collapsed to icon rail | off | View › Hide/Show Sidebar (no Settings control) |
| Show hidden files | off | ⇧⌘. (no Settings control) |
| Group List view by Kind | off | List view option (no Settings control); global for all tabs |

### Persistence and robustness

* Preferences are stored in `prefs.json` in
  `~/Library/Application Support/NotFinder/`; theme, row colours, menu
  style, app icon and icon pack in `theme.json` (or files next to it); keybindings in
  `keymap.json` (see ARCHITECTURE).
* Unknown fields are ignored and missing fields take their defaults; numeric
  values are clamped on load (palette opacity 20–100, recent folders ≤ 12,
  menu opacity 0–100, menu text size 9–24). A broken file falls back to
  defaults and is logged — never a crash.
* Every change is written immediately and broadcast to all windows (single
  setter per global, as in ARCHITECTURE).
