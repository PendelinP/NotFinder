---
title: Ordnergröße am Mac anzeigen: vier Wege statt „--“ im Finder
description: Der Finder zeigt „--“, wo die Größe eines Ordners stehen sollte. Vier Wege zur Zahl, warum macOS sie nicht einfach kennt und was der Explorer macht.
date: 2027-01-26
en: folder-sizes-on-mac
related: was-belegt-speicher-auf-dem-mac, ausschneiden-und-einfuegen-auf-dem-mac
---

Öffne irgendeinen Ordner in der Listendarstellung des Finders und schau dir die Spalte „Größe“ an: Jede Datei hat eine Größe, jeder Ordner zwei Striche. Das ist kein Fehler, sondern eine Entscheidung. Wenn du weißt, warum sie so gefallen ist, ergeben die Umwege mehr Sinn.

## Warum die Größe nicht einfach dasteht

macOS speichert für Ordner keine Gesamtgröße. APFS, das Dateisystem des Mac, weiß, wie groß jede einzelne Datei ist, aber ein Ordner ist nur eine Liste von Namen. Um zu wissen, wie groß ein Ordner ist, muss ein Programm alles darin durchgehen und zusammenzählen, samt allen Unterordnern. Für deinen Downloads-Ordner geht das schnell. Für einen Ordner mit einer halben Million Dateien nicht, also macht der Finder das nur, wenn du ihn darum bittest.

Fairerweise muss man sagen: Der Windows-Explorer macht es auch nicht. Auch dort bleibt die Spalte „Größe“ bei Ordnern leer; die Zahl bekommst du nur über „Eigenschaften“.

So haben sich 300 GB Drohnenvideos auf meinem eigenen Mac versteckt. Sie lagen nicht verloren in irgendeinem Cache, sondern in einem vernünftig benannten Ordner in meinem Benutzerordner, sogar sauber einsortiert. Ich hatte sie schlicht vergessen, und eine Spalte voller Striche erinnert dich an gar nichts. Aufgefallen sind sie mir erst, als ich mir [meinen Speicher als Karte angesehen habe](/de/blog/was-belegt-speicher-auf-dem-mac/).

## 1. „Alle Größen berechnen“ einschalten

1. Öffne den Ordner in der Listendarstellung.
2. Wähle Darstellung › „Darstellungsoptionen einblenden“ ([[⌘J]]).
3. Aktiviere „Alle Größen berechnen“.

Die Option gibt es nur in der Listendarstellung, und sie gilt für den Ordner, in dem du gerade bist. Damit sie überall gilt, klick unten im selben Fenster auf „Als Standard verwenden“. Dann zeigt jeder Ordner, den du in der Listendarstellung öffnest, die Größen an. Der Finder berechnet sie im Hintergrund, deshalb tröpfeln die Zahlen in großen Ordnern nach und nach herein.

## 2. „Informationen“ für einen einzelnen Ordner

Wähl den Ordner aus und drück [[⌘I]]. Das Informationsfenster zeigt die Größe und die Anzahl der Objekte. Bei einem großen Ordner dauert es einen Moment, bis die Zahl erscheint.

## 3. Das Info-Fenster für mehrere Ordner hintereinander

Drück stattdessen [[⌥⌘I]] (im Menü: „Info-Fenster einblenden“). Es gibt nur ein Info-Fenster, und es folgt deiner Auswahl: Klick einen Ordner nach dem anderen an, und es zeigt jeweils dessen Größe, ohne dass jedes Mal ein neues Fenster aufgeht.

## 4. Terminal

```sh
du -sh ~/Downloads
```

gibt die Größe eines Ordners aus, und

```sh
du -hd 1 . | sort -h
```

listet die Größe jedes Ordners im aktuellen Ordner auf, sortiert, der größte ganz unten. Genauer erkläre ich die Befehle im Beitrag darüber, [was den Speicher auf dem Mac belegt](/de/blog/was-belegt-speicher-auf-dem-mac/).

## Was NotFinder macht

In NotFinder sind Ordnergrößen einfach eingeschaltet. Die Spalte **Größe** in der Listendarstellung zeigt sie für jeden Ordner. Berechnet werden sie im Hintergrund, während du dir die Dateien ansiehst, und zwischengespeichert, damit beim Zurückgehen in einen Ordner nicht alles von vorn beginnt. Ändert sich darin etwas, wird die Größe aktualisiert. Ist nichts ausgewählt, zeigt die Statusleiste die Gesamtgröße des aktuellen Ordners („12 Objekte, 3,4 GB“), auf der obersten Ebene eines Laufwerks stattdessen den freien Speicherplatz.

Zwei ehrliche Einschränkungen. Ein Ordner mit mehr als 400.000 Objekten behält seine Striche, weil das Durchgehen zu lange dauern würde, um noch nützlich zu sein. Und die Spalte zählt die Dateigrößen so zusammen wie der Finder, während die **Speicherbelegung** zählt, was tatsächlich auf dem Datenträger liegt. Bei einem iCloud-Ordner, der nicht heruntergeladen ist, können die beiden Zahlen deshalb weit auseinanderliegen.

Wenn die Frage nicht lautet „Wie groß ist dieser Ordner?“, sondern „Wo ist mein ganzer Speicherplatz hin?“, ist eine Spalte voller Zahlen das falsche Werkzeug. Dafür gibt es die [Speicherbelegung](/de/blog/was-belegt-speicher-auf-dem-mac/).
