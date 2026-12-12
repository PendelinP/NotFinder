---
name: NotFinder
description: The file manager macOS forgot to ship. The website is the standard Mac app page, played straight.
colors:
  ground: "#ffffff"
  ground-soft: "#f5f5f7"
  raised: "#ffffff"
  ink: "#1d1d1f"
  ink-muted: "#6e6e73"
  hairline: "#d9d9de"
  hairline-soft: "#e8e8ed"
  chip: "#ececf0"
  chip-hover: "#e2e2e7"
  icon-violet: "#5a3ee8"
  icon-violet-deep: "#4b30d4"
  link-violet: "#5236e0"
  violet-wash: "rgba(90, 62, 232, 0.11)"
  keycap: "#ffffff"
  keycap-edge: "#cfcfd5"
  ground-dark: "#111113"
  ground-soft-dark: "#1b1b1e"
  raised-dark: "#232326"
  ink-dark: "#f5f5f7"
  ink-muted-dark: "#a1a1a6"
  hairline-dark: "rgba(255, 255, 255, 0.15)"
  hairline-soft-dark: "rgba(255, 255, 255, 0.09)"
  chip-dark: "rgba(255, 255, 255, 0.09)"
  chip-hover-dark: "rgba(255, 255, 255, 0.14)"
  icon-violet-dark: "#6a50ff"
  icon-violet-hover-dark: "#7b63ff"
  link-violet-dark: "#ab9cff"
  violet-wash-dark: "rgba(124, 102, 255, 0.2)"
  keycap-dark: "#2c2c2f"
  keycap-edge-dark: "#4a4a4f"
typography:
  display:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Display\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "clamp(42px, 5.5vw + 4px, 84px)"
    fontWeight: 700
    lineHeight: 1.02
    letterSpacing: "-0.038em"
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Display\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "clamp(34px, 3.2vw + 8px, 54px)"
    fontWeight: 700
    lineHeight: 1.06
    letterSpacing: "-0.032em"
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Display\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "19px"
    fontWeight: 650
    lineHeight: 1.3
    letterSpacing: "-0.018em"
  lead:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "clamp(18px, 1.2vw + 4px, 21px)"
    fontWeight: 400
    lineHeight: 1.45
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "17px"
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: "-0.011em"
  label:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "13.5px"
    fontWeight: 400
    lineHeight: 1.55
  mono:
    fontFamily: "ui-monospace, \"SF Mono\", SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "13.5px"
    fontWeight: 400
    lineHeight: 1.7
    letterSpacing: "0em"
rounded:
  key: "6px"
  row: "7px"
  segment: "8px"
  swatch: "9px"
  control: "10px"
  field: "11px"
  panel-sm: "12px"
  block: "16px"
  panel: "24px"
  pill: "999px"
  window: "0.8% / 1.2%"
spacing:
  gutter-mobile: "20px"
  gutter: "28px"
  wrap: "1120px"
  head-gap: "56px"
  split-gap: "72px"
  groups-top: "88px"
  section-mobile: "80px"
  section-tablet: "96px"
  section: "128px"
components:
  button-primary:
    backgroundColor: "{colors.icon-violet}"
    textColor: "{colors.ground}"
    rounded: "{rounded.pill}"
    padding: "0 20px"
    height: "44px"
  button-primary-hover:
    backgroundColor: "{colors.icon-violet-deep}"
  button-primary-lg:
    backgroundColor: "{colors.icon-violet}"
    textColor: "{colors.ground}"
    rounded: "{rounded.pill}"
    padding: "0 26px"
    height: "52px"
  button-quiet:
    backgroundColor: "{colors.chip}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 20px"
    height: "44px"
  button-quiet-hover:
    backgroundColor: "{colors.chip-hover}"
  segmented-control:
    backgroundColor: "{colors.chip}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    padding: "3px"
  segmented-control-selected:
    backgroundColor: "{colors.raised}"
    rounded: "{rounded.segment}"
    padding: "9px 18px"
  keycap:
    backgroundColor: "{colors.keycap}"
    textColor: "{colors.ink}"
    rounded: "{rounded.key}"
    padding: "0.02em 0.42em"
  filter-chip:
    backgroundColor: "{colors.chip}"
    textColor: "{colors.ink}"
    typography: "{typography.mono}"
    rounded: "{rounded.pill}"
    padding: "9px 13px"
  filter-chip-pressed:
    backgroundColor: "{colors.icon-violet}"
    textColor: "{colors.ground}"
  tag:
    backgroundColor: "{colors.chip}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "5px 11px"
  code-block:
    backgroundColor: "{colors.ground-soft}"
    textColor: "{colors.ink}"
    typography: "{typography.mono}"
    rounded: "{rounded.block}"
    padding: "18px 20px"
  feature-panel:
    backgroundColor: "{colors.raised}"
    rounded: "{rounded.panel}"
    padding: "48px"
