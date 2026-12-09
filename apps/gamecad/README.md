# GameCAD

Ein kleines CAD, in dem wir die Stadt von Spiel 2 ([docs/GAME2.md](../../docs/GAME2.md)) erst in 2D zeichnen und
planen: Straßen, Gassen, Wege, Plätze, Parzellen, Sonderbauten, Fluss, Brücken, Straßenbahn, Grün und Land. Der Plan
ist die eine Wahrheit für die Lage der Stadt; die Module der Stadt (`apps/game2/content`) bauen aus seinem Export. Der
Plan dazu steht in [docs/GAMECAD.md](../../docs/GAMECAD.md), der Stand von GC1 bis GC3 an dessen Ende.

```sh
python build_rs.py app gamecad --target win      # build/win/gamecad.exe (auch linux, mac)
python build_rs.py test gamecad                  # tests/*.uis auf Windows und Linux
build/win/gamecad.exe apps/gamecad/plans/entwurf_1.citymap      # der Editor mit dem ersten Entwurf
build/win/gamecad.exe apps/gamecad/plans/entwurf_2.citymap      # der zweite: die gewachsene Altstadt
```

## Der Editor

Aufgebaut wie JFDiagrammer (der Stil NetLab): die eigene Titelleiste mit dem Schnellzugriff (Speichern, Rückgängig,
Wiederholen), darunter die Registerzeile und das Menüband, in der Mitte die Ansicht des Plans, rechts die Bereiche
Eigenschaften und Ebenen über Befunde (verschieben, lösen, ausblenden wie in JFDiagrammer; Ansicht › Bereiche zeigt sie
wieder), unten die Statusleiste: die Koordinaten des Zeigers in Metern, der Fang, was das Werkzeug als Nächstes
erwartet (oder die letzte Meldung), die Befunde (ein Klick zeigt sie), die Auswahl, der Maßstab mit Verkleinern,
Vergrößern und Ganzer Plan.

| Register | Gruppen |
| --- | --- |
| **Datei** | die Backstage: Neu (leerer Plan, Entwurf 1, Entwurf 2), Öffnen (Durchsuchen, zuletzt verwendet), Speichern, Speichern unter, Exportieren (JFScript-Modul, Bild der Ansicht, Prüfbogen), Info, Beenden |
| **Start** | Zwischenablage (Einfügen, Ausschneiden, Kopieren), Rückgängig, Auswählen (Auswahl, Alles auswählen, Löschen), Zeichnen (Straße, Gasse, Weg, Parzelle ▾, Punkt ▾, Messen), Plan (Ableiten, Plan prüfen) |
| **Zeichnen** | Auswahl (mit Messen, Linie beenden, Punkt zurücknehmen), Wege (Straße, Gasse, Weg, Landstraße, Straßenbahn, Eisenbahn), Flächen (Parzelle ▾ je Nutzung, Platz ▾, Baublock, Grün und Land ▾), Gebäude (Sonderbau ▾), Wasser (Fluss, Wasserfläche ▾, Brücke), Punkte (Punkt ▾, Mauer ▾), Fang (Endpunkt, Mitte, Schnitt, Lot, Raster) |
| **Ableiten** | Ableiten; Block (der gewählte Block: Fronten von–bis, Tiefe, Samen); Auswahl (Sperren, Freigeben) |
| **Ansicht** | Zoom (Ganzer Plan, Vergrößern, Verkleinern), Ansichten (Die Welt, Die Stadt, Die Altstadt, Der Markt), Einblenden (Raster, Namen, Ebenen ▾), Bereiche (Eigenschaften, Ebenen, Befunde) |
| **Prüfen** | Plan prüfen (F5), Befunde (Nächster Befund F8, Vorheriger Umschalt+F8, der Bereich), Prüfbogen speichern |

Zugriffstasten wie in JFDiagrammer: Alt (oder F10) zeigt die Tasten der Register und des Schnellzugriffs (1, 2, 3), die
Taste eines Registers die seiner Befehle. Jeder Befehl hat seine QuickInfo mit der Tastenkombination; die Tasten der
Werkzeuge und Befehle sind geblieben.

