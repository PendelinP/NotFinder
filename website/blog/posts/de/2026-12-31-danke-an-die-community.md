---
title: Ein Screenshot, Ideen von fünf Leuten: danke!
description: In drei Wochen haben 22 Leute Ideen, Fehlerberichte und Code zu NotFinder beigesteuert. Was daraus wurde, was ich abgelehnt habe und was noch offen ist.
date: 2026-12-31
en: thank-you-to-the-community
related: woher-die-github-stars-kamen, warum-ich-einen-finder-ersatz-baue
---

Das ist ein Ordner mit erfundenen Kundendateien in NotFinder. Fünf Dinge darin waren nicht meine Idee.

![NotFinder zeigt einen Ordner mit Kundendateien: Lesezeichen über den Favoriten in der Seitenleiste, gestreifte Zeilen, farbige Tag-Punkte und die Spalte Tags gleich nach dem Namen](/img/screenshot-tags-light.png "Erfundene Dateien, echte Wünsche. Die Oberfläche ist hier auf Englisch: „Bookmarks“ sind die Lesezeichen, „Trash“ ist der Papierkorb.")

- **Die Lesezeichen stehen über den Favoriten**, weil John die wichtigsten Ordner [ganz oben in der Seitenleiste](https://github.com/PendelinP/NotFinder/issues/25) haben wollte.
- **Die Zeilen sind gestreift**, weil erolsavas schlecht erkennen konnte, [welche Größe und welches Datum zu welcher Datei gehören](https://github.com/PendelinP/NotFinder/issues/33).
- **Die farbigen Punkte und die Spalte Tags** gibt es, weil CuylerD gefragt hat, ob NotFinder [die Tags des Finders](https://github.com/PendelinP/NotFinder/discussions/29) kennt.
- **Diese Spalte steht direkt neben dem Namen**, weil koliofl-ops [Spalten verschieben](https://github.com/PendelinP/NotFinder/issues/23) wollte wie im Windows-Explorer.
- **In der Seitenleiste gibt es einen Papierkorb**, weil 3wade3 ihn [nicht finden konnte](https://github.com/PendelinP/NotFinder/issues/18). Er war nicht versteckt, es führte einfach kein Weg hin. Und wer den Ordner von Hand öffnete und dort etwas in den Papierkorb legen wollte, legte es vom Papierkorb in den Papierkorb.

## 22 Leute in drei Wochen

NotFinder ist am 8. Dezember 2026 erschienen. Bis zum Morgen des 28. Dezember haben 19 Leute außer mir auf GitHub 23 Issues eröffnet. Mit den Diskussionen sind es 22, die sich hingesetzt und etwas geschrieben haben. Die meisten kamen an Heiligabend oder danach, nach einem YouTube-Video, das [einen eigenen Beitrag](/de/blog/woher-die-github-stars-kamen/) hat.

Nur vier der 23 Issues waren Fehlerberichte. Dass es nur vier Fehler gibt, glaube ich keine Sekunde, also bitte weiter melden. Die anderen 19 waren Ideen.

Sechzehn der 23 waren da schon erledigt, die letzten davon mit Version 0.1.30. So kam NotFinder zu [Spalten, die sich an die Dateinamen anpassen](https://github.com/PendelinP/NotFinder/issues/20) (JosephTLyons), zur [Installation mit Homebrew](https://github.com/PendelinP/NotFinder/issues/26) (md2perpe), zu den [Tönen des Finders](https://github.com/PendelinP/NotFinder/issues/37) (davidscheidt2) und zu einem [Regler für die Symbolgröße](https://github.com/PendelinP/NotFinder/issues/60) (moeen-4262).

## Ihr habt mich auch umgestimmt

Im Finder öffnet die Leertaste Quick Look. In NotFinder öffnete sie die Vorschau am Rand. caltorix [wollte das ändern können](https://github.com/PendelinP/NotFinder/issues/64) und schrieb freundlich dazu, die Voreinstellung dürfe ruhig bleiben. jimratliff wurde deutlicher: „Space is the standard Quick Look keystroke. So the preview shouldn’t usurp that.“ Die Leertaste gehört also Quick Look, und die Vorschau hat dort nichts verloren.

Die beiden hatten recht. Seit 0.1.30 öffnet die Leertaste Quick Look, außer du verwendest die Windows-Tastenkürzel.

jimratliff hatte bis dahin vier Issues eröffnet, mehr als alle anderen (inzwischen sind es noch mehr), und kennt den Finder besser als ich. [⌘1 und ⌘2 waren zum Beispiel vertauscht](https://github.com/PendelinP/NotFinder/issues/72). Im Wunsch nach einer Spalte [**Hinzugefügt am**](https://github.com/PendelinP/NotFinder/issues/79) stand sogar, wo das Dateisystem dieses Datum aufbewahrt, und genau dort liest NotFinder es jetzt aus.

Und dann die Sprache. Ich lebe in Österreich und spreche Deutsch, die Website gab es auf Deutsch, nur die App nicht. Erst [eine nette Nachricht aus Deutschland](https://github.com/PendelinP/NotFinder/issues/70), von gauraharinama-jpg, hat den Anstoß gegeben, weit über tausend Texte zu übersetzen. Seit Version 0.1.29 spricht NotFinder Deutsch.

## Fehlerberichte, die mir die halbe Arbeit abgenommen haben

Hoogmade konnte [einen Ordner nicht auf eine Netzwerkfreigabe verschieben](https://github.com/PendelinP/NotFinder/issues/67): „permission denied“, und das ganz am Ende. Im Bericht stand auch, was funktionierte, nämlich auf die Freigabe zu kopieren und von dort zurück zu verschieben. Das hat die Suche so weit eingegrenzt, dass die Korrektur noch am selben Tag draußen war.

jaimemiguel hatte da schon [die Korrektur für einen anderen Fehler](https://github.com/PendelinP/NotFinder/pull/61) beim Verschieben auf Windows-Freigaben geschickt. Dann schlug auf demselben Mac einer unserer Tests fehl. Statt das zu ignorieren, hat jaimemiguel [eine Tabelle gepostet](https://github.com/PendelinP/NotFinder/issues/73), was macOS an jede entpackte Datei schreibt. Dahinter steckte ein echter Fehler: Dateien aus einem heruntergeladenen Zip verloren den Vermerk, welche App sie wann geladen hat.

Und manche haben gleich den Code geschickt. Fünfzehn Pull Requests von drei Leuten stecken in NotFinder. Zwölf davon sind von marcelkb: Wenn du schon einmal **Dateien suchen**, die Suche in den Einstellungen oder eine größere Schrift verwendet hast, kommt das von dort. birklbauerjonas hat die Banner, die deine Dateien nach unten schoben, durch kleine Karten in der Ecke ersetzt und **In neuem Tab öffnen** in die Kontextmenüs gebracht.

## Der eine Wunsch, den ich abgelehnt habe

Thermoptic hat alte MacBooks mit Intel-Prozessor und [fragte nach macOS Catalina](https://github.com/PendelinP/NotFinder/issues/62). Ich habe Nein gesagt: Ich habe keinen Mac mit Catalina zum Testen, und das aktuelle Xcode von Apple baut nur noch für macOS 12 oder neuer.

Als mein Nein kam, lief es bei Thermoptic schon. Die Portierung heißt [NotFinderCE](https://github.com/Thermoptic/NotFinderCE), und das README von NotFinder verlinkt sie. Noch ist sie ein früher Versuch: Thermoptic will erst mehr testen, bevor daraus eine richtige Portierung wird.

## Wer noch wartet

[Zum Start dieses Blogs](/de/blog/warum-ich-einen-finder-ersatz-baue/) habe ich geschrieben, dass jede Idee eine Antwort bekommt. Eine Antwort ist noch keine Funktion, und am 28. Dezember waren sechs Issues noch offen. Fünf davon stecken inzwischen in NotFinder:

- [Mehrere Fenster](https://github.com/PendelinP/NotFinder/issues/65) (jimratliff), seit Version 0.1.32.
- [Eine eigene Ansicht pro Ordner](https://github.com/PendelinP/NotFinder/issues/59), die NotFinder sich merkt (Olli0073), ebenfalls seit 0.1.32.
- [Gesicherte Suchen](https://github.com/PendelinP/NotFinder/issues/63) (caltorix). Seit 0.1.30 haben sie Namen und durchsuchen ganze Ordnerbäume, und seit 0.1.33 versteht **Dateien suchen** auch `kind:` und `date:`.
- [Ein Drop Stack](https://github.com/PendelinP/NotFinder/issues/34), der Dateien aus mehreren Ordnern sammelt (blip33), seit 0.1.33. Die kompaktere Ansicht dafür, auch eine Idee von blip33, kam mit 0.1.34.
- [Zwei Ordner vergleichen](https://github.com/PendelinP/NotFinder/issues/52), seit 0.1.34. Die Entwürfe brauchten zwei Runden, weil das Feedback von 5hzfh6fnkn-maker besser war als mein erster Versuch. Der Vergleich nach Inhalt kommt noch.

Einer wartet noch: [Datumsangaben im Format deines Macs](https://github.com/PendelinP/NotFinder/issues/71). 0such hat angeboten, den Code zu schicken.

Termine kann ich keine versprechen. Und bei erolsavas muss ich mich entschuldigen: Ich hatte versprochen, mich zu melden, sobald es die gestreiften Zeilen gibt. Es gab sie noch am selben Abend, gemeldet habe ich mich vier Tage später. Inzwischen gibt es dafür eine schriftliche Regel: Nach jedem Release hören alle von mir, deren Wunsch darin steckt.

## Die Sache mit der Pizza

Am 28. Dezember fragte robinkaty in einer Diskussion:

> How in the world does someone send cash, coffee, pizza? I love this app?

Wie man mir also Geld, Kaffee oder Pizza schickt. Gar nicht: Es gibt keine Kaffeekasse, und niemand schuldet mir etwas. Ich habe robinkaty vorgeschlagen, die Pizza selbst zu essen und dabei an NotFinder zu denken. Stattdessen gab es einen Beitrag über NotFinder auf Facebook, und der ist mir mehr wert als eine Pizza. Fast.

Hier also der Abspann, in der Reihenfolge des Auftritts:

[marcelkb](https://github.com/marcelkb), [birklbauerjonas](https://github.com/birklbauerjonas), [3wade3](https://github.com/3wade3), [JosephTLyons](https://github.com/JosephTLyons), [koliofl-ops](https://github.com/koliofl-ops), [JmInMx](https://github.com/JmInMx) (das ist John), [md2perpe](https://github.com/md2perpe), [CuylerD](https://github.com/CuylerD), [erolsavas](https://github.com/erolsavas), [blip33](https://github.com/blip33), [davidscheidt2](https://github.com/davidscheidt2), [jimratliff](https://github.com/jimratliff), [5hzfh6fnkn-maker](https://github.com/5hzfh6fnkn-maker), [Olli0073](https://github.com/Olli0073), [moeen-4262](https://github.com/moeen-4262), [jaimemiguel](https://github.com/jaimemiguel), [Thermoptic](https://github.com/Thermoptic), [caltorix](https://github.com/caltorix), [Hoogmade](https://github.com/Hoogmade), [gauraharinama-jpg](https://github.com/gauraharinama-jpg), [0such](https://github.com/0such) und [robinkaty](https://github.com/robinkaty).

**Danke euch allen!** Und danke an alle hinter den 63 Stars, die NotFinder am 28. Dezember hatte.

Wenn du im nächsten Abspann stehen willst, [sag mir, was dir fehlt](https://github.com/PendelinP/NotFinder/issues/new/choose). Guten Rutsch!
