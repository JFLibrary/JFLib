# Die Stadt von Spiel 2: die Stadt aus dem Plan (Welle 3b, 4c)

Die Stadt aus [GAME2.md](../../../../docs/GAME2.md) („Die Stadt (G7n)"): eine erfundene Kleinstadt im Sommer 1912, gebaut aus
dem Plan, den [GameCAD](../../../gamecad/README.md) zeichnet (Entwurf 2, `apps/gamecad/plans/entwurf_2.citymap`; Stufe GC6 in
[GAMECAD.md](../../../../docs/GAMECAD.md)), im Stil der abgenommenen [Stilprobe](../stilprobe/README.md) und aus ihren
Bauteilen. Hier liegt nur Inhalt: Skripte in JFScript, die [modeltool](../../../modeltool/README.md) baut, prüft und
zeichnet.

**Der Plan ist die eine Wahrheit** (Entscheidung des Nutzers vom 08.12.2026): Lage, Wege, Plätze, Parzellen mit Nutzung,
Geschossen, Bauweise, Dach und Namen, Sonderbauten, Punkte stehen in GameCAD. `citymap.jfs` ist sein Export; er wird nicht
von Hand geändert, sondern neu exportiert:

```sh
build/win/gamecad.exe --export apps/gamecad/plans/entwurf_2.citymap apps/game2/content/stadt/citymap.jfs
```

(`gamecad --check`, Gruppe `town`, prüft, dass die Datei hier der Export des Entwurfs ist.) Was die Grammatik darüber hinaus
braucht, leitet GameCAD beim Export ab: die Bauplätze der Häuser, Hausnummern, den Boden je Zelle von 128 m, Bordsteine und
Ufer, die Masten der Straßenbahn, die Schilder der Haltestellen, Bäume. Das Gelände (GC5) kommt später: bis dahin liegt die
Stadt flach auf y = 0, der Fluss 2 m tief in sie eingeschnitten.

## Was hier ist

| Datei | Was |
| --- | --- |
| `citymap.jfs` | **der Plan**: GameCADs Export des Entwurfs 2 (erzeugt, nicht ändern) |
| `stadtplan.jfs` | liest den Plan: Zellen, Bereiche, Wege nach Nummer, die Lage eines Bauplatzes, aus einer Parzelle die Eingabe der Grammatik (Nutzung, Geschosse, Bauweise, Dach, Name, Waren, Hausnummer, Nachbarn, Ecken, Straßenschilder; an Biegungen rücken Häuser ein, damit Traufen frei bleiben) |
| `stadt_bau.jfs` | baut einen Bereich der Stadt: den Boden seiner Zellen, die Häuser auf ihren Bauplätzen, Zwickel zwischen Häusern an Biegungen, die Stilprobe an ihrer Ecke, Straßenbahn (Schienen, Draht, Masten, Haltestellen), Straßenmöbel und Bäume der Punkte, Sonderbauten, Brücken, die Räume hinter Türen; zählt je Zelle Instanzen und Dreiecke; nennt die Anker |
| `boden.jfs` | der Boden je Zelle aus dem Export: Platten nach Art auf ihren Höhen, Bordsteine mit Rinne und Gullys, Ufermauern mit Kante, Wasser und Sohle |
| `markt.jfs` | **die kleine Szene**: das Marktviertel aus dem Plan (der Boden von vier Zellen, die Häuser am Markt), die Szene der Prüfungen und der dritten Prüfsumme |
| `stadt.jfs` | **die ganze Stadt**, ein Block von Zellen je Lauf (`--param i0 k0 i1 k1`), mit Budgets je Zelle; gebacken mit `--zellen` |
| `einzel.jfs`, `einzelstueck.jfs` | die Sonderbauten des Plans und ein Einzelstück allein zum Ansehen und Prüfen (`--param art=town_hall`, `church`, `station`, `mill`, `bridge`, `footbridge`) |
| `rathaus.jfs`, `kirche.jfs`, `bahnhof.jfs`, `muehle.jfs`, `bruecke.jfs` | die Einzelstücke: Rathaus, Stadtkirche, Bahnhof mit Bahnsteig und Gleisen, Kalmemühle mit Wasserrad, Brücken aus Stein und Holz |
| `innen.jfs` | Innenräume aus Modulen: Dielen, Decken mit Balken, Täfelung, Putz, Tische, Stühle, Bänke, Theke, Regale, Fässer, Kachelofen, Schrank, Lampen, Treppe; die Halle des Rathauses, die Gaststube des „Goldenen Hirsch", die Offizin der Apotheke |
| `haus.jfs` | die Grammatik der Häuser: `plan(parzelle)` entscheidet, `bauen(plan)` baut, `pruefe()` prüft |
| `fassade.jfs` | Fenster mit Gewänden, Haustüren, Läden mit Schaufenstern und Schild, Werkstatttore, Hofeinfahrten, Hausnummern, Straßenschilder, Giebelfelder |
| `dach.jfs` | Dächer: Satteldach mit Giebel, Walm oder Krüppelwalm an jedem Ende, Mansarddach, Gauben, Kastenrinnen |
| `strassen.jfs` | (Welle 3b) Gullys, Hofmauern und die Regeln der Böden |
| `bahn.jfs` | Rillenschienen (auch als Zug entlang einer gekrümmten Linie), Auslegermasten mit Isolator und Klemme, der Fahrdraht |
| `moebel.jfs` | Gaslaterne (die der Stilprobe), Bogenlampe, Brunnen, Bank, Litfaßsäule, Schwengelpumpe, Schild der Haltestelle |
| `schild.jfs` | **die Schilder**: ein System für alle Beschriftungen (`ARTEN`), die Buchstaben aus echten Schriften (modeltool `geom.text`) |
| `schilder.jfs` | jede Art von Schild an einer Wand zum Ansehen und Prüfen |
| `farben.jfs` | die Palette: die der Stilprobe und was die Stadt dazu braucht (Putz, Ziegel, Holz, Emaille, Kies, Masten, Wasser, Waren, Rasen, Erde, Schotter, Flussbett, Dielen) |
| `zufall.jfs` | ein Zufallsstrom aus einem Samen, nur ganze Zahlen: bitgleich auf allen Zielen |
| `haus_einzeln.jfs` | ein Haus der Grammatik allein, aus Parametern |
| `reihe.jfs` | eine Reihe von Häusern Wand an Wand mit zufälligen Breiten |
| `importe.txt` | erlaubt den Skripten dieses Ordners, Module aus `../stilprobe` und `../pflanzen` zu laden (modeltool, `run.rs`: `SHARED_FILE`) |

**Die Stilprobe bleibt, wie sie ist.** Die Stadt lädt ihre Module (`haus_teile.jfs`, `material.jfs`, `eckhaus_bau.jfs`,
`giebelhaus_bau.jfs`, `ladenhaus_bau.jfs`, `laterne_bau.jfs`) aus dem Ordner daneben; die zweite Prüfsumme von modeltool (die
Stilprobe, `a374e8c1599a5e30`) ist unverändert.

## Die Stadt aus dem Plan

Bezug: x nach Osten, z nach Süden (z = -y des Plans), y nach oben, Meter; Gehweg, Gassen, Plätze ohne Straße, Höfe und Land
auf y = 0, Fahrbahnen und die Mitte der Plätze, auf die eine Straße mündet, 15 cm tiefer; das Wasser 2 m unter dem Gehweg.

- **Häuser**: je Parzelle (außer Höfen) ihre Bauplätze aus dem Export (`lots`: die Front von a nach b, von der Straße gesehen
  a links; die Tiefe; was an den Seiten liegt: ein Haus, eine Ecke, nichts; die Hausnummer an ihrem Weg, links ungerade,
  rechts gerade, um einen Platz der Reihe nach). Bauplätze über 14,5 m sind geteilt, das schmalste Haus hat 4,5 m (die
  Grammatik nimmt jetzt 4,5 statt 5,4 m: schmale Häuser an Biegungen). Was die Parzelle sagt, setzt die Grammatik
  (Nutzung: Laden, Werkstatt, Gasthaus, Wohnen; Geschosse von bis; Bauweise nach Anteilen; Dach; Name und Waren), der
  Rest wird aus der Nummer der Parzelle gewürfelt. Zwei Bauplätze, die an einer Biegung unter einem Winkel aneinanderstoßen,
  rücken ein, bis ihre Traufen frei sind; der Spalt dazwischen ist ein **Zwickel** (verputzt, bis unter die niedrigere
  Traufe). An einer Ecke trägt ein Mauerhaus das Straßenschild seines Wegs.
- **Die Stilprobe** steht auf dem Sonderbau der Werkstatt (`clock_workshop`, 27,4 x 10 m an der Ecke der Südseite des Markts
  zur Hafnergasse): Eckhaus an der Gasse, Giebelhaus, die Werkstatt des Großonkels (hinter der Tür der leere Raum von 7,2 x
  6,5 x 2,75 m für Welle 4a), zweites Giebelhaus; das Straßenschild „Hafnergasse" am Eckhaus.
- **Der Boden** je Zelle von 128 m (Export `ground`, `ground_lines`): Fahrbahn (Pflaster), Platz (Kopfsteinpflaster), Gehweg
  (Platten), Gasse, Weg (Kies, Erde), Hof, Grün (Rasen, Wiese, Erde), Gleisbett, Land, Wasser über einer Sohle aus Steinen;
  Bordsteine aus Granit mit Rinne und Gullys, wo die tiefe Fahrbahn an anderes grenzt; Ufermauern aus Quadern mit einer Kante
  aus Sandstein am Wasser. Die Flächen einer Zelle füllen sie genau einmal.
- **Straßenbahn**: Rillenschienen entlang der Linie des Plans (auch über die Alte Brücke), Fahrdraht, Auslegermasten aus dem
  Export (`tram_poles`: alle 30 m auf dem Gehweg, auf Plätzen auf dem Pflaster; näher als 1,5 m vor Häusern ein kürzerer
  Mast unter den Traufen), die Schilder der Haltestellen. Unter den Brücken keine Ufermauer: dort ihre Widerlager.
- **Möbel und Bäume** aus den Punkten des Plans (Brunnen, Denkmal, Gas- und Bogenlampen, Bänke, Litfaßsäulen) und aus dem
  Export (`trees`: die Bäume der Punkte und, verstreut, die der Parks, Gärten und des Friedhofs). **Die Bäume gehen durch
  eine Funktion** (`stadt_bau.baum`): die Pflanzen von Welle 4b (`../pflanzen`, `importe.txt`). Die Art nach dem Platz
  (`_baumarten`): an Straßen, auf Plätzen und in Parks Linde, Rosskastanie oder Platane nach der Nummer des Baums, auf dem
  Friedhof Linden und Kastanien, in Gärten und Höfen Äpfel und Birnen; Büsche und Hecken keine (der Plan hat keine). Der
  Samen der Pflanze ist die Nummer des Baums (jeder Samen gibt einen Baum ohne Befund), seine Größe geht als `groesse` an
  `pf.baum` (gleichmäßig um den Fuß verkleinert). Wie groß ein Baum ist,
  sagt sein Platz (`_platz`): bis zu den Häusern (ihre Bauplätze, 1,4 m für Vorsprünge, Traufen, Rinnen), den Sonderbauten
  (1 m), dem Fahrdraht (0,8 m) und den Auslegern, Laternen, Säulen, Brunnen, Denkmälern, Schildern der Haltestellen, drei
  Viertel des Abstands zum nächsten Baum; die Krone (`pf.masse`, 8 % Rand) so groß wie ausgewachsen oder kleiner, bis auf
  55 % (Obstbäume 60 %); der Stamm mit seinem Wurzelanlauf frei von Bordsteinen und Ufern. Bäume, die so keinen Platz
  haben oder auf Fahrbahn, Gleis oder Wasser stünden, baut die Stadt nicht und nennt sie im Lauf (Nummer, Ort, was
  fehlt); im Plan zu verschieben.
- **Sonderbauten** (`einzel.jfs`): Rathaus am Markt, Stadtkirche St. Martin am Kirchplatz, Bahnhof mit Bahnsteig und zwei
  Gleisen, Kalmemühle am Mühlgraben, Brücken (die Alte Brücke über die Kalme, der Steg des Mühlwegs aus Stein, zwei Stege
  aus Holz über den Mühlgraben). Noch nicht gebaut: das Schloß (sein Platz bleibt frei, der Hügel kommt mit GC5), die
  Lateinschule, die Post, die Tore.

## Anker für das Spiel

Die Szenen drucken je Anker eine Zeile `Anker NAME: x y z Gier g` (y die Höhe des Bodens dort, Gier in Grad wie Spiel 2: 0
blickt nach -z, Norden). Die Namen bleiben fest; die Werte folgen dem Plan.

| Anker | Ort (Entwurf 2) |
| --- | --- |
| `werkstatt_tuer` | die Ladentür der Werkstatt des Großonkels, ihre Mitte auf der Schwelle, der Blick hinaus zum Markt: -282,35 0,25 14,77, Gier -11,9 |
| `werkstatt_raum` | die Mitte des leeren Raums hinter ihr: -283,07 0,25 18,96 |
| `rathaus_portal`, `rathaus_halle` | das Portal des Rathauses in der Laube und die Mitte seiner Halle |
| `gaststube_tuer`, `gaststube_raum` | die Tür des Gasthauses „Zum Goldenen Hirsch" und seine Gaststube |
| `offizin_tuer`, `offizin_raum` | die Ladentür der Apotheke am Markt und ihre Offizin |
| `haltestelle_244` | das Schild der Haltestelle „Markt" (je Haltestelle `haltestelle_ID` mit ihrem Namen) |
| `kirche_suedportal`, `kirche_westportal`, `bahnhof_eingang`, `bahnhof_bahnsteig`, `muehle_tuer`, `bruecke_ID` | die Türen der Sonderbauten, der Bahnsteig, die Mitte jeder Brücke |
| (Plan) `start` | der Startpunkt der Figur am Bahnhof steht im Export (`start`) |

Parkplätze hat der Plan noch nicht (GameCAD kennt keine Punkte dieser Art); bis dahin nimmt das Spiel den Markt vor der
Werkstatt.

## Die Grammatik der Häuser

Ein Haus entsteht aus einer Parzelle (Breite, Nachbarn links und rechts, eine Ecke zu einer Seitenstraße), einem Samen und
Vorgaben. `haus.plan()` entscheidet alles: die Bauart (Fachwerk, Putz, Backstein, Stein), die Zahl der Obergeschosse (1 bis 3),
ihre Höhen und Auskragungen, das Erdgeschoss (Wohnen: Haustür und Fenster; Laden: Schaufenster, Ladentür, Schild mit einem
erfundenen Namen und Waren; Werkstatt: ein Tor mit Schild; Einfahrt: ein Hoftor und die Haustür), das Dach (Satteldach mit der
Traufe zur Straße, an freien Ecken ein Walm; der Giebel zur Straße, auch mit Krüppelwalm; Mansarddach), Gauben, einen
Kastenerker, Farben aus einer Palette einer Altstadt um 1912. `haus.bauen()` baut daraus mit den Bauteilen der Stilprobe
(Fachwerk der Geschosse, Fenster mit Flügeln, Sprossen, Gardinen und Läden, Türen mit Füllungen und Stufen, Biberschwänze,
Rinnen, Fallrohre, Schornsteine) und denen der Stadt. Nachbarn unterscheiden sich in Breite, Höhe, Farbe, Dach und
Einzelheiten; dieselben Bauteile und Maße halten die Straße als eine Stadt zusammen. Was ein Haus nicht würfeln soll, setzen
die Vorgaben im Plan (die Apotheke, das Gasthaus, Straßenschilder an Ecken).

**Namen der Läden und Werkstätten** (`haus.gewerbe_name`): der Name aus dem Plan, sonst ein Gewerbe nach den Waren im
Schaufenster (Bäckerei, Konditorei, Kolonialwaren, Tuchhandlung, Eisenwaren, Schuhmacher, Hutmacher, Drogerie, Metzgerei, ...;
eine Werkstatt: Schlosserei, Schreinerei, Wagnerei, Schmiede, ...) und ein Familienname der Zeit (97 erfundene, häufige Namen;
keine Firmen; ohne Lindner und Haberland, die Namen der Geschichte sind), beides aus der Nummer des Bauplatzes: ein Haus heißt
gleich, ob seine Zelle allein gebaut wird oder mit anderen; ein Name, den der Plan einem anderen Haus gibt, wird nicht noch
einmal vergeben. Ein Laden ohne Namen bekommt keine Tafel (lieber keine als eine leere); `schild.bauen` bricht mit einer
Meldung ab, wenn ein Schild keinen Text hat. `stadt.jfs` nennt die Läden und Werkstätten seines Blocks (`Geschäft
PARZELLE/NUMMER: ...`).

**Was jedes Haus beim Bau prüft** (`assert`; ein Bruch bricht den Bau mit seiner Zeile ab):

- jede Tür: lichte Höhe mindestens 2,10 m (`ht.tuer` der Stilprobe), lichte Breite mindestens 0,9 m (`fassade.tuer`), gleiche
  Stufen bis 18 cm mit 30 cm Auftritt, jedes Blatt geht nach innen ganz auf;
- jedes Haus hat eine Tür auf den Gehweg und eine in den Hof;
- kein Fenster wird von einem Balken geschnitten (`_pruefe_fachwerk`: die Boxen der Balken und Rahmen im Bezug der Fassade),
  die Fenster jedes Geschosses liegen zwischen seiner Brüstung (60 cm) und 15 cm unter seiner Decke, Türen beginnen auf dem
  Boden des Erdgeschosses (Haus- und Ladentüren) oder dem Gehweg (Tore);
- nichts reicht unter den Gehweg (nur die unterste Stufe und Prellsteine 2 cm), nichts schwebt (die Passung);
- das Dach schließt: seine Deckung reicht über den ganzen Grundriss des obersten Geschosses, der Körper unter ihm steht auf
  dessen Krone;
- an einem Nachbarn reicht nichts über die Grenze der Parzelle (`ht.pruefe_breite`): keine Rinne, kein Rohr, kein Ortgang,
  keine Traufe.

## Die Schilder

Alle Beschriftungen der Stadt baut `schild.jfs` nach einem System. Jede Art steht in `ARTEN` mit ihren Regeln: Schrift,
Versalhöhe als Anteil der Höhe des Schilds, Ränder, Sperrung und ihr kleinster Wert, Tiefe und Fase der Buchstaben,
Farben, ob die Art Versalien will und ob ein Text auf zwei Zeilen gehen darf. Die Buchstaben sind echte Umrisse:
**DejaVu Serif Bold** auf den Tafeln (Läden: erhabene Buchstaben aus Blattgold, 8 mm, an der Vorderkante gefast;
Werkstätten: gemalt, dunkel auf hell; der Uhrmacher: zwei Felder links und rechts der Uhr), **Inter SemiBold** auf Emaille
(Straßenschilder und Hausnummern weiß auf dunkelblau mit weißem Rahmen und runden Ecken, die Fahne der Haltestelle blau
auf weiß, beidseitig, „HALTESTELLE“ in Versalien). Die Schreibung bleibt, wie sie im Plan steht (echtes ß, Umlaute, „“,
& . - und Ziffern); nur der Kopf der Haltestelle ist in Versalien (dann ß als SS, wie 1912).

Ein Text, der zu lang ist, wird eingepasst: (1) enger gesperrt bis zum kleinsten Wert der Art, (2) kleiner gesetzt bis zu
ihrem kleinsten Anteil, (3) auf zwei Zeilen, wo die Art es erlaubt (Läden), sonst (4) bricht der Bau mit einer Meldung ab.
Nie wird eine Schrift in einer Richtung gestaucht. Die Buchstaben liegen bündig auf ihrer Tafel (assert beim Bau); die
Passung findet sie, wenn sie schweben oder zu tief stecken (`schilder.jfs --param fehler=1`). Hausnummern sitzen neben
der Haustür und nie hinter einem offenen Laden; wo daneben kein Platz ist, über der Tür.

Die Tafel des Uhrmachers in der Stilprobe (`ladenhaus_bau.jfs`: Rauten und die Uhr) bleibt, wie sie ist; die Art
`uhrmacher` zeigt `schilder.jfs`.

**Die Passung** (`model.expect_fit()` in `markt.jfs`, `haus_einzeln.jfs`, `reihe.jfs`): was gewollt ineinander steckt, sagen
die Module, die die Teile bauen, oben in der Datei mit `model.allow` und `model.exempt`, jede Zeile mit ihrem Grund; die Regeln
der Stilprobe gelten mit ihren Namen weiter.

## Bauen und prüfen

```sh
python build_rs.py app modeltool
build/win/modeltool.exe apps/game2/content/stadt/markt.jfs --no-images            # das Marktviertel aus dem Plan, Passung
build/release/win/modeltool.exe apps/game2/content/stadt/stadt.jfs --param i0=-3 --param k0=-1 --no-images   # eine Zelle der Stadt
build/release/win/modeltool.exe apps/game2/content/stadt/stadt.jfs --param i0=-3 --param k0=-1 --zellen OUT  # gebacken
build/win/modeltool.exe apps/game2/content/stadt/einzelstueck.jfs --param art=church --pruefen   # ein Einzelstück
build/win/modeltool.exe apps/game2/content/stadt/markt.jfs --pruefen --no-images  # dazu die Liste und der Prüfbogen
build/win/modeltool.exe apps/game2/content/stadt/haus_einzeln.jfs --param samen=17 --param breite=9.5 --param ecke=rechts --cameras
build/win/modeltool.exe apps/game2/content/stadt/reihe.jfs --param samen=3 --no-images   # acht Häuser Wand an Wand
build/win/modeltool.exe --test stadt                                               # die Gruppe stadt (eingebaut, auch im Browser)
build/win/modeltool.exe apps/game2/content/stadt/schilder.jfs --pruefen           # jede Art von Schild, streng geprüft
build/win/modeltool.exe --test schrift                                             # Schrift, Flächen, die Arten der Schilder
build/win/modeltool.exe --checksum                                                 # die dritte Zeile: modeltool stadt
```

**Die Bilder** im Bild von Spiel 2 (das Licht, die Belichtung, die Farbkorrektur und die Verdeckung der Stilprobe,
`sample_look.rs`):

```sh
build/win/modeltool.exe --szene apps/game2/content/stadt/markt.jfs --out DIR                      # alle Kameras der Szene
build/win/modeltool.exe --szene apps/game2/content/stadt/markt.jfs --out DIR --views markt_hoch,brunnen --light morgen,abend
build/win/modeltool.exe --szene apps/game2/content/stadt/markt.jfs --out DIR --eye 0,1.7,15 --target 0,3,0 --fov 50
build/release/win/modeltool.exe --szene apps/game2/content/stadt/markt.jfs --bench --views markt_auge  # die Zeit der GPU je Bild
```

Kameras des Marktviertels: `markt_hoch`, `markt_mittel`, `markt_auge`, `markt_nord` (der Markt von oben, aus 16 m, in
Augenhöhe von Osten und von Süden), `werkstatt`, `werkstatt_tuer`, `brunnen`, `haltestelle`, `hafnergasse` (aus der Gasse
zur Ecke der Stilprobe), `innen_gaststube`, `innen_offizin`, `innen_rathaus_halle` (die Räume, aus der Tür hinein), und je
Haus `haus_P_I` (die Fassade aus 9 m) und `nah_P_I` (das Erdgeschoss an der ersten Tür aus 4,5 m), P die Nummer der
Parzelle im Plan, I der Bauplatz. `einzelstueck.jfs`: `vorn`, `schraeg`, `fern`, `tuer`; `stadt.jfs`: `oben`, `schraeg`.
