# Leistung der Engine: Forschungswelle L1 (18.12.2026)

Die Frage des Nutzers: Wie Welten, Texturen und Objekte geladen werden, muss von Grund auf so entwickelt werden, dass es auch für komplexe
Spiele trägt; der Übungsplatz Munster (3 GB und mehr für eine Welt und einige Fahrzeuge im Spielzeug-Look) ist der Prüfstein. Diese Welle
forscht nur: Sie misst, probiert Entwürfe als Prototypen aus und schlägt die Umsetzungswelle vor. Drei Agenten, ein Abschnitt je Agent:

| Abschnitt | Frage |
| --- | --- |
| [Auf der Platte](#auf-der-platte) | was auf der Platte liegt und wie es gelesen wird: Formate, Kompression, Teilen |
| Im Speicher | was wann im Speicher und auf der Grafikkarte ist: Nachladen, Budgets |
| Im Bild | was GPU und CPU je Bild ausgeben: Verdecken, Zeichnen von der GPU aus, Durchgänge |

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
