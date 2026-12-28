---
title: Mac sieht den Windows-PC im Netzwerk nicht: so geht es trotzdem
description: Windows-PCs tauchen im Finder fast nie unter „Netzwerk“ auf, manche NAS auch nicht. Woran das liegt, wie du dich trotzdem verbindest und was du einschalten musst.
date: 2027-01-05
en: why-mac-cant-see-windows-pc
related: android-fotos-auf-den-mac, ausschneiden-und-einfuegen-auf-dem-mac
---

Unter Windows zeigt „Netzwerk“ im Explorer die anderen Computer im Haus, und ein Doppelklick öffnet ihre freigegebenen Ordner. Auch der Finder hat einen Ort „Netzwerk“. Öffnest du ihn in einem Büro oder Zuhause mit Macs und PCs, findest du dort oft die anderen Macs und das NAS, aber nicht den Windows-PC, der direkt daneben steht.

Der PC ist da. Dein Mac hört nur nicht auf dem Kanal zu, auf dem sich der PC meldet.

## Warum der Finder keine Windows-PCs anzeigt

Computer in einem lokalen Netzwerk geben Bescheid, dass es sie gibt, und Macs und Windows-PCs machen das auf verschiedene Weise.

- **Macs** melden sich mit **Bonjour** an und suchen damit auch nach anderen. Außerdem versteht der Finder NetBIOS, die alte Art, wie Windows das Netzwerk durchsucht hat.
- **Windows 10 und 11** melden sich mit **WS-Discovery**, über einen Dienst namens „Funktionssuche-Ressourcenveröffentlichung“. macOS spricht kein WS-Discovery.
- Früher erledigte das der Dienst „Computerbrowser“, und der braucht SMB1. Seit Windows 10 Version 1709 installiert Windows SMB1 nicht mehr von selbst, und der Computerbrowser fällt damit weg ([Microsoft](https://learn.microsoft.com/de-de/windows-server/storage/file-server/troubleshoot/smbv1-not-installed-by-default-in-windows)).

Ein aktueller Windows-PC sagt dem Netzwerk also, dass er da ist, nur in einer Sprache, die dein Mac nicht versteht. Dateien austauschen können die beiden problemlos, sie finden sich bloß nicht. Viele NAS melden sich auf beide Arten, deshalb tauchen sie im Finder meistens doch auf.

## Trotzdem verbinden: „Mit Server verbinden“

Damit du die freigegebenen Ordner eines PCs öffnen kannst, muss er nicht in der Seitenleiste stehen. Du brauchst nur seinen Namen.

1. Am PC findest du den Namen unter Einstellungen › System › Info, neben „Gerätename“.
2. Am Mac wählst du im Finder Gehe zu › „Mit Server verbinden …“ oder drückst [[⌘K]].
3. Tipp `smb://` ein, dann den Namen und, wenn du ihn kennst, den freigegebenen Ordner: `smb://DESKTOP-4K2/Fotos`. Klappt es mit dem Namen nicht, nimm die IP-Adresse des PCs.
4. Wähl „Registrierte:r Benutzer:in“ und melde dich mit Benutzername und Passwort des Windows-Kontos an.

Mit dem **+** in diesem Fenster landet die Adresse unter „Bevorzugte Server“, dann musst du sie nächstes Mal nicht mehr tippen.

Welche Ordner ein PC freigibt, verrät dir auch das Terminal, bevor du dich verbindest: `smbutil view //anna@DESKTOP-4K2` fragt nach dem Passwort und listet die Freigaben auf, ohne eine davon zu verbinden.

## Was du am Windows-PC prüfen solltest

Wenn „Mit Server verbinden“ scheitert, liegt es fast immer an der Windows-Seite.

- **Das Netzwerk ist als privat eingestellt.** In einem öffentlichen Netzwerk versteckt sich Windows und sperrt die Dateifreigabe. Du findest das unter Einstellungen › Netzwerk und Internet › deine Verbindung › Netzwerkprofiltyp.
- **Netzwerkerkennung und Datei- und Druckerfreigabe sind eingeschaltet**, unter Einstellungen › Netzwerk und Internet › Erweiterte Netzwerkeinstellungen › Erweiterte Freigabeeinstellungen.
- **Der Ordner ist wirklich freigegeben.** Rechtsklick darauf, dann Eigenschaften › Freigabe.
- **Du meldest dich mit dem Passwort an, nicht mit der PIN.** Eine PIN von Windows Hello gilt nur an diesem PC. Bei einem Microsoft-Konto ist die E-Mail-Adresse der Benutzername. Hat das Konto gar kein Passwort mehr, ist ein lokales Konto nur für die Freigabe der einfachste Ausweg.
- **Als Gast geht es nicht mehr.** Windows 11 Version 24H2 Pro, Enterprise und Education verlangen für jede Verbindung SMB-Signierung ([Microsoft](https://learn.microsoft.com/de-de/windows-server/storage/file-server/smb-signing)), und eine Gastverbindung lässt sich nicht signieren. Dein Mac signiert von selbst, also meldest du dich mit einem Konto an, und es klappt.

## Was du am NAS prüfen solltest

Die meisten NAS melden sich von Haus aus bei Macs. Taucht deines im Finder nicht auf, such in den Einstellungen für die Dateifreigabe nach Bonjour. Bei einer Synology stehen die Bonjour-Optionen unter Systemsteuerung › Dateidienste › Erweitert. Der Schalter für WS-Discovery, also für Windows-PCs, sitzt gleich daneben im Reiter SMB.

## Was NotFinder dagegen macht

Wegen genau dieser Lücke hat NotFinder seit Version 0.1.16 einen Bereich **Netzwerk** in der Seitenleiste. Er hört wie der Finder auf Bonjour und stellt zusätzlich die WS-Discovery-Frage, auf die Windows-PCs antworten. Ein NAS, das auf beides antwortet, steht nur einmal da.

- Anfangs enthält der Bereich nur eine Zeile, **Computer finden …**, und erst nach einem Klick darauf schaut NotFinder ins Netzwerk, denn ab macOS 15 fragt macOS dabei, ob die App auf das lokale Netzwerk zugreifen darf. Falls du Nein gesagt hast, änderst du das unter Systemeinstellungen › Datenschutz & Sicherheit › „Lokales Netzwerk“.
- Die Computer erscheinen mit ihrem Namen und dem Symbol, das macOS für ihr Modell hat. Eine Synology gibt sich als Xserve aus und bekommt deshalb das Server-Symbol.
- Ein Klick darauf öffnet die Anmeldung von macOS selbst, mit dem Passwort aus deinem Schlüsselbund, falls du es dort gesichert hast. Dann wählst du einen freigegebenen Ordner, und er öffnet sich in einem Tab. Verbundene Freigaben stehen unter **Server**.
- Im Kontextmenü gibt es **Verbinden als …**, um dich als jemand anderes anzumelden, **Adresse kopieren** und bei Macs mit entfernter Anmeldung **Über SFTP öffnen**.
- **Mit Server verbinden …** in NotFinder öffnet `smb://`-Adressen jetzt genauso und zeigt die Freigabe in NotFinder statt im Finder.

![NotFinder mit einem Demo-Ordner; in der Seitenleiste zeigt Network zwei Synology-NAS, NAS_Pendelin und Storage, mit Server-Symbol, und unter Servers steht die verbundene Freigabe data](/img/screenshot-network.png "Der Bereich Netzwerk mit meinen zwei Synology-NAS, hier auf Englisch. Die verbundene Freigabe steht unter Servers.")

Auf meiner Synology landen meine Backups. Bevor dieser Beitrag erschienen ist, habe ich die drei Dinge ausprobiert, die ich beim Bauen nicht testen konnte: mit Passwort anmelden und eine Freigabe wählen, einen echten Windows-PC und die Abfrage „Lokales Netzwerk“ in der fertigen App unter macOS 15. Alle drei haben funktioniert.

Was der Bereich noch nicht kann, Stand Januar 2027:

- Er kann die freigegebenen Ordner eines Computers nicht auflisten, ohne zuerst einen davon zu verbinden.
- Er findet keine WebDAV- oder NFS-Server, und Netzwerkfreigaben sind nicht Teil des Suchindex.

Die Idee stammt übrigens nicht von mir. Jemand hat sich genau das im Juli 2026 in der [Diskussion #5](https://github.com/WizenPainter/shuffle/discussions/5) von Shuffle gewünscht. Findet NotFinder in deinem Netzwerk etwas nicht, das es finden sollte, [schreib es mir auf GitHub](https://github.com/PendelinP/NotFinder/issues/new?template=bug_report.yml).
