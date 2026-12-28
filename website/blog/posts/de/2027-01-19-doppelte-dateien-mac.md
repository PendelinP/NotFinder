---
title: Doppelte Dateien am Mac finden, ohne die falsche Kopie zu löschen
description: macOS findet doppelte Fotos und Songs, aber keine doppelten Dateien. So findest du den Rest, und darum geben manche Duplikate gar keinen Platz frei.
date: 2027-01-19
en: duplicate-files-mac
related: was-belegt-speicher-auf-dem-mac, ordnergroessen-auf-dem-mac
---

Duplikate sammeln sich an, ohne dass sich jemand dafür entscheidet: dasselbe PDF dreimal heruntergeladen, ein Fotoexport, der zweimal gelaufen ist, ein „Backup“-Ordner, der in einen anderen Backup-Ordner kopiert wurde. Sie zu finden klingt einfach. Knifflig wird es beim sicheren Löschen.

Auf meinem Mac kommen die meisten aus zwei Ecken. Die erste kennt jeder Entwickler: `node_modules`. npm legt in jedes Projekt eine vollständige Kopie jedes Pakets, zehn Projekte mit denselben Bibliotheken enthalten also zehn Kopien. Ich habe die meisten meiner Projekte auf pnpm umgestellt, das eine einzige Kopie in einem gemeinsamen Store ablegt und sie in jedes Projekt verlinkt. Die zweite Ecke ist Musik. Ich produziere in meiner Freizeit Musik und finde immer wieder Samples, die ich doppelt abgelegt habe.

## Was macOS schon kann

macOS hat keinen allgemeinen Duplikatfinder für Dateien, aber zwei Apps kümmern sich um ihre eigenen:

- **Fotos** hat seit macOS Ventura eine Sammlung „Duplikate“. In aktuellen Versionen steht sie in der Seitenleiste unter „Sonstige“. Du kannst die Kopien zusammenführen, und die überzähligen landen für 30 Tage in „Zuletzt gelöscht“.
- **Musik** hat Ablage › Mediathek › „Doppelte Objekte einblenden“. Mit gedrückter Wahltaste wird daraus „Exakte Duplikate einblenden“, und dann erscheinen nur Songs, bei denen Name, Künstler und Album übereinstimmen.

Für alles andere, also Downloads, Dokumente, Projektordner und alte Backups, brauchst du ein Werkzeug.

## Die Falle: Duplikate, die keinen Platz belegen

Diesen Teil übersieht man leicht. Wenn du auf APFS, dem Dateisystem des Mac seit 2017, eine Datei auf demselben Laufwerk kopierst, werden die Daten meistens gar nicht kopiert. Der Finder legt einen Klon an: eine zweite Datei, die sich die Datenblöcke mit der ersten teilt. Laut Apples eigener Dokumentation [belegt ein Klon keinen zusätzlichen Speicherplatz](https://developer.apple.com/documentation/foundation/about-apple-file-system).

Drückst du also [[⌘D]] bei einem 4-GB-Video, hast du zwei Dateien mit je 4 GB, und der freie Speicher hat sich kaum verändert. Ein Duplikatfinder sieht zwei identische Dateien und meldet, dass das Löschen einer davon 4 GB freigibt. Tatsächlich wird nichts frei. Erst wenn beide weg sind, ist der Platz wieder da.

Mit Hardlinks ist es ähnlich: zwei Namen für eine Datei. Löschst du einen Namen, wird nichts frei. Und erinnerst du dich an pnpm? Auf dem Mac [klont es](https://pnpm.io/settings/node-modules#packageimportmethod) die Pakete aus seinem Store standardmäßig in deine Projekte. Der `node_modules`-Ordner eines pnpm-Projekts sieht deshalb aus wie lauter Duplikate und belegt trotzdem fast keinen Platz.

Harmlos sind Duplikate damit trotzdem nicht. Klone laufen auseinander, sobald du einen davon bearbeitest, und zwei Kopien einer Datei bedeuten immer noch zwei Orte, an denen du suchen musst. Aber wenn es dir um freien Speicher geht, ist eine große Zahl bei „könnte freigegeben werden“ womöglich weniger wert, als es scheint.

## Duplikate finden mit NotFinder

Klick mit der rechten Maustaste auf einen Ordner und wähl **Duplikate finden**, oder nimm **Gehe zu › Duplikate** für deinen Benutzerordner. NotFinder vergleicht die Dateien Byte für Byte: zuerst nach Größe, dann über eine Prüfsumme der ganzen Datei. Namen und Datum spielen keine Rolle, `photo.jpg` und `photo (1).jpg` gelten also als dieselbe Datei, wenn ihr Inhalt übereinstimmt.

Die Ergebnisse erscheinen als Gruppen, ganz oben die, die am meisten Platz freigeben, und zu jeder Kopie siehst du Speicherort und letzte Änderung. Dann:

- **Duplikate auswählen** behält von jeder Gruppe eine Kopie und wählt den Rest aus. Du bestimmst, welche bleibt: die älteste, die neueste oder die mit dem kürzesten Pfad (`photo.jpg` statt `Backup/photo copy.jpg`).
- **Diese behalten** im Kontextmenü einer Kopie behält genau die, die du ausgesucht hast.
- [[⌘⌫]] legt die Auswahl in den Papierkorb, und [[⌘Z]] holt sie zurück.

Ein paar Sicherheitsnetze sind mir wichtig: Apps, Mediatheken, dein `Library`-Ordner und Entwicklerordner (`node_modules`, `.git`, Build-Ausgaben) werden nie verglichen, außer du durchsuchst sie direkt, denn dort aufzuräumen ist Sache des Paketmanagers. Und wenn eine Auswahl jede Kopie einer Datei in den Papierkorb schicken würde, fragt NotFinder vorher nach, selbst wenn du die Rückfrage beim Papierkorb ausgeschaltet hast. Dateien mit Hardlinks zählen nur einmal.

**Die ehrliche Einschränkung:** NotFinder kann APFS-Klone noch nicht von echten Kopien unterscheiden. Sie erscheinen als Duplikate, und wenn du einen in den Papierkorb legst, wird weniger frei, als die Kopfzeile angibt. Die Lücke ist bekannt. Bis sie geschlossen ist, prüf hinterher den freien Speicher, statt der Schätzung zu vertrauen.

## Eine Routine, die funktioniert

1. Lass zuerst die [Speicherbelegung](/de/blog/was-belegt-speicher-auf-dem-mac/) laufen. Duplikate erklären selten einen vollen Mac; ein vergessener Ordner mit Rohvideos meistens schon.
2. Such nach Duplikaten in den Ordnern, in denen sie sich sammeln: Downloads, Schreibtisch, Exporte, alte Backups.
3. Behalte die älteste Kopie (meist das Original) oder die mit dem kürzesten Pfad, und sieh dir die größten Gruppen an, bevor du etwas in den Papierkorb legst.
4. Leer den Papierkorb erst, wenn du ein, zwei Tage lang nichts vermisst hast.
