---
title: Android-Fotos auf den Mac übertragen: was 2026 noch funktioniert
description: Android File Transfer ist von Googles Website verschwunden und startet nach macOS 27 nicht mehr auf Apple Silicon. Was stattdessen geht, mit Kabel und ohne.
date: 2026-12-29
en: android-phone-to-mac
related: warum-ich-einen-finder-ersatz-baue, finder-alternativen-mac
---

Unter Windows steckst du das Handy an, es taucht im Explorer neben deinen Laufwerken auf, und du ziehst die Fotos einfach rüber. Am Mac steckst du es an, und nichts passiert. Der Finder zeigt Android-Handys überhaupt nicht an.

Jahrelang hieß die Antwort darauf Android File Transfer, eine App von Google. Diese Antwort gilt nicht mehr. Hier steht, was im Dezember 2026 noch funktioniert: mit Bordmitteln, kabellos, mit einer Zusatz-App und so, wie ich es mache.

## Was aus Android File Transfer geworden ist

Google hat den Download-Link im Februar 2024 still und leise von android.com entfernt, und seit Juli 2024 leitet die alte Adresse android.com/filetransfer auf Quick Share für Windows weiter. Googles eigene Hilfeseite zum Übertragen von Dateien auf einen Computer behandelt inzwischen nur noch Windows und Chromebooks.

Das alte Installationsprogramm liegt zwar noch auf Googles Servern, aber es ist Version 1.0.12 von 2018 und nur für Intel-Macs gebaut. Auf Apple Silicon läuft es über Rosetta, und Apple hat angekündigt, dass [macOS 27 die letzte Version mit Rosetta ist](https://developer.apple.com/news/?id=w5ngl9k2). Danach startet Android File Transfer auf keinem Mac mit Apple Silicon mehr. Ich würde jetzt nicht mehr anfangen, mich darauf zu verlassen.

## Mit Bordmitteln: Digitale Bilder

macOS bringt die App „Digitale Bilder“ mit (du findest sie bei deinen Apps). Sie kann Fotos von einem Android-Handy importieren, wenn sich das Handy als Kamera ausgibt:

1. Schließ das Handy mit einem Kabel an, das auch Daten überträgt, und entsperr es.
2. Tipp auf die Benachrichtigung „Gerät wird über USB aufgeladen“ („Charging this device via USB“).
3. Wähl unter „USB verwenden für“ („Use USB for“) die Option **PTP**. Samsung und andere Hersteller nennen sie etwas anders; nimm die Option, in der von Fotos oder Bildern die Rede ist.
4. Öffne „Digitale Bilder“, wähl das Handy aus, leg fest, wohin die Fotos sollen, und importier sie.

Das kostet nichts und braucht keine Zusatzsoftware. In diesem Modus gibt das Handy aber nur seine Fotoordner frei (DCIM und Pictures, im internen Speicher, nicht auf der SD-Karte), und es geht nur in eine Richtung: Aufs Handy kopieren kannst du nichts.

## Ohne Kabel

**AirDrop, von manchen Android-Handys.** Googles Quick Share kann inzwischen an AirDrop senden. Laut [Googles Hilfeseite](https://support.google.com/android/answer/9286773) klappt das ab dem Pixel 8a und mit bestimmten Handys von Samsung, OnePlus, Xiaomi, Motorola und anderen; Samsung nennt die Galaxy-S26-Serie. Stell AirDrop am Mac vor dem Senden auf „10 Minuten für alle“.

**NearDrop.** [NearDrop](https://github.com/grishka/NearDrop) ist eine kostenlose, inoffizielle App, mit der ein Mac Quick-Share-Übertragungen über dein WLAN empfangen kann. Weder Google noch Samsung bieten eine Quick-Share-App für den Mac an.

**Cloud.** Google Fotos oder ein beliebiger Cloud-Speicher bringt deine Fotos irgendwann auch rüber. Für ein paar Bilder reicht das, für ein paar Gigabyte Video ist es zäh.

## Mit einer Zusatz-App

Wer ganze Ordner kopiert, will meistens den kompletten Speicher des Handys sehen, nicht nur die Fotoordner. Dafür brauchst du am Handy den Modus „Dateiübertragung“ („File transfer“, also MTP) und auf dem Mac eine App, die MTP spricht:

- **[OpenMTP](https://github.com/ganeshrvel/openmtp)** ist kostenlos und Open Source. Es wird gepflegt und bekommt ab und zu neue Versionen; Version 3.3.0 vom August 2026 hat einen Absturz unter macOS 27 behoben.
- **[MacDroid](https://www.macdroid.app/subscription)** ist kostenlos, solange du vom Handy auf den Mac kopierst; für die andere Richtung brauchst du PRO für 19,99 $ im Jahr.

## Mit NotFinder

NotFinder kann das von Haus aus, weil „Handy anstecken und Fotos kopieren“ eine der ersten Windows-Gewohnheiten auf meiner Liste war, die ich mitnehmen wollte. Stell das Handy auf **Dateiübertragung** („File transfer“), entsperr es, und es erscheint in der Seitenleiste unter **Devices**, wie ein USB-Stick. Ab da funktioniert es wie jeder andere Ordner:

- du siehst alle Ordner auf dem Handy, nicht nur die Fotos,
- du kopierst in beide Richtungen, per Drag & Drop oder mit [[⌘C]] und [[⌘V]], auch ganze Ordner,
- du kannst umbenennen, löschen und Ordner anlegen,
- und du musst nichts installieren: kein Android File Transfer, keinen Treiber.

Die Handy-Unterstützung ist die Arbeit von [marcelkb](https://github.com/marcelkb). Er hat sie zuerst für Shuffle gebaut, in [Pull Request #65](https://github.com/WizenPainter/shuffle/pull/65): MTP in reinem Rust, ohne Android File Transfer und ohne libmtp als Unterbau. Die Version in NotFinder wurde nach demselben Konzept neu gebaut. Als er den Pull Request eröffnete, hatte er die Ordner eines echten Android-Handys durchgeblättert und gesehen, dass ein Lenovo-Tablet auftauchte. Das Kopieren in beide Richtungen lief damals nur in den Tests, mit einem simulierten Handy.

Bisher kennt die Funktion also nur wenige echte Handys. Wenn deines Probleme macht, [sag mir, welches es ist](https://github.com/PendelinP/NotFinder/issues/new/choose).

## Wenn das Handy nicht auftaucht

- **Entsperr es.** Ein gesperrtes Handy gibt seine Dateien nicht frei.
- **Prüf den USB-Modus.** Viele Handys starten im Nur-Laden-Modus. Auf Samsung-Handys mit One UI 8 wechselst du von „Nur Telefon aufladen“ („Charging phone only“) auf „Dateien übertragen / Android Auto“ („Transferring files / Android Auto“).
- **Probier ein anderes Kabel.** Manche Kabel laden nur und übertragen keine Daten.
- **Beende die anderen Apps.** Es kann immer nur eine App mit dem Handy verbunden sein. Schließ also vorher Android File Transfer, OpenMTP oder MacDroid.
