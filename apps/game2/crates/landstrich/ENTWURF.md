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

Region x -8 .. 96 km, z -30 .. 30 km (-z = Norden), dazu 3 km Rand (`RAND`). Zwei Hauptkasernen: der Übungsplatz Munster bei (0, 0), derselbe noch einmal bei (88 000, 0).
Innerhalb 1250 m um beide zeichnet und rechnet das Spiel seine eigene Karte; dort ist der Boden 12 m hoch, und **ein Fluss läuft hindurch**: Spiegel 6,0 m, 24 m breit, er kommt bei
(1190, -1960) von Norden an, verlässt den Platz bei (930, 1280) und läuft über (935, 1960) nach Süden (28 m breit) weiter; im Osten ebenso, + 88 000 in x. Beide Plätze brauchen bis etwa 4 km
ringsum ebenes Land (`EBEN`), Straße und Bahn kommen von Süden an das Tor (120, 2060).

**Das Spielfeld** (Runde 2, 23.12.2026). Zwei Seiten, West und Ost.

- `WELT` (x -1,9 und 89,9 km): Dahinter steht nichts von Menschen, nur Wiese mit Baumgruppen (`jenseits(x)`). Flugzeuge wenden dort; ihre Grenze beginnt 4,1 km hinter dem Zaun (`flugplatz::LANDRAND`),
  Fahrzeuge werden ab 4,1 km langsamer und stehen nach 750 m (`land_spiel::umkehren`), ohne Wand.
- `ROT` (x 5,5 und 82,5 km): zwischen Kaserne und dieser Linie nur kleine Dörfer und Weiler, dazu je Seite **zwei Stützpunkte** (`OrtArt::Stuetzpunkt`, `siedlung/stuetzpunkt.rs`) im Norden und Süden.
- `MITTE` (x 44 km): die Front am Anfang. Dort liegt immer eine Großstadt (x ± 4,5, z ± 6 km), die größte des Landes, am Hauptfluss, an Autobahn und Bahn.
- `tiefe(x)`: wie tief ein Ort im Land seiner Seite liegt.

## Ablauf und wer was schreibt

| Stufe | Datei | liefert |
|---|---|---|
| Landschaft | `landschaft.rs`, `form.rs` | Grundplan des Landes, Höhen (50 m), Bodengüte, Gipfel, Pässe |
| Wasser | `wasser.rs` | Ströme, Bäche, Seen, Altarme, Inseln, Stauseen; Betten; Strömung |
| Orte wählen | `orte.rs` | wo Städte, Dörfer, Weiler liegen und warum |
| Netz | `gitter.rs`, `trassen.rs`, `netz.rs`, `anschluss.rs`, `bahn.rs`, `bruecken.rs` | Straßen, Schienen, Brücken; die Einfahrten jedes Orts |
| Arten der Städte, Halden | `arten.rs`, `halden.rs` | `Ort::typ`; Berge aus Abraum im `Feld` (`Landstrich::besiedeln`) |
| Siedlung | `siedlung/` | was in jedem Ort steht (`Bestand`, `typen.rs`), seine kleine Kaserne |
| Wegenetz | `wege/` | Straßen der Region und der Orte als ein Graph: Kanten, Knoten, ihre Flächen; räumt weg, was im Weg stünde |
| Flur | `flur.rs`, `wildnis.rs` | Felder, Wege, Wälder, Hütten |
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

**Grundplan** (`entwurf.rs`, `landschaft.rs`): 16 Arten Land (`seed % 16`, also sind sechzehn Samen hintereinander sechzehn Länder). Ein Land besteht aus drei Schichten:

1. **Landschaften** (`Raum`, `Raumart`): neun Naturräume füllen das ganze Land, je Seite vier, einer in der Mitte: Börde, Gäu, Hügelland, Waldberge, Moränen, Heide, Niederung, Hochfläche. Welche, sagt die Art des
   Landes (`zeichnen`, die Tafel am Anfang); zu wem eine Stelle gehört, der nächste Mittelpunkt mit gebogenen Grenzen und 3,6 km Übergang (`raeume_an`).
