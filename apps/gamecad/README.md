# GameCAD

Ein kleines CAD, in dem wir die Stadt von Spiel 2 ([docs/GAME2.md](../../docs/GAME2.md)) erst in 2D zeichnen und
planen: Straßen, Gassen, Wege, Plätze, Parzellen, Sonderbauten, Fluss, Brücken, Straßenbahn, Grün und Land. Der Plan
ist die eine Wahrheit für die Lage der Stadt; die Module der Stadt (`apps/game2/content`) bauen aus seinem Export. Der
Plan dazu steht in [docs/GAMECAD.md](../../docs/GAMECAD.md), der Stand von GC1 und GC2 an dessen Ende.

```sh
python build_rs.py app gamecad --target win      # build/win/gamecad.exe (auch linux, mac)
python build_rs.py test gamecad                  # tests/*.uis auf Windows und Linux
build/win/gamecad.exe apps/gamecad/plans/entwurf_1.citymap      # der Editor mit dem ersten Entwurf
```

## Der Editor

Oben die Menüleiste und eine Werkzeugleiste, links die Ansicht des Plans, rechts eine Seitenleiste, unten die
Statusleiste mit den Koordinaten des Zeigers in Metern, dem Maßstab und dem, was das Werkzeug als Nächstes erwartet.

- **Ansicht:** mit der mittleren oder rechten Maustaste verschieben, mit dem Rad am Zeiger zoomen; Maßstabsleiste
  links unten, Nordpfeil rechts oben, ein Raster von 10 m und 100 m (je nach Zoom). „Ansicht“ zeigt den ganzen Plan,
  die Welt, die Stadt oder den Markt. Ohne GPU (oder mit `--no-gpu`) zeichnet die Ansicht über den CPU-Weg von
  `render2d`, sonst auf der GPU, beides gleich.
- **Werkzeuge** (Tasten in Klammern): Auswahl (V), Straße (S), Gasse (G), Weg (W), Fluss (F), Linie (L: Straßenbahn,
  Eisenbahn, Mauern, Zäune, Hecken, Landstraße), Fläche (A: Parzelle je Nutzung, Sonderbau, Platz, Baublock, Grün und
  Land, Wasser; die Art im Auswahlfeld neben den Werkzeugen), Punkt (P: Brunnen, Denkmal, Baum, Laternen, Bank,
  Litfaßsäule, Tor, Haltestelle, Startpunkt), Brücke (B), Messen (M).
- **Zeichnen:** Klicks setzen die Punkte einer Mittellinie oder die Ecken einer Fläche; ein Doppelklick oder die
  Eingabetaste beendet, die Rücktaste nimmt den letzten Punkt zurück, Esc bricht ab. Der Fang (rechts in der
  Werkzeugleiste ein- und auszuschalten) springt auf Endpunkte, Mitten, Schnittpunkte, das Lot vom letzten Punkt und
  das Raster (0,5 bis 50 m, je nach Zoom); Punkte werden auf den Zentimeter gerundet.
- **Brücke:** ein Klick auf einen Weg (oder die Eisenbahn) dort, wo er Wasser kreuzt: die Brücke reicht entlang der
  Mittellinie 3 m vor das Wasser bis 3 m dahinter und ist so breit wie der Weg.
- **Auswahl:** Klick wählt (Umschalt: dazu oder weg), Ziehen auf leerer Fläche zieht einen Rahmen (nach rechts: was
  ganz innen liegt, nach links: was er berührt), Griffe an den Punkten der Auswahl ziehen einen Punkt, Ziehen auf
  der Auswahl verschiebt sie; Entf löscht (Brücken und Haltestellen, die darauf zeigten, zeigen dann auf nichts).