- **Ansicht:** mit der mittleren oder rechten Maustaste verschieben, mit dem Rad am Zeiger zoomen; Maßstabsleiste
  links unten, Nordpfeil rechts oben, ein Raster von 10 m und 100 m (je nach Zoom). „Ansicht“ zeigt den ganzen Plan,
  die Welt, die Stadt oder den Markt. Ohne GPU (oder mit `--no-gpu`) zeichnet die Ansicht über den CPU-Weg von
  `render2d`, sonst auf der GPU, beides gleich.
- **Werkzeuge** (Tasten in Klammern): Auswahl (V), Straße (S), Gasse (G), Weg (W), Fluss (F), Linie (L: Straßenbahn,
  Eisenbahn, Mauern, Zäune, Hecken, Landstraße), Fläche (A: Parzelle je Nutzung, Sonderbau, Platz, Baublock, Grün und
  Land, Wasser), Punkt (P: Brunnen, Denkmal, Baum, Laternen, Bank, Litfaßsäule, Tor, Haltestelle, Startpunkt, Markierung), Brücke
  (B), Messen (M); die Art wählt das Register Zeichnen (die Menüs der Flächen, Gebäude, Wasser, Punkte und Mauern).
- **Zeichnen:** Klicks setzen die Punkte einer Mittellinie oder die Ecken einer Fläche; ein Doppelklick oder die
  Eingabetaste beendet, die Rücktaste nimmt den letzten Punkt zurück, Esc bricht ab. Der Fang (Zeichnen › Fang)
  springt auf Endpunkte, Mitten, Schnittpunkte, das Lot vom letzten Punkt und
  das Raster (0,5 bis 50 m, je nach Zoom); Punkte werden auf den Zentimeter gerundet.
- **Brücke:** ein Klick auf einen Weg (oder die Eisenbahn) dort, wo er Wasser kreuzt: die Brücke reicht entlang der
  Mittellinie 3 m vor das Wasser bis 3 m dahinter und ist so breit wie der Weg.
- **Auswahl:** Klick wählt (Umschalt: dazu oder weg), Ziehen auf leerer Fläche zieht einen Rahmen (nach rechts: was
  ganz innen liegt, nach links: was er berührt), Griffe an den Punkten der Auswahl ziehen einen Punkt, Ziehen auf
  der Auswahl verschiebt sie; Entf löscht (Brücken und Haltestellen, die darauf zeigten, zeigen dann auf nichts).
  Kopieren (Strg+C) legt die Auswahl als Stück einer `.citymap` in die Zwischenablage, Einfügen (Strg+V) setzt sie
  als neue Dinge 10 m nach Südosten (Verweise unter ihnen folgen), Ausschneiden (Strg+X) kopiert und löscht.
- **Bereiche:** „Eigenschaften“ der Auswahl (Name, Art, Breiten, Gehwege, Belag, Sackgassen, Gleise, die Breiten
  eines Flusses je Punkt, bei Parzellen Nutzung, Geschosse von–bis, Bauweise in Anteilen (die anderen folgen, so dass
  es 100 % bleiben), Dach, Vorderseite; Höhe einer Mauer, Richtung eines Punkts, Linie einer Haltestelle); „Ebenen“
  blendet jede Art und das Raster aus und ein; „Befunde“ zeigt die Prüfung, ein Klick springt zur Stelle (das eine
  beteiligte Ding orange, das andere blau, die Stelle rot umkreist).
- **Namen** stehen in Metern und weichen einander aus: nach Vorrang (Plätze und Sonderbauten, Wege, Läden und
  Haltestellen, Grün und Wasser) probiert jeder einige Plätze und nimmt den ersten freien (kein anderer Name, kein
  Zeichen eines Punkts, kein anderer Weg), sonst kleiner, sonst fällt er weg; dieselbe Platzierung in jedem Zoom und
  im Bild. Weiter draußen als 3 m je Pixel blendet der Editor sie aus.