2. **Einzelnes darauf** (`Baustein`, `Form`): Gebirgszüge (`zug`: Teile von 10 bis 21 km mit Lücken, versetzt, dazu einzelne Vorberge), Massive, Kämme, Stufen, Graben, Vulkane, Tafelberge, Hochflächen, Moränenbögen, Moore.
   Keine Form reicht über das ganze Land. Umrisse haben Sporne und Buchten (`rund`). Große Berge stehen nicht aufgeklebt in der Ebene, sie haben ein Vorland (`Baustein::vorland`): Sporne, einzelne Hügel davor,
   Täler, die hineinreichen, ein welliger Fuß. Ein Graben hat gebogene Ränder, ungleiche Stufen, runde Enden und Hügel vor der Kante.
3. **Wasser**: ein Hauptfluss durch das Becken der großen Stadt (`Plan::mitte`), je Seite ein Nebenfluss, die beiden Platzflüsse; Seen nur, wo der Plan einen gräbt (`Mulde`, `grosser_see`, `seengruppe`): Jede andere Senke wird Wiese.
   Um einen See nimmt das Land bis 800 m seine Höhe an (`form.rs`, `seeorte`), sonst liefe er aus.

`entwerfen` zeichnet **150 Pläne** und beurteilt sie (`urteil`: Berge, Hügel, nasses und ebenes Land je Seite, Vielfalt, keine Landschaft über ein Drittel); die 56 besten bekommen ihre Flüsse, gerechnet auf allen
Kernen, und müssen beiden Seiten einen etwa gleich weiten Weg zur Mitte lassen (`zur_mitte`, Straße und Bahn); der fairste gilt.
`Plan::ruhig` hält das Becken der Stadt, die Stützpunkte und das Land hinter den Kasernen frei von Bergen; `Plan::stelle(x, z)` sagt, was der Plan an einer Stelle will, bevor Wasser lief.
Eine neue Zone bekommt ihren eigenen Entwerfer neben `entwurf.rs`; die Bausteine, das Wasser und die Erosion sind nicht mitteleuropäisch.

**Flussläufe** (`flusslauf.rs`, 24.12.): Ströme, Flüsse und Bäche laufen in weiten, ruhigen Bögen (`wandern`: eine kurze Welle auf einer langen, in Flussbreiten gezählt; `stroeme::beruhigen` rundet die Leitlinie je nach
Breite). Enge Schlingen gibt es nur auf ausgesuchten Strecken (`schlingen`: zusammen gut ein Zehntel der Länge, je 30 bis 60 Flussbreiten lang, in ebener, breiter Aue, nicht bei der großen Stadt und den Stützpunkten);
nur dort rechnet `schlaengeln` das Wandern des Flusses mit Durchbrüchen und Altarmen. `pruefen::laeufe` misst je Gewässer Lauf durch Luftlinie und den Anteil enger Strecken.

**Der Boden, auf dem man geht**: `form::genau(feld, x, z, salz)` (steckt in `Landstrich::hoehe`, `offen`, `roh`): das 25-m-Feld, dazu Runsen an Hängen ab rund 15 %, Ackerterrassen in manchen Gegenden, kleine Wellen.
Außen an Flussbiegungen steht der Talrand steil und nah am Wasser, innen läuft er lang aus.

**Orte** (`orte::waehlen`): Kandidaten nach Boden, Fluss und Ebenheit; dann **2400 Versuche**, Städte zu setzen, je Seite gleich viele in gleicher Tiefe (`TIEFEN`), mit gleicher Fläche, gleich weit nach Straße und Bahn
(`Wegweite`: vier Fluten über das Straßengitter, also die Wege, die gebaut werden können, nicht die Luftlinie), ohne Spiegelbild; der fairste gilt. Dörfer je Seite höchstens gleich viele.

**Prüfen**: `pruefen::spiel(&land)` sagt zu jedem Punkt eine Zahl (Mitte, Städte und Häuser je Seite, Wege nach Straße und Bahn, Berge, Wald, Wasser, Brücken, Tiefe) und was falsch ist.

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
3. **Viertel** (`stadt.rs`, `viertel.rs`) nach der Art der Stadt (`gesicht.rs`: Ringe und Anteile), Lage, Bahn, Wasser, Hang und Wind.
4. **Grundstücke** (`parzellen.rs`) entlang der Straßen, Ecken zuerst; darauf **Häuser** aus mehreren Trakten (`haus.rs`, `hof.rs`), Anlagen mit eigenem Block (`anlagen.rs`, `werke.rs`).
5. **Straßenbild** (`strassenbild.rs`): Bäume, Laternen, Autos, Stadtmauer mit Toren, Kaimauern, Brücken, Schranken.