- **Seitenleiste:** „Eigenschaften“ der Auswahl (Name, Art, Breiten, Gehwege, Belag, Sackgassen, Gleise, die Breiten
  eines Flusses je Punkt, bei Parzellen Nutzung, Geschosse von–bis, Bauweise in Anteilen (die anderen folgen, so dass
  es 100 % bleiben), Dach, Vorderseite; Höhe einer Mauer, Richtung eines Punkts, Linie einer Haltestelle); „Ebenen“
  blendet jede Art und das Raster aus und ein; „Befunde“ zeigt die Prüfung, ein Klick springt zur Stelle (das eine
  beteiligte Ding orange, das andere blau, die Stelle rot umkreist).
- **Namen** stehen in Metern und weichen einander aus: nach Vorrang (Plätze und Sonderbauten, Wege, Läden und
  Haltestellen, Grün und Wasser) probiert jeder einige Plätze und nimmt den ersten freien (kein anderer Name, kein
  Zeichen eines Punkts, kein anderer Weg), sonst kleiner, sonst fällt er weg; dieselbe Platzierung in jedem Zoom und
  im Bild. Weiter draußen als 3 m je Pixel blendet der Editor sie aus.
- **Rückgängig und Wiederholen** für jede Änderung (Strg+Z, Strg+Y); Neu, Öffnen, Speichern, Speichern unter; Export
  als JFScript-Modul (Strg+E) und als Bild der Ansicht (in doppelter Größe).

## Ohne Fenster

```sh
gamecad --check [--quick]                       # alle Testgruppen (tests/check.uis)
gamecad --pruefen PLAN [--out ORDNER]           # pruefung.txt, pruefbogen_N.png, befunde.png; Exit 3 bei Befunden
gamecad --png PLAN BILD.png [--view world|town|market|all] [--size 1600x1200]
gamecad --export PLAN citymap.jfs               # das JFScript-Modul
gamecad --resave EIN AUS                        # einlesen und in der einen Form schreiben
```

## Die Prüfregeln

Auf der gezeichneten Geometrie (Mittellinien mit ihren Breiten, Flächen, wie sie gezeichnet sind), ohne die
abgeleitete Geometrie von GC3:

| Regel | was sie verlangt |
| --- | --- |
| Welt | jeder Punkt liegt in der Welt (3072 × 3072 m um den Ursprung) |
| Zugang | jede Parzelle und jeder Sonderbau grenzt auf mindestens 2 m an eine Straße, Gasse oder einen Platz (höchstens 1,5 m vom Rand des Wegs); die längste solche Kante ist die Vorderseite, wenn keine vorgegeben ist |
| Wegenetz | Straßen, Gassen, Wege und Plätze hängen zusammen (ein Ende im Band eines Wegs, Mittellinien, die sich kreuzen, ein Weg in oder an einem Platz) |
| Offenes Ende | ein Ende, das nichts trifft, ist als Sackgasse markiert |
| Breite | Gasse 2,5 bis 5 m, Straße 6 m Fahrbahn, Straße mit Straßenbahn 8 m Fahrbahn, Weg 1 m |
| Überlappung | Parzellen, Sonderbauten, Plätze, Blöcke, Wasser, Gleise und Wege überlappen sich nicht (mehr als 5 cm oder 0,5 m²); Wege kreuzen Wege und laufen in Plätze; über Wasser nur auf einer Brücke |
| Brücke | sie liegt auf der Mittellinie ihres Wegs, ist mindestens so breit wie seine Fahrbahn, beide Enden liegen an Land, das Wasser fließt unter ihr durch |
| Straßenbahn | sie fährt nur auf Fahrbahnen von Straßen und auf Plätzen; Haltestellen liegen höchstens 3 m neben ihr, höchstens 400 m auseinander, eine an jedem Ende (50 m) |
| Startpunkt | genau einer |

## Das Dateiformat (`.citymap`)

UTF-8-Text, eine Angabe je Zeile, damit eine Änderung des Plans ein kleiner Diff in git ist. Derselbe Plan wird Byte
für Byte gleich geschrieben: die Objekte nach Art (in der Reihenfolge der Tabelle unten), dann nach Nummer, jede
Angabe an ihrem Platz, Zahlen in Metern mit zwei Stellen nach dem Punkt, Zeilenende LF.

