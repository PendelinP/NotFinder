"""German homepage: website/public/de/index.html is generated from the English
website/public/index.html by replacing the pieces below, so both pages keep the
same structure, demos and screenshots. website/blog/build.py runs this.

When the English page changes, the build lists every English piece that no
longer matches (a stale pair) and every visible text that is still English on
the German page. Fix both here: translate new text, update changed pairs.

Rules: du, standard German, macOS and Windows terms as their German versions
show them, NotFinder's own interface labels stay English (the app is English).
See website/blog/STYLE.md › German.
"""

from __future__ import annotations

import html.parser
import re

# (English piece, German piece). Replaced everywhere, in this order, so put
# longer pieces before shorter ones that they contain.
PAIRS: list[tuple[str, str]] = [
    # --- head ---------------------------------------------------------------
    ('<html lang="en">', '<html lang="de">'),
    ("<title>NotFinder: the file manager macOS forgot to ship</title>",
     "<title>NotFinder: der Dateimanager, den macOS vergessen hat</title>"),
    ('<meta name="description" content="NotFinder is a fast, GPU-rendered, open source file manager for macOS. Tabs, split panes, a folder tree, cut and paste, a disk usage map, Android phones over USB, SFTP and network shares, 30 themes and a Windows Explorer keymap.">',
     '<meta name="description" content="NotFinder ist ein schneller Open-Source-Dateimanager für macOS, auf der GPU gezeichnet. Tabs, geteilte Ansicht, Ordnerbaum, Ausschneiden und Einfügen, eine Speicherkarte, Android-Handys über USB, SFTP und Netzwerkfreigaben, 30 Themes und eine Windows-Explorer-Tastenbelegung.">'),
    ('<link rel="canonical" href="https://notfinder.app/">',
     '<link rel="canonical" href="https://notfinder.app/de/">'),
    ('<meta property="og:locale" content="en_US">', '<meta property="og:locale" content="de_DE">'),
    ('<meta property="og:url" content="https://notfinder.app/">',
     '<meta property="og:url" content="https://notfinder.app/de/">'),
    ('<meta property="og:title" content="NotFinder: the file manager macOS forgot to ship">',
     '<meta property="og:title" content="NotFinder: der Dateimanager, den macOS vergessen hat">'),
    ('<meta property="og:description" content="Fast, native and open source. Built for people who expect more from a file manager, especially those who just moved over from Windows.">',
     '<meta property="og:description" content="Schnell, nativ und Open Source. Für alle, die mehr von einem Dateimanager erwarten, vor allem wenn sie gerade von Windows kommen.">'),
    ('<meta property="og:image:alt" content="NotFinder: the file manager macOS forgot to ship, next to a screenshot of the app">',
     '<meta property="og:image:alt" content="NotFinder: the file manager macOS forgot to ship, neben einem Screenshot der App">'),
    ('<link rel="alternate" type="application/rss+xml" title="NotFinder Blog" href="/blog/feed.xml">',
     '<link rel="alternate" type="application/rss+xml" title="NotFinder-Blog" href="/de/blog/feed.xml">'),
    ('"url": "https://notfinder.app/",', '"url": "https://notfinder.app/de/",\n    "inLanguage": "de",'),
    ('"operatingSystem": "macOS 12 or later",', '"operatingSystem": "macOS 12 oder neuer",'),
    ('"description": "A fast, GPU-rendered, open source file manager for macOS.",',
     '"description": "Ein schneller Open-Source-Dateimanager für macOS, auf der GPU gezeichnet.",'),

    # --- navigation ---------------------------------------------------------
    ('<a class="skip" href="#main">Skip to content</a>', '<a class="skip" href="#main">Zum Inhalt springen</a>'),
    ('aria-label="NotFinder home"', 'aria-label="NotFinder-Startseite"'),
    ('<nav class="nav-links" aria-label="Main">', '<nav class="nav-links" aria-label="Hauptnavigation">'),
    ('<nav class="footer-links" aria-label="Footer">', '<nav class="footer-links" aria-label="Fußzeile">'),
    ('<a href="#windows">Windows switchers</a>', '<a href="#windows">Windows-Umsteiger</a>'),
    ('<a href="#features">Features</a>', '<a href="#features">Funktionen</a>'),
    ('<a href="/blog/">Blog</a>', '<a href="/de/blog/">Blog</a>'),
    ('<a class="nav-lang" href="/de/" hreflang="de" lang="de" aria-label="Deutsch">DE</a>',
     '<a class="nav-lang" href="/" hreflang="en" lang="en" aria-label="English">EN</a>'),
    ('<a href="/de/" hreflang="de" lang="de">Deutsch</a>', '<a href="/" hreflang="en" lang="en">English</a>'),
    ('aria-label="Star NotFinder on GitHub"', 'aria-label="NotFinder auf GitHub einen Star geben"'),

    # --- hero ---------------------------------------------------------------
    ('<h1 id="hero-title">The file manager<br> macOS forgot to ship.</h1>',
     '<h1 id="hero-title">Der Dateimanager,<br> den macOS vergessen hat.</h1>'),
    ('<p class="lead">Tabs, split panes, a real folder tree, cut and paste, and folder sizes everywhere. Native, fast and free, for people who outgrew Finder and everyone who just moved over from Windows.</p>',
     '<p class="lead">Tabs, geteilte Ansicht, ein echter Ordnerbaum, Ausschneiden und Einfügen und Ordnergrößen überall. Nativ, schnell und kostenlos, für alle, denen der Finder zu wenig ist, und alle, die gerade von Windows kommen.</p>'),
    ("</svg> Download for macOS", "</svg> Für macOS herunterladen"),
    ("</svg> View on GitHub", "</svg> Auf GitHub ansehen"),
    ("</svg> Star on GitHub", "</svg> Auf GitHub einen Star geben"),
    ('Downloading NotFinder.dmg. Open it and drag NotFinder into Applications. <a href="#download">Install steps</a>',
     'NotFinder.dmg wird geladen. Öffne die Datei und zieh NotFinder in den Ordner „Programme“. <a href="#download">So geht die Installation</a>'),
    ("Downloading NotFinder.dmg. Next: step 2.", "NotFinder.dmg wird geladen. Weiter mit Schritt 2."),
    ('<p class="phone-note">NotFinder runs on your Mac. Open notfinder.app there to download it.</p>',
     '<p class="phone-note">NotFinder läuft auf deinem Mac. Öffne notfinder.app dort, um es herunterzuladen.</p>'),
    ("</span> release notes</a>", "</span> Versionshinweise</a>"),
    ("<span>Free and open source</span>", "<span>Kostenlos und Open Source</span>"),
    ("<span>Notarized by Apple</span>", "<span>Von Apple notarisiert</span>"),
    ("<span>Universal for Apple Silicon &amp; Intel</span>", "<span>Universal für Apple Silicon &amp; Intel</span>"),
    ("<span>macOS 12 or later</span>", "<span>macOS 12 oder neuer</span>"),
    ('alt="NotFinder with two panes side by side: a project folder with folder sizes and an Explorer-blue selection on the left, Downloads sorted by size on the right, and a sidebar with Disk Usage, Recents and Trash under Favorites, a USB stick with an eject button under Devices and the folder tree under This Mac"',
     'alt="NotFinder mit zwei Bereichen nebeneinander: links ein Projektordner mit Ordnergrößen und Explorer-blauer Auswahl, rechts Downloads nach Größe sortiert, dazu die Seitenleiste mit Disk Usage, Recents und Trash unter Favorites, einem USB-Stick mit Auswerfen-Knopf unter Devices und dem Ordnerbaum unter This Mac"'),
    ('<p class="pun-line">Yes, it\'s a pun.</p>', '<p class="pun-line">Ja, das ist ein Wortspiel.</p>'),
    ("<p class=\"pun-sub\">NotFinder is <em>not</em> Finder. It's what you reach for when Finder can't find a way to do what you need.</p>",
     '<p class="pun-sub">NotFinder ist <em>nicht</em> der Finder. Es ist das, wonach du greifst, wenn der Finder nicht mehr weiterweiß.</p>'),

    # --- Windows switchers -------------------------------------------------
    ('<h2 id="windows-title">Welcome, defectors.</h2>', '<h2 id="windows-title">Willkommen, Überläufer.</h2>'),
    ('<p class="sub">Coming from Windows? Switching to a Mac is great right up until you open Finder. No cut and paste, no folder tree, no “This PC”, no way to plug in your Android phone and just copy your photos.</p>',
     '<p class="sub">Du kommst von Windows? Der Umstieg auf den Mac ist großartig, bis du den Finder öffnest. Kein Ausschneiden und Einfügen, kein Ordnerbaum, kein „Dieser PC“, und kein Weg, einfach dein Android-Handy anzustecken und die Fotos herunterzukopieren.</p>'),
    ('<p class="sub">NotFinder picks you up right where Explorer left you.</p>',
     '<p class="sub">NotFinder holt dich genau dort ab, wo dich der Explorer zurückgelassen hat.</p>'),
    ("<p>“I've been a software developer for over 20 years, almost all of it on Windows. Apple Silicon brought me to the Mac, but as a die-hard Windows user I never got along with Finder. So I built the alternative I was missing.”</p>",
     "<p>„Ich bin seit über 20 Jahren Softwareentwickler, fast die ganze Zeit unter Windows. Apple Silicon hat mich zum Mac gebracht, aber als eingefleischter Windows-Nutzer bin ich mit dem Finder nie warm geworden. Also habe ich die Alternative gebaut, die mir gefehlt hat.“</p>"),
    ("</a>, creator of NotFinder</footer>", "</a>, Entwickler von NotFinder</footer>"),
    ('alt="NotFinder\'s sidebar: Devices with Macintosh HD and a USB stick with an eject button, and the folder tree under This Mac opened to Documents and Projects"',
     'alt="Die Seitenleiste von NotFinder: Devices mit Macintosh HD und einem USB-Stick mit Auswerfen-Knopf, darunter der Ordnerbaum unter This Mac, aufgeklappt bis Documents und Projects"'),
    ("<figcaption>Your drives and the folder tree, right in the sidebar.</figcaption>",
     "<figcaption>Deine Laufwerke und der Ordnerbaum, direkt in der Seitenleiste.</figcaption>"),
    ('<th scope="col">You\'re used to</th>', '<th scope="col">Du kennst aus Windows</th>'),
    ('<th scope="row">Explorer\'s keyboard shortcuts</th><td><h3>A Windows Explorer keymap</h3><p>Return opens, <kbd>F2</kbd> renames, <kbd>Delete</kbd> (fn + delete on a MacBook) moves to the Trash, <kbd>Backspace</kbd> (the delete key) goes back, <kbd>F5</kbd> refreshes, and Cut + Paste moves files. One switch in Settings.</p>',
     '<th scope="row">Die Tastenkürzel des Explorers</th><td><h3>Eine Explorer-Tastenbelegung</h3><p>Return öffnet, <kbd>F2</kbd> benennt um, <kbd>Entf</kbd> (am MacBook fn + ⌫) legt in den Papierkorb, die Rückschritttaste <kbd>⌫</kbd> geht zurück, <kbd>F5</kbd> aktualisiert, und Ausschneiden + Einfügen verschiebt Dateien. Ein Schalter in den Einstellungen.</p>'),
    ('<th scope="row">The folder tree in the navigation pane</th><td><h3>An Explorer-style folder tree</h3><p>An optional tree in the sidebar with a <b>This Mac</b> section, and the open folder revealed automatically.</p>',
     '<th scope="row">Den Ordnerbaum im Navigationsbereich</th><td><h3>Ein Ordnerbaum wie im Explorer</h3><p>Ein optionaler Baum in der Seitenleiste mit einem Bereich <b>Dieser Mac</b>, der den offenen Ordner von selbst aufklappt.</p>'),
    ('<th scope="row">“This PC” with all your drives</th><td><h3>Devices, all in one place</h3><p>The system disk and every USB stick and external drive, each with an eject button.</p>',
     '<th scope="row">„Dieser PC“ mit allen Laufwerken</th><td><h3>Alle Laufwerke an einem Ort</h3><p>Die Systemplatte und jeder USB-Stick und jede externe Festplatte, jeweils mit einem Knopf zum Auswerfen.</p>'),
    ('<th scope="row">Network in the navigation pane</th><td><h3>Your network, in the sidebar</h3><p>Windows PCs, NAS drives and Macs on your network show up under <b>Network</b>. Click one, sign in, and its shared folders open in a tab.</p>',
     '<th scope="row">„Netzwerk“ im Navigationsbereich</th><td><h3>Dein Netzwerk in der Seitenleiste</h3><p>Windows-PCs, NAS-Laufwerke und Macs in deinem Netzwerk erscheinen unter <b>Netzwerk</b>. Klick einen an, melde dich an, und seine freigegebenen Ordner öffnen sich in einem Tab.</p>'),
    ('<th scope="row">Plugging in your Android phone</th><td><h3>Android phones over USB</h3><p>Your phone shows up under Devices (MTP). Browse, copy both ways, rename, delete. Nothing extra to install.</p>',
     '<th scope="row">Das Android-Handy anstecken</th><td><h3>Android-Handys über USB</h3><p>Dein Handy erscheint unter Devices (MTP). Durchsuchen, in beide Richtungen kopieren, umbenennen, löschen. Ohne zusätzliche Software.</p>'),
    ('<th scope="row">Replace / Skip / Keep both</th><td><h3>A real conflict dialog</h3><p>For every taken name. Replacing never destroys anything: the old file goes to the Trash and one <kbd>⌘Z</kbd> brings it back.</p>',
     '<th scope="row">Ersetzen / Überspringen / Beide behalten</th><td><h3>Ein echter Konfliktdialog</h3><p>Für jeden Namen, den es schon gibt. Ersetzen zerstört nie etwas: Die alte Datei landet im Papierkorb, und ein <kbd>⌘Z</kbd> holt sie zurück.</p>'),
    ('<th scope="row">Free space shown on the drive</th><td><h3>Space where you need it</h3><p>Free and total space in the status bar at a drive\'s root, the folder\'s size everywhere else, and <a href="#disk-usage">Disk Usage</a> to see what fills it.</p>',
     '<th scope="row">Den freien Speicher am Laufwerk</th><td><h3>Speicherplatz, wo du ihn brauchst</h3><p>Ganz oben auf einem Laufwerk zeigt die Statusleiste freien und gesamten Speicher, sonst die Größe des Ordners, und die <a href="#disk-usage">Speicherbelegung</a> zeigt, was ihn füllt.</p>'),
    ('<th scope="row">The address bar</th><td><h3>The full path, one click away</h3><p>The full path sits in the title strip. One click copies it.</p>',
     '<th scope="row">Die Adressleiste</th><td><h3>Der ganze Pfad, einen Klick entfernt</h3><p>Der vollständige Pfad steht in der Titelleiste. Ein Klick kopiert ihn.</p>'),
    ('<th scope="row">The blue selection</th><td><h3>Windows-blue selection</h3><p>Explorer-blue rows in every theme that doesn\'t bring its own selection color.</p>',
     '<th scope="row">Die blaue Auswahl</th><td><h3>Auswahl in Windows-Blau</h3><p>Explorer-blaue Zeilen in jedem Theme, das keine eigene Auswahlfarbe mitbringt.</p>'),

    # --- search -------------------------------------------------------------
    ('<h2 id="search-title">Find it before you finish typing.</h2>',
     '<h2 id="search-title">Gefunden, bevor du fertig getippt hast.</h2>'),
    ('<p class="sub">Press <kbd>⌘P</kbd> and start typing. Fuzzy search over your whole home folder, with typo tolerance and path browsing.</p>',
     '<p class="sub">Drück <kbd>⌘P</kbd> und tipp los. Fuzzy-Suche über deinen ganzen Benutzerordner, die Tippfehler verzeiht und Pfade durchblättern lässt.</p>'),
    ("<li><kbd>↩</kbd> opens the file, <kbd>⌘↩</kbd> jumps to its folder</li>",
     "<li><kbd>↩</kbd> öffnet die Datei, <kbd>⌘↩</kbd> springt in ihren Ordner</li>"),
    ("<li><kbd>⇧↩</kbd> opens <b>all hits in a results tab</b> with sortable columns</li>",
     "<li><kbd>⇧↩</kbd> öffnet <b>alle Treffer in einem eigenen Tab</b> mit sortierbaren Spalten</li>"),
    ("<li><kbd>⌘K</kbd> shows actions for the highlighted result</li>",
     "<li><kbd>⌘K</kbd> zeigt Aktionen für den markierten Treffer</li>"),
    ("<li>Save any search to the sidebar and get back to it in one click. Finder's Smart Folders are there, too</li>",
     "<li>Jede Suche in der Seitenleiste sichern und mit einem Klick wieder aufrufen. Auch die intelligenten Ordner aus dem Finder stehen dort</li>"),
    ("<li><b>Find Files</b> (<kbd>⌥⌘F</kbd>) searches a folder without Spotlight: by name pattern, text, date, size, even photo dimensions</li>",
     "<li><b>Dateien suchen</b> (<kbd>⌥⌘F</kbd>) durchsucht einen Ordner ohne Spotlight: nach Namensmuster, Text, Datum, Größe und sogar nach Bildmaßen</li>"),
    ('alt="NotFinder\'s command palette open over a folder: typing “report” finds Quarterly Report.pdf, with hints for opening it, showing it in its folder, all results and actions"',
     'alt="Die Befehlspalette von NotFinder über einem Ordner: Die Eingabe „report“ findet Quarterly Report.pdf, mit Hinweisen zum Öffnen, zum Zeigen im Ordner, zu allen Treffern und zu Aktionen"'),

    # --- terminal -----------------------------------------------------------
    ('<h2 id="terminal-title">A terminal that\'s already in the right folder.</h2>',
     '<h2 id="terminal-title">Ein Terminal, das schon im richtigen Ordner ist.</h2>'),
    ("<p class=\"sub\">For everyone who thinks in <code>cd</code>. Show the terminal bar at the bottom of the window and type: every command runs in the folder you're looking at.</p>",
     '<p class="sub">Für alle, die in <code>cd</code> denken. Blende die Terminalleiste unten im Fenster ein und tipp los: Jeder Befehl läuft in dem Ordner, den du gerade ansiehst.</p>'),
    ('alt="NotFinder showing the src folder of a project, with the terminal bar at the bottom: git status, cd src, mkdir hooks and git log ran in the open folder, the new hooks folder is in the list, and npm test is typed at the src prompt"',
     'alt="NotFinder zeigt den src-Ordner eines Projekts, unten die Terminalleiste: git status, cd src, mkdir hooks und git log liefen im offenen Ordner, der neue Ordner hooks steht in der Liste, und am Prompt in src ist npm test eingetippt"'),
    ("<li>It works both ways: <code>cd</code> moves the file list, and opening a folder or switching panes moves the prompt</li>",
     "<li>Es geht in beide Richtungen: <code>cd</code> bewegt die Dateiliste, und wenn du einen Ordner öffnest oder die Seite wechselst, zieht der Prompt mit</li>"),
    ("<li>Runs through your login shell in the background, so the window stays responsive and <kbd>⌃C</kbd> cancels</li>",
     "<li>Läuft im Hintergrund über deine Login-Shell, das Fenster bleibt also bedienbar, und <kbd>⌃C</kbd> bricht ab</li>"),
    ("<li>The list refreshes when a command finishes: what <code>mkdir</code>, <code>git checkout</code> or a build leaves behind shows up at once</li>",
     "<li>Die Liste aktualisiert sich, sobald ein Befehl fertig ist: Was <code>mkdir</code>, <code>git checkout</code> oder ein Build hinterlässt, ist sofort da</li>"),
    ("<li><kbd>Tab</kbd> completes names, <kbd>↑</kbd> <kbd>↓</kbd> bring back earlier commands</li>",
     "<li><kbd>Tab</kbd> vervollständigt Namen, <kbd>↑</kbd> <kbd>↓</kbd> holen frühere Befehle zurück</li>"),
    ("<li>Need vim or a REPL? Right-click › Services › <b>Open in Terminal</b>, iTerm, Ghostty, kitty, WezTerm, Warp or Alacritty</li>",
     "<li>Du brauchst vim oder eine REPL? Rechtsklick › Dienste › <b>In Terminal öffnen</b>, iTerm, Ghostty, kitty, WezTerm, Warp oder Alacritty</li>"),
    ('<p class="term-how">Turn it on under <b>View › Show/Hide Terminal Bar</b>. <b>Terminal history</b> in Settings › General keeps the output above the prompt.</p>',
     '<p class="term-how">Einschalten unter <b>Darstellung › Terminalleiste ein-/ausblenden</b>. <b>Terminalverlauf</b> in Einstellungen › Allgemein behält die Ausgabe über dem Prompt.</p>'),

    # --- disk usage ---------------------------------------------------------
    # The menu entry; only here, as an earlier pair has the same link in it.
    ('<a href="#disk-usage">Disk Usage</a>', '<a href="#disk-usage">Speicher</a>'),
    ('<h2 id="disk-title">See what fills your disk.</h2>', '<h2 id="disk-title">Sieh, was deinen Speicher füllt.</h2>'),
    ('<p class="sub">Click <b>Disk Usage</b> at the top of Favorites. Your home folder is scanned in seconds and drawn as a map: the bigger the rectangle, the more space it takes.</p>',
     '<p class="sub">Klick auf <b>Speicherbelegung</b> ganz oben unter Favoriten. Dein Benutzerordner ist in Sekunden durchsucht und wird als Karte gezeichnet: Je größer das Rechteck, desto mehr Platz belegt es.</p>'),
    ('alt="NotFinder\'s Disk Usage view: a home folder drawn as nested rectangles sized by how much space Movies, Pictures, Library, Developer and Downloads take, colored by kind, above a list of the largest files with where they are, their size and when they were last opened"',
     'alt="Die Ansicht „Speicherbelegung“ von NotFinder: ein Benutzerordner als verschachtelte Rechtecke, so groß wie der Platz, den Movies, Pictures, Library, Developer und Downloads belegen, nach Art eingefärbt, darunter die größten Dateien mit Ort, Größe und wann sie zuletzt geöffnet wurden"'),
    ("<li>Colors tell videos, photos, disk images and developer clutter apart</li>",
     "<li>Farben unterscheiden Videos, Fotos, Disk-Images und Entwickler-Ballast</li>"),
    ("<li>Double-click to zoom into a folder, <kbd>⌘[</kbd> to go back out</li>",
     "<li>Doppelklick zoomt in einen Ordner, <kbd>⌘[</kbd> wieder heraus</li>"),
    ("<li>The <b>largest files</b> inside, with where they are and when you last opened them</li>",
     "<li>Die <b>größten Dateien</b> darin, mit Ort und wann du sie zuletzt geöffnet hast</li>"),
    ("<li><kbd>⌘⌫</kbd> moves one to the Trash and the map shrinks at once; <kbd>⌘Z</kbd> brings it back</li>",
     "<li><kbd>⌘⌫</kbd> legt eine in den Papierkorb, und die Karte schrumpft sofort; <kbd>⌘Z</kbd> holt sie zurück</li>"),
    ("<li>Right-click any folder or drive: <b>Show Disk Usage</b></li>",
     "<li>Rechtsklick auf einen Ordner oder ein Laufwerk: <b>Speicherbelegung anzeigen</b></li>"),
    ("<li><b>Find Duplicates</b> lists identical files and selects all but one copy of each for you</li>",
     "<li><b>Duplikate finden</b> listet identische Dateien auf und wählt für dich alle Kopien bis auf eine aus</li>"),

    # --- features -----------------------------------------------------------
    ('<h2 id="features-title">Everything Finder should have been.</h2>',
     '<h2 id="features-title">Alles, was der Finder hätte sein sollen.</h2>'),
    ('<p class="sub">Tabs, split panes, a real filter, undo for everything, and every device you own, in one fast native app.</p>',
     '<p class="sub">Tabs, geteilte Ansicht, ein richtiger Filter, Rückgängig für alles und jedes deiner Geräte, in einer schnellen, nativen App.</p>'),
    ("<h3>Tabs, split panes and windows</h3>", "<h3>Tabs, geteilte Ansicht und Fenster</h3>"),
    ("<p>Drag a tab to an edge to split the window, or open another one with <kbd>⌘N</kbd>. Files go from pane to pane and from window to window, and everything is back after a restart.</p>",
     "<p>Zieh einen Tab an den Rand, um das Fenster zu teilen, oder öffne mit <kbd>⌘N</kbd> ein weiteres. Dateien ziehst du von Seite zu Seite und von Fenster zu Fenster, und nach einem Neustart ist alles wieder da.</p>"),
    ("<h3>Flat view</h3>", "<h3>Alles in einer Liste</h3>"),
    ("<p>Every file in all subfolders in one sortable list. The PDF you saved somewhere in a project is one click away.</p>",
     "<p>Flat view zeigt jede Datei aus allen Unterordnern in einer sortierbaren Liste. Das PDF, das du irgendwo in einem Projekt abgelegt hast, ist einen Klick entfernt.</p>"),
    ("<h3>Filter like you mean it</h3>", "<h3>Filtern, aber richtig</h3>"),
    ("<p>Press <kbd>/</kbd> or just start typing. Operators narrow any folder instantly. Type in the box, or try one:</p>",
     "<p>Drück <kbd>/</kbd> oder tipp einfach los. Operatoren grenzen jeden Ordner sofort ein. Tipp ins Feld oder probier einen aus:</p>"),
    ('aria-label="Try a filter"', 'aria-label="Einen Filter ausprobieren"'),
    ('aria-label="Filter the sample files" placeholder="Filter, for example kind:image"',
     'aria-label="Die Beispieldateien filtern" placeholder="Filtern, zum Beispiel kind:image"'),
    ('aria-label="Clear the filter"', 'aria-label="Filter leeren"'),
    ("<h3>Collect now, deliver later</h3>", "<h3>Erst sammeln, dann ablegen</h3>"),
    ("<p>Drag files from any folder onto the <b>Drop Stack</b> at the bottom of the sidebar, or press <kbd>⌘S</kbd>. They stay where they are until you know where they go.</p>",
     "<p>Zieh Dateien aus beliebigen Ordnern auf den <b>Drop Stack</b> unten in der Seitenleiste, oder drück <kbd>⌘S</kbd>. Sie bleiben, wo sie sind, bis du weißt, wohin sie sollen.</p>"),
    ("<h3>All at once or group by group</h3>", "<h3>Alles auf einmal oder Gruppe für Gruppe</h3>"),
    ("<p>Open the destination and press <kbd>⇧⌘V</kbd> to move everything there. <kbd>⌃⌘V</kbd> moves one group at a time, so each can go to a folder of its own. One <kbd>⌘Z</kbd> takes back a whole delivery.</p>",
     "<p>Öffne den Zielordner und drück <kbd>⇧⌘V</kbd>, um alles dorthin zu verschieben. <kbd>⌃⌘V</kbd> verschiebt immer nur eine Gruppe, so kann jede in einen anderen Ordner. Ein <kbd>⌘Z</kbd> nimmt alles zurück, was du zusammen abgelegt hast.</p>"),
    ('alt="NotFinder with the folder Taxes 2026 open and the Drop Stack at the bottom of the sidebar: three groups of files from Downloads, Receipts and Desktop, above the buttons Move here and Copy here"',
     'alt="NotFinder mit dem geöffneten Ordner Taxes 2026 und dem Drop Stack unten in der Seitenleiste: drei Gruppen von Dateien aus Downloads, Receipts und Desktop, darunter die Knöpfe Move here und Copy here"'),
    ('<p class="shot-note">Nine files from three folders, waiting to go to Taxes 2026. Nothing has moved yet.</p>',
     '<p class="shot-note">Neun Dateien aus drei Ordnern warten auf den Umzug nach Taxes 2026. Verschoben ist noch nichts.</p>'),
    ("<h3>Is the backup complete?</h3>",
     "<h3>Ist das Backup vollständig?</h3>"),
    ("<p><b>Compare Folders</b> puts two folders side by side, such as your photos and their backup. Next to every file it says whether the copy has the same one, an older or newer one, or none at all, in all subfolders. To be sure, compare by <b>Contents</b>: that also finds damaged copies and renamed files.</p>",
     "<p><b>Ordner vergleichen</b> zeigt zwei Ordner nebeneinander, zum Beispiel deine Fotos und ihr Backup. Bei jeder Datei steht, ob sie in der Kopie gleich, älter, neuer oder gar nicht da ist, auch in allen Unterordnern. Willst du sichergehen, vergleiche nach <b>Inhalt</b>: Das findet auch beschädigte Kopien und umbenannte Dateien.</p>"),
    ("<h3>Copy only what's missing</h3>",
     "<h3>Nur kopieren, was fehlt</h3>"),
    ("<p>One click selects what the copy lacks and leaves newer files alone. The next one copies each file into the subfolder where it belongs. NotFinder asks before it replaces anything, and one <kbd>⌘Z</kbd> takes it all back.</p>",
     "<p>Ein Klick wählt aus, was der Kopie fehlt, und lässt neuere Dateien in Ruhe. Der nächste kopiert jede Datei in den Unterordner, in den sie gehört. Bevor NotFinder etwas ersetzt, fragt es nach, und ein <kbd>⌘Z</kbd> nimmt alles zurück.</p>"),
    ('alt="NotFinder comparing the contents of the folder Trip 2026 on this Mac with its copy on the drive Backup: between the two lists every file is marked as Identical, Differs, Renamed, Missing, Extra, Older or Newer, and the button Copy 8 Items is above the left one"',
     'alt="NotFinder vergleicht den Inhalt des Ordners Trip 2026 auf diesem Mac mit seiner Kopie auf dem Laufwerk Backup: Zwischen den beiden Listen steht bei jeder Datei Identical, Differs, Renamed, Missing, Extra, Older oder Newer, und über der linken ist der Knopf Copy 8 Items"'),
    ('<p class="shot-note">Trip 2026 on this Mac and on a backup drive, compared by contents. old-town.pdf has the same date and size on both, but the copy is damaged. IMG_3285.jpg is there already, just under another name.</p>',
     '<p class="shot-note">Trip 2026 auf dem Mac und auf dem Backup-Laufwerk, nach Inhalt verglichen, hier mit englischer Oberfläche. old-town.pdf hat auf beiden Seiten dasselbe Datum und dieselbe Größe, aber die Kopie ist beschädigt. IMG_3285.jpg ist schon da, nur unter einem anderen Namen.</p>'),
    ("<h3>Your Finder tags come along</h3>", "<h3>Deine Finder-Tags kommen mit</h3>"),
    ("<p>They're the same tags Finder uses, with their colors next to every name. Add several to a file, create your own, sort by them, and undo it all with <kbd>⌘Z</kbd>.</p>",
     "<p>Es sind dieselben Tags wie im Finder, mit ihren Farben neben jedem Namen. Gib einer Datei mehrere, leg eigene an, sortier danach und nimm alles mit <kbd>⌘Z</kbd> zurück.</p>"),
    ("<h3>Arrange it your way</h3>", "<h3>Alles da, wo du es willst</h3>"),
    ("<p>Drag columns, Favorites and whole sidebar sections into your own order. Add columns for tags, the date a photo was taken, dimensions, duration or pages. Folders can remember their view: Photos as a gallery, Downloads by date.</p>",
     "<p>Zieh Spalten, Favoriten und ganze Abschnitte der Seitenleiste in deine Reihenfolge. Blende Spalten für Tags, Aufnahmedatum, Bildmaße, Dauer oder Seitenzahl ein. Ordner können sich ihre Darstellung merken: Fotos als Galerie, Downloads nach Datum.</p>"),
    ('alt="NotFinder showing a folder of client files with colored tag dots next to the names and a Tags column right after Name, every second row shaded, and Bookmarks moved above Favorites in the sidebar"',
     'alt="NotFinder zeigt einen Ordner mit Kundendateien: farbige Tag-Punkte neben den Namen, die Spalte Tags gleich nach Name, jede zweite Zeile schattiert, und in der Seitenleiste steht Bookmarks über Favorites"'),
    ('<p class="shot-note">Bookmarks first, Tags next to Name, every second row shaded. You set the order by dragging; the shading is a switch in Settings.</p>',
     '<p class="shot-note">Bookmarks zuerst, Tags neben Name, jede zweite Zeile schattiert. Die Reihenfolge ziehst du dir zurecht, die Schattierung ist ein Schalter in den Einstellungen.</p>'),
    ("<h3>Fast by design</h3>", "<h3>Von Grund auf schnell</h3>"),
    ('<p>GPU-rendered with <a href="https://www.gpui.rs/">GPUI</a> on Metal, no Electron, no web view. 100,000 items scroll as smoothly as 10, and new downloads appear instantly.</p>',
     '<p>Auf der GPU gezeichnet, mit <a href="https://www.gpui.rs/">GPUI</a> auf Metal, ohne Electron und ohne Web-View. 100.000 Einträge scrollen so flüssig wie 10, und neue Downloads erscheinen sofort.</p>'),
    ("<h3>Work with files safely</h3>", "<h3>Sicher mit Dateien arbeiten</h3>"),
    ("<p>Copy, move and batch rename with full undo. Nothing is ever silently overwritten.</p>",
     "<p>Kopieren, verschieben und viele Dateien auf einmal umbenennen, alles mit Rückgängig. Nichts wird je stillschweigend überschrieben.</p>"),
    ("<p><b>“Roadmap.md”</b> already exists here.</p>", "<p><b>„Roadmap.md“</b> gibt es hier schon.</p>"),
    ("<h3>Connect everything</h3>", "<h3>Alles verbinden</h3>"),
    ("<p>Phones, servers, network shares and clouds open like folders. Server passwords stay in the macOS Keychain.</p>",
     "<p>Handys, Server, Netzwerkfreigaben und Clouds öffnen sich wie Ordner. Server-Passwörter bleiben im Schlüsselbund von macOS.</p>"),
    ('<p class="tags">Android (MTP) · SFTP · SMB shares · iCloud Drive · Dropbox · Google Drive · OneDrive · USB drives</p>',
     '<p class="tags">Android (MTP) · SFTP · SMB-Freigaben · iCloud Drive · Dropbox · Google Drive · OneDrive · USB-Laufwerke</p>'),
    ("<h3>See before you open</h3>", "<h3>Erst sehen, dann öffnen</h3>"),
    ("<p>A preview pane and inspector for images, PDFs, code, Markdown, CSV, archives, audio and video, plus Get Info and Quick Look.</p>",
     "<p>Vorschau und Inspector für Bilder, PDFs, Code, Markdown, CSV, Archive, Audio und Video, dazu Informationen und Quick Look.</p>"),
    ('<p class="more">Also built in: list, icon, column and gallery views, the Trash in the sidebar, the sounds you know from Finder, script actions, Quick Actions, saved searches, bookmarks with names of your own and two-finger swipes. <a href="https://github.com/PendelinP/NotFinder#-features">Every feature in the README</a></p>',
     '<p class="more">Außerdem eingebaut: Listen-, Symbol-, Spalten- und Galeriedarstellung, der Papierkorb in der Seitenleiste, die vertrauten Töne aus dem Finder, Skript-Aktionen, Schnellaktionen, gesicherte Suchen, Lesezeichen mit eigenen Namen und Wischen mit zwei Fingern. <a href="https://github.com/PendelinP/NotFinder#-features">Alle Funktionen im README (Englisch)</a></p>'),

    ('<span>Skip</span><span>Keep both</span><span class="primary">Replace</span>',
     '<span>Überspringen</span><span>Beide behalten</span><span class="primary">Ersetzen</span>'),

    # --- themes -------------------------------------------------------------
    ('<h2 id="themes-title">30 themes. Try them right here.</h2>',
     '<h2 id="themes-title">30 Themes. Probier sie gleich hier aus.</h2>'),
    ('<p class="sub">Catppuccin, Dracula, Nord, Gruvbox, Solarized, Tokyo Night, Finder Light and Dark and many more, each with per-color customization. NotFinder can follow macOS appearance with one theme for light mode and one for dark, and shade every second row in the theme\'s colors or your own.</p>',
     '<p class="sub">Catppuccin, Dracula, Nord, Gruvbox, Solarized, Tokyo Night, Finder Light und Dark und viele mehr, jedes Farbe für Farbe anpassbar. NotFinder kann dem Erscheinungsbild von macOS folgen, mit einem Theme für hell und einem für dunkel, und jede zweite Zeile schattieren, in den Farben des Themes oder in deinen eigenen.</p>'),
    ('aria-label="Preview of NotFinder in the selected theme"', 'aria-label="Vorschau von NotFinder im gewählten Theme"'),
    ("<span>/Users/you/Documents</span>", "<span>/Users/du/Documents</span>"),
    ("<p>Favorites</p>", "<p>Favoriten</p>"),
    ('<span>Applications</span><span class="on">Documents</span><span>Downloads</span><span>Pictures</span>',
     '<span>Programme</span><span class="on">Dokumente</span><span>Downloads</span><span>Bilder</span>'),
    ("<p>Devices</p>", "<p>Geräte</p>"),
    ("<span>USB Stick</span>", "<span>USB-Stick</span>"),
    ('<span class="on">Documents</span><span>Projects</span>', '<span class="on">Dokumente</span><span>Projekte</span>'),
    ("<span>Name</span><span>Kind</span><span>Size</span>", "<span>Name</span><span>Art</span><span>Größe</span>"),
    ("</i>Design</span><span>Folder</span><span>73.3 KB</span>", "</i>Design</span><span>Ordner</span><span>73,3 KB</span>"),
    ("</i>Invoices</span><span>Folder</span><span>105.3 KB</span>", "</i>Rechnungen</span><span>Ordner</span><span>105,3 KB</span>"),
    ("</i>Photos</span><span>Folder</span><span>859.9 KB</span>", "</i>Fotos</span><span>Ordner</span><span>859,9 KB</span>"),
    ("<span>CSV File</span>", "<span>CSV-Datei</span>"),
    ("<span>Text Document</span>", "<span>Textdokument</span>"),
    ("<span>Source Code</span>", "<span>Quellcode</span>"),
    ('<span>F1 · Shortcuts</span><span class="accent">1 of 6 selected</span>',
     '<span>F1 · Tastenkürzel</span><span class="accent">1 von 6 ausgewählt</span>'),
    ('<p class="theme-name">Showing <b data-theme-name>', '<p class="theme-name">Zu sehen: <b data-theme-name>'),

    # --- shortcuts ----------------------------------------------------------
    ('<h2 id="shortcuts-title">Bring your shortcuts with you.</h2>',
     '<h2 id="shortcuts-title">Nimm deine Tastenkürzel mit.</h2>'),
    ('<p class="sub">Pick the macOS preset or the Windows Explorer preset, then rebind anything you like in Settings › Keybinds. On a Mac, <kbd>⌘</kbd> does what Ctrl did and <kbd>⌥</kbd> is Alt.</p>',
     '<p class="sub">Wähl die macOS-Belegung oder die Explorer-Belegung und leg danach in Einstellungen › Tastenkürzel alles so, wie du willst. Am Mac macht <kbd>⌘</kbd>, was Strg gemacht hat, und <kbd>⌥</kbd> ist Alt.</p>'),
    ('aria-label="Keymap preset"', 'aria-label="Tastenbelegung"'),
    ("<span>Command palette / search</span>", "<span>Befehlspalette / Suche</span>"),
    ("<span>Filter this folder</span>", "<span>Diesen Ordner filtern</span>"),
    ("<kbd>/</kbd> or just type", "<kbd>/</kbd> oder einfach tippen"),
    ("<span>Open</span>", "<span>Öffnen</span>"),
    ("<span>Rename</span>", "<span>Umbenennen</span>"),
    ("<span>Go up</span>", "<span>Nach oben</span>"),
    ("<span>Back / Forward</span>", "<span>Zurück / Vorwärts</span>"),
    ("<kbd>⌫</kbd> (delete) or", "<kbd>⌫</kbd> (Rückschritt) oder"),
    ("<span>Move to Trash</span>", "<span>In den Papierkorb</span>"),
    ("<kbd>⌦</kbd> (fn + delete) or", "<kbd>⌦</kbd> (fn + ⌫) oder"),
    ("<span>Copy / Cut / Paste</span>", "<span>Kopieren / Ausschneiden / Einfügen</span>"),
    ("<span>Undo / Redo</span>", "<span>Rückgängig / Wiederholen</span>"),
    ("<span>Get Info</span>", "<span>Informationen</span>"),
    ("<span>Preview / Quick Look</span>", "<span>Vorschau / Quick Look</span>"),
    ("<kbd>⇧Space</kbd>", "<kbd>⇧Leertaste</kbd>"),
    ("<kbd>Space</kbd>", "<kbd>Leertaste</kbd>"),
    ("<span>Refresh</span>", "<span>Aktualisieren</span>"),
    ("<span>Edit the path</span>", "<span>Pfad bearbeiten</span>"),
    ("<span>New tab / Close tab</span>", "<span>Neuer Tab / Tab schließen</span>"),
    ("<span>New window / Close window</span>", "<span>Neues Fenster / Fenster schließen</span>"),
    ("<span>Close other tabs / Close all windows</span>", "<span>Andere Tabs schließen / Alle Fenster schließen</span>"),
    ("<span>Add to Drop Stack / Move it here</span>", "<span>Auf den Drop Stack / Hierher verschieben</span>"),
    ("<span>Show hidden files</span>", "<span>Unsichtbare Dateien zeigen</span>"),
    ("<span>All shortcuts</span>", "<span>Alle Tastenkürzel</span>"),
    ("</kbd> or <kbd>", "</kbd> oder <kbd>"),

    # --- community ----------------------------------------------------------
    ('<h2 id="community-title">Your ideas are explicitly welcome.</h2>',
     '<h2 id="community-title">Deine Ideen sind ausdrücklich erwünscht.</h2>'),
    ('<p class="sub">NotFinder is community-driven. Polished or half-baked, a tiny paper cut or a big feature: we want to hear it. “In Windows Explorer I could just…” is a great way to start.</p>',
     '<p class="sub">NotFinder entsteht mit seiner Community. Ausgefeilt oder halbgar, ein kleines Ärgernis oder eine große Funktion: Wir wollen es hören, gern auch auf Deutsch. „Im Windows Explorer konnte ich einfach …“ ist ein guter Anfang.</p>'),
    (">Suggest a feature</a>", ">Idee vorschlagen</a>"),
    (">Browse ideas by 👍</a>", ">Ideen nach 👍 ansehen</a>"),
    ("<dt>Every idea gets an answer</dt><dd>New ideas are triaged regularly and labelled accepted, needs-discussion or not-planned, with a reason. Nothing disappears into silence.</dd>",
     "<dt>Jede Idee bekommt eine Antwort</dt><dd>Neue Ideen werden regelmäßig gesichtet und als accepted, needs-discussion oder not-planned markiert, mit Begründung. Nichts verschwindet einfach.</dd>"),
    ('<dt>Some are built the same day</dt><dd>Five requests from December 2026, each released the day it was made: <a href="https://github.com/PendelinP/NotFinder/issues/20">column widths</a>, <a href="https://github.com/PendelinP/NotFinder/issues/23">column order</a>, <a href="https://github.com/PendelinP/NotFinder/issues/25">your own order for Favorites</a>, <a href="https://github.com/PendelinP/NotFinder/issues/33">alternate row colors</a> and <a href="https://github.com/PendelinP/NotFinder/issues/37">Finder\'s sounds</a>.</dd>',
     '<dt>Manche sind noch am selben Tag drin</dt><dd>Fünf Wünsche aus dem Dezember 2026, jeder am Tag des Vorschlags veröffentlicht: <a href="https://github.com/PendelinP/NotFinder/issues/20">Spaltenbreiten</a>, <a href="https://github.com/PendelinP/NotFinder/issues/23">Spaltenreihenfolge</a>, <a href="https://github.com/PendelinP/NotFinder/issues/25">eigene Reihenfolge der Favoriten</a>, <a href="https://github.com/PendelinP/NotFinder/issues/33">abwechselnde Zeilenfarben</a> und <a href="https://github.com/PendelinP/NotFinder/issues/37">die Töne aus dem Finder</a>.</dd>'),
    ("<dt>Pull requests are welcome</dt><dd>Small, focused PRs get reviewed quickly, and if yours is close, maintainers may push the last fixups for you.</dd>",
     "<dt>Pull Requests sind willkommen</dt><dd>Kleine, fokussierte PRs werden schnell durchgesehen, und wenn deiner fast fertig ist, pushen die Maintainer die letzten Korrekturen auch selbst.</dd>"),
    ("<dt>👍 decides what's next</dt><dd>The roadmap is whatever the community upvotes. Add a reaction to the ideas you want most.</dd>",
     "<dt>👍 entscheidet, was als Nächstes kommt</dt><dd>Auf die Roadmap kommt, was die Community nach oben wählt. Reagiere auf die Ideen, die du dir am meisten wünschst.</dd>"),

    ('<h3>Like it? Leave a star.</h3>', '<h3>Gefällt’s dir? Lass einen Star da.</h3>'),
    ('<p>It costs nothing and is a lovely way to say thanks. It also helps NotFinder get officially listed in Homebrew. Then a plain <code>brew install --cask notfinder</code> is all it takes.</p>',
     '<p>Er kostet nichts und ist ein schönes Dankeschön. Außerdem hilft er NotFinder, offiziell in Homebrew aufgenommen zu werden. Dann reicht ein einfaches <code>brew install --cask notfinder</code>.</p>'),

    # --- download -----------------------------------------------------------
    ('<h2 id="download-title">Three steps, one minute.</h2>', '<h2 id="download-title">Drei Schritte, eine Minute.</h2>'),
    ('<p class="sub">A universal app for Apple Silicon and Intel Macs running macOS 12 or later. It speaks English and German.</p>',
     '<p class="sub">Eine Universal-App für Macs mit Apple Silicon und Intel, ab macOS 12. Die App spricht Deutsch und Englisch und richtet sich nach deinem Mac. Die Bilder auf dieser Seite zeigen sie auf Englisch.</p>'),
    ("<p>Get the latest <b>NotFinder.dmg</b> from GitHub Releases.</p>",
     "<p>Lade die neueste <b>NotFinder.dmg</b> aus den GitHub Releases.</p>"),
    ("<h3>Install</h3>", "<h3>Installieren</h3>"),
    ("<p>Open the disk image and drag NotFinder into your Applications folder.</p>",
     "<p>Öffne das Disk-Image und zieh NotFinder in deinen Ordner „Programme“.</p>"),
    ("<h3>First launch</h3>", "<h3>Erster Start</h3>"),
    ("<p>Releases are signed and notarized by Apple, so NotFinder opens like any other app. After that it keeps itself up to date: when a new version is out, a toast offers to install it.</p>",
     "<p>Die Releases sind signiert und von Apple notarisiert, NotFinder öffnet sich also wie jede andere App. Danach hält es sich selbst aktuell: Gibt es eine neue Version, bietet ein Hinweis an, sie zu installieren.</p>"),
    ("<span>Or install with Homebrew</span>", "<span>Oder mit Homebrew installieren</span>"),
    ('<p class="code-note">For everyone who already uses <a href="https://brew.sh">Homebrew</a>. It installs the same signed app from GitHub Releases.</p>',
     '<p class="code-note">Für alle, die <a href="https://brew.sh">Homebrew</a> schon nutzen. Installiert wird dieselbe signierte App aus den GitHub Releases.</p>'),
    ("<span>Verify your download</span>", "<span>Download prüfen</span>"),
    ('aria-label="Copy command"', 'aria-label="Befehl kopieren"'),
    ('<p class="code-note">Every release is built in CI from a tagged commit, so you can check where a download came from.</p>',
     '<p class="code-note">Jedes Release wird in der CI aus einem getaggten Commit gebaut, so kannst du prüfen, woher ein Download stammt.</p>'),
    ("<span>Build from source</span>", "<span>Aus dem Quellcode bauen</span>"),
    ('aria-label="Copy commands"', 'aria-label="Befehle kopieren"'),
    ('<span class="c"># needs the Command Line Tools and Rust</span>', '<span class="c"># braucht die Command Line Tools und Rust</span>'),
    ('<p class="code-note">Small crates for UI, file operations, search, themes, SFTP and MTP. See <a',
     '<p class="code-note">Kleine Crates für Oberfläche, Dateioperationen, Suche, Themes, SFTP und MTP. Mehr in <a'),
    ("<p><b>Young and moving fast.</b> The core is covered by more than 1,300 unit tests, but some paths haven't met real hardware yet: Android phones, SFTP servers and trackpad gestures in particular. If something breaks, <a",
     "<p><b>Jung und schnell unterwegs.</b> Der Kern ist mit mehr als 1.300 Unit-Tests abgesichert, aber manches hat noch keine echte Hardware gesehen, vor allem Android-Handys, SFTP-Server und Trackpad-Gesten. Wenn etwas nicht funktioniert, <a"),
    (">tell us</a>. That's how it gets better.</p>", ">sag uns Bescheid</a>. Genau so wird es besser.</p>"),

    # --- final call ---------------------------------------------------------
    ('<h2 id="final-title">Stop fighting Finder.</h2>', '<h2 id="final-title">Schluss mit dem Kampf gegen den Finder.</h2>'),
    ('<p class="sub">Free, open source, and shaped by the people who use it.</p>',
     '<p class="sub">Kostenlos, Open Source und geformt von den Menschen, die es benutzen.</p>'),

    # --- footer -------------------------------------------------------------
    (">Contributing</a>", ">Mitmachen</a>"),
    (">MIT License</a>", ">MIT-Lizenz</a>"),
    ("<p class=\"legal\">NotFinder is an independent project and isn't affiliated with or endorsed by Apple Inc. Finder and macOS are trademarks of Apple Inc.</p>",
     '<p class="legal">NotFinder ist ein unabhängiges Projekt und steht in keiner Verbindung zu Apple Inc. Finder und macOS sind Marken von Apple Inc.</p>'),
    ('<p class="legal">Media owner under § 25 MedienG (Austrian Media Act): Philipp Pendelin, Enns, Austria</p>',
     '<p class="legal">Medieninhaber nach § 25 MedienG: Philipp Pendelin, Enns, Österreich</p>'),
]