- **Ableiten (GC3)** (Strg+D, Register Ableiten und Start): aus den Wegen und Plätzen macht
  `lib/geom` (`geom::plan`) die Straßenfläche mit sauberen Kreuzungen und Einmündungen, die Blöcke (das Land zwischen
  den Straßen, ohne Wasser, Plätze, Gleise und Grün), die Parzellen entlang der Vorderseiten jedes Blocks und eine
  Brücke, wo ein Weg Wasser kreuzt und keine von Hand gezeichnete es überspannt. Die Ansicht zeichnet die Wege als
  diese Fläche (Kreuzungen und Plätze gehen ineinander über, keine runden Enden in einen Platz), beim Ziehen eines
  Wegs bis zum Loslassen als Bänder. Ein Weg hat seinen **Eckradius** (die Ecken, wo er einen anderen trifft); ein
  Block die **Breiten seiner Parzellen** (schmalste und breiteste Front), ihre **Tiefe** und den **Samen** der Breiten
  (0: die Vorgabe nach seinen Wegen: Gassen und Plätze 5 bis 10 m, Straßen 7 bis 12 m, Landstraßen 14 bis 24 m) und
  „Neu ableiten“. Abgeleitetes trägt das Häkchen „Abgeleitet“: was **von Hand** geändert wird (seine Punkte oder
  seine Angaben), verliert es und bleibt beim nächsten Ableiten, wie es ist; die abgeleiteten Parzellen legen sich
  um diese und um die Sonderbauten herum. Ein unverändert abgeleiteter Plan ergibt beim nächsten Ableiten dieselben
  Bytes (Nummern bleiben, wo dieselben Punkte herauskommen). Ableiten › Sperren macht die gewählten abgeleiteten
  Parzellen und Brücken zu solchen von Hand, Freigeben gibt sie dem nächsten Ableiten zurück.
- **Rückgängig und Wiederholen** für jede Änderung (Strg+Z, Strg+Y); Neu, Öffnen, Speichern, Speichern unter; Export
  als JFScript-Modul (Strg+E), als Bild der Ansicht (in doppelter Größe) und als Prüfbogen (die Liste der Befunde und
  ihre Bilder, wie `gamecad --pruefen`).

## Ohne Fenster

```sh
gamecad --check [--quick]                       # alle Testgruppen (tests/check.uis)
gamecad --pruefen PLAN [--out ORDNER]           # pruefung.txt, pruefbogen_N.png, befunde.png; Exit 3 bei Befunden
gamecad --png PLAN BILD.png [--view world|town|market|all|X0,Y0,X1,Y1] [--size 1600x1200]
gamecad --export PLAN citymap.jfs               # das JFScript-Modul
gamecad --resave EIN AUS                        # einlesen und in der einen Form schreiben
gamecad --derive EIN AUS                        # (GC3) Blöcke, Parzellen und Brücken neu ableiten
```

## Die Prüfregeln

Auf dem gezeichneten Plan; wo es darum geht, wo die Fläche eines Wegs liegt, auf der abgeleiteten Straßenfläche von
GC3 (mit ihren Kreuzungen und runden Ecken; verweigert `lib/geom` das Wegenetz, auf den Bändern der Mittellinien):

| Regel | was sie verlangt |
| --- | --- |
| Welt | jeder Punkt liegt in der Welt (3072 × 3072 m um den Ursprung) |
| Zugang | jede Parzelle und jeder Sonderbau grenzt auf mindestens 2 m an eine Straße, Gasse oder einen Platz: Kanten, die höchstens 1,5 m vom Rand der Straßenfläche an ihm entlang laufen (Seite, Ende, runde Ecke) oder in ihr liegen; die Vorderseite ist der längste Zug solcher Kanten an einem Weg (an einer gebogenen Gasse sind es mehrere kurze), wenn keine vorgegeben ist |
| Wegenetz | Straßen, Gassen, Wege und Plätze hängen zusammen (ein Ende im Band eines Wegs, Mittellinien, die sich kreuzen, ein Weg in oder an einem Platz) |
| Offenes Ende | ein Ende, das nichts trifft, ist als Sackgasse markiert |
| Breite | Gasse 2,5 bis 5 m, Straße 6 m Fahrbahn, Straße mit Straßenbahn 8 m Fahrbahn, Weg 1 m |
| Überlappung | Parzellen, Sonderbauten, Plätze, Blöcke, Wasser, Gleise und Wege überlappen sich nicht (mehr als 5 cm oder 0,5 m²; ein Weg mit seiner Straßenfläche); Wege kreuzen Wege und laufen in Plätze; jedes Stück einer Mittellinie über Wasser liegt auf einer Brücke, die es ganz überspannt, und neben den Brücken bleibt die Straßenfläche aus dem Wasser (auch wo die Mittellinie trocken bleibt, etwa an einem Ufer) |
| Brücke | sie liegt auf der Mittellinie ihres Wegs, ist mindestens so breit wie seine Fahrbahn, beide Enden liegen an Land, das Wasser fließt unter ihr durch |
| Straßenbahn | sie fährt nur auf Fahrbahnen von Straßen und auf Plätzen; Haltestellen liegen höchstens 3 m neben ihr, höchstens 400 m auseinander, eine an jedem Ende (50 m) |
| Startpunkt | genau einer |
| Mühle | eine Mühle steht an ihrem Wasser: höchstens 1 m von einem Mühlgraben, Fluss oder Teich |
| Markierung | jede Markierung hat einen Namen, ohne Leerzeichen an seinen Enden, und keine zwei haben denselben |

