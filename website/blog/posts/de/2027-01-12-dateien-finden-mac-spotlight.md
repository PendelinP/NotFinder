---
title: Spotlight findet die Datei nicht? So suchst du am Mac trotzdem
description: Wo Spotlight nicht sucht, wie du den Index neu aufbaust und wie du einen Ordner ohne ihn durchsuchst: mit Finder, Terminal und den Suchoperatoren von NotFinder.
date: 2027-01-12
en: find-files-mac-spotlight
related: ordnergroessen-auf-dem-mac, was-belegt-speicher-auf-dem-mac
---

Die meisten meiner Suchen sind unspektakulär: ein Angebot, das ich einem Kunden geschickt habe, die Rechnung vom letzten Monat, eine Quellcodedatei, an deren Namen ich mich nur halb erinnere. Spotlight findet so etwas oft. Aber es zeigt eine Handvoll Treffer, gemischt mit Mails, Websites und Kontakten. Wenn es zwanzig Kandidaten gibt, will ich alle auf einmal sehen, mit Ordner und Datum, und sie sortieren können.

Spotlight ist ein Index: macOS liest deine Dateien im Hintergrund und merkt sich, was drinsteht, damit eine Suche nicht das ganze Laufwerk durchgehen muss. Das macht Spotlight schnell, bedeutet aber auch, dass es nur findet, was im Index gelandet ist. Wenn es etwas „nicht findet“, wurde die Datei meistens nie indiziert.

## Wo Spotlight nicht hinschaut

- **Ordner in „Datenschutz der Suchfunktion“.** Systemeinstellungen › Spotlight › „Datenschutz der Suchfunktion …“. Alles, was dort eingetragen ist, wird übersprungen, und man vergisst leicht, dass man vor Jahren etwas hinzugefügt hat.
- **Versteckte Ordner.** Ordner, deren Name mit einem Punkt beginnt (`.config`, `.ssh`), und Ordner, deren Name auf `.noindex` endet, werden nicht indiziert.
- **Library-Ordner.** Seit macOS Sequoia [lässt Spotlight Treffer aus Library-Ordnern weg](https://eclecticlight.co/2024/11/29/using-and-troubleshooting-spotlight-in-sequoia-summary/), mit Ausnahme von /Library/Application Support.
- **Netzwerkfreigaben.** SMB-Freigaben auf einem NAS lassen sich über Spotlight meist nicht durchsuchen.
- **iCloud-Dateien, die nicht heruntergeladen sind.** Hat „Mac-Speicher optimieren“ die lokale Kopie entfernt, lässt sich der Inhalt erst wieder durchsuchen, wenn du die Datei erneut herunterlädst.
- **Der Inhalt von Archiven.** Eine Datei in einer .zip- oder .dmg-Datei taucht erst auf, wenn du das Archiv öffnest.

## Wenn der Index selbst kaputt ist

Übersieht Spotlight Dateien, die es finden müsste, dann bau den Index neu auf. Apples [dokumentierter Weg](https://support.apple.com/en-us/102321) ist etwas seltsam, funktioniert aber: Füg dein Laufwerk zur Liste „Datenschutz der Suchfunktion“ hinzu, warte ein paar Sekunden, entferne es wieder und klick auf „Fertig“. macOS indiziert das Laufwerk dann von Grund auf neu, und das dauert eine Weile.

Im Terminal geht dasselbe so:

```sh
sudo mdutil -E /
```

## Suchen ohne Index

**Finder.** Drück in einem Finder-Fenster [[⌘F]] und klick statt auf „Diesen Mac“ auf den Namen des aktuellen Ordners, um nur dort zu suchen. Die Suche im Finder greift aber trotzdem auf Spotlight zurück und hat deshalb dieselben blinden Flecken. Für Systemdateien klickst du auf die Plus-Taste, wählst „Andere …“ als Kriterium und fügst „Systemdateien“ mit „einschließen“ hinzu.

**Terminal.** `find` benutzt den Index gar nicht. Es geht die Ordner durch und prüft jeden Namen:

```sh
find ~/Projects -iname "*invoice*"
```

Damit findest du versteckte Dateien und alles, was Spotlight überspringt. Bei großen Ordnern ist es allerdings langsam, und seine Syntax liebt wohl nur, wer sie erfunden hat.

## Wie ich in NotFinder suche

In NotFinder wollte ich, dass die Suche so funktioniert wie mein Kopf: lostippen, eingrenzen und alles Unwichtige ausblenden. Dafür gibt es drei Wege.

**Die Befehlspalette** ([[⌘P]]) durchsucht deinen Benutzerordner schon beim Tippen nach Namen und verzeiht Tippfehler: „dcouments“ findet trotzdem Documents. Am meisten nutze ich, was danach kommt: [[⇧↩]] öffnet alle Treffer in einem eigenen Ergebnis-Tab, mit sortierbaren Spalten, darunter eine für den Ordner, in dem die jeweilige Datei gefunden wurde. Genau diesen Überblick habe ich vermisst, wenn ich nach Angeboten, Rechnungen und Quellcode gesucht habe: alle Kandidaten in einer Liste, nach Datum oder Ordner sortiert, statt nur der ersten paar.

**Der Filter** grenzt den Inhalt des Ordners ein, in dem du gerade bist. Drück [[/]] oder fang einfach an zu tippen. Ohne Zusätze vergleicht er Namen; mit Operatoren wird er genauer:

| Du tippst | Er findet |
| --- | --- |
| `kind:image` | nur Bilder (außerdem `video`, `audio`, `pdf`, `document`, `archive`, `code`, `folder`, `app`) |
| `ext:pdf ext:docx` | PDFs oder Word-Dateien |
| `size:>500mb` | Dateien ab 500 MB |
| `date:7d` | Dateien, die in den letzten 7 Tagen geändert wurden |
| `name:IMG_????.jpg` | Namen, die zum Muster passen |
| `in:Projects` | alles in einem Ordner namens Projects |
| `!in:node_modules` | alles außer dem, was in node_modules liegt |
| `content:invoice` | Dateien, die das Wort enthalten (über Spotlight) |

Die Operatoren lassen sich kombinieren: `kind:pdf date:30d !in:Archive` steht für PDFs aus den letzten 30 Tagen, die nicht in einem Ordner namens Archive liegen. In der Befehlspalette durchsuchen dieselben Operatoren deinen ganzen Benutzerordner.

**Dateien suchen** ([[⌥⌘F]]) ist ein Suchformular in einem eigenen Tab, für die Suchen, die Spotlight nicht schafft. Es verlässt sich nicht auf den Spotlight-Index, sondern geht den Ordner durch, den du auswählst, so tief, wie du es festlegst. Du kannst nach Namensmustern suchen (`*.log;*.tmp`), nach Text in Dateien, nach Datum und Größe und sogar nach den Abmessungen von Fotos oder der Länge von Videos, und Ordner wie `node_modules` komplett auslassen.

Ehre, wem Ehre gebührt: Die Operatoren `in:` und `name:`, die Ausschlüsse und das komplette Formular von „Dateien suchen“ sind Pull Requests von [marcelkb](https://github.com/marcelkb). Genau darauf habe ich gehofft, als ich NotFinder als Open Source veröffentlicht habe.

Eine ehrliche Einschränkung: `content:` sucht über Spotlight und findet deshalb nur Text in Dateien, die Spotlight indiziert hat. Für Text in einem Ordner, den Spotlight überspringt, nimm **Dateien suchen**.
