# Mitgelieferte Vorlagen – Quellformat

Die Vorlagen von JFDiagrammer (VL-02, FEATURES.md 5.1) entstehen beim Bauen aus den Textdateien
in diesem Ordner, genau wie die Schablonen (PLAN.md V2, `../stencils/README.md`). Das Build-Skript
der App (`build_steps.rs`) baut zuerst die Schablonen, dann mit `diagram_io::template` jede
Vorlage als `.vstx`, metrisch und US, und bettet sie ein. Eine eingebaute Vorlage ist also eine
gewöhnliche Visio-Vorlage: Die App öffnet eingebaute und eigene Vorlagen (VL-03, EX-11) mit
demselben Code, und Visio öffnet die gebauten Dateien auch.

Alles hier ist eigene Arbeit: Seiten, Texte, Startdiagramme, Regeln. Aus Visios Vorlagen wird
nichts übernommen. Visios Namen für Teile, Elemente, Attribute und Zellen werden für die
Kompatibilität verwendet, Inhalte und Werte sind eigene.

```
templates/
  flowchart/              eine Vorlage je Ordner
    template.txt          Name, Beschreibung, Kategorie, Schablonen, Seiten, Formatvorlagen
    sample.starter        ein Startdiagramm (optional, beliebig viele)
    rules.txt             ein Regelsatz (optional)
```

Ausgabe je Vorlage und Fassung (`m` metrisch, `u` US):

- `<file>_m.vstx`, `<file>_u.vstx`: die Vorlage selbst (im Katalog „Leer“)
- `<file>-<starter>_m.vstx`, `<file>-<starter>_u.vstx`: je Startdiagramm eine eigene Vorlage,
  die dieselben Einstellungen hat und auf der ersten Seite die Shapes des Startdiagramms trägt

`JFDiagrammer --write-templates ORDNER` schreibt alle gebauten Vorlagen zum Ansehen in Visio in
einen Ordner (wie `--write-stencils`).

## Gemeinsame Regeln

Wie bei den Schablonen (`../stencils/README.md`, „Gemeinsame Regeln“): UTF-8, `#`-Kommentare,
Kopfzeilen `schlüssel: wert`, Abschnitte `[Name]`, Zeilen mit Kopf in Spalte 1 und Zellen
`Zelle = Wert` durch `;` getrennt, eingerückte Folgezeilen, die Endungen `.de .en .es .it .fr`
und `.metric`/`.us`. Fehler nennen Datei, Zeile und Grund; unbekannte Schlüssel, Abschnitte und
Zellen sind Fehler.

Längen sind Konstanten mit Einheit (`40 mm`, `1.5 in`); jede Länge, die von der Fassung abhängt,
bekommt eine `.us`-Zeile. In Vorlagen stehen keine Formeln außer in den Regeln.

## template.txt

### Kopf

| Schlüssel | Pflicht | Bedeutung |
|---|---|---|
| `template` | ja, erste Kopfzeile | universeller Name der Vorlage, z. B. `Basic Flowchart` |
| `file` | ja | Dateistamm der Ausgabe, z. B. `flowchart` |
| `name.<sprache>` | ja, alle fünf | Titel im Katalog |
| `description.<sprache>` | ja, alle fünf | Beschreibung in der Vorschau des Katalogs |
| `category` | ja | Kategorie im Katalog, dieselbe Liste wie bei Schablonen: `general`, `flowchart`, `business`, `engineering`, `network`, `maps`, `software`, `schedule`, `extras` |
| `order` | nein | Platz im Katalog, kleinere Zahl zuerst (Standard 100); P1: Leere Zeichnung 10, Standarddiagramm 20, Standardflussdiagramm 30, Funktionsübergreifend 40, Netzwerk 50–59, Rack 60 |
| `stencils` | nein | die Schablonen, die mit der Vorlage aufgehen, durch Komma getrennt, in der Reihenfolge der Seitenleiste. Genannt wird der Dateistamm der eingebauten Schablone (`file` in ihrer `stencil.txt`, z. B. `standard`); das Werkzeug prüft, dass es sie gibt |
| `active` | nein | die Schablone, die aufgeklappt ist (Standard: die erste) |
| `design` | nein | Design aller Seiten: `NetLab` (Standard), `Contour`, `Contrast` (`diagram_core::design::catalog`) |
| `variant` | nein | Variante des Designs, 1–4 (Standard 1) |
| `registers` | nein | Kontextregister, die die Vorlage mitbringt (VL-04), durch Komma getrennt. Bekannt: `cff` (Register „Funktionsübergreifendes Flussdiagramm“), (JD28) `orgchart` (Register „Organigramm“), (JD33) `timeline` (Register „Zeitachse“), (JD40) `gantt` (Register „Gantt-Diagramm“), `calendar` (Register „Kalender“), (JD51) `plan` (Register „Plan“ der Baupläne), `space_plan` (dasselbe Register in der Form für den Raumplan), `process` (Register „Verfahrenstechnik“). Das Register kommt mit `User.JFD_Registers` in jede Zeichnung aus der Vorlage und bleibt beim Speichern; Zeichnungen, die Visio aus seinen Vorlagen anlegt, erkennt die App an Visios Add-on-Ereignissen (`template::visio_registers`) |
| `rules` | nein | Datei mit einem Regelsatz (siehe unten) |
| `starters` | nein | die Startdiagramme, durch Komma getrennt, ohne Endung `.starter`, in Katalog-Reihenfolge |
| `default` | nein | was der Katalog vorwählt: `blank` (Standard) oder ein Startdiagramm (sein Eintrag in `starters` oder sein universeller Name) |
| `blank` | nein | `false`: die Vorlage ohne Startdiagramm erscheint nicht im Katalog (etwa wenn jede Fassung ein Startdiagramm braucht); gebaut wird sie trotzdem (`BuiltTemplate::listed` ist `false`, `build_steps.rs` lässt sie aus `templates.rs` weg). Verlangt `default: <Startdiagramm>`. Standard `true` |
| `language` | nein | Sprache der Texte in der Datei (Seitennamen, Shape-Texte, Regeln); Standard `de` |

