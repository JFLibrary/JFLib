# Fahrzeuge mit Rädern, Gelenken und Rotoren (Munster)

Was `PANZER.md` für den Kampfpanzer sagt, gilt weiter: der Bezug (Meter, y nach oben, **vorn +z, +x links**, der Boden y = 0), die Dateien je
Fahrzeug, die Gruppen und ihre Ursprünge, die Panzerung, die zwei Wracks, der Stil, das Prüfen. Hier steht nur, was dazukommt. Das
Hauptskript ruft `fahrzeug_bau.jfs` statt `panzer_bau.jfs`:

```js
let bau = import("fahrzeug_bau.jfs")
bau.bauen(M, T, "Puma", {antrieb: "kette"})   // oder "rad", "luft"
bau.kameras(M, 7.4)                            // für Hubschrauber und Flugzeuge luft_kameras(M, Länge des Rumpfs)
```

Ein reiner Kampfpanzer (T-90M, T-64BV) darf bei `panzer_bau.jfs` bleiben, wenn er kein Gelenk hat; nimmt er `fahrzeug_bau.jfs`, braucht seine
`NAME_masse.jfs` auch die Schlüssel unter „Immer“.

## Immer: zusätzliche Schlüssel in `NAME_masse.jfs`

```js
let ANTRIEB = "kette"          // "kette", "rad", "luft"
let TURM_X = 0.0               // x der Turmmitte (Waffenstationen sitzen oft neben der Mitte)
let MUENDUNGEN = [[0.0, 0.0, 2.6]]   // jede Mündung im Bezug von rohr; zwei beim Gepard; beim BMP-3 zuerst die 30 mm, dann die 100 mm
let GELENKE = []               // die beweglichen Teile, unten
let RAKETEN = []               // wo Lenkflugkörper stecken oder hängen: die Mitte jedes einzelnen
let RAKETEN_AN = "turm"        // woran: "rumpf", "turm" oder der Name eines Gelenks (des Starters)
let NEBEL = [[0.9, 0.4, 0.8, 25, 45], ...]   // die Nebelwurfbecher im Bezug des Turms: x, y, z, Gier und Höhe in Grad; [] ohne
let INSASSEN = [[0.55, 1.35, 0.6, 0], ...]    // wo man jemanden sitzen sieht (offene Fahrzeuge, Cockpits): Hüfte x, y, z, Gier; [] sonst
let BEOBACHTER = [-0.34, 2.215, -1.15]          // nur wenn jemand darin stehen und sich umsehen kann (vierter Platz, F4): seine Augen; sonst weglassen
```

## Gelenke

Was sich außer Turm, Rohr, Luke und Rädern bewegt: Türen, Rampe, Plane, Starter, Radar, Schild, Baggerarm, Kran, Stützen, Brücke, Cockpithauben,
Fahrwerk. Jedes ist eine Gruppe `gelenk NAME`, gebaut von `T.gelenk(name)` **im Bezug seines Gelenks** (die Achse durch den Ursprung, so wie es bei
Wert 0 steht), und eine Zeile:

```js
let GELENKE = [
  {name: "rampe", an: "wanne", ort: [0.0, 0.95, -3.55], achse: [1, 0, 0], art: "dreh", von: 0, bis: 112, ruhe: 0, tempo: 45, nutzen: "rampe"},
  {name: "arm 2", an: "arm 1", ort: [0.0, 0.0, 2.4], achse: [1, 0, 0], art: "dreh", von: -10, bis: 130, ruhe: 118, tempo: 25, nutzen: "arm"},
]
```

- `an`: `wanne` (beim Hubschrauber `rumpf`), `turm`, `rohr` oder ein anderes Gelenk; `ort` steht in dessen Bezug. So entstehen Ketten: Ausleger, Stiel,
  Löffel.
- `achse` ist ein Einheitsvektor wie `[1,0,0]` oder `[0,-1,0]`. Bei gepfeilten Flügeln folgt er dem schrägen Scharnier.
  `art`: `"dreh"` (Grad), `"schub"` (Meter, ein Ausleger oder Stempel fährt aus), `"dauer"`
  (dreht ohne Ende, `tempo` Grad je Sekunde: ein Radar).
- `von`, `bis`: die Anschläge; `ruhe`: so fährt das Fahrzeug; `tempo`: Grad oder Meter je Sekunde.
- `nutzen`: wer es bewegt. `tuer`, `rampe`, `plane`, `bordwand`, `haube`, `luke`: auf und zu mit einer Taste; `arm`: der Arbeitsplatz, Gelenk für Gelenk in der
  Reihenfolge der Liste (Schild, Bagger, Kran, Stütze, Winde, Brücke); `werfer`: klappt aus, wenn Lenkflugkörper gewählt sind; `radar`: von selbst;
  `fahrwerk`: ein beim Fliegen; `rohrstuetze`: weg vor dem Richten; `sporn`: am Boden, solange das bemannte Fahrzeug steht, oben, sobald es fährt; `legen`: eine Brücke fährt von selbst aus und ein (unten, `BRUECKE`); `spreizen`, `senken`, `stuetzrad`: ein Anhänger (unten).
  Ein Fahrzeug, das schwimmt: `schwimmen`: Schwallbrett, Lenzrohre, Ansaugmast, auf `bis`, solange es schwimmbereit ist; `propeller` (`art: "dauer"`): dreht mit dem Wasserantrieb; `ruder`: Ruder, schwenkbare Propeller, die Klappen hinter einem Wasserstrahl, sie folgen dem Lenken (`bis` lenkt nach rechts).
- Namen: klein, ohne Umlaute, mit Leerzeichen erlaubt. Kolben und Gestänge, die zwei Teile verbinden, gehören als kurze Stücke zu einem davon (das Spiel
  streckt nichts); ihre Enden liegen so in Buchsen, dass es bei jeder Stellung gut aussieht.

Bilder: `--param gelenk_rampe=112`, `--param gelenk_arm_2=60` (Leerzeichen werden `_`), `--param auf=1` stellt alle auf `bis`.

## Anhänger (`let ANTRIEB = "gezogen"`)

Was ein Lkw zieht (`game2_core/anhaenger.rs`; das Vorbild ist `feldhaubitze*.jfs`). Das Hauptskript baut es mit `{antrieb: "rad"}`, alles unter „Räder“ gilt, nur genügt
**eine** Achse. Gezogen wird es **nach hinten**: vorn +z ist, wohin sein Rohr in Stellung zeigt, die Öse liegt bei −z. `NAME_masse.jfs` nennt dazu:

```js
let OESE = [0.0, 0.96, -6.90]    // die Mitte der Öse, so wie er fährt (Bezug der wanne)
let KNICK = 74                   // wie weit sich das Gespann knickt (Grad)
let STUETZLAST = 0.06            // der Anteil seines Gewichts, der auf dem Haken ruht
let STUETZEN = [["holm links", 0.0, -0.160, -5.720], ...]   // worauf er außer den Rädern steht: ein Gelenk und der Punkt darin, der auf den Boden kommt
let MARSCH_TURM = 180            // so steht und liegt das Rohr auf dem Marsch (Grad)
let MARSCH_ROHR = 0.0
let SCHWENK_ROHR = 4.0           // so hoch geht es, während es herumschwenkt (über Räder, Holme und die Gabel, in der es liegt)
let STEHEN = [[2.15, 0.70, 25], ...]   // die Mannschaft daneben: x, z, wohin jeder schaut; drei bis sechs, der erste ist der Spieler
```

Seine Gelenke bewegt die Taste T, `nutzen` sagt, wie:

- `spreizen`: von `ruhe` (Marsch) nach `bis` (Stellung). Ein `schub` kommt zuletzt und geht zuerst (die Kisten daneben, auf dem Marsch 3 m unter der Erde).
- `senken`: geht von `ruhe` hinunter, bis sein Punkt aus `STUETZEN` den Boden berührt, höchstens bis `bis`; zum Drehen hebt die Mannschaft es wieder an.
- `stuetzrad`: auf `von` steht es unten (der Anhänger steht allein und fahrbereit), auf `ruhe` ist es eingeklappt.

**Wer ihn zieht**, nennt in seiner Datei nur den Bolzen: `let HAKEN = [0.0, 0.968, -4.232]` (Bezug der wanne; die Öse sollte etwa so hoch liegen). `arten.rs` sagt
von einem Anhänger Gewicht, Schwenkbereich (`schwenk`) und wie schnell ihn die Mannschaft dreht (`wenden`).

In `NAME_panzerung.jfs` entfallen `getriebe` und `munition`. Die zwei Wracks stehen mit gespreizten Holmen; ihr Rohr bleibt so hoch, dass es in jeder Richtung über ihnen frei
steht, denn zerstört werden kann er auch auf dem Marsch.

### Der Tieflader (`TIEFBETT`)

Ein Anhänger, auf den andere Fahrzeuge fahren oder gezogen werden (`game2_core/tieflader.rs`; das Vorbild ist `slt_tieflader*.jfs`, die Zugmaschine `slt_mammut*.jfs`). Es gilt
alles aus „Anhänger“; `OESE` ist die Mitte seines Königszapfens. Das Spiel kennt kein bestimmtes Fahrzeug: Wessen Datei ein `TIEFBETT` hat, der trägt, wessen Datei
`WINDEN` hat, der zieht.