**Kein Stück ohne Nutzen** (`hofraum.rs`, Runde 2): Was Häuser und Wege in einem Block übrig lassen, wird ein `Raum` (Raster von 1,4 m). Aus ihm nimmt `fuellen` je nach `Sitte` (dicht, alt, grün,
Siedlung, Garten, Campus) das größte freie Rechteck und macht daraus Garagen, Stellplätze, Werkhof, Spielplatz, Wiese mit Wäsche, Gärten mit Zaun und Laube. `hofgarten` richtet den Garten hinter
einem einzelnen Haus ein, `gewerbehof` einen Betriebshof, `dorfgruen` Obstgärten in Reihen, Beete, Koppeln hinter den Höfen (nur bis 52 m von einem Haus). Geschlossene Reihen haben Durchfahrten.

**Ufer in der Stadt** (`uferzone.rs`): je Seite Hafen, Promenade, Kai, Wiese oder Natur. Kräne stehen nur an einer Hafenkante, mit Gleis und Ladung dahinter. `kai.rs` (`Landstrich::kais`) hebt den
Boden hinter einer Kaimauer auf eine Ebene; `Landstrich::hoehe` kennt ihn, Bild und Körper damit auch.

Eine Kaimauer ist ein breiter Block (`kai::BLOCK`, 45 cm zum Land, 2,4 m über das Wasser), weil das Bodennetz alle 2 m einen Punkt hat: So tritt keine Schräge des Bodens vor den Stein. Das Wasser
liegt bei jeder ihrer Linien auf derselben Seite.

**Jede Stadt ist eine andere** (24.12.2026). Vorher würfelte jede Stadt ihre Art für sich, und die Art änderte nur ihre innersten 300 m: überall gleiche Blöcke, gleiche Traufen, alle Farben gemischt.
Jetzt hängt alles gemeinsam an der Art:

| Wo | Was es entscheidet |
|---|---|
| `arten.rs` | welche Art jede Stadt des Landes ist (`Ort::typ`), für alle zugleich: passt sie an den Ort (`eignung`: Hafen nur am breiten Wasser, Burg nur am Hang, Zeche nur an der Bahn), keine zwei gleichen nah beieinander, bei Großstädten nie (`sippe`), auf beiden Seiten etwa gleich viele Häuser (`dichte`). Die große Stadt der Mitte ist in jedem Land eine andere und zählt für keine Seite |
| `siedlung/gesicht.rs` | **die Tafel der Arten**: `Farbwelt` (Wände alt, Block, Siedlung; Dächer: der erste Ton herrscht zu rund 90 %), Geschosse, eine Traufe für alle (`gleich`), Größe des Kerns, Körnung, `Umriss` (dicht, Band, Eckig, Finger, Dörfer, frei), was in welchem Ring steht (`ringe`), wovon es nur einen Anteil gibt (`quoten`), wie gerade, wie grün |
| `plan.rs::anlage` | der Grundriss: Gitter mit Alleen (`Blockstadt`), Ring um Bürohäuser (`Metropole`), Kreise um einen Platz (`Gartenstadt`), Quadrat aus Quadraten (`Planstadt`), Stern mit Bastionen (`festung`, Graben: `strassenbild::graben`), Fächer vor dem Schloss, zwei Städte an zwei Ufern, ein Haufen Dörfer (`doerfer`; Großstädte schlucken zwei bis vier davon) |
| `viertel.rs` | Viertel, die nur manche haben: `City` (Büroblöcke, Türme bis rund 40 Geschosse), `Block` (geschlossen, eine Höhe, in der Gitterstadt abgeschrägte Ecken), `Riegel` (alle in einer Richtung), `Arbeiter` (Zeilen hintereinander), `Speicher`, `Hotels`, `Hoefe` (Kollegs um Rasenhöfe) |
| `anlagen.rs::platz_ausstatten` | was auf Plätzen steht (`Platzart`): Marktstände mit Brunnen, Schmuckplatz mit Beeten, Plattenplatz mit Wasserbecken, Karree (Plattenwege über Kreuz, dazwischen Rasen oder ein Markt, ringsum zwei Baumreihen), Werktagsplatz mit Autos |
| `bau.rs::belag` | Kopfstein, Pflaster oder Asphalt |
| `halden.rs` | Berge aus Abraum neben Zechen und großen Werken, 34 bis 86 m hoch, 24 Grad steil (man fährt hinauf), im Höhenfeld selbst, bevor ein Haus steht |

