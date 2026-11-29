# JFDiagrammer – Skripte (JFScript, Stufe S6)

Automatisierung statt VBA (FEATURES.md UI-21, RX-10, NO-01, Entscheidung F7): JFDiagrammer gibt JFScript ein
Objektmodell seiner Zeichnung und speichert die Skripte einer Zeichnung in ihrer Datei. Die Richtung steht in
JFScripts [docs/RICHTUNG.md](https://github.com/JFLibrary/JFScript/blob/main/docs/RICHTUNG.md) (G3–G9, S4, S6),
die Host-Schnittstelle in dessen docs/HOST.md.

**Stand (2026-11-28): Welle 1 und 2 fertig.** Welle 1: das Objektmodell und die Speicherung. Welle 2:
`jfscript-ide` in der App – der Aufgabenbereich „Skripte“ mit Editor, Konsole, Debugger, Objektkatalog und dem
Fenster „Skripte“, Entwicklertools › Skripte, die Leiste für Skripte in Zeichnungen (G5.2), die Skripte einer
Zeichnung bearbeiten, die Ereignisse in beide Richtungen ([unten](#die-ide-in-der-app)).

| Datei | Inhalt |
|---|---|
| [`src/script_host.rs`](src/script_host.rs) | `ScriptModel` (was zwischen Aufrufen bleibt) und `ScriptHost` (`script::Host` über `Document` und Formel-Engine) |
| [`src/script_api.rs`](src/script_api.rs) | die Beschreibung `script::Api` für Editor, Prüfungen, benannte Argumente und den Objektkatalog |
| [`src/script_store.rs`](src/script_store.rs) | die Skripte einer Zeichnung als Teile ihres Pakets |
| [`src/script_check.rs`](src/script_check.rs) | `--check-scripts` (die Prüfungen ohne Fenster), `--bench-scripts [N]` (die Messung nach G6) |
| [`src/script_ui.rs`](src/script_ui.rs) | (Welle 2) die IDE in der App: Aufgabenbereich, Befehle, Vertrauensleiste, die Skripte einer Zeichnung bearbeiten, der Takt des Runners |
| [`src/script_events.rs`](src/script_events.rs) | (Welle 2) die Änderungen der App als Ereignisse der Skripte, die Runden, ein Takt mit der Zeichnung als Host |
| [`src/script_check2.rs`](src/script_check2.rs) | (Welle 2) die Prüfungen der Anbindung an `jfscript-ide` (Teil von `--check-scripts`), `--write-script-files DIR` für visio_check |
| [`lib/diagram_core/src/effects.rs`](../../lib/diagram_core/src/effects.rs) | allgemein: was eine Änderung getan hat (geschriebene Zellen, Shapes dazu und weg, Text) – für Zuhörer wie die Skripte |
| [`lib/diagram_io/src/app_parts.rs`](../../lib/diagram_io/src/app_parts.rs) | allgemein: eigene Teile einer App im VSDX-Paket (JFLib kennt keine Skripte, G8) |

## Speicherung

Die Skripte einer Zeichnung sind Teile ihres Pakets, wie das VBA-Projekt einer `.vsdm` (Entscheidung S6). Jedes
Skript ist ein Teil; der Hauptteil (`/visio/document.xml`) nennt jedes mit einer Beziehung.

| Was | Wert |
|---|---|
| Teilname | `/jflib/scripts/<Dateiname>`; jedes Byte außer `A–Z a–z 0–9 - . ~` (und ein Punkt am Ende) als `_XX` (zwei große Hex-Ziffern): „Grüße und mehr.jfs“ wird `/jflib/scripts/Gr_C3_BC_C3_9Fe_20und_20mehr.jfs`. Nicht OPCs `%XX`: Visio 16 öffnet ein Paket mit `%C3%BC` oder `%2B` in einem Teilnamen gar nicht (Welle 2, [Visio-Gegenprobe](#visio-gegenprobe-welle-2)). Beim Lesen gelten `_XX` und `%XX`; ein `_` ohne zwei Hex-Ziffern dahinter steht für sich |
| Inhaltstyp | `text/vnd.jflib.jfscript` (JFScript-Quelltext, UTF-8; ein BOM wird beim Lesen weggelassen) |
| Beziehungstyp | `http://jflib.org/jfscript/2026/relationships/script`, Quelle der Hauptteil |
| Reihenfolge | aus den Namen, nie aus dem Paket (Entscheidung des Anwenders, 2026-11-29, nach der [Visio-Gegenprobe](#visio-gegenprobe-welle-2)): zuerst das Programm, das Skript `main.jfs` (Groß- und Kleinschreibung in ASCII egal, wie das Paket Teilnamen vergleicht), wenn es eines gibt; dann alle übrigen nach ihrem Namen in Kleinbuchstaben (`str::to_lowercase`, Unicodes Kleinschreibung), Zeichen für Zeichen nach Codepunkt verglichen; Namen, die in Kleinbuchstaben gleich sind („Ä.jfs“, „ä.jfs“), nach dem Namen selbst, ebenso. Ohne `main.jfs` ist das erste dieser Reihenfolge das Programm; die übrigen folgen ihm (wie `jfscript-ide` einen Satz lädt) |
| Grenzen | höchstens 256 Skripte, je 1 MiB, Dateinamen 1–128 Zeichen ohne `/`, `\`, Steuerzeichen, Leerraum an den Enden, nicht `.`/`..`; zwei Namen, die sich nur in der Groß- und Kleinschreibung (ASCII) unterscheiden, sind ein Teil |

- **Lesen:** `script_store::read(&doc)` gibt die Skripte in ihrer Reihenfolge (oben, `script_store::order`); ein
  Teil dieses Typs, das kein Skript ist (kein UTF-8, zu groß, Name außerhalb von `/jflib/scripts/`), fehlt mit
  einem `Problem` und bleibt unverändert in der Datei; von zwei Namen, die nur die ASCII-Schreibung trennt, und
  nach dem 256. zählt die Reihenfolge, nicht das Paket. So sind dieselben Skripte immer dieselbe Liste: der Satz
  für die IDE, die Wahl im Editor und der Hash, nach dem `jfscript-ide` einer Zeichnung vertraut (Namen und
  Texte in Reihenfolge), bleiben gleich, welches Programm das Paket auch schrieb.
- **Schreiben:** `script_store::write(&mut tx, &scripts)` macht die Skripte der Zeichnung zu diesen, in einer
  Transaktion (ein Rückgängig-Schritt; die Lage der Teile ist Teil der Rückgängig-Schritte, darum nie an
  Transaktionen vorbei), in ihrer Reihenfolge, gleich in welcher sie übergeben werden. Sind es schon diese,
  ändert sich nichts.
- **Unverändert durchgereicht:** JFDiagrammer schaut die Teile nicht an, solange niemand die Skripte ändert;
  Öffnen und Speichern behält sie Byte für Byte, auch mit Relationship-ID (diagramiotest `appparts/rewrite`,
  `appparts/round`). Neben einem VBA-Projekt bleiben beide in `.vsdm`; als `.vsdx` verlangt das VBA-Projekt wie
  bisher die Rückfrage (JD16), die Skripte gehen mit.
- **Allgemein in JFLib:** `diagram_io::app_parts` kennt keine Skripte: Name, Inhaltstyp und Beziehungstyp
  bestimmt die App; ein Beziehungstyp außerhalb der Namensräume von Microsoft, OOXML und OPC ist der einer App,
  ein Teil dieses Typs, das keine Beziehung nennt, bekommt beim Schreiben eine vom Hauptteil. Namen unter
  `/visio/` sind dem Modell vorbehalten.
- **Visio:** siehe [Visio-Gegenprobe](#visio-gegenprobe-welle-2).

## Objektmodell

Namen englisch (G9.3), Beschreibungen deutsch über den Katalog `locales/ui.tsv` (fünf Sprachen; `script_api::api()`
neu bauen, wenn die Sprache wechselt). Shapes, Seiten, das Dokument, Master-Shapes und Schablonen sind
Host-Objekte mit Identität; eine Zelle ist ein Werttyp (`==` vergleicht Besitzer und Namen).

| Name | Art | Was |
|---|---|---|
| `doc` | Wert | die offene Zeichnung (`document`) |
| `stencils()` | Funktion | die geöffneten Schablonen des Shapes-Bereichs |
| `stencil(name)` | Funktion | die geöffnete Schablone dieses Namens (angezeigt oder in einer der fünf Sprachen) oder nil |
| **document** | | |
| `name`, `path` | nur lesbar | Name ohne Ordner und Endung; die Datei oder nil |
| `pages` | nur lesbar | alle Seiten in ihrer Reihenfolge |
| `active_page` | lesen, setzen | die Seite der Zeichenfläche (setzen: `page_changed`, die Markierung wird leer) |
| `selection` | lesen, setzen | die markierten Shapes der aktiven Seite (ein Shape, eine Liste oder nil) |
| `masters` | nur lesbar | die Master-Shapes der Zeichnung |
| `page(name)`, `cell(name)` | Methoden | eine Seite nach Namen; eine Zelle des Formelblatts des Dokuments |
| Ereignisse | | `selection_changed`, `cell_changed`, `shape_added`, `shape_deleted`, `page_changed`, `saved` |
| **page** | | |
| `id`, `name_u`, `background`, `shapes` | nur lesbar | ID in der Datei, universeller Name, Hintergrundseite, Shapes der obersten Ebene (das unterste zuerst) |
| `name` | lesen, setzen | der angezeigte Name |
| `cell(name)` | Methode | eine Zelle des Formelblatts der Seite |
| `shape(id: int)`, `shape(name: str)` | Methode, zwei Formen | ein Shape nach ID oder Namen, auch in Gruppen |
| `add_rect(x, y, width, height)`, `add_ellipse(..)` | Methoden | neue Grundformen wie die Werkzeuge; x, y die Mitte |
| `add_text(x, y, text, width = 40)` | Methode | ein Textfeld, seine Höhe folgt dem Text |
| `add_line(x1, y1, x2, y2)` | Methode | eine Linie (1-D) |
| `drop(master: master, x, y)`, `drop(name: str, x, y)` | Methode, zwei Formen | ein Shape aus einem Master-Shape (nach Namen: erst die Zeichnung, dann die Schablonen) |
| Ereignisse | | `cell_changed`, `shape_added`, `shape_deleted` |
| **shape** | | |
| `id`, `name_u`, `page`, `parent`, `shapes`, `master`, `one_d` | nur lesbar | |
| `name`, `text` | lesen, setzen | `text` ohne Felder; setzen ersetzt den Text samt Formatierung |
| `x`, `y`, `width`, `height`, `angle` | lesen, setzen | Drehpunkt auf der Seite, Größe, Drehwinkel (Einheiten unten) |
| `begin_shape`, `end_shape`, `connectors` | nur lesbar | woran die Enden eines 1-D-Shapes kleben; die 1-D-Shapes an diesem Shape |
| `cell(name)` | Methode | eine Zelle: `PinX`, `FillForegnd`, `Geometry1.X2`, `Connections.X1`, `User.Name`, `Prop.Name` … |
| `delete()` | Methode | wie Löschen in der App: Mitglieder und Beschriftungen gehen mit, Verbinder daran bleiben stehen |
| `connect(to, master?)` | Methode | wie Shapes verbinden: ein dynamischer Verbinder, an beide geklebt (oder ein 1-D-Master-Shape) |
| `glue(end, to, point?)` | Methode | `"begin"`/`"end"` an ein Shape kleben, mit `point` an dessen Verbindungspunkt (ab 1); `to = nil` löst |
| Ereignisse | | `cell_changed` |
| **cell** (Werttyp) | | |
| `name` | nur lesbar | wie im Formelblatt |
| `formula` | lesen, setzen | die Formel (nil bei einer Konstanten); setzen prüft die Syntax |
| `value` | lesen, setzen | Zahl in der Einheit der Zelle, Text, oder nil; setzen schreibt eine Konstante (Text als `"…"`, `true`/`false` als `TRUE`/`FALSE`) |
| `unit`, `internal`, `origin`, `error` | nur lesbar | Einheitscode (`"MM"`, `"DEG"`, `""`), Wert in internen Einheiten, Herkunft (`local`, `master`, `style`, `default`, `deleted`), Fehler (`"#REF!"`) |
| `set(value, unit)` | Methode | ein Wert in einer Einheit (`"mm"`, `"cm"`, `"in"`, `"pt"`, `"deg"`, `"rad"` …) |
| `inherit()` | Methode | die eigene Formel weg; die Zelle erbt wieder |
| **master** | | `name` (in der Sprache der Oberfläche), `name_u`, `stencil` (nil: Master-Shape der Zeichnung) |
| **stencil** | | `name`, `masters`, `master(name)` (in einer der fünf Sprachen oder universell) |

Benannte Argumente und Formen kommen aus der Beschreibung: `p.add_rect(width: 30, height: 20, x: 50, y: 40)`,
`p.shape(name: "Kasten")`, `p.drop(name: "Rechteck", x: 10, y: 10)`, `s.connect(to: t)`, `c.set(value: 4, unit:
"cm")`. Der Editor warnt vor Mitgliedern, die ein Typ nicht hat, und vor einer falschen Zahl von Argumenten
(`Api::check_calls`).

### Einheiten

- `x`, `y`, `width`, `height`: **Millimeter**, unabhängig von der Region der Zeichnung; `angle`: **Grad** gegen den
  Uhrzeigersinn. `x`, `y` sind der Drehpunkt auf der Seite (y nach oben vom linken unteren Rand, wie im
  Formelblatt), auch für Shapes in Gruppen. Mit Zeichnungsmaßstab sind es Zeichnungseinheiten (die Werte des
  Formelblatts), nicht Papier. Bei einem 1-D-Shape ist `width` `EndX − BeginX` (kann negativ sein).
- `cell(..).value`: in der Einheit, die die Zelle zeigt (`unit`). `DL`/`DP` stehen für die Einheit von
  `DrawingScale`/`PageScale` der Seite (metrisch meist mm), `DA` für Grad, `DT` für Punkt. Eine Zelle ohne Einheit
  zeigt Längen der Transformation, der 1-D-Enden, des Textblocks und `X`/`Y` von Geometrie-, Verbindungs- und
  Steuerpunktzeilen in der Zeichnungseinheit, `Angle` in Grad, alles andere als Zahl. `internal` ist der
  gespeicherte Wert (Zoll, Bogenmaß, Tage).
- Schreiben behält die Einheit der Zelle (ein Winkel ohne Einheit bekommt Grad, wie bei den Gesten);
  `set(value, unit)` schreibt in der genannten Einheit.

### Schreiben

- Jede Zelle geht durch die Formel-Engine wie die eigenen Bearbeitungen der App: `Engine::user_set` (GUARD lehnt
  ab, SETATREF leitet um), danach die Neuberechnung. Fehlende `User.`- und `Prop.`-Zeilen werden angelegt; eine
  einzelne Zelle muss eine Zelle von Visio sein oder auf dem Weg nach oben existieren (ein Tippfehler macht
  keine eigene Zelle).
- `x`/`y` verschieben wie die Geste (`ops::move_shapes`, freie Enden von 1-D-Shapes, Verbinder folgen),
  `width`/`height` schreiben die Zelle (der Drehpunkt bleibt, Formeln wie `Width*0.5` folgen), `angle` dreht um den
  Drehpunkt (`ops::rotate_shapes`). Die Schutzzellen lehnen ab, was die Gesten nicht täten: `LockMoveX/Y`,
  `LockWidth/Height`, `LockRotate`, `LockTextEdit`, `LockDelete`.
- Ein abgelehntes Schreiben ändert nichts und wirft einen fangbaren Fehler mit dem Namen der Eigenschaft
  („shape.x: das Shape ist gesperrt (LockMoveX)“, „cell.value: die Formel ist mit GUARD geschützt“); was der Lauf
  davor tat, bleibt.
- Ablegen, Verbinden und Löschen tun, was die Gesten tun, ohne deren Komfort: kein Einsortieren in Container,
  kein Teilen von Verbindern, keine Ebenen der aktiven Seite, kein „Design auf neue Shapes anwenden aus“, kein
  automatisches Vergrößern der Seite.

### Rückgängig

**Ein Schritt je Skriptaufruf.** Jede Bearbeitung eines Aufrufs ist eine Transaktion von `diagram_core` für sich
(abgelehnt: nichts geändert); `ScriptModel::begin(label, key)` gibt dem Aufruf einen Merge-Schlüssel, die
Änderungen werden zu einem `Change` verschmolzen, `take_change()` gibt ihn der App, die ihn als einen Schritt in
ihre Rückgängig-Liste legt (`edit_doc::Step`, Beschriftung „Skript …“). Die Ereignis-Handler, die die Änderungen
eines Aufrufs auslösen, gehören in denselben Schritt. Ein Aufruf, der mit einem Fehler endet, behält seine
Änderungen davor als einen Schritt. Nach Rückgängig und Wiederholen braucht die Engine `refresh` wie bei jeder
Geste; `ScriptModel::fixup` räumt Markierung und aktive Seite auf.

### Ereignisse

Die Ereignisse aus RX-10, mit `obj.on(name, f)`. Sie werden **nach** dem Aufruf ausgelöst, der sie verursacht hat,
nie darin (ein Handler, der eine Zelle ändert, ruft sich so nicht selbst auf), in der Reihenfolge, in der sie
geschahen; jeder Handler ist ein eigener Aufruf mit eigenem Brennstoff. Ereignisse, die Handler auslösen, folgen
in höchstens 8 Runden, weitere gehen mit einer Meldung verloren. Nur Ereignisse, auf die ein Skript hört, werden
überhaupt erzeugt (`ScriptModel::wants`).

| Ereignis | ausgelöst an | Handler bekommt | wann |
|---|---|---|---|
| `selection_changed` | document | die Seite | die Markierung ändert sich (Skript: `doc.selection`; die App: Klick, Rahmen, Löschen, Seitenwechsel) |
| `cell_changed` | shape, seine Seite, document; page, document; document | Besitzer (Shape, Seite oder Dokument) und Zellname | ein Skript schreibt eine Zelle oder eine Eigenschaft (`x` → `PinX`, `text` → `TheText` …); jede Geste und jeder Befehl der App, Rückgängig und Wiederholen (die Zellen, deren Formel oder Konstante sich änderte, mit dem Namen wie in Formeln: `PinX`, `Geometry1.X2`, `User.Kosten`, `Prop.Team.Label`; Text als `TheText`). Neu berechnete abhängige Zellen lösen nichts aus |
| `shape_added` | Seite, document | das Shape | `add_*`, `drop`, `connect` (der Verbinder); die App: Ablegen, Zeichnen, Einfügen, Duplizieren, Rückgängig eines Löschens (eine Gruppe als ein Shape) |
| `shape_deleted` | Seite, document | ID, Name, Seite | `delete()` (je gelöschtem Shape, Mitglieder eingeschlossen); die App: Löschen, Ausschneiden, Rückgängig eines Hinzufügens |
| `page_changed` | document | neue und vorige Seite (oder nil) | die Zeichenfläche zeigt eine andere Seite (`doc.active_page`, das Seitenregister) |
| `saved` | document | die Datei | nach dem Speichern |

Das Protokoll von RX-10 (Ereignisüberwachung) kann `script_host::describe(&emit)` je Ereignis als Zeile nehmen.

## Die IDE in der App

`jfscript-ide` (aus JFScripts Repository, wie `jfscript` per Git, beide im Lock auf demselben Commit) in
JFDiagrammer, [`src/script_ui.rs`](src/script_ui.rs) und [`src/script_events.rs`](src/script_events.rs). Eine
IDE je App: die eigenen Skripte des Anwenders und die Skripte der offenen Zeichnung.

### Bedienung

- **Wo:** Entwicklertools › Skripte (das Register erscheint mit Datei › Optionen › Erweitert › „Im
  Entwicklermodus ausführen“, UI-31) und, für alle, Ansicht › Aufgabenbereiche › Skripte sowie **Alt+F11**
  (Offices Taste für den Code-Editor; Visios VBA-Editor entfällt, KB-17). Der Aufgabenbereich „Skripte“ liegt
  unter der Zeichenfläche: oben die Wahl des Skripts im Editor und Neues Skript, Skript umbenennen, Skript
  löschen, Skript speichern; darunter die Symbolleiste; der Editor über der Konsole; rechts die Bereiche der
  IDE: Debugger, Objektkatalog und das Fenster „Skripte“ (Liste, Einschalter, Vertrauen, Funktionen auf
  Schaltflächen und Tastenkürzel).
- **Eigene Skripte:** der Ordner `scripts` im Datenordner der App (`--scripts DIR`; ein Testlauf hält ihn im
  Speicher). Sein `main.jfs` steht beim Start im Editor (`--user-script DATEI` für Tests); „Skript speichern“
  schreibt es dorthin. Sie laufen mit „Ausführen“ (Symbolleiste, Entwicklertools, F5 im Editor) im Rahmen der
  Rechte der App (PERMISSIONS, G5.1).
- **Skripte der Zeichnung:** eine neue Zeichnung hat keine. **Hinzufügen:** „Neues Skript“ (im Bereich oder
  Entwicklertools › Skripte) legt `skript1.jfs` (`skript2.jfs` …) in der aktiven Zeichnung an und zeigt es
  im Editor; „Skript umbenennen“ und „Skript löschen“ wirken auf das Skript im Editor. Jedes ist ein
  Rückgängig-Schritt der Zeichnung; die Zeichnung ist dann geändert, Speichern schreibt die Skripte in ihr
  Paket (`.vsdx`, `.vsdm`). Was der Editor ändert, geht als „Skript bearbeiten“ in die Zeichnung: eine Sekunde
  nach der letzten Änderung, wenn der Editor die Tastatur abgibt, und vor jedem Befehl (Speichern, Schließen,
  Rückgängig …); Tippen am Stück ist ein Schritt. Rückgängig und Wiederholen geben dem Editor den Text der
  Zeichnung zurück. Das Skript im Editor wählt das Feld „Skript:“ („Eigene Skripte: main.jfs“ oder
  „Zeichnung1: skript1.jfs“).
- **Ausführen eines Skripts der Zeichnung** (Symbolleiste des Bereichs, F5 in seinem Editor,
  Entwicklertools › Ausführen, wenn es im Editor steht): der Satz der Zeichnung neu aus ihren Skripten, wie sie
  jetzt sind, und eingeschaltet (der Anwender hat es verlangt, wie „Einmal ausführen“) – im engsten Rahmen:
  nur die Zeichnung, alles andere fragt (G5.2). Ein Skript der Zeichnung läuft nie im Rahmen der eigenen
  Skripte: es hat einen Editor für sich. Die Konsole rechnet im Satz des Skripts im Editor (der Zeichnung, wenn
  er eingeschaltet ist). „Stopp“ hält alles an, was läuft oder wartet.
- **Vertrauensleiste** über der Zeichenfläche, wenn eine Zeichnung mit Skripten aufgeht: die Skripte sind aus,
  bis „Einmal ausführen“ oder „Diesem Dokument vertrauen“ (der Hash der Skripte in `ide-trust.txt` im
  Einstellungsordner, `--ide-config DIR`; ein Testlauf im Speicher). Ein geändertes Skript ist ein anderer
  Hash: beim nächsten Öffnen fragt die Leiste wieder, auch nach eigenen Änderungen.
- **Sprache:** die Texte der App (fünf Sprachen), die von `jfscript-ide` und die Beschreibung des
  Objektmodells (neu gebaut, wenn die Sprache wechselt) folgen der Sprache der Oberfläche.

### Befehle, IDs, Tasten

| Befehl | Nr. | Taste | Ort |
|---|---|---|---|
| Skripte (Bereich ein/aus) | 0x1D00 | Alt+F11 (alle fünf Sprachen) | Entwicklertools › Skripte, Ansicht › Aufgabenbereiche |
| Ausführen | 0x1D01 | F5 nur im Bereich | Entwicklertools |
| Stopp | 0x1D02 | Umschalt+F5 nur im Bereich, während etwas läuft | Entwicklertools |
| Konsole (Bereich, Tastatur in die Eingabezeile) | 0x1D03 | – | Entwicklertools |
| Debugger, Objektkatalog (Bereich, Tastatur auf die Reiter der Bereiche) | 0x1D04, 0x1D05 | – | Entwicklertools |
| Neues Skript | 0x1D06 | – | Entwicklertools, Bereich |
| Skript umbenennen, Skript löschen, Skript speichern | 0x1D07 – 0x1D09 | – | Bereich |

- **IDs:** die IDE `0x7B10_0000` + `ide::IDS` (Editor `+0`, Konsole `+0x20`, Symbolleiste `+0x30`, Reiter der
  Bereiche `+0x50`, Bereiche ab `+0x100`, die Vertrauensleiste `+0x380`), der Bereich selbst `0x7B11_0000` …
  (`+1` Wahl des Skripts, `+0x100` Editor eines Skripts der Zeichnung, `+0x200` Umbenennen), der Timer des
  Runners `0x7C53_0001`, Aufgabenbereich `P_SCRIPTS = 20`, Merge-Schlüssel `0x5300_0000 | n` (Läufe) und
  `0x5310_0000 | n` (Skript bearbeiten).
- **Tasten:** die Tasten des Debuggers (F5 Ausführen/Fortsetzen, F9, Strg+Umschalt+F9, F10, F11, Umschalt+F11,
  Strg+F9, Umschalt+F5) gelten nur, solange der Bereich die Tastatur hat; außerhalb bleiben F5 (KB-14
  Präsentationsmodus), F11 (Textdialog), Umschalt+F11 (Neue Seite), Umschalt+F5 (Seite einrichten) die der App.
  Im Fenster „Skripte“ gebundene Kürzel (Strg+Umschalt+1 … 9) gelten überall, außer wo die App das Kürzel selbst
  hat (Strg+Umschalt+1 ist das Verbindungspunkt-Tool): dort nur im Bereich.

### Ereignisse in der App

- **App → Skripte:** jede Geste und jeder Befehl geht durch `edit_doc::edit`; dort sagt
  `Change::effects` (diagram_core), welche Zellen geschrieben, welche Shapes hinzugefügt und gelöscht wurden
  und wessen Text sich änderte; daraus werden `cell_changed`, `shape_added`, `shape_deleted`. Rückgängig und
  Wiederholen melden die Wirkung ihres Schritts ebenso und räumen Markierung und Seite auf (`fixup`). Die
  Markierung der Zeichenfläche und das Seitenregister melden `selection_changed` und `page_changed`, Speichern
  `saved`. Nur was ein Skript hört, wird überhaupt erzeugt (`ScriptModel::wants`, nach jedem Bild und Takt aus
  allen VMs). Die Handler eines gelöschten Shapes gehen in allen Sätzen (`vm.remove_listeners`). Öffnet eine
  andere Zeichnung, behalten die eigenen Skripte ihre Handler am Dokument (`doc.on(..)`), nicht die an Seiten und
  Shapes der vorigen: ein Objekt der neuen mit denselben IDs weckte sie sonst.
- **Skripte → App:** nach jedem Takt übernimmt die Zeichenfläche `model.active` (die Seite) und
  `model.selection` (die Markierung).
- **Rückgängig:** ein Lauf – vom ersten Takt mit Arbeit, bis der Runner keine mehr hat, mit den Handlern, die
  er auslöst – ist ein Schritt („Skript“, über mehrere Takte verschmolzen). Ein Timer, der später feuert, ist
  ein neuer Lauf. Handler, die auf eine Geste der App reagieren, sind ein Schritt nach dem der Geste.
- **Runden:** der Runner von `jfscript-ide` reiht Handler als eigene Aufrufe ein und kennt keine Tiefe. Die App
  zählt: Ereignisse einer Geste, eines Hauptprogramms, einer Konsolenzeile, eines Timers sind Runde 1; was ein
  Takt auslöst, in dem nur die Handler liefen, die die App eingereiht hat (nichts anderes in der Schlange, kein
  Timer fällig), ist eine Runde mehr. Runde 9 geht nicht weiter: „3 Ereignisse verworfen: Ereignis-Handler
  lösen einander mehr als 8 Runden lang aus“ in der Konsole (wie script_check.rs mit 8). Ein Timer, der eine
  Zelle immer wieder ändert, ist keine Kette; eine Handler-Schleife neben einem Timer desselben Satzes wird so
  nicht erkannt, läuft aber nur einen Handler je Takt (das Brennstoffbudget des Bildes), und Stopp beendet sie.
- **Während einer Geste** (eine Vorschau beim Ziehen) warten die Takte, bis sie fertig ist.

## Prüfungen

- `tests/script_model.uis` → `JFDiagrammer --check-scripts` (31 Prüfungen, unter 1 s): Beschreibung (validate,
  Katalog, Warnungen), Speicherung (Namen, Rundlauf Byte für Byte, unverändert, Probleme), Lesen, Zellen
  (Formel, Wert, Einheit, neue Zeilen, GUARD, unbekannte Zelle, Syntax), Shapes (anlegen, verschieben, Größe,
  Drehen, Text, suchen, löschen), Rückgängig (ein Schritt, Wiederholen, Fehler mitten im Lauf), Verbinden und
  Kleben (dynamisch, an einen Verbindungspunkt, lösen, Fehler), Ablegen (Objekt, Name, benannte Argumente, Master
  nur einmal, `inherit`), Markierung, alle Ereignisse (auch aus der App, Tiefe 8 in einem Schritt), Sperren, G6
  mit 1000 Shapes.
- `diagramiotest --check --only appparts` (22 Prüfungen): `diagram_io::app_parts` mit den Namen dieser Datei.
- (Welle 2) in `--check-scripts` mit einer echten `ide::Ide`, getaktet wie vom Timer der App
  ([`src/script_check2.rs`](src/script_check2.rs), 13 Prüfungen): ein Lauf ist ein Schritt, auch über mehrere
  Takte verteilt; ein Handler von `selection_changed` auf die Markierung der App; die Runden (eine
  Handler-Schleife stoppt nach 8 Runden mit Meldung, ein Timer ist keine Kette); die Handler eines gelöschten
  Shapes in allen Sätzen weg; nach einer anderen Zeichnung die Handler der eigenen Skripte an deren Seiten und
  Shapes weg (die des Dokuments bleiben); Gesten als Ereignisse und Rückgängig als Ereignisse; die Zellnamen;
  die Reihenfolge (`order/package`: ein Paket mit den Skripten in umgekehrter Folge liest sich gleich, gleicher
  Hash; `order/program`: `main.jfs` vor einem Namen, der davor sortiert, ohne es das erste nach Namen, gleiche
  Namen in Kleinbuchstaben; `order/write`: JFDiagrammer schreibt in dieser Folge).
  `diagram_core`: `change_effects` (Unit-Test).
- (Welle 2) Fensterskripte: [`scripts_pane.uis`](tests/scripts_pane.uis) (Register, Befehle, Bereich, F5 nur im
  Bereich, Konsole, Alt+F11, Ansicht › Aufgabenbereiche), [`scripts_run_undo.uis`](tests/scripts_run_undo.uis)
  (ein Lauf fügt zwei Shapes hinzu und verschiebt eines: ein Rückgängig-Schritt),
  [`scripts_selection.uis`](tests/scripts_selection.uis) (ein Handler von `selection_changed` auf einen Klick;
  die Markierung eines Skripts auf der Zeichenfläche), [`scripts_trust.uis`](tests/scripts_trust.uis) (die
  Leiste beim Öffnen, geschlossen: aus; Ausführen; vertraut: ohne Leiste),
  [`scripts_saved.uis`](tests/scripts_saved.uis) (Neues Skript, Löschen und Rückgängig, Umbenennen, Text,
  gespeichert, neu geöffnet und ausgeführt), [`scripts_rounds.uis`](tests/scripts_rounds.uis) (die Grenze der
  Runden), [`scripts_lang.uis`](tests/scripts_lang.uis) (Deutsch, Englisch, Französisch zur Laufzeit),
  [`scripts_visio_order.uis`](tests/scripts_visio_order.uis) (die von Visio gespeicherte Zeichnung
  `tests/s6-skripte-visio.vsdx`: ohne Leiste vertraut wie das Original, `main.jfs` ist ihr Programm und steht in
  der Wahl zuerst).

## Tempo (G6)

Ziel aus G6: ein Skript geht über 10 000 Shapes und setzt bei jedem eine Eigenschaft, unter 0,5 s auf der
Iris-Xe-Klasse. Gemessen mit `JFDiagrammer --bench-scripts 10000` (Release-Build, Ryzen 5 3600, Windows, andere
Sitzungen bauten nebenher): eine Seite mit 10 000 Rechtecken, je Art ein Lauf über alle Shapes (`for s in ss {
.. }`), die Zeit des ganzen Aufrufs.

| Art | 10 000 Shapes | je Shape | davon VM | Host | darin Formel-Engine |
|---|---:|---:|---:|---:|---:|
| leere Schleife (nur VM) | 0,4 ms | 0,04 µs | 0,4 ms | – | – |
| `s.id` lesen | 4,0 ms | 0,40 µs | 1,7 ms | 2,3 ms | – |
| `s.x` lesen | 8,0 ms | 0,80 µs | 2,0 ms | 6,0 ms | – |
| `s.cell("LineWeight").value = 0.5` | 40 ms | 4,0 µs | 3,2 ms | 37 ms | 15 ms |
| `s.cell("User.N").value = 1` (neue Zeile) | 43 ms | 4,3 µs | 3,1 ms | 40 ms | 11 ms |
| `s.x += 1` | 56 ms | 5,6 µs | 3,5 ms | 52 ms | (in ops) |
| `s.width = 8` | 60 ms | 6,0 µs | 2,3 ms | 57 ms | 29 ms |
| `s.cell("FillForegnd").formula = "RGB(255,0,0)"` | 372 ms | 37 µs | 5,1 ms | 367 ms | 336 ms |
| `s.text = "x"` | ≈ 1,9 s (1000 gemessen: 187 ms) | 187 µs | 0,8 ms | 186 ms | (in ops::set_text) |

Weitere Zahlen desselben Laufs: die erste Bearbeitung einer Zeichnung lässt die Engine die ganze Zeichnung
rechnen und ihren Abhängigkeitsgraphen bauen (6,1 s bei 10 000 Shapes, einmal je Zeichnung; ohne die Korrektur
unten 13,1 s); ein Handler von `selection_changed` 19 µs; Rückgängig eines Laufs über 100 Shapes 87 ms.

- **Wohin die Zeit geht:** die VM trägt fast nichts (0,05 bis 0,3 µs je Shape und Zugriff). Ein Aufruf des Hosts
  kostet ohne Bearbeitung 0,2 bis 0,5 µs. Fast alles Übrige sind die Bearbeitung (Transaktion, `ops`, Verbinder
  folgen) und die Formel-Engine (`user_set`, Neuberechnung): eine Zelle mit wenigen Abhängigen 4 bis 6 µs, eine
  Füllfarbe (das Design rechnet Folgezellen) 37 µs, ein Text 187 µs (`ops::set_text` rechnet das ganze Blatt
  des Shapes neu).
- **Gegen das Ziel:** Werte, Formeln einfacher Zellen, Verschieben und Größen schaffen 10 000 Shapes in 40 bis
  60 ms, ein Zehntel des Ziels; eine Füllfarbe mit 372 ms drei Viertel; Text verfehlt es mit rund 1,9 s fast um
  das Vierfache. Die Iris-Xe-Klasse (Tiger Lake, i5-1135G7/i7-1165G7) liegt einkernig etwa gleichauf bis 20 %
  vor dem Ryzen 5 3600, im Akkubetrieb und warm deutlich darunter: grob dieselben Zeiten bis doppelt so lang.
  Text und die erste Bearbeitung großer Zeichnungen sind Sache der Formel-Engine (`diagram_core`), nicht von
  JFScript (S5) oder des Hosts.
- **Behoben auf dem Weg:** die Engine hielt die Leser einer Zelle in einer sortierten Liste; Zellen, die jedes
  Shape liest (die der Formatvorlagen und der Seite), hatten so viele Einträge wie die Zeichnung Zellen, und
  jede Neuberechnung verschob sie. Vorher bei 10 000 Shapes: Füllfarbe 29 ms je Shape, Text 3,3 s je Shape,
  Rückgängig von 100 verschobenen Shapes 286 s. Jetzt eine Menge je Zelle, und unveränderte Lesungen lassen
  den Graphen in Ruhe (eigener Commit, `lib/diagram_core/src/formula/engine.rs`). Das betraf auch die
  Gesten der App: Text, Rückgängig und Wiederholen großer Zeichnungen.

## Visio-Gegenprobe (Welle 2)

`JFDiagrammer --write-script-files DIR` schreibt `s6-skripte.vsdx` (drei Shapes, zwei Skripte: `main.jfs` und
`Werkzeuge für alle.jfs`, UTF-8 mit Umlauten) und `s6-skripte.vsdm` (dasselbe mit einem VBA-Platzhalter, 64 Bytes
wie diagramiotests Muster, neben den Skripten); `visio_check.py --save same` lässt Visio sie öffnen und wieder
speichern (Visio 16.0.14334 auf dem Surface WS33, 2026-11-28; alles in `Documents\JFLib-s6-visio-check`,
`BEFUND.txt`):

- **Visio behält die Skripte.** Es öffnet und speichert beide Dateien ohne Rückfrage (keine ALERT-Zeile) und
  behält jedes Skript Byte für Byte, mit Inhaltstyp und Beziehung vom Hauptteil; in der `.vsdm` bleibt das
  VBA-Projekt daneben ebenso (gespeichert als `.vsdm`; dafür speichert `visio_check --save same` eine Datei mit
  Makros jetzt wieder mit Makros). JFDiagrammer liest die von Visio gespeicherte Datei mit beiden Skripten.
- **Die Reihenfolge im Paket nicht:** Visio schreibt das ZIP in eigener Reihenfolge („Werkzeuge für alle.jfs“
  vor „main.jfs“) und nummeriert die Beziehungen neu (`.vsdm`: rId5/rId6 statt rId4/rId5). Mit der
  Paketreihenfolge von Welle 1 war danach „Werkzeuge für alle.jfs“ das Programm; seit der Reihenfolge aus den
  Namen (oben, 2026-11-29) spielt das keine Rolle mehr: die von Visio gespeicherte Datei
  (`tests/s6-skripte-visio.vsdx`) hat `main.jfs` als Programm und denselben Hash wie das Original
  (scripts_visio_order.uis).
- **Teilnamen:** der erste Lauf mit den Namen von Welle 1 (`%XX`) scheiterte: Visio öffnete keine der beiden
  Dateien („Ausnahme aufgetreten“). Eingegrenzt mit Varianten: ein Teilname mit `%C3%BC` (ein Umlaut als
  UTF-8 in OPCs Form) oder `%2B %28 %29` macht das ganze Paket für Visio unlesbar; `%20` allein geht; rohes
  UTF-8 und die IRI-Form gelten als „beschädigt“; ein ASCII-Escape ohne `%` geht. Darum schreibt
  `script_store::part_name` seit Welle 2 `_XX` (oben, „Teilname“). `diagram_io::app_parts` erlaubt `%XX`
  weiter (OPC-gültig); eine App, deren Dateien Visio öffnen soll, wählt Namen aus `A–Z a–z 0–9 - . _ ~`.
- Eine Warnung beim Speichern einer Zeichnung mit Skripten für Visio braucht es danach nicht: die Skripte bleiben
  erhalten, ihre Reihenfolge kommt aus den Namen.

## Offene Punkte

- Die Reihenfolge der Skripte lässt sich nicht von Hand ändern: das Programm ist `main.jfs` (Umbenennen macht
  ein anderes zum Programm), die übrigen folgen nach Namen.
- `cell_changed` meldet die Zellen, die geschrieben werden, nicht die von der Engine neu berechneten.
- `page_changed` heißt „die Zeichenfläche zeigt eine andere Seite“; Seiten anlegen, löschen, umbenennen hat noch
  kein Ereignis.
- Kein `FormulaForce` (GUARD überschreiben) und keine Seiten anlegen oder löschen aus Skripten.
- Die Runden zählt die App, nicht der Runner (oben): eine Handler-Schleife neben einem Timer desselben Satzes
  erkennt sie nicht. Genau ginge es nur mit der Ursache eines Aufrufs im Host (`jfscript-ide`).
- „Debugger“ und „Objektkatalog“ können den Reiter der IDE nicht wählen (`jfscript-ide` hat kein
  `Ide::show_panel`): sie öffnen den Bereich und geben den Reitern die Tastatur.
- Weitere eigene Skripte des Ordners lassen sich im Fenster „Skripte“ ausführen und binden, aber nicht in den
  Editor laden; der Editor zeigt `main.jfs`.
- Ein eigenes geändertes Skript einer Zeichnung ist für die Vertrauensleiste ein fremdes: beim nächsten Öffnen
  fragt sie (der Hash zählt).
- Handler, die auf eine Geste reagieren, sind ein eigener Rückgängig-Schritt, nicht Teil der Geste.
