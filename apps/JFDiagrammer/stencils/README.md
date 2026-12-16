# Mitgelieferte Schablonen – Quellformat

Die Schablonen von JFDiagrammer entstehen beim Bauen aus den Textdateien in diesem Ordner
(PLAN.md, Entscheidung V2). Das Build-Skript der App (`build_steps.rs`, aufgerufen von `build.rs` und
von den abgeleiteten Builds für Browser und Android) übersetzt jede Schablone mit
`diagram_io::stencil` in zwei `.vssx`-Dateien, eine metrische und eine US-Fassung (MS-07), und
bettet sie in das Programm ein. Eigene und fremde Shapes gehen danach durch denselben Code: die
Seitenleiste liest die eingebetteten Dateien mit `vsdx::read` wie jede andere Schablone.

Alle Geometrie, alle Formeln und alle Grafiken hier sind eigene Arbeit. Aus Visios Schablonen
wird nichts übernommen oder nachgezeichnet. Genormte Symbole dürfen normgerecht aussehen
(FEATURES.md F2).

```
stencils/
  standard/               eine Schablone je Ordner
    stencil.txt           Name in fünf Sprachen, Kategorie, Reihenfolge, Schnell-Shapes
    rectangle.master      ein Master je Datei
    ...
    server.svg            Grafik für gestaltete Shapes (optional)
```

Ausgabe: `jfd_<file>_m.vssx` (metrisch, mm, A4) und `jfd_<file>_u.vssx` (US, Zoll, Letter). Das Präfix
`jfd_` hält unsere Dateinamen von Visios eigenen fern (Visio hat etwa ein `ARROWS_M.VSSX`): eine
Vorlage nennt ihre Schablonen beim Dateinamen, und Visio öffnet eine eigene Schablone gleichen
Namens, wenn es eine hat (`diagram_io::stencil::file_name`, `parse_file_name`). Beim Bauen
der App landen sie in `OUT_DIR`; zum Ansehen in Visio schreibt
`JFDiagrammer --write-stencils ORDNER` sie in einen Ordner (die Startschablone auch
`diagramiotest --write-stencils ORDNER`, dazu eine Testschablone aus SVG-Grafiken).

## Gemeinsame Regeln

- UTF-8, Zeilenenden LF oder CRLF.
- Eine Zeile, deren erstes sichtbares Zeichen `#` ist, ist ein Kommentar.
- **Kopfzeilen** `schlüssel: wert` stehen vor dem ersten Abschnitt. Der Wert wird an beiden
  Enden gekürzt.
- **Endungen** am Schlüssel oder Zellnamen:
  - Sprache: `.de` `.en` `.es` `.it` `.fr`. Namen, QuickInfos, Stichworte und Texte gibt es in
    allen fünf Sprachen. Fehlt eine, bricht das Bauen mit Datei und Zeile ab.
  - Fassung: `.metric` oder `.us`. Die Zeile gilt nur für diese Fassung und ersetzt die Zeile
    ohne Endung. Beispiel: `Width = 40 mm` und `Width.us = 1.5 in`.
  - Beide Endungen dürfen zusammen stehen, in beliebiger Reihenfolge (`Tip.de.us`).
- Fehler nennen immer Datei, Zeile und Grund (`rectangle.master:12: unbekannter Abschnitt
  [Geometrie]`). Zeile 0 meint die Datei als Ganzes.
- Unbekannte Schlüssel, Abschnitte, Zeilenarten und Zellnamen sind Fehler: das Werkzeug prüft
  jeden Zellnamen gegen die Zellen seines Abschnitts (ein Tippfehler wie `Widht` fällt sofort
  auf). Fehlt eine Zelle, die Visio kennt, wird die Liste in `lib/diagram_io/src/stencil.rs`
  ergänzt.

## stencil.txt

| Schlüssel | Pflicht | Bedeutung |
|---|---|---|
| `stencil` | ja | universeller Name der Schablone (NameU-artiger Schlüssel), z. B. `Basic Shapes` |
| `file` | ja | Dateistamm der Ausgabe, z. B. `standard` → `jfd_standard_m.vssx`, `jfd_standard_u.vssx` |
| `name.<sprache>` | ja, alle fünf | Titel in der Seitenleiste und im Menü „Weitere Shapes“ |
| `category` | ja | Kategorie in „Weitere Shapes“: `general`, `flowchart`, `business`, `engineering`, `network`, `maps`, `software`, `schedule`, `extras`, (JD32) `aws` (Untermenü Netzwerk › AWS), (JD35) `electrical` (Untermenü Konstruktion › Elektrotechnik), (JD38) `process` (Untermenü Konstruktion › Verfahrenstechnik), (JD39) `wireframe` und `website` (Untermenüs Software und Datenbank › Drahtmodell, › Webdiagramm), (JD41) `mechanical` (Untermenü Konstruktion › Maschinenbau), (JD42) `sw` (Untermenü Software und Datenbank › Software), (JD44) `services` (Untermenü Pläne und Grundrisse › Haustechnik), (JD45) `building` (Untermenü Pläne und Grundrisse › Gebäude und Sicherheit), (JD46) `furnishing` (Untermenü Pläne und Grundrisse › Einrichtung), (JD47) `outdoor` (Untermenü Pläne und Grundrisse › Außenanlagen), (JD49) `orgstyles` (Untermenü Geschäft › Organigramm), (JD48) `directions` (Untermenü Pläne und Grundrisse › Karte) |
| `masters` | ja | die Master-Dateien (ohne `.master`), durch Komma getrennt, in Anzeigereihenfolge |
| `quick` | nein | Anzahl der ersten Master, die Schnell-Shapes sind (SH-G04, MS-04); Standard 0 |
| `language` | nein | Sprache von `Name`, `Prompt` und `ShapeKeywords` in der Datei; Standard `de` |
| `notice` | nein | (JD32) ein Vermerk, der mit der Datei reist (Namensnennung und Lizenz fremder Symbole): die Dokumenteigenschaft „Kommentare“ (`dc:description`) und `Built::notice`; JFDiagrammer zeigt die Vermerke der eingebauten Schablonen unter Datei › Info; `\n` ist ein Zeilenumbruch |
| `layer` | nein | (JD52, SH-G02) die Ebene(n) aller Master, durch Komma getrennt: NameUniv aus `diagram_io::stencil::LAYERS` (`Flowchart`, `Building Envelope`, `Wall` …; die Namen in fünf Sprachen stehen dort); eine andere ist ein Baufehler. Ein Master kann abweichen (Kopfzeile `layer`). Die Schablonen von JFDiagrammer setzen beides in `layers.txt` (siehe „Ebenen und Kategorien“). Regel: Hat Visio eine Schablone derselben Art, folgen die Ebenen deren Mastern (dieselben NameU; JFDiagrammer führt danach zusammen, Visio nach dem Namen, siehe „Ebenen und Kategorien“); haben Visios Master dort keine, bekommen unsere auch keine |
| `shape_categories` | nein | (JD52, SH-G02) `User.msvShapeCategories` aller Master, die keine eigene haben (Visios Liste, `;` dazwischen, z. B. `Network` oder `Wall`); ein Master mit eigener Zeile in `[User]` oder Kopfzeile `shape_categories` behält seine |

## Master-Dateien (`*.master`)

### Kopf

| Schlüssel | Pflicht | Bedeutung |
|---|---|---|
| `master` | ja, erste Kopfzeile | `NameU` des Masters, sprachneutral, eindeutig in der Schablone (LG-04) |
| `name.<sprache>` | ja, alle fünf | angezeigter Name |
| `prompt.<sprache>` | ja, alle fünf | QuickInfo |
| `keywords.<sprache>` | nein | Suchbegriffe, durch Komma getrennt |
| `text.<sprache>` | nein | Text, den das Shape beim Ablegen trägt; (JD29) `\n` ist ein Zeilenumbruch (Stereotyp über dem Namen: `«interface»\nName`) |
| `style` | nein | Formatvorlage für Linie, Füllung und Text, über ihren NameU; Standard `Normal` |
| `line_style`, `fill_style`, `text_style` | nein | einzeln statt `style` |
| `svg` | nein | Grafikdatei im selben Ordner: ihre Pfade werden zu Geometrie (siehe unten) |
| `hidden` | nein | `true`: verborgener Master (`Hidden="1"`), steht in der `.vssx`, erscheint aber nicht in der Seitenleiste; die App legt ihn per Code ab (z. B. die Listen des funktionsübergreifenden Flussdiagramms). Standard `false` |
| `include` | nein | (JD13) Dateien mit Abschnitten, die viele Master teilen, durch Komma getrennt, relativ zum Schablonenordner (`../net_common/asset.inc`); siehe „Eingebundene Dateien“ |
| `scale` | nein | (JD13) Maßstab der Masterseite `1:N` für maßstäbliche Shapes (Rack `1:20`): `DrawingScale` = N, `DrawingScaleType` 4 (metrisch) bzw. 3 (US); die Linienbreiten aus dem SVG gelten auf dem Papier. Standard ohne Maßstab |
| `line_end` | nein | (JD29) `true`: ein eigenes Linienende (`PatternFlags 1026` wie Visios: Linienende, ungestreckt), das `BeginArrow`/`EndArrow` mit `USE("NameU")` nennen; meist zusammen mit `hidden: true` (siehe „Software und Datenbank“) |
| `size` | nein | (JD13) `Breite x Höhe` (`482.6 mm x 88.9 mm`, mit `.us`-Fassung): nötig, wenn `Width` oder `Height` eine Formel ist (Höhe aus Höheneinheiten); daraus entstehen Pin und Masterseite |
| `layer` | nein | (JD52) die Ebene(n) dieses Masters statt der Schablone (`layer: Door`), `-` für keine |
| `shape_categories` | nein | (JD52) seine Kategorien statt der Vorgabe der Schablone, `-` für keine; zusammen mit einer eigenen `msvShapeCategories`-Zeile in `[User]` ein Baufehler |

### Abschnitte

Ein Abschnitt beginnt mit `[Name]`. Die Namen sind die ShapeSheet-Abschnitte wie in der Datei
(`N`-Attribut in VSDX), nur die Steuerpunkte heißen wie im ShapeSheet-Fenster und in Formeln
`[Controls]` (in VSDX `N="Control"`; `[Control]` geht auch). Jeder Abschnitt außer
`[Geometry]` darf nur einmal vorkommen.

| Abschnitt | Inhalt |
|---|---|
| `[Shape]` | Einzelzellen des Shapes: `Width`, `Height`, `LocPinX`, `Rounding`, `LineWeight`, `TxtWidth` … |
| `[Geometry]` | ein Geometrieabschnitt; jedes weitere `[Geometry]` beginnt den nächsten (IX 0, 1, …) |
| `[Connection]` | Verbindungspunkte |
| `[Controls]` | Steuerpunkte (gelbe Rauten), in VSDX `Control` |
| `[User]` | benutzerdefinierte Zellen |
| `[Property]` | Shape-Daten |
| `[Character]`, `[Paragraph]`, `[Actions]`, `[Hyperlink]`, `[Scratch]` | wie in VSDX |

**Einzelzellen** (in `[Shape]`, und am Kopf eines Zeilenabschnitts für dessen eigene Zellen wie
`NoFill`): `Zelle = Formel`.

**Zeilen:** Eine Zeile beginnt in Spalte 1 mit ihrem Kopf, die Zellen folgen durch `;` getrennt.
Eine Folgezeile, die mit Leerraum beginnt, setzt die Zeile fort. Der Kopf ist

- in `[Geometry]` die Zeilenart: `MoveTo`, `LineTo`, `ArcTo`, `EllipticalArcTo`, `Ellipse`,
  `NURBSTo`, `PolylineTo`, `RelMoveTo`, `RelLineTo`, `RelCubBezTo`, `RelQuadBezTo`,
  `RelEllipticalArcTo`, `InfiniteLine`, `SplineStart`, `SplineKnot`;
- in Abschnitten mit Index (`[Connection]`, `[Character]`, `[Paragraph]`) das Wort `Row`;
- in Abschnitten mit Namen (`[Controls]`, `[User]`, `[Property]`, `[Actions]`, `[Hyperlink]`) der
  Zeilenname mit Doppelpunkt, z. B. `Row_1:` oder `Owner:`.

```
[Controls]
Row_1:  X = 5 mm; Y = Height
        X.us = 0.2 in
        XDyn = Controls.Row_1; YDyn = Controls.Row_1.Y
        XCon = 2; YCon = 1; CanGlue = FALSE
        Tip.de = "Eckenradius ändern"
        Tip.en = "Change the corner radius"
        ...
```

`Tip` ist der Name aus Visios ShapeSheet-Fenster; in die Datei kommt die Zelle als `Prompt` (so steht
sie in Visios Dateien, und dort lesen Visio und JFDiagrammer die QuickInfo des Steuerpunkts, JD21).

### Formeln

- Formeln sind Visios universelle Schreibweise (wie im `F`-Attribut), z. B. `Width*0.5`,
  `MIN(Controls.Row_1, Width*0.5, Height*0.5)`, `Geometry1.X1`.
- **Konstanten** werden als Wert ohne Formel geschrieben, wie Visio es tut:
  - eine Zahl mit oder ohne Einheit (`40 mm`, `1.5 in`, `0.75 pt`, `30 deg`, `0`, `50%`); die
    Datei speichert Längen in Zoll und die geschriebene Einheit in `U` (`V="1.5748" U="MM"`)
  - `TRUE`/`FALSE`
  - eine Zeichenkette in Anführungszeichen (`"Text"`, `""` für ein Anführungszeichen)
  - eine Farbe `#RRGGBB`
- Alles andere wird als Formel geschrieben. Ihr Wert wird beim Bauen mit der Formel-Engine
  (`diagram_core::formula`) berechnet und mitgespeichert, damit Visio und der Betrachter ohne
  Neuberechnung richtig zeichnen.
- Eine Formel mit unbekannter Funktion oder ein Bezug ins Leere ist ein Baufehler. Ins Leere
  zeigt ein Bezug auf eine Zelle, die das Shape (mit seinen Formatvorlagen) nicht hat, außer den
  Einzelzellen mit Visios Vorgabewert (`Angle`, `FlipX` …), auf ein `Sheet.N` oder einen
  Abschnitt, den es nicht gibt; ebenso eine Formel, die einen Fehlerwert ergibt (`#REF!`,
  `#DIV/0!` …), und ein Zirkelbezug.
- Zellen mit Sprachendung (`Tip.de`, `Label.fr`, `Prompt.it`) sind Texte: Die Datei bekommt die
  Sprache aus `language`, die übrigen stehen in den `JFD_Tr…`-Zellen (unten). Die
  Anführungszeichen dürfen fehlen. In `[Geometry]` gibt es keine Sprachendungen.

### Vorgaben, die das Werkzeug ergänzt

Fehlt die Zelle im Master, setzt das Werkzeug:

- `PinX`, `PinY`: halbe Breite und Höhe (Konstanten, der Master liegt auf seiner Masterseite)
- `LocPinX = Width*0.5`, `LocPinY = Height*0.5`
- Masterseite: `PageWidth`, `PageHeight` = Shape-Größe, Maßstab 1:1 in mm bzw. Zoll

`Width` und `Height` sind Pflicht. Meist sind es Längen (Konstanten wie `40 mm`); eine Formel ist
erlaubt, außer zusammen mit `svg:` (JD13, z. B. die Felder mit Auto-Höhe:
`GUARD(MAX(10 mm, TEXTHEIGHT(TheText,Width)))` mit `LockHeight`). Pin und Masterseite entstehen
aus dem berechneten Wert. Mit `svg:` geht eine Formel nur zusammen mit `size:` im Kopf, das dann
Pin und Masterseite bestimmt (JD13, die Rack-Einschübe: Höhe aus den Höheneinheiten). Ausnahme
sind 1D-Master (Abschnitt „1D-Shapes“).

### Gruppen aus Teilen (`[Part NAME]`, JD26)

Ein Master mit Teilen wird eine Gruppe: jedes `[Part NAME]` beginnt ein Untershape. Danach folgen
seine eigenen Kopfzeilen und seine Abschnitte bis zum nächsten `[Part …]` oder zum Dateiende;
alles vor dem ersten `[Part]` gehört zum Master-Shape (der Gruppe). Die Teile liegen in der
Reihenfolge der Datei übereinander (ein späteres oben).

| Kopfzeile eines Teils | Bedeutung |
|---|---|
| `text.<sprache>` | sein Text, alle fünf oder keiner |
| `svg` | (JD32) eine Grafik für das Teil (das AWS-Gruppensymbol oben links im Rahmen): ein Format auf dem Teil, mehrere als Untershapes so groß wie das Teil (`GUARD(Sheet.N!Width)`), das Teil dann eine Gruppe mit `SelectMode 0` |
| `style`, `line_style`, `fill_style`, `text_style` | seine Formatvorlagen (Standard `Normal`) |

- **Bezüge:** In allen Formeln des Masters zählt `Sheet.N!` logisch: `Sheet.1!` ist das
  Master-Shape (die Gruppe), `Sheet.2!` der erste Teil, `Sheet.3!` der zweite usw. Das Werkzeug
  schreibt die echten IDs (Zeichenketten in Anführungszeichen bleiben); ein `Sheet.N!` ohne Shape ist
  ein Baufehler.
- **Größe und Lage:** Fehlt `PinX`, `PinY`, `Width`, `Height`, `LocPinX` oder `LocPinY`, bekommt
  das Teil die Größe der Gruppe (`GUARD(Sheet.1!Width)` …). Eigene Transformationen schreiben die
  Master ebenso mit `GUARD(...)`: Visio skaliert ein Untershape beim Vergrößern der Gruppe sonst
  selbst, statt die Formel rechnen zu lassen.
- **Texte:** Der Text des Teils steht in der Bausprache in der Datei, alle fünf in `User.JFD_Text`
  seines Blatts im Master. Beim Ablegen (`instance::localize_parts`, von `instance::place`
  gerufen) und in neuen Zeichnungen aus Vorlagen (`template::to_drawing`) bekommt ein Teil den Text
  der aktuellen Sprache, solange es einen der fünf (oder keinen) zeigt. Instanzen erben
  `JFD_Text` vom Master, sie schreiben ihn nicht.
- **Nicht erlaubt:** Zellen mit Sprachendung in Teilen (übersetzte Zellen wie `Tip` oder Shape-Daten
  gehören ans Master-Shape) und Teile zusammen mit `svg:` im Kopf des Masters (`svg:` im Kopf eines Teils geht, JD32). (JD33) Teile an 1D-Mastern gehen: sie liegen im
  gedrehten Kasten des 1D-Shapes (x von 0 bis zur Länge), wie bei Visios eigenen Zeitachsen.
- Klicken wählt erst die Gruppe, ein zweiter Klick das Teil (Visios `SelectMode` 1, nicht gesetzt).

### Eingebundene Dateien (`include:`, JD13)

Eine eingebundene Datei (Endung `.inc`, in einem Ordner ohne `stencil.txt`, z. B.
`stencils/net_common/`) hat nur Abschnitte, keine Kopfzeilen. Ihre Abschnitte werden in die des
Masters gemischt:

- Einen Abschnitt, den der Master nicht hat, bekommt er; `[Geometry]`-Abschnitte kommen immer
  hinzu, nach den eigenen.
- In einem Abschnitt, den der Master auch hat, stehen die eingebundenen Zellen und Zeilen vorn;
  die des Masters gewinnen: Eine Zelle gleichen Namens (mit gleicher Sprach- und Fassungsendung)
  fällt weg, eine benannte Zeile gleichen Namens bekommt nur die eingebundenen Zellen, die der
  Master nicht selbst setzt (`RackUnits: Value = 2` übernimmt Bezeichnung und Typ aus der Datei).
- Fehler nennen die eingebundene Datei und ihre Zeile; ihr Text gehört zur `UniqueID`.

### Textfelder (`[Field]`, JD15)

Ein Text kann Felder enthalten, die einen berechneten Wert zeigen (TX-06), etwa die Länge einer
Bemaßung. Im Text (`text.<sprache>`) steht dafür die Marke `{fld N}`; sie zeigt Zeile N (ab 0) des
Abschnitts `[Field]` (in VSDX `N="Field"`, Visios Textfelder). Jede andere `{`-Folge bleibt Text. Eine
Marke ohne ihre Zeile ist ein Baufehler. (JD28) Die Marken zählen in der Reihenfolge des Texts 0, 1, 2 …:
Visio 16 zählt sie und liest ihre Nummer nicht (`{fld 1}` allein zeigt dort Zeile 0). Auch das prüft das
Werkzeug; die Zeilen stehen deshalb in der Reihenfolge des Texts. Die Zeilen beginnen wie bei `[Connection]` mit `Row`:

```
text.de: {fld 0}
...
[Field]
Row  Value = ABS(Width); Unit = mm; Format = "0 u"; Type = 2
     Unit.us = in
     Format.us = "0.## u"
```

- `Value`: die Formel, deren Wert das Feld zeigt; `Format`: das Formatbild (Visios FORMAT, siehe
  `diagram_core::field`); `Type`: 0 Text, 2 Zahl, 5 Datum oder Uhrzeit, 6 Dauer, 7 Währung.
- `Unit` ist ein Schlüssel des Werkzeugs, keine Visio-Zelle: die Einheit, in der das Feld den Wert
  zeigt (`U` von `Value`; `mm`, `cm`, `m`, `in`, `ft`, `pt`, `deg` …). Ohne `Unit` zeigt eine Länge
  in Zoll. (JD22, JD28) `Unit = date`: ein Datum (`U="DATE"`), mit `Format = "ddddd"` (kurz) oder `"{<200>}"` im
  allgemeinen Datumsformat der Sprache (Visios Code; bei einem leeren Format zeigt Visio 16 gar kein Datum).
- (JD28) `NOW()` und die Daten des Dokuments (`DOCCREATION()`, `DOCLASTSAVE()` …) rechnet das
  Werkzeug auf einer festen Uhr (`stencil::BUILD_CLOCK`, 1. Januar 2026), damit gleiche Quellen
  gleiche Bytes ergeben; die Instanz zeigt nach dem Ablegen die Uhr der App.
- (JD28) **Weitere Zeilen von `[Character]`** vervollständigt das Werkzeug: Visio 16 liest eine fehlende Zelle
  ab der zweiten Zeile als 0 (`FontScale` 0 schiebt die Buchstaben übereinander), nicht aus der Formatvorlage.
  `Font`, `Color` und `Size` folgen der ersten Zeile (`Char.…`), die übrigen bekommen ihren Standardwert.
- (JD28) **Formatmarke `{cp N}`**: ab hier gilt Zeile N von `[Character]` (Visios `<cp IX='N'/>`; ein Text mit
  Marken beginnt in der Datei immer mit `<cp IX='0'/>`, sonst verrutschen in Visio 16 die Läufe),
  etwa ein fetter Name über einem schlichten Titel (`{fld 0}\n{cp 1}{fld 1}`). Eine Marke ohne ihre
  Zeile ist ein Baufehler.
- Beim Ablegen bekommt die Instanz den Text mit seinen Feldern; die Feldzeilen erbt sie vom Master,
  der Wert folgt jeder Änderung (`diagram_core::field::marked`, `instance::place`).
- Im Einsatz: die Bemaßungen der Rack-Schablone (`rack_equipment/dim_*.master`) und die
  Auto-Bemaßung der Beschriftungen (`callouts/auto_dimension.master`, zeigt ihre eigene Länge).
  (JD21) Ansicht › Add-Ons › Maßlinien legt genau diese drei Master ab (horizontal, vertikal,
  ausgerichtet) und setzt ihre Enden an Shapes (`diagram_core::tools::dimension`); ihre NameU und
  der Steuerpunkt `Controls.Line` sind dafür fest.

## 1D-Shapes (Verbinder, Linienpfeile)

Ein Master ist ein 1D-Shape, wenn `[Shape]` die Enden `BeginX`, `BeginY`, `EndX` und `EndY`
setzt (eine davon genügt für die Erkennung, dann sind alle vier Pflicht). Das ist Visios eigene
Speicherform: Es gibt kein eigenes Kennzeichen, ein Shape mit `BeginX` ist eindimensional; die
App (`diagram_core::glue::is_one_d`) liest es genauso.

- `BeginX` … `EndY` sind Längen ab 0 (Konstanten wie `40 mm`, keine Formeln): die Enden auf der
  Masterseite. Die Masterseite ist `BeginX+EndX` breit und `BeginY+EndY` hoch, die Enden haben
  also zum Rand so viel Abstand wie zum anderen Rand; eine waagrechte Linie braucht deshalb
  `BeginY = EndY = 2.5 mm` o. ä. statt 0. Fallen die Enden zusammen oder wäre die Seite leer, ist
  das ein Baufehler.
- `Height` ist Pflicht: die Dicke (Länge ab 0, eine Linie hat `0 mm`) oder eine Formel.
- Fehlt die Zelle, setzt das Werkzeug Visios 1D-Formeln, so dass der Kasten den Enden folgt:

  | Zelle | Formel |
  |---|---|
  | `PinX`, `PinY` | `GUARD((BeginX+EndX)/2)`, `GUARD((BeginY+EndY)/2)` |
  | `Width` | `GUARD(SQRT((EndX-BeginX)^2+(EndY-BeginY)^2))` (die Länge) |
  | `Angle` | `GUARD(ATAN2(EndY-BeginY,EndX-BeginX))` (der Kasten liegt auf der Linie) |
  | `LocPinX`, `LocPinY` | `GUARD(Width*0.5)`, `GUARD(Height*0.5)` |

  Die Geometrie zeichnet dann im gedrehten Kasten: x von 0 (Anfang) bis `Width` (Ende), die
  Linie selbst auf `Height*0.5`.
- **Aufrechter Kasten** (wie der dynamische Verbinder der App, für Verläufe von Seite zu Seite):
  der Master schreibt `Width = GUARD(EndX-BeginX)`, `Height = GUARD(EndY-BeginY)`,
  `Angle = GUARD(0DA)`; beide Maße dürfen negativ sein, lokal (0, 0) ist der Anfang und
  (`Width`, `Height`) das Ende. Geometrie in Anteilen des Kastens (`RelMoveTo`, `RelLineTo`,
  `RelCubBezTo`) bleibt so bei jeder Lage richtig.
- **Kleben:** Die Enden kleben an Verbindungspunkte (statisch, `PAR(PNT(…))`, schreibt die App
  beim Kleben selbst). `GlueType = 2` erlaubt auch das Kleben an das ganze Shape (das Ende sucht
  sich den Rand). Trigger (`BegTrigger`, `EndTrigger`) braucht der Master nicht.
- **Kein `ObjType = 2`** für Shapes mit eigener Geometrie: Das Kennzeichen „verlegbar“ macht ein
  1D-Shape zum dynamischen Verbinder; die App verlegt ihn dann selbst und ersetzt seine
  Geometrie. Formatvorlage: Linienverbinder `Connector` (Linie, Pfeilspitze und Text mit
  Hintergrund aus dem Design), gefüllte flächige Pfeile `Normal`. Ein Verbinder nur aus Umrissen
  (ohne Füllung) nimmt ebenfalls `Connector`, mit `BeginArrow = 0` und `EndArrow = 0`: mit
  `Normal` verschwände er in Designs ohne Shape-Linien (Kontrast).
