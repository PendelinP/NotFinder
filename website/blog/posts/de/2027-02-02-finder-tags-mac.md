---
title: Finder-Tags am Mac: so nutzt du sie, und wo sie verloren gehen
description: Dateien am Mac mit Farben und Tags ordnen, die Kurzbefehle dazu und ein Test: Was bleibt nach USB-Stick, ZIP-Archiv oder git davon übrig?
date: 2027-02-02
en: mac-finder-tags
related: dateien-finden-mac-spotlight, ausschneiden-und-einfuegen-auf-dem-mac
---

Im Dezember 2026 hat mich jemand, der von Windows auf den Mac gewechselt ist, [gefragt](https://github.com/PendelinP/NotFinder/discussions/29), ob NotFinder mit den Tags vom Mac umgehen kann. Tags seien nützlich, im Finder aber umständlich. NotFinder hatte damals schon ein Tags-Menü, und als ich es mir genauer angesehen habe, war es kaputt.

Um es zu reparieren, musste ich herausfinden, wie Tags unter der Haube funktionieren. Manches davon hilft dir auch, wenn du nur den Finder benutzt. Vor allem das: Ein Tag kann verschwinden, ohne dass dir jemand Bescheid sagt.

## Eine Datei taggen

Klick im Finder mit der rechten Maustaste auf eine Datei und dann auf einen der farbigen Punkte. Für ein Tag mit eigenem Namen wählst du darunter „Tags …“, tippst den Namen ein und drückst Return. Eine Datei kann beliebig viele Tags haben.

Schneller geht es mit der Tastatur:

- [[⌃1]] bis [[⌃7]] setzen eines deiner sieben bevorzugten Tags oder nehmen es wieder weg.
- [[⌃0]] entfernt alle Tags.

Welche sieben das sind, bestimmst du. Öffne Finder › Einstellungen › Tags und zieh die Tags, die du brauchst, unten in den Bereich „Bevorzugte Tags“. Dort kannst du Tags auch umbenennen, und damit würde ich anfangen. „Rot“ sagt nichts aus. „Unbezahlt“ schon.

So würde ich auch Ordner und Tags aufteilen: Der Ordner sagt, wohin eine Datei gehört, und das ändert sich selten. Das Tag sagt, in welchem Zustand sie ist: unbezahlt, zu prüfen, freigegeben.

## Getaggte Dateien wiederfinden

- Klick in der Seitenleiste des Finders auf ein Tag, und du siehst alles, was es hat.
- Tipp den Namen des Tags ins Suchfeld und wähl es aus den Vorschlägen.
- Klick in der Listendarstellung bei gedrückter Control-Taste auf einen Spaltentitel und blende die Spalte „Tags“ ein. Ein Klick auf ihren Titel sortiert danach.

Im Terminal macht Spotlight dasselbe:

```sh
mdfind 'kMDItemUserTags == "Unbezahlt"'
```

## Warum deine Ordner plötzlich bunt sind

Seit macOS 26 Tahoe setzt ein Tag nicht nur einen Punkt neben den Ordner, es färbt gleich das ganze Symbol. Wenn dir blaue Ordner lieber sind, schalte ganz unten in Finder › Einstellungen › Tags die Option „Ordner anhand von Tags einfärben“ aus (mehr über Ordnerfarben steht bei [Eclectic Light](https://eclecticlight.co/2025/09/18/customising-folders-in-tahoe/), auf Englisch).

## Wo Tags verloren gehen

Ein Tag steckt weder im Namen noch im Inhalt der Datei. macOS legt es in einem erweiterten Attribut ab, einer Art Notizzettel an der Datei, mit dem Namen `com.apple.metadata:_kMDItemUserTags`. Was nur den Inhalt kopiert, lässt den Zettel zurück, und niemand warnt dich.

So ging es einer Textdatei mit zwei Tags unter macOS 27.3:

| So ist die Datei gereist | Ihre Tags |
| --- | --- |
| `cp` im Terminal | noch da |
| `rsync -a`, in der Version von macOS | weg |
| ZIP-Archiv mit einem Ordner `__MACOSX`, wie es der Finder beim Komprimieren anlegt | noch da, wenn du es am Mac entpackst |
| `zip` und `unzip` im Terminal | weg |
| Mit git eingecheckt und geklont | weg |
| USB-Stick mit exFAT oder FAT | noch da, in einer versteckten zweiten Datei |

Die letzte Zeile erklärt etwas, das du vielleicht von einem Windows-PC kennst. exFAT und FAT haben keinen Platz für erweiterte Attribute, also schreibt macOS sie in eine zweite Datei daneben: `report.txt` bekommt einen Begleiter namens `._report.txt`. Unter Windows sehen diese Dateien nach Müll aus, und viele löschen sie. Damit sind auch die Tags weg.

Nimm Tags also für Dinge, deren Verlust du verkraftest. Wenn „freigegeben“ den Umweg über einen fremden Rechner überstehen muss, schreib es in den Dateinamen.

## Rot ist nicht gleich Red

Es gibt noch eine Falle, und die sehe ich auf meinem eigenen Mac, weil der Finder dort auf Deutsch läuft. Ein Tag besteht aus einem Namen und einer Farbe, und es zählt der Name. Der Finder benennt die sieben Farben in seiner eigenen Sprache, also heißt das rote Tag bei mir „Rot“ und auf einem englischen Mac „Red“.

Wenn du getaggte Dateien mit jemandem teilst, dessen Mac Englisch spricht, kannst du am Ende beides haben: denselben Punkt, aber zwei verschiedene Tags, und die Suche nach dem einen findet das andere nicht. Mit Tags, die du selbst benannt hast, passiert das nicht.

## Was NotFinder mit Tags macht

Seit Version 0.1.20 liest und schreibt NotFinder dieselben Tags wie der Finder. Rechtsklick › **Tags** zeigt die sieben Farben und deine eigenen Tags, mit einem Häkchen bei denen, die eine Datei schon hat. **Neuer Tag …** legt ein neues mit Name und Farbe an. Die Punkte stehen in jeder Darstellung neben den Namen, in der Listendarstellung gibt es eine Spalte **Tags**, nach der du sortieren kannst, und [[⌘Z]] macht alles rückgängig.

![NotFinder zeigt einen Ordner mit Kundendateien, mit farbigen Tag-Punkten neben den Namen und der Spalte Tags gleich nach Name](/img/screenshot-tags-light.png "Tags in NotFinder: Punkte neben den Namen, und die Spalte steht direkt neben Name.")

Bis 0.1.19 konnte es weniger, als es versprach. Das Menü setzte nur die Farbmarkierung, die macOS an einer zweiten Stelle neben der Liste der Tags speichert. Hatte eine Datei schon Tags, zeigte der Finder weiter die alten, und „None“ entfernte gar nichts. Jetzt ändert sich beides zusammen.

Die Punkte hätten große Ordner leicht langsamer machen können. Stattdessen sind sie schneller geworden. NotFinder hat schon vorher jede Datei gefragt, ob sie ein eigenes Symbol hat, und die Frage nach einem Attribut, das es nicht gibt, ist erstaunlich langsam. Jetzt fragt es einmal, welche Attribute da sind, und liest nur diese. Ein Ordner mit 30.000 Dateien ist samt Tags in 48 Millisekunden gelesen, vorher waren es ohne Tags 118.

Seit Version 0.1.26 kannst du auch nach Tags suchen: Tipp `tag:rot` oder `tag:"Kunde A"` in den Filter, dann sucht NotFinder in diesem Ordner, oder in die Befehlspalette ([[⌘P]]), dann im ganzen Benutzerordner.

Was in Version 0.1.33 noch fehlt: Getaggte Ordner behalten ihre normale Farbe, und auf SFTP-Servern und Android-Handys gibt es gar keine Tags. Wenn du Tags so verwendest, dass NotFinder dir dabei nicht hilft, [schreib mir](https://github.com/PendelinP/NotFinder/discussions/29), gern auch auf Deutsch.
