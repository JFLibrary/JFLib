# GameCAD: Plan

Stand 08.12.2026, auf Basis von `main` 7bfeff356. GameCAD (Arbeitsname) ist ein kleines CAD, in dem wir die Stadt von
Spiel 2 ([GAME2.md](GAME2.md)) erst in 2D zeichnen und planen: Umrisse, Arten, Straßen, Gassen, Markt, Park, Fluss,
Brücke. Danach baut die Grammatik der Häuser (Welle 3b) sie aus dem Plan in 3D.

## Warum

- Welle 3b legt den Markt heute von Hand in JFScript an: Koordinaten im Skript. Für eine Stadt von etwa 700 × 600 m und
  eine Welt von 3 × 3 km (S8) ist das blind geplant. Wer plant, will den Plan sehen, verschieben und messen.
- Vorbild ist der Stadtplan aus `render2dtest` ([`cad.rs`](../apps/render2dtest/cad.rs)), den die Pocket Gallery auf
  dem Handy zeigt (Seite „2D-Zeichnung“, G6e3). Er war eine erzeugte Messszene zum Ansehen, kein Editor. GameCAD macht
  daraus ein Werkzeug zum Zeichnen, auf demselben `lib/render2d`. Fang, Griffe, Auswahl, Ebenen und die Überlagerung
  gibt es dort schon ([RENDER2D.md](RENDER2D.md)).

## Was man zeichnet

| Gruppe | Art | Form | Eigenschaften |
| --- | --- | --- | --- |
| Wege | Straße (Haupt-, Nebenstraße) | Mittellinie | Breite (Fahrbahn und Gehwege), Belag (Kopfstein, Pflaster, Schotter), Name |
| | Gasse | Mittellinie | Breite (2,5–5 m), Belag, Name |
| | Weg, Pfad | Mittellinie | Breite, Belag (Park, Feld, Uferweg) |
| | Straßenbahn | Linie auf Straßen | Name oder Nummer; Haltestellen als Punkte auf der Linie |
| | Eisenbahn | Mittellinie | Gleise; der Bahnhof ist ein Sonderbau |
| Wasser | Fluss, Bach | Mittellinie | Breite je Punkt, Fließrichtung |
| | Wasserfläche | Fläche | See, Hafenbecken, Mühlgraben |
| Flächen | Platz | Fläche | Markt, Kirchplatz; Belag |
| | Baublock | Fläche | entsteht aus den Straßen, von Hand änderbar |
| | Parzelle | Fläche | Nutzung (Wohnen, Laden, Werkstatt, Gasthaus, Hof), Geschosse von–bis, Bauweise (Fachwerk, Putz, Backstein, Sandstein; Anteile), Dach |
| | Sonderbau | Fläche | für ein Einzelstück reserviert: Kirche, Rathaus, Bahnhof, Schloss, die Werkstatt des Onkels, Schule … |
| | Grün und Land | Fläche | Park, Garten, Friedhof, Wiese, Acker, Wald, Hof |
| Grenzen | Mauer, Zaun | Linie | Stadtmauer, Parkmauer, Hofmauer; Höhe |
| Punkte | Dinge | Punkt | Brunnen, Denkmal, Baum, Laterne, Bank, Litfaßsäule, Tor, Startpunkt der Figur |
| Übergänge | Brücke | wo ein Weg Wasser kreuzt | Bauart (Stein, Holz, Eisen), Breite; erkannt aus der Kreuzung |
| Gelände (GC5) | Höhen | Punkte, Linien | Höhenpunkte, Höhenlinien, Tal, Schlossberg, Flussbett |

Koordinaten in Metern. Die x-Achse zeigt nach Osten wie die x-Achse von Spiel 2, die y-Achse des Plans nach Norden.
Wie der Plan auf die z-Achse von Spiel 2 abbildet, legt GC1 fest und beschreibt es hier.

## Was GameCAD ableitet

- Straßenflächen aus Mittellinie und Breite, mit sauberen Kreuzungen und Einmündungen (Ecken nach einem Radius gerundet).
- Baublöcke: die Flächen zwischen den Straßen. Das sind die Flächen des ebenen Graphen der Mittellinien, nach innen um die
  halbe Breite versetzt.
- Parzellen: Ein Block wird entlang seiner Straßenseiten geteilt (Breiten etwa 6–14 m, je Block einstellbar). Von Hand
  lassen sich die Grenzen verschieben.
- Brücken, wo ein Weg Wasser kreuzt.
- Zahlen: Flächen, Längen, die Zahl der Häuser, die Dreiecke je Zelle von 128 m (geschätzt, Welle 3a).

## Prüfregeln

Wie die Passungsprüfung von `modeltool`, nur in 2D. Die Befunde stehen in einer Liste und sind im Plan markiert: die
Stelle rot umkreist, die beiden beteiligten Dinge orange und blau, wie auf den Prüfbögen.

- Jede Parzelle grenzt an eine Straße, eine Gasse oder einen Platz: Eine Tür muss erreichbar sein.
- Die Wege bilden ein zusammenhängendes Netz. Ein offenes Ende ist nur als markierte Sackgasse erlaubt.
- Mindestbreiten (Vorschlag): Gasse 2,5 m, Straße 6 m, Straße mit Straßenbahn 8 m.
- Nichts überlappt: Parzellen, Sonderbauten, Wasser und Straßen, außer an Brücken.
- Jede Brücke überspannt das Wasser ganz, und das Wasser fließt durch.
- Die Straßenbahn fährt durchgehend auf Straßen; Haltestellen liegen höchstens etwa 400 m auseinander.
- Alles liegt in der Welt (3 × 3 km).

## Datei und Anbindung an Spiel 2

- **Eigene Textdatei** (Endung `.citymap`): versioniert, Zeile für Zeile, gut lesbar in git-Diffs.
  Derselbe Plan wird Byte für Byte gleich gespeichert.
- **Export als JFScript-Modul** (`citymap.jfs`, Listen von Straßen, Parzellen, Sonderbauten und Punkten). Die Module
  der Stadt (`apps/game2/content/stadt`) importieren es, JFScript bleibt dabei, wie es ist. Damit ist der Plan die
  eine Wahrheit für die Lage, und die Grammatik baut darauf die Häuser.
- **Export als Bild** (PNG über den CPU-Weg von render2d) zum Ansehen und für die Prüfbögen; PDF und DXF später.

## Bedienung

- Eine Fenster-App `apps/gamecad` (Titel „GameCAD“, App-ID `org.jflib.gamecad` wie `org.jflib.modeltool`), erst auf dem
  Desktop. Der Zeichenbereich ist `lib/render2d`, Menüs und Leisten kommen aus `lib/ui`.
- **Ansicht:** verschieben und zoomen (Maus und Rad, Touch später), Maßstabsleiste, Nordpfeil, Koordinaten in Metern,
  ein Raster.
- **Werkzeuge:** Auswahl, Straße, Gasse, Weg, Fluss, Fläche (Art wählen), Punkt (Art wählen), Brücke, Messen. Später
  kommt dazu, ein Bild hinterlegen zu können, etwa eine eingescannte Skizze zum Nachzeichnen.
- **Bearbeiten:** Fang (Endpunkt, Mitte, Schnitt, Lot, Raster) und Griffe aus `render2d`; die Eigenschaften der Auswahl
  in einer Seitenleiste; Ebenen je Art ein- und ausblenden; Rückgängig und Wiederholen; Öffnen und Speichern.
- **Prüfen:** Die Befunde stehen als Liste da; ein Klick springt zur Stelle.
- **3D-Vorschau (GC4):** der Plan als einfache Baukörper (Parzellen nach ihren Geschossen hochgezogen, Straßen, Wasser,
  Bäume) in `render3d`, zum Umsehen. Später baut „Stadt bauen“ die echte Grammatik über `modeltool`.

## Stufen

| Stufe | Inhalt |
| --- | --- |
| GC1 Kern | Datenmodell, Datei, Prüfregeln, JFScript-Export, `gamecad --check` ohne Fenster, Bilder des Plans über den CPU-Weg von render2d |
| GC2 Editor | Fenster, Werkzeuge, Fang, Griffe, Eigenschaften, Ebenen, Rückgängig, Öffnen und Speichern |
| GC3 Ableitungen | Straßenflächen mit Kreuzungen, Blöcke, Parzellen, Brücken; die Geometrie allgemein in `lib/geom` |
| GC4 3D-Vorschau | Baukörper in `render3d` |
| GC5 Gelände | Höhenpunkte und Höhenlinien; Tal, Schlossberg, Flussbett; daraus das Höhenfeld von Spiel 2 |
| GC6 Anbindung | die Module der Stadt bauen aus dem Plan; `modeltool` baut die ganze Stadt; Zellen (Welle 3a). **Gebaut** (Welle 4c, 09.12.2026): siehe „Stand GC6“ am Ende |
| GC7 Handy | später und ohne Eile (der Nutzer am 08.12.2026: erst einmal unwichtig) |