- **Pfeilspitze aus dem Design: `QuickStyleType = 3`.** Visio gibt einem Shape ohne `ObjType 2`
  die Pfeilspitzen des Designs (`THEMEVAL()` in `BeginArrow`/`EndArrow`, auch
  `THEMEVAL("ConnectorEnd",13)`) nur mit `QuickStyleType 3`; mit 0 sind sie dort 0 (1D-Shapes
  zeichnet es dann aus der Verbinder-Liste ohne Spitzen, 2D-Shapes aus der Shape-Liste).
  JFDiagrammer erkennt die Verbinder-Liste auch am Namen `Connector`. Jeder Master, dessen
  Spitze aus dem Design kommt, setzt deshalb `QuickStyleType = 3` (Visio-Gegenprobe, alle
  1D-Master von Blöcke und Verbinder einzeln abgelegt).
- Text eines Linienverbinders: ein fester Textblock (z. B. `TxtWidth = 30 mm`) mitten auf dem
  Verlauf; der Hintergrund aus `Connector` erscheint nur hinter vorhandenem Text.

Die App legt einen 1D-Master heute wie ein 2D-Shape ab (`instance::place` setzt `PinX`/`PinY`
als Konstanten, die Enden bleiben auf den Werten der Masterseite); siehe Prüfung
`diagramiotest --check --only stencils/shapes/drop`.

## Stilregeln (SH-G01, vom Nutzer mit dem JD13-Probeblatt abgenommen)

Verbindlich für alle mitgelieferten Master; das Probeblatt (`diagramiotest
--write-stencil-previews DIR`, `probeblatt.png`) zeigt sie, `<ordner>-alle.png` zeigt je
Schablone alle Master.

- **Formatvorlage:** 2D-Master ohne `style:` (also `Normal`), Linien- und Umrissverbinder
  `style: Connector`. Keine Farben, Linienstärken oder Schriftfarben im Master, damit die
  Designs (JD11) wirken. Ausnahmen nur begründet im Kopfkommentar (Tipp: `LineWeight 3 pt`,
  `LineCap 1`; 3D-Feld: `Rounding 0`; Hohler Verbinder: `BeginArrow`/`EndArrow 0`).
- **Form:** ein Umriss je Fläche, eckig mit geraden Kanten. Bögen nur, wo Name oder Norm sie
  verlangen (`ArcTo`, `EllipticalArcTo`; Ellipsenbögen durch den 45°-Punkt). Mehrere Flächen
  nur nebeneinander (Visio füllt nach der Gerade-Ungerade-Regel); Innenkanten als eigener
  Abschnitt mit `NoFill TRUE`. Keine Rundung im Master, `Rounding` kommt aus dem Design.
- **Genormte Symbole** (ISO 5807 …) sehen normgerecht aus; Flussdiagramm-Shapes 36 × 24 mm (3:2).
- **Maße:** 5-mm-Raster (40 × 20, 40 × 30, 40 × 25, 30 × 30 mm), US-Fassung in runden Zoll
  (1.5 × 0.75, 1.5 × 1.125, 1.25 × 1.25, 1.5 × 1). Pfeile: Spitze etwa 0,4 × Länge, Schaft halb
  so dick wie die Spitze, Bogen außen 1,5 × Schaft. 1D-Flächenpfeile: Dicke 10 mm, Spitze 8 mm.
- **Steuerpunkte:** ein gelber Punkt je Formparameter auf der Ecke, die er bewegt; unnötige
  Richtung gesperrt (`XCon`/`YCon` 1); anteilig (0) für Formen, die mitskalieren, Abstand vom
  Rand (2 oder 4) für Maße, die beim Strecken bleiben (Tiefe, Spitze eines 1D-Pfeils,
  Zylinderenden). Werte in `User`-Zellen mit `MIN`/`MAX` begrenzt; `Tip` in fünf Sprachen.
- **Verbindungspunkte:** Mitte jeder Seite in der Reihenfolge unten, rechts, oben, links,
  `DirX`/`DirY` nach innen. Pfeile: Schaftende und Spitze(n); Raute: an den Ecken; Dokument:
  unten auf der Welle. 1D-Shapes haben keine, dort kleben die Enden.
- **Text:** Textblock auf der Hauptfläche (Kasten, Vorderseite, über der Welle, Bandmitte),
  `TxtLocPin` die halbe Größe; Linienverbinder: Block 30 × 8 mm mittig auf dem Verlauf.
- **Sprachen:** Name, ein Prompt-Satz (was es ist, dazu einer zu den Steuerpunkten) und 5–8
  Stichworte je Sprache; NameU ist der naheliegende englische Begriff.
- **Kategorien für Regeln:** Flussdiagramm-Shapes tragen `User.msvShapeCategories`
  (`"Flowchart"`, die Entscheidung `"Flowchart;Decision"`, Start/Ende `"Flowchart;Terminator"`).
- **Hindernisse (`ObjType`, JD21v):** Dynamische Verbinder weichen nur platzierbaren Shapes aus
  (`ObjType` mit Bit 1, wie Visio 16). Ein Master bekommt `ObjType = 1`, wo Visios Gegenstück
  platzierbar ist (Gegenprobe visio-obst-2): die Flussdiagramm-Shapes, die gestellmontierten Server,
  Wolke, Ring-Netzwerk und Ethernet. Die übrigen 2D-Master bleiben ohne `ObjType` (0, Visio
  entscheidet: platzierbar erst, wenn ein Verbinder an ihnen klebt). Visios Gegenstücke sind dort
  0, 4 oder Gruppen mit 8 ohne platzierbare Teile (Standard-Shapes, Blöcke, Netzwerk- und
  Server-Symbole, Marketing, Venn, Pyramide, Matrix, Datengrafiken 4), also keine Hindernisse.

Ergänzt mit dem JD26-Probeblatt (vom Nutzer abgenommen, 2026-11-23):

- **Mehrere Farben in einem Shape** (Mengen, Felder, Ebenen, Phasen): Teile mit
  `QuickStyleFillColor` und `QuickStyleLineColor` 100 bis 106, den sieben Variantenfarben des
  Designs; schattierte 3D-Flächen über Formeln auf die Designfarbe (`THEMEGUARD(SHADE(THEMEVAL("FillColor"),25))`).
  Feste Farben bleiben verboten. Durchsicht (`FillForegndTrans`) nur begründet (Venn).
- **Designs ohne Shape-Linien** (Kontrast): Was nur Linien zeichnet, verschwindet dort. Trennungen
  zwischen Flächen sind deshalb Fugen (1 mm) statt Innenlinien, kleine Innenformen (Augen, Mund)
  Löcher. Reine Linien-Shapes (Achsen, Gräten) nehmen `style: Connector` mit
  `QuickStyleType = 3` (ausdrücklich: 0 nimmt die Verbinder-Listen des Designs nur bei 1D-Shapes,
  gleich welche Formatvorlage, in Visio und in JFDiagrammer) und `BeginArrow`/`EndArrow 0`,
  wenn das Shape eigene Spitzen zeichnet. Linien und Flächen in einem Shape: `line_style:
  Connector`, `fill_style`/`text_style: Normal`, `QuickStyleType = 3`, `QuickStyleFillMatrix` und
  `QuickStyleFontMatrix` 100; oder eine Gruppe mit einem Linien- und einem Flächen-Teil.
- **Schnellformatzellen ausdrücklich** (Visio-Gegenprobe JD26): Visio nimmt `QuickStyleType` und
  alle `QuickStyle…Matrix`-Zellen aus der *Füll*-Formatvorlage, JFDiagrammer die Linienmatrix aus
  der Linien- und die Schriftmatrix aus der Text-Formatvorlage. Wer die Formatvorlagen mischt
  oder `style: Connector` mit `QuickStyleType = 3` nimmt, setzt `QuickStyleLineMatrix` selbst:
  reine Linien `2` (Linie 2 der Verbinder-Liste, 1 pt in der Variantenfarbe), Linien mit
  Flächen wie Normal `100`, und dazu `QuickStyleLineColor = 100` (Variantenfarbe 1): Die
  Formatvorlage `Connector` zeichnet in Variantenfarbe 7 (`QuickStyleLineColor 106`), damit
  Visio die NetLab-Verbinder schiefergrau zeigt. Linie 1 der Verbinder-Liste von NetLab ist
  `dk2`; in den Listen eines Themes kennt Visio aber nur dk1, lt1, die Akzente, feste Farben und
  den Platzhalter, jeden anderen Namen (dk2, lt2, tx1, bg1 …) zeichnet es in der
  Schnellformatfarbe des Shapes, JFDiagrammer ebenso (`formula/theme.rs`). Variantenfarbe 7 ist in
  NetLab-Variante 1–3 dieses Schiefergrau (Variante 4: Grau). Linie 2 und Schrift 2 der
  Shape-Liste (`dk2`) zeigen deshalb die Schnellformatfarbe; kein Master nimmt sie.
- **Beschriftungen in `Text Only`** sagen ihre Ausrichtung und ihre Ränder selbst
  (`VerticalAlign`, vier Ränder, `[Paragraph] HorzAlign`): Die Formatvorlage setzt den Text wie in
  Visio links oben ohne Ränder.
  Die Pfeilspitze des Designs (`EndArrow` aus Connector) steht am Ende des *letzten* Pfads:
  eine Linie mit Kasten zeichnet den Kasten zuerst (Kategorie-Gräten).
- **Textblock ganz oder gar nicht:** Visio liest eine fehlende Zelle eines Textblocks, von dem
  das Shape eine Zelle hat, als 0 (Breite 0, am linken Rand); das Bauwerkzeug ergänzt deshalb
  die übrigen der sechs Zellen (`TxtPinX` … `TxtLocPinY`) mit dem Shape-Kasten, auch wenn nur
  `TxtAngle` gesetzt ist (JD52: der Text des Unterzugs stand in Visio Buchstabe unter Buchstabe).
  Prüfen: `diagramiotest --check --only stencils/rules`.
- **Anzahl aus Shape-Daten** (Ebenen, Stufen, Phasen, Segmente): `Prop.<Name>` (Typ 2) mit Label
  und Prompt in fünf Sprachen, `User.N` begrenzt; Teile oder Abschnitte über N mit `NoShow` und
  `HideText`, deckungsgleich mit dem letzten sichtbaren und darunter. Wo Ziehen Elemente
  vermehrt, schreibt ein Steuerpunkt per `SETATREF(Prop.<Name>, SETATREFEVAL(…))` die Zahl und die
  Größe ist Zahl x Elementgröße (`SETATREF` der Größe schickt das Strecken in die Elementgröße);
  gezeichnet wird nach der tatsächlichen Größe (Width/N).

## SVG-Grafik (`svg:`)

Für gestaltete Shapes im JFNetworker-Stil. Die SVG-Datei braucht eine `viewBox`; sie wird auf
den Shape-Kasten abgebildet (x nach rechts, y nach oben gedreht).

- Elemente: `path`, `rect` (auch mit `rx`/`ry`), `circle`, `ellipse`, `line`, `polyline`,
  `polygon`, `g`; `transform` (`translate`, `scale`, `matrix`, `rotate`, `skewX`, `skewY`) an
  jedem davon. `title`, `desc`, `metadata` und Elemente fremder Namensräume (Editordaten)
  werden übergangen, alles andere (`text`, `image`, `use`, Verläufe …) ist ein Fehler mit Zeile.
  (JD32) `defs` und `clipPath`: Ein `clip-path="url(#id)"`, das nichts abschneidet (Export aus einem
  Zeichenprogramm: ein Rechteck um alles Gezeichnete, 0,1 % Spielraum für Rundung), wird angenommen und
  übergangen; ein Clip, der etwas abschneiden würde, ein Clip aus anderen Formen und ein Verweis ins Leere
  sind Fehler. Was sonst in `defs` steht, wird übergangen (wer es nutzt, ist ohnehin ein Fehler).
- Pfadbefehle: `M L H V C S Q T A Z` groß und klein. Strecken werden `LineTo`, Kurven werden
  exakte kubische `NURBSTo`-Zeilen (quadratische angehoben, Bögen in Stücke bis 90° zerlegt).
  Eine `NURBSTo`-Zeile ist ein Bézier-Stück: Grad 3, Knoten 0 0 0 0 1 1 1 1, alle Gewichte 1
  (`A = 0`, `B = 1`, `C = 0`, `D = 1`, `E = NURBS(1,3,0,0,x1,y1,0,1,x2,y2,0,1)` mit den
  Kontrollpunkten als Anteil von Breite und Höhe, `U="NURBS"`).
- Jeder gefüllte Teilpfad wird ein eigener Geometrieabschnitt; aufeinanderfolgende ungefüllte
  Teilpfade gleichen Formats teilen sich einen, jeder mit seinem `MoveTo` (JD13). (JD27) Visio
  füllt die Figuren eines Abschnitts als eine einzige Figur und verbindet ein späteres `MoveTo`
  mit einer Linie (die Tasten eines Taschenrechners wurden ein Zickzack); Linien zeichnet es
  getrennt. Alle Koordinaten sind Formeln relativ zur Größe (`Width*0.25`, `Height*0.8`), das
  Shape skaliert also mit. Visio füllt alle Abschnitte eines Shapes zusammen nach der
  Gerade-Ungerade-Regel; Teilpfade, die sich mit gleicher Richtung überlagern (SVG `nonzero`),
  werden dort also ausgespart. Das gilt auch für eigene Master: eine gefüllte Fläche, ein
  `MoveTo`, ein Abschnitt. Zwei Figuren (eine Fläche mit einem Loch) gehen in einem Abschnitt, ab drei
  Figuren nur aus Linien füllt Visio die Fläche zwischen den Anfangspunkten verkehrt herum (JD52: weißes
  Dreieck in den Spülen; `stencils/rules/figures` prüft es).
- `fill="none"` → `NoFill`, `stroke="none"` → `NoLine`. Ein gefüllter und umrandeter Teilpfad
  ohne `Z` wird zwei Abschnitte: ein geschlossener mit `NoLine` (die Füllung, die SVG
  stillschweigend schließt) und der offene mit `NoFill`.
- Attribute: `fill`, `stroke`, `stroke-width`, `fill-opacity`, `stroke-opacity`, `opacity`,
  `stroke-linecap`, `display`, auch in `style="…"`, von `g` geerbt. (JD34) `defs` wird übergangen (wer es
  nutzt, `use` oder ein Verlauf, ist ohnehin ein Fehler), `a` gilt als Gruppe. Farben: `#rgb`, `#rrggbb`,
  `rgb()`, ein paar Namen (`black`, `white`, `red` …).
- Haben alle Elemente dieselbe Füllung, Linie und Linienbreite, trägt das Master-Shape selbst
  die Geometrie und diese Formate (außer den Zellen, die `[Shape]` selbst setzt). Sonst wird es
  eine Gruppe mit einem Untershape je Folge gleich formatierter Elemente, in der Reihenfolge der
  Datei (JD13: wie JFNetworkers `vsym.py`; ein Format, das später wiederkommt, wird ein eigenes
  Untershape über allem dazwischen). Jedes Untershape ist so groß wie die Gruppe
  (`Width = Sheet.N!Width` …) und zeichnet seine Pfade. (JD27) Die Untershapes nehmen die
  Formatvorlage `Normal`, gleich was der Kopf des Masters sagt: eine Linien-Formatvorlage
  `Connector` (für den Text unter dem Symbol) gäbe ihren offenen Pfaden Pfeilspitzen.
- Farben werden als `#RRGGBB` übernommen (`FillForegnd`, `FillBkgnd`, `LineColor`, Deckkraft
  als `…Trans`), die Linienbreite im Verhältnis viewBox zu Shape-Größe (`LineWeight` in pt).
- (JD37) **Farben der Grafik aus Formeln (`[SvgColors]`):** ein Abschnitt nur des Bauwerkzeugs (kein
  ShapeSheet-Abschnitt), Zeilen `Row  Color = #RRGGBB; Value = <Formel oder Farbe>`. Wo die Grafik in dieser Farbe
  füllt oder zeichnet, bekommt das Teil-Shape statt der Farbe den Wert (`FillForegnd`/`FillBkgnd` bzw.
  `LineColor`); `Sheet.1!` darin ist das Master-Shape (die Gruppe), wie bei Gruppen aus Teilen. Geht auch in
  eingebundenen Dateien (`icon3d_common/tones.inc`). Ohne `svg:` und eine Farbe doppelt sind Baufehler.
- (JD32) Sperren gegen Designs (`LockThemeColors`, `LockThemeEffects` … `LockVariation`) und den
  Schatten-Schalter `ShdwPattern`, die das Master-Shape oder ein Teil setzt, bekommen auch die
  Untershapes seiner Grafik: Ein Design von Visio gab den AWS-Symbolen sonst über die Formatvorlage
  einen Schatten (die Sperre allein hielt ihn nicht ab; Visio-Gegenprobe mit `Page.SetTheme`).

## Strukturen: Container, Listen, Beschriftungen (JD10)

Die Schablonen `containers`, `cff` und `callouts` liefern Shapes, die andere aufnehmen oder auf
sie zeigen. Die App (`diagram_core::structure`) liest nur diese Zellen; ihre Namen sind Visios
Namen (Kompatibilität), Werte, Formeln und Aussehen sind eigene Arbeit. Längen metrisch mit
`.us`-Fassung in Zoll.

| Zelle | Inhalt |
|---|---|
| `User.msvStructureType` | `"Container"`, `"List"` oder `"Callout"` |
| `User.msvShapeCategories` | Kategorien, `;`-getrennt ohne Leerzeichen (`"Swimlane;DoNotContain"`) |
| `User.msvSDContainerMargin` | Abstand der Mitglieder zum Inneren (Länge) |
| `User.msvSDContainerResize` | 0 keine Größenänderung, 1 nach Bedarf erweitern, 2 immer anpassen |
| `User.msvSDContainerLocked`, `…NoHighlight`, `…NoRibbon` | `FALSE` |
| `User.msvSDContainerStyle`, `…StyleCount`, `msvSDHeadingStyle`, `…HeadingStyleCount` | Stil und Kopfzeilenstil (1-basiert) und ihre Anzahl; der Master schaltet seine Looks selbst per Formel |
| `User.msvSDContainerRequiredCategories`, `…ExcludedCategories` | wer Mitglied werden darf |
| `User.msvSDListDirection` | 0 links→rechts, 1 rechts→links, 2 oben→unten, 3 unten→oben |
| `User.msvSDListSpacing`, `…Alignment`, `…RequiredCategories`, `…ExcludedCategories`, `…ItemMaster` | Abstand Kante zu Kante, Ausrichtung 0/1/2, Elementfilter, NameU des Standard-Elements |
| `User.JFD_ListStretch` | `TRUE`: alle Elemente quer so lang wie die Liste |
| `User.JFD_HeadingEdge` | Kante, an der die Kopfzeile liegt: `"Top"`, `"Bottom"`, `"Left"`, `"Right"`, `"None"` |
| `User.JFD_HeadingSize` | Tiefe der Kopfzeile (Länge, 0: ohne Kopf) |
| `User.JFD_LabelUpright` | Bahnen und Trennlinien: `TRUE` = Text im seitlichen Kopf waagerecht statt um 90° gedreht |
| `Controls.Association` | Beschriftungen: die Spitze des Zeigers, die der Nutzer auf das Ziel zieht |
| `User.msvSDCalloutNoHighlight` | Beschriftungen: `FALSE` |

Regeln für die Master:

- Der Text ist die Überschrift; der Textblock (`TxtPinX/Y`, `TxtWidth/Height`, `TxtAngle`) liegt
  in der Kopfzeile. Kopfband, Kopflinie und Textblock hängen nur von `JFD_HeadingEdge` und
  `JFD_HeadingSize` ab (Hilfszellen `HeadTop` … `HeadRight`): setzt die App `JFD_HeadingSize = 0`,
  verschwindet der Kopf samt Text (`HideText`), die Box bleibt sauber gezeichnet. Beim Master
  `Container` sind beide Formeln aus `msvSDHeadingStyle` (1 Kopfband oben, 2 nur Titel oben,
  3 Kopfband links, 4 ohne Kopf).
- (JD21, ST-02) Der Master `Container` hat 14 Containerstile (`msvSDContainerStyleCount = 14`;
  1–6 unverändert seit JD10, 7–14: Leiste, Doppelrahmen, Schiefer, Reiter, Kopflinie, Klammer,
  Signal, Kopf unten) und je Stil 2–4 Kopfzeilenstile (`msvSDHeadingStyleCount` per Formel aus dem
  Stil; Stil 14 legt den Kopf unten bzw. rechts). Ein Kopfzeilenstil über der Anzahl zeigt keinen
  Kopf. Die App zeigt die Stile als Galerien mit Bildern dieses Masters (`container_styles.rs`)
  und bietet nur so viele Stile an, wie der Master des Containers hat (ältere Zeichnungen: 6).
  Probeblatt: `diagramiotest --write-stencil-previews DIR` › `container-styles.png`.
- Geometrie nur aus `Width`, `Height` und Zellformeln: die App vergrößert die Shapes per Code.
  Teile, die ein Stil nicht zeigt, schaltet `NoShow` im Geometrieabschnitt ab; ein Shape hat
  eine Linie und eine Füllung, verschiedene Looks entstehen über `NoFill`/`NoLine` je Abschnitt.
- Beschriftungen zeichnen den Zeiger per Formel vom Körper zu `Controls.Association`; liegt der
  Punkt im Körper, ist der Zeiger aus (`NoShow` bzw. Keilpunkte auf der Kante).
- Die Listen des funktionsübergreifenden Flussdiagramms und sein Rahmen sind verborgene Master
  (`hidden: true`); die Listen zeichnen nichts (`NoShow`).
- Vorschau aller Master mit allen Stilen: `diagramiotest --write-stencil-previews ORDNER`;
  Prüfungen: `diagramiotest --check --only stencils/structure`.

## Allgemein und Geschäftsgrafiken (JD26)

Acht Schablonen: `decorative` (SH-003), `charting` (SH-004), `venn` (SH-007) in der Kategorie
`general`, `marketing` (SH-030), `matrix` (SH-031), `pyramid` (SH-032), `cycle` (SH-033) und
`cause_effect` (SH-041) in `business`.

- **Gruppen aus Teilen:** SWOT, Matrizen, Venn-Diagramme, Pyramiden und Zyklen mit Text je Feld,
  Menge, Ebene oder Phase (siehe „Gruppen aus Teilen“).
- **Zahlen und Werte aus Shape-Daten:** Ebenen, Stufen, Phasen, Segmente, Ringe; das
  Kreisdiagrammsegment nimmt Beginn, Anteil und Farbe (`Prop.Start`, `Prop.Share`, `Prop.Color`).
  Das Stufendiagramm und die Pyramide mit Ebenen wachsen beim Ziehen am Steuerpunkt.
- **Werte als Text (JD52):** Marktanteil, Marktanalyse und Unterteilter 3D-Balken zeigen ihre Shape-Daten
  als Textfelder in ihren Teilen (`[Field]` am Teil, Format wie in den Shape-Daten): den Anteil in Prozent,
  den Wert über jeder Säule (eigene Teile mit `style: Text Only`, sonst wäre die Schrift im Design Kontrast
  weiß auf weiß) und den Anteil jedes Abschnitts hinter seinem Namen. Das Bauwerkzeug prüft die Feld- und
  Formatmarken eines Teils gegen seine eigenen Zeilen.
- **Fischgräte:** Die Hauptgräte (`Effect`) hat 15 Verbindungspunkte entlang der Gräte. Die
  Kategorien sind 1D-Shapes mit aufrechtem Kasten; ihr Ende klebt an der Hauptgräte, ihre Gräte
  hat selbst Punkte für die Ursachen (begründete Ausnahme von „1D-Shapes haben keine
  Verbindungspunkte“). JFDiagrammer bietet die Verbindungspunkte von 1D-Shapes beim Kleben an
  (`edit_canvas.rs`).
- Gemeinsame Master als Kopie mit gleichem NameU: Teil- und Konzentrische Ebenen aus `blocks` in
  `cycle`, der dynamische Verbinder aus `blocks` in `marketing`, das Venn-Diagramm aus 2 Mengen in
  `marketing`, das Zwiebeldiagramm aus `venn` in `cycle`.
- Prüfen: `diagramiotest --check --only stencils/business`, Ansicht
  `diagramiotest --write-stencil-previews DIR` (`probeblatt-jd26.png`, `<ordner>-alle.png` und
  `<ordner>-alle-kontrast.png`).

## Prozessnotationen (JD27)

Fünf Schablonen: `bpmn` (SH-015, BPMN-Grundelemente) und die drei Arbeitsfluss-Schablonen
`departments`, `workflow_objects`, `workflow_steps` (SH-009, SH-023, SH-025) in der Kategorie
`flowchart`, `epc` (SH-036, EPK-Elemente) in `business`. Die Master von `bpmn` und `epc` schreibt
`make_process.py`, die der Arbeitsfluss-Schablonen `make_workflow.py` (aus Tabellen; nach einer
Änderung dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von Hand ändern).

- **Typwahl im Kontextmenü:** Ereignisart und Auslöser, Aktivitätsart, Aufgabentyp und Schleife,
  Gateway-Typ, Datenart, Flussart, Richtung und die EPK-Verknüpfung sind Shape-Daten (Liste,
  `Prop.<Typ>`, `Format` in fünf Sprachen) und zugleich `[Actions]`-Zeilen: eine Zeile mit dem
  Namen der Liste und darunter je Eintrag eine Zeile mit `FlyoutChild = TRUE` (Visio und
  JFDiagrammer zeigen sie als Untermenü), `Checked` am gewählten Eintrag, `Disabled` an dem, was
  BPMN 2.0 für die Art nicht kennt. Eine Zeile schreibt `SETF(GETREF(Prop.X),"INDEX(k,Prop.X.Format)")`:
  der Typ bleibt beim Sprachwechsel erhalten, `User`-Zellen lesen ihn mit `LOOKUP` zurück, die
  Geometrie folgt über `NoShow`.
- **Body und Ink:** Flussobjekte sind Gruppen aus zwei Teilen, `SelectMode 0` (ein Klick nimmt
  immer das ganze Shape). Body zeichnet Umriss und Füllung aus dem Design (`Normal`), Ink die
  Ringe, dicken Ränder, Striche und Marken in Linienfarbe und -stärke von Body, gefüllt in dieser
  Farbe. In Designs ohne Shape-Linien (Kontrast, `Sheet.2!LinePattern = 0`) nimmt Ink die
  Schriftfarbe von Body (weiß auf der vollen Fläche) und zeichnet dicke Ränder eine Einheit
  weiter innen (`User.Bare`), sonst verschmölzen sie mit der Seite. Gestrichelte Ränder sind
  Geometrie (16 Bogenstücke), damit sie in jedem Design gestrichelt sind.
- **Text unter dem Shape** (Ereignisse, Gateways, Daten, Konnektoren, Arbeitsfluss-Symbole):
  `line_style: Connector` (Farbe und Pfeile der Verbinder) und `QuickStyleType 3`,
  `QuickStyleFontMatrix 100` (Visio): dunkle Schrift auf der Seite auch in Kontrast.
- **Flüsse:** dynamische Verbinder (`ObjType 2`) mit festen Linienenden, weil sie die Norm
  ausmachen, Nummern wie in Visio 16 (gemessen 2026-11-28): Sequenzfluss 13, bedingt 22 (hohle
  Raute), Standard 9 (Schrägstrich); Nachrichtenfluss gestrichelt mit 20 (hohler Kreis) und 14;
  Assoziation gepunktet mit 1.
- **EPK-Farben:** die üblichen Farben der Elementarten als Variantenfarben
  (`QuickStyleFillColor`/`LineColor` 100–106): Ereignis Violett (104), Funktion Petrol (101),
  Organisation Ocker (102), Daten Signalblau (100), System Schiefer (106).