```js
let SATTEL = true                // auf beiden Seiten: ein Sattel trägt nur, was einen Königszapfen hat, und umgekehrt; nichts sonst hängt sich daran
let TIEFBETT = {hoehe: 1.220, von: -4.950, bis: 4.760, halb: 1.650, traegt: 70000, sinkt: 0.180}
                                 // das Deck: Höhe, von z bis z, halbe Breite, Traglast (kg); so viel tiefer liegt es als Wrack
let RAMPEN = {lang: 2.700, fuss: 2.300, von: 0.550, bis: 1.650, dick: 0.100}
                                 // je Seite: vom Deck bis zum Knick, der Fuß dahinter, von x bis x, die Dicke
let ZURR = {x: 1.560, y: 1.225}  // die Ösen im Rand des Decks: so weit außen, so hoch, dazu ihre z
let ZURR_Z = [4.560, 3.400, 2.040, 0.680, -0.680, -2.040, -3.400, -4.720]
let ROLLEN_SEIL = [[0.400, 2.080, -6.300], [-0.400, 2.080, -6.300]]   // worüber die Seile der Winden laufen
let HALS = {hoehe: 2.000, von: -9.900, bis: -5.100, halb: 1.050, unten: 1.600}   // der Schwanenhals, ein eigener Körper
let WINDEN = [[0.400, 2.040, -0.640], [-0.400, 2.040, -0.640]]        // an der Zugmaschine: wo ihre Seile herauskommen
```

- Vier Gelenke mit `nutzen: "auffahrt"`: `rampe l`, `rampe r` und an ihnen `fuss l`, `fuss r`. Bei 0 stehen die Rampen; `bis` ist der Wert auf ebenem Boden, das Spiel dreht
  weiter oder weniger weit, bis der Fuß aufliegt. Zwei Stützen mit `nutzen: "stuetzrad"`.
- `LENKEN` rechnet das Spiel mit dem Tangens des Knicks: der Anteil einer Achse ist ihr Abstand hinter der festen, geteilt durch den Weg vom Zapfen bis zur festen. So rollen
  alle auf Kreisen um denselben Punkt.
- Rundumleuchten sind Gelenke mit `art: "dauer"` und `nutzen: "leuchte"`; ihr Licht setzt das Spiel an ihren Ort.

## Zwei Wagen (`let ANTRIEB = "glied"`)

Ein Kettenfahrzeug aus zwei Wagen mit einem Gelenk dazwischen (`game2_core/glied.rs`; das Vorbild ist `viking*.jfs`). Jeder Wagen ist ein eigenes Modell mit
eigenen Dateien, Wracks und einer eigenen Zeile in `arten.rs`. Beide zeigen nach **vorn** (+z).

- Der vordere nennt wie jeder andere sein Laufwerk (`ANTRIEB = "kette"`), dazu den Bolzen und den hinteren: `let HAKEN = [0.0, 0.700, -2.050]`,
  `let GLIED = "viking_hinten"`. In `arten.rs` sagt `kreis`, wie eng er wendet; auf der Stelle dreht er nicht.
- Der hintere nennt `ANTRIEB = "glied"`, alle Schlüssel des Laufwerks, `let OESE = [0.0, 0.700, 2.050]` (sie liegt auf dem Bolzen) und `let KNICK = 32`. Er hat weder
  Motor noch Sitze noch Waffe; seine Ketten laufen so schnell wie die des vorderen und drehen ihn, bis beide auf demselben Kreis fahren.
- `kreis` und `KNICK` gehören zusammen: Auf einem Kreis vom Radius r knickt das Gelenk um 2·atan(Abstand Bolzen–Mitte / r), das muss unter `KNICK` bleiben, und
  bei `KNICK` dürfen sich die Ecken der beiden Kästen nicht berühren.
- Was über das Gelenk geht (Schläuche), endet in beiden Modellen auf der Achse des Bolzens: So schließt es bei jedem Knick.

Wer den vorderen aufstellt, bekommt den hinteren dazu. Beide lassen sich nicht abkuppeln und nicht verladen; wird einer zum Wrack, bleibt der andere übrig.

### Container: der Platz, der Hakenarm, der Greifrahmen (`AUFLAGE`, `HAKENARM`, `GREIFER`, `ZYLINDER`)

Was ein Container ist, steht in `game2_core/container.rs` und kennt kein Fahrzeug. Ein Fahrzeug nennt in `NAME_masse.jfs`, was es damit kann:

```js
let AUFLAGE = [1.420, -1.920]    // hier steht ein Container oder eine Ladepritsche verriegelt: Höhe seiner Unterseite, z seiner Mitte (Bügel nach +z)
let HAKENARM = {dreh: "hakenarm", schub: "hakenschub", riegel: ["riegel l", "riegel r"], walze: [1.290, -4.620, 0.130], traegt: 14500}
                                 // der Arm dreht um `dreh`, längt sich mit `schub`; die Rollen am Heck: y, z, Halbmesser (Oberkante = AUFLAGE)
let GREIFER = {ausleger: "ausleger", teleskop: "teleskop", neigung: "neigen", wiege: "wiegen", drehen: "drehen", schieben: "schieben", quer: "quer",
  riegel: "riegel vl", arm: "greifarm vl", klemme: "klemme l", kopf: [2.650, 4.400], haengt: 1.600, fahrt: [3.500, 4.900], pritsche: 2.950,
  vorn: 3.340, traegt: 24000, arm_unten: [[5.600, -0.300], [6.500, -0.250], [7.600, -0.200]], arm_breit: 0.340}
let ZYLINDER = [{dreh: "zylinder", schub: "kolben", an: "hakenarm", auge: [0.0, -0.220, 0.800], lang: 2.6501}]
```

- `AUFLAGE` allein macht ein Fahrzeug zum Sitz für einen Container: der Containerheber und jeder Kran setzen ihn darauf ab, er verriegelt und zählt zu seinem Gewicht
  (so der Tieflader). In Ruhe muss der Haken eines `HAKENARM`s genau im Bügel des aufliegenden Containers stehen, das prüft das Spiel beim Lesen.
- `GREIFER`: die Gelenke des Arms der Reihe nach; `kopf` das Gelenk des Rahmens bei waagerechtem, eingefahrenem Arm (y, z), `haengt` von dort bis zur Unterseite des Rahmens,
  `fahrt` die Oberkante einer Last beim Fahren (y, z), `arm_unten` je Schuss sein Ende und seine Unterkante im Bezug des Arms: Damit rechnet das Spiel, dass der Arm nie auf
  dem eigenen Rahmen liegt.
- `ZYLINDER` gilt für jedes Fahrzeug: ein Hydraulikzylinder, der dem folgt, was er bewegt. `dreh` (das Rohr) und `schub` (die Stange) sind zwei Gelenke mit `nutzen: "haken"`,
  `auge` der Punkt der Stange am Gelenk `an`, `lang` der Weg vom Bolzen bis dahin, wenn sie eingefahren ist. Ihre `ruhe` muss dazu passen (das Spiel sagt sonst, welche Werte es
  wären). Für die Bilder in modeltool stellt sie `zylinder.jfs` (`stellung: zyl.stellung(M)` in den Optionen von `bau.bauen`).

### Der Bergewagen (`HUBARM`)

Ein Lastwagen, der ein Radfahrzeug vorn anhebt und abschleppt (`game2_core/abschleppen.rs`; das Vorbild ist `bison*.jfs`). Wessen Datei einen `HUBARM` hat, der schleppt; sein
`SEIL` ist dann das der Heckwinde.

```js
let HUBARM = {schlitten: "hubschlitten", arm: "hubarm", schuss: "hubschuss", brille: "hubbrille", auflage: 0.120, dick: [0.165, 0.115], heck: -5.150, frei: 0.25,
              traegt: 16000, ketten: [[0.300, -0.140, 0.060], [-0.300, -0.140, 0.060]]}
```

- Vier Gelenke mit `nutzen: "hubarm"`, jedes am vorigen: `schlitten` (`schub`, am Hubmast hinunter), `arm` (bei 0 steht er am Heck hoch, bei 90 Grad liegt er waagerecht nach hinten),
  `schuss` (`schub`, der Arm wird länger) und die `brille` am Ende, die lose mitgeht, wenn das Fahrzeug darauf schwenkt. Ihre Reihenfolge beim Klappen findet das Spiel.
- `auflage`: so weit über der Mittellinie des Arms liegen die Gabeln an der Achse an. `dick`: die halbe Breite und Höhe des Arms, damit sucht das Spiel Platz für ihn.
- `heck`: so weit hinter dem Ursprung reicht der Wagen mit ausgeklapptem Arm. `frei`: so weit ist der Schuss mindestens draußen, wenn etwas auf der Brille liegt, damit das Heck in der
  Kurve frei bleibt.
- `traegt`: höchstens auf der Brille (kg). `ketten`: die Ösen an der Brille, von denen Ketten um die Achse gehen.
- Hat er auch einen `KRAN`, nennt `ruhe: [Turm, Rohr]` darin, wie der Ausleger zusammengelegt liegt, und `frei: [[von, bis, Grad], ...]`, über welchen Richtungen er wie hoch sein muss, um
  nicht durch die eigene Kabine zu gehen.

## Räder (`antrieb: "rad"`)

Keine Kette: `treibrad`, `leitrad`, `glied`, `stuetzrolle` und ihre Zahlen entfallen; **`BOLZEN_Y = 0`, `AUF_ROLLE = 0`** stehen trotzdem da. `laufrad a` ist ein ganzes
Rad mit Reifen, Profil und Felge (die Achse entlang x, die Mitte des Reifens x = 0, außen +x; rechts steht dasselbe um 180 Grad gedreht), `laufrad b` nur, wenn
es zwei Arten gibt (Zwillingsreifen). `schwinge` ist freiwillig: was mit dem Rad auf und ab geht (Achsschenkel, Lenker), im Bezug der Radmitte, innen −x.