Eine neue Art Stadt ist ein `Ortstyp` (hinten anfügen, `STAEDTE` und `ablage.rs` nachziehen), eine Zeile in `gesicht.rs`, eine in `arten.rs` (`eignung`, `dichte`) und, wenn der Grundriss eigen ist, ein Zweig in `anlage`.
Zwei Städte derselben Art tragen verschiedene Farbwelten (`Auftrag::nte`), haben verschieden große Kerne und Siedlungen der letzten Jahrzehnte oder keine. Dörfer behalten ihre `Bauweise` je Gegend.

**Gleich viele Häuser auf beiden Seiten**: `orte::planen` plant alle Städte einmal, dann die größten der Seite mit mehr Häusern etwas enger, die der anderen etwas weiter (`Auftrag::weite`), höchstens sechsmal, bis es auf 4 % stimmt (meist genügt einmal). Früher würfelte es bis zu
120 Großstädte neu; das kostete mehr Zeit und traf schlechter.

**Zerlegen** (`teilen.rs`): findet sich in der Mitte eines Feldes kein Schnitt, sucht es seitlich davon, zuletzt ohne das feste Gitter. Gekrümmte Ränder aus vielen kurzen Stücken verhindern keinen Schnitt mehr; am Uferweg
dürfen Straßen enden. Was trotzdem ungeteilt bleibt oder keine Straße hat, wird Grün.

**Kein Haus auf einem Weg**: `Bau::platz` prüft das ganze Haus alle 2,4 m gegen die Wege der Region, nicht nur seine Ecken. `wege/raeumen.rs` rückt danach zurück, was in einen Gehweg ragt (jeden Meter
einer Front, bis zu siebenmal); ein Haus, das danach noch im Weg steht (etwa eines je Land), wird nicht gebaut. `raeumen::im_weg` ist dieselbe Frage, die `wege/pruefen.rs` stellt.

**Ecken**: Straßen münden an einer Platzecke oder deutlich daneben (`ordnen.rs::knick`), Kreuzungen wenige Schritte auseinander werden eine (`Netz::verschmelzen`), Fußwege bekommen Knoten, wo eine Straße der Region sie
quert (`bauen.rs::pfade_teilen`), eine Straße der Region endet nie an einem losen Stummel (`anbindung.rs`).

Dörfer (`dorf.rs`, 14 Arten, 4 Arten Weiler) und Einzelplätze (`einzel.rs`, 16 Arten) nehmen dieselben Teile. Stützpunkte (`stuetzpunkt.rs`) haben drei Grundrisse, je gespiegelt. `pruefen.rs` sagt für jeden Ort, ob alles gilt: nichts auf der Fahrbahn, nichts im Wasser, nichts
ineinander, alle Straßen hängen zusammen, jede Einfahrt hat Anschluss, jede Straße über Wasser eine Brücke, jede Stadt ihre Kaserne mit Tor, Stellplätzen und freiem Landeplatz.

Was andere davon brauchen: `Bestand::umriss` (bis hierher keine Felder; `Ort::bebaut`, `Ort::gebaut`), `Bestand::bruecken` (Straßen des Orts über Wasser, noch ohne Höhe), `Bestand::gleise` (Nebengleise, Anschluss
der Kaserne bis zur Rampe), `Bestand::kaserne`, `Bestand::typ`. Trakte mit `ab > 0` stehen auf anderen oder schweben (Bahnsteigdächer, Kranausleger, Mühlrad).


## Das Wegenetz: ein Graph, aus dem Bild, Körper und Karte dieselben Flächen nehmen (Stand 23.12.2026, Runde 2)

Der Nutzer nach der ersten Fassung: „Straßen sind komplett verbuggt oder überlappt", „zu schmal", „Bäume sind auf Gehwegen", „unsichtbare Wände". Ursache: Region und Orte planten jeder für sich, das Bild
flickte die Nähte, die Körper hatten eigene Maße. Jetzt gibt es **ein** Netz (`Landstrich::wege`, `wege/mod.rs`); wer eine Straße zeichnet, auf ihr fährt, etwas neben sie stellt oder sie in die Ferne malt, fragt dort.

