---
title: Finder-Spaltenbreite anpassen: Schluss mit abgeschnittenen Namen
description: In der Spaltendarstellung kürzt der Finder lange Dateinamen, bis alle gleich aussehen. So passt du die Spalten per Doppelklick an, oder ganz automatisch.
date: 2027-02-09
en: finder-column-width-mac
related: finder-tags-mac, ordnergroessen-auf-dem-mac
---

Für tief verschachtelte Ordner ist die Spaltendarstellung die beste Ansicht im Finder: Jede Ebene bleibt sichtbar, und du siehst immer, wie du hierhergekommen bist. Dann öffnest du einen Ordner mit langen Dateinamen, und da steht `Riverside_Lib…evel_1_v1.pdf`, und zwar zweimal. Das eine ist der Elektroplan, das andere der Deckenplan. Viel Glück.

Damit musst du dich nicht abfinden. Der Finder kann seine Spalten an die Namen anpassen, seit macOS 26.1 sogar von selbst. Er sagt es dir nur nicht.

## Schnell gelöst: Doppelklick auf die Trennlinie

Jede Spalte hat am rechten Rand eine Trennlinie, und die kann mehr, als man ihr ansieht:

| Das machst du | Das passiert |
| --- | --- |
| Ziehen | ändert diese Spalte |
| Doppelklick | passt diese Spalte an den längsten Namen an |
| Doppelklick mit [[⌥]] | passt alle Spalten an, jede an ihre eigenen Namen |
| Ziehen mit [[⌥]] | macht alle Spalten gleich breit |
| Klick mit gedrückter Control-Taste | zeigt ein Menü, das eine oder alle Spalten anpasst |

Wenn du dir nur eins davon merkst, dann den Doppelklick mit der Wahltaste ([[⌥]]). Der bringt das ganze Fenster auf einmal in Ordnung.

## Automatisch anpassen lassen

Ab macOS 26.1 geht das so:

1. Öffne ein Finder-Fenster in der Spaltendarstellung ([[⌘3]]).
2. Wähle Darstellung › „Darstellungsoptionen einblenden“ ([[⌘J]]).
3. Aktiviere „Spaltengröße an Dateinamen anpassen“.

Das gilt für jedes Fenster in der Spaltendarstellung, nicht nur für das vorderste.

Ältere Versionen können das auch, nur hat Apple den Schalter versteckt. Den Terminal-Befehl dafür nennt [TidBITS](https://tidbits.com/2026/01/29/make-finder-window-columns-resize-to-fit-filenames/):

```sh
defaults write com.apple.finder _FXEnableColumnAutoSizing -bool YES; killall Finder
```

Der Finder startet dabei neu, also lass laufende Kopiervorgänge vorher fertig werden. Mit `NO` statt `YES` machst du es rückgängig.

## Was die Automatik nicht kann

Sie berücksichtigt nur die Namen, die gerade zu sehen sind. Scrollst du zu einem längeren hinunter, ist er wieder abgeschnitten. Außerdem macht sie Spalten mit kurzen Namen schmaler, sodass am Ende jede anders breit ist. John Gruber [hätte sich gewünscht](https://daringfireball.net/2026/01/resize_columns_to_fit_filenames), dass sie Spalten nur verbreitert. Und richtig lange Namen kürzt der Finder trotzdem.

Wenn dir das zu unruhig ist, lass die Option aus und nimm den Doppelklick.

## Lässt sich eine Standardbreite festlegen?

Über eine Einstellung nicht. In den Darstellungsoptionen gibt es für die anderen Darstellungen die Taste „Als Standard verwenden“, für die Spaltendarstellung aber [laut Apple](https://support.apple.com/de-de/guide/mac-help/mchldaafb302) nicht.

Ältere Anleitungen raten, die Trennlinie mit gedrückter Wahltaste zu ziehen, weil neue Fenster dann in dieser Breite aufgehen. Unter macOS 26 gibt es [Berichte](https://communities.apple.com/de/thread/256343900), dass sich der Finder die Breite nicht mehr merkt. Probieren kostet nichts, verlass dich aber nicht darauf.

## Wenn sich die Trennlinie nicht greifen lässt

Läuft auf deinem Mac ein macOS 26 vor Version 26.3 und sind die Rollbalken immer eingeblendet, kann der waagrechte Rollbalken den Griff unten an der Spalte verdecken. Gefunden hat den Fehler Jeff Johnson, die Einzelheiten hat [Michael Tsai](https://mjtsai.com/blog/2026/01/15/tahoe-broke-resizing-finder-columns-view/) gesammelt. Mit 26.3 ist er behoben. Bis dahin hilft es, im Menü „Darstellung“ die Pfadleiste und die Statusleiste auszublenden.

## Derselbe Fehler in meiner eigenen App

Ich kann schlecht auf den Finder zeigen, ohne zuzugeben, dass NotFinder schlechter war. Bis Dezember 2026 war dort jede Spalte genau 230 Pixel breit, und ziehen ließ sich nichts. Lange Namen waren am Ende abgeschnitten. In einem Ordner voller Pläne stand also dreimal `Riverside_Library_Floor_Pl…`, und die Versionsnummer, das Einzige, was sich unterschied, war weg.

Am 21. Dezember hat sich jemand in [Issue #20](https://github.com/PendelinP/NotFinder/issues/20) verstellbare Spalten gewünscht. Noch am selben Tag kam Version 0.1.17 damit heraus.

![NotFinder in der Spaltendarstellung mit der Standardbreite: Die langen PDF-Namen behalten Anfang und Ende](/img/screenshot-columns-default.png "Die Standardbreite. Gekürzt wird in der Mitte, die Version bleibt lesbar.")

Als Erstes habe ich geändert, wo ein Name gekürzt wird. NotFinder nimmt jetzt wie der Finder die Mitte heraus, denn das Ende eines Dateinamens ist meistens wichtiger: die Version, das Datum, die Endung.

Als Zweites kam die Trennlinie. Ziehen, Doppelklick und [[⌥]] funktionieren wie im Finder. Eine Breite gehört zum Platz der Spalte im Fenster und nicht zum Ordner darin, deshalb springt nichts, während du dich durch die Ordner klickst.

![NotFinder in der Spaltendarstellung mit angepassten Spalten: Jeder PDF-Name ist ganz zu lesen](/img/screenshot-columns-fit.png "Derselbe Ordner mit eingeschaltetem „Spaltengröße an Dateinamen anpassen“.")

Die Automatik findest du unter Einstellungen › Allgemein › Explorer, sie heißt auch hier **Spaltengröße an Dateinamen anpassen**. Sie misst alle Namen im Ordner, nicht nur die sichtbaren. Eingeschaltet ist sie nicht von selbst, weil manche lieber Spalten haben, die bleiben, wo sie sind.

Zwei Grenzen gibt es, Stand Version 0.1.23. Eine angepasste Spalte wird höchstens 460 Pixel breit, damit ein einziger absurd langer Name nicht alles andere aus dem Fenster schiebt; von Hand kannst du sie weiter aufziehen. Und selbst eingestellte Breiten halten so lange wie der Tab. Nach einem Neustart fängst du von vorn an.

## Und in der Listendarstellung?

Dort ist es einfacher. Im Finder ziehst du am Rand eines Spaltentitels, um die Breite zu ändern, und am Titel selbst, um die Spalte zu verschieben. Nur „Name“ bleibt immer vorn. In NotFinder kannst du auch diese Spalte verschieben, weil [sich das jemand gewünscht hat](https://github.com/PendelinP/NotFinder/issues/23).