```js
let ACHSEN_Z = [2.10, 0.70, -0.70, -2.10]     // zwei bis vier Achsen, von vorn
let ROLLEN_ART = ["a", "a", "a", "a"]
let ROLLE_R = 0.56                            // der Reifen; ROLLE_Y = ROLLE_R
let ROLLE_Y = 0.56
let AUS = 0.20
let EIN = 0.22
let SPUR = 1.20                               // x der Reifenmitte (der ersten Achse)
let SPUR_JE = [1.20, 1.20, 1.20, 1.20]        // je Achse
let REIFEN = 0.36                             // die Breite
let LENKEN = [1.0, 0.62, 0.0, 0.0]            // je Achse: ihr Anteil am Einschlag (1 ganz, 0 starr, -0.5 gegenläufig)
let EINSCHLAG = 32                            // ganz, in Grad
let GEGEN_BIS = [12, 24]                      // freiwillig, km/h: bis zum ersten lenken gegenläufige Achsen mit, ab dem zweiten stehen sie gerade
let ANGETRIEBEN = [1, 1, 1, 1]
let KETTENBREITE = 0.36                       // gleich REIFEN (die Panzerung liest es)
```

**Wie es fährt**, rechnet `game2_core/fahrwerk.rs` aus diesen Zahlen selbst: Reifen, Stabilisator, Lenkung bei Tempo und die Höhe des Schwerpunkts (höchstens
`SPUR_JE[0]` / 1,05 über dem Boden) folgen aus Masse, Spur und Radstand. Dafür gibt es keine eigenen Angaben, auch `RUHE`, `AUS`, `EIN`, `EINSCHLAG`, `FEDER_JE` und
`BEOBACHTER` dürfen fehlen. `LENKEN` darf es nicht: ohne es steht jede Achse starr.

`game2 --test fahrwerk` nimmt jedes Fahrzeug mit `antrieb: "rad"`, das nicht gezogen wird, von selbst auf, sobald es in `arten.rs` steht. Rot ist es, wenn es auf ebenem
Boden durch Lenken oder Bremsen allein kippt, eine Seite hebt, mehr als 5 Grad wankt oder sein Heck wegrutscht. Dann stimmt meist eine der Zahlen oben nicht (Spur, Achsen,
`LENKEN`, Masse). `game2 --fahrwerk NAME` (der Dateiname ohne `.jfs`) schreibt die Tabelle dazu; gebacken sein muss dafür nichts.

Von Platz zu Platz: der Radkasten lässt dem Rad Raum, bei vollem Einschlag und ganz eingefedert (`--param lenkung=32`). Offene Wagen haben Sitze, Lenkrad,
Armaturen; Glas heißt `panzer_glas`. Ein Geländewagen und ein Lkw haben dünne Bleche (2 bis 6 mm) in `NAME_panzerung.jfs`: `KOERPER` für Motorhaube, Kabine,
Pritsche; `MODULE` `motor`, `getriebe`, `tank`, dazu `geschuetz` und `optik` am MG, `turmkranz` am Ring, `munition` eine kleine Kiste.
Der MG-Ring ist die Gruppe `turm` (Ursprung: die Mitte des Rings), Wiege und MG `rohr`, der Lauf `lauf`.

## Hubschrauber (`antrieb: "luft"`)

| Gruppe | Ursprung |
| --- | --- |
| `rumpf` | der Boden y = 0 unter dem Fahrwerk, z = 0 unter dem Hauptrotor; mit Stummelflügeln, Triebwerken, Raketenbehältern, Cockpit innen (Sitze, Instrumententräger, Steuerknüppel, Visier): der Pilot schaut aus dem Modell |
| `turm`, `rohr`, `lauf` | die Bordkanone: ihr Drehkranz (Ursprung die Mitte; hängt sie unter dem Bug, baut sie sich nach −y), die Schildzapfen, das Rohr |
| `rotor 1` | der Hauptrotor: Nabe, Gestänge, Blätter, der Kopf im Ursprung, die Drehachse y; ein Blatt nach +z. Die Blätter hängen in Ruhe leicht durch |
| `rotor 2` | der untere Rotor eines Koaxialhubschraubers |
| `heckrotor` | seine Nabe, die Achse entlang x; ohne, wo es keinen gibt; ein ummantelter (Fenestron) ebenso |
| `laufrad a`, `laufrad b` | die Räder des Fahrwerks (a Haupt-, b Bug- oder Heckrad) |
| `rakete` | **ein** Lenkflugkörper: die Mitte im Ursprung, die Nase nach +z |
| `antenne` | wo es eine Stabantenne gibt |

```js
let ANTRIEB = "luft"
let ROTOR = [3.84, 0.0]          // y, z der Nabe
let ROTOR_R = 6.5                // bis zur Blattspitze
let ROTOR_SINN = 1               // von oben gesehen gegen den Uhrzeigersinn: 1, mit ihm: -1
let ROTOR_NEIGUNG = 3            // der Mast nach vorn geneigt (Grad)
let ROTOR_2 = [3.1, 0.0]         // oder nil
let HECKROTOR = [0.35, 2.9, -7.4]     // die Nabe, oder nil
let HECKROTOR_R = 1.35
let HECKROTOR_NEIGUNG = 0        // freiwillig: seine Achse liegt so viele Grad schräg (die Scheibe oben nach links; UH-60M: 20)
let ACHSEN_Z = [0.9, -6.1]       // die Achsen des Fahrwerks; SPUR_JE: 0 für ein einzelnes Rad in der Mitte
let SPUR_JE = [1.0, 0.0]
let ROLLEN_ART = ["a", "b"]      // ein einzelnes Rad in der Mitte wird nur einmal gesetzt
let ROLLE_R = 0.35               // das Rad a; ROLLE_R_B das andere
let ROLLE_Y = 0.35
let ROLLE_R_B = 0.25
let PILOT = [0.0, 2.15, 1.7]     // sein Auge
let SCHUETZE = [0.0, 1.75, 3.2]  // das des Schützen
let OPTIK = [0.0, 1.35, 4.9]     // das Visier in der Nase (im Bezug des Rumpfs, nicht des Rohrs), knapp vor seinem Fenster
let BEHAELTER = [[2.0, 1.35, 0.6, 19], ...]   // ungelenkte Raketen: die Vorderseite jedes Behälters x, y, z und wie viele darin sind
let WANNE_MITTE / WANNE_HALB     // der Quader des Rumpfs bis zum Ende der Kabine (ohne Heckausleger)
let HECK_MITTE / HECK_HALB       // der Quader des Auslegers mit Leitwerk
let FEDER_JE = [0.227, 1.2, 1.573] // freiwillig: wie steif jede Achse gefedert ist (1 = alle gleich); so steht ein Flugzeug gerade, dessen Last nicht mitten
                                 // zwischen den Achsen liegt
let WRACK_HECK = [[mitte], [halb]] // freiwillig: das abgerissene Heck als Quader, wie `wrack turm …` im ausgebrannten Wrack liegt (sonst HECK_MITTE, HECK_HALB)
let TRIEBWERK = [[0.9, 3.0, -1.6], [-0.9, 3.0, -1.6]]   // wo das Abgas austritt
```

Die Schlüssel des Laufwerks, die es hier nicht gibt (SPUR, ARM..., GLIEDER...), entfallen; `DACH`, `TURM_X`, `TURM_Z`, `ZAPFEN`, `MUENDUNG`, `RUECKLAUF`,
`TURM_MITTE`, `TURM_HALB` beschreiben die Bordkanone. Wo im Rumpf ein Rad der ersten Art zweimal steht (`SPUR_JE` über 0), steht es links und rechts.

Fürs Spiel sind die Scheiben **durchsichtig** (`panzer_glas` ist es nicht: nimm ein eigenes Material `NAME_scheibe` mit `alpha`, siehe `stilprobe/material.jfs` oder das
Glas der Autos), damit man Piloten sieht und hinausschauen kann. Die Hauben sind Gelenke (`nutzen: "haube"`), das einziehbare Fahrwerk ebenso
(`"fahrwerk"`; das Rad gehört dann zur Gruppe des Gelenks und nicht zu `laufrad`).

`NAME_panzerung.jfs`: `KOERPER` mit den Gruppen `wanne` (der Rumpf) und `turm` (die Kanone); dünn: Haut 3 bis 5 mm, Cockpitwanne 10 bis 25 mm, Triebwerksverkleidung.
`MODULE` (Gruppe `wanne`): `motor` (zwei Triebwerke), `getriebe` (unter dem Rotorkopf), `tank`, `munition`, `rotor` (der Kopf), `heckrotor` (mit seiner Welle im
Ausleger), `cockpit` (zwei), `optik` (die Nase); `geschuetz` und `turmkranz` an der Kanone.

Die Wracks (`{wanne: …, turm: …}`, beide im Bezug des Rumpfs): `wanne` der Rumpf mit allem, was an ihm bleibt, `turm` der **abgebrochene Heckausleger** mit
Leitwerk und Heckrotor; das Spiel kann ihn getrennt legen. `beschaedigt`: hart gelandet, Fahrwerk eingeknickt, Blätter verbogen und abgebrochen, Einschüsse,
Scheiben gesprungen, eine Haube weg. `ausgebrannt`: das Gerippe mit verbogenen Spanten, geschmolzene Haut (Aluminium fließt als Pfütze), Triebwerke und
Rotorkopf als Klumpen darin, Blätter als verkohlte Streifen.