**Die Markierung** (S17, 09.12.2026): ein Punkt mit einem Namen und einer Richtung, den das Spiel selbst deutet; GameCAD
kennt keine Punktarten nur für ein Spiel. Spiel 2 nimmt `auto_onkel` als den Platz des Wagens des Großonkels. Gesetzt wie
jeder Punkt (Zeichnen › Punkte › Markierung): eine neue heißt `markierung_1`, `markierung_2` ...; Name und Richtung in der
Seitenleiste Eigenschaften, die sagt, wenn der Name fehlt oder schon vergeben ist; gezeichnet als violette Raute mit
einem Strich in ihrer Richtung und ihrem Namen.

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
| `street` | `class` main, side, country; `width` (Fahrbahn), `sidewalk` (je Seite), `surface` none, cobble, paving, gravel, earth; `radius` (Eckradius an Kreuzungen, ohne: 0); `open` start, end, both (markierte Sackgasse) |
| `lane` | `width`, `surface`, `radius`, `open` |
| `path` | `kind` footpath, park, field, bank, forest; `width`, `surface`, `radius`, `open` |
| `tram` | – (die Haltestellen sind Punkte mit `line`) |
| `railway` | `tracks`, `width` |
| `river` | `kind` river, brook; `at x y breite` |
| `water` | `kind` lake, pond, harbour, millrace |
| `square` | `kind` square, market, church, station, court; `surface` |
| `block` | `parcels` schmalste breiteste Tiefe (die Parzellen, die GC3 in ihm macht; ohne: die Vorgabe nach seinen Wegen), `seed` (der Samen der Breiten); `derived` (von GC3 aus den Straßen gemacht; es darf ihn neu machen) |
| `parcel` | `use` residential, shop, workshop, inn, yard; `floors` von bis; `build` timber, plaster, brick, sandstone mit Anteilen (zusammen 100); `roof` gable, hip, half_hip, mansard, flat; `front` (die Kante i von Punkt i zu i + 1, sonst bestimmt die Prüfung sie); `derived` |
| `special` | `kind` church, town_hall, station, castle, clock_workshop, school, post, mill, estate, chapel, other; `derived` |
| `green` | `kind` park, garden, cemetery, meadow, field, forest, farmyard |
| `wall` | `kind` town_wall, park_wall, yard_wall, fence, hedge; `height`, `closed` |
| `point` | `kind` fountain, monument, tree, lamp, lamp_electric, bench, column, gate, stop, start, marker; `angle` (Grad im Uhrzeigersinn von Norden), `line` (die Straßenbahn einer Haltestelle) |
| `bridge` | `kind` stone, wood, iron; `width`, `way`, `water` (Nummern; ohne: aus der Lage); `derived`; genau zwei `at` |

Der Leser nimmt auch, was ein Mensch dazuschreibt (Kommentare mit `#` auf eigener Zeile, Leerzeilen, CRLF, eine BOM,
andere Einrückung, die Angaben in anderer Reihenfolge, mehr Nachkommastellen: auf den Zentimeter gerundet) und
verweigert alles andere mit Zeile und Grund (`Zeile 6: „sidewalk“ gibt es bei „lane“ nicht`), ohne abzustürzen:
Zahlen bis 1 000 000 m, höchstens 200 000 Objekte, 100 000 Punkte je Objekt, Zeilen bis 4096 Bytes. Eine Datei
einer neueren Version verweigert er (ein älteres GameCAD würde verlieren, was es nicht kennt).

