# ENGINE_LEISTUNG -- Leistung der Engine: Forschungswelle L1

Forschungswelle L1 (18.12.2026): Wie Welten, Texturen und Objekte geladen, gehalten und gezeichnet werden, so dass es auch für
komplexe Spiele trägt. Drei Teile, je ein Agent: „Auf der Platte“ (Formate, Kompression, Teilen), „Im Speicher“ (Streaming, Budgets,
Residenz), „Im Bild“ (was GPU und CPU je Bild ausgeben). Das Ergebnis ist ein gemessener Plan, kein fertiges System; über die
Umsetzungswelle entscheidet der Nutzer.

## Im Bild

(Agent „zeichnen“, Zweig `claude/l1-zeichnen`; Bilder und Messdateien in `C:\Users\jakob\Documents\JFLib-wip-archiv\l1-zeichnen\`.)

### Heute: was ein Bild kostet (gemessen)

**Wie gemessen.** Neu in `render3d`: `Scene::set_pass_detail(true)` (zusammen mit `set_stats`) schreibt nach jedem Durchgang einen
Zeitstempel der GPU und in den großen Durchgängen nach jeder Art von Inhalt (Instanzen, Impostoren, Pflanzen, Gelände), dazu die
Zeichenbefehle der Kamera und der Kaskaden zurück (Dreiecke, Befehle mit Instanzen). Ohne den Schalter zeichnet jedes Bild dieselben Befehle
wie vorher. Das Spiel gibt es aus mit `game2 --munster-bilder DIR --nur zeichnen` (Heide, Hof, Luft, ein Gefecht mit Rauch) und
`game2 --bench --bench-teil stadt --bench-detail` (die Stadt mit Leben entlang ihrer Strecke); Code in `apps/game2/src/im_bild.rs`.
Je Ort 180 Bilder nach 30 zum Aufwärmen, dann 24 Bilder ohne Verdeckung (was im Sichtkegel liegt). RTX 2070 SUPER, 1920 × 1080, offscreen,
Release, Klasse `High`, Morgen. **Die Karte war nicht frei**: Ein anderes `game2` (eine andere Sitzung) und Firefox, Discord und die übrigen
Programme lagen darauf, `nvidia-smi` zeigte vor und nach den Läufen 10 bis 61 %; die CPU war von den Builds der anderen Agenten zu 90 bis 97 %
belegt. Die Zeiten sind darum eher zu hoch als zu niedrig, die Anteile stimmen besser als die Summen.

**Die Durchgänge** (Median der GPU-Zeit in ms; „Stadt“: die ganze Stadt mit Leuten, Verkehr und Bahn, Stehen am Markt 10 s und Gehen die letzten
1024 Bilder der 135 m; Munster: stehende Kamera, die 5 cm je Bild seitwärts geht):

| Durchgang | Stadt stehen | Stadt gehen | Heide am Boden | Heide weit | Hof | Hof unten | aus der Luft | Gefecht 73 s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hochladen (Kopien, `scatter`, Skinning) | 0,32 | 0,28 | 0,12 | 0,13 | 0,12 | 0,12 | 0,12 | 0,31 |
| Sichtbarkeit (Kamera, Kaskaden, Rest) | 0,15 | 0,14 | 0,18 | 0,19 | 0,19 | 0,19 | 0,16 | 0,21 |
| Schatten: Instanzen | 0,92 | **1,32** | 0,15 | 0,18 | 0,31 | 0,31 | 0,13 | 0,17 |
| Schatten: Pflanzen | – | – | **0,75** | 0,43 | 0,06 | 0,02 | – | 0,49 |
| Schatten: Gelände, Impostoren | – | – | 0,24 | 0,18 | 0,24 | 0,35 | 0,07 | 0,17 |
| Erster Durchgang: Instanzen | **2,82** | **2,54** | 0,24 | 0,43 | 0,57 | 0,70 | 0,20 | 0,31 |
| Erster Durchgang: Impostoren (Bäume fern) | – | – | **0,84** | **0,83** | **0,89** | 0,55 | **0,87** | **0,86** |
| Erster Durchgang: Gelände | – | – | 0,59 | 0,70 | 0,35 | 0,06 | 0,61 | 0,82 |
| Pyramide, Sicht und Durchgang der Phase 2 | 0,15 | 0,14 | 0,17 | 0,17 | 0,16 | 0,16 | 0,17 | 0,17 |
| Pflanzen setzen und zeichnen | – | – | **2,72** | **1,34** | 0,10 | 0,07 | 0,06 | **1,62** |
| Umgebungsverdeckung (halb) | 0,38 | 0,37 | 0,31 | 0,27 | 0,25 | 0,25 | 0,29 | 0,29 |
| Zusammensetzen mit Luft | 0,47 | 0,43 | 0,55 | 0,52 | 0,52 | 0,57 | 0,41 | 0,49 |
| Durchsichtiges, Partikel | 0,09 | 0,05 | 0,00 | 0,00 | 0,02 | 0,02 | 0,02 | 0,03 |
| Rauchschicht | 0,20 | 0,19 | 0,17 | 0,18 | 0,17 | 0,18 | 0,17 | 0,24 |
| Zeitliche Kantenglättung | 0,46 | 0,38 | 0,37 | 0,37 | 0,34 | 0,39 | 0,36 | 0,48 |
| Belichtung, Bloom, letzter Durchgang | 0,31 | 0,27 | 0,36 | 0,34 | 0,28 | 0,28 | 0,27 | 0,33 |
| **GPU je Bild, Median** | **6,85** | **6,33** | **8,58** | 7,11 | 4,81 | 4,61 | 3,92 | **7,74** |
| 95. Perzentil | 9,20 | 7,84 | 10,46 | 10,37 | 5,79 | 6,20 | 5,16 | 8,39 |

**Was gezeichnet wird** (Median; Dreiecke in Tausend; „im Kegel“: dieselbe Ansicht ohne Verdeckung):

| | Stadt stehen | Stadt gehen | Heide am Boden | Hof | aus der Luft | Gefecht |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Kamera: Dreiecke gezeichnet (Phase 1 + 2) | 1 464 | 1 256 | 667 | 1 137 | 492 | 923 |
| Kamera: im Kegel ohne Verdeckung | 3 437 (am Ende der Strecke, mit: 1 701) | 2 858 (mit: 1 207) | 777 | 1 171 | 492 | 924 |
| Kamera: Zeichenbefehle mit Instanzen | 1 291 | 1 607 | 661 | 1 277 | 648 | 779 |
| Impostoren: Dreiecke (zwei je Baum) | 0 | 0 | 14 | 12 | 19 | 22 |
| Kaskaden 1 / 2 / 3: Dreiecke | 82 / 381 / **1 707** | 262 / 536 / **1 251** | 52 / 61 / 66 (dazu Pflanzen) | 60 / 229 / **967** | 53 / 53 / 53 | 90 / 180 / 182 |
| Kaskaden: Zeichenbefehle mit Instanzen | 95 / 409 / 1 783 | 177 / 637 / 1 825 | 16 / 24 / 29 | 18 / 148 / 735 | 14 / 15 / 23 | 35 / 82 / 86 |

**Die CPU je Bild** (ms, Median / 95. Perzentil; unter der Last der Builds): Stadt stehen mit Leben: Szene vorbereiten 6,9 / 18,5, darin
`render3d`s `prepare` 3,8 / 12,2, Aufzeichnen 0,7 / 4,7, der Takt des Spiels 0,6 / 3,5; Stadt gehen 2,8 / 7,9 (`prepare` 1,5 / 4,9),
Aufzeichnen 0,5 / 2,4. Munster: Heide 4,4 / 16,8 (`prepare` 1,7 / 4,6), Aufzeichnen 0,8; Gefecht 4,9 / 8,9 (`prepare` 2,9 / 5,1), Aufzeichnen 0,6.

**Pixel oder Ecken?** Dieselben Orte in 960 × 540 (ein Lauf, unter noch mehr Last, darum nur grob): Impostoren 0,84 → 0,33 ms und die
Durchgänge über das Bild (Verdeckung, Luft, zeitliche Glättung) auf ein Drittel: **sie kosten je Pixel**. Die Pflanzen 2,7 → 1,7 ms und ihre
Schatten gar nicht weniger: **sie kosten je Ecke** (114 000 Pflanzen, nah aus vielen Halmen). Die Instanzen des Platzes ebenso (0,24 → 0,21).

**Woraus die 6,7 ms der Stadt bestehen** (Gehen, 6,33 ms im Median dieser Läufe): 40 % der erste Durchgang der Instanzen (2,5 ms für 1,26
Millionen Dreiecke), 21 % die drei Kaskaden (1,3 ms; die dritte zeichnet 1,25 bis 1,7 Millionen Dreiecke in 1 800 Befehlen, mehr als die
Kamera), 26 % die festen Durchgänge über das Bild (Verdeckung, Zusammensetzen mit Luft, Rauchschicht, zeitliche Glättung, Belichtung,
Bloom: 1,6 bis 1,9 ms, gleich was zu sehen ist), 5 % Hochladen (Skinning der Leute), der Rest Sichtbarkeit und Verdeckung (0,3 ms).

**Woraus die 8,6 ms der Heide bestehen**: 40 % die Pflanzen (2,7 ms zeichnen, 0,75 ms ihre Schatten), 10 % die fernen Bäume als Impostoren
(0,84 ms für 7 000 Vierecke: Überzeichnen mit einem teuren Fragment-Shader, acht Texturzugriffe vor dem `discard`, ohne frühen Tiefentest),
9 % das Gelände (0,6 + 0,17 ms), 21 % die festen Durchgänge über das Bild. Die Instanzen selbst (Fahrzeuge, Bäume nah, Bauten) kosten auf
der Heide wenig (0,24 + 0,15 ms).

**Was render3d schon tut und wo es nicht reicht.**

- **Sichtbarkeit je Instanz auf der GPU** (`cull.wgsl`) kostet fast nichts (0,15 bis 0,2 ms für 10 000 bis 135 000 Instanzen, alle Ansichten).
  Sie arbeitet aber nur je Instanz: Ein nahes Stück der Stadt (32 m, Tausende Dreiecke) wird ganz gezeichnet, sobald ein Zipfel sichtbar ist,
  mit allen Rückseiten und allem, was hinter dem nächsten Haus liegt.
- **Verdeckung in zwei Phasen** halbiert die Dreiecke der Kamera in der Stadt (3,4 → 1,7 und 2,9 → 1,2 Millionen) und kostet 0,15 ms. Auf
  der Heide hilft sie wenig (777 → 667 Tausend). Die Kaskaden haben keine.
- **Schatten** werden jedes Bild ganz neu gezeichnet, obwohl in der Stadt fast nichts sich bewegt; die ferne Kaskade zeichnet mehr Dreiecke
  als die Kamera. Der Test der Werfer (`set_shadow_casters`) nimmt nur, was nicht in die Sicht fallen kann.
- **Impostoren** sind billig in den Ecken, teuer in den Pixeln (oben).
- **Pflanzen** sind gut ausgedünnt (gleiche Arbeit je Verdoppelung der Entfernung), aber nah zu fein: Ecken sind dort ihr Preis.
- **Listen von Bild zu Bild** (S32) halten die CPU klein, solange sich nichts ändert; `prepare` kostet trotzdem 1 bis 4 ms, wo sich viel bewegt
  (Leute mit Skinning, Fahrzeuge im Gefecht).
- **Die festen Durchgänge** (1,6 bis 1,9 ms in 1080p) kosten auch dann, wenn ihr Teil nichts zeigt: die Rauchschicht 0,17 bis 0,2 ms ohne
  eine Wolke im Bild.


### Wie andere dichte Welten zeichnen

Kurz, mit dem, was davon zu unserer Engine und ihren Zielen passt.

| Verfahren | Was es tut | Quelle | Für uns |
| --- | --- | --- | --- |
| GPU-getriebene Pipeline | Sichtbarkeit je Instanz und je Cluster in Rechen-Shadern, die Zeichenbefehle schreibt die GPU, die CPU gibt nur noch wenige `multi_draw_indirect` aus | Haar, Aaltonen: „GPU-Driven Rendering Pipelines“, SIGGRAPH 2015 (Assassin's Creed Unity); Wihlidal: „Optimizing the Graphics Pipeline with Compute“, GDC 2016 | **haben wir schon** für Instanzen (`cull.wgsl`, Listen je Mesh, Multi-Draw auf Voll). Es fehlt die Ebene darunter: Cluster |
| Zwei Phasen der Verdeckung | zuerst zeichnen, was im Bild davor sichtbar war, daraus eine Tiefenpyramide, dann den Rest gegen sie prüfen | Haar, Aaltonen 2015; Karis: „Nanite, A Deep Dive“, SIGGRAPH 2021 | **haben wir** (G5d), nur für die Kamera, nicht für Kaskaden, Pflanzen ja, Gelände nein |
| Cluster (Meshlets) | ein Mesh in Stücke von 64 Ecken / 64 bis 126 Dreiecken, je Stück Kugel und Normalenkegel; ausgesondert wird je Stück (Kegel, Pyramide, Kegel der Rückseiten) | meshoptimizer: „Mesh shading“, „Cluster culling“ (meshoptimizer.org); Wihlidal 2016 | **passt**: ohne Mesh-Shader als Rechen-Shader, der eine Liste sichtbarer Cluster schreibt, gezeichnet mit einem indirekten Befehl je Pipeline (Vertex-Pulling haben wir schon: 32 Byte je Ecke aus einem Speicherpuffer). Geht auf Vulkan, Metal und WebGPU |
| Stetige Detailstufen (Nanite) | Cluster in einem Baum (DAG) aus Gruppen, die gemeinsam vereinfacht werden; je Bild wird ein Schnitt durch den Baum gewählt, Fehler unter einem Pixel; kleine Dreiecke rastert ein Rechen-Shader | Karis 2021; meshoptimizer `clusterlod.h` | später: der Bau (Vereinfachen mit gesperrten Rändern) gehört ins Backen (modeltool), das Wählen in `cull.wgsl`. Der Software-Rasterizer lohnt erst bei Dreiecken unter wenigen Pixeln, also bei Spiel 3 |
| Mesh-Shader | Task- und Mesh-Shader ersetzen Vertex-Stufe und Index-Puffer, Cluster ohne Umweg | `VK_EXT_mesh_shader`; Metal 3 (Objekt- und Mesh-Funktionen) | **nicht als Grundweg**: WebGPU hat keine, viele Telefone (Mali, ältere Adreno) auch nicht. Höchstens ein schnellerer Pfad auf Voll später; der Rechen-Shader-Weg ist auf allen Wegen derselbe |
| Sichtbarkeitspuffer | erst je Pixel nur (Instanz, Dreieck) schreiben, dann einmal je Pixel schattieren | Burns, Hunt: „The Visibility Buffer“, JCGT 2013; Karis 2021 | lohnt, wenn Überzeichnen und Schattieren teuer sind; unsere zwei Phasen mit frühem Tiefentest nehmen schon viel davon. Ein großer Umbau aller Shader (Materialien, Detail, Impostoren): **nicht jetzt** |
| Zwischengespeicherte Schatten | statische Werfer werden in Seiten oder Kaskaden behalten und nur neu gezeichnet, wo sich etwas bewegt hat; bewegte Werfer kommen darüber | Unreal Engine 5: „Virtual Shadow Maps“ (Seiten 128², 16k virtuell, getrennte statische und bewegte Tiefe, Invalidierung nach den Grenzen dessen, was sich bewegt) | **passt sehr**: bei uns steht fast alles still (Stadt, Bäume, Häuser). Einfachste Form: ferne Kaskaden seltener zeichnen; die bessere: statische Tiefe je Kaskade behalten, nur verschieben, bewegte Werfer darauf |
| Impostoren für Wälder | ferne Bäume als Bild aus mehreren Richtungen (oktaedrisch) auf einem Viereck | Brucks: „Octahedral Impostors“ (2018); unsere `impostor.rs` | **haben wir** (hemi-oktaedrisch, GAME2 Welle 4b). Offen: Impostoren ohne eine Instanz je Baum (eine Liste je Zelle auf der GPU, wie die Pflanzen) |
| Gras und Kraut auf der GPU | Orte aus einem Raster, Ausdünnen mit der Entfernung, nichts auf der CPU | Wohllaib: „Procedural Grass in Ghost of Tsushima“, GDC 2021 | **haben wir** (`plants.rs`, Engine-Welle 1) |
| Schattieren mit variabler Rate | in ruhigen Flächen ein Fragment für 2 × 2 Pixel | `VK_KHR_fragment_shading_rate`; D3D12 VRS; Metal: Rasterization Rate Maps | **nicht jetzt**: kein Weg im Browser, auf Telefonen selten, und `lib/gpu` hat es nicht. Unser Ersatz: halbe Auflösung für AO und Rauch (gibt es), Hochrechnen über die Zeit (TAA, nicht gebaut) |
| Multi-Draw im Browser | `multiDrawIndirect` in WebGPU | Chrome: „New in WebGPU 131“, Funktion `chromium-experimental-multi-draw-indirect`, nur hinter einer Flagge | **nicht verlassen**: Basis zeichnet weiter je Liste einen Befehl; darum soll die Zahl der Listen klein bleiben (Cluster einer Pipeline in *eine* Liste, nicht eine Liste je Mesh) |

### Ausprobiert: Kaskaden im Takt (Prototyp)

**Warum dieser Schritt.** Die Messung oben zeigt drei Posten, die je Bild Arbeit wiederholen, die sich kaum ändert: die Kaskaden (Stadt
1,3 ms, Heide 1,1 ms), die Pflanzen (Heide 3,4 ms) und die Impostoren (überall 0,85 ms). Die Kaskaden treffen beide Welten, und ihre einfachste
Abhilfe ist klein genug für einen Prototyp, den man messen und behalten kann: **die fernen Kaskaden nicht jedes Bild zeichnen.** Was
stillsteht, hat in einer Schattenkarte, die ein paar Bilder alt ist, genau denselben Schatten (die Texel liegen fest auf der Welt, G5c);
nur was sich bewegt, wirft in den fernen Kaskaden bis zu drei Bilder alten Schatten.

**Gebaut** (`render3d`: `Scene::set_cascade_every([n; 4])`; Spiel: `--kaskaden-takt 1,2,4`): Kaskade k wird nur in jedem n-ten Bild ausgesondert
und gezeichnet, die Kaskaden versetzt (nie zwei langsame im selben Bild). Dazwischen bleibt ihre Ebene der Karte stehen, und die Empfänger
lesen sie mit der Kaskade, für die sie gezeichnet wurde. Eine neue Sonne, eine andere Größe oder eine Kaskade, die mehr als ein Viertel ihres
Radius gewandert ist, wird sofort neu gezeichnet. Eine gehaltene Kaskade wirft alles in ihrem Kasten (der Test der Werfer nimmt die Kamera
des Bildes an, in dem gezeichnet wird; die Kamera kann sich bis zum nächsten drehen). Vorgabe: alle 1, wie vorher.

**Gemessen**, im selben Lauf abwechselnd in Blöcken von 30 Bildern (die Last der anderen trifft beide gleich; je Variante 2 160 Bilder in der
Stadt, 240 je Ort auf dem Platz; Takt 1, 2, 4 für die drei Kaskaden; GPU je Bild in ms, ruhigstes Zehntel / Median):

| Ort | jede Kaskade jedes Bild | im Takt 1, 2, 4 | Schatten vorher → nachher (Median) |
| --- | --- | --- | --- |
| Stadt, Gehen (135 m, mit Leben) | 5,62 / 6,13 | **4,80 / 5,67** | 1,53 → 1,05 |
| Heide am Boden | 7,59 / 7,64 | 6,93 / 7,39 | 1,26 → 1,05 |
| Heide weit | 5,94 / 5,99 | 5,42 / 5,80 | 0,90 → 0,71 |
| Hof | 4,56 / 5,41 | 4,17 / 4,91 | 0,96 → 0,49 |
| Hof unten | 4,21 / 4,94 | 3,77 / 4,56 | 1,07 → 0,65 |
| aus der Luft | 3,69 / 4,57 | 3,58 / 4,42 | 0,37 → 0,24 |
| Gefecht nach 73 s | 6,87 / 7,12 | 6,53 / 6,85 | 1,02 → 0,84 |
| Gefecht nach 109 s | 7,16 / 7,23 | 6,64 / 6,96 | 1,02 → 0,80 |

Im Mittel spart es so viel wie die Hälfte der zweiten und drei Viertel der dritten Kaskade: in der Stadt beim Gehen rund 0,5 ms im Median und
0,8 ms im ruhigsten Zehntel, auf dem Platz 0,15 bis 0,5 ms. Das 95. Perzentil bleibt fast, wie es war (ein Bild, in dem eine langsame Kaskade
dran ist, kostet so viel wie vorher; es sind nie zwei zugleich).

**Bilder.** `--munster-bilder` mit und ohne den Takt (Heide, Hof von oben und unten, sechs Augenblicke des Gefechts mit fahrenden Panzern,
vier aus der Luft): 13 Bilder, 12 Byte für Byte gleich, im dreizehnten einige Pixel um höchstens 3 von 255 (ein fahrendes Fahrzeug in einer
fernen Kaskade). Dass bewegte Schatten in 20 bis 60 m einige Bilder zurückhängen, ist in diesen Bildern nicht zu sehen; ob man es im
Fenster beim Fahren sieht, habe ich nicht prüfen können (keine echten Fenster für Spiele in dieser Welle).

**Was es nicht löst**: Die Kaskade, die dran ist, zeichnet weiter alles. Der nächste Schritt ist der eigentliche Speicher: je Kaskade die Tiefe
der stillstehenden Werfer behalten (beim Wandern der Kaskade verschoben, nur die neuen Ränder gezeichnet), darauf jedes Bild nur, was sich
bewegt (Fahrzeuge, Leute, Pflanzen im Wind). Das braucht eine Unterscheidung „steht“ und „bewegt sich“ je Instanz (unten, Z5).

### Stresstest: die nahen Stücke der Stadt mit vierfachen Dreiecken

`game2 --bench --bench-teil stadt --bench-detail --nur stehen --dreiecke-mal 1` (neu: `Renderer::set_mesh_stress`): jedes Dreieck der nahen
Stücke an seinen Kantenmitten in vier geteilt, die Form gleich (die Stellvertreter, Leute und Fahrzeuge unverändert). Zehnfach ging nicht: Die
Netze wären auf der Karte rund 4 GB groß, und die Karte teilen sich andere. Zwei Läufe je Variante im Wechsel, Stehen am Markt, 1080p:

| | Dreiecke wie gebacken | vierfach geteilt | Zuwachs |
| --- | ---: | ---: | ---: |
| Kamera: Dreiecke gezeichnet | 1,45 Mio. | 4,52 Mio. | × 3,1 |
| Kaskaden 1 / 2 / 3: Dreiecke | 0,08 / 0,38 / 1,71 Mio. | 0,18 / 1,15 / 6,07 Mio. | × 3,4 |
| im Kegel ohne Verdeckung (am Ende) | 3,44 Mio. | 7,42 Mio. | |
| Schatten (Kaskaden) | 0,87 / 0,95 ms | 1,61 / 1,65 ms | **+0,7 ms** |
| erster Durchgang, Instanzen | 2,25 / 2,33 ms | 2,86 / 3,03 ms | **+0,6 ms** |
| GPU je Bild, Median | 5,44 / 5,72 ms | 6,93 / 6,98 ms | +1,4 ms |
| Netze auf der GPU | 454 MB | 859 MB | |
| CPU (`prepare`, aufzeichnen) | 1,9 / 0,6 ms | 1,9 / 0,6 ms | gleich |

- **Der erste Durchgang wächst kaum** (+25 % für dreimal so viele Dreiecke): Bei 1,5 Millionen Dreiecken kostet er vor allem Pixel (das Bild
  von Stil 1 mit weichen Schatten, Himmelslicht, zwei Zielen). Die Ecken kosten hier rund 0,2 ms je Million Dreiecke.
- **Die Schatten wachsen am schnellsten**: Sie haben keine Pixelarbeit, die den Zuwachs verdeckt, keine Verdeckung, und die dritte Kaskade
  zeichnet schon heute mehr als die Kamera (rund 0,16 ms je Million Dreiecke).
- **Hochgerechnet auf zehnfache Dreiecke** (Spiel 3: Kamera rund 15, Kaskaden rund 20 Millionen): erster Durchgang +2,5 bis 3 ms, Schatten +3
  ms, zusammen rund 11 bis 12 ms statt 5,5 ms, und 4 bis 5 GB Netze. **Zuerst bricht der Schatten**, dann die Ecken der Kamera; Sichtbarkeit,
  Zeichenbefehle und CPU wachsen mit der Zahl der Instanzen, nicht der Dreiecke, und bleiben, wie sie sind. Mehr Instanzen (statt dichterer
  Netze) träfen dagegen die CPU: `prepare` kostet heute schon 1 bis 4 ms, wo sich viel bewegt, und auf Basis (Browser) ist jede Liste ein
  Zeichenbefehl.

### Entwurf: womit die Engine in den nächsten Jahren zeichnet

Ziel: Die Kosten folgen dem, was im Bild ist, nicht dem, was in der Welt ist, auf allen Wegen mit demselben WGSL.

1. **Instanzen bleiben die Einheit der Welt, Cluster werden die Einheit des Zeichnens.** Große, stillstehende Netze (nahe Stücke,
   Stellvertreter, Gebäude, Fahrzeuge) liegen als Cluster von 64 Dreiecken vor (gebacken von `modeltool`, das Format von „platte“), je Cluster
   Kugel und Normalenkegel. Ein Rechen-Shader nach `cull.wgsl` sondert Cluster aus (Sichtkegel, Kegel der Rückseiten, Pyramide der Phase 1) und
   schreibt eine Liste sichtbarer Cluster; gezeichnet wird mit einem indirekten Befehl je Pipeline (Vertex-Pulling: Cluster und Dreieck aus dem
   Index der Ecke). Kleine Netze (Pflanzenteile, Figuren) bleiben, wie sie sind. Für Basis und den Browser ist das sogar besser als heute:
   wenige Befehle statt einem je Liste. Mesh-Shader später als schnellerer Weg auf Voll, nicht als Grundlage.
2. **Schatten mit Gedächtnis.** Je Kaskade eine Tiefe der stillstehenden Werfer, die bleibt und beim Wandern verschoben wird; jedes Bild nur
   das Bewegte darüber (Stufe 1 ist der Takt dieses Prototyps). Die Werfer kommen als Cluster mit demselben Aussondern, gegen die Kaskade und
   den Test der Werfer. Ferne Schatten wie heute als Karten der Schattenhöhe.
3. **Pixel sparen, wo Pixel teuer sind**: Impostoren mit einem Vordurchgang der Deckung (nur Alpha, schreibt Tiefe) und danach schattiert mit
   frühem Tiefentest ohne `discard`; die Rauchschicht und andere feste Durchgänge nur, wenn ihr Inhalt im Bild ist; für schwache Klassen das
   Bild kleiner zeichnen und über die Zeit hochrechnen (TAA hat die Bewegung schon).
4. **Pflanzen**: nah gröbere Stufen (weniger Halme, mehr Fläche je Dreieck), ihre Schatten nur aus der ersten Kaskade oder aus einer groben
   Stufe; sie bleiben auf der GPU gesetzt.
5. **Was gleich bleibt**: Sichtbarkeit je Instanz auf der GPU, Listen von Bild zu Bild, Verdeckung in zwei Phasen, das Bild von Stil 1,
   Impostoren und Pflanzen als eigene Wege.

**Nach Klassen** (`Quality`): High alles; Medium Cluster, Schatten mit Gedächtnis, halbe Verdeckung, Pflanzen 60 %; Low ohne Verdeckung, zwei
Kaskaden im Takt, Impostoren früher, 75 % Auflösung; Browser und Telefone wie Low oder Medium, aber mit wenigen Durchgängen (auf
Kachel-GPUs kostet jedes Laden und Speichern eines Ziels), Cluster ohne Multi-Draw (ein Befehl je Pipeline), kein Mesh-Shader.

**Was „Im Bild“ von den anderen braucht.** Von „Im Speicher“: Residenz je Clustergruppe und je Stufe (nicht nur je Zelle), ein Budget für
Netze auf der GPU (vierfach dichtere Netze verdoppelten sie schon), die Unterscheidung „steht“ und „bewegt sich“ je Instanz für die Schatten,
ein Bescheid, wenn Cluster kommen oder gehen (damit die gehaltenen Schatten an der Stelle neu zeichnen). Von „Auf der Platte“: Netze als
Cluster in der Reihenfolge, in der die GPU sie liest (quantisierte Positionen, Normalen oktaedrisch, 8-Bit-Indizes je Cluster, Kugel und
Kegel), so dass beim Laden nichts umgerechnet wird; Stufen als Baum von Clustern, wenn Spiel 3 stetige Detailstufen will; Impostoren als
Atlanten im Kompressionsformat der Klasse (BC7 auf dem Desktop, ASTC/ETC2 auf Telefonen).

### Zuschnitt der Umsetzungswelle

| Stück | Was | Aufwand (Agent-Stunden) | Risiko | Was der Nutzer merkt |
| --- | --- | ---: | --- | --- |
| Z1 | Messen bleibt: `set_pass_detail` mit Tests, Überzeichnen zählen (ein Zähler je Pixel in einem eigenen Lauf), die Messung in die Testreihe als Bericht | 3 | niedrig | nichts; jede spätere Welle misst gleich |
| Z2 | Kaskaden im Takt fertig machen: Test in `render3dtest` (stillstehende Szene Byte für Byte, bewegter Werfer höchstens n−1 Bilder alt), Klassen-Vorgabe, im Fenster ansehen | 3 bis 4 | niedrig | Stadt beim Gehen rund 0,5 ms schneller; fern hängen bewegte Schatten ein paar Bilder nach |
| Z3 | Impostoren: Vordurchgang der Deckung, dann schattiert mit frühem Tiefentest | 5 bis 7 | mittel (gleiche Tiefe in zwei Pipelines, Browser) | Munster 0,4 bis 0,6 ms schneller (geschätzt) |
| Z4 | Pflanzen: nah gröbere Stufen, Schatten nur aus Kaskade 1 oder einer groben Stufe | 4 bis 6 | niedrig bis mittel (das Bild der Heide ändert sich) | Heide am Boden 1 bis 1,5 ms schneller (geschätzt) |
| Z5 | Schatten mit Gedächtnis: Tiefe der stillstehenden Werfer je Kaskade, verschoben, das Bewegte darüber; „steht“ je Instanz | 12 bis 16 | mittel bis hoch | Stadt weitere 0,5 bis 0,8 ms; Schatten kosten fast nur noch, was sich bewegt |
| Z6 | Cluster: Backen in `modeltool` (mit „platte“), Aussondern je Cluster in `render3d`, ein Befehl je Pipeline, alle Wege | 25 bis 35 | hoch | erst einmal wenig (der erste Durchgang kostet heute Pixel); die Voraussetzung für Spiel 3: Kosten folgen dem Bild |
| Z7 | Feste Durchgänge: Rauchschicht nur mit Rauch im Bild, Belichtung/Bloom/letzter Durchgang zusammenlegen, kleiner zeichnen und hochrechnen für Low | 4 bis 6 | niedrig | 0,2 bis 0,4 ms überall, auf schwachen GPUs mehr |
| Z8 | CPU: `prepare` (1 bis 4 ms, wo sich viel bewegt) aufteilen und messen, Skinning der Leute, Fahrzeuge im Gefecht | 6 bis 10 | mittel | ruhigere Bilder beim Gehen durch die volle Stadt und im Gefecht |

Reihenfolge: Z1 und Z2 zuerst (klein, sofort messbar), dann Z4 und Z3 (Munster unter 6,7 ms), Z7, dann Z5; Z6 als eigene größere Welle
zusammen mit dem Clusterformat von „platte“. Mit Z2 bis Z4 und Z7 läge die Heide am Boden nach diesen Messungen bei rund 5,5 ms und die
Stadt beim Gehen bei rund 5 ms (geschätzt aus den Teilen oben, nicht gemessen).

### Offen und Fragen an den Nutzer

- **Was nicht gemessen ist**: andere GPUs (Iris Xe, M2, Telefone, der Browser hat keine Zeitstempel); eine freie Karte (alle Zahlen unter
  der Last anderer Sitzungen, 10 bis 61 % der Karte); Überzeichnen direkt (`lib/gpu` hat keine Statistik-Abfragen; geschätzt nur über die
  Auflösung); das Fahren durch die Stadt mit dem Detail (nur Stehen und Gehen); die Kosten der Zeitstempel selbst innerhalb der Durchgänge
  (nicht eigens gemessen: die Stadt beim Gehen lag ohne Detail im Wechsellauf bei 6,1 ms, mit Detail in einem früheren Lauf unter mehr Last
  bei 6,3 ms; GAME2.md nennt 6,2 ms).
- **Frage 1**: Dürfen ferne Schatten bewegter Dinge (über 8 m in der Stadt, über rund 20 m auf dem Platz) ein bis drei Bilder nachhängen
  (Z2)? Im Bild war es nicht zu sehen; im Fenster beim Fahren könnte man es bemerken.
- **Frage 2**: Soll die Heide am Boden weniger fein werden dürfen (Z4: nah gröbere Polster, weniger Schatten von Gras), oder soll die Zeit
  anderswo herkommen?
- **Frage 3**: Cluster (Z6) jetzt als eigene Welle zusammen mit dem Format von „platte“, oder erst, wenn Spiel 3 beginnt? Für Spiel 2 bringen
  Z2 bis Z5 mehr.