| | Dreiecke |
| --- | --- |
| Flugzeug heil mit `teile=1` | höchstens 110 000 (eine Last höchstens 1 500) |
| Hubschrauber heil mit `teile=1` | höchstens 110 000 (ein Rotor höchstens 9 000, eine Rakete höchstens 900) |
| Radfahrzeug heil mit `teile=1` | höchstens 90 000 (ein Rad höchstens 6 000) |
| ein Wrack | höchstens 170 000 |

## Flugzeuge mit festen Flügeln (`antrieb: "luft"`, mit `JET`)

Bei festen Flügeln steht in `NAME_masse.jfs` ein `JET`. Das Spiel verwendet dafür `game2_core/jet.rs`.
Die Beispiele im Ordner sind der Eurofighter (`eurofighter*.jfs`), die A400M (`a400m*.jfs`) und die Transall C-160 (`c160*.jfs`).

```js
let JET = {
  duesen: [[0.505, 2.170, -6.120], ...], duese_r: 0.428, blaetter: 14,   // die Ringe der Schubdüsen: Mitte, Halbmesser, wie viele Lamellen
  spitze: [5.470, 1.930, -3.300],                                        // die Spitze des linken Flügels (dort reißen die Wirbelfahnen ab)
  schirm: [0.0, 3.020, -6.280],                                          // wo der Bremsschirm hängt
  lasten: [{waffe: 1, ort: [4.760, 1.700, -1.900], gruppe: "last iris"}, ...],   // je Stück: die Nummer der Waffe in arten.rs, seine Mitte, seine Gruppe
}
```

- `lasten`: je Waffe so viele, wie `vorrat` in `waffen.rs` sagt, in der Reihenfolge, in der sie fallen. Was verschossen ist, verschwindet unter dem Flügel;
  am Versorger kommt es wieder.
- Gruppen mit `teile=1` zusätzlich: `duesenblatt` (**eine** Lamelle, das Scharnier im Ursprung, nach -z; das Spiel setzt sie `blaetter` mal um jeden Ring und
  neigt sie: im Leerlauf halb, bei vollem Schub eng, mit Nachbrenner weit) und je Art von Last eine Gruppe `last …`, ihre Mitte im Ursprung, vorn +z.
- `turm` ist die fest eingebaute Kanone; `TURM_X`, `DACH`, `TURM_Z`, `MUENDUNGEN` sagen, wo sie sitzt. Es gibt einen Platz: `PILOT`.
- Die Räder sind Gelenke an ihren Beinen, es gibt kein `laufrad`; `ACHSEN_Z`, `SPUR_JE`, `ROLLE_R`, `ROLLE_R_B` braucht das Fahrwerk im Spiel trotzdem.
- `WANNE_MITTE`, `WANNE_HALB`, `HECK_…`: hinten nicht bis zu den Düsen, sonst schlägt es beim Abheben auf.

Was der Flug stellt, hat `nutzen: "jet"`; das Spiel kennt es am Anfang des Namens:

| Gelenk | sein Wert |
| --- | --- |
| `canard …`, `flaperon …`, `seitenruder` | -1 bis 1 mal `bis`: Nicken, Rollen, Gieren; im Langsamflug hängen die Flaperons |
| `luftbremse` | 0 bis `bis` |
| `bein …` | `ruhe` ausgefahren, `bis` eingefahren |
| `klappe …` | `ruhe` bei ausgefahrenem Fahrwerk, `bis` bei eingefahrenem Fahrwerk. Beim Einziehen fahren erst die Beine und dann die Klappen |
| `rad …` | dreht sich mit dem Weg |
| `sitz` | steht still; er ist ein Gelenk, weil er mit dem Piloten hinausfliegt |

`haube` bleibt `nutzen: "haube"` (die Taste T am Boden, und mit ihr das Aussteigen). Zwei Haken in `fahrzeug_bau.jfs` helfen dem zusammengesetzten
Modell: `T.weitere()` baut, was an festen Plätzen hängt (Lamellen, Lasten), `stellung: fn(g)` in den Optionen gibt einem Gelenk seinen Wert nach eigener Regel (nil: wie
sonst). So zeigt `--param fahrwerk=0.4` Beine und Klappen so, wie das Spiel sie nacheinander fährt.

`MODULE`: `motor` (zwei: links zuerst), `fluegel` (je Seite eines: zerreißt er, trägt er nicht mehr), `ruder`, `tank`, `munition`, `cockpit`, `optik`, `geschuetz`.

Geprüft wird es ausgefahren, eingefahren und auf dem Weg dazwischen (`fahrwerk=1`, `0.9` … `0`: dort streifen Räder gern ihren Schacht), mit offener Haube (`auf=1`), mit den
Rudern an beiden Anschlägen und als Wrack.
Im Wrack ist `turm` das Leitwerk; das Spiel legt es für sich.

### A400M (L19)

Der Transporter hat vier feste Auslässe (`blaetter: 0`), leere Listen für Waffen und Lasten und vier Gelenke `propeller …` mit `art: "dauer"`.
Die Reihenfolge der Propeller entspricht der Reihenfolge der Motoren in `a400m_panzerung.jfs`. Die Achsen geben die gegensinnige Drehrichtung vor.
Fällt ein Motor aus, bleibt sein Propeller stehen. `landeklappe …` hängt von Fahrwerk und Geschwindigkeit ab, `querruder …` vom Rollen und `hoehenruder …` vom Nicken.

Am Boden öffnet T die Rampe, das obere Hecktor und beide hinteren Seitentüren. In der Luft schaltet T das Fahrwerk.
Zu Fuß öffnet T am Heck des stehenden Flugzeugs die Rampe. Der Ladeboden beginnt am Scharnier bei z = −7,70 m und liegt 1,50 m über dem Boden.
Die Rampe wird 6 m lang und 4,092 m breit in `game2_core/fracht.rs` abgebildet. Bei Änderungen am Modell die Kontaktflächen dort mit anpassen.

Mit Bild ab kommt man von der A400M zum Wolf auf dem Vorfeld. Gerade über die offene Rampe fahren und auf dem ebenen Boden anhalten.
V sichert das Fahrzeug und wechselt ins Cockpit. Auch beim Aussteigen oder Fahrzeugwechsel werden vollständig eingeparkte Fahrzeuge gesichert.
Die Nutzlast im Spiel beträgt insgesamt 37 t. Die Fahrzeuge müssen mit Wanne und Mündung zwischen Rampe und Schott passen. Gespanne vorher trennen.
Nach dem Landen anhalten, mit T öffnen und mit V das hinterste Fahrzeug übernehmen. Mit S rückwärts ausladen.
Der Gehtest und der Transportflug laufen in `--test jet`, das Ein- und Ausladen auf dem Vorfeld in `tests/munster/fracht.uis`.

Im Modellwerkzeug zeigt `--param auf=1 --cameras` den offenen Frachtraum in den Ansichten `rampe` und `laderaum`.
Mit `--param klappen=1` sind die Landeklappen voll ausgefahren. `--param propeller=20` dreht die Propeller um jeweils 20 Grad um ihre Achse.

Seine Dateien: `a400m_form.jfs` hat alle Formen als Tabellen (Rumpf, Heck mit der Öffnung, Heckkonus, Sattel über dem Flügel, Fahrwerkswulst, Gondel,
die drei Flächen) und die Helfer dazu; `a400m_zelle.jfs` schneidet daraus die Bleche mit ihren Fugen, Nieten, Klappen, Lichtern, Antennen und
Aufschriften; `a400m_cockpit.jfs`, `a400m_fluegel.jfs` (auch das Leitwerk), `a400m_triebwerk.jfs`, `a400m_fahrwerk.jfs` und `a400m_laderaum.jfs`
haben je ihren Teil; `a400m_wrack.jfs` baut beide Wracks aus denselben Blechen (`ohne`, `nur`, `getauscht` aus `luft_wrack.jfs`).
Eine Form ändert man in ihrer Tabelle: Bleche, Fugen, Spanten und Verkleidung innen gehen mit.
Fest sind nur die Maße, die `fracht.rs` hält: der Ladeboden 1,50 m hoch von z = −7,70 bis 9,88 m, die Rampe, die Wände innen bei x = ±2,06 m.

Das Hecktor hängt an seiner Hinterkante (z = −18,20 m) und klappt 20 Grad nach oben in den Rumpf; seine Träger sind zugleich die Arme.
`a400m_masse.jfs` und `a400m_panzerung.jfs` übersetzt das Spiel mit: Nach einer Änderung dort auch das Spiel neu bauen, nicht nur neu backen.

Das Budget ist 220 000 Dreiecke heil und 230 000 als Wrack statt 110 000 und 170 000: Das Flugzeug ist 45 m lang, man geht hinein, und innen wie
außen steht man davor. Gemessen: 214 178 heil, 174 470 beschädigt, 80 542 ausgebrannt. Was das im Bild kostet, steht in `docs/GAME2.md`.
Weitere Ansichten: `auge`, `unten`, `nachhinten`, `antrieb`, `fahrwerk`, `bug`, `pilot`, `tafel` (`--cameras`, mit `--param bild=…` nur einige).

### Transall C-160

Der kleinere Transporter: 32,4 m lang, 40 m Spannweite, 11,65 m hoch, zwei Propellerturbinen. Bedient wird er wie die A400M, dieselben Tasten.