**Versionen:** Eine Datei sagt die kleinste Version, die alles in ihr fasst: 1, mit einer Markierung (`kind marker`, S17)
2. Ein Plan ohne Markierung bleibt so Byte für Byte, wie er war, und ein älteres GameCAD liest ihn weiter; eine Datei der
Version 1 mit einer Markierung verweigert der Leser (GameCAD schreibt keine solche).

**Koordinaten:** Meter, x nach Osten, y nach Norden. Spiel 2 bildet einen Punkt (x, y) des Plans auf seinen Boden
(x, z) mit z = −y ab (seine z-Achse zeigt nach Süden: das Tal der Testlandschaft fällt nach +z, ein Gieren von 0
blickt nach −z, nach Norden); die Höhe kommt mit GC5.

**Gelände (GC5, später):** Höhenpunkte und Höhenlinien kommen als eigene Arten in denselben Plan (etwa `height` mit
`at x y z` und `contour` mit einer Höhe und ihren Punkten) und mit ihnen die Version 3 des Formats. Ein GameCAD, das
nur Version 2 liest, verweigert solche Dateien mit einem klaren Grund, statt die Höhen beim Speichern zu verlieren.

## Der Export (`citymap.jfs`)

Ein JFScript-Modul aus einfachen Listen, das die Module der Stadt mit `import("citymap.jfs")` lesen; JFScript bleibt,
wie es ist. Alles in den Koordinaten des Bodens von Spiel 2: `[x, z]` in Metern; Ringe gegen den Uhrzeigersinn von
oben gesehen (in den Zahlen von x und z ist ihre Fläche also negativ). Je Art eine Liste, nach Nummer, ein Objekt je
Zeile: `streets`, `lanes`, `paths`, `trams` (mit ihren Haltestellen und deren Lage entlang der Linie), `railways`,
`rivers` (mit den Breiten), `waters`, `squares`, `blocks`, `parcels`, `specials`, `greens`, `walls`, `points`,
`bridges`, dazu `version`, `name`, `world` und `start`; `markers` (S17) die Markierungen, nicht unter `points`: je
`{id, name, at, bearing, ground}`. Eine Parzelle (und ein Sonderbau) hat ihre Vorderseite:
`front: {edge, a, b, way, way_kind, length}`, die längste Kante ihres Zugs entlang des Wegs von `a` nach `b` entlang
des Rings, die Parzelle links davon, der Weg oder Platz `way` rechts, `length` der ganze Zug. Straßen sagen, ob die
Straßenbahn auf ihnen fährt (`tram`), Wege ihren Eckradius (`radius`); Blöcke, Parzellen und Brücken, ob sie
abgeleitet sind (`derived`), Blöcke ihre Parzellenbreiten, Tiefe und Samen. `street_areas` (GC3) ist die
Straßenfläche in ihren Stücken: je eines für die Strecke eines Wegs oder eine Kreuzung (`junction`), mit dem Weg
(`way`, bei einer Kreuzung ihr erster), der Fläche und den Ringen (Löcher andersherum).

**Was die Stadt von Spiel 2 dazu braucht (GC6, `src/town.rs`):** abgeleitet beim Export, damit GameCAD der eine Ort bleibt,
an dem die Stadt geändert wird, und die Module der Stadt (`apps/game2/content/stadt`) nur bauen:

- je Parzelle ihre Vorderseite als Zug (`run`), ihre Hausnummer (`number`) und die **Bauplätze ihrer Häuser** (`lots`: je
  `{a, b, depth, left, right, number}`): Rechtecke an der Vorderseite, die in die Parzelle passen (die Front durch den
  innersten Punkt des Zugs, so breit, wie die Parzelle bis 11,5 m Tiefe erlaubt, sonst flacher; breiter als 14,5 m geteilt;
  schmaler als 4,6 m: kein Haus), was an ihren Seiten liegt (`house`: ein anderer Bauplatz oder ein Sonderbau daneben,
  `corner`: ein Weg, `free`), die Hausnummer an ihrem Weg (links der Richtung ungerade, rechts gerade, um einen Platz der
  Reihe nach);
