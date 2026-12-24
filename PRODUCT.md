# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Two groups, weighted equally:

- **Windows switchers**: people who recently moved to a Mac and miss Windows Explorer. They want cut and paste, a folder tree, "This PC"-style drives, Explorer's keyboard shortcuts and plugging in an Android phone to copy photos.
- **Mac power users who outgrew Finder**: long-time Mac users who want tabs, split panes, fast search, folder sizes, a disk usage map, SFTP and keyboard-driven work.

On the website, both arrive to decide whether NotFinder is worth downloading. Neither group should read as an afterthought.

## Product Purpose

NotFinder is a free, open source (MIT) file manager for macOS: "the file manager macOS forgot to ship." It replaces Finder for people who need more from a file manager.

The website (notfinder.app) is in scope for design work. Its job is to get visitors to **download the app**. A second goal is to invite feature ideas and pull requests from the community; that path stays visible but sits below the download.

The app itself is out of scope for Impeccable: it is a native GPUI (Metal) app written in Rust, not a web page.

## Positioning

- Native and GPU-rendered (GPUI on Metal), with no Electron and no web view. Lists of 100,000 items scroll as smoothly as 10.
- A first-class **Windows Explorer keymap preset** and Explorer-style features (folder tree, Devices section, cut and paste, Replace / Keep Both / Skip dialog), built for Windows switchers.
- Open source and community-driven: every feature idea gets an answer, and 👍 reactions on issues decide what gets built next.

## Operating Context

- Visitors arrive from GitHub, the README, or links that name NotFinder.
- Download is a single `.dmg` from GitHub releases at a stable URL: `https://github.com/PendelinP/NotFinder/releases/latest/download/NotFinder.dmg`.
- The app is a universal build (Apple Silicon and Intel) for macOS 12 or later, signed with a Developer ID, notarized, and self-updating.

## Capabilities and Constraints

- **Site stack:** plain HTML, CSS and a little JavaScript in `website/public/`, with no build step. Served by Cloudflare Workers as static assets (`website/wrangler.jsonc`) on notfinder.app only.
- **Content Security Policy** (`website/public/_headers`): scripts, styles and fonts come from the site itself only (`'self'`). No third-party scripts, stylesheets, web fonts or inline styles unless the policy changes. `connect-src` also allows `https://api.github.com`, which `main.js` uses to read the latest release.
- **Interactive parts** in `main.js`: theme preview, filter demo, keymap toggle and copy buttons.
- **Preview locally:** `cd website/public && python3 -m http.server 8788`.
- **Terminology:** NotFinder (one word, capital N and F), Finder, Windows Explorer, command palette, Disk Usage, Devices, Favorites, flat view, results tab, Quick Actions, Script actions, split panes, keymap preset.
- Project status: young (version 0.1.6) and moving fast. Android phones, SFTP servers and trackpad gestures haven't been tested much on real hardware yet, and the site says so.

## Brand Commitments

- **Name and pun:** NotFinder is *not* Finder ("Yes, it's a pun"). Tagline: "The file manager macOS forgot to ship."
- **Logo:** `assets/logo.png`; web icons in `website/public/img/`.
- **Existing voice** in the README and site: plain, direct and friendly, with light humor ("welcome, defectors 👋", "Stop fighting Finder."). It welcomes ideas openly ("Your ideas are explicitly welcome").
- **Website look** (chosen 2026-12-12): the standard Mac app page, done at the craft level of Things 3, CleanShot X and Panic's Transmit, rather than a distinctive themed world or a dark dev-tool template. It follows the visitor's light or dark setting.
- **Legal line** stays in the footer: NotFinder is an independent project and isn't affiliated with or endorsed by Apple Inc. Finder and macOS are trademarks of Apple Inc.
- **Credit:** NotFinder started from Shuffle by Jaime Guzman, and many extended features began as pull requests to Shuffle by marcelkb. The README credits both. Keep that credit wherever the project's origins come up.

## Evidence on Hand

- Real app screenshots, in PNG and WebP, light and dark where the site shows both: `website/public/img/hero-*` (two panes, sidebar with the folder tree), `sidebar-*` (a crop of that sidebar), `screenshot-palette.*` (command palette), `screenshot-terminal-*` (terminal bar), `screenshot-disk-usage.*` (Disk Usage map) and `screenshot-tags-*` (tag dots, the Tags column, alternate row colors and a reordered sidebar). `screenshot-columns-*` (Column view) and `screenshot-network.*` are for blog posts. The README's List view with the inspector is `assets/screenshot.png`; `assets/` also holds the full palette and Disk Usage shots.
- Social card `website/public/img/og-image.png`, plus app icons and a favicon.
- Feature facts and the keyboard shortcut table in `README.md`. Behavior specs in `docs/specs/`.
- Project facts: MIT license, more than 700 unit tests, 30 built-in themes, notarized releases, verifiable build provenance (`gh attestation verify`).
- **Absent:** no testimonials, user or download counts, star counts, press quotes or benchmarks beyond the claims above. Don't invent any.

## Product Principles

1. **Download comes first.** Every section should leave the visitor one step from the download.
2. **Two audiences, one page.** Windows switchers and Mac power users both need to find their reasons to switch, without either feeling like a side note.
3. **Show the real app.** Real screenshots and working demos make the case; claims stay true to what ships today.
4. **Honest about being young.** Say what is untested and invite bug reports rather than overselling.
5. **Community is the second door.** Inviting ideas and pull requests stays visible, after the download.

## Accessibility & Inclusion

No formal standard is set. The site already honors `prefers-reduced-motion` (in `styles.css` and `main.js`) and declares `lang="en"`; keep both.