| Datei | was darin steht |
|---|---|
| `c160_masse.jfs`, `c160_panzerung.jfs` | Maße, 29 Gelenke; Hülle und Module. Das Spiel liest sie selbst, darum nur Werte: kein `fn`, kein Aufruf |
| `c160_form.jfs`, `c160_material.jfs` | die Form von Rumpf, Flügel und Leitwerk, die Fugen; die Farben |
| `c160_zelle.jfs` | Bleche, Fenster, Cockpit, Türen, alles Kleine außen |
| `c160_laderaum.jfs` | Wände, Boden, Schott, Sitze und Netze, Decke, Rampe, oberes Tor mit seinen Armen und Lagern im Heckkegel |
| `c160_fluegel.jfs`, `c160_triebwerk.jfs`, `c160_fahrwerk.jfs` | Flügel, Klappen und Leitwerk; Gondel und Propeller; Verkleidungen, Beine, Räder, Klappen |
| `c160_wrack.jfs` | beide Wracks |

Der Laderaum beginnt am Scharnier der Rampe bei z = −5,90 m, endet am Schott bei 7,60 m und liegt 1,20 m über dem Boden. Die Rampe ist 4,2 m lang und
3,15 m breit. Diese Maße stehen noch einmal in `game2_core/fracht.rs` (`C160`): wer das Modell ändert, passt sie dort mit an. Es dürfen 16 t hinein,
höchstens 3,15 m breit und 2,95 m hoch, also Wolf und HMMWV, auch beide zusammen. Wer mit einem anderen Fahrzeug vor der offenen Rampe steht, liest, woran es liegt.

**Ein weiterer Transporter** braucht: ein `Laderaum` in `fracht.rs` (mit einer eigenen Ebene für seine Sperren, `welt.rs`), seine Zeile in `Art::laderaum()`,
Flugwerte in `jet.rs`, Gelenke mit `nutzen: "rampe"` und `nutzen: "tuer"`, einen Platz in `munster_hinstellen` (`app.rs`).

`modeltool c160.jfs --cameras --param bild=ganz,rampe,cockpit` zeigt einzelne Ansichten (17 gibt es), dazu `auf=1`, `klappen=1`, `propeller=20`,
`fahrwerk=0…0.9` (0 ausgefahren), `gelenk_NAME=WERT` (jedes Gelenk einzeln, Leerzeichen als `_`: `gelenk_rampe=15`) und `zustand=beschaedigt|ausgebrannt`.

### Pegasus

`pegasus_masse.jfs` sagt dem Spiel mehr als die eines Jets: `PULTE` (je Pult `sitz: [x, y, z, Grad]`, die Hüfte dessen, der dort sitzt; `art: "leitung"` für den Platz der
Leitung), `PULT_AUGE` (das Auge über der Hüfte) und `SCHIRME_PULT`, `SCHIRME_LEITUNG` (je Bildschirm sieben Zahlen im Rahmen des Sitzes: Ort, Drehung, Neigung, Breite,
Höhe; der erste zeigt die Karte). Das Spiel malt die Bilder selbst (`src/schirme.rs`), im Modell sind die Schirme dunkel.
Der Laufboden, die Wände, die Tür und die Treppe stehen je Art als `Raum` im Kern: `game2_core/pegasus.rs` (`PEGASUS`, `KASTEN`), `game2_core/awacs.rs` (`RAUM`, `KASTEN`; E-3A).
Der letzte Kasten ist immer die geschlossene Tür. Bei Änderungen an der Kabine dort mit anpassen; `--test kabine` und `--test awacs` gehen einmal durch und setzen sich auf die Plätze.

### E-3A AWACS

Dieselben Schlüssel wie beim Pegasus. Neue Namen von Gelenken, die `jet.rs` von selbst bewegt: `kuppel` (dreht sich dauernd, solange die Triebwerke laufen), `kolben …` (ein Federbein, das ohne Last ausfährt),
`klappe haupt …` (Klappen unter dem Hauptfahrwerk: nur offen, während sich die Beine bewegen).
Die Treppe ist mit 47 Grad zu steil für eine Schräge: im Spiel sind es Stufen (`Treppe::Stufen`).

## Zivile Wagen (`ziv_*.jfs`)

Die Autos des Landes stehen zu Hunderten herum, werden plattgefahren und sollen gefahren werden: darum bauen sie sich anders als die Fahrzeuge oben. Ein Wagen ist **eine Tabelle**
(`ziv_NAME.jfs`); `ziv_wagen.jfs` macht daraus fünf Stufen und das ausgebrannte Wrack in zwei. Bezug wie immer: Meter, vorn +z, +x links, Boden y = 0.

| Datei | baut | ihre Schlüssel |
| --- | --- | --- |
| `ziv_haut.jfs` | Bleche mit Fugen aus einem Raster auf einer Fläche: Kante mit Fase, Kehle, Loch, Glas | (nur Funktionen: `raster`, `platte`, `ring`, `grund`, `mittig`) |
| `ziv_karosse.jfs` | Haut: Band rings um den Wagen, Fensterhaus, Dach, Haube, Deckel | Kopf der Datei: Umriss, Seitenlinie, `zeilen`, `felder`, `saeulen`, `falze`, `muskel` |
| `ziv_licht.jfs` | Lampentöpfe mit Linsen und Glas, Leuchten, runde Augen, Grill, Kennzeichen | `scheinwerfer`, `leuchten`, `augen`, `runde`, `grill`, `schilder` |
| `ziv_rad.jfs` | Reifen mit Profil, sieben Felgen, Bremse | `felgen`: fuenf, doppel, zehn, turbine, stern, stahl, kappe |
| `ziv_klein.jfs` | Griffe, Spiegel, Wischer, Leisten, Antenne, Auspuff, Stoßstangen, Reling, Taxischild, Lichtbalken, eine glatte Chromplatte, wo andere ihr Zeichen tragen (keine Marken, nichts, was an eine erinnert) | im Kopf |
| `ziv_innen.jfs` | Armaturen, Uhren, Lenkrad, Pedale, Sitze, Gurte, Himmel, Verkleidungen | `innen` |
| `ziv_unten.jfs` | Boden, Achsen, Federn, Auspuffstrang, Motor | |
| `ziv_laderaum.jfs` | verkleideter Laderaum, Scharniere der Flügeltüren | |
| `ziv_masse.jfs` | was man zum Fahren wissen muss | unten |

**Namen der Teile** im GLB: `s0` (nah) bis `s4` (fern), `w0`, `w1` (ausgebrannt), dann die Gruppe: `karosse`, `haube`, `klappe`, `tuer vl|vr|hl|hr` (bei Transportern sind `hl`, `hr` die Flügeltüren
hinten), `schiebetuer l|r`, `rad vl|vr|hl|hr`, `scheibe v|h|lv|rv|lh|rh` (vorn, hinten, die der Türen: sie gehen mit ihrer Tür), `innen`, `lenkrad`, `zeiger tacho|dreh`, `motor`,
`licht abblend|tag|schluss|brems|rueckfahr|blink_l|blink_r|tacho|dach`. Dazu `gelenk NAME` für Maschinen und Lastwagen
(`laden.rs`, `GELENKE`: mast, innenmast, gabel, oberwagen, ausleger, stiel, loeffel, hubarm, schaufel, schild, vorderwagen, hinterwagen, mulde, trommel, ladebordwand, kran, leiter, schuettung, auflieger,
stuetzen, schneidwerk, haspel, rohr, rahmen, ruder, aussenborder). Nur `s0` hat alle; in `s1` gehen noch Türen, Haube, Klappe und Gelenke für sich. Das Spiel liest sie mit `bild_land/autos/laden.rs`:
`nah(ordner, art)` gibt die nahe Stufe Teil für Teil (`Gruppe`, `Teilstoff`, Netz im Bezug des Wagens, nicht im Bezug des Gelenks).

**Zum Fahren**: `ziv_NAME_masse.jfs` und `ziv_NAME_panzerung.jfs` schreibt `python tools/ziv_masse.py MODELTOOL` aus den Tabellen (`--check` prüft, ob sie noch stimmen); von Hand ändert sie niemand.
`Wagenart::texte()` gibt beide, `Bauart::aus` liest sie wie die der Militärfahrzeuge. Zu den Schlüsseln oben kommen (`game2_core/gefahren.rs`, `Zivilbau::lesen`):

```js
let AUSSTIEG = [[1.5, 0, 0.03, 90], ...]        // wo man links und rechts neben dem Wagen steht: x, y, z, Gier in Grad
let LENKRAD = {ort: [x, y, z], neigung: 24, halbmesser: 0.185, uebersetzung: 15}   // dreht sich um seine eigene Achse, um `neigung` um x gekippt
let UHREN = {tacho: [x, y, z], dreh: [x, y, z], neigung: 14, von: -135, bis: 135, kmh: 240, umdrehungen: 8000}   // im Modell stehen die Zeiger auf null (von)
let LICHTER = {abblend: [[x, y, z], ...], schluss: [...], brems: [...], rueckfahr: [...], blink: [...]}    // links; rechts dasselbe mit -x
let HAUS_MITTE = [..]; let HAUS_HALB = [..]       // der Kasten des Fensterhauses über WANNE_MITTE, WANNE_HALB
```

Räder rollen um x durch (±SPUR, ROLLE_Y, ACHSEN_Z), die vorderen lenken um y. Lampen leuchten mit dem Stoff `autos::stoffe::LEUCHTET`. `SEHSCHLITZ` ist das Auge des Fahrers, 0,65 m über der Hüfte.

**Aufwand**: `s0` 26 000 bis 33 500 Dreiecke, `s1` 4 000, `s2` 1 000, `s3` 500, `s4` 90; die Stufen wechseln bei rund 14, 36, 100 und 330 m (`autos/mod.rs`). Farben und Muster malt das Spiel
(`autos/stoffe.rs`: 14 Lacke, je gepflegt und verwittert; `autos/tafel.rs`: ein Bild für alles Kleine: Felgen, Uhren, Waben, Lampen, Schilder): ein Stoff des Modells ist nur ein Name.