## Jetzt (08.12.2026)

Zwei Agenten laufen neben Welle 3 von Spiel 2 (Opus 5.5 auf xhigh; mit Welle 3 sind es fünf):

- **gamecad-app:** GC1 und GC2 in `apps/gamecad`, dazu ein erster Entwurf der Stadt als Plan zum Weiterzeichnen: Fluss
  im Tal, Markt, Straßen und Gassen, Bahnhof, Brücke, Schlossberg mit Park, Straßenbahnlinie, Felder.
- **gamecad-geom:** die Geometrie von GC3 in `lib/geom`, allgemein und nur als Ergänzung. Aus einem Netz von
  Mittellinien mit Breiten werden Straßenflächen mit Kreuzungen; die Flächen des ebenen Graphen werden Blöcke; ein Block
  wird entlang seiner Straßenseiten in Parzellen geteilt. Dazu Unit-Tests.

Danach: Durchsicht, zusammenführen, GC3 in der App verdrahten, Bilder für den Nutzer. GC4 bis GC7 je mit einem Ja.

## Fragen an den Nutzer

Entschieden vom Nutzer am 08.12.2026:

- Das Werkzeug heißt **GameCAD**; die Dateiart ist englisch: **`.citymap`** (der JFScript-Export `citymap.jfs`).
- **Der Plan ist die eine Wahrheit** für die Lage der Stadt. Welle 3b legt den Markt noch im Skript an, in einem
  eigenen Datenmodul, und zieht danach auf den Export des Plans um.
- **Das Handy ist erst einmal unwichtig.** Gemeint war nur, dass das alte Test-CAD auf dem Handy lief.
- **Das Gelände kommt in GameCAD** (GC5): die Höhen der Welt (Tal, Flussbett, Hänge, Schlossberg) als Höhenpunkte und
  Höhenlinien im selben Plan, weil Straßen, Fluss und Häuser von ihnen abhängen. Gebaut wird es in seiner Stufe, nach
  einem Ja; Datenmodell und Datei bleiben bis dahin dafür offen.

## Weitere Entscheidungen (08.12.2026)

- **Entwurf 2 wird eine gewachsene, verwinkelte Altstadt** (der Nutzer nach den Bildern von Entwurf 1, der ein
  regelmäßiges Raster ist): krumme Gassen, ein unregelmäßiger Markt, die Kirche auf ihrem eigenen Platz, ein Ring auf der
  alten Stadtmauer; davor das regelmäßigere Bahnhofsviertel der Zeit um 1890. Die Parzellen leitet GC3 aus den Blöcken
  ab. Entwurf 1 bleibt als Beispiel.
- **GameCAD bekommt das Aussehen von JFDiagrammer**, wenn GC3 und Entwurf 2 fertig sind: der Stil NetLab statt WinUI,
  das Menüband aus `lib/ui` (`ribbon`, `ribbon_shell`) mit einer Datei-Seite (Backstage) und Zugriffstasten, Register
  Start, Zeichnen, Ableiten, Ansicht und Prüfen, angedockte Seitenleisten für Eigenschaften, Ebenen und Befunde, eine
  Statusleiste; geprüft an Bildschirmfotos neben JFDiagrammer.
- **GameCAD wird allgemein** (der Nutzer am 09.12.2026): ein Werkzeug für jedes Spiel mit JFLib, nicht nur für Spiel 2,
  dessen Teile (Häuser, Bäume, Laternen) es heute kennt. Umgebaut wird später, zusammen mit der Engine-IDE. Bis dahin
  bekommt es keine Punktarten nur für ein Spiel, sondern eine allgemeine **Markierung**: ein Punkt mit Namen und
  Richtung, den das Spiel selbst deutet (Spiel 2 etwa `auto_onkel` für den Platz des Wagens).

## Stand GC1 und GC2 (08.12.2026)

Gebaut auf dem Zweig `claude/gamecad-app` (Basis 49b18e74b), noch nicht gemergt; die App `apps/gamecad`
([README](../apps/gamecad/README.md): Bedienung, Prüfregeln, Dateiformat, Export). Die Entscheidungen des Nutzers vom
08.12.2026 sind umgesetzt: Dateiart `.citymap`, Export `citymap.jfs`, der Plan als die eine Wahrheit (der Export ist
vollständig und stabil), kein Gelände und kein Touch.

**GC1, der Kern** (ohne Fenster):

- **Datenmodell** (`src/model.rs`): jede Art der Tabelle oben außer dem Gelände, mit den Eigenschaften der Tabelle;
  Nummern werden nie zweimal vergeben (`next` im Kopf), so bleiben Verweise (Brücke auf Weg und Wasser, Haltestelle
  auf Linie) und die Nummern im Export stabil; alle Werte auf den Zentimeter. Baublöcke und Parzellen haben ein
  Merkmal `derived` (von GC3 aus den Straßen gemacht, es darf sie neu machen); von Hand gezeichnete fasst GC3 nicht an.
- **Koordinaten** (hier festgelegt): Meter, x nach Osten, y nach Norden; die Welt ist ein Quadrat von 3072 m (24 Zellen
  von 128 m) um den Ursprung. Spiel 2 bildet (x, y) auf seinen Boden (x, z) mit **z = −y** ab: seine z-Achse zeigt nach
  Süden (das Tal der Testlandschaft fällt nach +z, ein Gieren von 0 blickt nach −z). Richtungen von Punkten in Grad
  im Uhrzeigersinn von Norden (das Gieren von Spiel 2 ist minus dieser Wert).
- **Datei** (`src/format.rs`): Text, versioniert (`citymap 1`), eine Angabe je Zeile, Schlüsselwörter englisch wie die
  Dateiart, Namen deutsch; derselbe Plan gibt dieselben Bytes. Der Leser meldet Fehler mit Zeile und Grund und stürzt
  nie ab (Tests: jede Kürzung des Probeplans, Tausende geänderter Bytes, auch am Entwurf; was er nimmt, schreibt er
  gleich zurück). Eine Datei einer neueren Version verweigert er klar, statt beim Speichern zu verlieren, was er nicht
  kennt.
- **Prüfregeln** (`src/checks.rs`) auf der gezeichneten Geometrie (Mittellinien mit ihren Breiten, Flächen, wie sie
  gezeichnet sind), ohne GC3: Welt, Zugang jeder Parzelle und jedes Sonderbaus (mit ihrer Vorderseite), das Wegenetz
  mit markierten Sackgassen, Mindestbreiten (die Vorschläge oben, bei Straßen die Fahrbahn), Überlappungen (Flächen
  über `geom::region`, Bänder über Abstände; Wasser nur unter Brücken), Brücken, Straßenbahn und Haltestellen, ein
  Startpunkt. Die Befunde sortiert, auf jedem Ziel gleich; dazu Prüfbögen wie die von `modeltool`
  (`gamecad --pruefen`: die Stelle rot umkreist, das eine Ding orange, das andere blau).
- **Export** (`src/export.rs`): `citymap.jfs`, Listen je Art in den Koordinaten des Bodens von Spiel 2 (`[x, z]`), Ringe
  gegen den Uhrzeigersinn von oben, jede Parzelle mit ihrer Vorderseite (`front`: Kante, Punkte, der Weg). JFScript
  liest ihn, wie es ist: die Tests führen ihn im VM der Crate `script` aus, `modeltool` hat ihn als Modul importiert
  (`geom.prism` je Parzelle, siehe README).
- **Bilder** über den CPU-Weg von `render2d` (`gamecad --png`, die Prüfbögen), auf jedem Ziel dieselben Bytes.
- **Beschriftung** (`src/labels.rs`, nach der Durchsicht): die Namen nach Vorrang (Plätze und Sonderbauten, dann
  Straßen, Gassen, Wege, Bahn und Fluss, dann Läden, Haltestellen und Punkte, zuletzt Grün und Wasser); jeder
  probiert einige Plätze (entlang der Linie, in der Fläche aufrecht oder längs, um den Punkt) und nimmt den ersten,
  der keinen anderen Namen, kein Zeichen eines Punkts und kein Band eines anderen Wegs berührt; sonst kleiner, sonst
  fällt er weg (Plätze und Sonderbauten bleiben immer). Die Namen stehen in Metern, also gilt eine Platzierung für
  jeden Zoom, im Editor wie im Bild; im Entwurf 93 Namen, keiner über einem anderen oder einem Zeichen.
- **Die Prüfung in `modeltool`:** `apps/gamecad/tools/stadt_aus_plan.jfs` importiert den Export des Entwurfs und zieht
  jede Parzelle nach ihren Geschossen hoch (`geom.prism`): 335 Häuser, 9 Sonderbauten, 6 Plätze, geschlossen, Normalen
  außen.