- je Punkt der Boden, auf dem er steht (`ground`), je Haltestelle der Platz ihres Schilds (`sign`);
- `town`: die Zellen der Stadt (128 m, wie die Zellen von Spiel 2; um die Parzellen und Sonderbauten mit 24 m Rand), die
  Zellen der Weiler (`hamlets`: die Parzellen mit Bauplätzen außerhalb der Stadt, je Gruppe, 24 m Rand; Entwurf 2: Erlenried
  im Südosten, Zellen 3,5 bis 5,6), die Zahl der Bauplätze und der Parzellen ohne Haus; Boden, Bordsteine, Ufer und
  Bäume gibt es für die Zellen der Stadt und der Weiler;
- `ground`: je Zelle ihre Flächen nach Art (`road` und `plaza` 15 cm unter den Gehwegen, `walk`, `lane`, `path`, `square`,
  `yard`, `green`, `rail`, `water`, `land`) mit Belag und Ringen auf den Millimeter; sie füllen jede Zelle genau einmal,
  Stücke, die sich nur an einer Ecke berühren, liegen 1 mm auseinander;
- `ground_lines`: je Zelle die Bordsteine (`kerb`: die tiefe Fahrbahn links der Richtung) und Ufer (`bank`: das Wasser links);
- `tram_poles`: die Masten der Straßenbahn alle 30 m auf dem Gehweg neben dem Gleis (auf einem Platz auf seinem Pflaster),
  1,5 m vor den Häusern (wo der Gehweg schmal ist, bis 6 m weiter oder zurück; sonst 1,2 m), auf einer Brücke auf ihrem
  Gehweg (1 m innen an der Brüstung), je mit dem Punkt des Gleises,
  über dem ihr Ausleger endet, und wie weit die Häuser sind (`house`, höchstens 3 m: näher als 1,5 m baut die Stadt einen
  kürzeren Mast unter ihren Traufen);
- `trees`: die Bäume der Punkte und, verstreut, die der Parks (alle 16 m), Friedhöfe (11 m) und Gärten (9 m) in der Stadt,
  nicht auf Sonderbauten (im Park 7 m, auf dem Friedhof 5 m, im Garten 4 m Abstand) und nicht neben den Bäumen des Plans.

Die Gruppe `town` von `--check` prüft das an Entwurf 2 (jeder Bauplatz in seiner Parzelle, keiner über einem anderen, die
Flächen füllen jede Zelle, Bordsteine und Ufer an der richtigen Seite, Masten neben dem Gleis, JFScript liest es) und dass
`apps/game2/content/stadt/citymap.jfs` der Export des Entwurfs ist.

```js
let plan = import("citymap.jfs")
for p in plan.parcels {
  model.add(geom.prism(p.ring, p.floors[1] * 3.2), "putz", "parzelle ${p.id}")
}
```

## Die Entwürfe

`plans/entwurf_1.citymap`: die Altstadt in ihren Wällen um den Markt mit Rathaus, Kirche, Brunnen und der
Uhrmacherei des Großonkels, Läden und dem Gasthaus „Zum Goldenen Hirsch“, Fachwerkgassen; das Bahnhofsviertel im
Westen; die Kalme mit der Alten Brücke und dem Uferweg; die Festwiese; das Schloss auf dem Hügel östlich des Flusses
mit seinem Park; die Straßenbahn Bahnhof – Markt – Schloss mit sieben Haltestellen; das Gut Lindenhof im Nordwesten,
das Dorf Erlenried im Südosten, Wald, Felder und Landstraßen. Alle Namen sind erfunden. Er erfüllt alle Prüfregeln.
`tools/entwurf_1.py` hat ihn einmal erzeugt; von hier an wird der Plan in GameCAD weitergezeichnet (das Skript noch
einmal laufen zu lassen, würde diese Änderungen überschreiben). Er bleibt als Beispiel: ein Raster, seine Parzellen
von Hand, seine Wege ohne Eckradius.