**Ablauf.** `gitter.rs` (wer mit wem, A* über das Relief, 60-m-Gitter) → `trassen.rs` (Einfahrten der Orte ordnen, Maschen und Stummel weg, alle Punkte des Netzes suchen zugleich ihren Platz: weite Bögen, rechtwinklige
Einmündungen, Abstand voneinander, nicht spitz über Bahn und Autobahn; dann Kurven) → `netz.rs` (Höhen, Dämme, Brücken, Tunnel; `anschluss.rs`: Rampen, Kleeblatt) → `siedlung/` je Ort (Hauptlinien durch
`ordnen.rs`, Blöcke durch `teilen.rs`) → `wege/bauen.rs`: die Straßen vom Ortsrand bis zur Einfahrt werden Straßen der Region (`Netz::anhaengen`), alles wird an jedem Knoten geschnitten, die Knotenflächen werden
gerechnet (`zusammenlegen`: zwei Einmündungen wenige Schritte auseinander werden eine Kreuzung) → `wege/raeumen.rs`: Mauern und Zäune enden an der Straße, Bäume und Dinge stehen in ihrem Streifen oder gar nicht, Feldwege enden an Straßen oder werden zu ihnen geführt.

**Kante** (`wege::Kante`): Mittellinie, Höhe je Punkt (leer oder NAN: `HUB` über dem Boden), `Profil { halb, seite, bord, gruen, mitte, parken }`, `ab` (so weit vor ihren Enden hört ihr eigener Streifen auf, dort liegen die
Knoten), `ende` (Übergang der Breite über 22 m), `keil` (Rampe neben der Autobahn), `hoch` (auf Brücken, in Tunneln), `quert` (Zufahrten, Wege: dort ist der Bordstein tief), `zebra`.
**Knoten** (`wege::Knoten`): Einmündung, Kreuzung, Übergang (zwei gehen ineinander über), Wende (Straßenende, dort dreht man), Überweg (ein Weg trifft auf eine Straße, die durchläuft), Ampel ja oder nein.
`Wegenetz::form(k)` ist seine Fläche: **eine** geschlossene Fahrbahn (`rand`, `dreiecke`), für jede Ecke Bordsteinkante und Gehweghinterkante mit gleich vielen Punkten. Der Streifen eines Arms beginnt auf denselben zwei Punkten.

**Höhen** (`wege/sohle.rs`): jede Ortsstraße hat ein Längsprofil (der Boden, geglättet; in Kreuzungen eben; über Gleise bündig; an Brücken auf deren Höhe), quer ist sie eben. `Landstrich::hoehe` legt den Boden 10 cm
unter jede Fahrbahn und jeden Gehweg und führt ihn in 6,5 m daneben zurück; `Wegenetz::deckel` hält ihn unter jeder Fläche, auch schräg dazu und in Knicken. So kommt nirgends Gras durch, und Körper und Bild sind gleich hoch.

**Kreisverkehr** (`Knoten::insel`, `form::kreisel`): wo drei bis fünf Straßen sich treffen und 19 m rundum frei sind, hier und da. **Weg** (`route`, `linie`): der kürzeste Weg über Kanten und die Linie, auf der man in der
eigenen Spur fährt; Kanten mit gesprengter Brücke (`gesperrt`) bleiben außen vor.

**Fragen**: `an(x, z) -> Stelle { was, art, y, hoch, rand }` (Fahrbahn, Parken, Mittelgrün, Grün, Gehweg, Bankett), `feld(x, z, je, n)` (dasselbe für ein Quadrat von Punkten, schnell: Körperkacheln), `nah(x, z)`
(Abstand zur nächsten Straßenfläche, auch über Brücken).

**Gleich weit für beide Seiten** (`ausgleich.rs`): Auf dem Gitter wird gemessen, wie weit es von jedem Verladebahnhof und jedem Kasernentor zu den ersten drei Städten und zur Mitte ist. Die Seite, die es weiter hat,
bekommt die Linie oder Straße dazu, die am meisten hilft (sie darf dafür durch den Berg), nie verliert die andere eine. Zuletzt die Flussbrücken: Das Netz wird fertig gebaut, gezählt, wo welche fehlen, kommen Straßen
zwischen Orten an beiden Ufern dazu (`fertig_ausgeglichen`, höchstens dreimal). `pruefen::spiel` misst dasselbe am fertigen Land; `Landstrich::rohbau` baut ein Land nur bis zum Netz, dafür genügt das.

