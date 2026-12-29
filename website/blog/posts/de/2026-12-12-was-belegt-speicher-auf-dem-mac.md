---
title: Mac-Speicher voll? So findest du heraus, was ihn belegt
description: Speicher-Einstellungen, Ordnergrößen im Finder und der Befehl du im Terminal: was jedes davon zeigt und welche 450 GB ich auf meinem eigenen Mac gefunden habe.
date: 2026-12-12
en: what-is-taking-up-space-on-my-mac
related: warum-ich-einen-finder-ersatz-baue, ordnergroessen-auf-dem-mac
---

Als ich die neue Ansicht **Speicherbelegung** von NotFinder zum ersten Mal auf meinen eigenen Benutzerordner losließ, füllten drei Rechtecke fast den ganzen Bildschirm:

- rund **300 GB Rohvideo** von einem Drohnenflug,
- **50 GB** in CapCut,
- und fast **100 GB alte Docker-Images**.

Das sind ungefähr 450 GB, die ich auf der internen SSD nicht gebraucht habe. Wieder einmal habe ich gelernt: Ich brauche gar kein Terabyte. Ich muss nur öfter hinschauen.

Wenn dein Mac meldet, dass der Speicher fast voll ist, zeige ich dir hier, was macOS mitbringt, um den Übeltäter zu finden, von der freundlichen Übersicht bis zum Terminal. Danach kommt die Ansicht, die ich gebaut habe, weil mir keines davon das ganze Bild gezeigt hat.

## Speicher-Einstellungen: die Übersicht

Ab macOS 13 Ventura öffnest du das Apple-Menü › **Systemeinstellungen › Allgemein › Speicher**. Unter macOS 12 ist es Apple-Menü › **Über diesen Mac › Speicher › Verwalten**.

Dort bekommst du einen farbigen Balken nach Kategorien (Apps, Dokumente, Fotos und so weiter), ein paar Empfehlungen und neben jeder Kategorie eine ⓘ-Taste, die auflistet, was darin steckt. Unter Dokumente siehst du zum Beispiel deine größten Dateien.

Die Übersicht beantwortet, *was für* Daten es sind, aber nicht, *wo* sie liegen. Und dann ist da immer der große graue Block namens **Systemdaten**. Apple beschreibt ihn als Dateien, die in keine der anderen Kategorien passen; ältere Fassungen der Hilfeseite nennen Protokolle, Caches, Dateien virtueller Maschinen, temporäre Dateien, Schriften und App-Support-Dateien. Öffnen oder verwalten kannst du ihn dort nicht, und genau an dieser Stelle laden sich viele eine Aufräum-App herunter.

## Finder: Ordnergrößen, ein Ordner nach dem anderen

Der Finder zeigt Ordnergrößen standardmäßig nicht an: In der Spalte „Größe“ steht bei jedem Ordner „--“. So änderst du das:

1. Öffne einen Ordner in der Listendarstellung.
2. Wähle Darstellung › „Darstellungsoptionen einblenden“ ([[⌘J]]).
3. Aktiviere **„Alle Größen berechnen“**.

Die Einstellung gilt nur für diesen einen Ordner. Klickst du im selben Fenster auf „Als Standard verwenden“, gilt sie für jeden Ordner, den du in der Listendarstellung öffnest.

Der Finder geht dann jeden Ordner durch und zählt seinen Inhalt zusammen. Bei großen Ordnern dauert das eine Weile. Und suchen musst du trotzdem: nach Größe sortieren, den größten Ordner öffnen, wieder sortieren, den nächsten öffnen. Das funktioniert, ist aber mühsame Detektivarbeit. Für einen einzelnen Ordner zeigt auch „Informationen“ ([[⌘I]]) die Größe.

## Terminal: du

Wenn dich das Terminal nicht abschreckt, liefert `du` (disk usage) die ehrlichsten Zahlen, weil es den Platz zählt, den Dateien tatsächlich auf dem Datenträger belegen:

```sh
du -hd 1 ~ 2>/dev/null | sort -h
```

Das listet jeden Ordner direkt in deinem Benutzerordner auf, versteckte eingeschlossen, nach Größe sortiert, den größten ganz unten (die allerletzte Zeile ist die Summe). `-h` zeigt Größen wie 12G statt Blockzahlen, `-d 1` hört eine Ebene tiefer auf, und `2>/dev/null` blendet die Zeilen „Operation not permitted“ für Ordner aus, die macOS unter Verschluss hält. Dann lässt du es im größten Ordner noch einmal laufen, und noch einmal.

