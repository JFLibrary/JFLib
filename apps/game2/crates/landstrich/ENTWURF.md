# Landstrich, der volle Generator: Entwurf (23.12.2026)

Auftrag des Nutzers, wörtlich zusammengefasst: „richtige hochwertige Maps", nicht „Deko als Hintergrund der Kaserne". Ziel: das Gefühl, **einen ganzen Abschnitt
von Google Maps** vor sich zu haben, aber erzeugt. Im Einzelnen:

1. Jedes Land ein **vollständig anderes** Gelände, nicht dasselbe Gebirge mit 2 % Unterschied.
2. Ein Straßennetz, das **Sinn ergibt**, dazu Wald- und Feldwege, auch durch die Gebirge.
3. **Echte Dörfer**, mehr Dorfarten.
4. **Richtige Städte** mit richtigen Straßenzügen (keine 500 m geraden Straßen mit einfachen Häusern), mehr Gebäude, mehr Stadtarten: ein Generator, der Tausende
   völlig unterschiedliche Städte kann.
5. **Rechteckige Felder** mit verschiedenen Pflanzen.
6. **Flüsse und Seen** deutlich hochwertiger.
7. **Brücken** im Detail, hier und da bereits gesprengt, sodass man den Brückenleger braucht.
8. Eine **gesamte, schlüssige Karte**.
9. Jede Stadt hat ihre **eigene kleine Kaserne**, die man einnimmt und bei der man danach anfangen kann (Nachschub kommt später dort an).
10. **Wälder** voll ausgebaut, kein grüner Block.
11. **Gebirge** belebt mit Straßen und Hütten. „Es muss sich lohnen, durch die Wälder zu fahren statt der Straße."
12. **Schienennetz**: Panzer von der Hauptkaserne in die Städte.
13. Karten nach **Kategorien** (`Zone`): jetzt nur Mitteleuropa; Russland, Afrika später. Nichts Mitteleuropäisches fest verdrahten, was eine Zone sein müsste.

## Feste Maße

Region x -6 .. 94 km, z -30 .. 30 km (-z = Norden), dazu 3 km Rand (`RAND`). Zwei Hauptkasernen: der Übungsplatz Munster bei (0, 0), derselbe noch einmal bei (88 000, 0).
Innerhalb 1250 m um beide zeichnet und rechnet das Spiel seine eigene Karte; dort ist der Boden 12 m hoch, und **ein Fluss läuft hindurch**: Spiegel 6,0 m, 24 m breit, er kommt bei
(1190, -1960) von Norden an, verlässt den Platz bei (930, 1280) und läuft über (935, 1960) nach Süden (28 m breit) weiter; im Osten ebenso, + 88 000 in x. Beide Plätze brauchen bis etwa 4 km
ringsum ebenes Land (`EBEN`), Straße und Bahn kommen von Süden an das Tor (120, 2060).

## Ablauf und wer was schreibt

| Stufe | Datei | liefert |
|---|---|---|
| Landschaft | `landschaft.rs`, `form.rs` | Grundplan des Landes, Höhen (50 m), Bodengüte, Gipfel, Pässe |
| Wasser | `wasser.rs` | Ströme, Bäche, Seen, Altarme, Inseln, Stauseen; Betten; Strömung |
| Orte wählen | `orte.rs` | wo Städte, Dörfer, Weiler liegen und warum |
| Netz | `netz.rs`, `bahn.rs`, `bruecken.rs` | Straßen, Schienen, Brücken; die Einfahrten jedes Orts |
| Siedlung | `siedlung/` | was in jedem Ort steht (`Bestand`, `typen.rs`), seine kleine Kaserne |
| Flur | `flur.rs`, `wald.rs` | Felder, Wege, Wälder, Hütten |
| Bild | `apps/game2/src/bild_land/` | alles, was man sieht |
| Boden | `game2_core/land*.rs` | worauf man fährt, geht, landet; Einnehmen |

`typen.rs` ist der Vertrag zwischen allen: Wer etwas braucht, ergänzt dort (Varianten hinten anhängen), nimmt nichts weg und sagt es im Commit.

## Regeln

- `no_std`, `#![forbid(unsafe_code)]`, keine Abhängigkeiten. Nur ganze Zahlen, `f32` und `math.rs`: überall dasselbe Land. Zufall nur aus `rng.rs`/`noise.rs` mit dem Samen.
- Ortskoordinaten um die Ortsmitte, damit `f32` bei 90 km genau bleibt.
- Deutsche Namen im Code, englische Kommentare, wie in `game2_core`. Keine Marken, keine Hoheitszeichen, keine echten Städte.
- Gesamtzeit eines Landes: höchstens rund zwei Minuten auf einem 12-Kerner (`Werk::viele` für alles, was sich teilen lässt). Speicher höchstens rund 1,5 GB.
- Nichts am Platz Munster selbst und an der Stadt Gerbersheim ändern: Ohne `Land` bleibt jedes Bild und jede Summe gleich.
- Kein Bau in der Hauptkopie. Nichts pushen.
- Prüfen heißt ansehen: Karten und Bilder öffnen, nicht nur zählen.

## Landschaft und Wasser: was da ist (Stand 23.12.2026)

Reihenfolge in `Land::neu`: `entwurf::entwerfen` (Grundplan) → `stroeme::fluesse` (Flüsse des Plans, Kanäle) → `form::formen` (Relief, 200 → 100 → 50 → 25 m) → `Wasser::neu` → `Landschaft::neu`.
`Land::allein(seed, zone, werk)` macht nur das Land (rund 11 bis 15 s auf zehn freien Kernen, rund 0,55 GB), genau das von `Landstrich::neu`.