**Wie ein Weg steigt** (`gradiente.rs`): Bahn, Autobahn, Haupt- und Nebenstraße bekommen die Höhenlinie, die über ihre ganze Länge am wenigsten kostet (dynamische Programmierung über Höhenstufen). Einschnitt und Damm kosten mit
dem Quadrat ihrer Tiefe und Höhe, ab einigen Metern ist ein Tunnel oder eine Talbrücke billiger. Eine Bahn steigt höchstens 3 von 100 (`BAHN_STEIL`). `gern` sagt, wie hoch ein Weg über ebenem Land am liebsten liegt:
Autobahn 2,3 m, Hauptstraße 0,55 m. Tunnel gibt es nur unter mindestens 7,5 m Berg über die ganze Breite, nie an Wegen, Wald- und Feldwegen, nie jenseits des Randes, nie an einem Knoten.

**Kein Viadukt ohne Tal** (`viadukte.rs`): Das Gitter kennt nur die Steigung von Schritt zu Schritt. Eine Linie, die an einem Hang entlang lange so steil steigt, wie sie darf, steht am Ende kilometerweit auf Pfeilern; das zeigt
sich erst, wenn sie Höhen hat (`pruefen::viadukte`). Dann wird das Stück zwischen zwei Knoten noch einmal gesucht, nirgends steiler, als ein Zug klettert (`Gitter::sanfter`), nicht von einem Knoten aus, der selbst auf einer Brücke
liegt: von Ende zu Ende oder an eine andere Stelle des Netzes; es bleibt, was am besten ist. Betrifft rund jedes vierte Land, dort sind die Linien danach 1 bis 4 km länger.

**Autobahndamm** (`Netz::damm`): Böschung 29 Grad (`BOESCHUNG`), oben über 5,6 m gerundet, am Fuß eine flache Mulde; bis dahinter wächst Gras (`Fluren::rain`), erst dort beginnen die Felder. Neben einer Rampe sind beide Böschungen eine (die höhere gilt), läuft ein Bach dicht hinter der Mulde, mündet sie in ihn. `pruefen::boeschungen` misst alle
200 m quer dazu, ob Ketten und Räder hinaufkommen. Knoten dicht neben einer Autobahn liegen so hoch, dass die Straße von dort hinüberkommt (`hoch_genug`). Eine Autobahn beginnt und endet am Rand oder an einer anderen.