### Lastwagen, Busse, Maschinen, Boote, Bahn

Was keine Karosserie aus einem Blech hat, baut sich an einer **Werkbank** (`ziv_teil.jfs`): `K = T.bank(add, nr, gross)` und `ziv_geraet.jfs`: `G.bauen({L, B, H, felge, gross, teile: fn(K) {..}, masse: M}, NAME)`.
Jeder Baustein bekommt K und lässt sich von selbst weg, wenn er in der Stufe kleiner als ein Anteil von `gross` ist; `wichtig: 1.6` hält ihn länger, `bis: 2` höchstens so lange, `s: true` spiegelt ihn, `f` ist
die Fase (nur nah), `g` die Gruppe.

| Datei | baut |
| --- | --- |
| `ziv_teil.jfs` | Kiste, Balken, Stab, Rohr, Platte, Wand mit Fenstern, Drehkörper, Zylinder, Schrauben, Seil, Taurolle, Geländer, Räder, Sitz, Lenkrad, Uhren, Leuchten, Kennzeichen, Kette, Lamellen, Warnstreifen, Aufbau, Dach |
| `ziv_maschine.jfs` | Raupenlaufwerk, Kabine, Oberwagen, Arm, Löffel, Schaufel, Haube, Tritte, Griffe |
| `ziv_lkw.jfs` | Fahrerhaus (auch flach und breit für den Autokran, mit zweiter Reihe für die Feuerwehr, mit hohem Dach für den Sattelzug), Fahrgestell, Kotflügel, `masse` |
| `ziv_bus.jfs` | beide Busse aus einer Tabelle: Seiten mit Türen, Fenstern, Radhäusern, Sitze, Stangen, Fahrerplatz |
| `ziv_boot.jfs` | Rumpf aus einer Form (Spanten u, Höhe t), Kiel, Spiegel, Innenschale, Deck, Scheuerleiste, Fender, Klampen, Reling, Rettungsring, Anker, `masse` |
| `ziv_bahn.jfs` | Radsatz, Drehgestell, Puffer und Kupplung, Untergestell, Bremsrad, `masse` |

Bezug: bei Booten ist y = 0 der Wasserspiegel (`Mass.tief` sagt, wie tief es geht), bei der Bahn die Schienenoberkante.

1. **Bewegliches** hat eine Gruppe `gelenk NAME` und in `M.gelenke` eine Zeile `[Gruppe, Ort, Achse, "dreh"|"schub", von, bis, 0, Tempo, wozu]`. `wozu` steht dort in den Worten des Skripts (hub, kippen, turm,
   knick, schild ..); `ziv_geraet.jfs` (`NUTZEN`) übersetzt es in die des Spiels (meist `arm`). Ein Auflieger (`anhaenger`) wird `SATTEL`, sein Drehpunkt.
   Türen von Kabinen gibt `N.tueren(KABINE, x, z)` (vorn angeschlagen); am Bus gehen die Flügel ganz vorn auf (`tuer vr`, `tuer hr`). Steht die Kabine auf einem Oberwagen, so drehen sich `innen`, `lenkrad`,
   ihre Türen und Scheiben mit ihm; beim Autokran gilt das für `tuer hl`, beim Knicklader hängt die Kabine am Hinterwagen.
2. **Zum Fahren** schreibt `tools/ziv_masse.py` auch ihre Tabellen; `Wagenart::texte()` kennt 37 Arten. Umrisse der Körper dürfen einspringende Ecken haben: die Tabelle lässt sie weg (`_konvex`), eine Kette
   bekommt fünf Laufrollen. Die der Boote (`ANTRIEB = "boot"`) und der Lok (`"keiner"`) liegen bereit, das Spiel liest sie noch nicht (`Bauart` kennt keinen Antrieb für sie).
3. **Stoffe**: erst einen Namen aus `ziv_material.jfs` nehmen. Ein neuer braucht einen Platz in `autos/tafel.rs` (`DINGE`), sonst wird er grau. Rumpf, Planken, Segel, Plane, Stahl, Ladung, Stroh haben Muster
   der Landschaft (`autos/stoffe.rs`); am Rumpf malt die Höhe über dem Wasser Algen, Wasserpass und Unterwasserfarbe.
4. **Eine neue Art**: Skript, Zeile in `content/modelle_munster.txt`, Zeile in `game2_core/autos.rs` (Maße, Umriss, Achsen; ans Ende, `ZAHL` zählt mit), Farben in `eigene`, ein Platz in `genau` und `von_ding`.
5. Fugen: mindestens 9 mm zwischen zwei Linien eines Rasters und 14 mm für einen Rahmen, sonst fallen die Fasen übereinander (die Prüfung meldet Dreiecke ohne Fläche; `--param suche=1` sagt, in welchem Stück).
   `geom.region(umriss, dick)` reicht von 0 bis `dick`; `liste.reverse()` dreht die Liste selbst um.
6. **Radkästen**: wie tief ein Kasten steht, sagt nur `bau.kasten_x(W, achse)` (vorn hat das Rad auch bei `einschlag` Platz). Was innen an der Haut läuft (Wand, Boden, Rückwand, Matten), endet an ihm:
   `kaesten(W)` in `ziv_innen.jfs`. Leisten und Böden der großen Wagen unterbricht `T.stuecke(a, b, lücken)`. Vor einer Felge steht nichts, auch keine Stoßstange, kein Einstieg: `game2 --test autos --teil felgen
   [--zivil MODELLE]` zählt es für alle Arten, vorn bis 36 Grad eingeschlagen, und nennt die Stelle.
7. Ansehen: `--param stufe=s0`, `--param "blick=x,y,z,tx,ty,tz,Winkel;..."`, `--param zahl=1` (Dreiecke je Teil); im Licht des Landes `game2 --autos-bilder DIR --zivil MODELLE --art NAME --nur bogen,innen,stufen,film,wracks`.

**Aufwand**: Boote und Maschinen 10 000 bis 30 000 Dreiecke nah, Lastwagen und Bahn bis 40 000; alle 59 Arten in allen Stufen 94 MB Netze und 57 MB Bilder auf der Karte. Was sich verbiegen lässt, liegt gepackt im
Hauptspeicher (`autos/packen.rs`, 123 MB) und geht erst auf, wenn ein Wagen dieser Art nahe steht.

**Wo sie stehen** sagt `landstrich` (`abgestellt.rs`, `boote.rs`): `Dingart` ist eine Familie, `wurf` ihr Würfel; ist darin das Bit `GENAU` gesetzt, sagen die untersten vier Bits, welche Art der Familie
(`autos.rs`, `genau`). `abgestellt::aufraeumen` rückt am Ende beiseite, was ineinander, in Häusern oder im Wasser stünde; `boote.rs` legt Boote an Kais, Stege und Bojen, mit Wasser unter dem Kiel und einem Spalt für die
Fender. Beide zählen in `pruefen` nach.

## Prüfen

Wie in `PANZER.md`; dazu jedes Gelenk an beiden Anschlägen und in der Mitte, die Räder bei vollem Einschlag (`--param lenkung=1` mal `EINSCHLAG`), der Rotor über dem
Heck (`--param rotor=…`): nichts stößt an. `--pruefen` ergibt immer **0 Befunde**.

## Besondere Schlüssel in `NAME_masse.jfs` (alle freiwillig)

```js
let LUKE_AN = "wanne"            // die Luke des Kommandanten sitzt im Dach und dreht sich nicht mit der Waffenstation (bauen(..., {luke_an: "wanne"}))
let KANONE_GIER = [-9, 2]        // wie weit eine Bordkanone schwenkt und sich hebt (Grad); die Werte im Spiel stehen in arten.rs
let KANONE_HOEHE = [-37, 3]
let SEIL = [0.0, 0.9, -4.1]      // ein Bergepanzer: wo das Seil der Winde austritt (Bezug der Wanne); V hängt an und ab
let BRUECKE = {breite: 4.0, gelenk: "senken", profil: [[19.5, 0.05], [16.5, 0.9], [-3.5, 0.9], [-6.5, 0.05]]}
                                 // ein Brückenleger: die Fahrbahn der ganzen, ausgefahrenen Brücke im Bezug des genannten Gelenks: [z, y] von vorn nach hinten
let WASSER = {watet: 1.2}        // so tief (m) fährt es durchs Wasser, tiefer läuft es voll und sinkt; mehr dazu unten, „Wasser"
let WERKZEUGE = [                // was Erde bewegt: das Gelenk, die Mitte der Schneide in seinem Bezug (bei Wert 0), ihre Breite entlang x
  {gelenk: "schild", kante: [0.0, 0.02, 0.3], breite: 3.7, art: "schild"},     // schiebt beim Vorwärtsfahren
  {gelenk: "loeffel", kante: [0.0, -0.9, 0.5], breite: 1.2, art: "loeffel"},   // gräbt, fasst gut einen Kubikmeter, schüttet woanders aus
]
```

```js
let KNIET = 1.15                 // ein Transportflugzeug: so tief kniet es zum Laden (m); der Laderaum selbst steht in game2_core/fracht.rs
let FOLGT = ["bugrampe", "heckrampe"]   // Gelenke, die erst aufgehen, wenn alles andere offen ist, und zuerst wieder zugehen
let GABEL = {oben: -0.610, dick: 0.058, von: 0.345, bis: 2.195, halb: 0.085, traegt: 6000, weit: 1.20, kopf: 2.100}
                                 // ein Stapler: die Zinken im Bezug des Trägers, wie sie auf dem Boden liegen: Oberkante, Dicke, Anfang und Ende (z), halbe Breite;
                                 // was sie tragen (kg), mit dem Schwerpunkt so weit vor ihrem Rücken; der Kopf des inneren Masts über dessen Bezug
let PRITSCHE = [1.320, -3.500, 3.420, 1.160]   // ein Anhänger für Lasten: Höhe der Ladefläche, von z bis z, halbe Breite
```

