---
title: Warum ich nach 20 Jahren Windows einen Finder-Ersatz baue
description: Sechs Jahre MacBook Pro und nie mit dem Finder warm geworden: kein Ordnerbaum, kein Ausschneiden. Also baue ich den Dateimanager, der mir fehlte, als Open Source.
date: 2026-12-08
en: why-im-building-a-finder-replacement
related: ausschneiden-und-einfuegen-auf-dem-mac, finder-alternativen-mac
---

Ich schreibe seit mehr als 20 Jahren Software, fast die ganze Zeit unter Windows. Heute arbeite ich als Softwarearchitekt. Vor sechs Jahren habe ich mir mein erstes MacBook Pro gekauft, vor allem wegen der Hardware: Apple Silicon war gerade erschienen, und gegen diese Leistung gab es wenig zu sagen. Inzwischen arbeite ich mit einem M2 Max, und jedes Jahr verbringe ich einen größeren Teil meines Arbeitstags am Mac.

Beim Finder sieht es anders aus. Ich mochte ihn nie, und sechs Jahre täglicher Gebrauch haben daran nichts geändert.

## Die zwei Dinge, die mir am meisten gefehlt haben

Das erste ist der Ordnerbaum. Im Windows-Explorer zeigt der Navigationsbereich deine Laufwerke und Ordner als Baum, und der Ordner, in dem du gerade bist, ist hervorgehoben. Du siehst immer, wo du bist, und jeder andere Ordner ist ein, zwei Klicks entfernt. Die Seitenleiste des Finders ist dagegen eine Liste von Favoriten. Die Spaltendarstellung kommt dem am nächsten, zeigt aber immer nur einen einzigen Pfad, und sobald du woanders hinspringst, ist der Zusammenhang weg.

Das zweite ist Ausschneiden und Einfügen. Unter Windows markierst du Dateien, drückst Strg+X, gehst in den anderen Ordner und drückst Strg+V. Der Finder kann Dateien überhaupt nicht ausschneiden. Verschieben kann er sie mit der Tastatur schon, mit [[⌘C]] und dann [[⌥⌘V]] am Ziel, aber das ist eine andere Gewohnheit, und nach zwei Jahrzehnten Strg+X hatten meine Finger darauf keine Lust.

Beides klingt nach wenig. Aber einen Dateimanager öffne ich öfter als fast jedes andere Programm, und ein Ärgernis, über das du den ganzen Tag stolperst, bleibt nicht lange klein.

## Warum nicht einfach einen kaufen?

Es gibt Dateimanager für den Mac, die einiges davon lösen. ForkLift, Path Finder, Commander One und QSpace gibt es seit Jahren, und mehrere davon sind gut. Die meisten kosten Geld, entweder einmalig oder jedes Jahr.

Das hat mich gestört, vielleicht mehr, als es sollte. Ich bin Softwarearchitekt. Ich weiß, was es heißt, Software zu bauen und zu pflegen, und ich bin ehrlich gesagt nicht sicher, ob es unserer Branche guttut, dass die Leute alles gratis erwarten. Aber für etwas so Grundlegendes wie einen Dateimanager muss man heute einfach nicht mehr bezahlen.

## Der Anfang mit Shuffle

Der erste Code, den ich dafür geschrieben habe, war gar nicht für NotFinder. Es war ein Ordnerbaum für [Shuffle](https://github.com/WizenPainter/shuffle), einen Open-Source-Dateimanager von Jaime Guzman. Shuffle ist in Rust mit [GPUI](https://www.gpui.rs/) geschrieben, dem UI-Framework hinter dem Editor Zed, und zeichnet alles mit Metal auf der GPU. Er ist auf eine Art schnell, die der Finder nicht kennt.

Am 2. Dezember habe ich Jaime zwei Pull Requests geschickt: einen Ordnerbaum wie im Explorer für die Seitenleiste und eine Seitenleiste, deren Breite du durch Ziehen am Rand ändern kannst.

Meine Liste war aber viel länger als zwei Pull Requests: eine Tastenbelegung wie im Windows-Explorer, Ausschneiden und Einfügen, Android-Handys über USB, ein Bereich für Laufwerke wie „Dieser PC“ und ein Dutzend kleinerer Explorer-Gewohnheiten. Und ich hatte das Gefühl, dass die meisten Shuffle-Nutzer nach manchem davon nie fragen würden. Meine Kollegen bei softaware und ich sind inzwischen ziemlich anspruchsvoll, wenn es um Dateimanager geht.

Also wollte ich unabhängig sein: frei, das zu bauen, was wir brauchen, und meinen Release-Zyklus selbst in der Hand haben, sprich so oft veröffentlichen, wie ich will. Ich habe NotFinder auf dem Code von Shuffle aufgebaut. Shuffle steht unter der MIT-Lizenz, und die erlaubt genau das.

Einige Funktionen auf meiner Liste gab es schon als Pull Requests von [marcelkb](https://github.com/marcelkb) an Shuffle, und er hat auch NotFinder die ersten Pull Requests geschickt. Das README nennt beide, und dabei bleibt es.

## Was in 0.1.0 steckt

Die erste Version ist seit heute draußen. Für alle, die von Windows kommen:

- Ein optionaler **Ordnerbaum** in der Seitenleiste, mit einem Bereich **This Mac**, der den Ordner aufklappt, in dem du gerade bist.
- **Ausschneiden und Einfügen**, das Dateien wirklich verschiebt, und eine **Tastenbelegung wie im Windows-Explorer**: Return öffnet, [[F2]] benennt um, Entf legt in den Papierkorb, die Rückschritttaste geht zurück, [[F5]] aktualisiert. Ein einziger Schalter in den Einstellungen.
- Ein Bereich **Devices** mit der Systemfestplatte und jedem USB-Stick und jeder externen Festplatte, jeweils mit einem Knopf zum Auswerfen.
- **Android-Handys über USB** unter **Devices**: Ordner ansehen, in beide Richtungen kopieren, umbenennen, löschen, ohne dass du zusätzlich etwas installieren musst.

Und für alle: Tabs und geteilte Ansichten, Ordnergrößen in der Listendarstellung, eine Befehlspalette ([[⌘P]]), die deinen Benutzerordner fehlertolerant durchsucht, Widerrufen für jede Dateiaktion, SFTP-Server in Tabs und 30 Themes. Das Ganze ist nativ, ohne Electron und ohne Web-View, und Listen mit 100.000 Dateien scrollen so flüssig wie solche mit 10.

## Was es noch nicht ist

Es ist jung, und das sage ich lieber gleich. Die Unterstützung für Android-Handys und SFTP-Server ist kaum mit echter Hardware getestet, und manches wird kaputtgehen. Wenn es so weit ist, will ich davon hören.

## Ideen willkommen

Ich möchte NotFinder gemeinsam mit den Leuten bauen, die es benutzen. Jede Idee bekommt eine Antwort, und Daumen-hoch-Reaktionen auf GitHub-Issues entscheiden, was als Nächstes kommt. Wenn dir etwas aus dem Explorer fehlt oder etwas, das der Finder nie für dich getan hat, [eröffne ein Issue](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml). „Im Explorer konnte ich einfach …“ ist ein guter erster Satz.
