# Leistungsplan: Runde L3 (Stand 24.12.2026)

Der eine Ort für alles, was an Leistung und Speicher noch zu holen ist. Jedes Stück hat eine Nummer, einen Stand und ein Maß, an dem man sieht, ob es
fertig ist. Wer etwas erledigt, verwirft oder neu findet, trägt es hier ein ([Verlauf](#verlauf)). Die Messungen und Entwürfe der Runden L1 und L2 stehen in
[ENGINE_LEISTUNG.md](ENGINE_LEISTUNG.md); hier steht, was daraus noch offen ist.

- [Worum es geht](#worum-es-geht)
- [Regeln](#regeln)
- [Wo wir stehen](#wo-wir-stehen)
- [Ziele](#ziele)
- [Die Stücke](#die-stücke)
- [Reihenfolge](#reihenfolge)
- [Was aus L1 und L2 wurde](#was-aus-l1-und-l2-wurde)
- [Offene Fragen an den Nutzer](#offene-fragen-an-den-nutzer)
- [Wie gemessen wird](#wie-gemessen-wird)
- [Verlauf](#verlauf)

## Worum es geht

Der Nutzer (24.12.2026): Das Militärspiel braucht für seinen eher einfachen Stil zu viel Grafikspeicher (5 bis 6 GB) und läuft je nach Stand sehr
unterschiedlich flüssig. Ein großes Open-World-Spiel zeigt auf demselben Rechner eine ganze, viel dichter gebaute Stadt mit 80 Bildern in der Sekunde. Wird
Gerbersheim viermal so detailliert, soll das nicht viermal so viel Speicher kosten.

Die Antwort in einem Satz: Unsere Kosten hängen heute daran, **was es in der Welt gibt**; sie sollen daran hängen, **was man gerade sieht**.

## Regeln

1. **Nichts wird sichtbar schlechter** (Entscheidung vom 18.12.2026, am 24.12.2026 bekräftigt). Was das Bild überhaupt ändert, zeigt der Nutzer erst frei, nach
   Vergleichsbildern.
2. Abgelehnt sind und bleiben: Schattenstufen nur im Takt zeichnen (Z2), gröbere Heide aus der Nähe (Z4), Wracks erst bei Bedarf laden, kleiner zeichnen und
   hochrechnen.
3. Das Spiel rechnet weiter überall gleich: Prüfsummen auf Windows und Linux gleich, auch wenn mehrere Kerne rechnen. Ändert ein Stück eine Summe, steht hier,
   warum.
4. `lib/` nur Zusätze; ein Bruch erst nach Rückfrage.
5. Jedes Stück wird vorher und nachher gleich gemessen, abwechselnd alt und neu. Ist der Rechner belegt, steht das dabei.

## Wo wir stehen

RTX 2070 SUPER (8 GB), Ryzen 9 5900X (12 Kerne), Bildschirm mit 165 Hz. Fast alle Zahlen sind neben anderer Arbeit auf demselben Rechner gemessen.

| | gemessen |
| --- | --- |
| Grafikspeicher des Militärspiels mit Landstrich, geladen | **4,79 GB** (24.12. abends, mit B1 und B8), davor 6,65 GB (derselbe Stand ohne beide) |
| … ohne Landstrich | **3,46 GB**, davor 5,30 GB; im Gefecht 3,56 statt 5,40 GB |
| … privater Speicher des Prozesses mit Landstrich | 8,0 GB, davor 9,8 GB |
| … davon Texturen | 1,75 GB mit Landstrich (heile Fahrzeuge 0,67, Wracks 0,28, Pflanzen 0,23, Bauten 0,18, leerer Platz 0,23); davor 2,72 GB |
| … davon Netze | 1,39 GB in 1,77 GB Platz (Wracks 0,83, heile Fahrzeuge 0,33, Waffen und Figuren 0,14); davor 2,24 in 2,67 GB |
| … Boden des ganzen Landes, 100 × 60 km | rund 0,13 GB, gleich wie groß das Land ist |
| Gerbersheim auf der Grafikkarte | rund 2,0 GB: 0,97 Texturen, 0,45 bis 0,57 Netze, 0,45 Ziele und Schatten |
| Ein Spielschritt (60 je Sekunde, also höchstens 16,7 ms), Übungsplatz, 129 Fahrzeuge | in Ruhe 1,8 ms, im Leopard 2,0, **im Gefecht 15,9** (bei voller Last des Rechners 2,5 / 4,0 / 19,5) |
| … Anteil der Fahrzeuge im Gefecht | 82 bis 83 %, nacheinander auf einem Kern |
| Fenster, Dorf im Landstrich, 1920 × 1080 | **77 bis 82 Bilder/s** (25.12., im Stehen 69), davor 36 bis 55; CPU 4,6 bis 7,8 ms je Bild, davor 10 bis 19; Grafikkarte 6,4 bis 8,4 ms |
| Fenster, Übungsplatz, 1920 × 1080 | **82 Bilder/s** (25.12., im Dauerfeuer 70 bis 78), davor 55 bis 63; CPU 2,8 bis 4,2 ms, davor 8,6 bis 10,1; Grafikkarte 7,5 bis 8,9 ms |
| Tiefflug über dem Landstrich, 230 m/s | 11,7 bis 16,4 ms im Median, 24 bis 40 ms (99 %), einzelne Bilder 57 bis 155 ms |
| Grafikkarte voll, weil nebenher etwas anderes zeichnet | 6 bis 11 Bilder/s |

**Woran es jetzt hängt.** Der Bildschirm zeigt gleichmäßig nur 165, 82, 55, 41 oder 33 Bilder/s (jede, jede 2., 3., 4., 5. Auffrischung). Für 82 dürfen Prozessor und
Grafikkarte je rund 11 ms brauchen; bis zum 25.12. lag der Prozessor darüber, jetzt liegt er an beiden Orten weit darunter. Für die nächste Stufe, 165, müssten beide unter 6 ms
kommen: Am Übungsplatz fehlt das nur noch der Grafikkarte (8,5 ms), im Dorf beiden.

**Warum die Texturen so groß sind.** Alle Flächen kommen aus 43 gerechneten Mustern (Lack, Panzerstahl, Gummi, Leinen, …). Gebacken wird aber jede Verbindung aus Muster,
Farbe, Abnutzung und Zufallszahl als eigene Textur: allein „Lack“ in 390 Farben. 1,16 der 2,1 GB sind Relief und Rauheit, die von der Farbe gar nicht
abhängen. Die Skripte, aus denen alles entsteht, sind zusammen 18 MB.

## Ziele

| | heute | Ziel |
| --- | --- | --- |
| Texturen der Fahrzeuge und Dinge | 1,8 bis 2,1 GB | höchstens 0,5 GB |
| Militärspiel mit Landstrich auf der Grafikkarte | 5,4 GB, Spitze 6,1 | höchstens 3,5 GB, Spitze 4,5 |
| ein Spielschritt im Gefecht | 15,9 ms (unter Last), seit C2 und C3 3,7, seit C8 und C9 **2,5 ms**, 99 % unter 6,4 | höchstens 5 ms, 99 % unter 8 ms: **erreicht** |
| Übungsplatz und Dorf im Fenster, 165 Hz | 82 / 77 bis 82 (davor 55 bis 67 / 33 bis 41) | 82 Bilder/s: **erreicht**; noch nicht gemessen: Gefecht und schwächere Rechner |
| Tiefflug | 99 % unter 24 bis 40 ms, Hänger bis 155 | 99 % unter 16 ms, keiner über 33 |
| Gerbersheim mit vierfachem Detail | 2,0 GB mit einfachem; wüchsen Texturen und Netze mit, wären es über 6 GB | höchstens 4 GB, 60 Bilder/s |

Die Ziele sind Schätzungen aus den Messungen oben. Zeigt ein Stück, dass eines nicht erreichbar ist, wird es hier geändert, mit dem Grund.

## Die Stücke

Stand: **offen**, **läuft**, **fertig**, **wartet** (auf eine Antwort des Nutzers oder auf ein anderes Stück).

### A. Was es schon gibt, in alle Stände

| | Was | Bringt | Stand |
| --- | --- | --- | --- |
| A1 | Die Bildtaktung (`takt.rs`, da5098d4f und a49ad6543): Ein paar langsame Bilder drückten die Bildrate, sie kam kaum zurück. In `claude/mil3`, nicht in main, `claude/ls2`, der Spectator Cam und dem Gelände | im Fenster 30 → 52 Bilder/s im Mittel | läuft |
| A2 | `Renderer::trim` wartet nach jedem Array (888dc3c96): die Spitze beim Laden | 7,6 → 5,4 GB | läuft |
| A3 | Schärfe in Bewegung (641ce18d5) | Nachbilder um ein Drittel bis die Hälfte kleiner, 0,03 bis 0,09 ms | läuft |
| A4 | Das Gelände von Gerbersheim (`claude/g2-gelaende`) mit main zusammenführen, volle Testreihe | nichts für die Leistung, muss aber vor H fertig sein | offen |

### B. Grafikspeicher: teilen statt kopieren

| | Was | Bringt (geschätzt) | Stand |
| --- | --- | --- | --- |
| B1 | **Relief und Rauheit teilen.** `modeltool` rechnet sie aus Muster, wenigen Stufen der Abnutzung und wenigen Zufallszahlen; das Maß der Kachel kommt über die Stärke der Normalen. Gleicher Inhalt ist dann eine Datei, das Spiel lädt sie einmal (das kann es schon). Aus rund 1 800 Festlegungen würden 200 bis 400. Gebaut als Schalter (`modeltool --gemeinsam`, `munster.py --gemeinsam`), ohne ihn bleibt jedes Byte; vier Fahrzeuge mit Wracks gebacken: 110,9 → 86,4 MB | **gemessen: Texturen der Fahrzeuge und Wracks 1 806 → 946 MB, die ganze Karte 5 300 → 4 329 MB** | gebacken nach `build/game2-munster-gem1` (alle 387 Fahrzeugmodelle); kommt mit der nächsten Welt ins Spiel |
| B2 | **Farbe erst beim Zeichnen.** Die Farbtextur wird ein Muster ohne Farbe; Grundfarbe, zweite Farbe (Rost, Staub, blanke Stelle) und Anteil stehen im Werkstoff, der Shader mischt. Ein Zusatz in `render3d`, auf allen Wegen (Vulkan, Metal, WebGPU, Basis). Untersucht: Alle zwölf geteilten Muster lassen sich so nachbilden, meist auf 1 bis 2 von 255 genau; `plaster`, `oak`, `leather` brauchen ein Glied für das Grau. Auch die Abnutzung passt in den Werkstoff, außer bei `burnt`, `plaster`, `oak` | gerechnet 968 → 405 MB, mit der Abnutzung weiter im Bild 547 | wartet auf B1 |
| B3 | **Tarnmuster als Masken**: die Form der Flecken einmal, die drei bis vier Farben im Werkstoff | klein, aber jede neue Tarnung kostet dann nichts | wartet auf B2 |
| B4 | **Dasselbe für die Stadt**: die nahen Texturen und die Dinge von Gerbersheim (868 Dateien, 1,28 GB) | nicht untersucht | wartet auf B2 |
| B5 | **Texturen in der Größe, die man sieht** (R2, gebaut, aus: `--mip-strom`). 143 von 270 Standbildern wichen um 1 bis 8 Stufen ab; vermutlich Dinge, die nicht an ihrem Fahrzeug hängen, oder Flächen mit sehr dichten UV. Ursache finden, dann einschalten. Nach B1 und B2 ist zu prüfen, ob es noch lohnt | vor B1: 1,0 bis 1,4 GB | offen |
| B6 | **Feinste Modellstufe nur in der Nähe** (R7): Die groben Stufen aller Fahrzeuge und Wracks bleiben immer da, die feinste kommt, ehe man sie sehen kann. Ein Wrack erscheint wie heute sofort | 0,4 bis 0,6 GB | offen |
| B7 | Gleiche Netze nur einmal (Laufrollen, Türme zweier Modelle) | 0,05 GB | offen |
| B8 | **Ecken in 16 statt 32 Byte** für alle Modelle von `fuhrpark.rs`. Fehler höchstens 31 µm, 0,06 Texel, 0,007°; keine Risse. Im Bild 0,04 % der Punkte um mehr als 2 von 255 anders, dazu Flächen, die schon vorher genau in einer Ebene lagen und streifig waren (F6). `--ecken32` zeichnet wie vorher. Einzelheiten in [RENDER3D.md](RENDER3D.md) und [ENGINE_LEISTUNG.md](ENGINE_LEISTUNG.md) | **gemessen: 867 MB weniger auf der Karte**, 959 MB weniger beim Laden; Zeichnen und Laden nicht messbar anders | **fertig** |
| B9 | **Ein Ladesystem mit Budget** (R5, R4): eine Liste nach Wichtigkeit für Zellen, Modelle, Texturen und Netze; feste Plätze; bei Knappheit eine Stufe gröber statt Ruckeln. Liest das Budget der Karte (R3, gibt es) und macht Platz, wenn ein anderes Programm zeichnet | kein Einbruch mehr auf 6 bis 11 Bilder/s, schwache Karten | wartet auf B1, B6 |
| B10 | Texturen der Stadt nach Entfernung (R6) | 0,3 bis 0,5 GB in Gerbersheim | wartet auf B4 |
| B11 | Fahrzeuge, die eine Welt gar nicht aufstellt, nicht laden; erst wenn sie jemand ruft | hängt von der Welt ab, erst zählen | offen |
| B12 | **Die Netze der Wracks** sind der größte einzelne Posten auf der Karte: 1 354 MB, zweieinhalbmal so viel wie alle heilen Fahrzeuge (536 MB), dazu 278 MB Texturen. Untersucht am 24.12.: Beim Start kommt für jede Art jedes der beiden Wracks ganz auf die Karte, als eigenes volles Netz, durch das Zerschneiden feiner als das heile Fahrzeug (Kampfpanzer auf der Platte 2,6 gegen 1,0 MB). Erst beim Zerstören laden kommt nicht in Frage (Regel 2). Der Weg: alle Wracks bleiben da und erscheinen sofort, aber in halb so großen Ecken (B8, fertig: 832 MB), und die feinste Stufe liegt nur für die oben, die so nah an der Kamera stehen, dass man sie sähe (B6, für Wracks zuerst) | mit B8 522 MB geschafft; was B6 bringt, ist neu zu schätzen | offen, **B6 mit den Wracks zuerst** |
| B13 | Leerer Platz in Texturfeldern und Netzbecken: 263 und 256 MB, nach B1 noch 157 und 256 | bis 0,3 GB | offen |
| B14 | Backen mit geteilten Mustern so schnell wie ohne: die Bilder eines Modells rechnen nebeneinander, `munster.py --jobs N` backt mehrere Modelle zugleich | ein Panzer 80 → 20 s, alle 387 Modelle rund 80 min bei vollem Rechner | **fertig** |
| B15 | Zellen der Stadt in Ecken zu 16 Byte: brauchen gröbere Raster (61 bis 122 µm) und dasselbe Raster wie ihre Nachbarn am Rand | rund 0,15 GB in Gerbersheim | offen, mit B4 |

### C. Der Spielschritt, vor allem das Gefecht

| | Was | Bringt (geschätzt) | Stand |
| --- | --- | --- | --- |
| C1 | Finden, was an kämpfenden Fahrzeugen so teuer ist: die Strahlen der Räder (2 612 je Schritt, jeder ging durch die 21 420 Baumstämme der Welt: 12,5 ms), die Wegsuche der Besatzungen (40 ms je Weg, die Ruckler von 40 bis 60 ms), die Physik (3,1 ms). Zielen und Schießen sind billig | Grundlage | **fertig** |
| C2 | Behoben, Schritt für Schritt mit demselben Verlauf: Ein Fahrzeug sieht einmal nach, was um es steht (`physics::Nearby`), seine Strahlen fragen nur das; Wege mit einem Haufen; die Physik geht nur die beweglichen Körper durch; die Bäume des Landes nach dem Laden einmal ordentlich gebaut (`settle`); ob ein Rohr schießen darf, wird beim Abdrücken gefragt | Gefecht im Median 14,1 und 10,7 → 3,5 und 3,4 ms, 99 % 53 und 51 → 4,5 und 28 (zwei Paare, Rechner voll belegt) | **fertig** |
| C3 | Geparkte Fahrzeuge schlafen in der Physik (`Simulation::hold`): 193 wache Körper in Ruhe → 54 | zu Fuß 2,1 bis 4,3 → 1,2 bis 1,7 ms | **fertig** |
| C4 | Auf mehrere Kerne: Entwurf liegt vor: die Strahlen vorab auf Fäden, die Schleife bleibt der Reihe nach | nach C2 höchstens noch 0,8 ms | zurückgestellt, bis ein schwacher Rechner es braucht |
| C5 | Warum Körper wach sind, wenn alles steht: Das Halten weckte sie jeden Schritt | in C3 enthalten | **fertig** |
| C6 | Das Denken der Besatzungen verteilen | seit C2 0,03 statt 3,9 ms, lohnt nicht mehr | erledigt |
| C7 | Dasselbe Maß in Gerbersheim (450 Leute, 30 Fahrzeuge); im Landstrich gemessen: Gefecht 13,9 → 3,7 ms | Grundlage | offen für Gerbersheim |
| C8 | **Leere Fahrzeuge ruhen auch im Gefecht.** Sobald gekämpft wurde, galten alle 127 leeren als besetzt und federten weiter. Jetzt zählt, wer wirklich jemanden an den Hebeln hat (`Panzer::besetzt`). Neue Summen des Gefechts, zu sehen ist es nicht | im Gefecht sind 50 statt 166 von 180 Fahrzeugen wach, 47 davon mit Besatzung | **fertig** |
| C9 | **Abgestellte Luftfahrzeuge zitterten** um 0,5 bis 2,7 mm und kamen nie zur Ruhe. Zwei Ursachen: Die Reibung der Reifen bremste, als läge das ganze Gewicht neben dem Rad, und warf die Zelle zur anderen Seite (`wiegt`); und das Spornrad eines Hubschraubers fühlte weniger weit hinunter, als seine Feder drückt, verlor den Boden und hüpfte alle drei Takte. Neue Summen, mit C8. Es bleiben eine Feldhaubitze, ein Tieflader und zwei Boote | zu Fuß sind 4 statt 30 von 180 Fahrzeugen wach | **fertig** (`--test militaer`, Teil `ruhe`) |
| C10 | Boote am Fluss fragen das Wasser Stück für Stück ab (Boden und Wasser zusammen 0,3 ms) | 0,2 ms | offen, ohne Eile |

### D. Ein Bild vorbereiten (CPU)

| | Was | Bringt (geschätzt) | Stand |
| --- | --- | --- | --- |
| D1 | **Messen, woraus die 8 bis 13 ms im Fenster bestehen** (`stoppuhr.rs`, `--mitschnitt` schreibt `teile.txt`). Es waren vor allem die Fahrzeuge: Alle 180 wurden in jedem Bild Teil für Teil neu gesetzt (4,0 bis 4,6 ms), auch wenn sie standen. Jetzt nur, was anders steht als beim letzten Mal (`Eins::setzen`, `Stand::steht_wie`); `--immer-setzen` macht es wie vorher, zum Vergleich | Fahrzeuge 4,3 → 0,2 ms, in den ersten Sekunden nach dem Start (die Antennen schwingen noch) 1,3; Bilder/s siehe oben | **fertig** |
| D6 | **Pflanzen suchen** war danach der größte Teil von `render3d` (1,2 ms): Das Schilf wurde bis 420 m rundum gesucht, obwohl es nur an der Wasserlinie wächst. Jetzt fällt Land über und unter dem Höhenband einer Art weg, ehe es geteilt wird, und Quadrate neben dem Blick, ehe ihre Höhen nachgeschlagen werden. Dieselben Pflanzen (`render3dtest --test plants` vergleicht jede mit einer zweiten Rechnung) | Übungsplatz 0,8 → 0,5 ms; im Dorf bleiben 1,3 ms (Felder) | **fertig**, das Dorf offen |
| D2 | Bewegte Teile sammeln und in einem Stück hochladen (im Gefecht 1,3 statt 0,4 ms) | 1 ms im Gefecht | wartet auf D1 |
| D3 | Zeichenbefehle nur für Netze, von denen etwas zu sehen ist (heute hat jedes Netz seinen Befehl, auch ohne Instanz) | 0,5 ms der Grafikkarte überall | offen |
| D4 | Spielschritt und Vorbereitung nebeneinander statt nacheinander: das Bild aus dem letzten fertigen Stand, der nächste Schritt läuft schon | bis zur Hälfte der CPU-Zeit je Bild; prüfen, dass die Maus nicht träger wird | wartet auf C2, D1 |
| D5 | Haut der Figuren in `f32` oder auf Fäden (0,3 bis 0,6 ms) (Rest von Z8) | 0,3 ms | offen |

### E. Laden und Hänger

| | Was | Bringt (geschätzt) | Stand |
| --- | --- | --- | --- |
| E1 | **Der eine große Hänger im Flug**: Die ganze Objektliste geht neu hoch (62 bis 148 ms im Teil `hoch`, `Scene::upload_all`). Der Landstrich reserviert seit 1829e82df Platz und lädt mit mehreren Fäden (bdd5e1042); nachmessen, ob es reicht | keiner über 33 ms | offen |
| E2 | Allgemein in `render3d`: Wächst die Liste, kopiert die Grafikkarte die alte, statt dass alles neu hochgeht; viele Änderungen in Stücken über mehrere Bilder | dieselbe Ursache überall weg | wartet auf E1 |
| E3 | Kacheln der Bodenkarte (4 bis 12 ms) und Bewuchs (3 bis 7 ms) im Flug: fester Anteil je Bild | 99 % unter 16 ms | offen |
| E4 | Erstes Bild mit Grundstufen (R8), das Feine danach | Munster in rund 3 statt 5 bis 22 s | wartet auf B6 |
| E5 | Fester Ring zum Hochladen (Rest von R3), auch für Metal | kleinere Spitze beim Laden | offen |

### F. Die Grafikkarte

| | Was | Bringt (geschätzt) | Stand |
| --- | --- | --- | --- |
| F1 | **Schatten mit Gedächtnis** (Z5): Was steht, wird in der Schattenkarte einmal gezeichnet, was sich bewegt, jedes Bild. Nicht bitgenau: Ränder um 1 bis 2 von 255 anders. Der Nutzer hat am 24.12.2026 zugestimmt; in Bewegung prüfen, flimmert etwas, kommt es nicht hinein | 0,5 bis 0,8 ms in der Stadt | **als Nächstes** (B8 ist fertig) |
| F2 | **Kleine Stücke, die die Grafikkarte selbst aussortiert** (Z6, Cluster): Backen in `modeltool`, Aussortieren in `render3d`, alle Wege. Voraussetzung für viel dichtere Modelle: Die Kosten folgen dem Bild | heute wenig, für H entscheidend | offen, eigene Welle |
| F3 | Die ferne Schattenstufe zeichnet 1,25 bis 1,7 Millionen Dreiecke: gröbere Netze, wo man es nicht sehen kann | messen | offen |
| F4 | Belichtung, Bloom und letzten Durchgang zusammenlegen (Rest von Z7) | 0,1 bis 0,2 ms | offen |
| F5 | Andere Karten messen: UHD 615, Iris Xe, Meteor Lake, M2, Telefone, Browser | Grundlage für die Klassen | offen |
| F6 | **Flächen, die in einem Modell genau in einer Ebene liegen**, flimmern streifig (Ring auf dem Dach des Boxers, Kistendeckel am m1150_abv und jltv). Ein alter Fehler der Modelle, bei B8 gefunden: 112 von 128 heilen Modellen haben mehr als 50 cm² davon, viele innen und nie zu sehen. Beim Backen erkennen und die kleinere Fläche einen halben Millimeter heben, dann neu backen | schöneres Bild | offen |

### G. Pflanzen und Weite

| | Was | Bringt (geschätzt) | Stand |
| --- | --- | --- | --- |
| G1 | **Der Kreis der echten Pflanzen weiter.** Feldfrüchte stehen bis 135 m, die Heide bis 320 m. Das liegt an der Rechenzeit der Grafikkarte (Heide 2,7 ms und 0,75 Schatten), nicht am Speicher: Pflanzen setzt die Grafikkarte schon selbst nach einer Regel. Dazwischen eine Stufe aus Büscheln als Bilder, die in die Bodenkarte übergeht | ein doppelt so weiter Kreis für rund 0,5 ms | wartet auf die Natur-Runde des Landstrichs |
| G2 | Pflanzen hinter Hügeln und Häusern früher aussortieren | messen | offen |
| G3 | Fahrzeuge und Figuren dürfen in der Ferne nicht verschwinden, nur einfacher werden | Bedingung für alles hier | gilt immer |

### H. Gerbersheim mit vierfachem Detail

| | Was | Stand |
| --- | --- | --- |
| H1 | **Baukasten statt Einzelstücke**: Fenster, Gauben, Rinnen, Simse, Dachkram und Hinterhöfe aus gemeinsamen Teilen, die sich wiederholen und nur in Farbe, Maß und Abnutzung unterscheiden. Zählen, wie viel der Stadt heute schon so ist | wartet auf B4 |
| H2 | Ein Straßenzug mit vierfachen Dreiecken als Probe: Speicher, Zeit, Bilder. L1 hat das für die nahen Stücke schon einmal gemessen (ENGINE_LEISTUNG.md, „Stresstest“): zuerst brechen die Schatten ein | wartet auf F2, B6 |
| H3 | Details aus Relief statt Dreiecken, wo man es nicht unterscheiden kann (Fugen, Ziegel, Putz) | offen |
| H4 | Entscheiden, ob und wo die Stadt dichter wird | wartet auf H2, dann Nutzer |

### I. Auf der Platte

| | Was | Bringt | Stand |
| --- | --- | --- | --- |
| I1 | **Texturen beim ersten Start aus dem Rezept rechnen** statt mitliefern: 18 MB Skripte statt mehrerer hundert MB, einmal rechnen, dann aus dem Zwischenspeicher. Spart Download, keinen Grafikspeicher. Nach B1 und B2 sind es nur noch wenige hundert Bilder | kleiner Download | wartet auf B2 |
| I2 | Ein Paket je Welt (P6) | schnelleres kaltes Laden, Browser | offen |
| I3 | ASTC für Telefone und Mac (P7) | dort ein Viertel des Speichers für Texturen | offen |
| I4 | Texturgröße nach Dichte im Backen (P8) | kleiner | nach B2 prüfen |
| I5 | glTF-Austausch mit gepackten Netzen (P9) | andere Programme | offen, ohne Eile |

### J. Messen

| | Was | Stand |
| --- | --- | --- |
| J1 | **Eine Bestandsliste der Grafikkarte**: je Art (Texturen, Netze, Wracks, Landstrich, Ziele, Pflanzen) die MB, in `game2 --speicher`, auch mit `--landstrich` | **fertig** |
| J2 | **Zeit des Spielschritts nach Teilen**: `game2 --schritt [--nur fuss,leopard,gefecht] [--landstrich]`; `--summe` (eine Summe je Sekunde Gefecht, zum Vergleich zweier Programme), `--rast` (was nicht zur Ruhe kommt) | **fertig** |
| J3 | Dieselben fünf Orte für jede Messung: Hof, Heide, Gefecht nach 40 s, Dorf im Landstrich, Tiefflug; dazu der Markt von Gerbersheim | offen |
| J4 | Grenzen in der Testreihe: Speicher je Welt und Spielschritt im Gefecht dürfen nicht unbemerkt wachsen | wartet auf J1, J2 |
| J5 | Einmal auf ruhigem Rechner messen (nichts anderes läuft) | wartet auf eine ruhige Stunde |

## Reihenfolge

1. **Jetzt**: A1 bis A3 an die anderen Stände geben. Zwei Stücke nebeneinander, die sich keine Datei teilen: **B1** (mit J1) erst an drei Fahrzeugen mit
   Vergleichsbildern, und **C1** (mit J2).
2. **Der Nutzer sieht die Bilder von B1.** Passt es: alle Fahrzeuge, dann B2, B3. Daneben C2, C3, dann C4.
3. D1 und E1 messen, dann D2 bis D4, E2, E3. B6 und E4.
4. B9 (Ladesystem mit Budget), B4 und B10 für die Stadt.
5. F2 als eigene Welle, dann H. F1, B8, sobald die Fragen beantwortet sind.
6. G nach der Natur-Runde des Landstrichs; I, wenn eine Veröffentlichung ansteht.

Grundlage ist `claude/mil3` (der gemeinsame Militärstand mit main), Zweig `claude/l3-leistung`. Der Landstrich und das Gelände bekommen die Stücke, wenn die Stände
zusammengehen. Gepusht wird nur auf das Ja des Nutzers und nach einem vollen Testlauf.

## Was aus L1 und L2 wurde

Damit nichts untergeht: jedes Stück der alten Listen und wo es jetzt steht.

| Alt | Was | Heute |
| --- | --- | --- |
| P1 bis P5 | jedes Bild einmal, Netzformat v3, Lader, Zstandard, schnelleres Entpacken | fertig in L2 (Munster 4,26 → 0,52 GB auf der Platte) |
| P6, P7, P8, P9 | Paket je Welt, ASTC, Größe nach Dichte, glTF | I2, I3, I4, I5 |
| R1 | Munster schlank | fertig; Wracks bleiben geladen (Entscheidung) |
| R2 | Mip-Strom | gebaut, aus: B5 |
| R3 | Budget der Karte, Ring | Budget fertig, Ring: E5 |
| R4 | Texturen behalten ihre Nummer, feste Plätze | erster Teil fertig, zweiter: B9 |
| R5, R6, R7, R8 | Ladesystem, Stadt nach Entfernung, Stufen von fern nach nah, erstes Bild | B9, B10, B6, E4 |
| R9 | der wachsende Speicher der Stadt | fertig |
| Z1, Z3 | Messwerkzeug, Baum-Stellvertreter | fertig |
| Z2, Z4 | Schatten im Takt, gröbere Heide | abgelehnt |
| Z5, Z6 | Schatten mit Gedächtnis, Cluster | F1, F2 |
| Z7 | feste Durchgänge | Rauch fertig, Rest F4; kleiner zeichnen abgelehnt |
| Z8 | Vorbereitung auf der CPU | teils fertig, Rest D2, D5 |
| nach der Modellliste | Stufen ohne eigene Ecken fertig; Ecken in 16 Byte, gleiche Netze, Befehle ohne Instanz, Hochladen im Gefecht | B8, B7, D3, D2 |

## Offene Fragen an den Nutzer

Keine offen. Am 24.12.2026 beantwortet: **F1** ja (Schatten des Stehenden aus einem gespeicherten Bild, Ränder um 1 bis 2 von 255 anders), **B8** ja (Ecken in 16 Byte,
Kanten und Schattierung um einzelne Stufen anders), **B1** ja (alle Fahrzeuge mit geteilten Mustern backen).

## Wie gemessen wird

- Speicher: `game2 --speicher --uebungsplatz` (mit `--landstrich SAMEN`), die Zeile nach dem Laden und nach jedem Ort.
- Zeichnen: `game2 --munster-bilder DIR --nur zeichnen`; die Stadt: `game2 --bench --bench-teil stadt --bench-detail`.
- Bilder alt gegen neu: `game2 --munster-bilder DIR` (alle), `--ansichten` für die Stadt.
- Spielschritt: `game2 --schritt`, alt und neu abwechselnd; Rechner und Auslastung dazuschreiben. Dasselbe Spiel: `game2 --schritt --summe`, Zeile für Zeile gleich.
- Eine Sache zurzeit auf der Grafikkarte: Zwei Spiele zugleich passen nicht in 8 GB. Vorher nachsehen, ob jemand spielt oder zeichnet.

## Verlauf

- **24.12.2026** Plan geschrieben. Gemessen: der Spielschritt nach Teilen (Übungsplatz r4, Release, unter Last), die Texturen der Welt r5 nach Muster und Farbe. Die Uhren
  dafür waren ein Versuch und sind nicht im Programm (J2 macht sie richtig).
- **24.12.2026** C1, C2, C3, C5 und J2 fertig (Zweig `claude/l3-gefecht`). Dieselben Summen wie vorher: Gefecht 90 s, Zuschauer 60 s, der ganze Platz 325 s, Windows und Linux;
  die Summen der Stadt und der Physik unverändert. Neu gefunden: C8, C9, C10. C4 und C6 lohnen danach kaum noch.
- **24.12.2026** B1 als Schalter und J1 fertig (Zweig `claude/l3-muster`). Die Welt r5 ist unverändert, solange niemand mit `--gemeinsam` backt. Bilder alt gegen neu: heile Fahrzeuge gleich bis auf
  die Lage feiner Staubflecken; ausgebrannte tragen Lackreste an anderen Stellen, am Kampfpanzer etwas mehr, und an einer Stelle des Turms stößt dadurch heller Lack hart auf Rost (die Naht zweier
  Teile gibt es heute auch, dort liegt auf beiden Seiten Rost). Neu gefunden: B12, B13, B14.
- **24.12.2026** Beides zusammen auf `claude/l3-leistung`. Geprüft: Stadt, Wege, Jets, Abwurf, Radar und Brücken grün (Gefechtszweig, Windows), die Summen der Stadt auf Linux und Windows gleich;
  im gemeinsamen Stand die Muster- und Datenprüfungen grün, das Gefecht 20 s lang gleich. Es fehlen die volle Testreihe, Web, Android und Apple.
- **24.12.2026** B1 für alle 387 Fahrzeugmodelle gebacken (`build/game2-munster-gem1`) und gemessen: Karte 5 300 → 4 329 MB. Bilder alt gegen neu von allen 129 Fahrzeugen: heil und beschädigt
  gleich, ausgebrannt sitzt der alte Lack an anderen Stellen. Die harte Kante am Turm ist behoben (`modeltool/src/naht.rs`): Das Muster angebrannter Teile liegt dort, wo man seine Ränder am wenigsten
  sieht. Nachgerechnet über alle Wracks mit einem zweiten Programm: sichtbare Kanten 1 691 → 634 m, kein Wrack schlechter als vorher. B14 fertig, B12 untersucht.
- **24.12.2026** B8 fertig (Zweig `claude/l3-ecken`) und übernommen: Karte 5 314 → 4 447 MB in der Welt r5. Geprüft auf der RTX (Voll und Basis), im Browser, auf dem M2 und mit lavapipe. Neu gefunden:
  B15, F6. Nicht geprüft: ein echtes Fenster, fahrende Fahrzeuge, Intel und AMD.
- **24.12.2026** Mit `claude/mil3` 230d60eb2 (fertiger Landstrich, Waffen) zusammengeführt. Neue Welt `build/game2-munster-gem3`: `ls3` mit den Fahrzeugen aus `gem1`, die 18 Autos des Landstrichs mit
  `--gemeinsam` gebacken. Geprüft: `daten`, `heer`, `land`, `platz`, render3dtest `--test all`; neun Bilder vom Landstrich gegen das Programm davor, acht Byte für Byte gleich, im neunten einzelne
  Punkte um höchstens 3 Stufen. Zum Ausprobieren in `build/spielen-leistung`.
- **25.12.2026** Mit `claude/mil3` 3ec345bdf und der Geländewelle in einem Stand. Der Nutzer hat gespielt und vier Fehler gemeldet. Drei davon kamen mit der zweiten Runde des Landstrichs, nicht aus
  diesem Plan, sind aber hier behoben: **helle Striche über Hallen und Bäumen** (die Wolken im Bild trugen am Rand etwas Farbe, aber keine Entfernung, und lagen damit vor allem; `air_trace.wgsl`,
  Prüfung in `render3dtest --test air`), **Platten um Fahrzeuge in der Heide** und **die Heide wechselt alle paar Meter ihre Größe** (aus 45 m Höhe wurde ein Polster drei Meter breit;
  `plants.wgsl`, `heide.rs`). Der vierte: **grobe Schrift** an 80 Fahrzeugteilen und den Schildern am Fluss, jetzt so fein wie in Gerbersheim. Neue Welt `build/game2-munster-gem4`.
- **25.12.2026** **Besatzungen in Uniform** (`mannschaft.rs`): Wer in Fahrzeugen, Kanzeln und an den Geschützen sitzt, ist jetzt das gebackene Soldatenmodell seiner Seite statt der oliv gefärbten
  Stadtfigur. Seine rund 100 Teile werden beim Laden zu einem Netz je Material verbunden (etwa 17 Aufrufe), die Bilder teilen sich alle, gezeichnet werden die acht nächsten.
- **25.12.2026** Fahrt durch Heide und Wiese mit der dichteren Heide (volle Dichte bis 32 m): im Median 6,3 ms je Bild auf der Karte, bei wenigen Fahrzeugen in der Welt. Mit der alten Dichte
  (15 m) noch nicht verglichen.
- **25.12.2026** D1 angefangen: Stoppuhr je Teil eines Bildes (`stoppuhr.rs`, `--mitschnitt` schreibt `teile.txt`). Noch nicht gemessen. Beobachtet: Ein Lauf mit Landstrich braucht rund
  11 GB von dem, was Windows insgesamt vergibt; neben Minecraft und zwei Bauläufen bleiben unter 2 GB.
- **25.12.2026** **C8, C9, D1 und D6 fertig, das Ziel von 82 Bildern/s ist am Übungsplatz und im Dorf erreicht** (Fenster 1920 × 1080, alt und neu direkt nacheinander, Rechner fast frei). Bilder mit und ohne das
  Auslassen stehender Fahrzeuge: 16 von 19 Byte für Byte gleich, drei mit Heide im Wind an höchstens 17 Punkten um 1 bis 2 Stufen anders, so viel wie zwei gleiche Läufe hintereinander. Dabei gefunden: Ein ruhendes
  Wrack unter Wasser brannte weiter (behoben), Antennen schwangen im Kleinen ewig nach (behoben). Die Summen der Funde von Aufklärung und Luftlage sind neu, weil die Fahrzeuge um Bruchteile eines
  Millimeters anders stehen. Der Spielschritt (`--schritt`, alt und neu nacheinander, fast freier Rechner): zu Fuß 1,48 → 1,03 ms, im Leopard 1,57 → 0,97, im Gefecht 3,69 → 2,54 (99 % unter 6,4). Neue Summen
  (`--schritt --summe`, Windows): Gefecht 90 s `4f5d4d003fe1db3d`, Zuschauer 60 s `7acbb4d6a523f50b`, der ganze Platz 325 s `a253b72c90be4b90`; Linux noch nicht verglichen.
