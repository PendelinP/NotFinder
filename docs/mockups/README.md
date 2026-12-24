# Mockups

Pictures of features that aren't built yet, in a window that looks like
NotFinder. They go into the reply to an idea, so everyone can judge the
workflow before there is code.

```sh
docs/mockups/shoot.sh drop-stack              # every frame
docs/mockups/shoot.sh drop-stack A5-result    # only this one
```

The PNGs land in `docs/mockups/out/` (not committed). You need Google Chrome
and Xcode's command line tools. After the first run you can also open the page
in a browser: it shows all frames below each other.

## A new mockup

1. Copy `drop-stack.html` to `<feature>.html`.
2. Keep the feature's own styles and parts in that file. The window around it
   comes from `app.js`: sidebar, panes, menus, toasts, buttons and the pointer.
3. Name each picture in `show({ … })`: a letter for the variant, a number for
   the step, as in `A1-collect-by-drag`.

## Good to know

* The colors in `app.css` are copied from NotFinder Dark
  (`crates/nf-theme/src/presets/signature.rs`), and sizes and labels from the
  app. If the app changes, change them here too.
* The SVG icons are read from `crates/notfinder/icons/` on every run.
* The file icons come from your own Mac and are kept in `build/`. They belong to
  Apple, so don't commit them.
* Use made-up files, folders and people.
