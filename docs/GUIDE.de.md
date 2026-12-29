# Eine App mit JFLib schreiben (Rust)

Dieses Handbuch zeigt, wie du Apps mit JFLib schreibst, vom ersten Fenster bis zum fertigen Paket. Es ist für
Entwickler und für KI-Modelle geschrieben. Lies die ersten vier Kapitel einmal; danach steht jedes Kapitel für sich,
und du kannst nachschlagen, was du brauchst.

## Zwei Wege zu einer App

Der Code ist bei beiden gleich. Wo sie sich unterscheiden, zeigt dieses Handbuch den ersten Weg zuerst.

* **Eine eigene App** benutzt die Crate `jflib`. Sie ist die einzige Abhängigkeit, und Cargo baut alles. Das Werkzeug
  `cargo jflib` legt das Projekt an, startet seine Tests, lädt die App beim Bearbeiten neu, baut sie für Browser, Android
  und macOS und verpackt sie.
* **Eine App im JFLib-Repository** liegt in `apps/NAME`. `build_rs.py` baut sie zusammen mit der Bibliothek.

So beginnst du eine eigene App:

```sh
cargo install cargo-jflib
cargo jflib new NAME
```

[Kapitel 2](guide/de/02-skeleton.md) erklärt, was du bekommst.

## Inhalt

### Zum Einstieg

| Kapitel | Was du dort findest |
|---|---|
| [1. Regeln der Codebasis](guide/de/01-rules.md) | woran sich jede App und jede Crate im Repository hält |
| [2. Grundgerüst](guide/de/02-skeleton.md) | ein Projekt anlegen, seine Dateien, eine App mit der Standardbibliothek |
| [3. Das Modell: Immediate Mode](guide/de/03-model.md) | wie ein Frame abläuft, die Ereignisse eines Bedienelements, Ids, Zustand |
| [4. Layout](guide/de/04-layout.md) | Zeilen, Spalten, Karten, Größen |

### Die Oberfläche bauen

| Kapitel | Was du dort findest |
|---|---|
| [5. Bedienelemente](guide/de/05-widgets.md) | Schaltflächen, Textfelder, Schieberegler, Container, Bilder und der Canvas |
| [6. Befehle, Menüs, Tastenkürzel, Popups](guide/de/06-commands-and-menus.md) | eine Tabelle für Menüs und Tastenkürzel, Kontextmenüs, Popups |
| [7. Dialoge, Fenster, Titelleiste, Dateien](guide/de/07-dialogs-and-windows.md) | Meldungen, weitere Fenster, Dateidialoge, Drag and Drop |
| [10. Effekte](guide/de/10-effects.md) | Bildeffekte wie Unschärfe und Anpassungen |
| [11. Styles, Themes, Schriften](guide/de/11-styles-and-fonts.md) | hell und dunkel, die Akzentfarbe, Schriften |
| [34. App-Themes und Style zur Laufzeit](guide/de/34-app-themes.md) | eigene Farben und Größen, den Style im laufenden Betrieb wechseln |
| [27. Bedienung mit der Tastatur](guide/de/27-keyboard.md) | Fokus, Tab-Stopps, prüfen, ob jedes Bedienelement erreichbar ist |
| [19. Barrierefreiheit (Screenreader)](guide/de/19-accessibility.md) | was ein Screenreader von deiner App erfährt |

### Größere Bausteine

| Kapitel | Was du dort findest |
|---|---|
| [15. Datenansichten und App-Rahmen](guide/de/15-data-views.md) | sortierbare Tabellen, Bäume, andockbare Panels, Diagramme, andere Sprachen |
| [22. Diagramme: Knoten, Ports und Verbindungen](guide/de/22-diagrams.md) | ein Editor für Kästen und Verbindungen |
| [23. Konsolen: `ui.terminal`](guide/de/23-consoles.md) | ein Terminal in deinem Fenster |
| [24. Mehrfarbige Vektorsymbole](guide/de/24-symbols.md) | Bilder mit mehreren Farben, die dem Theme folgen |
| [25. Zeitachse für Ereignisse und Hex-Ansicht](guide/de/25-timeline-and-hex-view.md) | aufgezeichnete Ereignisse über die Zeit, Bytes neben ihrem Text |
| [26. Befehlsbäume: `base::cmdtree`](guide/de/26-command-trees.md) | Befehlszeilen mit Abkürzungen, Hilfe und Vervollständigung |
| [28. Rich-Text- und Code-Editor: `ui.richtext`, `ui.code_editor`](guide/de/28-text-editors.md) | formatierter Text, Quellcode in Farbe |
| [31. SVG-Bilder und der Bildbetrachter](guide/de/31-images.md) | Bilder zeigen, zoomen und scrollen |
| [32. Markdown- und HTML-Ansicht, Listen mit unterschiedlich hohen Zeilen](guide/de/32-documents-and-lists.md) | Hilfeseiten, Versionshinweise, Chats und Feeds |
| [35. Fenster in einem Bereich, Taskleiste und Vollbild](guide/de/35-inner-windows.md) | ein Desktop in deiner App |

