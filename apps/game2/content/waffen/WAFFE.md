# Eine Waffe des Spielers (Munster)

Der Bauplan der 58 Waffen, die der Spieler zu Fuß trägt: welche Dateien jede hat, in welchen Gruppen das Modell entsteht, welche Punkte und
Zahlen das Spiel aus ihr liest und wie man sie prüft. Es sind Requisiten, keine Nachbauten: nur das Äußere, kein Innenleben, keine Namen von
Herstellern, keine Zeichen einer Armee. Ihre Gestalt haben seit dem 24.12.2026 alle 58 aus J4FFs Spiel DAY ZERO (unten, „Nach J4FFs Modellen“).

Der Bezug ist überall derselbe: Meter, y nach oben, **vorn (zur Mündung) +z, +x links**, der **Ursprung oben in der Mitte des Griffs der
rechten Hand** (beim Pistolengriff dort, wo die Hand zwischen Daumen und Zeigefinger anliegt; bei Panzerfaust und Stinger am Abzugsgriff des
Griffstücks).

## Dateien

| Datei | Inhalt |
| --- | --- |
| `NAME.jfs` | das Modell: Materialien, die Gruppen, `bau.bauen(M, {waffe, gelenk})`, `bau.kameras(M)`, `model.budget` |
| `NAME_masse.jfs` | Name, Art, Zahlen, Punkte, Gelenke (unten); nur Literale: Zahlen, Texte, Listen, Maps. Das Spiel liest die Datei selbst |
| `waffe_bau.jfs` | stellt die Gruppen zusammen, die Passung, die Kameras (für alle) |
| `waffe_werkzeug.jfs`, `waffe_fein.jfs` | Seitenansichten mit Fasen auf beiden Seiten, Querschnitte, Drehkörper; das feinere Werkzeug mit runden Ecken und Abrieb |
| `visier_fein.jfs`, `optik_fein.jfs`, `praezision_teile.jfs` | unsere Visiere auf J4FFs Waffen: Rotpunktvisier als Kasten und als Rohr; kurzes Zielfernrohr mit Rotpunkt darauf; Zielfernrohr in Ringen |
| `gp_teile.jfs`, `sd_teile.jfs` | GP-25 und GP-34: der Werfer unter dem ganzen Gewehr einer anderen Datei |
| `waffe_material.jfs` | die Materialien aller Waffen (`waffe_…`); dazu `panzer_dunkel`, `panzer_optik`, `panzer_gummi` aus `../fahrzeuge/panzer_material.jfs` |
| `vorlage.jfs` | die Waffen nach J4FFs Modellen: ihre Teile in den Gruppen, ihre Bilder als Stoffe (unten) |

Die ersten neun; alle 58 stehen in `../modelle_munster.txt` (`munster_waffe_*`):

| | Name | Datei | Art | Länge |
| --- | --- | --- | --- | --- |
| W01 | G95 | `g95` | Sturmgewehr, RAL 8000 | 0,89 m |
| W02 | G36 | `g36` | Sturmgewehr | 1,00 m |
| W03 | M4A1 | `m4a1` | Sturmgewehr | 0,84 m |
| W14 | MP7A2 | `mp7a2` | Kurzwaffe der Besatzungen | 0,64 m |
| W21 | MG5 | `mg5` | Maschinengewehr | 1,14 m |
| W27 | G28 | `g28` | Präzisionsgewehr, RAL 8000 | 1,05 m |
| W42 | HK69A1 | `hk69a1` | 40-mm-Granatwerfer | 0,68 m |
| W48 | Panzerfaust 3 | `panzerfaust_3` | Panzerabwehr | 1,19 m |
| W59 | FIM-92 Stinger | `fim_92_stinger` | Schulter-Flugabwehr | 1,53 m |

## Die Gruppen

Jede Gruppe ist eine Liste von Teilen `{m, mat, name}`; jeder Name beginnt mit dem Namen der Gruppe und einem Leerzeichen
(`"magazin koerper"`). Kein Gruppenname ist der Anfang eines anderen. `waffe` ist alles, was fest ist, im Bezug der Waffe. Jede andere Gruppe
gehört zu einem Gelenk und entsteht **im Bezug dieses Gelenks** (die Achse durch den Ursprung, so wie es bei Wert 0 steht).