- **Pool / Bahn** ist eine Kopie von `cff/swimlane.master` mit eigenen Namen: die App baut beim
  Ablegen das funktionsübergreifende Flussdiagramm darum.
- **Arbeitsfluss-Symbole:** Grafik im Stil des Symbolsatzes (`symbols/README.md`: Raster 64 x 48,
  Rollen ink, body, shade, screen, port, ok), je Schablone ein Farbton (`tint`): Abteilungen
  `#4F7396`, Objekte `#3E8A86`, Schritte `#A0703C`. Größe, Text darunter und vier
  Verbindungspunkte aus `workflow_common/icon.inc`.
- Prüfen: `diagramiotest --check --only stencils/process`, Ansicht
  `diagramiotest --write-jd27-previews DIR` (`probeblatt-jd27*.png`), Visio-Gegenprobe
  `diagramiotest --write-jd27-gegenprobe DIR`.

## Organigramm (JD28)

Die Schablone `orgchart` (seit JD49 Kategorie `orgstyles`, SH-049 Karten mit den Hilfs-Shapes aus SH-045)
schreibt `make_orgchart.py` aus Tabellen (nach einer Änderung dort aufrufen und das Ergebnis
committen, die `.master`-Dateien nicht von Hand ändern). Die App liest die Zellen über
`diagram_core::orgchart` (Baum, Anordnungen, Ablegen auf Vorgesetzte) und `orgchart::data`
(Organigramm-Assistent, Export). Reihenfolge: sieben Karten (die ersten sechs Schnell-Shapes), drei
Linien, Teamrahmen, zwei Marken, zwei Titel.

- **Karten** (Führung `Executive`, Leitung `Manager`, Position `Position`, Assistenz `Assistant`,
  Beratung `Consultant`, Freie Stelle `Vacancy`, Mitarbeitende `Staff`): eine Gruppe. Das
  Master-Shape zeichnet die Karte neutral (`QuickStyleFillColor`/`LineColor` 106, Variantenfarbe 7),
  trägt Text, Shape-Daten und die Zellen der App (`DisplayMode 1`, `ObjType 1`: Linien weichen aus);
  das Teil `Accent` zeichnet den Rand in der Farbe der Art (100–106, `FillForegnd =
  THEMEGUARD(THEMEVAL(QuickStyleFillColor))`: die Variantenfarbe selbst, auch in Kontrast), das Teil
  `Photo` Rahmen und Platzhalter des Fotos. Die freie Stelle ist gestrichelt (begründete Ausnahme).
- **Warum nicht `FillColor2`:** In Visio 16 gemessen (3.12.2026, Formel dort neu gesetzt, NetLab, Kontur, Kontrast und ein
  Design von Visio): `THEMEVAL(QuickStyleFillColor)` ist genau die Variantenfarbe und folgt der Zelle;
  `THEMEVAL("FillColor2")` ist bei unseren Designs heller (NetLab 100: `7AACE6` statt `1F5FA8`),
  `THEMEVAL("FillColor")` ist die Füllvorlage (`D8E7F8`). Beim Öffnen zeigt Visio den gespeicherten
  Wert der Datei: Ein Bild einer frisch geöffneten Datei belegt die Formel nicht.
- **Text = Felder:** `{fld 0}\n{cp 1}{fld 1}` zeigt `Prop.Name` (fett, 9 pt) über `Prop.Title`
  (8 pt); Mitarbeitende: der Titel (hier Feldzeile 0) über einer Zeile je Person (Text). Shape-Daten `Name`, `Title`,
  `Department`, `Telephone`, `Email` mit Bezeichnung, QuickInfo und Vorgabe in fünf Sprachen.
  Tippt der Nutzer auf der Karte, schreibt die App die Zeilen zurück in die Shape-Daten
  (`orgchart::text_edited`).

| Zelle | Inhalt |
|---|---|
| `User.JFD_OrgKind` | Art der Karte (`Executive` … `Staff`); woran `orgchart::is_card` eine Karte erkennt |
| `User.JFD_OrgStyle` | Kartenform: 1 Leiste links, 2 Band oben (Organigramm › Shapes); Text, Foto und Rand folgen |
| `User.JFD_ShowPhoto` | Foto-Platz links in der Karte (`PL`, `Pad`, `PS`: dort setzt `orgchart::set_photo` das Bild hin) |
| `User.JFD_OrgLine` | an Linien: `Solid` (Berichtslinie), `Dotted` (fachlich), `Additional` (zweite direkte) |
| `User.JFD_OrgExpand` | an den Marken: `Three` (Drei Positionen), `Multiple` (Mehrere Shapes) |
| `User.JFD_OrgLayout`, `JFD_OrgCollapsed`, `JFD_OrgLayers`, Seite `JFD_OrgSpacing` | setzt die App (Anordnung, ausgeblendete Untergebene, Abstand), nicht die Master |

- **Linien** (`Reporting line`, `Dotted-line report`, `Additional direct report`): dynamische
  Verbinder ohne Spitze (`style: Connector`, `QuickStyleType 3`, `ObjType 2`), der Anfang an der
  vorgesetzten Karte, das Ende an der untergebenen; `ShapeRouteStyle 0`, also der Stil der Seite
  (die Vorlage setzt den Organigramm-Stil), das Layout setzt ihn je Linie. Die fachliche ist
  gepunktet (`LinePattern 3`).
- **Teamrahmen** (`Team frame`): ein Container (`msvStructureType "Container"`, Kategorien
  `OrgChart;Team`, Rand 5 mm, wächst mit), dessen Text der fette Name oben links ist
  (`JFD_HeadingEdge "Top"`, `JFD_HeadingSize` aus `TEXTHEIGHT`). Ein reines Linien-Shape wie die
  Systemgrenze (Linie 2 der Verbinder-Liste in Variantenfarbe 7), `ObjType 4`.
- **Titel** (`Title`) und **Titel/Datum** (`Title/Date`): Text ohne Rahmen (`Text Only`, 16 pt fett)
  mit der Leiste der Karten (Teil `Accent`, Variantenfarbe 1); Titel/Datum mit einem Datumsfeld
  darunter (`NOW()`, `Unit = date`, allgemeines Datumsformat der Sprache, 9 pt).
- **Marken** (`Three positions`, `Multiple shapes`): Gruppen ohne Karte (kein `JFD_OrgKind`,
  `SelectMode 0`), gezeichnet als kleines Organigramm bzw. Stapel aus drei Karten (die hinteren
  nur ihr sichtbarer Rand mit einer Fuge, Kontrast). Die App ersetzt sie beim Ablegen
  (`JFD_OrgExpand`): eine Leitung mit drei Positionen und Berichtslinien bzw. mehrere Positionen
  (Art und Anzahl im Dialog); auf einer Karte abgelegt, unterstellt sie die neuen Karten ihr.
  Ohne diese App-Seite (oder in Visio) bleibt die Marke als Zeichnung liegen.
- Vorlage: `templates/orgchart` (VL-30, `registers: orgchart`, Seite mit `RouteStyle 3`).
- Prüfen: `diagramiotest --check --only stencils/orgchart`; Ansicht
  `diagramiotest --write-jd28-probe DIR` (`probeblatt-jd28*.png`, `orgchart-alle.png`,
  `orgchart-alle-kontrast.png`), Visio-Gegenprobe `diagramiotest --write-jd28-gegenprobe DIR`.

## Organigramm-Stile (JD49)

Die zehn übrigen Stile aus Geschäft › Organigramm (SH-045 bis SH-055, P3) schreibt `make_orgstyles.py`
(nach einer Änderung dort aufrufen und das Ergebnis committen, die `.master` nicht von Hand ändern), je
15 Master in der Reihenfolge von SH-049 Karten. Eigene Zeichnungen nach dem Namen des Stils, nichts aus
Visios Schablonen:

| Ordner | SH | Stil | Motiv |
|---|---|---|---|
| `org_pips` | SH-045 | Augenzahl | rechts ein Würfel in der Farbe der Art, die Augen als Löcher: Führung drei, Leitung zwei, Positionen eins, Mitarbeitende sechs, freie Stelle keins (neben einem Foto kleiner) |
| `org_petals` | SH-046 | Blütenblätter | die Karte ein Blatt (oben links und unten rechts rund), links ein Blütenblatt mit dem Platzhalter |
| `org_bound` | SH-047 | Eingebunden | ein gebundenes Buch: Rücken mit Fuge links, Eckenschoner rechts |
| `org_belt` | SH-048 | Gürtel | unten ein Gürtel um die Karte, die Schnalle ein dunklerer Rahmen |
| `org_notch` | SH-050 | Kerbe | oben links eine Kerbe, darin ein Plättchen mit Fuge |
| `org_coin` | SH-051 | Münze | links eine Münze mit hellem Rand und dem Platzhalter, das Schild mit dem Text ab ihrer Mitte |
| `org_perspective` | SH-052 | Perspektive | schräg von vorn wie die 3D-Blöcke (JD37): Oberseite hell, rechte Seite voll |
| `org_shapes` | SH-053 | Formenspiel (Visios „Shapetakulär“, als Suchwort) | jede Art in eigener Form: Führung Sechseck, Leitung Achteck, Assistenz Schild nach links, Beratung nach rechts, Mitarbeitende zwei Karten; ganz in der hellen Füllung der Farbe der Art |
| `org_stone` | SH-054 | Stein | ein Kiesel (vier Bézier-Bögen), davor ein kleiner Stein mit dem Platzhalter |
| `org_slate` | SH-055 | Tafel | Rahmen mit breiterer Ablage, links ein großer Foto-Platz auf hellem Ton |

- **Eine Logik:** Die Karten sind die von SH-049 (`make_orgchart.py`: `data_sections` gibt Shape-Daten,
  Textfelder, Zeichen- und Absatzzeilen und die vier Verbindungspunkte, `placeholder`/`photo_part` den
  Platzhalter), dieselbe Größe (50 × 20 mm, Mitarbeitende 50 × 30 mm), dieselben Zellen der App
  (`JFD_OrgKind`, `JFD_ShowPhoto`, `JFD_OrgHasPhoto`). Ein Stil bringt nur seine Zeichnung: Teile
  und Geometrie, eigene `User`-Zellen dafür, den Fotoplatz (`PL`, `PB` unterer Rand, `PS` Seite;
  `orgchart::set_photo` setzt das Bild dorthin) und den freien Rand um den Text (`TL`, `TR`, `TT`,
  `TB`). Ablegen auf Vorgesetzte, Layouts, Fotos, Organigramm-Assistent, Export laufen über
  `diagram_core::orgchart` wie bei Karten.
- **Stil:** `User.JFD_OrgDesign` (`Pips`, `Petals`, `Bound`, `Belt`, `Notch`, `Coin`, `Perspective`,
  `Shape mix`, `Stone`, `Slate`; Karten hat keine: `""`). Organigramm › Shapes zeigt die elf Stile
  als Galerie (`orgchart_styles.rs`: Karten und zwei weitere im Menüband, ▾ alle): ein Klick ersetzt
  die Master der ausgewählten Karten, ohne Auswahl aller Karten der Seite, durch die Master desselben
  Typs im neuen Stil (`orgchart::set_design`, dieselbe Ersetzung wie Positionstyp ändern), ein
  Rückgängig-Schritt. Daten, Fotos, Linien, Plätze und Anordnung bleiben; nichts verschiebt sich,
  weil jeder Stil die Größe von Karten hat. Eine Karte ohne Foto zeigt den Fotoplatz des neuen Stils
  (Blütenblätter, Münze, Stein und Tafel haben ihren Platzhalter von Anfang an sichtbar). Die Master
  kommen aus der Zeichnung (`data::Masters::of_design`), fehlende aus der eingebauten Schablone.
  Positionstyp ändern nimmt den Master im Stil der Karte. Karte mit Leiste / mit Band bleiben die
  zwei Formen von Karten (grau bei anderen Stilen).
- **Hilfs-Shapes:** Linien und Teamrahmen sind die von Karten mit dem Namen des Stils; der
  Berichtslinien-Master wird über `User.JFD_OrgLine` „Solid“ gefunden (`orgchart::is_line_master`).
  Die Marken (Drei Positionen, Mehrere Shapes) zeigen kleine Karten des Stils (Mehrere Shapes: drei
  treppab ohne Überlappung, damit sie in Designs ohne Linien getrennt bleiben), die Titel links mittig
  das Zeichen des Stils (`M` = Seite, Text ab `TL`). Beides sind Teile mit eigenem Kasten (`PinX` …
  `Height` als `GUARD`-Formeln der Gruppe) und dieselben Zeichenfunktionen wie die Karten
  (`die_geo`, `petal_geo`, `coin_geo` … in `make_orgstyles.py`); `make_orgchart.py` gibt dafür
  `title(…)`, `marker_shape`, `three_lines` und `THREE_CARDS` her. Eine Marke eines Stils legt beim
  Ablegen Karten dieses Stils an (die Master ihrer Schablone).
- **Platz für den Text:** Neben einem Foto bleiben auf jeder Karte (50 mm breit, außer Mitarbeitende)
  mindestens 27,5 mm für den Text, damit „Geschäftsführung“ in eine Zeile passt: Augenzahl,
  Eingebunden, Kerbe und Formenspiel haben dafür einen kleineren, mittigen Fotoplatz (Mitarbeitende
  oben neben der Überschrift), Würfel und Kerbe werden neben einem Foto kleiner, die Spitzen von
  Formenspiel nehmen einen Teil des Texts auf (Prüfung `stencils/orgstyles/room`). Längere Wörter
  (ab etwa 18 Zeichen, „Datenschutzberatung“) brechen neben einem Foto weiter im Wort um, wie auf
  Karten mit Foto (25 mm).
- **Farben:** wie Karten: die Karte neutral (Variantenfarbe 7), das Zeichen des Stils in der
  Variantenfarbe der Art (`THEMEVAL(QuickStyleFillColor)`, 100–106), Töne davon mit `MSOTINT`/`SHADE`;
  Formenspiel ganz in der Füllung des Designs für die Farbe der Art. Text immer auf der neutralen
  (bzw. hellen) Fläche.
- **NameU:** „<Master von Karten> <Stil>“ („Team frame Stone“, „Executive Shape mix“), Anzeigenamen
  ebenso („Führung Münze“); über alle Schablonen eindeutig (Prüfung `stencils/orgstyles/names`). Die
  Karten der acht Stile, deren Wort auch Visios eigene Master tragen (Augenzahl, Blütenblätter,
  Eingebunden, Gürtel, Kerbe, Münze, Perspektive, Stein), enden auf „ JFD“ („Executive Coin JFD“, 56
  NameU): in Visios Zeichnungen haben dessen Master `MatchByName=1`, ein gleichnamiger Master würde
  beim Ablegen zu Visios Karte (Regel unter „Was in der `.vssx` steht“). Die Prüfung schlägt an, wenn
  eine dieser NameU ohne den Zusatz auftaucht. Die
  Stichworte der Stile lassen das Wort „Organigramm“ weg (die Suche danach zeigt Karten zuerst, nicht
  elfmal dasselbe) und nennen dafür den Stil.
- **Menü (Entscheidung JD49):** ein Untermenü wie in Visio: Kategorie `orgstyles` (hinten an
  `diagram_io::stencil::CATEGORIES`), Weitere Shapes › Geschäft › Organigramm mit allen elf Stilen,
  nach ihrem Titel in der Sprache sortiert (Menü-Zeilen ab 0x7740 in `src/stencils.rs`). Karten zieht
  mit um (Dateiname `orgchart` und NameU bleiben, Titel jetzt „Karten – Organigramm-Shapes“) und wird
  wie bisher beim Start gelesen; die zehn neuen erst, wenn eine geöffnet, gesucht oder für die Galerie
  gebraucht wird.
- **Vorlage Organigramm (VL-30):** Visio bietet die Stile über Startdiagramme an (Gürtel ist auch seine leere
  Vorlage und die des Assistenten, Kreisförmig und Hierarchisch nutzen Münze, Abteilung Kerbe, dazu
  Shapetakulär). Ebenso hat `templates/orgchart` neben „Beispiel“ (Karten) dasselbe Beispiel in den Stilen
  Gürtel, Münze, Kerbe und Formenspiel; `make_orgstyles.py` schreibt sie aus `sample.starter`
  (`belt.starter` …), jedes öffnet die Schablone seines Stils (`stencils:` im Startdiagramm).
- Prüfen: `diagramiotest --check --only stencils/orgstyles` (Master, Namen, Karten wie SH-049,
  Hilfs-Shapes, Platz für den Text, Startdiagramme, Ablegen, Stilwechsel, Designs); Probeblatt `diagramiotest
  --write-jd49-probe DIR` (`probeblatt-jd49.png`, `-kontur.png`, `-kontrast.png`, `.vsdx`); Dateien für
  die Visio-Gegenprobe `diagramiotest --write-jd49-gegenprobe DIR` (alle Master je Stil, umgestellte
  Organigramme, die Schablonen); App `tests/orgchart_styles.uis`.

## Software und Datenbank (JD29)

Vierzehn Schablonen der Kategorie `software`. UML 2.5: `uml_class` (SH-253), `uml_use_case` (SH-252),
`uml_activity` (SH-251), `uml_sequence` (SH-256), `uml_state` (SH-257), `uml_component` (SH-255),
`uml_deployment` (SH-258), `uml_communication` (SH-254). Datenbank: `db_crows_foot` (SH-223), `db_chen`
(SH-222), `db_idef1x` (SH-225), `db_uml` (SH-227), `db_entity_relationship` (SH-224), `db_object_relational`
(SH-226). Gemeinsame Abschnitte in `uml_common/` und `db_common/` (per `include:`).

- **Listen wie Visios** (Klasse, Schnittstelle, Aufzählung, Entitäten, Typen, Alternativ-Fragment): eine Liste
  (JD10) mit `uml_common/classifier.inc` bzw. `db_common/entity_above.inc` (IDEF1X: Name über dem Kasten) und
  einem Teil `[Part Heading]` mit `msvStructureType "Heading"` und `msvSDContainerHeadingEdge "Bottom"`: Visio
  misst eine Liste aus ihren Zeilen und diesem Kopf-Teil (ohne ihn rutscht beim Einfügen in Visio die erste
  Zeile unter den Namen; JFDiagrammer liest den Kopf ebenso, `structure::heading`). Die Linie unter dem Kopf
  gehört dem Teil. Der Kopf wächst mit dem Text (`JFD_HeadingSize` aus `TEXTHEIGHT`).
- **Startzeilen:** `User.msvSDListItemMaster1`, `2` … `= USE("NameU")` nennen die Zeilen, die Visio mit seinen
  eigenen Listen ablegt (Klasse: Mitglied, Trennlinie, Mitglied; Entität: Schlüssel, Trennlinie, Attribute).
  JFDiagrammer legt sie beim Ablegen aus derselben Schablone an (`structure::add_start_items`, App
  `stencils_drop.rs`), die Einfügemarken nehmen `msvSDListItemMaster` (`structure::item_master`) aus der
  Zeichnung oder einer Schablone. `USE()` kennt die Formel-Engine (Wert 254 wie Visio, der Name steht in der
  Formel); das Bauwerkzeug und `instance::import_master` nehmen die mit `USE` genannten Master mit.
- **Zeilen** (`uml_common/row.inc`, Datenbankspalten als Gruppe mit den Teilen `Key` und `KeyLine`): Höhe aus
  `TEXTHEIGHT` (mindestens 6 mm), die Breite gibt die Liste vor, Fläche ganz durchsichtig (`FillForegndTrans
  100%`, damit ein Klick sie trifft), Kategorien `Member`/`Separator` bzw. `DbListItem`. Ändert sich der Text,
  layoutet die App die Liste neu (`edit_text.rs` → `structures::changed`).
- **Beziehungen** sind dynamische Verbinder (`uml_common/link.inc`), ihre Art steht in Linienenden und
  Linienmuster. Die Nummern sind Visios, gemessen an seiner SVG-Ausgabe (`diagram_core::render::style`): 3 und 12
  offene Spitzen, 4 gefülltes Dreieck, 14 hohles Dreieck, 22 hohle Raute, 25 bis 30 die Krähenfüße, 42 der
  IDEF1X-Punkt. Die gefüllte Raute der Komposition hat Visio nicht als Nummer: `BeginArrow = USE("Composite")`
  nennt den verborgenen Master `composite` (`line_end: true`), den Visio und JFDiagrammer ungestreckt mit
  seinem LocPin auf dem Linienende zeichnen (`render::Builder::custom_end`). Fläche und Rand des Masters sind
  schwarz (als Formeln `RGB(0,0,0)`): Visio setzt in einem Linienende nur Schwarz durch die Linienfarbe. Jede
  Beziehung nennt ihn zusätzlich in `User.JFD_CompositeEnd = USE("Composite")`, denn Visio kopiert beim Ablegen
  nur Master, die eine Formel nennt, nicht die im Text einer Aktion. Kontextmenüs:
  `uml_common/class_actions.inc` (Art der UML-Beziehung), `db_common/crows_foot_actions.inc` (Kardinalität je
  Ende, identifizierend), `db_common/idef1x_actions.inc`.
- **Kontrast** (Verzierung 3, volle Flächen ohne Linien): Linien auf einer Fläche (Trennlinien, Kopflinie,
  Schlüsselspalte) kommen aus der Verbinder-Liste und sind dort weiß (`QuickStyleLineColor =
  IF(THEMEPROP("Embellishment")=3,1,100)`; `THEMEPROP` liest die Schnellformatzellen dafür nicht mit), Rahmen ohne
  Fläche (Systemgrenze) sind reine Linien-Shapes, Text außerhalb der Fläche nimmt Schriftstil 1
  (`QuickStyleFontMatrix 1`, `QuickStyleVariation 2`).
- **Sequenz:** Lebenslinien sind Gruppen aus Kopf und gestrichelter Linie mit 40 Verbindungspunkten alle 5 mm;
  die Aktivierung ist ein 1D-Shape mit Verbindungspunkten an beiden Längsseiten (begründete Ausnahme,
  `QuickStyleType 2`); Nachrichten sind gerade 1D-Linien, ihr Text steht aufrecht über der Linie.
- `ObjType = 1` dort, wo Visios Gegenstück platzierbar ist (Umfrage visio-obst-1); Fragmente und Rahmen 4.
- Prüfen: `diagramiotest --check --only stencils/software`; Ansicht `diagramiotest --write-jd29-overview DIR`
  (`<ordner>-alle.png`, `-alle-kontrast.png`), Probeblatt `diagramiotest --write-jd29-probe DIR`.

## Elektrotechnik (JD30)

Zwei Schablonen der Kategorie `engineering`: `elec_basic` „Grundlegende Elemente (Elektro)“ (SH-061, dazu Leitung
und Verbindungsstelle) und `elec_semi` „Halbleiter“ (SH-063). Die Symbole folgen IEC 60617 in der DIN-EN-Fassung
(F14), neu gezeichnet; keine IEEE-315-/ANSI-Formen. Wo IEC 60617 kein Symbol hat (Zündkapseln), steht im
Kopfkommentar „eigene Darstellung“. Die Master schreibt `make_electrical.py` aus den Symboltabellen
`elec_common/sym_*.py` (nach einer Änderung dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht
von Hand ändern; `make_electrical.py MODUL` schreibt nur die Master eines Moduls).

- **Raster:** Kästen in Vielfachen von 10 mm (US 0,4 in), Anschlüsse auf dem Rand in Vielfachen von 5 mm (US
  0,2 in; die US-Fassung rechnet 25 mm je Zoll). Ob ein Symbol mit der Ecke oder der Mitte einrastet, die Anschlüsse
  liegen auf dem Raster. Zweipole waagrecht 20 x 10 mm mit Anschlüssen links und rechts auf halber Höhe, Transistoren
  20 x 20 mm (Basis bzw. Gate links, die anderen oben und unten).
- **Anschlüsse:** ein Verbindungspunkt je Anschluss, die Richtung ins Symbol. Wandert ein Anschluss mit der Variante
  (Schleifer des Potentiometers, Gate des Thyristors), folgt sein Punkt per Formel; ohne Schleifer liegt der Punkt
  auf dem linken Anschluss.
- **Linien aus der Verbinder-Liste** (`line_style: Connector`, `QuickStyleType 3`, `QuickStyleLineMatrix 2`,
  `QuickStyleLineColor 100`): 1 pt in der Variantenfarbe, auch in Designs ohne Shape-Linien (Kontrast) sichtbar;
  `BeginArrow`/`EndArrow 0`. Geschlossene Körper (Widerstand, Dreieck der Diode, Gehäusekreis) tragen eine helle
  Tönung derselben Farbe (`FillForegnd = THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),85))`, Füllstil 1 der
  Verbinder-Liste). Was die Norm voll zeichnet (Pfeilspitzen, kurze dicke Platte, Punkte), liegt im Teil `Ink`, gefüllt
  in der Linienfarbe des Symbols (`Sheet.1!LineColor`); solche Master sind Gruppen mit `SelectMode 0` und
  `DisplayMode 1`. Keine festen Farben, keine Linienstärken.
- **Beschriftung** (R1, 10 kΩ) neben dem Symbol, nicht darin: `TxtPinX`/`TxtPinY` folgen dem gelben Steuerpunkt
  `Controls.Row_1`, der Textblock ist so breit wie der Text (`TEXTWIDTH` mit Spielraum für fette Schrift) und
  bleibt beim Drehen aufrecht (`TxtAngle = IF(BITXOR(FlipX,FlipY),1,-1)*Angle`, wie Visios Elektro-Shapes);
  der Steuerpunkt rückt um den halben gedrehten Textblock vom Symbol ab. Die Schrift ist die dunkle Schrift 1
  der Verbinder-Liste.
- **Varianten im Kontextmenü**, wo Visios Gegenstück sie anbietet und IEC sie kennt (fest/einstellbar/
  Potentiometer/Trimmer, Kern der Spule, Spannungs- oder Stromquelle, NPN/PNP, Kanal, Anreicherung/Verarmung, Gate,
  Licht ein oder aus, Polarität, Gehäuse): Shape-Daten (Liste oder Ja/Nein) und `[Actions]`-Zeilen wie bei BPMN; eine
  Liste als Untermenü (`FlyoutChild`), ein Ja/Nein-Schalter als Zeile mit Häkchen; die Zeilen schreiben
  `INDEX(k,Prop.X.Format)` bzw. `NOT(Prop.X)`, `User`-Zellen lesen die Wahl, die Geometrie folgt mit `NoShow`.
  Visios Add-on-Befehle („… konfigurieren…“) und die „Alternativsymbole“ (IEEE-Formen) gibt es nicht.
- **Leitung** (`Wire`): ein dynamischer Verbinder wie der aus Verbinder, ohne Linienenden und in der Linie der
  Symbole; ihre Enden kleben an die Anschlüsse. **Verbindungsstelle** (`Junction`): ein Punkt in der Linienfarbe mit
  einem Verbindungspunkt in der Mitte, für Abzweige.
- Vorlage: `templates/electrical` (VL-40 Grundlagen Elektrotechnik, Startdiagramm „Beispiel: Transistorschalter“).
- Prüfen: `diagramiotest --check --only stencils/electrical` (Raster, Ablegen, jede Kontextmenü-Zeile, wandernde
  Anschlüsse, aufrechter Text, Leitung); Probeblatt `diagramiotest --write-jd30-probe DIR`, Visio-Gegenprobe
  `diagramiotest --write-jd30-gegenprobe DIR` (Schablonen, Probeblatt, alle Master in NetLab und Kontrast).

## Elektrotechnik P3 (JD35)

