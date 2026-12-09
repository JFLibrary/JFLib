# Die Pflanzen der Stadt (Spiel 2, Welle 4b)

Bäume, Büsche, Hecken und Gras einer Flussstadt im Sommer 1912, im Stil der abgenommenen Stilprobe (S10: stilisiert-detailliert):
ausmodellierte Formen statt Kugeln auf Stöcken, gemalt wirkende Texturen (Rinde, Laub, Blätter, Gras aus dem Erzeuger von
modeltool: `texgen_pflanzen.rs`), Kronen, die als ein Körper schattieren. Jedes Modell entsteht aus einer Art und einem Samen,
dieselben Zahlen geben dieselbe Pflanze auf jedem Ziel.

## Für die Stadt

```js
let pf = import("../pflanzen/pflanzen.jfs")     // (importe.txt der Stadt: ../pflanzen)
pf.materialien()                                // einmal je Modell
ht.add(ht.platz(pf.baum("linde", 3), fn(m) { return m.rotate_y(40).move(x, 0, z) }), fn(m) { return m })
pf.busch(7)   pf.hecke(6.0, 2)   pf.gras(11)    // die Teile {m, mat, name}, auf y = 0
pf.masse("kastanie")                            // {hoehe, krone_r, stamm_r}: der Platz, ohne zu bauen (im Mittel der Samen)
```

Arten (`pf.BAEUME`, Höhen nach `pf.masse`): `linde` (Winterlinde, 17,6 m, eiförmige dichte Krone), `kastanie` (Rosskastanie,
16,9 m, breite Kuppel), `platane` (20 m, hohe offene Krone, Rinde in Platten), `apfel` (6,6 m, runde Krone, rote Äpfel),
`birne` (9,3 m, hochoval, grüngelbe Birnen). Ein Samen ändert die Höhe um bis zu 10 %. (`hoehe` in `arten.jfs` ist der Scheitel
der Schale, auf der die Ballen sitzen; sie ragen um ihren Radius darüber, `masse` rechnet das ein.) Dazu `busch` (Flieder oder Hasel: mehrere Stämme aus einem Fuß), `hecke` (geschnitten, Länge frei),
`gras` (ein Büschel aus drei gekreuzten Karten).

## Wie ein Baum entsteht (`baum.jfs`)

1. **Die Krone** ist ein Ellipsoid über dem Stamm; auf seiner Schale liegen die Laubballen (Fibonacci-Punkte, oben dichter),
   mit Zufall in Lage und Größe.
2. **Die Äste**: Hauptäste vom Kopf des Stamms zu den Ballen der ersten Ordnung (sie holen nach außen aus und heben sich),
   Nebenäste vom nächsten Punkt eines Hauptasts zu den übrigen (nur steigende heben sich; einer, der schon im eigenen Ballen
   begänne, entfällt). Jeder Ast beginnt im Holz, aus dem er wächst, und endet in seinem Ballen.
3. **Der Stamm**: Ringe entlang einer zum Kopf geneigten Linie, unten mit Wurzelanlauf (Lappen), flach auf dem Boden; der
   tiefste Punkt des Stamms liegt genau auf y = 0 (die Unterteilung hebt den Deckel des Käfigs: der Baum wird danach gesetzt).
4. **Die Ballen**: ein unterteilter Würfel (rund), gestaucht, an fünf Stellen weich ein- und ausgedellt; ihre Normalen von
   der Mitte der Krone weg gedreht (`m.normals_from`), so schattiert die Krone wie ein Körper statt wie einzelne Kugeln.
5. **Die Blattkarten**: dünne Platten (3 mm, beide Seiten Blätter: ein Zweig mit sieben Blättern, ausgeschnitten), quer zur
   Oberfläche des Ballens, ein Drittel draußen: Sie brechen den Umriss der Krone.
6. **Früchte** (Obstbäume): kleine Kugeln halb aus dem Laub.

Die Maße je Art stehen in `arten.jfs` (`art(name)`), ebenso die Materialien (`materialien()`).

## Prüfungen

`modeltool --test pflanzen` (`apps/modeltool/src/selftest_pflanzen.rs`, die Dateien eingebaut über `src/pflanzen.rs`: auch im
Browser) baut alle Modelle und `pflanze.jfs` über die Arten und prüft je Modell: geschlossen, außen, im Budget, die Passung
ohne Befund, nichts unter dem Boden, der tiefste Punkt des Stamms auf y = 0, die Äste vom Stamm bis in die Krone, die Höhe
wie `masse()` (±15 %), derselbe Samen dieselben Bits, ein anderer Samen ein anderer Baum. `tests/pflanzen_passung.uis` baut
`linde.jfs` aus der Datei wie ein Werkzeug des Spiels. Die vierte Zeile von `modeltool --checksum` (`pflanzen`) deckt die
Modelle, die vereinfachten Teile der Linde und die Texturen der Pflanzen ab: unter Windows und Linux gleich.

Jedes Modell (`linde.jfs`, `kastanie.jfs`, `platane.jfs`, `apfel.jfs`, `birne.jfs`, `busch_modell.jfs`, `pflanze.jfs` mit
`--param art=..`) ruft `model.expect_fit()`: geschlossen, außen, keine entarteten Dreiecke, im Budget und **0 Befunde der
Passung**. Was gewollt ineinander steckt, steht oben in `baum.jfs` und `busch.jfs` (Äste in Stamm und Ästen, Ballen um ihre
Äste und ineinander, Karten in den Ballen, Früchte am Laub und aneinander); eine Karte oder ein Nebenast, der zwischen zwei
Ballen ganz im Laub liegt, ist unsichtbar, kein Fehler einer Konstruktion (`exempt hidden`). Nichts schwebt: Die Passung findet
jede Gruppe, die nichts berührt, das zum Boden reicht; der Stamm steht auf y = 0.

| Modell | Dreiecke | Maße (B x H x T) |
| --- | ---: | --- |
| Linde (Samen 1) | 35 272 | 14,1 x 16,8 x 14,0 m |
| Rosskastanie | 28 716 | 17,1 x 16,7 x 18,5 m |
| Platane | 23 224 | 17,1 x 20,2 x 17,3 m |
| Apfel | 19 900 | 8,5 x 7,0 x 8,9 m |
| Birne | 20 060 | 6,4 x 8,1 x 6,9 m |
| Strauch, Hecke (4 m), 6 Büschel Gras | 7 680 | |

## Im Spiel

`modeltool --park DIR` (`apps/modeltool/src/park.rs`) zeigt die Pflanzen, wie das Spiel sie zeichnet: zehn Spielarten als
Instanzen, die ihre Meshes teilen, je Teil Detailstufen aus `geom::simplify`, die letzte Stufe der Krone ein Impostor
(`render3d::impostor`), die anderen Teile verschwinden im selben Abstand; das Überblenden der Stufen, der Test der
Schattenwerfer. `--bench` misst die Wege gegeneinander.

    modeltool linde.jfs --beauty --tex 1024          Schaubilder (Kameras nah und fern)
    modeltool pflanze.jfs --param art=platane --param samen=2
    modeltool --park DIR                             Allee und Park in Bildern