| Gruppe | was es ist | wie es sich bewegt |
| --- | --- | --- |
| `verschluss` | der Verschlussträger im Auswurffenster (beim MG5 im Trog unter dem Deckel) | `schub` nach hinten |
| `ladehebel` | Spannhebel, Ladehebel | `schub` nach hinten |
| `fang` | der Fang des Verschlusses | `dreh` um eine Achse quer |
| `abzug` | das Blatt, das Lager darüber | `dreh` um x, zieht nach hinten |
| `sicherung` | der Hebel (links, bei 0 nach vorn), die Welle, rechts der zweite | `dreh` um −x; `SICHERUNG` sagt die Stellungen |
| `magazin` | das Magazin mit der obersten Patrone | `schub` aus dem Schacht |
| `schaft` | Schaft, Schulterstütze | `schub` (einschieben) oder `dreh` (G36: klappt nach rechts) |
| `deckel` | der Deckel über der Zuführung (MG5), mit Schiene und Rotpunktvisier | `dreh`, öffnet hinten nach oben |
| `gurt` | 14 Patronen mit Gliedern (MG5), die erste auf der Zuführung | `schub` um eine Teilung nach rechts |
| `lauf` | der Wechsellauf der Maschinengewehre mit Tragegriff; der Lauf der Granatwerfer | `schub` nach vorn; `dreh`, die Mündung kippt nach unten oder zur Seite |
| `zweibein` | Joch und Beine, angelegt | `dreh`, auf `bis` stehen die Beine senkrecht |
| `zielfernrohr` | Zielfernrohr mit Montage (G28) | `schub` nach oben |
| `visier` | das Klappvisier (HK69A1, auf dem Lauf), das Visier links am Rohr (Panzerfaust 3, Stinger) | `dreh`; beim HK69A1 klappt es auf, bei den Rohren klappt es weg |
| `vordergriff` | der Vordergriff (RGW 90) | `dreh`, klappt nach vorn an |
| `rohr` | das Rohr (Panzerfaust 3), das Startrohr (Stinger), mit Kappen | `schub` nach vorn: abnehmen |
| `geschoss` | der Gefechtskopf der Panzerfaust 3, hängt am Rohr | `schub` nach vorn |
| `rakete` | der Flugkörper im Startrohr, hängt am Rohr | `schub` nach vorn |
| `batterie` | die Batterie der Stinger vorn im Griffstück | `schub` nach vorn heraus |

Was abgenommen wird (Magazin, Rohr, Geschoss, Flugkörper, Batterie, Lauf, Zielfernrohr), steckt bis `bis` noch in dem, woran es hängt; darüber
hinaus nimmt das Spiel das Teil ganz weg und lässt es fallen, fliegen oder legt es ab. Die Kappen des Startrohrs (`rohr kappe vorn`, `rohr kappe
hinten`) sind eigene Teile: beim Start blendet das Spiel sie aus. Der Gurt rückt je Schuss um `bis` (eine Teilung) vor, dann setzt ihn das Spiel
zurück. Das Griffstück von Panzerfaust und Stinger ist die Gruppe `waffe`; es bleibt in der Hand, das Rohr wechselt.

## Nach J4FFs Modellen (Stand 24.12.2026)

Alle 58 Waffen haben ihre Gestalt aus J4FFs Spiel DAY ZERO, mit J4FFs Zustimmung (`../vorlagen/README.md`). Ihr Hauptskript sind dann 15
Zeilen: `vorlage.jfs` liest die Teile, `NAME_masse.jfs` sagt, wohin sie gehören. Alles andere bleibt, wie es hier steht: Punkte, Gelenke, Passung.

| Datei | Inhalt |
| --- | --- |
| `../vorlagen_waffen.txt` | welche Waffen, was von J4FFs Datei fehlt (die lose Patrone, das offene Zweibein), welche Aufschriften aus den Bildern verschwinden |
| `../vorlagen/waffen/NAME.cell`, `bilder/NAME_{a,b}_{farbe,normal,orm}.jxl` | die gepackte Datei und ihre Bilder, geschrieben von `tools/waffen_vorlagen.py --aus ORDNER` |
| `VORLAGE` in `NAME_masse.jfs` | `datei`, `summe` (eine andere Datei ist ein Fehler), `ort` (J4FFs Ursprung liegt auf der Seelenachse, unserer im Griff; gemeinsam ist der Drehpunkt des Abzugs), `gedreht` (gedreht und mit `weg` auch verschoben), `erlaubt`, `schwebt` |
| `teile` an einem Gelenk | welche von J4FFs Teilen mit ihm gehen, wenn sie anders heißen als das Gelenk |

