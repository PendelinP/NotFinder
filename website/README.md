# NotFinder website

The marketing site: plain HTML, CSS and a little JavaScript, no build step.
It is served by Cloudflare Workers as static assets.

```
website/
├── wrangler.jsonc      # Cloudflare config (assets only, no Worker script)
└── public/             # everything that gets deployed
    ├── index.html
    ├── styles.css
    ├── main.js         # theme preview, filter demo, keymap toggle, copy buttons
    ├── 404.html
    ├── _headers        # security and cache headers
    └── img/            # icons, screenshots, social preview card
```

## Preview locally

```sh
cd website/public && python3 -m http.server 8788
```

or, with Cloudflare's own runtime and `_headers` applied:

```sh
cd website && npx wrangler dev
```

## Deploy

The site is served at **https://notfinder.app** by the `notfinder-website`
Worker. `wrangler.jsonc` attaches the domain as a Custom Domain, so Cloudflare
creates the DNS record and the certificate itself.

**Automatically:** the Worker is connected to this repository with Workers
Builds (Cloudflare dashboard › Workers & Pages › notfinder-website ›
Settings › Build): root directory `/`, deploy command
`npx wrangler deploy --config website/wrangler.jsonc`, build watch path
`website/*`. A push to `main` deploys when it changes something under
`website/`; other pushes are skipped. Builds for preview branches are off, so
pull requests get no Cloudflare check.

The root directory stays at the repository root on purpose: the watch path is
then unambiguous, and `--config` makes Wrangler resolve `./public` next to the
config file.

**By hand:**

```sh
cd website
npx wrangler login     # once
npx wrangler deploy
```

**www:** `www.notfinder.app` is redirected to `https://notfinder.app` by a
Redirect Rule on the zone (Rules › Redirect Rules, template "Redirect from
WWW to root"), so the Worker never sees it.

## Keeping it in sync with the app

* **Screenshots** in `public/img/` are generated from `assets/screenshot*.png`
  (a WebP plus a PNG fallback each). Replace both when the app's look changes.
* **Themes**: the theme preview in `main.js` copies the 30 presets from
  `crates/nf-theme/src/presets/`. Add new presets there too.
* **Features and shortcuts** mirror the main README.
* The version and download size come from the GitHub API at page load, with
  the values in the HTML as fallback.
