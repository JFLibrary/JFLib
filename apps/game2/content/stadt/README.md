# Die Stadt von Spiel 2: das Marktviertel (Welle 3b)

Der erste Teil der Stadt aus [GAME2.md](../../../../docs/GAME2.md) („Die Stadt (G7n)", Welle 3b): der Markt einer erfundenen
Kleinstadt im Sommer 1912 mit den Häusern um ihn, drei Straßen, die ihn für einen Block verlassen, der Straßenbahn, dem
Brunnen und den Straßenmöbeln, im Stil der abgenommenen [Stilprobe](../stilprobe/README.md) und aus ihren Bauteilen. Hier
liegt nur Inhalt: Skripte in JFScript, die [modeltool](../../../modeltool/README.md) baut, prüft und zeichnet.

## Was hier ist

| Datei | Was |
| --- | --- |
| `markt.jfs` | die Szene: das Viertel aus dem Plan, die Häuser der Grammatik, die Stilprobe an der Ecke zur Brückengasse, die Böden, die Bahn, die Möbel; druckt je Zelle von 128 m Instanzen und Dreiecke; Kameras für die Bilder |
| `plan_markt.jfs` | **der Plan, nur Daten**: Grenze, Platz, Straßen (Mittellinien, Breiten, Gehwege), Blöcke (Umrisse, Gehweg je Kante, Radius der Bordsteine), Häuserzeilen (Anfang, Richtung, Parzellen mit Breite, Tiefe, Samen, Hausnummer, Vorgaben), reservierte Parzellen, die Bahn (Gleisachse, Spur, Fahrdraht, Masten, Haltestelle), Möbel (Art, x, z, Drehung). Er lässt sich gegen den Export eines Zeichenprogramms tauschen, ohne die Grammatik anzufassen |
| `haus.jfs` | die Grammatik der Häuser: `plan(parzelle)` entscheidet, `bauen(plan)` baut, `pruefe()` prüft |
| `fassade.jfs` | Fenster mit Gewänden, Haustüren, Läden mit Schaufenstern und Schild, Werkstatttore, Hofeinfahrten, Hausnummern, Straßenschilder, Giebelfelder |
| `dach.jfs` | Dächer: Satteldach mit Giebel, Walm oder Krüppelwalm an jedem Ende, Mansarddach, Gauben, Kastenrinnen |
| `strassen.jfs` | Fahrbahn, Platz, Höfe, Gehwege mit gerundeten Bordsteinen, Rinnen mit Gullys, Bauplätze mit Grenzsteinen, Hofmauern |
| `bahn.jfs` | Rillenschienen, Auslegermasten mit Isolator und Klemme, der Fahrdraht |
| `moebel.jfs` | Gaslaterne (die der Stilprobe), Bogenlampe, Brunnen, Bank, Litfaßsäule, Schwengelpumpe, Schild der Haltestelle |
| `schild.jfs` | **die Schilder**: ein System für alle Beschriftungen, die typografischen Regeln jeder Art an einer Stelle (`ARTEN`): Tafeln der Läden (erhabene vergoldete Buchstaben) und Werkstätten (gemalt), die Tafel des Uhrmachers, Straßenschilder und Hausnummern aus Emaille, die Fahne der Haltestelle; die Buchstaben aus echten Schriften (modeltool `geom.text`) |
| `schilder.jfs` | jede Art von Schild an einer Wand zum Ansehen und Prüfen, mit Texten, die die Regeln zeigen, und Prüftexten mit jedem Zeichen (`--param fehler=1`: dieselben mit Fehlern, die die Passung finden muss) |
| `farben.jfs` | die Palette: die der Stilprobe und was die Stadt dazu braucht (Putz, Ziegel, Holz, Emaille, Kies, Masten, Wasser, Waren) |
| `zufall.jfs` | ein Zufallsstrom aus einem Samen, nur ganze Zahlen: bitgleich auf allen Zielen |
| `haus_einzeln.jfs` | ein Haus der Grammatik allein, aus Parametern (zum Ansehen und Prüfen jeder Spielart) |
| `reihe.jfs` | eine Reihe von Häusern Wand an Wand mit zufälligen Breiten (die Prüfung vieler Samen mit Nachbarn) |
| `importe.txt` | erlaubt den Skripten dieses Ordners, Module aus `../stilprobe` zu laden (modeltool, `run.rs`: `SHARED_FILE`) |

**Die Stilprobe bleibt, wie sie ist.** Die Stadt lädt ihre Module (`haus_teile.jfs`, `material.jfs`, `eckhaus_bau.jfs`,
`giebelhaus_bau.jfs`, `ladenhaus_bau.jfs`, `laterne_bau.jfs`) aus dem Ordner daneben: `importe.txt` nennt ihn, modeltool fragt
nach dieser Datei nur, wenn ein Import sonst abgelehnt würde, und nur für Module neben dem Ordner, nie darüber. Die zweite
Prüfsumme von modeltool (die Stilprobe, `a374e8c1599a5e30`) ist unverändert.

## Das Viertel

Bezug: x nach Osten, z nach Süden, y nach oben, Meter; der Gehweg und die Höfe auf y = 0, Fahrbahn und Platz 15 cm tiefer.
Das Viertel reicht von x = -70 bis 70 und von z = -52 bis 60 (140 x 112 m); es liegt in den vier Zellen von 128 m um den
Ursprung.

- **Der Markt**: 60 x 44 m zwischen den Fassaden (x = -30 bis 30, z = -22 bis 22), Kopfsteinpflaster, in der Mitte der Brunnen
  mit drei Bänken, zwei Bogenlampen. An seinem Nordrand läuft die Hauptstraße durch: nach Westen die **Bahnhofstraße**, nach
  Osten die **Schloßstraße** (je 13 m zwischen den Fassaden, Gehwege 2,5 und 2,2 m), in ihrer Mitte das Gleis der
  Straßenbahn Bahnhof - Markt - Schloß (Meterspur, eingleisig) mit sechs Auslegermasten am nördlichen Gehweg und der
  Haltestelle „Markt" vor dem Rathaus. An der Südwestecke verlässt die **Brückengasse** den Markt nach Süden zum Fluss (8 m,
  Gehwege 1,8 m).