---

# Design System: NotFinder

## Overview

**Creative North Star: "The Mac App Page, Played Straight"**

The website is the category standard for a Mac app, done at the craft level of Things 3, CleanShot X and Panic's Transmit. A white, calm page where the real app is the hero: big, tight SF Pro headlines, real screenshots in soft-shadowed window frames, and one violet taken from the app icon. It follows the visitor's Mac: white and #f5f5f7 grounds by day, near-black and graphite in dark mode, swapped entirely through custom properties under `prefers-color-scheme: dark`.

Structure comes from the Mac's own vocabulary rather than the web's: hairline rules instead of cards, a segmented control like the one in System Settings, keycaps for shortcuts, a sticky frosted nav bar. Sections alternate between the white ground and the soft tint, and each opens with a left-aligned headline and a muted sub; only the hero and the final call are centered.

It rejects the dark dev-tool launch template the site used before: near-black-only ground, gradient headlines, glowing card grids, stat rows.

**Key Characteristics:**
- System type only (SF Pro Display and Text, SF Mono); no web fonts.
- One accent, the icon violet, used only for actions, links and active states.
- Hairline-divided groups, tables and lists; one raised panel at most per section.
- Real app captures in window frames clipped to the window's own radius.
- Light and dark are equal citizens, driven by the visitor's system setting.

## Colors

A near-neutral Apple-grey palette with a single saturated violet that marks everything the visitor can act on.