### Abschnitte

| Abschnitt | Inhalt |
|---|---|
| `[PageSheet]` | Zellen des Seitenblatts für jede Seite der Vorlage: `PageWidth`, `PageHeight`, `PageScale`, `DrawingScale`, `DrawingScaleType`, `DrawingSizeType`, `PrintPageOrientation`, `PageLeftMargin` … (die Liste steht in `lib/diagram_io/src/template.rs`, `PAGE_CELLS`). Fehlt eine Zelle, gilt die Vorgabe neuer Zeichnungen: A4 (metrisch) bzw. Letter (US) quer, Maßstab 1:1. Steht `PageWidth` oder `PageHeight` ohne `PrintPageOrientation` da, folgt die Ausrichtung der Größe (höher als breit: hoch, `1`, sonst quer, `2`) |
| `[Layer]` | Ebenen jeder Vordergrundseite, Zeilen `Row` mit `Name.<sprache>`, `Visible`, `Print`, `Active`, `Lock`, `Snap`, `Glue` (`TRUE`/`FALSE`), `Color` (0–255). Der universelle Name (`NameUniv`) ist der englische; die fünf Namen stehen im Seitenblatt in `User.JFD_LayerN` (Ebene mit IX N−1) |
| `[Style <NameU>]` | Zellen einer Formatvorlage, z. B. `[Style Normal]` mit `Char.Size = 8 pt` (Zeile 0 von Character und Paragraph als `Char.<Zelle>` und `Para.<Zelle>`, sonst Einzelzellen wie `LineWeight`, dieselben Namen wie in `[Shape]` eines Masters). Bekannte Formatvorlagen: `No Style`, `Theme`, `Normal`, `Connector`, `Guide`, `Text Only` (`diagram_io::blank`) |
| `[Pages]` | weitere Seiten nach der ersten (siehe unten) |

Maßstab: `PageScale` ist die Länge auf dem Papier, `DrawingScale` die Länge in der Wirklichkeit.
(JD31) Pläne (Kategorie `maps`) liegen auf A3 bzw. Tabloid (Grundriss 1:50 und Schriftfeld), die übrigen
Vorlagen auf A4 bzw. Letter, (JD48) auch die Wegbeschreibungen (Skizzen 1:1); diagramiotest `templates/page` prüft das.
1:20 metrisch also `PageScale = 1 mm; DrawingScale = 20 mm; DrawingScaleType = 3`, in US etwa
`PageScale.us = 1 in; DrawingScale.us = 20 in`. Einheit der Anzeige ist die Einheit, in der
`PageWidth` geschrieben ist (`U="MM"`, `U="IN"`).

### Seiten

Jede Vorlage hat mindestens eine Vordergrundseite, `Page-1`. Weitere Seiten stehen in
`[Pages]`, je Zeile eine:

```
[Pages]
Page-2:       Name.de = "Seite-2"; Name.en = "Page-2"; ...
Background-1: Background = TRUE; Name.de = "Hintergrund-1"; ...
```