**GC2, der Editor** (`src/app.rs`, `view.rs`, `tools.rs`, `panel.rs`): eine schlichte Menü- und Werkzeugleiste aus
`lib/ui` statt eines Menübands: GameCAD hat zehn Werkzeuge und ein Dutzend Befehle, ein Band wie in JFDiagrammer
bliebe leer. Die Ansicht ist `render2d` in einem `ui.gpu_view` (verschieben, zoomen, Maßstab, Nordpfeil, Raster,
Koordinaten), auf der GPU oder über den CPU-Weg. Werkzeuge: Auswahl (Klick, Rahmen, Griffe, Verschieben), Straße,
Gasse, Weg, Fluss, Linie (Straßenbahn, Eisenbahn, Mauern, Landstraße), Fläche (Art wählen), Punkt (Art wählen),
Brücke (aus der Kreuzung von Weg und Wasser), Messen; Fang auf Endpunkt, Mitte, Schnitt, Lot und Raster aus
`render2d`; Eigenschaften der Auswahl, Ebenen je Art, Rückgängig und Wiederholen, Neu, Öffnen, Speichern, Speichern
unter; die Befunde als Liste, ein Klick springt zur Stelle; Export als JFScript-Modul und als Bild aus dem Menü.

**Der erste Entwurf** (`apps/gamecad/plans/entwurf_1.citymap`, einmal erzeugt von `tools/entwurf_1.py`, von jetzt an
von Hand weiterzuzeichnen): die Altstadt in ihren Wällen um den Markt (Rathaus, Kirche St. Martin, Marktbrunnen, die
Uhrmacherei Haberland des Großonkels, Läden, das Gasthaus „Zum Goldenen Hirsch“, Fachwerkgassen), das Bahnhofsviertel
mit Bahnhof und Post, die Kalme mit der Alten Brücke und dem Uferweg, die Festwiese, das Schloss Hohenkalm auf dem
Hügel östlich des Flusses mit Park und Teich, die Straßenbahn Bahnhof – Markt – Schloss mit sieben Haltestellen
(höchstens 200 m auseinander), das Gut Lindenhof, das Dorf Erlenried, Wald, Felder, Landstraßen; 561 Objekte, 375
Parzellen; die Stadt etwa 700 × 600 m ohne den Schlossberg. Er erfüllt alle Prüfregeln. Alle Namen sind erfunden.

**Tests:** `gamecad --check` (`tests/check.uis`): 147 Prüfungen in acht Gruppen (Modell, Datei, Fuzz, Regeln,
Export, JFScript, Zeichnung, Entwurf); dazu sechs Skripte der Oberfläche ohne Fenster: eine Straße, eine Gasse, eine
Parzelle zeichnen, einen Griff ziehen, Rückgängig, Wiederholen, Speichern, neu Öffnen, wieder Speichern: dieselben
Bytes (Länge und FNV-1a), beide Exporte (`draw.uis`); Fluss, Straße, Brücke, Punkt, Straßenbahn, Rahmen,
Verschieben (`tools.uis`); der Entwurf mit Markt, Eigenschaften, Ebenen, Befunden, Messen (`editor.uis`); Befunde
und Sprung (`findings.uis`); eine kaputte Datei (`open.uis`); ungespeicherte Änderungen vor einem neuen Plan (`ask.uis`). `build_rs.py test gamecad`: Windows 7 von 7, Linux (WSL) 7 von 7 Skripten (mit `check.uis`). Die Bilder des CPU-Wegs, der Export und die Bytes der gespeicherten Datei sind auf beiden Zielen gleich (FNV-1a).

**Bilder** in `Documents\JFLib-wip-archiv\gamecad-app`: `plan_welt.png`, `plan_stadt.png`, `plan_markt.png` (der
Entwurf), `pruefbogen_beispiel.png` und `befunde_beispiel.png` (der Entwurf mit fünf absichtlichen Fehlern),
`ui_1_ganzer_plan.png` bis `ui_5_befund.png` (der Editor, ohne Fenster aufgenommen), `modeltool_import_iso.png` (der
Export als Baukörper in `modeltool`, nur als Probe), `beschriftung_vorher_*.png` und `beschriftung_nachher_*.png`
(Markt und Bahnhofsplatz vor und nach der Beschriftung).

**Offen:**

- ~~GC3 verdrahten~~: erledigt, siehe „Stand GC3 in der App und Entwurf 2“ am Ende.
- **Gelände (GC5):** im selben Plan als eigene Arten, etwa `height` (ein Punkt mit `at x y z`) und `contour` (eine
  Höhenlinie mit ihrer Höhe), dazu Höhen an Wegen, wo sie nötig sind; damit die Version 2 des Formats. GameCAD 1
  verweigert solche Dateien klar. Der Export bekäme die Höhen dazu, ohne die Felder von Version 1 zu ändern.
- Im Editor fehlen noch: Punkte einfügen und löschen in einer bestehenden Linie, Kopieren und Einfügen, ein
  hinterlegtes Bild zum Nachzeichnen, das Hervorheben unter dem Zeiger, Touch (GC7), der Browser.
- Die Prüfung der Straßenbahn misst nur die Fahrbahn der Straßen; Gleise und Masten kommen mit der Grammatik.

## Stand GC3: Geometrie

Stand 08.12.2026, Zweig `claude/gamecad-geom` (Basis 49b18e74b). Die Geometrie von GC3 steht als neues Modul
[`lib/geom/src/plan.rs`](../lib/geom/src/plan.rs) (`jflib::geom::plan`), allgemein und nur als Ergänzung: Es kennt
weder Spiel 2 noch GameCAD, Koordinaten in Metern (x Osten, y Norden), deterministisch wie der Rest von geom. In
`region.rs` sind nur interne Teile (Raster, Snap Rounding, zwei Prädikate) `pub(crate)` geworden; keine öffentliche
Schnittstelle hat sich geändert.

### Was es kann

- **Netz** (`Network::build(lines, options)`): Mittellinien (`Line`: Punkte, Breite oder eine Breite je Punkt,
  Eckradius, offen oder geschlossen) werden ein ebener Graph. Kreuzungen, Einmündungen, aufeinanderliegende Linien
  und Enden auf einer Linie findet regions Snap Rounding auf dem ganzzahligen Raster (2³⁰ Schritte über die Box,
  exakt, überall gleich). Ein offenes Ende näher als `Options::snap` (Vorschlag 0,5 m) an einer anderen Linie
  wird auf sie gezogen (erst auf einen Punkt oder Schnittpunkt, sonst auf den Lotfußpunkt; ein Überstehen wird so
  zurückgezogen), und zwar so, dass das Snap Rounding die Einmündung sicher bildet. Knoten (`Node`: Ende, Gelenk,
  Einmündung, Kreuzung; Arme gegen den Uhrzeigersinn nach exaktem Winkel), Kanten (`Edge`: Stück einer Linie
  zwischen zwei Knoten, mit ihrer Lage entlang der Linie), Flächen (`Face`: die beschränkten, mit Löchern).
- **Straßenflächen** (`Network::streets()`): je Knoten mit drei und mehr Armen ein Kreuzungsvieleck: je Arm der Mund
  quer über die Straße, zwischen zwei Nachbararmen die Ecke als Kreisbogen mit dem kleineren der beiden Radien (auf
  gekrümmten Armen Segment für Segment gesucht; zu wenig Platz: kleinerer Radius und `Issue::RadiusReduced`;
  parallele Ränder: Stufe; überstumpfe Seite: runde Fuge). Wo sich zwei Straßenränder unter weniger als 60° träfen
  und kein Bogen von `MIN_LAND_TIP / 2` sie rundet, schneidet die Kreuzung quer ab, wo das Land dazwischen
  `MIN_LAND_TIP` (4 m) breit ist: keine Landnadel. Der Mund liegt mindestens dort, wo der Streifen des Arms die
  Streifen der anderen Arme verlässt (keine Straße läuft durch ihre Kreuzung); eine Sackgasse, die kaum länger als
  die Kreuzung ist, gehört ganz zu ihr. Knoten, deren Verbindungskante kürzer ist als ihre beiden größten halben
  Breiten zusammen oder als die Reichweiten, die ihre Kreuzungen auf ihr brauchen (Bogentangenten, Nadelschnitte),
  werden eine Kreuzung (versetzte Einmündungen, Kreuzungen dicht beieinander oder unter flachem Winkel). Jeder
  Streifen einer Kante (Vierecke je Segment, runde Fuge außen an jedem Knick, auf Wunsch runde Enden an Sackgassen)
  wird an den Mündern gerade abgeschnitten: das Stück dazwischen gehört der Kante, die Stücke vom Knoten bis zum Mund
  der Kreuzung, ebenso die ganzen Streifen der kurzen Kanten einer zusammengelegten Kreuzung. Kante = ihr Stück ohne
  die Stücke der Kanten davor; Kreuzung = ihr Vieleck mit den Stücken ihrer Arme, ohne die Kantenstücke und ohne die
  Kreuzungen davor (exakte Boolesche Operationen von region). Kreuzung und Kante stoßen so Kante an Kante an den
  Mündern aneinander, nichts überlappt. Löcher unter `Options::min_area`, die kein anderes Stück füllt, werden
  Straße; Schlitze aus der Rundung (Rand zu einem Punkt und gerade zurück) fallen aus allen Konturen. Jedes Stück
  gehört einer Kante oder einem Knoten (`Owner`), jede Randkante sagt, woran sie liegt (`Facing`: Seite einer
  Straße, Ende, Ecke einer Kreuzung, Naht zum Nachbarstück).