```
citymap 1
name "Entwurf 1"
world -1536.00 -1536.00 1536.00 1536.00
next 562

street 2
  name "Bahnhofstraße"
  class main
  width 10.00
  sidewalk 3.00
  surface cobble
  at -505.00 40.00
  at -424.50 40.00
```

Die erste Zeile ist die Art der Datei und ihre Version. Der Kopf sagt den Namen des Plans, die Welt (x0 y0 x1 y1) und
die nächste freie Nummer (Nummern werden nie zweimal vergeben, so bleiben Verweise und die Nummern im Export
stabil). Dann je Objekt eine Zeile mit Art und Nummer, darunter eingerückt seine Angaben; `at` sind seine Punkte in
ihrer Reihenfolge (eine Fläche ohne Wiederholung des ersten Punkts, ein Fluss mit der Breite an jedem Punkt: `at x y
breite`, in Fließrichtung).

| Art | Angaben (außer `name` und `at`) |
| --- | --- |
| `street` | `class` main, side, country; `width` (Fahrbahn), `sidewalk` (je Seite), `surface` none, cobble, paving, gravel, earth; `open` start, end, both (markierte Sackgasse) |
| `lane` | `width`, `surface`, `open` |
| `path` | `kind` footpath, park, field, bank, forest; `width`, `surface`, `open` |
| `tram` | – (die Haltestellen sind Punkte mit `line`) |
| `railway` | `tracks`, `width` |
| `river` | `kind` river, brook; `at x y breite` |
| `water` | `kind` lake, pond, harbour, millrace |
| `square` | `kind` square, market, church, station, court; `surface` |
| `block` | `derived` (von GC3 aus den Straßen gemacht; es darf ihn neu machen) |
| `parcel` | `use` residential, shop, workshop, inn, yard; `floors` von bis; `build` timber, plaster, brick, sandstone mit Anteilen (zusammen 100); `roof` gable, hip, half_hip, mansard, flat; `front` (die Kante i von Punkt i zu i + 1, sonst bestimmt die Prüfung sie); `derived` |
| `special` | `kind` church, town_hall, station, castle, clock_workshop, school, post, mill, estate, chapel, other; `derived` |
| `green` | `kind` park, garden, cemetery, meadow, field, forest, farmyard |
| `wall` | `kind` town_wall, park_wall, yard_wall, fence, hedge; `height`, `closed` |
| `point` | `kind` fountain, monument, tree, lamp, lamp_electric, bench, column, gate, stop, start; `angle` (Grad im Uhrzeigersinn von Norden), `line` (die Straßenbahn einer Haltestelle) |
| `bridge` | `kind` stone, wood, iron; `width`, `way`, `water` (Nummern; ohne: aus der Lage); genau zwei `at` |

Der Leser nimmt auch, was ein Mensch dazuschreibt (Kommentare mit `#` auf eigener Zeile, Leerzeilen, CRLF, eine BOM,
andere Einrückung, die Angaben in anderer Reihenfolge, mehr Nachkommastellen: auf den Zentimeter gerundet) und
verweigert alles andere mit Zeile und Grund (`Zeile 6: „sidewalk“ gibt es bei „lane“ nicht`), ohne abzustürzen:
Zahlen bis 1 000 000 m, höchstens 200 000 Objekte, 100 000 Punkte je Objekt, Zeilen bis 4096 Bytes. Eine Datei
einer neueren Version verweigert er (ein älteres GameCAD würde verlieren, was es nicht kennt).

**Koordinaten:** Meter, x nach Osten, y nach Norden. Spiel 2 bildet einen Punkt (x, y) des Plans auf seinen Boden
(x, z) mit z = −y ab (seine z-Achse zeigt nach Süden: das Tal der Testlandschaft fällt nach +z, ein Gieren von 0
blickt nach −z, nach Norden); die Höhe kommt mit GC5.