Die übrigen Elektro-Schablonen aus FEATURES 4.6, Kategorie `electrical` (Weitere Shapes › Konstruktion ›
Elektrotechnik; gelesen erst, wenn eine aufgeht oder die Suche zum ersten Mal sucht, wie AWS): `elec_logic` Analoge und
digitale Logik (SH-057), `elec_assemblies` Baugruppen (SH-058), `elec_qualifying` Kennzeichen und Schaltgruppen
(SH-059), `elec_ic` Integrierte Schaltkreise (SH-065), `elec_maps` Kraftwerke und Stationen (SH-066), `elec_rotating`
Maschinen und mechanische Funktionen (SH-067), `elec_switches` Schalter und Relais (SH-068), `elec_connectors` Stecker
und Klemmen (SH-070), `elec_telecom` Vermittlung und Peripherie (SH-071), `elec_transformers` Transformatoren und
Wicklungen (SH-072), `elec_rf` Hochfrequenz und Wellenleiter (SH-073), `elec_maintenance` Wartungssymbole (SH-074),
`elec_paths` Leitungen und Übertragungswege (SH-075). JD30s zwei Schablonen ziehen in dieselbe Kategorie um; die
Halbleiter heißen „Halbleiter und Röhren“ und tragen die Elektronenröhren aus Visios älterer Fassung (SH-064).
Visios Fassungen „– Visio 2013“ (SH-060, SH-062, SH-069, SH-076) sind Doppelungen und entfallen.

Alles wie bei JD30 (`make_electrical.py`, Tabellen `elec_common/sym_<x>.py` und `sym_<x>2.py`, IEC 60617 in der
DIN-EN-Fassung, Raster, Look, Beschriftung, Varianten), dazu:

- **Nur IEC-Formen (F14):** wo Visio eine Form nach IEEE 315, IEEE 91 oder ANSI hat (Kurvenform-Gatter, US-Steckdosen,
  die Wartungssymbole), steht die IEC-Entsprechung da; ohne IEC-Entsprechung fehlt das Symbol (vom Nutzer am
  2026-12-05 so entschieden; die Liste steht im Kopf der jeweiligen Tabelle und in STATUS.md). Bildzeichen ohne Norm
  (D-Sub, Kaltgerätestecker, Chip in Draufsicht) sind schlichte eigene Darstellungen.