- **Blöcke und Parzellen**: drei Blöcke (die Nordzeile, der Westblock, der Südostblock), ihre Parzellen 5,6 bis 13,8 m breit und
  13 bis 30 m tief, an den Ecken zwei Durchgänge zu den Höfen. 32 Häuser der Grammatik und die vier der Stilprobe. Hinter den
  Häusern Hofmauern (2 m, verputzt, eine Krone aus Sandstein) mittig auf den Grenzen der Parzellen, von der Rückwand des
  tieferen Nachbarn bis zur Grenze des Hofs, und an seinem Ende.
- **Die Werkstatt des Großonkels** ist der Laden des Uhrmachers aus der Stilprobe (`ladenhaus_bau.jfs`), an der Südseite
  des Markts neben dem Eckhaus: hinter der verglasten Ladentür (lichte Höhe 2,18 m, Breite 2,06 m) liegt ein leerer Raum von
  7,2 x 6,5 m und 2,75 m Höhe (die Szene schneidet ihn aus dem Erdgeschoss; das Modul der Stilprobe bleibt unverändert).
  Eingerichtet wird er in Welle 4a.
- **Die reservierten Parzellen** (Welle 4c baut dort): das **Rathaus** an der Nordseite des Markts (x = -13 bis 13, z = -52 bis
  -22) und die **Kirche** an seiner Ostseite (x = 30 bis 58, z = -9 bis 40). Sie sind deutlich als leer zu erkennen: eine
  Fläche aus Kies 1 cm über den Höfen (Teile `bauplatz rathaus`, `bauplatz kirche`), Grenzsteine aus Granit an ihren
  Ecken (`grenzstein`), keine Platzhalter. Die Häuser daneben haben dort eine freie Seite (eine Brandwand, ein Giebel mit
  Ortgang).
- **Hänge**: das Viertel liegt flach (der Markt darf es). Der Plan kennt die Höhe des Gehwegs und der Fahrbahn; an einem Hang
  bekäme jeder Block die Höhe seiner Ecken und jedes Haus einen Sockel bis zum tiefsten Punkt des Gehwegs vor ihm (`sockel`
  im Plan eines Hauses: die Schwelle über dem Gehweg, die Stufen folgen ihr; heute 0,15 bis 0,34 m).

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
build/win/modeltool.exe apps/game2/content/stadt/markt.jfs --no-images            # das Viertel, Passung (rund 3 min im Entwicklungs-Build)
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

Kameras der Szene: `markt_hoch`, `markt_mittel`, `markt_auge` (der Markt aus 62 m, 16 m und in Augenhöhe), `strasse_bahnhof`,
`strasse_schloss`, `strasse_bruecke` (in Augenhöhe, 1,7 m), `brunnen`, `werkstatt`, `werkstatt_tuer`, `mast`, `mast_fuss`,
`mast_kopf`, `haltestelle`, und je Haus `haus_KKN` (die Fassade aus 9 m) und `nah_KKN` (das Erdgeschoss an der ersten Tür
aus 4,5 m mit 24 Grad: 3 cm sind dort 16 Pixel breit); KK die Zeile (`nw` Nordzeile West, `no` Nordzeile Ost, `bs`
Bahnhofstraße Süd, `mw` Markt West, `ms` Markt Süd, `bo` Brückengasse Ost, `ss` Schloßstraße Süd), N die Parzelle in der
Zeile (1 am Anfang).