**Gelände (GC5, später):** Höhenpunkte und Höhenlinien kommen als eigene Arten in denselben Plan (etwa `height` mit
`at x y z` und `contour` mit einer Höhe und ihren Punkten) und mit ihnen die Version 2 des Formats. Ein GameCAD, das
nur Version 1 liest, verweigert solche Dateien mit einem klaren Grund, statt die Höhen beim Speichern zu verlieren.

## Der Export (`citymap.jfs`)

Ein JFScript-Modul aus einfachen Listen, das die Module der Stadt mit `import("citymap.jfs")` lesen; JFScript bleibt,
wie es ist. Alles in den Koordinaten des Bodens von Spiel 2: `[x, z]` in Metern; Ringe gegen den Uhrzeigersinn von
oben gesehen (in den Zahlen von x und z ist ihre Fläche also negativ). Je Art eine Liste, nach Nummer, ein Objekt je
Zeile: `streets`, `lanes`, `paths`, `trams` (mit ihren Haltestellen und deren Lage entlang der Linie), `railways`,
`rivers` (mit den Breiten), `waters`, `squares`, `blocks`, `parcels`, `specials`, `greens`, `walls`, `points`,
`bridges`, dazu `version`, `name`, `world` und `start`. Eine Parzelle (und ein Sonderbau) hat ihre Vorderseite:
`front: {edge, a, b, way, way_kind, length}`, die Kante von `a` nach `b` entlang des Rings, die Parzelle links davon,
der Weg oder Platz `way` rechts. Straßen sagen, ob die Straßenbahn auf ihnen fährt (`tram`).

```js
let plan = import("citymap.jfs")
for p in plan.parcels {
  model.add(geom.prism(p.ring, p.floors[1] * 3.2), "putz", "parzelle ${p.id}")
}
```

## Der erste Entwurf

`plans/entwurf_1.citymap`: die Altstadt in ihren Wällen um den Markt mit Rathaus, Kirche, Brunnen und der
Uhrmacherei des Großonkels, Läden und dem Gasthaus „Zum Goldenen Hirsch“, Fachwerkgassen; das Bahnhofsviertel im
Westen; die Kalme mit der Alten Brücke und dem Uferweg; die Festwiese; das Schloss auf dem Hügel östlich des Flusses
mit seinem Park; die Straßenbahn Bahnhof – Markt – Schloss mit sieben Haltestellen; das Gut Lindenhof im Nordwesten,
das Dorf Erlenried im Südosten, Wald, Felder und Landstraßen. Alle Namen sind erfunden. Er erfüllt alle Prüfregeln.
`tools/entwurf_1.py` hat ihn einmal erzeugt; von hier an wird der Plan in GameCAD weitergezeichnet (das Skript noch
einmal laufen zu lassen, würde diese Änderungen überschreiben).

## Dateien

| Datei | Inhalt |
| --- | --- |
| `src/model.rs` | der Plan: Arten, Sorten, Objekte, Nummern |
| `src/format.rs` | die `.citymap`-Datei: Schreiben und Lesen |
| `src/geo.rs` | ebene Geometrie der Prüfungen und Werkzeuge |
| `src/checks.rs` | die Prüfregeln |
| `src/export.rs` | das JFScript-Modul |
| `src/draw.rs` | der Plan als `render2d`-Szene, Bilder über den CPU-Weg |
| `src/labels.rs` | wohin die Namen kommen |
| `src/sheet.rs` | die Prüfbögen, die Ansichten Welt, Stadt, Markt |
| `src/app.rs`, `view.rs`, `tools.rs`, `panel.rs` | der Editor |
| `src/t_core.rs`, `t_draft.rs` | die Testgruppen von `--check` |
| `tests/*.uis` | die Skripte der Oberfläche (ohne Fenster, `--no-gpu`) |
