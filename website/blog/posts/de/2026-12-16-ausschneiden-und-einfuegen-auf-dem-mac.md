---
title: Ausschneiden am Mac: was Windows-Umsteiger wissen müssen
description: Der Finder kann keine Dateien ausschneiden, aber verschieben. Wie ⌥⌘V funktioniert, warum Ziehen manchmal kopiert und wie du ⌘X zurückbekommst.
date: 2026-12-16
en: cut-and-paste-on-a-mac
related: warum-ich-einen-finder-ersatz-baue, finder-alternativen-mac
---

Nach Jahren unter Windows ist Strg+X für mich kein Tastenkürzel, sondern ein Reflex. Also habe ich auf meinem ersten MacBook Pro einen Ordner markiert, [[⌘X]] gedrückt, bin dorthin gegangen, wo er hingehörte, und habe [[⌘V]] gedrückt. Nichts ist passiert. Keine Fehlermeldung, kein Ordner und nichts im Menü „Bearbeiten“, das so aussah, als würde es helfen.

Der Finder ist nicht kaputt. Er schneidet keine Dateien aus, hat er noch nie, und Apple scheint nicht zu finden, dass da etwas fehlt. Du kannst Dateien mit der Tastatur verschieben. Der Finder will nur, dass du erst am Ziel entscheidest.

## Erst kopieren, am Ziel entscheiden

Markier die Datei und drück [[⌘C]], wie unter Windows. Dann drückst du in dem Ordner, in den sie gehört, [[⌥⌘V]] statt [[⌘V]]. Die Datei wird verschoben.

In der Menüleiste kannst du zusehen, was dabei passiert. Öffne im Zielordner das Menü „Bearbeiten“ und halte die Wahltaste gedrückt: Aus „Objekt einsetzen“ wird „Objekt hierherbewegen“. Das gibt es, seit OS X Lion 2011 erschienen ist.

Der eigentliche Unterschied ist, wann du dich festlegst. Unter Windows sagt Strg+X „diese Datei geht weg“, und der Explorer zeigt ihr Symbol blass an, bis du einfügst. Am Mac legt dich [[⌘C]] auf nichts fest. Du entscheidest erst am Ziel, ob du kopieren oder verschieben wolltest, und bis dahin bleibt die Datei, wo sie war, und sieht genauso aus wie vorher.

Das ist ein vernünftiges Konzept. Nur vergisst du dabei leicht die Wahltaste und hast am Ende zwei Kopien eines 4-GB-Videos.

## Warum Ziehen manchmal kopiert

Beim Ziehen stolpern viele noch öfter als beim Tastenkürzel, und hier verhält sich Windows tatsächlich genauso. Legst du eine Datei in einem anderen Ordner auf demselben Laufwerk ab, wird sie verschoben. Legst du sie auf einem USB-Stick oder einer externen Festplatte ab, wird sie kopiert, und das Original bleibt zurück.

Das kannst du beim Ziehen ändern:

- Halte [[⌘]] gedrückt, um zu verschieben, auch auf ein anderes Laufwerk.
- Halte [[⌥]] gedrückt, um zu kopieren, auch auf demselben Laufwerk. Neben dem Zeiger erscheint ein grünes Plus.

Lass die Taste erst los, nachdem du die Maustaste losgelassen hast. Die beiden Tasten entsprechen Umschalt und Strg im Explorer.

## Wenn der Name schon vergeben ist

Liegt am Ziel schon ein Objekt mit diesem Namen, fragt der Finder, ob du beide behalten, das vorhandene ersetzen oder abbrechen willst („Beide behalten“, „Ersetzen“, „Stoppen“). Verschiebst du einen ganzen Stapel, aktivier „Für alle“, bevor du antwortest, sonst kommt dieselbe Frage für jede einzelne Datei.

## So bekommst du ⌘X zurück

Wenn du einmal pro Woche eine Datei verschiebst, reicht [[⌥⌘V]], und du musst nichts installieren. Sechs Jahre am Mac haben aber nichts daran geändert, wie ich über das Verschieben von Dateien denke: hier ausschneiden, dort einfügen. Es war einer der zwei Gründe, warum ich [angefangen habe, meinen eigenen Dateimanager zu bauen](/de/blog/warum-ich-einen-finder-ersatz-baue/).

In NotFinder funktionieren Ausschneiden und Einfügen deshalb so, wie Windows es mir beigebracht hat:

- [[⌘X]] und [[⌘V]] funktionieren mit Dateien. Nach [[⌘X]] steht in der Statusleiste „✂ 3 Objekte zum Verschieben“, so siehst du, dass noch etwas zum Einfügen bereitliegt.
- Kopierst du zwischendurch etwas anderes, wird beim Einfügen ganz normal kopiert. Nichts wird aus Versehen verschoben.
- [[⌥⌘V]] geht auch, falls sich deine Finger schon an die Mac-Art gewöhnt haben.
- Ist ein Name vergeben, wählst du **Ersetzen**, **Beide behalten** oder **Überspringen**. **Ersetzen** legt die alte Datei in den Papierkorb, also holt [[⌘Z]] sie zurück.
- Beim Ziehen gelten die Regeln des Finders: Auf demselben Laufwerk wird verschoben, auf ein anderes kopiert, [[⌘]] und [[⌥]] ändern das.

Du kommst von Windows? Dann schalte in den Einstellungen gleich die Tastenbelegung **Windows Explorer** ein. Danach öffnet Return Dateien, [[F2]] benennt um, [[Entf]] (auf dem MacBook fn + Rückschritttaste) legt in den Papierkorb, und die Rückschritttaste geht zurück.

## Spickzettel

| | Windows | Finder | NotFinder |
| --- | --- | --- | --- |
| Verschieben | Strg+X, Strg+V | [[⌘C]], [[⌥⌘V]] | [[⌘X]], [[⌘V]] |
| Kopieren | Strg+C, Strg+V | [[⌘C]], [[⌘V]] | [[⌘C]], [[⌘V]] |
| Ziehen: immer verschieben | Umschalt | [[⌘]] | [[⌘]] |
| Ziehen: immer kopieren | Strg | [[⌥]] | [[⌥]] |
| Widerrufen | Strg+Z | [[⌘Z]] | [[⌘Z]] |

Funktioniert sonst noch etwas anders, als deine Finger es erwarten? [Schreib es mir auf GitHub](https://github.com/PendelinP/NotFinder/issues/new?template=feature_idea.yml). Die meisten Windows-Gewohnheiten in NotFinder haben genau so angefangen: als Beschwerde, meistens als meine eigene.