### Dateien, Netzwerk und Hintergrundarbeit

| Kapitel | Was du dort findest |
|---|---|
| [8. Dateien, Einstellungen, Bilder](guide/de/08-files-and-settings.md) | Dateien lesen und schreiben, Einstellungen merken, Bilder laden |
| [9. Threads](guide/de/09-threads.md) | Arbeit im Hintergrund, `async`-Aufgaben |
| [17. Netzwerkprogramme](guide/de/17-network.md) | TLS, DNS, HTTP, SSH, E-Mail und eigene Server |
| [20. Geheimnisse (Passwörter, Tokens, Schlüssel)](guide/de/20-secrets.md) | Passwörter im Speicher des Systems ablegen |
| [40. PDF, Tabellen, Zeichnungen und andere Dateien](guide/de/40-documents-and-data.md) | die Crates für PDF, Excel, DXF, Visio, JSON und XML |

### Desktop, Smartphone, Ton und Spiele

| Kapitel | Was du dort findest |
|---|---|
| [21. Desktop-Integration](guide/de/21-desktop-integration.md) | Autostart, Taskleiste, Dateitypen, globale Tastenkürzel, Bildschirmfotos |
| [33. Ton](guide/de/33-sound.md) | Töne abspielen, mit dem Mikrofon aufnehmen |
| [36. Sensoren und Standort: `plat::sensors`](guide/de/36-sensors.md) | Bewegungssensoren und der Standort des Geräts |
| [37. Der Finger](guide/de/37-touch.md) | Berührung, Gesten, die Bildschirmtastatur |
| [38. Smartphones und Tablets](guide/de/38-phones-and-tablets.md) | was sich auf kleinen Bildschirmen von selbst ändert |
| [39. Spiele](guide/de/39-games.md) | Mauszeiger festhalten, Tastenpositionen, Gamepads |

### Testen, Fehler suchen und wachsen

| Kapitel | Was du dort findest |
|---|---|
| [12. Testen: immer prüfen](guide/de/12-testing.md) | Testskripte, ihre Befehle, Bilder, Frame-Zeiten |
| [30. Live-Inspektor](guide/de/30-inspector.md) | in die laufende App schauen, Hot Reload |
| [13. Stolperfallen](guide/de/13-pitfalls.md) | Fehler, die leicht passieren |
| [16. Mehrere Programme pro App, eigene Crates der App](guide/de/16-several-programs.md) | Code zwischen Fenster und Kommandozeile teilen |
| [14. Plugins](guide/de/14-plugins.md) | Plugins sicher in deine App laden |
| [29. Skripte: `script` (Compiler und VM)](guide/de/29-scripts.md) | JFScript, eine Skriptsprache für deine App |
| [18. Updates](guide/de/18-updates.md) | signierte Updates, die sich bei Fehlern zurücknehmen |

## Wo du noch nachsehen kannst

| Frage | Dokument |
|---|---|
| Welche Funktion brauche ich, und was sind ihre Argumente? | [API.md](API.md), aus den Quellen erzeugt |
| Wie wird ein Bedienelement in einer echten App benutzt? | `apps/gallery` zeigt jedes davon |
| Woher haben Bedienelemente ihr Aussehen? | [STYLES.md](STYLES.md) |
| Wie liefere ich meine App aus? | [PACKAGING.md](PACKAGING.md) |
| Was versprechen die Crates von Version zu Version? | [VERSIONING.md](VERSIONING.md) |
| Was ist JFLib insgesamt? | die `README.md` des Repositorys |

Die Beispiele in diesem Handbuch wurden mit der Bibliothek übersetzt und ausgeführt. Namen wie `ID_*`, `CMD_*` und die Felder
von `self` gehören zur jeweiligen Beispiel-App.
