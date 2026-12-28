# Spiel 1 -- der spielbare Kern (G7h)

Spiel 1 ist das erste Spiel der Spiel-Engine ([GAME.md](GAME.md), Stufe G7h): ein schneller Mehrspieler-Shooter in
Cartoon-Grafik, jeder gegen jeden oder in zwei Teams, in Runden, im Browser und auf dem Desktop. „Spiel 1“ und `game1` sind Arbeitsnamen; den Namen
wählt der Nutzer vor der ersten Veröffentlichung (entschieden am 24.11.2026; ohne fremde Marken). Name, Figuren, Karte und Waffe sind eigen, nichts ist nachgebaut, nichts
heruntergeladen: Karte und Figur sind JFScript für [`apps/modeltool`](../apps/modeltool/README.md), alles andere ist
Code.

Stand: Teil 1 und von Teil 2 die Welle 1 (2026-12-03: Waffen, Klang, Einstellungen) und die Welle 2 (2026-12-03: drei
[Karten](#karte), [Spielarten und Runden](#spielarten-und-runden): Teams, Runden, die Wahl von Karte und Spielart beim
Erstellen eines Raums). Spielbar sind drei Karten, vier Waffen (eine davon mit
fliegenden Geschossen), jeder gegen jeden oder Rot gegen Blau, Runden, Räume per Code, Bots auf dem Server, das Üben gegen
Bots ohne Server, HUD, Start-, Pausen- und Einstellungsmenü, im Fenster unter Windows, Linux und macOS und im Browser.
Was Teil 2 noch bringt, steht unter [Für Teil 2](#für-teil-2). Seit G7e Teil 2 (Netcode): Abschussliste und Treffermarke als
zuverlässige Ereignisse, Raum verlassen mit LEAVE, die eigene Figur mit geglätteten Korrekturen, die Räume des Servers auf
Threads, Clients ohne Fenster für Messungen (`--client`), der Browser als Client gegen den Server geprüft. Seit
Teil 2, Welle 1b: [Klang](#klang), im Programm berechnet, und [Einstellungen](#einstellungen) für Tasten, Grafik
und Ton.

| Teil | Wo |
| --- | --- |
| Regeln: alle Zahlen | [`rules.rs`](../apps/game1/crates/game1_core/rules.rs) |
| Karte und Modelle (`.g1m`), die Physik-Welt der Karte | [`map.rs`](../apps/game1/crates/game1_core/map.rs) |
| Bewegung und Waffen hinter `Movement` | [`movement.rs`](../apps/game1/crates/game1_core/movement.rs) |
| Die Figuren als Kapseln einer Physik-Welt: sie blockieren einander; ein freier Platz neben einem besetzten Startplatz | [`crowd.rs`](../apps/game1/crates/game1_core/crowd.rs) |
| Die vier Waffen einer Figur, das Muster des Streuers | [`guns.rs`](../apps/game1/crates/game1_core/guns.rs) |
| Geschosse und Explosionen | [`shell.rs`](../apps/game1/crates/game1_core/shell.rs), im Bild [`shells.rs`](../apps/game1/src/shells.rs) |
| Der Raum (`RoomSim`): Treffer, Tod, Rückkehr, Teams, Runden | [`sim.rs`](../apps/game1/crates/game1_core/sim.rs) |
| Der Zustand des Raums als Entität, die Wahl des Erstellers, die Karten eines Raums, was ein Client davon nachführt | [`round.rs`](../apps/game1/crates/game1_core/round.rs) |
| Bots: ihr Verstand und ihre Schwierigkeit, ihre Wege über die Karte | [`bot.rs`](../apps/game1/crates/game1_core/bot.rs), [`nav.rs`](../apps/game1/crates/game1_core/nav.rs) |
| Der Server auf echten Sockets | [`host.rs`](../apps/game1/crates/game1_core/host.rs), [`apps/game1-server`](../apps/game1-server/README.md) |
| Der Client: Verbindung, Vorhersage, Effekte, HUD-Zustand | [`play.rs`](../apps/game1/src/play.rs), [`local.rs`](../apps/game1/src/local.rs) |
| Das Bild: Look C, Figuren, Waffe, Partikel | [`scene.rs`](../apps/game1/src/scene.rs), [`look.rs`](../apps/game1/src/look.rs) |
| Fenster, Menüs, HUD | [`app.rs`](../apps/game1/src/app.rs), die Einstellungen [`settings.rs`](../apps/game1/src/settings.rs), Gamepads in den Menüs [`pads.rs`](../apps/game1/src/pads.rs) |
| Klang: Synthese und Abspielen, was ein Client hört | [`sound.rs`](../apps/game1/src/sound.rs), [`ears.rs`](../apps/game1/src/ears.rs) |
| Die kleinere 3D-Ansicht, gestreckt | [`upscale.rs`](../apps/game1/src/upscale.rs), [`upscale.wgsl`](../apps/game1/src/upscale.wgsl), [`tools/shaders.py`](../apps/game1/tools/shaders.py) |
| Karten, Figur, Waffen und Geschoss in JFScript, gebacken | [`content/`](../apps/game1/content/werft.jfs), [`bake.rs`](../apps/game1/src/bake.rs), [`tools/content.py`](../apps/game1/tools/content.py) |
| Bilder der Waffen zur Wahl (`--pictures`), der Karten (`--map-pictures`) | [`pictures.rs`](../apps/game1/src/pictures.rs) |
| Tests und Messungen | [`t_map.rs`](../apps/game1/src/t_map.rs), [`t_move.rs`](../apps/game1/src/t_move.rs), [`t_block.rs`](../apps/game1/src/t_block.rs), [`t_match.rs`](../apps/game1/src/t_match.rs), [`t_round.rs`](../apps/game1/src/t_round.rs), [`t_net.rs`](../apps/game1/src/t_net.rs), [`t_sound.rs`](../apps/game1/src/t_sound.rs), [`t_menu.rs`](../apps/game1/src/t_menu.rs), [`t_pad.rs`](../apps/game1/src/t_pad.rs), [`t_render.rs`](../apps/game1/src/t_render.rs), [`bench.rs`](../apps/game1/src/bench.rs), [`loopback.rs`](../apps/game1/src/loopback.rs) |

## Spielen

```sh
python build_rs.py run game1                        # Fenster: „Üben gegen Bots“ oder einem Server beitreten
build/win/game1-server.exe --bots 4                 # Server auf 127.0.0.1:27960, Räume mit vier Bots
build/win/game1-server.exe --bots 6 --mode team --map 0   # Räume ohne Wahl ihres Erstellers: Team auf der Werft
build/win/game1-server.exe --bots 6 --difficulty hard     # ... und Bots auf Schwer (easy, medium, hard)
build/win/game1-server.exe --bind 0.0.0.0 --web build/web/game1   # im LAN, dazu die Browser-Ausgabe auf http://…:27960/
build/linux/game1-server --bind 192.0.2.10 --port 47320 --log     # mit Zählern je Spieler alle 10 s (Messungen)
build/win/game1.exe --client 192.0.2.10:47320 --clients 3 --secs 60   # Clients ohne Fenster: Umlauf, Schwankung, Verlust, Korrekturen
build/win/game1.exe --client 127.0.0.1 --mode team --map 0 --fire   # der erste Client wählt für seinen Raum Team auf der Werft
build/win/game1.exe --pictures ORDNER               # die Waffen, ein Geschoss, eine Explosion als PNG (ohne Fenster)
build/win/game1.exe --map-pictures ORDNER          # jede Karte im Look des Spiels als PNG (ohne Fenster; ORDNER/werft/ …)
build/win/game1.exe --bench-maps                   # Dreiecke und Zeit eines Bildes je Karte
build/win/game1.exe --mute                          # das Fenster ohne Klang
build/win/game1.exe --stats                         # das Fenster misst in einem Raum: alle 10 s eine Zeile (Umlauf, Bilder, Korrekturen)
build/win/game1.exe --sounds ORDNER                 # jeder Klang als WAV, dazu ein Gefecht und liste.txt (zum Anhören)
```

Im Startmenü: Name, Server (Adresse:Port; im Browser spielt man auf dem Server, von dem die Seite kam), Raumcode, Karte
(die Namen aus `map::MAPS`: neue Karten stehen von selbst darin), Spielart („Jeder gegen jeden“, „Team (Rot gegen
Blau)“) und daneben die Bots („Leicht“, „Mittel“, „Schwer“: [Schwierigkeit](#schwierigkeit)). „Raum erstellen“ macht
einen Raum mit Karte, Spielart und Schwierigkeit, sein Code steht oben links und im Pausenmenü (mit dem, was der Raum
spielt: „Werft · Team (Rot gegen Blau) · Bots: Schwer“); „Raum beitreten“ nimmt den Code (auch als Link: `#CODE`,
`?room=CODE`) und spielt, was der Raum spielt; „Üben gegen Bots“ spielt die gewählten. Die Wahl steht in `settings.ini`
(`map`, `mode`, `difficulty`), sobald sie sich ändert. Ein Raum, dessen Ersteller nichts wählt, spielt die Vorgaben des
Servers (`--map ID`, `--mode ffa|team`, `--difficulty easy|medium|hard`; ohne: Karte 0, jeder gegen jeden, Mittel; eine
unbekannte Karte, Spielart oder Schwierigkeit beendet den Server mit Code 2, `--help` nennt sie). Steuerung: ein Klick in die Ansicht fängt den Zeiger (der Klick schießt nicht), WASD
nach der Lage der Tasten, die Maus schaut, linke Taste schießt, 1 bis 4 oder das Mausrad wechseln die Waffe, die rechte
Taste hält den Zoom des Präzisionsgewehrs, R lädt nach, Leertaste springt (gehalten bei jeder
Landung), Strg oder C duckt, Umschalt geht leise, Tab hält die Punktetafel (am Ende einer Runde ist sie offen), Esc
pausiert (der Lock endet: Pausenmenü).
Alles sind Aktionen der `ActionMap` (`weapon1` … `weapon4`, `next_weapon`, `prev_weapon`, `zoom`, …); das sind die Vorgaben,
jede Taste lässt sich in den Einstellungen ändern. Die Menüs gehen auch ohne Maus (Tab, Pfeile, Enter, Esc geht aus den
Einstellungen zurück). F11 schaltet das Vollbild (auf dem Desktop; im Browser ist F11 das Vollbild des Browsers).

**Mit einem Gamepad** (seit Welle 4, 2026-12-05; Xbox-Namen, ein PlayStation- oder Nintendo-Pad nach der Lage derselben
Knöpfe): Ein Pad spielt ohne Pointer-Lock (entschieden am 24.11.2026, GAME.md G7a). A auf „Raum erstellen“, „Raum
beitreten“ oder „Üben gegen Bots“ geht in den Raum und spielt mit dem Pad; dieser Druck löst nichts aus (`lib/game`
verschluckt ihn wie den Klick, der den Lock holt). Die Belegung (`Controls::PAD` in [`play.rs`](../apps/game1/src/play.rs);
die Seite „Gamepad“ der Einstellungen zeigt sie):

| Aktion | Pad | Aktion | Pad |
| --- | --- | --- | --- |
| gehen, seitwärts | linker Stick (analog: halb ausgelenkt halb so schnell) | umsehen | rechter Stick (180°/s bei vollem Ausschlag, Totzone 0,15, Kurve 2) |
| schießen | RT | Zielfernrohr (gehalten) | LT |
| springen (gehalten bei jeder Landung) | A | ducken (gehalten) | B |
| nachladen | X | leise gehen (gehalten) | linker Stick drücken |
| nächste Waffe | Y oder RB | vorige Waffe | LB |
| Waffe 1, 2, 3, 4 | Steuerkreuz hoch, rechts, runter, links | Punktetafel (gehalten) | Ansicht |
| Pause | Menü | | |

In den Menüs: Steuerkreuz oder linker Stick wählt (hoch und runter, rundum; gehalten nach 0,4 s alle 0,12 s weiter),
links und rechts ändern eine Liste, einen Regler oder das Register, A drückt einen Knopf, setzt einen Haken oder nimmt in
einer Liste die nächste Wahl, B geht zurück (aus den Einstellungen; im Pausenmenü spielt es weiter, wie Menü), LB und RB
wechseln die Seite der Einstellungen. Die Textfelder (Name, Server, Raumcode) brauchen die Tastatur: Das Pad überspringt
sie. Im Spiel pausiert Menü (oder Esc, das beim Spielen mit dem Pad kein Lock nimmt). Ein Klick in die Ansicht holt wie
bisher den Lock, und die Maus spielt weiter. Vibration kommt später (GAME.md G7a). Mit Maus und Tastatur spielt sich alles
wie vorher.

## Crates

- **`apps/game1`** (Client, `org.jfreund.game1` als Arbeits-Id): Fenster, Bild, Menüs, die Vorhersage, das Üben,
  die Test-Gruppen und Messungen (`--check`, `--sums`, `--bench`, `--loopback`), das Backen (`--bake`). Windows,
  Linux (glibc, wegen der GPU), macOS, Browser.
- **`apps/game1-server`** (`org.jfreund.game1_server`): der Server, ein Konsolenprogramm; unter Linux statisch ohne
  libc wie die anderen Server, auch Windows. Er nennt nie `render3d` oder `gpu`.
- **`apps/game1/crates/game1_core`** (lokales Crate, beide nennen es): Regeln, Karte, Bewegung, Raum, Bots, die
  Server-Schleife. Ohne GPU, `#![no_std]`, `#![forbid(unsafe_code)]`.

Warum ein lokales Crate unter `apps/game1` und nicht in `lib/`: Es ist Spiel, keine Engine (E3: Spiel-Bausteine in
eigene Crates, das Spiel selbst in `apps/`); beim Auszug (G7p) geht es mit dem Spiel ins eigene Repository. Warum
nicht ein zweites Programm in `apps/game1/BINS`: Der Plan nennt `apps/<spiel1>-server`; ein eigenes App-Verzeichnis
gibt dem Server eigene PACKAGE, PERMISSIONS und Tests. Cargo vereinigt keine Features, die es nicht gibt: Der Server
nennt `game1_core`, `game`, `netchan`, `netio`, nie den Client, also kommt keine GPU in seinen Abhängigkeitsgraphen.

## Karte

**Gewählt: JFScript → modeltool → `.glb` → `game1 --bake` → `.g1m`, eingecheckt.** Weder Client noch Server führen
JFScript beim Start aus; beide lesen dieselbe kleine Binärdatei (106 bis 214 KB für eine Karte, 40 KB für die Figur) und
bauen daraus dasselbe Dreiecksnetz der Kollision aus denselben `f32` (Prüfsumme des Netzes in den Tests). Gründe:

- **modeltool bleibt die eine JFScript-Anbindung** (E7): Die Karte nutzt `geom.*` und `model.*`, wie sie sind, und
  bekommt die Bilder (Ansichten vorn, Seite, oben, schräg) und Prüfungen (geschlossen, Normalen außen, Budget, Maße)
  umsonst, die Rückmeldeschleife für KI wie für Menschen. Eine eigene Anbindung in Spiel 1 hätte modeltools 900
  Zeilen Host-Funktionen verdoppelt.
- **Was eine Karte mehr braucht als ein Modell, steht in den Namen der Teile**: `@spawn 90 rot` (ein Startplatz, Blick
  90° links von −Z, das dritte Wort das Team: `rot`, `blau` oder keins), `@weg` (Wegpunkt der Bots; `@weg Steg`: einer
  auf dem hohen Ort „Steg“, [Bots](#bots)), `@bild 90 -10`
  (ein Blickpunkt für die Bilder: Blick und Nicken in Grad, das Auge in der Mitte des Markers), `@muendung` (die
  Mündung der Waffe); `#deko` (gezeichnet, ohne Kollision), `#unsichtbar` (Kollision, nicht gezeichnet: die Sperren
  über den Mauern), `#rand` (Randlicht wie Figuren und Requisiten). So braucht modeltool keine Änderung.
- **Das Format `.g1m`** (Materialien, Teile mit Positionen, Normalen, Indizes, Marker, Verbindungen der Wegpunkte mit
  ihrer Art; Version 2 seit Welle 3, Version 1 hatte keine Art) liest der Server ohne glTF (kein JSON, keine
  Bilddecoder im statischen Server). Die Verbindungen der Wegpunkte rechnet das Backen einmal mit `lib/physics` (eine
  Kugel von 0,3 m kommt in 1 m Höhe durch, der Boden entlang der Linie ist da und springt nirgends um mehr als 0,45 m)
  und seit Welle 3 mit der Bewegung selbst ([Wege](#wege)).
- **Neu bauen gibt dieselben Bytes**: `python apps/game1/tools/content.py --check` baut jedes Skript neu und
  vergleicht Byte für Byte (geprüft: gleich). Das ist kein Test von `build_rs.py test game1`, weil der modeltool und
  JFScript braucht; die Tests prüfen die eingecheckten Dateien (Rücklesen Byte für Byte, Prüfsumme der Kollision,
  Startplätze, Wegpunkte, 20 000 Strahlen, je Karte). `content.py` zeichnet die Bilder (`build/game1-content/NAME/
  sheet.png`) mit `--param bild=true`, dann lässt eine Karte ihre unsichtbaren Teile weg und das Bild zeigt, was das
  Spiel zeichnet; gebacken wird aus einem zweiten Lauf mit allen Teilen (`build/game1-content/NAME/bake/`).

**Die Karten** (`map::MAPS`: jede mit einer festen Id, die ein Raum nennt, und dem Namen für die Menüs; eine Id
ändert sich nie und kommt nie an eine andere Karte; die erste ist die Vorgabe). Seit Teil 2, Welle 2a drei, für 2 bis 16
Figuren, jeder gegen jeden und zwei Teams:

| Id | Karte | Innen, Rand | Wofür | Dreiecke gezeichnet / Kollision | Startplätze | Wegpunkte (Verbindungen, [Wege](#wege)) |
| --- | --- | --- | --- | ---: | --- | --- |
| 0 | Werft | 56 × 40 m, Mauern 4,5 m | ein offener Hof mit Deckung, Plattform und Steg: alles ein wenig | 2288 / 1960 | 7 rot, 7 blau | 48 (164) |
| 1 | Gassen | 52 × 40 m, Fassaden 8 m | nah und hoch: Ecken, Türen, Durchgänge, Dächer (Streuer, Werfer um die Ecke) | 4306 / 2930 | 7 rot, 7 blau | 76 (196) |
| 2 | Steinbruch | 80 × 40 m, Felswände 10 m | offen und weit: lange Linien, Deckung in Abständen (Präzisionsgewehr) | 2916 / 2328 | 7 rot, 7 blau | 67 (255) |

**Teams**: Rot hat seine Startplätze auf der einen Seite, Blau auf der anderen, je sieben; jeder Startplatz gilt
auch für jeder gegen jeden (die Spielart und ihre Wahl der Startplätze baut Welle 2b). Gassen und Steinbruch sind
punktsymmetrisch (um die Mitte gedreht: beide Teams haben dieselben Wege); auf der Werft sind die Startplätze an der
Mitte gespiegelt (x → −x), die Werft selbst ist es nicht ganz (der Steg liegt für beide im Norden, die vier Container
stehen ungefähr, nicht genau, gedreht zueinander). Jeder blickt beim Start zur Mitte.

**Die Werft** ([`werft.jfs`](../apps/game1/content/werft.jfs)): ein Hof von 56 × 40 m zwischen Ziegelmauern (4,5 m),
in der Mitte eine Plattform (1,6 m) mit zwei Rampen und einer Deckung oben, im Norden ein Steg auf 3 m mit
Geländern und Treppen an beiden Enden, fünf Container (einer auf einem anderen), Kisten und Fässer mit Randlicht,
sieben niedrige Deckungsmauern, gelbe Linien. **Seit Teil 2 mit Booleschen Schnitten** (entschieden am 24.11.2026),
wo sie das Spiel ändern; Größe, Anordnung und Farben blieben:

- Der rote Container (unter dem blauen) und der grüne sind **Röhren zum Durchlaufen** (innen 2 m breit, 2,25 m hoch):
  gedeckte Wege durch den Westen und den Südosten.
- Der blaue und der orange haben **ein offenes Ende und eine Tür** (1,6 m) in der Seite zur Mitte: Nischen mit zwei
  Eingängen für den Streuer, zum Werfer offen.
- **Unter dem Steg** tragen ihn statt drei Pfeilern zwei Stützen quer zum Deck, durch jede ein **Bogen** (1,5 m breit,
  2,45 m hoch): unter dem Platz der Präzisionsgewehre ein Gang in drei Abschnitten mit Deckung gegen Schüsse entlang
  des Stegs.
- Innen sind die Container **dunkler ausgekleidet** (nur gezeichnet, 2 cm): Look C hat keine Umrisse, und eine Öffnung
  in einer Wand derselben Farbe und desselben Lichts war im Bild nicht zu sehen.
- Über den Mauern eine **unsichtbare Sperre** bis 10 m: Vom Geländer des Stegs (4 m) hätte ein Sprung die Mauerkrone
  (4,75 m) erreicht, und dahinter ist nichts.

Die Startplätze: sieben rote am Rand im Westen, sieben blaue gespiegelt im Osten, der nächste Gegner mindestens 20 m
entfernt. 15 Wegpunkte mehr: durch jeden Container und unter dem Steg.

**Gassen** ([`gassen.jfs`](../apps/game1/content/gassen.jfs), neu): ein Viertel aus Häusern zwischen hohen Fassaden.
Drei mal drei Blöcke mit Gassen von 3 und 4 m dazwischen; in der Mitte statt eines Blocks ein Platz mit einem Brunnen
(0,95 m, Deckung). Auf jeder Seite: ein **Hofhaus** am Hof des Teams (vier Mauern von 4 m um einen offenen Hof, in
jeder Mauer eine Tür mit Bogen, innen zwei Kisten), ein **Dachhaus** (Dach auf 3,2 m mit Brüstung, eine Treppe vom Hof
hinauf, eine **Brücke** über die Gasse zum Block am Platz), ein **hohes Haus** (6,5 m mit Satteldach, nicht
begehbar), das die Sicht aus dem Hof lenkt, und am Platz ein Block mit Dach und Brüstung (eine Treppe vom Platz) und
einem **Durchgang** (2,4 × 2,6 m, 10 m lang, innen dunkel) darunter. Die eine lange Linie für das Präzisionsgewehr läuft
von Hof zu Hof durch die Türen der Hofhäuser über den Platz, der Brunnen steht in ihrer Mitte. Boolesche Schnitte: die
Brüstungen und ihre Lücken für Treppen und Brücken, die Türen der Hofhäuser (Rechteck vereinigt mit einem Zylinder),
der Durchgang, das Becken des Brunnens. Fenster auf den Fassaden sind dunkle Kästen (nur gezeichnet). Rot startet im
westlichen Hof, Blau im östlichen (der nächste Gegner mindestens 39 m entfernt).

**Steinbruch** ([`steinbruch.jfs`](../apps/game1/content/steinbruch.jfs), neu): eine lange Grube zwischen Felswänden.
Entlang jeder langen Seite eine **Terrasse** auf 3 m (60 m lang, 6 m tief) mit einer Felskante von 1 m als Deckung
(mit Lücken), erreichbar über eine **Rampe aus Schutt** nahe einer Basis und eine Treppe in der Hälfte des anderen
Teams; in der Mitte ein **Felsrücken** (16 × 5 m, 2,2 m hoch, oben abgeschrägt) mit einem **Spalt** (1,8 m) quer
hindurch und einer Schuttrampe an jedem Ende; auf der Sohle gebrochene Blöcke (1,4 m, gestapelt 2,8 m) und Findlinge
(abgeschrägt, `m.bevel`) in Abständen; an jedem Ende eine **Baracke** mit zwei Türen und einem Fenster zur Grube; ein
**Portalkran** quer über die Grube als Zeichen der Mitte (der Träger auf 9 m, ein Block hängt über dem Spalt). Die
Schuttrampen sind der Schnitt (`geom.intersection`) eines Keils mit einem Prisma: ihre Flanken liegen unter 40°, man
kommt auch von der Seite hinauf. Mit senkrechten Seiten blieben Bots in der Ecke zwischen Rampe und Felsrücken hängen
(16 Bots, 2 Minuten: 14 Mal 2 s fast still, mit den Flanken 5). Rot startet am Westende, Blau am Ostende (der nächste
Gegner mindestens 63 m entfernt).

**Wie die zwei neuen entstanden** („Bilder zur Wahl vor dem Backen“): je zwei Rohbauten aus Quadern mit Bildern von
oben und schräg, gewählt und ausgebaut wurde einer. Die Skripte und Bilder beider liegen außerhalb des Repositorys (im
Archiv `g7h2-karten/<karte>/variante-a` und `variante-b`), dort auch die Bilder der fertigen Karten.

| Karte | Variante A (gebaut) | Variante B | Warum A |
| --- | --- | --- | --- |
| 1 | Gassen: Blöcke, Gassen, Höfe, Dächer | Tanklager: sechs Tanks (8 m breit, 7 m hoch) in niedrigen Mauerringen, zwei Rohrbrücken auf 4 m quer über die Karte, ein Pumpenhaus | anders als die Werft (Stadt statt Industriehof), mehr Ecken und Türen für Streuer und Werfer, die Höhe über lesbare Wege; das Tanklager wäre wieder ein Industriehof, und seine Brücken über offenem Boden gehören dem Präzisionsgewehr wie Karte 2 |
| 2 | Steinbruch: Grube, Terrassen, Felsrücken | Kanal: ein trockener Kanal (10 m breit, 3 m tief) längs durch ein Ufergelände, drei Brücken, Schuppen | ein eigenes Bild (Fels und Sand) neben Werft und Gassen; der Kanal teilt die Karte in drei Bahnen, die sich nur an den Brücken kreuzen (eher Engstellen als Deckung in Abständen), und Ufer mit Schuppen und Kisten sind der Werft nah |

**Bilder** (`game1 --map-pictures ORDNER [DATEI.g1m …]`, [`pictures.rs`](../apps/game1/src/pictures.rs)): jede Karte im
Look des Spiels, 1280 × 720 offscreen, von einem roten und einem blauen Startplatz, steil von oben und von ihren
`@bild`-Punkten, mit Figuren auf einigen Wegpunkten (für den Maßstab). Der Ordner muss schon da sein.

**Beim Bauen gemerkt**: In JFScript teilt `/` zwei ganze Zahlen ganzzahlig (`(-17 + -10) / 2` ist −13); ein Quader aus
Ecken teilt darum durch `2.0`, sonst sitzt er 0,5 m daneben.

**Die Figur** ([`figur.jfs`](../apps/game1/content/figur.jfs)): 1,8 m wie die Kapsel, aus starren Teilen ohne
Skelett: Beine, Rumpf, Kopf mit Mütze und Augen, Arme, Hände, die Waffe (ein „Funkenwerfer“ mit leuchtendem Tank). Das
Spiel bewegt die Teile: die Beine um die Hüfte (Gehen, in der Luft angezogen), Arme, Hände und Waffe um die Schulter
mit dem Nicken, der Kopf mit 40 % davon; geduckt werden die Beine gestaucht und der Rest sinkt um 0,6 m. Die Jacke
bekommt je Spieler eine von acht Farben, im Team die Farbe des Teams.

**Die Waffen** ([`streuer.jfs`](../apps/game1/content/streuer.jfs), [`werfer.jfs`](../apps/game1/content/werfer.jfs),
[`praezision.jfs`](../apps/game1/content/praezision.jfs)): eigene Entwürfe in den Koordinaten der Figur (die rechte Hand am
Griff, die linke darunter), jede mit ihrer Farbe: der Streuer ein kurzer Kasten mit gelb gesäumtem Trichter und drei
Kugeln oben (1404 Dreiecke, 49 KB), der Werfer ein grünes Rohr mit roten Ringen und einem Topf an der Seite (1788, 62 KB), das
Präzisionsgewehr lang und blau mit offenem Schaft, Zielrohr und grünen Linsen (712, 30 KB). Der Funkenwerfer bleibt ein
Teil der Figur. [`geschoss.jfs`](../apps/game1/content/geschoss.jfs) ist das Geschoss des Werfers: ein roter Kopf von 0,2 m
mit Ring und vier Flossen (792, 27 KB). Jeder Name eines Teils ist frei; `waffe` gehört dazu, `@muendung` ist die Mündung.

## Bewegung

`movement::Mover` setzt den `CharacterController` aus `lib/physics` (G7c Teil 2) hinter `game::net::Movement`
(NETCODE.md: „der Controller aus G7c kommt mit G7h“). Der Zustand `MoveState` sind 9 ganze Zahlen: Füße und
Geschwindigkeit auf dem Raster von 1/1024 m und 1/1024 m/s, Flags (geduckt, am Boden, tot, geschossen, gesprungen,
gelandet; der Zähler der Schüsse; die Knöpfe des Ticks für die Kante von R) und zwei für die Waffen. Nach jedem Tick wird
gerundet; der Controller liest nur Lage, Geschwindigkeit und Ducken, und eine Rundung
unter einem Millimeter steckt die Kapsel nie in etwas (ihre Haut ist 5 mm). **Die Waffen gehören zum vorhergesagten
Zustand**: Welche in der Hand ist, die Patronen und das Abklingen jeder, Nachladen und Wechsel rechnet der Client Bit für
Bit wie der Server, sein Mündungsfeuer kommt also
sofort und stimmt mit dem Schuss des Servers überein; ob er trifft, entscheidet der Server. Eine tote Figur steht in
`Mover::step` still (Flag im Zustand), also sagt der Client auch den Tod ohne Abweichungen voraus, bis der Server sie
zurückbringt.

Wie die Waffen gepackt sind ([`guns.rs`](../apps/game1/crates/game1_core/guns.rs), `Guns`), so, dass sich im Schnappschuss
wenige niedrige Bits ändern:

| Feld | Bits |
| --- | --- |
| `flags` | 0–5 wie bisher; 6: „beschäftigt“ ist ein Wechsel (sonst ein Nachladen); 8–15 der Zähler der Schüsse; 16–31 die Knöpfe |
| `gun` | je 7 Bits das Abklingen der Waffen 0 bis 3 in Ticks, 28–29 die Waffe in der Hand |
| `mags` | 0–7 beschäftigt (Ticks, die Nachladen oder Wechsel noch dauern), dann je 5 Bits die Patronen der Waffen 0 bis 3 |

Was eine Waffe höchstens haben darf (31 Patronen, 127 Ticks je Schuss, 255 Ticks Nachladen), prüft der Compiler an der
Tabelle in `rules.rs`.

Startwerte (die Vorgaben von `CharacterParams`, „für einen schnellen Cartoon-Arena-Shooter gestimmt“; der Nutzer
stimmt sie von Hand):

| Wert | Start | |
| --- | --- | --- |
| Kapsel | Radius 0,4 m, 1,8 m hoch, geduckt 1,2 m | Auge 0,15 m unter dem Scheitel |
| laufen (Vorgabe), gehen (Umschalt), geduckt | 9, 5, 3 m/s | |
| Beschleunigung, Reibung, Stopp | 12 /s, 6 /s, 2,5 m/s | |
| Luftsteuerung | 0,3 | Strafe-Jumping wie in Quake 3 |
| Schwerkraft, Sprunghöhe | 20 m/s², 1,2 m | Absprung 6,93 m/s, 0,69 s in der Luft |
| Stufen, Rampen | 0,4 m, 45° | |
| Sprung gehalten | springt bei jeder Landung | Bunny-Hopping |

### Figuren blockieren einander

Teil 2, Welle 3 (2026-12-04). Lebende Figuren laufen nicht mehr durcheinander, auf dem Server, im Üben und in der Vorhersage
des Clients. `lib/` blieb unverändert: `lib/physics` kennt Figuren als Körper einer Welt (`Filter::excluding`,
`capsule_iso`), und der Netcode gibt `Movement::step` die Welt, die der Client ihm reicht.

- **Die Form ist die Kapsel der Bewegung** (0,4 m Radius, 1,8 m, geduckt 1,2 m). [`crowd.rs`](../apps/game1/crates/game1_core/crowd.rs)
  (`Crowd`) hält einen Klon der Welt der Karte (das Netz ist geteilt) und je Figur zwei Kapseln, stehend und geduckt; die
  ihres Zustands liegt in der Ebene der Figuren (`LAYER_FIG`), die andere in keiner. Der Controller behandelt eine Kapsel
  wie jeden Körper: Er hält 5 mm (seine Haut) davor an und gleitet an ihr entlang, auch in einer Ecke aus Wand und Figur
  (die Ebenen von Quake 3); auf eine Figur steigt keiner (1,2 m sind mehr als eine Stufe von 0,4 m), und unter einer Figur
  steht keiner auf. Niemand schiebt einen anderen: Wer steht, bleibt stehen.
- **Kein Stehen auf Köpfen.** Wer auf einem Kopf landet (die Kapsel einer Figur innerhalb der Bodenprobe des Controllers
  unter den Füßen, kein Boden der Karte so nah), rutscht herunter: Seine Eingabe bekommt die Richtung weg von der Achse
  der anderen, mit voller Geschwindigkeit; sein eigenes Lenken behält nur, was nicht zur Achse führt, springen kann er
  nicht (`Mover::on_head`). Gemessen: 5 bis 19 Ticks auf dem Kopf, nach 19 bis 27 Ticks am Boden, auch wer zur Achse
  drückt und den Sprung hält. Gründe: Gestapelt käme man höher, als die Karten gebaut sind (auf den Gassen zwei Figuren
  auf einem Dach und ein Sprung: 3,2 + 3,6 + 1,2 = 8 m, die Höhe der Fassaden); und die Vorhersage auf einer laufenden
  Figur wäre jeden Tick falsch. Ohne die Regel lief im Test eine Figur über zwei hinweg, die einen Gang versperrten.
- **Teamkameraden blockieren auch.** Schüsse gehen durch sie hindurch (sie nehmen keinen Schaden), Körper nicht: Zwei
  Figuren in einer stehen auch im Team nicht gut, und dieselbe Bewegung in beiden Spielarten sagt der Client ohne Wissen
  über Teams voraus. Der Preis: Ein Teamkamerad in einer Tür hält auf ([Frage](#fragen-an-den-nutzer)).
- **Tote blockieren nicht** (ihre Kapseln liegen in keiner Ebene).
- **Die Reihenfolge**: Der Raum stellt zu den Bewegungen jede Figur in die Welt, wie sie steht; dann bewegt sich jede nach
  Id, ohne ihre eigene Kapsel (`Mover::step_among`), und steht danach dort, wo ihr Schritt endete. Die vor ihr sind also
  am Ende ihres Ticks, die nach ihr an seinem Anfang. Eine feste Regel, auf jedem Ziel dieselbe. Gegen den Anfang des
  Ticks für alle (die andere Möglichkeit) schließt jede von zweien, die aufeinander zulaufen, die Lücke bis zum Anfang der
  anderen: Danach stecken sie ineinander, und der Controller drückt sie im nächsten Tick auseinander. Einmal gebaut und
  gemessen: zwei, die aufeinander zulaufen, 8 cm ineinander (danach 3 cm auseinander), 16 Bots je Karte bis 12 cm. Nach
  Id endet kein Tick mit zweien ineinander; der Vorrang der kleineren Id gilt nur in dem einen Tick, in dem sich zwei
  treffen (einige Zentimeter).
- **Die Rundung**: Wer an einer Kapsel vorbeigleitet, bleibt längs seiner Bewegung 5 mm davor, quer dazu manchmal weniger
  als einen Millimeter; die Rundung auf das Raster (bis 0,85 mm) ließe ihn dann darin stecken, und die andere drückte
  sich im nächsten Tick heraus, auch eine stehende, deren Client das nicht vorhersagt. Darum geht eine Figur, die nach
  der Rundung in einer anderen steckt, um die Tiefe und 1 mm heraus (nicht in die Karte). Wer niemanden berührt, bleibt,
  wie er ist; zwei, die einander berühren und stehen, wandern nicht.
- **Startplätze**: Steht auf dem gewählten Startplatz eine lebende Figur (näher als 0,1 m an der stehenden Kapsel), kommt
  die neue daneben (`crowd::free_spot`): auf Ringen von 1, 2 und 3 m in acht Richtungen (seitlich, dann hinten, dann
  vorn, nach dem Blick des Platzes) der erste Platz, der 0,1 m Abstand hält, den eine stehende Kapsel vom Startplatz aus
  erreicht, ohne die Karte zu berühren, und unter dem höchstens eine Stufe tiefer Boden ist. Bei 16 Figuren und 14
  Startplätzen (jeder gegen jeden) oder acht in einem Team mit sieben kommen zwei daneben (vorher standen sie ineinander).
- **Die Vorhersage**: Der Client rechnet seine Figur unter den anderen, wie sein neuester Schnappschuss sie hat
  (`Follow::world`: die Karte und deren Kapseln, seine eigene nicht; ihr Stand nach jenem Tick ist der, mit dem der
  nächste Tick des Servers beginnt). Eine Figur, die steht, ist genau dort, wo der Server sie hat: Laufen und Gleiten an
  ihr kostet keine Korrektur. Eine, die läuft, ist bis zum Tick der Vorhersage weitergelaufen (Umlauf und Marge, bei
  9 m/s bis rund einen Meter): Wer sie berührt oder dicht an ihr vorbeiläuft, wird korrigiert, geglättet in 60 ms.
  Gemessen ([Tests](#tests)): an einer stehenden 0 Korrekturen, zwei, die aufeinander zulaufen, rund 300 je Minute und
  Client, solange sie es tun. Zum Beginn einer Runde setzt der Server alle neu: Bis ein Schnappschuss der neuen Runde
  kommt, rechnet der Client ohne die anderen (ihre alten Plätze wären Figuren, die dort nicht mehr stehen).
- **Treffer und Lag-Ausgleich bleiben**: Schüsse, Kugeln und Geschosse fragen die Welt der Karte und die Kapseln des
  Lag-Ausgleichs, nie die Welt der Figuren.
- `MatchConfig::block` und `Follow::block` aus: wie vor Welle 3 (die Bezugsmessung der Tests).
- **Kosten**: ein Tick eines Raums mit 16 Bots (Entwicklungs-Build, mit dem, was der Test je Tick dazu misst) 152 bis
  192 µs gegen 130 bis 163 µs ohne Blockieren, rund ein Fünftel mehr.

## Waffen und Raum

Startwerte ([`rules.rs`](../apps/game1/crates/game1_core/rules.rs), `GUNS`; der Nutzer stimmt sie von Hand). Jede Figur hat
alle vier von Anfang an, der Vorrat hat kein Ende, Gegenstände gibt es nicht:

| | 1 Funkenwerfer | 2 Streuer | 3 Werfer | 4 Präzisionsgewehr |
| --- | --- | --- | --- | --- |
| Art | Hitscan, 150 m | 8 Kugeln auf einmal, Hitscan, im Kegel von 5° um die Blickrichtung | ein Geschoss, 25 m/s, gerade, 0,1 m Radius | Hitscan, 150 m, Zoom 3-fach |
| Schaden Körper / Kopf (obere Halbkugel der Kapsel) | 18 / 36 | 9 je Kugel, kein Kopftreffer | 70 (direkt) | 70 / 140 |
| ein Schuss alle | 7 Ticks (0,12 s) | 54 Ticks (0,9 s) | 48 Ticks (0,8 s) | 75 Ticks (1,25 s) |
| Magazin, Nachladen (automatisch bei 0, R jederzeit) | 20, 1,4 s | 6, 1,8 s | 4, 2 s | 5, 1,8 s |

| Wert | Start |
| --- | --- |
| Leben | 100 (gezählt in Zehnteln: 1000) |
| Treffer eines Bots auf einen Spieler | nach der [Schwierigkeit](#schwierigkeit): Leicht und Mittel ein Zehntel, Schwer zwei (`BOT_ON_PLAYER_TENTHS = [1, 1, 2]`; 10 wäre der ganze Schaden); Bots untereinander und Spieler machen den ganzen |
| Wechsel der Waffe | 0,4 s (24 Ticks), bis die neue schießen kann |
| Explosion | bis 60 direkt daneben, linear auf 0 bei 3 m von der Kapsel, nur mit Sichtlinie; auf den Schützen selbst die Hälfte |
| Rückkehr nach dem Tod | 2 s, am Startplatz mit dem größten Abstand zu den Lebenden, mit der Waffe in der Hand, die sie hatte |
| Schutz nach der Rückkehr | 1,5 s oder bis zum ersten Schuss |
| Lag-Ausgleich | höchstens 300 ms (18 Ticks), wie entschieden; nur für Hitscan |
| Figuren je Raum | 16 (Spieler und Bots) |

**Schaden ist immer eine ganze Zahl von Punkten, das Leben zählt in Zehnteln.** So ist ein Zehntel jedes Treffers genau, auch
von einer Explosion: 18 Punkte eines Bots nehmen einem Spieler 1,8, ein Splitter von 7 Punkten 0,7. `rules::damage` ist die
eine Stelle dafür. Die HUD zeigt ganze Punkte, aufgerundet (wer steht, hat nie 0). Der rote Rand ist bei einem Zehntel
entsprechend blasser.

**Wechseln und Nachladen** (`Guns::step`): Die Eingabe sagt, welche Waffe gewünscht ist (3 Bits der Knöpfe, ein Zustand und
kein Druck: eine verlorene Eingabe verliert keinen Wechsel). Die neue ist sofort in der Hand, ein Nachladen wird
aufgegeben, 24 Ticks lang geht nichts. Das Abklingen **jeder** Waffe läuft weiter, auch in der Tasche: Wegstecken und
Wiederholen bringt nichts, und wer mit dem Präzisionsgewehr danebenschoss, kann nach dem Wechsel gleich mit dem Streuer schießen.

**Der Streuer**: Kugel `k` des Schusses `n` (der Zähler im Zustand) liegt auf einer Sonnenblumen-Spirale im Kegel, die sich mit
jedem Schuss um den goldenen Schnitt weiterdreht (`guns::pellet`). Das Muster folgt allein aus dem Zähler, ist also beim Client
und beim Server dasselbe, und die Leuchtspuren zeigen, wo die Kugeln wirklich lagen. „5°“ ist der halbe Öffnungswinkel (auf 8 m
ein Kreis von 0,7 m Radius). Was mehrere Kugeln einer Figur tun, zählt als ein Treffer.

### Geschosse

Ein Geschoss (`shell::Shell`) ist die dritte Art von replizierter Entität (Id ab 1024, 8 Felder): Start und Geschwindigkeit auf
dem Raster von 1/1024 m, der Tick des Schusses, der Schütze und ob es explodiert ist. **Solange es fliegt, ändert sich kein Feld**:
Es kostet einen Schnappschuss lang rund 20 Bytes und danach nichts, bis es explodiert; wo es ist, rechnet jeder aus dem Alter
(in ganzen Zahlen, also ohne Fehler, der sich aufsummiert). Nach der Explosion steht es noch 18 Ticks mit ihrem Ort im
Schnappschuss und geht dann: Die Explosion gehört wie das Mündungsfeuer der anderen zum Bild, das 100 ms zurückliegt, und
kommt ohne Ereignis an.

- **Nichts wird übersprungen** (`shell::first_hit`): Jeden Tick fährt eine Kugel von 0,1 m den Weg des Ticks ab, gegen die Karte
  und gegen jede Kapsel auf deren eigenem Weg durch den Tick; der erste Kontakt zählt. Es startet am Auge (es fliegt, wohin
  das Fadenkreuz zeigt, und liegt dort in der eigenen Kapsel, nie in einer Wand); den eigenen Schützen trifft es nie direkt.
- **Die Explosion** (`shell::burst_points`): die getroffene Figur nimmt die 70 des direkten Treffers, jede andere nach dem
  Abstand ihrer Kapsel, wenn die Karte nicht zwischen der Explosion und ihrem Kopf, ihrer Mitte und ihren Beinen steht (eine
  der drei Linien genügt). Kein Rückstoß in dieser Welle. Wer geht, nimmt seine Geschosse mit.
- **Kein Lag-Ausgleich für Geschosse.** Ein Geschoss fliegt in der Gegenwart des Servers und trifft, wer dort steht. Beim
  Hitscan ist der Ausgleich richtig, weil der Schuss in dem Augenblick entschieden ist, den der Schütze sah. Ein Geschoss ist eine
  halbe Sekunde und länger unterwegs, jeder sieht es kommen und kann ausweichen; die anderen dafür zurückzustellen hieße,
  jemanden zu treffen, der schon weg ist. Das Geschoss stattdessen um den Umlauf vorzuspulen hieße, dass es für die
  anderen mitten im Flug erscheint. Der Preis: Auf ein Ziel, das quer läuft, hält man um die Flugzeit **und** um das eigene Bild
  (rund Umlauf + 140 ms) vor.
- **Das eigene Geschoss** zeigt der Client sofort ([`shells.rs`](../apps/game1/src/shells.rs)): Er kennt Auge, Blick und Tick und
  damit dasselbe Geschoss wie der Server (geprüft, Feld für Feld). Es startet in seiner vorhergesagten Zeit und fällt in den
  ersten 30 Ticks auf die Zeit der anderen zurück, fliegt dabei also etwas langsamer, damit die Explosion (das Wort des
  Servers) es dort findet; an einer Wand wartet es so lange.

### Ein Tick

Ein Tick des Raums (`sim::Match`, ein `RoomSim`): Wer an der Reihe ist, kommt zurück; jeder Bot denkt (aus dem Stand
am Anfang des Ticks); jede Figur bewegt sich mit ihrer Eingabe (nach Id, unter den anderen, wo sie gerade sind:
[Figuren blockieren einander](#figuren-blockieren-einander)); die Trefferzonen nach dem Tick werden
gemerkt, stehende und geduckte Kapseln getrennt (`HitHistory` kennt nur eine Form); dann jeder Schuss des Ticks (Flag
im Zustand) nach Id: die anderen auf die Sichtzeit des Schützen zurückgestellt, ein Strahl (der Streuer: acht) gegen Karte
und Kapseln, der nächste Treffer zählt; der Werfer schickt ein Geschoss los. Dann fliegt jedes Geschoss, das schon unterwegs
war, sein Stück des Ticks. Wer unter `KILL_Y` fällt, ist auch raus.

**Was der Client davon sieht**, steht in den Feldern der Figur (15 der 16, die eine Entität haben darf): die 9 der Bewegung,
Gier, Nicken, Leben, Abschüsse, Tode und ein Feld, ob sie geschützt ist und in welche Richtung der Startplatz blickt (der Client
dreht seine Kamera einmal je Leben dorthin). **Was geschieht**, kommt seit G7e Teil 2 als zuverlässiges Ereignis des Netcodes (je
einmal, in Reihenfolge, über UDP und WebSocket; `rules::GameEvent`): jeder Abschuss an alle (Täter, Opfer, Waffe, Kopf: die
Abschussliste, „X hat dich erwischt“), jeder Treffer an seinen Schützen (Opfer, Kopf, Abschuss: die Treffermarke), Spieler,
die kommen und gehen (mit Namen). Täter = Opfer heißt: von der eigenen Explosion erwischt oder, ohne Waffe, abgestürzt. Vorher
standen Treffer, Kopftreffer und der Täter als Zähler im Feld der Figur (zwei
Ereignisse zwischen zwei Schnappschüssen fielen zusammen). **Namen** sind Entitäten einer zweiten Art (16 Felder, 60
Bytes UTF-8, Id 512 + Figur): Sie ändern sich nie und kosten nach dem ersten Schnappschuss nichts. Die Bots haben
ausgedachte Namen („Bot Kiesel“, „Bot Pfeffer“, …). Das Protokoll von netchan ist Version 5 (`rules::PROTOCOL`; 4 seit den
Runden, 5 seit der Schwierigkeit der Bots).

**Bots** (`bot::Brain`, auf dem Server; die Zahlen dieses Absatzes und des nächsten sind die von Mittel, der Vorgabe:
[Bots](#bots)): gehen ihre [Wege](#wege) zu einem Ziel, auch gezielt Treppen und Rampen hinauf, bemerken eine Figur in
Sicht (Strahl durch die Karte) und im Blickfeld (±69°) bis 60 m, reagieren nach 14 bis
24 Ticks (233–400 ms), drehen mit höchstens 7 rad/s auf sie zu, mit einem Zielfehler von anfangs bis zu ±5,7° (Nicken
die Hälfte), der je Tick auf 94 % schrumpft, dazu ±0,23° Zittern; sie schießen, wenn sie innerhalb von 1,4° zielen,
weichen seitlich aus, halten Abstand, springen manchmal, laden in ruhigen Momenten nach, und wer festhängt
(0,75 s kaum bewegt), springt und sucht seinen Weg neu. Ihr Zufall kommt aus ihrem Seed: Ein Spiel mit Bots ist
auf jedem Ziel dasselbe. Der Server füllt jeden Raum mit `--bots N`, ein Spieler nimmt den Platz eines Bots, der Bot
kommt zurück, wenn der Spieler geht.

Mit den vier Waffen: Für jeden neuen Gegner mag ein Bot eine Waffe (von 20 Gegnern 7-mal den Funkenwerfer, 5-mal den Streuer,
4-mal den Werfer, 4-mal das Präzisionsgewehr) und nimmt sie, solange der Abstand passt und sie Patronen hat, sonst die beste für
den Abstand (unter 7 m der Streuer, über 24 m das Präzisionsgewehr). Ein leeres Magazin heißt: eine andere Waffe. Mit dem
Streuer geht er auf 2,5 bis 5 m heran, mit dem Präzisionsgewehr hält er 18 bis 40 m (sonst 8 bis 18 m) und zielt doppelt so
genau, bevor er schießt. Mit dem Werfer zielt er auf die Beine dorthin, wo der Gegner sein wird, nicht unter 5,5 m Abstand und
nicht, wenn die Karte in seiner Blickrichtung näher als 4,5 m ist. Sieht er eine Sekunde niemanden, füllt er die Magazine, die
unter der Hälfte sind, und nimmt wieder den Funkenwerfer.

## Spielarten und Runden

Welle 2b (2026-12-03). Alle Zahlen in [`rules.rs`](../apps/game1/crates/game1_core/rules.rs) (Startwerte, der Nutzer
stimmt sie von Hand), der Zustand des Raums in [`round.rs`](../apps/game1/crates/game1_core/round.rs), der Raum selbst
in [`sim.rs`](../apps/game1/crates/game1_core/sim.rs).

| Wert | Start | |
| --- | --- | --- |
| Spielarten | „Jeder gegen jeden“, „Team (Rot gegen Blau)“ | `MODE_FFA`, `MODE_TEAM` |
| Abschüsse, die eine Runde beenden | 20 einer Figur (jeder gegen jeden), 40 eines Teams | `KILL_LIMIT` |
| eine Runde höchstens | 6 min, dann gewinnt, wer vorn liegt; gleich viele: unentschieden | `ROUND_TICKS` |
| Ende einer Runde | 8 s: der Sieger, die Punktetafel offen, kein Schaden, niemand bewegt sich oder schießt | `END_TICKS` |
| Vorlauf einer Entscheidung | 0,5 s vom entscheidenden Abschuss (oder der Wahl des Erstellers) bis zum Stillstand (oder Runde 1) | `ROUND_LEAD` |
| Warten auf die Wahl des Erstellers | 2 s, danach Runde 1 mit den Vorgaben des Servers | `SETUP_TICKS` |

**Eine Runde** endet, wenn eine Figur (jeder gegen jeden) oder ein Team die Grenze erreicht oder die Zeit abläuft. Ab
dann zählt kein Treffer mehr; 0,5 s nach dem entscheidenden Abschuss (bei abgelaufener Zeit sofort) steht jede Figur
still: Ihre Eingabe ist die neutrale (keine Knöpfe, keine Achsen; die Ansicht dreht sich weiter), sie läuft aus und
schießt nicht; ein Geschoss, das schon fliegt, fliegt weiter und explodiert ohne Schaden. Wer tot ist, bleibt es bis zur
nächsten Runde. Nach 8 s beginnt die nächste: Punkte und Tode auf 0, jede
Figur an einem Startplatz mit vollem Leben und vollen Magazinen (die Waffe in der Hand bleibt), die Geschosse weg.

**Teams.** Wer beitritt, kommt ins kleinere Team (Spieler und Bots gezählt; gleich groß: das mit weniger Spielern, dann
Rot). In einem vollen Raum macht ein Bot Platz, und zwar einer des Teams mit weniger Spielern; er kommt zurück, wenn der
Spieler geht. Liegt ein Team danach zwei Figuren vorn und hat es einen Bot, wechselt der Bot (an einen Startplatz seines
neuen Teams); so füllen die Bots beide Teams gleich. Ein Abschuss zählt für das Team des Schützen, das eigene Ende
(eigene Explosion, Absturz) für niemanden. Bots sehen einen Teamkameraden nie als Ziel (`Brain::enemy`).

**Kein Schaden unter Teamkameraden** (entschieden in dieser Welle, eine [Frage an den Nutzer](#fragen-an-den-nutzer)):
Für die Schüsse, die Kugeln des Streuers und die Geschosse eines Schützen sind seine Teamkameraden nicht da: Sie gehen
hindurch und treffen den Gegner dahinter. Eine Explosion schont die Teamkameraden; die eigene trifft den Schützen weiter
zur Hälfte. Keine Treffermarke für einen Teamkameraden. Warum durchlässig und nicht „hält auf, ohne Schaden“: Ein
Teamkamerad vor dem Gegner fängt keinen Schuss ab, und ein Geschoss explodiert nicht an einem Teamkameraden direkt vor
dem Schützen, dessen eigene Hälfte ihn sonst träfe.

**Startplätze.** Im Team einer seines Teams (`@spawn 90 rot`, `@spawn 90 blau`; `map::Spawn::side`), der mit dem größten
Abstand zu den lebenden Gegnern, wo es geht nicht dort, wo ein Teamkamerad steht (2 m); hat die Karte keinen für das
Team, alle. Jeder gegen jeden wie bisher: alle, der weiteste von jeder lebenden Figur. Zum Beginn einer Runde werden die
Figuren nach ihrer Id gesetzt; die noch nicht gesetzten zählen dabei nicht. Steht auf dem Platz schon eine lebende Figur,
kommt die neue daneben (seit Welle 3, [Figuren blockieren einander](#figuren-blockieren-einander)). Jede der drei Karten hat je sieben Startplätze
für Rot und Blau ([Karte](#karte)); die Gruppe `map` lässt auf jeder acht Bots im Team spielen, und jede Rückkehr liegt
auf einem Platz des eigenen Teams.

**Aussehen.** Die Jacken in den Farben der Teams, rot-orange und blau (linear 0,85 / 0,12 / 0,02 und 0,02 / 0,12 /
0,78; `look::TEAM_JACKETS`), verschieden im Farbton und in der Helligkeit (relative Leuchtdichte 0,27 gegen 0,15), also auch bei einer
Rot-Grün-Schwäche zu unterscheiden; die Ärmel vor der Kamera in der eigenen. Über jeder Figur in Sicht (Sichtlinie zum
Kopf, bis 60 m) ihr Name in der Farbe ihres Teams; jeder gegen jeden ohne Namen wie bisher. Oben in der Mitte die Zeit
der Runde und die Grenze, im Team beide Punktestände („Rot 12 · 4:59 · 9 Blau“), jeder gegen jeden die eigenen
Abschüsse und der Bestwert. Am Ende einer Runde „Rot gewinnt die Runde!“, „Du gewinnst die Runde!“ oder
„Unentschieden“, „Nächste Runde in 7 s“ und die Punktetafel, im Team nach Teams mit ihren Punkten.

### Der Raum als Entität

Der Zustand des Raums ist eine vierte Art replizierter Entität (`round::Room`, Id 1000, 14 Felder): Spielart, Karte,
Phase (Einrichten, Runde, Ende), Nummer und Beginn der Runde, Ende der Phase, Stillstand von / bis, die Punkte von Rot
und Blau, der Sieger der letzten Runde (eine Figur oder ein Team, 0 unentschieden), Karte, Spielart und Schwierigkeit der
nächsten Runde (ein Feld), die Grenze, seit Welle 3 die [Schwierigkeit](#schwierigkeit) der Bots. Ein Nachzügler kennt mit seinem ersten Schnappschuss alles; ein verlorenes Paket verliert nichts, das
nächste Delta trägt es. Sie kostet im vollen Stand 16 Bytes, danach nur, wenn sich etwas ändert (im Team die Punkte bei
jedem Abschuss). Das Team einer Figur steht in den Bits 24–25 von `F_INFO` (jeder gegen jeden: 0, dort ändert sich
nichts). **Kein zuverlässiges Ereignis „Runde vorbei“**: Phase und Sieger stehen im Zustand, ein Ereignis käme mit
demselben Schnappschuss und wäre eine zweite Quelle für dasselbe; die HUD liest den Zustand.

### Stillstand ohne Korrektur

Was der Server allein entscheidet (das Ende einer Runde, die Wahl des Erstellers), erreicht einen Client einen Umlauf
später, als er seine Figur schon weitergerechnet hat: Ein Flag „steht still“ im Zustand der Bewegung kostete jeden
Client eine Korrektur. Der Raum entscheidet darum 0,5 s im Voraus und sagt es als **Zeitplan**: Von `still_from` bis
`start_at` ist jede Eingabe die neutrale (`round::neutral`). Der Server wendet ihn auf jede Figur an, der Client auf
seine eigene Eingabe, sobald er ihn aus einem Schnappschuss kennt (`round::Follow::input`); die Zeitgrenze kennt jeder
vom Beginn der Runde an. Solange der Vorsprung eines Clients (Umlauf und Marge) kürzer ist als 0,5 s, also bis rund
400 ms Umlauf, rechnet er dasselbe wie der Server. Was er nicht wissen kann, bleibt eine Korrektur wie die Rückkehr nach
einem Tod: wohin der Server ihn zum Beginn der nächsten Runde setzt (über 1 m, also nicht geglättet). Gemessen (Gruppe
`round`): drei Beginne einer Runde, je Client genau drei Korrekturen, keine im Ende einer Runde.

**Der Wechsel der Karte**: Der Client rechnet jeden Tick auf der Karte, die `Room::map_at(tick)` nennt; er nimmt die neue
also mit dem ersten Tick der neuen Runde, bevor deren Schnappschuss kommt, und dessen Abgleich rechnet schon auf ihr.
`NetClient` nimmt die Karte bei jedem Aufruf, `lib/` blieb unverändert. Das Bild zeigt die Karte des neuesten
Schnappschusses (sie wechselt mit dem, der die eigene Figur neu setzt) und die anderen erst, wenn ihre Zeit der
Interpolation den Beginn der Runde erreicht hat; eine neu gesetzte Figur springt, statt über die Karte zu gleiten. Ein
Nachzügler in einen Raum auf einer anderen Karte als der ersten rechnet bis zu seinem ersten Schnappschuss auf der
ersten (mit der neutralen Eingabe, er kennt den Raum noch nicht), und dieser Schnappschuss setzt seine Vorhersage dort
neu auf. **Gemessen kostet ihn das keine Korrektur** (Teil 2, Welle 4, Gruppe `round`): Seine Uhr beginnt Umlauf und Marge
vor dem Server, und jeder Schnappschuss, der älter ist als sein erster vorhergesagter Tick, setzt die Vorhersage noch
einmal neu auf; mindestens einer davon kommt, wenn er den Raum schon kennt, und rechnet auf dessen Karte. 48 Nachzügler
auf jeder Karte und auf einer 1 m höheren Werft, über ein LAN (1 ms je Richtung), eine klare Leitung und typisches
Wetter: 0 Korrekturen in den 30 Ticks nach dem ersten Schnappschuss, 2 bis 4 Neuaufsätze je Nachzügler. Der Bruch (der
Raum erst ab dem vierten Schnappschuss) zeigt, was sonst wäre: bis 11 Korrekturen von 12 mm auf dem Steinbruch und der
höheren Werft (auf den Gassen keine, ihr Boden liegt an den Startplätzen dort, wo der der Werft liegt). Eine Änderung
(Karte und Spielart in der Antwort auf den Beitritt) braucht es darum nicht.

### Die Wahl beim Erstellen

`lib/game` macht einen Raum aus einem HELLO ohne Code über eine `RoomFactory`, die nur den Code bekommt. Der Client des
Erstellers schickt seine Wahl deshalb als zuverlässiges Ereignis (`EV_SETUP`: Karte, Spielart und Schwierigkeit der Bots,
drei Bytes; seit Protokoll 5, zwei Bytes werden abgelehnt), sobald er
im Raum ist. Ein Raum des Servers beginnt in der Phase **Einrichten** (`MatchConfig::setup`, 2 s, alle stehen still):
Angenommen wird nur die erste Wahl seines Erstellers (des ersten Spielers), nur in dieser Phase, nur mit einer Karte des
Servers und einer Spielart und Schwierigkeit des Spiels; Runde 1 beginnt 0,5 s danach mit ihr (jeder Bot nimmt dann die
Werte der Schwierigkeit). Alles andere wird abgelehnt und gezählt
(`MatchStats::refused`), der Raum behält seine. Ohne Wahl beginnt Runde 1 nach 2 s mit den Vorgaben des Servers. Die
Wahl kommt einen Umlauf nach dem Erstellen; der Ersteller sieht dafür rund 0,5 s „Raum wird eingerichtet …“. Beim
Üben gibt es diese Phase nicht: Der Raum im selben Prozess beginnt mit der gewählten Karte und Spielart.

## Bots

Welle 3 (2026-12-04). Der Verstand ist [`bot.rs`](../apps/game1/crates/game1_core/bot.rs), die Wege
[`nav.rs`](../apps/game1/crates/game1_core/nav.rs), ihr Backen [`bake.rs`](../apps/game1/src/bake.rs); was ein Bot im Kampf
tut, steht oben ([Ein Tick](#ein-tick)). Alle Zahlen sind Startwerte; `lib/` blieb unverändert.

### Wege

Jede Karte hat Wegpunkte (`@weg`, wo die Füße stehen); die auf hohem Boden tragen den Namen ihres Ortes (`@weg Steg`;
jeder Wegpunkt 1 m oder mehr über dem tiefsten muss einen haben, prüft die Gruppe `map`). Das Backen verbindet zwei
Wegpunkte, wenn eine Figur geradeaus vom einen zum anderen kommt, und gibt der Verbindung eine Art:

| Art | Richtung | woran das Backen sie erkennt |
| --- | --- | --- |
| eben (`LINK_WALK`) | beide | die Enden weniger als 0,3 m verschieden hoch |
| Treppe (`LINK_STAIRS`) | beide | der Boden, alle 5 cm abgetastet, steigt mindestens dreimal um 8 cm oder mehr und fällt nie so |
| Rampe (`LINK_RAMP`) | beide | steigt ohne solche Stufen |
| hinunter (`LINK_DROP`) | nur hinab | über eine Kante zu einem Punkt 0,6 bis 4,5 m tiefer und bis 9 m weit, den keine andere Verbindung erreicht; oder eine Verbindung, deren Weg nur hinab gelingt |

**Geprüft mit der Bewegung selbst**: Jede Verbindung muss `movement::Mover` so laufen, wie ein Bot läuft (geradeaus auf
den anderen Punkt), vom Punkt und von jeder Stelle 0,9 m um ihn, an der eine Figur stehen kann, in höchstens 4 s, in
beiden Richtungen (hinunter: nur hinab). Bis Welle 2 genügten eine Kugel entlang der Linie und Bodenproben
alle 0,5 m; so lag im Steinbruch eine Verbindung über der Ecke eines Blocks, die keine Probe traf, an der eine Figur
aber hängen bleibt. **Sprünge** sind keine Verbindung: Der Sprung (1,2 m) bringt an keinen hohen Ort der drei Karten
zuverlässig; ein Bot springt, wenn er festhängt, und manchmal im Kampf.

Für Welle 3 bekamen die Wegpunkte ihre Namen, und vier lagen so, dass eine Figur dort nicht steht oder die Treppe nicht
geht: Die Enden des Stegs liegen jetzt auf dem Deck (x ±7,6, vorher auf der obersten Stufe, 0,2 m darüber), der Fuß der
Treppe am Dachhaus 0,8 m weiter vom Haus (die Linie streifte die oberste Stufe: die Treppe war keine Verbindung), auf
jedem Platzhaus ist ein Punkt am Kopf seiner Treppe neu, und im Steinbruch liegt ein Punkt neben statt auf der Flanke
einer Schuttrampe (er hatte keine Verbindung mehr).

| Karte | Wegpunkte | Verbindungen (eben, Treppe, Rampe, hinunter) | hohe Orte (Wegpunkte; hinauf über) |
| --- | ---: | --- | --- |
| Werft | 48 | 164 (151, 3, 4, 6) | Plattform (4; 4 Rampen), Steg (3; 3 Treppen) |
| Gassen | 76 | 196 (174, 12, 0, 10) | Dachhaus West und Ost (je 2; je 1 Treppe), Brücke West und Ost (je 1; über die Dächer), Platzhaus Süd und Nord (je 5; je 5 Treppen) |
| Steinbruch | 67 | 255 (197, 2, 22, 34) | Felsrücken West und Ost (je 2; je 8 Rampen), Terrasse Nord und Süd (je 7; je 1 Treppe, 3 Rampen) |

„Hinauf über“ zählt die Verbindungen, die von unten auf den Ort steigen (jede Richtung einzeln). Die Bilder
(`game1 --map-pictures`: `wege`, `spuren_allein`, `spuren_kampf`) zeigen den Graphen von oben: eben weiß, Treppe gelb,
Rampe orange, hinunter magenta, die Wegpunkte hoher Orte cyan, die Spuren der Bots blau am Boden und rot oben.

**Wie ein Bot geht** (`Brain::think`, aus dem Stand am Anfang des Ticks): Er hat ein Ziel und geht den kürzesten Weg
dorthin (Dijkstra über die Verbindungen, ihre Länge in Metern, hinunter die Länge am Boden; gefragt, sobald er einen
Wegpunkt erreicht: 1,2 m am Boden, 1 m in der Höhe). Ein neues Ziel ist in `Skill::high` von 100 Fällen ein hoher Ort
(ein Ort zufällig, dann einer seiner Wegpunkte), sonst irgendein Wegpunkt. Auf einem hohen Ort bleibt er `Skill::hold`
Ticks und bis zu ebenso lange stehen und schaut sich um (auf Wegpunkte, die er von dort sieht). Eine halbe Sekunde,
nachdem er einen Gegner aus den Augen verlor, sucht er seinen Weg vom nächsten Wegpunkt in Sicht neu (ein Kampf lässt ihn
irgendwo stehen) und geht dorthin, wo er ihn zuletzt sah (`Skill::chase`; nicht, wenn der Gegner fiel oder geschützt
ist). Ist er im Kampf verwundet (unter 40 Punkten, einmal je Leben) oder lädt er nach und steht der Gegner 5 m oder
weiter weg, geht er zum nächsten Wegpunkt (dem Weg nach, bis 16 m), von dem aus man den Gegner nicht sieht, zielt dabei
weiter und wartet dort (`Skill::cover`; höchstens 3 s, beim Nachladen bis es vorbei ist). Nachladen im Kampf ist selten:
Ein Bot nimmt bei leerem Magazin eine andere Waffe. Hängt er fest (0,75 s kaum bewegt, obwohl er gehen wollte), springt er und sucht den nächsten Wegpunkt
in Sicht neu, gleich ein zweites Mal: einen Nachbarn seines nächsten Punkts. Auf einer Karte ohne Wegpunkte geht er zur
Mitte. Den Werfer schießt ein Bot nicht, wenn die Karte in Blickrichtung näher als 4,5 m ist; seit Welle 3 prüft er das
auch von dort, wo sein Auge nach dem Schritt des Ticks ist (vom Steg streifte die Sicht sonst dessen Geländer: ein Bot
schoss den Werfer 2,9 m vor die Karte).

**Derselbe Verstand überall**: Die Bots rechnet der Server; die Clients ohne Fenster (`--client`, Gruppe `netsim`) spielen
ihre eigene Figur mit demselben Verstand aus dem, was sie sehen (Mittel), und sagen sie damit voraus. Alles ist + − × ÷,
Wurzeln, die Winkel aus `physics::math`, Strahlen von `lib/physics` und Vergleiche in der Reihenfolge der Wegpunkte, der
Zufall kommt aus dem Seed: Auf jedem Ziel gehen die Bots dieselben Wege (die Summen `match` und `net`, [Prüfsummen](#prüfsummen)).

### Schwierigkeit

Drei Stufen (`rules::DIFF_*`, `bot::Skill::of`), gewählt im Startmenü („Bots“), in `settings.ini` (`difficulty = easy |
medium | hard`), auf dem Server mit `--difficulty` für Räume ohne Wahl ihres Erstellers und von `game1 --client …
--difficulty`. **Mittel ist die Vorgabe und spielt wie die Bots bisher**: Reaktion, Zielen, Drehen, Kegel, Sicht,
Blickfeld, Waffen und das Zehntel sind dieselben, und auf einer Karte ohne Wegpunkte kämpft ein Bot auf Mittel Bit für Bit
wie vorher (die Gruppe `match` prüft das Duell unten gegen seine drei Prüfsummen vom Stand vor Welle 3). Neu ist für
Mittel nur, wie er geht: gezielt auf hohe Orte und einem verlorenen Gegner nach. Leicht und Schwer sind Startwerte (eine
[Frage an den Nutzer](#fragen-an-den-nutzer)).

| | Leicht | Mittel (die Bots bisher) | Schwer |
| --- | --- | --- | --- |
| reagiert nach | 24–40 Ticks (400–667 ms) | 14–24 (233–400 ms) | 9–15 (150–250 ms) |
| Zielfehler anfangs, schrumpft je Tick auf | ±9,2°, 96 % | ±5,7°, 94 % | ±4,0°, 91 % |
| Zittern | ±0,46° | ±0,23° | ±0,17° |
| dreht höchstens | 4,5 rad/s | 7 rad/s | 10 rad/s |
| schießt innerhalb von | 2,0° | 1,4° | 1,1° |
| sieht bis, Blickfeld | 45 m, ±57° | 60 m, ±69° | 70 m, ±80° |
| Waffen (von 20 Gegnern gemocht: Funkenwerfer, Streuer, Werfer, Präzisionsgewehr) | 12, 4, 2, 2 | 7, 5, 4, 4 | keine: stets die beste für den Abstand |
| neue Ziele auf hohen Orten (von 100) | 15 | 35 | 50 |
| hält einen hohen Ort | 1–2 s | 2–4 s | 3–6 s |
| geht einem verlorenen Gegner nach | nein | ja | ja |
| geht in Deckung (verwundet, zum Nachladen) | nein | nein | ja |
| Treffer auf einen Spieler (`BOT_ON_PLAYER_TENTHS`) | ein Zehntel | ein Zehntel | zwei Zehntel |

Bots untereinander machen auf jeder Stufe den ganzen Schaden. Weniger als ein Zehntel geht nicht, solange das Leben in
Zehnteln zählt: Leicht trifft seltener, nicht schwächer.

**Die Wahl im Raum**: Die Schwierigkeit gehört zur Wahl des Erstellers (`EV_SETUP`, drittes Byte) und zum Raum
(`Room::difficulty`, das 14. Feld der Entität, und in `Room::next`): Runde 1 beginnt mit ihr, jeder Bot nimmt ihre Werte
(`Brain::set_skill`), ein Bot, der später kommt, auch; der Schaden eines Bots auf einen Spieler folgt ihr. Die Clients
rechnen die Bots des Servers nicht; sie lesen die Schwierigkeit für das Pausenmenü und „Raum wird eingerichtet …“, ein
Nachzügler mit seinem ersten Schnappschuss. Darum Protokoll 5.

### Gemessen

2026-12-04, Windows, Gruppen `map` und `match` (dieselben Zahlen auf jedem Ziel; die Prüfungen dazu unter [Tests](#tests)).

**Ein Bot allein**, von einem Startplatz jedes Teams zu jedem hohen Ort geschickt (zum ersten Wegpunkt des Ortes):

| Karte | Ort: von Rot, von Blau (hinauf über) |
| --- | --- |
| Werft | Plattform 3,6 s, 3,8 s (Rampe); Steg 1,8 s, 2,0 s (Treppe) |
| Gassen | Dachhaus West 5,2 s, 7,2 s; Dachhaus Ost 7,2 s, 5,2 s; Brücke West 6,2 s, 6,1 s; Brücke Ost 6,1 s, 6,2 s; Platzhaus Süd 5,1 s, 5,0 s; Platzhaus Nord 5,0 s, 5,1 s (jeweils Treppe) |
| Steinbruch | Felsrücken West 4,6 s, 7,4 s; Felsrücken Ost 7,4 s, 4,6 s (Rampe); Terrasse Nord 4,3 s, 7,0 s; Terrasse Süd 7,0 s, 4,3 s (Treppe) |

**Acht Bots eine Minute**, jeder allein in einem Raum (ihre Wege ohne Kampf) und alle in einem Raum, der kämpft: wann der
erste auf einem Ort stand und wie oft einer hinaufkam; wie sie stiegen (zwischen zwei erreichten Wegpunkten); wie oft
einer festhing (0,75 s je Mal):

| Karte | jeder allein | im Kampf |
| --- | --- | --- |
| Werft | Plattform 14,1 s (24-mal), Steg 2,0 s (20); 20 Treppen, 24 Rampen hinauf, 0 ohne Verbindung; 25-mal hinunter; 6-mal fest, nie zweimal hintereinander | Plattform 34,8 s (2), Steg 2,0 s (10); 9 Treppen, 3 Rampen, 1 ohne Verbindung; 4-mal hinunter; 1-mal fest |
| Gassen | Dachhaus West 19,4 s (16), Ost 37,7 s (11), Brücke West 6,1 s (5), Ost 30,9 s (5), Platzhaus Süd 5,0 s (35), Nord 12,2 s (30); 46 Treppen, 0 ohne Verbindung; 36-mal hinunter; 3-mal fest | Dachhaus West 8,3 s (8), Ost 1,3 s (9), Brücke West 31,3 s (2), Ost nie, Platzhaus Süd 7,6 s (3), Nord 2,8 s (3); 18 Treppen; 7-mal hinunter; 2-mal fest |
| Steinbruch | Felsrücken West 7,4 s (12), Ost 22,5 s (11), Terrasse Nord 32,1 s (13), Süd 4,3 s (11); 19 Treppen, 28 Rampen, 0 ohne Verbindung; 35-mal hinunter; 7-mal fest | Felsrücken West 9,4 s (1), Ost 16,6 s (1), Terrasse Nord 22,2 s (2), Süd nie; 4 Rampen; 2-mal hinunter; nie fest |

Im Kampf kommen sie seltener hinauf: Acht Bots beenden einander in einer Minute 62- bis 72-mal, ein Leben dauert rund
7 s, und wer zurückkommt, beginnt ein neues Ziel. Nie hing ein Bot zweimal hintereinander fest; keiner stand in der Karte
oder ohne Boden unter sich.

**Die Schwierigkeit**, je eine Minute, das Mittel aus drei Seeds: ein Bot gegen einen Spieler, der 16 m vor ihm seitlich hin
und her läuft (alle 0,75 s die Richtung, er schießt nie), auf der Ebene ohne Wegpunkte; drei Bots und ein Spieler, der auf
der Werft im Freien steht (die Bots kämpfen auch gegeneinander):

| | Leicht | Mittel | Schwer |
| --- | ---: | ---: | ---: |
| Duell: Treffer je Minute (von den Schüssen) | 74 (78 %) | 99 (92 %) | 95 (93 %) |
| Duell: Schaden am Spieler je Minute, Abschüsse | 253 Punkte, 2,0 | 329, 2,7 | 575, 5,0 |
| Werft: Treffer am Spieler je Minute, Schaden, Abschüsse | 37, 115 Punkte, 0,33 | 80, 225, 1,67 | 90, 457, 4,33 |
| Werft: in Deckung (in drei Minuten, drei Bots) | – | – | 46-mal, 125 s |

Schwer trifft im Duell nicht öfter als Mittel, aber genauer (es schießt seltener: stets die beste Waffe für den Abstand) und
mit doppeltem Schaden; auf der Werft findet es den Spieler früher (es sieht weiter und dreht schneller), auch wenn es ein
Viertel seiner Zeit in Deckung verbringt.

## Client

- **Bild**: `render3d` in einer `ui.gpu_view` über das ganze Fenster (der Weg von `apps/gamedemo`), HUD und Menüs mit
  `ui` darüber. Look C, wie entschieden: `Toon { bands: 4, softness: 0.5, rim: 0.2, rim_width: 0.35 }` auf Figuren,
  Waffe und den Teilen mit `#rand`, Randlicht 0 auf Boden und Wänden, keine Umrisse, FXAA, Schatten der Sonne nach der
  Stufe des Geräts. Die Waffe in der Hand und die Hände der Figur vor der Kamera (render3ds Viewmodel, eigene Linse 57°), klein
  unten rechts auf jedem Fensterformat ([Die Waffe vor der Kamera](#die-waffe-vor-der-kamera)), mit Wippen beim Laufen,
  Rückstoß und Senken beim Nachladen; beim Wechsel sinkt die alte aus dem Bild und die neue kommt hoch. Die anderen tragen die
  Waffe, die sie halten. Partikel: Mündungsfeuer (vor der Kamera und an den Waffen der anderen, je Waffe anders groß),
  Leuchtspuren (acht beim Streuer, eine dicke beim Präzisionsgewehr), Funken und Staub, wo ein Schuss die Karte trifft, Rauch und
  Glut hinter jedem Geschoss (gleich dicht bei jeder Bildrate), die Explosion (Blitz, Feuer, Rauch, Splitter; näher als 4 m am
  Auge ohne Blitz und dünner, damit sie das Bild nicht weiß macht), eine Wolke in der Farbe der Figur, wenn sie raus ist. Die Partikel
  schneiden Boden und Wände hart (render3d hat keine weichen Partikel): Der Rauch einer Explosion am Boden zeigt dort eine Kante.
- **Zoom** (rechte Maustaste gehalten, nur mit dem Präzisionsgewehr, nicht beim Nachladen oder Wechseln): nur beim Client; das Bild
  wird in 0,1 s dreimal so groß, die Maus dreht um denselben Faktor langsamer, die Waffe vor der Kamera verschwindet. Der
  Server weiß nichts davon.
- **Wo Klang ansetzt**: `Play::fx` (`scene::Fx`) bekommt je Schuss ein `MuzzleOwn { weapon }` oder `Muzzle { at, dir, weapon }` und je
  Explosion ein `Burst { at }`, im selben Bild, das sie zeigt.
- **HUD**: Leben (Zahl und Balken), Munition („17 / 20“, „lädt …“) mit dem Namen der Waffe und den vier Waffen nach ihren Tasten
  darüber (die in der Hand hell, eine leere rot), Fadenkreuz, Treffermarke (weiß, gelb für Kopf,
  rot für einen Abschuss), roter Rand bei Schaden (blasser bei weniger als 10 Punkten), Abschussliste oben rechts (mit der Waffe; 6 s; auch „X ist dabei“, „X hat den Raum
  verlassen“), Raumcode und Umlauf oben links, „X hat dich erwischt“, Punktetafel mit Tab. Treffermarke und Abschussliste
  kommen aus den Ereignissen des Raums. Oben in der Mitte die Runde, im Team Namen über den Figuren, am Ende der Sieger
  ([Spielarten und Runden](#spielarten-und-runden)).
- **Die eigene Figur** zeigt das Bild zwischen den letzten zwei vorhergesagten Ticks und mit dem abklingenden Rest einer
  Korrektur (`NetClient::smoothing`, 60 ms, über 1 m springt es: die Rückkehr nach dem Tod); die Vorhersage selbst bleibt
  Bit für Bit die des Servers.
- **Raum verlassen** (Pausenmenü) schickt LEAVE: Der Server nimmt die Figur sofort heraus, die anderen lesen es in der
  Abschussliste.
- **Menüs**: Start (Name, Server, Code, Karte, Spielart; erstellen, beitreten, üben, Einstellungen, beenden), Pause (weiter,
  Einstellungen, Raum verlassen), [Einstellungen](#einstellungen). Jedes nimmt beim Öffnen den Fokus der Tastatur, misst in
  DIP (Skalierung des Bildschirms) und rollt in einem zu kleinen Fenster. Mit einem Gamepad ([`pads.rs`](../apps/game1/src/pads.rs),
  seit Welle 4): Jedes Menü nennt die Knöpfe, Listen, Regler und Haken, über die das Pad geht, in der Reihenfolge, in der es
  sie zeichnet; der Fokus wandert mit `ui.focus` (sein Ring zeigt, wo man ist, eine rollende Seite folgt ihm), A, links und
  rechts wirken auf das, was den Fokus hat. `lib/ui` blieb unverändert. Ist ein Gamepad verbunden, sagen Start- und
  Pausenmenü in einer Zeile, wie es geht. Das Fenster ist immer dunkel (`AF_DARK`): Mit dem hellen Thema des Systems standen
  die Texte schwarz auf den dunklen Platten.
- **Gamepad und Lock**: Solange ein Menü offen ist, sieht die Eingabe (`game::Input::pad_frame`) die Pads ohne ihre
  Drücke (`pads::masked`): Kein Druck im Menü beginnt das Spielen mit dem Pad. Der Druck, der ins Spiel führt (A auf einem
  Weg in einen Raum oder auf „Weiterspielen“, B oder Menü in der Pause), wird vor der Eingabe behandelt und erreicht sie,
  wie er ist: `lib/game` beginnt damit das Spielen mit dem Pad und verschluckt ihn. Menü (oder Esc) pausiert, indem das Spiel
  der Eingabe ein Bild ohne Pads gibt (`lib/game`: das Pad ist weg, das ist die Pause; alles Gehaltene wird losgelassen);
  spielt die Maus unter dem Lock, beendet Menü den Lock. Während das Menü „Taste wählen“ offen ist, sieht die Eingabe kein Pad
  (sie würde seinen Knopf auf eine Zeile der Tasten legen); B bricht dort ab. Eine Richtung, die beim Spielen gehalten war
  (laufen, eine Waffe), wählt im Menü erst, nachdem sie losgelassen wurde.
- **Üben**: ein Server mit sieben Bots im selben Prozess über die simulierte Leitung (1 ms je Richtung), auf der
  gewählten Karte in der gewählten Spielart – derselbe Weg wie online (Vorhersage, Schnappschüsse), überall, auch im
  Browser.
- **Browser**: der Client baut für den Browser und spricht dort über den WebSocket `/game1` des Servers, von dem die
  Seite kam (`game1-server --web build/web/game1` liefert sie aus), auf dem Desktop über UDP (E8). Über einen WebSocket
  läuft seine Uhr einen Tick weiter vor (3 statt 2: TCP hält zurück, was einem verlorenen Segment folgt; NETCODE.md).
- **Clients ohne Fenster** (`game1 --client SERVER`, [`client.rs`](../apps/game1/src/client.rs)): Clients, die der
  Verstand der Bots spielt, für eine Zeit gegen einen Server, dann je Client Umlauf, Schwankung, Verlust, verglichene
  Vorhersagen, Korrekturen, Marge, Ereignisse; auf dem Desktop und im Browser (die Seite ohne Fenster,
  `tests/browser.mjs`). Damit lief das echte Netz zwischen zwei Rechnern.
- **Der Server** rechnet die Räume eines Ticks nebeneinander auf dem Pool von `plat` (ein Raum je Kern, dieselben
  Nachrichten wie auf einem Thread) und zieht Raumcodes und Tickets aus dem Zufall des Systems; `--log` schreibt
  Verbindungen und die Zähler je Spieler.

### Klang

**Alles im Programm berechnet** (entschieden am 2026-12-03: kein Download, keine Aufnahmen). [`sound.rs`](../apps/game1/src/sound.rs)
rechnet beim Start einmal jeden der 21 Klänge (`Cue`; zusammen 6,3 s, 48 kHz mono): Töne mit gleitender Höhe (Sinus, Dreieck,
hohl, Säge), gefiltertes Rauschen aus einem festen Startwert, Hüllkurven, ein Echo, eine weiche Begrenzung; nur `+ − × ÷`,
also auf jedem Ziel dieselben Proben (Prüfsumme `f4910ff805343cc0`: gleich unter Windows, Linux in WSL und in Node, drei
Bündel). Jeder Klang beginnt und endet bei 0, sein lautester Wert ist 1; wie laut er im Spiel ist, steht in `Cue::spec`: ein
Pegel am eigenen Ohr, einer an einem Ort der Welt, die Reichweite.

| Klang | Idee | Wer ihn hört |
| --- | --- | --- |
| Schuss 0 Funkenwerfer, 1 Streuer, 2 Werfer, 3 Präzisionsgewehr | schneller Funke (fällt von 3200 auf 420 Hz); breiter Schlag mit „tschak-tschak“; Korken („Plopp“) und Luft; scharfer Knall mit Nachhall | alle, der eigene nicht räumlich |
| Explosion, Einschlag | Grollen mit Trümmern; Klack mit Staub | alle am Ort |
| Treffer, Kopftreffer, Abschuss | Tock; kleine Glocke; vier Töne aufwärts | nur der Schütze |
| selbst getroffen | „Uff“, so laut, wie der Treffer schwer war (ab 10 Punkten voll, ein Zehntel-Treffer eines Bots leise) | nur man selbst |
| Tod, Rückkehr | Kolbenflöte abwärts mit Plopp; Akkord aufwärts | alle am Ort, der eigene nicht räumlich |
| Schritt links / rechts, Sprung, Landung | nach dem Tempo: still unter 6 m/s, mit Umschalt, geduckt und in der Luft; die Landung nach der Fallhöhe | alle am Ort (Schritte bis 22 m) |
| Nachladen Anfang / Ende, Abzug ohne Munition, Waffenwechsel | Klicks, ein Tank, der lädt | Nachladen auch bei anderen (bis 16 m), der Rest nur man selbst |
| Menü-Klick | | |

- **Was ein Client hört**, sammelt [`ears.rs`](../apps/game1/src/ears.rs) je Bild in `Play::ears.cues`; die App gibt es an den `Player`
  weiter. `Play` sagt mit einer Zeile, was geschieht: `self.ears.own(Cue::Hit)`, `self.ears.at(Cue::Explosion, ort)`; den Rest
  (Schritte, Sprung, Nachladen, Wechsel) liest `ears.rs` aus den Zuständen.
- **Vorhersage**: Der eigene Schuss klingt sofort, aus dem vorhergesagten Tick. `own_tick` sieht nur neu gerechnete Ticks, eine
  Wiederholung nach einer Korrektur bleibt also von selbst still. Verschiebt die Korrektur einen Schuss in einen Tick, der noch
  kommt, erreicht der Zähler der Schüsse dieselbe Zahl noch einmal: innerhalb von 6 Ticks ist es derselbe Schuss (keine Waffe
  schießt schneller als alle 7) und bleibt still. Die Schüsse der anderen kommen aus ihrem Zähler wie ihr Mündungsfeuer.
- **Räumlich** ist `game::SpatialAudio` ([GAMECORE.md](GAMECORE.md#raumklang)): eine Entität mit `Emitter` je Stimme, der Hörer ist
  die Kamera. Eigenes spielt ohne Ort in die Mitte.
- **Viele Stimmen**: an Orten höchstens 24, je Klasse 8 Schüsse, 4 Explosionen, 5 Einschläge, 5 Schritte, 6 andere, am eigenen Ohr 8.
  Ist eine Klasse voll, weicht die Stimme, die am wenigsten zu sagen hat (Verstärkung beim Hörer mal lautester Wert, der noch
  kommt), oder der neue Klang fällt aus, wenn er leiser wäre. Unter −48 dB beginnt keiner. Dieselben Klänge im selben
  Augenblick näher als 1,5 m zählen einmal (die Kugeln des Streuers).
- **Nichts übersteuert**: Zu jedem Klang ist bekannt, wie laut er alle 10 ms noch werden kann. Daraus schätzt der
  Spieler, wie laut beide Kanäle werden können (die eigenen Klänge als Summe, die der Welt wie unabhängiges Rauschen mit dem
  1,6-Fachen der Wurzel der Quadrate, Gleiches zur selben Zeit als Summe), und senkt zwei Regler: die eigenen zusammen
  höchstens 0,55, die der Welt höchstens, was bis 0,95 bleibt. Sie fallen sofort und kommen in etwa einer Sekunde zurück. Im
  Test mit 16 Figuren, die um den Hörer schießen, wäre die Summe 3,3 bis 4,1; gemessen 0,81 (3 bis 24 m) und 0,77 (alle
  innerhalb von 6 m). Der eigene Schuss behält dabei mindestens 0,2. Eine Schätzung, kein Beweis: Dahinter steht weiter die
  Klemme des Mischers bei 1.
- **Das Gerät** öffnet der erste Klang (das Startmenü ist bis zum ersten Klick still); in einem Raum hält eine stumme Stimme es
  offen, weil `plat` es nach 2 s Stille schließt und das Öffnen auf die Antwort des Geräts wartet (das Bild stünde so lange). Ohne Gerät oder Recht (`audio.output`) läuft
  das Spiel weiter und versucht es nach 5, 10, 20 … höchstens 60 s wieder. Ein Gerät, das steht, erkennt der Spieler daran,
  dass die stumme Stimme nicht endet: Dann beginnt nichts, und nichts klingt später auf einmal.
- **Browser**: Vor der ersten Geste gibt es keinen Ton-Kontext; `web/audio.js` legt ihn beim ersten Klang an und weckt ihn bei
  jeder Geste. Geprüft: `tests/sound_web.mjs`.
- **macOS** (seit Welle 4): `plat::audio` spielt dort über Core Audios Ausgabe-Einheit (AUHAL auf dem Standardgerät,
  [GUIDE.md, Abschnitt 33](GUIDE.md#33-sound-streams-short-sounds-the-systems-sounds-the-microphone)), Spiel 1 klingt auf dem Mac wie
  anderswo. Geprüft ohne einen hörbaren Ton: `audiotest --test silent` (nur Nullen, jede Lautstärke 0) auf dem Mac mini gegen
  seinen eingebauten Lautsprecher (24 von 24: das Gerät holt 47 045 Bilder/s bei 48 kHz in Puffern von 1920, 43 ms Latenz, das
  Ende, Pause, Stopp, ein Gerätewechsel, der Mischer schließt nach 2 s Stille und öffnet wieder) und im iOS-Simulator (23 von 23,
  RemoteIO mit der Audio-Sitzung); die Gruppe `sound` (über `MixTest`, ohne Gerät) auf dem Mac 389 von 389. Gehört hat den Klang
  auf dem Mac niemand.
- **Ein Lauf mit `--script` oder `--mute` spielt nie** etwas über die Lautsprecher.

### Einstellungen

[`settings.rs`](../apps/game1/src/settings.rs): fünf Seiten, jede rollt, alles geht mit der Tastatur und mit einem Gamepad
(seit Welle 4); jede Änderung gilt sofort.

- **Maus**: Empfindlichkeit 0,05–10, Sichtfeld 70–120° waagrecht bei 16:9, umkehren.
- **Tasten**: Die Liste kommt aus der `ActionMap` (eine Achse sind zwei Zeilen: vorwärts, rückwärts); eine neue Aktion steht von
  selbst darin, mit ihrem Namen aus `action_label` oder, ohne Eintrag dort, mit dem internen. Zwei Plätze je Zeile: klicken
  oder Enter, dann Taste, Maustaste oder Mausrad (`Input::start_capture`); Rücktaste leert den Platz, Esc bricht ab (beide
  lassen sich darum nicht belegen; Esc gehört ohnehin dem Lock). Doppelt Belegtes steht oben mit beiden
  Namen und trägt „!“; nichts wird von selbst weggenommen. Ein Knopf setzt alles auf den Standard. Die Knöpfe eines Pads
  stehen hier nicht (die Seite „Gamepad“ nennt sie); wer eine Zeile neu belegt, behält sie. Darunter die festen Tasten:
  Esc (Pause) und F11 (Vollbild).
- **Grafik**: Schatten (automatisch nach der Grafikkarte, aus, niedrig: 2 × 1024, hoch: 4 × 2048), Auflösung der 3D-Ansicht
  (automatisch nach der Grafikkarte, 100, 75, 67, 50 %; die Szene in ein kleineres Bild und bilinear über das Fenster,
  [`upscale.rs`](../apps/game1/src/upscale.rs); HUD und Menüs bleiben scharf), Bildrate begrenzen (240, 144, 120, 60, 30;
  `Pace`: die Ansicht wird nur neu gezeichnet, wenn ihr Bild fällig ist, auch wenn die Maus das Fenster öfter weckt), FXAA,
  **Vollbild** (seit Welle 4); darunter, wie viele Bilder gerade gezeichnet werden. **„Automatisch“** (seit Welle 4 die
  Vorgabe für beides) fragt `render3d::Quality` nach der Klasse der GPU ([RENDER3D.md](RENDER3D.md#qualität-nach-der-gpu-g7h)):
  diskrete GPUs 4 × 2048 bei 100 %, die übrigen integrierten (Iris Xe, Apple M2) 2 × 1024 bei 100 %, Intels HD und UHD
  Graphics 2 × 1024 bei 75 %, im Browser (Stufe Basis) nie mehr als 2 × 1024. `Gfx::resolve` macht daraus, was die Szene
  bekommt; was der Spieler wählt, bleibt. Ein Begrenzer in `lib/game` und das Strecken eines kleineren Bildes in `render3d`
  gibt es weiter nicht, beides steht in Spiel 1; die Vorgabe der Auflösung kommt aus `render3d`.
- **Ton**: gesamt, Effekte, Menü, je 0–100 %; die Verstärkung ist das Quadrat, 0 ist stumm (es beginnt keine Stimme). Beim
  Loslassen eines Reglers (mit dem Pad: bei jedem Schritt) klingt eine Probe.
- **Gamepad** (seit Welle 4): welches Pad spielt (sein Name; ohne Pad, im Browser: „erscheint nach einem Druck auf einen
  seiner Knöpfe“), Empfindlichkeit 0,1–5 (× 180°/s), Totzone der Sticks 0–40 %, oben/unten und links/rechts umkehren
  (`game::input::PadSettings`, Vorgaben 1, 15 %, nicht umgekehrt; die Kurve 2 hat keinen Regler), dazu die Belegung aus der
  `ActionMap` mit den Namen des verbundenen Pads (Xbox, PlayStation, Nintendo) und wie die Menüs gehen.
- **Vollbild**: auf dem Desktop (`ui.window_fullscreen`: Windows ohne Rahmen über dem Bildschirm, X11, Wayland, macOS)
  gespeichert und beim Start angewandt; F11 schaltet es in den Menüs (über die Befehlstabelle) und im Spiel (die Ansicht
  nimmt die Taste selbst). Verlässt das System oder der Nutzer das Vollbild von sich aus (der Fenstermanager), folgt die
  Einstellung (`UIC_FULLSCREEN`). **Im Browser** (entschieden in Welle 4): Der Haken fordert das Vollbild der Seite
  (Fullscreen API) an, aus dem Klick auf ihn, denn der Browser erlaubt es nur aus einer Geste (ein Druck auf dem Pad ist
  keine: mit A lehnt der Browser ab, und der Haken geht wieder weg; geprüft in Chromium ohne Fenster); der Haken zeigt, was die Seite hat (Esc des
  Browsers nimmt ihn weg). Gespeichert wird dort nichts: Beim Laden der Seite gäbe es keine Geste, und ein
  gespeicherter Haken stünde da, ohne zu gelten. F11 bleibt im Browser dessen eigenes Vollbild (das ganze Fenster; die Seite
  bekommt die Taste nicht sicher).
- **Gespeichert** in `config://settings.ini`: Belegung, Maus und Gamepad mit `Input::store` (lib/game; das Gamepad als
  `pad_sensitivity`, `pad_dead_zone`, `pad_invert_x`, `pad_invert_y`, nur wo sie von der Vorgabe abweichen), der Rest im
  Abschnitt `game1` (`name`, `server`, `fov`, `shadows`, `fxaa`, `scale` — `0` ist „automatisch“, seit Welle 4 die
  Vorgabe; eine ältere Datei mit `scale=100` behält 100 %, eine ältere Version liest `0` als 100 % —, `fps`, `volume`, `volume_effects`, `volume_menu`,
  auf dem Desktop `fullscreen`), geschrieben mit jeder neuen Taste, beim Verlassen des Menüs, beim Schließen des Fensters und
  mit F11. Eine Datei von vorher gilt weiter: Eine Zeile `bind.NAME` ohne einen Knopf eines Pads (geschrieben vor Welle 4,
  als kein Pad belegt war) bekommt dessen Vorgaben dazu (`Controls::pad_defaults`), und beim nächsten Schreiben stehen sie
  in der Zeile; ohne `fullscreen` ist das Fenster kein Vollbild. Ein Lauf mit `--script` nimmt `mem://` und liest und
  schreibt die Einstellungen der Person nie.

Was die Wahl der Grafik kostet (`game1 --bench`, Entwicklungs-Build vom 2026-12-03, 1920 × 1080, 16 Figuren, RTX 2070 SUPER, der
Rechner mitbenutzt; „GPU“ ist die Zeit der Szene aus ihren Zeitstempeln, ohne den Durchgang, der ein kleineres Bild streckt):

| Wahl | GPU, p50 | ein Bild für sich (CPU und GPU), p50 |
| --- | ---: | ---: |
| Schatten hoch, FXAA, 100 % (die Vorgabe auf Voll) | 0,59 ms | 0,99 ms |
| Schatten niedrig | 0,40 ms | 0,71 ms |
| Schatten aus | 0,32 ms | 0,62 ms |
| ohne FXAA | 0,51 ms | 0,83 ms |
| Auflösung 75 % | 0,49 ms | 0,87 ms |
| Auflösung 67 % | 0,47 ms | 0,85 ms |
| Auflösung 50 % | 0,42 ms | 0,78 ms |
| Schatten aus, ohne FXAA, 50 % | 0,15 ms | 0,46 ms |

Auf der RTX 2070 SUPER kosten in 1080p die Schatten am meisten, die Auflösung wenig; auf der Iris Xe, der HD 610, der T500
und dem M2, für die diese Wahl vor allem da ist, steht es seit Welle 3 unter [Messwerte](#auf-anderen-rechnern-welle-3).
Ein Lauf unter Last davor streute bis zum Doppelten. Die Begrenzung der Bildrate
lief in der Schleife eines Browsers ohne Fenster (Chromium 158 mit der GPU): ohne 161–165 Bilder/s, mit 30 sind es 30, mit 60
59 bis 60; im echten Fenster unter Windows ist sie nur durch die Gruppe `menu` geprüft.

### Die Waffe vor der Kamera

Entschieden am 2026-11-24: kleiner und weiter rechts unten, die Mitte (Fadenkreuz, Ziele) bleibt frei; Look C und die
Figur, wie die anderen sie sehen, bleiben. Gezeichnet werden die Hände und die Waffe in der Hand (vom Funkenwerfer die Teile
`waffe` und `tank` der Figur, sonst das ganze Modell) mit
render3ds Viewmodel und seiner eigenen Linse (57° senkrecht, `look::VM_FOV`): Das Sichtfeld der Einstellungen
ändert die Waffe nicht. Ihren Platz beschreibt `VmLayout` in [`look.rs`](../apps/game1/src/look.rs): ein Maßstab und
wo die Mitte ihres Kastens auf dem Bildschirm liegt, `right` vom rechten und `bottom` über dem unteren Rand, gemessen
in Bildschirmhöhen, 0,62 m vor dem Auge.

- **Jedes Format**: Auf 16:10, 4:3 und 21:9 liegt sie so weit von der Ecke wie auf 16:9. Ein Fenster schmaler als
  4:3 (hoch, ein schmales Browserfenster) misst in Breite / (4/3): Die Waffe wird mit der Breite kleiner und bleibt in
  der Ecke. Breiter als 16:9 liegt sie weiter außen und dreht sich um so viel nach außen, dass man sie von derselben
  Seite sieht wie auf 16:9 (sonst wüchse ihr hinteres Ende auf 21:9 in die Munitionsanzeige).
- **Alle vier am selben Platz** (Variante B): Jede Waffe hat ihre Mitte (`look::GunView`), ihre Größe und wie weit hinter der Mitte
  sie gehalten wird; das Präzisionsgewehr ist 0,9-mal so groß und liegt 0,16 m weiter vorn, sonst reichte sein Schaft auf
  21:9 in die Munitionsanzeige.
- **Bewegung**: Wippen, Rückstoß und Senken wachsen und schrumpfen mit dem Maßstab (gestimmt waren sie für 0,55), das
  Mündungsfeuer auch; es kommt aus der Mündung (`@muendung`) in Richtung des Laufs. Der Rückstoß hebt die Mündung (bis
  2026-12-03 kippte er sie nach unten) und klingt bei den drei neuen Waffen langsamer ab.
- **Leuchtspur**: Die eigene beginnt an dem Punkt der Welt, den das Bild an der Mündung zeigt (`look::vm_to_world`,
  auf jedem Format und bei jedem Sichtfeld). Getroffen wird weiter vom Auge aus (Hitscan): Am Spiel, am vorhergesagten
  Zustand und an den fünf Prüfsummen ändert sich nichts.

| Variante | Maßstab | `right` | `bottom` | Kasten auf 16:9 (1280 × 720, in Ruhe, etwa) |
| --- | --- | --- | --- | --- |
| heute (G7h Teil 1) | 0,55 | (Kamera x 0,15, y −0,16) | | x 736–927, y 385–697 |
| A (0,6 ×) | 0,33 | 0,36 | 0,12 | x 953–1129, y 550 bis unter den Rand |
| **B (0,7 ×), eingebaut** | 0,385 | 0,39 | 0,14 | x 925–1125, y 521 bis unter den Rand |
| C (0,8 ×) | 0,44 | 0,42 | 0,17 | x 900–1120, y 485 bis unter den Rand |

Eine andere Variante ist eine Zeile: `VM_LAYOUT = VM_VARIANTS[i].1` in `look.rs`; die Gruppe `render` hält alle drei.
Die Bilder zur Wahl (derselbe Moment der Übung: heute, A, B, C; B auf 16:10, 4:3, 21:9 und 540 × 960; Nachladen)
liegen außerhalb des Repositorys. In einem Fenster schmaler als 4:3 steht die Munitionsanzeige über der kleinen Waffe
(seit dem 2026-12-03; vorher lag sie auf ihr): `app::ammo_base`, 0,35 ihres Maßes über dem unteren Rand, geprüft in `render`.

## Tests

`python build_rs.py test game1` führt `tests/check.uis` (`--check`: elf Gruppen), `tests/loopback.uis` (echte Sockets
auf 127.0.0.1), `tests/rounds.uis` (Karte, Spielart und Bots im Startmenü nur mit der Tastatur, aus der Datei
zurückgelesen, das Üben im Team auf Schwer, seine Punktetafel, das Ende einer Runde mit `cmd 3`, das Pausenmenü nennt, was
der Raum spielt), `tests/shot.uis` (das Fenster ohne Bildschirm:
Startmenü, Üben, gehen, schießen, Pause, zurück) und
`tests/settings.uis` (die Einstellungen: Tasten neu belegen mit Taste, Maustaste und Mausrad, abbrechen, leeren, doppelt belegt,
zurücksetzen, Grafik und Ton, jedes Mal aus der Datei zurückgelesen; nur mit der Tastatur; ein Fenster von 480 × 320) und
`tests/start.uis` (Name, Server und Raumcode lassen sich tippen, ein Code, der keiner ist, sagt es; seit Welle 3) und
`tests/pad.uis` (seit Welle 4, das Pad des Skripts, `pad press …`: das Startmenü mit Steuerkreuz und linkem Stick rundum, eine
Wahl mit links, rechts und A; die Einstellungen mit A, ihre Seiten mit RB und LB, die Seite „Gamepad“ mit ihren Werten, aus der
Datei zurückgelesen; das Vollbild mit A, F11 und dem System, gespeichert und aus der Datei wieder angewandt; das Üben mit A
ohne Lock und ohne Pausenmenü, Sticks, RT und Steuerkreuz im Spiel, F11 in der Ansicht; Menü pausiert, B und A auf
„Weiterspielen“ spielen weiter, Esc pausiert das Spielen mit dem Pad; das Pausenmenü mit seinen Einstellungen, Raum verlassen) aus;
`python build_rs.py test game1-server` dessen `--check` (16 Bots eine Minute; ein Client über UDP macht einen Raum,
wählt Team und Schwer und sieht Runde 1 im Team auf Schwer). Von Hand: `node apps/game1/tests/sound_web.mjs` (der Klang in Chromium ohne
Fenster und stumm: Der Pegel wird in der Seite gemessen), `node apps/game1/tests/pad_web.mjs` (seit Welle 4: ein Pad in
Chromium und Firefox ohne Fenster über eine nachgebaute Gamepad API, `requestPointerLock` gesperrt und gezählt: Startmenü,
Üben ohne Lock, Pause, Weiterspielen, Raum verlassen, die Seite „Gamepad“; das Vollbild der Seite aus einem Klick auf den
Haken, das Verlassen durch den Browser nimmt ihn weg; A auf ihm lehnt Chromium ab, über das DevTools-Protokoll ohne Geste
eingespeist, denn jedes `evaluate` von Playwright zählt als Geste, und Playwrights Firefox gewährt das Vollbild auch ohne eine) und `node apps/game1/tests/browser_window.mjs` (Chrome, Firefox und
`game1` in echten Fenstern gegen `game1-server --web`, Minuten lang: [Messwerte](#der-browser-im-echten-fenster-gegen-den-server-welle-3)).

| Gruppe | Prüft |
| --- | --- |
| `map` | Figur, Waffen und Geschoss Byte für Byte zurück, ihre Teile, jede Waffe in der rechten Hand mit der Mündung vorn; die Liste der Karten (die erste die Werft mit Id 0, jede Id einmal, jede lädt). **Jede Karte von `map::MAPS`**: Byte für Byte zurück, etwas Gezeichnetes und etwas zum Anstoßen, nur Marker bekannter Art (`spawn`, `weg`, `bild`); jeder Startplatz frei (stehende Kapsel), auf dem Boden, je 4 m auseinander, ein Wegpunkt in Sicht in 15 m; die Teams: je mindestens sechs, jeder näher an der Mitte der eigenen als der anderen, fair (der mittlere Abstand zum nächsten Startplatz des Gegners für beide Teams gleich auf 5 %, nie näher als 18 m); **die Wege** (Welle 3): an jedem Wegpunkt kann eine Figur stehen (Kapsel frei, Boden höchstens eine Stufe darunter), jeder hat eine Verbindung hinaus, jeder erreicht jeden und wird von jedem erreicht (hinunter geht nur eine Richtung), jede Verbindung steigt wie ihre Art (eben unter 0,3 m und zurück eben, Treppe und Rampe zurück dieselbe Art, hinunter mindestens 0,6 m), jeder Wegpunkt 1 m über dem tiefsten trägt den Namen seines Ortes, jeder hohe Ort (mit den Orten, die ebene Verbindungen anschließen) hat einen Weg hinauf über Treppe oder Rampe; **geschlossen**: von jedem Startplatz und Wegpunkt treffen Strahlen in 24 Richtungen in 0,5, 1,5, 2,5 und 3,5 m über den Füßen die Karte; Prüfsumme des Kollisionsnetzes gegen den festen Wert ihrer Id; 20 000 Strahlen als Prüfsumme (aus ihrem eigenen Kasten); 1500 kaputte Dateien (abgeschnitten, gekippte Bits, Zufall) ohne Panik; **8 Bots 30 s** (`sim::Match` mit den Vorgaben): mindestens 7 kommen 6 m von einem Startplatz weg, mindestens 30 Schüsse und 2 Abschüsse, alle halbe Sekunde keiner in der Karte und keiner ohne Boden unter sich, keiner fällt hinaus, zweimal gleich; **8 Bots 30 s im Team**: jede Platzierung (auch die erste) auf einem Platz des eigenen Teams, beide Teams kommen vor, Abschüsse und keiner eines Teamkameraden, keiner in der Karte oder ohne Boden; **die hohen Orte** (Welle 3): ein Bot allein, von einem Startplatz jedes Teams zu jedem Ort geschickt, ist binnen 30 s oben, und jeder Anstieg seines Wegs ist eine Verbindung „Treppe“ oder „Rampe“; acht Bots je allein eine Minute: jeder Ort wird erreicht, höchstens jeder zehnte Anstieg ohne Verbindung (gemessen: keiner); acht Bots, die kämpfen, eine Minute: höchstens jeder vierte; beide: keiner hängt mehr als 4-mal hintereinander fest (je 0,75 s), keiner in der Karte oder ohne Boden, zweimal gleich |
| `move` | 20 000 Zustände durch die Felder und zurück; 16 zufällige Figuren über 1200 Ticks, die einander blockieren (nach Id, wie der Raum), zweimal gleich, und ab den Feldern der Mitte mit einer neu gebauten Welt der Figuren weitergerechnet wieder gleich (was ein Client nach einem Abgleich tut); im Hof und über dem Boden, nie ineinander; laufen 9 und gehen 5 m/s (10⁻²); ein Sprung landet nach 38–45 Ticks; ducken senkt das Auge um 0,6 m; eine tote Figur steht, schießt und wechselt nicht. Die Waffen: 20 000 gepackte Stände zurück, der Rest der Flags bleibt; jede schießt genau in ihrem Takt, lädt nach dem letzten Schuss nach und schießt genau einen Tick danach; R lädt nach; der Wechsel dauert 24 Ticks, gibt ein Nachladen auf und verkürzt kein Abklingen; 120 000 Ticks zufälliger Knöpfe gegen ein **Buch in absoluten Ticks** (eine zweite Schreibweise der Regeln): jeder Schuss, jede Patrone, jede Waffe in der Hand gleich; das Muster des Streuers über alle 256 Zähler: im Kegel, verteilt, jeder Schuss anders |
| `block` | Welle 3, [`t_block.rs`](../apps/game1/src/t_block.rs), auf einem flachen Testfeld (40 × 40 m, ein Gang von 1,8 m zwischen Wänden) und den drei Karten: wer auf eine stehende Figur zuläuft, hält 4,7 mm davor an, die andere bleibt, wo sie ist; zwei, die aufeinander zulaufen, halten an und bleiben dort (30 Ticks dieselben Plätze: kein Zittern); 0,3 m neben der Achse gleitet man herum und läuft weiter; aus 16 Richtungen mit 0, 0,25 und 0,5 m Versatz nie ineinander, jedes Mal berührt; sieben Schulter an Schulter, aus 12 Richtungen angelaufen: nie in einer, keine geschoben; ein Gang, den zwei versperren: 3 s Laufen, Ausweichen und Springen kommen nicht durch; **auf einen Kopf fallen gelassen** (auf und neben der Achse, stehend und geduckt, zur Achse drückend mit gehaltenem Sprung oder ohne Eingabe): nie ineinander, nie ein Sprung vom Kopf, nach höchstens 40 Ticks am Boden; **Startplätze** auf jeder Karte mit 16 Bots, jeder gegen jeden und Team, beim Erstellen und zum Beginn einer Runde: jeder 0,1 m von den anderen, auf dem Boden, nicht in der Karte, vier von 32 daneben; **16 Bots zwei Minuten je Karte**: nie zwei ineinander (mehr als 2 mm), keiner in der Karte, Abschüsse, zweimal gleich, die 2-s-Fenster, in denen ein lebender Bot sich weniger als 1 m bewegte, mit und ohne Blockieren; **die Vorhersage** über die simulierte Leitung: ein Client, der immer wieder auf eine stehende Figur zuläuft und an ihr entlanggleitet, ohne eine Korrektur und mit jeder ersten Vorhersage gleich der des Servers; zwei, die aufeinander zulaufen (klar und typisch): Korrekturen gezählt, mit ihrem Fehler, jede geglättet, ohne Blockieren keine |
| `match` | 16 Bots eine Minute: sie schießen, treffen, beenden einander und kommen zurück, Tode = Abschüsse + Stürze (die Zähler jeder Figur gegen die Abschüsse seit dem Beginn ihrer Runde), keiner steckt in der Karte, Leben in 0–100, mindestens 8 weit weg von ihrem Start, zweimal gleich; ein Spieler in einem vollen Raum nimmt den Platz eines Bots, der beim Gehen zurückkommt; die Bots benutzen alle vier Waffen nach dem Abstand, wechseln bei leerem Magazin, schießen den Werfer nie gegen etwas Nahes; ein Schuss von Hand: 18 Schaden am Körper, 36 am Kopf, die Zähler, raus nach genug Treffern, Rückkehr nach genau 120 Ticks mit Leben, Magazinen, Waffe und Schutz; **jede Waffe von Spieler und Bot auf Spieler und Bot**: ein Bot nimmt einem Spieler genau ein Zehntel (18, 9 je Kugel, 70, 70 Zehntel), alle anderen das Ganze, die Kugeln des Streuers gegen eine zweite Rechnung an der Kapsel; die eigene Explosion halb; **Geschosse gegen Referenzen ohne `lib/physics`**: 300 Flüge durch die Karte gegen Kugelverfolgung über alle 1472 Dreiecke (auch mit 250 m/s), 4000 gegen drei bewegte Kapseln gegen 2000 kleine Schritte; 4000 **Explosionen gegen die Formel** mit Sichtlinien über alle Dreiecke; Lag-Ausgleich im Raum: ein Schuss dorthin, wo das Ziel vor 10 Ticks war, trifft mit dieser Sicht und ohne nicht; **die Schwierigkeit** (Welle 3): Mittel hat die Zahlen der Bots bisher und ihr Zehntel und ist überall die Vorgabe; das Duell auf einer Ebene ohne Wegpunkte (ein Bot gegen einen Spieler, der seitlich läuft, eine Minute, drei Seeds) gibt mit Mittel Bit für Bit die Prüfsummen der Bots vor Welle 3; Leicht < Mittel < Schwer im Anteil der Treffer, im Schaden und in den Abschüssen, und auf der Werft (drei Bots, ein Spieler im Freien) in Treffern, Schaden und Abschüssen; Deckung nimmt nur Schwer (gezählt auf der Werft); der Treffer eines Bots auf einen Spieler je Stufe (18 und 70 Zehntel, auf Schwer 36 und 140), auf einen Bot und von Spieler zu Spieler der ganze |
| `round` | Welle 2b, gegen Referenzen in [`t_round.rs`](../apps/game1/src/t_round.rs): die Entität des Raums hin und zurück, der Zeitplan an seinen Kanten (auch über den Umlauf von u32), die drei Bytes der Wahl (eins, zwei wie bis Protokoll 4, eine unbekannte Spielart oder Schwierigkeit, vier: abgelehnt), die neutrale Eingabe; jeder gegen jeden endet eine Runde mit dem 20. Abschuss (gezählt aus den Ereignissen), im Team mit dem 40. des Teams, und bei abgelaufener Zeit in beiden (unentschieden, wer vorn liegt); das eigene Ende zählt für niemanden; im Ende einer Runde tut ein Schuss nichts, ab dem Stillstand ist jede Eingabe die neutrale (gegen `Mover::step` mit ihr; die Ansicht dreht sich), kein Schuss; die nächste Runde: Punkte 0, Leben und Magazine voll, jeder an einem Startplatz, auch die Toten; die Teams in 600 Schritten aus Beitritten und Abgängen mit sieben Bots: ins kleinere Team, in einem vollen Raum macht ein Bot des Teams mit weniger Spielern Platz, immer gleich groß; kein Schaden unter Teamkameraden mit jeder Waffe, auch mit allen acht Kugeln und einer Explosion zwischen Teamkamerad und Gegner, Schüsse und Geschosse gehen durch den Teamkameraden und treffen den Gegner dahinter, der Schaden am anderen Team wie jeder gegen jeden, keine Treffermarke, die eigene Explosion halb; 16 Bots im Team eine Minute: kein Ziel eines Bots ist ein Teamkamerad (je Bot und Tick), kein Schuss geht nur auf einen; die Startplätze des Teams, der weiteste von den Gegnern gegen eine eigene Schleife und nicht der eines Teamkameraden, auf einer Karte ohne die des Teams alle; die Wahl: nur vom Ersteller, nur beim Einrichten, einmal, eine unbekannte Karte, Spielart oder Schwierigkeit abgelehnt, ohne Wahl die Vorgaben (auch die Schwierigkeit des Servers), Runde 1 auf der gewählten Karte mit verteilten Teams und der gewählten Schwierigkeit (jeder Bot hat ihre Werte); **über die simulierte Leitung** (klar, 4 Clients, einer über WebSocket): der Ersteller wählt eine gespiegelte, 1 m höhere Werft, Team und Schwer (ein zweiter Lauf: die Gassen), jeder Client kennt danach die Schwierigkeit, drei Beginne einer Runde (die Wahl, der Weg der Abschussgrenze, die Zeit) – jede erste Vorhersage außerhalb der 30 Ticks nach einem Beginn gleich der des Servers, je Client genau eine Korrektur je Beginn (die Platzierung), keine im Ende einer Runde (seit Welle 3: außer neben einer anderen Figur, getrennt gezählt); ein Nachzügler (typisches Wetter) kennt Spielart, Karte, Phase, Zeitplan, Punkte, Sieger, Schwierigkeit und sein Team; das Üben im Team: HUD, Punktetafel nach Teams, beide Jacken im Bild, das Ende mit dem Sieger; die Größe der Schnappschüsse mit 16 Figuren gegen dieselbe Partie ohne Entität des Raums und Teambits, eine Sitzung unter 1200 Bytes; seit Welle 4 eine dritte Leitung über alle drei Karten (das Einrichten auf der Werft, Runde 1 auf dem Steinbruch, 2 auf den Gassen, 3 wieder auf dem Steinbruch: jeder Client und der Nachzügler rechnet in jeder Runde auf ihrer Karte, so oft gewechselt, wie die Karten wechselten) und **Nachzügler**: je vier nacheinander in einen Raum auf jeder Karte und auf einer 1 m höheren Werft, über ein LAN (1 ms), eine klare Leitung und typisches Wetter, keine Korrektur in den 30 Ticks nach dem ersten Schnappschuss (außer neben einer anderen Figur; geprüft über LAN und klar) |
| `netsim` | Clients mit dem Verstand der Bots über die simulierte Leitung, Referenz ist der Server selbst: klar 4 Clients (einer über WebSocket) – jede erste Vorhersage gleich dem Zustand des Servers, keine Korrektur (seit Welle 3: außer neben einer anderen Figur, `t_net::near_other`: näher als 1 m in den 15 Ticks davor; solche werden getrennt gezählt); typisch 10 s – beschränkt, und bei jeder Korrektur bewegt sich die gezeichnete Figur nicht (Glätten); danach klar – wieder jede Vorhersage exakt; ein Client verlässt den Raum – seine Figur ist 21 ms nach dem LEAVE beim Server weg, die anderen lesen es genau einmal; mit Schießen (4 Bots auf dem Server, 4 Clients) – alle spielen, keine fehlende Basis, kein kaputter Schnappschuss, keiner über 1200 Bytes, Abschüsse; jeder Abschuss seit dem Beitritt kommt bei jedem Client genau einmal und in Reihenfolge an, mit seiner Waffe, jeder Treffer bei seinem Schützen (gegen das Buch des Raums). **Alle Waffen auf klarer Leitung**: 4 Clients schießen dauernd, wechseln und laden zufällig nach, Geschosse fliegen (Treffer tun nicht weh) – jede erste Vorhersage gleich dem Server, keine Korrektur, jedes Geschoss des Servers Feld für Feld, wie sein Client es vorhersagte. Im Üben ohne Bild: Taste 3, ein Schuss, das eigene Geschoss ist im selben Bild da, springt nie, ein Mündungsfeuer, eine Explosion am Ort des Servers; das Mausrad; der Zoom |
| `lagcomp` | ein Client schießt auf einen anderen, der mit 9 m/s hin und her läuft, und zielt dorthin, wo er ihn sieht: Umlauf 50, 100, 150, 200, 250 ms, mit und ohne Lag-Ausgleich |
| `sound` | ohne Gerät, über `plat::audio::MixTest` (den Mischer der Lautsprecher): jeder Klang in seiner Länge, nicht still, lautester Wert 1, beginnt und endet bei 0 ohne Knack, kein Versatz, feste Prüfsumme aller Proben; je zwei klingen verschieden (40 Scheiben von 10 ms in 20 Bändern, Abstand mindestens 0,45; das engste Paar 0,53); 16 Figuren um den Hörer, auch alle innerhalb von 6 m: unter 0,95, höchstens 24 + 8 Stimmen, ohne die Grenze wäre es mehr als 1; von links lauter links, rechts das Spiegelbild, fern leiser; acht Kugeln ein Einschlag; stumm (gesamt, Effekte, Menü, ohne Ausgabe) sind Nullen und keine Stimme; ein Mischer, der ablehnt, und einer, der steht; ein Client, dessen Server ihm ständig widerspricht, während er schießt (315 Schüsse, 105 Korrekturen): jeder Schuss einmal; Schritte nach Tempo; die vier Waffen im Üben: je ein Wechsel, ein Schuss der richtigen Waffe, Einschläge, beim Werfer eine Explosion, und unter Bots hat jedes Mündungsfeuer und jede Explosion des Bildes genau ihren Klang am selben Ort |
| `menu` | die Liste der Tasten ist die der `ActionMap`, jede Aktion hat einen deutschen Namen, eine neue erscheint von selbst; neu belegen, verschieben, ablehnen, leeren, doppelt belegt, zurücksetzen; die Einstellungen durch ihre Datei und zurück (auch Karte, Spielart und Schwierigkeit, jede Schwierigkeit unter ihrem Wort, seit Welle 4 das Vollbild; eine Zeile der Tasten behält den Knopf des Pads), Unsinn gibt die Vorgaben; die Begrenzung der Bildrate (30 bis 240 auf 0,1 genau, kein Nachholen); jedes Zeichen der Texte des Spiels ist in den Schriften der App |
| `pad` | Welle 4, [`t_pad.rs`](../apps/game1/src/t_pad.rs), eingespeiste Pads (`plat::Gamepad` mit ihren Kanten) auf dem Weg der App (`game::Input` mit der `ActionMap` des Spiels, der Blick in `Play`, die Bilder von `Play` gegen den Server des Übens): jede Aktion hat die Vorgaben des Pads nach Tastatur und Maus, kein Knopf treibt zwei Aktionen, Menü keine, die Seite der Tasten zeigt kein Pad und nichts ist doppelt, die Seite „Gamepad“ nennt jede Zeile mit den Namen von Xbox, PlayStation und Nintendo; eine Datei von vor den Pads (`bind.fire=KeyF`, `bind.jump=none`) bekommt deren Vorgaben dazu und schreibt sie zurück, wieder gelesen kommt nichts dazu, das Pad durch die Datei, die Vorgaben schreiben keine Zeile, das Vollbild durch die Datei (im Browser nie); **das Spielen mit dem Pad**, der Lock verlangt und nie genommen: ein Druck im Menü (maskiert) beginnt nichts, der erste Druck beginnt das Spielen und springt nicht, kein Lock angefragt; der linke Stick geht 1 s vorwärts entlang des Blicks (mehr als 6 m) und 0,5 s nach rechts, mit LS leise (3,5–6 m in 1 s), der rechte Stick dreht 0,5 s genau 90°, halb ausgelenkt hinter der Totzone ein Viertel davon (Kurve 2), in der Totzone nichts, nach unten 45° hinab und umgekehrt hinauf; RT schießt (die Patronen zählen mit), Steuerkreuz runter, Y, RB, LB, rechts, links, hoch geben die Waffen 3, 4, 1, 4, 2, 4, 1; X lädt nach, LT zoomt das Präzisionsgewehr dreifach (ohne Waffe vor der Kamera) und zurück, B duckt, A springt (mehr als 0,8 m), Ansicht hält die Punktetafel, das Pad weg ist die Pause; ohne Pad gibt die Eingabe dieselben Takte wie ohne `pad_frame`; **die Menüs** (`PadMenu` ohne Fenster): Steuerkreuz sofort, gehalten nach 0,4 s und alle 0,12 s, ein Tippen zwischen zwei Bildern, der linke Stick ab 0,5 bis unter 0,4, A, B, Menü, LB, RB je einmal, ein Pad, das nicht verbunden ist, steuert nichts; die maskierten Pads ohne ihre Drücke |
| `render` | ohne GPU: **„Automatisch“** (Welle 4): jede Klasse auf beiden Stufen (High auf Voll 4 × 2048 bei 100 %, auf Basis 2 × 1024; Medium 2 × 1024 bei 100 %; Low und Software 2 × 1024 bei 75 %), was der Spieler wählt, bleibt (auch nur eines von beiden), die GPUs der Messungen mit ihren Namen (RTX und T500 das volle Bild, HD 610 und UHD 615 2 × 1024 bei 75 %), `scale=0` durch die Datei, eine ältere mit 100 behält 100; jede Ecke jeder der vier Waffen durch ihre Linse auf neun Formaten von 9:21 bis 32:9, in Ruhe, mit Rückstoß, gesenkt und wippend – ganz rechts unter dem Fadenkreuz, ein Quadrat von 0,15 Bildschirmhöhen um es frei, in Ruhe links von der Munitionsanzeige; der Rückstoß hebt die Mündung; eine weggesteckte Waffe liegt auf jedem Format unter dem Fenster; die eigene Leuchtspur beginnt auf dem Bild an der Mündung (Sichtfeld 70–120°). Mit GPU das Bild offscreen aus fester Kamera: dasselbe Bild zweimal gleich, Himmel oben, der Hof unten bunt, sechs Figuren ändern die Mitte, jede Waffe nur im Viertel unten rechts und nicht um das Fadenkreuz (16:9, 4:3, 21:9, schmal), Partikel, ein Geschoss, seine Spur und eine Explosion zeigen sich, die vier Waffen sehen in der Hand verschieden aus (kein Bezugsbild); jede Wahl der Seite Grafik ändert das Bild wie erwartet und zurück auf dieselben Pixel, „Automatisch“ gibt dieselben Pixel wie dieselbe Wahl von Hand (die Klasse der GPU des Tests); in schmalen Fenstern die Munitionsanzeige über der Waffe; eine Figur des roten Teams ist röter als eine des blauen (die Jacke wechselt an denselben Instanzen); eine andere Karte ändert das Bild, die erste wieder gibt ihre Pixel |

Ergebnisse des Blockierens (Welle 3, 2026-12-04; Windows, dieselben Zahlen unter Linux in WSL und in Node): **Vorhersage** an einer
stehenden Figur, 12 s auf klarer Leitung, 466 Ticks in Berührung: 1432 erste Vorhersagen verglichen, 0 verschieden, 0
Korrekturen. Zwei Clients, die 12 s lang immer wieder aufeinander zulaufen: klar 316 von 1432 ersten Vorhersagen
verschieden, 119 Korrekturen (298 je Minute und Client; Fehler im Mittel 60 mm, höchstens 301 mm), 92 Ticks in
Berührung; typisch 317 von 1430, 90 Korrekturen (225 je Minute), 71 mm im Mittel, höchstens 300 mm; jede geglättet (das
gezeichnete Bild bewegte sich dabei nicht), keine sprang. Dieselben Läufe ohne Blockieren (Raum und Vorhersage): 0
verschieden, 0 Korrekturen. Die Gruppen `netsim` und `round` zählten nach dem Blockieren dieselben Vorhersagen wie davor:
klar 1423 verglichen, 0 verschieden, 0 Korrekturen (keine neben einer anderen Figur); typisch 10 s 11 Korrekturen (16,5
je Minute und Client, größter Fehler 3 mm), wie vorher; mit Schießen, typisch 15 s, 11 Korrekturen (vorher 16, eine
andere Partie); alle Waffen klar 2863, 0, 0; die Runden über die Leitung 5381 verglichen, auf der Werft 0 verschieden,
auf den Gassen 1 (neben einer anderen Figur: zwei laufen 30 Ticks nach dem Beginn einer Runde mit 69 mm Abstand
aneinander vorbei, der Client sah die andere noch dort, wo sie war) und dazu eine Korrektur, sonst je Client genau eine je
Beginn. **Bots** (16, zwei Minuten je Karte, Seed 11; 2-s-Fenster, in denen ein lebender Bot sich weniger als 1 m bewegte,
von 944): Werft 37 (ohne Blockieren 38), Gassen 23 (21), Steinbruch 28 (36); in keinem davon berührte er eine andere Figur
am Ende des Fensters. Sie hängen also nicht aneinander fest; wer festhängt, springt und nimmt einen anderen Wegpunkt wie
bisher. Abschüsse 306, 276, 323 (ohne 309, 291, 319); die kleinste Lücke zwischen zwei Figuren 0,2 mm. **Drei Brüche**
(gebaut, gesehen, zurückgenommen): die Kapseln in keiner Ebene (kein Blockieren) – 21 der 33 Prüfungen von `block` und die
Prüfung „nie ineinander“ von `move` schlagen an; ohne die Regel für Köpfe – 13 (die Figur steht 85 Ticks auf dem Kopf,
springt von ihm, und im versperrten Gang läuft sie über die beiden hinweg); ohne das Herausgehen nach der Rundung – 2 (die
zwei im Gang werden geschoben, an der stehenden Figur 12 erste Vorhersagen verschieden und 2 Korrekturen).

Ergebnisse der Karten (Welle 2a, 2026-12-03, Windows): Die drei Karten bestehen alle Prüfungen der Gruppe `map` (850). Der
nächste Startplatz des Gegners liegt im Mittel 31,63 m (Werft), 41,88 m (Gassen) und 67,98 m (Steinbruch) entfernt, für Rot
und Blau gleich (gespiegelt oder gedreht), mindestens 20,0, 39,1 und 63,5 m. 8 Bots 30 s: Werft 256 Schüsse und 38 Abschüsse,
Gassen 157 und 24, Steinbruch 189 und 37; jeder Bot kam mindestens 22,7, 19,1 und 26,1 m von einem
Startplatz weg, keiner in der Karte, keiner ohne Boden, keiner fiel hinaus. 16 Bots 2 Minuten (nicht in den Tests): 2-s-Fenster,
in denen ein lebender Bot sich weniger als 1 m bewegte (Kampf und Hängen zusammen), Werft 6, Gassen 8, Steinbruch 5 von 960.
**Jede neue Prüfung wurde einmal gegen einen Bruch ihrer Regel gestellt** (18 Brüche an der Werft, einer nach dem
anderen gebaut, nicht eingecheckt): ein Startplatz in der Mauer, einer 1 m in der Luft, zwei 2 m auseinander, ein blauer
unter den roten, nur fünf rote, alle blauen in einer Reihe (unfair), zwei Gegner 17 m auseinander, ein Wegpunkt ohne
Verbindung, einer 1 m in der Luft, ein Loch von 5 × 5 m im Boden (gebacken), die Mauern weg, nur die Sperre weg, ein Marker
`wge`, jeder Startplatz in einem Käfig (die Bots kommen nicht weg und beenden niemanden), ein Byte zu viel, eine Ecke 1 mm
höher; dazu eine Figur mitten in der Plattform (die Prüfung „in der Karte“ findet sie) und ein zweiter Lauf mit anderem
Seed (die Prüfung „zweimal gleich“ findet ihn). Alle werden gefunden. Dabei fiel ein Fehler des Tests selbst auf: Die
ersten Startplätze der Bots kamen nicht als Ereignis an (der Raum setzt sie, bevor er Ereignisse sammelt), ein Bot, der in
10 s nie starb, zählte nicht.

Ergebnisse mit den vier Waffen (2026-12-03, Windows): Klar: 1423 erste Vorhersagen verglichen, 0 verschieden, 0 Korrekturen.
Typisch 10 s: 11 Korrekturen (16,5 je Minute und Client), größter Fehler 21 mm, alle geglättet. Verlassen: 21 ms. Mit Schießen,
typisch 15 s: 134 Schüsse (97 Funkenwerfer, 9 Streuer, 17 Werfer, 11 Präzisionsgewehr), 89 Treffer, 12 Abschüsse, 16 Explosionen,
Schnappschüsse bis 390 Bytes. Alle Waffen auf klarer Leitung: 2863 erste Vorhersagen, 0 verschieden, 0 Korrekturen, bei 98 Schüssen,
42 Wechseln und 18 Nachladen; alle 14 Geschosse Feld für Feld wie vorhergesagt. Geschosse gegen die Kugelverfolgung: 264 trafen
dort, wo sie es sagt (auf 2,9 mm), 36 flogen frei; gegen bewegte Kapseln 1685 Treffer und 1071 Fehlschüsse gleich. 16 Bots eine Minute:
992 Schüsse (772, 85, 93, 42), 168 Abschüsse (111, 27, 15, 15), keiner durch die eigene Explosion; sie treffen im Mittel auf 6,5 m
mit dem Streuer, 11,5 m mit dem Funkenwerfer, 20,1 m mit dem Präzisionsgewehr. **Jede neue Prüfung wurde einmal gegen einen Bruch
ihrer Regel gestellt** (23 Brüche, einer nach dem anderen gebaut: zwei Zehntel statt einem, ein Wechsel, der das Abklingen löscht,
kein Abfahren des Wegs, eine Explosion durch Wände, sieben Kugeln, ein Takt mehr Abklingen beim Server, der Rückstoß nach unten, …):
Alle werden gefunden; „sieben Kugeln“ erst, seit der Streuer auch auf 2,5 m geprüft wird.

Ergebnisse der Teams und Runden (2026-12-03, Windows): Über die Leitung 5381 erste Vorhersagen verglichen, 0 verschieden,
12 Korrekturen bei 4 Clients und 3 Beginnen einer Runde (je Client eine je Beginn), keine im Ende einer Runde. 16 Bots
im Team eine Minute: 49 290 Ziele (Bot und Tick), keines ein Teamkamerad; 580 Schüsse, 577 davon innerhalb von 12° eines
Gegners, keiner nur auf einen Teamkameraden. Die Teams durch 272 Beitritte (223 in einen vollen Raum) und 260 Abgänge immer gleich
groß. Schaden in Zehnteln am anderen Team 180, 450 (fünf Kugeln), 700, 700, am Teamkameraden 0. Startplätze: 38 Rückkehrer von
Rot alle auf roten, 33 von Blau auf blauen; ohne blaue Startplätze kam Blau 46-mal auf einem ohne Team und 2-mal auf einem
roten zurück. **Jede neue Prüfung wurde einmal gegen einen Bruch ihrer Regel gestellt** (29 Brüche, einer nach dem
anderen gebaut: die 20 als 21, die 40 als 41, Punkte nur für Rot, das Zeitende einen Tick später, kein Stillstand bei
gedrückten Knöpfen, Schaden im Ende einer Runde, die Tode nicht auf 0, niemand neu gesetzt, ins Team mit weniger Figuren
ohne den Blick auf die Spieler, der Bot des Teams mit mehr Spielern macht Platz, kein Wechsel eines Bots, Schüsse nicht
durch Teamkameraden, Schaden an Teamkameraden, Geschosse nicht durch Teamkameraden, Bots zielen auf Teamkameraden,
Startplätze des anderen Teams, auf dem eines Teamkameraden, die Wahl von jedem, eine unbekannte Karte, die Wahl nach dem
Einrichten, keine Entität des Raums beim Client, kein Kartenwechsel beim Client, kein Stillstand beim Client, der
Stillstand einen Tick später, das Team nicht im Feld, die Wahl nicht aus der Datei, keine Jacke des Teams, kein
Kartenwechsel im Bild, das blaue Team in der HUD als keins): Alle werden gefunden; drei erst, seit ihre Prüfung
strenger ist (der Bot des Teams mit weniger Spielern, der Startplatz eines Teamkameraden, der Wechsel der Karte beim
Client: die zweite Karte liegt dafür 1 m höher), und der Schaden an Teamkameraden in einer Explosion erst, seit ihn nur
noch eine Stelle verhindert (`hurt`).

Ergebnisse der Wege und der Schwierigkeit (Welle 3, 2026-12-04, Windows): die Zahlen unter [Bots](#gemessen); `--check`
57 609 von 57 609. 8 Bots 30 s: Werft 235 Schüsse und 31 Abschüsse, Gassen 191 und 30, Steinbruch 244 und 35 (vorher 256 und
38, 157 und 24, 189 und 37); 16 Bots eine Minute: 986 Schüsse (722, 114, 104, 46), 162 Abschüsse (99, 37, 12, 14), Treffer im
Mittel auf 7,7 m mit dem Streuer, 11,0 m mit dem Funkenwerfer, 17,5 m mit dem Präzisionsgewehr. Das Duell mit Mittel gab
Bit für Bit die drei Prüfsummen der Bots vor Welle 3 (`da01e1d237fc685c`, `ce52ada4ae1dd72e`, `605c4d4034b70dc4`).
**Die neue Prüfung „ein Bot allein kommt über Treppe oder Rampe auf jeden hohen Ort“ wurde gegen einen Bruch gestellt**
(nicht eingecheckt): Ein Bot läuft geradeaus auf sein Ziel, statt den Weg entlang (`Nav::next` übergangen): 31
Prüfungen der Gruppe `map` schlagen an; ein Bot allein kommt nicht auf die Plattform, auf den Steg nur mit einem Anstieg
ohne Verbindung (er hing fest und sprang), auf Dachhäuser und Brücken der Gassen nicht oder springend; acht allein
erreichen die Plattform nie und steigen 26-mal ohne Verbindung. Dazu „Mittel kämpft wie bisher“: Ein Seitenschritt, der
um 1 % später wechselt (0,81 statt 0,8 s), ändert alle drei Prüfsummen des Duells. Beide Brüche sind wieder heraus.

Ergebnisse nach G7e Teil 2 (auf Windows, Linux, macOS und in Node dieselben Zahlen): Klar: 1423 erste Vorhersagen
verglichen, 0 verschieden, 0 Korrekturen. Typisch 10 s: 9 Korrekturen (13,5 je Minute und Client), größter Fehler 4 mm, alle
geglättet, die gezeichnete Figur bewegte sich dabei um 0,0 m; danach wieder jede Vorhersage exakt. Verlassen: 21 ms. Mit
Schießen, typisch 15 s: 159 Schüsse, 108 Treffer, 20 Abschüsse, Schnappschüsse bis 329 Bytes; 84 Abschüsse und 59 Treffer
als Ereignisse an 4 Clients, je einmal und in Reihenfolge. (Teil 1: 1424 verglichen, typisch 10 Korrekturen und 9 cm, mit
Schießen 165 / 101 / 17: die Marge von 3 Ticks des WebSocket-Clients ändert die Sitzung.) Lag-Ausgleich (unverändert):

| Umlauf | Sicht hinter dem Tick | Treffer mit Ausgleich | ohne |
| --- | --- | ---: | ---: |
| 50 ms | 191 ms | 100 % | 10 % |
| 100 ms | 232 ms | 100 % | 8 % |
| 150 ms | 291 ms | 100 % | 10 % |
| 200 ms | 332 ms (auf 300 gezogen) | 100 % | 8 % |
| 250 ms | 391 ms (auf 300 gezogen) | 23 % | 10 % |

Die Sicht liegt rund Umlauf + 140 ms hinter dem Tick (100 ms Interpolation, 2 Ticks Marge, das Alter des
Schnappschusses). Mit der Grenze von 300 ms trifft ein Schuss auf ein Ziel, das mit voller Geschwindigkeit seitlich
läuft, bis rund 200 ms Umlauf (die 30 ms darüber sind 27 cm, weniger als der Radius der Kapsel), bei 250 ms meist
nicht mehr (90 ms, 81 cm). Eine Frage an den Nutzer (unten).

## Prüfsummen

`game1 --sums` faltet: `map` (das Kollisionsnetz), `rays` (20 000 Strahlen), `move` (16 zufällige Figuren über 1200
Ticks, die einander blockieren), `match` (16 Bots eine Minute: jeder Zustand jedes Ticks, wie er im Schnappschuss steht), `net` (eine Sitzung
über die simulierte Leitung: 4 Bots auf dem Server, 3 Clients, einer über WebSocket, raues Wetter, dann klar; jede
erste Vorhersage jedes Clients, jeder Zustand des Servers, die Zähler der Clients am Ende); alle fünf auf der Werft. Seit
Welle 2a folgt für jede weitere Karte eine Zeile mit ihren `map` und `rays` (`game1 sums map 1 (Gassen): map=… rays=…`);
die fünf Schlüssel der ersten Zeile blieben.

| Ziel | Build | map | rays | move | match | net |
| --- | --- | --- | --- | --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung | `2eead625e3b8f4d5` | `8e9fd596fc6aed37` | `dda3bec67d2539ce` | `7e391d771ddd2eaf` | `00f4db8c6eb25df6` |
| Linux x86-64 (glibc) in WSL Ubuntu 24.04 | Entwicklung | gleich | gleich | gleich | gleich | gleich |
| macOS ARM64 (Mac mini M2), Rust 1.98.1 | Entwicklung (Welle 3 zusammengeführt, 2026-12-04; Welle 2 auch als Release) | gleich | gleich | gleich | gleich | gleich |
| Linux x86-64 (glibc), Fedora 44, Pentium G4560T, Rust 1.98.1 | Release (`f062f200`: Welle 2, 2026-12-04) | gleich | gleich | gleich wie Welle 2, Welle 3 nicht gemessen | gleich wie Welle 2, Welle 3 nicht gemessen | gleich wie Welle 2, Welle 3 nicht gemessen |
| WebAssembly in Node 22.17: einfach, SIMD, Threads (`tests/web.mjs`) | Entwicklung | gleich (alle drei) | gleich | gleich | gleich | gleich |

| Karte | map | rays | Linux (WSL) | Node (drei Bündel) | macOS (M2), Fedora |
| --- | --- | --- | --- | --- | --- |
| 1 Gassen | `6b51877ce2864666` | `e4c60f1bc88dde64` | gleich | gleich (alle drei) | gleich |
| 2 Steinbruch | `3b4d2d091dd93b03` | `a9e860b28eeb356a` | gleich | gleich (alle drei) | gleich |

**Welle 4 (2026-12-05) änderte keine Summe**: `lib/physics` bekam bewegte Plattformen und `World::set_shape`, Spiel 1 nimmt
beides nicht, und ohne fahrende Körper rechnet der Controller Bit für Bit wie vorher; die Nachzügler brauchten keine
Änderung. Alle fünf Summen und die Zeilen der Gassen und des Steinbruchs gleich unter Windows (Release), Linux in WSL
(Release) und auf dem Mac M2 (Release, Rust 1.98.1). `--check` mit den Nachzüglern und der Leitung über alle drei Karten:
57 677 von 57 677 (Windows); `build_rs.py test game1` und `test game1-server` unter Windows und Linux (WSL) bestanden.

Die Summen der Partie: 1004 Schüsse, 747 Treffer, 162 Abschüsse; die Sitzung faltet 6938 Werte (seit G7e Teil 2 auch jedes
Ereignis, das ein Client bekam).

**Welle 4, die Eingabe (2026-12-05: Gamepads, Vollbild, `web/loader.js`), änderte keine Summe**: Keine liest die Eingabe des
Fensters (die Clients der Sitzung spielt der Verstand der Bots). Gemessen gleich unter Windows (Entwicklung), Linux in WSL und
in Node (drei Bündel), alle fünf und die Zeilen der Gassen und des Steinbruchs. `--check` 57 736 von 57 736 unter Windows (dazu
die Gruppe `pad` mit 91 Prüfungen), unter Linux (WSL) bestanden; in Node `--test pad,menu` 206 von 206 in allen drei Bündeln
(die Gruppe `menu` dort ohne das Vollbild, das der Browser nicht speichert).

**Die automatische Grafik und der Klang auf dem Mac (Welle 4, 2026-12-05) änderten keine Summe**: Grafik und Klang berühren die
Simulation nicht. Alle fünf und die Zeilen der Gassen und des Steinbruchs gleich unter Windows, Linux (WSL), auf dem M2 und in Node
(drei Bündel); `--check` unter Windows 57 701 von 57 701 (die Gruppe `render` mit den Prüfungen von „Automatisch“: 1818), auf dem M2
`--test sound,render,menu` 2322 von 2322.

**Welle 3 (2026-12-04) änderte drei Summen**, aus zwei Gründen: Die Figuren blockieren einander (`move`, `match`, `net`), und
die Bots gehen Wege und haben eine Schwierigkeit (`match`, `net`). `map` und `rays` blieben (Karte und Strahlen kennen keine
Figuren, Wegpunkte sind Marker und keine Teile), auch die Zeilen der Gassen und des Steinbruchs. Jede Ursache für sich ist
auf ihrem eigenen Zweig gemessen; alle Werte gleich unter Windows, Linux (WSL) und in Node (drei Bündel):

| Summe | vorher (Welle 2) | nur Blockieren | nur die Bots | jetzt (beides) |
| --- | --- | --- | --- | --- |
| `move` | `eb96b2bbd70b92ad` | `dda3bec67d2539ce` | `eb96b2bbd70b92ad` | `dda3bec67d2539ce` |
| `match` | `34196c76851c90fb` | `cd462d0316e0d8c1` | `408c3c06524b1340` | `7e391d771ddd2eaf` |
| `net` | `e643c6c3e4bdd389` | `2e9db83e87190775` | `e17356354c388262` | `00f4db8c6eb25df6` |

- `move`: Die 16 zufälligen Figuren bewegen sich nach Id, jede unter den anderen (sie blockieren einander), und die zwei,
  die mehr sind als Startplätze, beginnen daneben statt in einer anderen.
- `match`: eine andere Partie. Die Bots blockieren einander, zwei der 16 beginnen neben einem besetzten Startplatz, und sie
  gehen andere Wege (Ziele, kürzeste Wege, Halten hoher Orte, einem Gegner nach; der Werfer prüft auch vom Auge nach dem
  Schritt); dazu in jedem Schnappschuss das 14. Feld der Entität des Raums (die Schwierigkeit). Schüsse, Treffer und
  Abschüsse: Welle 2 1062 / 834 / 171, nur Blockieren 1014 / 808 / 170, nur die Bots 986 / 741 / 162, beides 1004 / 747 / 162.
- `net`: dasselbe über die Leitung (4 Bots, 3 Clients): Server und Vorhersage blockieren, die Bots des Servers und die
  Clients mit dem Verstand der Bots gehen ihre Wege, die Entität des Raums hat 14 Felder, Protokoll 5. Gefaltet: 6927,
  6927, 6928 und 6938 Werte.

**Seit dem 23.12.2026** sind `move`, `match` und `net` neu, gleich unter Windows und Linux (WSL): `849d0073abe79ac4`, `aeaf7160a071fb1e`, `53e36c128df6c4d4` (983 Schüsse, 762 Treffer, 164 Abschüsse).
Die Physik wählt an flachen Kanten jetzt die richtige Seite eines Dreiecks ([PHYSICS.md](PHYSICS.md#die-seite-an-einer-flachen-kante-spiel-2-geländewelle)), und damit laufen Figuren an manchen Kanten
anders. `map` und `rays` blieben.

Die Bots ohne das 14. Feld (die Entität des Raums mit ihren 13 Feldern von Welle 2) gaben `match` `56666dd5c38b3700` und
`net` `8a504612e36bc834`, dieselbe Partie (986 / 741 / 162): Das 14. Feld ändert nur, was gefaltet wird. Den Kampf allein
prüft das Duell der Gruppe `match` (oben; ohne Blockieren, wie die Bots vorher): Mit Mittel gibt es Bit für Bit die Summen
vom Stand vor Welle 3.

**Welle 2 (2026-12-03) änderte alle fünf Summen**: die neue Werft (Welle 2a) alle fünf, weil alle fünf auf ihr spielen;
Teams und Runden (Welle 2b) dazu `match` und `net`:

| Summe | vorher (vier Waffen) | jetzt | warum |
| --- | --- | --- | --- |
| `map` | `296751e538edff1f` | `2eead625e3b8f4d5` | ein anderes Kollisionsnetz: die Container mit Schnitten, die Stützen mit Bögen statt der Pfeiler, die Sperre über den Mauern (1472 → 1960 Dreiecke) |
| `rays` | `864f3a7a354afce4` | `8e9fd596fc6aed37` | das neue Netz; dazu starten die Strahlen jetzt im Kasten der jeweiligen Karte (bis zu 160 m weit) statt auf dem festen Gitter der Werft, damit dieselbe Prüfsumme für jede Karte taugt |
| `move` | `8a89df95a0fa7684` | `eb96b2bbd70b92ad` | die zufälligen Figuren starten an den Startplätzen der Werft (jetzt 14 an anderen Orten und mit anderem Blick) und laufen gegen das neue Netz |
| `match` | `fb5bc56e7317b2fa` | `34196c76851c90fb` | eine andere Partie: andere Startplätze, 48 statt 33 Wegpunkte, die Bots laufen durch Container und unter dem Steg (1062 / 834 / 171, in der Minute endet keine Runde); dazu in jedem Schnappschuss die Entität des Raums |
| `net` | `3b932e55374c317b` | `e643c6c3e4bdd389` | dasselbe über die Leitung (Bots auf dem Server und die Clients mit dem Verstand der Bots); dazu die Entität des Raums in den Schnappschüssen und Protokoll 4 |

Jede Hälfte für sich: die Karten allein gaben `match` `8c2e7848128d48cf` und `net` `db16395f3f0011d3`; Teams und Runden
allein, noch auf der alten Werft, `58db12fff8a09a9e` und `7b8f7be948952f95`. Dort war es dieselbe Partie wie mit den vier
Waffen (992 / 768 / 168): ohne die Entität des Raums gefaltet gab sie die alte Summe `fb5bc56e7317b2fa` (einmal
nachgerechnet), und die Gruppe `netsim` zählte dieselben Vorhersagen, Korrekturen, Schüsse und Abschüsse wie vorher (nur
die Schnappschüsse waren bis zu 17 Bytes größer: 407 statt 390). `map`, `rays` und `move` ändern Teams und Runden nicht:
Der Stillstand ist ein Zeitplan der Eingaben, kein neuer Zustand der Bewegung.

**Die vier Waffen (2026-12-03) änderten drei Summen**, aus echten Gründen; `map` und `rays` blieben (an Karte und `lib/physics` hat
sich nichts geändert):

| Summe | Teil 1 (nach G7e Teil 2) | jetzt | warum |
| --- | --- | --- | --- |
| `move` | `3df4a4fc907f338d` | `8a89df95a0fa7684` | der Zustand hat ein Feld mehr und die Waffen sind anders gepackt; die zufälligen Eingaben wechseln jetzt auch die Waffe (die Bewegung selbst ist dieselbe) |
| `match` | `af3bbdb5e2f09a90` | `fb5bc56e7317b2fa` | eine andere Partie: vier Waffen, Geschosse, Bots, die sie wählen; 15 statt 14 Felder je Figur, Leben in Zehnteln, die Geschosse im Schnappschuss |
| `net` | `06883afe1ce5a42d` | `3b932e55374c317b` | dasselbe über die Leitung, dazu die Waffe im Ereignis jedes Abschusses und Protokoll 3 |

**G7e Teil 2 änderte zwei Summen**, aus echten Gründen: `match` von `d64fd476dd466992` zu `af3bbdb5e2f09a90`, weil das Feld
`F_INFO` keine Zähler mehr trägt (die Partie selbst ist dieselbe: 1492 / 1144 / 198); `net` von `834566b66cd092bc` zu
`06883afe1ce5a42d`: dasselbe Feld, die Ereignisse in den Schnappschüssen und gefaltet, die Marge von 3 Ticks des
WebSocket-Clients. `map`, `rays`, `move` blieben. Die damals neuen Werte gleich auf Windows, Linux (WSL), macOS (M2, macOS 27.2.1)
und in Node (drei Bündel).

| Ziel | `--check` | Skripte |
| --- | --- | --- |
| Windows x86-64 | `check.uis` bestanden (57 645 von 57 645 mit Welle 3: die Gruppe `block`, die Wege, die Schwierigkeit; Welle 2: 56 142; die vier Waffen: 54 136; Teil 1: 20 240) | `check`, `loopback`, `rounds`, `settings`, `shot` bestanden, `start` seit Welle 3; `game1-server --check` bestanden (sein Client wählt Team und Schwer) |
| Linux x86-64 (WSL) | `check.uis` bestanden (das Bild über llvmpipe) | `check`, `loopback`, `rounds`, `settings`, `shot` bestanden, `start` seit Welle 3; der Server statisch ohne libc, `--check` bestanden |
| macOS ARM64 (M2) | `--test map,move,block,match,round,netsim,lagcomp`: 55 379 von 55 379 (Welle 3; G7e Teil 2: 20 248 von 20 248) | nicht gemessen |
| Node (drei Bündel) | `--test map,move,block,match,round,netsim,lagcomp`: 55 379 von 55 379 (alle drei, mit Welle 3; Welle 2: 53 880; die vier Waffen: 52 541) | – |
| Chrome 157, Firefox 153 (headless) | `tests/browser.mjs` mit Welle 2 nicht gemessen (G7e Teil 2: bestanden) | – |

Ein echtes Fenster lief einmal (Windows, `gpu on` ohne Aktivierung, das Skript startet das Üben, geht, schießt,
pausiert): die Ansicht über die Swapchain, 13 dargestellte Bilder zurückgelesen, keins anders als der Framebuffer. Seit
Welle 3 liefen echte Fenster in ihrer eigenen Schleife unter Windows (gegen den Server), Linux (Iris Xe, HD 610) und macOS
(M2) und in Chrome und Firefox ([Messwerte](#messwerte)).

## Messwerte

`game1 --bench` im Release-Build, Windows, Ryzen 5 3600 mit RTX 2070 SUPER; der Rechner wurde von anderen Sitzungen
mitbenutzt, drei Läufe, die Spannen stehen da.

- **Das Bild offscreen in 1920 × 1080** mit 16 Figuren (176 Instanzen der Teile, 198 mit Karte und Waffe), die gehen,
  sich drehen und schießen (Mündungsfeuer, Leuchtspuren, Funken), der Waffe vor der Kamera, Schatten, FXAA: die GPU
  braucht im p50 **0,68–0,72 ms** je Bild (ein Lauf unter Last 3,4 ms); ein Bild für sich, CPU und GPU nacheinander,
  im p50 1,1 ms (unter Last 28 ms); mit zwei Bildern in Arbeit **396 Bilder/s** (unter Last 115–176). Das Ziel „über 144
  auf der RTX 2070 SUPER“ hält offscreen weit. Im Fenster liest seit G7b Teil 2 keine Zelle mit HUD das Bild mehr
  zurück (Schleier, GAMECORE.md).
- **Der Server, ein Raum mit 16 Bots** (niemand verbunden: Bots denken, bewegen, schießen; jeder zweite Tick ein
  Schnappschuss): p50 **139–143 µs** je Tick, Mittel 293–357 µs, p99 556–598 µs (Ausreißer bis 83 ms sind Lücken der
  Planung des geteilten Rechners), also 1,8–2,1 % eines Kerns bei 60 Hz.
- **Der Server mit 16 Clients** über die simulierte Leitung (typisches Wetter, sie schießen): `NetServer::step` p50
  **174–175 µs**, Mittel 266–414 µs.
- **Bandbreite je Spieler** (16 Clients, typisch): aufwärts **2,75 KB/s** in 60 Paketen/s (mit IPv4 und UDP 4,43 KB/s),
  abwärts **4,97 KB/s** in 30 Paketen/s (5,81 KB/s); Schnappschüsse bis 612 Bytes, keiner geschnitten.

**Mit den vier Waffen** (2026-12-03, `--bench` im **Entwicklungs-Build** auf demselben Rechner, Teil 1 im selben Build daneben
gemessen; der Rechner war stark belegt, die Zeiten schwanken, die Bytes nicht):

| | Teil 1 | vier Waffen |
| --- | --- | --- |
| größter Schnappschuss, 16 Clients, Geschosse im Flug | 612 Bytes | **733 Bytes** (Grenze 1200, keiner geschnitten) |
| abwärts je Client | 5,36 KB/s (6,20 mit IPv4 und UDP) | 6,20 KB/s (7,04) |
| aufwärts je Client | 3,60 KB/s (5,28) | 3,64 KB/s (5,32) |
| Bild 1920 × 1080, 16 Figuren | 198 Instanzen, GPU p50 0,71 ms | 258 Instanzen mit 8 Geschossen und Explosionen, GPU p50 0,72 ms |
| ein Raum mit 16 Bots, ein Tick p50 | 148 µs | 168 µs |

Woher die 0,84 KB/s kommen (16 Bots, je Schnappschuss gemessen): Die drei Felder der Waffen (Flags, `gun`, `mags`) kosten zusammen
rund 18 von 97 Bytes, die Geschosse rund 2 (122 in einer Minute, je rund 20 Bytes beim Start); der größte Teil ist die andere
Partie: weniger Abschüsse, also mehr Figuren, die sich bewegen, und mehr Wechsel der Richtung.

**Die drei Karten** (`game1 --bench-maps`, Welle 2a, Entwicklungs-Build, dieselbe Szene wie das Bild oben auf jeder Karte:
1920 × 1080, 16 Figuren, Schüsse, acht Geschosse, die Kamera über dem Südrand mit Blick nach Norden; zwei Läufe):

| Karte | Dreiecke gezeichnet | Kollision | GPU, p50 | ein Bild für sich, p50 |
| --- | ---: | ---: | ---: | ---: |
| Werft | 2288 | 1960 | 0,63 ms | 0,89–0,96 ms |
| Gassen | 4306 | 2930 | 0,84 ms | 1,10–1,15 ms |
| Steinbruch | 2916 | 2328 | 0,76 ms | 1,03 ms |

Jede bleibt unter 6000 gezeichneten Dreiecken (die Grenze für schwache GPUs wie HD 610 und UHD 615); Gassen kostet auf der
RTX 2070 SUPER ein Drittel mehr GPU-Zeit als die Werft (mehr Wände im Bild). Die HD 610, die Iris Xe, die T500 und der M2
stehen [unten](#auf-anderen-rechnern-welle-3); die UHD 615 ist nicht gemessen.
**Teams und Runden** (2026-12-03, Gruppe `round`; die Bytes hängen nicht am Rechner): 16 Bots eine Minute, ein Schnappschuss alle 2
Ticks, nur die Entitäten, gegen den vorigen; „vorher“ ist dieselbe Partie ohne die Entität des Raums und ohne das Team im
Feld der Figur, also das, was die Schnappschüsse vor den Runden trugen:

| | im Mittel | höchstens | voller Stand (ein Beitritt) |
| --- | ---: | ---: | ---: |
| jeder gegen jeden, vorher | 128,2 Bytes | 255 | 924 |
| jeder gegen jeden | 128,2 | 255 | 940 |
| Team, vorher | 119,9 | 546 | 897 |
| Team | 120,1 | 565 | 924 |

Eine Sitzung mit 12 Bots und 4 Clients (typisches Wetter, sie schießen, 10 s): Schnappschüsse bis 809 Bytes (jeder gegen jeden)
und 816 (Team), im Mittel 207 und 217. Die Entität des Raums kostet im vollen Stand 16 Bytes und danach fast
nichts; das Team im Feld der Figur kostet nur im vollen Stand (es ändert sich nicht).

### Auf anderen Rechnern (Welle 3)

2026-12-04, **Release-Builds** auf jedem Rechner selbst gebaut, Code von `f062f200` (das Spiel und alles Gezeichnete);
`game1 --bench` und `--bench-maps` offscreen in 1920 × 1080, die Szene von oben (16 Figuren, Schüsse, acht Geschosse,
Explosionen). Die Teile der GPU-Zeit, die zwei Fälle „Schatten niedrig, 75 %“ / „Schatten aus, 75 %“ und `--bench-maps`
mit „Schatten niedrig, 75 %“ kamen mit `d96e3a10` dazu, das nur die Messung erweitert (die Zahlen davor und danach
gleich). Jede Zelle ist die Spanne über die Läufe (HD 610: sechs, Iris Xe: drei, T500: zwei, M2: fünf); „GPU“ ist p50 der
Zeitstempel der Szene (ohne den Durchgang, der ein kleineres Bild streckt), „Bild“ p50 eines Bildes für sich (CPU und GPU
nacheinander, gewartet). Die Geräte meldeten alle Stufe **Voll**, „Schatten automatisch“ ist dort also „hoch“ (4 × 2048).

| | Intel HD 610 | Intel Iris Xe | NVIDIA T500 | Apple M2 |
| --- | --- | --- | --- | --- |
| Rechner | Fedora 44 KDE, Pentium G4560T, Mesa (Vulkan 1.4.354) | ThinkPad P14s, Kubuntu 26.04, i7-1165G7, Mesa 26.0.8 | derselbe ThinkPad (`jfgui_GPU_ADAPTER=NVIDIA`) | Mac mini, macOS 27.2, Metal |
| Bild, 16 Figuren: GPU / Bild | 18,54–18,62 / 20,38–20,62 ms | 6,76–6,84 / 8,00–8,09 ms | 2,18 / 2,94–2,98 ms | – (Metal ohne Zeitstempel) / 2,82–2,90 ms |
| zwei Bilder in Arbeit | 53–54 Bilder/s | 142–144 | 429–432 | 501–520 |
| GPU: Schatten (Tiefe) · Hauptdurchgang · danach (FXAA, Partikel) | 3,3 · 10,7 · 4,5 ms | 3,9–4,0 · 2,2 · 0,6 | 1,1 · 0,5 · 0,5 | – |
| Schatten niedrig / aus | 14,6 / 10,8–10,9 ms | 4,0 / 3,8–4,0 | 1,2 / 0,9 | |
| ohne FXAA | 15,8 ms | 6,5 | 1,9 | |
| Auflösung 75 / 67 / 50 % | 12,8 / 11,2–11,3 / 8,4 ms | 5,8 / 5,5 / 5,0 | 1,8 / 1,8 / 1,6 | |
| Schatten niedrig, 75 % (Bild) | 9,2 (11,7–11,9) ms | 3,9–4,0 (5,3–5,4) | 0,8 (1,6) | (2,2–5,0) |
| Schatten aus, 75 % (Bild) | 6,7 (9,1–9,2) ms | 3,5 (4,9–5,0) | 0,6 (1,3) | (2,0–4,1) |
| Werft · Gassen · Steinbruch, GPU | 18,5–18,7 · 27,8–27,9 · 22,5–22,6 ms | 6,8–6,9 · 9,9 · 8,3 | 2,2 · 3,1 · 2,8 | Bild 2,9 · 3,0–3,1 · 3,2–3,3 |
| dasselbe mit Schatten niedrig, 75 % | 9,1 · 13,5–13,6 · 10,6 ms | 3,8–3,9 · 4,0 · 3,9 | 0,8 · 1,1–1,2 · 1,0 | Bild 2,2 · 2,3–2,4 · 2,3–2,4 |
| Gassen: Schatten · Hauptdurchgang | 4,5 · 19,0 ms | 5,4 · 3,8 | 1,6 · 0,9 | – |
| ein Raum mit 16 Bots, ein Tick p50 (Mittel) | 127–129 µs (132–134) | 64 (66) | 64 (66) | 62–65 (64–70) |
| 16 Clients, `NetServer::step` p50 | 168–171 µs | 80–81 | 81–82 | 80–82 |

Auf dem M2 gibt es keine Zeitstempel der GPU (0 je Bild), nur gewartete Bilder; die Fälle der Seite „Grafik“ lagen dort je
Lauf entweder bei 2,1–2,9 ms oder bei 4,3–6,0 ms (der Takt der GPU, wenn auf jedes Bild gewartet wird), sie taugen nicht zum
Vergleich. Die Bytes sind auf jedem Rechner dieselben (eine Simulation): je Client hinauf 3,63 KB/s (5,31 mit IPv4 und UDP),
herunter 6,04 KB/s (6,88), Schnappschüsse bis 750 Bytes (mit den Karten und Runden von Welle 2; vorher 733).

**In einem echten Fenster** (`game1 --agent --stats --mute`, das Üben auf der Werft mit sieben Bots, niemand spielt: ohne
den Lock steht das Pausenmenü über dem laufenden Spiel; das Fenster in seiner eigenen Schleife, gefahren über seinen
Agenten-Zugang; je 30–45 s, die Zeilen von `--stats` alle 10 s; Code von `6f2e239b`, auf dem M2 von `d96e3a10`):

| Rechner, Fenster | Bilder/s | Abstand p50 / p99 / größter |
| --- | ---: | --- |
| Iris Xe, 1920 × 1080, Wayland eines unsichtbaren `mutter --headless` (virtueller Monitor 60 Hz) | 60,0 | 16,7 / 18,1–19,9 / 20,5–26,7 ms |
| HD 610, 1920 × 1080, unsichtbares `kwin_wayland --virtual` (60 Hz), Werft, Vorgaben | 47,7–50,0 | 19,0–20,5 / 29,4–31,5 / 37–44 ms |
| HD 610, dasselbe mit Schatten niedrig, 75 % | 59,8–60,1 | 16,6–16,7 / 22,1–26,3 / 33–43 ms |
| HD 610, Gassen, Vorgaben | 36,2–43,7 | 22,5–26,1 / 30,8–40,1 / 39–51 ms |
| HD 610, Gassen, Schatten niedrig, 75 % | 58,1–59,4 | 16,7–16,9 / 24,6–28,8 / 33–38 ms |
| M2, 1280 × 720 (macOS, über `tools/apple.py gui`; die GPU-Ausgabe der UI ist dort aus, die Ansicht wird zurückgelesen) | 183,9–185,7 | 5,4 / 5,8–6,7 / 6,0–13,4 ms |

Mit `jfgui_GPU_PRESENT=mailbox` blieb die Iris Xe bei 60 (die UI zeichnet nach dem Rückruf des Compositors). Was nicht
taugt: über X11 (Xwayland) im selben `mutter --headless` kamen 10 Bilder/s, ein Fenster eines Skripts (`gpu on fast`, KDE
unter Fedora) 3–4: Beides sagt etwas über den Weg, nicht über das Spiel. Ein Fenster auf dem eigenen Bildschirm des
ThinkPads lief nicht (dort arbeitet der Nutzer).

**Gegen die Ziele.** „Mindestens 60 Bilder/s in 1080p auf der Iris Xe“ (GAME.md) **hält**: offscreen 142–144 Bilder/s auf
der Werft, auf Gassen (der teuersten Karte) ein Bild in 11,1 ms; im Fenster 1080p durchgehend 60. Die Grenze von 6000
gezeichneten Dreiecken für HD 610 und UHD 615 hält jede Karte (2288, 4306, 2916). Für die HD 610 nennt GAME.md keine
Bildrate; mit den Vorgaben schafft sie in 1080p 47–50 Bilder/s auf der Werft und 36–44 auf Gassen, mit „Schatten
niedrig“ und 75 % auf allen drei Karten rund 60. Der M2 und die T500 liegen weit darüber.

**Wohin die Zeit geht** (HD 610, Werft, 1080p, 18,6 ms GPU und rund 2 ms CPU und Warten): der Hauptdurchgang 10,7 ms, die
Tiefendurchgänge der vier Kaskaden 3,3 ms, danach FXAA und Partikel 4,5 ms (FXAA allein 2,9). „Schatten aus“ spart 7,8 ms,
mehr als die Tiefendurchgänge: der Rest ist das Lesen der Schattenkarten im Hauptdurchgang. 75 % sparen 5,9 ms GPU, das
Strecken kostet rund 0,8 ms (der Abstand von Bild zu GPU wächst von 1,9 auf 2,7 ms). Auf Gassen ist der Hauptdurchgang
19,0 ms: viele Wände und Fassaden (Füllrate). Auf der Iris Xe sind die Schatten mehr als die Hälfte (3,9 von 6,8 ms, auf
Gassen 5,4 von 9,9), FXAA nur 0,3 ms. Die CPU ist nirgends der Engpass (ein Bild ohne GPU-Zeit 1–2 ms, der Server unter
1 % eines Kerns, auch auf dem Pentium).

**Vorschläge** (nicht gebaut, keine Änderung am Bild in dieser Welle):

- **„Schatten automatisch“ nach der Art der GPU, nicht nur nach der Stufe des Geräts**: Die HD 610 und die Iris Xe melden
  Stufe Voll und bekommen damit 4 × 2048, das Teuerste. Auf integrierten GPUs „niedrig“ (2 × 1024) spart auf der Iris Xe
  2,8 ms (40 %), auf der HD 610 4,1 ms. Das ginge in Spiel 1 (`ShadowMode::Auto` wählt heute `Shadows::for_level`) oder in
  `render3d` für alle (`for_level` mit der Art des Adapters); das Zweite ist eine Änderung in `lib/`.
- **Auflösung 75 % als Vorgabe auf schwachen GPUs** (oder eine, die sich nach der gemessenen Bildzeit richtet): Auf der HD
  610 macht erst „Schatten niedrig, 75 %“ jede Karte in 1080p flüssig.
- **Gassen** ist auf der HD 610 die teuerste Karte (Hauptdurchgang 19 ms gegen 10,7 auf der Werft); soll sie dort mit den
  Vorgaben 60 erreichen, lohnt ein Blick auf die nur gezeichneten Teile (Fensterkästen, dunkle Innenflächen) und die
  Überdeckung, gemessen mit `--bench-maps`.
- **FXAA** kostet auf der HD 610 in 1080p 2,9 ms, auf der Iris Xe und der T500 0,3: auf der schwächsten Stufe aus.

### Schwache GPUs (Welle 4)

2026-12-05. Vom Nutzer angenommen (der Vorschlag oben): **„Schatten automatisch“ nach der Art der GPU** (integrierte bekommen
2 × 1024 statt 4 × 2048) **und 75 % als Vorgabe auf den schwächsten**, in `render3d`, damit spätere Spiele es auch haben:
`render3d::Quality` ([RENDER3D.md](RENDER3D.md#qualität-nach-der-gpu-g7h)) sortiert eine GPU nach Art, Hersteller und Namen in
eine Klasse; Spiel 1 nimmt deren Schatten und Auflösung für „Automatisch“ (seit dieser Welle auch die Vorgabe der Auflösung,
[Einstellungen](#einstellungen)). Gemessen wie in Welle 3: Release-Builds von `eb0ebda4` (Windows und Linux hier gebaut, die
Linux-Fassung in WSL und auf die Rechner kopiert; der M2 selbst gebaut, `ee593906`, dasselbe Bild), `game1 --bench` (zwei Läufe)
und `--bench-maps` offscreen in 1920 × 1080; dazu ein echtes Fenster je Fall wie in Welle 3 (`game1 --agent --stats --mute
--size 1920x1080` im unsichtbaren Compositor, das Üben, 50 s; die Zeile von `--stats` nennt seit dieser Welle die Klasse und
das Bild, das die Ansicht wirklich bekam).

| Rechner | GPU | Klasse | „Automatisch“ | bis Welle 3 |
| --- | --- | --- | --- | --- |
| Windows (Ryzen 5 3600) | RTX 2070 SUPER | `High` | 4 × 2048, 100 % | dasselbe |
| ThinkPad | NVIDIA T500 | `High` | 4 × 2048, 100 % | dasselbe |
| ThinkPad | Iris Xe („Intel(R) Iris(R) Xe Graphics (TGL GT2)“) | `Medium` | 2 × 1024, 100 % | 4 × 2048, 100 % |
| Mac mini | Apple M2 | `Medium` | 2 × 1024, 100 % | 4 × 2048, 100 % |
| Fedora | HD 610 („Intel(R) HD Graphics 610 (KBL GT1)“) | `Low` | 2 × 1024, 75 % | 4 × 2048, 100 % |
| Surface Go 3 | UHD 615 | `Low` (nach dem Namen, den Intels Treiber unter Windows nennt) | 2 × 1024, 75 % | 4 × 2048, 100 % |
| WSL | llvmpipe | `Software` | 2 × 1024, 75 % | 4 × 2048, 100 % |

**Vorher und nachher** (vorher: die Vorgaben bis Welle 3, also 4 × 2048 bei 100 %, auf jedem Gerät der Stufe Voll; „GPU“ p50
der Zeitstempel der Szene, „Bild“ p50 eines Bildes für sich, gewartet; der M2 hat keine Zeitstempel):

| | HD 610 | Iris Xe | T500 | M2 | RTX 2070 SUPER |
| --- | --- | --- | --- | --- | --- |
| Werft, GPU vorher → nachher | 18,59–18,72 → **9,16–9,17 ms** | 8,69–8,88 (Welle 3: 6,76–6,84) → **4,34–4,59** | 2,30 → 2,29–2,30 (gleich) | – | 0,62 → 0,62 (gleich) |
| Werft, Bild vorher → nachher | 20,4–20,6 → **11,70–11,75 ms** | 9,5 → 5,1–5,3 | 2,58 → 2,62 | 2,88 → 2,46–2,47 | 0,89 → (gleich) |
| Gassen, GPU vorher → nachher | 27,84 → **13,57 ms** | 12,22 → 5,04 | 3,32 (gleich) | Bild 3,08 → 2,63 | 0,83 (gleich) |
| Steinbruch, GPU vorher → nachher | 22,55 → **10,62 ms** | 10,75 → 3,90 | 2,88 (gleich) | Bild 3,18 → 2,62 | 0,76 (gleich) |
| Fenster 1080p, Werft | 47,7–50,0 → **59,9–60,0 Bilder/s** (Abstand p50 16,6–16,7, p99 19,9–22,9 ms) | 60,0 → 59,9–60,0 in den ersten 30 s, dann 54,8 und 49,9 (Last anderer Prozesse, unten) | – | – | – |
| Fenster 1080p, Gassen | 36,2–43,7 → **58,8–59,8 Bilder/s** (p50 16,6–16,8, p99 24,0–29,3 ms) | – | – | – | – |

- **Die HD 610 erreicht jetzt in 1080p rund 60 Bilder/s mit den Vorgaben**, auf der Werft und auf Gassen, der teuersten Karte;
  offscreen braucht der Steinbruch 10,6 ms GPU, auch er bleibt unter 16,7. Die Zahlen „vorher“ sind dieselben wie in Welle 3
  (18,54–18,62 ms), die Zahlen „nachher“ dieselben wie dort mit „Schatten niedrig, 75 %“ von Hand (9,2 ms, im Fenster
  59,8–60,1 und 58,1–59,4): Die automatische Wahl ist genau diese.
- **Die UHD 615 ist nicht gemessen**: Das Surface Go 3 antwortete am 2026-12-05 auf Ping, aber nicht auf SSH (Port 22, Zeitüberschreitung),
  und Fenster dort hätten auf dem Bildschirm des Nutzers gelegen. Sie bekommt dieselbe Wahl wie die HD 610 (dieselbe Generation
  9.5, doppelt so viele Ausführungseinheiten, aber 5 W); ob sie damit 60 erreicht, sagt erst eine Messung.
- **Die Iris Xe** bleibt bei 60 und braucht jetzt die Hälfte der GPU-Zeit (die Schatten waren mehr als die Hälfte). Auf dem ThinkPad
  liefen während dieser Messungen andere Prozesse mit voller Last (Last 7 bis 9 auf 8 Threads): Der erste Lauf maß 24,9 ms für das
  volle Bild, der zweite 8,7 ms, Welle 3 6,8 ms; im Fenster fiel die Bildrate in den letzten 20 s auf 50 bis 55. Die Werte der Iris Xe
  sind darum nur ein Hinweis, die von Welle 3 für das volle Bild die verlässlicheren.
- **Der M2** zeichnet mit 2 × 1024 auf allen Karten 0,4 bis 0,6 ms schneller (er hatte es nicht nötig, [Frage](#fragen-an-den-nutzer));
  der Mac war dabei von einem anderen Bau belegt (Last 4 bis 10). **T500 und RTX 2070 SUPER** bleiben beim vollen Bild.

### Der Browser im echten Fenster gegen den Server (Welle 3)

2026-12-04 auf dem Windows-Rechner (Ryzen 5 3600, RTX 2070 SUPER, Bildschirme mit 165 Hz), Release-Builds von `6f2e239b`:
`game1-server --web --bots 16 --log` auf 127.0.0.1 (volle Räume: ein Spieler nimmt den Platz eines Bots), dazu als Clients
das installierte **Chrome 158** und das installierte **Firefox 161** (über WebDriver BiDi) in echten Fenstern von 960 × 1000
und **`game1` für Windows** in seiner eigenen Schleife in einem Fenster von 960 × 540, alle mit `--stats`, ohne Ton
([`tests/browser_window.mjs`](../apps/game1/tests/browser_window.mjs), von Hand, nicht in der Suite). Chrome erstellt den Raum
mit Karte und Spielart über das Startmenü, Firefox und der Desktop treten mit dem Code bei. Beide Browser zeichnen über
WebGPU (Stufe Basis, die Seite mit `?agent=1&gpu=1`; das Bild im Fenster zeigt Karte, Figuren, HUD und Pausenmenü), keiner
ist über `crossOriginIsolated` (der Server schickt die Köpfe dafür nicht, also das Bündel ohne Threads). Der Rechner war
dabei zu 100 % ausgelastet (andere Sitzungen bauten und testeten).

Runde 1, **Team auf Gassen** (16 Figuren, 2,5 min, eine Runde bis 40 Abschüsse und der Beginn der nächsten bei allen drei):

| Client | Bilder/s (Seite: rAF) | Bilder/s der Ansicht, Abstand p50 / p99 | Umlauf | Schnappschüsse | verglichen, Korrekturen |
| --- | --- | --- | --- | --- | --- |
| Chrome 158, WebSocket | 162–165 (rAF p99 6,3–6,4 ms) | 101–155, 6,1–6,5 / 15–43 ms (ein Bild aufzeichnen 0,8 ms CPU) | 9–21 ms | 30/s, im Mittel 117–133 Bytes | 4571, 6 (4 über 1 m: Tod, Beginn der Runde) |
| Firefox 161, WebSocket | 154–163 (rAF p99 12–24 ms) | 54–140, 6,0–8,0 / 23–161 ms (1,3–1,8 ms CPU) | 14–24 ms (einmal 80) | 30/s, 115–126 Bytes | 4225, 3 (2 über 1 m) |
| `game1` Windows, UDP | – | 93–193, 5,1–5,9 / 6,8–51 ms | 3–13 ms | 30/s, 113–120 Bytes | 3600, 6 (3 über 1 m) |

Keiner bekam einen kaputten oder einen Schnappschuss ohne Basis; der größte Schnappschuss des Servers hatte 949 Bytes (Grenze
1200). Runde 2, **jeder gegen jeden auf der Werft** (ein neuer Raum), fiel in eine Zeit, in der der Rechner überlastet war:
Die Schleife des Servers stand bis 1,4 s, der Umlauf lag bei 0,2–4 s, Firefox zeichnete minutenlang unter 1 Bild/s; diese
Zahlen sagen nichts über das Spiel. Die Runde endete (20 Abschüsse) und die nächste begann auch dort bei allen.

**Pointer-Lock und Schießen**: Der Lock eines echten Fensters gehört dem System und kommt nur mit dem Fokus; das Skript nimmt
keinem Fenster den Fokus (und hält in den Seiten den Lock zurück: ohne `--lock=idle` immer, denn in den zwei Vorläufen
unten hielt der Lock die Maus des Nutzers 22 und 34 s fest), die Browser standen
darum im Pausenmenü, während die Runde um sie lief. Gesehen wurde der Lock trotzdem: Das Fenster des Desktop-Clients bekam
mitten in Runde 1 den Fokus (mit Eingaben dazu: von Hand), sein Lock griff sofort, und er spielte – 57 Schüsse, 11 Treffer,
2 Abschüsse, die Bilder dabei gleichmäßiger (Abstand p99 7 ms). In zwei kurzen Vorläufen griff der Lock auch in beiden
Browsern, sobald ihr Fenster den Fokus hatte: Chrome nach einem Klick in die Ansicht (danach 78 Schüsse über Playwrights
Maus, gezählt vom Client), Firefox schon beim Beitreten ohne Klick (sein Fenster hatte den Fokus vom Start). Dabei warf
Chrome bei jedem Druck in die Ansicht, solange der Lock angefragt, aber nicht gewährt war, aus `web/loader.js`
„Failed to execute 'setPointerCapture' on 'Element': InvalidStateError“ (elf Mal in sechs Sekunden): Der Druck ging dann nicht
ans Programm; behoben in Welle 4 (siehe [Was nicht getestet ist](#was-nicht-getestet-ist)).

### Echtes Netz (Welle 4)

2026-12-05, Einzelheiten in NETCODE.md ([Echtes Netz mit Fedora als Server](NETCODE.md#echtes-netz-mit-fedora-als-server-g7h-teil-2-welle-4)):
`game1-server` als Release auf dem Fedora-Rechner (`--bind` auf seine LAN-Adresse, `--web`, mit 4 Bots und ohne), die Clients
`game1 --client` auf dem Windows-Rechner (UDP und WebSocket) und dem Mac mini (UDP, WLAN), Chrome 158 und Firefox 153 ohne
Fenster über die Seite des Servers. Vier Läufe: jeder gegen jeden auf dem Steinbruch mit Bots, die schießen; Team auf den
Gassen, alle schießen; jeder gegen jeden auf dem Steinbruch ohne Bots; jeder Client allein in seinem Raum. Jedes Mal machte
Windows den Raum (Einrichten auf der Werft, Runde 1 auf der gewählten Karte), die anderen traten mit dem Code bei.

- Umlauf (netchan) 13–17 ms im Mittel, p99 17–21 ms beim Mac über WLAN und bei Firefox (außer allein im Raum, als der
  Windows-Rechner überlastet war), kein Verlust in keinem Lauf, kein
  kaputter Schnappschuss, keiner ohne Basis; Schnappschüsse bis 762 Bytes; 2,2–4,9 KB/s abwärts, 1,5–2,1 KB/s aufwärts.
- Allein im Raum sagten der Mac (WLAN) und Chrome **jede Vorhersage exakt** voraus. Die Windows-Clients wurden korrigiert,
  wo ihre Eingaben zu spät kamen: Der Rechner war von anderen Sitzungen zu 60–80 % ausgelastet (Ping zum Server zeitweise
  im Mittel 45 ms).
- Im vollen Raum kommen die Korrekturen vom Blockieren (2,7 bis 69 je Minute, im Mittel 1 bis 12 cm, geglättet) und mit
  Bots von Tod und Rückkehr.
- **Nachzügler auf einer anderen Karte**: 24, keiner wegen der Karte korrigiert ([oben](#stillstand-ohne-korrektur)).
  **Der Wechsel der Karte**: je Ersteller genau eine Korrektur, die Platzierung zu Runde 1 (38 bis 63 m).
- Der Server auf dem Pentium G4560T: eine Runde der Schleife p50 0,4–0,5 ms, p99 0,65–0,86 ms (11 Spieler, 4 Bots).

## Entscheidungen

- **Die Waffe im vorhergesagten Zustand** (siehe [Bewegung](#bewegung)): Mündungsfeuer ohne Verzögerung, ohne eigenen
  Abgleich für Munition und Abklingen. Gegenweg: Munition nur aus den Schnappschüssen, das Feuer erst nach einem Umlauf.
- **Ein Abklingen je Waffe, nicht eines für alle** (Welle 1a): Mit einem gemeinsamen müsste man nach dem Präzisionsgewehr 1,25 s
  warten, bis der Streuer schießt, oder könnte es durch Hin- und Herwechseln löschen. Es passt in die zwei Felder, weil
  Nachladen und Wechsel sich einen Zähler teilen und der Zähler der Schüsse in die Flags zog.
- **Die Waffe als gewünschter Zustand in der Eingabe** statt als Druck: kein verlorener Wechsel bei verlorenen Paketen.
- **Geschosse als Entität ohne Änderung** statt einer Lage je Schnappschuss: rund 20 Bytes je Geschoss statt rund 9 je
  Schnappschuss und Geschoss; der Preis ist, dass ein Geschoss, das die Richtung ändert (Abprallen, Lenken), ein Feld
  mehr oder eine neue Entität braucht. **Kein Lag-Ausgleich** für sie ([oben](#geschosse)).
- **Schaden in ganzen Punkten, Leben in Zehnteln**, damit das Zehntel der Bots genau ist, auch bei Explosionen.
- **Ein Treffer je Schuss und Figur**: Wen mehrere Kugeln eines Schusses treffen, der zählt als ein Treffer
  (eine Treffermarke, ein Ereignis, der ganze Schaden auf einmal).
- **Der Tod im Zustand der Bewegung**: Die tote Figur steht still, auch in der Vorhersage; ohne das gäbe es während
  der 2 s jeden Schnappschuss eine Korrektur.
- **Ereignisse als Ereignisse** (G7e Teil 2): Abschüsse, Treffer und wer kommt und geht über den zuverlässigen Kanal des
  Netcodes; nur die Schüsse bleiben ein Zähler im Zustand der Waffe (das Mündungsfeuer der anderen gehört zum Bild, das
  100 ms zurückliegt, und ein Zähler kommt genau dann an). Bis dahin galt:
- **Ereignisse als Zähler in den Feldern** (Treffer, Kopftreffer, Schüsse im Zustand der Waffe, Tode mit dem Täter):
  Der Netcode hat keinen zuverlässigen Ereigniskanal über UDP (NETCODE.md, „Für Teil 2“); ein Zähler geht nicht
  verloren, wenn ein Schnappschuss verloren geht, nur zwei Ereignisse zwischen zwei Schnappschüssen fallen zusammen.
- **Zwei Formen im Lag-Ausgleich**: `HitHistory` kennt eine Form; der Raum führt eine für stehende und eine für
  geduckte Kapseln und nimmt den näheren Treffer. Keine Änderung an `lib/game`.
- **Namen als Entitäten**: kein neues Protokoll, sie kosten nach dem ersten Schnappschuss nichts.
- **Der Raum als Entität** (Welle 2b): Spielart, Karte, Phase, Zeitplan, Punkte und Sieger als eine replizierte Entität
  statt Ereignissen: Ein Nachzügler kennt sie mit dem ersten Schnappschuss, ein verlorenes Paket verliert nichts. Kein
  Ereignis „Runde vorbei“ dazu (eine zweite Quelle für dasselbe).
- **Stillstand als Zeitplan der Eingaben** (Welle 2b) statt eines Flags im Zustand der Bewegung: Der Raum entscheidet
  0,5 s im Voraus, Client und Server machen dieselben Eingaben neutral, die Vorhersage bleibt exakt; der Preis ist, dass
  man nach dem entscheidenden Abschuss noch 0,5 s läuft und schießt (ohne Schaden). Gegenweg: sofort einfrieren, dann je
  Client eine Korrektur.
- **Teamkameraden durchlässig** (Welle 2b): Schüsse, Kugeln und Geschosse gehen durch sie hindurch, eine Explosion schont
  sie, die eigene trifft halb ([oben](#spielarten-und-runden)).
- **Die Wahl als Ereignis des Clients** (Welle 2b): `lib/game` gibt der `RoomFactory` nur den Code; der Raum wartet darum
  kurz in der Phase „Einrichten“. Ohne Änderung in `lib/`.
- **Figuren als Kapseln in der Welt des Controllers** (Welle 3): Anhalten, Gleiten, Ecken aus Wand und Figur, Stufen und
  Aufstehen macht der Controller, wie er es an der Karte macht; Spiel 1 gibt ihm eine Welt mit den anderen
  ([oben](#figuren-blockieren-einander)). Gegenweg: ein eigener Schritt danach, der Figuren in der Ebene auseinanderschiebt;
  der müsste jede Verschiebung noch einmal gegen die Karte prüfen und kennt keine Ecken.
- **Nach Id gegen die anderen, wo sie gerade sind** (Welle 3), statt alle gegen den Anfang des Ticks: kein Tick endet mit
  zweien ineinander (gegen den Anfang des Ticks gemessen: bis 8 cm bei zweien, bis 12 cm unter 16 Bots).
- **Kein Stehen auf Köpfen** (Welle 3): Man rutscht herunter und kann nicht von einem Kopf springen; Stapeln reichte über
  die Mauern der Karten.
- **Die Wege gebacken und mit der Bewegung geprüft** (Welle 3): Art und Richtung jeder Verbindung stehen in der `.g1m`
  (Version 2), Client und Server rechnen nur noch kürzeste Wege. Gegenweg: Verbindungen beim Laden rechnen (jeder Start
  kostete Strahlen und Läufe der Bewegung) oder die Wege aus dem Dreiecksnetz (ein Navigationsnetz: viel mehr Code als die
  Marker der Karten, die es schon gab).
- **Mittel ist die Schwierigkeit von heute** (Welle 3): Wer nichts wählt, spielt gegen die Bots, die der Nutzer angespielt
  hat, nur mit Wegen; nachgewiesen Bit für Bit am Duell. Leicht und Schwer sind Startwerte.
- **Die Schwierigkeit im Raum** (Welle 3): ein Byte der Wahl und ein Feld der Entität des Raums statt eines Ereignisses;
  ein Nachzügler kennt sie sofort. Die Clients brauchen sie nur für die Anzeige.
- **Gamepads in den Menüs ohne Änderung in `lib/ui`** (Welle 4): Das Spiel nennt je Menü die Stationen des Pads und setzt
  den Fokus mit `ui.focus`; A, links und rechts wirken in Spiel 1 auf das, was den Fokus hat (eine Liste nimmt die nächste
  Wahl, statt aufzuklappen). Gegenweg: eine kleine Funktion in `lib/ui`, die eine Taste in die Warteschlange legt (Tab,
  Pfeile, Enter, Esc vom Pad); sie hätte jedes Widget wie die Tastatur bedient, war aber eine Änderung an der
  veröffentlichten Bibliothek, und hoch und runter wären in einer Liste Pfeile gewesen (sie wählen dort), nicht Tab.
- **Der Druck ins Spiel kommt vor der Eingabe** (Welle 4): `lib/game` beginnt das Spielen mit dem Pad nur mit einem Druck, während
  das Spiel nicht spielt, und hat keinen Aufruf dafür; also behandelt das Spiel einen Druck, der ins Spiel führt, bevor es
  der Eingabe die Pads gibt, und gibt ihn ihr dann, wie er ist; alle anderen Drücke eines Menüs bekommt sie nicht
  (`pads::masked`). Die Pause mit dem Pad ist ein Bild ohne Pads (`lib/game`: das Pad ging, das pausiert). Beides ohne
  Änderung in `lib/game`.
- **Vollbild im Browser nur aus dem Klick, ohne Speichern** (Welle 4, [Einstellungen](#einstellungen); [Frage](#fragen-an-den-nutzer)).
- **Keine Änderung in `lib/`**: Alles, was Spiel 1 brauchte, gaben `lib/game` (Netcode, Eingabe, Kameras),
  `lib/physics` (Controller), `render3d` (Look, Waffe, Partikel) und `lib/game_render3d` (Kamera, Transformation) schon
  her.

## Was nicht getestet ist

- **Die Karten von Hand** (Welle 2a): Niemand hat die neue Werft, Gassen oder den Steinbruch gespielt, kein echtes Fenster
  zeigte sie; geprüft sind Bilder offscreen, die Gruppe `map` und Bots in der Simulation. Ob die Wege gut laufen, die
  Deckung reicht, die Dächer der Gassen zu stark sind oder der Steinbruch zu offen ist, sagt das Spielen. Dass niemand
  aus einer Karte kommt, prüfen Strahlen bis 3,5 m über Startplätzen und Wegpunkten und eine Rechnung zum Sprung (vom
  Geländer der Werft); Sprünge über Kisten oder Kanten anderswo (etwa die 4 m hohen Mauern der Hofhäuser in den Gassen,
  die man von einem Dach aus erreicht) sind nicht durchprobiert, nur so gebaut, dass man von dort wieder herunterkommt.
- **Teams auf den Karten**: Auf jeder Karte spielen in der Gruppe `map` acht Bots eine halbe Minute im Team (jede Rückkehr
  auf einem Platz des eigenen Teams, kein Abschuss eines Teamkameraden); von Hand gespielt hat Teams niemand, fair ist nur
  die Geometrie (gespiegelt oder gedreht), nicht das Spiel.
- **Die Bots von Hand** (Welle 3): Niemand hat gegen die drei Schwierigkeiten gespielt; geprüft sind die Wege und die
  Stufen nur in der Simulation (Gruppen `map`, `match`, die Bilder `wege`, `spuren_*`). Ob Leicht leicht genug, Schwer zu
  schwer, das Halten hoher Orte zu lang ist und ob die Bots zu oft von Kanten springen, sagt das Spielen. Kein Bot duckt
  sich, Deckung sucht nur Schwer (verwundet oder zum Nachladen), keiner springt gezielt (es gibt keine Sprünge als
  Verbindung); im Team spielt jeder Bot für sich (keine gemeinsamen Ziele). Ob ein Bot in Deckung wirklich nicht zu sehen
  ist, prüft nur seine Wahl des Punkts (ein Strahl vom Auge über dem Wegpunkt), nicht der Kampf danach.
- **Teams und Runden von Hand** (Welle 2b): Niemand hat sie gespielt. Grenzen, Zeiten, Farben und die Namen über den
  Figuren sind Startwerte; geprüft ist alles nur ohne Fenster (Gruppe `round`, `rounds.uis`, die Bilder für den Nutzer).
- **Die Wahl über ein echtes Netz**: seit Welle 4 auch über das LAN mit Fedora als Server (Steinbruch und Gassen, jeder gegen
  jeden und Team, [Messwerte](#echtes-netz-welle-4)). Über rund 400 ms Umlauf kommt der Zeitplan zu spät (dann je eine
  Korrektur beim Stillstand und beim Wechsel der Karte), nicht gemessen.
- **Der Wechsel der Karte** über die Leitung: seit Welle 4 auch von der Werft zum Steinbruch und zwischen Gassen und
  Steinbruch (Gruppe `round`: Runde 1 auf dem Steinbruch, 2 auf den Gassen, 3 wieder auf dem Steinbruch, jeder Client und
  der Nachzügler auf der Karte jeder Runde); über das echte Netz nur der Wechsel aus dem Einrichten in Runde 1
  ([Messwerte](#echtes-netz-welle-4)).
- **Teams im Browser** liefen in Welle 3 eine Runde mit (Rot und Blau, Namen über den Figuren, der Sieger); von Hand gespielt
  nicht. macOS mit Teams: nur ohne Fenster (`game1 --client` über das echte Netz, Welle 4).
- **Die Bildrate in einem echten Fenster auf dem eigenen Bildschirm** der Iris Xe und der HD 610: gemessen ist sie in
  unsichtbaren Compositors auf derselben GPU (`mutter --headless`, `kwin_wayland --virtual`, 60 Hz); auf dem Bildschirm des
  ThinkPads arbeitet der Nutzer, auf dem von Fedora lief kein Fenster in eigener Schleife. Die UHD 615 (Surface Go 3) nicht.

- **Das Blockieren von Hand** (Welle 3): Niemand hat es gespielt. Wie sich das Anhalten an einer Figur, das Rutschen von
  einem Kopf, ein Teamkamerad in einer Tür und die Korrekturen an einer laufenden Figur anfühlen (im Mittel 6 bis 7 cm,
  bis 30 cm, geglättet), sagt das Spielen. Geprüft sind ein Testfeld, die drei Karten mit Bots und die simulierte
  Leitung; ein echtes Netz, macOS und der Browser selbst (nur die Prüfsummen und die Gruppen in Node) nicht.
- **Die vier Waffen von Hand**: Niemand hat sie gespielt. Alle Werte sind Startwerte; ob der Streuer nah genug ist, der
  Werfer zu langsam, der Zoom zu stark, das Zehntel zu wenig, sagt das Spielen. Das eigene Geschoss, der Wechsel und der Zoom
  liefen nur ohne Fenster (Skript, Bilder, Gruppe `netsim`), der Browser nur in Node.
- **Von Hand gespielt**: zum ersten Mal am 2026-12-03 (der Nutzer, Release-Build unter Windows, Üben gegen Bots): läuft sehr
  gut und sehr flüssig; man starb zu schnell (seit Welle 1 macht ein Bot am Spieler ein Zehntel Schaden). Zu Bewegung, Empfindlichkeit, Treffermarke und
  Größe der Karte gibt es noch kein eigenes Urteil.
  Ein echtes Fenster lief einmal mit einem Skript (oben); die Punktetafel (Tab) sah niemand im Bild. Die Einstellungen
  sind an Bildern geprüft (1280 × 720, 540 × 960, 480 × 320; im Browser ohne Fenster), nicht von Hand.
- **Der Klang von Hand**: Niemand hat ihn im Spiel gehört (kein Lauf spielte über Lautsprecher); geprüft sind Proben, Pegel,
  Spektren und der Mischer. Zum Anhören: `game1 --sounds ORDNER`. Ob die Klänge gefallen und wie laut sie zueinander sein sollen,
  entscheidet das Ohr des Nutzers.
- **Schießen im Browser von Hand**: Bis zum 2026-12-03 ging es nicht. Mit gefangenem Zeiger warf
  `canvas.setPointerCapture` in `web/loader.js` („InvalidStateError“), bevor der Druck der Maustaste ans Programm ging; nach
  0,6 s gehaltener Taste standen weiter 20 / 20 Patronen da. Behoben: Die Seite fängt den Zeiger nur, wenn er nicht schon
  gefangen ist. Geprüft mit Playwrights eigener Maus ohne Fenster (`tests/sound_web.mjs`, `tools/tests/web_input.mjs`),
  nicht mit einer echten.
- **Der Browser als Client gegen den Server**: seit Welle 3 im echten Fenster, Chrome 158 und Firefox 161 neben `game1` für
  Windows im selben Raum, mit dem Bild über WebGPU, Runden in beiden Spielarten ([Messwerte](#der-browser-im-echten-fenster-gegen-den-server-welle-3)).
  Offen: **Pointer-Lock und Schießen im Browserfenster über eine ganze Runde** (gesehen nur in zwei kurzen Vorläufen, sobald
  das Fenster den Fokus hatte; ein Test, der dafür den Fokus nimmt, nimmt dem Nutzer die Maus: das ist das Spielen von Hand);
  eine Runde, während der Rechner nicht von anderen Sitzungen ausgelastet ist (die zweite Hälfte des Laufs war überlastet);
  ein Browser auf einem anderen Rechner als der Server; Safari.
- **Chrome und `setPointerCapture`** (gesehen in einem Vorlauf in Welle 3, **behoben in Welle 4**): Fragt das Spiel den Lock
  an und gewährt ihn der Browser nicht sofort (das Fenster ohne Fokus, oder der Lock noch unterwegs), fragt
  `canvas.onpointerdown` in `web/loader.js` ihn aus dem Druck noch einmal an und fängt dann den Zeiger; Chromes
  `setPointerCapture` wirft „InvalidStateError“, solange diese Anfrage unbeantwortet ist (`document.pointerLockElement` ist
  noch `null`, die Prüfung davor sieht sie nicht), und der Druck ging nicht ans Programm. Jetzt wird das Fangen versucht und
  ein Fehler übergangen; der Druck geht immer weiter (eine Zeile, auch in der Kopie `lib/cargo_jflib/web`; für Apps ohne Lock
  ändert sich nichts). Nachgemessen ohne Fenster: Chromium 158 wirft genau dann, Firefox 153 nicht. Geprüft in
  `tools/tests/web_input.mjs`: eine zweite Seite, deren erste Anfragen zurückgehalten werden (wie bei einem Fenster ohne
  Fokus), ein Druck in das Feld muss ankommen, kein Fehler der Seite; Firefox bekommt dort Chromes Regel als Skript. Mit der
  alten Zeile schlägt die Prüfung in Chromium und Firefox an („Im Feld gedrückt: 0“, der Fehler der Seite), mit der neuen
  nicht. Im echten Fenster von Hand nicht nachgespielt.
- **Text im Startmenü** ging bis Welle 3 gar nicht (die drei Kästen hatten keinen Platz für ein Zeichen, `6f2e239b`): Einem
  Raum per Code beitreten oder einen anderen Server nennen konnte man vorher weder im Fenster noch im Browser. Geprüft ist es
  jetzt in `tests/start.uis` und durch die Clients der Messung, die so beitraten; von Hand nicht.
- **Ein echtes Netz zwischen Rechnern**: seit Welle 4 auch Fedora als Server ([Messwerte](#echtes-netz-welle-4)); offen sind
  WLAN an beiden Enden, ein Mobilfunk-Hotspot und ein Lauf, während der Windows-Rechner nicht ausgelastet ist. Bis dahin
  (G7e Teil 2): der Server auf dem Mac mini (WLAN), Clients auf dem Windows-Rechner,
  UDP und WebSocket, mit und ohne Bots: über UDP keine Korrektur ohne Schießen, jede Vorhersage exakt (NETCODE.md, „Echtes
  Netz“). Fedora als Server war nicht erreichbar.
- **Gamepads von Hand** (Welle 4): Kein echtes Pad hat Spiel 1 gespielt. Geprüft sind eingespeiste Pads: die Gruppe `pad`
  (die Eingabe, die Vorhersage und der Server des Übens), `tests/pad.uis` (das Fenster ohne Bildschirm unter Windows und
  Linux) und `tests/pad_web.mjs` (eine nachgebaute Gamepad API in Chromium und Firefox ohne Fenster). Ob die Belegung, die
  Empfindlichkeit (180°/s bei vollem Ausschlag, Kurve 2), die Totzone und das Wiederholen in den Menüs (nach 0,4 s alle
  0,12 s) sich gut anfühlen, sagt das Spielen; ebenso XInput, evdev und GameController mit einem echten Pad, ein echter
  Browser (dort erscheint ein Pad erst nach einem Druck auf einen seiner Knöpfe), zwei Pads zugleich (es spielt das zuletzt
  benutzte, in den Menüs jedes) und ein Pad, das während des Spielens geht (das ist die Pause; nur eingespeist). macOS ist
  nicht gebaut worden (derselbe Code). Ein Flatpak mit `--device=input` (der Schlüssel `gamepad` in `PERMISSIONS`) ist nicht
  gebaut: Das Flatpak in WSL (1.14.6) kennt das Gerät nicht, `tools/package.py` schriebe dort nur das Manifest
  (PACKAGING.md).
- **Das Vollbild von Hand** (Welle 4): geprüft nur ohne Bildschirm (der Zustand von `ui.window_fullscreen`, `tests/pad.uis`,
  auch F11 in der Ansicht); kein echtes Fenster ging unter Windows, Linux oder macOS ins Vollbild, und die Fullscreen API
  im Browser lief mit Spiel 1 nicht (`apps/desktest` prüft beides für die Bibliothek). Ob die Ansicht im Vollbild flüssig
  bleibt und ob F11 im Spiel stört, sagt das Spielen.
- **Die HUD über der Ansicht** kostete bis G7b Teil 2 ein Zurücklesen je Bild; seitdem mischt die GPU-Ausgabe von
  `lib/ui` solche Zellen als „Schleier“ (GAMECORE.md, GPU.md), ohne Änderung an Spiel 1.

## Für Teil 2

Aus GAME.md (G7h): zwei weitere Karten, Teams und Runden (die Waffen, der Klang und die Menüs für Tasten, Grafik und
Lautstärke sind da: Welle 1); dazu aus Teil 1:

- die Messungen auf der Iris Xe, der HD 610 und dem Mac: **gemessen in Welle 3** (2026-12-04, [Messwerte](#auf-anderen-rechnern-welle-3)):
  die Iris Xe hält 60 Bilder/s in 1080p (offscreen 142–144, im Fenster 60), die HD 610 schafft mit den Vorgaben 36–50, mit
  „Schatten niedrig“ und 75 % rund 60; die Vorschläge dort (Schatten nach der Art der GPU, 75 % auf schwachen GPUs) sind seit
  Welle 4 **gebaut** (`render3d::Quality`, [Schwache GPUs](#schwache-gpus-welle-4)): die HD 610 hält mit den Vorgaben rund 60;
  offen ist die UHD 615 (nicht erreichbar);
- Figuren, die einander blockieren: **gebaut** (Welle 3, 2026-12-04, [Bewegung](#figuren-blockieren-einander)); das
  Glätten der Korrekturen kam mit G7e Teil 2;
- Bots, die Rampen und Treppen gezielt nehmen, und eine Schwierigkeit: **gebaut** (Welle 3, 2026-12-04, [Bots](#bots));
- der Browser im echten Fenster gegen `game1-server --web`, gemischt mit Desktop-Spielern (Bedingung für „fertig“; ohne
  Fenster lief er mit G7e Teil 2): **gelaufen in Welle 3** (Chrome, Firefox und `game1` für Windows in einem Raum, Runden in
  beiden Spielarten, [Messwerte](#der-browser-im-echten-fenster-gegen-den-server-welle-3)); offen sind Lock und Schießen im
  Browserfenster über eine Runde (das Spielen von Hand, Welle „Ende“); der Fund in `web/loader.js` (`setPointerCapture`) ist
  behoben (Welle 4, [Was nicht getestet ist](#was-nicht-getestet-ist));
- der Server auf einem eigenen Rechner (nur mit einem Ja des Nutzers).

**Entschieden am 2026-12-03 (der Nutzer):**

- **Erst anspielen**: Der Nutzer spielt Teil 1 von Hand gegen Bots, bevor Karten gebaut werden; die Maße der Karten
  hängen an Lauftempo, Sprunghöhe und dem Gefühl der Waffe. Waffen, Klang und Menüs dürfen vorher beginnen.
- **Alle vier Waffen von Anfang an**: Jede Figur hat den Funkenwerfer, einen Streuer (nah), einen Werfer mit
  fliegenden Geschossen und Flächenschaden und ein Präzisionsgewehr (weit); Wechsel mit 1 bis 4 oder dem Mausrad. Keine
  Gegenstände auf der Karte.
- **Klang im Code erzeugt**: Cartoonhafte Geräusche, vom Programm berechnet, kein Download. Umgesetzt am 2026-12-03 (Welle 1b:
  [Klang](#klang), [Einstellungen](#einstellungen)).

**Aus Welle 1b offen**: die Pegel und der Charakter der Klänge nach dem Ohr des Nutzers; Varianten je Schuss (heute klingt jeder
Schuss einer Waffe gleich); Gamepads in den Menüs und Vollbild als Einstellung: **gebaut in Welle 4** (2026-12-05: das ganze
Spiel und die Menüs mit dem Pad, ohne Lock, eine Seite „Gamepad“, [Spielen](#spielen), [Einstellungen](#einstellungen);
Vollbild auf der Seite „Grafik“ und F11). Offen dazu: Vibration (ein eigener Schritt für alle Systeme, GAME.md G7a) und die
Prüfung mit echten Pads von Hand. Klang auf dem Mac: **gebaut** in Welle 4 (`plat::audio` über Core Audio, [Klang](#klang)).

**Nach dem ersten Anspielen (der Nutzer, 2026-12-03), gebaut mit Welle 1a** (`rules::BOT_ON_PLAYER_TENTHS`; Bots untereinander machen
den ganzen Schaden, wie vorgeschlagen; offen ist nur das Ja des Nutzers dazu):

- **Gegner machen nur ein Zehntel des Schadens**: Gegen die Bots war man in Teil 1 nach 1 bis 10 Sekunden raus. Ein Treffer eines
  Bots zählt also 1,8 statt 18 am Körper und 3,6 statt 36 am Kopf; das Leben zählt dafür in Zehnteln
  ([oben](#waffen-und-raum)). Der Faktor ist die eine Zahl in `rules.rs`, damit er sich leicht ändern lässt,
  und ist seit Welle 3 ein Teil der [Schwierigkeit](#schwierigkeit) der Bots (Mittel und Leicht ein Zehntel, Schwer zwei).
  Für Bots untereinander gilt er nicht, sonst
  beendeten sie einander kaum noch. Treffer von Spielern bleiben, wie sie sind.

**Aufteilung** (Vorschlag, jede Welle beginnt mit einem Ja des Nutzers; Opus 5.5 auf xhigh, höchstens drei auf einmal):

| Welle | Inhalt | Wartet auf |
| --- | --- | --- |
| 1 | **gebaut** (2026-12-03). a) Waffen: die drei neuen, Geschosse als dritte Art von Entität, Wechsel im vorhergesagten Zustand (Patronen je Waffe in einem Feld mehr, 15 der 16 Felder einer Figur), Bots, die sie benutzen; ein Zehntel Schaden von Bots (oben). b) Klang aus `lib/game`s Raumklang, Menüs für Tasten, Grafik und Lautstärke, die drei kleinen Funde aus [ROADMAP_2026.md](ROADMAP_2026.md) | das Ja |
| 2 | **gebaut** (2026-12-03). a) Karten: die Werft mit Booleschen Schnitten neu, zwei weitere, je mit Bildern zur Wahl vor dem Backen ([Karte](#karte)). b) Teams und Runden, die Wahl von Karte und Spielart beim Erstellen eines Raums ([Spielarten und Runden](#spielarten-und-runden)) | Welle 1 und das Anspielen |
| 3 | **gebaut** (2026-12-04). a) Figuren, die einander blockieren ([Bewegung](#figuren-blockieren-einander)). b) Bots mit Wegen über Treppen und Rampen zu den hohen Orten und drei Schwierigkeiten ([Bots](#bots), [Schwierigkeit](#schwierigkeit)). c) Messungen auf Iris Xe, HD 610, T500 und dem M2, der Browser im echten Fenster gegen den Server ([Messwerte](#auf-anderen-rechnern-welle-3)); Lock und Schießen im Browserfenster bleiben ein Test von Hand | Welle 2 |
| 4 | **gebaut** (2026-12-05), die letzte technische Welle (der Nutzer, 2026-12-05: danach Spiel 2). a) Gamepads im ganzen Spiel und in den Menüs ohne Lock, Vollbild als Einstellung, der Druck in `web/loader.js`, während ein Lock unterwegs ist ([Spielen](#spielen), [Einstellungen](#einstellungen)). b) „Automatisch“ für Schatten und Auflösung nach der Klasse der GPU (`render3d::Quality`, [Schwache GPUs](#schwache-gpus-welle-4)), Klang auf dem Mac (`plat::audio` über Core Audio). c) das echte Netz mit Fedora als Server, Nachzügler auf jeder Karte, Wechsel der Karte; bewegte Plattformen und `World::set_shape` in `lib/physics` für Spiel 2 ([PHYSICS.md](PHYSICS.md)). Echte Pads, echtes Vollbild und der UHD 615 (SSH nicht erreichbar) bleiben offen | Welle 3 und das Ja |
| Ende | die Runde des Nutzers mit Mitspielern, Browser und Desktop gemischt | Welle 4 |

`lib/` soll dabei unverändert bleiben: Die Karte geht bei jedem Aufruf an `NetClient`, also kann ein Raum sie wechseln;
die Wahl der Karte und der Spielart kann als zuverlässiges Ereignis des Clients kommen. Braucht eine Welle doch eine
Änderung in `lib/`, wird vorher gefragt.

## Fragen an den Nutzer

- **Lag-Ausgleich bei 250 ms Umlauf**: Die Sicht liegt dort rund 390 ms hinter dem Tick, die Grenze von 300 ms zieht
  sie, und ein seitlich laufendes Ziel wird meist verfehlt (23 %). Entschieden am 24.11.2026: Es bleibt bei 300 ms bis
  zu Tests im echten Netz.
- **Name** des Spiels (und damit die App-Id statt `org.jfreund.game1`).
- **Die Figur und die Karte** an den Bildern (`build/game1-content/*/sheet.png` nach `tools/content.py`, im Spiel
  `build/game1_play.png`): Proportionen, Farben.
- **Die zwei neuen Karten** (Welle 2a) an den Bildern (`game1 --map-pictures`, im Archiv `g7h2-karten`): Gassen statt
  Tanklager, Steinbruch statt Kanal ([oben](#karte), mit den Gründen)? Die Namen sind Arbeitsnamen.
- **Die Waffe vor der Kamera**: B ist eingebaut; bleibt es dabei, oder A oder C ([oben](#die-waffe-vor-der-kamera))?
- **Die Startwerte** von Bewegung und Waffen (Tabellen oben) nach dem Spielen von Hand.
- **Die drei neuen Waffen** an den Bildern (`game1 --pictures`: vor der Kamera, in der Hand, Schuss, Geschoss, Explosion): Formen,
  Farben, Größe vor der Kamera.
- **Bots untereinander**: Sie machen den ganzen Schaden (sonst beenden sie einander kaum). Bleibt es dabei?
- **„5° Kegel“ des Streuers** ist als halber Winkel gebaut (bis 5° neben der Mitte); gemeint sein könnte auch der ganze.
- **Runden** (Welle 2b): 20 Abschüsse (jeder gegen jeden), 40 (Team), 6 min, 8 s Ende, 2 s Warten auf die Wahl des
  Erstellers. Passen sie nach dem Spielen?
- **Teamkameraden**: durchlässig und ohne Schaden gebaut. Oder sollen sie Schüsse aufhalten (ohne Schaden), oder ein Teil
  des Schadens zählen (Teambeschuss)? Die eigene Explosion trifft weiter halb.
- **Die 0,5 s nach dem entscheidenden Abschuss**, in denen man noch läuft und schießt (ohne Schaden), damit die Vorhersage
  exakt bleibt. Oder sofort einfrieren (dann je Client eine Korrektur am Ende einer Runde)?
- **Die Farben der Teams** (rot-orange, blau) und die **Namen über den Figuren** an den Bildern: auch über Gegnern in Sicht
  (heute ja), im Jeder-gegen-jeden keine (wie bisher)?
- **Ausgleich**: Ein Bot wechselt das Team, wenn eines zwei Figuren vorn liegt; Spieler wechseln nie. Ein Spieler kommt ins
  Team mit weniger Figuren (Bots mitgezählt), bei Gleichstand ins Team mit weniger Spielern. So lassen?
- **Ein Klang zum Ende einer Runde** (heute keiner; die Klänge sind am Ohr des Nutzers noch offen).
- **Blockieren** (Welle 3): Teamkameraden blockieren einander wie Gegner. Oder sollen sie durcheinander gehen (wie in Team
  Fortress 2), damit keiner eine Tür versperrt? Von einem Kopf rutscht man herunter; oder soll man darauf stehen dürfen
  (Räuberleiter wie in Counter-Strike; dann brauchen die Karten höhere Sperren)? Startwerte: der Abstand neben einem
  besetzten Startplatz (Ringe von 1, 2, 3 m, 0,1 m Lücke) und das Abrutschen mit voller Laufgeschwindigkeit.
- **Korrekturen an laufenden Figuren**: Wer eine laufende Figur berührt, wird korrigiert (im Mittel 6 bis 7 cm, bis 30 cm,
  in 60 ms geglättet). Die Vorhersage könnte die anderen um ihre Geschwindigkeit bis zum vorhergesagten Tick weiterrechnen:
  der Fehler würde kleiner, die Zahl der Korrekturen nicht (jede Abweichung im Bit ist eine). Erst nach dem Spielen von
  Hand entscheiden?
- **Schwache GPUs** (Welle 3): angenommen und in Welle 4 gebaut, in `render3d` ([Schwache GPUs](#schwache-gpus-welle-4)). Dazu
  offen: **Der Apple M2** zählt als integriert (Metal meldet geteilten Speicher) und bekommt damit 2 × 1024, obwohl er das volle
  Bild in 1080p in 2,9 ms zeichnet: so lassen, oder Apple Silicon wie eine diskrete GPU (eine Zeile in `GpuClass::of`)?
  **Software** (llvmpipe, der Ersatzadapter des Browsers) bekommt wie die schwächsten 2 × 1024 bei 75 %; ohne Schatten und
  50 % wäre dort mehr zu holen, spielbar ist es so oder so kaum. **FXAA** (2,9 ms auf der HD 610) bleibt überall an; auf `Low`
  aus? **Ältere `settings.ini`** mit `scale=100` (jede, die schon einmal geschrieben wurde) behalten 100 %: einmal auf
  „Automatisch“ stellen, oder eine Version in der Datei, die 100 einmal als „automatisch“ liest?
- **`setPointerCapture` in `web/loader.js`** (Welle 3): in Welle 4 geändert, wie gefragt (der Druck kommt an, auch während
  ein Lock unterwegs ist; [Was nicht getestet ist](#was-nicht-getestet-ist)).
- **Die Belegung des Pads** (Welle 4, [Spielen](#spielen)): Steuerkreuz für die vier Waffen, Y und RB die nächste, LB die
  vorige, B ducken (gehalten), der linke Stick gedrückt leise gehen, Ansicht die Punktetafel, Menü die Pause. Andere Spiele
  ducken mit dem rechten Stick oder nehmen B für Nahkampf; so lassen? Neu belegen lässt sich ein Pad in den Einstellungen nicht
  (nur Empfindlichkeit, Totzone, Umkehren); gewünscht?
- **Zielen mit dem Stick** (Welle 4): Startwerte von `lib/game` (180°/s bei vollem Ausschlag, Kurve 2, Totzone 0,15), keine
  Zielhilfe. Viele Shooter verlangsamen den Blick über einem Gegner oder ziehen ihn mit; gegen Maus-Spieler im selben Raum ist
  ein Pad ohne Hilfe im Nachteil. Erst nach dem Spielen von Hand entscheiden?
- **Das Vollbild im Browser** (Welle 4): nur der Haken, aus dem Klick auf ihn, nicht gespeichert ([Einstellungen](#einstellungen)).
  Oder soll die Wahl gespeichert werden und mit dem ersten Klick ins Spiel (Raum erstellen, Üben) gelten (dann fordert ein
  Klick Lock und Vollbild zugleich an, nicht ausprobiert)?
- **Die Schwierigkeit** (Welle 3): Leicht und Schwer sind Startwerte ([Tabelle](#schwierigkeit)). Passen sie nach dem
  Spielen? Soll Schwer zwei Zehntel machen (doppelt so viel wie heute) oder eines wie Mittel und nur besser treffen?
- **Leicht schwächer als ein Zehntel**: Das ginge nur mit Leben in Hundertsteln (eine Änderung an Leben, Schaden und HUD);
  heute trifft Leicht nur seltener. Gewünscht?
- **Mittel geht jetzt anders**: Reaktion, Zielen, Waffen und Schaden sind die von heute, aber ein Bot auf Mittel geht in 35
  von 100 Zielen auf einen hohen Ort, hält ihn 2 bis 4 s und geht einem Gegner nach, den er aus den Augen verlor. Bleibt
  das für die Vorgabe, oder soll Mittel seltener hinauf und nicht nachgehen?
- **Herunterspringen**: Bots nehmen Verbindungen „hinunter“ (von der Plattform, von Kanten der Terrassen, vom Felsrücken,
  vom Absatz der Treppe am Dachhaus). Ist das gewollt, oder sollen sie nur Treppen und Rampen gehen?
- **Die Namen der hohen Orte** (Plattform, Steg, Dachhaus, Brücke, Platzhaus, Felsrücken, Terrasse mit West, Ost, Nord und
  Süd): nur für Tests und Bilder; sollen sie auch im Spiel stehen (etwa in der Abschussliste)?
- **Deckung auch für Mittel?** Heute geht nur Schwer in Deckung (unter 40 Punkten einmal je Leben, und zum Nachladen);
  Mittel tut es nicht, damit es kämpft wie bisher.

## Name

Der Arbeitsname steht an wenigen Stellen: `rules::GAME_NAME` (Fenstertitel, Menü), `display=` und `app_id=` in den zwei
PACKAGE-Dateien, die Ordner `apps/game1`, `apps/game1-server`, `game1_core` und die Wurzel-`Cargo.toml`. Ein neuer Name
ist ein Umbenennen dieser Stellen.
