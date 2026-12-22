# Die Stadt von Spiel 2: die Stadt aus dem Plan (Welle 3b, 4c, nach Welle 4)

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
Ufer, die Masten der Straßenbahn, die Schilder der Haltestellen, Bäume. Der Plan ist flach (y = 0 ist der Gehweg); die Höhen
stehen daneben in `gelaende_daten.jfs`, und beim Bauen kommt beides zusammen (`hang.jfs`, `ufer.jfs`). `--param gelaende=0` baut die
flache Stadt zum Vergleich.

## Was hier ist

| Datei | Was |
| --- | --- |
| `citymap.jfs` | **der Plan**: GameCADs Export des Entwurfs 2 (erzeugt, nicht ändern) |
| `stadtplan.jfs` | der Name der Stadt (`NAME`, „Gerbersheim", S30); liest den Plan: Zellen, Bereiche, Wege nach Nummer, die Lage eines Bauplatzes, aus einer Parzelle die Eingabe der Grammatik (Nutzung, Geschosse, Bauweise, Dach, Name, Waren, Hausnummer, Nachbarn, Ecken, Straßenschilder; an Biegungen rücken Häuser ein, damit Traufen frei bleiben) |
| `stadt_bau.jfs` | baut einen Bereich der Stadt: den Boden seiner Zellen, die Häuser auf ihren Bauplätzen, Zwickel zwischen Häusern an Biegungen, die Stilprobe an ihrer Ecke, Straßenbahn (Schienen, Draht, Masten, Haltestellen), Straßenmöbel und Bäume der Punkte, Sonderbauten, Brücken, die Räume hinter Türen; zählt je Zelle Instanzen und Dreiecke; nennt die Anker |
| `stadt_planen.jfs`, `stadt_auftrag.jfs` | (vor Welle 5, S33) die zwei Hälften von `stadt_bau.jfs`: `auftrag(b, o)` liest den Plan und sagt als Daten, was in einem Bereich zu bauen ist; `ausfuehren(a)` baut danach, ohne den Plan zu kennen. Beim Backen schreibt `../welt/planen.jfs` die Aufträge aller Zellen in einem Lauf, und nur eine Zelle, deren Auftrag sich änderte, wird neu gebaut. **Was die Stadt neu aus dem Plan braucht, liest `stadt_planen.jfs` und legt es in den Auftrag** |
| `bezug.jfs`, `einzel_plan.jfs` | (vor Welle 5, S33) was die bauenden Module ohne den Plan brauchen: die Zellen, die Lage eines Bauplatzes, der Name der Stadt (`NAME`); was die Sonderbauten aus dem Plan brauchen |
| `boden.jfs` | der Boden je Zelle aus dem Export: Platten nach Art auf ihren Höhen, Bordsteine mit Rinne und Gullys, Ufermauern mit Kante, Wasser und Sohle |
| `markt.jfs` | **die kleine Szene**: das Marktviertel aus dem Plan (der Boden von vier Zellen, die Häuser am Markt), die Szene der Prüfungen und der dritten Prüfsumme |
| `stadt.jfs` | **die ganze Stadt**, ein Block von Zellen je Lauf (`--param i0 k0 i1 k1`; die Zellen der Stadt, der Weiler und des Guts), mit Budgets je Zelle; gebacken mit `--zellen`; `--param rand=M` baut die Häuser bis M Meter um den Block als Hüllen dazu (die Umgebung der Prüfung der Wände) |
| `stadt_zellen.py` | (nach Welle 4) die ganze Stadt, eine Zelle je Lauf, mit der Passung und der Prüfung der kahlen Wände; eine Tabelle je Zelle (Häuser, Dreiecke, Instanzen, Befunde) |
| `waende.txt` | (nach Welle 4) die Regeln der Prüfung der kahlen Wände (`modeltool --waende`): was Wand ist, welcher Boden öffentlich, wodurch man sieht, die Ausnahmen mit Grund |
| `hof.jfs` | (nach Welle 4) die Höfe hinter den Häusern: Pflaster am Haus, ein Weg zur Hintertür, Beete, Obstbäume, Schuppen, Holz, Wäsche, Fässer, Wagen, Zaun oder Mauer zum Nachbarn und hinten |
| `weiler.jfs` | (nach Welle 4) der Weiler Erlenried: Bauernhöfe mit Wohnhaus, Stall und Scheune, Misthaufen, Brunnen; Obstwiesen und Gärten |
| `einzel.jfs`, `einzelstueck.jfs` | die Sonderbauten des Plans und ein Einzelstück allein zum Ansehen und Prüfen (`--param art=town_hall`, `church`, `station`, `mill`, `bridge`, `footbridge`) |
| `rathaus.jfs`, `kirche.jfs`, `bahnhof.jfs`, `muehle.jfs`, `bruecke.jfs` | die Einzelstücke: Rathaus, Stadtkirche, Bahnhof mit Bahnsteig und Gleisen, Kalmemühle mit Wasserrad, Brücken aus Stein und Holz |
| `schloss.jfs`, `schloss_masse.jfs`, `schloss_turm.jfs`, `schloss_fluegel.jfs`, `schloss_hof.jfs` | (Welle 5 Teil 2) Schloss Hohenkalm im eigenen Bezug (y = 0 der Innenhof): die Maße der äußeren Form, Bergfried und Hoher Bau, die Flügel, Hof mit Tor, Rampe, Freitreppe und dem Zimmer des Verwalters; seit der Welle „Gelände" in den Zellen der Stadt (`einzel.jfs`), mit Stützmauern, wo Vorplatz und Rampe in den Hang schneiden (`schloss_masse.umriss`: was der Boden der Stadt ihm frei lässt) |
| `schloss_werk.jfs`, `schloss_werkstatt.jfs`, `schloss_figuren.jfs`, `schloss_teile.jfs` | (Welle 5 Teil 2) das Uhrwerk, die geheime Werkstatt, die Figuren mit ihrem Tuch; `schloss_teile.jfs`: alles, was sich bewegt, als eigenes Modell |
| `schloss_farben.jfs`, `schloss_gruen.jfs` | (Welle 5 Teil 2) was das Schloss an Farben und Hecken über die Palette hinaus braucht |
| `schloss_szene.jfs`, `schloss_probe.jfs` | (Welle 5 Teil 2) das Schloss in den vier Zellen der Stadt um es (`--param boden=0`: nur das Schloss), ein Stück allein zum Ansehen und Prüfen; als kleine Welt: `tools/welt.py --stadt --nur "2,-4;3,-4;2,-3;3,-3"` |
| `gut.jfs`, `gut_szene.jfs` | (Welle 5 Teil 2) Gut Lindenhof mit Gutshaus, Scheune, Stall und Linde, und seine Szene; seit der Welle „Gelände" in der Zelle -7,-6 (`stadtplan.GUT`), das Land ringsum zeichnet das Spiel mit dem Tal |
| `figurenuhr.jfs`, `figurenuhr_szene.jfs` | (Welle 5 Teil 2) die große Figurenuhr des Rathauses mit beweglichen Teilen, noch nicht eingebaut |
| `innen.jfs` | Innenräume aus Modulen: Dielen, Decken mit Balken, Täfelung, Putz, Tische, Stühle, Bänke, Theke, Regale, Fässer, Kachelofen, Schrank, Lampen, Treppe; die Halle des Rathauses, die Gaststube des „Goldenen Hirsch", die Offizin der Apotheke |
| `haus.jfs` | die Grammatik der Häuser: `plan(parzelle)` entscheidet, `bauen(plan)` baut, `pruefe()` prüft |
| `fassade.jfs` | Fenster mit Gewänden, Haustüren, Läden mit Schaufenstern und Schild, Werkstatttore, Hofeinfahrten, Hausnummern, Straßenschilder, Giebelfelder |
| `dach.jfs` | Dächer: Satteldach mit Giebel, Walm oder Krüppelwalm an jedem Ende, Mansarddach, Gauben, Kastenrinnen |
| `strassen.jfs` | (Welle 3b) Gullys, Hofmauern und die Regeln der Böden |
| `bahn.jfs` | Rillenschienen (auch als Zug entlang einer gekrümmten Linie), Auslegermasten mit Isolator und Klemme, der Fahrdraht |
| `moebel.jfs` | Gaslaterne (die der Stilprobe), Bogenlampe, Brunnen, Bank, Litfaßsäule, Schwengelpumpe, Schild der Haltestelle |
| `schild.jfs` | **die Schilder**: ein System für alle Beschriftungen (`ARTEN`), die Buchstaben aus echten Schriften (modeltool `geom.text`) |
| `schilder.jfs` | jede Art von Schild an einer Wand zum Ansehen und Prüfen |
| `farben.jfs` | die Palette: die der Stilprobe und was die Stadt dazu braucht (Putz, Ziegel, Holz, Emaille, Kies, Masten, Wasser, Waren, Rasen, Erde, Schotter, Flussbett, Dielen, Reklamen, Höfe, Mist) |
| `zufall.jfs` | ein Zufallsstrom aus einem Samen, nur ganze Zahlen: bitgleich auf allen Zielen |
| `haus_einzeln.jfs` | ein Haus der Grammatik allein, aus Parametern |
| `reihe.jfs` | eine Reihe von Häusern Wand an Wand mit zufälligen Breiten |
| `maueranker.jfs` | (vor Welle 5, S29) die drei Formen der Maueranker an Beispielen: je Form ein hohes Haus zwischen zwei niedrigen Nachbarn (Putz, Fachwerk, Backstein), die Passung, Nahbilder jeder Form aus drei Richtungen |
| `importe.txt` | erlaubt den Skripten dieses Ordners, Module aus `../stilprobe`, `../pflanzen` und `../spiel` (`schloss_orte.jfs`) zu laden (modeltool, `run.rs`: `SHARED_FILE`) |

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
- **Alle Seiten** (nach Welle 4, S16): ein Haus ist auf jeder Seite ausgearbeitet, die man sieht. Was eine Seite deckt,
  rechnet die Stadt aus den Grundrissen der Nachbarn, der Zwickel und Sonderbauten (`deckung`, `haus._seiten`): eine Seite an
  einer Straße (`ecke`) oder frei (`frei`) bekommt Fenster mit Gewänden und Läden wie vorn, Gesimse, Rinnen und, wo es
  passt, eine Tür; eine Seite, die ein Nachbar nur zum Teil deckt (`teil`), Fenster in ihren freien Stücken; nur eine
  ganz gedeckte Seite (`wand`) bleibt Brandwand. Was von einer Brandwand über dem niedrigeren Nachbarn frei steht, ist
  verputzt, hat eine Abdeckung auf den Kanten des Giebels und, wo ein Feld von 2 x 2 m frei bleibt, auf etwa jeder zweiten
  Brandwand (aus dem Samen des Hauses) eine gemalte Reklame, höchstens eine je Wand (vor Welle 5, S24: sie bleiben etwas
  Besonderes; erfundene Waren und Namen, `haus.REKLAMEN`; keine echten Marken); die übrige freie Wand trägt Maueranker an
  den Balkenlagen (alle 1,8 m an den Böden der Geschosse, der Traufe und im Giebel alle 2,2 m). Vor Welle 5 (S29) nimmt jedes
  Haus nach seinem Samen eine von drei geschmiedeten Formen (`haus.anker_form`, `plan().anker`, die Vorgabe `anker`), auf
  beiden Seiten dieselbe: den Splint aus Flacheisen (80 cm), den S-Anker (ein S aus Flacheisen, 57 cm hoch, in der Mitte
  das Auge des Zugankers mit seinem Ende) oder den X-Anker (zwei gekreuzte Flacheisen von 62 cm auf einer Platte über Eck,
  darauf die Mutter); jede Form sucht so viel freie Wand, wie sie braucht, und liegt mit dem Rücken 5 mm im Putz (im
  Giebel, wo der Körper unter dem Dach 1 cm hinter der Grenze steht, 3 mm in ihm). Die Brandwand ist auch bei Fachwerkhäusern
  verputzt: kein Anker liegt auf einem Balken. `bauen()` meldet jeden Anker in `info.anker` (Form, Mitte, Richtung). Die
  Rückseiten haben Fenster in gleichem Abstand, Giebel aus Putz Reihen von Luken, Zwickel an einer Straße ein Hoftor und je
  Geschoss ein Fenster, das Rathaus Fenster auch unten an den Seiten und hinten und Tafeln für Bekanntmachungen in der
  Laube, die Kalmemühle Fenster unten ringsum (rechts nicht hinter dem Rad); hohe Giebel aus Fachwerk weitere Kehlriegel
  alle 2,2 m. **Jede Seite, die man von öffentlichem Boden sieht** (vor Welle 5, S23: vorn, an Ecken, freie Seiten, die
  freien Stücke zwischen Nachbarn, freie Giebel und ihre Luken, Zwickel an der Straße), hat das Fenster der Stilprobe, mit
  Läden, wo sie Platz haben; nur zum Hof (Rückseiten, der hintere Giebel, Ställe) sind sie schlichter
  (`fassade.fenster_leicht`: ein Kreuzstock ohne Flügel, Sprossen und Läden, ein Fünftel der Dreiecke). Das geht, weil die
  Stadt jedes Teil in einem Schritt an seinen Platz bringt (`m.transform` von modeltool, `fassade.fenster(.., {lege})`,
  `haus._links_s` ...): ein Mesh statt eines je Drehen und Verschieben, und ein Lauf einer dichten Zelle bleibt unter seiner
  Grenze von 24 Millionen Dreiecken mit Zwischenständen.
- **Höfe** (`hof.jfs`, nach Welle 4): hinter jedem Haus ein Hof bis an das Ende seiner Parzelle (höchstens 25 m hinter der
  Front, nicht in einen anderen Bauplatz, am Ufer 0,6 m vor der Ufermauer mit ihrer Kante), nach der Nutzung und dem
  Samen der Parzelle: am Haus Pflaster, ein Weg aus Kies
  von der Hintertür nach hinten (frei, wie der Platz vor der Tür), daneben Erde oder Rasen mit Beeten, einem Obstbaum
  (durch `baum`), Schuppen, Holz, Wäsche, Fässern, beim Gasthaus ein Wagen und ein Tor nach hinten; zum Nachbarn ein Zaun
  oder eine Mauer 20 cm innen (frei von Gewänden und Läden eines Nachbarn mit Fenstern auf der Grenze), hinten ein Zaun.
- **Häuser an schmalen Gassen** (bis 4,5 m, nach Welle 4) stehen 70 cm hinter der Grenze ihres Bauplatzes (auf einem
  flachen Bauplatz nur so weit, wie das Haus mit 5,8 m Tiefe darauf bleibt): ihre Stufen (bis 65 cm vor der Wand),
  Schaufenster und Prellsteine bleiben auf dem eigenen Grund. In der Hafnergasse (4 m) ragte unter 15 cm Höhe vorher bis
  0,63 m in die Gasse, jetzt höchstens 0,22 m (die Stufen eines 6 m flachen Hauses 64 m südlich des Wagens: dort 3,78 m
  frei); am Wagen des Onkels nichts.
- **Der Weiler Erlenried** (`weiler.jfs`, nach Welle 4) im Südosten, in den Zellen 3,5 bis 5,6 (GameCAD: `town.hamlets`): die
  acht Parzellen mit Bauplätzen sind Bauernhöfe, je vorn das Wohnhaus aus Fachwerk mit dem Giebel zur Straße (die Grammatik
  ohne Nachbarn), daneben längs der Grenze der Stall aus Quadern (Stalltüren und kleine Fenster zum Hof, der Heuboden im Dach),
  hinten quer die Scheune (verputzter Bruchstein mit Lüftungsschlitzen, das Tor zum Hof, Giebel aus Fachwerk), dazwischen der
  Hof aus Erde mit Misthaufen, Ziehbrunnen, Leiterwagen und Holz, vorn ein Hoftor, wo Platz ist; die Parzellen ohne Bauplätze
  sind Obstwiesen oder Gärten mit Zaun und Pforte. Die Dorfstraße hat statt Bordsteinen ein Bankett aus Erde, die Ränder Kies.
  Bäume des Plans auf einer Parzelle bleiben frei; ihr Platz rechnet mit den Bauten des Hofs. Die Zäune vorn lassen 1 m um
  jeden Baum des Plans frei, auch um die knapp vor der Front auf dem Dorfplatz (der Stamm mit seinem Wurzelanlauf).
- **Die Stilprobe** steht auf dem Sonderbau der Werkstatt (`clock_workshop`, 27,4 x 10 m an der Ecke der Südseite des Markts
  zur Hafnergasse): Eckhaus an der Gasse, Giebelhaus, die Werkstatt des Großonkels (hinter der Tür der leere Raum von 7,2 x
  6,5 x 2,75 m für Welle 4a), zweites Giebelhaus; das Straßenschild „Hafnergasse" am Eckhaus.
- **Der Boden** je Zelle von 128 m (Export `ground`, `ground_lines`): Fahrbahn (Pflaster), Platz (Kopfsteinpflaster), Gehweg
  (Platten), Gasse, Weg (Kies, Erde), Hof, Grün (Rasen, Wiese, Erde), Gleisbett, Land, Wasser über einer Sohle aus Steinen;
  Bordsteine aus Granit mit Rinne und Gullys, wo die tiefe Fahrbahn an anderes grenzt (ihre Oberkante 8 mm über dem Gehweg:
  bündig gewannen Gehweg und Bordstein abwechselnd die Tiefe); Ufermauern aus Quadern mit einer Kante
  aus Sandstein am Wasser. Die Flächen einer Zelle füllen sie genau einmal.
- **Straßenbahn**: Rillenschienen entlang der Linie des Plans (auch über die Alte Brücke), Fahrdraht, Auslegermasten aus dem
  Export (`tram_poles`: alle 30 m auf dem Gehweg, auf Plätzen auf dem Pflaster; näher als 1,5 m vor Häusern ein kürzerer
  Mast unter den Traufen), die Schilder der Haltestellen. Unter den Brücken keine Ufermauer: dort ihre Widerlager. Ein
  Bereich, der allein eine Welt ist (das Marktviertel des Spiels, `markt.jfs`: `draht_gehalten`), spannt den Draht nur von
  der Klemme seines ersten bis zu der seines letzten Masts (vor Welle 5, S26: vorher lief er 12 und 19 m darüber hinaus bis
  an das Ende der Schienen und hing in der Luft); die Läufe der Zellen der Stadt enden mit ihm am Rand der Zelle, die Masten
  dahinter baut die Zelle daneben.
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
- **Sonderbauten** (`einzel.jfs`): Rathaus am Markt, Stadtkirche St. Martin am Kirchplatz (vor Welle 5, S25: Kaff- und
  Traufgesimse, Wimperge über den Portalen, Fenster an den Enden des Schiffs, im Norden und im Schluss des Chors; am Turm
  Fenster in die Halle, ein Gurtgesims, Blendnischen mit Lichtschlitzen, Nischen neben den Uhren; im Ostgiebel eine
  gestaffelte Blendarkade und ein Okulus), Bahnhof mit Bahnsteig und zwei Gleisen (vor Welle 5, S25: die Flügel mit sechs
  Achsen ringsum, Fenster in den Flanken der Halle über den Flügeln, zum Bahnsteig Fenster neben den Türen und Bogenfenster
  über seinem Dach), Kalmemühle am Mühlgraben, Brücken (die Alte Brücke über die Kalme, der Steg des Mühlwegs aus Stein, zwei Stege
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
| `haltestelle_244` | das Schild der Haltestelle „Markt" (je Haltestelle `haltestelle_ID` mit ihrem Namen), y die Höhe des Bodens dort |
| `auto_onkel` | (S17) der Platz des Wagens des Großonkels in der Hafnergasse: die Markierung `auto_onkel` des Plans (GameCAD, Zeichnen › Punkte › Markierung); jede Markierung des Plans ist ein Anker unter ihrem Namen, die Gier aus ihrer Richtung |
| `kirche_suedportal`, `kirche_westportal`, `bahnhof_eingang`, `bahnhof_bahnsteig`, `muehle_tuer`, `bruecke_ID` | die Türen der Sonderbauten, der Bahnsteig, die Mitte jeder Brücke |
| (Plan) `start` | der Startpunkt der Figur am Bahnhof steht im Export (`start`) |

Parkplätze und andere Plätze, die nur das Spiel deutet, sind Markierungen des Plans (S17): ein Punkt mit Name und Richtung.

**Geänderte Anker** (nach Welle 4; die Werte vorher aus Welle 4c, Entwurf 2):

| Anker | vorher | nachher | warum |
| --- | --- | --- | --- |
| `haltestelle_244` | -255,23 0,0 -19,01 | -255,23 -0,15 -19,01 | y ist die Höhe des Bodens am Schild (der Markt liegt dort 15 cm tief); bis Welle 4 stand dort immer 0,0 |
| `auto_onkel` | – | -302,99 0,0 14,51, Gier -11,9 | neu: die Markierung des Plans (S17) |

Alle anderen Anker sind gleich geblieben (`stadt_zellen.py` druckt sie je Zelle).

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
& . - und Ziffern); nur der Kopf der Haltestelle und der Name am Bahnhof sind in Versalien (dann ß als SS, wie 1912).

**Der Name der Stadt am Bahnhof** (vor Welle 5, S30; `stadtplan.NAME`, „Gerbersheim"), wo Empfangsgebäude um 1910 ihn
trugen: zum Platz ein Fries aus gelbem Sandstein über den drei Türen der Halle (Art `bahnhof`: 11,5 x 0,84 m, von der
äußeren Kante des Gewändes der linken bis zu der der rechten Tür, unten 15 cm über den Schlusssteinen, oben trägt er die
Sohlbänke der Bogenfenster), darauf erhabene Versalien aus Gusseisen in DejaVu Serif Bold, 43 cm hoch, 2,5 cm tief und
gefast, weit gesperrt wie eine Inschrift (320 Tausendstel); dunkel auf dem hellen Stein ist er vom Platz aus auch im
Schatten des Morgens zu lesen. Am Bahnsteig zwei Tafeln aus weißer Emaille (Art `bahnsteig`: 0,6 m hoch, so breit wie der
Name, schwarz und beidseitig beschriftet, Inter SemiBold in Versalien, ein schwarzer Rahmen), an zwei Flacheisen unter dem
Träger des Bahnsteigdachs in den Feldern links und rechts der mittleren Säule, die Unterkante 3,25 m über dem Bahnsteig: aus
dem Zug und vom Bahnsteig zu lesen (die Wand der Halle über dem Dach sieht man von unter ihm nicht). Dabei gefunden: das Dach
des Bahnsteigs lag seit Welle 4c gespiegelt im Gebäude (über dem Bahnsteig standen nur Säulen und Träger); jetzt deckt es
ihn. Sonst nennt kein Inhalt die Stadt beim Namen; wer es tut, nimmt `stadtplan.NAME`.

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
build/release/win/modeltool.exe apps/game2/content/stadt/maueranker.jfs --pruefen --cameras --out OUT   # die Maueranker nah
build/release/win/modeltool.exe --szene apps/game2/content/stadt/einzelstueck.jfs --param art=station --out OUT --light morgen,abend   # der Name am Bahnhof
build/win/modeltool.exe --test stadt                                               # die Gruppe stadt (eingebaut, auch im Browser)
build/win/modeltool.exe apps/game2/content/stadt/schilder.jfs --pruefen           # jede Art von Schild, streng geprüft
build/win/modeltool.exe --test schrift                                             # Schrift, Flächen, die Arten der Schilder
build/win/modeltool.exe --checksum                                                 # die dritte Zeile: modeltool stadt
# (nach Welle 4) eine Zelle mit den Häusern bis 25 m um sie (als Hüllen), der Passung und der Prüfung der kahlen Wände
build/release/win/modeltool.exe apps/game2/content/stadt/stadt.jfs --param i0=-3 --param k0=-1 --param rand=25 --waende --waende-bereich -384,-128,-256,0 --out DIR
python apps/game2/content/stadt/stadt_zellen.py build/release/win/modeltool.exe OUT   # die ganze Stadt, eine Zelle je Lauf
```

**Die Prüfung der kahlen Wände** (nach Welle 4, S16; `modeltool --waende`, `walls.rs`, die Regeln in `waende.txt`): jede Wand,
die man von öffentlichem Raum aus sieht (Straße, Platz, Gasse, Weg, Grün, Ufer), trägt kein kahles Quadrat von 2,5 m: dort
ist eine Öffnung oder ein Teil vor ihr (Fenster, Rahmen, Laden, Balken, Gesims, Schild, Rohr, Malerei). Eine Wand ist kahl,
wo Strahlen aus 70 cm vor ihr (fünf je Feld von 25 cm) nichts vor ihr treffen (eine Wand, vor der näher ein Nachbar
steht, sieht man nicht: die Stadt deckt sie bis 0,65 m); gesehen, wo ein waagrechter Strahl von ihr
(gerade und bis 75 Grad zur Seite) über öffentlichen Boden geht, bevor er auf etwas trifft (Bäume, Masten, Laternen und
Draht verdecken nichts), bis 20 m weit. Ein Lauf einer Zelle baut die Häuser bis 25 m um sie als Hüllen dazu (`--param
rand=25`), damit die Häuser am Rand nicht frei stehen; Befunde zählen nur in der Zelle (`--waende-bereich`). Ausnahmen
stünden mit ihrem Grund in `waende.txt`; seit vor Welle 5 (S25) gibt es keine mehr (bis dahin die Stadtkirche und der
Bahnhof). `stadt_zellen.py` fährt die Prüfung über alle Zellen; das Ziel ist 0 Befunde je Zelle; seine Tabelle nennt je
Zelle auch die Dreiecke mit Zwischenständen (die Grenze eines Laufs).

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
