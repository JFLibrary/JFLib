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

- **Eigene Textdatei** (Vorschlag: Endung `.stadtplan`): versioniert, Zeile für Zeile, gut lesbar in git-Diffs.
  Derselbe Plan wird Byte für Byte gleich gespeichert.
- **Export als JFScript-Modul** (`stadtplan.jfs`, Listen von Straßen, Parzellen, Sonderbauten und Punkten). Die Module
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
| GC6 Anbindung | die Module der Stadt bauen aus dem Plan; `modeltool` baut die ganze Stadt; Zellen (Welle 3a) |
| GC7 Handy | Touch und Form der Geräte, wie die Pocket Gallery |

## Jetzt (08.12.2026)

Zwei Agenten laufen neben Welle 3 von Spiel 2 (Opus 5.5 auf xhigh; mit Welle 3 sind es fünf):

- **gamecad-app:** GC1 und GC2 in `apps/gamecad`, dazu ein erster Entwurf der Stadt als Plan zum Weiterzeichnen: Fluss
  im Tal, Markt, Straßen und Gassen, Bahnhof, Brücke, Schlossberg mit Park, Straßenbahnlinie, Felder.
- **gamecad-geom:** die Geometrie von GC3 in `lib/geom`, allgemein und nur als Ergänzung. Aus einem Netz von
  Mittellinien mit Breiten werden Straßenflächen mit Kreuzungen; die Flächen des ebenen Graphen werden Blöcke; ein Block
  wird entlang seiner Straßenseiten in Parzellen geteilt. Dazu Unit-Tests.

Danach: Durchsicht, zusammenführen, GC3 in der App verdrahten, Bilder für den Nutzer. GC4 bis GC7 je mit einem Ja.

## Fragen an den Nutzer

- Name des Werkzeugs („GameCAD“) und der Dateiart (`.stadtplan`)?
- Soll der Plan die eine Wahrheit für die Lage der Stadt sein? Vorschlag: ja. Welle 3b legt den Markt heute noch im
  Skript an und zieht danach auf den Plan um.
- Das Gelände in GameCAD (GC5) oder in einem eigenen Werkzeug?
- Auf dem Handy nur ansehen oder auch zeichnen?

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
