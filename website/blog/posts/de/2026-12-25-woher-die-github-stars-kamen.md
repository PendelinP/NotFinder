---
title: 25 GitHub-Stars an einem Tag, und ich wusste nicht, warum
description: Am 24. Dezember bekam NotFinder plötzlich so viele Stars und Wünsche wie nie. Auf X fand ich nichts. Dann erwähnte John in einem Issue ein YouTube-Video.
date: 2026-12-25
en: where-the-github-stars-came-from
related: warum-ich-einen-finder-ersatz-baue, finder-alternativen-mac
---

In den ersten 16 Tagen hat NotFinder auf GitHub 13 Stars gesammelt. Acht davon kamen am Tag der Veröffentlichung, danach gab es an den meisten Tagen keinen einzigen. Und dann, zwischen dem Mittag des 24. Dezember und dem nächsten Morgen, waren es plötzlich 25 neue.

Für ein großes Projekt ist das nichts. Für meines war es dreimal so viel wie am ersten Tag, ausgerechnet an Heiligabend, und ich hatte keine Ahnung, was der Auslöser war.

Mit den Stars kamen die Featurewünsche. Jemand wollte die Favoriten in eine eigene Reihenfolge ziehen, jemand anderes fragte nach Homebrew. Dann ging es um Finder-Tags, gestreifte Zeilen, einen Drop Stack und die Töne des Finders: fünf Issues und eine Diskussion von sechs Leuten, in weniger als drei Stunden. In den 16 Tagen davor waren es insgesamt vier Issues von anderen gewesen.

Ich habe geantwortet, gebaut, was ging, und wusste immer noch nicht, woher die Leute alle kamen.

## Auf X war nichts zu finden

Irgendwer muss über NotFinder geschrieben haben, dachte ich, und habe auf X gesucht. Nichts.

Die Antwort stand schließlich in [einem Issue über die Reihenfolge der Favoriten](https://github.com/PendelinP/NotFinder/issues/25). John hatte es am Nachmittag eröffnet, [meldete sich am Abend noch einmal](https://github.com/PendelinP/NotFinder/issues/25#issuecomment-8041712404) mit sehr netten Worten über die App und schrieb dann:

> By the way, i learned about your app from a youtube video this morning.

Also: „Übrigens, ich habe heute Morgen durch ein YouTube-Video von deiner App erfahren.“ Dahinter standen der Titel des Videos und der Name des Kanals. Der Kommentar kam per Mail, und der Link selbst hat den Weg zu GitHub nicht überlebt. Der Titel schon, und so habe ich das Video endlich gefunden.

## Das Video

Es heißt [A Mac File Manager That Gets It Right?](https://www.youtube.com/watch?v=aW8aXYxDZtg) und ist von Mike, der den YouTube-Kanal [Let Mike Help](https://www.youtube.com/@LetMikeHelp) betreibt. Online war es seit 11:45 Uhr Wiener Zeit an diesem Tag. Der erste der Wünsche kam gut drei Stunden später.

In etwas mehr als acht Minuten installiert Mike NotFinder und zeigt den Ordnerbaum, die Windows-Tastenkürzel, die geteilte Ansicht, **Disk Usage**, den Filter und die Themes. Das Video ist nicht gesponsert, und ich wusste nichts davon. In der Beschreibung nennt er NotFinder eine noch recht junge App, die aktiv weiterentwickelt wird, und findet ermutigend, was „its developers“ bisher geschafft haben. Der Plural ist großzügig: Das bin vor allem ich, dazu ein paar Leute, die etwas beigesteuert haben.

Ihm ist auch aufgefallen, was noch fehlt. Bei [2:20](https://www.youtube.com/watch?v=aW8aXYxDZtg&t=140s) sagt er:

> While I wish there were a brief animation when opening a folder tree, having the folder tree is really nice.

Er hätte sich beim Aufklappen des Ordnerbaums also eine kurze Animation gewünscht. Und er hat recht: Die Unterordner waren einfach auf einen Schlag da, und alles darunter machte einen Sprung. Also habe ich aus seinem Satz [ein Issue](https://github.com/PendelinP/NotFinder/issues/44) gemacht, und die Animation kam noch am selben Abend mit Version 0.1.25: Die Ordner in der Seitenleiste klappen jetzt wie eine kleine Kaskade auf. Im Issue gibt es eine Aufnahme davon.

## Was aus den Wünschen geworden ist

Am 24. Dezember sind sieben Versionen von NotFinder erschienen. Das meiste darin geht auf eine Nachricht von diesem Tag zurück:

- [Favoriten in die eigene Reihenfolge ziehen](https://github.com/PendelinP/NotFinder/issues/25), und später auch ganze Bereiche der Seitenleiste. Beides waren Johns Ideen.
- [Installieren mit Homebrew](https://github.com/PendelinP/NotFinder/issues/26), vorerst aus unserem eigenen Tap: `brew install --cask pendelinp/tap/notfinder`.
- [Finder-Tags](https://github.com/PendelinP/NotFinder/discussions/29) als farbige Punkte neben den Namen, mit einer eigenen Spalte und selbst benannten Tags.
- [Abwechselnde Zeilenfarben](https://github.com/PendelinP/NotFinder/issues/33) in der Listendarstellung.
- [Die Töne des Finders](https://github.com/PendelinP/NotFinder/issues/37), wenn du etwas in den Papierkorb legst oder kopierst.

Nicht alles geht so schnell. Den [Drop Stack](https://github.com/PendelinP/NotFinder/issues/34), eine Ablage für Dateien aus mehreren Ordnern, gibt es bisher nur als Entwurf. Und zwei Wünsche, die später am Abend kamen, sind noch offen: [eine Seitenleiste, die du über eine Datei einrichten kannst](https://github.com/PendelinP/NotFinder/issues/45), und [ein Vergleich von zwei Ordnern](https://github.com/PendelinP/NotFinder/issues/52).

## Danke, Mike

Beweisen kann ich nicht, dass das alles von einem einzigen Video kam. Erwähnt hat es nur John, und am selben Nachmittag hatte ich auf der Website die Bitte um einen Star sichtbarer gemacht, was auch geholfen haben kann. Aber eine bessere Erklärung für diesen Nachmittag habe ich nicht.

Deshalb, Mike: ganz herzlichen Dank! Du hast einer App, die gerade einmal 16 Tage alt war, acht Minuten auf deinem Kanal gegeben, gezeigt, was sie kann, und gesagt, was dir fehlt. Das hat mir an einem Tag mehr Ideen gebracht als die zwei Wochen davor.

Und an alle anderen: Wenn ihr praktische Hilfe rund um den Mac sucht, schaut auf [Mikes Kanal](https://www.youtube.com/@LetMikeHelp) vorbei. Die Videos sind auf Englisch.

Danke auch an John für das „By the way“. Und an alle, die an Heiligabend einen Star dagelassen oder eine Idee aufgeschrieben haben.

Falls du NotFinder irgendwo erwähnst, ob lobend oder nicht: [Sag mir Bescheid](https://github.com/PendelinP/NotFinder/discussions). Meine Detektivarbeit auf X reicht offensichtlich nicht aus.