**Jede Straße führt wohin** (`wege/anbindung.rs`): `ergaenzen` legt das Stück zwischen Region und nächster Ortsstraße, wo eines fehlt, und nimmt doppelte Ausfahrten weg; `durchfahrten` merkt sich in `Kante::durch`, welche
Ortsstraße eine Straße der Region durch den Ort trägt (die Karte malt sie so, dass keine am Ortsrand aufhört); `lose_enden` prüft beides mit Grenze 0. Nebenstraßen ins Leere sind Waldwege (`Netz::sackgassen`).
**Am Nord- und Südrand** laufen Wege geradeaus weiter; 1 000 bis 1 500 m davor ist jede Straße sichtbar gesperrt (`sperren.rs`, Orte namens „Baustelle"). **Zu jedem Stützpunkt** führt genau eine Straße, von vorn.

**Schilder** (`wege/schilder.rs`): `tafeln(land, werk)` gibt Ortstafeln, Wegweiser, Vorwegweiser und die blauen Tafeln der Autobahn mit den Namen des Landes und Entfernungen über das Netz.

**Jede Ecke hat Platz** (`wege/huelle.rs`): Ein Kasten von 3,8 × 10 m fährt jede Straße ab der Gasse entlang und um jeden Knoten von jedem Arm zu jedem anderen, auf dem weitesten Bogen, der frei ist (15 bis 6,5 m); in Kehren unter rund
65 Grad dreht er auf der Stelle. Was ihm keinen Platz lässt (`engen`), weicht in `freimachen`: Ein Haus wird an der Ecke schmaler, eine Mauer öffnet sich, ein Ding fällt weg. Bahnsteigdächer enden an einer Straße, die die Gleise quert.
`im_weg` prüft beides mit Grenze 0.

**Ein Land als Datei** (`ablage.rs`): `Landstrich::ablegen(kennung, werk)` und `holen`. Jede Struktur mit eigenen Feldern nennt sie in `ablegbar!(..)`; wer ein Feld hinzufügt, muss es dort nennen, sonst baut es nicht.

**Berge und Brücken**: Nichts zweigt in einem Tunnel oder auf einem Viadukt ab, die das Gitter kennt (`Gitter::bau`). Entsteht der Tunnel erst aus dem Höhenprofil, haben die Röhren eine gemeinsame Halle (`Tunnel::trifft`,
`drin`): in Bild und Körper keine Wand, wo die andere hohl ist. Wo auf einer Brücke eine Straße einmündet, hat sie kein Geländer (`Bruecke::offen`, `brust`). Wege und Waldwege enden vor einem Tunnelmund und wo über oder
unter ihnen kein Platz ist (`Netz::wo_platz_ist`), Ortsstraßen ebenso (`auseinander`). Eine Linie, die zweimal durch denselben Knoten kommt, wird geteilt.

**Regeln, die der Graph hält** (`wege/pruefen.rs`, geprüft für jedes Land): nichts kreuzt ohne Knoten oder Brücke; keine zwei Flächen überlappen; keine zwei Straßen näher als 12 m nebeneinander; Winkel ab 45 Grad; Knoten ab 30 m
auseinander (alte Kerne 18); kein Stummel unter 40 m, jedes Ende eine Wende; kein Knoten am Brückenkopf. `im_weg`: kein Haus, kein Baum, keine Mauer, kein Ding auf Fahrbahn oder Gehweg.

**Breiten** (Fahrbahn, `typen::Klasse::halb`, `siedlung/strassen.rs`): Autobahn 29 m mit Mittel- und Standstreifen, Rampe 6, Hauptstraße 10, Nebenstraße 8,2, Weg 6, Waldweg 4,5; in Städten Magistrale 16 (vier Streifen, Grün in
der Mitte), Ring 16,4, Hauptstraße 10,4, Allee 10,8 mit Parkstreifen und Baumstreifen, Sammelstraße 10,4 mit Parkstreifen, Wohnstraße 8, Gasse 5,8; Gehwege 1,4 bis 4,8 m; Bordstein 12 cm.

## Flur: was das Land bedeckt (`flur.rs`, Runde 2)

- **Was von selbst wächst**, sagt ein Raster von 12,5 m (`bewuchs`): Wald nach Hang, Boden, Höhe, Nässe und Nähe der Häuser, mit Wellen aller Größen darauf, also mit Buchten und Zungen; Auwald und Wiesenband an Bächen,
  Feldgehölze, Lichtungen, Kahlschläge, Heide, Moor, Almen, Fels, Wiese um Seen. Um Orte sind Wald, Heide und Moor zurückgedrängt, hier weiter, dort weniger; auf ebenem Land wächst Gras bis rund 1900 m, Fels liegt auf Hängen und Gipfeln; über 1050 m gibt es nur noch eingezäunte Weiden, über 1300 m keine Felder und Feldwege mehr. Der Waldanteil wird auf 22,5 bis 40 % gestellt. Das Bit `NATUR` heißt: Hier gilt das, nicht das Feld, das auf dem Papier dort liegt;
  `feld(x, z)` gibt dann ein Stück ohne Ecken (Wiese, Heide, Moor, Brache). Wer Felder zeichnet, fragt erst `decke`, dann `feld`.
- **Gemarkungen** (`Gemarkung`, `Flurart`): Gewanne, Streifen, Blöcke, große Schläge, Hufen, je nach Landschaft und Gegend. Zerlegt wird zuerst entlang der Straßen, Bahnen und Bäche (`Kanten`), dann quer zur längsten Seite
  (`zerlegen`); die großen Schnitte sind die Feldwege. `hecken` sagt, wie viele Raine Hecken sind (`baeume.rs`; `Fluren::gemarkung(x, z)` findet die Gemarkung eines Orts). Wein steht an Südhängen, Obst bei den Dörfern.
