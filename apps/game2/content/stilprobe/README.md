# Die Stilprobe von Spiel 2

Eine Straßenecke am Markt einer erfundenen Kleinstadt im Sommer 1912 im Ziel-Detail von Stil 1 („stilisiert-detailliert",
S10 bis S12 in [GAME2.md](../../../../docs/GAME2.md)), gebaut in Welle 2c. Hier liegt nur Inhalt: Skripte in JFScript, die
[modeltool](../../../modeltool/README.md) baut, prüft und zeichnet; Spiel 2 selbst hat noch keinen Code.

## Was hier ist

| Datei | Modell | Dreiecke (Budget) | Maße (m) |
| --- | --- | ---: | --- |
| `eckhaus.jfs` (`eckhaus_bau.jfs`) | das Eckhaus: Erdgeschoss aus Sandsteinquadern mit rundbogiger, zweiflügeliger Tür, deren Flügel den Bogen füllen, zwei Fachwerkgeschosse mit ochsenblutroten Balken, vorkragend zur Straße und zur Gasse, ein achteckiger Erker auf der Ecke auf einer gedrehten Steinkonsole mit Schieferhelm, Giebel zur Gasse | 44 482 (60 000) | 11,13 x 15,89 x 12,3 |
| `giebelhaus.jfs` (`giebelhaus_bau.jfs`) | das schmale Giebelhaus: verputztes Erdgeschoss mit Sandsteingewänden, zwei vorkragende Fachwerkgeschosse, Fachwerkgiebel, steiles Dach | 17 984 (20 000) | 6,21 x 13,56 x 10,75 |
| `ladenhaus.jfs` (`ladenhaus_bau.jfs`) | der Laden des Uhrmachers: Ladenfront aus grünem Holz mit zwei Schaufenstern (Uhren darin), Schild mit goldenem Zifferblatt, eine Taschenuhr am schmiedeeisernen Ausleger, ein Fachwerkgeschoss, eine Gaube | 24 548 (40 000) | 8,6 x 12,78 x 11,06 |
| `strasse.jfs` (`strasse_bau.jfs`) | Gehweg aus Sandsteinplatten, Bordstein aus Granit mit gerundeter Ecke, eine Rinne mit Gully, Kleinpflaster | 620 (12 000) | 14 x 0,27 x 14 (das Stück der Blätter) |
| `laterne.jfs` (`laterne_bau.jfs`) | die Gaslaterne: gedrehter Fuß, kannelierter Schaft, Ringe, Leiterbügel, Ranken, sechseckiger Kopf mit Glas, Glühstrümpfen, Helm und Krone | 5 204 (8 000) | 0,97 x 5,17 x 0,62 |
| `auto.jfs` (`auto_bau.jfs`) | ein offener Tourenwagen der erfundenen Marke „Eider" (kein Schriftzug; am Kühler ein Flügelrad): Holzspeichenräder, Kotflügel in die Trittbretter, Messingkühler, Karbidscheinwerfer, Laternen, Ballhupe an der Lenksäule, vorn und hinten je zwei Türen, Hebel innen links neben dem Fahrer, Ledersitze auf Sitzkästen, Pedale, Verdeck zusammengelegt, Ersatzrad hinten auf einem Träger am Rahmen; der Platz des Fahrers mit der Figur gebaut (S18, unten) | 39 284 (40 000) | 1,77 x 1,73 x 4,16 |
| `figur.jfs` (`figur_bau.jfs`) | ein Mann um 1912: ein Körper aus einem Unterteilungskäfig (Hemd mit Stehbund und bis auf den halben Unterarm hochgekrempelten Ärmeln, Weste mit Knöpfen und Uhrkette, Hose, Haut; Hände mit vier Fingern, Daumen und Nägeln), ein Kopf mit Augen und Lidern, Brauen, Nase, Ohren, Mund und Schnurrbart, Haar, Schiebermütze, Stiefel; ein Skelett aus 56 Knochen; die Pose: er grüßt, Zeige- und Mittelfinger aneinander an der Vorderkante des Schirms; 26 Bewegungen, an denen er geprüft wird | 54 584 (60 000) | Höhe 1,79 |
| `strassenecke.jfs` | die Szene: vier Häuser (das Giebelhaus noch einmal in anderen Farben), die Straße, die Laterne, der Wagen, die Figur | 198 550 (220 000) | 40,4 x 16,14 x 30 |
| `haeuser.jfs` | die drei Häuser Wand an Wand, ohne Straße | | |
| `material.jfs`, `materialien.jfs` | die Palette (58 Materialien, 52 davon mit erzeugten Texturen; Glas durchscheinend, dahinter `gardine` und `raum`) und eine Tafel aller | | |
| `haus_teile.jfs` | die Bauteile der Häuser: Stücke zwischen ihren Ecken oder zwei Punkten (`kiste`, `latte`, `stab`), Balken, Fachwerkgeschosse mit Streben, Andreaskreuzen und halben Männern, Fenster mit Flügeln, Sprossen, Glas, Gardinen und Läden, die nur liegen, wo sie Platz haben, Türen mit Füllungen bis unter den Kopf ihrer Zarge (auch im Rundbogen, kein Oberlicht) und Stufen nach Steigung und Auftritt, Dächer aus Reihen von Biberschwänzen mit Firstziegeln, Rinnen mit Haken, Fallrohre an den Vorkragungen entlang, Schornsteine, Auskragungen mit Balkenköpfen, Füllhölzern und Knaggen; die Regeln, nach denen sie gebaut sind, und die Regeln der Passung stehen oben in der Datei | | |