Zeilenkopf ist der universelle Name der Seite. Zellen: `Name.<sprache>` (alle fünf),
`Background = TRUE`, `BackPage = "<NameU>"` (die Hintergrundseite dieser Seite). Den Namen der
ersten Seite setzt `page1.<sprache>` im Kopf (Standard „Seite-1“, „Page-1“, „Página-1“,
„Pagina-1“, „Page-1“); eine Zeile `Page-1:` in `[Pages]` gibt ihr mit `BackPage` (nur dieser
Zelle) eine Hintergrundseite. Das Seitenblatt jeder weiteren Seite ist eine Kopie des ersten
(nach `[PageSheet]`).

## Startdiagramme (`*.starter`)

Ein Startdiagramm (VL-01) ist eine Vorlage mit Inhalt auf der ersten Seite: ein Beispiel, das der
Nutzer abwandelt, und ein Tipp-Shape, das er löscht.

### Kopf

| Schlüssel | Pflicht | Bedeutung |
|---|---|---|
| `starter` | ja, erste Kopfzeile | universeller Name; der Dateistamm der Ausgabe ist `<file>-<starter>` |
| `name.<sprache>` | ja, alle fünf | Name im Katalog, z. B. „Waagerecht“, „Beispiel: Bestellung“ |
| `description.<sprache>` | nein | eigene Beschreibung (sonst die der Vorlage) |
| `stencils` | nein | (JD49) die Schablonen, die diese Fassung statt der der Vorlage öffnet (durch Komma getrennt, die erste aufgeklappt), etwa die Schablone eines Organigramm-Stils: `orgchart/coin.starter` öffnet `org_coin` und `callouts`. Eine Schablone, die es nicht gibt, ist ein Baufehler |
| `layout` | nein | (JD28) `orgchart`: nach den Shapes wird jedes Organigramm der Seite unter seiner Wurzel angeordnet wie Organigramm › Neu layouten (`diagram_core::orgchart::relayout`): die Wurzeln (Karten ohne Vorgesetzte) bleiben, wo die Datei sie hinstellt, die übrigen Karten bekommen ihren Platz, die Berichtslinien werden geklebt und verlegt, wie die Anordnung es will. Die Reihenfolge der Untergebenen ist die ihrer Plätze in der Datei. Beispiel: `orgchart/sample.starter`. (JD40) `schedule`: Zeitachsen bekommen ihre Skala und die Marker darauf ihre Formeln (`timeline::attach`), ein Jahreskalender seine zwölf Monate (`calendar::layout_year`), lose Gantt-Zeilen werden Zeilen des Rahmens darüber und die Skala passt sich an (`gantt::adopt`; `User.JFD_GPreds = "1;2"` nennt die Vorgänger nach Nummer), PERT-Knoten bekommen die Formeln ihres Netzes (`pert::relink`). Beispiele: `timeline/sample.starter`, `calendar/year.starter`, `gantt/sample.starter`, `gantt/pert.starter` |

### `[Shapes]`

Je Zeile ein Shape; der Zeilenkopf ist ein Name nur für diese Datei (`start:`). Die Zeilen
werden der Reihe nach angelegt, spätere liegen oben.