Das ist genau und kostet nichts. Es ist aber auch viel Tipparbeit, wenn der Übeltäter fünf Ebenen tiefer sitzt.

## Alles auf einen Blick

Ich wollte all das in einem einzigen Bild sehen, also habe ich es diese Woche in NotFinder eingebaut. Klick ganz oben in der Seitenleiste unter **Favoriten** auf **Speicherbelegung**, und NotFinder durchsucht deinen Benutzerordner (oder das ganze Laufwerk) und zeichnet ihn als Karte: Je größer das Rechteck, desto mehr Platz belegt es.

![Die Ansicht Speicherbelegung in NotFinder, hier auf Englisch: ein Benutzerordner als verschachtelte Rechtecke, jeweils so groß wie der Platz, den Movies, Pictures, Library, Developer und Downloads belegen, nach Art eingefärbt, über einer Liste der größten Dateien](/img/screenshot-disk-usage.png "Speicherbelegung, hier auf Englisch: oben die Karte, darunter die größten Dateien.")

- **Farben zeigen die Dateiart**: Videos, Fotos, Disk-Images und Entwickler-Kram. Meine Drohnenaufnahmen waren ein großer Block in Videofarbe und damit kaum zu übersehen.
- **Doppelklick** auf einen Ordner zoomt hinein. Der Zurück-Knopf, die Pfadleiste oder <kbd>⌘[</kbd> bringen dich wieder heraus.
- Unter der Karte stehen die **größten Dateien** aus dem ganzen Ordner, den du gerade ansiehst, mit ihrem Speicherort und dem Datum, an dem du sie zuletzt geöffnet hast.
- Markier etwas und drück [[⌘⌫]]: Es wandert in den Papierkorb, und die Karte schrumpft sofort. [[⌘Z]] holt es zurück.
- Klick mit der rechten Maustaste auf einen Ordner oder ein Laufwerk und wähl **Speicherbelegung anzeigen**, um dort anzufangen.

Wie `du` zählt die Karte, was auf dem Datenträger tatsächlich belegt ist. Dateien in iCloud, die nicht heruntergeladen sind, zählen deshalb als null, und eine Sparse-Datei wie das Disk-Image von Docker zeigt den Platz, den sie wirklich belegt, nicht das Maximum, auf das sie wachsen könnte. Im Hintergrund wird nichts indiziert: Der Scan läuft, wenn du ihn startest, und das Ergebnis bleibt im Arbeitsspeicher. Auf meinem M2 Max braucht ein Ordner mit rund 170.000 Dateien 0,2 Sekunden, `du` etwa eine Sekunde.

## Die üblichen Verdächtigen

Was meine SSD gefüllt hat, ist ziemlich typisch, deshalb hier, was du jeweils dagegen tun kannst.

**Rohvideo.** Aufnahmen von Drohnen, Actioncams und Handys sammeln sich schnell an, und das meiste schaut sich nach dem Schnitt niemand mehr an. Behalte das fertige Video und verschieb die Rohdateien auf eine externe Festplatte, falls du glaubst, dass du sie noch einmal brauchst.

**Schnittprogramme.** CapCut hebt wie die meisten Schnittprogramme Projekte, Caches und Kopien importierter Medien auf. Such in den Einstellungen der App nach einer Möglichkeit, den Cache zu leeren, bevor du Ordner von Hand löschst. Sonst verliert die App womöglich den Überblick über ein Projekt, das du noch brauchst.

**Docker.** Docker Desktop speichert alle Images und Container in einem einzigen Disk-Image unter `~/Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw`. Im Finder sieht das deshalb aus wie eine riesige, rätselhafte Datei. Lösch sie nicht im Finder, sondern so:

```sh
docker system df         # was den Platz belegt
docker system prune -a   # jedes Image entfernen, das kein Container nutzt
```

`prune -a` lässt deine Volumes in Ruhe, außer du hängst `--volumes` an. Laut Docker kann es ein paar Minuten dauern, bis macOS den Platz zurückbekommt.

Bei mir waren es drei Dinge, und keines davon steckte in den Systemdaten.