- **Baublöcke** (`Streets::blocks(net, region)`): regions Zerlegung von [Gebiet, Straßenfläche]; jedes Stück Land
  ist ein Block mit seinen Löchern, jede Randkante mit ihrem `Facing` (über die Marken zurück zum Straßenstück),
  dazu die Fläche des Graphen, in der er liegt. Ohne Gebiet nur die beschränkten Flächen; mit Gebiet auch das Land
  am Rand (`outline`). Land unter `Options::min_area` wird gemeldet (`Issue::TinyBlock`), Flächen ganz unter
  Straßen auch (`Issue::CoveredFace`). Wasser hält man aus den Blöcken, indem man als Gebiet „Welt ohne Wasser“
  gibt; die Ufer sind dann `Facing::Outline`.
- **Parzellen** (`parcels(block, options)`): Der Rand des Blocks zerfällt in Straßenfronten, Ecken (Kreisbogen einer
  Kreuzung oder ein Knick zum Block hin über `corner_turn`, Vorschlag 45°), Knicke vom Block weg (um die Ecken einer
  Sackgasse) und Leerstücke (Gebietsrand). Jede Ecke bekommt eine Eckparzelle mit einer Breite aus dem Bereich an
  jeder der beiden Straßen; der Rest jeder Front wird in Breiten aus dem Bereich geteilt (aus dem Samen gezogen,
  genau passend skaliert). Die Seiten sind Strahlen quer zur Front; sie enden in der Mitte zur gegenüberliegenden
  Front (Fronten, deren Richtung in den Block um mehr als etwa 110° abweicht: gleich weit von deren Kante oder
  ihren Enden), an der Tiefe (`max_depth`, Vorschlag 40 m) oder am Gebietsrand. Der Rücken folgt weiteren Strahlen
  alle zwei Meter. Wo sich Parzellen überdecken, gewinnt die Eckparzelle, dann die der längeren Front (die „Beta
  Strips“ von Vanegas u. a. 2012: Seiten rechtwinklig zur Straße statt der Diagonale des Skeletts); Land, das
  niemand erreicht, kommt zur Nachbarparzelle mit der längsten gemeinsamen Grenze oder bleibt Hofland
  (`Parcels::rest`). Zuletzt darf keine Parzelle Zacke, Nadel oder Streifen sein: zwischen zwei einander
  gegenüberliegenden Kanten mindestens min(3 m, halbe kleinste Breite), konvexe Ecken mindestens 20°
  (`PARCEL_MIN_ANGLE`), Fläche mindestens ein Viertel der kleinsten Breite zum Quadrat. Eine Spitze oder Engstelle
  wird quer abgeschnitten, wo die Parzelle diese Breite erreicht (Strahlen quer zur Kante, von der engen Seite weg);
  eine zu kleine Parzelle oder eine, die acht Schnitte nicht heilen, geht ganz. Das Abgeschnittene kommt zur
  Nachbarparzelle mit der längsten gemeinsamen Grenze, wenn sie dabei fehlerfrei bleibt, sonst ins Hofland. Jede
  Parzelle kennt ihre Fronten (`Front`: Straße, Punkte, Länge) und ob sie eine Ecke nimmt oder ihre Breite den
  Bereich verlassen musste (`out_of_range`: Front zu kurz für den Bereich, oder sie hat die Front einer
  aufgelösten Nachbarparzelle übernommen).
- **Brücken** (`bridges(net, streets, water)`): je Wasserkörper (Konturen; ein Fluss als Linie wird einer über
  `Network::build(..).streets()?.outline()`) und Kante jedes Stück der Mittellinie über dem Wasser: Punkte an den
  Ufern, Lage entlang der Linie, Spannweite, Breite, Deck (die Straßenfläche über dem Wasser).
- **Abfragen**: `locate` (Punkt in Konturen, exakt, auch „auf dem Rand“), `area`, `polygon_distance`, `touches`,
  `overlap_area`; `Network::nearest` / `distance` / `components` / `dead_ends` / `line_length`;
  `Streets::locate` (welches Stück, also welche Straße oder Kreuzung) / `touching` / `outline` / `area` /
  `piece_of`.
- **Schlechte Eingaben**: Linien ohne Länge, mit falscher Breite (unter 1 cm, über 1 km), falschem Radius oder einer
  Koordinate, die keine Zahl ist, werden ausgelassen (`Issue::BadLine`, `Issue::ZeroLength`, der Index bleibt);
  doppelte Punkte fallen weg; aufeinanderliegende Linien gehören auf dem gemeinsamen Stück der ersten
  (`Issue::Overlap`). Kein Panic; `Err` nur für Optionen, die keine Zahlen sind, und jenseits der Grenzen
  (`MAX_POINTS`, regions Grenzen). Die Meldungen haben einen deutschen Text (`Issue::message`), die App kann aber
  auch die Varianten selbst übersetzen.

### Was die App aufrufen soll (GC3 verdrahten)

```rust
use jflib::geom::plan::{self, Line, Network, Options, ParcelOptions};

// Straße, Gasse, Weg, Straßenbahn auf Straßen: eine Line je gezeichneter Mittellinie (Index = Objekt der App)
let lines: Vec<Line> = wege.iter().map(|w| Line::new(w.punkte.clone(), w.breite).with_radius(w.radius)).collect();
let net = Network::build(&lines, &Options::default())?;      // net.issues: in die Befundliste
let streets = net.streets()?;                                 // zeichnen: Owner::Node dunkler pflastern
// Wasser: Flüsse als Linien, Wasserflächen als Konturen
let fluesse = Network::build(&fluss_linien, &Options::default())?.streets()?.outline()?;
let mut wasser: Vec<Vec<Vec<[f64; 2]>>> = vec![fluesse];
wasser.extend(wasserflaechen.iter().cloned());
// Land = Welt ohne Wasser (region::difference), daraus die Blöcke
let blocks = streets.blocks(&net, Some(&land))?;
for (i, b) in blocks.blocks.iter().enumerate() {
    let p = plan::parcels(b, &ParcelOptions { min_width: 6.0, max_width: 14.0, seed: samen ^ i as u64, ..Default::default() })?;
}
let bruecken = plan::bridges(&net, &streets, &wasser)?;
```

Für die Prüfregeln: „Parzelle grenzt an eine Straße“ = `Parcel::fronts` nicht leer bzw. bei Hand geänderten
Parzellen `streets.touching(&parzelle, 0.05)` nicht leer; „Wege zusammenhängend“ = `net.components().count == 1`,
offene Enden = `net.dead_ends()` (nur erlaubt, wenn als Sackgasse markiert); „Nichts überlappt“ = `overlap_area`;
„Brücke überspannt das Wasser ganz“ = die gezeichnete Brücke deckt das Intervall `start..end` einer `Bridge`;
„Alles liegt in der Welt“ = `locate`. Die Ableitungen sind schnell genug zum Neuberechnen beim Zeichnen (ein Netz
von 480 Kanten, 196 Blöcken und 2000 Parzellen braucht im Debug-Build 0,36 s, im Release ein Zehntel davon).

### Entscheidungen

- **Rastern und Snap Rounding von region statt eigener Schnittpunkte:** Dieselben exakten Entscheidungen wie bei
  den Flächenoperationen; drei Linien durch fast einen Punkt, Berührungen und Überdeckungen sind keine Sonderfälle.
  Das Raster hängt an der Box des Netzes (ein Schritt ist 10⁻⁹ der Ausdehnung, bei 3 km etwa 3 µm).
- **Kreuzungsvieleck plus Streifen, an den Mündern geschnitten** (statt einer morphologischen Schließung der ganzen
  Straßenfläche): Die Stücke wissen so, zu welcher Straße oder Kreuzung sie gehören, und die Ecken sind echte
  Kreisbögen. Erst zog jede Kante ihren ganzen Streifen ohne die Kreuzungen ab; das ließ an zusammengelegten
  Kreuzungen Kerben, Stufen und Zacken stehen (Prüfung des Koordinators, Bilder `before/`). Jetzt schneidet der Mund
  den Streifen, und eine Kante hat Vorrang vor ihrer eigenen Kreuzung, wo deren Ecke über einen Mund reicht. Knicke
  innerhalb einer Linie und an Gelenken (zwei Linien Ende an Ende) bekommen innen keine Rundung, außen eine runde
  Fuge; wer einen runden Knick will, zeichnet einen Bogen.