| Zelle | Bedeutung |
|---|---|
| `Stencil`, `Master` | Dateistamm der Schablone und `NameU` des Masters (`Stencil = "flowchart"; Master = "Process"`). Das Werkzeug übernimmt den Master in die Vorlage, wie das Ablegen in der App |
| `PinX`, `PinY` | Position (Mitte des Shapes, Länge) |
| `Width`, `Height` | Größe (Länge), sonst die des Masters |
| `Angle` | Drehung (`90 deg`) |
| `Text.<sprache>` | Text in allen fünf Sprachen; ohne ihn der Text des Masters; (JD29) `\n` ist ein Zeilenumbruch; (JD34) die Marken der Mastertexte gelten auch hier: `{cp N}` beginnt den Lauf der Zeile N von `[Character]` des Masters (eine Marke ohne Zeile ist ein Baufehler), `{fld N}` ein Feld (`templates/c4`: fetter Name über Art und Beschreibung) |
| `Tip` | `TRUE`: das Tipp-Shape. Es bekommt `User.JFD_Tip`; die App wählt es nach dem Anlegen nicht aus und Tests finden es daran |
| `List` | (JD29) statt `PinX`/`PinY`: das Shape wird eine Zeile der Liste in der Zeile davor (Klasse, Entität), hinten angefügt; die Liste legt ihre Zeilen untereinander und wächst (`structure::add_members`, `layout_list`). Beispiele: `uml/class.starter`, `database/crows_foot.starter` |
| `In` | (JD29) das Shape wird Mitglied des Containers in der Zeile davor, der Container wächst um es (Anwendungsfälle in der Systemgrenze: `uml/use_case.starter`) |
| `Stencil`, `Master` mit `From`, `To` | (JD29) ein Verbinder-Master (UML-Beziehung, Krähenfuß-Beziehung) zwischen den Shapes zweier Zeilen davor, beide Enden dynamisch geklebt und verlegt |
| `From`, `To` | statt `Master`: ein dynamischer Verbinder zwischen zwei Shapes dieser Datei (die Zeilennamen von Zeilen davor, keine Verbinder), an beiden Enden dynamisch geklebt (`glue::new_connector`); `Text.<sprache>` beschriftet ihn |
| `Cff` | statt `Master`: ein funktionsübergreifendes Flussdiagramm, `"horizontal"` oder `"vertical"`, mit `Lanes` Bahnen (Standard 2, mindestens 1) und `Phases` Phasen (Standard 1); `PinX`/`PinY` ist hier die linke obere Ecke, `Text.<sprache>` der Titel. Die Master kommen aus der Schablone `cff`, aufgebaut wie die App es tut (`diagram_core::structure::cff::create`) |
| `BeginX`, `BeginY`, `EndX`, `EndY` | (JD26) statt `PinX`/`PinY` (und ohne `Width`, `Angle`): ein 1D-Master an diesen Enden (Längen) |
| `BeginOn`, `BeginPoint`, `EndOn`, `EndPoint` | (JD26) das Ende klebt an Verbindungspunkt `…Point` (ab 1, wie Visios `Connections.X1`) des Shapes der Zeile `…On` davor (kein Verbinder aus `From`/`To`), wie das Kleben in der App (`glue::glue`); braucht `BeginX` … `EndY`. Beispiele: `block/sample.starter` (Pfeile zwischen Blöcken), `cause_effect/fishbone.starter` (Kategorien an der Hauptgräte, Ursachen an den Kategorien) |
| `Actions` | (JD27) Zeilen der `[Actions]` des Masters, `;`-getrennt (`"Type1;Trig2"`), nach dem Ablegen der Reihe nach ausgeführt wie ein Klick im Kontextmenü (`Engine::run_action`): so setzt ein Startdiagramm den Typ eines Shapes (Nachrichten-Startereignis, Sendeaufgabe, bedingter Fluss). Eine Zeile, die der Master nicht hat, ist ein Baufehler. Beispiele: `bpmn/sample.starter` |
| `Prop.<Zeile>` | (JD28) der Wert der Shape-Daten `<Zeile>` eines Master-Shapes (`Prop.Name = "Dr. Anna Berger"`): ein Text oder eine Zahl; mit Sprachendungen in allen fünf Sprachen (`Prop.Title.de = "Leitung"` …), dann steht der Text der Bausprache im Shape und alle fünf in seinem `User.JFD_TrN` (`Property.Title.Value\|de\|en\|es\|it\|fr`), aus dem `to_drawing` die Sprache nimmt. Eine Zeile, die der Master nicht hat, ist ein Baufehler. Beispiel: `orgchart/sample.starter` (die Karten zeigen Name und Titel über Textfelder) |
| `User.<Zeile>` | (JD28) eine User-Zelle des Shapes als Konstante (Zahl, `TRUE`/`FALSE`, Text), angelegt, wenn der Master sie nicht hat (`User.JFD_OrgLayout = 4`: die Untergebenen dieser Karte untereinander) |
| `Controls.<Zeile>.X`, `.Y` | (JD31) die Lage eines Steuerpunkts, den der Master hat, als Länge (`Controls.Line.Y = -700 mm`: der Abstand einer Maßlinie) |
| `Controls.<Zeile>.On`, `.Point` | (JD37) der Steuerpunkt klebt an Verbindungspunkt `.Point` (ab 1, ohne ihn 1) des Shapes der Zeile `.On` davor, wie das Kleben eines gezogenen Steuerpunkts in der App (`pointglue::glue_control`, `LOC(PNT(…))`): der Fluchtpunkt eines perspektivischen Blocks am Fluchtpunkt-Shape (`block_perspective/sample.starter`). Ein Steuerpunkt, den der Master nicht hat, ist ein Baufehler |
| `Sub.<n>.Prop.<Zeile>`, `Sub.<n>.User.<Zeile>` | (JD34) wie `Prop.<Zeile>` und `User.<Zeile>`, aber am n-ten Untershape (ab 1, die Teile des Masters in der Reihenfolge seiner Datei): die Belegung eines Ports im Patchfeld (`Sub.2.Prop.Target = "1.01"`). Ohne Sprachendungen; ein Teil oder eine Zeile, die der Master nicht hat, ist ein Baufehler. Beispiel: `net_docs/sample.starter` |