Jedes Modell prüft modeltool: geschlossen (die Kleidung der Figur ist mit `model.surface` eine Fläche), Normalen außen,
keine entarteten Dreiecke, das Budget, die Maße (`model.expect_size`). Die Gruppe `stilprobe` von `modeltool --check`
baut alle acht; die zweite Zeile von `modeltool --checksum` faltet die Szene und die Figur. Die Bauteile prüfen sich
beim Bau selbst (`assert`): Rahmen, Türblätter und Läden haben genau ihre Maße, Läden ihren Platz, Giebelfenster stoßen an
keinen Sparren, und ein Haus mit Nachbarn (`bauen({links, rechts})`) reicht nicht über deren Wand.

**Die Passung** (seit der Qualitätsrunde 2 der Welle 2): Die Häuser, die Straße, die Laterne, der Wagen, die Figur,
`haeuser.jfs` und die Szene rufen `model.expect_fit()`: Schwebt ein Stück, steckt es ungewollt in einem anderen, endet ein Stab frei oder
bleibt eine Öffnung leer, bricht ihr Bau mit Exit-Code 3 ab ([modeltool, README](../../../modeltool/README.md#the-fit-check-game-2-quality-round)).
Was gewollt ineinander steckt (Balken im Putz, Glas im Falz, Speichen in der Nabe), sagen die Module, die die Teile
bauen, oben in der Datei mit `model.allow` und `model.exempt`: `haus_teile.jfs`, `eckhaus_bau.jfs`, `ladenhaus_bau.jfs`,
`strasse_bau.jfs`, `laterne_bau.jfs`, `auto_bau.jfs`, die der Figur `figur_bau.jfs` (`passung()`). Die Szene
prüft `modeltool --stilprobe DIR --pruefen` (auch in der Suite: `apps/modeltool/tests/stilprobe_passung.uis`).

**Türen und Wagen, was ein Mensch braucht** (Qualitätsrunde 2): `tuer()` in `haus_teile.jfs` prüft beim Bau die lichte
Höhe (mindestens 2,10 m über der Schwelle, im Rundbogen über die mittleren 50 cm: ein Mann von 1,80 m mit Mütze geht
aufrecht hindurch), die lichte Breite (0,8 m), gleiche Stufen bis 18 cm Steigung mit 30 cm Auftritt und einem Podest von
35 cm vor der Tür, den Griff 1,05 m über dem Boden innen und dass jedes Blatt nach innen ganz aufgeht, bevor es das Ende
des Flurs dahinter erreicht. Der Wagen prüft je Tür: auf der ebenen Wand, hinter dem vorderen und vor dem hinteren
Kotflügel, über keinem Radkasten, mindestens 0,4 m breit, sie führt zu einer Bank, und sie schwenkt um ihre Bänder auf,
ohne ein anderes Teil zu treffen; die Hebel halten Abstand zu Bank, Pedalen und Lenkrad, der Ball der Hupe sitzt an der
Lenksäule.

**Der Platz des Fahrers** (S18, vor Welle 5): Mit dem Wagen der Welle 2 konnte die Figur nicht am Steuer sitzen (die Knie
im Kranz, Hüfte und Knie über 90 Grad gebeugt; [GAME2.md, „Nach Welle 4: Spiel"](../../../../docs/GAME2.md#nach-welle-4-spiel-stand-09122026)).
Jetzt ist er mit der Figur gebaut, und die Figur sitzt in jeder Stellung des Lenkrads mit Passung und Bewegung ohne Befund
darin (`../spiel/fahrer_probe.jfs`, in der Suite `apps/modeltool/tests/fahrer_passung.uis`): die Bank vorn 15 cm höher
(`BANK_HOCH`; der Fahrer sitzt hoch und aufrecht wie in Wagen der Zeit, die Hebel um ebenso viel länger), das Lenkrad höher
und näher (`RAD`: die Mitte 1,44 m über der Straße über der Vorderkante der Bank, vorher 1,24 m und 17 cm weiter vorn;
`RAD_NEIGUNG` 55 Grad wie vorher, die Säule über die Wanne in die Spritzwand), seine vier Speichen über Kreuz (die Hände bei 9 und 3 Uhr liegen zwischen ihnen), die Pedale
flache Platten unter den Ballen, 20 Grad vorn hoch (`PEDAL_Z`, `PEDAL_NEIGUNG`), die Fersen auf dem Boden; das Rohr der Hupe
an der Säule ist ein eigenes Stück (sonst lag seine Box im Schwenkbereich der Tür). `fahrerplatz()` gibt nach `bauen()` die
Maße, aus denen das Skript die Pose rechnet.

## Bauen und ansehen

```sh
python build_rs.py app modeltool
cd apps/game2/content/stilprobe
../../../../build/win/modeltool.exe figur.jfs --beauty --tex 1024 --size 900      # Blatt: vorn, Seite, schräg, nah
../../../../build/win/modeltool.exe strassenecke.jfs --cameras --tex 1024          # die Ansichten der Szene
../../../../build/win/modeltool.exe figur.jfs --param pose=ruhe --beauty           # die Ruhelage der Gewichte
```

`--beauty` zeichnet mit dem heutigen render3d: PBR mit den erzeugten Texturen, Schatten der Sonne aus Kaskaden, Licht
eines Himmels; die Figur auf der CPU verformt (lib/anim stellt die Pose, `geom::skin::deform` mit den Gewichten). Die
Texturen stehen danach in `OUT/tex/` (je Material Albedo, Normalen, Verdeckung/Rauheit/Metall).

## Das Bild von Spiel 2

Seit dem Merge der Welle 2 zeichnet `modeltool --stilprobe ORDNER` die Szene so, wie Spiel 2 sie zeigen wird: über ihr
glTF in render3d, die Figur auf der GPU gehäutet, mit Umgebungsverdeckung, weichen Schatten, Himmelslicht, HDR mit
Belichtung, Bloom und Farbkorrektur, am Morgen und im tiefen Abendlicht, dazu jedes Bild ohne all das (`*_alt.png`).
Wie und was, steht in [GAME2.md, Stilprobe](../../../../docs/GAME2.md#stilprobe).

```sh
python build_rs.py app modeltool
build/win/modeltool.exe --stilprobe build/stilprobe           # zehn Bilder und ihre zehn alten, 1920 x 1080
build/win/modeltool.exe --stilprobe build/stilprobe --bench   # die Zeit der GPU je Bild
```

Die Szene so bauen, dass alles in einer Datei ist:

```sh
modeltool strassenecke.jfs --no-images --tex 1024 --out OUT
```

`OUT/model.glb` enthält dann (`apps/modeltool/src/export_rich.rs`) je Teil ein Mesh mit POSITION, NORMAL, TEXCOORD_0, bei
der Figur JOINTS_0 und WEIGHTS_0, die Texturen als PNG, die Materialien (baseColor, metallicRoughness, normal, occlusion;
Glas als BLEND), einen Skin mit 56 Gelenken und ihren inversen Bindematrizen, die Gelenke als Knoten mit der Pose als
ihren Drehungen (die Ecken sind die Ruhelage). Mit dem Skinning auf der GPU (Welle 2a) lädt `render3d::gltf::upload` die
Datei; die Pose kommt aus den Knoten (oder ein Programm stellt sie mit lib/anim: das Skelett heißt wie im Skript, jeder
Knochen liegt in der Ruhe an seinem Kopf relativ zum Elternknochen und ist nicht gedreht). Das neue Licht (Welle 2b:
Umgebungsverdeckung, weiche Schatten, Bloom) braucht nichts weiter. Die Kameras und die Sonne der Bilder:

| Ansicht | Auge | Ziel | Sichtfeld | Größe |
| --- | --- | --- | --- | --- |
| `markt` | (8.5, 2.1, 16.5) | (-6.5, 4.2, 0) | 50° | 1920 x 1080 |
| `ecke` | (3.6, 1.65, 7.8) | (-4.5, 2.4, 0.5) | 46° | 1920 x 1080 |
| `figur` | (-1.6, 1.7, 3.6) | (-3.2, 1.35, 1.25) | 34° | 1200 x 1200 |
| Sonne | zur Sonne (0.62, 0.62, 0.48), Stärke 1, Himmel 1 | | | |

Die Bezüge der Szene: die Fronten der Erdgeschosse bei z = 0, die Ecke des Eckhauses bei x = 0, die Gasse rechts (+x),
der Markt vorn (+z), der Gehweg oben bei y = 0, die Fahrbahn 15 cm tiefer. Die Figur steht bei (-3.2, 0, 1.25), um 28°
gedreht; der Wagen bei (-10.2, -0.15, 4.05), nach -x gerichtet.

## Das Skelett der Figur

56 Knochen, Y oben, die Figur schaut nach +z, links ist +x: `root` (nimmt keine Gewichte), `pelvis`, `spine_01` bis
`spine_03`, `neck`, `head`, `jaw`, `eye_l`, `eye_r`, je Seite `clavicle`, `upperarm`, `forearm`, `hand`, `thumb_01` bis
`_03`, `index`, `middle`, `ring`, `pinky` je `_01` bis `_03`, `thigh`, `calf`, `foot`, `toe` (Endung `_l`, `_r`). Die
Gewichte: der Körper (alle Kleidung und die Nägel zusammen) und der Kopf aus der Wärme der Knochen (der Kopf nur Kopf,
Hals, Kiefer), drei Ringe fester Ecken (Kugeln um Punkte der Fläche, `_guertel`): unter der Brust an `spine_02` (y = 1,24:
darunter hat kein Arm Gewicht, ein gehobener Arm bewegt dort nichts), über der Hüfte am Becken (y = 1,07: darüber hat kein
Bein Gewicht) und um den Fuß des Halses an `spine_03` (y = 1,47: darunter hat der Hals keins); die Augen starr, die Mütze
starr am Kopf, Bart, Brauen, Lider, Haar vom Kopf übernommen, die Stiefel nur auf Unterschenkel, Fuß und Zehen,
Ärmelwulst, Kragen, Knöpfe und Uhrkette vom Körper übernommen. Warum: Die Wirbel liegen 15 bis 17 cm unter den Seiten des
Rumpfs, ihre Wärme ist dort schwach, und ohne die Ringe floss das Gewicht von Arm, Bein und Hals weit in den Rumpf.

Hände und Knochen der Hand kommen aus einer Tabelle (`FINGER`, `DAUMEN` in `figur_bau.jfs`, im Bezug der Hand: entlang des
Unterarms, zum Daumen, zum Handrücken): Käfig und Skelett nehmen dieselben Gelenke. Die Finger wachsen aus dem einmal
unterteilten Käfig mit Ringen aus 12 Punkten an jedem Gelenk; die Nägel sind ein eigenes Material (`figur nagel`, Teil der
einen Fläche des Körpers). Posen in `figur_bau.jfs`: `beuge_finger`, `beuge_daumen`, `beuge_hand`, `beuge_ellbogen`
(Drehungen um die Achsen der Ruhe), `pose_gruss()` (der Ellbogen ein Scharnier, das Handgelenk ohne Drehung) und
`bewegungen()`, die Posen, an denen die Figur geprüft wird (`figur.jfs --param pose=NAME`, zum Beispiel `arm_hoch_links`,
`faust_rechts`, `sitzen`). Die Regeln ihrer Passung stehen in `passung()`, die ihrer Bewegung (was Linear Blend
Skinning in den 26 Testposen der Prüfung nicht kann, je mit Grund) in `beweglichkeit()`, `bauen()` ruft beide auf;
`figur.jfs` prüft sie mit `model.expect_fit()` und `model.expect_motion()`, `strassenecke.jfs` mit
`model.expect_motion()`.

Was Linear Blend Skinning (das Skinning von render3d) nicht kann und die Posen darum meiden: eine Drehung eines Knochens um
seine eigene Achse zieht die Haut im Gelenk zusammen (80 Grad am Ellbogen um ein Fünftel); eine Drehung des Unterarms
gehört zur Hälfte in die Hand. Stark gebeugte Ellbogen (über 110 Grad) und Hüften (Sitzen) falten die Haut in der Beuge in
sich. Gegen das Erste hilft Dual-Quaternion-Skinning, gegen das Zweite helfen Korrekturformen; beides hat render3d nicht.

## Angebaute Teile: wie sie sitzen

Seit der Qualitätsrunde der Welle 2 (GAME2.md, „Welle 2, Qualitätsrunde: Auto und Figur") gilt für Wagen und Figur:

- Ein Teil, das auf einem anderen sitzt, hängt an dessen Maßen (der Sitz am Boden und an den Innenwänden der Wanne,
  der Träger des Ersatzrads am Rahmen, das Rad am Träger, die Hand am Schirm der Mütze) und wird nach seiner Box
  gesetzt (`_an(m, rel, p)`: der Punkt `rel` seiner Box auf `p`), nicht nach dem Ursprung seines Bausteins.
- Bausteine liegen nicht mittig: `geom.box` steht auf y = 0 (bis h), `geom.sphere` und `geom.torus` liegen auf y = 0
  (die Mitte bei y = r), `geom.cylinder` und `geom.cone` stehen auf y = 0. `rotate_*` dreht um den Ursprung, nicht um
  das Teil: erst drehen, dann schieben, oder um den gewollten Drehpunkt verschieben, drehen, zurück.
- Eine Unterteilungsfläche liegt innerhalb ihres Käfigs (an Kanten und dünnen Teilen um Zentimeter). Wer auf ihr
  sitzt, fragt die Fläche: die Mitten der Flächen des drei Mal unterteilten Käfigs (`c.subdivide(3)`, `faces_in`,
  `face_center`) liegen auf rund 1 mm auf dem, was `mesh()` zeichnet (`_flaeche` im Wagen, `_vorne` in der Figur;
  die Box der Abfrage muss größer sein als eine Fläche nach den drei Stufen).
- `soft_move` und `soft_scale` wirken nur bis `radius` um ihr Zentrum: ein Pinsel bei x = 0 erreicht die Seiten
  eines 1,2 m breiten Körpers nicht.
- Prüfungen beim Bau (`assert`, im Wagen `_beruehrt` und `_frei`): ein Fehler bricht den Bau mit dem Namen des Teils ab,
  die Gruppe `stilprobe` von `modeltool --check` scheitert dann.

## Wie gearbeitet wurde

In der Schleife von G7g: bauen, die Bilder ansehen, gegen das Ziel kritisieren, ändern. Die Häuser in rund zehn Runden
(Blöcke von Putz statt Ziegeln, Konsole, Läden, Quader), die Figur in rund acht (vom Kastenkopf zum Drehkörper, Hände aus
Fäustlingen zu Fingern, der Gruß von vorn zur Seite, saubere Normalen an Daumen und Ellbogen), das Auto in drei.