- J4FFs Gewehre haben nur Kimme und Korn. Wo unsere Waffe ein Rotpunktvisier oder ein Zielfernrohr hat, bleibt es (die Anzeige im Spiel hängt daran): es
  sitzt auf J4FFs Schiene, J4FFs Klappvisiere liegen darunter umgelegt (`gedreht`) oder fehlen, wo sie im Weg sind (`ohne=kimme`). Die Rohre haben J4FFs Optik.
- J4FFs Teil `wechsellauf` ist kein zweiter Lauf, sondern Kornhalter, Gasabnahme und Handschutz am Lauf: er bleibt und hängt am Gelenk `lauf`. `patrone` ist bei
  den Granatwerfern die Granate (Gelenk `geschoss`), bei allen anderen eine lose Patrone neben der Waffe und fehlt.
- Ein Gelenk mit `teile: []` hat nur eigene Teile (`zielfernrohr`, die Batterie der Javelin): das Hauptskript gibt sie `vl.lade` als zweites mit.
- Von zwei Stellungen desselben Teils (Zweibein offen und zu) liegt nur eine in der gepackten Datei.
- Rund 50 000 Dreiecke, Bilder 1024 Texel (Rauheit und Glanz 512). Das Spiel zeichnet sie so nur nah vor dem Auge: bis zu fünf fernere Stufen, deren Fläche
  um höchstens 0,3 bis 16 mm abweicht, jede erst dort, wo das unter 0,7 Bildpunkten bleibt (`geom::simplify::simplify_across_seams`, über J4FFs Texturnähte hinweg), und die feinen Bilder lädt es nur für die Waffe in der Hand (`fuhrpark.rs`, `bild_handwaffe.rs`).
- Keine Namen von Herstellern, keine Logos, keine Zeichen einer Armee: `putzen:a=X,Y,B,H` in `vorlagen_waffen.txt` füllt die Stelle vom Rand her.

## `NAME_masse.jfs`

```js
let NAME = "G95"                  // so heißt sie im Spiel
let ART = "Sturmgewehr"
let KALIBER = "5,56 × 45 mm"
let LAENGE = 0.89                 // m, so wie das Modell in Ruhe gebaut ist (modeltool prüft es auf 6 mm)
let MASSE = 3.9                   // kg
let MAGAZIN = 30                  // Schuss im Magazin, im Gurt (GURT = true) oder im Rohr
let FEUER = ["sicher", "einzel", "dauer"]
let SICHERUNG = [0, 90, 180]      // für jede Art zu feuern die Stellung des Gelenks sicherung (Grad); fehlt, wo es keins gibt
let KADENZ = 850                  // Schuss je Minute: im Dauerfeuer, bei Einzelfeuer allein höchstens so viele; 0: einmal, dann nachladen
let V0 = 870                      // m/s an der Mündung (für die einfache Ballistik des Spiels)
let NACHLADEN = [2.4, 3.1]        // s: mit einer Patrone im Lauf, leergeschossen
let VORRAT = 6                    // Magazine (Gurte, Granaten, Rohre) am Mann außer dem in der Waffe
let STREUUNG = 0.35               // mrad: so weit streut die Waffe selbst, eingespannt

let HAND_R = [0.0, 0.0, 0.0]      // die rechte Hand: der Ursprung
let GRIFF_NEIGUNG = 22            // der Griff fällt nach hinten ab (Grad gegen die Senkrechte)
let HAND_L = [0.0, 0.029, 0.270]  // die Mitte der linken Handfläche (unten am Handschutz, am Vordergriff)
let SCHULTER = [0.0, 0.021, -0.288]   // was an der Schulter liegt: die Mitte des Polsters, bei Rohren die Stütze
let MUENDUNG = [0.0, 0.058, 0.600]    // die Mitte der Mündung; geschossen wird entlang +z
let AUSWURF = [-0.0125, 0.058, 0.069] // wo die Hülse austritt (bei Rohren: wo das leere Rohr fällt)
let AUSWURF_RICHTUNG = [-0.80, 0.45, -0.20]
let VISIERE = [{name: "Rotpunkt", auge: [...], ziel: [...], vergroesserung: 1.0}]   // das erste ist das gewöhnliche
let HALTEN = [-0.105, -0.165, 0.290]  // der Ursprung der Waffe im Bezug des Auges, wenn nicht gezielt wird (unten)
let GELENKE = [
  {name: "magazin", an: "waffe", ort: [0.0, -0.034, 0.131], achse: [0, -1, 0], art: "schub", von: 0, bis: 0.030, tempo: 0.4, tief: 0.07},
]
```