(JD35) `make_electrical_templates.py` schreibt die Fassungen von VL-40 außer den Grundlagen: `electrical_circuits`
(Schaltkreise und Logik), `electrical_control` (Industriesteuerungen), `electrical_systems` (Elektrische Systeme), je mit
einem Startschaltplan, dessen Leitungen an den Anschlüssen kleben (die Lage der Anschlüsse rechnet das Skript aus).

(JD37) `make_3d_templates.py` schreibt die 3D-Vorlagen `block_perspective` (Blockdiagramm mit Perspektive), `block_3d`
(3D-Blockdiagramm), `workflow_3d` (Arbeitsflussdiagramm 3D) und `network_detailed_3d` (Detailliertes Netzwerk 3D) mit ihren
Startdiagrammen.

(JD34) `make_building_templates.py` schreibt die Vorlagen `escape_plan` (Flucht- und Rettungsplan, A3 1:100), `smart_home`
(Gebäudeautomation) und `net_docs` (Netzwerk-Dokumentation) mit ihren Startdiagrammen.

(JD39) `make_web_templates.py` schreibt die Vorlagen `wireframe_web` (Web-Drahtmodell) und `wireframe_mobile`
(App-Drahtmodell, VL-73) sowie `website_map` (Websiteübersicht, Verbinder wie im Organigramm) und `website_concept`
(Konzeptionelle Website, VL-74) mit ihren Startdiagrammen. Die Drahtmodell-Shapes messen in Pixeln (1 px = 0,2 mm, US
0,008 in): Der Generator schreibt einen Platz im Rahmen einmal in Pixeln und rechnet beide Fassungen daraus; Shapes auf
einem Bildschirm oder Browser werden mit `In` seine Mitglieder.
(JD36) `make_bp_templates.py` schreibt die Vorlagen der Geschäftsprozess-Schablonen: `audit` (Auditdiagramm, mit dem
Regelsatz des Standardflussdiagramms), `fault_tree` (Fehlerbaumanalyse, `RouteStyle 3`: Verbindungen als Baum), `itil`,
`six_sigma` (Startdiagramme House of Quality, vorgewählt, und DMAIC), `tqm` und `value_stream` (Wertstromdiagramm, A3 bzw.
Tabloid) mit ihren Startdiagrammen.
(JD38) `make_pid_templates.py` schreibt die Vorlagen `pid` (R&I-Fließbild, VL-42) und `process_flow`
(Verfahrensfließbild) mit je einem Startdiagramm; die Leitungen kleben an den Stutzen (`BeginOn`/`EndOn`), Armaturen sitzen
zwischen zwei Leitungen, wie sie die App nach dem Ablegen auf eine Leitung hinterlässt.
(JD42) `make_dfd_templates.py` schreibt die Vorlage `dfd` (Datenflussdiagramm, VL-72) mit dem Regelsatz für
Datenflussdiagramme und den Startdiagrammen „Beispiel: Yourdon“ und „Beispiel: Gane-Sarson“: dieselbe Bestellabwicklung in
beiden Notationen, Nummer und Name der Prozesse und Speicher als `Prop.<Zeile>` in fünf Sprachen, die Flüsse als
Verbinder-Master mit `From`/`To`.

(JD41) `make_mech_templates.py` schreibt die Vorlagen `mech_parts` (Teile und Baugruppen, VL-41: Normteile, Toleranzen,
Schweißsymbole, Bemaßung und Titelblöcke; Startdiagramm in echten Maßen, die US-Fassung mit 25,4 mm je Zoll) und `fluid_power`
(Fluidtechnik, VL-41; die Leitungen kleben an den Anschlüssen, Wartungseinheit und Drosselrückschlagventile sitzen zwischen zwei
Leitungen, die Drosselrückschlagventile um 90° gedreht).

(JD43) `make_notation_templates.py` schreibt die Vorlagen `idef0` (IDEF0-Diagramm, VL-24: Formblatt, drei Aktivitäten, die
Pfeile mit `BeginOn`/`EndOn` an den ICOM-Punkten; `glue::glue` verlegt an Punkte geklebte Verbinder selbst) und `sdl`
(SDL-Diagramm, VL-25, A4/Letter hoch: Rahmen, Deklaration, zwei Übergänge mit Flusslinien als Verbinder-Master).