**Grundplan** (`landschaft::Grundplan`, 16 Arten: `seed % 16`, also sind sechzehn Samen hintereinander sechzehn Länder): Kammgebirge, Massiv (eines, zwei, langer Zug), Schichtstufenland, Graben (quer, oder längs mit
beiden Plätzen darin), Vulkanland, Hochgebirgsrand, Seenplatte, Börde, Stromland, Küste (Nord oder Süd, mit oder ohne Haff), Heide und Moor, Sandstein, Karst, Rumpfhochland, Becken, Hügelland. Dazu kommen je Land null
bis fünf Zutaten (`Form`) an freien Stellen. Ein `Baustein` hat Ort, Richtung, Länge, Breite, Höhe; `Plan::stelle(x, z)` sagt, was der Plan an einer Stelle will, bevor Wasser lief.
Eine neue Zone bekommt ihren eigenen Entwerfer neben `entwurf.rs`; die Bausteine, das Wasser und die Erosion sind nicht mitteleuropäisch.

**Feld**: Schritt 25 m (nicht mehr 50). Höhen von etwa -40 m bis 1900 m; an den Plätzen 12 m.

**Wasser** (`Landstrich::wasser`): `fluss`, `see`, `nass`, `spiegel`, `bett`, `stroemung` wie bisher. `fluss` reicht `wasser::WEIT` = 64 m vom Ufer, `see` bis 3 km; das Meer ist der See Nummer 0.
`baender` (Mittellinie, halbe Breite, Spiegel je Punkt, wohin), `seen` (Ringe `rand`, `inseln`), `zelle(x, z)`, `ufer(x, z)`, `kiesbett(x, z)`, `wall(x, z)`, `waelle` (Deiche, Dämme, Staumauern), `schleusen`,
`seeflaeche(kasten, n, mehr)` (stehendes Wasser als Dreiecke). `stroeme` und `baeche` sind dieselben Bänder in der alten Form.

**Landschaft** (`Landstrich::landschaft`): `boden(x, z)` → `Boden { guete, naesse, gestein, stufe, wald, moor, heide, berg }`, `insel(x, z)` (vom Festland nur über Meer oder See zu erreichen), dazu `gipfel`,
`paesse`, `aussichten`, `gegenden` mit Namen, `plan`.

**Prüfen**: `relief::malen` zeichnet das nackte Land (`Art::Hoehen` oder `Art::Natur`).

## Siedlung: was in jedem Ort steht (`siedlung/`)

`siedlung::planen(&Auftrag) -> Bestand` plant einen Ort für sich, nur aus seinem Samen und dem Boden, den er erfragt (`hoehe`, `frei`, `wasser`); `orte::planen` ruft es für alle Orte auf
allen Kernen (rund 2 100 Orte in 1,5 bis 2 s). Reihenfolge wie bei einer Stadt, die wächst:

1. **Hauptlinien** (`plan.rs`): Markt und alter Kern nach der Stadtart (Mauer, Wallgrün, Bastionen, Raster, Fächer vor dem Schloss, Dombezirk, Kurpark ...), Ufer, Bahn mit Bahnhof und Gleisfeld, die
   Straßen der Region bis zum Markt (`suche.rs`: Wege über den Boden, wie er liegt), Ringe, die großen Standorte (Werk, Zeche, **Kaserne**), zuletzt der Stadtrand (`Bestand::umriss`).
2. **Ebener Graph** (`linien.rs`) aus allen Linien, daraus Flächen; große Flächen werden zu Vierteln, Viertel zu Blöcken geschnitten (`teilen.rs`): Jeder Schnitt ist eine Straße, die an einer Straße beginnt,
   dem Richtungsfeld folgt (Nachbarstraßen, Hang, Ufer, festes Raster) und an einer Straße endet. Schleifen und Stichstraßen für die Siedlungen ab 1970.
3. **Viertel** (`stadt.rs`, `viertel.rs`) nach Lage, Alter, Bahn, Wasser, Hang, Wind und dem Charakter der Stadt (`charakter.rs`).
4. **Grundstücke** (`parzellen.rs`) entlang der Straßen, Ecken zuerst; darauf **Häuser** aus mehreren Trakten (`haus.rs`, `hof.rs`), Anlagen mit eigenem Block (`anlagen.rs`, `werke.rs`).
5. **Straßenbild** (`strassenbild.rs`): Bäume, Laternen, Autos, Stadtmauer mit Toren, Kaimauern, Brücken, Schranken.

Dörfer (`dorf.rs`, 14 Arten, 4 Arten Weiler) und Einzelplätze (`einzel.rs`, 16 Arten) nehmen dieselben Teile. `pruefen.rs` sagt für jeden Ort, ob alles gilt: nichts auf der Fahrbahn, nichts im Wasser, nichts
ineinander, alle Straßen hängen zusammen, jede Einfahrt hat Anschluss, jede Straße über Wasser eine Brücke, jede Stadt ihre Kaserne mit Tor, Stellplätzen und freiem Landeplatz.

Was andere davon brauchen: `Bestand::umriss` (bis hierher keine Felder; `Ort::bebaut`, `Ort::gebaut`), `Bestand::bruecken` (Straßen des Orts über Wasser, noch ohne Höhe), `Bestand::gleise` (Nebengleise, Anschluss
der Kaserne bis zur Rampe), `Bestand::kaserne`, `Bestand::typ`. Trakte mit `ab > 0` stehen auf anderen oder schweben (Bahnsteigdächer, Kranausleger, Mühlrad).
