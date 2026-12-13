# Die Pflanzen der Stadt (Spiel 2, Welle 4b; Kronen nach Stil 1 seit der Runde nach Welle 4; dichtere Linde und Kastanie vor Welle 5)

Bäume, Büsche, Hecken und Gras einer Flussstadt im Sommer 1912, im Stil der abgenommenen Stilprobe (S10: stilisiert-detailliert):
ausmodellierte Formen statt Kugeln auf Stöcken, gemalt wirkende Texturen (Rinde, Laub, Blätter, Gras aus dem Erzeuger von
modeltool: `texgen_pflanzen.rs`). Seit der Runde nach Welle 4 (S16: „Baumkronen und Arten nach Stil 1, Büsche mit Laub bis zum
Boden") ist eine Krone keine Traube glatter Kugeln mehr, sondern Laubmassen mit Lücken auf sichtbaren Ästen, jede Art an ihrem
Umriss und ihrem Laub zu erkennen. Vor Welle 5 (S21: „die Linde dichter, eiförmig, kaum Lücken; die Kastanie etwas
dichter") hat die Linde 17 statt 12 Massen, die einander überlappen, und eine Hülle, die nach oben stärker schmaler wird; die
Kastanie 9 statt 8 etwas größere, höhere Massen. Platane und Obstbäume sind Bit für Bit, wie sie waren. Jedes Modell entsteht
aus einer Art und einem Samen, dieselben Zahlen geben dieselbe Pflanze auf jedem Ziel.

## Für die Stadt

```js
let pf = import("../pflanzen/pflanzen.jfs")     // (importe.txt der Stadt: ../pflanzen)
pf.materialien()                                // einmal je Modell
ht.add(ht.platz(pf.baum("linde", 3), fn(m) { return m.rotate_y(40).move(x, 0, z) }), fn(m) { return m })
pf.baum("linde", 3, 0.7)                        // derselbe Baum auf 70 % (um den Fuß, gleichmäßig)
pf.busch(7)   pf.hecke(6.0, 2)   pf.gras(11)    // die Teile {m, mat, name}, auf y = 0
pf.masse("kastanie", 0.8)                       // {hoehe, krone_r, stamm_r}: der Platz, ohne zu bauen
```

Die Schnittstelle ist dieselbe wie in Welle 4b. `masse()` gibt die Maße des gebauten Baums im Mittel über die Samen 1 bis 16
(gemessen mit `masse_messen.jfs`, eingetragen in `arten.jfs` als `m_hoehe`, `m_krone`; der weiteste Samen liegt bis 9 % darüber):

| Art | Form | Höhe | Kronenradius | woran man sie erkennt |
| --- | --- | ---: | ---: | --- |
| `linde` (Winterlinde) | `ei`, Leittrieb | 16,9 m | 5,6 m | hohe, dichte, eiförmige Krone aus vielen Massen, die sich überlappen (nur am Rand kleine Lücken), feines Laub (kleine Herzblätter), graue längsrissige Rinde |
| `kastanie` (Rosskastanie) | `kuppel` | 13,6 m | 9,1 m | breite, schwere, dunkle Kuppel aus großen Massen mit wenigen kleinen Lücken, lange gefingerte Blätter, kurzer dicker Stamm |
| `platane` | `offen` | 16,9 m | 9,3 m | hoher heller Stamm in Platten (Oliv, Creme, Grau), krumme Äste, offene Krone mit großen Lücken, helles gelapptes Laub |
| `apfel` | `schirm`, knorrig | 5,7 m | 4,2 m | klein, breit und niedrig, Äste fast waagrecht, grüne bis halbrote Äpfel |
| `birne` | `hoch`, Leittrieb | 8,4 m | 3,0 m | schmal und aufrecht, steile Äste, grüne Birnen |

Sommer 1912: keine Blüten. Dazu `busch` (Flieder oder Hasel), `hecke` (geschnitten, Länge frei), `gras` (drei gekreuzte Karten).

## Wie ein Baum entsteht (`baum.jfs`)

1. **Die Hülle**: von der Krone unten (`stamm_h`) bis zum Scheitel, ihr Halbmesser je Höhe nach der Form der Art.
2. **Die Massen** (`massen`, je `masse_r` groß) auf der Hülle im goldenen Winkel um den Stamm, in Höhen, die abwechseln, so weit
   nach innen, wie ihr Halbmesser reicht (`luecke`: mehr hinaus, größere Lücken). Zwischen ihnen sieht man Äste und Himmel.
3. **Die Äste**: je Masse ein Hauptast (beim Leittrieb aus ihm in seiner Höhe, sonst vom Kopf des Stamms), der nach außen
   ausholt und sich hebt (`steil`), bei knorrigen Arten mit geglätteten Knicken (`knorrig`); er endet in der Mitte seiner Masse.
   Zweige vom äußeren Drittel zu jedem zweiten Klumpen am Rand.
4. **Die Klumpen**: je Masse ein Kern und Klumpen ringsum nach außen und oben, die ihn überlappen; jeder ein Kissen (breiter als
   hoch, unten flach, weich verbeult). Die Normalen jeder Masse von ihrer Mitte weg (`m.normals_from`): Licht oben, Schatten
   unten, die Krone liest sich als Massen.
5. **Die Blattkarten**: dünne Platten (3 mm, beide Seiten Blätter) auf der wirklichen Oberfläche ihres Klumpens (`m.closest`),
   außen dichter, bis 40 Grad gekippt, mit den Normalen der Masse: sie brechen den Umriss zu Blättern.
6. **Früchte** (Obstbäume): kleine Kugeln halb aus dem Laub.

**Das Laub** (`texgen_pflanzen.rs`, `count` ab 100: die Form in den Hundertern): Linde kleine Herzblätter, Kastanie lange
Fiederblättchen (die Karte ein gefingertes Blatt), Platane breite gelappte Blätter, Obst ovale; die Masse in gemalten
Lichtflecken mit dunklen Lücken.

**Büsche** (`busch.jfs`): ein Hügel aus Klumpen in drei Lagen, die unterste auf dem Boden (5 mm darüber), die Stämme aus einem
Fuß zu jedem Klumpen: Laub bis zum Boden, kein Ball auf Stöcken. **Hecken**: bis auf den Boden dicht, oben etwas schmaler
geschnitten, kleine Blattkarten auf der Fläche.

## Prüfungen

`modeltool --test pflanzen` (`apps/modeltool/src/selftest_pflanzen.rs`, die Dateien eingebaut über `src/pflanzen.rs`: auch im
Browser) baut alle Modelle und `pflanze.jfs` über die Arten und prüft je Modell: geschlossen, außen, im Budget, die Passung
ohne Befund, nichts unter dem Boden, der tiefste Punkt des Stamms auf y = 0, die Äste vom Stamm bis in die Krone, die Höhe
wie `masse()` (±15 %), derselbe Samen dieselben Bits, ein anderer Samen ein anderer Baum. `--test pflanzen_samen` (nur mit
Namen): 64 kleine und 16 große Samen je Art. `tests/pflanzen_passung.uis` baut `linde.jfs` aus der Datei wie ein Werkzeug
des Spiels. Die vierte Zeile von `modeltool --checksum` (`pflanzen`) deckt die Modelle, die vereinfachten Teile der Linde und
die Texturen der Pflanzen ab: unter Windows und Linux gleich.

Jedes Modell (`linde.jfs`, `kastanie.jfs`, `platane.jfs`, `apfel.jfs`, `birne.jfs`, `busch_modell.jfs`, `pflanze.jfs` mit
`--param art=..`) ruft `model.expect_fit()`: geschlossen, außen, keine entarteten Dreiecke, im Budget und **0 Befunde der
Passung**. Was gewollt ineinander steckt, steht oben in `baum.jfs` und `busch.jfs` (Äste in Stamm und Ästen, Klumpen um ihre
Äste und ineinander, Karten in den Klumpen, Früchte am Laub und aneinander); eine Karte oder ein Zweig, der ganz im Laub liegt,
ist unsichtbar, kein Fehler einer Konstruktion (`exempt hidden`), ebenso die Stämme eines Strauchs, der bis zum Boden dicht ist.
Nichts schwebt: Die Passung findet jede Gruppe, die nichts berührt, das zum Boden reicht; der Stamm steht auf y = 0.

| Modell (Samen 1) | Dreiecke (Runde nach Welle 4; Welle 4b) | Maße (B x H x T) |
| --- | ---: | --- |
| Linde | 44 608 (38 900; 35 272) | 11,0 x 17,0 x 11,0 m |
| Rosskastanie | 30 460 (27 348; 28 716) | 17,7 x 13,3 x 17,1 m |
| Platane | 27 360 (gleich; 23 224) | 17,9 x 17,7 x 17,3 m |
| Apfel | 25 576 (gleich; 19 900) | 8,0 x 6,2 x 7,8 m |
| Birne | 27 908 (gleich; 20 060) | 4,9 x 7,9 x 5,3 m |
| Strauch, Hecke (4 m), 6 Büschel Gras | 13 728 (gleich; 7 680) | |

## Im Spiel und in Bildern

`modeltool --park DIR` (`apps/modeltool/src/park.rs`) zeigt die Pflanzen, wie das Spiel sie zeichnet: zehn Spielarten als
Instanzen, die ihre Meshes teilen, je Teil Detailstufen aus `geom::simplify`, die letzte Stufe der Krone ein Impostor
(`render3d::impostor`), die anderen Teile verschwinden im selben Abstand; das Überblenden der Stufen, der Test der
Schattenwerfer. `--bench` misst die Wege gegeneinander; `--pflanzen ORDNER` nimmt die Pflanzen aus einem anderen Ordner (ein
älterer Stand daneben).

    modeltool linde.jfs --beauty --tex 1024          Schaubilder (Kameras nah, fern, rinde, rand)
    modeltool pflanze.jfs --param art=platane --param samen=2
    modeltool --szene reihe.jfs --out DIR            alle Arten nebeneinander (reihe, reihe_auge, oben, schraeg)
    modeltool masse_messen.jfs --no-images --force --param n=16    die Maße für masse()
    modeltool --park DIR                             Allee und Park in Bildern