(JD44) `make_svc_templates.py` schreibt die Vorlagen der Haustechnik (VL-62): `hvac_plan` (HLK-Plan) und `plumbing_plan`
(Sanitär- und Rohrleitungsplan) auf der Wohnung des Grundrisses (A3 1:50, US Tabloid 1/4" = 1'-0"; Wände, Türen und Fenster aus
`make_plan_templates.py`), `hvac_control` (HLK-Steuerungslogik, A3 1:1). Die Kanäle kleben mit `BeginOn`/`EndOn` an den Punkten
der Formstücke (deren Lage rechnet das Skript aus Größe und Drehung), Klappen, Volumenstromregler und die Bauteile der
Lüftungsanlage liegen auf der Achse eines Kanals und docken beim Bauen hinein wie Türen in eine Wand (`diagram_core::plan`,
`User.JFD_DockKind`); die Rohrleitungen kleben an den Anschlüssen der Sanitärobjekte und Ventile, Fühler mit `From`/`To` am
Kanal.

(JD45) `make_bld_templates.py` schreibt die Vorlagen von VL-63 (Kategorie `maps`, A3/Tabloid quer, je mit Startdiagramm):
`ceiling_plan` (Deckenspiegel 1:50, US 1/4" = 1'), `site_plan` (Lageplan 1:200, US 1/16" = 1'), `space_plan` (Raumplan 1:100),
`plant_layout` (Fabrikplan 1:100) und `security_plan` (Sicherheits- und Zutrittsplan 1:100, US 1/8" = 1'). Der Flucht- und
Rettungsplan von VL-63 ist JD34s `escape_plan`. Wände und Türen der Startdiagramme rasten wie in JD31 ein; Kameras bekommen
Reichweite und Blickwinkel über `Prop.Range`/`Prop.ViewAngle`. (JD47) Der Lageplan öffnet vorn die Außenanlagen
(Gartenzubehör aktiv) und sein Startdiagramm zeigt Straße, Zufahrt mit Schranke, Parkstreifen (`Prop.Count`) mit Pkw, Fußweg,
Hecke, Maschendrahtzaun, Rasen und Bäume; Wege, Zäune und Hecken sind Streifen mit `Prop.Width` und kleben wie Wände Ende an
Ende. Der Deckenspiegel hat die Rasterdecke (`Suspended ceiling grid` aus `bld_structure`, `Prop.GridX`/`Prop.GridY`) und die
Luftdurchlässe von JD44 (`hvac_diffusers`); Leuchten, Durchlässe und Melder sitzen mittig auf Platten.

(JD48) `make_map_templates.py` schreibt die Vorlagen von VL-64 (Kategorie `maps`, A4/Letter quer 1:1, eine Wegbeschreibung ist
eine Skizze): `directional_map` (Wegbeschreibung: Straßen, Verkehr, markante Gebäude, Stadtbahn, Freizeitanlagen; Startdiagramm
„Beispiel: Anfahrt“) und `directional_map_3d` (Wegbeschreibung 3D: die isometrischen Kacheln und die markanten Gebäude; Startdiagramm
„Beispiel: Anfahrt 3D“, Kacheln von hinten nach vorn auf dem Raster). Das Werkzeug fügt die Straßen der Startdiagramme aneinander und
an Kreuzung und Kurve und lässt die Stationen in die Linie einrasten (`diagram_core::plan`), wie die App beim Ablegen.

(JD31) Nach den Shapes kleben Wände, deren freies Ende auf einer anderen Wand liegt, dort an, und Türen und
Fenster, die auf einer Wand liegen, rasten in sie ein, wie beim Ablegen in der App (`diagram_core::plan`;
Beispiel: `floor_plan/sample.starter`, geschrieben von `make_plan_templates.py`).

```
[Shapes]
start:  Stencil = "flowchart"; Master = "Start/End"
        PinX = 60 mm; PinY = 170 mm; PinX.us = 2.4 in; PinY.us = 6.6 in
        Text.de = "Start"; Text.en = "Start"; Text.es = "Inicio"; Text.it = "Inizio"; Text.fr = "Début"
step:   Stencil = "flowchart"; Master = "Process"; PinX = 60 mm; PinY = 140 mm
        PinX.us = 2.4 in; PinY.us = 5.4 in
        Text.de = "Bestellung prüfen"; ...
c1:     From = "start"; To = "step"
tip:    Stencil = "callouts"; Master = "Tip"; Tip = TRUE; PinX = 230 mm; PinY = 180 mm
        PinX.us = 9 in; PinY.us = 7 in
        Text.de = "Tipp: Ziehen Sie Shapes aus der Seitenleiste auf die Seite. Diesen Hinweis können Sie löschen."
        ...
```

## Regelsatz (`rules.txt`)

Ein Regelsatz zur Diagrammprüfung (VL-20, DA-10). JFDiagrammer prüft erst in P2 (DA-10); die
Vorlage trägt den Regelsatz schon jetzt, Visio zeigt ihn unter „Prozess › Diagramm überprüfen“.

| Schlüssel | Pflicht | Bedeutung |
|---|---|---|
| `ruleset` | ja, erste Kopfzeile | universeller Name (`NameU`) |
| `name.<sprache>` | ja, alle fünf | Name des Regelsatzes |
| `description.<sprache>` | ja, alle fünf | Beschreibung |

Abschnitt `[Rules]`, je Zeile eine Regel, Zeilenkopf ist ihr universeller Name (wie der des
Regelsatzes ohne `.` und `|`):

| Zelle | Bedeutung |
|---|---|
| `Category.<sprache>` | Kategorie (alle fünf) |
| `Description.<sprache>` | was falsch ist, wie es in der Problemliste steht (alle fünf) |
| `Target` | `0` Shape, `1` Seite, `2` Dokument |
| `Filter` | Formel: für welche Ziele die Regel gilt (in Anführungszeichen) |
| `Test` | Formel: wahr, wenn das Ziel die Regel erfüllt (in Anführungszeichen) |

Die Formeln nutzen Visios Prüffunktionen (`ROLE()`, `HASCATEGORY()`, `AGGCOUNT()`,
`GLUEDSHAPES()`, `CONNECTEDSHAPES()`, `ONLAYER()` …) und die Zellen der Shapes, etwa
`User.msvShapeCategories`. Das Werkzeug prüft nur, dass sie sich lesen lassen.

## Was in der `.vstx` steht

- **Paket:** eine Visio-Vorlage (`application/vnd.ms-visio.template.main+xml`), geschrieben mit
  `vsdx::write`. Formatvorlagen und Design wie neue Zeichnungen (`diagram_io::blank`), darauf die
  Zellen aus `[Style …]` und das gewählte Design.
- **Seiten:** Seitenblatt mit den Zellen aus `[PageSheet]`, Ebenen, Seitennamen in der
  Bausprache. Shapes der Startdiagramme sind Instanzen ihrer Master; die Master stehen im
  Dokument.
- **Schablonen (VL-02):** im Fensterteil `visio/windows.xml`, so wie Visio ihn schreibt: ein
  Zeichenfenster (`WindowType='Drawing'`, `ID='0'`) und je Schablone ein Element
  `Window WindowType='Stencil'` mit `Document='jfd_<file>_m.vssx'` (bzw. `_u`; das Präfix hält
  sie von Visios eigenen Schablonen fern, `diagram_io::stencil::file_name`), `ParentWindow='0'`,
  `WindowState='1025'` (angedockt, `visWSDockedLeft | visWSAnchorMerged`) oder `'67109889'` für die
  aufgeklappte (`| visWSActive`) und den Kindern `StencilGroup` 10 und `StencilGroupPos` 1, 2 …
  in der Reihenfolge der Seitenleiste. JFDiagrammer erkennt seine eingebauten Schablonen am
  Dateinamen (nur am Präfix, nie an Visios Namen wie BASIC_M.VSSX); andere Namen sind Pfade, die
  es öffnet, wenn es sie gibt (eigene Vorlagen). Visio findet unsere Schablonen in seinen Ordnern nicht und öffnet die Vorlage
  ohne sie. Das eigene Zeichenfenster ist minimal
  (`<Window ID='0' WindowType='Drawing' WindowState='1073741824' ContainerType='Page' Page='0'/>`,
  maximiert, erste Seite); `set_stencil_windows` behält in einem gelesenen Fensterteil alle
  anderen Fenster wörtlich und gibt neuen Fenstern IDs hinter allen, die der Teil hatte.
- **Regelsatz:** der Teil `visio/validation.xml` (Beziehung
  `http://schemas.microsoft.com/visio/2010/relationships/validation`, Inhaltstyp
  `application/vnd.ms-visio.validation+xml`) mit `Validation › RuleSets › RuleSet › Rule`
  (`RuleFilter`, `RuleTest`) in der Bausprache. [MS-VSDX] beschreibt diesen Teil nicht; Aufbau
  nach Visios Dateien, die Visio-Gegenprobe von JD13 prüft ihn. `pack.rs` verlinkt ihn vom
  Hauptteil aus (ein Teil mit einem Beziehungstyp aus Visios Namensraum).
- **Eigene Zellen** (`JFD_`, mehrsprachig in der Reihenfolge `de|en|es|it|fr` wie bei den
  Schablonen):

| Ort | Zelle | Inhalt |
|---|---|---|
| Dokumentblatt | `User.JFD_Template` | universeller Name der Vorlage (bleibt in Zeichnungen erhalten) |
| | `User.JFD_Name`, `JFD_Description` | Titel und Beschreibung im Katalog |
| | `User.JFD_Category`, `JFD_Order` | Kategorie und Platz im Katalog (`JFD_Order` als Zahl) |
| | `User.JFD_Starter` | Name des Startdiagramms (nur in `<file>-<starter>`), `JFD_Default` = `1` in der Fassung, die der Katalog vorwählt (genau eine je Vorlage); `JFD_Description` ist dort die eigene Beschreibung des Startdiagramms, sonst die der Vorlage |
| | `User.JFD_Registers` | Kontextregister (VL-04), `;`-getrennt; bleibt in Zeichnungen erhalten, damit das Register mit der Zeichnung wiederkommt |
| | `User.JFD_RuleN` | Übersetzungen der Regeln: `RuleSetNameU.RuleNameU|de|en|es|it|fr|de|en|es|it|fr` (Beschreibung, dann Kategorie), `JFD_RuleSetN`: `RuleSetNameU|5 Namen|5 Beschreibungen` des Regelsatzes |
| Seitenblatt | `User.JFD_Name` | Seitenname in fünf Sprachen |
| | `User.JFD_LayerN` | Name der Ebene mit IX N−1 in fünf Sprachen |
| Shape | `User.JFD_Text` | Text in fünf Sprachen |
| | `User.JFD_TrN` | (JD28) Shape-Daten in fünf Sprachen aus `Prop.<Zeile>.<sprache>` (`Property.Title.Value\|de\|en\|es\|it\|fr`, das Format der übersetzten Zellen eines Masters) |
| | `User.JFD_Tip` | `TRUE` am Tipp-Shape (`V='1' U='BOOL'`) |

## Neue Zeichnung aus einer Vorlage

`diagram_io::template::to_drawing(doc, sprache)` macht aus einer gelesenen Vorlage (eingebaut
oder eine `.vstx` des Nutzers) eine neue, unbenannte Zeichnung (DF-05, VL-03):

1. Dokumentart Zeichnung (`.vsdx`), alle Seiten, Master, Formatvorlagen, Designs, der
   Fensterteil und der Regelsatz bleiben.
2. Seitennamen, Ebenennamen, Shape-Texte und Instanznamen kommen in der gewählten Sprache aus
   den `JFD_`-Zellen: der Text aus dem `JFD_Text` des Shapes, sonst aus dem des Masters, wenn das
   Shape einen der Master-Texte zeigt; Name (mit dem „.ID“ einer zweiten Instanz) und übersetzte
   Zellen (`JFD_TrN`) wie beim Ablegen (`instance::place`), soweit das Shape einen ihrer Werte
   zeigt; (JD28) die Shape-Daten aus dem eigenen `JFD_TrN` des Shapes. Name, Beschreibung und
   Kategorien im Regelsatz-Teil kommen in der gewählten Sprache aus `JFD_RuleSetN`/`JFD_RuleN`.
   Danach fallen `JFD_Name`, `JFD_Description`, `JFD_Category`, `JFD_Order`, `JFD_Starter`,
   `JFD_Default`, `JFD_Text`, `JFD_LayerN` und die `JFD_TrN` der Shapes weg. `JFD_Template`,
   `JFD_Registers`, `JFD_Tip` und die Regel-Übersetzungen bleiben. Neu berechnet werden nur die
   geänderten Shapes (und was von ihnen abhängt).
3. Die App öffnet die Schablonen aus dem Fensterteil in dieser Reihenfolge und klappt die aktive
   auf (`template::stencil_windows`).

Speichern als Vorlage (EX-11) schreibt die Zeichnung als `.vstx` und setzt vorher den Fensterteil
auf die offenen Schablonen (`template::set_stencil_windows`).

## Prüfen

- `diagramiotest --check --only templates`: jede Vorlage gebaut, gelesen, geschrieben und wieder
  gelesen (gleiches Modell), Schablonen, Seiten, Zellen, Regelsatz, Startdiagramme,
  `to_drawing`. diagramiotest bettet dafür alle Quellen von `stencils/` und `templates/` ein
  (sein `build.rs`), eine neue Vorlage wird ohne weitere Zeile mitgeprüft.
- `diagramiotest --write-templates ORDNER`: alle `.vstx` und die erste Seite jedes Startdiagramms
  als PNG.
- `JFDiagrammer --write-templates ORDNER`: alle `.vstx` zum Ansehen in Visio.
- Unit-Tests: `cargo test -p jflib-diagram-io --lib` (Parser, Bauen, Fensterteil, `to_drawing`).