### Primary
- **Icon Violet** (#5a3ee8 light, #6a50ff dark): Filled primary buttons, pressed filter chips, the selected theme swatch ring, the text caret and focus ring. Deepens to #4b30d4 on hover in light, lifts to #7b63ff in dark.
- **Link Violet** (#5236e0 light, #ab9cff dark): Inline links. Darker than the button fill in light for text contrast, much lighter in dark so links read on graphite.
- **Violet Wash** (rgba(90, 62, 232, 0.11) light, rgba(124, 102, 255, 0.2) dark): Text selection, filter-hit rows and the focus halo on the filter bar.

### Neutral
- **Ground** (#ffffff / #111113): The page and every untinted section.
- **Ground Soft** (#f5f5f7 / #1b1b1e): Alternating tinted sections, code blocks and the status note.
- **Raised** (#ffffff / #232326): The feature panel, the selected segment and the conflict-dialog sample.
- **Ink** (#1d1d1f / #f5f5f7): Headlines and body text.
- **Ink Muted** (#6e6e73 / #a1a1a6): Leads, subs, table labels, meta line, nav links, tick marks.
- **Hairline** (#d9d9de / white 15%) and **Hairline Soft** (#e8e8ed / white 9%): Group tops, table rows, key rows, the nav's scrolled border and the footer rule.
- **Chip** (#ececf0 / white 9%), hover #e2e2e7 / white 14%: Quiet buttons, tags, filter chips, the segmented track, step numbers.
- **Keycap** (#ffffff / #2c2c2f) with **Keycap Edge** (#cfcfd5 / #4a4a4f).

### Named Rules
**The One Violet Rule.** Violet is spent only on what can be clicked or is currently active: buttons, links, pressed chips, the selected swatch, the caret and focus. Headlines, icons in lists, dividers and decoration stay neutral.

**The Follow-the-Mac Rule.** Every color is a custom property with a dark counterpart in the `prefers-color-scheme: dark` block; a new color without both values is not done.

## Typography

**Display Font:** SF Pro Display through `-apple-system, BlinkMacSystemFont`, with Segoe UI, Roboto and Helvetica Neue as fallbacks.
**Body Font:** SF Pro Text through the same system stack.
**Mono Font:** SF Mono through `ui-monospace`, with Menlo and Consolas as fallbacks.

The Mac's own type, set large and tight at the top and plain and slightly tightened in running text. Headings balance their lines (`text-wrap: balance`).

### Hierarchy
- **Display** (700, 42px to 84px fluid, 1.02, -0.038em): The hero headline only, and the 404 headline.
- **Headline** (700, 34px to 54px fluid, 1.06, -0.032em): One per section.
- **Title** (650, 19px, 1.3, -0.018em): Group, step and table-row headings; 26px with -0.025em for the feature panel's heading, 18px in the translation table and promises list.
- **Lead** (400, 18px to 21px fluid, 1.45, muted): The hero lead. Section subs sit at 19px / 1.5 (17.5px on phones), muted, at most 640px wide.
- **Body** (400, 17px, 1.55, -0.011em; 16px on phones): Running text. Secondary copy steps down to 16px, 15.5px and 15px.
- **Label** (400 to 600, 12.5px to 14px): Meta line, nav links, footer, legal line, table column heads, counts.
- **Mono** (13.5px, 1.7 in code blocks; 500 at 13px in chips; 500 at 0.8em in keycaps): Code, filter queries and keys only, always at letter-spacing 0.

### Named Rules
**The Headline-Is-The-Opener Rule.** Each section opens straight on its headline. No eyebrow, kicker or small uppercase label sits above it.

## Layout

A single 1120px column (`--wrap`) with 28px gutters (20px under 640px). Sections breathe at 128px top and bottom, 96px under 1000px and 80px under 640px; `section-flush` drops the top padding when two white sections follow each other. Section heads sit 56px above their content (40px on phones) and cap at 720px.

Content pairs use a split grid of 5fr / 7fr (or 7fr / 5fr flipped) with a 72px gap; copy can stay sticky at 112px from the top beside a tall screenshot. Groups run three across with 64px row and 48px column gaps, 88px below the panel above them. Everything collapses to one column at 1000px (splits) and 760px (keys, steps, code).

The sticky nav is 56px high; anchors scroll with a 72px offset. Breakpoints: 1000px, 760px, 640px.

## Elevation & Depth

Mostly flat with tonal layering: tinted sections and chip fills separate content, and shadows are reserved for objects that are physically windows or raised controls.

**Shadow Vocabulary:**
- **Window shadow** (`0 2px 6px rgba(0,0,0,0.06), 0 28px 64px -20px rgba(0,0,0,0.32)` light; `0 2px 6px rgba(0,0,0,0.4), 0 32px 72px -18px rgba(0,0,0,0.8)` dark) with a 1px ring (black 6% / white 10%): screenshots and the theme mock.
- **Panel shadow** (`0 1px 2px rgba(0,0,0,0.04), 0 18px 48px -28px rgba(0,0,0,0.25)`): the one feature panel.
- **Segment shadow** (`0 1px 2px rgba(0,0,0,0.12), 0 0 0 0.5px rgba(0,0,0,0.06)`): the selected segment.
- **Icon glow** (`drop-shadow(0 10px 18px rgba(64,40,190,0.28))`): the 88px app icon in hero and final call.
- **Frosted nav**: 82% white (80% near-black) behind `saturate(180%) blur(20px)`.

### Named Rules
**The Only-Windows-Float Rule.** A soft shadow means "this is a window or a raised control". Text groups, tables and lists never get one; they get a hairline.

## Shapes

Rounded but not soft: fully pill-shaped buttons, chips and tags (999px); Settings-like controls at 10px with 8px segments; fields and lists at 11px with 7px rows; code and status blocks at 16px; the feature panel at 24px (20px on phones); keycaps at 6px with a 2px bottom edge. Screenshots are clipped with a percentage radius (0.8% / 1.2%) so the frame matches the captured window's own corners at every width; the cropped palette strip uses 10px top corners and a bottom fade mask.

## Components

### Buttons
Pills in two weights. **Primary** is Icon Violet with white 600-weight 15px text, 44px high (52px / 17px large, 32px / 13.5px small); hover deepens the violet, active scales to 0.98. **Quiet** uses the chip fill and ink text for secondary actions (View on GitHub, Browse ideas). The hero and final call pair one large Primary with one large Quiet; on phones hero buttons go full width.

### Navigation
Sticky, frosted, 56px: brand (20px icon, 650 17px wordmark), muted 14px links, then a round GitHub icon button and a small Primary Download. A Hairline Soft bottom border appears only once the page scrolls. Links hide under 1000px.

### Screenshot Frame (signature)
Real captures inside `.shot`, clipped to the window radius with ring plus window shadow; the hero shot rises into the bottom of the first viewport at up to 1200px wide. The **screenshot strip** shows only the top of a capture at a readable size, fading out at 78%.

### Hairline Groups and Tables
Groups, steps and promises start with a 1px Hairline top and 24px to 26px of padding; content is a Title, a muted line, then tick lists (17px muted check masks), tags or a definition list. The translation table puts the Explorer habit (muted, 36% wide) beside the NotFinder answer, rows split by Hairline; on phones it stacks with the answer first and an "Instead of:" prefix.

### Segmented Control
A 3px-padded chip track at 10px radius; segments are 500 14px, the selected one Raised, 600 weight with the segment shadow. Full width on phones.

### Keycaps and Key Rows
`kbd` in SF Mono 500 at 0.8em on the Keycap fill with a 2px bottom border. Key rows are two columns separated by Hairline Soft rules, the action left and keys right-aligned and muted.

### Filter Demo
A Raised 24px panel: copy and mono filter chips on the left (pressed chip turns Icon Violet), a live filter bar with violet outline, wash halo and blinking violet caret on the right, over a list whose hits take the wash and misses collapse.

### Code Blocks
Ground Soft, 16px radius, a 600 14px header with a Hairline Soft rule and a 32px icon copy button, then 13.5px mono with muted comments.

### Theme Mock
A 12px-radius app window rendered in HTML with its own `--m-*` palette, recolored by 30 swatch buttons (9px squares with an accent dot; selected gets a 2px ground gap and 2px violet ring). Theme changes animate colors over 0.35s, never on first paint.

## Do's and Don'ts

### Do:
- **Do** keep every color as a custom property with a light value in `:root` and a dark value in the `prefers-color-scheme: dark` block.
- **Do** use Icon Violet (#5a3ee8 / #6a50ff) only for actions, links and active states; use Link Violet (#5236e0 / #ab9cff) for inline links.
- **Do** separate content with 1px hairlines (#d9d9de / #e8e8ed) and alternating Ground Soft (#f5f5f7) sections.
- **Do** show the real app: captures in `.shot` frames clipped to the window radius (0.8% / 1.2%) with the window shadow.
- **Do** set shortcuts as keycaps and use the system font stack for everything.
- **Do** open each section with its headline (700, -0.032em) and a muted sub of at most 640px.
- **Do** honor `prefers-reduced-motion`: transitions and the caret blink switch off.

### Don't:
- **Don't** put an eyebrow, kicker or small uppercase label above a headline.
- **Don't** build card grids; groups are hairline-topped columns, and one raised panel per section is the ceiling.
- **Don't** use gradient text, glows on type or a stat row.
- **Don't** use violet for headings, icons in lists, dividers or decoration.
- **Don't** load web fonts or swap SF Pro for a display face.
- **Don't** shadow text groups, tables or lists; shadows belong to windows and raised controls.
- **Don't** return to the near-black-only dev-tool look; dark mode is the visitor's choice, not the default.