- **Kennzeichen als Linien:** `elec_common/strokes.py` ist eine kleine Strichschrift (Großbuchstaben, Ziffern, einige
  Kleinbuchstaben, & ≥ = Σ ∫ ∞ # ∩ ~ ▷ …); `text(s, x, y, h)` gibt die Zeichen als Linien des Symbols. So bleibt der Text
  des Shapes die Bezeichnung (D1, K1), wie bei JD30.
- **Symbole, die mit einer Wahl wachsen** (Eingänge eines Gatters, Klemmen einer Leiste, Anschlüsse eines Bausteins):
  `Sym(height="Formel")`, die Höhe ist eine Formel aus `User`-Zellen (`LockHeight`); die Geometrie steht dann in
  Längen, als Anteile der festen Breite (`blocks.yb`, `yt`, `top`), damit sie auch in der US-Fassung stimmt.
  Anschlüsse, die die Wahl nicht zeigt, liegen auf dem letzten gezeigten. Anteile, die vier Dezimalstellen nicht
  genau treffen, schreibt der Generator als Bruch (`Height*(25/30)`), damit die Anschlüsse genau im Raster liegen.
- **Gerade Leitungen** (`elec_paths`): 1D-Master mit eigener Geometrie (`kind="line1d"`, kein dynamischer Verbinder),
  die Enden kleben an Anschlüssen; die Kennzeichen (Leiterzahl, Schirm, Kabel) sitzen in der Mitte und behalten ihre
  Größe (Längen in Anteilen der Dicke, `Height`).
- **Kontakte** stehen senkrecht (Anschlüsse oben und unten) wie in Stromlaufplänen in aufgelöster Darstellung, die
  Betätigung links über die gestrichelte Wirkverbindung (IEC 60617-2).
- Vorlagen: `templates/make_electrical_templates.py` schreibt `electrical_circuits` (Schaltkreise und Logik),
  `electrical_control` (Industriesteuerungen) und `electrical_systems` (Elektrische Systeme) mit je einem
  Startschaltplan; `templates/electrical` öffnet zusätzlich Schalter und Relais, Kennzeichen und Leitungen.
- Prüfen: `diagramiotest --check --only stencils/electrical` (dazu `grow/gate`, `grow/strip`, `line1d`); beim
  Zeichnen `diagramiotest --write-jd35-overview DIR`; Probeblatt `--write-jd35-probe DIR`, Visio-Gegenprobe
  `--write-jd35-gegenprobe DIR`.

## Pläne und Grundrisse (JD31)

Acht Schablonen: `walls` (SH-213 Wände, Türen und Fenster), `office_furniture` (SH-171), `furniture` (SH-192)
und `electrical_install` (SH-E03 Elektro-Hausinstallation, eigene Kategorie) in der Kategorie `maps`,
`annotations` (SH-267), `dimensions` (SH-268), `signs` (SH-274) und `title_blocks` (SH-276) in `extras`. Die
Master schreiben Generatoren (`make_walls.py`, `make_furniture.py`, `make_install.py`, `make_annotations.py`,
`make_dimensions.py`, `make_signs.py`, `make_title_blocks.py`, gemeinsame Hilfen in `plans_common.py`; nach einer
Änderung dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von Hand ändern).

- **Maßstab:** Maßstäbliche Dinge (Wände, Türen, Möbel, Bemaßung) in echten Maßen auf Masterseiten 1:50
  (`scale:`); auf einer Seite eines anderen Maßstabs in Visios Achterbereich behalten sie ihre echte Größe. Symbole,
  Anmerkungen und Titelblöcke sind Papiermaß (Masterseite 1:1): auf einer Seite 1:50 behalten sie per Achterregel ihre
  Größe auf dem Papier (`instance::place`). Was im Shape auf dem Papier gleich groß bleiben soll (Pfeile, Überstände,
  Textblöcke), rechnet `User.S = ThePage!DrawingScale/ThePage!PageScale`. **Textränder sind immer Papiermaß**, nie mit
  `User.S` multiplizieren.
- **Wände** sind 1D-Shapes auf ihrer Achse (Anfang und Ende auf der Achse, `Height` = Dicke = `Prop.Thickness`),
  gezeichnet eine halbe Dicke länger an beiden Enden, damit sich Ecken schließen, gefüllt ohne Umriss in der
  Designfarbe `Dark` (die geschwärzte Schnittfläche nach DIN 1356-1); schraffiert oder als Umriss über Shape-Daten und
  Kontextmenü. Räume (Raum, „L“-Raum, „T“-Raum) sind 2D: Width und Height sind das Achsmaß, die Wände liegen eine halbe
  Dicke außen und innen, der Text zeigt die Fläche innerhalb der Wände (`m²`, US `ft²`).
- **Achse:** Wände und Räume nennen sie in `User.JFD_WallAxis` (die Nummer eines nicht angezeigten
  Geometrieabschnitts) und ihre Dicke in `User.JFD_WallThickness`. Die App findet die Achse daran
  (`diagram_core::plan`), nicht am Master.
- **Türen, Fenster und Öffnungen** sind 1D-Shapes quer über die Öffnung (`User.JFD_Opening` 1, 2, 3). Abgelegt oder
  verschoben auf eine Wand klebt die App beide Enden an Verbindungspunkte, die sie auf der Achse anlegt (Visios
  statisches Kleben `PAR(PNT(…))`; der Punkt hält seinen Abstand vom Anfang des Achsstücks:
  `GeometryN.Xa + d*(Xb-Xa)/|b-a|`), und setzt `Height = GUARD(Sheet.N!User.JFD_WallThickness)`: sie wandern und drehen
  mit der Wand und nehmen ihre Dicke an, in JFDiagrammer wie in Visio. Weggezogen lösen sie sich (`plan::loosen`), die
  Wand behält keine Punkte, an denen nichts klebt (`plan::tidy`); wird die Wand gelöscht, bleibt die Dicke als Wert
  (`plan::forget` aus `glue::detach`). Tür: Flügel senkrecht zur Wand mit Viertelkreis (DIN 1356-1), Anschlag und
  Aufschlagseite im Kontextmenü; Fenster: Laibungen, Wandflächen und Glas.
- **Wände untereinander:** Ein freies Wandende auf einer anderen Wand klebt an deren Endpunkt oder an einem neuen
  Punkt auf ihrer Achse (T-Stoß, `plan::join`); Kleben im Kreis wird vermieden. Die gekrümmte Wand hat eine Bogenachse:
  Türen rasten nur in gerade Achsstücke ein.
- **Bemaßung:** 1D-Shapes, deren Enden auf das Gemessene kleben. Der Wert ist ein Textfeld in der Einheit, mit den
  Nachkommastellen und mit oder ohne Einheit aus den Shape-Daten (`Prop.Unit`, `Prop.Precision`, `Prop.ShowUnit`);
  Begrenzung (Pfeil gefüllt/offen, Schrägstrich, Punkt) in Shape-Daten und Kontextmenü (ISO 129-1, DIN 406).
  Grundlinien- und Ordinaten-Reihen sind Gruppen mit bis zu fünf Punkten (gelbe Punkte, `Prop.Count`) und einem Teil
  je Wert. „Gewichtetes Trapping“ (Bedeutung unklar, FEATURES 4.13) ist nicht gebaut.
- **Was Visio anders liest** (Visio-Gegenprobe JD31): Eine User-Zelle mit einer Länge speichert ihren Wert ohne
  Einheit, Visio liest ihn beim späteren Neurechnen als Zahl. Darum teilt keine Feldformel durch eine User-Länge
  (`Width/(1 mm)/User.F` mit `User.F` als reiner Zahl). Sonderzeichen in Formatbildern in Anführungszeichen
  (`"+"0.00;"-"0.00;"±"0.00`), Einheiten außerhalb des Felds (`{fld 0}°`); ein Formatbild aus einer Formel bekommt
  `U='STR'` (`formula/cellkind.rs`). `⌀` fehlt in den Schriften: `Ø`.
- **Titelblöcke:** Rahmen nach ISO 5457 (seitengroß über `../pages_common/page.inc`, Achsen gesperrt; `instance::place`
  lässt einen mit GUARD geschützten Pin des Masters stehen), Schriftfelder nach ISO 7200 als Gruppen
  (`DisplayMode 1`: die Gruppenfläche hinter den Feldern) mit einem Teil je Feld: kleine Beschriftung über dem Wert, der
  aus den Dokumenteigenschaften kommt (`TITLE()`, `CREATOR()`, `DOCLASTSAVE()` …), dem Seitenmaßstab und der Blattzahl.
  Nach Datei › Eigenschaften rechnet die App diese Felder neu (`field::document_fields`).
- **Symbole (SH-274):** eigene Piktogramme (Entscheidung des Nutzers, keine Nachzeichnung der ISO-7000/7001/7010-Grafiken),
  Sicherheitszeichen nur als Grundformen und Farben nach ISO 3864-1 (feste Farben = Bedeutung, begründete Ausnahme);
  „Recycling 1“ ist nicht gebaut.
- **Elektro (SH-E03):** Installationsschaltzeichen nach DIN EN 60617-11 in Papiergröße; die Wandseite ist unten (der
  Verbindungspunkt „Wand“), gedreht wird mit der Wand.
- Vorlagen: `templates/floor_plan`, `home_plan`, `office_plan` (VL-60) und `electrical_plan` (VL-61), geschrieben von
  `templates/make_plan_templates.py`.
- Prüfen: `diagramiotest --check --only stencils/plans`; Ansicht `diagramiotest --write-jd31-overview DIR`
  (`<ordner>-alle.png`, `-alle-kontrast.png`), Probeblatt `--write-jd31-probe DIR`, Visio-Gegenprobe
  `--write-jd31-gegenprobe DIR`.

## Zeitachse (JD33)

Die Schablone `timeline` (SH-266 Zeitachsen-Shapes, Kategorie `schedule`) schreibt `make_timeline.py` aus
Tabellen (nach einer Änderung dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von Hand
ändern). Die App liest die Zellen über `diagram_core::timeline`. Reihenfolge: drei Zeitachsen (Block, Linie,
Röhre), acht Meilensteine, drei Intervalle, Heute-Markierung, vergangene Zeit, erweiterte Zeitachse,
synchronisierter Meilenstein und synchronisiertes Intervall; der Teilstrich ist verborgen. Schnell-Shapes: die
ersten sechs.

- **Zellnamen Visios, Formeln eigene** (gemessen in Visio 16, Notiz jd33-zeitachse.md): Daten als Tage seit
  30.12.1899 in `User.visBeginDate`/`visEndDate` (Shape-Daten `Prop.…` mit `SETATREF`), Skala `User.visTimeScale`
  (0 Sekunden … 7 Jahre), Formate `User.visBEMask`/`visIntmMask`/`visMask` (FORMAT-Bilder), Kennung
  `User.visTimeline = "v1.0"` an der Zeitachse, `User.solsh` und `User.visShapeType` (10 Zeitachse, 11 Intervall,
  12 synchronisiertes Intervall, 13 Meilenstein, 14 synchronisierter Meilenstein, 15 Heute, 16 vergangene Zeit) an
  allen, `User.visTLShape` (0 Block, 1 Linie, 4 Röhre; eine Zahl, kein Text: Visio vergleicht „1“ und 1 als
  verschieden). Visios Add-on erkennt daran Zeitachsen und Marker.
- **Zeitachse:** eine 1D-Gruppe (Enden ziehbar, senkrecht = gedreht); Balken, Linie oder Röhre per `Prop.visType`
  und Kontextmenü, Pfeilspitzen `User.visArrowhead`. Die Teile zeichnen die Endstriche, Anfangs- und Enddatum
  (Datumsfelder) und das Röhrenende. `Scratch.X1/Y1` ist der Anfangspunkt auf der Seite (Visios eigene Marker
  lesen ihn). In Visio abgelegt setzt `EventDrop` die Daten auf diesen Monat und sechs Monate weiter (`SETF`).
  `User.JFD_TickMaster = USE("Timeline tick")` nimmt den Teilstrich-Master mit.
- **Teilstriche:** Untershapes der Zeitachse, die die App legt (`timeline::relayout_ticks`); ihr PinX ist eine Formel
  ihres Datums (`User.JFD_TickDate`), sie folgen also auch in Visio den Daten und verstecken sich außerhalb.
- **Marker:** die App setzt sie auf eine Zeitachse (`timeline::attach`) und schreibt dabei Formeln: PinX/PinY von den
  Enden der Zeitachse nach `User.JFD_TLFrac`, Intervallbreite `Sheet.N!Width*User.JFD_TLSpan`, `Angle = Sheet.N!Angle`,
  `User.JFD_TLHeight = Sheet.N!Height`, `User.visTLShape = Sheet.N!User.visTLShape` (die Verbindung). Lose zeigen sie
  ihre Daten. Meilensteine: Symbol auf der Oberkante (auf einer Linie mittig), Linie zur Beschriftung am gelben
  Punkt, Datum fett über der Beschreibung (`Prop.visName`), acht Formen per `Prop.Type`. Intervalle: Block über der
  Zeitachse (Schrift hell) oder Klammer darüber. Heute: `DATEVALUE(NOW())`. Vergangene Zeit: vom Anfang der
  Zeitachse bis heute, gleich über der Zeitachse. Synchronisierte Marker: Datum als Formel auf einen anderen Marker;
  Linie bzw. Rand gestrichelt.
- **Erweiterte Zeitachse:** `User.visParentTL = Sheet.N!Height` (wie Visio), `visTLType 2`, das Teil `Leaders` zieht
  gestrichelte Linien von den Enden zu `User.JFD_PB`/`JFD_PE`, den Punkten ihrer Daten auf der anderen Zeitachse.
- **Farben:** Variantenfarben (Meilensteine 102, Intervalle 101, Heute 103, vergangene Zeit 104), Linien aus den
  Verbinder-Listen (Kontrast hat keine Shape-Linien).
- Prüfen: `diagramiotest --check --only stencils/timeline`; Ansicht `diagramiotest --write-jd33-probe DIR`
  (`probeblatt-jd33*.png`, `timeline-alle.png`), Visio-Gegenprobe `diagramiotest --write-jd33-gegenprobe DIR`.

## Terminplan (JD40)

Die Schablonen `gantt` (SH-263 Gantt-Diagramm-Shapes, 14 und das verborgene Skalenfeld), `calendar` (SH-264
Kalender-Shapes, 40) und `pert` (SH-265 PERT-Diagramm-Shapes, 9), Kategorie `schedule`, schreibt
`make_schedule.py` (nach einer Änderung dort aufrufen und das Ergebnis committen). Die 32 Symbole des Kalenders sind
eigene Zeichnungen in `calendar/*.svg`; Beschriftungen und Verbinder sind Kopien aus `callouts` und `connectors`.
Nichts ist aus Visios Schablonen übernommen. Die App liest die Zellen über `diagram_core::gantt`, `calendar` und
`pert`. Gemessen in Visio 16 (Notiz jd40-terminplan.md): jedes Formelergebnis, das ein Datum liest, ist ein Datum
(`x/DATETIME(1)` macht eine Zahl daraus, `DATETIME(x)` wieder ein Datum); Shape-Daten vom Typ Datum tragen
`U='DATE'`. **Daten zeigen Datumsfelder** (Type 5, das Bild im Format), kein `FORMAT()`, und **die Bilder stehen ohne
geschweifte Klammern** (`d.M.`, `MMMM yyyy`, `H:mm`): Gibt Visio einem Dokument ohne `DocLangID` die Sprache 4096
(bei manchen unserer Dateien so, gemessen), liefert `FORMAT()` mit einem Bild in Klammern `#VALUE!` und ein Feld
mit einem solchen Bild bleibt leer; ohne Klammern zeigt Visio jedes Bild in seiner Sprache. Ein `FORMAT()`-Ergebnis
bliebe außerdem der Text, den das Programm beim Speichern errechnet hat.

- **Gantt-Diagramm:** eine Gruppe (Bezugspunkt oben links), deren Zeilen, Verknüpfungen und Teilstriche die App als
  Untershapes anlegt (`gantt::insert_task`, `link`, `relayout_scale`); die Master reisen per `USE()` mit. Der
  Rahmen trägt Skala, Arbeitswoche und Spaltenbreiten (`User.JFD_G*`), die Zeilen spiegeln sie. Anfang =
  `DATETIME(MAX(SETATREF(User.JFD_GPlan), Ende der Vorgänger + 1 Arbeitstag))`, Ende über die Arbeitstage
  (`count`/`nth` einer Woche aus K Tagen ab Tag F), ein eingetipptes Ende setzt die Dauer (`SETATREF`); ein
  Sammelvorgang nimmt MIN/MAX seiner Kinder. Verknüpfungen sind 1D-Shapes mit Formelweg, geklebt an die Punkte 1/2
  der Zeilen. Lose abgelegte Zeilen (Vorlage, Startdiagramm) werden Zeilen des Rahmens (`gantt::adopt`).
  Die Daten der Skala (Monatsnamen, Tage) und eines Meilensteins (eigenes Teil „Date“) sind Datumsfelder;
  Wochen-, Quartals- und Jahresnummern Textfelder (`gantt::relayout_scale`).
- **Kalender:** Monat, mehrere Wochen, Woche, Tag, kleiner Monat, Jahr. Daten, Wochenende, heute und Feiertage
  (Ostern nach Meeus/Jones/Butcher in User-Zellen, Regeln je Land: DE, AT, CH, US, GB, FR, IT, ES) per Formel;
  Wochenbeginn und Land setzt die App aus der Sprache (`calendar::set_region`). Termine, mehrtägige Ereignisse und
  Symbole hängt die App per Formel an die Rasterzellen des Blatts (`calendar::attach`): sie folgen dem Monat und
  verstecken sich außerhalb (auf dem ersten oder letzten Tag des Blatts, damit die Zeichnung nicht wächst; die
  Symbole aus SVG bekommen dazu NoShow-Formeln auf alle ihre Geometrien).
- **PERT:** Knoten mit `Prop.Duration`, früher/später Anfang und Ende und Puffer (`Prop.ES/EF/LS/LF/TF/FF`) als
  GUARD-Formeln der Vorwärts- und Rückwärtsrechnung über die verbundenen Knoten (`pert::relink`); kritisch =
  `Prop.TF<=0` (Variantenfarbe 103). Die Füllung liegt im ersten Teil „Box“, weil die eigene Geometrie einer
  Gruppe über ihren Teilen läge.
- **Farben:** nur Designfarben: Balken in Variantenfarbe 100, Meilensteine 102, Sammelvorgänge 106, kritische
  PERT-Knoten 103; im Kalender Wochenende und Feiertage getönt aus `VariantColor7`, ihre Ziffern in `VariantColor4`,
  heute getönt aus `VariantColor1`.
- Prüfen: `diagramiotest --check --only stencils/schedule`; Ansicht `diagramiotest --write-jd40-probe DIR`,
  Visio-Gegenprobe `diagramiotest --write-jd40-gegenprobe DIR`; App `tests/gantt.uis`, `tests/calendar.uis`.

## AWS-Architektur (JD32)

Fünfundzwanzig Schablonen der Kategorie `aws` (Weitere Shapes › Netzwerk › AWS): je AWS-Kategorie eine
(`aws_general` SH-095, `aws_compute` und `aws_containers` SH-097, `aws_end_user` SH-098, `aws_iot` SH-099,
`aws_ai` SH-100, `aws_frontend` SH-101, `aws_networking` SH-102, `aws_quantum` SH-103, `aws_analytics`
SH-104, `aws_app_integration` SH-105, `aws_blockchain` SH-106, `aws_databases` SH-108, `aws_devtools`
SH-109, `aws_security` SH-110, `aws_cost` SH-111, `aws_enablement` SH-112, `aws_management` SH-114,
`aws_media` SH-115, `aws_migration` SH-116, `aws_satellite` SH-118, `aws_storage` SH-119, `aws_games`
SH-120, `aws_business` SH-121 und SH-113) und die Gruppenrahmen `aws_groups` (SH-107). Die Symbole sind
die **AWS-Originale** (Entscheidung F3, CC BY-ND 2.0): `make_aws.py PAKET` kopiert die SVG-Dateien des
offiziellen Icon-Pakets byte-gleich in die Ordner und schreibt die Master (nach einer neuen Ausgabe
aufrufen und das Ergebnis committen, nichts von Hand ändern). Lizenz, Namensnennung und Quelle:
`aws_common/README.md`; die Prüfsummen: `aws_common/manifest.txt`.

- **Reihenfolge:** Dienste (die üblichsten zuerst, sie sind die Schnell-Shapes), dann Ressourcen, das
  Kategoriesymbol zuletzt; in `aws_general` die allgemeinen Ressourcen zuerst. Namen sind AWS' englische
  Namen in allen Sprachen (Produktnamen), die allgemeinen Ressourcen und die Rahmen übersetzt; die
  QuickInfo sagt Art, Kategorie und „offizielles AWS-Symbol, unverändert“.
- **Symbole** (`aws_common/icon.inc`): 15 × 15 mm (US 0,6 in), `LockAspect` (nur gleichmäßig skalierbar),
  Name darunter, vier Verbindungspunkte auf den Seitenmitten. Keine Designfarben: Die Farben stehen fest
  im Master, Designs ändern sie nicht (`stencils/aws/design`).
- **Gruppenrahmen** (`aws_common/frame.inc`): Container wie der Teamrahmen (JD28), Rahmen und Name in der
  Farbe der AWS-Gruppe (aus dem Gruppensymbol gelesen; Verfügbarkeitszone, Sicherheitsgruppe und
  allgemeine Gruppe ohne Symbol), Region, Verfügbarkeitszone, Auto Scaling und allgemeine Gruppe
  gestrichelt, Subnetze mit heller Fläche. Das Gruppensymbol ist das Teil `Icon` (8 mm, oben links,
  unverändert), `DisplayMode 1` (Fläche hinter dem Symbol), `ObjType 4`.
- **Laden:** Die App liest die AWS-Schablonen erst, wenn eine geöffnet wird oder die Suche zum ersten
  Mal etwas sucht (`stencils.rs`, `AWS`), nicht beim Start.
- Vorlage: `templates/aws` (VL-54 AWS-Architektur, Startdiagramm „Beispiel: Webanwendung“ mit
  verschachtelten Rahmen).
- Prüfen: `diagramiotest --check --only stencils/aws` (u. a. jedes Symbol gegen sein SVG, gezeichnet von
  `lib/img_svg`); Probeblatt `--write-jd32-probe DIR`, Visio-Gegenprobe `--write-jd32-gegenprobe DIR`.

## Architektur: C4-Modell und Kubernetes (JD34)

Zwei Schablonen der Kategorie `software`: `c4` „C4-Modell“ (SH-E02) und `kubernetes` „Kubernetes“ (SH-E01).
Die Master schreiben `make_c4.py` und `make_kubernetes.py` (nach einer Änderung dort aufrufen und das Ergebnis
committen, die `.master`-Dateien nicht von Hand ändern).

- **C4** (Simon Browns offene Methode, eigene Zeichnung): Person, Softwaresystem, Container in fünf Formen
  (Kasten, Datenbank, Warteschlange, Webbrowser, Mobile App), Komponente, Infrastrukturknoten, Beziehung,
  Systemgrenze, Containergrenze, Unternehmensgrenze, Deployment-Knoten, Diagrammtitel; dazu Externe Person und
  Externes Softwaresystem. Schnell-Shapes: die ersten sechs.
  - **Ebenen als Tönung:** Die Fläche ist Variantenfarbe 1 in der Tönung der Ebene
    (`FillForegnd = THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),User.Tint))`, Person −30, System 0,
    Container 30, Komponente 60, Infrastrukturknoten 75), die Linie 35 dunkler; die Schrift hell auf dunklen,
    dunkel auf hellen Flächen (`THEMEVAL("Light")`/`"Dark"`). **Extern** (`Prop.External`, Kontextmenü
    „Extern“ mit Häkchen) nimmt Variantenfarbe 7 (`QuickStyleFillColor = IF(Prop.External,106,100)`).
  - **Text:** Name fett (Zeile 0 von `[Character]`, 10 pt) über Art in Klammern und Beschreibung
    (`{cp 1}`, 8 pt): `Name\n{cp 1}[Container: Technologie]\nBeschreibung`.
  - **Formen:** Wo zwei Flächen aneinanderstoßen (Deckel der Datenbank, Ende der Warteschlange, Titelleiste des
    Browsers), trennt sie eine Fuge von 1 mm; kleine Teile (Knöpfe, Adressfeld, Lautsprecher) sind Löcher.
  - **Grenzen und Deployment-Knoten:** Container (JD10) als reine Linien-Shapes (`style: Connector`,
    QuickStyleType 3, Linie 2 der Verbinder-Liste in Variantenfarbe 7, `ObjType 4`), Grenzen gestrichelt; Name
    und Art unten links (`JFD_HeadingEdge "Bottom"`). Die Kopfzeile ist zugleich ein Teil `[Part Heading]` mit
    `msvStructureType "Heading"` und `msvSDContainerHeadingEdge "Top"` (die Innenseite oben): Visio passt einen
    Container an Mitglieder und Kopf-Teil an; ohne ihn legte es beim Anpassen und bei `AddMember` Mitglieder auf
    den Namen (Visio-Gegenprobe JD34).
  - **Beziehung:** dynamischer Verbinder (`ObjType 2`), gestrichelt (`LinePattern 2`), Spitze 13 am Ende;
    Text Beschreibung über `[Technologie]`.
- **Kubernetes** (Originale, Entscheidung des Nutzers 2026-12-04): die Symbole von github.com/kubernetes/community
  (`icons/`, Apache-2.0; Lizenz, Namensnennung, Quelle und Prüfsummen in `k8s_common/README.md` und
  `manifest.txt`, die SVG-Dateien byte-gleich, `.gitattributes` `-text`). Reihenfolge: die sechs häufigsten
  Ressourcen (Schnell-Shapes), die Rahmen, die übrigen Ressourcen, Infrastruktur, Komponenten, Helm-Chart.
  - **Symbole** (`k8s_common/icon.inc`, wie JD32s AWS-Symbole): 15 mm breit, die Höhe im Seitenverhältnis der
    viewBox, `LockAspect`; keine Designfarben (das Kubernetes-Blau gehört zum Symbol), `LockThemeEffects 1` und
    `ShdwPattern 0` (ein Design von Visio gab fremden Symbolen sonst einen Schatten). Die Namensnennung steht als
    `notice:` in `stencil.txt` (Dokumenteigenschaft „Kommentare“, Datei › Info). Der Name steht darunter
    (Textblock 50 mm breit: `CustomResourceDefinition` ohne Umbruch im Wort).
  - **Komponenten** (kube-apiserver, kube-scheduler, kube-controller-manager, cloud-controller-manager, kubelet,
    kube-proxy): im Satz gibt es sie nur mit einer Kurzbeschriftung als SVG-Text; `<name>-nolabel.svg` ist das
    Symbol ohne sie (Vermerk in der Datei), der volle Name steht darunter.
  - **Helm-Chart:** eigene Zeichnung auf dem Siebeneck von `pod.svg` (offenes Paket mit Blatt), nicht das
    Helm-Logo.
  - **Rahmen** Cluster, Namespace (gestrichelt), Knoten (`k8s_common/frame.inc`): Container wie die C4-Grenzen,
    in Variantenfarbe 1, der Name oben links, Kopf-Teil mit der Innenseite unten.
- Vorlage: `templates/c4` (C4-Architektur, Startdiagramme Systemkontext und Container), geschrieben von
  `templates/make_arch_templates.py`.
- Prüfen: `diagramiotest --check --only stencils/architecture`; Probeblatt `--write-jd34a-probe DIR` (Seite 1
  C4, Seite 2 Kubernetes), Visio-Gegenprobe `--write-jd34a-gegenprobe DIR`.

## Gebäude und Netz (JD34)

Drei eigene Kategorien aus FEATURES 4.14: `smart_home` (SH-E05 Smart Home und Gebäudeautomation, 34 Master) und
`net_docs` (SH-E13 Netzwerk-Dokumentation im JFNetworker-Stil, 21) in der Kategorie `network`, `escape_plan` (SH-E08
Flucht- und Rettungspläne, 32) in `maps`. Die Master schreiben `make_smart_home.py`, `make_escape_plan.py` und `make_net_docs.py` mit den
Hilfen aus `plans_common.py` (nach einer Änderung dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von
Hand ändern); gemeinsame Abschnitte der Geräte in `sh_common/device.inc`.

- **Smart Home:** herstellerneutral; KNX, Zigbee, Thread und Matter nur als Namen der Techniken, keine Logos. Geräte sind
  Symbole des gemeinsamen Satzes (`../symbols/building/`, Raster 64 x 48 wie `network/`) in 24 x 18 mm mit dem Namen und
  der physischen Adresse (Feld aus `Prop.Address`) darunter; der Farbton nennt die Rolle: Sensoren Petrol, Aktoren Ocker,
  Systemgeräte und Gateways Netzwerk-Blau. Bereiche und Linien sind Container (JD10) mit einem Band, das Adresse und Namen
  aus den Shape-Daten zeigt. Die Busleitung ist ein dynamischer Verbinder im Grün des Buskabels (eine Konvention, fest),
  Funkverbindungen sind gestrichelt, ihr Protokoll (Shape-Daten und Kontextmenü) wählt das Muster. Der Name unter einem
  Gerät nimmt wie die Arbeitsfluss-Symbole (JD27) die Linien-Formatvorlage `Connector` und Schriftmatrix 100: im Design
  Kontrast bliebe er sonst weiß auf weißer Seite. Gruppenadresse: ein Schild „Haupt/Mittel/Unter“ aus den Shape-Daten.
- **Flucht- und Rettungspläne** nach der Systematik von DIN ISO 23601: Plankopf, Rettungswege (Flächen in echter Größe,
  erster und zweiter Rettungsweg), Fluchtrichtung (Pfeil nach der Art von ISO 3864-3), Standort, Treppe und Aufzug in echter
  Größe, Legende, Hinweise für Brand und Unfälle, Übersichtsplan mit Planausschnitt, Planangaben (Felder aus den
  Dateieigenschaften und Shape-Daten). Die Zeichen sind Papiergröße 10 mm (mindestens 7 mm nach der Norm); alle festen
  Längen in Papiermaß-Mastern rechnen mit `User.S`, die Schrift des Plankopfs mit `Height/User.S`. **Eigene Piktogramme**
  (Entscheidung des Nutzers, JD31 und JD34): keine Nachzeichnung der Grafiken von ISO 7010; Formen und Sicherheitsfarben
  nach ISO 3864-1 (Rettungszeichen weiß auf Grün `#237F52`, Brandschutzzeichen weiß auf Rot `#C1121C`, fest, weil die Farbe
  die Bedeutung ist). DIN ISO 23601 verlangt Zeichen nach ISO 7010 (5 k): ein Plan aus diesen Shapes folgt der Systematik
  der Norm, seine Zeichen sind eigene. Die Richtungsangabe dreht nur ihren Pfeil (`Prop.Direction`, acht Richtungen,
  Kontextmenü), das Feld bleibt gerade; der Planausschnitt ist schraffiert auf durchsichtigem Grund (begründete Durchsicht:
  der Grundriss darunter bleibt sichtbar).
- **Netzwerk-Dokumentation:** Patchfelder und Switch sind Gruppen: Front, Ohren, je Port ein Teil `P<k>` (Buchse, Nummer
  als Feld, Shape-Daten des Ports) und ein Teil `L<k>` (Beschriftung: das Ziel des Ports um 90° gedreht, ein Balken in der
  Farbe des Status). Teile tragen keine übersetzten Zellen: Bezeichnung, QuickInfo und Listen ihrer Shape-Daten sind Formeln
  auf übersetzte `User`-Zellen des Master-Shapes (`Label = Sheet.1!User.LTarget`). Die Ports haben dieselbe Teilung in
  Patchfeld und Switch (Sechsergruppen); die Beschriftung liegt über oder unter der Front (`Prop.Labels`), Buchse und Nummer
  tauschen mit ihr die Seite, so kreuzt kein Patchkabel eine Nummer. Je Port ein Verbindungspunkt an der Buchse. Listenwerte
  übersetzt Visio nicht: Status, Beschriftungsseite und Kabelart werden deshalb in den Listen aller fünf Sprachen gesucht
  (ein „Belegt“ zeigt auch in einer französischen Zeichnung den Balken). Das LWL-Patchfeld hat LC-Duplex-Kupplungen
  (Standard 12 Ports), dazu ein einzelner Port mit Daten, die Datendose (A und B) für Grundrisse, PoE-Injektor und
  PoE-Kennzeichnung.
  VLAN-, Subnetz- und Zonenbereiche sind Container mit einem Band aus den Shape-Daten in der Variantenfarbe `Prop.Color`.
  Kabel sind dynamische Verbinder, deren Art (Shape-Daten, Kontextmenü) Farbe, Muster und Stärke wie JFNetworker setzt (fest:
  die Farbe nennt die Art). Die WLAN-Ausleuchtung ist maßstäblich (Masterseite 1:50, drei Ringe um den Radius).
- **Was Visio anders liest** (Visio-Gegenprobe JD34): Buchstaben in Formatbildern sind dort Codes („0 W“ zeigte „106 “);
  Einheiten stehen außerhalb des Felds.
- Vorlagen: `templates/escape_plan`, `templates/smart_home`, `templates/net_docs`, geschrieben von
  `templates/make_building_templates.py`; die Portbelegung im Startdiagramm über `Sub.<n>.Prop.<Zeile>`.
- Prüfen: `diagramiotest --check --only stencils/building`; Ansicht `diagramiotest --write-jd34-overview DIR`
  (`<ordner>-alle.png`, `-alle-kontrast.png`), Probeblatt `--write-jd34-probe DIR`, Visio-Gegenprobe
  `--write-jd34-gegenprobe DIR`.

## Drahtmodelle und Websites (JD39)

Fünfzehn Schablonen, geschrieben von `make_wireframe.py` aus den Modulen `wf_*.py` (nach einer Änderung dort aufrufen
und das Ergebnis committen, die `.master`-, `.svg`- und `stencil.txt`-Dateien nicht von Hand ändern;
`make_wireframe.py ORDNER …` schreibt nur diese Ordner). Kategorie `wireframe` (Software und Datenbank › Drahtmodell):
`wf_icons` (SH-228), `wf_pointers` (SH-229), `wf_mobile_containers` (SH-230), `wf_mobile_media` (SH-231),
`wf_mobile_nav` (SH-232), `wf_mobile_controls` (SH-233), `wf_mobile_text` (SH-234), `wf_media_icons` (SH-235),
`wf_web_nav` (SH-236), `wf_web_containers` (SH-237), `wf_web_media` (SH-238), `wf_web_controls` (SH-239),
`wf_web_text` (SH-240); Kategorie `website` (› Webdiagramm): `web_concept` (SH-261), `web_sitemap` (SH-262). Die App
liest beide Kategorien erst, wenn eine Schablone geöffnet wird oder die Suche sucht (wie AWS).

- **Look „Handstrich“** (vom Nutzer mit dem Probeblatt abgenommen, 2026-12-05): Kästen sind eine Fläche mit leicht
  gebogenen Kanten und darüber vier Striche entlang derselben Bögen, die an manchen Ecken überstehen
  (`wf_common.box`). Feste Graustufen (`INK`, `LINE`, `MID`, `SOFT`, `PALE`, `WHITE`, `DARK`), gegen Designs gesperrt
  (`LockThemeColors`, `LockThemeEffects`, `ShdwPattern 0`): begründete Ausnahme von „keine festen Farben“, weil ein
  Drahtmodell Struktur zeigt, kein Erscheinungsbild. Die Schrift kommt aus dem Design (NetLab: die NetLab-Schrift),
  Größen fest je Textart (8 pt, Überschriften fett, Kleingedrucktes 7 pt, Titel 16 pt).
- **Pixel:** 1 px = 0,2 mm (US 0,008 in); jedes Master und jedes Teil hat `User.P` = ein Pixel, die Geometrie rechnet in
  Anteilen der Größe und Vielfachen von `User.P` (ein Kontrollkästchen bleibt 16 px, wenn seine Beschriftung wächst).
  Ein Telefon mit 360 × 640 px ist 72 × 128 mm, ein Browser mit 1280 × 800 px passt auf A4 quer.
- **Zustände** über Shape-Daten und Kontextmenü wie JD27 (Liste `Prop.<X>` mit `Format` in fünf Sprachen, Wert
  `INDEX(k,Format)`, je Eintrag eine `[Actions]`-Zeile mit `FlyoutChild` und `Checked`; Schalter als Zeile mit
  `SETF(…,NOT(…))`): Darstellung der Schaltfläche, Zustand von Kontrollkästchen und Feldern, Ein/Aus, Aufgeklappt,
  geöffneter Abschnitt, Art des Seitenelements, Marke des Akkordeons.
- **Leisten aus Teilen** (`wf_controls.bar`, Mechanik von JD26): Registerkarten, Menüs, Brotkrumen, Seitenzahlen,
  Seitenpunkte, Assistent, Optionsfeld- und Kontrollkästchengruppen, Kategorien, Kontextmenü, Strukturliste.
  `Prop.Count` sagt, wie viele Teile sichtbar sind (Teile darüber liegen auf dem letzten, ohne Linie und Text),
  `Prop.Active` welches aktiv ist (Kontextmenü mit `Disabled` über der Anzahl). Waagrechte Leisten sind Anzahl ×
  Elementbreite breit, `SETATREF` schickt ein Strecken in die Elementbreite, der gelbe Steuerpunkt rechts fügt Elemente
  hinzu; senkrechte wachsen nach unten (Pin oben). Jedes Element ist ein Teil mit eigenem Text (zweiter Klick).
- **Werte über Steuerpunkte:** Schieberegler, Bereichsregler, Statusanzeige, Bildlaufleiste schreiben ihren Wert per
  `SETATREF(Prop.<X>,SETATREFEVAL(…))` (wie JD26s Stufendiagramm); angezeigte Zahlen sind Textfelder (`{fld 0}`).
- **Rahmen und Container** (JD10): Telefon- und Tablet-Bildschirm, Telefon, Browser sind Container fester Größe
  (`msvSDContainerResize 0`), Container, Fenster, Dialog, Gruppe und Siteübersichtsrahmen wachsen mit (1). Die Größe
  der Bildschirme und des Browsers wählt das Kontextmenü (Bildschirmgröße › 320 × 480 … 1920 × 1080): die Zeilen
  schreiben Breite und Höhe als Formel aus `User.P` (`SETF(GETREF(Width),"User.P*360")`, beide Maßsysteme gleich),
  Querformat tauscht sie. Der Kopf des Browsers (76 px) ist die Kopfzeile des Containers, sein Text die Adresse.
- **Spalten aus Text** (Kalender, Bildschirmtastatur): ein Text mit Tabulatoren, `DefaultTabStop` = Spaltenbreite; ein
  Text darf nicht mit einem Tabulator beginnen (das Quellformat kürzt Werte an den Enden). Die Tastatur folgt ihrer
  Größe (alles in Anteilen), das Tastenbild folgt der Sprache (QWERTZ, QWERTY, AZERTY).
- **Symbole** (`wf_icons_ui.py`, `wf_icons_media.py`, `wf_icons_site.py`, Helfer `wf_icons.py`): eigene SVG-Zeichnungen
  allgemein üblicher Motive im Raster 24 (Gesten 48), Striche 1,5 mit runden Enden, Zeiger weiß mit dunklem Umriss; keine
  Firmen- oder Produktlogos. Größe 32 px (Gesten 64, Websiteübersicht 48), der Name darunter (leer bis zum Tippen; die
  Websiteübersicht nennt Datei oder Adresse).
- **Kopien:** Wo Visio dieselben Shapes in Mobil- und Web-Schablonen hat, schreibt dieselbe Funktion dieselbe Datei in
  beide Ordner (gleicher NameU; die UniqueID vergibt das Bauwerkzeug je Schablone).
- **Website-Flüsse:** dynamische Verbinder, gestrichelt, Pfeil 13 am Ende bzw. an beiden Enden.
- Prüfen: `diagramiotest --check --only stencils/wireframe` (beide Fassungen, fünf Sprachen, Engine, jedes Master auf
  Französisch abgelegt, Kopien gleich, jede Kontextmenüzeile ändert die Zeichnung, Leisten, Rahmen, Regler, Akkordeon,
  Mitgliedschaft); Ansicht `diagramiotest --write-jd39-overview DIR`, Probeblatt `--write-jd39-probe DIR`,
  Visio-Gegenprobe `--write-jd39-gegenprobe DIR`.
## Geschäftsprozess (JD36)

Neun Schablonen der Kategorie `business` (FEATURES 4.5, P3): `audit` (SH-035 Auditdiagramm), `fault_tree` (SH-037
Fehlerstrukturanalyse), `six_sigma_flow` (SH-040), `house_of_quality` (SH-042), `tqm` (SH-043), `value_stream`
(SH-044 Wertstrom) und die Symbol-Schablonen `workflow_diagram` (SH-034 Arbeitsflussdiagramm), `itil` (SH-038) und
`compliance` (SH-039, in Visio „Kompatibilität“). Die Master schreiben `make_audit.py`, `make_fault_tree.py`,
`make_six_sigma.py`, `make_house_of_quality.py`, `make_tqm.py`, `make_value_stream.py` und `make_bp_symbols.py`
(aus `<ordner>/symbols.txt`), gemeinsame Hilfen in `bp_common.py` (auf `plans_common.py`: Master mit je einem
User-, Property- und Actions-Abschnitt, Teile, Typwahl und Schalter, die Rezepte unten); nach einer Änderung dort
aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von Hand ändern.

- **Normsymbole** (F2): die Grundsymbole des Audits nach ISO 5807 in 36 x 24 mm wie das Standardflussdiagramm,
  die Ereignisse und Gatter des Fehlerbaums nach IEC 61025, die Arbeitsablaufsymbole der TQM-Diagramme nach ASME,
  die Wertstrom-Notation (Lean, de facto). Wo keine Norm ein Zeichen hat (Ablage, Disketten, Querverweis), steht
  „eigene Darstellung“ im Kopfkommentar.
- **Prüfmarke** (Audit): die Arbeitssymbole sind Gruppen wie BPMN (JD27): Body zeichnet die Normform im Design,
  Ink die Marke oben rechts (✓ geprüft, ✗ Abweichung, ! Hinweis) in der Linienfarbe von Body, in Designs ohne
  Shape-Linien in seiner Schriftfarbe. Die Marke ist Shape-Daten-Liste und Kontextmenü (`Prop.Mark`, Typwahl wie
  JD27); „Markierter Vorgang“ und „Markiertes Dokument“ kommen mit ✓.
- **Gatter** (Fehlerbaum): UND, ODER, Exklusiv-ODER und k-aus-n gibt es auch als Rechteck nach IEC 60617-12
  (Kontextmenü „Form“, das Zeichen &, ≥1, =1, ≥k im Teil `Q`); k und n stehen in den Shape-Daten (`Prop.K`,
  `Prop.N`). Die Kennung eines Gatters (G1) steht rechts daneben, beim Sperrgatter links (rechts klebt die
  Bedingung). Ausgang oben, alle Eingänge unten in einem Punkt; die Vorlage verlegt die Verbindungen als Baum
  (`RouteStyle 3`).
- **House of Quality:** ein Mechanismus für alle Raster, der aus JD26 („Anzahl aus Shape-Daten“), kein neuer:
  `Prop.Rows`, `Prop.Columns` (`User.N`, `User.M`), die Zellgröße folgt der Größe des Shapes (`User.C`, `User.R`,
  mindestens 2 mm); jede Textzelle (Anforderung, Gewicht, Merkmal, Zielwert, Bedeutung) ist ein Teil, über der
  Zahl `HideText`, Linien über der Zahl liegen auf dem Rand (ein Abschnitt für alle Linien). Das Dach zieht von
  jeder Spaltengrenze eine Linie nach rechts und links oben bis zu seinen Kanten, gleich wie hoch es ist.
  Bänder in einer hellen Tönung von Variantenfarbe 1, Linien und Schrift aus der Verbinder-Liste: in jedem Design
  gleich. Die Teile der Komplett-Fassung: `Back`, `Roof`, `R1`…`R10`, `W1`…`W10`, `WH`, `C1`…`C10`, `T1`/`I1`…
  `T10`/`I10`, `TH`, `IH`, `Lines`. Bewertung (● ○ △, Gewicht 9, 3, 1 in `User.Weight`) und Korrelation (++ + − −−)
  sind kleine Shapes mit Typwahl, die in die Zellen und Rauten gelegt werden. Die Tabellen- und Listenmechanik
  (JD10, JD19) trägt nicht: Zeilen einer Liste kennen keine Spalten, die Berichtstabelle entsteht per Code.
- **Wertstrom:** Zahlen aus Shape-Daten als Felder (Bediener, Zykluszeit, Rüstzeit, Verfügbarkeit, Schichten,
  Menge, Liegezeit, Bearbeitungszeit); der Schiebepfeil hat Streifen von etwa 2 mm, ihre Zahl folgt der Länge (bis
  30, Löcher nach der Gerade-Ungerade-Regel). Farben mit Bedeutung als Variantenfarben: Bestand 3 (Ocker), Kaizen 4
  (Ziegel), Kanban 2 (Petrol), Firmen und Lkw 7 (Schiefer).
- **Symbole** (`make_bp_symbols.py`): Raster 64 x 48 wie die Arbeitsfluss-Symbole (JD27, `workflow_common/icon.inc`),
  je Schablone ein Farbton: Arbeitsfluss `#4F7396`, ITIL `#6A6390`, Compliance `#A65A4A`. `copy:` übernimmt einen
  Master einer anderen Schablone mit seinem NameU (die Abteilungen aus SH-009), `svg:` eine Zeichnung einer anderen
  Schablone; in anderem Farbton schreibt der Generator sie als `<datei>.svg` mit `<desc>`-Vermerk in den Ordner.
- **Kopien:** SH-040 sind die 14 Master des Standardflussdiagramms (`bp_common.Copy`, gleicher NameU); die
  Seitenverweise im Audit und Verbinder und Seitenverweise im Arbeitsfluss ebenso.
- Vorlagen: `templates/audit` (VL-33 mit dem EPK-Diagramm), `fault_tree` (VL-34), `itil` (VL-35), `six_sigma` und
  `tqm` (VL-36), `value_stream` (VL-37, A3), geschrieben von `templates/make_bp_templates.py`.
- Prüfen: `diagramiotest --check --only stencils/bp`; Ansicht `--write-jd36-overview DIR`, Probeblatt
  `--write-jd36-probe DIR`, Visio-Gegenprobe `--write-jd36-gegenprobe DIR`; JFDiagrammer `bp_templates.uis`.

## 3D und Perspektive (JD37)

Ein gemeinsamer 3D-Stil für alle 3D-Schablonen (Probeblatt vom Nutzer abgenommen, 2026-12-05): eigene Zeichnungen in
schräger Ansicht (Vorderseite in wahrer Form, Tiefe nach rechts oben unter 45°), Licht von links oben, die Flächen in
Tönen einer Designfarbe.

- **3D-Blöcke** (`blocks_3d`, SH-001) und **Perspektivische Blöcke** (`blocks_perspective`, SH-005), Kategorie
  `general`, geschrieben von `make_blocks3d.py` (nach einer Änderung dort aufrufen und das Ergebnis committen, die
  `.master` nicht von Hand ändern). Ein Körper ist eine Gruppe: je Kante der Vorderseite ein Teil mit der Seitenfläche
  (das Viereck zwischen der Kante und ihr nach hinten versetzt), dann die Vorderseite; der Text gehört der Gruppe. Eine
  Seitenfläche zeigt sich (`NoShow`), wenn der Betrachter sie sieht: ihre äußere Normale zeigt in Richtung des
  Tiefenvektors bzw. der Fluchtpunkt liegt auf ihrer Außenseite. Reihenfolge: Schaft vor Spitze, Schaftende zuletzt,
  Innenflächen eines Rahmens vor den Außenflächen. Töne: `GUARD(TINT/SHADE(Sheet.1!FillForegnd, n))` nach der Lage der
  Fläche (oben hell, links etwas heller, rechts dunkler, unten am dunkelsten); die Vorderseite nimmt die Füllung der
  Gruppe. Design und eine Füllfarbe der Gruppe färben den ganzen Körper.
  - 3D-Blöcke: der Steuerpunkt `Depth` sitzt in der Mitte der hinteren Fläche (`XCon`/`YCon` 3: Abstand zur Mitte);
    sein Abstand zur Mitte mal 2 ist der Tiefenvektor (`User.DX`, `User.DY`, je höchstens 60 % der Größe); die
    Vorderseite ist der Rest des Kastens (`User.OX`, `OY`, `FW`, `FH`). „Offene“ Pfeile haben keine Fläche am
    Schaftende. Kreis: Vorder- und hintere Ellipse, dazwischen die Hülle aus den gemeinsamen Tangenten (auf dem Kreis
    gerechnet, den die Ellipsen mit y × Breite/Höhe werden) als eine Fläche mit dem fernen Bogen (`EllipticalArcTo`):
    zwei Abschnitte würde Visio nach der Gerade-Ungerade-Regel füllen.
  - Perspektivische Blöcke: der Kasten ist die Vorderseite, die Geometrie reicht darüber hinaus. Der Steuerpunkt
    `VanishingPoint` (`CanGlue TRUE`) ist der Fluchtpunkt; jeder hintere Punkt liegt auf der Linie zu ihm bei
    `Prop.Depth` % (2–95, Shape-Daten „Tiefe in %“). Der Master **Fluchtpunkt** (`Vanishing point`, ein Kreuz, nicht
    gedruckt, `NonPrinting`) hat einen Verbindungspunkt „nach innen“; klebt man den Fluchtpunkt-Steuerpunkt eines
    Blocks daran, steht dort `LOC(PNT(Sheet.N!Connections.X1,…))` (wie Visio), und verschiebt man ihn, folgen alle
    Blöcke, die an ihm kleben. Der Steuerpunkt `Depth` sitzt an der Stelle, an die die Mitte nach hinten rückt;
    Ziehen schreibt über `SETATREF(Prop.Depth, SETATREFEVAL(…))` den neuen Anteil, entlang der längeren Achse der
    Linie zum Fluchtpunkt (die andere behält ihn). Loch: in der Öffnung die fernen Innenwände und der Boden, auf die
    Öffnung beschnitten (`MIN`/`MAX` der hinteren Punkte). Drahtmodell 2: verdeckte Kanten gestrichelt (ein eigenes
    Teil). 1D-Pfeile: Doppelpfeile als 1D-Shapes mit `QuickStyleType 2`.
- **3D-Symbole** (Abteilungen, Arbeitsfluss-Objekte und -Schritte, die Netzwerkschablonen), geschrieben von
  `make_3d.py` aus `<ordner>/symbols3d.txt` (Format im Kopf des Skripts). Grafiken: Netzwerk im gemeinsamen Satz
  (`../symbols/network3d/`, siehe `symbols/README.md`), Arbeitsfluss im Ordner selbst. Gibt es einen 2D-Master
  desselben Dings (`from:`), übernimmt der 3D-Master Namen, QuickInfo, Stichworte, Text, Einbindungen und Abschnitte,
  also dieselben Shape-Daten: Berichte und Legende zählen ihn mit; sein NameU bekommt „ 3-D“. Die Netzwerk-Server
  (`net_servers_3d`, `rack_servers_3d`) zeichnet `symbols/make_roles.py` aus den Rollen-Piktogrammen.
  - `icon3d_common/tones.inc`: Die Grafiken zeichnen mit fünf Tonfarben (screen, top, front, side, deep); jede wird eine
    Formel `GUARD(HSL(HUE(Sheet.1!FillForegnd),MIN(SAT(Sheet.1!FillForegnd),80),L))` mit fester Helligkeit L (226, 212,
    180, 134, 88). Die Füllung der Gruppe ist `THEMEGUARD(THEMEVAL(QuickStyleFillColor))`, die Variantenfarbe des
    Schnellformats: `QuickStyleType 3` (Name unter dem Symbol in der Schrift der Verbinder, dunkel auf der Seite) nähme
    sonst die Füllung der Verbinder-Liste (weiß). Je Kategorie eine Variantenfarbe wie der Farbton der 2D-Symbole:
    Netzwerk 100, WAN/Funk/Standorte 101, Sicherheit 103, Server 104, Daten 105, Endgeräte 106; Abteilungen 100,
    Objekte 101, Schritte 102. Umriss und Statuslicht bleiben fest.
  - Gemessen in Visio 16 (2026-12-05): die Töne sind dieselben wie in JFDiagrammer, `THEMEVAL(QuickStyleFillColor)`
    liefert die volle Variantenfarbe.
- **Netzwerkraumelemente** (`net_room`, SH-155): Tür, Fenster, Stuhl, Tisch als einfache Umrisse in der Linie der
  Verbinder-Liste (sichtbar auch ohne Shape-Linien), nicht maßstäblich.
- SH-152 (Netzwerk und Peripheriegeräte 3D, „nicht im Material“) ist `net_peripherals_3d`: die 3D-Fassung von SH-151,
  Ethernet, Ringnetz und Wählverbindung als Kopien. Keine Kopie der Legende: die aus SH-151 zählt die 3D-Geräte mit
  (`User.visLegendShape`), und zwei gleichnamige Legenden machten die Suche nach „Legende“ mehrdeutig.
- Vorlagen (`templates/make_3d_templates.py`): `block_perspective` (Blockdiagramm mit Perspektive), `block_3d`
  (3D-Blockdiagramm), `workflow_3d` (Arbeitsflussdiagramm 3D), `network_detailed_3d` (Detailliertes Netzwerk 3D).
- Prüfen: `diagramiotest --check --only stencils/3d`; Ansicht `--write-jd37-overview DIR`, Probeblatt
  `--write-jd37-probe DIR`, Visio-Gegenprobe `--write-jd37-gegenprobe DIR`.
## Verfahrenstechnik (JD38)

Acht Schablonen der Kategorie `process` (Weitere Shapes › Konstruktion › Verfahrenstechnik, gelesen bei Bedarf wie
Elektrotechnik; FEATURES 4.6, SH-085 bis SH-092):
`pid_vessels` „Geräte – Behälter“, `pid_pumps` „Geräte – Pumpen und Verdichter“, `pid_heat` „Geräte – Wärmeübertrager“,
`pid_instruments` „Instrumente (EMSR)“, `pid_annotations` „Prozessanmerkungen“, `pid_pipes` „Rohrleitungen“, `pid_valves`
„Armaturen und Rohrleitungsteile“, `pid_equipment` „Geräte – Maschinen und Fördertechnik“ (Visio: „Zubehör – Allgemein“, eine
Fehlübersetzung von „Equipment – General“). Die Master schreibt `make_pid.py` aus den Tabellen `pid_common/sym_*.py` (nach
einer Änderung dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von Hand ändern; `make_pid.py MODUL`
schreibt nur dessen Master). Normsymbole nach ISO 10628-2, Instrumente nach ISA 5.1 und IEC 62424, neu gezeichnet (F2);
Formen, die nicht aus dem Normtext stammen, stehen im Kopfkommentar als „Deutung“.

- **Raster und Look** wie die Elektrotechnik: Kästen in Vielfachen von 10 mm (US 25 mm je Zoll), Stutzen (Verbindungspunkte)
  im 5-mm-Raster, Richtung ins Gerät; Linien aus der Verbinder-Liste, Körper getönt, volle Normflächen im Teil `Ink`.
  Flächen, die andere überdecken (die Kugel des Kugelhahns), liegen im Teil `Cover` (getönt wie der Körper, darüber): Visio
  füllt alle Abschnitte eines Shapes nach der Gerade-Ungerade-Regel, zwei überlappende Flächen eines Shapes gäben Löcher.
  Gestrichelte Linien im Symbol sind Geometrie (`dashed`). Das Kennzeichen steht neben dem Symbol (gelber Steuerpunkt),
  bei großen Apparaten darin, aufrecht beim Drehen.
- **Rohrleitungen** sind dynamische Verbinder in der Linie der Symbole, die Hauptleitung 2 pt (begründete Ausnahme: ISO
  128, doppelt so breit wie die Nebenleitung), die Fließrichtung ein Linienende (4, gefülltes Dreieck) aus den Shape-Daten
  (`Prop.Flow`: ohne, am Ende, am Anfang), `ShapeSplittable = 1`. Ihre Enden kleben an die Stutzen.
- **Armaturen setzen sich in die Leitung** (Art `inline` im Generator): `ShapeSplit = 1` und `User.JFD_InLine`. Auf eine
  Leitung abgelegt oder gezogen teilt die App sie (CN-08, `diagram_core::autoconn::insert_inline`): die Armatur dreht sich
  längs des nächsten geraden Stücks, die Mitte ihrer Verbindungspunkte 1 (Eintritt) und 2 (Austritt) kommt auf das Stück,
  die Leitung endet am Eintritt, ihre Kopie beginnt am Austritt (statisch geklebt); sonst bewegt sich nichts. Visio teilt
  mit denselben Zellen (`Page.SplitConnector` in der Gegenprobe; Visios eigene P&ID-Shapes haben `ShapeSplit 0`, Visios
  P&ID-Vorlage `PageShapeSplit 0`), dreht die Armatur aber nicht. Beide Hälften behalten das Linienende wie in Visio.
- **Messstellen** (ISA 5.1): Kennbuchstaben und Nummer sind Shape-Daten (`Prop.Letters`, `Prop.Number`), der Text zeigt sie
  als Felder (`{fld 0}\n{fld 1}`, 7 pt). Ausführung (Gerät, Leitsystem, Rechner, SPS) und Ort (Feld, Leitwarte, örtliche
  Tafel, verdeckt) im Kontextmenü. Tippt der Nutzer auf eine Messstelle, schreibt die App die Zeilen zurück in die
  Shape-Daten und setzt die Felder wieder ein (`pid_ui.rs`). Die doppelte Messstelle zeigt die zweite Funktion im Teil
  `Right` mit eigenen Feldern.
- **Wirkungslinien** (ISA 5.1) sind dynamische Verbinder mit einem Linienmuster aus einem verborgenen Master
  (`LinePattern = USE("PID pattern …")`, Kopfzeile `line_pattern: tile`, PatternFlags 81; gemessen in Visio 16: 49 staucht
  die Marken, 113 wie bei Visios eigenen Mustern zeichnet die Linie selbst darunter, `line_pattern: over_line`). Der Master ist eine Kachel: x längs der Linie von 0 bis Width, die Linie auf halber Höhe,
  schwarz (Visio setzt die Linienfarbe ein). JFDiagrammer legt die Kacheln auf jedes gerade Stück, so viele ganze, wie am
  besten passen, gestreckt auf die Länge (`render::custom_pattern`, `tiles`); Visio legt sie ebenso, nur mit festen Längen.
  Binäre Signale zeichnet ISA 5.1-2009 wie stetige; Visios „binär“- und „2/3“-Formen haben keine eigenen Master.
- **Listen** (Armaturen-, Messstellen-, Apparate-, Rohrleitungsliste): ein Textfeld mit `User.JFD_List` = `Valve`,
  `Instrument`, `Equipment` oder `Pipe`; die App schreibt nach jedem Ablegen, Einfügen, Löschen und Tippen eine Zeile
  „Kennzeichen – Name“ je Shape der Seite, dessen `msvShapeCategories` die Art enthält, sortiert nach Kennzeichen
  (`legend.rs`, `lists`). Visio zeigt den zuletzt geschriebenen Text.
- **Beschriftungen mit Zeiger** (Leitungsfahne, Hinweis) sind Beschriftungen wie in JD10 (`msvStructureType "Callout"`,
  `Controls.Association`).
- Vorlagen: `templates/pid` (VL-42 R&I-Fließbild) und `templates/process_flow` (Verfahrensfließbild), A4 bzw. Letter quer wie
  die übrigen technischen Vorlagen (Visio: A3), geschrieben von `templates/make_pid_templates.py`.
- Prüfen: `diagramiotest --check --only stencils/pid` (Raster, Ablegen, jede Kontextmenü-Zeile, Einsetzen in die Leitung,
  Felder, Linienmuster); Ansicht `diagramiotest --write-jd38-overview DIR [--folder F]` (`<ordner>-alle.png`,
  `-alle-kontrast.png`, `-varianten.png`; mit `JFD_SOURCES_DIR=apps/JFDiagrammer` liest diagramiotest die Quellen von der
  Platte statt der eingebauten Kopie), Probeblatt `--write-jd38-probe DIR`, Visio-Gegenprobe `--write-jd38-gegenprobe DIR`.

## Maschinenbau (JD41)

Acht Schablonen der Kategorie `mechanical` (Weitere Shapes › Konstruktion › Maschinenbau, gelesen bei Bedarf wie
Elektrotechnik; FEATURES 4.6, SH-077 bis SH-084): `fluid_equipment` „Fluidtechnik – Geräte“, `fluid_valve_kit`
„Fluidtechnik – Ventilbaukasten“ (Visio: Ventilanordnung), `fluid_valves` „Fluidtechnik – Ventile“, `mech_springs` „Federn und
Lager“, `mech_tolerances` „Form- und Lagetoleranzen“ (Visio: Geometrische Bemaßungen und Toleranzen), `mech_screws`
„Schrauben und Muttern“ (Visio: Schrauben 1), `mech_screws2` „Gewindestifte, Niete, Scheiben“ (Visio: Schrauben 2),
`mech_welding` „Schweißsymbole“. Die Master schreibt `make_mech.py` aus den Tabellen `mech_common/sym_*.py` (nach einer Änderung
dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von Hand ändern; `make_mech.py MODUL` schreibt nur dessen
Master). Normsymbole neu gezeichnet (F2); Formen, die nicht aus dem Normtext stammen, stehen im Kopfkommentar als „Deutung“, die
abgedeckten Visio-Namen als „Visio: …“. Drei Familien mit je einem Helfermodul:

- **Fluidtechnik nach ISO 1219-1** (`mech_common/fluid.py`, geschrieben über `make_pid.write_master`): Raster und Look wie die
  Verfahrenstechnik (Kasten in Vielfachen von 10 mm, Anschlüsse im 5-mm-Raster mit Richtung ins Symbol, Linien aus der
  Verbinder-Liste, Körper getönt, volle Normflächen im Teil `Ink`). **Wegeventile** erzeugt `fluid.valve()` aus ihren
  Schaltstellungen: Felder 20 mm, Strömungswege als Pfeile, gesperrte Anschlüsse als T, die Anschlüsse auf dem Ruhefeld (zwei
  Stellungen: rechts, auf der Federseite; drei: das mittlere) mit 5-mm-Stummeln bis zum Kastenrand, Nummern nach ISO 5599-3
  als Strichschrift (`elec_common/strokes.py`, abschaltbar). Betätigungen links und rechts sind je eine Liste im Kontextmenü
  (Feder, Elektromagnet, Steuerdruck, vorgesteuert, Muskelkraft, Taster, Hebel, Pedal, Stößel, Rolle; mit Feder übereinander),
  je 10 mm breit; Ruhe- bzw. Mittelstellung ebenso. Die Verbindungspunkte folgen den Anschlussnummern, dann die Steueranschlüsse
  links und rechts (12/14), deren Höhe der Betätigung folgt.
  **Leitungen** sind dynamische Verbinder, deren Enden an den Anschlüssen kleben: Arbeitsleitung durchgezogen (teilbar),
  Steuer- und Leckleitung gestrichelt und die elektrische Leitung über Linienmuster-Master (`USE(...)`, PatternFlags 81, wie
  JD38s Wirkungslinien). **Teile in Leitungen** (Rückschlag-, Drossel-, Drosselrückschlagventil, Filter, Wartungseinheit …)
  setzen sich hinein (`User.JFD_InLine`, `diagram_core::autoconn::insert_inline`): Punkt 1 Eintritt links, Punkt 2 Austritt
  rechts auf der Mittellinie. Der Ventilbaukasten zeichnet wie die fertigen Ventile: Körper aus Feldern, Feldeinsätze ohne
  Umriss in Feldgröße, Betätigungen 10 x 20 mm.
- **Normteile maßstäblich nach ISO 128 und ISO 6410** (`mech_common/parts.py`, Klasse `Part`): echte Maße aus den Normtabellen
  (Sechskant ISO 4014/4017/4032, Innensechskant ISO 4762, Scheiben ISO 7089 …) für die Gewindegröße aus `Prop.Size` (M3 bis
  M24, auch als Untermenü) und die Länge aus `Prop.Length` (mm); Lager, Federn und Zahnräder aus ihren Maßen in den Shape-Daten.
  Die Tabellen sind verschachtelte `IF` über `User.I` (EVALTEXT rechnet die Engine nicht). `Width`/`Height` sind GUARD-Formeln,
  gesperrt: ein Teil ändert seine Größe über seine Daten und behält auf jeder Seite seine wirkliche Größe (2:1 zeichnet doppelt
  so groß). Sichtbare Kanten in der Linie des Shapes, Flächen getönt; dünne Linien (Gewindegrund) im Teil `Thin` mit halber
  Linienbreite, Mittellinien strichpunktiert im Teil `Axis` 2 mm über den Umriss, Wälzkörper über den Ringen im Teil `Cover`.
  Schrauben liegen waagrecht, Kopf links; Draufsichten sind eigene Master. Die US-Fassung behält die metrischen Größen.
- **Zeichnungsangaben in Papiermaß** (`mech_common/annot.py`, Klasse `Annot`): Längen in `User.U` (1 mm bzw. 0,04 in mal
  `ThePage!DrawingScale/ThePage!PageScale`), Text 10 pt, Rahmen 7 mm hoch (ISO 1101: doppelte Schrifthöhe). Werte aus den
  Shape-Daten stehen als Textfelder in Teilen (`text_part`; ein Teil mit Feldtext hat eine unsichtbare eigene Geometrie);
  Werte mit Dezimalzeichen stehen je Sprache in den Shape-Daten (`Value.de` … über `JFD_Tr`). **Toleranzrahmen** (ISO 1101):
  Toleranzart (14 als Zeichnung), Ø, Wert, eingekreistes Zusatzzeichen, bis zu drei Bezüge – eine Bezugszelle nur, wenn ihr
  Buchstabe nicht leer ist, die Wertzelle so breit wie ihr Text; die Hinweislinie verlässt den Rahmen waagrecht an der Seite
  zum gelben Punkt und knickt zum Element ab, volle Pfeilspitze. **Bezug** (ISO 5459): Buchstabe im Rahmen, Dreieck am gelben
  Punkt, die Spitze zum Rahmen. **Schweißangabe** (ISO 2553, System A): Bezugslinie, gestrichelte Kennlinie darunter,
  Pfeillinie zum gelben Punkt, Nahtsymbol auf der Pfeilseite (über der Volllinie), der Gegenseite (unter der Strichlinie) oder
  beidseitig, Nahtmaß links, Länge rechts, Gabel mit Prozess, Ringsum-Kreis und Fähnchen am Knick.
- Vorlagen: `templates/mech_parts` (Teile und Baugruppen) und `templates/fluid_power` (Fluidtechnik), VL-41, geschrieben von
  `templates/make_mech_templates.py`.
- Prüfen: `diagramiotest --check --only stencils/mech` (Bauen, Raster der Fluidtechnik, Ablegen, jede Kontextmenü-Zeile,
  Einsetzen in die Leitung, Kleben, Größen aus den Normtabellen, Textfelder); Ansicht `diagramiotest --write-jd41-overview DIR
  [--folder F]` (`<ordner>-alle.png`, `-alle-kontrast.png`, `-varianten.png`; mit `JFD_SOURCES_DIR=apps/JFDiagrammer` die
  Quellen von der Platte), Probeblatt `--write-jd41-probe DIR`, Visio-Gegenprobe `--write-jd41-gegenprobe DIR`.

## Software (JD42)

Zwölf Schablonen der Kategorie `sw` (Weitere Shapes › Software und Datenbank › Software, gelesen bei Bedarf wie die
Drahtmodelle; FEATURES 4.2, SH-241 bis SH-250, SH-259, SH-260; die UML-Schablonen derselben Gruppe sind JD29s):
`sw_symbols` „Allgemeine Symbole (Software)“, `sw_com_ole` „COM und OLE“, `sw_cursors` „Cursor“, `sw_dfd` „Datenfluss
(Yourdon/DeMarco)“, `sw_dialogs` „Dialoge“, `sw_gane_sarson` „Datenfluss (Gane-Sarson)“, `sw_memory` „Speicherobjekte“,
`sw_structure` „Strukturdiagramm“ (Visio: „Sprachebenen-Shapes“), `sw_controls` „Steuerelemente“, `sw_toolbars`
„Symbolleisten“, `sw_enterprise` „Unternehmensanwendung“, `sw_media` „Web- und Mediensymbole (Software)“. Die Master
schreibt `make_software.py` aus den Modulen `sw_icons.py`, `sw_dfd.py`, `sw_ui.py`, `sw_struct.py`, `sw_com.py`,
`sw_memory.py`, `sw_enterprise.py` (Helfer `sw_common.py`, `sw_parts.py`; nach einer Änderung dort aufrufen und das
Ergebnis committen, die `.master`-, `.svg`- und `stencil.txt`-Dateien nicht von Hand ändern; `make_software.py ORDNER …`
schreibt nur diese Ordner). Jeder Master-Kommentar nennt Visios Namen („Visio: …“) oder sagt, dass Visio keinen hat.

- **Mit JD39 geteilt:** `wf_common.py` (Master, Teile, Shape-Daten, Kontextmenüs, Pixel), die Leisten aus Teilen
  (`wf_controls.bar`), die Steuerpunkte für Werte und die Zeichnungen der Symbole und Mauszeiger, deren Motiv gleich ist
  (`wf_icons_ui.py`, `wf_icons_media.py`); Kontrollkästchen, Optionsfeld, Textfeld und Dropdown sind JD39s Master mit
  klaren Kanten. NameU und Dateien sind eigene („Back symbol“, „Cursor select“, „Windows check box“), die Prüfung
  `stencils/sw/names` hält sie von allen anderen Schablonen fern.
- **Notationen** (F2, normgerecht im NetLab-Stil: Formatvorlage `Normal`, 5-mm-Raster): Datenfluss nach Yourdon/DeMarco
  (Prozess als Kreis, Mehrfachprozess, externe Einheit, Speicher zwischen zwei Linien, Objekt, gebogene Flüsse
  `ConLineRouteExt 2`, Dialogfluss, Schleife; dazu Zustandsübergangsdiagramm und Entitäten der strukturierten Analyse und
  Ward/Mellors Steuerprozess, Ereignisspeicher, Steuerfluss), nach Gane-Sarson (abgerundeter Prozess mit Nummer im
  Kopfband und Ort im Fußband, externe Einheit mit doppelter Kante, offener Speicher mit Kennung, Kopie-Marke im
  Kontextmenü, Flüsse mit rechten Winkeln) und Strukturdiagramm nach Yourdon/Constantine (Modul, Bibliotheksmodul,
  Transaktionszentrum, Informationscluster, eingebettetes Modul, Aufruf, bedingter Aufruf, Sprung, Daten- und
  Steuerkoppel, Wiederholung, Kommentarklammer).
- **Nummer und Name als Feldtext:** Prozesse und Gane-Sarson-Speicher tragen `Prop.Number` und `Prop.Name`, der Text
  zeigt sie als Felder (`{fld 0}\n{fld 1}`, beim Gane-Sarson-Prozess die Nummer im Teil `Id`). `User.JFD_TextProps` nennt
  die Zeilen in der Reihenfolge der Felder; tippt der Nutzer darüber, schreibt die App die Zeilen zurück (zwei Zeilen:
  Nummer und Name, eine Zeile: der Name) und setzt die Felder wieder ein (App `software_ui.rs`, aus `edit_text.rs`).
  Ein Teil schreibt in die Zeilen seiner Gruppe.
- **Linien auf einer Fläche** (Bänder, Trennlinien, innere Ränder, die Kante zwischen zwei Kreisen) sind Teile mit der
  Linie der Verbinder-Liste (`sw_common.line_part`, weiß in Kontrast wie JD29s Listenköpfe); eine Gruppe mit eigener
  Fläche und solchen Teilen hat `DisplayMode 1`, eine Gruppe ohne Fläche mit gefüllten Teilen behält 2 (ihr Text liegt vorn).
- **Windows-artige Oberflächen** (Dialoge, Steuerelemente, Symbolleisten; vom Nutzer mit dem Probeblatt abgenommen,
  2026-12-06): JD39s Pixel und Mechanik mit klaren Kanten, feste Graustufen gegen Designs gesperrt (begründete Ausnahme
  wie die Drahtmodelle) und ein Akzent in der Variantenfarbe des Designs (`THEMEVAL(QuickStyleFillColor)`, ohne Design
  NetLab-Blau): Titelleiste, Auswahl, Standardschaltfläche, gefüllte Teile. Fenster und Dialog sind Container (JD10),
  ihre Fläche ein Teil, damit der Titel weiß auf der Titelleiste vorn liegt.
- **Formatmarken `{cp N}` in Textreihenfolge** (Visio-Gegenprobe 2026-12-06): Visio 16 gibt jedem Lauf eine eigene Zeile
  von `[Character]`; nennen zwei Läufe dieselbe Zeile, bekommt sie nur einer, und die übrigen Läufe verrutschen (im
  Monatskalender war 30 schwarz und 31 grau). Läufe deshalb `{cp 0}`, `{cp 1}`, `{cp 2}` … der Reihe nach, gleiche
  Formate als gleiche Zeilen wiederholt; eine zweite Zeile nur, wo der Text sie mit einer Marke nennt (sonst zeichnete
  Visio die Wochentage riesig übereinander).
- **Symbole** (SH-241, SH-260, die Befehle von SH-250): JD39s Zeichnungen in der Variantenfarbe
  (`sw_common/icon.inc`, `[SvgColors]` macht JD39s Grau zu `GUARD(Sheet.1!FillForegnd)`), 10 mm (Befehle 24 px), die
  Beschriftung darunter in der Schrift der Verbinder. **Cursor** wie JD39s Zeiger (weiß mit dunklem Umriss, 32 px).
- **Rechner** der Unternehmensanwendung sind die gemeinsamen Netzwerksymbole (`symbols/network`, JD13), mehrere als drei
  Kopien hintereinander (`sw_parts.composite` schreibt das SVG in den Ordner), der Name in Schriftstil 1 (in Kontrast
  sonst weiß auf weiß).
- Vorlage: `templates/dfd` (VL-72 Datenflussdiagramm, order 92) mit den Startdiagrammen „Beispiel: Yourdon“ und
  „Beispiel: Gane-Sarson“ und einem Regelsatz (Fluss nicht geklebt, Prozess ohne Eingang oder Ausgang, Speicher oder
  externe Einheit ohne Fluss), geschrieben von `templates/make_dfd_templates.py`.
- Prüfen: `diagramiotest --check --only stencils/sw` (beide Fassungen, fünf Sprachen, Engine, NameU, jedes Master auf
  Französisch abgelegt, jede Kontextmenüzeile ändert die Zeichnung, Felder, Flüsse, Bänder, Symbolfarbe, Leisten); Ansicht
  `diagramiotest --write-jd42-overview DIR [--folder F]` (mit `JFD_SOURCES_DIR=apps/JFDiagrammer` von der Platte),
  Probeblatt `--write-jd42-probe DIR`, Visio-Gegenprobe `--write-jd42-gegenprobe DIR`.

## Flussdiagramm-Normen und ältere Notationen (JD43)

Sieben Schablonen (FEATURES 4.2, P3), geschrieben von `make_notations.py` aus je einem Modul `nt_<name>.py` (gemeinsame
Hilfen in `nt_common.py` auf `bp_common.py`; nach einer Änderung dort `python make_notations.py [MODUL …]` aufrufen und
das Ergebnis committen, die `.master`-Dateien nicht von Hand ändern). Kategorie `flowchart`: `idef0` (SH-017, IDEF0 nach
FIPS 183 / IEEE 1320.1), `sdl` (SH-020, SDL nach ITU-T Z.100), `flowchart_misc` (SH-022, ISO 5807, ANSI X3.5, IDEF3-
Verknüpfungen, Datenflussdiagramm); Kategorie `software`: `express_g` (SH-279, ISO 10303-11 Anhang D), `jackson` (SH-280,
JSP/JSD), `orm` (SH-281, ORM 2 nach Halpin), `room` (SH-282, ROOM in der Form der eTrice-Werkzeuge). Alles neu nach der
Norm bzw. Notation gezeichnet (F2); Visios binäre `.vss` dieser Notationen wurden nur lokal gelesen (gezählt), nicht
angesehen oder übernommen. Formen ohne sichere Normquelle stehen im Kopfkommentar als „Deutung“ oder „eigene Darstellung“.

- **Zwei Arten Normsymbole:** `nt_common.sym` (ein Shape, Umriss aus dem Design wie die Flussdiagramm-Shapes) und
  `nt_common.inked` (Gruppe aus Body und Ink wie JD27: Innenlinien und Marken einer Normform – Doppelseiten des
  Prozeduraufrufs, Kreuz der Rückkehr, Stern und Kreis der JSP-Komponente – in der Linienfarbe von Body, in Designs
  ohne Shape-Linien in seiner Schriftfarbe). Linien-Notationen (EXPRESS-G, ORM, ROOM) zeichnen mit der Linie der
  Verbinder-Liste und heller Tönung (`nt_common.lined`, wie die Elektrotechnik): durchgezogen und gestrichelt bleiben in
  jedem Design unterscheidbar.
- **IDEF0, ICOM-Seiten:** Die Aktivität hat zwölf Verbindungspunkte, je drei an jeder Seite: 1–3 Eingaben (links, von
  oben), 4–6 Steuerungen (oben, von links), 7–9 Ausgaben (rechts, von oben), 10–12 Mechanismen (unten, von links), Richtung
  ins Kasteninnere. `GlueType = 8` (Visios visGlueTypeNoWalkingTo): nichts klebt am ganzen Kasten; ein Pfeilende, das auf
  den Kasten gezogen wird, klebt am nächsten Punkt (`diagram_core::glue::points_only`), statisch, und bleibt an seiner
  Seite, wie die Kästen auch wandern. Kastennummer innen rechts unten, Detailverweis (DRE) unter der Ecke (Shape-Daten,
  Felder in den Teilen `Number` und `Detail`).
- **IDEF0-Pfeile:** dynamische Verbinder mit rechten Winkeln, die Knicke als Viertelkreise (`Rounding`, FIPS 183),
  gefüllte Spitze 13; der Schalter Pfeilspitze nimmt sie weg (das Stück in eine Verzweigung). Tunnel sind eigene
  Linienenden (`line_end: true`, verborgen): `IDEF0 tunnel end` (Spitze in einem fast geschlossenen Kreis, Bögen über und
  unter der Linie) und `IDEF0 tunnel` (nur der Kreis); die getunnelten Pfeile nennen sie in `BeginArrow`/`EndArrow` und in
  `User.JFD_TunnelEnd` (Visio kopiert einen Linienende-Master nur über eine Formel mit). Die Verzweigung ist ein kleiner
  Kreis, der nicht gedruckt wird (`NonPrinting`), mit einem Punkt in der Mitte. Die Pfeilbeschriftung zeichnet die Zacke
  (ein Blitz mit zwei Knicken) vom Rand des Textblocks zum Steuerpunkt `Tip` auf dem Pfeil.
- **IDEF0-Formblatt:** Kopfband (Verwendet in; Autor, Projekt, Notizen 1–10; Datum, Revision; Status mit Kreuz; Leser;
  Datum; Kontext), Arbeitsfläche ohne Füllung, Fuß (Knoten, Titel, Nummer). Autor, Datum und Revision sind Felder der
  Dokumenteigenschaften (`CREATOR()`, `DOCCREATION()`, `DOCLASTSAVE()`), der Titel ohne Eintrag der Seitenname. Der
  Titelblock ist der Fuß allein.
- **SDL:** Flusssymbole 2:1 (30 x 15 mm), Flusslinien ohne Spitzen (rechtwinklige dynamische Verbinder), Antworten der
  Entscheidung in Klammern an den Linien. Der Kommentar ist eine Gruppe: Klammer am Text, gestrichelte Linie (Teil `Link`
  mit eigenem Linienmuster) zum Steuerpunkt `Tip`.
- **ORM-Faktentypen** sind ein Shape mit 1–8 Rollenkästen (Shape-Daten `Rollen`, Kontextmenü Rollen › 1–4, Ausrichtung
  waagrecht/senkrecht), keine Liste aus Rollen-Shapes (JD10): Visio legt eine Liste aus unserer Schablone ohne ihre
  Elemente ab (JD29), der Faktentyp käme leer an. Die Größe folgt aus Rollenzahl und Ausrichtung (`Width`/`Height` als
  Formeln; Ziehen setzt Längen wie in Visio). Verbindungspunkte: 1 und 2 die Enden, dann je Rolle zwei (oben/unten bzw.
  links/rechts). Der Pflichtpunkt (Linienende 42) sitzt an der Rolle, wie in ORM 2/NORMA.
- **Kopien** mit gleichem NameU (`bp_common.Copy`): die ISO-5807-Formen aus `audit`, `flowchart`, `fault_tree` und `sdl`
  in `flowchart_misc` und `sdl`; in `flowchart_misc` außerdem die Datenfluss-Symbole aus `sw_dfd` und `sw_gane_sarson`
  (JD42) und Visios gemeinsame Formen der TQM-Schablone (Verzögerung, Rückkopplung, Verbesserung, Zweige, externe
  Steuerung). Sonst ist jeder NameU eindeutig über alle Schablonen (Visio ersetzte einen gleichnamigen Master in einer
  Zeichnung): daher „SDL state“, „SDL input“ …, „EXPRESS-G entity“, „JSP iteration“, „ROOM port“,
  „IDEF0 title block“, „Sort operation“, „Flowchart ellipse“.
- Vorlagen (`templates/make_notation_templates.py`): `templates/idef0` (VL-24, A4/Letter quer, Startdiagramm A0 im
  Formblatt, Pfeile an den ICOM-Punkten) und `templates/sdl` (VL-25, A4/Letter hoch, Startdiagramm Prozess im Rahmen).
- Prüfen: `diagramiotest --check --only stencils/notations` (beide Fassungen, fünf Sprachen, Engine, jedes Master auf
  Französisch abgelegt, jede Kontextmenü-Zeile, ICOM-Punkte, Rollen); Ansicht `--write-jd43-overview DIR`, Probeblatt
  `--write-jd43-probe DIR`, Visio-Gegenprobe `--write-jd43-gegenprobe DIR`.

## Haustechnik (JD44)

Zehn Schablonen der Kategorie `services` (Pläne und Grundrisse › Haustechnik, gelesen bei Bedarf wie Elektrotechnik;
FEATURES 4.8): `hvac_equipment` „HLK-Geräte“ (SH-184, Visio: HKL-Elemente), `hvac_ducts` „HLK-Kanäle“ (SH-185, Visio:
HKL-Rohre), `hvac_controls` „HLK-Regelung“ (SH-186, Visio: HKL-Steuerungen), `hvac_schematic` „HLK-Anlagenschema“ (SH-187,
Visio: HKL-Steuerungszubehör), `piping_pipes1`, `piping_pipes2`, `piping_valves1`, `piping_valves2` „Rohre und Ventile –
Rohre 1/2, Ventile 1/2“ (SH-201 bis SH-204), `sanitary` „Sanitär und Heizung“ (SH-205, Visio: Sanitär), `hvac_diffusers`
„Luftdurchlässe und Gitter“ (SH-206, Visio: Schieber, Gitter und Diffusoren). SH-175 „Elektrik und Telekommunikation“ ist
keine eigene Schablone (Entscheidung des Nutzers, 2026-12-07): seine Symbole, die SH-E03 fehlten, stehen in
`electrical_install` (`make_install.py`, „Pläne und Grundrisse (JD31)“). Die Master schreibt `make_services.py` aus den
Tabellen `svc_common/hs_*.py` (nach einer Änderung dort aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von
Hand ändern; `make_services.py MODUL` schreibt nur dessen Master). Normsymbole nach DIN EN 12792, ISO 10628-2, ISO 6412,
DIN 2429, DIN 1356 und ISA 5.1 / IEC 62424, neu gezeichnet (F2, F14); Formen, die nicht aus dem Normtext stammen, stehen im
Kopfkommentar als „Deutung“, die abgedeckten Visio-Namen als „Visio: …“. Drei Familien:

- **Symbole auf Papier** (Geräte, Fühler, Rohrteile, Armaturen): `make_pid.Sym` wie die Verfahrenstechnik (JD38): 5-mm-Raster,
  Linien aus der Verbinder-Liste, Körper getönt, volle Normflächen im Teil `Ink`, Varianten in Shape-Daten und Kontextmenü.
  Armaturen und Rohrteile setzen sich in die Rohrleitung, auf die sie fallen (`User.JFD_InLine`,
  `diagram_core::autoconn::insert_inline`). Wo JD38 dieselbe Zeichnung hat, teilt `make_services.share()` sie unter eigener
  NameU (Präfix „Building …“/„HVAC …“; ein geteiltes verborgenes Linienmuster ebenso, `USE("…")` der Linie wird umgeschrieben):
  NameU sind über alle Schablonen eindeutig (`stencils/services/names`).
- **Luftseite** (`svc_common/ducts.py`, `air.py`): Ein **Luftkanal** ist ein 1D-Shape auf seiner Achse wie die Wand (JD31):
  `Height` = Breite aus `Prop.Width` (`User.JFD_WallThickness`), die Achse ein verborgener Geometrieabschnitt
  (`User.JFD_WallAxis`), dazu `User.JFD_DockKind = 1`. Im Plan in echten Maßen auf einer Masterseite 1:50, im Anlagenschema
  20 mm auf dem Papier. **Klappen, Volumenstromregler und die Bauteile einer Lüftungsanlage** (Filter, Register, Ventilator,
  Befeuchter …) sind 1D-Shapes längs im Kanal mit `User.JFD_Opening = 3` und `User.JFD_DockKind = 1`: auf einen Kanal gezogen
  docken sie hinein wie eine Tür in die Wand (`diagram_core::plan::dock`: beide Enden statisch an Punkte auf der Achse
  geklebt, `Height = GUARD(Sheet.N!User.JFD_WallThickness)`), nehmen seine Breite an und wandern mit ihm, in JFDiagrammer wie
  in Visio. Die Art trennt beide Welten: eine Tür dockt nie in einen Kanal, eine Klappe nie in eine Wand; Kanäle verbinden
  sich untereinander nur Ende an Ende. **Formstücke** (Bogen, T-Stück, Übergang …) sind 2D-Shapes, deren Größe aus den
  Shape-Daten kommt (`Width`/`Height` GUARD, gesperrt), mit Verbindungspunkten auf der Achse an ihren Enden (Richtung ins
  Formstück): die Enden der Kanäle kleben dort. Die **Luftart** (Shape-Daten und Kontextmenü) tönt Kanal, Formstück und
  Durchlass in der Farbe nach DIN EN 16798-3 (Außenluft grün, Zuluft blau, Abluft gelb, Fortluft braun, Umluft orange; feste
  Farben = Bedeutung, begründete Ausnahme) und stellt ihr Kürzel vor den Querschnitt (AUL/ZUL/ABL/FOL/UML, sonst
  ODA/SUP/ETA/EHA/RCA): der Text des Kanals sind vier Felder (Kürzel und Ø, Breite, ×, Höhe), die Längen als Felder mit
  `Unit`, weil FORMAT einer Länge beim Bauen nicht gerechnet wird. **Luftdurchlässe** in echter Größe zeigen ihre Pfeile nach
  der Luftart nach außen oder innen und den Volumenstrom darunter; das Wandgitter ist eine Öffnung in der Wand (JD31).
- **Sanitärobjekte und Heizkörper** in echter Größe auf einer Masterseite 1:50 wie die Möbel (JD31): Formatvorlage Normal,
  Flächen mit Fugen, kleine Innenformen als Löcher; die Wand oben, dort die Anschlüsse für die Rohrleitungen.

- **Rohrleitung** (`svc_common/pipes.py`): JD38s Verbinder mit dem **Medium** in Shape-Daten und Kontextmenü (Trinkwasser
  kalt/warm, Zirkulation, Heizung Vor-/Rücklauf, Schmutz-, Regenwasser, Gas): Farbe, Linienart und Kürzel (PWC, PWH, PWH-C …)
  mit der Nennweite als Text; ohne Medium die Linie des Designs.
- Vorlagen (`templates/make_svc_templates.py`): `templates/hvac_plan` (HLK-Plan), `templates/hvac_control`
  (HLK-Steuerungslogik, A3 1:1) und `templates/plumbing_plan` (Sanitär- und Rohrleitungsplan), VL-62.
- Prüfen: `diagramiotest --check --only stencils/services` (beide Fassungen, fünf Sprachen, Engine, NameU, Raster der
  Papiersymbole, jedes Master auf Französisch abgelegt, jede Kontextmenü-Zeile, Einsetzen in die Rohrleitung, Andocken in
  Kanal und Wand, Beschriftung des Kanals); Ansicht `--write-jd44-overview DIR [--folder F]` (mit
  `JFD_SOURCES_DIR=apps/JFDiagrammer` die Quellen von der Platte), Probeblatt `--write-jd44-probe DIR`, Visio-Gegenprobe
  `--write-jd44-gegenprobe DIR`.

## Gebäude, Sicherheit und Fabrik (JD45)

Elf Schablonen der Kategorie `building` (Weitere Shapes › Pläne und Grundrisse › Gebäude und Sicherheit, gelesen bei Bedarf
wie Elektrotechnik; FEATURES 4.2 und 4.8): `bld_structure` „Wände, Rohbau und Tragwerk“ (SH-212), `bld_core` „Gebäudekern“
(SH-180), `bld_access` „Alarm und Zutrittskontrolle“ (SH-160), `bld_fire` „Brandmelder und Feuerwehr“ (SH-163; Visio: Auslöser
und Melder), `bld_video` „Videoüberwachung“ (SH-211), `bld_evidence` „Beweismittel“ (SH-167), `bld_warehouse` „Lager – Versand
und Warenannahme“ (SH-191), `bld_logistics` „Fabrik – Lager und Verteilung“ (SH-198), `bld_machines` „Fabrik – Maschinen und
Einrichtungen“ (SH-199), `bld_resources` „Ressourcen“ (SH-200) und `bld_poi` „Interessante Punkte“ (SH-189). Die älteren
„Visio 2013“-Fassungen SH-181 und SH-190 entfallen (gleicher Inhalt). Die Master schreibt `make_building.py` aus den Tabellen
`bld_common/sym_*.py` (erster Teil = Probeblatt, `*2.py` = der Rest; nach einer Änderung dort aufrufen und das Ergebnis
committen, die `.master`-Dateien nicht von Hand ändern; `make_building.py MODUL` schreibt nur dessen Master). Helfer und Arten in
`bld_common/common.py`:

- **Echte Größe** (`real`, `obj`): Dinge in Draufsicht auf Masterseiten 1:50 wie die Möbel von JD31 – Treppen, Aufzüge,
  Sanitärobjekte, Maschinen, Regale, Flurförderzeuge, Krane, Beweismittel. Füllung, Linie und Schrift aus dem Design; Flächen
  nebeneinander mit Fuge, Löcher für kleine Innenformen; was in Papiergröße bleiben soll (Pfeile, Lauflinien-Kreis), rechnet
  mit `User.S`.
- **Papiergröße** (`paper`): Plansymbole der Zutrittskontrolle, Videotechnik, Ressourcen, Spurenmarke wie die Installations-
  symbole von JD31 (Linie aus der Verbinder-Liste, Marken in der Linienfarbe), die Wandseite unten (Verbindungspunkt 1), der
  Name aus `Prop.Name` als Feld darunter. Eigene Zeichen, keine verbindliche Norm.
- **Brandmelder** (`fire`): Plansymbole in Sicherheitsrot auf Weiß (fest: Feuerwehrpläne nach DIN 14095 zeigen den Brandschutz
  rot) nach der Art von DIN 14034-6 – die Norm lag nicht vor, die Formen sind eine Deutung (Kommentar der Master): automatische
  Melder als Kreis mit dem Zeichen der Kenngröße, Handfeuermelder als rotes Quadrat mit Knopf, Einrichtungen der Feuerwehr als
  Rechteck mit ihrer Abkürzung (BMZ, FBF, FAT, FSD …). Einbauort Raum/Zwischendecke/Doppelboden in den Shape-Daten.
  Die Gruppe trägt den weißen Grund (`DisplayMode 1`), das Teil „Sign“ die roten Marken.
- **Pins** (`sym_poi.pin`): Kachel 10 mm auf einer Spitze, die der Ort ist (`LocPin`), Variantenfarbe, Piktogramm im Teil
  „Pictogram“ in der hellen Designfarbe; Rettung grün, Brandschutz rot (ISO 3864-1, fest). Eigene Piktogramme (Entscheidung des
  Nutzers, keine Nachzeichnung von ISO 7001/7010), soweit vorhanden die von JD31 (`make_signs.py`) und JD34 (`make_escape_plan.py`).
- **Wände, Türen, Fenster** (SH-212): die Grundteile von JD31 (`make_walls.py`) als Kopien, dazu Außenwand, Türen und Fenster
  nach DIN 1356-1 im selben Modell (1D quer über die Öffnung, `User.JFD_Opening`, rasten in Wände ein; `diagram_core::plan`),
  Räume mit schraffierter Bodenfläche (Teil „Floor“), Stützen, Unterzug, Rasterachse und -ursprung, Bodenplatte. Türen und
  Fenster dieser Schablone tragen `msvShapeCategories` Door bzw. Window: die Türen- und Fensterliste füllt die App wie JD38s
  Listen (`User.JFD_List`, `legend.rs`).
- **Treppen** (SH-180, DIN 1356-1): Stufen als Linien, die Lauflinie vom Kreis am Antritt zum Pfeil am Austritt (nach oben); die
  Zahl der Steigungen in den Shape-Daten (`Prop.Steps`, 2 bis 30), überzählige Stufenlinien liegen deckungsgleich auf der letzten;
  der Text „16 Stg. 17,5/26,3“ (Steigungen, Steigungshöhe und Auftritt in cm). Aufzug und Schacht mit beiden Diagonalen.
- **Kameras** (SH-211) wie die WLAN-Ausleuchtung von JD34: echte Größe, der Kasten ist das Blickfeld aus `Prop.Range` und
  `Prop.ViewAngle` (Kreisausschnitt, Schwenkkamera: Kreis), die Kamera selbst in Papiergröße im Teil „Camera“; gedreht wird um
  die Kamera, `Prop.ShowView` blendet das Blickfeld aus. Das Feld ist durchscheinend (begründete Durchsicht wie JD34s
  Planausschnitt).
- **Listen** (Raumbericht, Inventarbericht, Umzugsliste, Türen- und Fensterliste): Textfelder mit `User.JFD_List` = Room, Asset,
  Person, Door, Window; die App schreibt je Shape der Seite mit dieser Kategorie eine Zeile „Text – Name“.
- **Was Visio anders liest** (Visio-Gegenprobe JD45): `ArcTo` wölbt bei positivem `A` nach rechts der Laufrichtung. Ein
  Feld mit einer Länge und `Unit = cm` zeigt Visio 16 nach dem Neurechnen in der Einheit der Zeichnung (mm: „17,5/350“, als die
  Steigungen geändert wurden); Längen in Texten stehen deshalb als reine Zahl (`Länge/(10 mm)`, US `/(1 in)`, `common.number_fields`).
- **NameU eindeutig über alle Schablonen** (eine Zeichnung kann Master mehrerer Schablonen tragen): `make_building.py`
  hängt den Kopien aus `make_walls.py` „ (structure)“ und jedem Pin „ pin“ an und gibt Namen, die andere Schablonen schon
  führen, einen eigenen Begriff (`RENAME`, etwa „Surveillance camera“, „Point smoke detector“); Prüfung `stencils/bld/names`.
  Die schlichten Sanitärnamen („Toilet“, „Washbasin“, „Bathtub“ …) behält die Einrichtung (JD46), die Haustechnik (JD44)
  setzt „Sanitary “ davor; der Gebäudekern nimmt eigene Begriffe („Water closet“, „Hand basin“, „Built-in bath“, „Vanity
  basin“, „Square shower tray“, „Cleaner's sink“, „Wall urinal“), der Handfeuermelder heißt „Manual fire alarm button“.
- Vorlagen: `templates/ceiling_plan`, `site_plan`, `space_plan`, `plant_layout`, `security_plan` (VL-63), geschrieben von
  `templates/make_bld_templates.py`.
- Prüfen: `diagramiotest --check --only stencils/bld` (Bauen, Ablegen, Kontextmenüs, Papier- und echte Größe, Blickfeld,
  Treppentext, Einrasten aller Türen und Fenster); Ansicht `diagramiotest --write-jd45-overview DIR [--folder F]` (mit
  `JFD_SOURCES_DIR=apps/JFDiagrammer` die Quellen von der Platte), Probeblatt `--write-jd45-probe DIR`, Visio-Gegenprobe
  `--write-jd45-gegenprobe DIR`.

## Einrichtung (JD46)

Sieben Schablonen der Kategorie `furnishing` (Weitere Shapes › Pläne und Grundrisse › Einrichtung, gelesen bei Bedarf wie
die Drahtmodelle; FEATURES 4.2 und 4.8, P3): `interior` „Innen“ (SH-188), `office_equipment` „Büroausstattung“ (SH-169),
`office_accessories` „Bürozubehör“ (SH-173), `appliances` „Haushaltsgeräte“ (SH-182), `cabinets` „Schränke“ (SH-207),
`workspaces` „Arbeitsbereiche“ (SH-161) und `bath_kitchen` „Bad- und Küchenplan“ (SH-165, nicht im Material: zusammengestellt
aus den Sanitärobjekten, Spülen, Küchenschränken und Geräten der anderen). Die Master schreibt `make_furnishing.py` aus den
Modulen `fu_office.py` (Bürogeräte, Zubehör, Personen), `fu_kitchen.py` (Küchen- und Hausgeräte, Schränke), `fu_media.py`
(Automaten, Unterhaltung), `fu_interior.py` (Lampen, Sanitär, Spülen, Liege) und `fu_work.py` (Arbeitsplätze); Helfer
`fu_common.py`. Nach einer Änderung dort `python make_furnishing.py [ORDNER …]` aufrufen und das Ergebnis committen, die
`.master`-Dateien nicht von Hand ändern.

- **Look der P2-Möbel** (vom Nutzer mit dem Probeblatt abgenommen, 2026-12-06): Draufsichten in echter Größe auf
  Masterseiten 1:50, vorn unten, eine Umrisslinie je Fläche mit geraden Kanten, Bögen nur bei Rundem, Flächen
  nebeneinander mit 1 mm Fuge auf dem Papier (`User.J`), Füllung, Linie und Schrift aus dem Design. Die Fuge ist höchstens
  ein Anteil der kleineren Seite (8 %, kleine Geräte 4 %, Personen 3 %): eine Maus oder eine Person behält bei 1:50 ihre
  Flächen. Löcher (Ausgabefach, Kochzonen, Becken) liegen ganz in ihrer Fläche, darin die Teile mit Fuge.
- **Größe in den Shape-Daten:** Was man in seiner Größe wählt (Schränke, Geräte, Tische, Arbeitsplätze), hat
  `Prop.Width` und `Prop.Depth` als Längen wie die Wanddicke (`Format "0 u"`), runde Dinge `Prop.Diameter`, Lineares
  `Prop.Length` und `Prop.Thickness`; `Width = SETATREF(Prop.Width,SETATREFEVAL(SETATREFEXPR()+0 mm))` (US `+0 in`),
  `Height` ebenso aus `Prop.Depth`: eine getippte Größe ändert das Shape, Ziehen am Griff schreibt die neue Größe in die
  Shape-Daten. Das `+0 mm` hält die Einheit: ein bloßes `SETATREF(Prop.Width)` bekommt in Visio 16 eine Zahl in Zoll ohne
  Einheit, wenn ein Programm das Ergebnis setzt (Visio-Gegenprobe JD46; Ziehen und eine Formel behielten sie). Auf einer Seite außerhalb von Visios
  Achterbereich (1:1) skaliert `instance::place` die Shape-Daten mit, das Shape behält seine Papiergröße wie die P2-Möbel.
  Dinge fester Größe (Personen, Pflanzen, Maus, Telefon) haben feste Maße.
- **Oberschränke** und alles, was oben an der Wand hängt (Blenden, Lichtleisten), liegen über der Schnittebene: gestrichelt
  ohne Füllung (DIN 1356-1), die Linie aus der Verbinder-Liste (`line_style: Connector`, `QuickStyleType 3`,
  `QuickStyleLineMatrix 2`, `QuickStyleLineColor 100`), damit sie auch in Designs ohne Shape-Linien sichtbar bleiben.
- **Kürzel:** Geräte, die von oben wie ein Schrank aussehen (Kühlschrank, Geschirrspüler, Mikrowelle …), tragen ihr
  übliches Kürzel als Text in der Sprache der Zeichnung (KS, GS, MW; REF, DW, MW …).
- **Kopien:** Wo Visio dasselbe in mehreren Schablonen hat, schreibt dieselbe Funktion dieselbe Datei in jeden Ordner
  (gleicher NameU). Master der P2-Planschablonen (Möbel, Büromöbel, Wände, Anmerkungen, Bemaßung, Titelblöcke,
  Elektro-Installation) kopiert `make_furnishing.py` Byte für Byte aus ihrem Ordner, nur die erste Kommentarzeile nennt die
  Quelle; nach einer Änderung an einem P2-Master also auch `make_furnishing.py` aufrufen (die Prüfung meldet es sonst).
- Prüfen: `diagramiotest --check --only stencils/furnishing` (beide Fassungen, fünf Sprachen, Kategorie, Engine, jedes
  Master auf Französisch abgelegt, Kopien gleich ihrer Quelle, Größe in beide Richtungen); Ansicht
  `diagramiotest --write-jd46-overview DIR [--folder F]` (mit `JFD_SOURCES_DIR=apps/JFDiagrammer` von der Platte),
  Probeblatt `--write-jd46-probe DIR`, Visio-Gegenprobe `--write-jd46-gegenprobe DIR`.

## Außenanlagen (JD47)

Acht Schablonen der Kategorie `outdoor` (Weitere Shapes › Pläne und Grundrisse › Außenanlagen, gelesen bei Bedarf wie die
Einrichtung; FEATURES 4.2 und 4.8, P3): `site_exterior` „Außen“ (SH-164, für Unfall- und Tatortskizzen im Freien),
`site_irrigation` „Bewässerung“ (SH-168), `site_vehicles` „Fahrzeuge“ (SH-176), `site_garden` „Gartenzubehör“ (SH-178),
`site_parking` „Parkplätze und Straßen“ (SH-194), `site_plants` „Pflanzen“ (SH-196), `site_sports` „Sport- und
Freizeitanlagen“ (SH-209) und `site_public` „Öffentliche Plätze“ (SH-214). Die Ordner tragen das Präfix `site_`, damit sie
nicht mit den Karten-Schablonen zusammenstoßen. Die Master schreibt `make_site.py` (die vollständige Liste je Schablone,
`--partial` beim Zeichnen) aus den Modulen `site_vehicles.py`, `site_plants.py`, `site_garden.py`, `site_parking.py`,
`site_sports.py`, `site_public.py`, `site_irrigation.py` und `site_exterior.py`; Helfer `site_common.py`. Nach einer Änderung
dort `python make_site.py [ORDNER …]` aufrufen und das Ergebnis committen, die `.master`-Dateien nicht von Hand ändern.

- **Look** (vom Nutzer mit dem Probeblatt abgenommen, 2026-12-08): Draufsichten in echter Größe im Stil der P2-Möbel (eine
  Umrisslinie je Fläche, Flächen nebeneinander mit Fuge `User.J`, kleine Innenformen als Löcher). Masterseiten 1:100, große
  Anlagen (Sportfelder, Stadion) 1:200: Visios Achterbereich hält die echte Größe auf Seiten von 1:12,5 bis 1:800
  (1:25 bis 1:1600). Was man in der Größe wählt (Beläge, Rasen, Becken, Beete, Teiche), hat seine Maße als Shape-Daten in
  Metern (US Fuß), `SETATREF(…+0 m)` wie JD46; Fahrzeuge, Bänke und Leuchten haben feste Maße, Bäume und Sträucher den
  Kronendurchmesser in `Prop.Diameter`. Längen, die in Formeln mitrechnen (Musterabstände, Strichlängen), stehen in eigenen
  User-Zellen (`User.P = 250 mm`): auf einer Seite außerhalb von Visios Achterbereich skaliert `instance::place` nur
  eigenständige Konstanten mit. Markierungen sind 12 cm breit, höchstens ein Anteil des Shapes (5 %), damit sie dort
  nicht zur Fläche werden.
- **Farben** kommen aus den Variantenfarben des Designs und wechseln mit der Variante: Pflanzen und Rasen
  `QuickStyleFillColor/LineColor 105`, Wasser 100, Asphalt und Stein 106, Ziegel 103, Holz und Kies 102 (`site_common.py`).
  2D-Flächen nehmen die Füllung aus der Formatvorlagen-Liste (`QuickStyleFillMatrix` 3 hell, 4 kräftiger); 1D-Streifen
  nehmen die Füllung in Visio immer aus der Verbinder-Liste, sie tönen die Variantenfarbe darum selbst
  (`THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),k))`). Markierungen und Spielfeldlinien sind weiß (`THEMEVAL("Light")`)
  in echter Breite (`LineWeight = 120 mm/User.S`, `User.S = ThePage!DrawingScale/ThePage!PageScale`), flache Enden.
- **Streifen auf der Achse** wie die Wände und Kanäle (`User.JFD_WallAxis`, `User.JFD_WallThickness`, `diagram_core::plan`):
  Zäune und Mauern `User.JFD_DockKind 2` (Tore docken hinein), Wege und Straßen `3` (Zebrastreifen docken hinein), Hecken
  `4`, Fahrbahnmarkierungen `5`, Bäche `6`; Streifen anderer Art als Wände kleben nur Ende an Ende. Mauern reichen wie die
  Wände an jedem Ende um die halbe Dicke weiter, damit zwei über Eck geschlossen sind. Die Breite steht in `Prop.Width`, Zaunpfosten im echten
  Abstand `Prop.PostSpacing`. Wege und Straßen haben keinen Umriss und laufen ineinander.
- **Beläge** (Pflaster, Platten, Rasen) sind Flächen mit ihrem Verlegemuster, das sich beim Ziehen mitdehnt: das Muster dient
  der Erkennung, die einzelnen Steine sind nicht maßstäblich.
- **Parkplätze:** Stellplätze nach EAR 05 (2,50 x 5,00 m); die Zahl einer Reihe per Ziehen oder in `Prop.Count`
  (`Width = SETATREF(Prop.Count, …ROUND((SETATREFEXPR()+0 m)/Prop.SpaceWidth,0)…)*Prop.SpaceWidth`, höchstens 30). Visio 16
  reicht `SETATREFEXPR()` die ganze neue Breite durch (nicht durch den Faktor geteilt), und setzt ein Programm sie per
  ResultIU, als bloße Zahl in Zoll: ohne das `+0 m` wurden aus 12 m 30 Stellplätze (Visio-Gegenprobe JD47; Formel, Ergebnis
  und Ziehen geben mit `+0 m` 5). Dasselbe gilt für jede Zähl- oder Umkehrformel mit `SETATREFEXPR()`.
- **Bewässerung:** Regner in echter Größe (Wurfweite und Sektor in den Shape-Daten) mit `User.JFD_InLine` und
  `ShapeSplit 1`: sie setzen sich wie die Armaturen von JD38/JD44 in die Leitung, auf die sie fallen
  (`autoconn::insert_inline`). Leitungen, Ventile und Steuergerät sind Symbole auf dem Papier über `make_pid` (JD38).
- **Fahrzeuge** fahren nach rechts; Maße europäischer Fahrzeuge (EU 96/53). Für Unfallskizzen hat „Außen“ dazu
  Seitenansichten und Fahrbahnmarkierungen.
- **NameU:** Schlichte Namen („Compact car“, „Straight road“, „Deciduous tree A“, „Swings“) bleiben bei den Außenanlagen;
  wo ein schlichter Name schon vergeben ist („Bus“, „Bicycle“, „Bollard“, „Hydrant“, „Manhole“, „Post“, „Bridge“, „Palm“,
  „Waste bin“), trägt der Master einen genaueren („City bus“, „Bicycle top view“, „Street bollard“ …), denn Visio ersetzt
  beim Ablegen einen Master gleichen NameU durch den der Zeichnung.
- **Kopien:** Wo Visio dasselbe in mehreren Schablonen hat, schreibt dieselbe Funktion dieselbe Datei in jeden Ordner
  (gleicher NameU). Master anderer Generatoren (Anmerkungen, Bemaßung, Titelblöcke, Kaktus aus Möbel, Kompass und
  Referenzpunkt aus Beweismittel) kopiert `make_site.py` Byte für Byte, nur die erste Kommentarzeile nennt die Quelle.
- Prüfen: `diagramiotest --check --only stencils/outdoor` (beide Fassungen, fünf Sprachen, Kategorie, NameU über alle
  Schablonen eindeutig, jedes Master auf Französisch 1:200 abgelegt, Kopien gleich ihrer Quelle, Größe aus den Shape-Daten,
  Streifen kleben Ende an Ende, Tor und Zebrastreifen docken, Regner in der Leitung); Ansicht
  `diagramiotest --write-jd47-overview DIR [--folder F]` (mit `JFD_SOURCES_DIR=apps/JFDiagrammer` von der Platte),
  Probeblatt `--write-jd47-probe DIR`, Visio-Gegenprobe `--write-jd47-gegenprobe DIR`.

## Karte und Wegbeschreibung (JD48)

Sechs Schablonen der Kategorie `directions` (Weitere Shapes › Pläne und Grundrisse › Karte, gelesen bei Bedarf wie die
Einrichtung; FEATURES 4.2 und 4.8, SH-216 bis SH-221): `map_recreation` „Freizeitanlagen“ (SH-216), `map_landmarks`
„Markante Gebäude“ (SH-217), `map_metro` „Stadtbahn“ (SH-218), `map_roads` „Straßen“ (SH-219), `map_transport` „Verkehr“
(SH-220) und `map_directions_3d` „Wegbeschreibung 3D“ (SH-221). Die Master schreibt `make_directions.py` aus den Tabellen
`dir_common/sym_*.py` (erster Teil = Probeblatt, `*2.py` = der Rest; nach einer Änderung dort aufrufen und das Ergebnis
committen, die `.master`- und `.svg`-Dateien nicht von Hand ändern; `make_directions.py MODUL` schreibt nur dessen Master).
Helfer in `dir_common/dcommon.py` (Kopf lesen) und `dir_common/iso.py`.

- **Was Visio tut** (Erkundung in Visio 16, nur Mechanik): Straßen sind Bänder einer Farbe ohne Umriss, Überschneidungen
  fließen deshalb ineinander; die Breite kommt aus Shape-Daten (bei Visio aus Daten der Seite), schmal/normal/breit im
  Kontextmenü; Kreuzungen, Kurven und Anschlussstellen sind eigene Shapes mit Verbindungspunkten an den Armen, an denen
  die Enden der Straßen kleben; die „intelligenten“ Straßen kleben mit einem Steuerpunkt am nächsten Straßenstück.
  Die 3D-Wegbeschreibung sind feste Kacheln ohne Kleben.
- **Straßen und Stadtbahnlinien sind Wände einer eigenen Art** (JD31, JD44): 1D auf der Achse (`User.JFD_WallAxis`,
  `User.JFD_WallThickness` = `Prop.Width`, `User.JFD_DockKind` 7 Straßen, 8 Stadtbahn), das Band eine halbe Breite über
  die Enden (Ecken schließen sich) oder mit runden Enden, gebogen als Kreisbogen durch den gelben Punkt (wie die
  gekrümmte Wand). Ein freies Ende auf einer anderen Straße klebt an deren Ende oder auf deren Achse (Einmündung,
  `diagram_core::plan::join`); Kreuzungen, Kurven und Kreisverkehr sind 2D-Shapes mit Achse und einem Verbindungspunkt
  je Arm; Stationen (und Straßenunterbrechung, Brücke) docken wie Türen in die Linie bzw. Straße (`User.JFD_Opening` 3).
  In Visio halten die statischen Klebungen (`PAR(PNT(…))`) dasselbe.
- **Breiten in Papiergröße** mal `User.S` (die Masterseiten sind 1:1, eine Wegbeschreibung ist eine Skizze);
  schmal/normal/breit im Kontextmenü setzen sie auf jeder Seite.
- **Farben:** Straßen in Variantenfarbe 7 (Schiefer in NetLab), Mittellinie und Markierungen in der hellen Designfarbe,
  Stadtbahnlinien, Kacheln und Symbole in der Variantenfarbe ihres Schnellformats. Die Mittellinie ist ein eigenes
  Linienmuster (`line_pattern: tile`, Striche in Papiergröße), sie endet eine halbe Breite vor jedem Ende (keine Striche in
  der Kreuzung); das Gleis ebenso (Schienen und Schwellen).
- **Verkehrszeichen** nach dem Wiener Übereinkommen in der Form der StVO (F2, F14): Form und Farbe sind die Bedeutung und
  fest (begründete Ausnahme wie die Sicherheitszeichen), Buchstaben und Piktogramme eigene eckige Zeichnungen, je Farbe
  ein Teil der Gruppe.
- **Freizeit-Piktogramme** auf Kacheln von 10 mm wie SH-274 und die Pins von SH-189 (eigene Piktogramme, Entscheidung des
  Nutzers); **markante Gebäude** als 3D-Symbole von JD37 (Töne der Variantenfarbe, `icon3d_common/tones.inc`), der Name
  darunter mit gelbem Punkt; **Wegbeschreibung 3D** isometrisch (2:1), eine Zelle 20 × 10 mm, der Pin in der Mitte der
  Bodenzelle, Bodenstücke ohne Umriss.
- **Intelligente Straßen** (SH-220: Straße 1–3, mit Entfernung, Kreuzung 1/2, Straße mit Versatz) sind 1D-Gruppen und
  Wände derselben Art: die Achse ist die eigene Geometrie der Gruppe, ein Linienzug über die gelben Biegepunkte (jedes
  gerade Stück nimmt Einmündungen und Öffnungen), das Band ein Teil als Linie so breit wie die Straße (runde Enden und
  Ecken, wie Visio seine Straßen zeichnet), Mittellinie bzw. Mittelstreifen eigene Teile, um eine halbe Breite vor den
  freien Enden gekürzt. Die Straßenart (Shape-Daten und Kontextmenü wie die Typwahl von BPMN) setzt Breite (8 / 6,5 /
  5 / 3,5 / 2,5 mm) und Markierung. Visios Steuerpunkt „An benachbartes Straßenstück kleben“ braucht es nicht: freie
  Enden fügen sich von selbst an.
- **Anschlussstellen** (Kleeblatt, Raute) sind Gruppen: die untere Straße, Schleifen bzw. Rampen und die obere Straße
  mit dunklen Brückenrändern als eigene Teile (Flächen eines Shapes höben sich auf), Achse und Punkte wie bei den
  Kreuzungen. **Brücke** und **Straßenunterbrechung** sind Öffnungen der Straßen.
- **Nummernschilder** (Straßennummer 1/2, Europastraße, Anschlussstellennummer, Pfeilwegweiser) tragen die Nummer bzw.
  das Ziel als Text des Shapes (fett, auf dem Schild), die übrigen Buchstaben und Zeichen sind Geometrie.
- **Maßstab** (SH-217): eine eigene Leiste in Papiergröße, die Entfernung am Ende ist Text; die Maßstabsleiste der
  Bemaßung (SH-267, in Metern auf der Seite) passt nicht zur Skizze.
- **3D-Kacheln drehen nicht**, sie werden waagerecht gespiegelt (u und v tauschen); flache Kacheln auch um 180 Grad.
  Die QuickInfo jeder Straßenkachel sagt, wohin sie führt und was Spiegeln ergibt.
- **NameU eindeutig über alle Schablonen** („Map …“, „3-D …“, „… sign“); Prüfung `stencils/directions/names`.
- Prüfen: `diagramiotest --check --only stencils/directions`; Ansicht `--write-jd48-overview DIR [--folder F]` (mit
  `JFD_SOURCES_DIR=apps/JFDiagrammer` die Quellen von der Platte), Probeblatt `--write-jd48-probe DIR`, für Visio
  `--write-jd48-gegenprobe DIR` (Schablonen, Vorlagen VL-64 mit Startdiagrammen, Probeblatt, alle Shapes, das
  Klebe-Blatt `JD48-Kleben.vsdx`).

## Datengrafiken (JD19)

Die verborgene Schablone `datagraphics` (Kategorie `extras`, in „Weitere Shapes“ nicht angeboten)
liefert die Elemente, die eine Datengrafik an ein Shape setzt (DA-07): drei Text-Elemente (`DG Text`,
`DG Text box`, `DG Text underlined`), vier Datenleisten (`DG Progress bar`, `DG Star rating`,
`DG Thermometer`, `DG Speedometer`) und vier Symbolsätze (`DG Traffic lights`, `DG Arrows`,
`DG Flags`, `DG Rating`). Alle Master sind `hidden: true`; die App setzt Instanzen als Untershapes an
die Shapes (`diagram_core::datagraphic`). Die Zellnamen sind Visios, damit Visio die Elemente erkennt
und bearbeiten kann; Zeichnungen, Formeln und Farben sind eigene Arbeit. Der NameU beginnt mit `DG `,
damit er nicht mit Visios Mastern gleichen Namens in einer Datei zusammenfällt.

| Zelle | Inhalt |
|---|---|
| `User.msvCalloutType` | `"Text Callout"`, `"Data Bar"` oder `"Icon Set"` |
| `Prop.msvCalloutField` | der Wert, den das Element zeigt (die App schreibt eine Formel auf die Shape-Daten des Shapes; `SortKey` = Bezeichnung des Felds) |
| `Prop.msvCalloutProp*` | die Optionen; `Prompt` = Art des Eingabefelds wie bei Visio (`Number`, `Bool`, `Format`, `String`, `List`): `Min`, `Max`, `ShowValue`, `ValueFormat`, `Label`, `LabelPosition`, `Border`, `Fill` |
| `User.msvCalloutIconCount`, `User.msvCalloutIconNumber` | Symbolsätze: Anzahl der Symbole, das gezeigte (-1 keins); die App schreibt dort die aus den Regeln übersetzte Formel |

- Datenleisten rechnen den Anteil `User.F` = (Wert - Minimum) / (Maximum - Minimum), begrenzt auf 0 bis 1;
  Breite, Säule, Sterne und Zeiger folgen ihm. Gefüllte Teile in der Linienfarbe (`FillForegnd =
  LineColor`).
- Symbolsätze schalten ihre Geometrieabschnitte mit `NoShow`/`NoFill` nach `User.msvCalloutIconNumber`.
  Die Farben der Ampel, Pfeile und Flaggen sind die Bedeutung der Symbole und deshalb fest
  (begründete Ausnahme der Stilregeln).
- Text-Elemente zeigen ein Textfeld: Bezeichnung und Wert (`FORMAT` im Wertformat) nach
  `LabelPosition`; Rahmen und Füllung nach `Border` und `Fill`.
- Prüfen: `diagramiotest --check --only datagraphics`, Gegenprobe `diagramiotest --write-dg DIR`.

## Hintergründe und Rahmen (JD22)

Die verborgene Schablone `backgrounds` (Kategorie `extras`, in „Weitere Shapes“ nicht angeboten)
liefert die Motive der Galerien Entwurf › Hintergründe (PG-09) und Entwurf › Rahmen und Titel
(PG-10): sieben Hintergründe (`JFD Background - …`: Ton, Kopfband, Seitenleiste, Sockel, Keil,
Raster, Passepartout) und sieben Rahmen mit Titel (`JFD Border - …`: Schlicht, Kopfleiste,
Schriftfeld, Eckmarken, Doppellinie, Reiter, Fußzeile). Die Master schreibt `make_pages.py` (nach
einer Änderung dort aufrufen und das Ergebnis committen); gemeinsame Abschnitte in `pages_common/`.
Eigene Motive im NetLab-Stil, keine Kopien oder Nachahmungen von Visios Motiven.

- **Seitengröße:** jeder Master ist eine Gruppe so groß wie die Seite, auf der er liegt
  (`GUARD(ThePage!PageWidth)` …, gesperrt; `pages_common/page.inc`), seine Teile in den Koordinaten
  der Gruppe. `size: 297 mm x 210 mm` gibt nur der Masterseite ihre Größe. Längen in Papiermaß
  (`User.JFD_Unit` = 1 mm bzw. 0.04 in mal Zeichnungsmaßstab), Bänder wachsen mit der Seite in
  Grenzen (`MIN`/`MAX`).
- **Farben aus dem Design:** `THEMEGUARD` über `THEMEVAL("VariantColor1")` (Hauptfarbe der
  Variante), `"VariantColor7"` (Schiefer), `"Light"`, `"Dark"`, Abstufungen mit `MSOTINT`. Design
  und Variante färben die Motive um; keine festen Farben.
- **Hintergründe:** der erste Teil (`Base`) füllt die Seite (Hintergrundfarbe färbt ihn), die
  übrigen Teile liegen darüber.
- **Rahmen und Titel:** Linien und Flächen in Teilen, ein Titel (Platzhalter in fünf Sprachen),
  das Datum (`[Field]` `NOW()`, `Unit = date`) und die Seitenzahl (`PAGENUMBER()`). Auf einer
  Hintergrundseite zeigt die Seitenzahl die Vordergrundseite, unter der sie gezeichnet wird
  (`diagram_core::field::shown_under`, wie Visio 16). Das Datum braucht ein `Format` (Formatbild): ohne
  eines zeigt Visio „0“.
- **Kennung:** `User.Background` 0 (Hintergrund) bzw. 2 (Rahmen und Titel) und `User.msvShapeCategories`
  `"DoNotContain"`, wie Visio 16 sie an seinen eigenen Motiven hat (`pages_common/background.inc`,
  `border.inc`; Gegenprobe 2026-12-02).
- Ansehen: `diagramiotest --write-jd22-pages-probe DIR` (`probeblatt-1.png` Hintergründe,
  `probeblatt-2.png` Rahmen, je NetLab und Kontrast · Ziegel).

## Was in der `.vssx` steht

Visio-Attribute je Master: `ID`, `NameU`, `Name` und `Prompt` in der Bausprache,
`IsCustomName(U)=1`, `UniqueID`, `BaseID`, `IconSize=1`, `AlignName=2`, `MatchByName=0`,
`IconUpdate=1`, `PatternFlags=0`, `Hidden=0` (`1` mit `hidden: true`), `MasterType=2`. Das Symbol ist ein 32×32-Icon mit
16 Farben, aus dem Shape gerendert (SH-G03): eine ICO-Datei wie die, die Visio schreibt (4 Bit
je Pixel, eigene Palette, Maske für die Durchsicht, 766 Bytes), mit 2 Pixeln Rand eingepasst;
Text erscheint darin als Balken. Die Suchbegriffe der Bausprache stehen im PageSheet des Masters
in `ShapeKeywords` (dort sucht auch Visio). Die Masterseite ist so groß wie das Shape, Maßstab
1:1 (`DrawingSizeType = 1`).

- **NameU nie wortgleich mit einem Visio-Master, der `MatchByName=1` hat** (JD49): Visio legt dann statt
  unseres Masters seinen eigenen aus der Zeichnung ab, ohne Meldung (Gegenprobe 8.12.: „Executive Coin“ in
  eine Zeichnung aus Visios Vorlage „Kreisförmiges Organigramm“ wurde Visios Münz-Karte). Visios
  Schablonen selbst schreiben `MatchByName=0`; die `1` tragen die Dokument-Master in Visios Zeichnungen
  und Vorlagen, etwa der Organigramme (`BELTORGCHART_M.VSTX` …): die Karten „<Art> Belt“, „<Art> Coin“,
  „<Art> Notch“, „<Art> Shapetacular“, dazu „Dynamic connector“, „Dotted-line report“, „Direct Additional
  Manager“, „Team frame“, „Three positions“, „Multiple shapes“, „Title“, „Title/Date“. Neue NameU dagegen
  prüfen (Dokument-Master einer mit Visios Vorlage neu angelegten Zeichnung); die Organigramm-Stile
  hängen „ JFD“ an (`stencils/orgstyles/names`). **Ausnahme: „Dynamic connector“** heißt wie bei Visio
  und wird nicht umbenannt: Visios Verbinder-Werkzeug nimmt den Master dieses Namens aus dem Dokument,
  unsere Verbinder sollen dort Visios sein.
- `BaseID` ist ein fester GUID aus Schablone, NameU und Fassung.
- `UniqueID` hängt zusätzlich vom Inhalt ab (den Zeilen der Fassung ohne Kommentare, dem SVG,
  der Bausprache, dem Schnell-Shape-Merkmal und der Version des Werkzeugs). Ein geänderter
  Master bekommt also beim nächsten Bauen eine neue Kennung, ein unveränderter behält sie (MS-02:
  Abgleich beim Ablegen).
- Beide sind namensbasierte GUIDs (SHA-1, RFC 4122 Version 5), groß geschrieben in
  geschweiften Klammern. Gleiche Quellen ergeben byte-gleiche `.vssx`-Dateien.
- Formeln stehen mit ihrem berechneten Wert in der Datei, Konstanten als Wert mit Einheit
  (`V="1.5748" U="MM"`), `TRUE`/`FALSE` als `1`/`0` mit `U="BOOL"`, Zeichenketten mit `U="STR"`.

Eigene Zellen (Präfix `JFD_`), damit alle fünf Sprachen mit der Datei reisen. Mehrsprachige
Werte stehen in der festen Reihenfolge `de|en|es|it|fr`, `\|` und `\\` maskieren:

| Ort | Zelle | Inhalt |
|---|---|---|
| Dokument-ShapeSheet der Schablone | `User.JFD_Name` | Titel in fünf Sprachen |
| | `User.JFD_Category` | Kategorie aus `stencil.txt` |
| PageSheet des Masters | `User.JFD_Name` | Namen in fünf Sprachen |
| | `User.JFD_Prompt` | QuickInfos |
| | `User.JFD_Keywords` | Suchbegriffe je Sprache |
| | `User.JFD_Text` | Text des Shapes, wenn es einen hat |
| | `User.JFD_Quick` | `1`: Schnell-Shape (MS-04) |
| | `User.JFD_Tr1`, `JFD_Tr2` … | `Zellbezug|de|en|es|it|fr` für übersetzte Zellen des Master-Shapes; der Bezug ist `Abschnitt.Zeile.Zelle` mit dem VSDX-Abschnittsnamen, die Zeile ihr Name oder ihr Index, z. B. `Control.Row_1.Tip|…` oder `Connection.0.Prompt|…`; eine Einzelzelle nur mit ihrem Namen (`Comment|…`) |

Beim Ablegen schreibt JFDiagrammer den Namen der aktuellen Sprache als `Name` ins Dokument und
behält `NameU` als Schlüssel (LG-04). Übersetzte Zellen und der Text kommen ebenfalls in der
aktuellen Sprache auf die Instanz.

**Ebenen und Kategorien (JD52, SH-G02):** Mit `layer:` bekommt die Masterseite je Ebene eine Zeile im
Abschnitt `Layer` (Name in der Bausprache, `NameUniv`, sichtbar, gedruckt, fangend, klebend, Farbe 255 wie
`Transaction::add_layer`) und `User.JFD_Layer<n>` mit den fünf Namen (`de|en|es|it|fr`); jedes Shape des
Masters (auch Teile und Grafik-Untershapes) steht mit `LayerMember` darauf. Beim Ablegen bringt der Master
seine Ebenen auf die Seite (`instance::place`, `bring_layers_in`), benannt in der Sprache des Ablegens; eine
Ebene der Seite mit gleichem `NameUniv` wird genommen, keine zweite angelegt (so auch Visios eigene Ebene
„Connector“). `shape_categories:` schreibt `User.msvShapeCategories` an das Master-Shape. Beides geht in die
`UniqueID` ein; ein Master ohne Ebene und Kategorie behält seine. Die Ebenen folgen Visios eigener Schablone
derselben Art (ihre NameU, aus Visio 16 gelesen; Zuordnung je Gruppe im JD52-Abgleich). Hat Visio dort keine
Ebene, bekommen unsere Master keine (Grundformen, Blöcke, Pfeile, Netzwerk, AWS, UML …); für Gruppen ohne
Visio-Gegenstück gilt die eigene Zuordnung (`Network`, `Software`, `Security`).

**Zusammenführen (in Visio 16 gemessen, JD52):** Visio legt ein Shape auf die Ebene der Seite mit demselben
*Namen* (ohne Groß-/Kleinschreibung); `NameUniv` beachtet es dabei nicht. JFDiagrammer nimmt die Ebene mit
demselben `NameUniv`. Legt Visio Shapes beider Programme auf eine Seite und heißt unsere Ebene in der
Sprache der Zeichnung anders als Visios, stehen dort zwei Ebenen mit gleichem `NameUniv`. Die deutschen Namen
in `stencil::LAYERS` sind deshalb die von Visios deutschen Schablonen (Entscheidung des Nutzers 2026-12-16,
eine Ausnahme von den eigenen Begriffen), auch wo sie holpern („Eröffnungselement“, „Extras“). Für
`Controls`, `Media Controls` und `Navigation Controls` hat Visio mehrere deutsche Namen; unsere sind
„Websteuerelemente“, „Medien“ und „Webnavigation“. Spanisch, Italienisch und Französisch sind eigene
Übersetzungen (nicht verglichen). Zwei Ebenen dürfen in keiner Sprache gleich heißen.

**`layers.txt`:** Die Zuordnung steht je Ordner in `layers.txt` neben `stencil.txt`, von Hand gepflegt; die
`make_*.py` schreiben `stencil.txt` und die Master neu, diese Datei lassen sie stehen. Vor dem ersten
Abschnitt gelten `layer:` und `shape_categories:` für alle Master (wie in `stencil.txt`, das sie dann nicht
auch setzen darf); ein Abschnitt `[stem, stem_*]` setzt sie für die Master, deren Dateistamm passt (`*` für
beliebig viele Zeichen; der erste passende Abschnitt zählt, `-` für keine). Ein Abschnitt, der keinen Master
trifft, ist ein Baufehler, ebenso `layer:` im Abschnitt für einen Master, der seine Ebene selbst im Kopf
setzt; ein Master mit eigener `msvShapeCategories`-Zeile behält seine Kategorien. Verbinder (Dynamic
connector und die Verbinder einer Gruppe, deren Visio-Schablone sie dort hat) stehen auf `Connector`;
Linienmuster, Linienenden und versteckte Master (`line_pattern`, `line_end`, `hidden`) auf keiner. Derselbe
Master als Kopie in mehreren Schablonen (gleicher NameU, gleicher Text) bekommt überall die Ebenen und
Kategorien der Schablone, aus der er stammt (etwa die Unterschränke in `bath_kitchen` die aus `cabinets`, die
Beschriftungen in `interior` und `site_exterior` die aus `annotations`), damit derselbe Master aus jeder
Schablone gleich abgelegt wird.
`walls` setzt seine Ebenen über `make_walls.py` in den Master-Köpfen. Prüfen:
`diagramiotest --check --only stencils/layers`.

## Netzwerk und Rack (JD13)

Neun Schablonen der Kategorie `network`: `net_computers` (SH-140), `net_detailed` (SH-142),
`net_peripherals` (SH-151), `net_locations` (SH-153), `net_symbols` (SH-156), `net_servers`
(SH-158), `rack_freestanding` (SH-145), `rack_equipment` (SH-146), `rack_servers` (SH-147).

- **Grafiken:** aus dem gemeinsamen Symbolsatz von JFNetworker und JFDiagrammer
  (`../symbols/`, F9, SH-G09; später ein eigenes Repository als git-Submodule), angesprochen mit
  `svg: ../../symbols/network/router.svg`. Der Ordner hat eine eigene README mit Stilregeln.
- **Gemeinsame Abschnitte** in `net_common/` (kein `stencil.txt`, per `include:`):
  `symbol.inc` (24 x 18 mm, Name unter dem Symbol), `asset.inc` (Inventar, `ShapeClass`,
  `User.visLegendShape`), `network.inc` (Adressen), `computer.inc` (Betriebssystem, CPU …),
  `location.inc` (Standorte), `rackdev.inc` (19-Zoll-Einschübe). Die Zeilennamen der Shape-Daten
  sind Visios (`AssetNumber`, `IPAddress` …), Bezeichnungen und Werte eigene.
- **Rack (VL-52):** Masterseiten im Maßstab 1:20 (`scale:`). Gestell und Schrank: Höhe =
  Sockel + Kopf + HE x 44,45 mm aus `Prop.RackUnits`; beim Ziehen schickt `SETATREF` die
  gerundete HE-Zahl in die Shape-Daten (`size:` gibt die Anfangsgröße). Sie sind Container für
  die Kategorie `RackEquipment` und haben auf jeder HE-Grenze der linken Schiene einen
  Verbindungspunkt „nach innen“. Einschübe (`rackdev.inc`): 482,6 mm breit, Höhe aus
  `Prop.RackUnits` ebenso, ein Verbindungspunkt „nach außen“ unten links, mit dem sie in
  JFDiagrammer (`diagram_core::dock`, App `rack.rs`) und in Visio auf den HE einrasten.
- **Besondere Master:** `ethernet` und `ring_network` (acht Steuerpunkte, deren Leitungen zu den
  Geräten führen; in Visio kleben sie), `legend` (JFDiagrammer schreibt die Zählung, App
  `legend.rs`), `dialup` (Wählverbindung, ein 1D-Shape mit Blitz), `dim_horizontal` und
  `dim_vertical` (JD15: Bemaßungen der Rack-Schablone, 1D mit aufrechtem Kasten; ein Textfeld zeigt
  den waagerechten bzw. senkrechten Abstand der Enden, der gelbe Punkt verschiebt die Maßlinie;
  Pfeile und Text in Papiermaß über `ThePage!DrawingScale/ThePage!PageScale`).
- Vorlagen: `templates/network` (VL-50), `templates/network_detailed` (VL-51), `templates/rack`
  (VL-52, Seite 1:20).
- Prüfen: `diagramiotest --check --only stencils/network`, Ansicht
  `diagramiotest --write-network-previews DIR`, Visio-Gegenprobe
  `diagramiotest --write-network-gegenprobe DIR`.