`plans/entwurf_2.citymap`: die gewachsene Altstadt (die Entscheidung des Nutzers vom 08.12.2026). Ein ungleiches Oval
aus vier Straßen, wo die Stadtmauer stand, jede nach ihrer Seite benannt und durch ihr Tor (Westwall im Westen,
Nordwall im Norden mit dem Obertor, Ostwall am Fluss mit dem Brückentor, Südwall im Süden mit dem Untertor; die Tore
als Punkte; Reste der Mauer davor); der Markt als lange, ungleiche Aufweitung der Hohen Straße zwischen Westtor und
Brücke, mit Rathaus, Brunnen, Denkmal, der Uhrmacherei Haberland, zwölf benannten Läden und dem Gasthaus „Zum Goldenen
Hirsch“; die Stadtkirche St. Martin auf ihrem eigenen Kirchplatz mit dem Kirchhof und der Lateinschule; kleine
Plätze, wo Gassen sich treffen (Holzmarkt, Salzplatz, Brunnenplatz); gebogene Gassen, die dem Fluss und dem Hang
folgen, mit einem Knick, einer Sackgasse in einen Hof und versetzten Einmündungen; vor dem Ostwall die
Gerberstraße, der Mühlgraben mit der Kalmemühle an seinem Ufer und seinen abgeleiteten Stegen. Westlich des Rings das
Bahnhofsviertel um 1890: gerade Straßen, größere Blöcke, der Bahnhof am Gleis (dazwischen der Bahnsteig, ein Streifen
des Bahnhofsplatzes, der um das Gebäude herum zum Vorplatz reicht), Post, Hotel. Der Rest
(Fluss, Schloss, Festwiese, Dorf, Gut, Wald, Felder, Landstraßen, Straßenbahn mit acht Haltestellen) wie im ersten
Entwurf. Die Blöcke und Parzellen sind von GC3 (Altstadt 5 bis 10 m Front, bis 32 m tief; am Fluss 6 bis 12 m; im
Bahnhofsviertel 12 bis 20 m, bis 40 m tief), danach von Hand angepasst: die Läden am Markt benannt und behalten, das
Gasthaus, die Uhrmacherei. Er leitet sich zu sich selbst ab und erfüllt alle Prüfregeln. `tools/entwurf_2.py` hat
ihn erzeugt (`entwurf_2.py all build/win/gamecad.exe AUS.citymap`: gezeichneter Plan, Ableiten, Anpassen, Ableiten).

## Dateien

| Datei | Inhalt |
| --- | --- |
| `src/model.rs` | der Plan: Arten, Sorten, Objekte, Nummern |
| `src/format.rs` | die `.citymap`-Datei: Schreiben und Lesen |
| `src/geo.rs` | ebene Geometrie der Prüfungen und Werkzeuge |
| `src/checks.rs` | die Prüfregeln |
| `src/derive.rs` | (GC3) Straßenfläche, Blöcke, Parzellen und Brücken aus `geom::plan` |
| `src/export.rs` | das JFScript-Modul |
| `src/town.rs` | (GC6) was die Stadt von Spiel 2 dazu braucht: Bauplätze, Hausnummern, Boden je Zelle, Bordsteine, Ufer, Masten, Bäume |
| `src/draw.rs` | der Plan als `render2d`-Szene, Bilder über den CPU-Weg |
| `src/labels.rs` | wohin die Namen kommen |
| `src/sheet.rs` | die Prüfbögen, die Ansichten Welt, Stadt, Markt |
| `src/app.rs`, `view.rs`, `tools.rs`, `panel.rs` | der Editor: Befehle, Ansicht, Werkzeuge, Bereiche |
| `src/shell.rs`, `ribbon.rs`, `backstage.rs`, `icons.rs` | das Fenster wie JFDiagrammer: Titelleiste, Menüband, Backstage, angedockte Bereiche, Statusleiste, Icons |
| `icons/`, `tools/mkicons.py` | die Icons (SVG, JFDiagrammers Zeichenregeln und Umwandler) -> `src/icons_data.rs` |
| `src/t_core.rs`, `t_draft.rs`, `t_town.rs` | die Testgruppen von `--check` |
| `tests/*.uis` | die Skripte der Oberfläche (ohne Fenster, `--no-gpu`) |
| `tools/entwurf_1.py`, `tools/entwurf_2.py` | haben die Entwürfe einmal erzeugt |
| `plans/` | die Entwürfe |