Ein Gelenk mit `nutzen: "mit"` bewegt niemand: `wie: "heben"` nennt das Gelenk, dem es folgt (der innere Mast dem Gabelträger, der zweite Zinken dem ersten).

Ein Beobachtungskopf auf einem Mast (`game2_core/mast.rs`, Vorbild `fennek*.jfs`): das untere Rohr ist ein Gelenk mit `art: "schub"`, `nutzen: "mast"`, das obere
folgt ihm mit `nutzen: "mit"`; darauf sitzen zwei Gelenke mit `nutzen: "kopf"`, erst das Drehen (ganz herum), dann das Nicken. `MAST_AUGE = [x, y, z]` in der
Massendatei nennt das Auge im Rahmen des zweiten. Dazu gehören `BEOBACHTER` (sein Platz, F4) und in der Panzerung ein `optik` der Wanne: der Kopf als Teil im Schaden.
Taste, Sicht, Karte und Besatzung folgen daraus. `NEBEL_AN = "wanne"`: Die Nebelbecher sitzen an der Wanne und drehen nicht mit dem Turm.
Drehen sich beide, läuft es im selben Verhältnis: Ist das andere auf halbem Weg, ist es das auch (die Flügel des Pflugs vom Keiler).

Ein Minenräumpanzer hat Werfer für Räumschnüre. Alles daran sind Gelenke mit `nutzen: "schnur"`, die das Spiel bewegt (`raeumschnur.rs`):

```js
let RAEUMSCHNUR = [
  {folge: ["klappe links", "werfer links"], // was nacheinander aufgeht, bevor die Rakete geht, und rückwärts wieder zu
   rakete: "rakete links",                  // sie läuft auf ihrer Schiene davon (schub) und ist dann fort
   leine: "leine links",                    // die gefaltete Schnur im Kasten: ist sie fort, zeichnet das Bild sie nicht (auch eine Liste von Namen)
   heck: [0, 0, 0.02],                      // wo die Schnur an der Rakete sitzt, im Bezug der Rakete
   austritt: [0.590, 2.440, -1.300]},       // wo sie aus dem Kasten kommt, im Bezug der Wanne
]
```
Ein Sanitätsfahrzeug (`game2_core/sanitaet.rs`, Vorbild `sani_dreiachs*.jfs`) erkennt das Spiel an `BLAULICHT`; damit zielt auch keine Besatzung mehr darauf:

```js
let BLAULICHT = [[0.8, 3.05, 2.78]]   // die Mitte jeder blauen Haube; benachbarte blitzen im Wechsel
let BLAULICHT_BREIT = [0]             // je Haube: 0 rund, sonst die Breite des Balkens entlang x (m)
let FOLGT = ["auszug"]                // die Trage kommt erst, wenn alle Türen offen sind, und fährt zuerst zurück
```
Die Trage sind zwei Gelenke: `auszug` (`art: "schub"`, `nutzen: "auf"`) und darauf `trage` mit `nutzen: "mit"`, `wie: "auszug"` und dem eigenen Schlüssel `ab`: Ist der Auszug so weit
draußen (m), beginnt sie sich zu neigen, ganz draußen steht sie bei ihrem `bis`. Die Hauben zeichnet das Modell dunkel; ihr Leuchten legt `bild_sanitaet.rs` darüber, passend zu
`balken` und `rund` in `sani_teile.jfs`.

Ein Lkw mit offener Pritsche hat `LADEFLAECHE`, Gelenke `bordwand l`, `bordwand r` und `heckklappe` und kein Gelenk `plane` (Vorbild `lkw_zwei*.jfs`).

Die Wände eines Anhängers mit `PRITSCHE` sind Gelenke mit `nutzen: "bordwand"`; ein Anhänger ohne Waffe lässt `MARSCH_TURM`, `MARSCH_ROHR` und
`SCHWENK_ROHR` weg (das Vorbild ist `versorgungsanhaenger*.jfs`).

Die Gelenke mit `nutzen: "arm"` bewegt der Spieler in der Reihenfolge der Liste (Tasten 1 bis 9, W S); das erste, dessen Achse senkrecht steht, dreht
er mit A D.

Eine Brücke (`nutzen: "legen"`) besteht aus ihren Stücken, die am Gelenk `BRUECKE.gelenk` hängen (zwei Hälften), und aus dem, was sie trägt. Die Taste V fährt ein
Gelenk nach dem anderen von `ruhe` nach `bis`: zuerst die Stücke (die vordere Hälfte schiebt sich vor, die hintere senkt sich in ihre Linie), dann die übrigen in der
Reihenfolge der Liste (der Schlitten fährt hinaus, **als letztes** senkt ein Gelenk die Brücke, bis ein Ende aufliegt). Dann liegt sie: das Spiel legt beide Enden auf
den Boden, die Stücke bleiben dort, der Träger fährt allein heim: ein Gelenk nach dem anderen, umgekehrt wie hinaus (eine Stütze, an der nichts hängt, sofort). Aufgenommen wird sie von jedem der beiden Enden aus; darum sieht sie von beiden gleich aus.

## Wasser (`game2_core/wasser.rs`)

```js
let WASSER = {
  watet: 1.2,                                       // so tief fährt es durchs Wasser (m über dem Boden, auf dem es steht)
  rumpf: [[-1.5, 0.45, -3.2, 1.5, 1.55, 3.1],       // nur wer schwimmt: was von ihm Wasser verdrängt, als Kästen [x0, y0, z0, x1, y1, z1] im Bezug des Modells,
          [-1.2, 0.60, 3.1, 1.2, 1.40, 3.9, 0.5]],  //   mit einer siebten Zahl: wie viel des Kastens dicht ist (0 bis 1; ein schräger Bug etwa die Hälfte)
  antrieb: "schraube",                              // "schraube", "strahl" oder "kette" (sie paddelt); ohne Angabe: Ketten paddeln, Räder haben eine Schraube
  tempo: [2.8, 1.2],                                // so schnell schwimmt es vor und zurück (m/s); eine Zahl allein: zurück 0,45 davon
  schub: [[1.06, 0.83, -3.08], [-1.06, 0.83, -3.08]],  // wo die Propeller oder Strahlen schieben (Pflicht für "schraube" und "strahl"; zwei: sie lenken mit ihrem Unterschied)
  lenz: [[1.01, 2.52, -0.20], [-1.01, 2.52, -0.20]],   // wo die Lenzpumpen das Wasser hinauswerfen, zur Seite, auf der das Rohr liegt
  auge: [0.52, 2.80, 1.95],                         // wem das Schwallbrett die Sicht nimmt (Winkelspiegel oder Frontscheibe): der Kopf des Fahrers in seiner offenen Luke, solange es steht
  innen: [[-3.28, 0, 0], [1.66, 1.46, 2.91], [2.30, 0.97, 2.36]],  // wer Scheiben hat: der trockene Innenraum, sonst läge die Wasserfläche darin: ab welchem z, dann in
}                                                   //   zwei Höhen [y, halbe Breite, bis z]; dazwischen gerade.  Alles zwischen Innen- und Außenhaut: darüber hinaus fehlte draußen Wasser
```

Alles ist freiwillig. Ohne `WASSER` watet ein Kampfpanzer (Kette, über 30 t) 1,2 m tief, eine leichtere Kette 1,0 m, ein Lastwagen (über 5,5 t) 0,8 m, ein leichter Wagen und ein Anhänger 0,6 m.
Ohne `rumpf` schwimmt es nicht: Tiefer als `watet` läuft es voll. Mit `rumpf` muss er mehr als das 1,1-fache des Gewichts tragen (Prüfgruppe `fluss`, Teil `angaben`): Raum aller Kästen in m³ mal 1000 kg.
Wie tief es liegt, folgt daraus: Eintauchtiefe = Gewicht / (1000 kg/m³ × Fläche der Kästen von oben). Heil schwimmt es waagerecht, auch wenn die Mitte der Kästen vor oder hinter `WANNE_MITTE` liegt (`schwimmen::trimm`: so ist es beladen); schief liegt es erst durch Löcher, Wellen und Schub.

**Was sich fürs Wasser bewegt**, sind Gelenke mit eigenem `nutzen` (`game2_core/schwimmen.rs`):

| `nutzen` | tut |
|---|---|
| `"schwimmen"` | steht an Land auf `ruhe`, schwimmbereit (Z) auf `bis`: Schwallbrett und Streben, Strahldeckel, Ansaugmast, Lenzrohre. Bereit ist es, wenn alle dort sind |
| `"propeller"` | dreht sich mit dem Schub, Art `"dauer"`; `tempo` in Grad je Sekunde bei voller Fahrt |
| `"ruder"` | folgt dem Lenken und dreht den Schub mit; ohne Ruder lenken zwei Schubpunkte mit ihrem Unterschied, bei einem allein die Vorderräder |

Die Luke des Fahrers (`fahrerluke` oder `luke fahrer`) geht dabei auf, wenn `auge` dasteht. Ein Fahrzeug aus zwei Wagen (`GLIED`) gibt beiden ihr `WASSER`; bereit gemacht
und gelenkt wird der vordere. Bilder mit allem draußen: `modeltool ..._heil.jfs --param wasser=1`, geprüft wird es auch so (`--pruefen`). Prüfgruppe: `schwimmen`.

