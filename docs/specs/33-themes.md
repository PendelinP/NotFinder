# 33 — Themes, menu style, app icon and icon packs

Behavioural spec for NotFinder's colour theme model, the built-in presets,
per-colour customisation, pop-up menu styling, the Dock icon background and
icon packs. All of these live on Settings › Customization (see 34 for the
page structure).

Crate: `nf-theme` (plain RGBA model, presets, derivation, persistence);
bridge in `theme.rs`; Dock icon call in `nf-macos`.

---

## 1. Theme model [core]

### Behaviour

* A theme is exactly **11 opaque colours** (24-bit RGB). Every themed pixel
  in the app comes from one of these roles, sometimes with an alpha applied
  at the use site (noted below).
* Changing the theme applies **live** to every open window (main window,
  Settings window, Settings tab) without restart, and is persisted
  immediately.

### Roles and what they paint

| Role | Paints |
|---|---|
| **Background** | Main window background, the slim title strip behind the traffic lights, file list background, status bar, text/Markdown/CSV preview panels, editable value fields in Settings, the shortcut-reference filter field |
| **Sidebar** | Sidebar with the Drop Stack; and the **areas like it**: tab strip and path bar, Settings navigation rail, inspector panel, Column-view preview column, Gallery-view strip, terminal bar, places in the folder picker |
| **Surface** | Elevated surfaces: pop-up menus (default menu colour follows it), command palette (with the user's palette opacity), dialogs (Get Info, shortcut reference, confirmations), filter box (~95 %) and filter pill (~90 %), Settings cards (faint ~20 % tint), secondary buttons, stepper buttons, hex fields, the "off" track of toggle switches, the active Settings rail tab, CSV header row |
| **Hover** | Background behind hovered rows, buttons and menu items ("Mouseover"); also the resting fill of some secondary buttons (Reset, Remove) and key chips |
| **Selected** | Selected rows (list, icons, columns, palette, menu keyboard highlight), pressed buttons, the highlighted ⌘K action |
| **Border** | Hairlines: pane/inspector edges, card borders and row dividers in Settings, column separators, table grid lines, Markdown rules, swatch outlines |
| **Strong border** | Heavier dividers: palette outline and its internal separators, menu outlines and separators, dialog outlines, filter pill outline, Markdown quote bar |
| **Text** | Primary text and text carets; also the base of faint tints (scrollbar thumbs ~20–40 %, code-block and PDF-view backgrounds ~6 %, alternate List view rows 5 %, spec 40 F39) |
| **Muted text** | Secondary text: Kind/Date/Size columns, sidebar names and section headers, List view column titles, the path in the title strip, palette subtitles, Settings row descriptions, status bar summary, hints and notes ("Folder is empty", palette footer), labels of details, line numbers, "Unbound" |
| **Dim text** | Only what nobody has to read: placeholders, disabled buttons, symbols (triangles, ✕, ⏏, "/" and "›", inactive rail glyphs), days of other months, and the breadcrumb's forward tail (spec 14) |
| **Accent** | Folder names in listings, prompt glyph `›` and carets of focus, focused/active borders (filter box, recording chip, editing fields, selected preset/swatch), the active pane's tab top border when split, toggle "on" track, palette match highlights, Markdown links, text-selection highlight (~40 %), drop-target tint (~13–20 %), update and notice toasts, inspector grip (tinted) |

Text that people need to read uses muted, not dim text, however small or
unimportant it is ([#108](https://github.com/PendelinP/NotFinder/issues/108)).
`dim_text_is_not_for_reading` in `theme.rs` lists the places that may use dim
text. Muted text has a contrast of at least 4.5:1 (WCAG AA) on the background,
the sidebar, surfaces and hovered rows in all of NotFinder's own themes and in
every new preset, in the two default themes also on selected rows. Some
palettes by others have a fainter muted text and stay below it
(`only_themes_by_others_have_faint_text` in `nf-theme` lists them); "Increase
contrast" (§9) makes them readable too.

### Fixed (non-theme) colours

| Colour | Use |
|---|---|
| `#ffffff` | Text/glyphs on accent-filled elements; toggle knob; PDF page background |
| `#ef4444` | Errors: invalid rename border and message, keybinding conflict marks, error toasts |
| `#d9544f` | Destructive hover: Remove / Reset buttons turn this colour (border + text) on hover |
| black ~20 % | Command-palette backdrop |
| black ~40 % | Modal dialog backdrop |
| black ~67–70 % | PDF zoom/pager pills (white text); FPS meter background |
| `#000000` | Video slot behind the native player |
| `#4ade80` / `#facc15` / `#f87171` | FPS meter: ≥ 55 fps / ≥ 30 fps / below |

### Settings/persistence

* The 11 colours are persisted (in `theme.json`). A missing, unreadable or
  incomplete file (any role missing or not a valid colour) falls back to the
  default preset — never crash.
* Default theme: **NotFinder Dark** (preset 1).

---

## 2. Built-in presets [core]

### Behaviour

* 28 presets, shown in this order as a wrap-around grid of cards on
  Settings › Customization › Theme.
* Clicking a card replaces **all 11 roles** with the preset's values, live.
* A card is outlined in the accent colour when the current theme equals that
  preset **exactly** (all 11 values). After any single-colour customisation
  no card is highlighted.
* Card: 150 px wide, rounded, filled with the preset's **background**,
  showing four 14 px dots (the preset's sidebar, surface, accent and text
  colours) and the preset name in the preset's **text** colour. Border: the
  current theme's border colour, accent on hover or when selected.

### Derivation rules (how the generated presets were built)

Presets 1–5 are hand-tuned. Presets 6–28 are generated from three colours
(background, text, accent). "Scale by k" multiplies each of R, G, B by k,
rounds down, and clamps to 255. "Lighten by p %" moves each of R, G, B p %
of the way to 255 (adds p % of 255 − value), rounding down.

| Role | Dark presets | Light presets |
|---|---|---|
| Sidebar | background × 0.80 | background × 0.95 |
| Surface | background × 1.50 | background × 0.90 |
| Hover | background × 1.30 | background × 0.93 |
| Selected | background × 1.90 | background × 0.84 |
| Border | background × 1.40 | background × 0.88 |
| Strong border | background × 2.00 | background × 0.80 |
| Muted text | text × 0.70 | text lightened by 25 % (Mint, Sky, Lavender: 15 %) |
| Dim text | text × 0.50 | text lightened by 45 % |

Light presets lighten their text instead of scaling it: scaling barely
changes near-black text, so GitHub Light's muted and dim text used to look
like plain text (the breadcrumb's forward tail, spec 14, read as "here").
With 25 % / 45 % the light presets keep their three text levels about as far
apart as the dark ones do. A theme saved with the old scaled values (text ×
1.30 / × 1.60) of a light preset loads with the new ones.

Mint, Sky and Lavender are NotFinder's own, so their muted text is strong
enough for 4.5:1 everywhere (§1); so is that of NotFinder Dark (`#9d9da5`) and
Finder Light (`#66666b`). Palettes by others, such as Solarized, keep their
colours. A theme saved with the fainter muted text these five had before loads
with the new one.

The table below lists the resulting values; implement them as literal data.

### Preset colours

| # | Preset | Base | Background | Sidebar | Surface | Hover | Selected | Border | Strong border | Text | Muted text | Dim text | Accent |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | NotFinder Dark | dark | `#1e1e22` | `#17171a` | `#2f2f3a` | `#2a2a30` | `#33334a` | `#303036` | `#3a3a44` | `#f0f0f4` | `#9d9da5` | `#6b6b73` | `#7aa2f7` |
| 2 | Catppuccin Mocha | dark | `#1e1e2e` | `#181825` | `#313244` | `#2a2b3c` | `#45475a` | `#313244` | `#45475a` | `#cdd6f4` | `#a6adc8` | `#6c7086` | `#89b4fa` |
| 3 | Catppuccin Macchiato | dark | `#24273a` | `#1e2030` | `#363a4f` | `#2e3148` | `#494d64` | `#363a4f` | `#494d64` | `#cad3f5` | `#a5adcb` | `#6e738d` | `#8aadf4` |
| 4 | Catppuccin Frappé | dark | `#303446` | `#292c3c` | `#414559` | `#3a3e52` | `#51576d` | `#414559` | `#51576d` | `#c6d0f5` | `#a5adce` | `#737994` | `#8caaee` |
| 5 | Catppuccin Latte | light | `#eff1f5` | `#e6e9ef` | `#ccd0da` | `#dce0e8` | `#bcc0cc` | `#ccd0da` | `#bcc0cc` | `#4c4f69` | `#6c6f85` | `#9ca0b0` | `#1e66f5` |
| 6 | Dracula | dark | `#282a36` | `#20212b` | `#3c3f51` | `#343646` | `#4c4f66` | `#383a4b` | `#50546c` | `#f8f8f2` | `#adada9` | `#7c7c79` | `#bd93f9` |
| 7 | Nord | dark | `#2e3440` | `#242933` | `#454e60` | `#3b4353` | `#576279` | `#404859` | `#5c6880` | `#e5e9f0` | `#a0a3a8` | `#727478` | `#88c0d0` |
| 8 | Tokyo Night | dark | `#1a1b26` | `#14151e` | `#272839` | `#212331` | `#313348` | `#242535` | `#34364c` | `#c0caf5` | `#868dab` | `#60657a` | `#7aa2f7` |
| 9 | Gruvbox Dark | dark | `#282828` | `#202020` | `#3c3c3c` | `#343434` | `#4c4c4c` | `#383838` | `#505050` | `#ebdbb2` | `#a4997c` | `#756d59` | `#fe8019` |
| 10 | One Dark | dark | `#282c34` | `#202329` | `#3c424e` | `#343943` | `#4c5362` | `#383d48` | `#505868` | `#abb2bf` | `#777c85` | `#55595f` | `#61afef` |
| 11 | Solarized Dark | dark | `#002b36` | `#00222b` | `#004051` | `#003746` | `#005166` | `#003c4b` | `#00566c` | `#93a1a1` | `#667070` | `#495050` | `#268bd2` |
| 12 | Monokai | dark | `#272822` | `#1f201b` | `#3a3c33` | `#32342c` | `#4a4c40` | `#36382f` | `#4e5044` | `#f8f8f2` | `#adada9` | `#7c7c79` | `#a6e22e` |
| 13 | Everforest | dark | `#2d353b` | `#242a2f` | `#434f58` | `#3a444c` | `#556470` | `#3f4a52` | `#5a6a76` | `#d3c6aa` | `#938a77` | `#696355` | `#a7c080` |
| 14 | Rosé Pine | dark | `#191724` | `#14121c` | `#252236` | `#201d2e` | `#2f2b44` | `#232032` | `#322e48` | `#e0def4` | `#9c9baa` | `#706f7a` | `#eb6f92` |
| 15 | Forest | dark | `#10211a` | `#0c1a14` | `#183127` | `#142a21` | `#1e3e31` | `#162e24` | `#204234` | `#d6f5e3` | `#95ab9e` | `#6b7a71` | `#4ade80` |
| 16 | Crimson | dark | `#211315` | `#1a0f10` | `#311c1f` | `#2a181b` | `#3e2427` | `#2e1a1d` | `#42262a` | `#f8dcdc` | `#ad9a9a` | `#7c6e6e` | `#f87171` |
| 17 | Ocean | dark | `#0e1a26` | `#0b141e` | `#152739` | `#122131` | `#1a3148` | `#132435` | `#1c344c` | `#d6ecff` | `#95a5b2` | `#6b767f` | `#38bdf8` |
| 18 | Grape | dark | `#1a1326` | `#140f1e` | `#271c39` | `#211831` | `#312448` | `#241a35` | `#34264c` | `#ece0f8` | `#a59cad` | `#76707c` | `#c084fc` |
| 19 | Amber | dark | `#221a10` | `#1b140c` | `#332718` | `#2c2114` | `#40311e` | `#2f2416` | `#443420` | `#f8ecd6` | `#ada595` | `#7c766b` | `#fbbf24` |
| 20 | Rose | dark | `#241620` | `#1c1119` | `#362130` | `#2e1c29` | `#44293c` | `#321e2c` | `#482c40` | `#f8dcee` | `#ad9aa6` | `#7c6e77` | `#f472b6` |
| 21 | Teal | dark | `#0e201e` | `#0b1918` | `#15302d` | `#122927` | `#1a3c39` | `#132c2a` | `#1c403c` | `#d6f5f0` | `#95aba8` | `#6b7a78` | `#2dd4bf` |
| 22 | Sunset | dark | `#241712` | `#1c120e` | `#36221b` | `#2e1d17` | `#442b22` | `#322019` | `#482e24` | `#fae5d8` | `#afa097` | `#7d726c` | `#fb7185` |
| 23 | Solarized Light | light | `#fdf6e3` | `#f0e9d7` | `#e3ddcc` | `#ebe4d3` | `#d4cebe` | `#ded8c7` | `#cac4b5` | `#586e75` | `#819297` | `#a3afb3` | `#268bd2` |
| 24 | GitHub Light | light | `#ffffff` | `#f2f2f2` | `#e5e5e5` | `#ededed` | `#d6d6d6` | `#e0e0e0` | `#cccccc` | `#24292f` | `#5a5e63` | `#86898c` | `#0969da` |
| 25 | Rosé Pine Dawn | light | `#faf4ed` | `#ede7e1` | `#e1dbd5` | `#e8e2dc` | `#d2ccc7` | `#dcd6d0` | `#c8c3bd` | `#575279` | `#817d9a` | `#a29fb5` | `#d7827e` |
| 26 | Mint | light | `#f0faf4` | `#e4ede7` | `#d8e1db` | `#dfe8e2` | `#c9d2cc` | `#d3dcd6` | `#c0c8c3` | `#14532d` | `#376c4c` | `#7da08b` | `#16a34a` |
| 27 | Sky | light | `#eff6ff` | `#e3e9f2` | `#d7dde5` | `#dee4ed` | `#c8ced6` | `#d2d8e0` | `#bfc4cc` | `#1e3a5f` | `#3f5777` | `#8392a7` | `#2563eb` |
| 28 | Lavender | light | `#f6f2fe` | `#e9e5f1` | `#ddd9e4` | `#e4e1ec` | `#cecbd5` | `#d8d4df` | `#c4c1cb` | `#4c3a66` | `#66577c` | `#9c92aa` | `#8b5cf6` |

Groups as shown in the grid: 1–5 signature/Catppuccin, 6–14 popular dark
palettes, 15–22 bold single-hue darks, 23–28 light themes.

---

## 3. Per-colour customisation [core]

### Behaviour

* Settings › Customization › **Colors** ("Core interface colors…") offers
  four editable colours, each as a block: title + one-line description on the
  left, a **hex field** on the right, and a **swatch grid** below.
  * **Background** — main window and file list.
  * **Sidebar** — the sidebar, and the areas like it (§1) unless they are
    switched off, see below.
  * **Text** — primary text.
  * **Mouseover** — the hover highlight (the Hover role).
* Editing one role changes **only that role**; the other roles (e.g. Surface)
  are not re-derived.
* Every change applies live and is persisted immediately; after one of
  Background, Text or Mouseover the theme no longer equals any preset (no card
  highlighted).

### Sidebar colour

Asked for in [#107](https://github.com/PendelinP/NotFinder/issues/107): a white
sidebar next to the white file list, as in Windows Explorer.

* The picked colour lies **on top of the theme**, like the row colours of
  spec 40 F39: the theme and its highlighted card stay as they are, and
  choosing another preset keeps the colour.
* **Light and dark themes each keep their own.** A pick counts for all themes
  as light or dark as the current one (spec 40 F16), so "Match macOS
  appearance" never puts a white sidebar behind light text, and the colour is
  back when the appearance is. While that switch is on, a note in the card says
  that the other three colours are replaced and this one stays.
* **Reset**, next to the hex field, goes back to the theme's colour, for light
  or dark themes only. It is there only while a colour is picked.
* **Tabs, path bar and inspector too**, a switch below the swatches, is also
  there only while a colour is picked. It is on by default. Off, only the
  sidebar has the picked colour, also when it is folded to a strip; all areas
  like it (§1) keep the theme's. There is one switch for light and dark themes,
  and Reset leaves it as it is.
* Highlights on the sidebar's colour (current and hovered items, the active
  tab, the selected view button) keep the theme's colours. One that can't be
  told from the picked colour becomes 8 % of the text colour over it.
* In code, the areas like the sidebar take the roles `panel`, `panel_hover` and
  `panel_current`, or `tab_…` for tabs and path bar, never `sidebar`:
  `only_the_sidebar_is_painted_in_its_colour` in `theme.rs` checks it.
* Text does not adapt to the picked colour, just as with Background, except
  with "Increase contrast" (§9).
* `theme.json`: `sidebar_color` with `light` and `dark`; `null`, a missing or
  an unreadable one follows the theme. `only_sidebar` in it is `true` while the
  switch is off; a missing or an unreadable one counts as `false`, so a colour
  picked before there was a switch stays where it was.

### Swatch grid

* 85 swatches, 22 × 22 px, rounded, in this order:
  * a 13-step grey ramp from black to white (value i/12 × 255, rounded);
  * then 12 hues (0°, 30°, …, 330°), each with six lightness levels 18 %,
    30 %, 42 %, 55 %, 68 %, 82 % at 65 % saturation (HSL → RGB, rounded).
* Clicking a swatch sets the role to that colour. The swatch equal to the
  role's current value has an accent border; others a border-colour outline
  (accent on hover).

### Hex field

* Shows `#rrggbb` (lowercase) of the current value.
* Click to edit: the field gets an accent border, starts **empty**, shows the
  typed digits with a caret (`#ab│`). Only hex digits are accepted, at most
  6, stored lowercase; ⌫ deletes the last digit.
* **Enter** applies the typed value; **Esc** cancels. Keys typed into the
  field never reach the file browser (relevant in Settings-as-a-tab).
* NotFinder rule for short input: accept 6 digits, or 3 digits expanded CSS
  style (`fa3` → `#ffaa33`); other lengths are rejected (the field stays in
  edit mode and flashes the error colour). This deliberately differs from
  treating short input as a plain number.

---

## 4. Pop-up menu style [important]

### Behaviour

* Customises the look of NotFinder's own pop-up menus: right-click context
  menus, the sidebar's menus, dropdowns such as the sort menu.
* Section **Menu**: a live sample menu (min 200 px wide, items "Open",
  "Rename", "Add to Bookmarks", separator, "Move to Trash") next to a caption
  explaining it is a live preview; then:
  * **Menu color** — menu background: hex field + swatch grid;
  * **Letter color** — menu text: hex field + swatch grid;
  * **Opacity** — background opacity, stepper −/+ in steps of **10 %**, range
    **0–100 %**, default **100 %**;
  * **Text size** — menu font size, stepper −/+ in steps of **1 px**, range
    **9–24 px**, default **14 px**.
* **Follow-the-theme rule**: until the user picks a menu colour (swatch or
  hex for either Menu color or Letter color), the menu background equals the
  theme's **Surface** and the menu text equals the theme's **Text**, and they
  keep following the theme when it changes (so a light theme gets light
  menus). Once the user picks a menu colour, both menu colours become custom
  and stop following the theme. Opacity and size are always user values.
* Menus always use the theme's strong border for outline and separators and
  a large shadow.
* Headings and the fixed keys next to an entry are 45 % of the text colour over
  the menu's, or more if it takes more for 4.5:1. Disabled entries are 45 %.

### Settings/persistence

* Persisted: menu background, menu text, opacity, font size, and whether the
  colours are custom. Unreadable values fall back per field (opacity clamped
  to 0–100, size to 9–24). On launch, non-custom colours are re-derived from
  the loaded theme.

---

## 5. App (Dock) icon background [nice]

### Behaviour

* Section **App Icon**: an 80 × 80 live preview of the icon, a short hint
  ("pick a colour below or upload an image; PNG or JPG, square looks best"),
  buttons **Upload Background…** and **Reset**, then the same 85-swatch grid.
* Three modes:
  * **Default** — the bundle's own icon is used untouched.
  * **Colour** — the icon's light background is recoloured.
  * **Image** — the icon's background is filled with a user image.
* Recolouring keeps the exact shape, margin, corner radius and logo of the
  bundled base icon artwork (a light rounded square with the folder logo):
  * a base pixel counts as **background** if it is not fully transparent, its
    brightest channel is ≥ 200 and (brightest − darkest channel) ≤ 26 (light
    and unsaturated); every other pixel (the saturated logo, the transparent
    margin) is left untouched;
  * Colour mode: each background pixel becomes the chosen colour multiplied by
    that pixel's brightness (brightest channel ÷ 255), keeping the base's
    subtle gradient and its alpha;
  * Image mode: the image is scaled to **cover** the icon (aspect preserved,
    high-quality Lanczos resampling) and each background pixel takes the
    image pixel at the same position, keeping the base pixel's alpha.
  * *Implementation note:* NotFinder's actual artwork (`assets/logo.png`) is a
    white folder and a warm slash on a **violet** squircle, so the rule is
    adapted: a pixel is background when it is not fully transparent, blue is
    its strongest channel and (brightest − darkest channel) > 26 (the cool,
    saturated squircle). Colour mode scales the colour by each pixel's
    brightest channel relative to the brightest background pixel, so the
    lightest corner gets exactly the chosen colour (`nf_theme::app_icon`).
* The composed icon is set as the running app's Dock / ⌘-Tab icon via
  `NSApplication`'s application icon image, immediately and again at every
  launch. (It affects the running app; when NotFinder is not running, macOS
  shows the bundle icon.)
* Swatch click → Colour mode with that colour (its swatch outlined in
  accent). **Upload Background…** opens NotFinder's picker (spec 40 F31) in
  file mode ("Choose Background Image", from Pictures, or home without it;
  folders and PNG/JPG files); the chosen image is **copied** into the app support
  folder (keeping its extension) so it survives the original being moved, and
  Image mode is applied. **Reset** → Default.

### Settings/persistence

* Persisted: the mode and the colour or stored image path. A stored image that
  no longer exists at launch falls back to Default.

---

## 6. Icon packs [nice]

### Behaviour

* Section **Icon Pack**: status line "Current pack: <folder name>" or "Using
  macOS icons"; buttons **Choose Folder…** (NotFinder's folder picker, spec 40
  F31, "Choose Icon Pack", opened at the current pack or home)
  and **Use macOS icons**; a dim note explaining the naming scheme.
* A pack is a folder of images that override the macOS icons:
  * `folder.<img>` — every folder;
  * `file.<img>` — the generic file icon (files with no extension, or whose
    extension has no pack image and no macOS icon yet);
  * `<extension>.<img>` — per file extension, lowercase (`pdf.png`,
    `png.png`, `rs.png`);
  * sidebar locations by slug: `applications`, `desktop`, `documents`,
    `downloads`, `pictures`, `music`, `movies`, `home`, `computer`.
  * `<img>` may be `png`, `jpg`, `jpeg`, `gif`, `tiff`, `bmp`, `webp`, tried in
    that order; the first existing file wins. PNG with transparency works best.
* Pack images are decoded off the main thread and resized to **128 × 128**
  (stretched to square; supply square images), or up to 256 × 256 for large
  icons in Icon view — crisp in Icons/Gallery and cleanly downscaled to 16 px
  in lists.
* Keys without a pack image keep the real macOS icon (fetched through
  `NSWorkspace`).
* Applying or clearing a pack clears the icon cache and rebuilds all icons
  (base folder/file icons, sidebar icons, mounted volume and cloud icons,
  then the visible folders' type icons) live.

### Settings/persistence

* Persisted: the pack folder path. If the folder no longer exists at launch,
  macOS icons are used.

---

## 7. Syntax highlighting follows the theme [important]

* Code previews use a dark highlight palette when the theme background is
  dark (perceived luminance < 128) and a light one otherwise (details in
  32 §4.3). Switching between a light and dark theme affects previews built
  afterwards.

---

## 8. Reset and import/export

* **Reset Customization to Default** [core] (bottom of the page; hover turns
  it red): theme → NotFinder Dark; sidebar and row colours → the theme's; menu
  style → defaults (follows theme, 100 % opacity, 14 px); app icon → Default;
  icon pack → none; Match macOS appearance → on with its default presets (spec
  40 F24), so on a Mac in light mode the light preset applies at once. Takes
  effect immediately; no confirmation.
* **Import/export** [nice, NotFinder addition]: there is no theme
  import/export UI. Optional later: "Export Theme…" writes the 11 colours
  (plus menu style) to a JSON file; "Import Theme…" reads one and applies it,
  rejecting files without all 11 valid colours.

---

## 9. Increase contrast [important]

macOS has a switch for people who can't read faint text: System Settings ›
Accessibility › Display › **Increase contrast**. NotFinder follows it, also
while it is running, in every window at once
([#108](https://github.com/PendelinP/NotFinder/issues/108)).

### Behaviour

While it is on, NotFinder paints with stronger colours than the theme's. Every
colour moves only as far as it has to, text towards white in dark themes and
towards black in light ones:

| Colour | Contrast, at least |
|---|---|
| Dim text, accent, red | 4.5:1 (WCAG AA) |
| Muted text | 7:1 (WCAG AAA) |
| Text | 10:1, or white or black where that is out of reach |
| Strong border | 3:1 |
| Border | 2:1 |

* That counts for text on everything it can stand on: background, sidebar,
  surfaces, hovered rows, and the plain and alternate rows of List view. On
  selected rows, text and muted text keep 4.5:1; the selection gets a bit
  darker (in light themes lighter) if it has to.
* It holds in **every theme**, palettes by others included, and with every
  colour the user picked: sidebar, rows, menu, background, text and mouseover.
* **Backgrounds stay**, unless one is so close to medium grey that even white
  or black would have less than 8:1 on it, such as a picked sidebar in a medium
  blue. It then gets darker or lighter until they do.
* The levels stay apart, so the breadcrumb's forward tail is still clearly
  fainter than the way to the current folder (spec 14).
* Text on the accent (buttons, switches, the highlighted menu entry) is black
  in dark themes, because the accent is a light colour there.
* **Menus and the command palette are opaque**, whatever opacity is set: macOS
  turns transparency off together with this switch.
* **Nothing is saved.** Settings shows the chosen colours, the theme's card
  stays highlighted, and with the switch off everything is as before.
* Not affected: what may be faint for a reason (disabled buttons, hidden
  files), the colours of code in previews (§7), icons.

There is no setting for it in NotFinder.
