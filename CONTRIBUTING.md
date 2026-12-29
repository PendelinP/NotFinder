# Contributing to NotFinder

First of all: **thank you.** NotFinder exists because people had good ideas for
a better macOS file manager and wanted a place where those ideas actually land.
That place is here.

## Ideas are explicitly welcome

You don't need to write code to shape NotFinder.

* **Have an idea?** Open an issue with the
  [💡 Feature idea](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml)
  template, or start a thread in
  [Discussions › Ideas](https://github.com/PendelinP/NotFinder/discussions/categories/ideas).
  Half-baked is fine. "In Windows Explorer I could…" is a perfectly good start.
* **Every idea gets an answer.** We triage new ideas regularly and label them
  `accepted`, `needs-discussion`, or `not-planned` with a short reason. Nothing
  sits in silence for months.
* **Upvote what you want.** 👍 reactions on issues are how we decide what comes
  next.

## Pull requests are welcome too

* **Small and focused wins.** One feature or fix per PR is far easier to review
  and merge than a bundle. If your PR builds on another open PR, say so in the
  description.
* **Show what changed.** If your PR changes something you can see in the app,
  add a screenshot or a short screen recording to the description where you
  can. It's the quickest way for reviewers to see what the feature does.
* **Open an issue first for big changes** so we can agree on the approach
  before you invest a weekend.
* **We'd rather merge than let a PR rot.** If a PR is close, maintainers may
  push small fixups to your branch instead of asking for another round.

## Translate NotFinder

NotFinder speaks English and German, and yours can be next. A language is one
file in [crates/nf-i18n/languages](crates/nf-i18n/languages), and you don't
need to write any code.

1. **Make the file.** Its name is the code of your language, such as `fr`,
   `it` or `pt-BR`:

   ```sh
   cargo run -p nf-i18n --example language -- fr
   ```

   No Rust on your Mac? Open an issue and we'll send you the empty file.
2. **Translate** the `msgstr` lines, in a text editor or in one for
   translations like [Poedit](https://poedit.net). `de.po` is an example.

   ```po
   msgid "Renamed “{old}” to “{new}”"
   msgstr "„{old}“ in „{new}“ umbenannt"
   ```

   * Start with the first section: the name of your language, its signs in
     numbers, its dates and its quotation marks. These are needed.
   * Everything else can wait. What you leave empty appears in English.
   * Keep the names in braces as they are, in any order you like.
   * Use the words macOS uses in your language.
3. **Look at it**: `cargo run`, then choose your language under
   Settings › General. `cargo test -p nf-i18n -p nf-core` finds slips such as a
   missing `{name}`.
4. **Open a pull request**, or attach the file to an issue.

To update a file later, run the command of step 1 again. It adds the new texts
and keeps your translations.

Languages with more than two forms for numbers (Polish, Czech, Russian) or
written from right to left (Arabic, Hebrew) need changes in the app first.
Please open an issue for those, and we'll look at it together.

## Development setup

```sh
# Rust via rustup, plus the Xcode Command Line Tools
xcode-select --install

git clone https://github.com/PendelinP/NotFinder.git
cd NotFinder
cargo run                   # debug build; Metal shaders compile at launch
cargo test --workspace      # unit tests
cargo clippy --workspace    # lints
```

Full Xcode isn't required. Without it, GPUI's Metal shaders are compiled at
launch (the default `runtime-shaders` feature). Release builds precompile
them.

**Privacy permissions in development:** `cargo run` starts a bare binary,
not `NotFinder.app`, so macOS applies the privacy permissions of the app
that started it (your terminal or editor). If Desktop, Documents or
Downloads show "macOS Blocked Access", allow your terminal under System
Settings › Privacy & Security › Files and Folders, or build the bundle with
`./packaging/make_app.sh` and run `dist/NotFinder.app`.

## Code guidelines

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before your first PR. The
short version:

* **Keep files small.** Each source file stays under ~800 lines; split modules
  that grow past that.
* **UI code goes in `crates/notfinder`, logic goes in the `nf-*` library
  crates**, where it can be unit-tested without a window.
* **Never block the main thread.** File I/O, size walks, and remote calls run
  in the background.
* **Never overwrite user files silently.** Anything destructive goes through
  the Trash and is undoable.
* **Wrap every text the app shows** in `tr("…")` or `tf!("…")`, in English.
  `cargo run -p nf-i18n --example untranslated` prints the lines to paste into
  `crates/nf-i18n/languages/de.po`. You don't need to speak German: leave
  `msgstr ""` empty and we'll fill it in
  ([more](docs/specs/42-languages.md)).
* **Add a test** for every rule you encode (naming, sorting, parsing,
  planning).
* **Keep it warning-free.** CI runs `cargo fmt --check`, `cargo clippy -D
  warnings`, and `cargo test`.

Behavioural specs for existing features live in [docs/specs](docs/specs). If
your PR changes behaviour described there, update the spec in the same PR.

## Code of conduct

Be kind, assume good intent, and remember that everyone here is giving their
free time. Harassment of any kind isn't tolerated.
