# JFDiagrammer – Skripte (JFScript, Stufe S6)

Automatisierung statt VBA (FEATURES.md UI-21, RX-10, NO-01, Entscheidung F7): JFDiagrammer gibt JFScript ein
Objektmodell seiner Zeichnung und speichert die Skripte einer Zeichnung in ihrer Datei. Die Richtung steht in
JFScripts [docs/RICHTUNG.md](https://github.com/JFLibrary/JFScript/blob/main/docs/RICHTUNG.md) (G3–G9, S4, S6),
die Host-Schnittstelle in dessen docs/HOST.md.

**Stand (2026-11-28): Welle 1 fertig** – das Objektmodell und die Speicherung, ohne Oberfläche, geprüft ohne
Fenster. **Welle 2** bringt `jfscript-ide` in die App: das Fenster „Skripte“, Konsole, Debugger, Objektkatalog
und die Leiste für Skripte in Zeichnungen (G5.2); was sie von Welle 1 nimmt, steht unten unter „Für Welle 2“.

| Datei | Inhalt |
|---|---|
| [`src/script_host.rs`](src/script_host.rs) | `ScriptModel` (was zwischen Aufrufen bleibt) und `ScriptHost` (`script::Host` über `Document` und Formel-Engine) |
| [`src/script_api.rs`](src/script_api.rs) | die Beschreibung `script::Api` für Editor, Prüfungen, benannte Argumente und den Objektkatalog |
| [`src/script_store.rs`](src/script_store.rs) | die Skripte einer Zeichnung als Teile ihres Pakets |
| [`src/script_check.rs`](src/script_check.rs) | `--check-scripts` (die Prüfungen ohne Fenster), `--bench-scripts [N]` (die Messung nach G6) |
| [`lib/diagram_io/src/app_parts.rs`](../../lib/diagram_io/src/app_parts.rs) | allgemein: eigene Teile einer App im VSDX-Paket (JFLib kennt keine Skripte, G8) |

## Speicherung

Die Skripte einer Zeichnung sind Teile ihres Pakets, wie das VBA-Projekt einer `.vsdm` (Entscheidung S6). Jedes
Skript ist ein Teil; der Hauptteil (`/visio/document.xml`) nennt jedes mit einer Beziehung.

| Was | Wert |
|---|---|
| Teilname | `/jflib/scripts/<Dateiname>`; jedes Byte außer `A–Z a–z 0–9 - . _ ~` als `%XX` (OPCs kanonische Form): „Grüße und mehr.jfs“ wird `/jflib/scripts/Gr%C3%BC%C3%9Fe%20und%20mehr.jfs` |
| Inhaltstyp | `text/vnd.jflib.jfscript` (JFScript-Quelltext, UTF-8; ein BOM wird beim Lesen weggelassen) |
| Beziehungstyp | `http://jflib.org/jfscript/2026/relationships/script`, Quelle der Hauptteil |
| Reihenfolge | die des Pakets; das erste Skript ist das Programm, die übrigen folgen (wie `jfscript-ide` einen Satz lädt) |
| Grenzen | höchstens 256 Skripte, je 1 MiB, Dateinamen 1–128 Zeichen ohne `/`, `\`, Steuerzeichen, Leerraum an den Enden, nicht `.`/`..`; zwei Namen, die sich nur in der Groß- und Kleinschreibung (ASCII) unterscheiden, sind ein Teil |

- **Lesen:** `script_store::read(&doc)` gibt die Skripte in der Reihenfolge des Pakets; ein Teil dieses Typs, das
  kein Skript ist (kein UTF-8, zu groß, Name außerhalb von `/jflib/scripts/`), fehlt mit einem `Problem` und bleibt
  unverändert in der Datei.
- **Schreiben:** `script_store::write(&mut tx, &scripts)` macht die Skripte der Zeichnung zu diesen, in einer
  Transaktion (ein Rückgängig-Schritt; die Lage der Teile ist Teil der Rückgängig-Schritte, darum nie an
  Transaktionen vorbei). Sind es schon diese, ändert sich nichts.
- **Unverändert durchgereicht:** JFDiagrammer schaut die Teile nicht an, solange niemand die Skripte ändert;
  Öffnen und Speichern behält sie Byte für Byte, auch mit Relationship-ID (diagramiotest `appparts/rewrite`,
  `appparts/round`). Neben einem VBA-Projekt bleiben beide in `.vsdm`; als `.vsdx` verlangt das VBA-Projekt wie
  bisher die Rückfrage (JD16), die Skripte gehen mit.
- **Allgemein in JFLib:** `diagram_io::app_parts` kennt keine Skripte: Name, Inhaltstyp und Beziehungstyp
  bestimmt die App; ein Beziehungstyp außerhalb der Namensräume von Microsoft, OOXML und OPC ist der einer App,
  ein Teil dieses Typs, das keine Beziehung nennt, bekommt beim Schreiben eine vom Hauptteil. Namen unter
  `/visio/` sind dem Modell vorbehalten.
- **Visio:** ob Visio die Teile beim Speichern behält, prüft Welle 2 mit `visio_check`.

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
| `selection_changed` | document | die Seite | die Markierung ändert sich (Skript: `doc.selection`; App ab Welle 2: Klick, Rahmen, Löschen) |
| `cell_changed` | shape, seine Seite, document; page, document; document | Besitzer (Shape, Seite oder Dokument) und Zellname | ein Skript schreibt eine Zelle oder eine Eigenschaft (`x` → `PinX`, `text` → `TheText` …); die App meldet ihre Bearbeitungen (Welle 2). Neu berechnete abhängige Zellen lösen nichts aus |
| `shape_added` | Seite, document | das Shape | `add_*`, `drop`, `connect` (der Verbinder); die App ab Welle 2: Ablegen, Zeichnen, Einfügen |
| `shape_deleted` | Seite, document | ID, Name, Seite | `delete()` (je gelöschtem Shape, Mitglieder eingeschlossen); die App ab Welle 2: Löschen |
| `page_changed` | document | neue und vorige Seite (oder nil) | die Zeichenfläche zeigt eine andere Seite (`doc.active_page`, ab Welle 2 das Seitenregister) |
| `saved` | document | die Datei | nach dem Speichern (die App ruft `ScriptModel::saved`, ab Welle 2) |

Das Protokoll von RX-10 (Ereignisüberwachung) kann `script_host::describe(&emit)` je Ereignis als Zeile nehmen.

## Für Welle 2

- **Anlegen:** beim Öffnen und bei Neu ein `ScriptModel::new(&doc, name, path)` je Zeichnung (in `Opened`), die
  Skripte mit `script_store::read(&doc)` an `ide.open_document(doc_id, name, scripts)` (aus, bis der Nutzer
  zustimmt). Die globale `doc`: `ide.runner.set_global("doc", Arg::Object("document", 0))`. Die Beschreibung:
  `script_api::api()` (bei Sprachwechsel `Runner::set_api`).
- **Füttern:** in jedem Tick `ScriptHost { doc: &mut o.doc, eng: &mut o.ed.eng, model: &mut model, stencils:
  &[StencilRef ..] }` als Host des Runners (die offenen Schablonen aus `app.stencils`, `key` ihr Schlüssel im
  Panel). Vor jedem Aufruf (oder Tick) `model.begin(label, key)`, danach `model.take_change()` als
  `edit_doc::Step` in `o.ed.history` legen (dazu `ed.changed`, `ed.rebuild`, `ed.rev` wie `edit_doc::edit`).
  Gleicher Schlüssel über mehrere Ticks eines Aufrufs: die Liste verschmilzt die Schritte.
- **Ereignisse weiterreichen:** `model.take_events()` → je `Emit { ty, id, event, args }` `ide.emit(ty, id, event,
  &args)` (`EvArg` entspricht `ide::Arg`); `model.wants` aus `ScriptModel::wanted_by(vm)` aller Sätze ODER-verknüpft.
  Die App meldet ihre eigenen Änderungen: `model.set_selection` (Markierung der Zeichenfläche), `model.set_active`
  (Seitenregister), `model.saved(path)` (nach `edit_doc::save_to`), `model.cell_changed` / `shape_added` /
  `shape_deleted` für Gesten und Befehle, und `model.fixup(&doc)` nach Rückgängig/Wiederholen. Umgekehrt nimmt die
  Zeichenfläche `model.selection` und `model.active` nach einem Lauf (ein Skript markiert, wechselt die Seite).
- **Speichern:** geänderte Skripte mit `script_store::write(&mut tx, &scripts)` in einer Transaktion vor
  `vsdx::write`; unverändert nichts tun.
- **Löschen in anderen VMs:** `delete()` entfernt die Handler eines gelöschten Shapes nur in der VM des Aufrufs;
  die App ruft `vm.remove_listeners` in den anderen Sätzen.

## Prüfungen

- `tests/script_model.uis` → `JFDiagrammer --check-scripts` (31 Prüfungen, unter 1 s): Beschreibung (validate,
  Katalog, Warnungen), Speicherung (Namen, Rundlauf Byte für Byte, unverändert, Probleme), Lesen, Zellen
  (Formel, Wert, Einheit, neue Zeilen, GUARD, unbekannte Zelle, Syntax), Shapes (anlegen, verschieben, Größe,
  Drehen, Text, suchen, löschen), Rückgängig (ein Schritt, Wiederholen, Fehler mitten im Lauf), Verbinden und
  Kleben (dynamisch, an einen Verbindungspunkt, lösen, Fehler), Ablegen (Objekt, Name, benannte Argumente, Master
  nur einmal, `inherit`), Markierung, alle Ereignisse (auch aus der App, Tiefe 8 in einem Schritt), Sperren, G6
  mit 1000 Shapes.
- `diagramiotest --check --only appparts` (22 Prüfungen): `diagram_io::app_parts` mit den Namen dieser Datei.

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

## Offene Punkte

- Ob Visio die Skript-Teile beim Speichern behält (Welle 2, `visio_check`).
- Die Reihenfolge der Skripte ist die des Pakets; schreibt ein anderes Programm die Teile um, kann sich das
  Programm (das erste Skript) ändern.
- `cell_changed` meldet die Zellen, die geschrieben werden, nicht die von der Engine neu berechneten.
- `page_changed` heißt „die Zeichenfläche zeigt eine andere Seite“; Seiten anlegen, löschen, umbenennen hat noch
  kein Ereignis.
- Kein `FormulaForce` (GUARD überschreiben) und keine Seiten anlegen oder löschen aus Skripten.
- Der Runner von `jfscript-ide` kennt keine Tiefe für Ereignisse, die Handler auslösen: ein Handler, der die
  Zelle ändert, auf die er hört, liefe dort Tick für Tick weiter. Welle 2 zählt die Runden selbst (wie
  `script_check.rs` mit 8) oder reicht Ereignisse aus Handler-Aufrufen nur begrenzt weiter.
