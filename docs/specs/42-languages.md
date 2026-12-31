# 42 — Languages

**Priority:** P1

**Origin:** [issue #70](https://github.com/PendelinP/NotFinder/issues/70).

NotFinder speaks **English** and **German**, and anyone can add a language
with a single file (section 5). English is the language of the code; every
other language is a translation of it. This spec says which texts are
translated, how the language is chosen, and how a translation is written.

Related: [34-settings.md](34-settings.md) (the Language row and the settings
search), [12-listing-views.md](12-listing-views.md) (dates and sizes),
[31-filter-and-query-operators.md](31-filter-and-query-operators.md).

---

## 1. Choosing the language [core]

* **Like macOS** is the default: the first language in System Settings ›
  General › Language & Region that NotFinder has. For a list of French, German,
  English that is German; without a match it is English. macOS's own choice
  for a single app (Language & Region › Applications) counts as well.
* Settings › General › Explorer › **Language** switches between
  "Like macOS (…)", "English", "Deutsch" and the other languages there are.
  The first one names the language it stands for, and every language is called
  by its own name, so the way back can be read in any language.
* A change shows **at once** everywhere: the menu bar, open tabs, the
  inspector, Settings itself, window titles. Nothing has to be restarted.
  Only what was written before stays as it was (a notice on screen, the undo
  history's labels, lines in the terminal bar).
* `prefs.json` stores the choice as `interface.language`: `"en"`, `"de"`, …,
  or `""` to follow macOS. A language this version doesn't know counts as `""`.

## 2. What is translated [core]

* Everything NotFinder says itself: menus, buttons, tooltips, dialogs, notices,
  errors, Settings, the kinds in the Kind column, and the texts of its helpers.
* **Dates and numbers** follow the language: `Nov 7, 2026 9:05 AM` and
  `1.5 MB`, in German `07.11.2026 09:05` and `1,5 MB`. The date fields of Find
  Files show a day as the language writes it and accept `2026-12-31` and
  `31.12.2026` in every language, sizes and durations a decimal point or
  comma.
* **New items** get a name in the language: "untitled folder" is "Neuer
  Ordner", "name copy" is "name Kopie", "Archive.zip" is "Archiv.zip".
* The **sidebar and the Go menu** call the standard folders by their name in
  the language (Desktop, "Schreibtisch"). The file list, the breadcrumb and
  the title show the folder's **real name**, which is what paths and scripts
  use.
* The **settings search** and the **palette's commands** are found by the words
  of the language and by the English ones. So are the names of keys in the
  settings search ("umschalt", "shift").

What stays English in every language:

* the **search operators** (`kind:`, `size:`, `date:`, …) and their values, so
  that a saved search or a tip from the web works for everyone,
* names of file formats, themes and third-party apps, and the files NotFinder
  puts into the Scripts folder (its README and examples),
* the storages of a phone that has no name for them ("Internal storage"),
  because the name is part of the path,
* the log, and everything stored on disk (`keymap.json`, `session.json`, …).

What macOS says comes from macOS: the entries it adds to the Edit menu, the
share sheet, Quick Look, and the dialog of a network share. They follow the
language of macOS, not the one chosen in NotFinder. The questions macOS asks
before NotFinder may read a folder carry NotFinder's explanation in macOS's
language. Its texts are in `packaging/Info.plist.in`, their translations with
all the others; `make_app.sh` writes them into the app as
`<language>.lproj/InfoPlist.strings`, which also tells macOS what languages
NotFinder has.

## 3. In the code [core]

The `nf-i18n` crate has it all. The English text is the key of its
translation, so the code stays readable and a text without translation simply
appears in English.

| Text | Write |
|---|---|
| fixed | `tr("New Tab")` |
| with values | `tf!("Renamed “{old}” to “{new}”")`, written like `format!` |
| one English word with two meanings | `tr_in("button", "Search")`; the first argument is a hint for translators and never shown |
| a name in quotes on its own | `quoted(name)` |
| number, date, size | `nf_core::format` |

* **Translate where a text is shown, not where it is stored.** The language can
  change while the app runs, and a constant can't call a function. Tables of
  texts (shortcuts, settings, …) keep the English text and pass it to `tr`
  when they are drawn.
* What keeps a translated text anyway (a listing holds the kind of every file)
  observes `language::LanguageGlobal` and reads it again.
* **Never compare, parse or store a translated text.** Compare the enum, the
  id or the English text.
* **Whole sentences.** Don't glue sentences together from words: the order and
  the endings differ between languages. Two sentences for one and for many are
  better than a plural ending; a value that needs an article is better put
  behind a colon.
* The Swift helpers don't know the language. When one fails, it writes a line
  of JSON with the English text and its values, `fail(text("“{name}” isn't a
  folder", ["name": …]))`, and `nf_macos::helper_message` translates it.

### Dates

`nf_core::format` alone decides how a date looks: `format_date` for a date
with its time, `format_day` and `parse_day` for the date fields. No other code
formats a date for the user, asks for the language to do so, or expects a
certain order of day and month. Today the format is the one of the interface's
language.

That way dates can follow the region in System Settings instead
([issue #71](https://github.com/PendelinP/NotFinder/issues/71)) with a change
in that one place; language and region are independent, so NotFinder in
English can write `07.11.2026 09:05`. For such a change:

* The format of the language stays for when there is none from macOS.
* A format with names of months takes them from the interface's language, not
  from macOS's: ask macOS for the locale of both, `language().code()` and the
  user's region (`en_AT`).
* `parse_day` has to read what `format_day` writes; it tries that format
  first, so `7/11/2026` is the 7th of November or the 11th of July as the
  region has it.
* Listings keep their dates as times and format them when they are drawn. What
  keeps a text observes `language::LanguageGlobal`, so set it when the region
  changes.

## 4. Translations [core]

* One file per language: `crates/nf-i18n/languages/de.po`, in the format of
  GNU gettext, which editors such as Poedit open. All its texts are there, in
  the order of the code: those of the app, of the helpers and of Info.plist.
* The first section has what makes the language: its name, the signs in
  numbers, the formats of dates, the quotation marks.
* `{name}` in a translation is the value of that name. Values without a name
  are filled in order; `{0}`, `{1}` pick one by its position when the
  translation needs another order.
* **A new text needs an entry, but not its German**: `cargo run -p nf-i18n
  --example untranslated` prints the lines to paste, and `msgstr ""` is fine.
  Nobody needs to speak German to contribute. Before a release the empty ones
  are filled in ([RELEASING.md](../RELEASING.md)).
* Tests check every file: that it can be read, has its first section, that a
  translation has the same values as the English text, that its dates can be
  written and read. Only `de.po` has to list every text of the code and no
  others, and to follow the rules below that a program can check. Otherwise a
  new text would need all languages at once.

### German

* Address the user with **du**. Short imperatives: "Wähl", "Gib … ein".
* Use the words macOS uses: Papierkorb, Ablage, Darstellung, Informationen,
  Seitenleiste, "In den Papierkorb legen", "Sofort löschen", "Sichern",
  Objekt for item, Laufwerk for disk, Art for kind. One exception: Paste is
  "Einfügen", the word people know from Windows, not "Einsetzen".
* NotFinder's own: Inspector, Befehlspalette, Terminalleiste, geteilte Ansicht
  and its Seiten (split view and its panes), Speicherbelegung (Disk Usage),
  Tastenkürzel, Belegung (preset), Anpassen (Customization), Handy, der Drop
  Stack (its name in every language).
* Quotation marks are „…“, an ellipsis has a space before it ("Einstellungen
  …"), and no dash stands where a comma, a colon or a full stop can.
* A full stop only where the English text has one.
* German is about a third longer than English: look at a new text in the app,
  in a narrow window as well.

## 5. Another language [core]

A new file in `crates/nf-i18n/languages` is a new language, with nothing to
change in the code. The build finds it, Settings lists it, macOS learns about
it. [CONTRIBUTING.md](../../CONTRIBUTING.md#translate-notfinder) tells
translators how.

* The file has the code macOS uses for the language: `fr`, with a region or a
  script only where there is more than one kind (`pt-BR`, `zh-Hans`). A tag of
  macOS goes to the longest code it starts with, so `fr-CH` is French.
* `cargo run -p nf-i18n --example language -- fr` makes the file with empty
  translations. For an existing file it adds the new texts, takes out the old
  ones and keeps the translations.
* A text without a translation appears in English, and so does one an editor
  has only guessed (`#, fuzzy`). A language can start with the menus, the
  lists and Settings and grow from there; it should have those before it is
  merged, because "Like macOS" chooses it for everyone who has it.
* Someone else who speaks the language should read a new translation.

What a file alone can't do yet:

* **More than two forms for a number.** The code has one text for one and one
  for many, which isn't enough for Polish, Czech or Russian.
* **Writing from right to left.** The layout isn't mirrored for Arabic or
  Hebrew.