- **Parzellen ohne geradliniges Skelett:** Das Ereignisverfahren des Straight Skeleton ist bei parallelen Kanten und
  gleichzeitigen Ereignissen empfindlich. Die Regel oben braucht nur Abstände entlang von Strahlen, ist lokal und
  deterministisch, gibt zwischen gegenüberliegenden Fronten die Mittellinie des Skeletts und an rechten Winkeln
  rechtwinklige Parzellen. Erst kam die reine Mittellinie aller Fronten (Skelett): Sie gab in quadratischen
  Blöcken Windradformen und wurde verworfen.
- **Tiefe 40 m als Vorschlag:** Ohne Grenze reichen Parzellen offener Blöcke bis an den Gebietsrand.
- **Grenzwerte der Parzellen:** 3 m (oder die halbe kleinste Breite) als schmalste Stelle, weil ein Teil unter 3 m
  für ein Grundstück von 6–14 m nichts taugt; 20° als spitzeste Ecke; die Landspitze an Kreuzungen (4 m) liegt
  darüber, sodass Eckparzellen dort bleiben. Was niemand fehlerfrei aufnimmt, wird Hofland statt einer Zacke.
- **Das Wasser gehört dem Aufrufer:** `blocks` zieht kein Wasser ab; als Gebiet gibt man „Welt ohne Wasser“.

### Tests und Bilder

`lib/geom/src/tests/plan.rs` (laufen in `build_rs.py test` als „unit tests“, `cargo test -p jflib-geom --lib`):
Kreuz (Flächen auf 1e-6 genau gegen die Handrechnung mit den Sehnen der Bögen, Facing der Kreuzung, Blöcke,
`locate`), T (genau, 0,3 m davor, 0,3 m darüber hinaus: dieselbe Fläche; 0,8 m davor: getrennt), Y mit 30°
(gegen eine unabhängige Vereinigung aus Vierecken und Kreisen plus drei Bögen), Raster aus 3 × 3 Blöcken (Flächen,
Facing, Parzellen mit Ecken, Summe der Flächen gleich dem Gebiet), Ringstraße (innerer Block auf 1e-3 m² genau,
zyklische Front), gekrümmte Straße mit Kreuzung, Sackgassen (eckig und rund), Fluss mit zwei Brücken (Spannweiten
gegen die Formel, Decks, keine Blöcke und Parzellen im Wasser), verschachtelte Ringe (Fläche mit Loch),
schlechte Eingaben, aufeinanderliegende Linien und Enden auf Linien, weit draußen (3 km, 5000 km) und winzig (2 cm
breit), Abfragen, 30 zufällige Netze (Straßen + Blöcke = Gebiet, nichts überlappt, jede Parzelle in ihrem Block,
Breiten im Bereich bis auf die gemeldeten, dieselbe Eingabe gibt dieselbe Ausgabe; zuletzt 3819 Parzellen, davon 838
von der letzten Säuberung geheilt und 151 mit `out_of_range`) und eine Prüfsumme über Netz, Stücke, Blöcke und
Parzellen (`0x5f181b9780cb36d6`: unter Windows x86-64 und in wasm32 gleich, dort die Szene als cdylib gebaut und in
Node gerechnet, mit der portablen Wurzel und Trigonometrie und 32-Bit-Indizes). Jede geprüfte Parzelle (alle Tests,
alle Bilder) erfüllt die drei Grenzwerte, besteht aus einem Stück und liegt in ihrem Block.