## Schwimmbrücken (`game2_core/schwimmbruecke.rs`, `brueckenbau.rs`, `faltbruecke.rs`)

Wer `PONTON` nennt, ist ein Glied: Er schwimmt, klappt seine Schwimmkörper aus, koppelt an seinesgleichen und legt Rampen. `WASSER` braucht er auch (der Rumpf allein, eingeklappt).
Alles steht im Bezug des Fahrzeugs, Kästen sind `[x0, y0, z0, x1, y1, z1]`. **Enden** heißen 0 und 1: bei `quer: 1` ist 0 links (+x) und 1 rechts, bei `quer: 0` ist 0 vorn und 1 hinten.

```js
let PONTON = {
  bauart: "m3",                  // nur gleiche Wörter koppeln
  quer: 1, gleich: 1,            // die Fahrbahn läuft quer über das Fahrzeug (0: längs); gekoppelt zeigen alle in dieselbe Richtung (0: auch andersherum)
  teilung: 6.57,                 // so weit liegen die Mitten zweier gekoppelter auseinander
  hoehe: 2.34, mitte: 0.0,       // die Fahrbahn über y = 0; ihre Mitte auf der anderen Achse
  deck: [[-1.7, 2.04, -4.3, 1.7, 2.34, 4.3]],        // worauf man fährt und geht
  deck_enden: [[[1.7, 2.04, -4.3, 3.285, 2.34, 4.3]], [[-3.285, 2.04, -4.3, -1.7, 2.34, 4.3]]],   // was davon erst ausgeklappt da ist, je Ende
  schwimmer: ["schwimmer l", "schwimmer r"],         // die Gelenke, die ausklappen (alle von ruhe nach bis)
  folge: 1,                      // eines nach dem anderen in dieser Reihenfolge, zurück umgekehrt (ohne: zugleich)
  auf: [{gelenk: "schwimmer l", kasten: [1.735, 0.78, -5.44, 3.28, 1.74, 5.4, 0.9]}],   // was ausgeklappt zusätzlich trägt (siebte Zahl: wie dicht);
                                 //   ohne: "rampe v": nur solange dieses andere Gelenk ruht
  strahlen: ["strahl v"],        // Düsen, die sich beim Fahren mitdrehen
  riegel: [{gelenk: "riegel", ende: 0}],             // fährt beim Koppeln in den Nachbarn
  scharnier: 1.713, lang: 8.6, halb: 1.98,           // die Rampen: wie weit von der Mitte sie hängen, wie lang, halb so breit
  gehoben: 82,                   // so steil stehen sie über dem Wasser (Grad; ohne: flach angehoben)
  tempo: [2.8, 1.7, 1.5],        // ausgeklappt vor, zurück, quer (m/s)
  traegt: 55000,                 // was auf einem allein stehen kann (kg, für die Anzeige)
  ueberspuelt: 0.15,             // so tief darf die Kante unter Wasser, ehe es vollläuft (m; ohne: -0.06, so viel muss herausschauen)
  umriss: [3.24, 6.35, -0.15],   // ausgeklappt auf dem Wasser: halbe Breite, halbe Länge, Mitte in z
}
```

Die Rampen sind entweder Stücke, die ein Kran legt, oder klappen selbst aus:

- `rampen: [{gelenk: "rampe l", ende: 0, dreh: 180}, {gelenk: "rampe m"}]`, höchstens drei: die Gruppen der Stücke, an welches Ende sie gehören (ohne `ende` an jedes), wie sie
  dafür gedreht werden; `spuren`: wo sie quer liegen. `kran: {gelenke: [drehen, heben, auszug 1, auszug 2, haken], kurz: 4.45}` trägt sie, `kurz` ist seine kleinste Ausladung.
  `hubboden` füllt den Platz des mittleren Stücks.
- `klappen: [{ende: 0, gelenk: "rampe v", eben: 180, sinn: -1, …}]`: bei `eben` Grad liegt sie waagerecht, `sinn` sagt, wohin sie sich senkt. `vorher`: Gelenke, die erst gehen;
  `ab` und `nachher`: ab diesem Winkel gehen die (eine Spitze klappt aus, während die Rampe steht); `mit`: läuft mit (die Rampe der zweiten Spur); `hebt`, `hoch`: dieser Schwimmkörper
  hebt sich dafür so weit; `raum`, `raum_bei`, `raum_auf`: diese Gelenke schwenken nur, wenn er bei `raum_bei` und die Rampe bei `raum_auf` steht.

**Glieder ohne Motor** (Faltbrücken: `irb`, `pmp`; `ANTRIEB = "gezogen"`, eine Achse nur auf dem Papier): `zu` wie `auf`, aber für das gefaltete Paket; `gefaltet`: so viele Körper der
Panzerung stehen für das Paket, die übrigen für das ausgeklappte Glied; `mitwasser` (kg): Wasser, das sich mitbewegt, macht es träge, nicht schwer; `stuetzt`: am Ufer stützen die Rampen ihr
Ende so viel stärker. **Ein Boot** hat `boot: 1`, dieselbe `bauart`, keine Schwimmkörper und keine Rampen: Es fasst mit dem Bug die Seite eines Glieds (die halbe `teilung` ist, wie weit vor seiner Mitte das Glied dann beginnt).
**Ein Lastwagen** nennt, was er trägt: `let LADEGESTELL = {bauart: "irb", unten: [0.0, 1.66, -3.125], heck: -4.95}`: die Mitte der Unterseite des Pakets und z der letzten Rolle.

Ein neues Glied kommt in `brueckenbau::STEHEN` (die Plätze am Ufer), ein neuer Zug aus Lastwagen, Glied und Boot in `faltbruecke::ZUEGE`. Prüfen: `--test schwimmbruecke --art NAME` (`--teil angaben` zuerst: Tragkraft, Fugen,
Rampen, Überschneidungen), `modeltool … --pruefen` in jeder Stellung,
die es im Spiel einnimmt: eingeklappt, ausgeklappt, jede Rampe gelegt (die Parameter stehen oben in jedem Modell, etwa `schwimmt=1`, `rampen=links`).

## Blick und Zielen (`game2_core/sicht.rs`, `src/visier.rs`)

Was ein Fahrer und ein Richtschütze sehen, leitet das Spiel aus den Maßen ab; beides lässt sich nennen, wenn das nicht passt:

```js
let FAHRERSICHT = "weit"         // "schlitz" (Tiger), "winkelspiegel" (Kette: drei schmale Spiegel, Kopf ±12 Grad), "weit" (gepanzertes Radfahrzeug: drei breite,
                                 // Kopf ±28 Grad), "kabine" (Rad mit INSASSEN oder GABEL: die eigenen Augen, ringsum, ohne Rahmen),
                                 // "luke" (steht der eigene Schild vor den Spiegeln: der Fahrer sieht mit dem Kopf aus der offenen Luke, Gelenk "fahrerluke")
let ZIELART = "kimme"            // "fernrohr" (Strichbild mit Fallmarken), "rechner" (die Kanone hält selbst vor), "kimme" (offenes MG über Kimme und Korn),
                                 // "station" (Kamera einer Waffenstation auf dem Bildschirm)
```

- `SEHSCHLITZ` ist beim Winkelspiegel dessen Glas; das Auge sitzt von selbst 25 cm dahinter im Fahrzeug. In einer Kabine ist es das Auge des Fahrers: 0,78 m
  über seiner Hüfte (`INSASSEN[0]`), etwa 6 cm vor dem Kopf; bei "luke" das Auge über dem offenen Rand. Nichts Eigenes darf in der Mitte des Bildes stehen.
- `OPTIK` eines offenen MGs liegt **hinter der Kimme auf der Höhe der Kornspitze** (x = 0; daran erkennt das Spiel die `kimme`): dann steht die Spitze in der Mitte
  des Bildes, und dorthin geht der Schuss. Die Kimme bleibt mit dem Grund ihrer Kerbe 5 bis 10 mm darunter, der Deckel und das Gehäuse tiefer. Eine Station oder
  Turmoptik sitzt daneben (|x| über 0,04), knapp vor ihrem Fenster.
- Was am eigenen Fahrzeug vor das Rohr kommen kann (Kran, Brücke, Plane, Luke), steht in `schussfeld.txt`, ausgerechnet aus den gebackenen Modellen:
  `game2 --schussfeld DATEI --munster WELT [--nur NAME,..]`. Dort hebt sich das Rohr von selbst darüber, sodass Schuss und Sichtlinie frei sind; wo keine Höhe frei ist, schießt es nicht. Nach einer Änderung an solchen Teilen neu rechnen.
- `MUENDUNGEN`, `TURM_MG` und `BUG_MG` liegen am Ende ihres Rohrs, höchstens 15 cm vom Rand des Modells. Der Schuss geht von dort ins Fadenkreuz.
- Eine neue Art mit Kanone oder MG, auch ein Flugkörper auf eigenem Dreibein (sein Koffer steht daneben am Boden), bekommt ihre Zeile in `schussfeld.txt` (keine Ausgabe heißt: ringsum frei, dann keine Zeile). Ein Hubschrauber braucht keine;
  hängt seine Kanone neben dem Rumpf (`TURM_X` über 0,5 m), dreht sie von selbst kaum zum Rumpf hin.
- Geprüft wird alles in `game2 --test visiere --munster WELT`; `game2 --visiere DATEI --munster WELT --nur NAME` schreibt die Zahlen eines Fahrzeugs: ob jede Waffe in
  14 bis 1200 m ihr Visier trifft, ob der Schuss durchs eigene Fahrzeug geht, was das Bild verdeckt.