- **Im Spiel** (Militär-Welle 2, `game2_core/schuetze.rs`): `MAGAZIN` und `VORRAT` sind, was der Spieler hat; `FEUER` die Arten, die B
  durchschaltet, `KADENZ` das Tempo im Dauerfeuer und die Grenze bei Einzelfeuer (bei den Werfern ist das Nachladen ihr Tempo); `V0` und das
  Kaliber die Kugel (`schuetze::patrone`) oder das Geschoss eines Werfers (`werfer::geschoss`);
  `NACHLADEN` die Zeiten mit einer Patrone im Lauf und leer (dann geht der Ladehebel); `STREUUNG` die Streuung der Waffe, zu der die des
  Schützen kommt; `MASSE` der Rückstoß und das Schwanken. Das Bild nimmt `HALTEN`, die `VISIERE`, `MUENDUNG` (das Mündungsfeuer),
  `AUSWURF` mit `AUSWURF_RICHTUNG` (die Hülsen) und bewegt die Gelenke, wie `Schuetze::gelenke` sagt.
- **Gelenke** wie in `../fahrzeuge/FAHRZEUG.md`: `an` ist `waffe` oder ein anderes Gelenk (`ort` steht in dessen Bezug), `achse` ein Einheitsvektor,
  `art` `"dreh"` (Grad, rechtshändig um die Achse) oder `"schub"` (Meter entlang der Achse). **0 ist die Ruhe**: so ist das Modell gebaut, so
  trägt man die Waffe; `von` ≤ 0 ≤ `bis`. `tempo` ist die Geschwindigkeit von Hand (Grad oder Meter je Sekunde); im Feuer laufen Verschluss
  und Abzug mit der `KADENZ`. `tief`: so tief darf die Gruppe in dem stecken, woran sie hängt (die Passung; ohne: 1 cm).
- **Der Ort des Magazins** ist der `ort` des Gelenks `magazin`: die Mitte der Öffnung des Schachts unten (bei der MP7A2 unten im Griff, die Achse
  entlang seiner Neigung).
- **Visiere**: `auge` ist, wo das Auge beim Zielen sitzt (hinter Kimme, Fenster oder Okular, im Abstand des Augenabstands), `ziel` ein Punkt auf
  derselben Linie vorn (Korn, Mitte des Fensters, Objektiv). Die Kamera beim Zielen steht in `auge` und schaut durch `ziel`; ihr Blickfeld ist
  das des Spiels geteilt durch `vergroesserung`. Das Rotpunktvisier zeichnet das Spiel selbst in die Mitte (das Fenster `waffe_scheibe` ist
  durchsichtig), das Bild eines Zielfernrohrs legt es über das ganze Bild. Beim HK69A1 gilt die Linie mit aufgeklapptem `visier`.
- **Am Körper des Soldaten** (Militär-Welle 2): `HAND_L`, `SCHULTER`, `VISIERE`, `GRIFF_NEIGUNG` und die Gestalt bestimmen seine 54 Posen
  (`../militaer/waffenhaltung.jfs`); wer sie ändert, lässt `tools/soldat_posen.py --nur NAME` laufen, sonst schlägt `game2 --test soldat` an. Damit eine
  Pose geht: `HAND_L` höchstens 65 cm vor dem Polster, die Oberkante des Schafts etwa 7 cm unter der Visierlinie (die Wange), das Visier eines Rohrs
  möglichst weit neben seiner Achse (der Helm). Ob die linke Hand um einen Handschutz oder um einen zweiten Griff geht, sagt `SENKRECHT` in `tools/soldat_posen.py`.