# Visible texts that rightly stay the same in German: names, file names, and
# words German borrowed.
SAME = {
    "ARCHITECTURE.md", "Blog", "Community", "Design", "Download", "Downloads", "Drop Stack", "GPUI",
    "GitHub", "Homebrew", "Macintosh HD", "Name", "NotFinder", "NotFinder Dark", "NotFinder.dmg",
    "Philipp Pendelin", "Quarterly Report.pdf", "Releases", "Roadmap.md", "Star", "Terminal",
    "Theme", "Themes", "Windows Explorer", "budget-2026.csv", "content:todo", "date:7d",
    "demo-recording.mov", "ext:rs", "hello.rs", "kind:image", "listing.rs", "macOS", "main.rs",
    "notes.md", "screenshot.png", "size:>10mb", "vacation-001.jpg",
}


class _Text(html.parser.HTMLParser):
    """Collects visible text and the attributes people read (alt, aria-label…)."""

    SKIP = {"script", "style", "code", "pre", "kbd", "svg"}
    ATTRS = {"alt", "aria-label", "placeholder", "title"}

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.depth = 0
        self.out: set[str] = set()

    def handle_starttag(self, tag, attrs):
        if tag in self.SKIP:
            self.depth += 1
        for k, v in attrs:
            if v and (k in self.ATTRS or (tag == "meta" and k == "content" and
                                          any(a == ("name", "description") or a[0] == "property" and a[1] in ("og:title", "og:description")
                                              for a in attrs))):
                self._add(v)

    def handle_endtag(self, tag):
        if tag in self.SKIP and self.depth:
            self.depth -= 1

    def handle_data(self, data):
        if not self.depth:
            self._add(data)

    def _add(self, text: str) -> None:
        text = " ".join(text.split())
        if re.search(r"[A-Za-z]{3}", text):
            self.out.add(text)


def texts(page: str) -> set[str]:
    p = _Text()
    p.feed(page)
    return p.out


def translate(english: str) -> tuple[str, list[str], list[str]]:
    """The German page, the English pieces that no longer match, and the texts
    that are still English."""
    page = english
    stale = []
    for en, de in PAIRS:
        if en not in page:
            stale.append(en)
            continue
        page = page.replace(en, de)
    untranslated = sorted((texts(page) & texts(english)) - SAME)
    return page, stale, untranslated
