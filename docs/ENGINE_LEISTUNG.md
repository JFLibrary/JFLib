# Leistung der Engine: Forschungswelle L1 (18.12.2026)

Die Frage des Nutzers: Wie Welten, Texturen und Objekte geladen werden, muss von Grund auf so entwickelt werden, dass es auch für komplexe
Spiele trägt; der Übungsplatz Munster (3 GB und mehr für eine Welt und einige Fahrzeuge im Spielzeug-Look) ist der Prüfstein. Diese Welle
forscht nur: Sie misst, probiert Entwürfe als Prototypen aus und schlägt die Umsetzungswelle vor. Drei Agenten, ein Abschnitt je Agent:

| Abschnitt | Frage |
| --- | --- |
| [Auf der Platte](#auf-der-platte) | was auf der Platte liegt und wie es gelesen wird: Formate, Kompression, Teilen |
| [Im Speicher](#im-speicher) | was wann im Speicher und auf der Grafikkarte ist: Nachladen, Budgets |
| [Im Bild](#im-bild) | was GPU und CPU je Bild ausgeben: Verdecken, Zeichnen von der GPU aus, Durchgänge |

**Was davon noch offen ist und in welcher Reihenfolge es kommt, steht im [Leistungsplan](LEISTUNG_PLAN.md) (Runde L3, 24.12.2026).**

## Zusammenfassung und Vorschlag für die Umsetzung

**Was die drei gefunden haben.**

- **Auf der Platte.** Munster wiegt 4,26 GB, aber nur ein Viertel davon ist Inhalt: Zwei Drittel der Texturbytes sind Kopien (jedes Wrack trägt die
  Bilder seines Fahrzeugs), 2,0 GB liest das Spiel nie, die Fahrzeugnetze liegen als rohe `f32` mit einer vollen Kopie je Detailstufe da. Mit den hier
  gemessenen Formaten wöge Munster rund 0,4 GB und die Stadt rund 0,7 GB statt 2,0 GB, ohne langsamer zu laden (das Entpacken verteilt sich auf vier
  Kerne). Nebenbei gefunden und behoben: Boxer, Skyranger, Gepard, Dachs und Bradley luden ihre Tarnfarbe in einem Viertel der Größe.
- **Im Speicher.** Die „privaten Bytes" sind fast ganz die Grafikkarte: Windows legt für jeden Speicher der Karte einen gleich großen Bereich im Prozess an.
  Das Spiel selbst hält in der Stadt 0,25 GB, beim Gehen wachsen sie aber auf 0,8 GB und kommen nicht zurück (ein Fehler, Ursache offen). Munster hält
  2,8 GB auf der Karte, 1,5 GB davon zeichnet es nie (Wracks, Dinge der Stadt, doppelt reservierter Platz). Ohne sie und mit Texturen nur in der
  Auflösung, die man gerade sieht: 1,0 GB auf der Karte, 1,45 GB privat, im Bild kein Unterschied.
- **Im Bild.** Die Stadt beim Gehen 6,3 ms je Bild (die Häuser 40 %, die drei Schattenstufen 21 %, die festen Durchgänge über das ganze Bild 1,6 bis
  1,9 ms), die Heide am Boden 8,6 ms (Pflanzen 3,4 ms mit Schatten, Baum-Stellvertreter 0,85 ms). Die Schattenstufen im Takt 1, 2, 4 gezeichnet sparen
  0,25 bis 0,5 ms bei gleichem Bild. Bei zehnfachem Detail wären es etwa 11 bis 12 ms: zuerst brechen die Schatten ein.

**Vorschlag: Welle L2, Umsetzen (drei Agenten, je ein Bereich wie in L1).** Erst das, was viel bringt und wenig wagt:

| | a Platte | b Speicher | c Bild |
| --- | --- | --- | --- |
| Stücke | P1 jedes Bild einmal nach Inhalt, nur die Stufen, die das Spiel nimmt, keine PNG-Reste; P2 Netzformat v3 (v2 mit Detailstufen über den Ecken der vollen Stufe); P3 die Lader darauf, Munster neu gebacken; P4 Zstandard in KTX2; P5 schnellere Entpacker | R1 schlankes Munster (Wracks bei Bedarf); R9 der wachsende Speicher der Stadt; R3 Budget der Karte, fester Ring zum Hochladen; R2 Texturen der Modelle in der Auflösung, die man sieht; R4 Texturen über Griffe in festen Pools; R6 dasselbe für die Stadt | Z1 das Messwerkzeug bleibt; Z2 Schattenstufen im Takt; Z4 Pflanzen nah gröber, ihre Schatten nur in der ersten Stufe; Z3 Baum-Stellvertreter mit Vorab-Tiefe; Z7 feste Durchgänge nur, wo sie etwas tun; Z8 die Vorbereitung auf der CPU |
| geschätzt | 26 h | 20 h | 30 h |
| danach | Munster unter 0,4 GB, Stadt um 0,7 GB auf der Platte | beide Welten unter 1,5 GB privat | Stadt beim Gehen um 5 ms, Heide um 5,5 ms (geschätzt) |

**Danach, eigene Welle L3 mit eigenem Ja**: ein Ladesystem für Zellen, Modelle, Texturen und Netze mit einer Liste nach Wichtigkeit (R5, R7, R8), ein
Paket je Welt (P6), Cluster, die die Grafikkarte selbst aussortiert (Z6, die Grundlage für Spiel 3), ASTC als ein Format
für alle Ziele (P7), glTF-Austausch (P9), Stufengrößen nach Dichte (P8).

**Die Entscheidung des Nutzers (18.12.2026)**: nichts, was das Bild sichtbar verändert. Die Schattenstufen werden nicht im Takt gezeichnet (Z2), die Heide
wird aus der Nähe nicht gröber (Z4), Wracks werden nicht erst bei Bedarf geladen, und auf schwachen GPUs wird nicht kleiner gezeichnet und hochgerechnet (Teil
von Z7). Was bleibt, ändert das Bild nicht oder nur unmessbar; der Rest kommt in L3.

| | a Platte | b Speicher | c Bild |
| --- | --- | --- | --- |
| Stücke | P1 bis P5 wie oben (ohne Verlust; Netze auf Bruchteile eines Millimeters genau) | R1 schlankes Munster ohne die Dinge der Stadt, ohne doppelt reservierten Platz und leere Schichten; die Wracks bleiben geladen und teilen ihre Texturen mit dem Fahrzeug (P1); R9, R3, R2, R4, R6 (Texturen in der Auflösung, die man sieht, eine Stufe feiner als nötig und vorausgeladen) | Z1; Z3 Baum-Stellvertreter mit Vorab-Tiefe; Z7 feste Durchgänge nur, wo sie etwas tun (ohne kleineres Zeichnen); Z8 die Vorbereitung auf der CPU; Z5 Schatten mit Gedächtnis: Ruhendes einmal, Bewegtes in jedem Bild darüber, genau so wie heute |
| geschätzt | 26 h | 20 h | 35 h |
| danach | Munster unter 0,4 GB, Stadt um 0,7 GB auf der Platte | Stadt unter 1,5 GB privat, Munster um 1,6 GB (die Wracks bleiben) | Stadt beim Gehen um 5,3 ms; die Heide um 7,5 ms, über der Grenze von 6,7 ms, solange die Pflanzen bleiben, wie sie sind |

Ohne Rückfrage so entschieden: Texturen in einem gemeinsamen Ordner nach Inhalt; als Ziel der eigene Speicher höchstens 0,5 GB und die Karte nach Klasse
(Hoch 2,0 GB, Mittel 0,9 GB, Handy und Browser 0,45 GB); ASTC oder Basis Universal erst in L3.

**Stand nach L2 (21.12.2026, die drei Zweige zusammengeführt, Zweig `claude/l2`).** Die Einzelheiten stehen in den Abschnitten „Umsetzung L2“ der drei
Bereiche; hier, was erreicht ist und was nicht.

| | erreicht | nicht erreicht |
| --- | --- | --- |
| Platte | Munster 4,26 → 0,52 GB, die Stadt 1,99 → 0,65 GB; Zstandard und LZ4 entpacken doppelt so schnell; die Stadt lädt warm wieder in etwa 1,95 s (vor Teil 1: 1,77 bis 1,93 s, unter Last gemessen) | Munster unter 0,4 GB: die Netze sind genau gespeichert, nicht gerundet (gerundet etwa 0,46 GB, mit anderen Kanten und Trefferflächen) |
| Speicher | der wachsende Speicher der Stadt behoben (beim Gehen 768 → 285 MB im Median, 0,22 statt 0,72 GB in rt); die Stadt privat höchstens 2,5 statt 3,0 GB; Munster auf der Karte 2746 → 2275 MB; das Budget der Karte abfragbar, Hochladen in Schritten von 64 MB | 1,5 GB privat: die Karte allein hält in der Stadt etwa 2,0 GB (das Ziel „Karte nach Klasse“, Hoch 2,0 GB, ist knapp erreicht, der eigene Speicher unter 0,5 GB auch); Texturen der Fahrzeuge in der Auflösung, die man sieht (R2), bleiben aus (`--mip-strom`), weil 143 der 270 Standbilder um einige Stufen abwichen; R4 ohne feste Pools; R6 nicht begonnen |
| Bild | die Heide 0,73 ms schneller (Baum-Stellvertreter 0,85 → 0,35 ms, Rauch ohne Rauch im Bild 0,17 → 0,03 ms); die Vorbereitung legt je Figur nichts mehr an; Messwerkzeug: CPU-Zeit der Vorbereitung nach Teilen | die Stadt beim Gehen unverändert: sie hat keine Stellvertreter, ihr Kaminrauch ist immer im Bild, und Z5 (Schatten mit Gedächtnis) ist bei bewegter Kamera nicht bitgenau (die Stufen wandern mit dem Blick) – offen für L3 |

Geprüft auf dem zusammengeführten Stand: Munster, alle 270 Bilder, gegen das alte Programm 159 gleich, die übrigen in höchstens 262 Pixeln um höchstens 8
Stufen anders (zwei Läufe des alten Programms: 241 gleich, bis 19 Pixel, bis 17 Stufen; die Baum-Stellvertreter lassen bei genau gleicher Tiefe zweier
Flächen die andere durch); die Stadt, 32 Ansichten, 28 gleich, die übrigen vier in höchstens 48 Pixeln um höchstens 6 Stufen anders (zwei Läufe des alten Programms: 30 gleich, bis 1128 Pixel, bis 11 Stufen). `--ansichten` kannte zwei Belichtungen:
unter starker Last kam bei jedem Programm, auch dem alten, eine um etwa 9 Stufen dunklere heraus. Mit der Bildzeit hatte das nichts zu tun: Die Belichtung wurde
am ersten Bild gemessen und blieb dann, und wie viele Häuser darin schon standen, hing davon ab, wie schnell der Rechner lud. Seit dem 22.12.2026 ist sie eine
feste Zahl je Ort, Tageszeit und Wetter (docs/GAME2.md, „Fehlerrunde nach L2: Flimmern beim Umsehen“). Prüfsummen von game2 und modeltool unverändert.

## Auf der Platte

Agent „platte", Zweig `claude/l1-platte`. Gemessen auf dem Rechner des Nutzers (Ryzen 9 5900X, 32 GB, NVMe-SSD WD SN7100, RTX 2070 SUPER),
Release, unter der Last der beiden anderen Agenten und einer weiteren Sitzung (Bauten und Spiel liefen nebenher; die Zeiten streuen darum,
genommen ist je das beste oder der Median von drei Läufen). Die gebackenen Welten sind Kopien von `build/game2-munster` und `build/game2-stadt`
mit dem Stand von `97caa6049`.

**Kurz.** Munster wiegt 4,26 GB, aber nur ein Viertel davon ist Inhalt. Zwei Drittel der Texturbytes sind Kopien (jedes Wrack trägt die
Bilder seines Fahrzeugs, die Bäume und Bauten tragen dieselben Werkstoffe), das Spiel liest von den 3,08 GB Texturen 1,07 GB und lädt davon
0,59 GB auf die Grafikkarte. Die Fahrzeuge liegen als rohe `f32` mit vollen Kopien je Detailstufe da (0,90 GB). Mit drei Dingen, die alle
schon in der Bibliothek angelegt sind, wöge Munster **rund 0,4 GB** und die Stadt **rund 0,7 GB** statt 2,0 GB: jedes Bild nur einmal und nur
in den Stufen, die das Spiel nimmt; Netze quantisiert wie die Zellen der Stadt (Format v2), die Detailstufen als Dreiecke über den Ecken der
vollen Stufe; Zstandard über die BC7-Blöcke (KTX2-Schema 2: die BC7-Dateien werden 2,3- bis 2,8-mal kleiner). Für Handys und den Browser
trägt ein eigener Weg, der hier gemessen ist: ASTC 4 × 4 mit einer Partition als Grundlage aller Ziele (auf Handys, Macs und im Browser
mit ASTC so, wie es ist), auf dem Desktop in 3 ms je Textur ohne Verlust nach BC7 umgeschrieben (50 bis 52 dB gegen das Original, heute
55 bis 58; beides unsichtbar). Die Blöcke von Basis Universal (ETC1S) sind dafür sichtbar zu schlecht.

### Was heute auf der Platte liegt (gemessen)

`modeltool --platte zeit` liest und dekodiert eine Liste gebackener Dateien wie das Spiel; die Liste, die Inventur und das kalte Lesen
machen kleine Skripte (unten, „Werkzeuge").

**Munster** (`build/game2-munster`, 4 675 Dateien, 4,26 GB):

| Art | Dateien | GB | davon verschieden | was darin ist |
| --- | ---: | ---: | ---: | --- |
| KTX2-Texturen (BC7, 1024² und 512², alle Stufen, ohne Superkompression) | 4 194 | 3,08 | 1,10 (1 438 Dateien) | je Werkstoff Farbe, Normalen, Rauheit/Metall/Verdeckung (ORM) |
| `fertig.bin` (Fahrzeuge und Wracks: Gruppen, je Werkstoff ein Netz und zwei Detailstufen, alles `f32` und `u32`) | 84 | 0,90 | 0,90 | 11,6 Mio. Ecken voll, 10,6 Mio. in den Stufen |
| `model.glb` (Gelände, Bauten, Bäume mit ihren Netzen als glTF; bei Fahrzeugen nur die Werkstoffe) | 130 | 0,24 | 0,24 | **0,23 GB davon eingebettete PNG**, die Netze 8,6 MB |
| `fern.bin` (Fernbilder der Bäume) | 7 | 0,03 | | |
| `report.json`, `liste.txt` | 260 | 0,01 | | |

Nach Art der Modelle: die 28 Fahrzeuge 0,76 GB Texturen und 0,23 GB Netze; die 56 Wracks 1,29 GB Texturen, davon **0,81 GB Byte für Byte
die ihres Fahrzeugs**, und 0,67 GB Netze (ein Wrack hat im Mittel 156 000 Ecken, ein Fahrzeug 102 000); das Gelände (46 Modelle) 1,03 GB
Texturen, davon nur 0,23 GB verschieden. Die beiden Detailstufen eines Fahrzeugs haben zusammen 75 % der Dreiecke der vollen Stufe (die
Grenzen des Fehlers in `fuhrpark.rs` lassen die Vereinfachung früh aufhören) und sind volle Kopien mit eigenen Ecken: die Hälfte der Bytes
von `fertig.bin`.

**Was das Spiel davon liest**: Der Vorrat in `fuhrpark.rs` lädt einen Werkstoff nach seinem Namen nur einmal; die Texturen der Wracks, deren
Werkstoffe so heißen wie die des Fahrzeugs, liest es gar nicht. Es liest 1 610 Dateien, 2,23 GB, darunter 1,07 GB Texturen, und schneidet
von diesen die Stufen über der Größe ab, die ein Werkstoff braucht (1024 für Tarnung und Lack, 512 sonst, ORM die Hälfte, das Gelände 512):
**auf die Grafikkarte gehen 0,59 GB**. 2,0 GB auf der Platte liest das Spiel nie, 0,49 GB liest es und wirft sie weg, und mit den
`model.glb` des Geländes liest es 0,23 GB PNG, die in ihnen eingebettet sind und die es überspringt (die Bilder liegen als KTX2 daneben;
`munster.py` ersetzt sie nur bei den Fahrzeugen durch ein Bild von einem Texel). (Der A400M liegt
in der Kopie schon gebacken, steht im Stand `97caa6049` aber noch nicht in `modelle_munster.txt`: Das Spiel liest 81 der 84 `fertig.bin`.)

Nebenbei gefunden: `boxer_tarn` (Skyranger, Boxer), `leopard1_tarn` (Gepard, Dachs) und `bradley_tarn` liegen in 1024 da, das Spiel nimmt
sie aber in 256, weil die Regel „Tarnung eines Panzers" den Namen am Dateinamen der Art misst (`gtk_boxer`, nicht `boxer`). Der Boxer sieht
darum aus der Nähe unschärfer aus als der Leopard.

**Die Stadt** (`build/game2-stadt`, 2 031 Dateien, 1,99 GB):

| Art | Dateien | GB | davon verschieden |
| --- | ---: | ---: | ---: |
| KTX2-Texturen (BC7; nah, fern, Modelle) | 868 | 1,34 | 0,94 (585) |
| Zellen `nah` (Stücke von 32 m, Format v2) | 536 | 0,27 | |
| Zellen `fern` (Blöcke von 128 m) | 72 | 0,034 | |
| Zellen `koll` | 72 | 0,010 | |
| `model.glb` (Werkstatt, Figur, Auto, 18 Modelle des Verkehrs; Netze als glTF; darin 0,14 GB eingebettete PNG, die das Spiel überspringt, die Bilder liegen daneben als KTX2) | 21 | 0,18 | |
| PNG in `*/tex/` (Reste des Backens, das Spiel liest sie nicht) | 408 | 0,14 | 0,06 |

Zwischen Stadt und Munster sind nur 10 Dateien (4 MB) gleich.

**Lesen von der Platte** (am Datei-Cache vorbei, `FILE_FLAG_NO_BUFFERING`, in der Reihenfolge des Spiels; je zwei Läufe):

| | ein Thread | vier Threads |
| --- | ---: | ---: |
| Munster, was das Spiel liest (2,23 GB) | 1,9 bis 2,2 s (1,0 bis 1,2 GB/s) | 0,72 bis 0,76 s (3,0 GB/s) |
| davon 1 070 MB Texturen in 1 395 Dateien | 1,3 bis 1,6 s (0,7 GB/s) | |
| davon 884 MB `fertig.bin` in 81 Dateien | 0,37 s (2,4 GB/s) | |
| Stadt, alles (1,84 GB) | 1,5 bis 1,8 s | 0,60 s (3,1 GB/s) |

Auf dieser Platte ist das Lesen selbst nicht der Engpass. Was es kostet, sind die vielen kleinen Dateien (eine Textur von 0,7 MB liest sich
mit einem Drittel der Geschwindigkeit einer großen Datei) und alles, was langsamer ist als diese Platte: eine SATA-SSD (0,5 GB/s), eine
Festplatte (0,15 GB/s), der Speicher eines Handys, und vor allem der Browser, der jedes Byte erst über das Netz holen muss: 4 GB sind dort
kein Spiel, sondern ein Abend.

**Lesen und Dekodieren, warm** (`modeltool --platte zeit`, ein Thread, Median von drei Runden):

| Welt, Art | Dateien | MB | lesen | dekodieren |
| --- | ---: | ---: | ---: | ---: |
| Munster, `fertig.bin` | 81 | 884 | 261 ms | 226 ms |
| Munster, `model.glb` (die eingebetteten PNG mitgelesen, nicht dekodiert) | 127 | 240 | 96 ms | 118 ms |
| Munster, KTX2 (BC7: nur Kopf prüfen, Stufen kopieren) | 1 395 | 1 070 | 479 ms | 152 ms |
| Munster, was das Spiel liest, zusammen | 1 610 | 2 227 | 0,85 s | 0,50 s |
| Stadt, alle 680 Zellen (v2, mit den Bäumen der Kollision) | 680 | 318 | 207 ms | 5 715 ms |
| Stadt, KTX2 | 868 | 1 340 | 544 ms | 301 ms |
| Stadt, `model.glb` | 21 | 185 | 70 ms | 145 ms |

Munster liest und dekodiert also in 1,4 s auf einem Thread (das Spiel liest drei Modelle zugleich); die rund 5 s, die es lädt, gehen
überwiegend anderswohin (Hochladen, Detailstufen und Szene einrichten: „Im Speicher"). Teuer im Dekodieren sind heute nur die Zellen der
Stadt (8 ms je Zelle im Mittel, die dichten bis 60 ms).

### Wie andere es machen

- **glTF** trennt das Austauschformat von der Kompression in Erweiterungen: `KHR_mesh_quantization` erlaubt Ecken in 8 und 16 Bit (die
  Rücknahme der Quantisierung steckt in der Platzierung des Knotens), `EXT_meshopt_compression` legt Puffer mit den Codecs von meshoptimizer
  ab (Ecken in Blöcken von 16 Werten je Byte-Spur, Dreiecke über einen FIFO von Kanten und Ecken, Filter für oktaedrische Normalen,
  Quaternionen und Exponenten), `KHR_draco_mesh_compression` mit Draco (Edgebreaker, Vorhersage, Entropiekodierung: das kleinste, aber das
  langsamste und es ändert die Reihenfolge der Ecken), `KHR_texture_basisu` Texturen als KTX2 mit Basis Universal. Quellen:
  [KhronosGroup/glTF, extensions/2.0](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0), dort die README der drei
  Erweiterungen; [meshoptimizer](https://github.com/zeux/meshoptimizer) (README: Dreiecke etwa 1 bis 1,2 Byte je Dreieck nach Ordnung für
  den Cache, Ecken 2- bis 4-mal kleiner als die schon gepackten, Dekodieren 3 bis 6 GB/s mit SIMD; Detailstufen von `meshopt_simplify`
  teilen die Ecken der vollen Stufe, nur die Indizes sind neu).
- **KTX 2.0** ([Spezifikation](https://registry.khronos.org/KTX/specs/2.0/ktxspec.v2.html)) kennt Superkompression je Stufe: Schema 1
  BasisLZ (für ETC1S), 2 Zstandard, 3 ZLIB. Zstandard über BC-Blöcke ist der übliche Weg auf dem Desktop.
- **Basis Universal** ([BinomialLLC/basis_universal](https://github.com/BinomialLLC/basis_universal), README): ETC1S mit globalen
  Codebüchern, 0,3 bis 3 Bit je Texel, niedrige bis mittlere Qualität, wird beim Laden in BC1–5, BC7, ETC1/2, EAC, ASTC 4 × 4 und PVRTC
  umgeschrieben, etwa so schnell wie ein JPEG dekodiert; UASTC mit festen 8 Bit je Texel, hohe Qualität, eine gemeinsame Teilmenge von
  ASTC 4 × 4 und BC7, darum fast ohne Verlust und sehr schnell nach beiden umzuschreiben; neu (2026) XUASTC und XUBC7 mit 1 bis 3,5 Bit je
  Texel. Für Normalen wird UASTC oder der lineare Modus empfohlen.
- **Packen statt vieler Dateien** ist in großen Engines die Regel: ein Archiv je Inhalt mit einem Index, Einträge nach Hash
  wiederverwendet, gelesen in großen Blöcken auf eigenen Threads. Auf Android liegt der Inhalt in den Assets der APK (ein ZIP, unkomprimierte
  Einträge lassen sich direkt lesen), im Browser kommt er per `fetch` (mit Range-Anfragen in Stücken) und bleibt im Cache des Browsers oder im
  Origin Private File System. (Allgemeines Wissen über die Plattformen, keine einzelne Quelle.)

Nicht gelesen und nicht gemessen ist Draco: Wir haben keine Implementierung, seine Spezifikation ist groß, und eine fremde Bibliothek
kommt nicht in Frage. Wo hier „Draco" steht, ist es die Aussage der meshoptimizer-README, nicht unsere Messung.

### Netze: die Prototypen

`modeltool --platte netz ORDNER..` nimmt die `fertig.bin` aller 84 Fahrzeuge und Wracks und acht Zellen der Stadt (die sechs größten nahen,
die zwei größten fernen) und schreibt sie in mehreren Formaten, liest sie zurück in die `f32`-Netze, die render3d heute nimmt, und misst den
größten Fehler gegen das Original:

- **heute**: `fertig.bin` (`f32`, Detailstufen mit eigenen Ecken);
- **Zstd**: dieselbe Datei durch Zstandard (Stufe 3, 19);
- **Zelle v2**: das Format der Stadt (`lib/game` QMSH, Positionen im Raster je Netz in 16/24 Bit, Normalen oktaedrisch 16 Bit, uv 16 Bit
  oder `f32`, Byte-Ebenen, Zstandard 3), jede Stufe ein eigenes Netz;
- **Zelle v2 geteilt**: dasselbe für die vollen Stufen, die Detailstufen als Indizes über deren Ecken (Zickzack-Differenzen in LEB128,
  Zstandard 3; gerechnet, nicht als Datei geschrieben);
- **mo8**: der Prototyp nach `KHR_mesh_quantization` und `EXT_meshopt_compression` (`apps/modeltool/src/platte_codec.rs`, nach der
  Spezifikation geschrieben, nicht nach dem Code von meshoptimizer): Positionen 16 Bit im Raster des Modells, Normalen oktaedrisch 8 Bit,
  uv 16 Bit (`f32`, wo ein Schritt gröber als 2⁻¹¹ wäre, wie in v2), Ecken und Dreiecke durch die beiden Codecs, Detailstufen als Dreiecke
  über den Ecken der vollen Stufe, Zstandard 3 darüber; **mo12** mit Normalen in 12 Bit; **mo8 eigen** mit Stufen mit eigenen Ecken;
  **mo8 ohne Cache** ohne Umordnen der Dreiecke für den Ecken-Cache (nur die Ecken in der Reihenfolge ihrer ersten Benutzung).

Die Detailstufen teilen sich die Ecken ohne Ausnahme (alle 4 277 Stufen fanden jede ihrer Ecken Bit für Bit in der vollen Stufe): `geom`s
Vereinfachung zieht Punkte auf vorhandene Nachbarn zusammen und erfindet keine neuen Ecken.

| Satz | heute | Zstd 3 / 19 | Zelle v2 | v2 geteilt | mo8 | mo8 ohne Cache | mo12 | mo8 eigen |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 28 Fahrzeuge, MB | 226,6 | 45,5 / 34,4 | 24,3 | **15,2** | 18,2 | 16,4 | 19,7 | 32,0 |
| 56 Wracks, MB | 672,8 | 181,7 / 140,1 | 81,7 | **51,5** | 57,1 | 52,3 | 62,0 | 98,8 |
| zusammen, MB | **899,4** | 227 / 175 | 106 | **66,6** | 75,2 | 68,7 | 81,7 | 130,8 |
| dekodieren, alle 84, ein Thread | 0,21 s (nur Umkopieren) | 3,9 s | 2,6 s | – | 1,68 s | 1,64 s | | |
| 6 nahe Zellen der Stadt, MB | 12,0 (v2) | | 12,0 | | 14,0 | 13,0 | 15,4 | |
| 2 ferne Zellen, MB | 7,6 (v2) | | 7,6 | | 6,2 | 6,2 | 7,0 | |

Größte Fehler von mo8 gegen das Original: Positionen 0,34 mm (der A400M mit 45 m Spannweite; ein Panzer 0,08 mm), Normalen 0,64° (in
12 Bit 0,044°), uv 0,25 Texel einer Textur von 1024. Ein Pixel ist in 2 m Abstand rund 2 mm breit: Keiner dieser Fehler ist zu sehen. Das
Bild `platte_leopard.png` (unten) zeigt das Original, den Prototyp und ihren Unterschied achtfach: nur einzelne Kanten, an denen die 8-Bit-
Normale das Licht um eine Stufe ändert. In den Zellen der Stadt sind es 0,5 mm (nah) und 0,95 mm (fern): Der Prototyp quantisiert die
Positionen dort nur in 16 Bit je Netz, v2 nimmt für große Netze 24 Bit; der Vergleich mit den Zellen ist darum zu Gunsten des Prototyps.

Was daraus folgt:

- **Das meiste bringt das Teilen der Detailstufen** (die Hälfte), dann die Quantisierung. Der Codec von meshoptimizer ist bei uns nicht
  kleiner als das, was v2 schon macht: Mit geteilten Stufen ist v2 um 3 % kleiner als mo8 ohne Cache, in den nahen Zellen um 8 %; nur bei den
  fernen Zellen gewinnt der Prototyp (mit gröberem Raster). Er dekodiert schneller (1,6 statt 2,6 s für alle 84; v2 rechnet die Normalen in
  `f64` und dekodiert die Stufen mit eigenen Ecken), aber das ist eine Frage der Implementierung von v2, die GAMECORE.md schon als offen
  nennt.
- **Das Umordnen für den Ecken-Cache kostet hier**: Die Netze kommen aus modeltool in einer Reihenfolge Teil für Teil, die räumlich schon
  zusammenhängt; Forsyth's Ordnung macht die Positionen um 7 % größer und die Indizes kaum kleiner. Für die Kompression bleibt die Reihenfolge
  des Bauens; ob die GPU eine Cache-Ordnung messbar braucht, ist eine Frage für „Im Bild".
- **Zstandard allein** (ohne Quantisierung) macht `fertig.bin` 4- bis 5-mal kleiner, Quantisierung, geteilte Stufen und Zstandard 13-
  bis 14-mal.
- **Unser Zstandard dekodiert langsam**: rund 230 MB/s in einem Thread (`lib/compress`), die Referenz schafft das Vier- bis Sechsfache.
  In mo8 ist rund ein Drittel der Zeit das Auspacken (geschätzt aus der Größe der Ströme), ein Viertel das Zurückrechnen nach `f32`; bei
  den Texturen (unten) ist das Auspacken fast alles. Ein schnellerer Decoder ist ein Baustein der Umsetzung.

### Texturen: die Prototypen

`modeltool --platte tex` nimmt alle 2 020 verschiedenen Texturen beider Welten (1 438 Munster, 582 Stadt) und misst je Datei: Zstandard
über ihre Stufen (KTX2-Schema 2), wie flach sie ist, was ihre größte Stufe zur nächsten noch beiträgt (die nächste bilinear hochgezogen gegen
die größte, PSNR), und nach ihrer Rolle andere Blockformate gegen die heutige BC7 (die Originale der Bilder von Munster gibt es nicht mehr;
gemessen ist also, was zum BC7 dazukommt).

| | Munster | Stadt |
| --- | ---: | ---: |
| verschiedene Texturen, MB | 1 096 | 940 |
| mit Zstandard 3 über die BC7-Blöcke | **470 (43 %)** | **330 (35 %)** |
| flache Normalen-Texturen (jeder Kanal in 6 Stufen): könnten fehlen | 150 von 476, 106 MB | 41 von 161, 57 MB |
| größte Stufe trägt fast nichts bei (≥ 45 dB gegen die hochgezogene nächste) | 1 038 von 1 438, 872 MB | 296 von 582, 414 MB |
| dasselbe ab 40 dB | 1 256, 969 MB | 383, 536 MB |
| Farbe in BC1 statt BC7 (halb so groß): PSNR gegen BC7, Median / 10 % schlechteste | 46,4 / 42,7 dB | 44,6 / 34,1 dB |
| ORM in BC1: Median / 10 % schlechteste | 48,7 / 42,2 dB | 49,9 / 41,1 dB |
| Normalen in BC5 (gleich groß wie BC7): Winkel gegen BC7, Median des 99. Perzentils | 0,02° | 0,47° |
| Farbe mit weichem Alpha (muss BC7 bleiben) | 8 von 481 | 10 von 258 |
| ORM: welche Kanäle sich ändern | meist Verdeckung und Rauheit, Metall fast immer fest | ebenso |

Die Texturen dieses Spiels sind gemalt-glatt (Spielzeug-Look): Die BC7 selbst trifft die Originale der Stadt mit 55 bis 60 dB, und
Zstandard findet in den Blöcken viel Wiederholung. Bei realistischen Texturen (Spiel 3) wird Zstandard über BC7 deutlich weniger bringen
(die Blöcke fotografischer Bilder sind nah am Rauschen; nicht gemessen), und Detail in der größten Stufe wird es dann wirklich geben.

**Die Dichte der Texel** (`dichte.py` aus `fertig.bin` und den Werkstoffen): Tarnung und Lack der Fahrzeuge haben im Mittel (nach Fläche) 244
Texel je Meter, alles andere 528. In 1080 Zeilen bei 50° Bildwinkel ist ein Pixel in 1 m Abstand 0,86 mm breit; die größte Stufe sieht
man also bei der Tarnung erst näher als 4,7 m, bei Stahl, Ketten und Gummi näher als 2,2 m. Ein Wrack in 50 m braucht die Stufe 64², ein
Fahrzeug aus der Kamera hinter ihm (6 bis 10 m) 256² bis 512² für die Tarnung.

**Ein Format für Handys und den Browser** (`modeltool --platte uni`, zehn Originale der Stadt in 1024², PNG: sechs Farben, drei Normalen,
ein ORM; PSNR gegen das Original, Farbe über RGB, Normalen über x und y; Zeiten für eine Textur, Kodieren auf allen 24 Threads, Umschreiben
auf einem):

| Bild (1024²) | BC7 | BC1 | ETC1S | ETC1S → BC7 | ETC1S → ASTC | ASTC | BC7 → ASTC | ASTC ungerade → BC7 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Eiche (Holz) | 55,7 | 44,7 | 43,1 | 43,1 | 42,8 | 53,7 | 51,4 | 51,5 |
| Schild | 58,3 | 50,7 | 41,9 | 41,7 | 41,9 | 59,7 | 55,5 | 51,0 |
| Dielen | 57,0 | 46,4 | 42,2 | 42,0 | 41,6 | 55,3 | 53,0 | 50,2 |
| Haut | 56,4 | 45,9 | 45,5 | 45,7 | 45,5 | 59,1 | 55,5 | 52,0 |
| Lack | 57,6 | 50,6 | 43,4 | 43,4 | 43,4 | 58,8 | 54,9 | 50,9 |
| Verdeck (Stoff) | 55,4 | 44,8 | 41,4 | 41,2 | 41,3 | 53,4 | 51,7 | 52,3 |
| Eiche, Normalen | 54,7 | 41,6 | 37,3 | 37,2 | 37,2 | 56,3 | 53,0 | 50,9 |
| Dielen, Normalen | 59,8 | 46,6 | 36,3 | 36,2 | 35,9 | 57,7 | 56,1 | 50,6 |
| Verdeck, Normalen | 52,5 | 41,0 | 37,6 | 37,7 | 37,4 | 46,7 | 45,5 | 45,5 |
| Eiche, ORM | 55,7 | 47,1 | 38,4 | 38,3 | 38,2 | 55,8 | 53,5 | 49,2 |
| Bit je Texel roh / mit Zstandard 19 | 8 / 0,4–3,0 | 4 | 4 / 0,1–0,3 | | | 8 | | 8 / 0,2–1,9 |
| Zeit je Textur | 15–75 ms | 4–9 ms | 37–40 ms | 1,3 ms | 4,4 ms | 10 ms | 10 ms | 3–5 ms |

(PSNR in dB gegen das Original. „ASTC ungerade": der ASTC-Kodierer mit lauter ungeraden Endpunkten, die BC7 Modus 6 genau halten kann.
Kodieren auf allen Threads, Umschreiben auf einem. Die Bilder `uni_*.png` zeigen eine Ecke von 160 Texeln jeder Spalte doppelt groß; ETC1S
ist darin als einziges sichtbar fleckig, die Maserung der Eiche geht in seinen Normalen verloren.)

- **ETC1S** (die Blöcke von Basis Universal, ohne ihre Codebücher): 41 bis 45 dB bei Farben, 36 bis 37 dB bei Normalen (im Mittel 1,4 bis
  1,8°, das 99. Perzentil 6 bis 13°: sichtbare Treppen in Normalen). Mit Codebüchern wäre es noch etwas schlechter. Umschreiben nach BC7,
  BC1 und ASTC über Tabellen je Kanal kostet 1,3 bis 4,5 ms je Textur und fast nichts an Qualität (unter 0,5 dB, BC1 bis 2 dB). Klein (mit
  Zstandard 0,1 bis 0,3 Bit je Texel), aber zu schlecht für Normalen und sichtbar schlechter als heute.
- **ASTC 4 × 4 mit einer Partition** (RGB-Endpunkte in 8 Bit, Gewichte in 3 Bit), direkt aus dem Original: 53 bis 60 dB, so gut wie BC7
  (55 bis 58). Diese Teilmenge lässt sich **ohne Tabellen nach BC7 Modus 6 umschreiben** (Endpunkte auf den nächsten ungeraden Wert, die acht
  Gewichte auf sechzehn): aus dem gewöhnlichen ASTC umgeschrieben 49 bis 52 dB, in 3 ms je Textur auf einem Thread. Kodiert man die
  ASTC-Endpunkte gleich ungerade (die Spalte „ASTC ungerade"), wird das Umschreiben verlustfrei bis auf 1/64 in den Gewichten: ASTC und BC7
  haben dann beide 50 bis 52 dB, also etwa 0,8 Stufen mittleren Fehler, unsichtbar, aber unter dem heutigen BC7 (55 bis 58 dB). Mit
  Zstandard 19 sind diese ASTC-Blöcke kleiner als BC7 mit Zstandard (0,2 bis 1,9 statt 0,4 bis 3,0 Bit je Texel), weil eine Partition und
  ein fester Modus regelmäßiger sind. Die Grenze zeigt der Stoff „Verdeck" in den Normalen (46 dB): Blöcke mit zwei Richtungen bräuchten
  zwei Partitionen, deren Muster in ASTC und BC7 verschieden sind (UASTC löst das mit Mustern, die es in beiden gibt).
- **BC7 zur Ladezeit nach ASTC umkodieren** (was ein Handy mit den heutigen Dateien tun müsste): 51 bis 56 dB, 10 ms je Textur auf 24 Threads
  dieses Rechners, auf einem Handy mit 8 langsameren Kernen grob das Fünf- bis Zehnfache: für 600 Texturen eine halbe bis eine Minute. Zu
  langsam.

Wichtig: Die ASTC-Blöcke liest hier ein Decoder derselben Teilmenge, den ich nach der Spezifikation geschrieben habe; keine GPU und kein
Referenz-Decoder hat sie gesehen. Der Weg ASTC → BC7 ist dagegen unabhängig geprüft: die BC7-Blöcke dekodiert `img_dds`.

### Ein Speicher

Heute liegt jedes Bild in einer eigenen Datei (Munster: 4 194 KTX2, dazu `liste.txt` je Modell), die Zellen der Stadt je in einer, und
Gleiches wird nicht erkannt. Was gemessen ist: kleine Dateien lesen sich auf dieser Platte mit einem Drittel der Geschwindigkeit großer
(oben), und zwei Drittel der Texturbytes sind Kopien. Was lib/cas mitbringt: einen Speicher von Stücken nach ihrem Hash, Pakete mit Index,
Schnappschüsse (für Sicherungen gebaut, `lib/cas`). Der Entwurf für das Spiel:

- **Ein Paket je Welt** (Munster, die Stadt nah/fern/koll, die Fahrzeuge), darin Einträge nach ihrem Inhalt (BLAKE oder XXH3 über die
  gepackten Bytes): eine Textur, die zwei Modelle nehmen, liegt einmal da; ein Wrack nennt die Textur seines Fahrzeugs. Ein Index am Anfang
  (Name → Hash → Lage, Länge, Codec, Rolle), danach die Einträge, nach der Reihenfolge des Ladens sortiert, ausgerichtet auf 4 KiB.
- **Gelesen in großen Blöcken auf eigenen Threads**, nicht über eine Speicherabbildung: Jeder Eintrag wird ohnehin ausgepackt (Zstandard),
  und eine Abbildung gibt es im Browser nicht. Unter Windows spart ein Paket das Öffnen von Tausenden Dateien (und deren Prüfung durch den
  Virenscanner).
- **Android**: das Paket unkomprimiert in den Assets der APK (oder einer Asset-Pack-Datei), gelesen mit Versatz über `AAssetManager`;
  **Browser**: das Paket über `fetch` mit Range-Anfragen, Eintrag für Eintrag in der Reihenfolge des Ladens, im Cache des Browsers; der
  Index sagt, was zuerst gebraucht wird. Dieselben Bytes auf allen Zielen.
- Was „Im Speicher" daraus nimmt: Einträge sind die Einheit des Nachladens (eine Stufe einer Textur ist ein eigener Eintrag, damit die
  kleinen Stufen zuerst kommen können und die größte nur, wenn sie gebraucht wird).

### Was Munster und die Stadt wiegen würden

Gerechnet aus den Messungen oben (nicht als Ganzes neu gebacken):

| | heute | nur einmal, nur genommene Stufen | dazu Netze v2 geteilt | dazu Zstandard über BC7 |
| --- | ---: | ---: | ---: | ---: |
| Munster: Texturen | 3,08 GB | 0,59 GB | 0,59 GB | **0,25 GB** |
| Munster: Fahrzeuge und Wracks | 0,90 GB | 0,90 GB | **0,07 GB** | 0,07 GB |
| Munster: Gelände (glTF ohne eingebettete PNG) und Fernbilder | 0,27 GB | 0,04 GB | 0,04 GB | **0,04 GB** |
| **Munster** | **4,26 GB** | 1,54 GB | 0,70 GB | **0,37 GB** |
| Stadt: Texturen | 1,34 GB | 0,94 GB | 0,94 GB | **0,33 GB** |
| Stadt: Zellen | 0,32 GB | 0,32 GB | 0,32 GB | 0,32 GB |
| Stadt: Modelle (glTF), PNG-Reste | 0,33 GB | 0,04 GB | 0,01 GB | 0,01 GB |
| **Stadt** | **1,99 GB** | 1,30 GB | 1,27 GB | **0,66 GB** |

(Die Netze von Gelände und Modellen: das Verhältnis der vollen Stufen der Fahrzeuge, rund 8 zu 1; sie sind ohnehin klein. Die Texturen
der Stadt sind nicht gestutzt, nur einmal. Die Fernbilder der Bäume sind unverändert gezählt.) Weitere Hebel, nicht in der Tabelle: BC1 für deckende Farben und ORM (die Hälfte dieser Texturen vor Zstandard), Normalen-Texturen,
die flach sind, weglassen, die größte Stufe weglassen, wo sie nichts beiträgt.

**Laden.** Heute liest Munster 2,23 GB und das Spiel braucht etwa 5 s (die meiste Zeit ist das Hochladen und Einrichten, „Im Speicher").
Heute liest und dekodiert es in 1,4 s auf einem Thread (warm). Mit den Formaten oben
liest es 0,37 GB (kalt 0,1 bis 0,4 s) und dekodiert auf der CPU mehr: die Netze 1,6 s auf einem Thread, die Texturen (0,25 GB gepackt,
0,59 GB BC7 ausgepackt) mit dem heutigen Zstandard rund 2,5 s, zusammen gut 4 s Arbeit statt 1,4. Verteilt auf vier Threads ist das gut eine
Sekunde, also nicht langsamer als heute; mit einem Zstandard, der viermal so schnell auspackt (P5), rund 2 s Arbeit. Kalt von einer
langsameren Platte gewinnt das neue Format klar (0,37 statt 2,23 GB). Auf einem Handy mit langsameren Kernen ist der schnellere Zstandard
Voraussetzung.

### Empfehlung

1. **Jedes Bild einmal, nur in den Stufen, die gebraucht werden.** Sofort, ohne neues Format: Das Backen schreibt eine Textur nach ihrem
   Inhalt (Hash) einmal, ein Wrack nennt die seines Fahrzeugs, die Stufen über der Größe, die das Spiel nimmt, entfallen, die PNG-Reste der
   Stadt und die in die `model.glb` eingebetteten PNG auch. Munster 4,26 → 1,54 GB.
2. **Ein Netzformat für alle Netze**: v2 der Zellen (`QMSH`) als Grundlage, erweitert um Detailstufen als Indizes über den Ecken einer
   anderen Stufe und um die Gruppen eines Modells (Name, Werkstoff); es ersetzt `fertig.bin`, die Netze in den `model.glb` des Spiels und
   wird das Format der Zellen v3. Nicht der Codec von meshoptimizer als inneres Format: Er ist bei unseren Netzen nicht kleiner, und wir
   müssten eine zweite Kodierung pflegen. Er gehört nach `lib/gltf`, zum Lesen und Schreiben fremder Dateien.
3. **Zstandard in KTX2 (Schema 2)** für alle Texturen, und ein **schnellerer Zstandard-Decoder** in `lib/compress`.
4. **Für Handys und den Browser: ASTC 4 × 4 mit einer Partition und ungeraden Endpunkten als eine Grundlage für alle Ziele**, auf dem
   Desktop beim Laden ohne Verlust nach BC7 Modus 6 umgeschrieben (3 ms je Textur auf einem Thread), auf Geräten ohne beide Formate nach
   RGBA8 dekodiert (wie heute BC7). Eine Datei für alle Ziele, mit Zstandard kleiner als BC7 mit Zstandard, ohne die Codebücher und Tabellen
   von Basis Universal. Der Preis: 50 bis 52 statt 55 bis 58 dB (unsichtbar bei diesem Stil), und Blöcke mit zwei Richtungen werden
   schlechter (eine zweite Partition mit Mustern, die BC7 auch hat, wäre der nächste Schritt). Vorher zu prüfen: dass GPUs (Adreno, Mali,
   Apple) die Blöcke so lesen wie mein Decoder.
5. **Ein Paket je Welt** mit Einträgen nach Inhalt, gelesen in großen Blöcken; dieselben Bytes auf Android (Assets) und im Browser (fetch).
6. **Größe nach Dichte**: die Stufen je Werkstoff nach dem Abstand, aus dem man ihn sieht (Tabelle oben), statt nach Namensregeln; die
   größte Stufe auch weglassen, wo sie nichts beiträgt. Wann welche Stufe geladen ist, entscheidet „Im Speicher".

**Mit den anderen Teilen** (gelesen in ihren Zweigen, Stand am Ende dieser Arbeit):

- „Im Speicher" will je Textur die Stufen einzeln lesbar, die kleinste zuerst, jede für sich gepackt: KTX2 mit Zstandard (Schema 2) tut
  genau das, und im Paket wird jede Stufe ein eigener Eintrag. Es will die Detailstufen eines Modells einzeln adressiert (im Format oben
  sind sie ohnehin eigene Index-Listen über den Ecken der vollen Stufe; die grobe Stufe braucht dann aber die Ecken der vollen: Wer zuerst
  nur die grobe laden will, braucht die Ecken in der Reihenfolge „grob zuerst", wie meshoptimizer es für geteilte Stufen empfiehlt: die
  Ecken der gröbsten Stufe vorn, die der feineren dahinter, so dass jede Stufe einen Anfang der Ecken liest). Die UV-Dichte je Werkstoff
  rechnet das Backen (wie `dichte.py` hier), die Summen je Welt stehen im Index des Pakets, die Grundstufen aller Modelle liegen vorn im
  Paket, Wracks sind eigene Einträge. Die Messung von „Im Speicher", dass Munster 2,75 GB auf der GPU hält und die Fahrzeuge mit Mip-Strom
  26 statt 530 MB brauchen, passt zu meiner Dichte: Die meisten großen Stufen werden nur aus der Nähe gebraucht.
- „Im Bild" will Netze als Cluster von 64 Dreiecken in der Reihenfolge, in der die GPU sie liest (quantisierte Positionen, oktaedrische
  Normalen, 8-Bit-Indizes je Cluster, Kugel und Kegel), damit beim Laden nichts umgerechnet wird. Das passt zum Netzformat oben: Die Ecken
  bleiben die quantisierten Ströme, die Dreiecke werden je Cluster lokal (8 Bit) und die Ecken nach Clustern geordnet; was das an Größe
  kostet, ist nicht gemessen (8-Bit-Indizes sind 3 Byte je Dreieck vor Zstandard, der Codec hier 1 bis 1,3). Das Format sollte von Anfang an
  beides können: v3 schreibt Cluster, wenn das Backen es verlangt. Quantisierte Ecken direkt auf der GPU (16 statt 32 Byte je Ecke)
  ließen das Dekodieren nach `f32` wegfallen (in mo8 ein Viertel der Zeit). Impostoren als Atlanten im Format der Klasse: mit Empfehlung 4
  ASTC als Grundlage, auf dem Desktop BC7.
- Weitere Formate je Art der Textur (BC5, BC4, BC1) brauchten in render3d mehr Arrays, als WebGPUs 16 abgetastete Texturen je Stufe
  zulassen (heute 10 Arrays und die Schattenkarte); das hängt am Bindungsmodell. Darum hier BC7 (bzw. ASTC) für alles und die Größe als
  Hebel.

### Schnitt der Umsetzungswelle

| Stück | Was | Aufwand (Agentenstunden) | Risiko | Was der Nutzer merkt |
| --- | --- | ---: | --- | --- |
| P1 | Einmal und gestutzt: `munster.py` und `welt.py` schreiben jede Textur nach Inhalt einmal (ein Verzeichnis `bilder/` der Welt, Modelle nennen den Hash), ohne die ungenommenen Stufen; PNG-Reste und eingebettete PNG weg; die Regel der Tarnung am Werkstoff statt am Dateinamen | 3 | gering | Munster 1,5 statt 4,3 GB, die Stadt 1,3 statt 2,0 GB; Boxer, Gepard, Dachs, Bradley aus der Nähe schärfer |
| P2 | Netzformat v3 in `lib/game` (Zusatz, v2 bleibt lesbar): Stufen als Indizes (Ecken grob zuerst), Gruppen eines Modells, Platz für Cluster („Im Bild" Z6); Dekodieren in `f32` und in einem Durchgang; Kodierer in modeltool; Prüfungen wie `cells2` (gekürzt, gekippt, gefälscht) | 8 | mittel (neues Format, alle Prüfsummen der Zellen müssen bleiben) | nichts sichtbar |
| P3 | Die Lader des Spiels auf v3: Fahrzeuge (`fuhrpark.rs` statt `fertig.bin`), Gelände und Modelle der Stadt (statt glTF-Netzen); Munster neu backen | 6 | mittel | Munster 0,7 GB |
| P4 | Zstandard in KTX2 (Schema 2) lesen und schreiben (`render3d/ktx2.rs`, Zusatz), im Backen an | 3 | gering | Munster 0,37 GB, die Stadt 0,66 GB |
| P5 | Schnellerer Zstandard-Decoder in `lib/compress` (Ziel ≥ 800 MB/s auf einem Kern dieses Rechners; Huffman mit vier Strömen, FSE ohne Verzweigung, große Kopien) | 6 | mittel (Prüfsummen und alle Nutzer von `lib/compress`) | kürzeres Laden überall, auf Handys spürbar |
| P6 | Paket je Welt mit Einträgen nach Inhalt (`lib/game` oder neben `lib/cas`), Lesen in Blöcken auf Threads; Android über Assets, Browser über fetch mit Range | 10 | mittel | weniger Dateien, schnelleres kaltes Laden, Munster im Browser denkbar |
| P7 | ASTC 4 × 4 als gemeinsame Grundlage: Kodierer in modeltool (eine Partition, später mehr), Umschreiben nach BC7 Modus 6 und RGBA8 in render3d, ASTC-Arrays auf Geräten mit ASTC; zuerst auf echten Geräten prüfen (A56, Mac, Browser) | 12 | hoch (Geräte, Formate, Qualität bei Spiel 3) | gleiche Dateien auf Handy, Mac und PC; auf Handys ein Viertel des Grafikspeichers für Texturen |
| P8 | Größe nach Dichte und nach Inhalt im Backen (je Werkstoff der kleinste Abstand, aus dem man ihn sieht; Stufen ohne Beitrag weg; flache Normalen weg); BC1 für deckende Farben erst, wenn das Bindungsmodell mehr Formate erlaubt | 4 | gering bis mittel (sichtbare Unschärfe, wenn falsch geschätzt) | kleiner, kaum sichtbar |
| P9 | glTF-Austausch in `lib/gltf`: `KHR_mesh_quantization`, `EXT_meshopt_compression` (der Prototyp hier als Grundlage, gegen Dateien anderer Werkzeuge geprüft), KTX2-Texturen (`KHR_texture_basisu` nur lesen, wenn P7 es braucht) | 8 | gering | modeltool liest und schreibt kompakte glTF anderer Programme |

Reihenfolge: P1, P2, P3, P4 (Munster unter 1 GB schon nach P3, unter 0,4 GB nach P4), dann P5 und P6, dann P7 und P8 nach dem, was „Im
Speicher" und „Im Bild" entscheiden; P9 unabhängig, wenn Austausch gebraucht wird. Zusammen rund 60 Agentenstunden.

### Offene Fragen an den Nutzer

1. Darf das Backen die Texturen von Munster und der Stadt in einen gemeinsamen Ordner nach Inhalt legen (P1)? Die Modelle verlören dann
   ihre eigenen `bilder/`-Ordner.
2. Soll der Browser Munster überhaupt laden können? Davon hängt ab, ob P6 (Paket mit Range-Anfragen) und P7 (ein Format für alle Ziele) früh
   kommen oder nach den Handys.
3. ASTC als gemeinsame Grundlage (Empfehlung 4) ist ein eigener Weg, keine verbreitete Norm; der verbreitete wäre Basis Universal (UASTC),
   dessen Kodierer und Umschreiber wir aus der Spezifikation nachbauen müssten (deutlich mehr Arbeit). Eigener Weg oder Norm?
4. Die Detailstufen der Fahrzeuge haben 75 % der Dreiecke der vollen Stufe: Soll die Vereinfachung weiter gehen dürfen (das ist auch eine
   Frage für „Im Bild")?

### Werkzeuge, Bilder, Messdaten

- `modeltool --platte zeit LISTE`, `--platte netz ORDNER..|ZELLE.cell.. [--bild DIR]`, `--platte tex LISTE`, `--platte uni PNG.. [--bild
  DIR]` (`apps/modeltool/src/platte.rs`, `platte_codec.rs`, `platte_tex.rs`; nichts davon benutzt das Spiel).
- Die Skripte der Inventur, der Listen, des kalten Lesens und der Dichte, die Messdaten (TSV) und die Bilder:
  `Documents\JFLib-wip-archiv\l1-platte` (`inventar.py`, `listen.py`, `kalt.py`, `dichte.py`, `netz_alle.tsv`, `tex_alle.tsv`,
  `uni.tsv`, `platte_leopard.png`, `uni_*.png`).

### Umsetzung L2: Platte, Teil 1

Agent „platte" der Welle L2, Zweig `claude/l2-platte` (Basis `cdb3fefaa`), die Stücke P1 und P4. Die Vorgabe des Nutzers: Nichts davon darf
das Bild sichtbar ändern. Alles hier ist verlustfrei; was wegfällt, sind Kopien, Stufen, die das Spiel nie liest, und Bilder, die es
überspringt.

**Was sich geändert hat.**

- **Jede Textur einmal (P1).** Der letzte Schritt von `munster.py` und `welt.py` (`apps/game2/tools/teilen.py`, darin `modeltool
  --bilder-teilen`) legt jede Textur, die die `bilder/liste.txt` der Modelle nennen, einmal nach ihrem Inhalt in `WELT/texturen/HASH.ktx2`
  (zwei xxHash64 über die ungepackte Datei); die Zeile der Liste wird zu `0_farbe.ktx2 ../../texturen/HASH.ktx2`. Wracks teilen die
  Texturen ihres Fahrzeugs dadurch von selbst. Das Spiel liest die Listen so (`welt.rs` `bild_datei`); eine Zeile ohne Ziel ist ein Bake
  von vorher und liest sich wie bisher: **alte Bakes laden weiter** (geprüft: `game2 --test munster,panzer,jet` auf dem alten Munster grün).
- **Nur die Stufen, die das Spiel nimmt.** Für Munster rechnet `teilen.py` aus den Werkstoffen der glTF-Dateien die Größe, die
  `fuhrpark.rs` (`Vorrat::texturen`) und `bild_munster.rs` nehmen (der Boden 1024, der Rest der Karte 512, Tarnung und Lack der Fahrzeuge
  1024, alles andere an ihnen 512, ORM je die Hälfte), und schneidet die Stufen darüber ab. Die Regeln stehen damit an zwei Stellen; der
  Kommentar in `teilen.py` sagt, mit welchen sie Schritt halten müssen. Die Modelle der Stadt behalten alle Stufen (die Werkstatt und
  die Figur gehen ganz auf die Karte; die Regeln des Verkehrs zu spiegeln lohnte die paar MB nicht). `munster.py` halbiert die
  Texturen nicht mehr selbst (seine Größen waren nicht die des Spiels).
- **Keine Bilder in den `model.glb`, keine PNG-Reste.** Die eingebetteten PNG werden durch ein Texel ersetzt, Netze und Werkstoffe
  bleiben (Munster: 230 MB weniger, die Stadt mit den PNG in `tex/`: 287 MB). Das Spiel lädt diese Dateien ohnehin ohne ihre Bilder,
  wo es Texturen daneben gibt.
- **Zstandard in KTX2 (P4).** `render3d::ktx2`: `Ktx2::write_zstd(stufe)` packt jede Stufe als eigenen Zstandard-Strom
  (Superkompression Schema 2, die Stufen ohne Füllbytes hintereinander, keine globalen Daten, der Deskriptor wie vorher), `Ktx2::read`
  liest beides; ungepackte Dateien lesen sich wie bisher. Gepackt wird mit Stufe 19 (Munster 714 → 305 MB Texturen, 20 s auf 24 Kernen).
  Die Zellen der Stadt bekommen ihre Texturen gepackt aus `modeltool --fuegen --ktx2-zstd 19` (eine Textur dort gilt als richtig, wenn
  ihre Texel die des Stücks sind und sie gepackt ist, wie verlangt).
- **Entpacken auf Threads.** Der Zstandard-Decoder von `lib/compress` schafft rund 230 MB/s auf einem Kern; auf dem Hauptthread
  hätte das Munster um 2,5 s verlangsamt. Ein `Lader` liest darum die Texturen der Werkstoffe, die kein Modell vor ihm hatte, auf seinem
  Thread mit (`Fertig::bilder`), `Vorrat::texturen` den Rest eines Dokuments auf einmal (`welt::bilder_in`, bis zu 16 Threads), Werkstatt
  und Figur der Stadt vor dem Hochladen (`Welt::bilder_vorab`). Die Reihenfolge des Hochladens bleibt dieselbe; die Zellen der Stadt
  entpacken wie bisher auf den Threads des Streamers.

**Auf der Platte** (`du`, Dateien gezählt):

| | heute | P1 (einmal, gestutzt, ohne PNG) | P1 + P4 (Zstandard) |
| --- | ---: | ---: | ---: |
| Munster | 4,26 GB, 4 675 Dateien | 1,67 GB, 1 921 Dateien | **1,26 GB** (−70 %), 1 921 Dateien |
| davon Texturen | 3,08 GB in 4 194 Dateien | 0,71 GB in 1 440 | 0,31 GB |
| was das Spiel von Munster liest | 2,23 GB in 1 610 Dateien | 1,61 GB in 1 600 | 1,22 GB in 1 600 (davon 0,88 GB `fertig.bin`) |
| Stadt | 1,99 GB, 2 031 Dateien | 1,36 GB, 1 377 Dateien | **0,68 GB** (−66 %), 1 377 Dateien |
| davon Texturen der Zellen | 0,77 GB | 0,77 GB | 0,25 GB |

Was in Munster jetzt noch wiegt, sind die `fertig.bin` (0,88 GB, rohe `f32`, Detailstufen als volle Kopien): das ist P2/P3.

**Laden, warm** (Release, je drei Läufe abwechselnd, Median; Munster: `game2 --munster-bilder --nur 01_heide`, „bereit nach"; die Stadt:
`game2 --speicher`, „geladen am Markt"):

| | heute | P1 | P1 + P4 |
| --- | ---: | ---: | ---: |
| Munster bereit | 3,9 s (CPU 12,3 s) | 3,3 s (CPU 12,9 s) | **3,4 s** (CPU 16,4 s) |
| davon die Fahrzeuge und Wracks | 1,25 s | 0,9 s | 0,95 s |
| Stadt geladen am Markt | 1,8 s (CPU 6,5 s) | | **1,96 s** (CPU 8,8 s) |
| davon Gerät, Modelle, ihre Texturen | 1,07 s | | 1,2 s |

Munster lädt schneller als heute (weniger Dateien, die Texturen entpackt neben dem Hauptthread). **Die Stadt lädt warm um 0,1 bis
0,15 s langsamer**: Sie wartet auf die 57 Texturen der Werkstatt (35 davon 2048²), und mehr Threads (16 statt 8) brachten nichts Messbares.
Das behebt der schnellere Decoder (P5, Ziel ≥ 800 MB/s), nicht mehr Threads. Die CPU-Zeit wächst um 2 bis 4 s, alle auf Nebenthreads.

**Laden, kalt** (die Dateien, die das Spiel liest, am Datei-Cache vorbei gelesen, `kalt.py` aus L1, vier Threads / einer):

| | heute | P1 + P4 |
| --- | ---: | ---: |
| Munster | 0,67 / 1,27 s (2,23 GB) | 0,45 / 0,91 s (1,22 GB) |
| Stadt | 0,56 / 1,10 s (1,84 GB) | 0,26 / 0,58 s (0,68 GB) |

Auf dieser NVMe hebt das kalte Lesen in der Stadt die 0,15 s des Entpackens etwa auf; auf einer SATA-SSD, einer Festplatte, einem Handy
oder über das Netz gewinnt das neue Format klar.

**Auf der Grafikkarte**: gleich. Munster lädt 635,5 + 53,5 MB Texturen wie vorher, die Stadt 973 MB. Kopien wurden nicht doppelt
hochgeladen: der `Vorrat` teilt Werkstoffe schon nach ihrem Namen, und nur 10 Dateien (1 MB) nehmen Werkstoffe verschiedenen Namens. Was
L1 „Im Speicher" an doppelt Gehaltenem fand, sind Wracks und reservierter Platz (R1, R3), nicht Texturen.

**Der Beweis, dass sich das Bild nicht ändert.**

- Munster, `game2 --munster-bilder` (alle 270 Bilder: Heide, Hof, Heliport, Bahn, Dorf, Wald, Luftbilder, jedes Fahrzeug außen und von
  jedem Sitz, Anhänger, Wracks, Krater, Gefecht, Jet): **243 Byte für Byte gleich**, 27 mit 1 bis 22 von 2 073 600 Pixeln anders (größte
  Abweichung 1 bis 15 von 255). Das ist das eigene Rauschen des Renderers: Zwei Läufe des alten Programms auf dem alten Bake
  unterscheiden sich in denselben Bildern ebenso (11_dorf, Krater, Jet: 2 bis 25 Pixel, bis 7), und dieselbe Auswahl mit beiden
  Programmen hintereinander gibt zum Beispiel 01_heide, 03_hof und alle Leopard- und Boxer-Bilder Byte für Byte gleich.
- Die Stadt, `game2 --ansichten` (16 Orte, morgens und abends): **alle 32 Bilder Byte für Byte gleich** (altes Programm, alter Bake gegen
  neues Programm, neuer Bake; ebenso zwei Läufe des alten). Nur der jeweils erste Lauf eines Programms auf einem Bake weicht ab, beim alten
  wie beim neuen, an fast allen Pixeln um einige Stufen (Ursache nicht untersucht; vermutlich der Shader-Cache des Treibers).
- `game2 --sums` mit der Stadt: `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `welt=c403816dac1bf0a1`, `werkbank=7ebf31e3e8d20e67`,
  gleich mit altem und neuem Bake und Programm. Das Viertel ist in diesem Arbeitsordner nicht gebacken. `game2 --test munster,panzer,jet`:
  12 814 Prüfungen bestanden, auf dem neuen und dem alten Munster, unter Windows und Linux (WSL; dort auch `--sums` gleich).
  render3dtest `compressed` (mit den neuen Fällen für Zstandard) grün; die Bibliothek für alle vier Ziele mit und ohne `std` geprüft. `zellen checksum` in `welt.txt` ändert sich mit den gepackten Dateien
  (sie ist eine Summe über die Bytes der Dateien).

**Nicht gemacht, offen.**

- Die Größe der Werkstoffe steht jetzt in `fuhrpark.rs` und in `teilen.py`. Ändert jemand die Regeln im Spiel, ohne `teilen.py`
  nachzuziehen, und backt nicht neu, nimmt das Spiel höchstens, was die Datei hat (das Bild wird dann unschärfer, nicht falsch). P8
  (Größe nach Dichte) sollte die Größe im Backen festlegen und das Spiel sie aus der Datei nehmen lassen.
- Nachgeholt beim Zusammenführen (18.12.2026): **beide Welten von Grund auf gebacken.** Die Stadt mit `welt.py --stadt --release` ohne Vorrat in
  7 min 50 s (vorher 10 bis 17 min), 0,65 GB, `game2 --sums` unverändert, alle 32 Ansichten Byte für Byte gleich mit dem umgestellten Bake
  (`zellen checksum=706a3485927bb411`: sie summiert die Bytes der Dateien, und die Texturen der Zellen sind jetzt gepackt). Munster mit
  `munster.py` in einen leeren Ordner in 30 min, 1,24 GB mit den neun Waffen der Militär-Welle; von 270 Bildern 244 Byte für Byte gleich mit
  dem umgestellten Bake, 26 an 1 bis 23 Pixeln um höchstens 15 Stufen anders (so viel wie zwei Läufe des alten Programms). Dabei fiel ein
  alter Fehler auf: In einen leeren Ordner ließ sich Munster nie backen, `game2 --modell-fertig` findet den Platz an `munster_boden`, der
  an 25. Stelle der Liste stand; `munster.py` backt ihn jetzt zuerst.
- Was P2 bräuchte (nicht begonnen): das Netzformat v3 in `lib/game` neben `QMSH` v2, die Gruppen eines Modells und die Detailstufen als
  Indizes über den Ecken der vollen Stufe (alle 4 277 Stufen teilen ihre Ecken, L1); `fertig_schreiben`/`fertig_lesen` in `fuhrpark.rs`
  ersetzt durch den Kodierer in `modeltool` und den Dekodierer in `lib/game`; das Dekodieren auf den Threads des `Lader`s, wie jetzt die
  Texturen. Danach wöge Munster rund 0,45 GB.

**Werkzeuge**: `python apps/game2/tools/teilen.py WELT [--munster] [--zstd 19|0]` stellt einen Bake von vorher um; `modeltool
--bilder-teilen`, `modeltool --fuegen --ktx2-zstd N`. Messdaten und Bilder: `Documents\JFLib-wip-archiv\l2-platte` (`munster_vorher`,
`munster_nachher`, `munster_vergleich.txt`, `stadt_vorher`, `stadt_nachher`: die ersten Läufe; `stadt_alt_lauf2`, `stadt_neu_lauf2`: die
Byte für Byte gleichen; `laden_*.txt`).

### Umsetzung L2: Netze

Agent „netz“ der Welle L2, Zweig `claude/l2-netz` (Basis `54eb38063`), die Stücke P2, P3 und P5. Die Vorgabe des Nutzers: nichts, was das
Bild sichtbar ändert. Die Netze sind darum **verlustfrei** gespeichert, nicht quantisiert: Jede Ecke kommt Bit für Bit so zurück, wie
das Spiel sie berechnet hat; das Bild, die Treffer auf den Panzern und jede Prüfsumme bleiben, wie sie waren.

**Was sich geändert hat.**

- **Netzformat v3 (P2)**: Version 3 der Zelldatei in `lib/game` (`cellfile/levels.rs`, `LeveledCell`; [GAMECORE.md](GAMECORE.md)
  „Version 3“), neben Version 2, die gelesen und geschrieben wird wie bisher. Die Zelle der Version 2 mit den **Detailstufen als
  Dreiecke über den Ecken der vollen Stufe** (eine Stufe hat keine eigenen Ecken mehr, nur Indizes), den **Gruppen eines Modells**
  und den Werten wahlweise **genau** (`f32`-Bits als Differenzen in Byte-Ebenen, die Vorgabe) oder quantisiert wie Version 2 (die
  Raster von `position_grid`, Normalen in 16 oder 8 Bit, uv in 16-Bit-Schritten). Die Ecken stehen „grob zuerst“: die der
  gröbsten Stufe vorn, dann die, die die nächste dazunimmt, dann der Rest; jede Stufe liest einen Anfang der Ecken, und jeder Rang
  einer Stufe hat einen eigenen Abschnitt (`QLV0` für die gröbsten Stufen aller Netze, ...), so dass ein späterer Leser (L3) nur die
  groben auspacken kann. Platz für Cluster: der Abschnitt `QCLU` ist vorgemerkt, wird nicht geschrieben und vom Leser übersprungen.
  Geprüft in gametest `cellv3` (genau Bit für Bit, quantisiert gleich den Werten der Version 2, jede Kürzung, jedes gekippte Bit,
  gefälschte Abschnitte, Bänder zu wenig oder zu viel, die Versionen).
- **Die Lader darauf (P3)**: `game2 --modell-fertig` schreibt die Gruppen der Fahrzeuge, Wracks und des Anhängers als `fertig.cell`
  (Zstandard 19) statt `fertig.bin`; ein Modell eines älteren Bakes, dessen glTF nur noch seine Werkstoffe hat, bekommt seine
  `fertig.bin` umgeschrieben. Der `Lader` liest die Datei auf seinem Thread und macht jede Stufe aus den Ecken der vollen Stufe
  (`MeshLevel::mesh`): Auf die Grafikkarte gehen dieselben Ecken und Dreiecke wie vorher, nur die Ecken der vollen Stufe in anderer
  Reihenfolge. Eine `fertig.bin` lädt weiter (geprüft mit dem alten Bake), `--fertig-bin` schreibt noch eine. `munster.py` löscht die
  `fertig.bin` nach dem Schreiben; `munster.py --netze` stellt einen Bake von vorher in einer Minute um. Alle 4 186 Stufen der 81
  Modelle fanden jede ihrer Ecken Bit für Bit in der vollen Stufe (keine Ecke musste angehängt werden).
- **Schnellere Entpacker (P5)** in `lib/compress`, ohne `unsafe` wie bisher: Zstandard liest die Bits aus einem 64-Bit-Register, das
  nur alle paar Werte nachgeladen wird (einmal je Sequenz statt bei jedem Wert), die vier Huffman-Ströme der Literale nebeneinander mit
  einer Tabelle von 2^11 Einträgen (ohne Prüfung des Index), die Ausgabe eines Blocks an Ort und Stelle in Stücken von 16 Byte (kurze
  Abstände erst Byte für Byte bis zu einem Vielfachen von 16); LZ4 ebenso. Was ausgepackt wird, ist Byte für Byte dasselbe, und
  jede Eingabe, die vorher abgelehnt wurde, wird es weiter.

**Auf der Platte** (Munster, `du`):

| | vorher (Basis, P1 + P4) | P2 + P3 |
| --- | ---: | ---: |
| Munster | 1,24 GB, 1 921 Dateien | **0,52 GB** (−58 %), 1 920 Dateien |
| davon Fahrzeuge, Wracks, Anhänger (81 Modelle) | 884,0 MB `fertig.bin` | **164,5 MB** `fertig.cell` (5,4-mal kleiner) |

Quantisiert wie Version 2 (Positionen auf Bruchteile eines Millimeters, Normalen 16 Bit) wäre `fertig.cell` nach dem Prototyp rund 40 %
kleiner (Munster etwa 0,46 GB); das ändert aber Kanten und Schattierung um einzelne Stufen und die Dreiecke, an denen Treffer
gesucht werden. Darum genau; quantisiert ist eine Zeile in `fertig3_bytes` (`LevelOptions::exact`), falls der Nutzer es will.

**Weitere Netze, nicht umgestellt**: die Modelle der Stadt (Werkstatt, Figur, 18 des Verkehrs) liegen als glTF mit 40 MB Netzen da;
v3 machte sie etwa 5- bis 8-mal kleiner (rund 35 MB weniger von 0,65 GB), aber Figuren mit Skelett und Gewichten bräuchten v3 mit
Gelenken: nicht einfach, nicht gemacht. Die Waffen (9 glTF, 2,5 MB) lohnen nicht. Die Fernbilder der Bäume (`fern.bin`, 7 × 4,6 MB)
sind Bilder, keine Netze; mit Zstandard würden sie etwa 25 MB kleiner (nicht gemacht).

**Die Entpacker** (`coretest --zstd bench LEVEL DATEI..`: jede Datei mit unserem Packer gepackt, dann auf einem Thread wieder und wieder
entpackt, das beste von mindestens drei Malen; altes und neues Programm abwechselnd, je drei bzw. zwei Läufe, Median; der Rechner war
dabei von anderen Sitzungen belastet, 40 bis 50 % CPU, die Zahlen streuen um ±20 %):

| Satz | Zstandard vorher | nachher | LZ4 vorher | nachher |
| --- | ---: | ---: | ---: | ---: |
| 16 Texturen (BC7) und 2 `fertig.bin` von Munster, 35 MB, Stufe 19 | 223 MB/s | **377 MB/s** (1,7×) | 374 MB/s | **984 MB/s** (2,6×) |
| die 4 größten Zellen der Stadt (ihre Abschnitte), 22 MB, Stufe 3 | 248 MB/s | **392 MB/s** (1,6×) | 464 MB/s | **1 040 MB/s** (2,2×) |

LZ4 ist mehr als doppelt so schnell, **Zstandard 1,6- bis 1,7-mal, nicht doppelt**: Was fehlt, sind die Huffman-Tabelle für zwei
Zeichen auf einmal (wie zstd's eigener Decoder) und das Auspacken der Literale ohne die Zwischenkopie; beides nicht mehr gemacht.
Geprüft: coretest `compress` (476) und `stream` (631), gametest `cells`, `cells2`, `cellv3`, `cells3`; die Fuzzer von
`tools/net_fuzz.py` für `zstd`, `lz4` und die Ströme liefen nicht: `tools/net_fuzz.py` baut in WSL, und dort gibt es kein `cargo` (offen).

**Laden, warm** (Release, altes und neues Programm abwechselnd, je drei Läufe, Median; der Rechner von anderen Sitzungen belastet,
darum alle Zeiten länger als in „Platte, Teil 1“; `laden.txt`):

| | vorher | nachher |
| --- | ---: | ---: |
| Munster bereit (`--munster-bilder --nur 01_heide`) | 5,4 s (CPU 20,5 s) | **5,0 s** (CPU 19,8 s) |
| davon die Fahrzeuge und Wracks | 1,4 s | 1,5 s |
| Stadt geladen am Markt (`--speicher`) | 2,58 s (CPU 11,3 s) | 2,62 s (**CPU 10,6 s**) |

Munster lädt gleich schnell bis etwas schneller, obwohl es die Netze jetzt entpackt statt nur kopiert (0,16 statt 0,88 GB zu lesen,
das Entpacken auf den Threads des Laders); die Stadt braucht 0,7 bis 1,2 s weniger CPU, die Wanduhr liegt im Rauschen. Ob die Stadt
damit wieder unter den 1,8 bis 1,9 s von vor Teil 1 liegt, ließ sich unter dieser Last nicht zeigen (das alte Programm brauchte
heute selbst 2,6 s). Kalt (am Datei-Cache vorbei) ist nicht gemessen; Munster liest 0,72 GB weniger. **Auf der Grafikkarte**: gleich,
dieselben 8 759 140 Dreiecke und 635,5 MB Texturen der Fahrzeuge (die Netze sind dieselben Ecken).

**Der Beweis, dass sich das Bild nicht ändert** (Bilder in `Documents\JFLib-wip-archiv\l2-netz\bilder`, die Vergleiche daneben):

- **Munster**, `game2 --munster-bilder` (270 Bilder), das alte Programm auf dem alten Bake gegen das neue auf dem umgestellten:
  **243 Byte für Byte gleich**, 27 an 1 bis 31 Pixeln um höchstens 17 Stufen anders (die zweiten Läufe); der erste Lauf des neuen
  gegen den zweiten des alten: 248 gleich, 22 an 1 bis 12 Pixeln um höchstens 6. Das ist das Rauschen des Renderers: Zwei Läufe des
  alten Programms unterscheiden sich ebenso (247 gleich, 23 an 1 bis 12 Pixeln um höchstens 5), und die Bilder mit den meisten
  Pixeln (`anhaenger_kurve`: 16 Pixel um 17 Stufen) unterscheiden sich genauso zwischen den beiden Läufen des neuen Programms.
- **Die Stadt**, `game2 --ansichten` (32 Bilder; sie liest ihre Texturen und Zellen mit den neuen Entpackern): **alle 32 Byte für
  Byte gleich** (zweite Läufe).
- **Die Netze selbst**: Alle 81 `fertig.cell` haben zusammen 11 343 621 Ecken in der vollen Stufe und 4 186 Stufen, genau so viele wie
  die `fertig.bin`; die Rundreise ist in `cellv3` Bit für Bit geprüft.
- `game2 --sums` mit der Stadt: `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `welt=c403816dac1bf0a1`,
  `werkbank=7ebf31e3e8d20e67`, wie vorher. Eine alte `fertig.bin` lädt mit dem neuen Programm, `01_heide` Byte für Byte wie vorher.

**Nicht gemacht, offen.**

- Munster ist nicht von Grund auf gebacken, sondern mit `munster.py --netze` umgestellt (die Zeit reichte nicht für die 30 Minuten
  neben den Prüfungen). `fertig_schreiben` bekommt beim Backen dieselben Gruppen, die die `fertig.bin` hielt (sie sind ihre Bits),
  also dieselbe Datei; der Weg über `munster.py` ohne `--netze` ist aber nicht gelaufen.
- Zstandard nicht doppelt so schnell (oben). Ein Kodierer in modeltool gibt es nicht: Er liegt in `lib/game`
  (`LeveledCell::encode`) wie der der Version 2, `game2 --modell-fertig` ruft ihn, weil dort die Gruppen und Stufen gerechnet werden.
- Die Netze der Stadt (glTF der Werkstatt, Figur, Fahrzeuge) und die Fernbilder der Bäume sind nicht umgestellt (oben).

**Nachtrag (21.12.2026): Zstandard weiter, ein Lauf mit beschädigten Daten.** Die Netze bleiben genau (Entscheidung). Am Decoder
dazugekommen:

- Die Bitleser holten ihre acht Bytes einzeln, jedes mit eigener Prüfung (der Compiler legte sie nicht zusammen); jetzt ein Laden
  (`first_chunk`). Ebenso xxHash64, das die Prüfsumme jedes Rahmens rechnet: 2 bis 3 GB/s → 19 GB/s.
- Huffman mit **zwei Zeichen je Blick** in eine Tabelle von 2^11 Einträgen (wo das zweite nicht mehr in die 11 Bit passt, eines),
  die vier Ströme paarweise nebeneinander (vier auf einmal hielten mehr Werte, als die Register fassen).
- Die Sequenzen: die Tabellen je Block mit Basiswert und Zusatzbits in jedem Eintrag (ein Blick statt drei), der Bitleser und die
  Ausgabe als Werte der Schleife statt über Zeiger, lange Treffer als `copy_within` in Stücken, die ihre Quelle nicht überlappen.
- Rohe Literale werden nicht mehr umkopiert, sondern dort gelesen, wo sie im Block stehen.

Gemessen wie oben (`coretest --zstd bench`, das Release-Programm, Wanduhr, altes und neues abwechselnd, je drei Läufe, Median):

| Satz | Zstandard vorher (Basis) | nachher | LZ4 vorher | nachher |
| --- | ---: | ---: | ---: | ---: |
| Munster, Stufe 19 (16 Texturen, 2 `fertig.bin`) | 345 MB/s | **691 MB/s (2,0×)** | 569 MB/s | **1 152 MB/s (2,0×)** |
| Stadt, Stufe 3 (die 4 größten Zellen) | 337 MB/s | **667 MB/s (1,98×)** | 596 MB/s | **1 194 MB/s (2,0×)** |

Gegenprobe außerhalb des Spiels (dieselben Quellen in einem eigenen kleinen Programm mit dem Speicher von Windows statt dem der
Bibliothek, gezählt in Takten des Threads statt Wanduhr): Zstandard 1,6× (Stufe 19) und 1,5× (Stufe 3), LZ4 gleich schnell wie vorher. Ein
Teil des Gewinns im Spiel kommt also daher, dass die Ausgabe nicht mehr Stück für Stück wächst (die Bibliothek kopiert beim Wachsen
um); die Zeiten im Spiel sind die mit seinem eigenen Speicher.

**Laden** (warm, abwechselnd, je drei Läufe, Median): die Stadt „geladen am Markt“ **2,41 → 1,95 s** (CPU 10,2 → 8,0 s; das ist wieder
im Bereich von vor Teil 1, 1,77 bis 1,93 s, unter der Last dieses Abends gemessen); Munster „bereit nach“ 4,5 → 4,6 s, die Fahrzeuge
1,0 → 1,3 s: das Auspacken der 165 MB `fertig.cell` kostet etwas mehr als das Kopieren der 884 MB `fertig.bin`, Munster lädt also
gleich schnell, nicht schneller.

**Bilder**: die Stadt (`--ansichten`, 32): im ersten Lauf **alle 32 Byte für Byte gleich** mit den alten, im zweiten 28, vier an 2 bis 77
Pixeln um höchstens 4 Stufen anders (zwei Läufe des alten Programms: zwei an 473 und 1 128 Pixeln). Munster: 15 Namen
(`01_heide`, `03_hof`, `05_heliport`, `06_bahn`, `11_dorf`, `fahr_ka_52`, `fahr_leopard`, `fahr_leopard_platz1`, `fahr_t_90m`,
`krater_bombe_luft`, `jet_platz_vorfeld`, `jet_ende_wrack`, `schlacht_2`, `anhaenger_kurve`, `fahr_gtk_boxer_heck`; `--nur` macht
daraus 23 Bilder, die letzten vier Namen keines). Eine Auswahl mit `--nur` ist mit dem ganzen Satz nicht vergleichbar (der Zustand
der Szene hängt an den Bildern davor), darum dieselbe Auswahl mit dem alten Programm: **21 Byte für Byte gleich**, 2 an 4 und 14
Pixeln um höchstens 6 Stufen anders; das alte Programm gegen sich selbst: 20 gleich, 3 an 5 bis 16 Pixeln um höchstens 9.

**Beschädigte Daten** (`coretest --zstd fuzz`, `apps/coretest/src/lzfuzz.rs`): echte Rahmen (Stücke der Proben von `lz.rs` und
der Dateien oben, Zstandard in den Stufen 1, 3, 9 und 19, LZ4-Blöcke und -Rahmen) mit gekippten Bits, überschriebenen,
eingefügten und entfernten Bytes, abgeschnitten, aus zwei Rahmen zusammengesetzt; jeder durch den Decoder in einem Stück mit
Grenze und durch den Strom-Decoder (`zstd::Decoder`, `lz4::FrameDecoder`) in Stücken von 1 bis 7 Byte oder bis 64 KiB. Schlecht wäre
eine Panik, mehr Ausgabe als die Grenze, ein Strom-Decoder, der nicht weiterkommt, oder einer, der einen Rahmen mit anderen
Bytes beendet als der Decoder in einem Stück. **2,5 Millionen Fälle mit Überlaufprüfung und Debug-Assertions** (die Quellen in
einem eigenen kleinen Programm mit eigenem Zielordner gebaut, nichts am Profil der Bibliothek geändert): keiner schlecht, keine Panik; 300 000
Fälle mit dem Release-Programm: ebenso. Die Gruppe `compress` läuft 3 000 Fälle mit (die ganze Gruppe 3,6 s).

**Werkzeuge**: `python apps/game2/tools/munster.py --netze [--aus DIR]`, `game2 --modell-fertig NAME [--fertig-bin]`, `coretest --zstd bench
LEVEL DATEI..`, `coretest --zstd fuzz N [SAAT] [DATEI..]`. Messdaten, Vergleiche und Skripte: `Documents\JFLib-wip-archiv\l2-netz` (`vergleich.py`, `mess.py`, `korpus.py`,
`nvsum.py`, `proto_size.py`, `vergleich_*.txt`, `rauschen_*.txt`, `laden.txt`).

## Im Speicher

Agent „laden“, Zweig `claude/l1-laden` (Basis 97caa6049). Gemessen auf dem Hauptrechner (Ryzen 5 3600, RTX 2070 SUPER mit 8 GB,
Windows 11), Release, offscreen, 1920 × 1080. Auf der Maschine bauten und testeten zwei andere Agenten und eine andere Sitzung; die
GPU war geteilt (`nvidia-smi` zeigte 2,6 bis 3,4 GB belegt und 7 bis 41 % Last durch andere). Speicherzahlen hängen davon kaum ab,
Zeiten schon: Ladezeiten sind unter dieser Last gemessen. Bilder und Rohdaten: `C:\Users\jakob\Documents\JFLib-wip-archiv\l1-laden\`.

### Kurz

- **Private Bytes unter Windows sind eigener Speicher plus der ganze Grafikspeicher** (gemessen: Windows legt für jede Zuteilung auf
  der GPU eine Rückfallfläche in den Adressraum des Prozesses). In der Stadt sind von 2,5 bis 3,0 GB privat 2,0 bis 2,3 GB die GPU
  und 0,25 bis 0,9 GB der eigene Heap. Das Ziel 1,5 GB heißt also: GPU und Heap zusammen. Vorschlag: zwei Ziele (Frage 1).
- **Munster hält 2,75 GB auf der GPU, davon rund 1,5 GB, was es nie zeichnet**: die Wracks (600 MB Netze, 175 MB Texturen), Werkstatt,
  Auto und Werkbank der Stadt, leeren Platz in Pools und Arrays. Und die Texturen aller 25 Fahrzeuge in voller Größe (530 MB).
- **Prototyp Mip-Strom** (Texturen der Fahrzeuge nur so groß, wie der Bildschirm sie braucht): 26 bis 39 MB statt 530 MB, kein
  sichtbares Nachladen zu Fuß, im Auto und nach einem Sprung (höchstens 0,001 % der Pixel um mehr als 8 von 255 anders).
- **Prototyp „schlank“** (ohne das, was Munster nie zeichnet) **mit Mip-Strom: Munster mit 0,98 GB auf der GPU und 1,44 bis 1,49 GB
  privat statt 2,77 und 3,3 bis 3,5 GB, geladen in 5,4 statt 9 bis 22 s** (unter Last). Beides braucht kein neues System; es ist
  der erste Schritt der Umsetzung (R1, R2).
- **Der Heap der Stadt wächst beim Gehen von 0,25 auf 0,8 GB** und sinkt nicht wieder; die Zellen sind es nicht. Ursache offen (die
  Allokation behält kleine Blöcke, oder Caches je Zelle).
- **Entwurf**: eine Residenz für alles (Zellen, Modelle, Texturen, Netze) mit einer Prioritätsliste, festen Pools nach einem Budget je
  Qualitätsklasse und der kleinsten Stufe von allem als Grundstufe. Neun Stücke, zusammen rund 35 bis 48 Agent-Stunden.

### Wie Windows zählt: private Bytes sind eigener Speicher plus Grafikspeicher

Das Ziel „höchstens 1,5 GB private Bytes“ kann die Stadt mit 1,9 GB auf der Grafikkarte nicht erreichen, und das liegt nicht an
einem Fehler: **Windows rechnet jede Zuteilung auf der Grafikkarte dem Prozess als private Bytes an.** Gemessen mit dem neuen
Werkzeug `tools/proc_memory.py`, das einen Prozess von außen abtastet (Seiten seines Adressraums nach Art, die Zähler „GPU Process
Memory“ von Windows) und jede Zeile, die das Programm ausgibt, mit dem Stand in diesem Augenblick versieht:

| Stadt, Stehen am Markt | MB |
| --- | --- |
| private Bytes (Commit des Prozesses, „Zugesicherte Größe“ im Task-Manager) | 2 524 |
| davon Seiten mit Lesen/Schreiben: der Heap des Spiels, der Treiber, Stapel | 245 |
| davon Seiten, die *write-combined* eingeblendet sind | 2 264 |
| Grafikkarte laut Windows (GPU Process Memory, Total Committed) | 2 019 |
| Grafikkarte laut lib/gpu (alle Blöcke, `memory_reserved`) | 1 964 |
| Arbeitsspeicher (Working Set) | 638 |

Die write-combined Seiten folgen dem Grafikspeicher in jedem Abschnitt des Ladens und des Spiels (Abstand 0 bis 250 MB, in Munster
2 832 gegen 2 817 MB): Der Videospeicher-Manager von Windows (WDDM) hält für jede Zuteilung eine Rückfallfläche im Adressraum des
Prozesses bereit, damit er sie bei Not in den Hauptspeicher auslagern kann. Sie kostet Commit (Hauptspeicher plus Auslagerungsdatei
als Zusage), aber keinen Arbeitsspeicher, solange nichts ausgelagert wird: Der Arbeitsspeicher bleibt bei 0,6 bis 1,1 GB. Microsoft
schreibt das nirgends so deutlich; der DirectX-Blog sagt, Videospeicher sei „nur durch das gesamte Commit-Limit des Systems
begrenzt“, und eine Messung im NVIDIA-Forum fand dasselbe für D3D12 (Quellen unten). Auf anderen Treibern unter Windows (AMD, Intel)
ist es nicht gemessen; Linux, macOS und Android zählen Grafikspeicher nicht so.

**Folge für die Ziele.** „Private Bytes“ sind unter Windows die Summe aus eigenem Speicher und Grafikspeicher. Ich schlage vor, zwei
Ziele getrennt zu führen: den **eigenen Speicher** (Heap, gemessen als Seiten mit Lesen/Schreiben) und den **Grafikspeicher**
(Budget je Klasse, unten). 1,5 GB private Bytes hieße sonst z. B. 0,3 GB Heap und 1,2 GB GPU.

### Was heute ist

**Die Stadt** (`game2 --bench --bench-teil stadt`, mit Leuten, Verkehr und Bahn; Höchstwerte je Teil, Median in Klammern):

| | Stehen am Markt | Gehen (90 s) | Fahren (93 s) |
| --- | --- | --- | --- |
| Arbeitsspeicher | 698 (638) | 962 (883) | 1 109 (979) |
| private Bytes | 2 578 (2 524) | 2 978 (2 883) | 3 045 (2 926) |
| eigener Heap (Lesen/Schreiben) | 245 (245) | 862 (768) | 943 (818) |
| Grafikkarte (Windows) | 1 948 | 2 007 | 2 024 |
| darin Texturen / Netze in ihrem Platz (render3d) | 973 / 454 in 576 | 973 / 557 in 624 | 973 / 563 in 624 |
| beim Laden davor, höchstens: Heap / private Bytes | 1 346 / 3 317 | 1 295 / 3 631 | 923 / 2 958 |

**Woher die privaten Bytes der Stadt kommen** (die Frage aus der Grundlagenrunde): 2,0 bis 2,3 GB sind die Rückfallfläche des
Grafikspeichers (oben), davon 973 MB Texturen, 450 bis 560 MB Netze in 576 bis 624 MB Platz, rund 450 MB Ziele, Schatten und Listen
und 80 bis 100 MB Speicher, den die CPU beschreibt (Upload-Puffer, `memory_reserved_host`, neu). Staging, das bleibt, ist es also
nicht (der vermutete Grund): Der Upload-Ring von lib/gpu gibt große Puffer nach einer Sekunde zurück. Der Rest ist der eigene Heap, und
der **wächst beim Gehen von 245 auf 815 MB** (`--speicher-zeilen`, alle 10 s), mit Leuten und Verkehr wie ohne (202 → 778 MB): in
Stufen, jedes Mal, wenn Stücke kommen, und er sinkt nicht wieder. Die Zellen, die die Streamer halten, sind es nicht (nah 5 bis 60 MB,
die Kollision der ganzen Stadt 63 MB, fern 0, nichts wartet). Zwei Verdächtige, nicht mehr getrennt gemessen: die Allokation von
lib/rt gibt kleine Blöcke (bis 2 KB) nie an das System zurück und hält bis 32 MB mittlerer Läufe; was beim Entpacken einer Zelle
in vielen kleinen Stücken entsteht, bleibt also als freie Liste liegen. Und was lib/games `Assets` und die `CellScene` je Zelle
behalten (Stufen, Texturdateien bis zum Hochladen). Ein Zähler je Größenklasse in lib/rt (additiv, nur auf Wunsch) würde es klären.

**Munster** (`game2 --speicher --uebungsplatz`, neu): alles wird beim Start geladen und bleibt, nichts kommt oder geht. An jedem Ort
(Heide, Fahrt über die Heide, Hof, über dem Hof, in der Luft, im Gefecht mit zwei zerstörten Fahrzeugen) dieselben Zahlen:

| Munster | MB |
| --- | --- |
| Arbeitsspeicher | 500 bis 1 050 (je nach Lauf) |
| private Bytes | 3 250 bis 3 483 |
| eigener Heap | 416 bis 444 |
| Grafikkarte (Windows) | 2 740 dediziert, 75 bis 90 geteilt |
| Grafikkarte (lib/gpu, alle Blöcke) | 2 749 bis 2 804, davon für die CPU sichtbar 45 (296 gleich nach dem Laden) |
| Texturen: Arrays / Inhalt | 1 132 / rund 800 (1 564 Texturen) |
| Netze: belegt / Platz | 868 / 1 167 |
| Rest (Ziele, Schatten, Gelände, Pflanzen, Rauch, Listen) | rund 450 |

Was beim Laden dazukommt (Zeilen `#` von `--speicher`, render3d zählt):

| nach | Texturen (Arrays) | Netze (belegt) | was |
| --- | --- | --- | --- |
| Werkstatt | 57 (134 MB) | 1 MB | die Werkstatt der Stadt; dazu reserviert Munster den Netzplatz der Stadt (576 MB) |
| Figuren, Wagen | 133 (268 MB) | 12 MB | die Figur (gebraucht: die Besatzungen) und das Auto der Stadt (nicht gebraucht) |
| Werkbank | 142 (273 MB) | 19 MB | die Geräte der Werkbank (nicht gebraucht) |
| Fahrzeuge | 1 378 (1 043 MB) | 817 MB | 25 Arten mit je zwei Wracks, 81 Modelle, 8,8 Mio. Dreiecke; Texturen 531 MB Inhalt |
| davon die Wracks | | **599 MB** | und 175 MB Texturen: drei Viertel der Netze der Fahrzeuge |
| Übungsplatz | 1 564 (1 133 MB) | 869 MB | Boden, weites Land, 21 611 Bäume, Bauten, Kraut (54 MB Texturen) |

**Was Munster hält und nie zeichnet**, solange nichts zerstört ist: die Wracks (599 MB Netze, 175 MB Texturen), die Werkstatt, das
Auto und die Werkbank der Stadt (rund 140 MB Texturen, 18 MB Netze), leeren Platz in den Netz-Pools (300 MB: der Platz der Stadt
wird reserviert, dann verdoppelt) und in den Textur-Arrays (rund 330 MB: Arrays wachsen auf die nächste Zweierpotenz an Ebenen, in
Munster ist nichts vorher reserviert). Zusammen rund 1,5 GB der 2,75 GB. Dazu die Texturen der 25 Fahrzeuge in voller Größe, auch
wenn alle 500 m weit weg stehen (531 MB).

**Laden.** Munster: 9,0 bis 22,4 s bis zum Ende des Ladens (16 bis 19 s CPU, fünf Läufe unter der wechselnden Last der anderen);
davon Gelände 0,5 s, Fahrzeuge 2,9 bis 7,9 s, Übungsplatz 2,6 bis 4,0 s (Bäume 1,5 s, Bauten 1,0 s, Kraut 0,8 s im ruhigsten Lauf). Die Stadt am Markt: 1,2 bis 1,8 s mit den
Dateien im Cache, beim allerersten Lauf nach dem Kopieren 13 s. Beim Laden der Stadt steigt der Heap kurz auf 1,3 GB (die Zellen
werden auf mehreren Fäden entpackt, während der Hauptfaden hochlädt) und die privaten Bytes auf 3,3 bis 3,8 GB.

**Was das Laden tut und was warten könnte.** Munster rechnet das Gelände (0,5 s auf allen Kernen), liest 81 Modelle zu dritt und lädt
sie hoch (heute 2,9 bis 7,9 s; zwei Drittel der Modelle sind Wracks, drei Viertel der Netze gehören ihnen), baut das weite Land, die Bäume mit
ihren Impostoren, die Bauten und das Kraut (zusammen 3,7 s). Vor dem ersten Bild nötig sind Gelände, Kollision, die Grundstufen der
Modelle in Sichtweite und die Bäume als Impostoren; die großen Mip-Stufen, feine Detailstufen ferner Fahrzeuge und alle Wracks können
danach kommen. „Schlank“ mit Mip-Strom zeigt, was das bringt: 5,4 s statt 9 bis 22 s. Die Stadt lädt am Markt in 1,2 bis 1,8 s, das
ist schon gut; ihre Spitze beim Laden (Heap 1,3 GB, privat 3,3 bis 3,8 GB) käme mit einer Grenze für gleichzeitig entpackte Bytes
herunter.

### Wie andere es machen

- **Unreal: Texturen nach Mip-Stufe, aus UV-Dichte und Bildschirmgröße.** Der Streamer rechnet für jede Textur die Auflösung,
  die ihre sichtbaren Meshes brauchen; die UV-Dichte wird je Material berechnet, nicht je Mesh. Alles liegt in einem Pool fester
  Größe (`r.Streaming.PoolSize`); passt „Wanted Mips = Visible + Hidden + Forced“ nicht hinein, bekommen einige Texturen weniger
  als nötig, Sichtbares geht vor. Verdecktes bekommt eine Stufe weniger. Geometrie streamt Nanite in Seiten nach Bedarf, Texturen
  wahlweise als *Streaming Virtual Texturing* (Kacheln, die die GPU anfordert, ein Cache auf der GPU; „reaktiv“, daher Nachladen im
  Bild möglich).
- **Unity: Mipmap-Streaming** mit einem Speicherbudget für alle Texturen. Die nötige Stufe kommt aus den Meshes, die eine Textur
  zeigen, ihren UVs und der Kamera; nutzen mehrere Objekte eine Textur, gilt die größte Anforderung. Reicht das Budget nicht, lädt
  Unity für einige Texturen kleinere Stufen; „Max Level Reduction“ ist die kleinste Stufe, die immer da ist (und die beim Start
  geladen wird) — sie darf das Budget überschreiten.
- **Godot** hat seit 4.8 dev 5 (2026) Mip-Streaming als Experiment: Der Fragment-Shader schreibt, welche Stufe er braucht, die CPU
  liest das ab und zu zurück; was niemand anfordert, wird allmählich kleiner; Budget aus (512 MB, wenn an). Netze streamt Godot
  nicht.
- **id Tech 5 (Rage): virtuelle Texturen mit Rückmeldung der GPU.** Ein eigener Durchgang in etwa einem Zehntel der Auflösung
  schreibt je Pixel Seite, Stufe und Textur; die CPU wertet ihn ein Bild später aus und lädt Seiten nach Priorität (je weiter die
  gewünschte Stufe von der vorhandenen, desto dringender). Wird der Cache zu voll, erhöht sie den Bias für die Rückmeldung
  (Hochwasser-/Niedrigwassermarke): weniger Detail, aber kein Flattern. id Tech 7 (Doom Eternal) ist davon wieder abgegangen
  und streamt ganze Bilder nach Mip-Stufen (aus zweiter Hand; den Vortrag konnte ich nicht lesen).
- **Dünn besetzte (sparse) Texturen** wären der Weg, nur einen Teil der Stufen einer Textur zu halten: Vulkan
  `sparseResidencyImage2D` (auf Android nur rund 35 % der gemeldeten Geräte, auf allen 48 %), D3D12 Tiled Resources mit Sampler
  Feedback, Metal ab Apple-GPU-Familie 6 (A13). **WebGPU hat nichts davon** (gpuweb #455, seit 2019 offen, nichts geplant). Für
  uns heißt das: Residenz ganzer Mip-Ketten, in allen Wegen gleich, nicht Kacheln.
- **KTX2 ist für Streaming gebaut:** Die Stufen liegen von der kleinsten zur größten in der Datei, jede mit Versatz und Länge im
  Index, und eine Superkompression gilt je Stufe für sich, „um Streaming und wahlfreien Zugriff zu erlauben“. Man kann also die
  kleinen Stufen zuerst lesen und die großen später, ohne die Datei ganz zu lesen.
- **Budgets:** `VK_EXT_memory_budget` gibt je Heap ein Budget und den eigenen Verbrauch (ein Richtwert, der sich mit anderen
  Programmen ändert; empfohlen: jedes Bild abfragen, bei Überschreitung Mip-Stufen senken). DXGI `QueryVideoMemoryInfo` ebenso;
  wer darüber liegt, wird laut Microsoft zeitweise angehalten und ausgelagert. Apple: `os_proc_available_memory()` sagt, wie viel
  eine App noch darf (iOS beendet sie darüber). Android: kein offizielles Budget für Grafikspeicher (geteilter Hauptspeicher),
  `onTrimMemory` warnt. Der Browser sagt gar nichts über Speicher; WebGPU garantiert 256 MB je Puffer und 128 MB je Bindung.

### Prototyp 1: Mip-Strom (Texturen nur so groß, wie der Bildschirm sie braucht)

`game2 --mip-strom` (`fuhrpark.rs`, `MipStrom`; nur die Fahrzeuge von Munster, alles andere wie bisher). Jede Textur der Fahrzeuge
geht beim Laden mit 128 Texeln hoch (die Stufen ab 128 aus ihrer KTX2-Datei). Beim Laden der Modelle rechnet der Fuhrpark je
Material die UV-Dichte seiner Netze (Wurzel aus UV-Fläche durch Fläche im Raum). Jedes Bild wünscht sich jede Textur eines
Fahrzeugs `Pixel je Meter in der Entfernung des nächsten Punkts seiner Kugel / UV-Dichte`, auf eine Zweierpotenz aufgerundet,
höchstens die heutige Größe (512 oder 1024). Ist der Wunsch größer als das, was da ist, liest ein Faden die Datei (höchstens vier
zugleich), der Hauptfaden lädt die neue Kette hoch (höchstens 6 MB je Bild), setzt jedes Material, das die alte Textur nennt, neu und
entfernt die alte. Kleiner wird sie, wenn sie 2 s lang nur die Hälfte braucht. render3d bleibt unverändert: es geht mit
`add_texture_levels`, `set_material_desc`, `remove_texture`.

Gemessen mit `game2 --speicher --uebungsplatz --fahrt DIR` (neu): drei Wege zu den Fahrzeugen am Hof, zu Fuß (1,5 m/s von 36 auf
6 m), mit dem Auto (12 m/s von 257 m heran) und ein Sprung aus 780 m auf 7 m vor einen Kampfpanzer; jedes 15. Bild (beim Sprung jedes
4.) in halber Auflösung, verglichen mit demselben Weg ohne Mip-Strom (`apps/game2/tools/mipvergleich.py`). Zwei Läufe ohne Mip-Strom
sind untereinander Pixel für Pixel gleich (höchstens 0,001 % der Pixel um mehr als 8 anders), das Rauschen ist also null.

| Munster | ohne | mit Mip-Strom |
| --- | --- | --- |
| Texturen der Fahrzeuge auf der GPU (ihre Stufen) | 530 MB | **26 MB** fern, **39 MB** am Ende der Wege |
| Textur-Arrays | 1 132 MB | 354 bis 377 MB |
| Grafikkarte (lib/gpu, alle Blöcke) nach dem Laden / nach den Wegen | 2 787 / 2 758 MB | 1 692 / 1 996 MB |
| private Bytes nach dem Laden / nach den Wegen | 3 212 / 3 305 bis 3 348 MB | 2 262 / 2 546 MB |
| Fahrzeuge geladen in (unter Last, drei Läufe im Wechsel) | 7,3 und 7,9 s | 2,5 s |
| Pixel um mehr als 8 anders, zu Fuß / mit dem Auto / nach dem Sprung | | 0,001 % / 0,001 % / 0 % (höchstens) |
| nach dem Sprung: bis alles in voller Größe da ist | | 6 Bilder (0,1 s), im zweiten Bild danach höchstens 6 von 255 anders |
| hochgeladen über alle drei Wege | | 110-mal größer, 52-mal kleiner, 37 MB |

Kein Bild zeigt ein Nachladen (Bögen `mip_gehen.png`, `mip_fahren.png`, `mip_sprung.png`: oben ohne, Mitte mit, unten der Unterschied
vierfach). Dass schon das zweite Bild nach dem Sprung fast gleich aussieht, liegt auch am Stil: Die Texturen der Spielzeug-Fahrzeuge
tragen wenig feines Detail, zeitliche Kantenglättung mittelt den Rest. Zur Gegenprobe derselbe Weg mit `--mip-grundstufe` (nie
größer als 128): 7 m vor dem Panzer sind dann 0,25 % der Pixel um mehr als 8 anders (höchstens 31 von 255), die Ränder der Tarnflecken
und die Nummer am Turm sind sichtbar weicher (`grundstufe_ausschnitt.png`: oben ohne und mit Mip-Strom, unten nur die Grundstufe und
der Unterschied achtfach). Die großen Stufen werden nah also gebraucht, und der Mip-Strom bringt sie rechtzeitig.

Was der Prototyp nicht kann und die Umsetzung braucht: Er liest die Datei ganz und wirft die großen Stufen weg (KTX2 erlaubt, nur
die gewünschten Bytes zu lesen); er sieht beim Wechsel alle Materialien durch (bei 647 Materialien unmerklich, bei Tausenden nicht);
er streamt nur die Fahrzeuge, nicht Bäume, Bauten, Figuren und die Stadt; er kennt kein Budget, nur Wünsche (über 1 200 Texturen
reicht das hier, weil nie viele Fahrzeuge zugleich nah sind; in einem Gefecht, in dem 20 Fahrzeuge nah stehen, wären es bis
zu 20 × 15 MB). Die Textur-Arrays bleiben, wie sie sind: Was größer wird, kommt in ein anderes Array, das wächst (354 → 377 MB).

### Prototyp 2: was doppelt oder unnötig gehalten wird

**Kopien auf der CPU nach dem Hochladen** gibt es kaum noch: render3d behält keine Kopie eines Netzes oder einer Textur, die Zellen
geben ihre Netze nach dem Hochladen frei (seit S31), Munster wirft das gelesene Modell nach dem Hochladen weg bis auf die Dreiecke
für Treffer. Der Heap von Munster (416 bis 444 MB) ist Gelände, Erde, Bäume, Kollision und das Spiel. **Staging, das bleibt**, ist
klein: lib/gpu hält nach dem Laden kurz 280 bis 300 MB Upload-Puffer (große Uploads bekommen je einen eigenen), eine Sekunde später
noch 45 MB (Munster) oder 80 bis 100 MB (Stadt, wo laufend Stücke kommen). Was viel ausmacht, ist **was gehalten und nie gezeichnet
wird**. `game2 --schlank` (Prototyp) lässt es in Munster weg: die Wracks (das Spiel würde sie beim Zerstören lesen; im Prototyp bleibt
ein zerstörtes Fahrzeug, wie es ist), Werkstatt, Auto und Werkbank der Stadt, und reserviert keinen Netzplatz für die Stadt.

| Munster, `--speicher --uebungsplatz` | heute | schlank | schlank + Mip-Strom |
| --- | --- | --- | --- |
| Grafikkarte (lib/gpu, alle Blöcke) | 2 766 bis 2 804 MB | 1 419 bis 1 436 MB | **978 bis 987 MB** |
| Textur-Arrays | 1 132 MB | 678 MB | 220 MB |
| Netze in ihrem Platz | 868 in 1 167 MB | 260 in 306 MB | 260 in 306 MB |
| private Bytes | 3 254 bis 3 483 MB | 1 890 bis 1 999 MB | **1 444 bis 1 489 MB** |
| Arbeitsspeicher | 556 bis 838 MB | 521 bis 599 MB | 463 bis 485 MB |
| geladen in (unter Last) | 9,0 bis 22,4 s | 5,2 s | 5,4 s |
| davon die Fahrzeuge | 2,9 bis 7,9 s | 1,1 s | 1,0 s |

Damit erreicht Munster mit allem an das Ziel der Stadt (1,5 GB privat) und passt mit unter 1 GB in das Budget einer 4-GB-Karte der
mittleren Klasse. Noch nicht darin: Arrays und Pools genau reserviert (die Arrays haben in „schlank“ noch 30 % leere Ebenen, die
Pools 15 % leeren Platz), Wracks bei Bedarf statt gar nicht, und der Mip-Strom für Bäume, Bauten und den Boden.

### Entwurf: ein Residenzsystem

Ein System, das für alles entscheidet, was im Speicher und auf der GPU liegt: Zellen der Stadt, Fahrzeuge, Bäume, Figuren, Gebäude,
ihre Texturen und ihre Detailstufen. Heute lädt jeder Teil auf seine eigene Weise (der Streamer der Zellen nach Entfernung, der
Fuhrpark alles beim Start, die Werkbank, die Leute und der Verkehr ebenso), und keiner weiß vom anderen.

**Die Einheit ist eine Stufe einer Ressource.** Eine Textur hat ihre Mip-Ketten ab 128, 256, 512, 1024, 2048 Texeln, ein Netz seine
Detailstufen von grob nach fein, eine Zelle ihre Kollision, ihre Netze und ihren Stellvertreter. Die kleinste Stufe von allem, was
in der Welt ist, bleibt immer da (die *Grundstufe*: in Munster alle Texturen der Fahrzeuge zu 128 Texeln, 26 MB statt 530); alles
darüber kommt und geht. Dünn besetzte Texturen (Kacheln) nicht: WebGPU hat sie nicht, Android meist nicht, und die Mip-Kette ganz
reicht für unsere Welten.

**Wünsche, eine Liste.** Jedes Bild meldet jeder Nutzer, welche Stufe er braucht, mit demselben Maß: Pixel, die ein Texel oder ein
Dreieck auf dem Bildschirm hätte. Für Texturen aus der UV-Dichte (Einheiten je Meter, beim Backen gerechnet) und den Pixeln je Meter
in der Entfernung des Objekts (wie Unreal und Unity, im Prototyp gebaut), für Netze aus der Bildschirmgröße wie render3ds
Detailstufen, für Zellen aus der Entfernung. Die Priorität ist der Fehler, den eine Stufe behebt, je Byte: sichtbar vor verdeckt
(die Bits der Verdeckung kennt render3d schon), nah vor fern, fehlende Stufen vor Vorrat. Eine Rückmeldung der GPU (wie Godot,
id Tech 5) ist ein späterer Schritt für Fälle, in denen die UV-Dichte lügt (Decals, Atlanten).

**Budgets je Klasse, feste Pools.** render3ds Textur-Arrays schrumpfen nicht und wachsen durch Verdoppeln, seine Netz-Pools ebenso.
Das passt zu festen Pools: Beim Start werden Arrays und Pools in der Größe des Budgets reserviert (heute schon `reserve_textures`,
`reserve_meshes`), und das System hält sich darin, statt wachsen zu lassen. Vorschlag (GPU, ohne Ziele des Bildes):

| Klasse | Gerät | Texturen | Netze | zusammen |
| --- | --- | --- | --- | --- |
| Hoch | 8 GB (RTX 2070 SUPER) | 1 200 MB | 800 MB | 2,0 GB |
| Mittel | 4 GB (T500, Iris Xe mit 4 GB geteilt) | 500 MB | 400 MB | 0,9 GB |
| Niedrig / Telefon | Adreno, Mali, 6 bis 8 GB geteilt | 250 MB | 200 MB | 0,45 GB |
| Browser | unbekannt (keine Abfrage) | 250 MB | 200 MB | 0,45 GB |

Wo das Gerät ein Budget nennt (`VK_EXT_memory_budget`, unter Windows dasselbe wie DXGI), senkt das System die Pools, wenn andere
Programme Speicher brauchen; Metal: `recommendedMaxWorkingSetSize`, iOS: `os_proc_available_memory`. Im Browser bleibt nur das feste
Budget und ein Fehler beim Anlegen als Notbremse.

**Verdrängen.** Wird ein Pool voll, geht zuerst, was am längsten nicht gewünscht wurde und am wenigsten Fehler macht, eine Stufe
nach der anderen (aus 1024 wird 512, nicht gleich 128). Nie unter die Grundstufe. Kleiner wird eine Textur erst, wenn sie eine
Weile (im Prototyp 2 s) nur noch die Hälfte braucht: kein Flattern an einer Schwelle. Wie id Tech 5: Ist das Budget dauerhaft zu
knapp, steigt ein Bias für alle Wünsche, statt dass einzelne Texturen hin und her springen.

**Der Fluss** von der Platte zur GPU: Lesefäden lesen nur die Bytes der gewünschten Stufe (der Index von KTX2, der Index der
Pakete), Entpackfäden entpacken (LZ4, Zstandard; für Telefone später Basis-Universal nach ASTC oder ETC2), der Hauptfaden lädt
in einem Byte-Budget je Bild hoch (im Prototyp 6 MB; lib/gpu legt es in seinen Upload-Puffer vor das Bild). Die zweite
Warteschlange lohnt dafür nicht (G5d hat es gemessen; Kopien sind kurz). Nach dem Hochladen bleibt keine Kopie auf der CPU, außer
wo die CPU sie braucht (Kollision, Treffer); Freigeben wartet, bis die GPU fertig ist (render3d tut das schon). Große Uploads
bekommen in lib/gpu je einen eigenen Puffer, der nach einer Sekunde geht: gleich nach dem Laden von Munster sind das 296 MB, eine
Sekunde später 45 MB; ein fester Ring von z. B. 64 MB, über den auch große Texturen in Stücken gehen, hielte die Spitze klein.

**Schnittstellen.**
- *lib/game*: ein `Residenz`-Teil neben dem Streamer. Der Streamer bleibt für die Kollision (sie ist klein und muss da sein) und meldet
  für Netze und Texturen seiner Zellen Wünsche an, statt alles einer Zelle auf einmal hochzuladen. Objekte (Fahrzeuge, Figuren,
  Bäume) melden beim Erscheinen ihre Ressourcen an und jedes Bild ihre Lage und Größe auf dem Bildschirm.
- *render3d*: Texturen, die ihre Größe wechseln, ohne dass jedes Material neu gesetzt wird (heute: neue Textur, jedes Material, das
  sie nennt, neu, alte weg; im Prototyp geht das, kostet aber je Wechsel alle Materialien durchzusehen). Besser eine Umleitung: das
  Material nennt einen Griff, der Griff zeigt auf Klasse und Ebene. Zusätzlich: feste Pools, deren Größe das Budget setzt.
- *Plattenformat* (Agent „platte“): je Textur die Stufen einzeln lesbar, kleinste zuerst (KTX2 tut das; je Stufe für sich
  komprimiert); je Modell die Detailstufen getrennt (heute steht in `fertig.bin` jede Stufe voll hintereinander, aber nicht einzeln
  adressiert); die UV-Dichte je Material und Netz beim Backen gerechnet; je Welt die Summen (Ecken, Indizes, Texturen je Klasse),
  damit Pools genau reserviert werden; die Grundstufen aller Modelle einer Welt zusammenhängend, damit der Start sie mit einem Lesen
  holt; Wracks als eigene Einträge, die erst bei Bedarf gelesen werden. Was „platte“ an Kompression wählt, ändert am Entwurf nichts,
  solange Stufen einzeln lesbar bleiben.
- *Bild* (Agent „zeichnen“): Ich nehme an, dass die Sichtbarkeit (Hi-Z, Verdeckungsbits) je Instanz bleibt; sie wäre die Quelle für
  „sichtbar vor verdeckt“. Mehr GPU-getriebenes Zeichnen ändert die Residenz nicht, solange Netze in render3ds Pools liegen.

### Die Umsetzungswelle

In der Reihenfolge, in der ich sie machen würde. Aufwand in Agent-Stunden (Opus, ohne Prüfläufe der ganzen Testreihe).

| | Stück | Aufwand | Risiko | Was der Nutzer merkt |
| --- | --- | --- | --- | --- |
| R1 | **Munster schlank**: Wracks erst beim Zerstören lesen (hinter Feuer und Rauch, ein paar Bilder später), keine Werkstatt, kein Auto, keine Werkbank der Stadt, Netz-Pools und Textur-Arrays genau so groß wie gebraucht (Summen aus dem Backen) | 3 bis 4 | niedrig | Munster mit rund 1,3 statt 2,75 GB auf der GPU, 1,9 statt 3,3 GB privat (Prototyp „schlank“: 1,42 und 1,9 GB); Laden in der Hälfte der Zeit |
| R2 | **Mip-Strom für Modelle** (Fahrzeuge, Figuren, Bauten, Bäume), wie der Prototyp, mit Lesen nur der gewünschten Stufen, Priorität nach Fehler je Byte, Budget je Bild | 4 bis 6 | mittel (Nachladen im Bild) | Texturen der Fahrzeuge 20 bis 40 MB statt 360 (ohne Wracks); mit R1 Munster unter 1 GB GPU und 1,5 GB privat (Prototyp: 0,98 und 1,44 bis 1,49 GB); nichts sichtbar beim Gehen und Fahren |
| R3 | **lib/gpu: Budget abfragen** (`VK_EXT_memory_budget`, Metal `recommendedMaxWorkingSetSize`), additiv; fester Upload-Ring statt eigener Puffer je großem Upload | 2 | niedrig | nichts direkt; Spitze nach dem Laden kleiner |
| R4 | **render3d: Texturgriffe mit Umleitung** und feste Pools nach Budget | 4 bis 6 | mittel (Shader, alle Wege, Browser) | nichts direkt; R2 und R5 werden billig |
| R5 | **Residenz in lib/game**: eine Liste für Zellen, Modelle, Texturen und Netze, Budgets je Klasse, Verdrängen, Bias bei Knappheit; Streamer und Fuhrpark als Nutzer | 8 bis 12 | mittel bis hoch | die Stadt und Munster in einem Budget; schwache GPUs bekommen weniger statt Fehler |
| R6 | **Mip-Strom für die nahen Stücke der Stadt** (ihre Texturen nach Entfernung, die größte Stufe nur ganz nah) | 3 bis 4 | mittel | Stadt schätzungsweise 450 bis 700 statt 973 MB Texturen (nicht gemessen: 1024 und 2048 nur in den nächsten Stücken) |
| R7 | **Detailstufen von fern nach nah streamen** (erst die grobe Stufe, die feinen nur für Nahes; braucht das Plattenformat) | 6 bis 8 | mittel | Netze der Fahrzeuge schätzungsweise 100 statt 210 MB (ohne Wracks; nicht gemessen); schnelleres erstes Bild |
| R8 | **Erstes Bild mit Grundstufen**, alles andere danach (Ladebildschirm nur für Kollision und Grundstufen) | 3 | niedrig | Munster in schätzungsweise 3 s statt 5 (schlank) oder 9 bis 22 s (heute) |
| R9 | **Der wachsende Heap der Stadt**: Zähler je Größenklasse in lib/rt (nur auf Wunsch), dann die Ursache beheben (kleine Blöcke zurückgeben oder Caches je Zelle leeren); früh möglich, unabhängig von den anderen | 2 bis 3 | niedrig bis mittel (Allokation betrifft alles) | Heap der Stadt beim Gehen und Fahren bei rund 0,3 statt 0,8 bis 0,9 GB (Ziel) |

Nicht in meinem Teil, aber mit der größten Wirkung auf Netze: Ecken mit 16 statt 32 Byte (quantisiert) halbieren alle Netz-Pools
(Munster 868 → rund 430 MB, die Stadt 450 → 225 MB); das ist eine Frage an „platte“ und „zeichnen“.

### Offene Fragen an den Nutzer

1. **Welches Speicherziel gilt?** „Private Bytes“ enthalten unter Windows den ganzen Grafikspeicher. Vorschlag: eigener Heap höchstens
   0,5 GB in der Stadt und in Munster, Grafikspeicher nach dem Budget der Klasse (Hoch 2 GB, Mittel 0,9 GB). Oder sollen es wirklich
   private Bytes bleiben (dann höchstens rund 1,1 GB auf der GPU)?
2. **Wracks später laden?** Ein Wrack erschiene dann ein paar Bilder nach dem Treffer (hinter dem Feuerball). Oder sollen Wracks
   sofort da sein und dafür vereinfacht (eine grobe Detailstufe, 10 % der Netze)?
3. **Budgets je Klasse**: die Tabelle oben als Ausgangspunkt? Für Telefone und den Browser habe ich keine Messung, nur Schätzungen.
4. **Reihenfolge**: R1 und R2 bringen in Munster sofort viel und brauchen kein neues System; R5 ist der eigentliche Umbau. Soll die
   Umsetzungswelle mit R1, R2 beginnen und R5 danach, oder R5 zuerst?

### Quellen

Gelesen am 18.12.2026 (zusammengefasst, nicht übernommen):

- Unreal: Texture Streaming, Konfiguration und Messwerte; Nanite; Streaming Virtual Texturing —
  https://dev.epicgames.com/documentation/en-us/unreal-engine/texture-streaming-configuration-in-unreal-engine,
  https://dev.epicgames.com/documentation/en-us/unreal-engine/texture-streaming-metrics-in-unreal-engine,
  https://dev.epicgames.com/documentation/en-us/unreal-engine/nanite-virtualized-geometry-in-unreal-engine,
  https://dev.epicgames.com/documentation/en-us/unreal-engine/streaming-virtual-texturing-in-unreal-engine
- Unity: Mipmap streaming — https://docs.unity.com/en-us/engine/current/manual/materials-and-shaders/textures/texture-loading/texture-streaming/introduction
- Godot: Texture streaming (4.8 dev 5) — https://godotengine.org/article/dev-snapshot-godot-4-8-dev-5/,
  https://docs.godotengine.org/en/latest/tutorials/rendering/texture_streaming.html
- J. M. P. van Waveren, „Software Virtual Textures“ (2012) und „id Tech 5 Challenges“ (SIGGRAPH 2009) —
  https://www.quaddicted.com/webarchive/mrelusive.com_20170131/publications/papers/Software-Virtual-Textures.pdf;
  zu id Tech 7 aus zweiter Hand: https://simoncoenen.com/blog/programming/graphics/DoomEternalStudy
- Vulkan: Sparse Resources, `VK_EXT_memory_budget` — https://docs.vulkan.org/spec/latest/chapters/sparsemem.html,
  https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_memory_budget.html; Verbreitung: https://vulkan.gpuinfo.org/listfeaturescore10.php?platform=android
- D3D12: Tiled Resources, Sampler Feedback, Residenz, DXGI-Budget —
  https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency,
  https://microsoft.github.io/DirectX-Specs/d3d/SamplerFeedback.html,
  https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info
- Windows und Videospeicher: https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/,
  https://forums.developer.nvidia.com/t/rtx-spark-on-windows-cuda-allocations-consume-system-commit-even-with-96-gib-dedicated-gpu-memory/386453
- Metal: sparse Texturen — https://developer.apple.com/documentation/metal/managing-sparse-texture-memory; iOS:
  https://developer.apple.com/documentation/os/os_proc_available_memory
- WebGPU: gpuweb #455 (Sparse Resources) — https://github.com/gpuweb/gpuweb/issues/455; Grenzen:
  https://developer.mozilla.org/en-US/docs/Web/API/GPUSupportedLimits
- KTX 2.0 (Reihenfolge der Stufen, Index, Superkompression je Stufe) — https://registry.khronos.org/KTX/specs/2.0/ktxspec.v2.html
- glTF-Erweiterungen MSFT_lod, KHR_texture_basisu, EXT_meshopt_compression, KHR_mesh_quantization —
  https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0

### Werkzeuge und wie man nachmisst

```sh
python build_rs.py app game2 --target win --release
python -u tools/proc_memory.py -- build/release/win/game2.exe --speicher --welt build/game2-stadt       # die Stadt am Markt
python -u tools/proc_memory.py -- build/release/win/game2.exe --speicher --uebungsplatz                 # Munster, Orte und Gefecht
python -u tools/proc_memory.py -- build/release/win/game2.exe --speicher --uebungsplatz --schlank --mip-strom
python -u tools/proc_memory.py -- build/release/win/game2.exe --bench --bench-teil stadt --nur gehen --speicher-zeilen --welt build/game2-stadt
build/release/win/game2.exe --speicher --uebungsplatz --fahrt A ; build/release/win/game2.exe --speicher --uebungsplatz --fahrt B --mip-strom
python -u apps/game2/tools/mipvergleich.py A B --png BILDER
```

Prüfsummen: `game2 --sums` unverändert (`nachbau=f20f4499a36535d3`, `leute=f672fea1a8f1db27`, `werkbank=7ebf31e3e8d20e67`); alle
Prototypen sind nur mit ihren Schaltern an. Geprüft: `build_rs.py check`, `tools/gendoc.py --check`, `cargo check -p jflib` für
Windows, Linux, wasm32 und Android mit und ohne `std`, `build_rs.py test game2` unter Windows und Linux (je 10 von 10 Skripten).
Nicht gemessen: andere GPUs (Iris Xe, T500, UHD 615, Telefone, der Browser), andere Treiber unter Windows.

### Umsetzung L2: Speicher

Agent „speicher" der Welle L2, Zweig `claude/l2-speicher` (Basis `54eb38063`), die Stücke R9, R1, R3, R4 und R2. Gemessen auf dem
Hauptrechner (RTX 2070 SUPER), Release, offscreen, 1920 × 1080; die GPU teilten sich zwei andere Agenten und eine andere Sitzung
(`nvidia-smi`: 2,2 bis 6,1 GB belegt, 8 bis 77 % Last). Speicherzahlen hängen davon kaum ab; Zeiten sind unter dieser Last gemessen.

**R9, der wachsende Heap der Stadt: gefunden und behoben.** `rt::heap::stats()` (neu, additiv) zählt, was die Allokation von lib/rt hält:
kleine Blöcke je Klasse, ihre Stücke, Seitenläufe in Gebrauch nach Größe, vorgehaltene. Beim Gehen blieben die kleinen Blöcke bei 4 bis
6 MB; es wuchsen die Seitenläufe in Gebrauch, 110 → 700 MB, und zwar zu gleichen Zahlen in den Größen 1 MB, 256 KB, 64 KB, 16 KB: ganze
Mip-Ketten von Texturen zu 1024². Es war also weder die Allokation noch der Streamer, sondern lebende Daten: `CellScene` (game_render3d)
las für jedes nahe Stück, das kam, die Dateien aller Texturen, die es nennt, auch die, die ein anderes Stück schon hochgeladen hatte. Eine
solche Datei ging nie hoch (die Textur war ja oben) und wurde darum mit `set_free_uploaded` nie losgelassen, erst wenn kein Stück die Textur
mehr nannte. Nach 90 s Gehen hielten die nahen Stücke 271 solcher Dateien, 380 MB. Jetzt liest ein Stück keine Datei einer Textur, die oben
ist, und was doch kam, geht im nächsten Takt. Der Test: render3dtest `cellfree` geht sechsmal hin und her über seine Zellen (64 Stücke kommen
einzeln): keine Datei bleibt gehalten, der Heap wächst von der zweiten zur sechsten Runde um 0 Byte (vor der Behebung hätte er die
Dateien gezählt).

| Stadt (`--bench --bench-teil stadt`, mit Leben) | L1 (vorher) | jetzt |
| --- | ---: | ---: |
| eigener Heap (Seiten mit Lesen/Schreiben), Stehen | 245 | 249 |
| … Gehen 90 s: Median / höchstens | 768 / 862 | **285 / 366** |
| … Fahren 93 s: Median / höchstens | 818 / 943 | **309 / 433** |
| davon rt's Heap beim Gehen (vom System) | 154 → 722, kommt nicht zurück | 154 → 221, schwankt mit den Stücken |
| private Bytes Stehen / Gehen / Fahren, höchstens | 2 578 / 2 978 / 3 045 | **2 325 / 2 474 / 2 492** |
| Grafikkarte (Windows), höchstens | 1 948 / 2 007 / 2 024 | 2 022 / 2 095 / 2 050 |

**Das Ziel 1,5 GB privat erreicht die Stadt damit nicht**: Der Heap ist jetzt klein (0,25 bis 0,43 GB), aber die Grafikkarte hält 2,0 GB
(973 MB Texturen der Stücke, 450 bis 570 MB Netze, rund 450 MB Ziele und Schatten), und Windows rechnet sie den privaten Bytes zu (oben,
„Wie Windows zählt"). Dahin käme die Stadt nur mit R6 (ihre Texturen nach Entfernung), das ich nicht mehr begonnen habe.

**R1, Munster schlank, die Wracks bleiben.** Munster lädt die Werkstatt, das Auto und die Werkbank der Stadt nicht mehr (sie standen 30 km
weit unter seinem Boden, `Spiel::munster_orte`) und reserviert keinen Netzplatz der Stadt. Wenn alles oben ist, schneidet der neue
`Renderer::trim()` Textur-Arrays und Netz-Pools auf das, was sie halten, und ein Achtel mehr (für Krater im Spiel): 304 MB. Die Wracks
nennen die Werkstoffe ihres Fahrzeugs; der `Vorrat` teilt sie nach Namen, und wo zwei Namen dieselbe Datei nehmen, jetzt auch nach der
Datei (in Munster heute: 0 solche, es wurde also nichts doppelt hochgeladen).

**R3, Budget und Staging.** `Device::memory_budget()` (neu, additiv) sagt, was das System der Karte gerade lässt und was der Prozess davon
nutzt: Vulkan mit `VK_EXT_memory_budget` (unter Windows dieselben Zahlen wie DXGI), Metal unter macOS, sonst `None` (Browser, iOS). Auf
diesem Rechner schwankte es während einer Messung zwischen 7,8 und 2,9 GB, je nachdem, was die anderen Agenten hielten. Das Staging von
Vulkan schickt die Uploads ab, sobald mehr als 64 MB auf die nächste Übergabe warten: Statt alle Texturen und Netze einer Welt zugleich in
Upload-Puffern zu halten, wartet es in Schritten. Ein echter Ring, durch den auch große Texturen in Stücken gehen, ist es nicht; wie viel
davon die Spitze beim Laden von Munster (unten) ausmacht und wie viel R1 und R2, habe ich nicht getrennt gemessen. Metal ist unverändert (hier nicht prüfbar).

**R4, Texturen behalten ihre Nummer.** `Renderer::replace_texture_levels(id, levels)` (neu, additiv) gibt einer Textur andere Stufen, auch
eine andere Größe in einem anderen Array; die Nummer bleibt, ihr alter Platz wird frei, und render3d schreibt die Texturwörter der
Werkstoffe, die sie nennen, selbst neu. Der Prototyp musste dafür eine neue Textur anlegen und alle Werkstoffe durchsehen. Feste Pools je
Klasse nach einem Budget habe ich nicht gebaut: die Arrays wachsen weiter durch Verdoppeln (Folge unten).

**R2, Texturen der Fahrzeuge in der Größe, die man sieht: gebaut, aber aus (`--mip-strom`).** Der Mip-Strom aus L1, vorsichtiger als
der Prototyp: eine Stufe feiner, als der Bildschirm braucht; der Wunsch gilt auch für die Lage in einer Sekunde (der Weg des Auges und jedes
Fahrzeugs seit dem letzten Bild, ein Schritt über 25 m gilt als Schnitt); die Wracks wünschen mit ihrem Fahrzeug (sie erscheinen sofort);
liegende Brücken und fliegende Raketen wünschen an ihrem Ort; 128 Texel bleiben immer. Neue Größen gehen über `replace_texture_levels`. Ein
Lauf, der nur ab und zu zeichnet (Bilder, Tests), liest und lädt in dem Bild, das wünscht: Seine Bilder zeigen, was die Wünsche verlangen,
nicht, wie schnell es kam (das zeigen die Streifen).

| Munster (`--speicher --uebungsplatz`) | vorher | R1 + R3 + R4, mit R2 (`--mip-strom`) |
| --- | ---: | ---: |
| Grafikkarte (lib/gpu, alle Blöcke) | 2 746 | **1 602** (nach Wegen: 1 757 bis 1 773) |
| Textur-Arrays / davon Fahrzeuge | 1 120 / 636 | 190 / 27 (nach Wegen: 353 / 57) |
| Netze in ihrem Platz | 869 in 1 167 | 859 in 966 |
| private Bytes, an allen Orten und im Gefecht | 3 234 bis 3 255 | **2 089 bis 2 142** (nach Wegen bis 2 410) |
| eigener Heap (rt) | 416 bis 444 (L1) | 334 |
| Spitze beim Laden: private Bytes | 3 797 | 2 356 |
| für die CPU sichtbarer Grafikspeicher (Staging) nach dem Laden | 45 | 28 |
| geladen in (unter Last) | 5,6 s | 4,5 s |

**Ohne R2, so wie es jetzt ausgeliefert wird**: die Grafikkarte 2 746 → **2 275 MB** (Arrays 1 120 → 868 MB, 527 MB schnitt der Zuschnitt
ab), private Bytes 3 236 → **2 850 bis 2 870 MB**, geladen in 6,3 statt 5,6 s (unter Last, ein Lauf; nicht sicher langsamer). Die
Spitze beim Laden bleibt bei 3,8 GB: Der Zuschnitt hält einen Augenblick altes und neues Array (eine Folge davon, ohne Summen aus dem
Backen erst nachher zu schneiden). `modeltool --checksum` unverändert. Munster kommt mit R2 auf 2,1 GB privat, nicht auf 1,5 GB: Den Rest halten die Netze (859 MB, drei Viertel davon die Wracks, die bleiben) und
die Ziele. Was ginge: Ecken zu 16 statt 32 Byte (Agent „netz", Format) oder feste Pools mit Budget (R4 zu Ende), damit die Arrays beim
Nachladen nicht verdoppeln (190 → 353 MB nach den Wegen).

**Der Beweis für R2: Streifen** (`game2 --speicher --uebungsplatz --fahrt DIR`, mit und ohne `--ohne-mip-strom`, jedes 15. Bild in halber
Auflösung, `apps/game2/tools/mipvergleich.py`): Gehen (80 Bilder), Fahren (80), Fliegen (neu: aus 700 m mit 60 m/s, 80 → 20 m hoch, 44
Bilder) und der Sprung (61 Bilder ab dem Sprung): **in keinem Bild ein Pixel um mehr als 8 anders** (höchstens 0,000 %, PSNR mindestens
63 dB). Nach dem Sprung aus 781 m auf 7,3 m vor einen Kampfpanzer hat der Strom im vierten Bild alles da (16 Texturen größer, +2 MB); schon
das zweite Bild nach dem Sprung ist ohne Unterschied über 8. Bögen: `JFLib-wip-archiv\l2-speicher\mip`.

**Warum R2 trotzdem aus ist: die Standbilder.** `game2 --munster-bilder` (270 Bilder; ein Lauf, der nur ab und zu zeichnet, lädt die
gewünschten Stufen im selben Bild, es fehlt also nichts, was gewünscht war) gegen das Grundprogramm: mit R2 **127 Byte für Byte gleich,
143 anders**, fast alle an wenigen hundert bis 11 000 Pixeln um 1 bis 8 Stufen, an einzelnen Pixeln bis 21 (`schlacht_luft_5`,
`fahr_tiger_heck`, `jet_waffen_flugkoerper`). Das Rauschen des Grundprogramms ist hier null: 15 Bilder dieser Art (Hof, Heliport, Ka-52,
Jet mit Waffen und als Wrack, Vorfeld) zweimal mit dem alten Programm: 15 von 15 Byte für Byte gleich; mit dem neuen ohne R2 ebenso 15 von
15; mit R2 6 von 15, mit zwei Stufen feiner statt einer immer noch 6 von 15. Was anders ist, ist also nicht nur die Stufe; vermutlich
Texturen, die an anderer Stelle gezeichnet werden als ihr Fahrzeug steht (Waffen unter dem Flügel, Teile am Boden des Vorfelds), oder
Werkstoffe, deren UV-Dichte an einzelnen Dreiecken weit über dem Mittel liegt. Nach der Entscheidung des Nutzers (nichts sichtbar ändern,
sonst innerhalb des Rauschens) bleibt R2 darum aus, bis das geklärt ist. Sichtbar ist es nicht (Bögen der Streifen oben), aber messbar.

**Ausgeliefert (R2 aus)**: R1, R3, R4 ändern kein Bild: die 15 Bilder oben Byte für Byte gleich mit dem alten Programm, die Stadt
(`--ansichten`, 32 Bilder) im Vergleich der zweiten Läufe 30 von 32 Byte für Byte gleich (die alte Stadt gegen sich selbst: erster gegen
zweiten Lauf 18 von 32; ein zweiter Lauf des neuen Programms kam um rund 10 % heller heraus, an allen Pixeln, wie ein anderer Stand der
Belichtung: das Grundprogramm hat diese Streuung auch, sie ist nicht untersucht). `game2 --sums` unverändert (`nachbau=f20f4499a36535d3`,
`leute=e09b31bf9af18002`, `welt=c403816dac1bf0a1`, `werkbank=7ebf31e3e8d20e67`).

**Nicht gemacht**: R2 an (s. o.), R6 (die Stadt), feste Pools je Klasse mit Budget, der Upload-Ring in Stücken für Metal. Die Figur in Munster lädt für die
vier Uniform-Werkstoffe ihre Texturen ein zweites Mal hoch (`material_getoent`), in der Stadt für jede Weste; das kostet wenige MB.

### Nach der Modellliste: Detailstufen ohne eigene Ecken (2026-12-22)

Mit 65 Fahrzeugarten (195 Modelle mit ihren Wracks) nahm Munster 4,1 GB auf der Grafikkarte, davon 1,95 GB Netze. Gemessen über alle
Modelle: 26,3 Millionen Ecken der vollen Stufen (841 MB) und **24,5 Millionen Ecken der Detailstufen (784 MB), jede einzelne Bit für Bit eine
Ecke der vollen Stufe**; `geom::simplify` zieht nur auf Ecken zusammen, die es gibt. In der Datei (`fertig.cell`) waren die Stufen darum schon
seit L2 Listen von Dreiecken über den vollen Ecken; erst beim Laden bekam jede wieder ihre eigene Kopie.

- **`Renderer::add_mesh_level(of, &MeshData)`** legt nur die Indizes einer Stufe ab, ihre Ecken sind die des vollen Netzes. Sie ist sonst ein Netz
  wie jedes andere (`set_lods`, Instanzen, `remove_mesh` in jeder Reihenfolge: Die Ecken werden mit dem letzten Netz frei, das sie nimmt).
- **Die Reihenfolge der Ecken** (`fuhrpark.rs` `FertigTeil::ordnen`): die der gröbsten Stufe zuerst. Dann liegen die Ecken einer Stufe
  beisammen, und eine Stufe mit weniger als 65536 Ecken behält Indizes von 16 Bit, auch wenn das volle Netz 32 braucht. Die Dreiecke
  behalten ihre Reihenfolge, an den gebackenen Dateien ändert sich nichts.

| Munster, 195 Modelle, 1080p | vorher | jetzt |
| --- | ---: | ---: |
| Netze in Gebrauch / Platz | 1 949 / 2 193 MB | **1 153 / 1 297 MB** |
| davon die Wracks | 1 360 MB | 785 MB |
| Grafikkarte zusammen | 4 126 MB | **3 213 MB** |
| private Bytes des Prozesses | 4 760 bis 4 819 MB | 3 835 bis 3 846 MB |
| geladen in | 11,0 bis 12,0 s | 9,0 bis 11,6 s |
| ein Bild am Markt (Grafikkarte), bester von neun Läufen | 9,7 ms | 9,1 ms |

Die Bildzeiten sind auf einem von anderen Läufen belegten Rechner gemessen (abwechselnd alt und neu, Ausreißer bis 50 ms auf beiden Seiten); darum zählt nur
der beste Lauf, und er sagt: nicht langsamer, nicht: schneller.

**Das Bild**: 47 Bilder (Übersichten mit fernen Fahrzeugen, vier Fahrzeuge aus der Nähe und von jedem Sitz, Wracks, Hubschrauber) **alle Byte
für Byte gleich** mit denen des alten Programms. render3dtest `remove` (`shared_levels`) prüft es für jede Entfernung, für 32-Bit-Netze, das
Entfernen und falsche Angaben, auf Voll und Basis.

**Was noch ginge**: Ecken in 16 statt 32 Byte (rund 420 MB weniger) ändern Kanten und Schattierung um einzelne Stufen, darum hier
nicht gemacht (jetzt doch, mit dem Ja des Nutzers: der nächste Abschnitt). Ganze Netze, die zwei Modelle gleich haben (Laufrollen, Türme), sind 50 MB.

### Umsetzung L3: Ecken in 16 Byte (2026-12-24)

Der Nutzer hat zugestimmt, dass Kanten und Schattierung um einzelne Stufen abweichen. Das Format, seine Raster und die Schnittstelle stehen in
`docs/RENDER3D.md`, „Ecken in 16 Byte“; hier, was es dem Spiel bringt.

- **Wer sie bekommt**: alle Modelle von `fuhrpark.rs` (Fahrzeuge, Wracks, Waffen, Bauten, Dinge), gepackt auf den Ladefäden
  (`FertigTeil::verkleinern`). 45,5 Millionen Ecken in 16 Byte, 0,9 Millionen in 32: 137 von 16 822 Netzen, große Häute von Flugzeugen, deren UV
  in einem Stück weiter als 16 Wiederholungen reichen. Bei 32 bleiben auch Pflanzen (ihre Blätter tragen in u die Helligkeit), Figuren mit Haut,
  Gelände und die Zellen der Stadt.
- **Ein Raster je Modell**, vom Ursprung aus gezählt: Netze, die aneinanderstoßen, runden gleich. Was bei 32 Byte bleibt, bekommt seine Orte auf
  dasselbe Raster (`CompactGrid::nearest`).
- **`--ecken32`** lädt alles wie vorher; `game2 --ecken` misst jedes Modell auf dem Prozessor nach (Fehler, Nähte, dünne Abstände), die Gruppe
  `daten` drei davon.

| Übungsplatz (Welt r5), 387 Modelle | 32 Byte | 16 Byte |
| --- | ---: | ---: |
| Netze der Fahrzeuge / der Wracks | 536 / 1 354 MB | **327 / 832 MB** |
| Netze in Gebrauch / Platz | 2 051 / 2 308 MB | **1 281 / 1 441 MB** |
| beim Laden, vor dem Zuschnitt | 2 446 MB | 1 488 MB |
| Grafikkarte zusammen, nach dem Laden / im Gefecht | 5 314 / 5 397 MB | **4 447 / 4 530 MB** |
| private Bytes des Prozesses | 6 241 MB | 5 408 MB |
| geladen in, drei Paare (CPU-Zeit aller Fäden) | 21,7 / 31,0 / 30,1 s (51 bis 54 s) | 22,6 / 32,1 / 28,0 s (51 bis 52 s) |
| Zeit der Grafikkarte für ein Bild, Summe über elf Orte, bester von sechs Läufen | 80,6 ms | 80,6 ms |

Die Karte taktete je nach fremder Last verschieden hoch. Darum auch so gerechnet: Durchgänge mit Netzen geteilt durch die Durchgänge über den ganzen
Bildschirm im selben Bild, Summe der elf Orte, Mittel aus sechs Läufen: 22,51 ± 0,16 mit 32 Byte, 22,62 ± 0,23 mit 16. Kein messbarer Unterschied.

**Genauigkeit**, gemessen über alle 386 Modelle: höchstens 31 µm je Achse (3,8 µm bis ±8 m), 0,063 Texel bei 1024, 0,0074°. 18,9 Millionen Orte, keiner
zwischen zwei Netzen getrennt. Von 1,63 Millionen Abständen zwischen 5 µm und 2 mm kehren 285 ihre Seite um, der weiteste mit 39 µm.

**Das Bild**: Zwei Läufe mit 32 Byte sind Byte für Byte gleich, ebenso (54 Bilder) `--ecken32` und das Programm davor. Mit 16 Byte weichen in 1 290 Bildern
aller 129 Arten (heil und als Wrack, fünf Seiten) 2,1 % der Punkte um irgendetwas ab, 0,040 % um mehr als 2 von 255 Stufen, 0,005 % um mehr als 8. 53 der Bilder
haben eine Stelle von 8 × 8 Punkten oder mehr, die anders ist, die größte 0,26 % des Bildes. Was ich davon angesehen habe (die zehn größten und sechs kleinere), ist von zwei Arten: **Flächen, die im Modell genau in einer
Ebene liegen** (0,0 µm Abstand; am Boxer ein Ring auf dem Dach, am m1150_abv die Deckel der Kisten). Dort entscheidet schon immer die Rundung, welche man sieht,
in beiden Formen je nach Standort eine andere. Und einzelne Texel der Schattenkarte neben dünnen Rohren. Zwölf langsame Kamerafahrten (480 Bilder,
5 mm und 4 cm je Bild) flimmern gleich viel wie vorher. Die Stadt (32 Bilder) ist mit und ohne `--ecken32`
Byte für Byte dieselbe.

**Was noch ginge**: Die Zellen der Stadt (0,45 bis 0,57 GB Netze, zu etwa 60 % Ecken) brächten rund 0,15 GB. Sie brauchen Raster von 2⁻¹³ oder 2⁻¹² m, und
Nachbarn müssen am Rand dasselbe haben.

## Im Bild

(Agent „zeichnen“, Zweig `claude/l1-zeichnen`; Bilder und Messdateien in `C:\Users\jakob\Documents\JFLib-wip-archiv\l1-zeichnen\`.)

### Heute: was ein Bild kostet (gemessen)

**Wie gemessen.** Neu in `render3d`: `Scene::set_pass_detail(true)` (zusammen mit `set_stats`) schreibt nach jedem Durchgang einen
Zeitstempel der GPU und in den großen Durchgängen nach jeder Art von Inhalt (Instanzen, Impostoren, Pflanzen, Gelände), dazu die
Zeichenbefehle der Kamera und der Kaskaden zurück (Dreiecke, Befehle mit Instanzen). Ohne den Schalter zeichnet jedes Bild dieselben Befehle
wie vorher. Das Spiel gibt es aus mit `game2 --munster-bilder DIR --nur zeichnen` (Heide, Hof, Luft, ein Gefecht mit Rauch) und
`game2 --bench --bench-teil stadt --bench-detail` (die Stadt mit Leben entlang ihrer Strecke); Code in `apps/game2/src/im_bild.rs`.
Je Ort 180 Bilder nach 30 zum Aufwärmen, dann 24 Bilder ohne Verdeckung (was im Sichtkegel liegt). RTX 2070 SUPER, 1920 × 1080, offscreen,
Release, Klasse `High`, Morgen. **Die Karte war nicht frei**: Ein anderes `game2` (eine andere Sitzung) und Firefox, Discord und die übrigen
Programme lagen darauf, `nvidia-smi` zeigte vor und nach den Läufen 10 bis 61 %; die CPU war von den Builds der anderen Agenten zu 90 bis 97 %
belegt. Die Zeiten sind darum eher zu hoch als zu niedrig, die Anteile stimmen besser als die Summen.

**Die Durchgänge** (Median der GPU-Zeit in ms; „Stadt“: die ganze Stadt mit Leuten, Verkehr und Bahn, Stehen am Markt 10 s und Gehen die letzten
1024 Bilder der 135 m; Munster: stehende Kamera, die 5 cm je Bild seitwärts geht):

| Durchgang | Stadt stehen | Stadt gehen | Heide am Boden | Heide weit | Hof | Hof unten | aus der Luft | Gefecht 73 s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hochladen (Kopien, `scatter`, Skinning) | 0,32 | 0,28 | 0,12 | 0,13 | 0,12 | 0,12 | 0,12 | 0,31 |
| Sichtbarkeit (Kamera, Kaskaden, Rest) | 0,15 | 0,14 | 0,18 | 0,19 | 0,19 | 0,19 | 0,16 | 0,21 |
| Schatten: Instanzen | 0,92 | **1,32** | 0,15 | 0,18 | 0,31 | 0,31 | 0,13 | 0,17 |
| Schatten: Pflanzen | – | – | **0,75** | 0,43 | 0,06 | 0,02 | – | 0,49 |
| Schatten: Gelände, Impostoren | – | – | 0,24 | 0,18 | 0,24 | 0,35 | 0,07 | 0,17 |
| Erster Durchgang: Instanzen | **2,82** | **2,54** | 0,24 | 0,43 | 0,57 | 0,70 | 0,20 | 0,31 |
| Erster Durchgang: Impostoren (Bäume fern) | – | – | **0,84** | **0,83** | **0,89** | 0,55 | **0,87** | **0,86** |
| Erster Durchgang: Gelände | – | – | 0,59 | 0,70 | 0,35 | 0,06 | 0,61 | 0,82 |
| Pyramide, Sicht und Durchgang der Phase 2 | 0,15 | 0,14 | 0,17 | 0,17 | 0,16 | 0,16 | 0,17 | 0,17 |
| Pflanzen setzen und zeichnen | – | – | **2,72** | **1,34** | 0,10 | 0,07 | 0,06 | **1,62** |
| Umgebungsverdeckung (halb) | 0,38 | 0,37 | 0,31 | 0,27 | 0,25 | 0,25 | 0,29 | 0,29 |
| Zusammensetzen mit Luft | 0,47 | 0,43 | 0,55 | 0,52 | 0,52 | 0,57 | 0,41 | 0,49 |
| Durchsichtiges, Partikel | 0,09 | 0,05 | 0,00 | 0,00 | 0,02 | 0,02 | 0,02 | 0,03 |
| Rauchschicht | 0,20 | 0,19 | 0,17 | 0,18 | 0,17 | 0,18 | 0,17 | 0,24 |
| Zeitliche Kantenglättung | 0,46 | 0,38 | 0,37 | 0,37 | 0,34 | 0,39 | 0,36 | 0,48 |
| Belichtung, Bloom, letzter Durchgang | 0,31 | 0,27 | 0,36 | 0,34 | 0,28 | 0,28 | 0,27 | 0,33 |
| **GPU je Bild, Median** | **6,85** | **6,33** | **8,58** | 7,11 | 4,81 | 4,61 | 3,92 | **7,74** |
| 95. Perzentil | 9,20 | 7,84 | 10,46 | 10,37 | 5,79 | 6,20 | 5,16 | 8,39 |

**Was gezeichnet wird** (Median; Dreiecke in Tausend; „im Kegel“: dieselbe Ansicht ohne Verdeckung):

| | Stadt stehen | Stadt gehen | Heide am Boden | Hof | aus der Luft | Gefecht |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Kamera: Dreiecke gezeichnet (Phase 1 + 2) | 1 464 | 1 256 | 667 | 1 137 | 492 | 923 |
| Kamera: im Kegel ohne Verdeckung | 3 437 (am Ende der Strecke, mit: 1 701) | 2 858 (mit: 1 207) | 777 | 1 171 | 492 | 924 |
| Kamera: Zeichenbefehle mit Instanzen | 1 291 | 1 607 | 661 | 1 277 | 648 | 779 |
| Impostoren: Dreiecke (zwei je Baum) | 0 | 0 | 14 | 12 | 19 | 22 |
| Kaskaden 1 / 2 / 3: Dreiecke | 82 / 381 / **1 707** | 262 / 536 / **1 251** | 52 / 61 / 66 (dazu Pflanzen) | 60 / 229 / **967** | 53 / 53 / 53 | 90 / 180 / 182 |
| Kaskaden: Zeichenbefehle mit Instanzen | 95 / 409 / 1 783 | 177 / 637 / 1 825 | 16 / 24 / 29 | 18 / 148 / 735 | 14 / 15 / 23 | 35 / 82 / 86 |

**Die CPU je Bild** (ms, Median / 95. Perzentil; unter der Last der Builds): Stadt stehen mit Leben: Szene vorbereiten 6,9 / 18,5, darin
`render3d`s `prepare` 3,8 / 12,2, Aufzeichnen 0,7 / 4,7, der Takt des Spiels 0,6 / 3,5; Stadt gehen 2,8 / 7,9 (`prepare` 1,5 / 4,9),
Aufzeichnen 0,5 / 2,4. Munster: Heide 4,4 / 16,8 (`prepare` 1,7 / 4,6), Aufzeichnen 0,8; Gefecht 4,9 / 8,9 (`prepare` 2,9 / 5,1), Aufzeichnen 0,6.

**Pixel oder Ecken?** Dieselben Orte in 960 × 540 (ein Lauf, unter noch mehr Last, darum nur grob): Impostoren 0,84 → 0,33 ms und die
Durchgänge über das Bild (Verdeckung, Luft, zeitliche Glättung) auf ein Drittel: **sie kosten je Pixel**. Die Pflanzen 2,7 → 1,7 ms und ihre
Schatten gar nicht weniger: **sie kosten je Ecke** (114 000 Pflanzen, nah aus vielen Halmen). Die Instanzen des Platzes ebenso (0,24 → 0,21).

**Woraus die 6,7 ms der Stadt bestehen** (Gehen, 6,33 ms im Median dieser Läufe): 40 % der erste Durchgang der Instanzen (2,5 ms für 1,26
Millionen Dreiecke), 21 % die drei Kaskaden (1,3 ms; die dritte zeichnet 1,25 bis 1,7 Millionen Dreiecke in 1 800 Befehlen, mehr als die
Kamera), 26 % die festen Durchgänge über das Bild (Verdeckung, Zusammensetzen mit Luft, Rauchschicht, zeitliche Glättung, Belichtung,
Bloom: 1,6 bis 1,9 ms, gleich was zu sehen ist), 5 % Hochladen (Skinning der Leute), der Rest Sichtbarkeit und Verdeckung (0,3 ms).

**Woraus die 8,6 ms der Heide bestehen**: 40 % die Pflanzen (2,7 ms zeichnen, 0,75 ms ihre Schatten), 10 % die fernen Bäume als Impostoren
(0,84 ms für 7 000 Vierecke: Überzeichnen mit einem teuren Fragment-Shader, acht Texturzugriffe vor dem `discard`, ohne frühen Tiefentest),
9 % das Gelände (0,6 + 0,17 ms), 21 % die festen Durchgänge über das Bild. Die Instanzen selbst (Fahrzeuge, Bäume nah, Bauten) kosten auf
der Heide wenig (0,24 + 0,15 ms).

**Was render3d schon tut und wo es nicht reicht.**

- **Sichtbarkeit je Instanz auf der GPU** (`cull.wgsl`) kostet fast nichts (0,15 bis 0,2 ms für 10 000 bis 135 000 Instanzen, alle Ansichten).
  Sie arbeitet aber nur je Instanz: Ein nahes Stück der Stadt (32 m, Tausende Dreiecke) wird ganz gezeichnet, sobald ein Zipfel sichtbar ist,
  mit allen Rückseiten und allem, was hinter dem nächsten Haus liegt.
- **Verdeckung in zwei Phasen** halbiert die Dreiecke der Kamera in der Stadt (3,4 → 1,7 und 2,9 → 1,2 Millionen) und kostet 0,15 ms. Auf
  der Heide hilft sie wenig (777 → 667 Tausend). Die Kaskaden haben keine.
- **Schatten** werden jedes Bild ganz neu gezeichnet, obwohl in der Stadt fast nichts sich bewegt; die ferne Kaskade zeichnet mehr Dreiecke
  als die Kamera. Der Test der Werfer (`set_shadow_casters`) nimmt nur, was nicht in die Sicht fallen kann.
- **Impostoren** sind billig in den Ecken, teuer in den Pixeln (oben).
- **Pflanzen** sind gut ausgedünnt (gleiche Arbeit je Verdoppelung der Entfernung), aber nah zu fein: Ecken sind dort ihr Preis.
- **Listen von Bild zu Bild** (S32) halten die CPU klein, solange sich nichts ändert; `prepare` kostet trotzdem 1 bis 4 ms, wo sich viel bewegt
  (Leute mit Skinning, Fahrzeuge im Gefecht).
- **Die festen Durchgänge** (1,6 bis 1,9 ms in 1080p) kosten auch dann, wenn ihr Teil nichts zeigt: die Rauchschicht 0,17 bis 0,2 ms ohne
  eine Wolke im Bild.


### Wie andere dichte Welten zeichnen

Kurz, mit dem, was davon zu unserer Engine und ihren Zielen passt.

| Verfahren | Was es tut | Quelle | Für uns |
| --- | --- | --- | --- |
| GPU-getriebene Pipeline | Sichtbarkeit je Instanz und je Cluster in Rechen-Shadern, die Zeichenbefehle schreibt die GPU, die CPU gibt nur noch wenige `multi_draw_indirect` aus | Haar, Aaltonen: „GPU-Driven Rendering Pipelines“, SIGGRAPH 2015 (Assassin's Creed Unity); Wihlidal: „Optimizing the Graphics Pipeline with Compute“, GDC 2016 | **haben wir schon** für Instanzen (`cull.wgsl`, Listen je Mesh, Multi-Draw auf Voll). Es fehlt die Ebene darunter: Cluster |
| Zwei Phasen der Verdeckung | zuerst zeichnen, was im Bild davor sichtbar war, daraus eine Tiefenpyramide, dann den Rest gegen sie prüfen | Haar, Aaltonen 2015; Karis: „Nanite, A Deep Dive“, SIGGRAPH 2021 | **haben wir** (G5d), nur für die Kamera, nicht für Kaskaden, Pflanzen ja, Gelände nein |
| Cluster (Meshlets) | ein Mesh in Stücke von 64 Ecken / 64 bis 126 Dreiecken, je Stück Kugel und Normalenkegel; ausgesondert wird je Stück (Kegel, Pyramide, Kegel der Rückseiten) | meshoptimizer: „Mesh shading“, „Cluster culling“ (meshoptimizer.org); Wihlidal 2016 | **passt**: ohne Mesh-Shader als Rechen-Shader, der eine Liste sichtbarer Cluster schreibt, gezeichnet mit einem indirekten Befehl je Pipeline (Vertex-Pulling haben wir schon: 32 Byte je Ecke aus einem Speicherpuffer). Geht auf Vulkan, Metal und WebGPU |
| Stetige Detailstufen (Nanite) | Cluster in einem Baum (DAG) aus Gruppen, die gemeinsam vereinfacht werden; je Bild wird ein Schnitt durch den Baum gewählt, Fehler unter einem Pixel; kleine Dreiecke rastert ein Rechen-Shader | Karis 2021; meshoptimizer `clusterlod.h` | später: der Bau (Vereinfachen mit gesperrten Rändern) gehört ins Backen (modeltool), das Wählen in `cull.wgsl`. Der Software-Rasterizer lohnt erst bei Dreiecken unter wenigen Pixeln, also bei Spiel 3 |
| Mesh-Shader | Task- und Mesh-Shader ersetzen Vertex-Stufe und Index-Puffer, Cluster ohne Umweg | `VK_EXT_mesh_shader`; Metal 3 (Objekt- und Mesh-Funktionen) | **nicht als Grundweg**: WebGPU hat keine, viele Telefone (Mali, ältere Adreno) auch nicht. Höchstens ein schnellerer Pfad auf Voll später; der Rechen-Shader-Weg ist auf allen Wegen derselbe |
| Sichtbarkeitspuffer | erst je Pixel nur (Instanz, Dreieck) schreiben, dann einmal je Pixel schattieren | Burns, Hunt: „The Visibility Buffer“, JCGT 2013; Karis 2021 | lohnt, wenn Überzeichnen und Schattieren teuer sind; unsere zwei Phasen mit frühem Tiefentest nehmen schon viel davon. Ein großer Umbau aller Shader (Materialien, Detail, Impostoren): **nicht jetzt** |
| Zwischengespeicherte Schatten | statische Werfer werden in Seiten oder Kaskaden behalten und nur neu gezeichnet, wo sich etwas bewegt hat; bewegte Werfer kommen darüber | Unreal Engine 5: „Virtual Shadow Maps“ (Seiten 128², 16k virtuell, getrennte statische und bewegte Tiefe, Invalidierung nach den Grenzen dessen, was sich bewegt) | **passt sehr**: bei uns steht fast alles still (Stadt, Bäume, Häuser). Einfachste Form: ferne Kaskaden seltener zeichnen; die bessere: statische Tiefe je Kaskade behalten, nur verschieben, bewegte Werfer darauf |
| Impostoren für Wälder | ferne Bäume als Bild aus mehreren Richtungen (oktaedrisch) auf einem Viereck | Brucks: „Octahedral Impostors“ (2018); unsere `impostor.rs` | **haben wir** (hemi-oktaedrisch, GAME2 Welle 4b). Offen: Impostoren ohne eine Instanz je Baum (eine Liste je Zelle auf der GPU, wie die Pflanzen) |
| Gras und Kraut auf der GPU | Orte aus einem Raster, Ausdünnen mit der Entfernung, nichts auf der CPU | Wohllaib: „Procedural Grass in Ghost of Tsushima“, GDC 2021 | **haben wir** (`plants.rs`, Engine-Welle 1) |
| Schattieren mit variabler Rate | in ruhigen Flächen ein Fragment für 2 × 2 Pixel | `VK_KHR_fragment_shading_rate`; D3D12 VRS; Metal: Rasterization Rate Maps | **nicht jetzt**: kein Weg im Browser, auf Telefonen selten, und `lib/gpu` hat es nicht. Unser Ersatz: halbe Auflösung für AO und Rauch (gibt es), Hochrechnen über die Zeit (TAA, nicht gebaut) |
| Multi-Draw im Browser | `multiDrawIndirect` in WebGPU | Chrome: „New in WebGPU 131“, Funktion `chromium-experimental-multi-draw-indirect`, nur hinter einer Flagge | **nicht verlassen**: Basis zeichnet weiter je Liste einen Befehl; darum soll die Zahl der Listen klein bleiben (Cluster einer Pipeline in *eine* Liste, nicht eine Liste je Mesh) |

### Ausprobiert: Kaskaden im Takt (Prototyp)

**Warum dieser Schritt.** Die Messung oben zeigt drei Posten, die je Bild Arbeit wiederholen, die sich kaum ändert: die Kaskaden (Stadt
1,3 ms, Heide 1,1 ms), die Pflanzen (Heide 3,4 ms) und die Impostoren (überall 0,85 ms). Die Kaskaden treffen beide Welten, und ihre einfachste
Abhilfe ist klein genug für einen Prototyp, den man messen und behalten kann: **die fernen Kaskaden nicht jedes Bild zeichnen.** Was
stillsteht, hat in einer Schattenkarte, die ein paar Bilder alt ist, genau denselben Schatten (die Texel liegen fest auf der Welt, G5c);
nur was sich bewegt, wirft in den fernen Kaskaden bis zu drei Bilder alten Schatten.

**Gebaut** (`render3d`: `Scene::set_cascade_every([n; 4])`; Spiel: `--kaskaden-takt 1,2,4`): Kaskade k wird nur in jedem n-ten Bild ausgesondert
und gezeichnet, die Kaskaden versetzt (nie zwei langsame im selben Bild). Dazwischen bleibt ihre Ebene der Karte stehen, und die Empfänger
lesen sie mit der Kaskade, für die sie gezeichnet wurde. Eine neue Sonne, eine andere Größe oder eine Kaskade, die mehr als ein Viertel ihres
Radius gewandert ist, wird sofort neu gezeichnet. Eine gehaltene Kaskade wirft alles in ihrem Kasten (der Test der Werfer nimmt die Kamera
des Bildes an, in dem gezeichnet wird; die Kamera kann sich bis zum nächsten drehen). Vorgabe: alle 1, wie vorher.

**Gemessen**, im selben Lauf abwechselnd in Blöcken von 30 Bildern (die Last der anderen trifft beide gleich; je Variante 2 160 Bilder in der
Stadt, 240 je Ort auf dem Platz; Takt 1, 2, 4 für die drei Kaskaden; GPU je Bild in ms, ruhigstes Zehntel / Median):

| Ort | jede Kaskade jedes Bild | im Takt 1, 2, 4 | Schatten vorher → nachher (Median) |
| --- | --- | --- | --- |
| Stadt, Gehen (135 m, mit Leben) | 5,62 / 6,13 | **4,80 / 5,67** | 1,53 → 1,05 |
| Heide am Boden | 7,59 / 7,64 | 6,93 / 7,39 | 1,26 → 1,05 |
| Heide weit | 5,94 / 5,99 | 5,42 / 5,80 | 0,90 → 0,71 |
| Hof | 4,56 / 5,41 | 4,17 / 4,91 | 0,96 → 0,49 |
| Hof unten | 4,21 / 4,94 | 3,77 / 4,56 | 1,07 → 0,65 |
| aus der Luft | 3,69 / 4,57 | 3,58 / 4,42 | 0,37 → 0,24 |
| Gefecht nach 73 s | 6,87 / 7,12 | 6,53 / 6,85 | 1,02 → 0,84 |
| Gefecht nach 109 s | 7,16 / 7,23 | 6,64 / 6,96 | 1,02 → 0,80 |

Im Mittel spart es so viel wie die Hälfte der zweiten und drei Viertel der dritten Kaskade: in der Stadt beim Gehen rund 0,5 ms im Median und
0,8 ms im ruhigsten Zehntel, auf dem Platz 0,15 bis 0,5 ms. Das 95. Perzentil bleibt fast, wie es war (ein Bild, in dem eine langsame Kaskade
dran ist, kostet so viel wie vorher; es sind nie zwei zugleich).

**Bilder.** `--munster-bilder` mit und ohne den Takt (Heide, Hof von oben und unten, sechs Augenblicke des Gefechts mit fahrenden Panzern,
vier aus der Luft): 13 Bilder, 12 Byte für Byte gleich, im dreizehnten einige Pixel um höchstens 3 von 255 (ein fahrendes Fahrzeug in einer
fernen Kaskade). Dass bewegte Schatten in 20 bis 60 m einige Bilder zurückhängen, ist in diesen Bildern nicht zu sehen; ob man es im
Fenster beim Fahren sieht, habe ich nicht prüfen können (keine echten Fenster für Spiele in dieser Welle).

**Was es nicht löst**: Die Kaskade, die dran ist, zeichnet weiter alles. Der nächste Schritt ist der eigentliche Speicher: je Kaskade die Tiefe
der stillstehenden Werfer behalten (beim Wandern der Kaskade verschoben, nur die neuen Ränder gezeichnet), darauf jedes Bild nur, was sich
bewegt (Fahrzeuge, Leute, Pflanzen im Wind). Das braucht eine Unterscheidung „steht“ und „bewegt sich“ je Instanz (unten, Z5).

### Stresstest: die nahen Stücke der Stadt mit vierfachen Dreiecken

`game2 --bench --bench-teil stadt --bench-detail --nur stehen --dreiecke-mal 1` (neu: `Renderer::set_mesh_stress`): jedes Dreieck der nahen
Stücke an seinen Kantenmitten in vier geteilt, die Form gleich (die Stellvertreter, Leute und Fahrzeuge unverändert). Zehnfach ging nicht: Die
Netze wären auf der Karte rund 4 GB groß, und die Karte teilen sich andere. Zwei Läufe je Variante im Wechsel, Stehen am Markt, 1080p:

| | Dreiecke wie gebacken | vierfach geteilt | Zuwachs |
| --- | ---: | ---: | ---: |
| Kamera: Dreiecke gezeichnet | 1,45 Mio. | 4,52 Mio. | × 3,1 |
| Kaskaden 1 / 2 / 3: Dreiecke | 0,08 / 0,38 / 1,71 Mio. | 0,18 / 1,15 / 6,07 Mio. | × 3,4 |
| im Kegel ohne Verdeckung (am Ende) | 3,44 Mio. | 7,42 Mio. | |
| Schatten (Kaskaden) | 0,87 / 0,95 ms | 1,61 / 1,65 ms | **+0,7 ms** |
| erster Durchgang, Instanzen | 2,25 / 2,33 ms | 2,86 / 3,03 ms | **+0,6 ms** |
| GPU je Bild, Median | 5,44 / 5,72 ms | 6,93 / 6,98 ms | +1,4 ms |
| Netze auf der GPU | 454 MB | 859 MB | |
| CPU (`prepare`, aufzeichnen) | 1,9 / 0,6 ms | 1,9 / 0,6 ms | gleich |

- **Der erste Durchgang wächst kaum** (+25 % für dreimal so viele Dreiecke): Bei 1,5 Millionen Dreiecken kostet er vor allem Pixel (das Bild
  von Stil 1 mit weichen Schatten, Himmelslicht, zwei Zielen). Die Ecken kosten hier rund 0,2 ms je Million Dreiecke.
- **Die Schatten wachsen am schnellsten**: Sie haben keine Pixelarbeit, die den Zuwachs verdeckt, keine Verdeckung, und die dritte Kaskade
  zeichnet schon heute mehr als die Kamera (rund 0,16 ms je Million Dreiecke).
- **Hochgerechnet auf zehnfache Dreiecke** (Spiel 3: Kamera rund 15, Kaskaden rund 20 Millionen): erster Durchgang +2,5 bis 3 ms, Schatten +3
  ms, zusammen rund 11 bis 12 ms statt 5,5 ms, und 4 bis 5 GB Netze. **Zuerst bricht der Schatten**, dann die Ecken der Kamera; Sichtbarkeit,
  Zeichenbefehle und CPU wachsen mit der Zahl der Instanzen, nicht der Dreiecke, und bleiben, wie sie sind. Mehr Instanzen (statt dichterer
  Netze) träfen dagegen die CPU: `prepare` kostet heute schon 1 bis 4 ms, wo sich viel bewegt, und auf Basis (Browser) ist jede Liste ein
  Zeichenbefehl.

### Entwurf: womit die Engine in den nächsten Jahren zeichnet

Ziel: Die Kosten folgen dem, was im Bild ist, nicht dem, was in der Welt ist, auf allen Wegen mit demselben WGSL.

1. **Instanzen bleiben die Einheit der Welt, Cluster werden die Einheit des Zeichnens.** Große, stillstehende Netze (nahe Stücke,
   Stellvertreter, Gebäude, Fahrzeuge) liegen als Cluster von 64 Dreiecken vor (gebacken von `modeltool`, das Format von „platte“), je Cluster
   Kugel und Normalenkegel. Ein Rechen-Shader nach `cull.wgsl` sondert Cluster aus (Sichtkegel, Kegel der Rückseiten, Pyramide der Phase 1) und
   schreibt eine Liste sichtbarer Cluster; gezeichnet wird mit einem indirekten Befehl je Pipeline (Vertex-Pulling: Cluster und Dreieck aus dem
   Index der Ecke). Kleine Netze (Pflanzenteile, Figuren) bleiben, wie sie sind. Für Basis und den Browser ist das sogar besser als heute:
   wenige Befehle statt einem je Liste. Mesh-Shader später als schnellerer Weg auf Voll, nicht als Grundlage.
2. **Schatten mit Gedächtnis.** Je Kaskade eine Tiefe der stillstehenden Werfer, die bleibt und beim Wandern verschoben wird; jedes Bild nur
   das Bewegte darüber (Stufe 1 ist der Takt dieses Prototyps). Die Werfer kommen als Cluster mit demselben Aussondern, gegen die Kaskade und
   den Test der Werfer. Ferne Schatten wie heute als Karten der Schattenhöhe.
3. **Pixel sparen, wo Pixel teuer sind**: Impostoren mit einem Vordurchgang der Deckung (nur Alpha, schreibt Tiefe) und danach schattiert mit
   frühem Tiefentest ohne `discard`; die Rauchschicht und andere feste Durchgänge nur, wenn ihr Inhalt im Bild ist; für schwache Klassen das
   Bild kleiner zeichnen und über die Zeit hochrechnen (TAA hat die Bewegung schon).
4. **Pflanzen**: nah gröbere Stufen (weniger Halme, mehr Fläche je Dreieck), ihre Schatten nur aus der ersten Kaskade oder aus einer groben
   Stufe; sie bleiben auf der GPU gesetzt.
5. **Was gleich bleibt**: Sichtbarkeit je Instanz auf der GPU, Listen von Bild zu Bild, Verdeckung in zwei Phasen, das Bild von Stil 1,
   Impostoren und Pflanzen als eigene Wege.

**Nach Klassen** (`Quality`): High alles; Medium Cluster, Schatten mit Gedächtnis, halbe Verdeckung, Pflanzen 60 %; Low ohne Verdeckung, zwei
Kaskaden im Takt, Impostoren früher, 75 % Auflösung; Browser und Telefone wie Low oder Medium, aber mit wenigen Durchgängen (auf
Kachel-GPUs kostet jedes Laden und Speichern eines Ziels), Cluster ohne Multi-Draw (ein Befehl je Pipeline), kein Mesh-Shader.

**Was „Im Bild“ von den anderen braucht.** Von „Im Speicher“: Residenz je Clustergruppe und je Stufe (nicht nur je Zelle), ein Budget für
Netze auf der GPU (vierfach dichtere Netze verdoppelten sie schon), die Unterscheidung „steht“ und „bewegt sich“ je Instanz für die Schatten,
ein Bescheid, wenn Cluster kommen oder gehen (damit die gehaltenen Schatten an der Stelle neu zeichnen). Von „Auf der Platte“: Netze als
Cluster in der Reihenfolge, in der die GPU sie liest (quantisierte Positionen, Normalen oktaedrisch, 8-Bit-Indizes je Cluster, Kugel und
Kegel), so dass beim Laden nichts umgerechnet wird; Stufen als Baum von Clustern, wenn Spiel 3 stetige Detailstufen will; Impostoren als
Atlanten im Kompressionsformat der Klasse (BC7 auf dem Desktop, ASTC/ETC2 auf Telefonen).

### Zuschnitt der Umsetzungswelle

| Stück | Was | Aufwand (Agent-Stunden) | Risiko | Was der Nutzer merkt |
| --- | --- | ---: | --- | --- |
| Z1 | Messen bleibt: `set_pass_detail` mit Tests, Überzeichnen zählen (ein Zähler je Pixel in einem eigenen Lauf), die Messung in die Testreihe als Bericht | 3 | niedrig | nichts; jede spätere Welle misst gleich |
| Z2 | Kaskaden im Takt fertig machen: Test in `render3dtest` (stillstehende Szene Byte für Byte, bewegter Werfer höchstens n−1 Bilder alt), Klassen-Vorgabe, im Fenster ansehen | 3 bis 4 | niedrig | Stadt beim Gehen rund 0,5 ms schneller; fern hängen bewegte Schatten ein paar Bilder nach |
| Z3 | Impostoren: Vordurchgang der Deckung, dann schattiert mit frühem Tiefentest | 5 bis 7 | mittel (gleiche Tiefe in zwei Pipelines, Browser) | Munster 0,4 bis 0,6 ms schneller (geschätzt) |
| Z4 | Pflanzen: nah gröbere Stufen, Schatten nur aus Kaskade 1 oder einer groben Stufe | 4 bis 6 | niedrig bis mittel (das Bild der Heide ändert sich) | Heide am Boden 1 bis 1,5 ms schneller (geschätzt) |
| Z5 | Schatten mit Gedächtnis: Tiefe der stillstehenden Werfer je Kaskade, verschoben, das Bewegte darüber; „steht“ je Instanz | 12 bis 16 | mittel bis hoch | Stadt weitere 0,5 bis 0,8 ms; Schatten kosten fast nur noch, was sich bewegt |
| Z6 | Cluster: Backen in `modeltool` (mit „platte“), Aussondern je Cluster in `render3d`, ein Befehl je Pipeline, alle Wege | 25 bis 35 | hoch | erst einmal wenig (der erste Durchgang kostet heute Pixel); die Voraussetzung für Spiel 3: Kosten folgen dem Bild |
| Z7 | Feste Durchgänge: Rauchschicht nur mit Rauch im Bild, Belichtung/Bloom/letzter Durchgang zusammenlegen, kleiner zeichnen und hochrechnen für Low | 4 bis 6 | niedrig | 0,2 bis 0,4 ms überall, auf schwachen GPUs mehr |
| Z8 | CPU: `prepare` (1 bis 4 ms, wo sich viel bewegt) aufteilen und messen, Skinning der Leute, Fahrzeuge im Gefecht | 6 bis 10 | mittel | ruhigere Bilder beim Gehen durch die volle Stadt und im Gefecht |

Reihenfolge: Z1 und Z2 zuerst (klein, sofort messbar), dann Z4 und Z3 (Munster unter 6,7 ms), Z7, dann Z5; Z6 als eigene größere Welle
zusammen mit dem Clusterformat von „platte“. Mit Z2 bis Z4 und Z7 läge die Heide am Boden nach diesen Messungen bei rund 5,5 ms und die
Stadt beim Gehen bei rund 5 ms (geschätzt aus den Teilen oben, nicht gemessen).

### Offen und Fragen an den Nutzer

- **Was nicht gemessen ist**: andere GPUs (Iris Xe, M2, Telefone, der Browser hat keine Zeitstempel); eine freie Karte (alle Zahlen unter
  der Last anderer Sitzungen, 10 bis 61 % der Karte); Überzeichnen direkt (`lib/gpu` hat keine Statistik-Abfragen; geschätzt nur über die
  Auflösung); das Fahren durch die Stadt mit dem Detail (nur Stehen und Gehen); die Kosten der Zeitstempel selbst innerhalb der Durchgänge
  (nicht eigens gemessen: die Stadt beim Gehen lag ohne Detail im Wechsellauf bei 6,1 ms, mit Detail in einem früheren Lauf unter mehr Last
  bei 6,3 ms; GAME2.md nennt 6,2 ms).
- **Frage 1**: Dürfen ferne Schatten bewegter Dinge (über 8 m in der Stadt, über rund 20 m auf dem Platz) ein bis drei Bilder nachhängen
  (Z2)? Im Bild war es nicht zu sehen; im Fenster beim Fahren könnte man es bemerken.
- **Frage 2**: Soll die Heide am Boden weniger fein werden dürfen (Z4: nah gröbere Polster, weniger Schatten von Gras), oder soll die Zeit
  anderswo herkommen?
- **Frage 3**: Cluster (Z6) jetzt als eigene Welle zusammen mit dem Format von „platte“, oder erst, wenn Spiel 3 beginnt? Für Spiel 2 bringen
  Z2 bis Z5 mehr.

### Umsetzung L2: Bild

Agent „bild" der Welle L2, Zweig `claude/l2-bild` (Basis `54eb38063`), die Stücke Z1, Z7, Z3 und Z8; Z5 ist nicht gebaut (unten, warum,
und eine Frage). Die Vorgabe des Nutzers: Nichts davon darf das Bild sichtbar ändern. Z7 und Z8 ändern kein Pixel; Z3 lässt dort, wo sich
zwei Impostoren in genau derselben Tiefe kreuzen, einzelne Pixel um wenige Stufen anders (unten, mit der genauen Variante und einer Frage).
Messdaten und Bilder: `Documents\JFLib-wip-archiv\l2-bild`.

**Gemessen wie.** RTX 2070 SUPER, 1920 × 1080, Release, offscreen; Munster mit `game2 --munster-bilder DIR --nur zeichnen` (je Ort 30
Bilder zum Aufwärmen, 180 gemessen), die Stadt mit `game2 --bench --bench-teil stadt --bench-detail --nur stehen,gehen`. Altes und neues
Programm abwechselnd, zwei Runden. **Die Karte war nicht frei**: Die Agenten „netz" und „speicher" ließen zur selben Zeit ihre Bilder und
Messungen laufen (`nvidia-smi` vor und nach den Läufen 24 bis 99 %). Die Summen je Bild schwanken darum um bis zu das Doppelte; verlässlich
sind die Teile, die sich ändern, gegen dieselben Teile im selben Lauf (die Last trifft beide gleich), und die ruhigere zweite Runde.

**Z1, das Messwerkzeug.** `Scene::set_pass_detail` bleibt, wie es ist. Neu: `Scene::set_cpu_clock(Some(uhr))` und `cpu_parts()` teilen
die Zeit der CPU in `prepare` nach Teilen auf (warten, listen, haut, fern, hoch, licht, zeit, sichten, gelaende, pflanzen; render3d hat
keine Uhr, die App gibt ihre). Das Spiel misst das Warten auf die GPU vor `prepare` jetzt getrennt (`Scene::wait_slot` zuerst): In L1
stand es mit in „render3d prepare" (3,8 / 12,2 ms im Median / 95. Perzentil unter der Last der Builds); ohne Last und ohne das Warten
sind es in der Stadt 0,7 / 0,9 ms. **Überzeichnen zählen: nicht gebaut.** `lib/gpu` kennt nur Zeitstempel; ein Zähler der
Fragment-Shader wäre eine neue Art Abfrage (Vulkans Pipeline-Statistik) in drei Backends, die Metal und der Browser so nicht haben, oder
eine Variante jedes Fragment-Shaders mit einem Zähler je Pixel. Beides ist mehr als „ohne viel"; für Z3 reichten die Zeiten.

Die Grundlage (altes Programm, zweite Runde, GPU in ms, Median; Stadt beim Gehen unter starker fremder Last):

| Teil | Stadt stehen | Stadt gehen | Heide am Boden | Heide weit | Hof | Hof unten | aus der Luft | Gefecht 73 s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| GPU je Bild, Median | 5,29 | 9,30 | 7,87 | 6,15 | 4,66 | 4,27 | 3,87 | 7,33 |
| Schatten: Instanzen | 0,80 | 1,61 | 0,15 | 0,19 | 0,33 | 0,34 | 0,14 | 0,17 |
| Schatten: Pflanzen, Gelände, Impostoren | – | – | 1,00 | 0,61 | 0,30 | 0,37 | 0,06 | 0,82 |
| Erster Durchgang: Instanzen | 2,14 | 3,55 | 0,25 | 0,39 | 0,58 | 0,71 | 0,20 | 0,32 |
| Erster Durchgang: Impostoren | – | – | **0,86** | **0,82** | **0,92** | 0,55 | **0,84** | **0,91** |
| Erster Durchgang: Gelände | – | – | 0,60 | 0,70 | 0,35 | 0,06 | 0,57 | 0,86 |
| Pflanzen zeichnen | – | – | 2,71 | 1,25 | 0,07 | 0,04 | 0,04 | 1,62 |
| Verdeckung, Zusammensetzen mit Luft | 0,80 | 0,89 | 0,87 | 0,78 | 0,78 | 0,82 | 0,69 | 0,79 |
| Rauchschicht | **0,17** | **0,19** | **0,17** | **0,18** | **0,17** | **0,19** | **0,18** | **0,24** |
| Zeitliche Glättung | 0,40 | 0,42 | 0,38 | 0,37 | 0,35 | 0,40 | 0,36 | 0,49 |
| Belichtung, Bloom, letzter Durchgang | 0,29 | 0,28 | 0,36 | 0,34 | 0,29 | 0,28 | 0,27 | 0,34 |
| Kaskaden 1 / 2 / 3: Dreiecke (Tausend) | 72 / 369 / 1 653 | 299 / 546 / 1 293 | 52 / 61 / 66 | 54 / 65 / 70 | 60 / 229 / 967 | 84 / 328 / 882 | 53 / 53 / 53 | 74 / 177 / 177 |

**Z7, Rauch nur mit Rauch im Bild.** Die Rauchschicht lief, sobald irgendwo eine Wolke lebte (Fahrzeuge, Schornsteine), mit Sortieren,
Abständen, Schicht über dem Bild und Bewegung, 0,17 bis 0,19 ms, auch wenn keine im Bild war. Jetzt schreibt `cs_smoke` selbst, ob es
etwas in die Liste gelegt hat (`smoke.wgsl` `after`, von den Kopien des Bildes auf null gesetzt): Das Sortieren läuft als indirekter
Dispatch, Abstände, Schicht und Bewegung als `draw_indirect`, ohne Wolke im Bild mit null Gruppen und null Ecken. Vorher taten sie in
diesem Fall auch nichts Sichtbares (die Schicht bleibt leer, `fs_over` und `fs_moved` verwerfen jedes Pixel), also bleibt das Bild Byte
für Byte gleich. **Heide, Hof, Luft: Rauch 0,17 → 0,03 ms, die zeitliche Glättung 0,04 ms weniger.** Wo Rauch im Bild ist (Hof unten,
Gefecht, die Schornsteine der Stadt in jeder gemessenen Ansicht), ändert sich nichts. Das Zusammenlegen von Belichtung, Bloom und letztem
Durchgang ist nicht gemacht: Zusammen kosten sie 0,3 ms, gleich wären nur Anteile des Lesens (Histogramm und erste Stufe des Bloom lesen
dasselbe Bild), mit dem Risiko, das Histogramm anders zu runden; das lohnte die 0,03 bis 0,05 ms nicht.

**Z3, Baum-Stellvertreter einmal je Pixel beleuchtet.** Im Bild von Stil 1 (`look.wgsl`) zeichnen die Impostoren jetzt zwei Durchgänge:
erst nur ihre Deckung in die Tiefe (`fs_look_impostor_cover`: die vier Bilder des Atlas, ihr Alpha, das Muster der Überblendung; keine
Normalen, kein Licht, keine Farbe), dann denselben Fragment-Shader wie vorher mit Tiefe *gleich* und ohne Tiefe zu schreiben. Der frühe
Tiefentest lässt so nur das vorderste Pixel jedes Baums schattieren; vorher wurde jeder Baum, der beim Zeichnen gerade vorn lag, mit
weichen Schatten und Himmelslicht schattiert und vom nächsten überdeckt. Die Deckung im ersten Durchgang ist dieselbe Rechnung wie das
`discard` im zweiten (derselbe Code, dieselben Ableitungen), der zweite behält seinen Shader. **Impostoren 0,82 bis 0,92 → 0,31 bis 0,39
ms an allen Orten mit Wald** (Hof unten 0,55 → 0,21). Die Pipelines entstehen mit dem Bild von Stil 1 (`look.rs` `Pipes::impostor_cover`,
`impostor_lit`); der Weg ohne Stil 1 (`imp_draw`) bleibt, wie er war.

**Eine Abweichung bleibt, an einzelnen Pixeln**: Wo sich zwei Impostoren genau in derselben Tiefe kreuzen (ihre Vierecke schneiden sich, an
einer Handvoll Pixeln je Bild), behielt der eine Durchgang den ersten gezeichneten, der Test *gleich* lässt den letzten durch. Das macht in
43 der 270 Bilder von Munster 1 bis 219 Pixel um höchstens 9 von 255 anders, wo die beiden Läufe des alten Programms gleich sind (Bilder
mit Bäumen hinter Fahrzeugen, Hubschraubern, dem Jet). Sehen kann man das nicht, Byte für Byte ist es nicht. Ausprobiert, um es genau zu
machen: die Deckung eine Stufe von `f32` weiter hinten schreiben (`frag_depth`) und den beleuchteten Durchgang mit *größer* und
Tiefe-Schreiben zeichnen, dann kommt wie früher nur das erste Fragment durch. Das Bild war damit bis auf das Rauschen des alten
Programms gleich (die 45 Bilder des Jets: 42 Byte für Byte gleich mit dem alten Programm statt 26, zwei Läufe des alten: 43), **aber der Gewinn war weg** (Impostoren 0,97 statt 0,35 ms): Ein Shader mit
`discard`, der Tiefe schreibt, bekommt auf NVIDIA keinen frühen Tiefentest. Genau und schnell wäre eine Variante des beleuchteten Shaders
ohne `discard` (eine Konstante der Pipeline; die Deckung entscheidet dann allein der erste Durchgang): nicht mehr gebaut, Frage unten.

**Was es zusammen bringt** (GPU je Bild, Median, zweite Runde; das 95. Perzentil hing an der fremden Last und ist nicht zuzuordnen):

| Ort | GPU vorher | nachher | Impostoren vorher → nachher | Rauch vorher → nachher |
| --- | ---: | ---: | ---: | ---: |
| Heide am Boden | 7,87 | **7,14** (−0,73) | 0,85 → 0,35 | 0,17 → 0,03 |
| Heide weit | 6,15 | **5,48** (−0,67) | 0,82 → 0,33 | 0,18 → 0,03 |
| Hof | 4,66 | **3,87** (−0,79) | 0,92 → 0,34 | 0,17 → 0,03 |
| Hof unten | 4,27 | **3,93** (−0,34) | 0,55 → 0,21 | 0,18 → 0,19 (Rauch im Bild) |
| aus der Luft | 3,87 | **3,19** (−0,68) | 0,84 → 0,39 | 0,18 → 0,03 |
| Gefecht nach 73 s | 7,33 | **6,80** (−0,53) | 0,91 → 0,33 | 0,24 → 0,24 (Rauch im Bild) |
| Gefecht nach 109 s | 6,51 | **5,87** (−0,64) | 0,92 → 0,31 | 0,24 → 0,24 (Rauch im Bild) |
| Stadt stehen, gehen | | unverändert | – | 0,17, 0,19 (Rauch im Bild) |

Die erste Runde, unter mehr fremder Last, zeigt dieselben Teile (Impostoren 0,85 → 0,35 auf der Heide, 2,4 bis 2,6 → 0,33 im Gefecht unter
Last), die Summen aber um bis zu 5 ms verrauscht.

Die Heide am Boden ist um 0,73 ms im Median schneller (verlangt: 0,5 ms). **Die Stadt ändert sich nicht**: Sie hat keine Impostoren, und ihr
Rauch (Schornsteine, Staub der Wagen, Brunnen) ist in jeder gemessenen Ansicht im Bild. Die verlangten 0,7 ms beim Gehen bringen die
Stücke hier nicht; sie lägen in den Kaskaden (Z5, unten).

**Z8, die Vorbereitung auf der CPU.** In L1 standen für die Stadt mit Leben 3,8 / 12,2 ms; darin waren das Warten auf die GPU und die Last
der Builds. Ohne beides kostet `prepare` selbst in der Stadt 0,7 / 0,9 ms (Stehen am Markt, die Kamera dreht sich; das Warten davor 0,1 /
0,12 ms), auf der Heide 0,6 / 0,7 ms, im Gefecht 2,1 / 2,5 ms. In der Stadt teilt es sich so auf (Median / 95. Perzentil, unter etwas
Last): haut 0,52 / 0,68, zeit 0,43 / 0,56, hoch 0,08 / 0,13, listen 0,03 / 0,05, der Rest je unter 0,02 ms. Fast alles ist „haut" (die Kugeln der Figuren aus ihren Gelenken, je Figur und Bild) und „zeit" (was sich für die
zeitliche Glättung bewegt hat). Beide rechnen weiter genau dasselbe, nur ohne die Speicheranforderungen je Figur und Bild:
`posed_sphere` hält bis zu 64 Kugeln auf dem Stapel statt in einem neuen `Vec`, `prepare_temporal` merkt sich die Figuren des letzten
Bildes in einem wiederverwendeten Bitfeld statt in einem neuen `BTreeSet` und behält seine Puffer. Danach: **zeit 0,43 / 0,56 → 0,04 / 0,05
ms** (am Markt still) bis 0,25 / 0,41 ms (beim Drehen, unter Last); haut bleibt bei 0,5 ms: Das ist die Rechnung in `f64` über die
Kugeln jedes Gelenks jeder Figur in jedem Bild, und sie in `f32` oder seltener zu rechnen änderte die Kugeln der Sichtbarkeit und der
Detailstufen. Das 95. Perzentil der Stadt ist damit nicht „deutlich" kürzer als heute gleich gemessen (0,9 ms); es war nie 12 ms.

**Z5, Schatten mit Gedächtnis: nicht gebaut, weil es nicht genau ginge.** Die Idee war, je Kaskade die Tiefe des Ruhenden zu behalten
und nur das Bewegte darüber zu zeichnen, mit derselben Tiefe wie heute. Für eine Kamera, die sich bewegt oder dreht, gibt es diese
Tiefe aber nicht ohne neu zu zeichnen:

- Der Mittelpunkt einer Kaskade liegt auf der Blickachse (die ferne der Stadt 60 m voraus, 147 m breit, 7 cm je Texel); dreht sich die
  Kamera um 0,1°, wandert sie um ein Texel. Beim Gehen wandert sie fast jedes Bild, beim „Stehen" der Messung auch (die Kamera dreht sich
  einmal in 10 s).
- Ihre Tiefe läuft mit der Kamera entlang der Sonne mit (nicht auf Texel gerastert); jede Bewegung mit einem Anteil zur Sonne verschiebt
  alle Tiefenwerte.
- Die Detailstufe jedes Werfers wählt die Kamera nach ihrem Abstand (`cull.wgsl` `pick`, auch in den Kaskaden), ebenso der Test der
  Werfer (`set_shadow_casters`).

Eine gespeicherte Tiefe, um ganze Texel verschoben und um den Tiefenversatz korrigiert, ist darum nicht dieselbe wie eine neu gezeichnete:
Die Ecken liegen nach der Rundung in `f32` um bis zu etwa 1e-4 Texel anders (eine Kante trifft dann gelegentlich eine Texelmitte anders),
die Tiefen um eine Rundung, und Werfer mit Detailstufen behielten die Stufe von damals, bis ihr Stück neu gezeichnet wird. Sehen würde man
das nicht, aber Byte für Byte gleich wäre es nicht, und das alte Programm ist in der Stadt Byte für Byte reproduzierbar (es gibt dort
kein Rauschen, in dem es verschwände). Genau gleich wäre nur ein Speicher, der gilt, solange die Kamera völlig stillsteht; den gibt es in
keiner Messung und im Spiel kaum, darum habe ich ihn nicht gebaut. Auch der zweite Gedanke, Werfer aus der fernen Kaskade wegzulassen,
deren Schatten nur in den nahen Kaskaden liegen kann, ist nicht einfach genau: Empfänger hinter der Kugel einer nahen Kaskade (bei
tiefer Sonne entlang ihres Strahls) nehmen die ferne Kaskade, und ob es dort sichtbare gibt, sagt nur der Sichtkegel.

**Frage an den Nutzer**: Darf der Schatten des Ruhenden aus einem gespeicherten, verschobenen Bild kommen, wenn er sich vom neu
gezeichneten nur um Rundungen unterscheidet (Kanten um Bruchteile eines Tausendstels Texel, einzelne Pixel um 1 bis 2 von 255, nie ein
Schatten später als die Bewegung)? Dann ist Z5 als eigenes Stück machbar (geschätzt 12 bis 16 h, Stadt beim Gehen nach L1 0,5 bis 0,8 ms).
Wenn nicht, bleiben für die Kaskaden der Stadt nur Cluster (Z6, L3).

**Der Beweis, dass sich das Bild nicht ändert.**

- **Munster**, `game2 --munster-bilder` (alle 270 Bilder; für die Vergleiche ohne die Messblöcke `zeichnen` und `kosten`, die nach den
  Bildern kommen: `--nur 0,1,anhaenger,arbeit,bruecke,fahr,heli,jet,krater,luft,schlacht`). Zwei Läufe des alten Programms: 241 Byte für
  Byte gleich, 29 an 1 bis 19 Pixeln um bis zu 17 Stufen anders (das Rauschen des Renderers, wie in „Platte, Teil 1"). Das neue gegen das
  alte: **207 bzw. 209 Byte für Byte gleich**, die übrigen an 1 bis 219 von 2 073 600 Pixeln um höchstens 9 Stufen (ein einziges Pixel über
  8); 43 davon sind die Kreuzungen gleich tiefer Impostoren (Z3, oben), der Rest das Rauschen. Mit der genauen Variante von Z3 (sonst
  derselbe Code: Rauch und CPU wie hier) waren 246 Bilder mit jedem der beiden alten Läufe gleich, also mehr als zwei Läufe des alten
  untereinander: Z7 und Z8 ändern kein Pixel. (`fahr_t_90m` gibt es zweimal, der zweite Panzer überschreibt das Bild des ersten; wer
  während eines Laufs vergleicht, sieht kurz einen ganz anderen Panzer.)
- **Die Stadt**, `game2 --ansichten` (16 Orte, morgens und abends): zieht keine Impostoren, ihr Rauch ist im Bild; von den Stücken hier
  berührt sie nur Z8, das dieselben Werte rechnet. Ihre Bilder rauschten diesmal unter der Last der anderen Agenten: Lauf 2 und 3 des alten
  Programms waren gleich, Lauf 4 und 5 wichen davon und voneinander in 26 der 32 Ansichten ab (die Helligkeit der Belichtung, einige
  Stufen), jeder erste Lauf eines Programms überall. Der erste Lauf des neuen war mit Lauf 2 und 3 des alten in **30 von 32 Ansichten Byte
  für Byte gleich** (die beiden übrigen: `hohe_strasse` an einzelnen Pixeln), spätere wichen ab wie die späteren des alten.
- `game2 --sums` (Stadt): `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `welt=c403816dac1bf0a1`, `werkbank=7ebf31e3e8d20e67`
  mit altem und neuem Programm. render3dtest unter Windows alle 68 Skripte grün (darin `shaders`: die eingebetteten SPIR-V sind, was `wgsl::compile` macht, und die
  Referenzbilder), unter Linux (WSL) ebenso 68 von 68; `game2 --check` 6 608 578 Prüfungen, `--test munster,panzer,jet` 12 814 Prüfungen
  bestanden (Windows), die zehn Testskripte von game2 grün unter Windows und Linux (darin `check.uis`; `--test munster,panzer,jet` lief
  unter Linux nicht mehr); `cargo check -p jflib` für die vier Ziele mit und ohne `std`, `build_rs.py check` und `gendoc --check` grün.

**Geänderte gemeinsame Dateien**: `render3d/lib.rs` (`sort_steps`, eine Konstante), `scene.rs` (`set_cpu_clock`, `cpu_parts`, die
Marken in `prepare`, `posed_slots` entfernt), `szene.rs` (das Warten vor `prepare` getrennt, die Teile in `Stats`), docs/API.md.

**Werkzeuge**: `game2 --bench ... --bench-detail` und `--munster-bilder DIR --nur zeichnen` drucken jetzt auch „render3d prepare nach
Teilen" und das Warten auf die GPU. Im Archiv: `vergleich.py` (zwei Ordner von PNG Byte für Byte und Pixel für Pixel), `auswerten.py`
(die Berichte der Messläufe als Tabelle), die Logs der Läufe.
