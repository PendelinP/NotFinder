# Writing for the NotFinder blog

The blog exists to help people who search for a problem NotFinder solves, and
to show that a real person builds it. Search engines don't punish a text for
how it was written. They punish texts that could have come from anywhere: no
experience behind them, nothing new in them, the same shape as a thousand
others. So every rule below serves one goal: a post only Philipp could have
published.

## Every post needs

- **Something only Philipp can say.** A thing that happened to him, a number
  from his own Mac, an opinion, a mistake. At least one per post. If it's
  missing, the post isn't ready: mark the spot with
  `<!-- ASK: the question -->` and `build.py` won't publish the post until the
  marker is gone.
- **Facts someone checked.** Prices, versions, menu names and dates come from
  the vendor's or Apple's own pages and carry "as of December 2026" where they
  can change. Link the source when a reader might want to check it.
- **Real screenshots** of the real app. No stock photos, no mockups.
- **Honest limits.** What NotFinder doesn't do yet, what's barely tested,
  where another app is better.

## Voice

Plain, direct and friendly, with a little humor: the voice of the README and
the website. First person, written as Philipp. Write the way you'd explain it
to a colleague over coffee.

- The general answer comes first; NotFinder comes after the reader already
  has what they came for. The page template adds the one download box, so the
  text needs no extra sales pitch.
- Vary sentence length. Short paragraphs are fine. Not every section needs to
  end on a summary.
- Headings say what the section says, in sentence case. No emoji in headings.
- Bold sparingly, for the thing someone scanning must not miss.
- Dates are absolute ("in December 2026"), never "recently" or "this year".
- Posts get different shapes: an essay, a how-to, a comparison, a cheat
  sheet. Length follows the topic, roughly 600 to 2,000 words.

## Words and habits to leave out

These read as filler, and readers have learned to skip them:

- delve, seamless(ly), robust, leverage, unlock, elevate, empower, supercharge,
  game-changer, cutting-edge, revolutionize, effortless(ly), streamline
- landscape, realm, tapestry, testament, journey (unless it's a trip),
  navigate (unless it's a folder)
- "In today's fast-paced world", "Whether you're a … or a …", "Let's dive
  in", "Without further ado", "Look no further", "The best part?", "Here's
  the thing", "It's worth noting that", "At the end of the day", "In
  conclusion", "In summary"
- Em dashes. Use a comma, a colon, parentheses or a new sentence.
- Lists of three by reflex ("fast, simple and powerful").
- A rhetorical question as the first line.
- A "Conclusion" heading, or a last paragraph that repeats the post.

## Mechanics

- Keys: write `[[⌘X]]`; it becomes `<kbd>⌘X</kbd>`.
- Screenshots: `![What the image shows](/img/name.png "Caption")` on its own
  line. The build adds the WebP and dark-mode versions next to it if they
  exist (`name.webp`, `name-light.png` + `name-dark.webp`).
- Tables: no column alignment (`:--`); the site's CSP blocks the inline style
  it produces.
- Link other posts as `/blog/slug/`.
- Title: up to about 60 characters. Description: 70 to 160, written for the
  search result and repeated under the title.

## German (website/blog/posts/de/)

Every post also exists in German, written for German-speaking readers, not
translated word by word. Same facts, same experiences, same links; the
sentences are German ones.

- **Du**, never Sie. Standard German for all of Germany, Austria and
  Switzerland ("Januar", not "Jänner").
- **macOS terms exactly as the German macOS shows them**: Ablage,
  Bearbeiten, Darstellung, Gehe zu; „Objekt einsetzen“, „Objekt
  hierherbewegen“; „Darstellungsoptionen einblenden“, „Alle Größen
  berechnen“, „Als Standard verwenden“; „Informationen“, „Info-Fenster
  einblenden“; „Beide behalten“, „Stoppen“, „Ersetzen“, „Für alle“,
  „Überspringen“; „Mit Server verbinden …“, „Verbinden als …“, „Registrierte:r Benutzer:in“,
  „Gast“, „Bevorzugte Server“, „Entfernte Anmeldung“;
  Systemeinstellungen › Allgemein › Speicher, „Systemdaten“; Über diesen
  Mac › Speicher › Verwalten; Spotlight › „Datenschutz der Suchfunktion …“;
  Datenschutz & Sicherheit › „Lokales Netzwerk“; Digitale Bilder (Image
  Capture); Musik: Ablage › Mediathek › „Doppelte Objekte einblenden“,
  „Exakte Duplikate einblenden“; „Spaltengröße an Dateinamen anpassen“;
  „Bevorzugte Tags“, „Ordner anhand von Tags einfärben“; Pfadleiste,
  Statusleiste; Papierkorb, Schreibtisch, Benutzerordner,
  Seitenleiste, Listendarstellung, Spaltendarstellung, Diesen Mac,
  Systemdateien. Keys: Befehlstaste (⌘), Wahltaste (⌥), Umschalttaste (⇧),
  Rückschritttaste (⌫).
- **Windows terms as the German Windows shows them**: Strg+X, Strg+V,
  Umschalt, Entf; Explorer (Datei-Explorer), Navigationsbereich, Dieser PC,
  Netzwerk.
- **NotFinder speaks German**, so its labels are the German ones and bold
  (**Speicherbelegung**, **Duplikate finden**), exactly as
  `crates/nf-i18n/languages/de.po` has them. Most screenshots show the
  English interface: say so in the caption if the label in it differs.
- German typography: „Anführungszeichen“, decimal comma (0,2 Sekunden),
  prices as 19,95 $, dates as 21. Dezember 2026.
- Leave out what sounds like a machine wrote it: eintauchen, nahtlos,
  robust, revolutionär, Gamechanger, „In der heutigen schnelllebigen Zeit“,
  „Egal ob … oder …“, „Lass uns …“, „Darüber hinaus“, „Zusammenfassend lässt
  sich sagen“, „Fazit“, stacked nouns ("die Durchführung der Bereinigung"),
  and Gedankenstriche (– or —) in place of a comma or colon. Prefer verbs
  to nouns and short sentences to long ones.
- Anglicisms only where German speakers really use them (Tab, Download,
  Open Source, Release); otherwise the German word (Ordner, Freigabe,
  Seitenleiste, Einstellungen).