Bilder (`GEOM_PLAN_PICTURES=Ordner cargo test -p jflib-geom --lib plan_pictures`, gezeichnet mit lib/gfx):
`plan_cross_t_y.png`, `plan_staggered.png` (versetzte Einmündung als eine Kreuzung neben
zwei Einmündungen 15 m auseinander), `plan_grid.png`, `plan_ring_curve.png`, `plan_river_bridges.png`,
`plan_random.png` und drei Nahaufnahmen (`plan_random_zoom1.png`, `plan_random_zoom2.png`, `plan_ring_zoom.png`),
abgelegt in `Documents\JFLib-wip-archiv\gamecad-geom`, der Stand vor der Prüfung des Koordinators in `before\`.
Straßen grau (Kreuzungen dunkler), Blöcke in hellen
Farben, Parzellen umrandet (Eckparzellen dunkler, Fronten braun), Hofland fast weiß, Knoten markiert (Kreuzung
rot, Einmündung orange, Sackgasse blau), Wasser blau, Brückendecks braun.

### Offen

- Unter Linux und ARM64 sind die Unit-Tests nicht gelaufen (die Suite führt sie nur auf dem Wirt aus); wasm32
  gibt dieselbe Prüfsumme wie Windows, Linux x86-64 rechnet mit denselben Befehlen.
- In verwinkelten Blöcken (Sackgassen, die hineinragen, viele Fronten in schiefen Winkeln) bleiben einzelne
  Parzellen unregelmäßig (L-Formen, Stufen, kleine Hofstücke dazwischen), ohne Zacken und Nadeln; das ist der
  Fall für das Verschieben von Hand.
- Sehr flache Kreuzungen (unter etwa 20°) geben lange Kreuzungsflächen, die mehrere Knoten zusammenfassen.
- Knicke innerhalb einer Linie werden innen nicht gerundet (siehe Entscheidungen).

## Stand GC3 in der App und Entwurf 2 (08.12.2026)

Auf dem Zweig `claude/gamecad-app` nach dem Zusammenführen von `claude/gamecad-plan` und `claude/gamecad-geom`
(8bffd5b78), noch nicht gemergt. Die App ruft `geom::plan` auf (`src/derive.rs`); `lib/geom` ist unverändert.

**Was die App ableitet** (Befehl „Ableiten“, Strg+D, im Menü Bearbeiten und in der Werkzeugleiste; `gamecad --derive
EIN AUS` ohne Fenster):

- **Das Netz:** jede Straße, Gasse und jeder Weg als Mittellinie mit ganzer Breite (Fahrbahn und Gehwege) und
  Eckradius (neue Angabe `radius` an Wegen; ohne sie 0, so bleibt Entwurf 1, wie er war; neue Wege bekommen 4 m,
  Landstraßen 6, Gassen 1,5, Wege 1); jeder Platz als dünne geschlossene Linie seines Rands (0,1 m, Eckradius 2 m):
  so mündet ein Weg an einem sauberen Mund in den Platz, und das Land am Platz hat dort seine Vorderseite.
- **Die Straßenfläche** in Stücken (Strecken und Kreuzungen). Die Ansicht zeichnet sie statt der Bänder: Kreuzungen
  und Plätze gehen ineinander über, keine runden Enden ragen in einen Platz, Kreuzungen etwas dunkler, Bordsteine an
  den Vorderseiten; darüber die Fahrbahn und eine feine Mittellinie (für den Fang). Wird ein Weg gezogen, zeichnet
  sie ihn bis zum Loslassen als Band (schnell), dann wieder als Fläche.
- **Die Blöcke:** das Land zwischen den Straßen (die Welt ohne Wasser, Plätze, Gleise und Grün). Parzellen bekommen
  nur Blöcke innerhalb einer Schleife von Wegen bis 40 000 m² (nicht das offene Land zwischen Landstraßen, nicht das
  Land außerhalb jeder Schleife), auch an Wasser und Grün.
- **Die Parzellen** je Block entlang seiner Vorderseiten (neue Angaben am Block: `parcels` schmalste und breiteste
  Front und Tiefe, `seed`; ohne sie die Vorgabe nach den Wegen, an denen er am längsten liegt: Gassen und Plätze 5 bis
  10 m bei 30 m Tiefe, Straßen 7 bis 12 m bei 35 m, Landstraßen 14 bis 24 m bei 45 m; der Samen aus der Lage des
  Blocks). Werte einer Parzelle aus ihrer Lage: am Platz ein Laden, sonst meist Wohnen, einige Läden und Werkstätten;
  schmale Fachwerk mit Satteldach, breite Backstein und Putz. Eine abgeleitete Parzelle ohne 2 m Vorderseite an einer
  Straße, Gasse oder einem Platz (nur hinter einem Weg, die Spitze einer Ecke, eingeschlossen hinter anderen) bleibt
  weg; ihr Land wird Hof.
- **Die Brücken:** wo die Mittellinie eines Wegs über Wasser läuft und keine von Hand gezeichnete Brücke es überspannt,
  eine abgeleitete (2 m auf jedes Ufer, so breit wie der Weg, Holz bei Wegen, sonst Stein).

**Von Hand bleibt von Hand:** Blöcke, Parzellen, Sonderbauten und Brücken tragen `derived`. Ändert man eine
abgeleitete Parzelle oder Brücke (ihre Punkte durch Ziehen, ihre Angaben oder den Namen in der Seitenleiste), verliert
sie das Merkmal („gesperrt“) und bleibt beim nächsten Ableiten, wie sie ist; das Häkchen „Abgeleitet“ in der
Seitenleiste zeigt und setzt es. Beim Ableiten werden alle abgeleiteten Blöcke, Parzellen und Brücken entfernt und neu
gemacht; was von Hand ist (Parzellen ohne Merkmal und alle Sonderbauten) wird je Block vorher abgezogen, die neuen
Parzellen legen sich darum herum. Ein neuer Block übernimmt Breiten, Tiefe und Samen vom alten abgeleiteten Block, in
dem sein innerer Punkt liegt; ein Ding mit denselben Punkten wie vorher behält seine Nummer. So gibt ein unveränderter
Plan beim nächsten Ableiten dieselben Bytes (getestet am Raster der Tests und an Entwurf 2).

**Prüfregeln mit der Straßenfläche:** Zugang: eine Kante zählt, wo sie höchstens 1,5 m vom Rand der Straßenfläche an
einer Seite, einem Ende oder einer runden Ecke einer Straße, Gasse oder eines Platzes entlang läuft (oder in der
Fläche liegt), die Vorderseite ist der längste Zug solcher Kanten an einem Weg (an einer gebogenen Gasse sind es
mehrere kurze; die Seiten einer Parzelle zählen nicht, wo sie die Front verlassen). Überlappung: ein Weg gegen
Parzellen, Sonderbauten und Blöcke mit seiner Straßenfläche (die runden Ecken, wie sie sind); jedes Stück einer
Mittellinie über Wasser muss auf einer Brücke liegen, die es ganz überspannt. Verweigert `lib/geom` ein Netz, gelten
die Bänder der Mittellinien wie zuvor.

**Export:** Wege mit `radius`, Blöcke mit `derived`, Breiten, Tiefe und Samen, Parzellen und Brücken mit `derived`,
`street_areas` (je Stück der Weg oder die Kreuzung, Fläche, Ringe in `[x, z]`); die Vorderseite einer Parzelle ist die
längste Kante ihres Zugs, `length` der ganze Zug.

**Entwurf 2** (`apps/gamecad/plans/entwurf_2.citymap`, erzeugt von `tools/entwurf_2.py all`): die gewachsene
Altstadt nach der Entscheidung oben. Ein ungleiches Oval (etwa 400 × 440 m, länger von Nord nach Süd, die Ostseite
am Fluss) aus vier Straßen auf der alten Mauer, Nordwall, Ostwall, Südwall, Westwall; Obertor, Untertor und Brückentor
als Punkte, zwei Reste der Stadtmauer davor. Der Markt als lange, ungleiche Aufweitung der Hohen Straße zwischen
Westtor und Brücke (elf Ecken, etwa 130 × 65 m) mit Rathaus, Marktbrunnen, Denkmal, der Uhrmacherei Haberland, zwölf
benannten Läden und dem Gasthaus „Zum Goldenen Hirsch“; die Stadtkirche St. Martin auf ihrem eigenen Kirchplatz, der
Kirchhof daneben, die Lateinschule am Platz; drei kleine Plätze, wo Gassen sich treffen (Holzmarkt, Salzplatz,
Brunnenplatz); 23 Gassen, die meisten gebogen, die dem Fluss und dem Hang folgen; vor dem Ostwall die
Gerberstraße, der Mühlgraben mit der Kalmemühle, drei abgeleitete Stege über ihn. Westlich des Rings das
Bahnhofsviertel um 1890: gerade Straßen im Raster, Blöcke um 70 × 60 bis 90 m, Bahnhof, Bahnhofsplatz, Post, Hotel Bahnhof;
die Bahn dafür weiter nach Westen. Fluss, Alte Brücke, Uferweg, Festwiese, Schloss mit Park und gewundener
Schlossstraße, Straßenbahn Bahnhof – Markt – Schloss (acht Haltestellen), Gut, Dorf, Wald, Felder und Landstraßen wie
in Entwurf 1. 1134 Objekte, 36 Blöcke, 874 Parzellen (835 abgeleitet; 39 von Hand: die benannten Läden, drei
Gasthäuser, Höfe des Dorfs und des Guts). Die Parzellen der Altstadt: Front im Median 7,7 m, im Mittel 20 m tief
(höchstens 32 m; in schmalen Blöcken liegt die Rückseite in der Mitte), im Bahnhofsviertel Front im Median 17 m; 19
gebogene Wege in der Altstadt. Er erfüllt alle Prüfregeln und leitet sich zu sich selbst ab.

Wie er entstand: das Skript zeichnet, was ein Planer zeichnet (Fluss, Wege als geglättete Mittellinien, Plätze,
Sonderbauten, Grün, Punkte und je Viertel einen abgeleiteten Block mit den Parzellenbreiten, von dem GC3 sie
übernimmt), `gamecad --derive` macht Blöcke und Parzellen, dann passt das Skript an, was man von Hand anpasst (die
Läden am Markt benennen und behalten, Gasthäuser, die Uhrmacherei aus einer Parzelle am Markt), und leitet noch einmal
ab. Ab jetzt wird er in GameCAD weitergezeichnet. Entwurf 1 bleibt als Beispiel (Raster, Parzellen von Hand, Wege
ohne Eckradius).

**Tests:** `gamecad --check`: 194 Prüfungen in zehn Gruppen; neu „derive“ (ein Raster aus drei Straßen je Richtung
mit Fluss und Schule: vier Blöcke, Parzellen, eine Brücke, keine Parzelle auf der Schule, zweimal abgeleitet dieselben
Bytes, eine von Hand verkleinerte Parzelle bleibt mit Nummer und Werten, die anderen machen Platz, ein Block behält
seine Breiten) und „draft2“ (Entwurf 2: dieselben Bytes, alle Regeln, zu sich selbst abgeleitet, der Inhalt oben,
gebogene Wege, schmale Parzellen, JFScript liest den Export, Namen ohne Überdeckung, Bilder gleich). Die Prüfung
von Entwurf 2 braucht 0,2 bis 0,6 s, das Ableiten 0,2 bis 0,7 s (Windows, Release, die Maschine unter Last).

**Bilder** in `Documents\JFLib-wip-archiv\gamecad-app`: `entwurf2_welt.png`, `entwurf2_stadt.png`,
`entwurf2_altstadt.png`, `entwurf2_markt.png`, `entwurf2_gasse_holzmarkt.png`, `entwurf2_gasse_salzplatz.png`,
`entwurf2_kirchplatz.png`, `entwurf2_bahnhofsviertel.png`, `entwurf2_flussufer.png`; `gc3_kreuzung_westtor.png`,
`gc3_kreuzung_obertor.png`, `gc3_markt_muendungen.png` (die Straßenfläche an Kreuzungen und am Markt),
`gc3_abgeleitete_bruecken.png` (die Stege über den Mühlgraben), `gc3_entwurf1_markt.png` (Entwurf 1 mit der
Straßenfläche, eckig), `gc3_handkante_vorher.png` und `gc3_handkante_nachher.png` (eine Parzelle von Hand 12 m
vertieft, dann abgeleitet: sie bleibt, die Nachbarn machen Platz).

**Offen:**

- ~~`geom::plan::parcels` gibt in verwinkelten Blöcken selten eine Parzelle zurück, deren `fronts` noch die Front
  nennen, die sie in der letzten Säuberung an Nachbarn abgegeben hat~~: in `lib/geom` behoben (Nachtrag unten).
- ~~„Zu nah am Wasser“ prüft die Regel mit der Straßenfläche nicht mehr~~: wieder da (Nachtrag unten).
- Das Bahnhofsviertel hat am Bahnhofsplatz zwei unregelmäßige Parzellen (die runde Ecke des Platzes); das ist der
  Fall für Hand.
- Danach (nach einem Ja): das Aussehen von JFDiagrammer (oben, „Weitere Entscheidungen“).

### Nachtrag: Durchsicht 1 (08.12.2026)

Die Durchsicht des Koordinators, behoben auf `claude/gamecad-app`:

- **Die Ringstraßen nach ihren Seiten:** der Ring ist jetzt an seinen vier Ecken geteilt (wo das Oval von einer Seite
  zur nächsten dreht und keine Gasse ihn trifft), jede Straße läuft durch ihr Tor: Westwall im Westen (Westtor),
  Nordwall im Norden (Obertor), Ostwall am Fluss (Brückentor), Südwall im Süden (Untertor). Ein Test prüft, dass der
  Nordwall der nördlichste ist, der Ostwall der östlichste und so fort.
- **Die Kalmemühle an ihrem Graben:** ihre Ostwand (die Seite des Rads) liegt 0,4 m vor dem Westufer des Mühlgrabens,
  ihre Südseite am Mühlweg. Neue Prüfregel „Mühle ohne Wasser“: eine Mühle steht höchstens 1 m von einem Mühlgraben,
  Fluss oder Teich.
- **Der Bahnhof am Gleis:** das Gebäude steht 6 m neben den Gleisen; dazwischen der Bahnsteig, ein Streifen des
  Bahnhofsplatzes, der um die Nordseite des Gebäudes zum Vorplatz reicht. Ein Test prüft den Abstand zum Gleis.
- **Wasser neben den Brücken** (Entscheidung des Koordinators): zusätzlich zu den Kreuzungen ist es ein Befund, wenn
  die Straßenfläche außerhalb der Brückendecks ins Wasser eines Flusses, Grabens oder Teichs reicht, auch wenn die
  Mittellinie trocken bleibt (ein Deck ist so breit wie die Brücke oder ihr Weg).
- **Die Fronten in `geom::plan::parcels`** (Entscheidung des Koordinators, in `lib/geom` behoben): am Ende werden die
  Fronten jeder Parzelle aus dem genommen, was sie hält (ihre Kanten auf den Frontkanten des Blocks); eine Parzelle
  ohne Front danach (eingeschlossen hinter Nachbarn) geht wie ein Fehler an einen Nachbarn oder ins Hofland; eine
  gewöhnliche Parzelle, deren neue Front aus dem Bereich fällt, heißt `out_of_range`. Die Unit-Tests prüfen jetzt, dass
  jede Front auf ihrer Parzelle und auf dem Rand des Blocks liegt. Die Prüfsumme bleibt
  `0x5f181b9780cb36d6`; die 30 zufälligen Netze geben 3805 Parzellen (vorher 3819: 14 eingeschlossene weniger), 203
  außerhalb des Bereichs (vorher 151). Der Schutz in der App bleibt als Netz: auf Entwurf 2 lässt er jetzt 0 Parzellen
  weg (vorher 6). Die Unit-Tests von `lib/geom` liefen unter Windows und unter Linux (WSL, 32 von 32, die Testdatei für
  x86_64-unknown-linux-gnu unter Windows gebaut, mit gcc in WSL gelinkt).
- **Entwurf 1** bleibt in `editor.uis` und den Tests der Standard.
- **Gassen weniger gleichmäßig:** ein Knick in der Krämergasse, eine Sackgasse „Gerberhof“ in einen Hof, versetzt
  gegenüber der Färbergasse, und die Brauergasse versetzt zur Bäckergasse statt in ihrer Flucht.

Entwurf 2 danach: 1151 Objekte, 37 Blöcke, 849 abgeleitete Parzellen, 0 Befunde, leitet sich zu sich selbst ab.
`gamecad --check` 199 von 199; die Skripte unter Windows und Linux je 7 von 7. Bilder mit dem Präfix `r1_` in
`Documents\JFLib-wip-archiv\gamecad-app`: `r1_altstadt.png` (die Namen der Ringstraßen), `r1_muehle.png`,
`r1_bahnhof.png`, `r1_pruefbogen_wasser.png` (die neue Wasserregel an einem Uferweg, der 0,7 m in den Fluss reicht),
`r1_gassen_nordost.png`, `r1_gerberhof_kraemergasse.png`, `r1_markt.png`, `r1_stadt.png`.

## Stand: GameCAD im Aussehen von JFDiagrammer (08.12.2026)

Nach der Entscheidung oben („Weitere Entscheidungen“), auf `claude/gamecad-app`, ohne Änderung an `lib/ui`,
JFDiagrammer oder JFScript:

- **Stil NetLab** statt WinUI, gesetzt wie in JFDiagrammer (`STYLE`, die Abhängigkeit `jflib-style-netlab`), die eigene
  Titelleiste (`AF_CUSTOM_TITLEBAR`) mit dem Schnellzugriff Speichern, Rückgängig, Wiederholen (Zugriffstasten 1, 2, 3).
- **Menüband** aus `lib/ui` (`ribbon_tabs`, `ribbon_begin`, große Knöpfe, Spalten kleiner Knöpfe, Menüknöpfe, Kästchen;
  `src/ribbon.rs` nach dem Muster von JFDiagrammers `ribbon.rs`): Start (Zwischenablage, Rückgängig, Auswählen, die
  häufigsten Zeichenwerkzeuge, Ableiten und Prüfen), Zeichnen (alle Werkzeuge nach Art: Wege, Flächen, Gebäude, Wasser,
  Punkte; der Fang), Ableiten (Ableiten, die Parzellen des gewählten Blocks, Sperren und Freigeben), Ansicht (Zoom, Welt,
  Stadt, Altstadt, Markt, Raster, Namen, Ebenen, die Bereiche), Prüfen (Plan prüfen, nächster und vorheriger Befund,
  Prüfbogen speichern). Zugriffstasten (Alt oder F10) wie in JFDiagrammer.
- **Backstage** hinter Datei (`src/backstage.rs`): Neu (leer, Entwurf 1, Entwurf 2 als unbenannte Kopie), Öffnen
  (Durchsuchen, zuletzt verwendet), Speichern, Speichern unter, Exportieren (JFScript-Modul, Bild der Ansicht,
  Prüfbogen), Info, Beenden.
- **Bereiche** im Dock von `lib/ui`: Eigenschaften und Ebenen (Register) über Befunde, rechts; ein Klick auf einen Befund
  springt zu ihm. **Statusleiste**: Zeiger in Metern, Fang, Meldung, Befunde (ein Klick zeigt sie), Auswahl, Maßstab mit
  Verkleinern, Vergrößern, Ganzer Plan.
- Menüleiste und Werkzeugleiste sind weg; jeder Befehl ist erreichbar, jede Tastenkombination geblieben. Neu:
  Ausschneiden, Kopieren, Einfügen (die Auswahl als Stück einer `.citymap`, eingefügt 10 m nach Südosten), nächster und
  vorheriger Befund (F8, Umschalt+F8), Prüfbogen speichern, Sperren und Freigeben, die Altstadt-Ansicht, Namen ein und
  aus, jedes Zeichenwerkzeug nach Art.
- **Icons** in JFDiagrammers NetLab-Zeichnung: `apps/gamecad/icons/*.svg` mit `icons.txt`, umgewandelt durch
  `tools/mkicons.py`, das JFDiagrammers `mkicons.py` unverändert als Modul lädt; 28 Icons aus JFDiagrammer kopiert
  (Datei, Zwischenablage, Zoom, Raster, Bereiche, Prüfen), 30 neu gezeichnet (Straße, Gasse, Weg, Landstraße,
  Straßenbahn, Eisenbahn, Parzelle, Baublock, Platz, Grün, Sonderbau, Fluss, Wasserfläche, Brücke, Punkt, Mauer,
  Ableiten, Sperren, Freigeben, Welt, Stadt, Altstadt, Markt, Namen, Befunde vor und zurück, Prüfbogen und andere).
- Texte deutsch und englisch (`src/locales/ui.tsv`); „Zeichnen“ und „Auswählen“ übersetzt die App selbst (der Katalog
  der Bibliothek sagt dort „Render“ und „Pick“).

Tests: `gamecad --check` 199 von 199; die Skripte unter Windows und Linux je 8 von 8 (die alten auf die neuen Widgets
umgestellt, mit derselben Abdeckung; neu `tests/shell.uis`: Register, ein Menü nach Art, Fang, Ansichten, Namen,
Bereiche, Zugriffstasten, Sperren und Freigeben, Zwischenablage, Backstage). Bilder mit dem Präfix `stil_` in
`Documents\JFLib-wip-archiv\gamecad-app`: `stil_gamecad_und_jfdiagrammer.png` (nebeneinander, 1280 × 800, Entwurf 2
offen), `stil_register_*.png`, `stil_menue_parzelle.png`, `stil_backstage_*.png`, `stil_tastentipps_*.png`,
`stil_befunde.png` (ein Befund gewählt), `stil_englisch.png`.

Nicht nachgebaut: das Anpassen des Schnellzugriffs (JFDiagrammers ▾ mit seiner Liste, gespeichert in seinen
Einstellungen; GameCAD hat noch keine), Dialogstarter in den Gruppen (GameCAD hat keine Dialoge dafür), der
Zoom-Schieber der Statusleiste (der Maßstab in Metern je Pixel passt zu einem Plan besser).

## Stand GC6: die Stadt aus dem Plan (09.12.2026)

Welle 4c von Spiel 2 ([GAME2.md](GAME2.md), „Welle 4c“), Zweig `claude/g2w4-stadt2` (Basis 7c2477674), noch nicht gemergt.
Entschieden vom Nutzer am 08.12.2026: Stadt 2 wird direkt aus dem Plan „Entwurf 2“ gebaut, der Plan ist die eine Wahrheit
für die Lage, der Markt zieht auf den Plan; das Gelände (GC5) kommt später, bis dahin liegt die Stadt flach und der Fluss
in einem Bett darin.

**Die Anbindung.** Die Module der Stadt (`apps/game2/content/stadt`) lesen `citymap.jfs`, den Export des Entwurfs 2; der
alte Plan des Marktviertels in JFScript (`plan_markt.jfs`) ist weg. Die Datei liegt bei der Stadt und wird mit
`gamecad --export apps/gamecad/plans/entwurf_2.citymap apps/game2/content/stadt/citymap.jfs` neu geschrieben; die Gruppe
`town` von `gamecad --check` schlägt fehl, wenn sie nicht der Export des Entwurfs ist.

**Was der Export dazu ableitet** (`src/town.rs`, Version 1 des Exports wächst nur): je Parzelle ihre Vorderseite als Zug,
ihre Hausnummer und die Bauplätze ihrer Häuser (Rechtecke an der Front, die in die Parzelle passen; an Biegungen schmaler
oder flacher; über 14,5 m geteilt; was an den Seiten liegt: ein Haus, auch ein Sonderbau, eine Ecke, nichts); je Punkt der
Boden, auf dem er steht; je Haltestelle der Platz ihres Schilds; die Zellen der Stadt (128 m wie die Zellen von Spiel 2,
11 x 6 Zellen von -7,-4 bis 3,1); je Zelle ihr Boden nach Art (Fahrbahnen und die Mitte der Plätze, auf die eine Straße
mündet, 15 cm unter Gehwegen, Gassen, Wegen, Höfen, Grün, Gleisen, Land; Wasser) auf den Millimeter, der jede Zelle genau
einmal füllt; die Bordsteine und Ufer je Zelle; die Masten der Straßenbahn neben dem Gleis, 1,5 m vor den Häusern (wo der
Gehweg schmal ist, bis 6 m weiter oder zurück, sonst 1,2 m: dort ein kürzerer Mast; auf Brücken auf ihrem Gehweg, 1 m innen
an der Brüstung); Bäume in Parks (alle 16 m), auf dem Friedhof (11 m) und in Gärten (9 m), nicht auf Sonderbauten und nicht
neben den Bäumen des Plans. Die Fahrbahnen sind ein eigenes Netz aus den Straßen allein (Fahrbahnbreite, Eckradius plus Gehweg: der
Bordstein läuft parallel zur Ecke des Blocks), Plätze bekommen 2,5 m Gehweg an ihrem Rand, Straßen laufen über ihn auf das
Pflaster. Ringe, die sich nach dem Runden berühren, liegen 1 mm auseinander, Splitter zwischen den Flächen gehen an die
Höfe, Nadeln fallen weg (sonst gäbe eine Platte Kanten mit vier Flächen).

**Entwurf 2 geändert, wie man ihn in GameCAD ändert** (die Datei von Hand bzw. mit einem Skript, dann `--derive`, 0
Befunde, leitet sich zu sich selbst ab): der Sonderbau der Uhrmacherei ist jetzt die Fläche der vier Häuser der Stilprobe
(27,4 x 10 m) an der Ecke der Südseite des Markts zur Hafnergasse; die Hafnergasse beginnt dafür 7 m weiter östlich am
Markt und läuft an der Seite des Eckhauses entlang (Eckradius 0); die Apotheke am Markt (jetzt aus Sandstein) und die
Metzgerei Vogt sind auf abgeleiteten Parzellen neu benannt, Kolonialwaren Seidel ist verputzt. 1153 Objekte, 37 Blöcke,
890 Parzellen (851 abgeleitet).

**Zahlen**: 919 Bauplätze auf 824 Parzellen (16 sind Höfe), 50 Parzellen zu schmal für ein Haus (ihre Front ist dann ein Zwickel oder bleibt
Hof); 66 Zellen mit 252 Flächen und 132 Linien (Bordsteine und Ufer); 37 Masten, 8 Schilder, 680 Bäume; der Export 1,05 MB (vorher 0,56 MB),
in 0,4 bis 0,9 s.

**Tests**: `gamecad --check` 218 von 218 (neu die Gruppe `town`, 17 Prüfungen: jeder Bauplatz so breit wie ein Haus, tief
genug, in seiner Parzelle, keiner über einem anderen, Nachbarn und Ecken, jede Nummer einmal an ihrem Weg, der Boden füllt
jede Zelle (auf 10 m² genau: was 1 mm auseinander liegt), die Arten des Bodens, Bordsteine mit der Fahrbahn links (höchstens
2 % ohne), Ufer mit dem Wasser links, Masten neben dem Gleis, ein Schild je Haltestelle, Bäume, kein Bauplatz auf einem Weg, einem Platz, den Gleisen
oder im Wasser, die Datei der Stadt ist der Export, JFScript liest die neuen Abschnitte); im Test `export` hat jede Haltestelle jetzt ihr Schild.

**Offen**: das Gelände (GC5) mit den Höhen der Straßen; Parkplätze als Punkte (GameCAD kennt keine); Splitter zwischen den
Flächen gehen an die Höfe statt an den richtigen Nachbarn; einige Bordsteine (16 von 1 081 Stücken) liegen an Fugen zweier
Fahrbahnen statt am Rand; die Bauplätze sind Rechtecke (an Biegungen Zwickel dazwischen).

## Nach Welle 4: die Markierung, die Weiler (09.12.2026)

Nach der Entscheidung S17 (GameCAD wird später allgemein; bis dahin eine Punktart mit Namen) und S16 (der Weiler, die
Bäume des Plans):

- **Die Markierung** (`marker`, Zeichnen › Punkte › Markierung): ein Punkt mit Name und Richtung, den das Spiel selbst
  deutet; GameCAD kennt keine Punktarten nur für ein Spiel. Eine neue heißt `markierung_1`, `markierung_2` ... (die erste
  freie Nummer); Name und Richtung in der Seitenleiste Eigenschaften, die erklärt, was eine Markierung ist, und sagt, wenn
  der Name fehlt oder schon vergeben ist; gezeichnet als violette Raute mit einem Strich in ihrer Richtung und dem Namen. Die
  Regel „Markierung“ der Prüfung: jede hat einen Namen ohne Leerzeichen an seinen Enden, keine zwei denselben. Der Export
  nennt sie im eigenen Abschnitt `markers` (`{id, name, at, bearing, ground}`), nicht unter `points`; Bäume und Masten
  übersehen sie. Die Stadt von Spiel 2 macht aus jeder Markierung einen Anker unter ihrem Namen.
- **Versionen der Datei**: eine Datei sagt die kleinste Version, die alles in ihr fasst: 1 wie bisher, 2 mit einer
  Markierung. Entwurf 1 bleibt Byte für Byte, ein älteres GameCAD liest jeden Plan ohne Markierung weiter; eine Datei der
  Version 1 mit einer Markierung und eine der Version 3 verweigert der Leser mit Zeile und Grund. Das Gelände (GC5) wird
  so Version 3.
- **Entwurf 2**: die Markierung `auto_onkel` am Wagen des Großonkels in der Hafnergasse (Spiel 2 [-302,99, 14,51], 11,88
  Grad, wie `content/spiel/orte.jfs` ihn hat); die Allee des Plans an der Rosenstraße (Bäume 227 bis 239, 1 m vor den
  Häusern auf 2,5 m Gehweg, zwei auf der Fahrbahn: keiner war gebaut) steht jetzt auf dem Land 3 m südlich des Gehwegs der
  Lindenstraße; ein Obstgarten (96 x 37 m) hinter den westlichen Höfen von Erlenried. Geändert, wie man den Plan ändert
  (die Datei, dann `--derive`: dieselben Bytes, 0 Befunde), `citymap.jfs` neu exportiert.
- **Weiler** (`town.rs`): Parzellen mit Bauplätzen außerhalb der Zellen der Stadt bilden Weiler (Gruppen innerhalb von
  100 m), jeder mit eigenen Zellen (24 m Rand, ganze Zellen, getrennt von denen der Stadt) mit Boden, Bordsteinen, Ufern und
  Bäumen wie die der Stadt; der Export nennt sie in `town.hamlets` (Entwurf 2: Erlenried, Zellen 3,5 bis 5,6, 18
  Bauplätze auf 8 Parzellen). Bäume im Park halten 7 m Abstand zu Sonderbauten (Friedhof 5 m, Garten 4 m): ein Parkbaum
  4,6 m neben dem Platz des Schlosses hatte keinen Platz für seine Krone.

**Tests**: `gamecad --check` 237 von 237 (t_core: die Versionen der Datei, die Markierung hin und zurück, ihre Regel, der
Export und JFScript; t_draft: Entwurf 2 hat `auto_onkel` am Wagen; t_town: die 18 Bauplätze des Weilers in seinen Zellen,
sein Boden füllt jede Zelle einmal, die Bäume des Obstgartens, JFScript liest `town.hamlets` und `markers`);
`tests/marker.uis` (der Editor: Entwurf 2 offen um `auto_onkel`, 0 Befunde, ein Klick wählt sie, die Seitenleiste erklärt
sie, eine zweite gesetzt heißt `markierung_1`, weiter 0 Befunde, zurückgenommen).

**Offen**: die Bauplätze im Weiler reichen bis an das Ende der Parzelle (die Stadt rechnet den Platz ihrer Bäume dort mit
den Bauten der Höfe); GameCAD allgemein (S17, später).
