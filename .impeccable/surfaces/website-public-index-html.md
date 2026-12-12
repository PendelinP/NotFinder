---
version: 1
slug: "website-public-index-html"
primary_target: "website/public/index.html"
related_targets: ["website/public/styles.css","website/public/main.js","website/public/404.html"]
---

# Surface brief: notfinder.app home page

- **Scope:** `website/public/index.html` with `styles.css`, `main.js` and `404.html`. Full visual redesign; every fact, screenshot and working demo carries over.
- **Mode:** Persuade.
- **Audience:** Windows switchers and Mac power users who outgrew Finder, weighted equally (PRODUCT.md).
- **Job:** Get the visitor to download the app. Ideas and pull requests come second.
- **Proof:** The three real app screenshots, the live filter, theme and keymap demos, and plain facts (native GPUI on Metal, 30 themes, notarized, MIT).
- **Constraints:** Static HTML, CSS and JS, no build step. CSP is self-only: no inline styles or scripts, no third-party fonts. Follow the Mac's light or dark setting (user's choice). Keep the legal line and `prefers-reduced-motion` support.
- **Polish bar:** Things 3, CleanShot X and Panic's Transmit pages (chosen for the user, who delegated the pick).
- **Open decisions:** None.

## Direction contract

**THESIS:** The standard Mac app page, played straight at the craft level of Things 3, CleanShot X and Panic's Transmit: a white, calm page where the real app is the hero. It refuses the dark dev-tool launch template the old site used: near-black ground, gradient headline, glowing card grids, stat row.

**OWN-WORLD:** White and #f5f5f7 grounds that turn near-black and graphite when the Mac is in dark mode, #1d1d1f text, and one violet from the app icon reserved for actions and links. The Mac's own type (SF Pro) at large, tight display sizes; hairline dividers instead of cards; real screenshots in soft-shadowed window frames clipped to the window's radius; keycaps for shortcuts.

**STORY:** A switcher or power user lands, reads "The file manager macOS forgot to ship", sees the real app, and finds Download in the first screen. Scrolling, each finds their reasons (Explorer habits, search, Disk Usage, features, themes, keys), then the invitation to shape it, then install steps and a last Download.

**FIRST VIEWPORT:** Centered: the app icon (88px), the two-line headline at about 80px, a two-line lead, Download for macOS (violet, primary) beside View on GitHub, a quiet meta line (version, universal, macOS 12+, size, MIT), and the top of the List view screenshot rising into the bottom of a 1440x900 fold.

**FORM:** The category standard ("The usual", canon card), chosen over the dealt hand; seed:ab8ec5d9976cd2da.

**FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