- **Die eigenen Hände** (`../militaer/armhaltung.jfs`): wo die Finger des Spielers aus dem Auge liegen und wohin seine Hand beim Nachladen greift (Magazin, Ladehebel,
  Deckel, Gurt, Rohr, Kammer, Klappe). Danach `tools/arm_posen.py --nur NAME` laufen lassen, sonst schlägt `game2 --test arme` an.
- `VORRAT` und `STREUUNG` (Militär-Welle 2) hat jede Datei; die Streuung in mrad (0 bis 10), der Vorrat in ganzen Magazinen.
- Weitere Schlüssel, wo es sie gibt: `GURT` (MG5), `LAUFWECHSEL` (s), `REICHWEITE` (m), `RUECKSTRAHL` (hinten am Rohr: dort tritt der Strahl aus),
  `AUFSCHALTEN` (s, bis der Suchkopf der Stinger hält), `BATTERIE` (s, so lange kühlt eine). Das Spiel liest `REICHWEITE`, `RUECKSTRAHL` und
  `AUFSCHALTEN` (Militär-Welle 2, die Werfer); `BATTERIE` noch nicht.
- `marken` in einem Visier (Militär-Welle 2): Entfernungen in m, steigend, höchstens `REICHWEITE`. An einem Visier ohne Vergrößerung sind es die Striche
  eines Schiebers, den das Mausrad am Auge stellt (HK69A1); in einem vergrößernden zeichnet das Spiel sie unter der Mitte ins Absehen (Panzerfaust 3), beide
  nach der Bahn des Geschosses im Spiel.

## Die Kamera in der Hand

Das Spiel zeichnet die Waffe in der Hand im Bezug des Auges (der Kamera zu Fuß): x links, y oben, z in Blickrichtung, das senkrechte Blickfeld
55 Grad wie zu Fuß (`szene.rs`, `FELD`), die nahe Ebene 2 cm vor dem Auge. **Nicht gezielt** liegt der Ursprung der Waffe bei `HALTEN`, ihre
+z-Achse entlang des Blicks (die Mündung zeigt so von selbst auf die Mitte des Bildes); Gewehre unten rechts, die Rohre über der rechten Schulter.
**Gezielt** fällt das Auge auf `auge` des gewählten Visiers und der Blick auf `ziel`; dazwischen gleitet das Spiel. Die Kameras `ich` und `zielen`
des Modells zeigen beides.

## Prüfen

```sh
MT=build/win/modeltool.exe;  D=apps/game2/content/waffen
$MT $D/NAME.jfs --out build/mil-waffen/NAME --cameras --tex 256          # links, rechts, schräg, hinten, nah, ich, zielen
$MT $D/NAME.jfs --out build/mil-waffen/p --no-images --pruefen           # die Passung in Ruhe: 0 Befunde
$MT $D/NAME.jfs --out build/mil-waffen/p --no-images --pruefen --param auf=1    # alle Gelenke auf bis: 0 Befunde
$MT $D/NAME.jfs --out build/mil-waffen/p --no-images --pruefen --param halb=1   # alle auf halbem Weg: 0 Befunde
$MT $D/NAME.jfs --out build/mil-waffen/t --no-images --param teile=1     # so liest es das Spiel (die Zahl der Dreiecke)
$MT $D/NAME.jfs --out build/mil-waffen/v --cameras --param gelenk_visier=90     # ein Gelenk für sich
```

Gebacken werden sie mit dem Übungsplatz (`../modelle_munster.txt`, `munster_waffe_NAME`, Texturen 256 Texel):
`python apps/game2/tools/munster.py munster_waffe_ --aus build/mil-waffen-bake --modeltool build/win/modeltool.exe`.

## Der Stil

Erkennbar am Umriss und an den richtigen Einzelheiten (Schienen, Bolzen, Auswurffenster, Hebel, Visiere, Mündungen), matt, klare Farben (schwarz,
RAL 8000, oliv). Unsere eigenen Teile darauf (Visiere) haben Fasen und Abrieb an den Kanten, damit sie neben J4FFs Bildern nicht glatt wirken; ihre
Texturen haben 256 Texel.
