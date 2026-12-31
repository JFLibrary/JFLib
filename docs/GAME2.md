# Spiel 2: Plan

Stand 2026-12-06 (Stil nach Welle 1 neu entschieden), auf Basis von `main` 6e458bf6. Spiel 1 ([GAME1.md](GAME1.md)) ist technisch abgeschlossen; Spiel 2 ist
der nächste Schritt der Engine ([GAME.md](GAME.md)): kein Shooter, eine Stadt. Arbeitsname `game2` („Spiel 2“), App-ID
vorläufig `org.jfreund.game2`, bis der Nutzer einen Namen wählt.

## Entscheidungen

Vom Nutzer am 05.12.2026:

| Nr. | Entscheidung |
| --- | --- |
| S1 | Spiel 1 bekommt keine tiefere Arbeit mehr; Welle 4 war seine letzte technische Welle. |
| S2 | Spiel 2 ist „Stil 1“: Cartoon- und Bauklotz-Stil, aber deutlich detaillierter, in Richtung eines echten Spiels. Spiel 3 wird das erste sehr realistische („Stil 2“). Gehen beide auf, bleiben die zwei Stile als Stile in Engine und Bibliothek. Was „detaillierter“ heißt, legt S10 fest. |
| S3 | Kein Shooter: eine deutsche Altstadt 1880–1930. Die Waffen bleiben, aber ohne größere Bedeutung. |
| S4 | Inhalt nach der Skizze (unten, [Inhalt](#inhalt)), angenommen am 05.12.2026. |
| S5 | Einzelspieler, aber so gebaut, dass Mehrspieler später dazukommen kann: der Spielzustand getrennt von Bild und Eingabe, deterministisch wie in Spiel 1. |
| S6 | Dritte Person: die Kamera hinter der Figur, beim Fahren hinter dem Auto; an der Schießbude die Ich-Sicht. |
| S7 | Erst der Desktop (Windows, Linux, macOS); der Browser folgt, wenn die Stadt steht. |
| S8 | Eine große Welt von mehreren km²: Stadt und Landschaft, also Nachladen in Zellen, Gelände und Vegetation von Anfang an (mein Vorschlag war 600 × 600 m). |
| S9 | Fahrzeuge im Stil der 1910er Jahre mit erfundenen Marken: keine echten Namen oder Logos (Mercedes, Opel) im öffentlichen Repository. |
| S10 | (06.12.2026, nach den Bildern von Welle 1) Der Stil ist noch viel zu nah an Spiel 1. Die Mechaniken passen, der Detailgrad muss deutlich hinauf, auch wenn das Modellieren länger dauert. Stil 1 heißt darum **stilisiert-detailliert**: ausmodellierte Formen statt Quader, Figuren mit Gesichtern, Kleidung und Händen, Häuser mit echtem Fachwerk, Fenstern, Läden und Ziegeln, gemalt wirkende Texturen, weiches Licht mit Umgebungsverdeckung, keine harten Umrisse; etwa der Detailgrad großer stilisierter Abenteuerspiele (ohne eines nachzubauen). |
| S11 | (06.12.2026) Figuren sind glatte Modelle mit Haut, die sich an den Gelenken biegen: Skinning auf der GPU kommt schon in Spiel 2. |
| S12 | (06.12.2026) Vor dem Bau der Stadt eine **Stilprobe**: eine Straßenecke am Markt im Ziel-Detail, die der Nutzer an Bildern abnimmt. (08.12.2026) **Das Aussehen ist abgenommen**; die Mängel der Modelle (Überlappungen, verschobene und fehlende Teile) behebt die Qualitätsrunde vor Welle 3. |
| S13 | (09.12.2026, nach Welle 4) Namen: Der Großonkel heißt **Haberland** wie die Uhrmacherei im Plan; der Kutscher bleibt **Lindner** (die Läden der Stadt tragen den Namen nicht mehr). |
| S14 | (09.12.2026) Eine **Schulterkamera** mit Umsehen bei gedrückter rechter Maustaste; im fahrenden Wagen **sitzt die Figur am Steuer**. |
| S15 | (09.12.2026) Das 95. Perzentil der Bildzeit unter 144 Bildern/s ist vorerst in Ordnung, Optimieren bleibt eine Aufgabe jeder Welle. Gebackene Zellen dürfen 100–160 MB groß sein; die Modelle in den Zellen werden trotzdem kompakt gespeichert (bis Welle 4 waren nur die Texturen komprimiert). Das Punktmuster beim Überblenden der Detailstufen bleibt, bis TAA kommt (Welle 6). |
| S16 | (09.12.2026) Grün und Stadt: Baumkronen und Arten nach Stil 1, Büsche mit Laub bis zum Boden; Wind und junge Bäume in einer späteren Welle. Die Hinterhöfe werden gefüllt. **Ein Haus, das man von zwei oder drei Seiten sieht** (an Plätzen, Ecken, Lücken), ist auf diesen Seiten ausgearbeitet: keine kahle Wand zum Platz. Der Weiler im Südosten wird gebaut, die 14 nicht gebauten Bäume des Plans werden verschoben; `citymap.jfs` (1,05 MB erzeugt) bleibt im Repository. |
| S17 | (09.12.2026) **GameCAD wird allgemein** für jedes Spiel mit JFLib (bis Welle 4 auf die Teile von Spiel 2 gebaut); umgebaut wird später, zusammen mit der Engine-IDE. Bis dahin keine Punktarten nur für Spiel 2, sondern eine allgemeine **Markierung mit Namen**, die jedes Spiel selbst deutet ([GAMECAD.md](GAMECAD.md#weitere-entscheidungen-08122026)). |
| S18 | (10.12.2026, nach der Runde nach Welle 4) Der **Platz des Fahrers** im Wagen der Stilprobe wird mit der Figur neu gebaut: der Sitz höher, das Lenkrad höher und steiler, die Pedale tiefer, Hüfte und Knie höchstens 90 Grad gebeugt. Die zweite Prüfsumme von modeltool (die Stilprobe) darf sich dafür ändern. |
| S19 | (10.12.2026) **AO in halber Auflösung** (im Vergleich 7,1 → 5,4 ms je Bild, im Bild kein sichtbarer Unterschied); die vier Kaskaden der Schatten bleiben. |
| S20 | (10.12.2026) Die **Kamera** behält ihre Werte (Schulter 0,45 m, Abstand 2,1 m, zu Fuß kein Zurückschwenken). Bei gehaltener rechter Maustaste wird der Zeiger **verborgen, nie gefangen**. Das Gefühl prüft der Nutzer von Hand. |
| S21 | (10.12.2026) **Kronen**: die Linde dichter (eiförmig, kaum Lücken), die Kastanie etwas dichter; Platane und Obstbäume bleiben, wie sie sind. |
| S22 | (10.12.2026) **Die ganze Stadt als eine Welt** in Welle 5, als Option von `welt.py`, zusammen mit dem Verteilen des Hochladens einer dichten Zelle auf mehrere Bilder (heute 107 ms in einem Bild). |
| S23 | (10.12.2026) **Die Fenster der Stilprobe** an allen Seiten, die man von öffentlichem Boden sieht, in Welle 5; dafür bekommt modeltool Drehen und Verschieben in einem Schritt. Zu den Höfen bleiben die schlichten Fenster. |
| S24 | (10.12.2026) **Reklamen**: höchstens eine je Brandwand und nur auf etwa jeder zweiten freien Brandwand. |
| S25 | (10.12.2026) Stadtkirche und Bahnhof bleiben vorerst von der Prüfung der kahlen Wände ausgenommen; ihre **Gliederung** (Gesimse, Blenden und Schlitze am Turm, Fenster in den Flanken der Halle) kommt in Welle 5, danach fällt die Ausnahme. |
| S26 | (10.12.2026) Die **schwebende Linie** über dem Markt (rechts in den Bildern vom Rathaus, seit Welle 4; vermutlich ein Stück Oberleitung ohne Masten am Rand des gebackenen Viertels) wird zu Beginn von Welle 5 geklärt und behoben. |
| S27 | (10.12.2026, zum Fahrer der Vorrunde) Das Lenkrad bleibt 55 Grad geneigt; die vordere Lehne über der Karosserie ist in Ordnung; 40 Grad Einschlag am Lenkrad reichen. **Ein- und Aussteigen** mit sich öffnenden Türen wird eine eigene Runde. |
| S28 | (10.12.2026, nach der Vorrunde) Die Kamera des Bilds `markt_rathaus` dreht sich, bis der Mast am rechten Rand ganz im Bild oder ganz draußen steht; der innere Daumen des Fahrers liegt auf dem Kranz des Lenkrads. |
| S29 | (10.12.2026) **Maueranker** gemischt: jedes Haus bekommt nach seinem Samen Splinte, S- oder X-Anker, ein Haus bleibt bei einer Form. |
| S30 | (10.12.2026) Die Stadt heißt **Gerbersheim** (erfunden; eine Websuche fand keinen Ort dieses Namens); der Bahnhof trägt den Schriftzug. |
| S31 | (10.12.2026) Eine **eigene Runde vor Welle 5** macht die ganze Stadt flüssig und zur Welt des Spiels: Teile eines Materials beim Backen zusammenfassen, Detailstufen, die CPU-Kopie der Meshes freigeben, ein Boden ohne Seitenflächen an den Zellgrenzen, der Flug mit nur 32 von 91 Zellen geklärt. Welle 5 (Verkehr, Straßenbahn) baut darauf. |
| S32 | (12.12.2026, nach der zweiten Vorrunde) Die **Detailstufen der Stadt bleiben an**, auch wenn sie auf der RTX 2070 SUPER keine Zeit bringen. Vor Welle 5 behebt eine kleine Runde ihre zwei Schwächen: Flächen, die in einer Stufe verschwinden (der Sockel in 50 bis 60 m), und das teure Überblenden. |
| S32a | (16.12.2026, folgt aus S35) Die Detailstufen mit ihrem Überblenden gibt es nicht mehr: Nah ist alles in vollem Detail, ab 60 bis 80 m steht ein einfacher Stellvertreter an derselben Stelle ([die Welt](#grundlagenrunde-die-welt-stand-16122026)). |
| S33 | (15.12.2026, nach der Runde der Detailstufen) **Vor Welle 5 wird das Backen der Stadt schneller**: nur geänderte Zellen werden neu gebacken, mehrere zugleich, und das laufende Spiel tauscht eine neu gebackene Zelle ohne Neustart aus. Die gebackenen Bytes bleiben dabei dieselben. |
| S34 | (15.12.2026, vor Welle 5, Teil 2) **Der Umriss der Geschichte** in sechs Kapiteln, wie unter [Geschichte](#die-geschichte-in-kapiteln-s34) beschrieben; zwei bis drei Stunden Spielzeit; keine Musik, nur die Klänge der Stadt. |
| S35 | (15.12.2026, nach dem ersten Spielen der ganzen Stadt) Die Stadt wird **erst beim Start eines Spiels geladen**, hinter einem Ladebildschirm; die Figur **springt**. Speicher und GPU-Last sind für dieses Bild viel zu hoch: **Das Laden und Zeichnen der Welt wird grundlegend neu gebaut**, nicht nachgebessert, zusammen mit einem ruhigen Bild (kein Flimmern) und Straßen, deren Pflaster der Richtung der Straße folgt. Diese Grundlagenrunde kommt vor Teil 2 von Welle 5. |
| S36 | (15.12.2026, ändert S20) **Die Sicht folgt der Maus.** Das Spiel fängt den Zeiger, solange gespielt wird; in jedem Menü, im Gespräch und an der Werkbank ist er frei. Esc und ein Wechsel des Fensters geben ihn sofort frei, das Spiel macht dann Pause. Wie schnell die Sicht folgt, steht im Pausenmenü. Läufe der Tests fangen nie den echten Zeiger. |
| S37 | (18.12.2026, nach dem zweiten Spielen) **450 Leute** statt 900 und **30 Fahrzeuge am Tag, 14 am Abend** statt 18 und 8 bleiben der Standard; die Mischung der Fahrzeuge bleibt (von zehn zwei Tourenwagen, ein Lieferwagen, drei Droschken, vier Karren). Zum Ausprobieren `--leute N`, `--autos N[,M]`. Vor jedem neuen Inhalt kommen erst die Fehler und dann die Leistung der Engine (Forschungswelle L1). |
| S38 | (21.12.2026) **Die ganze Stadt bekommt ein Gelände**, nicht nur einen Hügel unter dem Schloss. Gerbersheim liegt in einem Flusstal: der Markt bleibt auf 0 m, der Bahnhof +7, die Alte Brücke −5, der Vorhof des Schlosses +14, das Schloss +20 bis +22, Gut Lindenhof +23, Erlenried +4; die Straßenbahn steigt höchstens 5,8 %. Der Höhenplan ist freigegeben. Gebaut als eigene Welle nach dem Leben und der Geschichte (23.12.2026), das Schloss vorher für sich; die Höhen in GameCAD zu bearbeiten (GC5) kommt später. |
| S39 | (22.12.2026, nach der Flimmer-Runde) Bei 165 Hz zeichnet das Fenster **82,5 Bilder je Sekunde** statt 55; die Grenze von 80 (S35) gibt dafür um 3,5 % nach. Die Grafikkarte (RTX 2070 SUPER) ist damit zu etwa 58 % statt 39 % ausgelastet; `--rate 60` gibt wieder 55. |

## Inhalt

**Ort und Zeit.** Eine erfundene Kleinstadt im Sommer 1912, in einem Flusstal. Es gibt frühe Autos, eine elektrische
Straßenbahn, Gaslaternen und schon elektrische. Die Stadt heißt Gerbersheim (S30).

**Geschichte.** Man kommt mit dem Zug an. Der Großonkel, Uhrmacher und Tüftler, ist verschwunden und hat einem seine
Werkstatt am Markt hinterlassen, samt Schulden. Um die Werkstatt zu halten, verdient man Geld; dabei findet man nach und
nach Hinweise, die zum Schloss führen. Der Schluss ist das Stadtfest.

### Die Geschichte in Kapiteln (S34)

1. **Ankunft.** Man kommt mit dem Zug an (Zwischensequenz 1) und übernimmt die Werkstatt samt 1200 Mark Schulden bei Hagedorns
   Darlehenskasse. Die erste Reparatur ist die Taschenuhr des Kutschers Lindner.
2. **Der Name Haberland.** In den Uhren, die man repariert, finden sich eingeritzte Zeichen des Großonkels; sein Kassenbuch nennt
   Lieferungen zum Schloss.
3. **Über Land.** Auf Botenfahrten nach Erlenried und zum Gut Lindenhof erzählen Leute von Kisten, die er nachts abgeholt hat.
4. **Linie 1.** Als Fahrer der Straßenbahn kommt man täglich zum Schloss. Der Verwalter lässt einen hinein, wenn man die Turmuhr
   repariert.
5. **Das Schloss.** Im Turm liegt die geheime Werkstatt des Großonkels, und er selbst mit gebrochenem Bein (Zwischensequenz 2). Er baut
   dort heimlich eine große Figurenuhr für das Rathaus.
6. **Das Stadtfest.** Man baut die Uhr mit ihm fertig; sie läuft zum ersten Mal vor der ganzen Stadt, die Schulden sind bezahlt, es
   gibt ein Feuerwerk (Zwischensequenz 3).

**Geld verdienen.**

- Reparaturaufträge in der Werkstatt: Uhren und Geräte, über das Benutzen von Dingen (öffnen, Teil wählen, einsetzen).
- Botengänge und Taxifahrten mit dem alten Wagen des Onkels, auch über Land in die Nachbarorte.
- Schichten auf der Straßenbahn (fahren, an den Haltestellen halten, klingeln).
- Die Schießbude beim Schützenfest: Hier lebt die Waffenmechanik aus Spiel 1 weiter, in der Ich-Sicht.

**Orte.** Die große Welt (S8), als Vorschlag rund 3 × 3 km:

- die Stadt (etwa 700 × 600 m): Marktplatz mit Rathaus, Kirche und Brunnen, Fachwerkgassen, Läden, ein Wirtshaus,
  die Werkstatt; Bahnhof, Fluss mit Brücke und Uferweg, die Festwiese;
- das Schloss auf dem Hügel über der Stadt, mit Park;
- die Landschaft: ein Nachbardorf, ein Gut, Wald, Felder, Landstraßen für die Fahrten;
- eine Straßenbahnlinie Bahnhof – Markt – Schloss.

Etwa zehn Gebäude sind zu betreten (Werkstatt, Rathaus, Kirche, Bahnhof, Wirtshaus, zwei bis drei Läden, Räume des
Schlosses); die übrigen sind Fassade.

**Mechaniken.** Gehen und laufen in der dritten Person, Gebäude betreten, Dinge benutzen, mit Figuren reden (Text,
keine Stimmen), Autos fahren, Straßenbahn fahren, Geld und ein kleines Inventar, Aufträge, eine Karte, Speichern.
Drei kurze Zwischensequenzen: die Ankunft am Bahnhof, der Fund im Schloss, der Schluss beim Stadtfest mit Feuerwerk.

**Nicht in Spiel 2.** Kampf außerhalb der Schießbude, Stimmen, Mehrspieler (S5: später möglich), Browser (S7: später),
Telefone, eine Wirtschaftssimulation über die Aufträge hinaus.

## Aufbau

Wie Spiel 1:

- **`apps/game2`** ist das Fenster: Bild, Klang, Eingabe, Menüs.
- **`apps/game2/crates/game2_core`** ist die Spiellogik ohne GPU: Figur, Fahrzeuge, Straßenbahn, Figuren der Stadt,
  Verkehr, Aufträge, Geld. Ein Tick ist eine reine Funktion von Zustand und Eingabe, mit festem Takt und
  Prüfsummen auf allen Zielen. Das hält den Weg zum Mehrspieler offen (S5), ohne ihn jetzt zu bauen.
- **Inhalt in JFScript**, gebaut mit `modeltool` und gebacken zu Zellen, die eingecheckt werden. Ein Werkzeug baut
  sie Byte für Byte nach, wie `tools/content.py` in Spiel 1.

JFScript ruht seit dem 03.12.2026: Spiel 2 nimmt die Sprache, wie sie ist (S7b). Wünsche an die Sprache werden
gesammelt und gefragt, bevor etwas in JFScript gebaut wird.

## Was die Engine dafür braucht

Die Stufen G7i, G7j und G7n aus [GAME.md](GAME.md) werden hier für Spiel 2 neu geschnitten. Dazu kommen
Spielsysteme, die keine Stufe hatten.

**Figuren (G7i, `lib/anim`, seit Welle 1).** Skelette, Clips, Überblenden, ein Zustandsautomat, Bewegung aus der
Wurzel, einfache IK für Füße und Blick; `lib/gltf` liest Skins und Animationen. Die Figuren sind glatte Modelle mit
Haut (S11): **Skinning auf der GPU** in `render3d` (Gelenke und Gewichte je Ecke, Schatten, Verdeckung mit der
bewegten Hülle) kommt deshalb schon in Spiel 2. Modelliert werden sie in JFScript aus Grundkörpern, die eine
Unterteilung glättet (`lib/geom`: Unterteilungsflächen), mit Gewichten, die das Werkzeug aus dem Skelett ausrechnet
und das Skript nachbessern kann. Die Figuren aus starren Teilen (Welle 1) bleiben für Dinge mit Gelenken: Räder,
Türen, Uhrwerke, Werkzeug.

**Fahrzeuge (`lib/physics`).** Ein Fahrzeug mit Rädern als Strahlen: Federung, Reifenhaftung, Lenkung,
Antrieb, Bremse, deterministisch wie der Character-Controller. Die Straßenbahn ist ein bewegter Körper auf Schienen
(`World::set_moving`, seit Welle 4 da) und trägt die Figur mit.

**Große Welt (G7j).**

- Zellen (etwa 128 m), im Hintergrund geladen und entladen: Bild, Kollision und Figuren der Zelle. Der Ursprung
  folgt der Kamera.
- Gelände: ein Höhenfeld mit Clipmaps und gemischten Materialien (Wiese, Weg, Acker, Fels). Die Kollision ist ein
  Dreiecksnetz je Zelle; eine eigene Form für Höhenfelder in `lib/physics` nur, wenn eine Messung sie verlangt.
- Vegetation als Instanzen mit Detailstufen und Impostoren; Netze vereinfachen für Detailstufen (`lib/geom`).
- Komprimierte Texturen (BC7 auf dem Desktop, ein Kodierer im Werkzeug, KTX2); ASTC und der Browser später (S7).
- Verdeckung für die Schatten-Kaskaden.

**Die Stadt (G7n).** In JFScript auf `lib/geom`: Straßennetz, Blöcke, Parzellen; eine Grammatik für Häuser
(Baukörper, Geschosse, Fachwerk, Putz, Ziegel, Fensterfelder, Erker, Dächer mit Gauben); Straßenmöbel (Laternen,
Brunnen, Bänke, Schilder, Masten der Straßenbahn); Einzelstücke (Kirche, Rathaus, Schloss, Bahnhof, Brücke);
Innenräume aus Modulen. Die Schleife für KI aus G7g: Beschreibung, Skript, Bilder aus festen Kameras, Messwerte,
Kritik, Änderung. Jede Zelle hat ein Budget an Dreiecken und Instanzen.

**Spielsysteme (`lib/game`, wo sie allgemein sind; sonst `game2_core`).**

- Benutzen: was unter dem Blick liegt, ein Hinweis, eine Taste.
- Dialoge aus Dateien: Zeilen, Antworten, Bedingungen auf Zustand und Geld.
- Aufträge und ihre Schritte; Geld und Inventar.
- Speichern und Laden.
- Zwischensequenzen als Zeitleiste: Kamerafahrten, Wege der Figuren, Texte, Balken oben und unten, überspringbar.
- Wege für Figuren: ein Graph über Gehwege und Plätze, wie die Wege der Bots in Spiel 1 (dort noch in
  `game1_core`).
- Verkehr: ein Graph der Fahrspuren mit Kreuzungen und Vorfahrt, Abstand halten.
- Tageszeit: ein fester Sommertag, die Dämmerung für das Fest.

**Bild (Stil 1, S10).** Nicht mehr das Cartoon-Material mit Umrissen aus Spiel 1, sondern PBR mit gemalt wirkenden
Texturen und weichem Licht:

- Texturen, die das Programm erzeugt (Ziegel, Putz, Balken mit Maserung, Pflaster, Dachziegel, Stoff), mit
  Normalen- und Rauheitskarten; Detailtexturen in der Nähe, damit Flächen auch aus einem Meter nicht leer wirken.
- Umgebungsverdeckung (GTAO aus G7k, vorgezogen), weichere Schatten der Sonne, Himmelslicht, ein HDR-Ziel mit
  Farbkorrektur und leichtem Bloom (aus G7k, vorgezogen).
- Viele Lichter für Laternen und Fenster in der Dämmerung: das Cluster-Shading aus G7k, vorgezogen.
- Fernsicht mit Luftperspektive und Höhennebel; das Feuerwerk mit den Partikeln aus G7f.
- Umrisse nur, wo ein Bild sie braucht (etwa für Hinweise beim Benutzen), nicht für die ganze Welt.

**Klang.** Im Programm berechnet wie in Spiel 1: Schritte auf Pflaster und Holz, Motoren, die Klingel der
Straßenbahn, Kirchenglocken, Stimmengewirr auf dem Markt, Vögel.

## Wellen

Jede Welle beginnt mit einem Ja des Nutzers. Je Welle höchstens drei Agenten (Opus 5.5 auf xhigh), so geschnitten,
dass keine zwei dieselben Dateien anfassen. Danach: Durchsicht, Merge auf einem Prüf-Zweig, eine volle Suite, Push nach
einem Ja. `lib/` wächst dabei mit Ergänzungen; eine Änderung, die bestehende Programme bricht, wird vorher gefragt.

| Welle | a | b | c |
| --- | --- | --- | --- |
| 1 Grundlagen | **gebaut** (06.12.2026): `lib/anim`, Figuren aus starren Teilen (eine Demo der Technik, nicht der Stil); `lib/gltf` liest Skins und Animationen | **gebaut**: Fahrzeuge in `lib/physics` | **gebaut**: Gelände in `render3d` (Höhenfeld, Clipmaps, gemischte Materialien) |
| 2 Stilprobe | **gebaut** (08.12.2026, mit Qualitätsrunde): Skinning auf der GPU in `render3d`; `lib/gltf` liest die Gelenke und Gewichte der Ecken | **gebaut**: das Bild von S10: erzeugte Texturen mit Normalen und Rauheit, Detailtexturen, GTAO, weichere Schatten, HDR mit Farbkorrektur und Bloom | **gebaut**: Modellieren im Ziel-Detail (`lib/geom`, `modeltool`): Unterteilungsflächen, Gewichte aus dem Skelett; die Stilprobe (S12): eine Straßenecke am Markt mit zwei, drei Fachwerkhäusern, Pflaster, Laterne, einer Figur, einem Auto; Bilder für das Ja des Nutzers |
| 3 Welt | **gebaut** (08.12.2026): Zellen und Nachladen (`lib/game`, `game_render3d`): Bild, Kollision, Ursprung; komprimierte Texturen (BC7, KTX2) | **gebaut**: Stadt 1 in JFScript im Stil der Stilprobe: Straßen, Parzellen, die Grammatik der Häuser, Straßenmöbel; der Markt als erstes Viertel | **gebaut**: Spielsysteme in `lib/game`: Benutzen, Dialoge, Aufträge, Geld und Inventar, Speichern, Zeitleiste für Zwischensequenzen |
| 4 Spielbar | **gebaut** (09.12.2026, mit der Runde danach): `game2` Teil 1: die Figur in der dritten Person auf dem Markt, die Werkstatt zu betreten, ein Dialog, ein Auftrag, Geld, Speichern, ein Auto fahren; danach die Kamera über der Schulter, Haberland, die Zeit jedes Bildes (der Fahrer am Steuer offen: der Platz im Wagen ist zu eng) | **gebaut**: Vegetation mit Detailstufen und Impostoren, Netze vereinfachen, Verdeckung der Schatten; danach Kronen in Stil 1, Büsche bis zum Boden, kompakte Zellen (Version 2), eine Welt aus mehreren Läufen | **gebaut**: Stadt 2: Kirche, Rathaus, Bahnhof, Schloss, Brücke, Fluss, Innenräume aus Modulen, die Landschaft; danach jede sichtbare Seite ausgearbeitet, Höfe, der Weiler Erlenried, die Markierung `auto_onkel` |
| 5 Leben (läuft seit dem 15.12.2026 in zwei Teilen, [Zuschnitt](#welle-5-leben-der-zuschnitt-stand-15122026)) | **Vorrunde gebaut** (10.12.2026, S18 bis S20): der Fahrer am Steuer, AO in halber Auflösung, der Zeiger beim Umsehen verborgen; **zweite Vorrunde gebaut** (11.12.2026, S28, S31): die Kamera von `markt_rathaus` und der Daumen am Kranz, die ganze Stadt als Welt des Spiels (Teile je Material zusammengefasst, Detailstufen, die CPU-Kopien freigegeben, offene Zellgrenzen); die Detailstufen nachgebessert (13.12.2026, S32: keine Fläche verschwindet, das Überblenden billig); das Backen (15.12.2026, S33: die Stadt in 10 bis 17 statt 87 Minuten, ein geändertes Haus in unter einer Minute, das laufende Spiel tauscht die Zelle aus). **Teil 1 gebaut** (15. und 16.12.2026): die Straßenbahn mit Haltestellen und der Verkehr; Maussicht, Springen, Ladebildschirm. **Grundlagenrunde gebaut** (16.12.2026, S35): die Stadt nah und fern, das ruhige Bild, Bilder im Takt der Anzeige, Pflaster entlang der Straßen. **Teil 2 gebaut** (22.12.2026): Botengänge, Fahrgäste, Fuhren über Land nach Erlenried, die Schicht auf der Straßenbahn, der Stadtplan | **Vorrunde gebaut** (S21, S22): dichtere Linde und Kastanie, die ganze Stadt als eine Welt mit verteiltem Hochladen. **Teil 1 gebaut**: 900 Leute mit Wegen, Tagesablauf und Ausweichen. **Teil 2, das Schloss gebaut** (22.12.2026): Schloss Hohenkalm, Gut Lindenhof und die Figurenuhr als eigene Welten; **mit der Geländewelle** (23.12.2026, S38) stehen Schloss und Gut in der Stadt, die in ihrem Tal liegt. Offen: das Schützenfest mit der Schießbude, der Umlauf der Figurenuhr | **Vorrunde gebaut** (S23 bis S26): Fenster an allen sichtbaren Seiten, Maueranker statt Reklame, Kirche und Bahnhof gegliedert, der Fahrdraht endet am Mast; zweite Vorrunde (S29, S30): Maueranker gemischt je Haus, „Gerbersheim“ am Bahnhof. **Teil 1 gebaut**: der Klang der Stadt, die Werkbank mit den Reparaturen. **Teil 2 gebaut** (22.12.2026): die Geschichte in Kapiteln (1 bis 3 ganz, 4 bis 6 bis an das Schloss), die Ankunft mit dem Zug, zwei weitere Zwischensequenzen im Kern. Offen: das Fest im Bild |
| 6 Abend | viele Lichter (Cluster-Shading aus G7k), Dämmerung, Feuerwerk, Luftperspektive | Messungen auf Iris Xe, HD 610, T500 und M2; Budgets je Zelle | Feinschliff nach dem Spielen von Hand |

Danach, je mit einem eigenen Ja: der Browser (S7), Mehrspieler (S5; dafür braucht `game::net` je
vorhergesagtem Tick eine eigene Welt, damit bewegte Plattformen stimmen).

Geschätzt sind das rund 18 Läufe in sechs Wellen; eine Welle dauert mit Durchsicht und Suite etwa einen Tag. Das
Modellieren im Ziel-Detail (S10) kostet mehr Läufe als die Technik: Stadt 1 und 2 können je einen weiteren Lauf
brauchen. Welle 3 beginnt erst nach dem Ja zur Stilprobe; fällt sie durch, wird Welle 2 nachgebessert.

## Tests und Messungen

- Jede neue Bibliothek bekommt eine Test-App ohne Fenster mit unabhängigen Referenzen: `animtest` (Clips gegen
  ausgerechnete Posen), Fahrzeuge in `physicstest` (gegen kleine Schritte), Gelände und Zellen in `render3dtest`
  (gegen den Strahlenwerfer).
- `game2 --check` wie in Spiel 1: Gruppen ohne Fenster, Prüfsummen gleich auf Windows, Linux und macOS.
- Ziele: 60 Bilder/s in 1080p auf der Iris Xe mit den automatischen Einstellungen, über 144 auf der RTX 2070 SUPER
  (mit dem höheren Detailgrad von S10 wird das in Welle 2 an der Stilprobe neu gemessen und, wenn nötig, mit dem
  Nutzer neu festgelegt);
  Speicher und Ladezeit je Zelle gemessen. Gemessen wird auf den Rechnern aus [GAME.md](GAME.md).
- Echte Fenster sparsam, keine echten Eingaben durch Agenten; das Gefühl von Gehen, Fahren und Kamera prüft der
  Nutzer von Hand.

## Fragen an den Nutzer

Keine davon hält Welle 2 auf.

- **Namen**: des Spiels und der Stadt (heute Arbeitsnamen).
- **Das Relief** der Testlandschaft (Welle 1c): das Tal rund 200 m tief, der Schlossberg rund 92 m hoch. So lassen?
- **Bremsen vorn**: Das Testauto von 1912 bremst wie die meisten Autos dieses Jahres nur hinten. Sollen die Autos des
  Spiels auch vorn bremsen (fährt sich leichter)?
- **Größe der Welt**: rund 3 × 3 km wie vorgeschlagen, oder größer?
- **Länge**: beantwortet (S34): zwei bis drei Stunden.
- **Musik**: beantwortet (S34): keine.

## Welle 1a: Animation und Figuren aus starren Teilen (Stand 06.12.2026)

Stand 2026-12-06, Zweig `claude/g2w1-anim` auf 9f0f7009. Gebaut ist `lib/anim` ([ANIM.md](ANIM.md)): Skelette und Posen,
Clips mit Stufe, linear (Drehungen mit slerp) und kubischer Spline wie glTF, Schleifen und Klemmen, Ereignisse (Schritte),
Überblenden mit Gewichten, Masken und additiven Schichten, ein Mischraum über die Geschwindigkeit, ein Zustandsautomat mit
Überblendungen, Bewegung aus der Wurzel (auch über Schleifen), Zwei-Knochen-IK mit Pol und ein Blick mit Grenzen; alles
bitgleich auf allen Zielen. `lib/gltf` liest Skins, Animationen und Morph-Ziele (diese nicht angewendet), getrennt vom Rest:
Was vorher lud, lädt unverändert ([GLTF.md](GLTF.md)). `lib/game_render3d::Figure` bewegt die Teile einer Figur aus starren
Teilen als Instanzen von `render3d`.

Die Demo-Figur (16 Knochen, 18 Teile; stehen, gehen, laufen, winken, drehen) steht in `apps/animtest`; ihre Bilder liegen in
`Documents\JFLib-wip-archiv\g2w1-anim\`. `animtest --check`: 117 485 Prüfungen in 15 Gruppen gegen unabhängige Referenzen,
bestanden auf Windows, Linux und dem M2; die Prüfsummen (`2f9d553c89116990`, glTF `6bad68ba2a7e6aa1`) gleich auf Windows,
Linux, macOS und im Browser (Node). 100 Figuren mit IK zu posieren kostet je Bild 0,52 ms auf dem M2 und 0,9 ms auf dem
Ryzen 5 3600 unter Last, dazu rund 0,1 ms für die Instanzen in `render3d`.

Offen für spätere Wellen: Clips aus JFScript, eine Komponente für die Welt von `lib/game` (wer die Posen der Figuren hält,
entscheidet Welle 3), Detailstufen der Animation, das Rezept „Füße auf den Boden“ in die Crate (heute in der Demo).

## Welle 1b: Fahrzeuge in `lib/physics` (Stand 06.12.2026)

Gebaut auf Zweig `claude/g2w1-car`, beschrieben in [PHYSICS.md, Fahrzeuge](PHYSICS.md#fahrzeuge). Ein Fahrzeug treibt
einen dynamischen Körper einer `Simulation` an und wirkt in ihrem Löser: Räder als Zylinder-Casts entlang der Federung
(Strahl und Kugel wählbar, Strahlen für fernen Verkehr), Federn und Dämpfer implizit, ein Anschlag, ein Reifenmodell mit
Längs- und Schräglaufschlupf in einer Reibungsellipse, das am Hang nicht kriecht, Ackermann-Lenkung, Motor mit
Momentenkurve, automatische Kupplung, drei Gänge und Rückwärtsgang, offenes Differential, Bremse, Handbremse,
Rollwiderstand und Luft. Je Rad meldet es Kontakt, Einfederung, Last, Drehung, Schlupf und Kräfte (für Klang und
Bremsspuren). Das Testauto von 1912 (1200 kg, 16 kW, 68 km/h, Bremsen nur hinten) steht mit seinen Werten dort.
`Simulation::set_world_motion` lässt Autos Figuren schieben und Wagen und Straßenbahn sie tragen; die Straßenbahn ist ein
kinematischer Körper der `Simulation`, bewegt mit `move_kinematic`. `physicstest` prüft 146 Fälle gegen geschlossene
Formeln und Brute-Force-Referenzen; die fünfte Prüfsumme `41df1324afb92fa0` ist gleich unter Windows, Linux, in den drei
WebAssembly-Builds in Node und auf dem M2, die vier alten unverändert. Ein Auto kostet auf dem M2 rund 30 µs je Schritt,
50 Autos 2,5 ms (mit Strahlen 0,6 ms). Offen für den Nutzer: das Gefühl beim Fahren (von Hand), harte Bordsteine (ein
starres Rad ohne Reifenfederung), ein zu frühes `crushed` des Character-Controllers, wenn ein bremsendes Auto eine Figur
schiebt, und ein Fehler von GJK bei sehr großen Quadern (beides bestehender Code, nicht geändert).

## Welle 1c: Gelände (Stand 06.12.2026)

Gebaut auf dem Zweig `claude/g2w1-terrain` (Basis 9f0f7009), noch nicht gemergt:

- **`lib/geom`, `geom::height`** (neu, [GEOM.md](GEOM.md#höhenfelder-game2-welle-1c)): `Heightfield` (Höhen in `f32` mit
  Abstand und Ursprung, bilineare Höhe und Normale, die Fläche der Dreiecke, das Netz eines Ausschnitts für die
  Kollision je Zelle, bis zu acht Gewichtsschichten, Halbieren mit einem Zelt, Prüfsumme) und `Landscape`, die
  Testlandschaft: Flusstal von Nord nach Süd, Stadtterrasse am Westufer, Schlossberg als Sporn, Felder, Landstraßen,
  Fels an steilen Hängen; aus einem ganzzahligen Hash, ohne transzendente Funktionen, die Prüfsummen auf Windows, Linux,
  macOS und in Node gleich.
- **`render3d`, Gelände** ([RENDER3D.md](RENDER3D.md#gelände-g7j)): Geometry Clipmaps (gewählt statt CDLOD: Speicher
  unabhängig von der Weltgröße, Nachladen in Streifen, rissfrei mit fester Struktur). `Scene::set_terrain`,
  `update_terrain(&dyn TerrainSource)` (die Schnittstelle für die Zellen der Welle 2: Rechtecke einer Stufe),
  `invalidate_terrain`; 1 m nahe der Kamera, sechs Stufen bis 4 km; Morph gegen Springen und Risse, eine Naht aus
  Dreiecken ohne Fläche; vier Schichten nach Gewichten, geschattet wie das Material der ersten (Cartoon oder PBR);
  wirft und empfängt die Schatten der Kaskaden; genau 10 km und 1e7 vom Ursprung; Stücke je Ansicht auf der CPU gegen
  den Kegel geprüft, das Gelände verdeckt Instanzen über die Hi-Z-Pyramide. Voll, Basis und WebGPU.
- **Tests** (`render3dtest --test landscape`, `terrain`, `validate_terrain.uis`): gegen eine eigene Referenz der
  Clipmap auf der CPU (Farben, Tiefe, keine Risse, Springen über einen Flug, die Höhen der GPU, Schatten gegen
  exakte Strahlen, fern vom Ursprung, Streifen); der Bruchtest (die Zeile des Morphs aus) lässt 14 Prüfungen
  scheitern. Die alten Bilder der Galerie in allen sechs Formaten Byte für Byte gleich.
- **Bilder** für den Nutzer in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w1-terrain\`: `valley_from_above.png`,
  `from_castle_hill.png`, `field_eye_height.png`, `evening_shadows.png`, je auch mit Umrissen (`*_outline.png`,
  `crease` 3). Häuser, Schloss, Bäume und Wasser darin sind Platzhalter (Würfel, Dächer, Kugeln, Platten).

- **Messung** (1920 × 1080, Release, die Welt der Bilder mit 61 782 Platzhaltern, Schatten und Block nach `Quality`,
  Umrisse und FXAA; [RENDER3D.md](RENDER3D.md#g7j-gelände)): GPU je Bild mit Gelände gegen dieselben Dinge auf einer
  Platte: RTX 2070 SUPER 1,0–1,1 gegen 0,6–0,75 ms, T500 3,0 gegen 1,9 ms, Iris Xe 4,4 gegen 3,6–3,7 ms, M2 (Abstand
  der Bilder) 2,5 gegen 2,4 ms, HD 610 20,8 gegen 19,8 ms (in 1080p zu 100 %; `Quality` gäbe ihr 75 %). Das Gelände
  allein ohne Schatten und Nachbearbeitung: 0,22 / 2,0 / 0,78 / 6,8 ms (RTX / Iris Xe / M2 / HD 610). Auf der GPU 1 bis
  3,5 MiB. Entschieden: der Block nach der Klasse der GPU, High 62, Medium 46, Low und Software 30 (spart auf den
  schwachen 14 bis 18 %). Die UHD 615 war nicht erreichbar.

Offen: ferne Schatten des Geländes über die Schattenweite hinaus, das Abschalten feiner Stufen bei hoher Kamera, die
Umrisse über fernen Hängen (mit der Vorgabe `crease` 0,5 ziehen streifend gesehene Hänge in der Ferne dunkle Bänder,
mit 3 kaum: siehe `*_outline.png`), Wasser, Löcher (Keller, Tunnel); die Kollision je Zelle (`Heightfield::mesh` in ein
`physics::TriMesh`) und das Speisen aus Zellen (`TerrainSource`, `invalidate_terrain`) kommen mit Welle 2.

## Welle 2a: Skinning auf der GPU (Stand 06.12.2026)

Gebaut auf dem Zweig `claude/g2w2-skin` (Basis 02f8188d), noch nicht gemergt:

- **`render3d`, Skinning** ([RENDER3D.md](RENDER3D.md#skinning-g7i)): gehäutete Meshes mit je Ecke vier Gelenken und
  Gewichten (`Renderer::add_skinned_mesh`; die Gewichte geprüft, normiert, in 16 Bit genau auf 1), je Figur ein posiertes
  Mesh mit eigenen Ecken (`add_posed_mesh`), je Bild die Gelenke einer Instanz (`Scene::set_joints`: Modelllage · inverse
  Bindematrix). **Gewählt: ein Rechen-Pass am Anfang des Bildes schreibt die Ecken der posierten Meshes**; danach ist ein
  posiertes Mesh für Kamera, Verdeckung, Kaskaden und Durchsichtiges ein Mesh wie jedes andere, `draw.wgsl` bleibt
  unverändert (die Stufe 2b baut dort die Schattierung um). Gegen Skinning im Vertex-Shader: Der Pass skinnt jede Ecke
  einmal je Bild (gemessen 0,23 bis 0,31 ms für 1,12 Mio. Ecken auf der RTX 2070 SUPER), ein Vertex-Shader in jedem
  Durchgang, der sie zeichnet (Kamera, bis vier Kaskaden, Phase 2). Die Hülle kommt aus den posierten Gelenken (je Gelenk die
  Kugel seiner Ecken durch seine Matrix) und hält jede Ecke, solange die Figur sich bewegt. Voll, Basis und WebGPU; für Szenen
  ohne posierte Meshes ändert sich nichts (die 280 Bilder der Galerie in sieben Formaten Byte für Byte die von vorher).
- **`lib/gltf`** ([GLTF.md](GLTF.md)): `JOINTS_n` und `WEIGHTS_n` (bis vier Sätze, also 16 Gelenke je Ecke), geprüft und
  normiert, mit eigenem Fehler: Eine Datei, deren Gelenke und Gewichte eine Regel brechen, lädt ihre Skins und Animationen wie
  vor Welle 2a. `render3d::gltf::upload_skins` macht daraus gehäutete Meshes (die vier stärksten Gelenke je Ecke).
- **`lib/game_render3d`** ([ANIM.md](ANIM.md#figuren-mit-haut-game2-welle-2a)): `SkinnedFigure`, eine Pose von `lib/anim`
  bewegt die posierten Meshes einer Figur; die Figuren aus starren Teilen der Welle 1a bleiben.
- **Tests**: `render3dtest --test skin` (`skin.uis`, `validate_skin.uis`; 81 Prüfungen auf Voll und Basis gegen Linear Blend
  Skinning im Test und den Strahlenwerfer: fünf Posen, die Ecken des Passes zurückgelesen auf 3 · 10⁻⁷, Schatten gegen exakte
  Strahlen, die Hülle über 120 Bilder, eine zu kleine Kugel schneidet die Hand ab, 300 Figuren, 1e7, Verdeckung, Bilder in
  Flug, Verweigerungen, glTF mit 12 gebrochenen Dateien, abgeschnittenen und verfälschten); unter der Validierungsschicht 0
  Fehler; im Browser das Bild `skin` in allen drei Bündeln Pixel für Pixel das von Vulkan. `animtest --test skin` (16 068
  Prüfungen: die Palette gegen 4 × 4-Produkte, die glatte Figur im Gehen gegen Skinning auf der CPU, auf 6,5 · 10⁻⁶ m). Die
  Bruchtests: das vierte Gewicht im Shader weg 30 Prüfungen falsch, die Streckung der Gelenkkugeln weg 2 (die Hülle), das
  Normieren in `lib/gltf` weg 1 (mit vier Teilprüfungen). Die Prüfsummen von `animtest` unverändert.
- **Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2-skin\`: `haut_gehen.png`, `haut_laufen.png` (je 8 Bilder eines
  Zyklus von der Seite und von vorn), `haut_nah.png` (gehen, winken). Die Figur ist ein technisches Muster aus Röhren und
  Ellipsoiden mit 20 Gelenken; die echte Figur modelliert Welle 2c.

**Messung** (`animtest --bench-skin`, Release, 1920 × 1080, Sonne mit Schatten nach der Stufe, 60 Bilder nach 10, Median
aus drei Läufen; 100 Figuren zu 21 536 Dreiecken und 60 Gelenken, 300 zu 4 040 und 20, gehend; dagegen dieselben Meshes
ohne Skinning):

| GPU (Stufe) | 100 Figuren: Pass | Bild mit / ohne Skinning | 300 Figuren: Pass | Bild mit / ohne Skinning |
| --- | --- | --- | --- | --- |
| RTX 2070 SUPER (Voll) | 0,31 ms | 3,19 / 2,86 ms | 0,27 ms | 1,93 / 1,61 ms |
| RTX 2070 SUPER (Basis) | 0,26 ms | 1,87 / 1,30 ms | 0,21 ms | 1,12 / 1,04 ms |
| Iris Xe (Voll; ThinkPad, Kubuntu) | 1,58 ms | 13,4 / 11,4 ms | 0,91 ms | 10,2 / 9,6 ms |
| Iris Xe (Basis) | 1,50 ms | 9,8 / 7,3 ms | 0,92 ms | 10,2 / 6,7 ms |
| T500 (Voll; ThinkPad) | 1,73 ms | 5,6 / 3,4 ms | 0,89 ms | 3,5 / 2,5 ms |
| HD 610 (Voll; Fedora) | 9,1 ms | 45,8 / 31,9 ms | 4,7 ms | 34,9 / 28,1 ms |
| HD 610 (Basis) | 9,1 ms | 38,1 / 25,0 ms | 4,6 ms | 30,7 / 22,7 ms |
| M2 (Metal: keine Zeitstempel, die Zeit von der Übergabe bis fertig) | | 7,3 / 6,4 ms | | 5,8 / 4,6 ms |

CPU je Bild (100 / 300 Figuren): die Gelenke (`SkinnedFigure::update`) und `prepare` (die Hüllen, Aufträge und Paletten)
zusammen 1,3 / 1,8 ms auf dem Ryzen 5 3600 (unter 94 bis 100 % Last anderer Sitzungen), 2,3 / 3,3 ms auf dem i7-1165G7, 4,2 /
5,5 ms auf dem Pentium G4560T, 0,35 / 0,5 ms auf dem M2; ohne Skinning 0,02 ms. Das Aufzeichnen wächst auf Voll kaum (eine
Liste je Figur und Teil, ein Multi-Draw), auf Basis um einen Zeichenbefehl je Liste und Durchgang: 0,40 statt 0,19 ms (400
Listen) und 0,94 statt 0,18 ms (1200) auf dem Ryzen, 2,5 statt 0,3 und 4,4 statt 0,15 ms auf dem i7 mit der Iris Xe, 3,1 statt
0,7 und 7,7 statt 0,7 ms auf dem Pentium; auf dem M2 0,44 und 1,03 statt 0,13 ms. Der Pass kostet je Ecke 0,2 bis 0,3 ns (RTX),
1,4 ns (Iris Xe), 8 ns (HD 610); dazu lesen Schatten und Hauptdurchgang die Ecken jeder Figur für sich (Iris Xe +0,3 ms, HD
610 +4,8 ms). Skinning im Vertex-Shader wiederholte die Arbeit des Passes in jedem Durchgang (Kamera und zwei bis vier
Kaskaden): auf den schwachen GPUs teurer als die Bandbreite der eigenen Ecken. Für Mengen auf Basis (viele Figuren, viele
Teile) wäre eine Liste je gehäutetem Mesh mit einem Versatz der Ecken je Instanz der Ausweg (eine Zeile im Vertex-Shader,
nicht gebaut).

Offen: Detailstufen posierter Meshes, eine gemeinsame Palette für alle Teile einer Figur (heute eine Kopie je Teil; spart
die Hälfte der CPU-Zeit von `prepare`), Skinning nur sichtbarer Figuren, Dual-Quaternion-Skinning (wenn Unterarme beim
Drehen einknicken), die Gewichte aus dem Skelett im Werkzeug (Welle 2c), eine Komponente für die Welt von `lib/game`
(Welle 3). Figuren, deren Gelenke sich jedes Bild ändern, gelten der Verdeckung wie bewegte Instanzen in Phase 1 als
gesehen (sie werden dort immer gezeichnet).

## Welle 2b: das Bild von S10 (Stand 07.12.2026)

Gebaut auf dem Zweig `claude/g2w2-look` (Basis 02f8188d), noch nicht gemergt; beschrieben in
[RENDER3D.md, Das Bild von Stil 1](RENDER3D.md#das-bild-von-stil-1-game2-welle-2b):

- **`render3d`**: was Stil 1 vom Cartoon-Bild aus Spiel 1 trennt, jedes Teil eine Wahl der Szene (eine Szene ohne sie
  bleibt Byte für Byte das alte Bild, die Galerie in acht Formaten 320 von 320 Bildern gleich): Umgebungsverdeckung
  (GTAO, nur auf Umgebungs- und Himmelslicht, voll oder halb aufgelöst), weiche Schatten der Sonne (PCSS: der
  Halbschatten wächst mit dem Abstand zum Verdecker; die Kaskaden über ein Band überblendet), ein Himmelslicht (Himmel,
  Boden und ein Glühen zur Sonnenseite), Detailtexturen je Material, die mit dem Abstand verblassen, Dreiplanar-Projektion
  und Normalenkarten der Geländeschichten, ein HDR-Bild mit automatischer Belichtung (Histogramm), energieerhaltendem
  Bloom und einer 3D-Tabelle für die Farbkorrektur (`Grade` macht sie aus Lift, Gamma, Gain, Kontrast, Sättigung, Wärme).
  `Quality` sagt je Klasse der GPU, was davon sie sich leistet (High: Verdeckung voll; Medium: halb; Low: keine).
  Voll, Basis und WebGPU, kein Teil braucht einen Ersatz.
- **Tests** (`render3dtest --test ao`, `soft`, `cascades`, `bloom`, `grading`, `exposure`, `detail`, `sky`, `look`;
  `ao.uis`, `look.uis`, `validate_look.uis`), gegen unabhängige Referenzen der CPU: GTAO gegen Strahlen (Mittel der
  Zellen 0,009 bis 0,018 daneben), der Halbschatten gegen eine Sonnenscheibe aus 256 Strahlen (Breite 0,065 gegen
  0,069 m und 0,203 gegen 0,206 m), keine Naht zwischen Kaskaden, Bloom erhält die Summe des Lichts (0,4 %), die Tabelle
  der Identität ändert kein Byte, die Belichtung nähert sich wie die CPU (4 · 10⁻⁷), das Himmelslicht auf 0,25 %. Unter
  der Validierung 0 Fehler. Die Bruchtests (je eine wesentliche Zeile eines Shaders aus) lassen
  scheitern: weiche Schatten 10, Kaskaden 4, Bloom 2, Tabelle 10, Belichtung 2, Detail 2, Himmelslicht 2, Verdeckung 24
  Prüfungen. Auf der RTX 2070 SUPER, dem M2 und unter Linux (WSL, llvmpipe) grün; im Browser (Chrome, alle drei
  Bündel) das Bild mit allen Teilen gegen Vulkan 1 von 57 600 Pixeln um 1 anders.
- **Messung** (1920 × 1080, die Teststraße, [RENDER3D.md](RENDER3D.md#game2-welle-2b-das-bild-von-stil-1)): alles mit
  halber Verdeckung RTX 2,0 ms gegen 0,8 ms ohne, M2 10,3 gegen 2,5 ms (rund 97 Bilder/s); die volle Verdeckung kostet
  auf dem M2 14,5 ms (RTX 1,3 ms), darum Medium halb. Iris Xe, T500 und HD 610 waren nicht erreichbar: ob die Iris Xe
  mit `Quality` über 60 Bilder/s bleibt, ist offen.
- **Browser**: Chrome übersetzte eine Pipeline von `look.wgsl` erst in 10,5 s (das Gelände 17 s), die Galerie stand zwei
  Minuten; jetzt rund 2 s (die Texturen durch einen Aufruf von `sample_texture` in einer Schleife statt sieben Aufrufe), und der Renderer macht nur die
  Pipelines, die eine Szene braucht.

**Bilder** für den Nutzer in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2-look\` (1920 × 1080): eine Teststraße
(drei Häuser mit Fachwerk, zurückgesetzten Fenstern, Läden und Ziegeldächern, ein Säulengang, ein Pflaster aus erfundenen
Steinen, eine Figur aus Kugeln und Kapseln, eine Laterne, Hügel des Geländes dahinter) am Morgen (`morning_*`) und im
tiefen Abendlicht (`evening_*`), aus zwei Blickwinkeln (`_0_`, `_1_`), je ohne die neuen Teile (`0_old`), mit jedem allein
(`1_ao`, `2_soft`, `3_sky`, `4_detail`, `5_hdr`) und mit allen (`6_all`); in `try1` bis `try3` die Stufen davor. Häuser
und Figur sind Platzhalter; die Modelle im Ziel-Detail kommen aus Welle 2c.

Offen: eine Mip-Kette der Tiefe für die Verdeckung (der M2), Messungen auf Iris Xe, T500 und HD 610, Lichter der
Laternen im Cluster-Shading (Welle 6), TAA statt FXAA (die Drehungen je Pixel der Verdeckung und der Schatten würden
sich dann über Bilder mitteln), ferne Schatten, Reflexionen. (Das Skinning der Welle 2a braucht keine Varianten der
Pipelines: Sein Pass schreibt die Ecken vor dem Zeichnen, ein posiertes Mesh geht danach durch die Wege 1 bis 3 wie
jedes andere.)

## Welle 2c: Modellieren im Ziel-Detail und die Stilprobe

Stand 2026-12-07, Zweig `claude/g2w2-model` (Basis 02f8188d), noch nicht gemergt.

- **`lib/geom`** (nur Ergänzungen, [GEOM.md](GEOM.md#unterteilungsflächen-game2-welle-2c)): Unterteilungsflächen
  (`subdiv::Cage`: Catmull-Clark mit scharfen und halbscharfen Kanten nach DeRose, Ränder, UV linear je Fläche, Namen
  der Flächen, Grenzfläche; Bausteine Quader, Platte, Loft mit Deckeln, Drehkörper; Ausziehen eines Bereichs entlang von
  Schritten, Schale, Versatz, weiche Pinsel, Verschweißen), Gewichte aus einem Skelett von Knochenstrecken
  (`skin::weights`: die Wärme der Knochen mit Sichtbarkeit, höchstens vier, Summe 1; Regeln je Bereich, Übertragen auf
  ein anderes Mesh, Blend-Skinning), Kopien entlang eines Pfads, Zittern, Biegen.
- **`modeltool`**: Käfige, Skelette, `model.skin` (nach dem Lauf auf den fertigen Teilen, Kleidung als eine Fläche),
  `model.pose` (Euler oder Richtungen, über lib/anim), Kameras und Sonne der Schaubilder (`--beauty`, `--cameras`), ein
  Textur-Erzeuger mit 24 Arten (gemalt wirkende Albedo, Normalen, Verdeckung/Rauheit/Metall, nahtlos, deterministisch,
  in `tex/` geschrieben), glTF mit Texturen, Haut und Pose für das Skinning auf der GPU nach dem Merge.
- **Die Stilprobe** in [`apps/game2/content/stilprobe`](../apps/game2/content/stilprobe/README.md): drei Fachwerkhäuser
  (Eckhaus mit Erker auf einer Steinkonsole, schmales Giebelhaus, der Laden des Uhrmachers mit Schaufenstern und
  Taschenuhr am Ausleger) und ein viertes in anderen Farben, Straße mit Bordstein, Rinne und Pflaster, eine Gaslaterne,
  ein Mann um 1912 (56 Knochen, Gesicht, Hände mit Fingern, Hemd, Weste, Hose, Mütze, Stiefel; er grüßt), ein offener
  Tourenwagen einer erfundenen Marke. Budgets und Maße je Modell im README dort; die Szene hat 186 792 Dreiecke.
- **Bilder** für das Ja des Nutzers in `Documents\JFLib-wip-archiv\g2w2-model\` (Blätter je Modell, die Szene aus drei
  Kameras, die Tafel der Materialien), gezeichnet mit dem heutigen render3d (PBR, Schatten der Sonne, Himmelslicht,
  die Figur auf der CPU verformt). Das endgültige Bild (Umgebungsverdeckung, weiche Schatten, Bloom, Skinning auf der
  GPU) folgt nach dem Merge der drei Zweige; wie die Szene dafür geladen wird, steht im README der Stilprobe.
- **Tests** (`modeltool --test subdiv,skin,textures,stilprobe`, `tests/stilprobe.uis`): 6078 + 80 + 291 + 119
  Prüfungen gegen unabhängige Referenzen (B-Spline-Flächen und -Kurven, die Ecke eines Würfels von Hand, Platten,
  Zählungen; Röhren, ein symmetrischer Körper, Sichtbarkeit, Regeln; Periodizität und Ränder der Texturen; die Modelle
  und das glTF der Figur gegen die Verformung auf der CPU). Bruchtests: eine Gewichtung der glatten Eckregel falsch
  lässt 850 Prüfungen scheitern, die Sichtbarkeit aus die der Sichtbarkeit, eine falsche Periode des Rauschens 54. Die
  erste Prüfsumme von modeltool ist unverändert (`ff9e060c8233c600`), die neue zweite Zeile steht unten.
- **Prüfsummen.** `modeltool --checksum` druckt `modeltool checksum=ff9e060c8233c600 results=234941` (wie vor der
  Welle) und `modeltool stilprobe checksum=71bfd63b5228dbd5 results=6526512`, beide gleich unter Windows (x86-64), Linux
  (WSL Ubuntu 24.04), macOS auf dem M2 und in Node (die drei WebAssembly-Builds). Unter Windows wich die zweite Zeile
  zuerst ab: die Skripte waren mit CRLF ausgecheckt, und das Laden der Module kostet nach ihrer Länge Treibstoff; seitdem
  stehen sie in `.gitattributes` ohne Umwandlung wie die Beispiele. `modeltool --checksum-parts` zeigt, welcher Schritt
  abweicht. Die neuen Gruppen bestehen überall (im Browser-Build `stilprobe` 116 statt 119 Prüfungen: das glTF gibt es
  dort nicht).

## Stilprobe (Stand 07.12.2026)

Zusammengesetzt auf dem Zweig `claude/g2w2` (origin/main b7d746b4 mit den Zweigen der Wellen 2a, 2b und 2c), noch nicht
gepusht. Die Straßenecke der Welle 2c, gezeichnet so, wie Spiel 2 sie zeigen wird.

**Zeichnen.** `modeltool --stilprobe ORDNER` ([`sample_look.rs`](../apps/modeltool/src/sample_look.rs), [modeltool,
README](../apps/modeltool/README.md)) baut die eingebaute Szene aus `strassenecke.jfs`, schreibt sie als .glb (Texturen
1024, die Haut der Figur, ihre Pose als Drehungen der Gelenkknoten) und lädt sie, wie ein Spiel sie laden wird:
`render3d::gltf::upload` für Meshes, Materialien und Texturen, `upload_skins` für die Figur; je Teil der Figur ein
posiertes Mesh, das die GPU in jedem Bild häutet, die Gelenke rechnet `lib/anim` aus den Knoten der Datei
(`Rig::from_skin`, `Skeleton::model`), keine Verformung auf der CPU. Gezeichnet in 1920 × 1080 mit FXAA und allem, was
`Quality` der GPU gibt (auf der RTX 2070 SUPER `High`): Umgebungsverdeckung voll (3 Ebenen zu 4 Schritten, Radius
1,2 m, Stärke 1,3), weiche Schatten (16 Abgriffe, Suche 12, Sonnenscheibe 0,02) auf vier Kaskaden zu 2048 über 70 m,
überblendet, Himmelslicht, HDR mit automatischer Belichtung (Schlüssel 0,30 am Morgen, 0,26 am Abend), Bloom (sechs
Stufen, 0,12) und eine sanfte Farbkorrektur (Sättigung 1,1, Kontrast 1,1, Wärme 0,06 und 0,12). Fünf Ansichten:
`markt` (die Ecke vom Markt), `ecke` (die Ecke mit dem Erker von der Straße), `erker` (zum Erker hinauf), `figur` (der
Mann nah), `auto` (der Wagen am Bordstein); jede am Morgen (Sonne von vorn links, 33° hoch) und im tiefen Abendlicht (aus
der Gasse, 12°, orange), und jede noch einmal ohne all das als `*_alt.png` (der alte Weg: Sonne mit gleichmäßigem
Umgebungslicht, der 3 × 3-Filter der Schatten). Licht, Belichtung, Farbkorrektur und Verdeckung lassen sich ohne neuen
Build probieren (`--sun`, `--key`, `--warmth`, `--sat`, `--contrast`, `--ao`, `--ao-strength`, `--bloom`, eine eigene
Kamera mit `--eye`, `--target`, `--fov`). Detailtexturen kommen nicht vor: Kein Material der Stilprobe hat welche.

```sh
python build_rs.py app modeltool
build/win/modeltool.exe --stilprobe build/stilprobe            # 10 Bilder und ihre 10 alten, rund 70 s
build/win/modeltool.exe --stilprobe build/stilprobe --bench    # die Zeit der GPU je Bild und Ansicht
```

**Prüfungen unterwegs** (Exit-Code 3, wenn eine scheitert): die Haut der Datei mit den Gelenken aus `lib/anim` gegen
modeltools Verformung auf der CPU (Skript, Gewichte, Pose): höchstens 3,6 · 10⁻⁷ m daneben. Die Figur, auf der GPU
gehäutet, gegen dieselbe Figur, hier in `f64` gehäutet und als feste Meshes gezeichnet (die Normalen wie im Pass von
render3d über die Kofaktoren), die nahe Ansicht auf jedem der vier Wege von render3d (0: alt; 1: Himmelslicht und weiche
Schatten; 2: dazu HDR; 3: dazu Verdeckung): 0 bis 2 von 2 073 600 Pixeln um mehr als 8 anders. Klein (die nahe Ansicht
in 480 × 270) laufen sie in der Suite (`apps/modeltool/tests/stilprobe_bild.uis`; unter Windows 4 s, unter Linux mit
llvmpipe 10 s, dort die Wege 0 bis 2: die Klasse `Software` hat keine Verdeckung). Posierte Meshes gehen
also ohne eigene Variante durch die Pipelines von `look.wgsl` (Welle 2b) wie jedes Mesh. Bruchtest: das vierte Gelenk
der Referenz weg, alle fünf Prüfungen scheitern (0,95 m, 290 000 bis 312 000 Pixel). Nebenbei gefunden: modeltools
Verformung mischt die gedrehten Normalen, render3d dreht mit den Kofaktoren der gemischten Matrix; an einer Ecke eines
stark gebeugten Gelenks liegen sie bis 67° auseinander. Die Bilder von `--beauty` schattieren Beugen darum ein wenig
anders als das Spiel; ein Fehler ist keines von beiden.

**Die Figur** (zwei bekannte Fehler, behoben in `figur_bau.jfs`): Am Hals schaute der Bund des Hemds in Flecken durch die
Haut (er war rund, der Hals ist breiter als tief: an den Seiten lag der Bund im Hals); jetzt ein Oval, das den Hals frei
lässt, das Hemd reicht über die Schultern bis an den Bund, der Knopf sitzt auf ihm. Unter dem hochgekrempelten Ärmel war
Hemd und über ihm Haut zu sehen (eine waagerechte Kiste schnitt den schrägen Unterarm entlang der Flächen des Käfigs);
jetzt endet der Ärmel am Ring des Käfigs auf halbem Unterarm (die Flächen nach ihrer Lage auf der Achse Ellbogen –
Handgelenk), der Wulst sitzt auf diesem Ring. Die zweite Prüfsumme von modeltool ist damit
`modeltool stilprobe checksum=18c526f7e41bf11f results=6527260` (vorher `71bfd63b5228dbd5`), gleich unter Windows und
Linux (WSL); die erste und die Gruppe `stilprobe` (119 Prüfungen) unverändert und grün.

**Messung** (`--bench`: 240 Bilder nach 60, Morgen, 1920 × 1080, FXAA, zwei Bilder in Arbeit; die Zeit der GPU aus den
Zeitstempeln, Median, zwei Runden; RTX 2070 SUPER, sonst ruhig (8 % ohne den Lauf), die CPU 25 bis 66 % von anderen
Sitzungen; Entwicklungs-Build, was die GPU nicht ändert). Die Szene hat 186 792 Dreiecke, davon 55 096 in 33 posierten
Meshes der Figur.

| Ansicht | alles an (Weg 3) | 95. Perzentil | der alte Weg |
| --- | ---: | ---: | ---: |
| `markt` | 3,07 ms | 3,7–3,8 ms | 1,18 ms |
| `ecke` | 4,3–4,5 ms | 5,1 ms | 1,70 ms |
| `erker` | 3,4–3,6 ms | 4,1 ms | 1,36 ms |
| `figur` | 4,6–4,9 ms | 5,4 ms | 1,92 ms |
| `auto` | 4,2–4,5 ms | 5,0–5,2 ms | 1,65 ms |

Mit allem an also 3,1 bis 4,9 ms je Bild (rund 200 bis 320 Bilder/s, das Ziel über 144 hält), 1,9 bis 2,9 ms mehr als
der alte Weg; am teuersten sind die nahen Ansichten, in denen Verdeckung und weiche Schatten über viel Fläche laufen.
Andere GPUs nicht gemessen (die Iris Xe, die T500 und die HD 610 waren schon für 2b nicht erreichbar).

**Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2-stilprobe\`: die zehn Bilder und ihre zehn alten,
`uebersicht.png` (alle zehn klein), die Figur vor der Korrektur (`figur_morgen_vor_der_korrektur.png`) und Hals und
Ärmel aus sechs Blickwinkeln vorher und nachher (`figur_hals_aermel_vorher.png`, `_nachher.png`). Die besten fünf:
`ecke_abend.png`, `auto_abend.png`, `erker_abend.png`, `markt_morgen.png`, `figur_abend.png`.

**Was noch nicht stimmt** (Modelle unverändert gelassen, nur die Szene eingestellt):

- **Die Figur**: das Gesicht bleibt schlicht (unter dem Bart kein Mund zu sehen, flache Wangen, kleine Augen im
  Schatten des Schirms), die Hand am Schirm wirkt groß mit langen Fingern, der Hals lang, die Schultern schmal; neben den
  Häusern ist sie das schwächste Modell.
- **Das Pflaster** wiederholt sich sichtbar: Die Kachel von 1,8 m liegt in `markt` als Raster über der unteren
  Bildhälfte. Helfen würde eine zweite, große Variation (eine Detailtextur mit Maßstab unter 1 oder Steine, die der
  Erzeuger über mehrere Kacheln verschieden macht).
- **Keine Detailtexturen**: Aus der Nähe (`figur`, `auto`) zeigen die Flächen die Kachel in 1024 Texeln, und die
  gemalten Pinselstriche des Sandsteins lesen sich dort wie Holzmaserung. Detailtexturen für Putz, Stein und Holz
  müsste der Erzeuger von modeltool erst machen.
- **Der Rand der Welt**: Hinter dem Pflaster liegt eine einfarbige Platte bis zum Horizont, der Himmel ist eine Farbe;
  ohne Luftperspektive und Nebel (Welle 6) steht die Kante hart (`markt`, `ecke`).
- **Die Fenster** sind schwarz (keine Räume dahinter, nur die Sonne spiegelt) und wirken wie Löcher.
- **Die Verdeckung** sieht man im Schatten (die Gasse am Morgen, unter Konsole und Vorkragungen), in der Sonne kaum: Sie
  wirkt nur auf Himmels- und Umgebungslicht.

## Welle 2, Qualitätsrunde: die Prüfung der Passung

Stand 2026-12-08, Zweig `claude/g2w2q-check` (Basis c5c37a8d8), noch nicht gemergt. Eine Prüfung in `modeltool`, die das
Muster der Mängel findet, das der Nutzer an der Stilprobe sah („etwas überlappt, ist verschoben oder ein Teil fehlt“),
bevor jemand Bilder ansieht; für die Stilprobe jetzt und die Stadt später ([modeltool, README](../apps/modeltool/README.md#the-fit-check-game-2-quality-round)).

- **Was sie prüft.** Ein Stück ist eine zusammenhängende Hülle eines Teils (posiert wie die Bilder der Stilprobe). Sie
  meldet: *durchdringt* (eine Fläche liegt mehr als 3 mm tief in einem anderen geschlossenen Stück, gemessen als der
  größte Abstand eines Punkts der Fläche zur Oberfläche des anderen, auf rund 1 mm genau), *schwebt* (eine Gruppe von
  Stücken berührt nichts, das zum Boden reicht; mit dem Abstand zum nächsten Stück), *verdeckt* (ganz in einem anderen;
  Glas verdeckt nichts) und *deckungsgleich*, *Ende frei* (ein gerader Stab endet kurz vor etwas, ohne es zu berühren:
  die Sprosse vor der Scheibe), *Öffnung leer* (ein Loch von mindestens 20 cm durch eine ebene Wand ohne Glas, Rahmen oder
  Tür). Was gewollt ist, sagt das Skript: `model.allow(a, b, depth)`, `model.exempt(teile, arten)`, `model.expect_fit()`
  (die Prüfung als Regel des Modells); Namen mit `*`, `@material`.
- **Aufruf.** `modeltool DATEI.jfs --pruefen [--regeln REGELN.jfs]` und `modeltool --stilprobe ORDNER --pruefen`: die
  Befunde in der Konsole, in `report.json` (`fit`), als Liste `pruefung.txt` (in Gruppen: dieselbe Art zwischen Teilen
  derselben Namen, ein Fehler einer Konstruktion an jedem Fenster) und als Prüfbogen `pruefbogen_N.png`: je Gruppe zwei
  Nahbilder aus einer Kamera, das Modell grau mit den beiden Stücken orange und blau, und die beiden allein, das blaue
  durchscheinend; ein roter Ring an der Stelle. Deterministisch (keine Hash-Tabellen, feste Reihenfolge), Exit-Code 3
  bei einem Befund.
- **Die unverbesserte Stilprobe** (186 792 Dreiecke, 2700 Stücke, 33 964 Paare nah beieinander, 10 958 in Berührung).
  Ohne jede Regel 8572 Befunde in 414 Gruppen (fast alle gewollt: Balken im Putz, Ziegelreihen aufeinander, der First in den Reihen);
  so ist sie nicht zu gebrauchen, und das ist der Grund für die Regeln. Mit den Regeln aus
  `apps/modeltool/tests/stilprobe_regeln.jfs` (rund 60 Zeilen, geschrieben, bevor ich die Befunde sah, aus dem Bau der
  Skripte) 1684 Befunde in 149 Gruppen: 1299 durchdringt, 28 schwebt, 199 verdeckt, 158 Ende frei, keine leere
  Öffnung. Gefunden werden die genannten Mängel: die Fensterrahmen (Pfosten einen halben Rahmen zu tief: in Bank,
  Brüstungsriegel, Putz und Sockel, die Sprossen enden vor der Scheibe), die Läden in Steingewänden, Balken, Dachreihen,
  dem Helm des Erkers und ineinander, die Türfüllungen (ineinander, im Sockel), die Autositze (Lehne 65 mm in der
  Karosserie, Sitz 35 mm im Kotflügel, Sitz schwebt 51 mm, Pfeifen schweben und stecken 33 mm in der Wand), die Hand in
  Mütze und Schirm (33 und 15 mm, in der Pose), das Reserverad (32 mm in der Lehne; der Reifen jedes Rads sitzt 55 mm
  außermittig auf der Felge, darum steckt er 53 mm in der Fahrbahn), die Streifen der Wagentür (schweben 3 mm vor der
  Wand, enden kurz vor ihr), die Dachfenster (Rahmen und Glas der Gaube liegen ganz in der Gaube, die Giebelfenster ganz
  im Giebel), dazu Ungenanntes: Zifferblatt und Zeiger aller Uhren liegen im Gehäuse (die Drehung `rotate_x(90)` zeigt
  nach +z), Laterne (der Schaft steht nicht auf dem Fuß; der Leiterbügel endet 7 mm vor der Konsole des Erkers, die
  Ranken schweben 9 mm), Scheinwerfer, Seitenlaternen und Hupentrichter des Wagens schweben 50 bis 127 mm, Knöpfe und
  Uhrkette der posierten Figur 12 bis 16 mm vor der Weste, der Bart 12 mm unter der Nase, Schild und Uhr des Ladens in
  den Balkenköpfen. Nicht als Mangel gefunden: das zusammengelegte Verdeck (die Spriegel halten es an der Karosserie; dass
  sie 89 mm durch das Tuch gehen, erlauben die Regeln), Läden durch Ortgangbretter (keine Berührung gemessen).
- **Falsche Befunde** (von Hand an den Bildern beurteilt): 79 der 1684 (4,7 %), 13 der 149 Gruppen: Rinnenhaken und
  Ortgangbretter, die kurz vor Rinne oder Dachreihe enden (Ende frei, 63), Enden des Fahrgestells (6), gewollt
  eingesetzt oder eingehängt: Schild und Schildschmuck, Uhrkette, Lenksäule durch die Spritzwand, Ausleger im Balken,
  Halter des Reserverads (10); fraglich weitere 4 Gruppen (7 Befunde, 5 mm Lehne im Rahmen, die Auslage im Erdgeschoss).
  Jede Gruppe ist eine Zeile `model.exempt` oder `model.allow` mehr.
- **Zeit** (Ryzen 5 3600, andere Sitzungen daneben): 3,5 bis 3,8 s im Release-Build mit den Regeln (Entwicklungs-Build
  7,3 s, unter Linux in WSL 8,5 s), 19,5 s ohne Regel (jede der 8136 Durchdringungen wird fein vermessen); davon fast alles die
  Tiefen. Die Abstände aller 33 964 Paare kosten 0,13 s, die schwebenden Gruppen, Enden und Öffnungen zusammen 0,1 s.
  Gleiche Befunde unter Windows und Linux (Fingerabdruck `04244a5c6424dfc2`).
- **Tests** (`modeltool --test fit`, `tests/fit.uis`, 227 Prüfungen): gebaute Fälle mit Antworten von Hand (ein Stab 3 mm
  über einer Platte schwebt mit 3 mm, ein Stab 20 mm in einer Platte steckt 20 mm tief, ein richtig gebauter Rahmen
  gibt nichts, der Pfosten nach Art der Stilprobe steckt 0,49 m im Boden, ein Würfel im Würfel liegt 0,4 m tief
  verdeckt, zwei Kisten am selben Ort, eine leere Öffnung, eine Sprosse 3 cm vor dem Pfosten), dieselben gedreht um eine
  schräge Achse und gespiegelt, ein Arm, den die Pose in einen Block schwenkt (35 mm; in Ruhe schwebt er); die Tiefe
  gegen eine Brute-Force-Referenz (jedes Dreieck, die Parität von refs.rs) an 40 zufälligen Paaren gedrehter Kisten
  (höchstens 1,0 mm daneben), der Abstand der Bäume gegen alle Dreieckspaare, die Regeln und ihre Meldungen, derselbe
  Lauf zweimal. Bruchtest: die Entscheidung innen/außen über die Normale umgedreht, 49 von 215 Prüfungen scheitern (die
  Tiefen 84 mm daneben). Die Prüfsummen von modeltool unverändert (`ff9e060c8233c600`, `18c526f7e41bf11f`), unter Windows und Linux; die Tests
  bestehen dort beide (`build_rs.py test modeltool`, 8 von 8).
- **Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2q-check\stilprobe_unverbessert\`: der Prüfbogen der
  unverbesserten Stilprobe (13 Seiten), `pruefung.txt`, `report.json` (mit den Regeln) und `report_ohne_regeln.json`.

Offen: Die Regeln gehören in die Module, die die Teile machen (`haus_teile.jfs` sagt, dass Balken im Putz stecken), dann
prüft jedes Modell ohne `--regeln`; danach `model.expect_fit()` in jedes Modell der Stadt. Nicht prüfbar ohne mehr
Wissen: ob ein Stück, das etwas berührt, am richtigen Ort ist (ein Laden auf der falschen Seite), ob ein Teil fehlt, das
keine Öffnung hinterlässt, ob etwas hinter (nicht in) einem anderen verschwindet, die Grenzen einer Baugruppe.

## Welle 2, Qualitätsrunde: Auto und Figur (Stand 08.12.2026)

Zweig `claude/g2w2q-figauto` (Basis `claude/g2w2` c5c37a8d), noch nicht gemergt. Das Urteil des Nutzers zur Stilprobe:
das Aussehen passt, aber Teile überlappen, sind verschoben oder fehlen. Am Wagen und an der Figur waren es fast alle
Teile; die Ursachen wiederholten sich:

- **Drehen um den Ursprung.** `rotate_x` nach `move` dreht das Teil um den Ursprung der Szene, nicht um sich: die
  Lehne hinten lag 34 cm zu tief und 20 cm zu weit hinten (durch die Rückwand), die vordere 22 cm hinter ihrem Polster,
  die Pfeifen daneben. Zwei Drehungen, die sich aufhoben, ließen jede Nabe senkrecht stehen; das Oberlid kippte mit
  `rotate_x(-30)` nach hinten in den Kopf, nur sein Ende stach aus der Haut.
- **Bausteine, die nicht mittig liegen.** `geom.torus` und `geom.sphere` liegen auf y = 0: die Reifen saßen 5,5 cm tief
  und 5,5 cm seitlich neben der Felge (5,5 cm in der Straße; die Höhe 1,78 des Wagens enthielt das), der Ärmelwulst
  1,6 cm entlang des Arms verschoben, Westen- und Kragenknopf 5 bis 7 mm zu hoch.
- **Der Käfig ist nicht die Fläche.** Eine Unterteilungsfläche liegt in ihrem Käfig, an dünnen Teilen um Zentimeter:
  der Schnurrbart hing 3 cm vor dem Mund, die Brauen 1,9 cm vor der Stirn, die untere Nase 1 cm vor dem Gesicht,
  Knöpfe und Uhrkette 1,3 bis 2,6 cm vor der Weste, die Fingerspitzen 30 % vor dem Ende ihres Käfigs.
- **Pinsel ohne Wirkung, Abfragen ohne Treffer.** Die `soft_move`/`soft_scale` der Wanne lagen bei x = 0 und
  erreichten ihre Seiten nie; die Box, die den Daumen suchte, lag neben der Hand: Die Figur hatte keine Daumen.
- **Maße nicht voneinander abgeleitet.** Die Wanne war 1,32 m breit auf 1,38 m Spur: die hinteren Radkästen kamen durch
  den Boden ins Innere, die Reifen in die Seiten. Der Ersatzreifen hatte einen Halter quer durch die Speichen, das
  Verdeck schwebte über dem Rand, die Knäufe 13 bis 16 cm neben ihren Hebeln, die Scheinwerfer auf Stäben in der Luft
  (ihre Bügel lagen im Kühler), das Armaturenbrett über dem Rand, die Instrumente in der Spritzwand, die Lenksäule kam
  seitlich aus der Haube, der Trichter der Hupe zeigte nach hinten, die Türen waren zwei Striche bis in den Kotflügel.
- **Die Hand in der Mütze.** Das Handgelenk lag an einem festen Punkt, die Schulter, von der der Arm es erreichte, war
  die der Ruhe (der Rumpf ist in der Pose gedreht): 1135 Ecken der Hand lagen in der Mütze, bis 33 mm tief.

**Geändert** (`auto_bau.jfs` neu aufgebaut, `figur_bau.jfs`): Jedes angebaute Teil hängt an den Maßen des Teils, auf
dem es sitzt, und wird nach seiner Box gesetzt (`_an`); wer auf einer Unterteilungsfläche sitzt, fragt sie (`_flaeche`,
`_vorne`: die Mitten des drei Mal unterteilten Käfigs liegen auf rund 1 mm auf der gezeichneten Fläche); Prüfungen
beim Bau (`assert`, `_beruehrt`, `_frei`) brechen ihn mit dem Namen des Teils ab. Der Wagen: Karosserie 1,20 m breit,
die Kotflügel 3 mm daneben, Bänke auf Sitzkästen vom Boden, Lehnen um ihre Unterkante geneigt, Türen mit Fugen, die
der gerundeten Wand folgen, Ersatzrad auf einem Bock am hinteren Querträger unter dem Verdeck, Verdeck auf dem Rand
mit Spriegeln aus Haltern an den Seiten, Kühler auf einem Querträger, Spritzbleche, Federn auf den Achsen,
Kotflügelstreben, Halter der Trittbretter, Pedale. Die Figur: `pose_gruss()` rechnet die Lage der Knochen wie modeltool
(Euler x, y, z relativ zum Elternknochen, Ziele in der Figur), setzt die gezeichnete Fingerspitze 1,5 mm unter die
Vorderkante des Schirms, das Handgelenk und den Ellbogen von dort, und prüft, dass die Spitze auf 1 mm trifft; Ring-
und kleiner Finger eingerollt, der Daumen an der Hand. `wurzel_gruss()` stellt den linken (tragenden) Stiefel auf
y = 0, der rechte steht 1,8 mm darüber (vorher sank er 2 mm ein). Maßvoll an den Proportionen: die Hand 12 % kleiner,
der Kopf 1,5 cm tiefer und der Bund 6 mm höher (der Hals), die Schultern 1 cm breiter und höher. Das Gesicht blieb,
nur sitzen Bart, Brauen, Nase, Lider und Augen jetzt auf ihm. Die Regeln dazu stehen im
[README der Stilprobe](../apps/game2/content/stilprobe/README.md#angebaute-teile-wie-sie-sitzen).

**Zahlen.** Wagen 38 292 Dreiecke (Budget 40 000), 1,766 x 1,725 x 4,162 m (`expect_size` jetzt 1,77 x 1,725 x 4,16:
die 1,78 enthielten die eingesunkenen Reifen); Figur 56 888 (60 000), 1,786 m; Szene 192 952 (220 000). Nachgemessen
mit einem eigenen Werkzeug auf den .glb (Abstand und Durchdringung je Paar von Teilen, die Figur in der Pose gehäutet):
keine Ecke der Hand in Mütze, Schirm oder Kopf, Bart, Brauen, Nase, Lider, Knöpfe, Kette in Berührung, Reifen auf der
Fahrbahn, 4 cm zwischen Reifen und Karosserie, 6,5 cm unter den Kotflügeln; die Vorderräder schlagen bis 25 Grad ein,
bevor ein Reifen dem Rahmen oder der Strebe näher als 2 mm kommt (bei 30 Grad berührt er den Träger).
Die Prüfung der Passung (`modeltool --pruefen` aus der Qualitätsrunde, Zweig `claude/g2w2q-check`) fand danach noch
drei Fehler: das Rohr der Hupe durch die Lüftungsschlitze, das Verdeck 41 mm in der Rückwand, die Speichen des Lenkrads
2 mm vor dem Kranz (behoben); mit Regeln für das Gewollte (Polster im Kasten, Halter in Wand und Lampe, Nabe im Bock,
die Enden des Rahmens frei; die Datei `stilprobe_regeln_figauto.jfs` bei den Bildern) findet sie an Wagen und Figur
nichts, allein wie in der Szene. Brechproben der Prüfungen im Skript: Tür 8 cm länger, Lehne nach dem Schieben
gedreht (der alte Fehler), die alte Breite der Wanne, das Abzeichen wie vorher, ein Laternenhalter 2 cm zu kurz;
jede bricht den Bau mit ihrem Namen ab. `modeltool --checksum`: die erste Zeile unverändert (`ff9e060c8233c600`), die
zweite `modeltool stilprobe checksum=5ddf22054343e489 results=6640444` (vorher `18c526f7e41bf11f`), gleich unter Windows
und Linux (WSL). `build_rs.py test modeltool`: 7 von 7 unter Windows und unter Linux.

**Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2q-figauto\`: je Mangel vorher | nachher (`*_vorher_nachher.png`,
links vorher), die Ansichten `auto` und `figur` am Morgen und Abend.

**Offen:** Die Weste zeigt an der Seite eine Naht der Wolltextur (Box-UV), die Augen bleiben flach im Gesicht (das
Gesicht ist unverändert); die Schiebermütze und der Haarrand sind wie entworfen.

## Welle 2, Qualitätsrunde: Häuser, Straße und Laterne (Stand 08.12.2026)

Zweig `claude/g2w2q-haus` (Basis `claude/g2w2` c5c37a8d8), noch nicht gemergt. Was der Nutzer an der Stilprobe sah
(Fensterrahmen „abgerissen mittendrin“, Läden, die Streifen an der Tür, die Dachfenster) und was Nahbilder (3 cm ≥ 15
Pixel, aus mehreren Richtungen) dazu fanden, behoben in den Skripten von `apps/game2/content/stilprobe`; kein Rust.

- **Ursachen**, die sich durch alle Häuser zogen: (1) Ein Quader steht auf y = 0, eine Drehung dreht um den Ursprung;
  die Seiten der Fensterrahmen, Pfosten und Sprossen und die senkrechten Leisten der Türen waren als
  `holz(..).rotate_z(90).move(..)` gebaut und lagen eine halbe Länge zu tief. (2) `nil` als Argument nimmt in JFScript
  die Vorgabe: `fenster(.., nil, ..)` bekam grüne Läden und eine Bank, die es nicht haben sollte (Erker, Gaube, Giebel,
  doppelte Bänke im Erdgeschoss). (3) Fenster in Wänden ohne Öffnung (Giebel, Gaube) steckten im Putz. (4) Läden wurden
  gesetzt, ohne nach dem Platz zu fragen: 17 Paare lagen übereinander, sie schnitten durch die Gewände und standen aus
  dem Erker. (5) Die Häuser stehen Wand an Wand, wussten es aber nicht: Traufen, Rinnen, Fallrohre und Gesimse reichten
  ins Nachbarhaus. (6) Uhren: `cylinder(..).rotate_x(90)` zeigt nach +z, die Ziffernblätter lagen im Gehäuse.
- **Damit es nicht wiederkommt** (`haus_teile.jfs`, die Regeln oben in der Datei): Jedes Stück entsteht zwischen seinen
  Ecken (`kiste`, `latte`, `an`) oder zwei Punkten (`stab`, `balken`); Parameter, die „keins“ heißen können, haben keine
  Vorgabe; `fenster` nimmt den Platz neben der Öffnung und das, worauf die Läden liegen, und gibt volle, zweiteilig
  gefaltete oder keine Läden; `loecher` macht die Öffnungen; `bauen({links, rechts})` sagt einem Haus seine Nachbarn.
  `assert` prüft beim Bau: Rahmen, Türblätter und Läden füllen genau ihre Maße (die alten Rahmen brächen hier ab), die
  Felder eines Fachwerks ihre Fassade, Läden haben ihren Platz, Giebelfenster stoßen an keinen Sparren, Schild und
  Gesims des Ladens bleiben unter der Auskragung, nichts reicht über eine Nachbarwand (`pruefe_breite`).
- **Fenster**: Blendrahmen, zwei Flügel mit Rahmen (schmale: einer), Kämpfer, Oberlicht (niedrige: keins), Sprossen vor
  dem Glas. Das Glas ist durchscheinend (Alpha 0,55, ein dunkles Blaugrau mit der Textur `glass`), dahinter Gardinen
  (`gardine`) und das Dunkel des Raums (`raum`); in den Schaufenstern sieht man die Uhren. **Läden**: senkrechte Bretter
  in ganzer Zahl, Querleisten und Strebe ohne Brettfugen (sie liegen in einem Brett der Textur), die Strebe von der
  Angel unten nach außen oben mit den Enden in den Leisten, eiserne Kloben in der Wand, ein Halter am freien Rand; sie
  liegen vor den Gewänden und Balken, zwischen nahen Fenstern zweiteilig gefaltet. **Türen**: ganze Rahmen aus Leisten
  um die Füllungen, ein Knauf auf einem Langschild am Rahmenholz; der Laden zweiflügelig, oben verglast.
- **Häuser**: Eckhaus: Der Bogen über der Tür war nie in die Wand geschnitten (das Oberlicht steckte im Quader), jetzt
  offen, mit Rahmen und keilförmigen Bogensteinen, die Tür 15 cm niedriger, damit der Bogen unter dem Gesims bleibt;
  Sohlbänke bündig unter den Fenstern statt zweier Bänke; der Erker zeigte zwei große Flächen blanken Putz, jetzt fünf
  Flächen Fachwerk (drei mit Fenstern, zwei mit Andreaskreuzen) und zwei halbe an den Fassaden, an den Ecken auf
  Gehrung; die Giebelfenster offen und ohne Läden. Giebelhaus: die Giebelfenster zwischen Sparren und Mittelständer (sie
  stießen an den Sparren). Laden: Zwei Pfeiler standen 15 cm neben ihren Öffnungen (Streifen blanken Putzes), Schild und
  Gesims liefen in die Auskragung (die Uhr halb verdeckt), die Ziffernblätter aller Uhren steckten im Gehäuse, die
  Rauten saßen schief, die Gaube hatte kein Fenster, aber Läden im Dach, der Schornstein schwebte 25 cm über dem Dach,
  Kette und Wandeisen des Auslegers berührten nichts. Überall: Füllhölzer mit dem Profil nach vorn, Knaggen unter den
  äußeren Balkenköpfen, Firstziegel nicht mehr bis 19 cm über die Giebel hinaus, die oberste Ziegelreihe endet am First,
  Rinnen mit Böden und Haken um sie, Fallrohre beginnen in der Rinne und folgen den Vorkragungen mit Versätzen und
  Schellen mit Haltern; an Nachbarn endet ein Dach an der Wand.
- **Straße und Laterne**: Die Fahrbahn ließ die Ecke um die Rundung des Bordsteins offen (der Boden schaute durch),
  jetzt eine Fläche bis unter die Rinne. Die Laterne stand auf dem Bordstein, ihr Fuß über der Rinne, der Kopf 1 cm vor
  der Fensterbank des Erkers, der Leiterbügel an seiner Konsole; jetzt auf dem Gehweg der Gasse, 30 cm vom Bordstein,
  1,8 m vom Erker. Ihr Schaft hatte eine Fuge von 1,6 cm über dem Ring, die Ranken endeten an beiden Enden in der Luft,
  die Sprossen des Kopfs standen 2,7 cm vor dem Glas (in der Mitte der Flächen statt an den Ecken), ebenso die Zacken
  der Krone, die Glühstrümpfe hingen frei.
- **Die Prüfung der Passung** (`modeltool --pruefen` aus dem Zweig `claude/g2w2q-check`, mit dessen Regeln und sieben
  eigenen für gewollte Fugen: Kloben und Ladenhalter 2 cm in Gewände, Balken und Wand, die Halter der Rohrschellen
  ebenso, die Ranken in Schaft und Kopf der Laterne, Rahmen, Nabe und Sprossen des Bogens als ein Stück, seine Scheibe 1
  cm im Falz, die Balken des Erkers 3 cm in den Ziegelreihen, die an seinem Putz enden; Ortgangbretter ohne freies Ende)
  findet an Häusern, Straße und Laterne nichts mehr; nach den ersten Commits waren es 908 Befunde in 50 Gruppen, die
  meisten gewollte Anker, für die jetzt Regeln gelten. Was sie darüber hinaus fand und behoben ist: die Ziegelreihen der
  Traufe liefen 0,5 m durch den Erker (jetzt je Reihe an ihm geschnitten, ihre UV bleibt), die Strebe der Läden stak in
  den Leisten, die gefalteten Blätter lagen mit Spalt, das Dunkel hinter Türen schwebte vor der Rückwand und lag hinter
  den Fenstern des Erkers in seinem Körper, Gardinen hingen frei, Rohrschellen steckten im Rohr, die Ränder der Uhren in
  ihren Gehäusen, der Arm der Taschenuhr ging durch einen Laden (der Ausleger sitzt jetzt am Eckständer), das Brett der
  Auslage schwebte.
- **Zahlen**: Dreiecke Eckhaus 44 458 (vorher 39 380), Giebelhaus 18 068 (15 528), Laden 24 448 (21 584), Laterne 5 204,
  Straße 620, Szene 194 022 (186 792, ohne Änderungen an Wagen und Figur), alle unter ihren Budgets. Maße: Eckhaus 11,13
  × 15,89 × 12,3, Giebelhaus 6,21 × 13,54 × 10,75, Laden 8,6 × 12,83 × 11,06 (vorher ragten Firstziegel über). Die Boxen
  der Teile: keine Läden mehr übereinander (vorher 17 Paare), im Raum der Laterne kein anderes Teil (vorher der Erker).
  `modeltool --checksum`: die erste Zeile unverändert `ff9e060c8233c600`, die zweite `modeltool stilprobe
  checksum=598dffcda552ef09 results=6541226`, gleich unter Windows und Linux (WSL). `build_rs.py test modeltool`:
  Windows 7 von 7, Linux 7 von 7.
- **Offen**: Die gemalten Texturen `sandstone` (Gewände, Bänke) und `slab` (Gehweg) lesen sich aus der Nähe wie
  Holzmaserung (Schichten und schräge Striche des Werkzeugs); das ist eine Frage des Erzeugers (`texgen.rs`), mit `tile`
  nicht zu lösen (0,5 probiert: feiner, aber gleich). Die Regeln der Passung stehen noch nicht in den Modulen
  (`model.allow` gibt es erst mit dem Zweig der Prüfung). Bilder vorher und nachher in
  `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2q-haus\`.

## Welle 2: zusammengeführt (Stand 08.12.2026)

Die drei Teile der Qualitätsrunde liegen zusammen auf dem Stand der Stilprobe. Die Regeln der Passung stehen gesammelt in
`apps/modeltool/tests/stilprobe_regeln.jfs` (der Abschnitt von Auto und Figur nach deren umbenannten Teilen, die
Ergänzungen der Häuser); in die Module ziehen sie mit dem Bau der Stadt (Welle 3). Die Prüfung über die ganze Szene:
3140 Stücke, 200 182 Dreiecke, **0 Befunde** (`modeltool --stilprobe DIR --pruefen --regeln
apps/modeltool/tests/stilprobe_regeln.jfs`, 1,6 s). Die Prüfsummen von modeltool: `ff9e060c8233c600` unverändert, die
zweite Zeile `modeltool stilprobe checksum=a9b1608daac3eb3b results=6654410`. Offen für den Nutzer: die Texturen
`sandstone` und `slab` (Holzmaserung aus der Nähe), die Laterne an der Gasse statt an der Ecke, Rinnen am mittleren
Giebelhaus, die um 15 cm tieferen Öffnungen, das Glas, die Matte des Trittbretts, die Geste des Grußes.

## Welle 2, Qualitätsrunde 2: Türen, vier Türen am Wagen, die Regeln der Passung in den Modulen

Stand 2026-12-08, Zweig `claude/g2w2r-tueren` (Basis `claude/g2w2` 1e63d929b), noch nicht gemergt. Das Urteil des
Nutzers zur ersten Qualitätsrunde: „die Türen sind viel zu niedrig; die müssen höher und dafür das Glas darüber weg" und
„das Auto soll vorne und hinten jeweils zwei Türen haben". Nur Skripte der Stilprobe, kein Rust.

- **Haustüren** (`tuer()` in `haus_teile.jfs`): kein Oberlicht mehr, das Blatt füllt die Öffnung bis unter den Kopf der
  Zarge. Das Eckhaus hat eine zweiflügelige Tür, deren Flügel den Rundbogen füllen (Zarge und Flügel folgen dem Vieleck
  des Bogens, die obere Füllung ihm konzentrisch): lichte Höhe in der Mitte 2,68 m, über die Schulterbreite 2,62 m
  (vorher endete das Blatt bei 1,54 m, darüber Glas). Giebelhäuser: die Öffnung 6 cm höher (2,31 m, licht 2,24 m, vorher
  das Blatt 1,69 m), der Schlussstein bleibt 3 cm unter den Balkenköpfen. Laden: die verglasten Flügel bis unter den
  Sturz (licht 2,18 m, vorher 1,69 m); höher geht es nicht, über dem Sturz liegen Architrav, Schild und Gesims unter der
  Auskragung. Stufen aus der Höhe der Schwelle: gleiche Steigungen (Eckhaus 2 × 15, Giebelhaus 2 × 16, Laden 2 × 12,5
  cm; vorher 14 und 16, 16 und 16, 9 und 16 cm), 30 cm Auftritt (vorher 18), oben ein Podest von 35 cm (vorher 24); der
  Griff 1,05 m über dem Boden innen. Die Blätter gehen nach innen auf, in einen Flur (0,8 / 1,1 / 1,2 m tief, am Eckhaus
  so hoch wie der Scheitel, sonst stießen die runden Flügel beim Öffnen an den Bogen). `tuer()` prüft beim Bau
  (`assert`) lichte Höhe (2,10 m: ein Mann von 1,80 m mit Mütze geht aufrecht hindurch) und Breite (0,8 m), die Stufen
  (höchstens 18 cm, Auftritt mindestens 28 cm), die Höhe des Griffs und dass jedes Blatt ganz aufgeht; der Wagen je Tür:
  auf der ebenen Wand, hinter dem vorderen und vor dem hinteren Kotflügel, über keinem Radkasten, mindestens 0,4 m
  breit, sie führt zu einer Bank, sie schwenkt um ihre Bänder auf, ohne ein Teil zu treffen. 13 Brechproben (die Tür 7
  cm niedriger, ein Kämpfer bei 1,5 m, der Griff auf 0,9 m, der Flur 0,5 m, 25 cm Auftritt, der Schlussstein an den
  Balkenköpfen, die Hebel wieder außen, eine Tür in der Rundung der Wanne, über dem Kotflügel, zu schmal, ...) brechen
  den Bau mit ihrer Meldung.
- **Der Wagen** (`auto_bau.jfs`): vorn je eine Tür neben der Bank (0,52 m breit, von dort, wo die Wand eben wird, bis
  vor die Lehne), die hinteren wie vorher; jede an ihrer Vorderkante mit zwei Bändern angeschlagen, der Griff hinten,
  die Fugen folgen der gerundeten Wand. Die Schalt- und Bremshebel standen außen auf dem rechten Trittbrett vor der Tür
  des Fahrers: jetzt innen links neben ihm, zwischen den Beinen von Fahrer und Beifahrer, die Knäufe in Handhöhe vor der
  Bank.
- **Was sonst unlogisch war** (beim Durchgehen von Häusern und Wagen): Der Ball der Hupe saß außen unten an der
  Spritzwand, 80 cm vor der Schulter des Fahrers; jetzt an der Lenksäule unter dem Lenkrad, das Rohr durch die
  Spritzwand und wie vorher an der Haube zum Trichter. Allein gebaut endeten Gesimse an freien Hausecken in der Luft
  (Eckhaus: läuft jetzt um die Seite; Laden: verkröpft). Nachgerechnet und gelassen: die Pedale (rund 70 cm von der
  Hüfte, erreichbar), der Beinraum hinten (44 cm vor den Knien), das Lenkrad rechts (passt zu Hupe, Pedalen und der Tür
  des Fahrers am Bordstein), die Läden neben Fallrohren und dem Ausleger der Taschenuhr (schwenken frei), die Fallrohre
  (keins endet über einer Tür, die Türen gehen nach innen auf und treffen weder Stufe noch Rohr).
- **Die Regeln der Passung in den Modulen**: Was gewollt ineinander steckt, sagen jetzt die Module, die die Teile bauen
  (`model.allow`, `model.exempt` oben in `haus_teile.jfs`, `eckhaus_bau.jfs`, `ladenhaus_bau.jfs`, `strasse_bau.jfs`,
  `laterne_bau.jfs`, `auto_bau.jfs`); `apps/modeltool/tests/stilprobe_regeln.jfs` hält nur noch die Figur. Alle Modelle
  von Häusern, Straße, Laterne und Wagen, `haeuser.jfs` und die Szene rufen `model.expect_fit()`: Ein Befund bricht
  ihren Bau ab (Exit-Code 3). Allein gebaut zeigte jedes Haus, was die Szene verdeckt hatte: Die Haken der Rinnen
  stecken 5 mm in ihrer Rinne, erlaubt war das nur durch die Regel der Straße für ihre eigene „rinne". Ergebnis: jedes
  Modell allein 0 Befunde, die Szene mit der Datei der Regeln 0 (allein nur die 26 Gruppen der Figur, deren Regeln noch
  nicht in ihrem Modul stehen); in der Suite prüft `apps/modeltool/tests/stilprobe_passung.uis` die eingebaute Szene.
- **Zahlen**: Dreiecke Eckhaus 44 482 (vorher 44 458), Giebelhaus 17 984 (18 068), Laden 24 548 (24 448), Wagen 39 284
  (38 292), Szene 200 854 (200 182), alle unter ihren Budgets; Maße Giebelhaus 6,21 × 13,56 × 10,75 (die unterste Stufe
  2 cm im Boden), Laden 8,6 × 12,78 × 11,06 (seine unterste Stufe lag 7 cm tief). `modeltool --checksum`: die erste
  Zeile unverändert `ff9e060c8233c600`, die zweite `modeltool stilprobe checksum=e5c2e68250960265 results=6653176`,
  gleich unter Windows und Linux (WSL).
- **Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2r-tueren\`: jede Tür vorher und nachher im Bild des
  Spiels (`*_vorher.png`, `*_nachher.png`), der Mann auf dem Podest vor jeder Tür (`mann_*`), der Wagen von beiden
  Seiten, schräg von vorn und hinten, Türen, Bänder und Hebel nah.
- **Offen** (Fragen an den Nutzer): die Hebel innen neben dem Fahrer oder außen vor der rechten vorderen Tür (die dann
  schmaler würde); das Trittbrett reicht nur 8 cm unter die hinteren Türen, dahinter tritt man auf das flache Ende des
  Kotflügels (verlängern?); grob gerechnet (Ober- und Unterschenkel je 44 cm, die Ferse vor den Pedalen) berühren die
  Knie des Fahrers den unteren Kranz des Lenkrads, mit der Ferse 5 cm weiter vorn sind sie frei (für 1912 üblich eng;
  das Lenkrad höher zu setzen, änderte das abgenommene Bild); hinter den Fenstern liegt die dunkle Platte 11 cm hinter
  der Wand, ein Flügel ginge nicht auf (man sieht es nicht; die Türen haben jetzt einen Flur); die Rinnen am mittleren
  Giebelhaus (offen seit der ersten Runde).

## Welle 2, Qualitätsrunde 2: die Prüfung der Bewegung

Stand 2026-12-08, Zweig `claude/g2w2r-bewegung` (Basis `claude/g2w2` 1e63d929b), noch nicht gemergt. Das Urteil des
Nutzers nach der ersten Runde: „Die Hand ist immer noch stark deformiert, und wenn er den Arm hebt, verrutscht der
gesamte Oberkörper unterhalb der Brust … vielleicht schaffst du das [Blau-Orange] auch für Körperbewegungen.“ Gebaut ist
die Schwester der Prüfung der Passung für Figuren mit Haut ([modeltool, README](../apps/modeltool/README.md#the-motion-check-game-2-quality-round-2)):

- **Was sie tut.** Jede Figur mit Skelett geht durch 26 Testposen (Ruhe; jeder Arm nach vorn, zur Seite und nach oben;
  Ellbogen 120°; Unterarm 80° gedreht; Handgelenk 60°; Faust, gespreizte Finger, Daumen über die Handfläche; Kopf
  gedreht und genickt; Rumpf gebeugt und gedreht; Sitzen; ein Schritt; die Pose des Modells, bei der Stilprobe der
  Gruß), posiert genau wie die Bilder und render3d sie posieren (lib/anim, `geom::skin::deform`), und wird gegen die
  Ruhe vermessen. Der Bereich eines Punkts ist der Knochen, zu dem er nach seiner Lage gehört (der nächste, den er
  sieht), nicht nach den Gewichten, die geprüft werden. Befunde: *verrutscht* (ein Bereich bewegt sich, obwohl die
  Pose ihn nicht bewegt, mit den Knochen, deren Gewichte ihn ziehen), *folgt nicht*, *Gewicht fremd*, *knickt ein* und
  *verdreht* (der Querschnitt an einem Gelenk gegen das, was Linear Blend Skinning bei halben Gewichten hält: cos(σ/2)
  beim Beugen, cos²(τ/2) beim Drehen, das „Bonbon“), *gedehnt*, *umgeklappt*, *durchdringt sich* (die Fläche in sich,
  Falten in Gelenken eigens benannt), *durchdringt* (die Teile wie in der Passung), *Gelenk daneben*, *Knochen
  daneben* (ein Knochen außerhalb seines Glieds, Finger kürzer oder länger als ihre Knochen), *außerhalb des Gelenks*
  (die Pose des Modells dreht ein Gelenk über seinen Bereich).
- **Aufruf.** `modeltool DATEI.jfs --bewegung [--posen P,..] [--regeln R.jfs]` (liest die Skripte von der Platte wie
  `--pruefen`), `modeltool --stilprobe ORDNER --bewegung`: die Befunde in der Konsole, in `report.json` (`motion`), als
  Liste `bewegung.txt` und als Prüfbogen `bewegungsbogen_N.png`: je Gruppe links die Ruhe, rechts die Pose aus einer
  Kamera, der Bereich orange, die bewegten Knochen als Knochen blau, ein roter Ring an der schlimmsten Stelle. Im
  Skript: `model.expect_motion()` (die Prüfung als Regel des Modells, Exit-Code 3), `model.motion_pose` (eigene
  Posen), `model.joint_range` (der Bereich eines Gelenks), `model.motion_allow` (was ein Bereich zeigen darf).
- **Die unverbesserte Figur** (56 Knochen, 28 502 Punkte, 56 888 Dreiecke, ohne Regeln): 236 Befunde in 190 Gruppen.
  Gefunden ist, was der Nutzer sah: **der Oberkörper** (in `arm_up_l` bewegt sich die Seite des Rumpfs unter dem Arm
  bis 125 mm, sie hängt zu 27 % am Oberarm und 29 % am Schlüsselbein; in allen drei Armposen und beim Sitzen, weil
  auch die Oberschenkel bis 26 % in die Taille reichen): Die Wärme der Knochen hält den breiten Rumpf mit seinen
  Wirbeln in der Mitte schwach, die Wärme der Arme und Beine fließt über Achsel und Hüfte in die Seiten. **Die Hand**:
  Die Knochen der Finger sind viel länger als die gezeichneten Finger (die Fläche endet 17 bis 24 mm vor dem Ende des
  letzten Knochens, der dritte liegt ganz, der zweite zum Teil außerhalb des Fingers), die Daumenknochen liegen bis 5
  mm neben dem Daumen und enden 15 mm vor seiner Spitze; der kleine Finger zieht 37 % der Handfläche mit, Daumen und
  Finger bis 13 % das Handgelenk; die Gewichte der Fingerwurzeln wechseln 9 bis 24 mm vor dem Knöchel; in der Faust
  bleiben an den Knöcheln 61 bis 70 % des Querschnitts, wo Linear Blend Skinning 77 bis 87 % hielte. Und **im Gruß**
  dreht die Pose selbst die rechte Hand kaputt: die Finger sind 67 bis 87° gegen die Hand verdreht (höchstens 15°),
  Ring- und kleiner Finger 55° zur Seite gebogen, die Hand 69° gegen den Unterarm gedreht (höchstens 30°); an den
  Knöcheln bleiben 23 bis 41 % des Querschnitts, am Handgelenk 37 %, am Ellbogen 33 %. Die Ursache: `pose_gruss`
  richtet jeden Knochen mit `aim` ohne Drehung aus, die Kinder erben die um 70° gedrehte Hand nicht.
- **Was keine Gewichte heilen** (6 Befunde, als solche benannt): der Ellbogen bei 120° (55 % gegen die Grenze 50 %), der
  um 80° gedrehte Unterarm (63 % gegen 59 %, das Bonbon), zwei Gelenke der Faust; dazu 34 Falten in Gelenken (die
  Innenseite einer starken Beuge schiebt sich mit Linear Blend Skinning ineinander). Fraglich, aber wahr: die Mitte
  der Gewichte zwischen den Wirbeln 4 bis 5 cm neben dem Gelenk, Gewichte des Kiefers bis 18 % auf der Stirn (keine
  Pose bewegt den Kiefer).
- **Tests** (`modeltool --test motion`, `tests/motion.uis`, 57 Prüfungen) gegen geschlossene Formeln: ein sauberer
  Zylinder (Mischung von Hand und aus der Wärme) gibt in 60° Beugung und 30° Drehung nichts; ein Fünftel Gewicht am
  fernen Ende verrutscht um 0,2 · √(1/2 + 2r²) bei 90° (auf 10⁻⁹ m); 90° Drehung lassen cos²(45°) = 1/2 des
  Querschnitts, 120° ein Viertel, 120° Beugung die Hälfte; ein Kastenrumpf, dessen Taille zu 10 % am Arm hängt,
  verrutscht wie seine fernste Ecke, um die Schulter gedreht; ein Finger, dessen Mischung 1 cm hinter dem Gelenk
  liegt, dessen letzter Knochen 2 cm über die Spitze reicht, über seinen Bereich gebogen; ein Arm 3 cm in den Rumpf;
  die Regeln des Skripts und ihre Meldungen; zweimal dasselbe, auch für die Figur der Stilprobe. Bruchtests: die Ebene
  der Ringe mit dem Kind statt nach den Gewichten gedreht 4 von 55 Prüfungen falsch, die Bereiche nach dem größten
  Gewicht 2 von 57, ohne die Reichweite der Gelenke 4 von 57. Die Prüfsummen von modeltool unverändert
  (`ff9e060c8233c600`, `a9b1608daac3eb3b`).
- **Zeit**: die Figur durch 26 Posen in 5 bis 8 s (Entwicklungs-Build, andere Sitzungen daneben); das meiste ist die
  Suche, ob sich die Fläche selbst schneidet (3 bis 5 s). Gleiche Befunde unter Windows und Linux (Fingerabdruck
  `732a77b297de9047`); `build_rs.py test modeltool` 9 von 9 unter Windows und Linux; die Passung der Szene weiter
  0 Befunde.
- **Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2r-bewegung\`.
- **Nachgebessert** (nach dem Agenten der Figur): Die Durchdringungen der Fläche hingen davon ab, wie die Figur in der
  Welt steht (die Tiefe suchte in einem Kasten entlang der Achsen der Welt: die Hand im Daumen 26,7 mm gerade, 47,1 mm
  um 28 Grad gedreht; die Schulter 97 und 123 mm an einer Stelle ohne Falte; Achsel und Ellbogen als eine Falte über
  270 mm). Jetzt misst die Prüfung im Rahmen der Figur, zählt nur echte Kreuzungen (keine Berührung), trennt sie in
  zusammenhängende Stellen und misst jede über die Fläche von der Kreuzung aus: die Hand im Daumen 20,5 mm, der Ellbogen
  19,1 mm, Schulter 0,2 mm und Faust 0,8 mm (keine Befunde mehr), gleich unter 0, 15, 28, 45 und 90 Grad; ein Test dreht
  fünf gebaute Fälle so. Dasselbe galt für die Box-UV der kleinen Teile der Figur (Augen, Pupillen, Lider, Knöpfe,
  Ärmelwulst, Uhrkette): in der Welt projiziert gab eine gedrehte Figur andere Nähte und andere Ecken (eine Pupille
  120 Ecken gerade, 106 gedreht); jetzt im Rahmen ihres Skeletts (`run.rs`; nur Teile, die ein `model.skin` nennt). Die zweite Prüfsumme von
  modeltool ändert sich dadurch: `modeltool stilprobe checksum=ed9a79cedba92f02 results=6652562`.

Offen: Dual-Quaternion-Skinning in render3d würde die Bonbons und das Einknicken großer Beugen beheben, die heute
Grenze des Verfahrens sind; bis dahin halten Zwischenknochen (eine Drehung des Unterarms auf zwei Knochen verteilt) oder
`model.joint_range` die Posen in dem, was Linear Blend Skinning trägt.

## Welle 2, Qualitätsrunde 2: Hand und Bewegung der Figur (Stand 08.12.2026)

Zweig `claude/g2w2r-figur` (Basis `claude/g2w2` 1e63d929b), noch nicht gemergt. Das Urteil des Nutzers: „Die Hand ist
immer noch stark deformiert, und wenn er den Arm hebt, verrutscht der gesamte Oberkörper unterhalb der Brust.“ Geändert
nur in `apps/game2/content/stilprobe` (`figur_bau.jfs`, `figur.jfs`, die Zeile der Figur in `strassenecke.jfs`, das
Material `nagel`) und der Abschnitt der Figur in `apps/modeltool/tests/stilprobe_regeln.jfs` (er steht jetzt im Modul);
kein Rust.

- **Der Oberkörper.** Gemessen (der Gruß gegen denselben Gruß mit dem rechten Arm in Ruhe): Ecken unter der Brust
  bewegten sich bis 72 mm, an der Seite der Weste unter der Achsel hatten sie bis 0,6 Gewicht des Oberarms,
  Schlüsselbein und Oberarm reichten bis zur Taille. Ursache: Die Wärme der Knochen ist umgekehrt quadratisch im
  Abstand, die Wirbel liegen 15 bis 17 cm unter den Seiten des Rumpfs, der Oberarm 5 cm daneben; was der Arm dort an
  Gewicht hat, fließt über die Fläche weit hinunter. Jetzt hängt ein Ring fester Ecken unter der Brust an `spine_02` (y
  = 1,24; je 5 Grad um den Rumpf der Punkt der Fläche, eine Kugel von 16 mm um ihn; Kugeln, keine Box: modeltool setzt
  eine Box mit zwei Ecken in die Welt, in der um 28 Grad gedrehten Szene griffe sie in die Ellbogen). Unter ihm: **0,0
  mm** (vorher bis 72 mm); darüber bewegen sich Achsel, Schulter und die Seite der Brust nahe dem Arm. Dieselbe Ursache
  fand die Prüfung der Bewegungen an Beinen und Hals; zwei weitere Ringe: über der Hüfte am Becken (y = 1,07; im Sitzen
  zog der Oberschenkel die Taille 65 mm, jetzt 1,7 mm) und um den Fuß des Halses an `spine_03` (y = 1,47; ein gedrehter
  Kopf zog den oberen Rücken 7 mm, jetzt 0).
- **Die Hand**, neu gebaut: Der Käfig des Körpers wird vor den Händen einmal unterteilt (gezeichnet mit einer Stufe
  weniger: dieselbe Fläche wie vorher), jeder Finger wächst aus 2 × 4 Feldern des Handendes, Ringe aus 12 Punkten
  (vorher 6) am Grund, mitten im Grundglied, an Mittel- und Endgelenk (dort etwas dicker), mitten in den Gliedern, am
  Ballen und an der Kuppe. Eine Tabelle (`FINGER`, `DAUMEN`, im Bezug der Hand) gibt Käfig und Knochen dieselben
  Gelenke. Der Handteller reicht 1 bis 1,5 cm über die Knöchel (die Haut zwischen den Fingern), hat Daumenballen,
  Handballen, Mulde, gewölbten Rücken und Knöchel; der Daumen wächst aus einem schräg herausgezogenen Ballen (gerade aus
  der Seite knickte er ein); Nägel als eigenes Material. Hand 18,4 cm (Handgelenk bis Spitze des Mittelfingers),
  Handteller 9 cm breit, Mittelfinger 18,6 / 16,4 / 14,9 mm breit in den drei Gliedern.
- **Der Gruß** drehte Ellbogen und Handgelenk um 84 bis 113 Grad (Ober-, Unterarm und Hand je auf kürzestem Weg zum
  Ziel): die Haut fiel dort ein, das war der größte Teil der „deformierten Hand“. Jetzt ist der Ellbogen ein Scharnier
  (der Oberarm dreht sich so, dass die Achse des Ellbogens quer zu beiden Knochen liegt) und die Hand dreht sich ohne
  Drehung aus dem Unterarm; die Handfläche, die das gibt, ist die der Qualitätsrunde 1 auf 10 Grad. Zeige- und
  Mittelfinger liegen aneinander (gespreizt las sich der Gruß als Victory-Zeichen), beide Spitzen an der Vorderkante
  des Schirms (0,2 und 2,2 mm davor), Ring- und kleiner Finger locker gebeugt (zusammen etwa 55 Grad, rund), der Daumen
  entspannt am Zeigefinger. `_fingerspitze` sucht die Spitze nur nahe der Achse des eigenen Fingers (sonst fand der
  Zeigefinger die des längeren Mittelfingers neben ihm).
- **Die Bewegungen** (`bewegungen()`, `figur.jfs --param pose=NAME`): je Arm vor, zur Seite, hoch, Ellbogen 110 Grad,
  Unterarm 80 Grad gedreht (je zur Hälfte in Unterarm und Hand), Hand 60 Grad gebeugt und 50 gestreckt, Faust,
  gespreizt; Kopf gedreht, Nicken, Rücken gebeugt und gedreht, Sitzen, Schritt, der Gruß. Bis die Prüfung der Bewegung
  in modeltool kam, eigene Messungen (Skripte bei den Bildern): was sich in einem Bereich bewegt, der stillstehen
  soll, die Dehnung jeder Kante, Ecken, die in den Körper geraten.
- **Die Prüfung der Bewegung** (nach dem Merge von `claude/g2w2r-bewegung`; `figur.jfs` und `strassenecke.jfs` rufen
  `model.expect_motion()`, `figur.jfs` neben `model.expect_fit()`). Befunde (Gruppen) ohne Regeln: vor dieser Runde 177
  (148), nach der Hand und dem Gruß 175 (32 verrutscht, 4 folgt nicht, 56 Gewicht fremd, 16 knickt ein, 2 verdreht, 16
  gedehnt, 3 umgeklappt, 25 durchdringt sich, 20 Gelenk daneben, 1 außerhalb des Gelenks), nach den Gewichten 115 (101:
  14 verrutscht, 36 Gewicht fremd, 14 knickt ein, 2 verdreht, 8 gedehnt, 21 durchdringt sich, 20 Gelenk daneben), mit
  den Regeln 0 (101 erlaubt). Geändert: der Hüftring tiefer (y = 1,035; bei 1,07 wechselte das Gewicht 7 cm über dem
  Gelenk), der Halsring an `spine_03` (am Hals trug er dessen Gewicht über die Schultern), Ringe vor dem Handgelenk am
  Unterarm, quer über den Handteller vor den Knöcheln, an Knie und Knöchel; die Ferse fest am Fuß, der Kopf über der Nase
  am Kopf; das Grundgelenk des Daumens 16 mm weiter entlang des Daumens, der Knochen der Hand endet an den Knöcheln. Was
  bleibt, steht in `beweglichkeit()` (`figur_bau.jfs`), je Regel ein Grund und ein knapper Betrag: Schulterblatt und
  Seite der Brust gehen mit dem Arm (bis 21 mm, 14 % Oberarm, 1,6-fach gedehnt), Schulter und Ellbogen knicken wie
  Linear Blend Skinning bei halben Gewichten ein (34 % und 47 %), die Innenseite der Beugen faltet in sich, der Unterarm
  um 80 Grad gedreht (das Bonbon, 37 %), die Gewichte wechseln 6,6 und 7,7 cm über Hüft- und Halsgelenk (die Ringe) und
  bis 12 mm vor den Grundgelenken der Finger, die Haut zwischen den Fingern gehört beiden Nachbarn (bis 16 %), die Faust
  (Mittelgelenke 33 %, die Finger aneinander, die Haut über den Knöcheln 2,1-fach), der Daumen höchstens 30 Grad über
  die Hand (`model.joint_range`). Der Gruß braucht für Hand und Finger keine Regel; was er zeigt, sind Schulter und
  Ellbogen.

**Zahlen.** Figur 54 584 Dreiecke (vorher 56 888, Budget 60 000), Höhe 1,786 m; Szene 197 878 (vorher 200 182). Die
Prüfung der Passung (`modeltool --pruefen`) findet an der Szene nichts und an der Figur in jeder der 26 Bewegungen
nichts (`figur.jfs --param pose=NAME --pruefen`). Was ein Gelenk bewegt, wo es stillstehen soll: gehobener Arm unter der
Brust 0,0 mm, Sitzen an der Taille 1,7 mm, Schritt 0,6, Kopf gedreht oder genickt unter dem Hals 0, Rücken gebeugt oder
gedreht an den Beinen 0. Die stärkste Dehnung einer Kante (gezeichnet zu Ruhe): Arm hoch 2,56 (die Seite zwischen
Brustring und Achsel) und 0,12 (vorn an der Schulter, die Haut faltet sich), Arm vor 1,60 / 0,16, Ellbogen 110 Grad 1,34
/ 0,12, Sitzen 2,29 / 0,17, Kopf gedreht 1,32 / 0,74. Ecken, die mehr als 3 mm in den Körper geraten: Ellbogen 110 Grad
43 (die Beuge), Faust 179 (Kuppen in der Handfläche, die Finger aneinander), Gruß 106 (vor allem der Ellbogen, 138 Grad
gebeugt), sonst 0 bis 3. Die Drehung der Gelenke im Gruß: Ellbogen 5 Grad, Handgelenk 0 (vorher 84 bis 113), dafür dreht
sich der Oberarm in der Schulter um 67 Grad (die Schulter ist groß, die Haut verteilt es). `modeltool --checksum`: die
erste Zeile unverändert (`ff9e060c8233c600`), die zweite `modeltool stilprobe checksum=593493ec85300c60 results=6596812`
unter Windows und Linux (WSL). `build_rs.py test modeltool`: 9 von 9 unter Windows und unter Linux.

**Damit es nicht wiederkommt**: Gewichte aus der Wärme der Knochen an breiten Körpern brauchen Ringe fester Ecken
zwischen Rumpf und Gliedern (`_guertel`); Posen beugen Gelenke um die Achsen der Ruhe (`beuge_finger`, `beuge_hand`,
`beuge_ellbogen`, `_scharnier`) statt Knochen auf kürzestem Weg auf ein Ziel zu richten; jede Pose der Figur läuft durch
die Prüfung der Passung (`model.expect_fit()` in `figur.jfs`, die Regeln in `passung()`) und die Prüfung der Bewegung
(`model.expect_motion()` in `figur.jfs` und `strassenecke.jfs`, die Regeln in `beweglichkeit()`).

**Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w2r-figur\`: die Hand vorher und nachher (`hand_ruhe_`,
`hand_faust_`, `hand_gruss_vorher_nachher.png`: oben vorher, unten nachher, je drei Richtungen), der Rumpf im Gruß
(`rumpf_arm_waerme_vorher_nachher.png`: was der gehobene Arm bewegt, grau unter 1 mm, gelb bis 2, orange bis 10, rot
darüber, der Arm selbst hellblau; oben vorher, unten nachher, vorn und von der Seite), jede Bewegung von vorn und von
der Seite (`bewegung_NAME.png`, die Hände nah), die Ansicht `figur` am Morgen und am Abend; der Gruß mit zwei Fingern
(`hand_gruss_runde2b.png`, `figur_morgen_runde2b.png`); in `bewegung_final\` die Liste der Prüfung (`bewegung.txt`, 0
Befunde) und, was ihre Regeln erlauben (`bewegung_ohne_regeln.txt`, `ohne_regeln_bewegungsbogen_N.png`); in
`werkzeug\` die Skripte der Messungen.

**Offen**: Der Ballen des Daumens: schon 30 Grad über die Hand verliert er 60 % seines Querschnitts und faltet bis 27 mm
in die Handfläche (Ballen und Handteller teilen sich die Gewichte von Hand und Mittelhandknochen schlecht; ein eigener
Knochen oder eine Korrekturform fehlt). Die Prüfung der Bewegung misst Falten (*durchdringt sich*) in Kästen entlang der
Achsen der Welt: dieselbe Figur, um 28 Grad gedreht wie in der Straßenecke, gibt 47 statt 27 mm an der Hand, 124 statt
97 mm an der Schulter, 25 statt 19 mm in der Faust; gerade ausgerichtet (0 und 90 Grad) zählt sie eine Berührung in der
Achsel als Kreuzung und misst Achsel und Ellbogen als eine Falte über 270 mm (gedreht 26 mm), um 45 Grad findet sie eine
Falte von 108 mm an der rechten Sohle im Schritt. Die Regeln decken 0 und 28 Grad. Was Linear Blend Skinning nicht kann:
Eine Drehung um die eigene Achse zieht die Haut im Gelenk zusammen (der Unterarm 80 Grad allein: ein Fünftel am
Ellbogen; darum in den Posen zur Hälfte in der Hand). Ein Knochen für die Drehung im Unterarm (und im Oberarm) teilte
sie auf drei Gelenke auf, braucht aber 58 statt 56 Knochen, und die Gruppe `stilprobe` von `modeltool --check` prüft 56
(`selftest_subdiv.rs`); Dual-Quaternion-Skinning in render3d hielte das Volumen ohne neue Knochen. Stark gebeugte
Ellbogen und Hüften falten die Haut in der Beuge in sich (dagegen helfen nur Korrekturformen). Die Schulter faltet sich
vorn, wenn der Arm nach vorn oder oben geht; die Seite unter der Achsel dehnt sich beim ganz gehobenen Arm auf das
2,6-fache (der Brustring liegt 7 cm unter der Achsel). Die Haut zwischen den Fingern reicht über die ganze Dicke der
Hand (die Finger wachsen aus nebeneinander liegenden Feldern).

## Welle 2, Qualitätsrunde 2: zusammengeführt (Stand 08.12.2026)

Türen, Figur und die Prüfung der Bewegung liegen zusammen auf `claude/g2w2`. Die Regeln der Passung stehen alle in den
Modulen, die die Teile bauen (`haus_teile.jfs`, `eckhaus_bau.jfs`, `ladenhaus_bau.jfs`, `strasse_bau.jfs`,
`laterne_bau.jfs`, `auto_bau.jfs`, `figur_bau.jfs`); `apps/modeltool/tests/stilprobe_regeln.jfs` ist weg, die Prüfung in der
Suite (`tests/stilprobe_passung.uis`) läuft ohne `--regeln`. Jedes Modell ruft `model.expect_fit()`, Figur und Szene auch
`model.expect_motion()`: ein Befund bricht ihren Bau ab. Über die ganze Szene (3143 Stücke, 198 550 Dreiecke): **0 Befunde
der Passung, 0 der Bewegung** (26 Posen). Nachdem die Prüfung der Bewegung im Rahmen der Figur misst und Falten einzeln,
fielen fünf Ausnahmen der Figur weg oder wurden enger (der Ballen in der Hand 26 statt 48 mm, die Beuge des Ellbogens 21
statt 275 mm; Daumen, Schulter und Faust kreuzen sich nicht): 85 Befunde sind erlaubt, jede Regel mit ihrem Grund in
`beweglichkeit()`. Die Prüfsummen von modeltool: `ff9e060c8233c600` unverändert, die zweite Zeile
`modeltool stilprobe checksum=a374e8c1599a5e30 results=6593730`.

Entschieden, solange der Nutzer nichts anderes sagt: die Hebel des Wagens innen links neben dem Fahrer, das Trittbrett
bleibt kurz (man steigt hinten über das flache Ende des Kotflügels, wie an Wagen der Zeit), das Lenkrad bleibt, wo es ist
(die Knie reichen an seinen Rand), keine Knochen für die Drehung, die Nägel bleiben. Offen: der Ballen des Daumens (schon
bei 30 Grad über die Hand verliert er 60 % seines Querschnitts; ein eigener Knochen oder eine Korrekturform),
Dual-Quaternion-Skinning in render3d (vor den Stadtbewohnern, Wellen 4 und 5), eine Toleranz für die Wahl der Achse in
`uv_box` von lib/geom (modeltool hat dafür `uv_box_in`), die Rinnen am mittleren Giebelhaus, die Texturen `sandstone`
und `slab`.

## Welle 3c: Spielsysteme (Stand 08.12.2026)

Die Spielsysteme liegen allgemein in `lib/game` (Beschreibung und Dateiformate: [GAMECORE.md, „Spielsysteme“](GAMECORE.md#spielsysteme-spiel-2-welle-3c)),
ohne GPU, ohne Dateizugriff, deterministisch, der Zustand einfache Daten in fester Reihenfolge (S5):

- **Benutzen** (`game::interact`): `Usable`-Komponenten (Kugel oder Quader, Reichweite, Text des Hinweises, Aktion, an/aus,
  Priorität, der eigene Körper), `pick` über den Blick der Kamera mit Verdeckung durch `lib/physics`, in der dritten Person die
  Reichweite ab dem Kopf der Figur; ein Druck gibt ein `UseEvent`.
- **Bedingungen und Wirkungen** (`game::story`): eine kleine Sprache über Marken, Zähler, Geld, Dinge und Aufträge
  (`flag(tür.offen) and money >= 350`), geprüft beim Zerlegen, Fehler mit Zeile und Spalte; Wirkungen ganz oder gar nicht.
- **Dialoge** aus einem eigenen Textformat (Knoten, Zeilen je Sprecher, Antworten mit Bedingungen und Wirkungen, Sprünge),
  ein Läufer, der als Daten gespeichert werden kann, und eine Prüfung für die Tests des Inhalts. **Texte: der deutsche Text
  steht in der Datei und ist sein eigener Schlüssel** (wie in `ui::i18n::Catalog`), `@schlüssel` gibt einen festen.
- **Aufträge** mit Schritten, Bedingungen, Belohnungen, Zuständen, Ereignissen und einem Tagebuch; **Geld** in ganzen Pfennig
  (eine Zahlung ohne Deckung wird abgewiesen, `charge` macht Schulden), **Inventar** mit Stapeln, Plätzen und Gewicht, die Dinge
  aus einer Datei.
- **Speichern**: ein Behälter mit Kopf, Abschnitten, Versionen, Migration und CRC-32; abgeschnittene und veränderte Daten werden
  ohne Panik abgewiesen; gleicher Zustand, gleiche Bytes. Die Welt geht über `SaveId` und die Komponenten, die die App wählt.
- **Zwischensequenzen** (`game::cutscene`): Kamera mit weichem An- und Abfahren (und Kurven), Wege der Figuren als Ziele für die
  Animation, Untertitel, Balken, Wirkungen bei Takten; überspringbar, jede Wirkung genau einmal.

**Tests** in `apps/gametest` (Gruppen `use`, `cond`, `dialog`, `money`, `quest`, `save`, `cutscene`, `story`, alle in `--check`):
182 Prüfungen (17, 12, 25, 27, 27, 37, 27, 10), 0 falsch unter Windows, Linux (WSL) und im Browser (WebAssembly in Node), dazu
`build_rs.py test gametest` unter Windows und Linux (alle Skripte bestanden); die Prüfsummen `--checksum` und `--netsum` unverändert. Jede Referenz ist eine eigene des
Tests (Werte von Hand, ein Baumauswerter für Bedingungen, ein Modell des Inventars, CRC-32 Bit für Bit, Strahlen gegen die
Geometrie); absichtlich eingebaute Fehler (eine Kurve, die Stapelgröße, ein Vergleich, der Anfangswert der Prüfsumme, die Wahl bei
Gleichstand, Zeilen mit Bedingung, der letzte Schritt eines Auftrags) fand jeder seine Gruppe. Die kleine Geschichte „Die Taschenuhr“ (mit Frau Kessler sprechen, den Auftrag
bekommen, die Ladentür öffnen, die Unruhfeder benutzen und nehmen, bei Händler Albrecht 3,50 Mark bezahlen, die Uhr an der
Werkbank reparieren, zurückbringen, die Zwischensequenz) endet gespeichert und geladen an drei Stellen mit derselben Prüfsumme
wie ohne Speichern. Die neue Zeile `gametest storysum=cceb36ebd708b800 values=14325` ist unter Windows, Linux (WSL) und im Browser (WebAssembly in
Node, alle drei Bündel) gleich.

**Entschieden, solange der Nutzer nichts anderes sagt**: englische Schlüsselwörter in den Dateien (`node`, `answer`, `step`,
`camera`), deutsche Namen und Texte des Inhalts; Geld in den Dateien in Pfennig (`pay 350`, keine Kommazahlen); eine Antwort,
deren Wirkungen nicht gehen, bleibt wählbar und wird abgewiesen (statt sie zu verstecken: die Bedingung schreibt der Inhalt
selbst, `if money >= 350`); das Ende eines Knotens beendet den Dialog; eine Zwischensequenz pausiert in der Test-App den Dialog,
der sie startete. **Offen**: Wege über einen Graphen, Verkehr, Tageszeit (andere Wellen); Spielstände der Zellen aus dem
Nachladen (Welle 3a) bekommen ihre `SaveId` vom Inhalt; Wünsche an JFScript: keine.

## Welle 3a: Zellen und Nachladen, komprimierte Texturen

Stand 2026-12-08, Zweig `claude/g2w3-zellen` (Basis 7bfeff356), noch nicht gemergt; beschrieben in
[GAMECORE.md, Zellen und Nachladen](GAMECORE.md#zellen-und-nachladen-spiel-2-welle-3a).

- **`lib/game`** (nur Ergänzungen): `cells` (Raster aus Zellen von 128 m, `Origin`: der Ursprung des Bildes in Schritten von
  512 m mit einem `Rebase`, `Streamer`: die Zellen eines Pakets um Fokuspunkte, laden bis 320 m, verwerfen ab 448 m, die nächste
  zuerst, Budgets je Bild, im Hintergrund dekodiert auf den Assets samt den Bäumen der Kollision, `ready_around`; `CellColliders`:
  die Kollision einer Zelle in eine `physics::World` oder `Simulation` und wieder heraus) und `cellfile` (die Datei je Zelle und das
  Paket der Welt mit Materialien, Texturen und der Liste der Zellen: versioniert, Little-Endian, Abschnitte, jede Zahl geprüft, ein
  Hash über die ganze Datei).
- **`lib/physics`** (Ergänzungen): `active_edge_flags` und `TriMesh::with_edge_flags`: die aktiven Kanten über die ganze Szene,
  jeder Zelle ihr Teil, damit eine Grenze für die Figur wie eine Kante im Inneren eines Netzes ist. Die Prüfsummen von
  `physicstest` unverändert.
- **`render3d`** (Ergänzungen): `RendererDesc::compressed_textures` (alle Felder BC7 auf einem Gerät mit BC),
  `add_texture_levels` (fertige Stufen, BC7 oder RGBA8; BC7 ohne BC auf der CPU dekodiert, für Browser, iOS, Android), `ktx2`
  (Schreiber und Leser der Untermenge: BC7 und RGBA8, sRGB und linear, alle Stufen). Shader und Bindungen unverändert;
  Normalenkarten in BC7.
- **`game_render3d`**: `CellScene` (die Texturen einer Zelle über die Assets, dann ihre Meshes und Instanzen; beim Verwerfen alles
  wieder weg, was keine andere Zelle braucht; höchstens 4 Texturen je Bild), `follow(&Origin, &mut Scene)`.
- **`modeltool SZENE.jfs --zellen ORDNER`** (cellbake.rs): schneidet das glTF einer Szene in Zellen (jedes Primitiv ganz in die
  Zelle seiner Mitte, die Figur ausgelassen), schreibt `world.pack`, `cells/X_Z.cell` und `tex/NAME.ktx2`, Byte für Byte
  wiederholbar; `--gelaende`: die Kollision der Testlandschaft je Zelle; `--zeigen DIR`: die gebackene Welt gestreamt, gemessen
  und gezeichnet (cellshow.rs). Nichts darin kennt die Stilprobe: Das Marktviertel der Welle 3b geht genauso.
- **Tests**: `gametest --test cells` (382 841 Prüfungen: Raster, Ursprung, Format mit jeder Kürzung und jedem gekippten Bit,
  der Streamer gegen ein Modell seiner Regeln; eine Figur 40 s über die Zellen der Testlandschaft, während sie kommen und gehen
  und der Ursprung springt: **bitgleich** mit einer Welt aus allen Zellen, 2,9 · 10⁻¹³ m von einem einzigen Netz; Starrkörper
  bitgleich, während ferne Zellen kommen und gehen), `render3dtest --test cells` (gestreamt gegen eine große Szene: **0 Pixel**
  anders in 48 Bildern, Voll und Basis; das Gelände an drei Ursprüngen 0 Pixel), `--test compressed` (BC7 auf der GPU gegen BC7 auf
  der CPU: **0 Pixel**; KTX2 gekürzt, gekippt, gefälscht), `modeltool --test zellen` (zweimal gebacken: dieselben Bytes). Unter der
  Validierungsschicht 0 Fehler; unter Linux (WSL, llvmpipe) grün. Neue Prüfsumme `gametest cellsum=438b7aa7a1bfaeda`, gleich unter
  Windows und Linux, ebenso die Bytes des Bäckers (`zellen checksum=f386c2acfc1750b5` für die Stilprobe mit Texturen zu 128). Die
  Prüfsummen von gametest (`8edfe993e4ffcb65`), physicstest (alle fünf) und modeltool (`ff9e060c8233c600`, `a374e8c1599a5e30`)
  unverändert.
- **Messung** (Ryzen 5 3600, RTX 2070 SUPER, unter Last): die Zelle mit den Häusern der Stilprobe (86 000 Dreiecke, 6,4 MB) in
  40–60 ms dekodiert und 125–140 ms für die Kollision gebaut (beides auf dem Thread des Laders), 12,7 MB im Speicher, 4,6 MB auf der
  GPU; eine Zelle der Testlandschaft 0,63 MB, 35 ms, 1,8 MB. Die 145 Texturen der Stilprobe auf der GPU 268 MB statt 1074 MB;
  BC7 `normal` kodiert sie in 27 bis 80 s. Im Flug über die Zellen: ohne Grenze für Texturen ein Bild von **1075 ms** (33 Texturen
  und die Zelle der Häuser auf einmal), mit 4 Texturen je Bild höchstens **20,4 ms**, Median 0,9 ms.
- **Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w3-zellen\`: je Ansicht das große Bild, die Zellen mit BC7 und mit
  RGBA8, die Unterschiede; das Nahpaar `nah_balken_ausschnitt_ohne_kompression.png` / `nah_balken_ausschnitt_bc7.png`. Das
  abgenommene Aussehen bleibt: BC7 ändert im Mittel weniger als eine halbe Stufe.

Entschieden (die Gründe in GAMECORE.md): Zellen von 128 m; die Zellen in `lib/game`, kein eigenes Crate; die Physik verschiebt nie
ihren Ursprung (`f64`), Zellen haben `f32` relativ zu ihrer Ecke; ein eigenes Format statt glTF; KTX2 nur BC7 und RGBA8 ohne
Superkompression; Normalenkarten in BC7, nicht BC5 (eigene Felder und Shader, WebGPU hat die Bindungen nicht); die Stufe `normal`
des Kodierers; gebackene Dateien werden erzeugt, nicht eingecheckt (die Stilprobe allein 214 MB). Gefunden: Neben einem
Fensterpfosten des Eckhauses liegen Pfosten und Putz in einer Ebene (ein Streifen, den die Rundung entscheidet,
`nah_balken_unterschied.png`). Offen: die CPU-Kopie der Meshes einer gezeigten Zelle freigeben, geteilte Meshes im Paket, die
Höhen des Geländes aus den Zellen, ASTC für Telefone, das Spiel (Welle 4a) backt seine Welt beim Bauen.

## Welle 3b: Stadt 1, der Markt (Stand 08.12.2026)

Zweig `claude/g2w3-stadt` (Basis origin/main 7bfeff356), noch nicht gemergt. Der erste Teil der Stadt in JFScript im Stil
der abgenommenen Stilprobe und aus ihren Bauteilen: [`apps/game2/content/stadt`](../apps/game2/content/stadt/README.md).

- **Die Bauteile der Stilprobe, unverändert geladen.** `modeltool` lässt einen Ordner Module aus Ordnern daneben laden, die
  er in einer Datei `importe.txt` nennt (`run.rs`, `SHARED_FILE`; gefragt wird nur, wenn ein Import sonst abgelehnt würde,
  nie für einen Ordner darüber): die Stadt lädt `../stilprobe/haus_teile.jfs`, `material.jfs` und die Häuser der Stilprobe.
  Die Stilprobe bleibt Byte für Byte.
- **Die Grammatik der Häuser** (`haus.jfs`): ein Haus aus Parzelle, Samen und Vorgaben. Fachwerk (das Erdgeschoss gemauert,
  darüber Fachwerk mit Auskragungen), Putz, Backstein, Stein; ein bis drei Obergeschosse; Erdgeschosse mit Haustür, Laden
  (Schaufenster mit Waren, Ladentür, Schild mit einem erfundenen Namen in einer Strichschrift), Werkstatttor oder
  Hofeinfahrt; Dächer mit der Traufe oder dem Giebel zur Straße, Krüppelwalm, Walm an freien Ecken, Mansarde (`dach.jfs`:
  Reihen von Biberschwänzen auf jeder konvexen Fläche, Gratziegel), Gauben, Kastenerker, Schornsteine, Rinnen und Fallrohre
  (zwischen zwei Giebelhäusern eine Kastenrinne auf der Krone: das offene Problem der Rinnen am mittleren Giebelhaus der
  Stilprobe ist für die Häuser der Stadt gelöst), Hausnummern, Straßenschilder. Nachbarn unterscheiden sich in Breite, Höhe,
  Farbe, Dach und Einzelheiten; dieselben Bauteile und Maße halten die Straße zusammen.
- **Was jedes Haus prüft** (assert beim Bau): Türen licht mindestens 2,10 x 0,9 m, eine Tür zur Straße und eine zum Hof,
  kein Fenster von einem Balken geschnitten, die Fenster zwischen Brüstung und Decke ihres Geschosses, Türen auf dem Boden
  des Erdgeschosses, nichts unter dem Gehweg, das Dach über dem ganzen Grundriss, nichts über die Grenze zum Nachbarn; dazu
  die Passung (`model.expect_fit()`), ihre Regeln je mit Grund in den Modulen.
- **Das Viertel** (`markt.jfs`; der Plan als reine Daten in `plan_markt.jfs`, tauschbar gegen den Export eines
  Zeichenprogramms): der Markt (60 x 44 m) mit Brunnen, Bänken und Bogenlampen; die Bahnhofstraße und die Schloßstraße mit
  dem Gleis der Straßenbahn (Rillenschienen, sechs Auslegermasten, Fahrdraht, die Haltestelle „Markt" vor dem Rathaus), die
  Brückengasse; Gehwege mit gerundeten Bordsteinen, Rinnen, Gullys, Gaslaternen; Hofmauern auf den Grenzen der Parzellen;
  32 Häuser der Grammatik und die vier der Stilprobe an der Ecke zur Brückengasse. **Die Werkstatt des Großonkels** ist der
  Laden des Uhrmachers der Stilprobe: hinter seiner Tür (licht 2,18 x 2,06 m) liegt ein leerer Raum von 7,2 x 6,5 x 2,75 m
  für Welle 4a. **Rathaus und Kirche**: ihre Parzellen bleiben leer, Kies und Grenzsteine. Das Viertel liegt flach; an
  einem Hang bekämen Häuser Sockel (README).
- **Zahlen**: 1 144 754 Dreiecke in 8500 Teilen, 140 x 112 m (x -70 bis 70, z -52 bis 60) in den vier Zellen von 128 m um
  den Ursprung: (-1,-1) 18 Instanzen, 354 148 Dreiecke; (-1,0) 18, 394 280; (0,-1) 17, 267 516; (0,0) 8, 128 810 (Instanzen:
  Häuser, die Stilprobe als eine, Möbel, Masten, Schienen und Draht, nach ihrem Ankerpunkt; Häuser der Bahnhofstraße und die
  Werkstatt liegen über einer Grenze von Zellen). Die Passung: 33 180 Stücke, 0 Befunde.
- **Viele Samen**: 25 Reihen zu 8 Häusern Wand an Wand (`reihe.jfs`, je mit Ecken an beiden Enden, alle Bauarten, Dächer
  und Erdgeschosse): 200 Häuser, alle gebaut mit ihren Prüfungen, 0 Befunde der Passung. Gefunden und behoben unterwegs:
  Walme ohne First, Fallrohre vor den Fenstern der Seite, Erker in der Traufe, Gesimse, die an einer Ecke frei endeten, und
  ein Zufall, der nahe Samen gleich machte (ein Generator allein ist affin: jetzt wird jeder Samen gemischt).
- **Bilder** (`modeltool --szene DATEI.jfs --out DIR`, neu: jede Szene im Bild der Stilprobe, `szene.rs` mit dem Licht von
  `sample_look.rs`) in `Documents\JFLib-wip-archiv\g2w3-stadt\`: der Markt aus 62 m, 16 m und in Augenhöhe, die drei
  Straßen in Augenhöhe, je am Morgen und am Abend; Brunnen, Werkstatt (mit dem Raum hinter der Tür), Mast, Haltestelle;
  je eine Fassade und ein Nahbild (3 cm = 16 Pixel) von dreizehn Häusern.
- **Messung** (`--szene markt.jfs --bench`, 1920 x 1080, FXAA, alles an, RTX 2070 SUPER, Release, die CPU daneben voll mit
  anderen Läufen): GPU je Bild 6,1 bis 9,5 ms im Median (95. Perzentil 8,7 bis 11,8 ms), also 105 bis 165 Bilder/s; das Ziel
  von 144 halten zwei von fünf Ansichten. Das Viertel sind 8500 Instanzen (ein Teil, eine Instanz); die Zellen (Welle 3a)
  werden Teile gleichen Materials zusammenfassen müssen.
- **Tests**: `modeltool --test stadt` (`tests/stadt.uis`: das Viertel, seine Zählung, leere Bauplätze, die Passung; acht
  Häuser über die Spielarten, zwei Reihen) und `tests/stadt_passung.uis` (das Viertel aus seinen Dateien); die dritte Zeile
  von `modeltool --checksum`: `modeltool stadt checksum=eb64376d873e13c2 results=20211762`, gleich unter Windows und Linux
  (WSL); die ersten beiden unverändert (`ff9e060c8233c600`, `a374e8c1599a5e30`). `build_rs.py test modeltool`: Windows und
  Linux 12 von 12.

Offen: Innenräume und die Einzelstücke (Welle 4); das Viertel an seinem Ort in der Welt und am Hang; Detailstufen (die
Häuser haben je 20 000 bis 45 000 Dreiecke); die Texturen `sandstone` und `slab` (Holzmaserung aus der Nähe, wie in der
Stilprobe).

## Schilder und Schrift (Stand 08.12.2026)

Zweig `claude/g2-schrift` (Basis origin/main e62d8cda9), noch nicht gemergt. Der Nutzer sah die Beschriftung der Schilder
„wie rausgebrochene verschobene Stücke" (Welle 3b setzte jeden Strich einer Strichschrift als eigenen Quader, die sich an den
Ecken überlappten) und wollte ein einheitliches System. Jetzt sind alle Buchstaben der Stadt echte Umrisse von Schriften,
nach Regeln gesetzt, die je Art von Schild an einer Stelle stehen.

- **Text aus Umrissen** (modeltool, `src/host/lettering.rs`): `geom.text(text, font, cap, depth, options)` setzt eine Zeile
  mit `lib/text_shape` (Unterschneidung aus GPOS oder kern, Ligaturen), nimmt die Umrisse jedes Zeichens aus `lib/text`,
  macht die Kurven zu Kanten mit einer Toleranz in Metern (neu: `text::outline::Outline::polygons`), skaliert gleichmäßig
  auf die Versalhöhe `cap` (nie in einer Richtung gestaucht) und macht aus allen Umrissen der Zeile einen Körper (neu:
  `geom::fill::Fill`, Löcher in O, A, B, e, 8 bleiben offen) mit einer Fase an der Vorderkante, die das Licht fängt. Er
  gibt das Netz und die Maße (Vorschub, Versal- und x-Höhe, die Box der Umrisse). `geom.text_size` misst nur,
  `geom.region` macht aus beliebigen Umrissen mit Löchern einen Körper (der Rahmen einer Emailleplatte). Schriften aus dem
  Repository, wo sie liegen: **DejaVu Serif Bold** (`lib/doc_view/assets`, Lizenz von Bitstream Vera, die Änderungen von
  DejaVu gemeinfrei) und **Inter SemiBold** (`styles/netlab/assets`, SIL Open Font License 1.1); beide erlauben, sie in ein
  Programm einzubauen und ihre Umrisse für Modelle zu nehmen. Bitgleich: ganzzahlige Einheiten der Schrift hinein, nur
  + - * / und die korrekt gerundete Wurzel, die Fläche exakt entschieden (region.rs).
- **Die Arten** (`apps/game2/content/stadt/schild.jfs`, `ARTEN`): Tafel eines Ladens (erhabene Buchstaben aus Blattgold,
  8 mm, gefast), Tafel einer Werkstatt (gemalt, dunkel auf hell), die Tafel des Uhrmachers (zwei Felder links und rechts der
  Uhr), Straßenschild und Hausnummer aus Emaille (weiß auf dunkelblau, weißer Rahmen als Linie, runde Ecken), die Fahne der
  Haltestelle (blau auf weiß, beidseitig, „HALTESTELLE" in Versalien). Je Art: Schrift, Versalhöhe als Anteil der Höhe,
  Ränder, Sperrung und ihr kleinster Wert, Tiefe, Fase, Farben, Versalien oder nicht, eine oder zwei Zeilen. Ein zu langer
  Text wird eingepasst: Sperrung, dann kleiner, dann zwei Zeilen (Läden), sonst bricht der Bau mit einer Meldung ab.
  Schreibung wie im Plan: „Kolonialwaren Seidel", „Schloßstraße", „Bahnhofstraße" (die Namen im Plan und in der Grammatik
  jetzt so statt in Versalien).
- **Nachgebessert (2026-12-08, Nutzer)**: Aus der Straße waren die Namen der Läden schlecht zu lesen: zu klein (Versalhöhe
  0,34 der Tafel) und das Blattgold als spiegelndes Messing, das den Himmel spiegelte und auf dem dunklen Grün oliv wirkte.
  Jetzt 0,46 der Tafel (so viel die Unterlängen erlauben: 23 cm bei 50 cm), der Rand links und rechts 0,45 Versalhöhen
  (vorher 0,6), der Uhrmacher 0,40; das Blattgold ein heller, matter Anstrich wie das Gold der Stilprobe. Lange Namen auf
  schmalen Tafeln begrenzt weiter die Breite. Bilder `nachgebessert_*` (alt | erste Fassung | jetzt).
- **Passung**: Buchstaben und Rahmenlinien liegen bündig auf ihrer Tafel (assert beim Bau). Die Szene: 0 Befunde.
  `schilder.jfs` (jede Art an einer Wand, die Regeln an Beispielen, Prüftexte mit jedem Zeichen) prüft streng (0,5 mm): 0
  Befunde; mit `--param fehler=1` (Buchstaben 4 mm vor oder 3 mm in ihrer Tafel) findet die Prüfung jede Art (104 Befunde
  in 7 Gruppen, Prüfbogen).
- **Hausnummern**: Die alte Platzierung prüfte Fenster, aber nicht ihre offenen Läden: die 14 am Markt West hing halb hinter
  einem Laden. Jetzt belegt ein Fenster mit Läden auch deren Platz; die Nummer sitzt neben der Tür, sonst auf dem Sturz aus
  Stein (rechts vom Schlussstein), sonst über der Tür; eine Werkstatt ohne Haustür hat sie am Tor. Jedes Haus hat seine
  Nummer (assert): im Markt 32 statt 27; 15 Reihen zu 8 Häusern (`reihe.jfs`, Samen 1 bis 15) bauen so, 0 Befunde.
- **Dreiecke**: der Markt 1 192 100 statt 1 144 754 (+47 346, +4,1 %); die Schilder darin 114 250 statt 66 904: die 16
  Tafeln der Läden je etwa 4 500 statt 2 500 (erhabene Buchstaben mit Fase), die Werkstatt 2 436 statt 1 812, die Platten aus
  Emaille je etwa 970 statt 660 (runde Ecken, Rahmen als Fläche; 37 statt 32, weil jetzt jedes Haus eine Nummer hat), die
  Haltestelle 3 844 statt 3 336. Je Schild in `schilder.jfs`: Laden „Kolonialwaren Seidel" 4 888, Werkstatt 2 436,
  Uhrmacher 5 828 (ohne Uhr), Straßenschild „Bahnhofstraße" 2 952, Hausnummer 600 bis 892, Haltestelle 3 436. Die
  Toleranz der Kurven ist 1/300 der Versalhöhe (0,57 mm bei 17 cm: aus 1,5 m unter einem halben Pixel). Detailstufe 1
  (`o.stufe`, für Zellen in der Ferne): dreimal gröber, ohne Fase, etwa die Hälfte (Laden 2 512, Uhrmacher 3 040,
  Straßenschild 2 440).
- **Prüfsummen**: `modeltool stadt checksum=6db66cf49fd1d8e0 results=20706004` (nach der Nachbesserung; die erste Fassung
  360511fa350ee6e9, gleich unter Windows und Linux (WSL)); die
  ersten beiden unverändert (`ff9e060c8233c600`, `a374e8c1599a5e30`). Die Stilprobe ist Byte für Byte, wie sie war; die
  Tafel des Uhrmachers dort trägt weiter Rauten und Uhr (die Art `uhrmacher` zeigt `schilder.jfs`; ob sie Buchstaben
  bekommt, entscheidet der Nutzer).
- **Tests**: `modeltool --test schrift` (neu, `tests/schrift.uis`, 193 Prüfungen), `--test stadt` (37), `cargo test -p
  jflib-geom --lib` (16, davon 2 neu); `build_rs.py test modeltool` unter Windows und Linux je 14 von 14.
- **Bilder** in `Documents\JFLib-wip-archiv\g2-schrift\`: je Art vorher und nachher nebeneinander mit denselben Kameras
  (vorn, morgens und abends; `*_vorher_nachher_*`), dieselben Schilder nachher schräg von links und rechts, zwei
  Übersichten (Bahnhofstraße, Nordzeile), der Prüfbogen der Schilder mit Fehlern, die Prüftexte mit jedem Zeichen und die
  Wand mit allen Arten.

Offen: ob die Tafel des Uhrmachers in der Stilprobe Buchstaben bekommt und welche; Inter „6" und „9" behalten eine Fase von
0,5 mm nicht (dort halbiert; Emaille hat keine Fase); Detailstufen der Zellen nutzen `o.stufe` noch nicht.

## Welle 4b: Detailstufen, Pflanzen, Impostoren, Schatten, Bildrate (Stand 09.12.2026)

Zweig `claude/g2w4-gruen` (Basis 7c2477674), noch nicht gemergt. Bilder in `Documents\JFLib-wip-archiv\g2w4-gruen\park\`.

- **Vereinfachen** (`geom::simplify`, [GEOM.md](GEOM.md#vereinfachen-game2-welle-4b)): Halbkanten-Kollapse nach
  quadratischem Fehler, bitgleich; Nähte (UV, harte Kanten, Materialgrenzen), Ränder und Umrisse bleiben; Ziel als Zahl
  oder Fehler; kleine Stücke fallen ganz; `deviation` misst den Fehler. 9 Unit-Tests.
- **Detailstufen in modeltool** (`src/gruppen.rs`): `--szene` fasst Teile eines Materials in Quadraten von 16 m zusammen und
  gibt jedem Netz Stufen mit 1, 2,5, 6, 15 und 40 cm Fehler, gemessen; die Schwelle einer Stufe ist der Abstand, ab dem ihr
  Fehler unter einem Pixel von 1080 Zeilen liegt. Vorgabe jetzt (`--einzeln`: wie vor 4b). Folge: in der Ferne weniger
  Feinheiten, nah unverändert.
- **Überblenden** (`Scene::set_lod_fade`, [RENDER3D.md](RENDER3D.md#detailstufen-überblenden-game2-welle-4b)): im Band über
  einer Schwelle beide Stufen im 8 × 8-Bayer-Muster, der Anteil stetig; ohne Band jedes Bild wie vorher (Galerie in sieben
  Formaten, Teststraße, Cartoon-Bogen Byte für Byte). Mit FXAA bleibt das Muster in der Überblendung sichtbar (TAA würde es
  mitteln).
- **Werfer der Schatten** (`Scene::set_shadow_casters`, [RENDER3D.md](RENDER3D.md#werfer-der-schatten-game2-welle-4b)): die
  Kaskaden lassen Werfer aus, deren Schatten die Ansicht nicht erreicht (die Ansicht zur Sonne gezogen, bis 12 Ebenen); Bilder
  Byte für Byte gleich (80 Bilder im Test), 78 % der Werfer gezeichnet; am Markt in Häuseransichten 0,2 bis 0,6 ms weniger
  Schatten (`haus_bs3` 2,04 → 1,48, `haus_bs4` 1,54 → 1,06, `haus_no4` 1,36 → 0,97), auf dem offenen Platz kaum.
- **Impostoren** (`render3d::impostor::bake`, `Renderer::add_impostor`,
  [RENDER3D.md](RENDER3D.md#impostoren-game2-welle-4b)): 8 × 8 hemi-oktaedrische Bilder (Albedo und Normalen) auf der CPU,
  ein Viereck zur Kamera, vier Bilder gemischt, beleuchtet wie ein Mesh (alle drei Wege von Stil 1), Schatten zur Sonne
  gedreht; als letzte Stufe einer Krone mit Überblenden. Atlanten werden erzeugt, nicht eingecheckt.
- **Pflanzen** (`apps/game2/content/pflanzen`, README dort): Linde, Rosskastanie, Platane, Apfel, Birne, Strauch, Hecke,
  Gras im Stil 1, aus Art und Samen; kleine API (`pflanzen.jfs`: `baum`, `busch`, `hecke`, `gras`, `masse`); Texturen Rinde,
  Laub, Blätter, Gras (`texgen_pflanzen.rs`). Jedes Modell 0 Befunde der Passung, Prüfbogen mit `--pruefen`; Gruppe
  `modeltool --test pflanzen` (82 Prüfungen: Passung, Stamm auf dem Boden, Äste vom Stamm in die Krone, Höhe wie `masse()`,
  gleicher Samen gleiche Bits). Wind: nicht gebaut.
- **Park und Allee** (`modeltool --park DIR`): 268 Pflanzen (10 Spielarten, 1266 Instanzen) mit Stufen, Impostoren,
  Überblenden und Werfer-Test; je Ansicht ein Bild morgens und abends und `vergleich_*.png` (links alles voll, rechts wie
  gezeichnet). Abweichung von voller Auflösung: Allee 65 718, Park 49 530, hoch 237 205, fern 119 581, nah 113 865 von
  2 073 600 Pixeln, davon um mehr als 24 Stufen 4 135, 1 583, 20 751, 7 062, 8 362. `--uebergang`: `uebergang.png`, die
  erste Linde der Allee aus 0,6 bis 1,6 D (D = 201 m, wo ihre Krone zum Impostor wird; Zeilen: alles voll, ohne Überblenden,
  mit), und die Schatten jeder Ansicht mit und ohne Werfer-Test: 0 Pixel anders in allen fünf (Weg 1; mit der Belichtung,
  die sich über die Bilder anpasst, unterscheiden sich schon zwei Aufnahmen hintereinander). Zuerst sprangen Stamm und
  Blätter zu früh oder die Krone vor ihnen (die Kugel, nach der render3d wählt, umfasst bei der Krone das Impostor): jetzt
  kommen alle Schwellen aus diesen Kugeln (RENDER3D.md, Impostoren).
- **Zellen mit Stufen** (`modeltool --zellen OUT --stufen`, `game_render3d::cells::CellLods`, `CellScene::set_lods`): die
  Stufen als weitere Netze der Zelle und `cells/X_Z.lod`; ohne `--stufen` wie vorher. Stilprobe in 128-m-Zellen, Dreiecke je
  Stufe: Zelle −1 0 86 464 → 21 910 → 10 344 → 5 350 → 3 232 → 2 670; −1 −1 31 150 → 12 266 → 3 890 → 2 560 → 340; Dateien
  zusammen 11,0 → 15,1 MB.
- **Texturen beim Nachladen** (`CellScene::set_bytes_per_update`, `reserve_textures`, `Renderer::reserve_textures`): höchstens
  so viele Bytes je Bild (eine Textur geht immer), die Arrays vorher in voller Größe statt mehrfach verdoppelt und kopiert.
  Flug über die Stilprobe (720 Bilder, 1080p, je Bild bis die GPU fertig ist; schlechtestes Bild mit Texturen nach dem
  ersten, zwei Läufe, der Rechner nebenbei benutzt): ohne beides 51,2 ms (ein Lauf gestört: 281 ms), nur reserviert 22,1 und
  11,4 ms, reserviert und 1,5 MB je Bild 15,6 und 5,8 ms, dazu Stufen und Überblenden 9,4 und 12,4 ms. Texturen auf der GPU
  268,4 → 202,7 MB (kein Platz aus dem Verdoppeln). Das schlechteste Bild ohne Begrenzung zeigte die große Zelle (86 464
  Dreiecke hoch): Netze einer Zelle verteilt das nicht.

**Bildrate am Markt** (`--szene markt.jfs --bench --vergleich`, 1920 × 1080, RTX 2070 SUPER, ms je Bild, Median über Runden):

| Ansicht | einzeln (vorher) | gruppen | + Werfer | + Überblenden + Werfer |
| --- | ---: | ---: | ---: | ---: |
| ruhige GPU (2 Runden): markt_hoch | 6,53 | 5,97 | | |
| markt_mittel | 4,74 | 4,54 | | |
| markt_auge | 4,47 | 4,54 | | |
| strasse_bahnhof | 6,33 | 5,74 | | |
| strasse_schloss | 5,48 | 4,99 | | |
| strasse_bruecke | 6,75 | 6,02 | | |
| unter Last (3 Runden, `--tex 1024`): markt_hoch | 8,29 | 7,73 | 7,86 | 8,12 |
| markt_mittel | 7,59 | 7,26 | 7,09 | 6,78 |
| markt_auge | 6,52 | 6,58 | 6,47 | 6,45 |
| strasse_bahnhof | 8,97 | 8,76 | 8,46 | 9,15 |
| strasse_schloss | 8,27 | 7,62 | 7,60 | 7,65 |
| strasse_bruecke | 10,26 | 9,54 | 8,90 | 9,55 |
| Summe aller 77 Ansichten | 552,6 | 542,9 | 538,3 | 540,9 |

Auf ruhiger GPU liegen schon vorher alle Hauptansichten über 144 Bildern je Sekunde (148 bis 224), gruppiert 166 bis 220; die
105 bis 165 aus Welle 3b waren unter Last gemessen. Unter Last (Browser und andere Programme auf der GPU, 33 %) streuen die
Runden um bis zu ±1 ms; die Wege wechseln sich je Runde ab, die Last trifft alle gleich. Gewinn: gruppiert 1,8 %, mit Werfer-Test
2,6 % über alle Ansichten; das Überblenden kostet bis 0,6 ms (Instanzen im Band werden zweimal gezeichnet).

**Pflanzen** (`--park --bench`, 3 Runden, unter Last; in Klammern der ruhigere erste Lauf):

| Ansicht | alles voll | Stufen bis nichts | Stufen, Impostoren | + Überblenden | + Werfer-Test |
| --- | ---: | ---: | ---: | ---: | ---: |
| allee | 9,53 (6,99) | 7,50 (5,91) | 7,77 (5,78) | 8,21 (5,99) | 8,33 (6,20) |
| park | 10,06 (7,29) | 8,32 (6,11) | 9,14 (6,36) | 9,15 (6,54) | 8,47 (5,88) |
| hoch | 9,60 (7,16) | 5,80 (4,25) | 7,35 (5,32) | 8,54 (5,78) | 8,34 (5,73) |
| fern | 5,68 (4,02) | 2,15 (1,61) | 3,67 (2,41) | 4,09 (2,47) | 3,95 (2,47) |
| nah | 9,79 (7,96) | 8,14 (5,61) | 8,59 (7,04) | 9,07 (7,21) | 9,06 (7,19) |

„Stufen bis nichts" lässt ferne Bäume verschwinden (fern: 2 sichtbar), der faire Vergleich ist voll gegen Impostoren: 10 bis
35 % weniger. Ein Impostor kostet im Fragment-Shader mehr als ein Mesh gleicher Fläche (acht Texturzugriffe, Verwerfen).

**Prüfungen**: `render3dtest --test all --validate` (ohne `window`: 1 661 Prüfungen, Validierung 0 Fehler), darin neu `fade`, `casters`, `impostor` (33), `celllods`;
`modeltool --test pflanzen` (82), `--test pflanzen --quick` (26); `cargo test -p jflib-geom` (simplify 9); `build_rs.py
check` (Regeln, Clippy); `gendoc --check`; `cargo check -p jflib` für Windows, Linux, wasm32, Android. **Prüfsummen**:
`modeltool --checksum` Zeilen 1 bis 3 unverändert (`ff9e060c8233c600`, `a374e8c1599a5e30`, `6db66cf49fd1d8e0`), neu Zeile
4 `modeltool pflanzen checksum=172f1bd1943cf7c7 results=1800701`, gleich unter Windows und Linux (WSL).

Offen: Wind (nicht gebaut); Impostoren billiger (drei Bilder statt vier, ein Atlas); Netze großer Zellen auf mehrere Bilder
verteilen; ob `--szene` den Werfer-Test als Vorgabe nimmt (Bilder gleich, 0,2 bis 0,6 ms in Häuseransichten); die Stadt
(4c) nutzt die Pflanzen und die Stufen der Zellen noch nicht.

## Welle 4a: Spielbar, Teil 1 (Stand 09.12.2026)

Zweig `claude/g2w4-spiel` (Basis 7c2477674: origin/main c5ead4bf1 mit dem Zweig der Schilder; am 09.12.2026 der Zweig von
Welle 4c, `claude/g2w4-stadt2`, hineingemergt und das Spiel auf Stadt 2 umgehängt), noch nicht nach main gemergt. Der erste
spielbare Teil von Spiel 2: [`apps/game2`](../apps/game2/README.md) (das Fenster) und `apps/game2/crates/game2_core` (die Logik
ohne GPU), dazu Inhalt in `apps/game2/content/spiel`. Kein Rust in `lib/`, kein Skript der Stilprobe oder der Stadt geändert
(die zweite Prüfsumme von modeltool bleibt `a374e8c1599a5e30`).

- **Der Aufbau wie Spiel 1.** Ein Takt (60 Hz) ist eine reine Funktion von Zustand und Eingabe (`Spiel::tick(&Eingabe)`): die
  Figur mit dem Character-Controller von `lib/physics` (1,5 m/s gehen, 4,5 laufen, Stufen bis 32 cm), die Kamera von `lib/game`
  (`Follow`, über der rechten Schulter, vor Wänden hereingezogen), die Tür, der Wagen, die Leute, das Benutzen (`lib/game`
  `Usable` und `pick` aus dem Blick der Kamera, Reichweite ab dem Kopf), die Geschichte (`lib/game` story: Geld in Pfennig,
  Inventar, Auftrag, Marken), der Dialog, die Meldungen. Die Prüfsummen sind unter Windows und Linux gleich (unten).
- **Die Welt** backt `apps/game2/tools/welt.py` beim Bauen mit modeltool (erzeugt, nicht eingecheckt): das Marktviertel von
  Stadt 2 (`../stadt/markt.jfs --zellen`: der Markt des Plans mit seinen Häusern, dem Rathaus, der Stilprobe an ihrer Ecke,
  dem Boden der vier Zellen -3,-1, -3,0, -2,-1, -2,0; 951 098 Dreiecke in 6 403 Instanzen, 211 Texturen BC7, 356 MB;
  `zellen checksum=1869372dc3dfe962`, zweimal gebacken dieselben Bytes; 3 min mit dem Release-Build von modeltool), die
  Werkstatt innen, die Figur in Ruhe und den Wagen als glTF. Das Spiel streamt die Zellen um die
  Figur oder den Wagen (`lib/game` Streamer, `game_render3d` CellScene; im Fenster im Hintergrund, in Skripten und Bildern in
  jedem Bild) und tickt erst, wenn die Zellen um den Fokus da sind. Ohne gebackene Welt spielt das Fenster einen Nachbau aus
  Kisten (dieselben Orte), so laufen die Tests überall.
- **Alle Orte aus einer Datei** (`content/spiel/orte.jfs`, eine Teilmenge von JFScript, die das Spiel selbst liest und die
  Skripte mit `import` lesen): der Start, der Bezug der Werkstatt in der Stadt (Raum, Flur, die Ladentür mit den Angeln und der
  Box ihrer Flügel), die Gasse neben ihr, der Platz des Wagens, die Leute, die Anker der Stadt, aus denen das gelesen ist.
  **Auf Stadt 2 (09.12.2026)**: der Bezug kommt aus dem Anker `werkstatt_tuer` der Stadt (die Mitte der Ladentür auf der
  Schwelle bei x = 4,15 im Bezug des Ladens, ihr Blick: Drehung 168,12 Grad; `ursprung [-278.285507, 0, 15.620166]`), die
  Anker `werkstatt_tuer`, `werkstatt_raum`, `haltestelle_244` und `rathaus_portal` stehen mit ihren Werten aus der README
  der Stadt in `orte.jfs`. Weil das Spiel die Datei ohne Interpreter liest, stehen dort Zahlen, keine Formeln; geprüft wird
  dreifach: `content/spiel/lage.jfs` baut die Stilprobe und das Rathaus wie die Stadt (`stadt_bau.bauen` nur mit ihnen,
  15 s), nimmt die Anker ungerundet und bricht ab, wenn `orte.jfs` den Bezug nicht auf 1e-5 hat, die genannten Anker nicht
  auf ihre Rundung, Start, Lindner und Wagen nicht mehr bei Haltestelle, Brunnen und Gasse stehen (mit den Zeilen, die in die
  Datei gehören); `welt.py` lässt es vor jedem Backen laufen und schreibt die Anker in `welt.txt`; `game2 --check` vergleicht
  sie (`welt`) und den Bezug mit den genannten Ankern (`daten`), dazu den Boden der Stadt unter Start, Leuten und Wagen (auf
  2 cm). Gesetzt: der **Start** an der Haltestelle „Markt" (1,6 m neben ihrem Schild, Blick zum Brunnen; der Start des Plans
  liegt am Bahnhof, x = -720, außerhalb der vier Zellen des Marktviertels), **Kutscher Lindner** am Marktbrunnen (4 m von
  seiner Mitte, zur Haltestelle), **Herr Hagedorn** vor dem Giebelhaus links der Werkstatt auf dem Gehweg, der **Wagen** in
  der **Hafnergasse** neben dem Eckhaus der Stilprobe, die Haube zum Markt (der Plan kennt keine Parkplätze; die Gasse ist
  die Straße gleich neben der Werkstatt, ohne Straßenbahn, und der Wagen fährt aus ihr geradeaus auf den Markt; 0,2 m
  westlich ihrer Mitte: links ragen die Stufen und Schaufenster der Läden gegenüber bis 0,33 m in die 4 m breite Gasse,
  rechts bleiben 1,3 m zum Aussteigen; 0,7 m weiter westlich schrammte er an ihnen entlang), die Grenzen des Bereichs von
  `markt.jfs`.
- **Die Tür öffnet sich.** Ihre Flügel bleiben in der gebackenen Zelle; das Spiel findet ihre Instanzen über die Box aus
  `orte.jfs` (Blätter, Glas, Sprossen, Schlagleiste, Griffe: jede Ecke ihres Netzes, an ihren Platz gesetzt, in der Box im
  Bezug des Hauses, die mit ihm gedreht ist) und dreht sie um ihre Angeln nach innen (88 Grad in 0,9 s). Ihre
  Dreiecke (1494 in Stadt 2) nimmt es aus der Kollision der Zelle: die Zelle wird aus den Rohdaten ihrer Datei ohne sie gebaut, mit den
  aktiven Kanten des Bäckers (über die ganze Szene; erst über `TriMesh::edge_flags` je Dreieck suchte das 55 s, jetzt 0,6 s).
  Die Flügel sind im Spiel zwei kinematische Kisten. Geschlossen hält die Tür die Figur auf; offen geht sie durch (licht 2,06 x
  2,18 m, die Kapsel 0,56 m breit, 1,80 hoch); sie schließt nicht, solange jemand in ihr steht. Weder modeltool noch `lib/`
  geändert.
- **Die Werkstatt innen** (`content/spiel/werkstatt.jfs`, neu): Dielen, Täfelung mit Leisten, Putz, eine geweißte Decke mit vier Balken, zwei
  Hängelampen aus grüner Emaille (im Spiel warme Punktlichter), die Werkbank des Uhrmachers mit Schubladenblock, Filz,
  Schraubstock, Drehstuhl, Glassturz über einem Uhrwerk, Lupe, Schraubenzieherständer und Werkzeugbrett (Zangen, Hammer, Feile),
  der Hocker, der Schubladenschrank (5 x 4 Schubladen mit Knöpfen und Schildchen: die Ersatzteile), das Regal mit fünf
  Kaminuhren, Kästchen und Dosen, die Standuhr, ein Regulator und zwei Wanduhren, das Pult mit Aufsatz, Papieren, dem
  aufgeschlagenen Kassenbuch und dem Tintenfass, ein Stuhl, die Ladentheke mit einer Vitrine voller Taschenuhren. 113 Teile,
  25 912 Dreiecke, die Passung 0 Befunde (501 Stücke; was gewollt ineinander steckt, sagen elf `model.allow` oben in der Datei).
  Das Spiel setzt das Modell mit dem Bezug aus `orte.jfs` in den Raum und findet Werkbank, Schubladen und Kassenbuch an den
  Namen ihrer Teile.
- **Die Figur** ist die der Stilprobe (auf der GPU gehäutet), mit Stehen, Gehen und Laufen als Schlüsselposen
  (`content/spiel/gang.jfs`, als Clips von `lib/anim`, nach der Geschwindigkeit überblendet, Gehen und Laufen in einer Phase, der
  tiefere Fuß auf dem Boden). Alle neun Schlüsselposen und die 26 Testposen gehen durch die Prüfung der Bewegung
  (`figur_gang.jfs`): 0 Befunde. Gefunden und behoben: beim Laufen bog der Unterarm 20 bis 24 Grad zur Seite (um x gebeugt statt
  um die Achse des Ellbogens; jetzt Scharnierbeugungen, in Euler-Winkel umgerechnet), das Knie bei 92 Grad hielt nur 68 % des
  Querschnitts (jetzt höchstens 78 Grad). Die Leute (Herr Hagedorn, Kutscher Lindner) sind dieselbe Figur mit Westen in
  eigenen Farben. Nach der Durchsicht der Bilder (09.12.2026): im Stehen hielt die Figur die Arme steif vom Körper (17 Grad
  von der Senkrechten, nah an der A-Pose der Ruhe mit 32); jetzt hängen sie im Stehen bei 6 bis 7 Grad, beim Gehen bei 11
  (beim Laufen 18); die Prüfung der Bewegung bleibt bei 0 Befunden.
- **Die hellen Flecken an den Wänden der Werkstatt** waren die Stellen des Putzes der Stilprobe, an denen die Farbe
  abgeplatzt ist (`texgen.rs`, `plaster`: der hellere Kalk darunter, eine Delle mit dunklem Rand; beim Samen 13 je Kachel
  von 2 m eine Stelle, darum an jeder Wand in derselben Höhe; `wear` verschiebt nur die Schwelle). Erst im Ton des Anstrichs
  (`color2`) und mit flacherem Relief blieben Dellen mit dunklem Rand im Streiflicht der Lampen; jetzt hat der Putz der
  Werkstatt den Samen 5, der keine solche Stelle hat (die Samen 1 bis 60 je Kachel gezählt: 31 ohne), kaum Verwitterung
  (`wear: 0.1`) und für alle Fälle den Kalk im Ton des Anstrichs; die Decke (Samen 21) hatte keine. modeltool ist nicht
  geändert (die Stilprobe nutzt denselben Putz).
- **Geschichte**: Herr Hagedorn von der Darlehenskasse (der Dialog über die 1200 Mark Schulden, Raten zu 20 Mark), Kutscher
  Lindner mit seiner Taschenuhr (der Auftrag: öffnen an der Werkbank, eine Zugfeder aus dem Schubladenschrank, einsetzen,
  zurückbringen: 3,50 Mark), das Kassenbuch des Onkels; Geld als „12,00 M“, ein Inventar (Schlüssel, Uhr, Feder). Was ein Ding
  der Werkstatt tut, steht in `geschichte/benutzen.txt` (`use DING if BEDINGUNG do WIRKUNGEN say "TEXT"`, die Sprache von
  `lib/game`). Speichern und Laden mit `lib/game` save (511 Bytes; ein Spielstand wird über das laufende Spiel gelegt).
- **Der Wagen** der Stilprobe auf dem Fahrzeug von `lib/physics` (das Testauto mit den Rädern des Modells: 0,43 m, Achsen bei
  ±1,45 m), in der Hafnergasse; einsteigen, eine Automatik (hoch über 1700, runter unter 800 U/min), S bremst und fährt im Stand rückwärts, die
  Handbremse, aussteigen nur im Stand (auf der Fahrerseite, sonst links). Die Kamera folgt hinter ihm. Die Figur ist im Wagen
  verborgen.
- **Fenster**: Startmenü, HUD (Geld, Taschen, Auftrag, Hinweis, Meldung, im Wagen Geschwindigkeit und Gang), der Dialog unten
  (Weiter mit E, Antworten als Knöpfe und mit 1 bis 9), Pause (Weiterspielen, Speichern, Laden, Hauptmenü, Beenden). Kamera mit
  den Pfeiltasten oder der rechten Maustaste: nie ein Pointer-Lock, in keinem Lauf. Deutsch, Englisch als zweite Sprache (87
  Texte in `src/locales/ui.tsv`, `--lang en`; `build_rs.py i18n game2`: 0 Fehler).

**Tests** (Stand 09.12.2026, auf Stadt 2). `game2 --check` (Windows, mit der gebackenen Welt): `daten` 47, `gang` 1100,
`spiel` 20, `speichern` 53, `welt` 27, `menu` 466, `bild` 3 Prüfungen (1716), alle bestanden. Das gespielte Skript
(`game2_core/ablauf.rs`: von der Haltestelle zu Lindner am Brunnen, über den Markt zur Tür, Werkbank, Schubladen, Werkbank,
Kassenbuch, zurück zu Lindner, Hagedorn, über den Gehweg in die Hafnergasse zum Wagen, aus ihr hinaus auf den Markt, ein
Stück zurück, aussteigen) läuft im Nachbau und in der gebackenen Welt bis zum Ende (dort 105 s Spielzeit, der Wagen fuhr
28,6 m). Prüfsummen `game2 --sums`: `nachbau=57b7e7a1155260b0 values=2439`, `welt=c5e12138af19fd34 values=2441`, **gleich
unter Windows und Linux (WSL)** (die zweite mit der gebackenen Welt dieses Standes: `zellen checksum=1869372dc3dfe962`; zusammengeführt mit Welle 4b, mit den
Bäumen und den neuen Namen der Läden, `zellen checksum=ca453d552fede374` und beide Summen gleich; dafür nimmt
`content/spiel/importe.txt` auch `../pflanzen`, weil `lage.jfs` die Stadt baut).
Fenster (headless): `start.uis`, `dialog.uis`, `werkstatt.uis`, `auto.uis`, `englisch.uis`; `build_rs.py test game2` unter
Windows 6 von 6 (79 s) und unter Linux 6 von 6 (154 s, llvmpipe, die gebackene Welt über einen Link). modeltool: `werkstatt_passung.uis` (Passung mit Prüfbogen),
`figur_gang.uis` (Bewegung mit Prüfbogen); `build_rs.py test modeltool` unter Windows 16 von 16 (212 s); `modeltool --checksum`: die drei Zeilen unverändert
(`ff9e060c8233c600`, die Stilprobe `a374e8c1599a5e30`, die Stadt `4aaed9edfec7f29c` wie in Welle 4c). (Vorher auf Stadt 1:
`nachbau=cc61d7185d4c1ebf`, `welt=56f5f3172fcb0d30`.)

**Messung auf Stadt 2** (09.12.2026, dieselbe Messung, die CPU zu 63 % belegt): auf dem Markt bei Lindner 4,30 ms im Median
(233 Bilder/s), 95. Perzentil 4,58 ms; in der Werkstatt 5,66 / 6,17 ms (177); hinter dem Wagen auf dem Markt 4,53 / 4,79 ms
(221); 6 742 Instanzen. Beide Werte halten jetzt 144 Bilder/s (das Marktviertel von Stadt 2 hat 6 403 Instanzen statt
8 520). Vorher, auf Stadt 1 (`game2 --bench`, Release, 1920 x 1080, Klasse High mit allem von `Quality`, Morgen, 240 Bilder
nach 60, die Zeit der GPU aus den Zeitstempeln; RTX 2070 SUPER, die CPU zu 74 % belegt von anderen Sitzungen): hinter der Figur auf dem Markt
6,54 ms im Median (153 Bilder/s), 95. Perzentil 8,29 ms; in der Werkstatt 5,91 / 7,43 ms (169); hinter dem Wagen auf dem Platz
6,62 / 7,78 ms (151). Der Median hält das Ziel von 144 Bildern/s, das 95. Perzentil nicht ganz. Gezeichnet werden immer alle
8859 Instanzen (die Zellen fassen nichts zusammen, keine Detailstufen; in der Werkstatt verdeckt die Hi-Z das Viertel, die
Kaskaden der Schatten nicht): das Feld der Welle 4b. Die Iris Xe war nicht erreichbar (keine entfernten Rechner in diesem Lauf).
Laden: die vier Zellen mit Kollision in 3,3 bis 3,7 s (Entwicklungs-Build), offscreen alle gezeigt nach 2,5 s; die Kollision
der Zelle mit der Tür ohne die Flügel 0,6 s.

**Bilder** auf Stadt 2 (09.12.2026) in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w4-spiel\neu\` (offscreen, 1920 x 1080,
je Morgen und Abend: dieselben Ansichten wie unten, dazu `markt_rathaus` (die Figur und Lindner am Brunnen, dahinter das
Rathaus mit seiner Laube) und `werkstatt_tuer_vom_markt` (die offene Tür mit der Figur von 9 m vor dem Haus); `neu\fenster\`
die Bilder der Skripte des Fensters). Vorher, auf Stadt 1: `bilder\` (offscreen, 1920 x 1080, je Morgen und Abend:
`markt_lindner` und `markt_hagedorn` in der dritten Person, `tuer_offen` (die Flügel nach innen, die Werkstatt dahinter),
`werkstatt_hinter_der_figur`, `werkbank_figur`, `werkstatt_vom_flur`, `werkstatt_ecke`, `werkstatt_pult`, `auto_fahrt`),
`fenster\` (das Fenster headless mit HUD, 1280 x 720: `start`, `dialog_zeile`, `dialog_antworten`, `auftrag`, `tuer_offen`,
`drinnen`, `werkbank`, `werkbank_abend`, `auto_fahrt`, `auto_fahrt_abend`, `englisch`).

**Entschieden, solange der Nutzer nichts anderes sagt**: die Kamera über der rechten Schulter (0,42 m neben dem Kopf; sonst
verdeckt die Figur genau das, was sie ansieht); Benutzen über den Blick der Kamera (`lib/game` pick), Reichweite 2,2 m ab dem
Kopf; keine Maussteuerung mit Pointer-Lock (rechte Maustaste halten oder Pfeiltasten), damit kein Lauf die Maus nimmt; S bremst
und fährt im Stand rückwärts; die Figur verschwindet im Wagen (eine sitzende Pose mit Prüfung der Passung im Wagen fehlt); die
Leute stehen (Wege und Tagesablauf: Welle 5); die Zellen werden im Fenster im Hintergrund geladen, in Skripten und Bildern in
jedem Bild bis alles da ist (ein Skript zeichnet nur für seine Bilder, seine Uhr ist virtuell); kein Klang (Welle 5). Die
Werkstatt ist ein Modell neben dem Viertel (glTF, an den Bezug des Hauses gesetzt), nicht in den Zellen: so bleibt der Bäcker,
wie er ist; in der großen Welt mit vielen Innenräumen gehören Innenräume in die Zellen (mit Detailstufen von Welle 4b).

**Für Welle 4c** (auf Stadt 2 gefunden, nichts in `content/stadt` geändert): die Anker der Haltestellen haben y = 0,0
(`stadt_bau.jfs`: `at: [st.sign[0], 0.0, st.sign[1]]`), die README sagt „die Höhe des Bodens dort" (am Schild der Haltestelle
„Markt" liegt das Pflaster bei -0,15); `--zellen` druckt die Ausgabe des Skripts nicht, die Zeilen „Anker ..." von
`markt.jfs` sieht man beim Backen nicht (darum `lage.jfs`); der Kopf von `stadt.jfs` nennt `stadt_zellen.py`, das es im
Repo nicht gibt; die Läden an der Westseite der Hafnergasse ragen mit Stufen und Schaufenstern bis 0,33 m in die Gasse (für
einen Parkplatz dort zählt die freie Breite, 3,6 m in 15 cm Höhe); der Plan nennt die Werkstatt „Uhrmacherei Haberland" (der
Onkel hat im Spiel noch keinen Namen).

**Offen**: die Stadt zwischen Bahnhof und Markt im Spiel (jeder Lauf von `stadt.jfs` backt seine Zellen in ein eigenes
`world.pack` mit eigenen Materialien und Texturen; das Spiel streamt aus einem: es braucht ein Zusammenführen der Packs oder
`--zellen` in ein bestehendes Pack); der Name des Kutschers (der Plan hat ein Geschäft „Eisenwaren Lindner"); die Figur im Wagen; Türen des Wagens und das Lenkrad bewegen sich nicht; das Gefühl beim Gehen, Laufen und Fahren
prüft der Nutzer von Hand; Hinweise im Bild statt nur unten (ein Umriss am Ding, S10); die Texte der Geschichte stehen in Dateien,
`build_rs.py i18n` zählt sie darum als „unused“ (keine Fehler); `cargo test` von `game2_core` linkt unter Windows nicht
(`__CxxFrameHandler3` über `lib/plat`), die Prüfungen laufen darum wie bei Spiel 1 als Gruppen von `game2 --check`.

**Wünsche an JFScript** (gesammelt, nichts gebaut): eine festgelegte Teilmenge „nur Daten“ (`let NAME = Wert`), die ein
Programm ohne Interpreter lesen darf (`orte.jfs` und `gang.jfs` nutzen sie schon; ein Name dafür und eine Prüfung im Compiler,
dass eine Datei sie einhält); ein Typ für Drehungen (Quaternion oder Achse und Winkel mit `euler()`), damit Posen Gelenke um ihre
eigenen Achsen beugen können, ohne die Euler-Winkel draußen auszurechnen (die Ellbogen in `gang.jfs`); `json.encode(wert)`, damit
modeltool beim Backen Daten für ein Spiel schreiben kann.

## Welle 4c: Stadt 2 aus dem Plan (Stand 09.12.2026)

Zweig `claude/g2w4-stadt2` (Basis 7c2477674: origin/main c5ead4bf1 mit GameCAD und der Zweig der Schilder), noch nicht
gemergt. Die Entscheidung des Nutzers vom 08.12.2026: Stadt 2 wird direkt aus GameCADs Plan „Entwurf 2“ gebaut (der Plan ist
die eine Wahrheit für die Lage; GC6), der Markt zieht auf den Markt des Plans, das Gelände (GC5) kommt später: bis dahin ist
die Stadt flach, der Fluss in ein Bett in ihr geschnitten. [GAMECAD.md, „Stand GC6“](GAMECAD.md) beschreibt die Seite von
GameCAD, [die README der Stadt](../apps/game2/content/stadt/README.md) die Module.

- **Die Anbindung (GC6).** Die Module der Stadt lesen GameCADs Export (`apps/game2/content/stadt/citymap.jfs`) statt
  `plan_markt.jfs`. GameCAD leitet dazu ab, was die Grammatik braucht: je Parzelle die Bauplätze ihrer Häuser (Rechtecke an
  der Front, an Biegungen schmaler, über 14,5 m geteilt, mit Nachbarn und Ecken) und die Hausnummern; je Zelle von 128 m den
  Boden nach Art, Bordsteine und Ufer; die Masten der Straßenbahn, die Schilder der Haltestellen, Bäume. Nutzung, Geschosse,
  Bauweise, Dach und Namen der Parzellen setzt die Grammatik, den Rest würfelt sie aus der Nummer der Parzelle (die in
  GameCAD fest bleibt). Häuser ab 4,5 m (vorher 5,4: schmale Bauplätze an Biegungen; ein schmaler Giebel hat dann ein
  Fenster ohne Mittelständer; eine schmale Werkstatt wird ein Laden mit ihrem Schild). Wo zwei Bauplätze an einer Biegung
  unter einem Winkel aneinanderstoßen, rücken die Häuser ein, bis ihre Traufen frei sind; dazwischen ein Zwickel aus Putz bis
  unter die niedrigere Traufe.
- **Der Markt auf dem Plan.** Der Markt des Entwurfs (130 x 65 m, elf Ecken) mit 2,5 m Gehweg vor den Häusern und dem
  Pflaster tiefer in der Mitte, auf das Hohe Straße und Brückenstraße münden; die Straßenbahn quer über ihn mit der
  Haltestelle „Markt“ und Masten auf dem Pflaster; Brunnen, Denkmal, Laternen, Bänke, Litfaßsäule aus den Punkten des Plans;
  die Läden des Plans mit ihren Namen (Apotheke am Markt, Bäckerei Kranz, Tuchhandlung Brandt ...) und das Gasthaus „Zum
  Goldenen Hirsch“. **Die Stilprobe** steht an der Ecke der Südseite zur Hafnergasse (im Plan dafür der Sonderbau der
  Werkstatt 27,4 x 10 m, die Gasse an der Seite des Eckhauses): Eckhaus, Giebelhaus, die Werkstatt des Großonkels mit dem
  leeren Raum hinter der Tür (7,2 x 6,5 x 2,75 m, für Welle 4a), zweites Giebelhaus. Die Anker, die das Spiel braucht
  (Tür und Raum der Werkstatt, Portal und Halle des Rathauses, Gaststube, Offizin, Haltestellen, Türen der Sonderbauten),
  stehen mit Namen in der README; Parkplätze kennt der Plan noch nicht.
- **Einzelstücke im Stil 1** (`einzelstueck.jfs --param art=...` zeigt und prüft jedes allein): das **Rathaus** am Markt
  (eine Laube aus sechs Bögen, dahinter die Halle mit dem Portal, der Ratssaal mit hohen Fenstern und Verdachungen, ein
  Walmdach mit Gauben, ein Dachreiter mit zwei Uhren, Glocke, Haube, Knauf und Fahne); die **Stadtkirche St. Martin**
  (Westturm mit Portal, Uhren, Glockenstube mit Schallbrettern und achteckigem Helm, das Schiff mit Strebepfeilern und
  Spitzbogenfenstern mit Maßwerk, das Südportal zum Kirchplatz, der Chor mit Achteckschluss); der **Bahnhof** um 1890
  (Halle mit drei Bogentüren und Bogenfenster, Uhr im Giebel, zwei Flügel aus Backstein, zum Bahnsteig drei Türen, das
  Bahnsteigdach auf gusseisernen Säulen, die Kante aus Granit, zwei Gleise mit Schwellen im Schotter entlang der Bahn des
  Plans); die **Kalmemühle** am Mühlgraben (Fachwerk über Quadern, Tor und Tür, das Wasserrad mit Kränzen, Speichen,
  Schaufeln und Welle im Graben); die **Brücken** (die Alte Brücke über die Kalme mit Segmentbögen auf Pfeilern mit
  Wellenbrechern, Brüstungen, Fahrbahn mit Bordsteinen und den Schienen der Straßenbahn; der Steg des Mühlwegs aus Stein;
  zwei Holzstege über den Mühlgraben); ein **Denkmal**. Der **Fluss** liegt 2 m unter der Stadt in seinem Bett aus Steinen
  zwischen Ufermauern mit einer Kante aus Sandstein, der Uferweg daneben. Jedes Einzelstück: 0 Befunde der Passung, Türen
  mit lichter Höhe (fs.tuer), Stufen, nichts schwebt.
- **Innenräume aus Modulen** (`innen.jfs`): Dielen, Decken mit Balken, Täfelung, Putz, Tische, Stühle, Bänke, Theke, Regale
  mit Waren, Fässer, Kachelofen, Schubladenschrank, Lampen, Treppe; damit die **Halle des Rathauses** (Unterzug auf zwei
  Pfosten, langer Tisch mit Bänken, Ofen, Uhr), die **Gaststube** des „Goldenen Hirsch“ (Theke, Fässer, Tisch mit Stühlen,
  Ofen, Lampen) und die **Offizin der Apotheke** (Ladentisch, Regal mit Flaschen, Schubladenschrank) hinter ihren Türen (im
  Erdgeschoss des Hauses der Grammatik ausgeschnitten, das Dunkel hinter Fenstern und Türen entfernt; hinter dem Flur der
  Tür eine Stufe auf den Sockel).
- **Bäume**: aus den Punkten des Plans und in Parks, Gärten und auf dem Friedhof verstreut, alle durch eine Funktion
  (`stadt_bau.baum`, ein Platzhalter aus Stamm und Krone) zum Tausch gegen die Modelle von Welle 4b.
- **Die ganze Stadt** (`stadt.jfs`): ein Block von Zellen je Lauf (die ganze Stadt sind mehr Dreiecke, als ein Lauf von
  modeltool machen darf), jedes Haus in der Zelle der Mitte seiner Front; Budgets je Zelle 3,5 Millionen Dreiecke und 400
  Instanzen; die Passung prüft jeden Lauf. Gemessen (09.12.2026, Release-Build, je
  Zelle ein Lauf mit Passung, Windows, RTX 2070 Super): 66 Zellen (11 x 6, -7,-4 bis 3,1), 905 Häuser (901 der
  Grammatik, 4 der Stilprobe), 496 Zwickel, 22,7 Millionen Dreiecke, 2 296 Instanzen; die 17 dichten Zellen im Mittel 1,27
  Millionen Dreiecke, die dichteste (-4,-1: die Gassen westlich des Markts) 1,99 Millionen (Budget 3,5), höchstens 146
  Instanzen (-2,0; Budget 400); ein Lauf je dichter Zelle 50 bis 160 s (im Mittel 91 s), alle 66 nacheinander 33 min. Die
  Passung: 0 Befunde in jeder Zelle. Gebacken (`--zellen`, Texturen 64 Texel, ohne BC7): die Zelle des Markts West (-3,-1)
  126,6 MB, Ost (-2,-1) 101,4 MB, die dichteste gebackene (-2,0) 158,2 MB, das Bahnhofsviertel (-6,0) 74,9 MB, rund 85
  Byte je Dreieck mit dem Netz der Kollision; die Texturen 17 bis 19 MB je Lauf. Zwei dichte Zellen in einem Lauf sind
  schon mehr als 24 Millionen Dreiecke mit Zwischenständen (die Grenze eines Laufs): die Stadt wird Zelle für Zelle gebaut.
  Die 18 Bauplätze des Weilers im Südosten (8 Parzellen, nicht abgeleitet) liegen außerhalb der Zellen der Stadt und
  bleiben ungebaut.
- **Die kleine Szene** (`markt.jfs`, die Gruppe `stadt` und die dritte Prüfsumme): der Boden der vier Zellen um den Markt,
  die Häuser am Markt, das Rathaus, die Räume, die Straßenbahn. 29 Häuser (4 der Stilprobe), 9 Zwickel, 6 Möbel, 951 000
  Dreiecke in 6 403 Instanzen, 0 Befunde der Passung.

Tests: `gamecad --check` 218 von 218 (Windows und Linux: `test gamecad --target win/linux`, 8 von 8
Skripten); `modeltool --test stadt` 73 von 73 (Windows), `test modeltool --target linux` 14 von 14 Skripten;
`modeltool --checksum`: Zeile 1 und 2 unverändert (`ff9e060c8233c600 results=234941`, `a374e8c1599a5e30
results=6593730`), die dritte neu `modeltool stadt checksum=4aaed9edfec7f29c results=16163379`, gleich unter Windows und
Linux (vorher `6db66cf49fd1d8e0 results=20706004`: das Marktviertel ist jetzt das des Plans, mit Rathaus, Räumen und
Denkmal, statt des Viertels aus `plan_markt.jfs`); jede der 66 Zellen und jedes Einzelstück mit 0 Befunden;
`python build_rs.py check` (Lint und Clippy) grün.

Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w4-stadt2\`: `plan/` (der Plan: die Stadt, der Markt, die Ecke der
Stilprobe, die vier Zellen um den Markt), `stadt/zelle_I_K/` (je Zelle der Ausschnitt des Plans `plan.png` neben der
gebauten Zelle senkrecht von oben `oben_*.png` und schräg, morgens und abends: -3,-1 und -2,-1 der Markt, -4,-1 die Gassen,
-6,0 der Bahnhof), `markt/` (der Markt in Augenhöhe, von oben, die Werkstatt, die Hafnergasse, Brunnen, Haltestelle, die
drei Räume), `einzel_*/` (Rathaus, Kirche, Bahnhof, Mühle, Brücke: vorn, schräg, fern, an der Tür).

Offen: das Schloss (sein Platz bleibt frei; mit GC5 und dem Hügel), Lateinschule, Post und Tore als
Einzelstücke; das Gelände (GC5); Parkplätze (GameCAD kennt keine Punkte dafür); die Bäume als Platzhalter (Welle 4b); sechs
Bäume des Plans auf schmalen Gehwegen vor Häusern (bei z = -70 zwischen x = -695 und -515) sind im Plan zu verschieben;
gebackene Zellen um 100 bis 160 MB (Detailstufen, geteilte Netze gleicher Häuser); die Halle des Rathauses ist noch karg;
der Weiler im Südosten.

### Welle 4c, Nachtrag: die Pflanzen von Welle 4b in der Stadt (09.12.2026)

Der Zweig von Welle 4b (`claude/g2w4-gruen`) ist in `claude/g2w4-stadt2` zusammengeführt; `stadt_bau.baum` baut jetzt
ihre Bäume (`../pflanzen`, in `importe.txt` freigegeben; das eingebaute modeltool lädt sie über `pflanzen::loader`).

- **Welche Art wohin**: an Straßen, auf Plätzen und in Parks Linde, Rosskastanie oder Platane nach der Nummer des Baums, auf
  dem Friedhof Linden und Kastanien, in Gärten und Höfen Äpfel und Birnen; Büsche und Hecken keine (der Plan hat keine).
  Gebaut: 376 Bäume, 93 Linden, 74 Kastanien, 56 Platanen, 108 Äpfel, 45 Birnen (Punkte des Plans 33, Parks 143,
  Friedhof 57, Gärten 143).
- **Wie groß**: der Platz um den Stamm (bis zu den Bauplätzen der Häuser mit 1,4 m für Vorsprünge, Traufen und Rinnen, den
  Sonderbauten, dem Fahrdraht, den Auslegern der Masten, Laternen, Säulen, Brunnen, Denkmälern, Schildern der Haltestellen,
  drei Viertel des Abstands zum nächsten Baum) gegen die Krone aus `pf.masse` (8 % Rand): ausgewachsen oder kleiner bis 55 %
  (Obstbäume 60 %), im Mittel 92 %; der Stamm mit Wurzelanlauf frei von Bordsteinen und Ufern.
- **Samen**: aus der Nummer des Baums, aber nur Samen, deren Baum allein die Passung ohne Befund besteht (1 bis 16 je Art
  geprüft; bei Platane 3 und Apfel 6, 13, 15 schweben Blattkarten Millimeter vor dem Laub oder stecken im Stamm, ebenso bei
  manchen großen Samen; das ist eine Sache von `pflanzen/baum.jfs`, dort nicht geändert).
- **GameCAD** verstreut Bäume weiter (Park 16 m, Friedhof 11 m, Gärten 9 m), nicht auf Sonderbauten und nicht neben Bäumen des
  Plans; die Straßenbahn bekommt Masten auf Brücken (auf ihrem Gehweg, 1 m innen an der Brüstung), die Alte Brücke einen in
  der Mitte (vorher spannte der Draht 70 m frei).
- **Nicht gebaut** (14, im Plan zu verschieben): die Allee des Plans bei z = -70 zwischen x = -715 und -475 (Bäume 227 bis
  239: elf stehen 1 bis 2,5 m vor Häusern, 230 und 238 auf der Fahrbahn, 234 0,24 m vom Bordstein) und ein Parkbaum am Schloss
  (456,75, -339,51).
- **Gemessen** (alle 66 Zellen, je ein Lauf mit Passung): 0 Befunde in jeder Zelle; 32,0 Millionen Dreiecke (ohne echte
  Bäume 22,7), 1 999 Instanzen; die Zellen mit Park 0,8 bis 1,3 Millionen, der Friedhof 1,65 Millionen; die dichteste Zelle
  weiter -4,-1 (1,99 Millionen); alle Zellen nacheinander 32 min. `modeltool --checksum`: Zeilen 1, 2 und 4 unverändert
  (`ff9e060c8233c600`, `a374e8c1599a5e30`, `pflanzen 172f1bd1943cf7c7`), die dritte jetzt `modeltool stadt
  checksum=9303df700f75a9ab results=16163379` (das Marktviertel lädt die Pflanzen und legt ihre Materialien fest; auf dem
  Markt selbst stehen keine Bäume).
- **Bilder** in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w4-stadt2\baeume\` (der Markt zum Kirchplatz, der Kirchplatz
  von oben, der Uferweg, die Obstwiese, der Park, die Alte Brücke mit der Straßenbahn, die Zelle -3,-1 schräg) und
  `einzel_bridge2\` (die Brücke allein: von der Seite, schräg, über die Fahrbahn).
- **Aufgefallen bei 4b**: `modeltool --szene` mit Stufen (der neue Weg) bricht bei der Zelle -3,-1 ab („set_lods: ... thresholds
  ... falling“: die Abstände der Stufen einer Gruppe steigen wieder); mit `--einzeln` geht es.


## Welle 4b, Nachbesserung: jeder Samen, Stufen in dichten Zellen, Größe, Namen der Läden (Stand 09.12.2026)

Zweig `claude/g2w4-gruen` (darin `claude/g2w4-stadt2` bis b74514199, vorgespult), noch nicht gemergt. Was Welle 4c beim
Einsetzen der Pflanzen fand, und die leeren Tafeln in Stadt 2. Bilder in `Documents\JFLib-wip-archiv\g2w4-gruen\nachbessern\`.

- **Jeder Samen besteht die Passung**: Platane 3, Apfel 6, 13, 15 und große Samen (Linde 3829108726, Kastanie 2436572950,
  Platane 2917241871) fielen durch. Ursache: Die Blattkarten saßen auf dem Ellipsoid der Box ihres Ballens, ihre Länge in
  ihrer Fläche zufällig gedreht; wo ein Ballen eingedellt war, schwebte eine Karte 8 bis 122 mm davor, und Karten tiefer
  Ballen steckten 6 bis 76 mm im Kopf des Stamms (der Stamm reicht 15 % über den Ansatz der Äste). Jetzt steht jede Karte auf
  dem nächsten Punkt der wirklichen Oberfläche ihres Ballens (neu: `geom::Mesh::closest_points`, im Skript `m.closest(punkte)`),
  ihre Länge entlang der Normale dort (bis 19 Grad gekippt), ein Drittel darin; Karten und Früchte, die den Stamm träfen,
  entfallen. Alle Bäume ändern sich dabei etwas (der Zufall wird anders gezogen), Form und Größe nicht.
  `modeltool --test pflanzen` prüft jede Art über die Samen 1 bis 8, zwei große und die alten Fehlerfälle (67 Pflanzen, im
  Debug-Build etwa 5 min); `--test pflanzen_samen` (nur mit Namen) 64 kleine und 16 große Samen je Art und die Fehlerfälle:
  487 Pflanzen, 3 249 Prüfungen, 0 fehlgeschlagen (13 min im Release-Build). Die Liste `stadt_bau.SAMEN` ist weg: der
  Samen eines Baums ist seine Nummer.
- **`--szene` auf Zelle -3,-1**: Eine Gruppe hatte zwei Stufen, deren Fehler sich in der 16. Stelle unterschieden
  (0,18704352825254286 und ...367); ihre Schwellen fielen in f64, waren in f32 aber gleich, und `set_lods` nimmt gleiche
  Schwellen nicht. (Die Zeile der Stufen nannte den größten Fehler je Stufe, das las sich wie Abstände 22, 160, 18 m; sie
  sagt jetzt „Fehler bis".) `gruppen::push_level` hält die Schwellen einer Kette 5 % auseinander (eine, die das nicht ist,
  ersetzt die letzte, wenn sie weniger Dreiecke hat, sonst entfällt sie), `gruppen::chain_ok` prüft eine Kette wie
  `set_lods`, vorher. Für `--szene`, `--zellen --stufen` und `--park`. `modeltool --test stufen` (`tests/stufen.uis`, nur
  mit Namen): der Fall von oben, jede Gruppe des Marktviertels und der Zelle -3,-1, jede Kette der Teile des Markts.
- **Größe der Bäume**: `pf.baum(art, samen, groesse)` und `pf.masse(art, groesse)` verkleinern einen Baum gleichmäßig um den
  Fuß (was sich berührt, berührt sich weiter); `stadt_bau.baum` nimmt das statt `m.scale`. Ein junger Baum mit anderen
  Verhältnissen (dünnerer Stamm, weniger Ballen) wäre mehr: nicht gebaut.
- **Namen der Läden**: Ein Laden ohne Namen im Plan nahm den nächsten freien von 16 Namen, eine Werkstatt von 6, in der
  Reihenfolge des Laufs; in dichten Zellen gingen sie aus und die Tafel blieb leer (Kirchgasse am Markt). Jetzt: ein Gewerbe
  nach den Waren im Schaufenster (Läden) oder aus den Werkstätten, dazu einer von 97 erfundenen, häufigen Familiennamen der
  Zeit (ohne Lindner und Haberland), aus der Nummer des Bauplatzes; `stadt_bau.bauen` vergibt sie für die ganze Stadt in der
  Reihenfolge des Plans, so heißt ein Haus gleich, welcher Block auch gebaut wird, und kein Name kommt zweimal vor. Die Namen
  des Plans gehen vor. Ohne Namen keine Tafel; `schild.bauen` bricht ab, wenn ein Schild keinen Text hat. In der Stadt: 306
  Geschäfte, 216 Läden und 90 Werkstätten, 6 mit Namen aus dem Plan (Apotheke am Markt, Gasthaus Zum Goldenen Hirsch, Gasthaus
  zur Brücke, Hotel Bahnhof, Buchhandlung Röder, Uhren und Schmuck Pohl), 300 aus Gewerbe und Familie; keiner ohne Namen,
  kein Name doppelt (ohne die Vergabe in der Reihenfolge des Plans, nur aus der Nummer, waren es 18 doppelte). Die Würfe der
  Häuser bleiben, wie sie waren: nur Name und Waren ändern sich. `stadt.jfs` nennt die Geschäfte seines Blocks.
- **Die ganze Stadt** (66 Zellen, je ein Lauf mit Passung, Release-Build, Windows): 0 Befunde in jeder Zelle; 905 Häuser,
  376 Bäume, 34,4 Millionen Dreiecke (die Summe der Läufe mit dem Boden der Nachbarzellen); der längste Lauf 122 s, alle
  nacheinander 32 min.
- **Prüfsummen**: Zeilen 1 und 2 unverändert (`ff9e060c8233c600`, `a374e8c1599a5e30`), 3 `modeltool stadt
  checksum=16240daf95fca299 results=16091300` (die Namen, die Waren, die Bäume des Markts), 4 `modeltool pflanzen
  checksum=b73aff3fcc49c53f results=1800701` (die Karten), gleich unter Windows und Linux (WSL).
- **Bilder**: `samen_ART_SAMEN.png` (je fehlender Samen: vorher | nachher, nah an der Stelle des Befunds),
  `vorher_ART_SAMEN\pruefbogen_1.png` (der Prüfbogen des Befunds vorher), `nachher_ART_SAMEN.txt` (0 Befunde),
  `zelle_-3_-1\` (`--szene`, gruppiert mit Stufen: schräg und von oben, morgens und abends), `zelle_-2_-1\markt_kirchplatz_morgen.png`
  (die Kirchgasse am Markt: die vorher leeren Tafeln mit Namen), `markt\` (Marktviertel, `--szene`).

## Nach Welle 4: Spiel (Stand 09.12.2026)

Zweig `claude/g2w5-spiel` (Basis af1548c4b), noch nicht gemergt. Die Antworten S13 bis S15 für das Spiel: Namen, Schulterkamera,
die Figur am Steuer, die Bildzeit. Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w5-spiel\` (`kamera\`, `fahrer\`,
`bildrate\`). Kein Rust in `lib/`, kein Skript der Stilprobe, der Stadt oder der Pflanzen geändert.

- **Namen (S13).** Der Großonkel heißt Haberland: Hagedorn begrüßt einen als „Großneffe des alten Haberland“, das Kassenbuch
  ist „Onkel Haberlands Kassenbuch“, Kutscher Lindner fragt nach dem neuen Uhrmacher „in Haberlands Werkstatt“ (Deutsch und
  Englisch); der Kutscher bleibt Lindner. Ein Spielstand speichert im Gespräch nur dessen Stelle; beim Laden kommen Zeile und
  Antworten jetzt aus dem Dialog, wie das Spiel ihn hat, nicht aus dem Spielstand: ein alter Spielstand zeigt die neuen Namen.
- **Schulterkamera (S14)** (`game2_core/kamera.rs`). Der Blick geht durch einen Drehpunkt 0,45 m rechts vom Kopf und 8 cm
  über ihm, das Auge 2,1 m dahinter (das Mausrad: 1 bis 4,5 m), leicht von oben (−0,1 rad): die Figur steht rund 12 Grad
  links der Bildmitte. Rechte Maustaste gehalten (nie ein Pointer-Lock, der Zeiger bleibt frei), Pfeiltasten oder der rechte
  Stick eines Pads drehen den Blick um die Figur. **Entschieden**: Im Stehen dreht sich die Figur nicht mit; losgelassen
  bleibt der Blick, wo er ist (er schwenkt zu Fuß nicht von selbst zurück); W A S D gehen entlang des Blicks, und die Figur
  dreht sich dorthin, wohin sie geht: beim Losgehen nach vorn dreht sie sich in den Blick (in rund 0,3 s). Im Wagen bleibt die
  Kamera hinter ihm; gehalten bleibt der Blick, eine Sekunde nach dem Loslassen schwenkt er zurück. Gegen Wände ein Federarm:
  eine Kugel von 0,18 m vom Kopf zur Schulter und vom Drehpunkt zum Auge; sie zieht sofort herein (das Auge liegt nie hinter
  einer Wand) und erst nach 12 Takten wieder hinaus, höchstens 2,5 m/s (oder 8 % je Takt), so springt sie an einem Pfosten
  nicht. Die Höhe des Drehpunkts folgt den Füßen mit einer Feder (Stufen, Bordsteine: höchstens 14 statt 39 mm je Takt).
  Kommt das Auge dem Kopf näher als 0,33 m oder dem Körper als 0,3 m (eine Ecke mit Wänden hinten und rechts), wird die Figur
  ausgeblendet (render3d kennt kein Überblenden je Instanz), 5 cm weiter wieder gezeigt; der Drehpunkt steigt über den Kopf, je
  enger Arm und Schulter werden. Ein Pad (`PERMISSIONS`: `gamepad`): linker Stick gehen oder lenken, rechter Stick schauen, A
  benutzen oder weiter, B Handbremse, die Trigger Gas und Bremse im Wagen, Start Pause. Spielstände: Abschnitt `SPIE` Version 2
  mit Schulter, Höhe und Federn (Version 1 wird gelesen).
- **Die Figur am Steuer (S14): mit diesem Wagen nicht möglich, nicht gebaut.** Die Probe `content/spiel/fahrer_probe.jfs`
  setzt die Figur der Stilprobe in den Tourenwagen der Stilprobe (beide unverändert), rechnet die Beine vom Hüftgelenk zu einem
  Knöchel über den Pedalen und die Arme an den Kranz bei 9 und 3 Uhr und lässt Passung und Bewegung prüfen. Maße des Wagens: das
  Polster bei y = 0,90 (26 cm über dem Boden des Fußraums), die Platten der Pedale bei y = 0,80, z = 0,46, 25 Grad nach vorn
  geneigt, die Stirnwand bei z = 0,60, das Lenkrad mit der Mitte bei y = 1,24, z = 0,39, 55 Grad geneigt, Kranz 0,2 m: sein
  tiefster Punkt bei y = 1,06, 16 cm über dem Polster, bei z = 0,26 bis 0,29. Befunde (Prüfbogen in `fahrer\`):
  - Füße auf den Pedalen, Rücken an der Lehne: die Knie stehen bei y = 1,23 bis 1,29 (86 bis 101 Grad gebeugt), die Schienbeine
    kreuzen die untere Hälfte des Kranzes: „lenkrad steckt 58 mm tief in figur hose“; die Zehen 31 mm in der Stirnwand;
  - die Füße flach auf dem Boden vor den Pedalen: der Kranz 39 mm in den Knien, die Stiefel in den Stielen der Pedale;
  - die Hände erreichen den Kranz von der Lehne aus nicht (Schulter bis Handgelenk 0,57 m, der Arm 0,52 m); wer vorrückt, um
    ihn zu greifen, schiebt die Knie tiefer hinein (59 mm); mit gespreizten Knien (50 Grad) kämen die Schienbeine am Kranz
    vorbei, das rechte Knie stünde aber 6 cm außen über der Tür;
  - selbst mit einem höheren, steileren Lenkrad (die Probe kann es: `--param rad=neu rad_y=1.42 rad_z=0.38`, 65 Grad) und 6 cm
    zurückgesetzten Pedalen, wo die Passung an der Figur nichts mehr findet, beugen sich Hüfte und Knie über 91 Grad (100 und
    94): mehr, als Linear Blend Skinning an dieser Figur hält (die Prüfung der Bewegung: 64 und 67 % des Querschnitts,
    „Gewichte helfen nicht“), und ein gekipptes Becken lässt die Taille einknicken (27 %).
  Der Platz des Fahrers muss mit der Figur neu gebaut werden: Sitz höher oder weiter hinten, Pedale tiefer und weiter vorn,
  das Lenkrad höher und steiler; das ändert die Stilprobe (zweite Prüfsumme von modeltool) und braucht das Ja des Nutzers. Bis
  dahin bleibt die Figur im Wagen verborgen; Ein- und Aussteigen wie in Welle 4a (aussteigen an der Tür des Fahrers).
- **Bildzeit (S15).** `game2 --bench` misst jetzt jedes Bild einzeln (`src/messung.rs`): die CPU (Takt, Streamer, die Szene
  vorbereiten, Aufzeichnen und Warten) und die Durchgänge der GPU aus den Zeitstempeln von render3d (Hochladen, Sichtbarkeit,
  Kaskaden, Phase 1, Pyramide und Sicht von Phase 2, Phase 2 mit AO, HDR und FXAA), dazu die hochgeladenen Texturen und
  Zellen; drei Teile: das Viertel lädt wie im Fenster (Threads), mit und ohne Budget der Texturen; die drei Ansichten; das
  gespielte Skript, ein Bild je Takt; je Teil Median, 95. und 99. Perzentil, das langsamste Bild, die GPU nach den Marken
  des Spiels und die langsamsten Bilder mit dem, was sie taten. `--bench-teil vergleich` spielt die Bilder des Skripts unter
  Varianten der Einstellungen ab, abwechselnd in Blöcken von 30 Bildern (die übrige Last des Rechners trifft alle gleich),
  `--bench-bilder DIR` dieselben drei Bilder je Variante. Gefunden (RTX 2070 SUPER; der Rechner war während aller Messungen
  von zwei anderen Agenten und einem weiteren Nutzer der GPU belegt, 25 bis 60 %):
  - Im Spiel bestimmt die GPU die Bildzeit, die CPU bleibt im 95. Perzentil unter 0,7 ms (der Takt 0,05 bis 0,08 ms im
    Median, die Szene vorbereiten 0,3 bis 0,4 ms). Die GPU im gespielten Skript: 5,5 ms im Median, 7,1 ms (141 Bilder/s) im
    95. Perzentil, am meisten auf dem Weg von Hagedorn in die Hafnergasse (6,1 / 7,5 ms); die drei Ansichten 4,5 / 4,6 ms
    (der Markt), 5,0 / 5,4 (die Werkstatt), 4,5 / 5,3 (hinter dem Wagen); ihre langsamen Bilder sind Ansichten mit vielen
    Werfern in den Kaskaden (die Schatten im 95. Perzentil 2,1 ms gegen 1,2 im Median, unter mehr Last bis 4), dazu AO und
    die Durchgänge danach (2,1 ms im Median).
  - Einzelne Bilder von 15 bis 36 ms fallen in jedem Lauf auf andere Bilder (die Last der anderen Prozesse), nicht auf das
    Spiel; Streamer und Zellen sind nach dem Laden still (die vier Zellen des Viertels liegen immer im Radius).
  - Laden (zum Vergleich nach den kompakten Zellen von Agent b): das erste Bild 59 ms (47 ms die Szene vorbereiten); jede
    Zelle, die in die Szene kommt, 9 bis 11 ms im Vorbereiten ihres Bildes (`game_render3d` CellScene); die Bilder, in denen
    die ersten Texturen hochgehen, 15 bis 25 ms im Warten (einmal je Lauf), mit wie ohne Budget; alles da nach 1,1 s (mit
    Budget, 310 Bilder) und 0,7 s (ohne, 138 Bilder).
  Geändert in `szene.rs`: der Werfer-Test der Kaskaden (Welle 4b, `Scene::set_shadow_casters`) ist an: dieselben Bilder Byte
  für Byte, unter Last der Median 7,14 → 6,97 ms, Bilder über 6,94 ms 1094 → 1053 von 2098; beim Laden gehen die Texturen
  mit höchstens 1,5 MB je Bild hoch, die Arrays vorher in voller Größe (Welle 4b, `set_bytes_per_update`,
  `reserve_textures`): beim Laden (zwei Läufe) Median 3,96 → 3,09 und 3,69 → 2,58 ms, 95. Perzentil 6,57 → 5,46 und 13,41 →
  4,88 ms. **Gemessen, nicht geändert** (es ändert das Bild, die Entscheidung des Nutzers, Bilder in `bildrate\`,
  `vergleich_ORT_N.png`: 0 wie 4a, 1 jetzt, 2 AO halb, 3 drei Kaskaden): AO in halber Auflösung 7,14 → 5,36 ms im Median
  (Bilder über 6,94 ms 584 von 2098), drei statt vier Kaskaden 6,23 ms. Detailstufen in den Zellen (`--zellen --stufen`)
  nicht versucht: die Zellen baut in dieser Runde Agent b neu (kompakt); nach dem Zusammenführen messen. Zellen und Laden
  (`lib/game`, `game_render3d/src/cells.rs`, das Backen) nicht angefasst.

**Prüfungen.** `game2 --check`: `daten` 53, `gang` 1100, `spiel` 20, `kamera` 21 (neu), `speichern` 55, `welt` 27, `menu`
466, `bild` 4 (1746), alle bestanden, unter Windows und Linux (WSL). `build_rs.py test game2`: Windows 7 von 7 (neu
`kamera.uis`: die rechte Maustaste und der Stick des Pads als Eingaben des Skripts, nie die echte Maus; 90 s), Linux 7 von 7
(202 s, llvmpipe, die gebackene Welt über den Link von `welt.py --link`). Prüfsummen `game2 --sums`:
`nachbau=006df978590d9e47 values=2649`, `welt=868298f554fb85f2 values=2649`, gleich unter Windows und Linux (vorher
`57b7e7a1155260b0` / `c5e12138af19fd34`; geändert durch die Texte mit Haberland und die Kamera); die Zellen unverändert
(`zellen checksum=ca453d552fede374`), modeltool nicht geändert.

**Offen**: der Platz des Fahrers im Wagen (oben); Einsteigen an der Tür des Fahrers mit kurzem Übergang (hängt am Sitzen);
der Zeiger könnte bei gehaltener rechter Taste verborgen werden (nicht gebaut: verbergen, nie fangen); Antworten im Dialog mit
dem Pad; das Gefühl der Kamera prüft der Nutzer von Hand.

## Nach Welle 4: Grün und Zellen (Stand 09.12.2026)

Zweig `claude/g2w5-gruen` (Basis af1548c4b), noch nicht gemergt: die Antworten S15 (kompakte Zellen) und S16 (Kronen und Arten
nach Stil 1, Büsche mit Laub bis zum Boden). Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w5-gruen\`.

- **Kronen nach Stil 1** (`content/pflanzen/baum.jfs`, `arten.jfs`, [README](../apps/game2/content/pflanzen/README.md)): keine
  Traube glatter Kugeln mehr, sondern Laubmassen auf Hauptästen. Je Art eine Hülle (`ei`, `kuppel`, `offen`, `schirm`, `hoch`),
  darauf Massen im goldenen Winkel, dazwischen Lücken, durch die man Äste und Himmel sieht; jede Masse ein Kern und Klumpen
  ringsum (Kissen: unten flach, weich verbeult), ihre Normalen von der Mitte der Masse weg (Licht oben, Schatten unten); Hauptäste
  vom Leittrieb oder vom Kopf des Stamms, beim Apfel knorrig, Zweige in die Klumpen am Rand; Blattkarten auf der Oberfläche der
  Klumpen, außen dichter, mit den Normalen ihrer Masse. Das Laub (`texgen_pflanzen.rs`): Blattformen je Art (Linde kleine
  Herzblätter, Kastanie lange Fiederblättchen, die Karte ein gefingertes Blatt, Platane breite gelappte, Obst ovale), die Masse in
  gemalten Lichtflecken mit dunklen Lücken. **Linde** hoch, dicht, eiförmig, feines Laub; **Rosskastanie** breite, schwere, dunkle
  Kuppel ohne Lücken; **Platane** hoher heller Stamm in Platten, offene Krone mit großen Lücken; **Apfel** klein, breit, niedrig;
  **Birne** schmal und aufrecht. Sommer: keine Blüten, die Früchte grün bis halbrot.
- **Büsche bis zum Boden** (`busch.jfs`): ein Hügel aus Klumpen in drei Lagen, die unterste 5 mm über dem Boden, die Stämme aus
  einem Fuß zu jedem Klumpen (kein Ball auf Stöcken mehr); die **Hecke** bis auf den Boden dicht, oben etwas schmaler geschnitten,
  mit kleinen Blattkarten auf der Fläche.
- **Die Schnittstelle bleibt**: `pf.baum(art, samen, groesse)`, `pf.masse(art, groesse)`; `masse()` gibt jetzt die gemessenen Maße
  des gebauten Baums (Mittel der Samen 1 bis 16, `masse_messen.jfs`): Linde 16,5 / 5,8 m (vorher 17,6 / 6,2), Kastanie 13,5 / 9,2
  (16,9 / 8,9), Platane 16,9 / 9,3 (20,0 / 9,0), Apfel 5,7 / 4,2 (6,6 / 4,0), Birne 8,4 / 3,0 (9,3 / 3,5), Höhe / Kronenradius.
  Die Stadt setzt ihre Bäume damit von selbst neu (die Größe nach dem Platz).
- **Dreiecke je Baum** (Samen 1; vorher): Linde 38 900 (35 272), Kastanie 27 348 (28 716), Platane 27 360 (23 224), Apfel 25 576
  (19 900), Birne 27 908 (20 060), Strauch, Hecke und Gras 13 728 (7 680); Budget je Modell 48 000. Die Stufen und Impostoren des
  Parks (`--park`) arbeiten wie vorher (`chain_ok`, fallende Schwellen).
- **Die Passung**: jedes Modell 0 Befunde; `modeltool --test pflanzen` 531 von 531 Prüfungen; `--test pflanzen_samen` (64 kleine
  und 16 große Samen je Art und die alten Fehlerfälle) 487 Pflanzen, 3 249 Prüfungen, 0 fehlgeschlagen. Gefunden und behoben
  unterwegs: die Birne knickte steile Äste am Fuß ein (der Bogen hob sie, obwohl sie schon steil stiegen), beim Apfel faltete die
  dünne Kuppe am Ende eines Asts die Röhre (umgekehrte Normalen bei 8 von 80 Samen): jetzt enden Hauptäste mit 0,42 statt 0,3
  ihres Radius, ein knorriger Pfad mit einem Knick über 45 Grad wird der glatte Bogen.
- **Kompakte Zellen** ([GAMECORE.md, Kompakte Zellen](GAMECORE.md#kompakte-zellen-spiel-2-runde-nach-welle-4); Version 2 der
  Zelldatei in `lib/game`, Version 1 wird weiter gelesen und mit `--zellformat 1` geschrieben, ihre Tests und Prüfsummen
  unverändert): Positionen in 16 oder 24 Bit auf einem Raster je Mesh (höchstens 0,12 mm daneben), Normalen oktaedrisch in 16 Bit
  (0,0025 Grad), uv in 16-Bit-Schritten, Indizes als Differenzen, alles mit Zstandard; die Kollision verlustfrei **mit ihrem
  Baum** (`physics::TriMesh::with_tree`, neu: prüft statt zu bauen). Die Physik sieht dieselben Bits (der gestreamte Lauf über
  Version 2: `cellsum 438b7aa7a1bfaeda` wie über Version 1). Gemessen: die vier Zellen des Markts 76,9 → 9,87 MB, das Laden einer
  Zelle im Mittel 334 → 89 ms (die Kollision 314 → 26 ms); die dichteste Zelle −4,−1 168,1 → 18,3 MB, das Laden 3,3 → 0,85 s (die
  Kollision 3,2 → 0,29 s); Speicher und GPU wie vorher (249 MB, 128,5 MB Ecken und Indizes; ein quantisiertes Format auf der GPU
  nähme 70 MB). Die Zeiten unter der Last der anderen Sitzungen, der ruhigste von drei Läufen. Das Bild aus Version 1 und 2: im
  Mittel 0,01 bis 0,27 Stufen anders, um mehr als 8 Stufen 0,03 bis 0,8 % der Pixel (dünne Kanten, Glas); zuerst lag an der Kante
  des Markts das Pflaster über den Bordsteinen (16 Bit gaben dem Boden einer Zelle Schritte von 2 mm): seitdem 24 Bit für große
  Meshes (`zellen_markt\kante_v1_v2.png`). Normalen in 8 Bit: um mehr als 8 Stufen nur 0,03 bis 0,09 % der Pixel, aber leichte
  Bänder auf glatten Flächen bei 4 % kleineren Dateien: 16 Bit bleibt die Vorgabe. Bilder: `zellen_markt\`, `zellen_dicht\`,
  `zellen_markt_nah\` (je Ansicht `NAME_v1.png`, `NAME_v2.png`, `NAME_seite.png`, `NAME_unterschied.png`), `zellen_normalen8\`.
- **Eine Welt aus mehreren Läufen**: `modeltool --zellen OUT --anhaengen` fügt die Zellen eines Laufs einer bestehenden Welt hinzu
  (Materialien und Texturen nach ihrem Inhalt wiedergefunden, neue unter eigenem Namen, gleiche Zellen ersetzt), `--nur-zellen`
  schreibt nur den Block des Laufs. Gezeigt: die vier Zellen des Markts (`markt.jfs`) und die Zellen −4,−1 und −4,0 (zwei Läufe
  von `stadt.jfs`) in einem `world.pack` (6 Zellen, 89 Materialien, 238 Texturen; der erste angehängte Lauf fand 66 seiner 74
  Materialien und 178 seiner 202 Texturen in der Welt wieder, der zweite 76 von 77 und 205 von 208), im Flug vom Markt nach Westen
  gestreamt (`zellen_flug\flug_K.png`, je Bild die gezeigten Zellen auf der Konsole). `--zellen` druckt jetzt die Ausgabe des
  Skripts (die Zeilen „Anker ...“).
- **Bilder** der Pflanzen: `arten\ART_{front,side,34,nah,fern,rinde,rand,close}.png` (jede Art allein aus drei Richtungen, die
  Rinde und der Rand der Krone aus der Nähe), `arten_alt\` (dieselben Arten vorher), `reihe\` und `reihe_alt\` (alle Arten
  nebeneinander in Straßenentfernung, in Augenhöhe, von oben und schräg; vorher), `park\` und `park_alt\` (Allee und Park im
  Spiel: Stufen, Impostoren, Überblenden; `vergleich_*.png`, `uebergang.png`), `stadt\` und `stadt_alt\` (der Kirchplatz am Markt
  von oben und die Obstwiese in Augenhöhe in der Stadt, neu und vorher).

**Prüfsummen** (unter Windows und Linux (WSL) gleich): `modeltool --checksum` Zeilen 1 und 2 unverändert (`ff9e060c8233c600`,
`a374e8c1599a5e30`), Zeile 3 `stadt` `69fe8a5315128c83 results=16091300` (vorher `16240daf95fca299`: das Marktviertel nimmt
`pf.masse` und die Materialien der Pflanzen), Zeile 4 `pflanzen` `0c0398cc7a7dbcfd results=2420774` (vorher `b73aff3fcc49c53f
results=1800701`); gametest `checksum`, `storysum`, `cellsum` unverändert, neu `gametest cells2sum=d8ad5a6543da00be
values=4862153`; die Zellen des Markts in Version 2 `zellen checksum=cbe55c8554afbd71` (vorher, Version 1, `ca453d552fede374`: mit
`--zellformat 1` weiter genau diese Bytes); physicstest alle fünf unverändert (`0c7267a7636aaf7b`, `13dd288c669c6eaa`,
`aa7dc55444fa40ef`, `9608532cd3913bf2`, `41df1324afb92fa0`); `game2 --sums` unverändert auf der Welt in Version 2
(`nachbau=57b7e7a1155260b0`, `welt=c5e12138af19fd34`, Windows; `welt.py` backt jetzt Version 2).

**Offen**: Wind und junge Bäume (spätere Welle, S16); eine senkrechte Naht im Muster der Rinde (die UV des Käfigs des Stamms,
schon vorher; aus der Nähe in `arten\platane_rinde.png` zu sehen); die Karten der Blätter wirken aus 1 bis 2 m wie
ausgeschnittenes Papier (gemalte Blätter auf dünnen Platten); die Netze einer dichten Zelle gehen in einem Bild auf die GPU (107
ms beim Flug über die Zelle −4,−1: auf mehrere Bilder verteilen); das Dekodieren der Version 2 (Auspacken, Schritte, Normalen) ist
langsamer als das der Version 1 und könnte mit `f32` und ohne Zwischenvektoren schneller werden; ein quantisiertes Format auf der
GPU (16 statt 32 Byte je Ecke: auf dem Markt 8,0 statt 14,5 MB je Zelle); die ganze Stadt in einer Welt (66 Läufe mit
`--anhaengen`) und die Zellen des Spiels aus ihr (das Spiel backt heute nur den Markt).

## Nach Welle 4: Stadt (Stand 09.12.2026)

Zweig `claude/g2w5-stadt` (von af1548c4b), noch nicht gemergt. Was S16 und S17 für die Stadt verlangen: Häuser auf allen
sichtbaren Seiten ausgearbeitet und eine Prüfung dafür, gefüllte Höfe, der Weiler im Südosten, die Bäume des Plans, die
Markierung in GameCAD, kleine Fehler. Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w5-stadt\`.

- **Alle Seiten ausgearbeitet.** Was eine Seite eines Hauses deckt, rechnet `stadt_bau` aus den Grundrissen der Nachbarn,
  Zwickel und Sonderbauten (`deckung`: ein Haus bis 0,65 m vor der Wand deckt sie, ein Nachbar in derselben Richtung mit
  seiner Traufe 0,6 m weiter); `haus._seiten` macht daraus je Seite `ecke` (an einer Straße), `frei` (nichts deckt sie),
  `teil` (ein Nachbar deckt sie zum Teil) oder `wand` (ganz gedeckt). Ecken und freie Seiten bekommen Fenster mit Gewänden
  und Läden auf Achsen wie vorn (an einer Ecke vielleicht eine Seitentür auf den Gehweg der Seitenstraße), Gesimse und
  Rinnen; zum Teil gedeckte Seiten Fenster in ihren freien Stücken (ab 1,05 m, so dicht, dass auch über ein gedecktes
  Stück hinweg kein kahles Feld bleibt); freie Giebel Fenster und Reihen von Luken (auch Mansardgiebel), hohe Giebel aus
  Fachwerk weitere Kehlriegel; die Rückseiten Fenster auf Achsen von 2,2 statt 2,8 m, der hintere Giebel zwei. Was von
  einer Brandwand über dem niedrigeren Nachbarn frei steht, ist verputzt, hat eine Abdeckung auf den Kanten und, wo ein
  Feld von 2 x 2 m frei bleibt, eine gemalte Reklame (14 erfundene Waren mit erfundenen Namen, vier Farbpaare,
  `schild.jfs` Art `reklame`; keine echten Marken). Zwickel an einer Straße (ab 1,8 m) haben ein Hoftor und je Geschoss ein
  Fenster; das Rathaus Fenster auch unten an den Seiten und hinten und in der Laube Tafeln mit Bekanntmachungen; die
  Kalmemühle Fenster unten ringsum (nicht hinter dem Rad). Fenster an Rückseiten, zwischen Nachbarn, in den oberen
  Reihen der Giebel, in Zwickeln und an Ställen sind schlicht (`fassade.fenster_leicht`, ein Kreuzstock: ein Fünftel der
  Dreiecke): mit den Fenstern der Stilprobe überall überschritt die dichteste Zelle (-4,-1) die Grenze eines Laufs von
  modeltool (24 Millionen Dreiecke mit Zwischenständen; sie hatte 2,75 statt 1,99 Millionen Dreiecke).
- **Die Prüfung der kahlen Wände** (`modeltool DATEI --waende`, `walls.rs`, Regeln in `stadt/waende.txt`): jede Wand, die man
  von öffentlichem Boden aus sieht, trägt kein kahles Quadrat von 2,5 m (Raster 25 cm, fünf Strahlen je Feld aus 70 cm vor
  der Wand; gesehen, wenn ein waagrechter Strahl gerade oder bis 75 Grad zur Seite über öffentlichen Boden geht, bis 20 m;
  Bäume, Masten, Laternen, Draht verdecken nichts). Ein Lauf einer Zelle baut die Häuser bis 25 m um sie als Hüllen dazu
  (`--param rand=25`), Befunde zählen nur in der Zelle (`--waende-bereich`). Ausnahmen mit Grund: die Stadtkirche und der
  Bahnhof (Einzelstücke von Welle 4c; ihre Gliederung kommt mit ihrer Überarbeitung). Vorher: Zelle -3,-1 mit den Häusern
  von Welle 4c 180 Befunde (mit demselben Rand, gemessen mit der ersten Fassung der Prüfung, ein Strahl je Feld; ohne Rand
  216); nachher in jeder Zelle 0 (unten).
- **Höfe** (`hof.jfs`): hinter jedem Haus bis an das Ende seiner Parzelle (höchstens 25 m hinter der Front, nicht in einen
  anderen Bauplatz, am Ufer 0,6 m vor der Ufermauer), nach Nutzung und Samen: Pflaster am Haus, ein Weg aus Kies von der
  Hintertür, Erde oder Rasen mit Beeten, ein Obstbaum (durch `stadt_bau.baum`), Schuppen, Holzstapel, Wäscheleine, Fässer,
  beim Gasthaus ein Wagen und ein Tor; zum Nachbarn ein Zaun oder eine Mauer, hinten ein Zaun (20 cm innen: frei von den
  Gewänden und Läden eines Nachbarn mit Fenstern auf der Grenze). Tür, Platz vor ihr und der Weg bleiben frei (`hof`
  prüft jedes Ding mit `assert`). Budgets: 478 Höfe mit 0,90 Millionen Dreiecken in der ganzen
  Stadt (mit den 22 des Weilers), je Zelle höchstens 39 Höfe (-2,0) und 76 000 Dreiecke (Weiler 4,6; in der Stadt -4,-1
  64 000), unter 2 % der Dreiecke einer dichten Zelle; die Budgets je Zelle (3,5 Millionen Dreiecke, 400 Instanzen) halten.
- **Der Weiler Erlenried** (`weiler.jfs`, Zellen 3,5 bis 5,6): acht Bauernhöfe auf den Parzellen mit Bauplätzen (vorn das
  Wohnhaus aus Fachwerk, Giebel zur Straße; längs der Grenze der Stall aus Quadern, Stalltüren und kleine Fenster zum Hof;
  hinten quer die Scheune aus verputztem Bruchstein mit Lüftungsschlitzen, Tor zum Hof, Giebel aus Fachwerk; im Hof
  Misthaufen in seiner Einfassung, Ziehbrunnen, Leiterwagen, Holz; vorn ein Hoftor, wo Platz ist), auf den übrigen
  Parzellen Obstwiesen und Gärten mit Zaun und Pforte; die Dorfstraße ohne Bordsteine (ein Bankett aus Erde), die Ränder
  Kies, die Höfe Erde. Bäume des Plans auf einer Parzelle bleiben frei, ihr Platz rechnet mit den Bauten des Hofs (sonst
  stünden vier Bäume am Dorfplatz „zu eng“).
- **Die Bäume des Plans**: die Allee an der Rosenstraße (227 bis 239) steht jetzt 3 m südlich des Gehwegs der
  Lindenstraße, der Parkbaum am Schloss fällt mit dem neuen Abstand weg (GameCAD); in jeder Zelle 0 nicht gebaut.
- **GameCAD**: die Markierung (S17; [GAMECAD.md](GAMECAD.md#nach-welle-4-die-markierung-die-weiler-09122026)), `auto_onkel`
  am Wagen in der Hafnergasse; die Stadt macht aus jeder Markierung einen Anker (`Anker auto_onkel: -302.99 0.0 14.51 Gier
  -11.9`, wie `content/spiel/orte.jfs`).
- **Kleine Fehler**: die Anker der Haltestellen haben die Höhe des Bodens am Schild (`haltestelle_244` am Markt -0,15 statt
  0,0; die anderen stehen auf Gehwegen); Häuser an Gassen bis 4,5 m stehen bis 70 cm hinter ihrer Grenze: in der
  Hafnergasse ragte unter 15 cm vorher bis 0,63 m in die Gasse (Stufen), jetzt höchstens 0,22 m (ein 6 m flaches Haus 64 m
  südlich des Wagens, dort 3,78 m frei), am Wagen nichts; `stadt_zellen.py`, das der Kopf von `stadt.jfs` nennt, gibt es
  jetzt. Die Oberkante der Bordsteine liegt 8 mm über dem Gehweg (bündig gewannen beide abwechselnd die Tiefe: die Kante
  des Markts in den Bildern der kompakten Zellen). Die geänderten Anker in der README.
- **Gemessen** (09.12.2026, Release-Build, Windows, `stadt_zellen.py`: je Zelle ein Lauf mit der Passung und der Prüfung der
  Wände, 25 m Rand): 72 Zellen (die 66 der Stadt und 6 des Weilers), 905 Häuser der Stadt und 8 Höfe im Weiler,
  **0 Befunde der Passung und 0 der Wände in jeder Zelle** (21 Wände der Kirche und des Bahnhofs ausgenommen), alle Bäume
  des Plans gebaut; 40,1 Millionen Dreiecke (Welle 4b: 32,0), 2 701 Instanzen (1 999); die 25 dichten Zellen im Mittel
  1,49 Millionen (Welle 4c ohne Bäume 1,27), die dichteste -2,0 mit 2,43 Millionen (Budget 3,5) und 192 Instanzen (Budget
  400), -4,-1 2,40 Millionen (vorher 1,99); ein Lauf je dichter Zelle im Mittel 67 s, alle nacheinander 31 min. Die Tabelle
  je Zelle (Häuser, Dreiecke, Instanzen, Höfe, Dreiecke je Art) in `JFLib-wip-archiv\g2w5-stadt\zellen.txt`.
- **Prüfsummen** (`modeltool --checksum`): Zeilen 1, 2 und 4 unverändert (`ff9e060c8233c600`, `a374e8c1599a5e30`, `pflanzen
  b73aff3fcc49c53f`), die dritte vorher `modeltool stadt checksum=16240daf95fca299 results=16091300`, jetzt
  `checksum=0a80b7453c7e9722 results=19735887` (das Marktviertel mit Seiten, Höfen, Reklamen und den neuen Ankern),
  unter Linux (WSL, Ubuntu 24.04) dieselben vier Zeilen. `modeltool --test stadt` 87 von 87 (neu: die Prüfung der Wände an einer kleinen Szene, die Höfe des
  Marktviertels, die Anker `auto_onkel` und `haltestelle_244`).
- **Bilder** (`JFLib-wip-archiv\g2w5-stadt\`, morgens, mit denselben Kameras vorher und nachher): `vorher\` und
  `nachher\` je `zelle_m3_m1\` (der Markt West: von oben, schräg, drei Ecken der Hohen Straße und des Markts in Augenhöhe
  und von oben), `zelle_m2_m1\` (der Kirchplatz von oben, von Süden, Westen, vom Markt, die Ecken an der Lateinschule und
  der Kirchgasse), `markt\` (das Marktviertel), `zelle_m4_m1\` (die Gassen westlich des Markts von oben und schräg),
  `hafnergasse\` (am Wagen nach Süden und Norden, von oben: der Rücksprung); `vorher\seiten_m3_m1\befund_N` und
  `nachher\zelle_m3_m1\befund_N` (acht kahle Seiten der ersten Prüfung in Augenhöhe und von oben, nachher dazu
  `befund_N_dritte_a/b` aus zwei weiteren Richtungen); `nachher\zelle_m2_m1\rathaus_laube`, `rathaus_seite`;
  `nachher\weiler\` (von oben, die Dorfstraße, ein Hof von der Straße, die Scheune vom Hof, von Westen); `gamecad\`
  (die Markierung im Editor: Entwurf 2 offen, gewählt mit der Seitenleiste, eine zweite gesetzt, ihr Name doppelt, der
  Befund); `zellen.txt` (die Tabelle je Zelle).
- **Offen**: die Stadtkirche und der Bahnhof sind von der Prüfung der Wände ausgenommen (ihre Gliederung: Gesimse,
  Schlitze und Blenden am Turm, Fenster in den Flanken der Halle); Rückseiten und Seiten zwischen Nachbarn haben schlichte
  Fenster (die Grenze von 24 Millionen Dreiecken je Lauf; mit einer Transformation in einem Schritt statt Drehen und
  Verschieben, einer Funktion von modeltool, ginge wieder das Fenster der Stilprobe); die Reklamen sind gemalt ohne
  Verwitterung; im Weiler kein Vieh, keine Wohnstallhäuser (das Wohnhaus ist die Grammatik der Stadt), die Scheunen ohne
  Innenraum; ein Haus auf einem 6 m flachen Bauplatz in der Hafnergasse rückt nur 15 cm zurück (seine Stufen 0,22 m in der
  Gasse, 64 m vom Wagen); die Höfe sind nicht begehbar geprüft (der Weg zur Hintertür und vor ihr bleibt frei, `assert`),
  nicht mit einer Figur.

## Nach Welle 4: zusammengeführt (Stand 09.12.2026)

Zweig `claude/g2w5` (Basis af1548c4b): die Zweige `claude/g2w5-spiel`, `claude/g2w5-gruen` und `claude/g2w5-stadt` gemergt
(nur die Abschnitte am Ende dieser Datei und der README von modeltool trafen sich; beide Seiten behalten), dazu origin/main
(U27, PR 76).  Dazu vom Koordinator:

- **Der Wagen auf der Markierung** (S17): `content/spiel/orte.jfs` nennt den Anker `auto_onkel` mit seiner Gier;
  `lage.jfs` prüft, dass der Wagen auf ihm steht (1 cm, 0,1 Grad), und jede Gier `NAME_gier` gegen ihren Anker;
  `game2 --check` (daten) ebenso.  Der Platz selbst blieb, er lag schon auf wenige Millimeter auf der Markierung.  Der
  Anker der Haltestelle in `orte.jfs` auf der Höhe des Pflasters (-0,15), wie die Stadt ihn jetzt druckt.
- **Der Bordstein**: Agent c hob seine Oberkante 8 mm über den Gehweg (gegen das Flimmern, das Agent b sah).  Damit kam die
  Figur im Spiel vom Markt nicht mehr auf den Gehweg vor der Werkstatt (`game2 --check`, welt: 1,19 m vor dem Ziel).  Der
  Grund: beim Steigen sucht der Charakter von lib/physics 2 cm hinter der Kante begehbaren Boden; dort lag die Fase von
  45 Grad, steiler als die 40 Grad von Spiel 2.  Vorher trug ihn der Rand des Gehwegs, der bündig über die Fase ragte (eben
  die Fläche, die flimmerte).  Jetzt ist die Fase flach (6 mm auf 3 cm, 11 Grad) und die Stirn reicht 2 mm über den Gehweg;
  die Oberkante bleibt 8 mm darüber.  Eine Probe mit bündiger Kante bestand, die flache Fase besteht ebenso.
- **Die Zäune im Weiler**: die volle Testreihe fand in `modeltool/waende.uis` (Erlenried, Zelle 4,6) einen Befund der
  Passung: der Stamm einer Kastanie des Plans auf dem Dorfplatz (580, 770) steckte 53 mm tief im Vorderzaun eines Hofs.
  Erst die beiden Zweige zusammen: b machte den Stamm der Kastanie dicker (0,36 -> 0,5 m, mit dem Wurzelanlauf unten
  0,73 m), c zog die Zäune vorn ohne Blick auf die Bäume vor der Front.  Jetzt lassen die Zäune vorn (`weiler.jfs`:
  `_zaun_frei`, in `hof_bauen` und `wiese_bauen`) 1 m um jeden Baum des Plans an der Parzelle frei.  Die ganze Stadt
  danach (`stadt_zellen.py`, Release-Build, Windows): 72 Zellen, 905 Häuser, 478 Höfe, 42,5 Millionen Dreiecke,
  2 701 Instanzen, **0 Zellen mit Befund** (20 min).

Prüfsummen auf diesem Stand, gleich unter Windows und Linux (WSL):

- modeltool: Zeile 1 `ff9e060c8233c600`, Zeile 2 (Stilprobe) `a374e8c1599a5e30` (beide unverändert), Zeile 3 `stadt
  checksum=cf0ebaee5f34a01e results=19734663` (die Seiten, Höfe und Reklamen von c, die Maße der Pflanzen von b, der flache
  Bordstein; vor den Zäunen des Weilers `0736222e8314984d` mit ebenso vielen Werten: der Markt baut sich gleich, die Zeile
  zählt den Brennstoff des Skripts mit, und den kosten die neuen Zeilen von `weiler.jfs` beim Import), Zeile 4 `pflanzen
  checksum=0c0398cc7a7dbcfd results=2420774` (b).
- `game2 --sums`: `nachbau=006df978590d9e47` (a), `welt=c882b89c23aef972` (values=2649; mit bündiger Kante war es a's
  `868298f554fb85f2`, die Figur steigt jetzt über die flache Fase).  Die Zellen des Marktviertels in Version 2:
  `zellen checksum=e6d6f6877dbc3721` (welt.txt).
- `game2 --check`: 1749 von 1749.

Eine Falle beim Prüfen: `welt.py` baut modeltool nur, wenn es fehlt.  Ein `modeltool.exe` von vor einer Änderung am Inhalt
backt richtig (es liest die Skripte von der Platte), rechnet aber die dritte Zeile von `--checksum` mit dem Inhalt, den es
beim Bauen eingebettet hat.  So sah es kurz nach einem Unterschied zwischen Windows und Linux aus; neu gebaut stimmten beide.

Die Fragen an den Nutzer aus dieser Runde (der Platz des Fahrers, AO und Kaskaden, die Kamera und der Zeiger, die Kronen,
die ganze Stadt als eine Welt, die Fenster der Stilprobe überall, die Reklamen, Kirche und Bahnhof) und die schwebende
Linie über dem Markt hat er am 10.12.2026 beantwortet: [S18 bis S26](#entscheidungen).  Gepusht am 09.12.2026
(086bd1d86).  Die volle Testreihe (auf 7ebd08c5e) fand außer den bekannten Fehlern (jfWord `rich_fields`,
`rich_field_remove`, fonttest `selftest`) nur den Zaun im Weiler (oben); nach dem Fix bestanden die Skripte von modeltool
und game2 auf Windows und Linux.

## Vor Welle 5: Spiel (Stand 10.12.2026)

Zweig `claude/g2v5-spiel` (Basis 45eb6d100), noch nicht gemergt: S18 (der Fahrer am Steuer), S19 (AO in halber
Auflösung), S20 (der Zeiger). Kein Rust in `lib/`, die Figur (`figur_bau.jfs`) unverändert. Bilder in
`C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5-spiel\` (`fahrer\`: die Figur im Wagen aus der Probe, gerade und 40 Grad
je Seite, je fünf Ansichten und jede Hand aus drei Richtungen; `auto\`: der Wagen vorher und nachher, die Ansichten der
Stilprobe, das Cockpit aus drei Richtungen, der ganze Wagen von zwei Seiten; `spiel\`: der Fahrer im Spiel; `ao\`: volle
und halbe Auflösung mit Ausschnitten).

- **Der Platz des Fahrers (S18)** (`stilprobe/auto_bau.jfs`, die Maße oben in der Datei). Der Fahrer sitzt jetzt hoch
  und aufrecht wie in Wagen der Zeit: die Bank vorn 15 cm höher (das Polster 41 cm über dem Boden, vorher 26; die Lehne
  ragt über die Wanne), das Lenkrad höher und näher (die Mitte 1,44 m über der Straße über der Vorderkante der Bank,
  vorher 1,24 m und 17 cm weiter vorn), seine vier Speichen über Kreuz (bei 9 und 3 Uhr lagen zwei Speichen genau unter
  den Händen), die Pedale flache Messingplatten unter den Ballen, 20 Grad vorn hoch, die Fersen auf dem Boden (vorher
  Platten auf 16 cm hohen Stielen), die Hebel 15 cm länger mit den Knäufen dort, wo sie waren (sonst lägen sie auf der
  Höhe des Polsters), das Rohr der Hupe an der Säule ein eigenes Stück (in einem Stück mit dem Rohr außen lag seine Box
  im Schwenkbereich der Tür vorn rechts, die Prüfung der Türen brach ab). **Entschieden**: Das Lenkrad bleibt 55 Grad
  geneigt. Steiler (der Kranz näher an der Senkrechten) ginge die Säule in dieser Höhe über die Spritzwand in die
  Windschutzscheibe; flacher auf einer steileren Säule (wie an manchen Wagen der Zeit) läge das Rohr bei 9 und 3 Uhr
  fast entlang der Unterarme, und die Hände könnten es nicht umfassen. Die übrigen Teile und das Aussehen bleiben: Wagen
  39 284 Dreiecke (gleich viele), 124 Teile, 1,766 x 1,725 x 4,162 m, Passung allein 0 Befunde, die Straßenecke mit
  Passung und Bewegung 0 Befunde. In den Ansichten der Stilprobe ändern sich 0,5 bis 0,7 % der Pixel von `auto` (die
  Lehne vorn, das Lenkrad hinter der Scheibe), 0,04 bzw. 0,14 % von `markt` und `ecke`, nichts in `figur` und `erker`.
- **Die Figur am Steuer** (`content/spiel/fahrer_probe.jfs`, Daten in `fahrer.jfs`). Das Skript rechnet die Pose aus den
  Maßen des Wagens (`auto.fahrerplatz()`): die ganze Figur um ihre Wurzel 12 Grad nach hinten an die Lehne (so beugt
  sich die Hüfte gegen das Becken um so viel weniger), die Hüften 7,5 cm über dem Polster, der Rücken an den Pfeifen;
  die Beine mit dem Kosinussatz von der Hüfte zum Knöchel über Ferse (auf dem Boden) und Ballen (auf dem Pedal); die
  Arme als Scharnier wie `figur_bau.jfs` zur Hand um das Rohr des Kranzes bei 9 und 3 Uhr, das Rohr 22 Grad schräg über
  den Grundgliedern (wie beim Griff um einen Stab), 60 % des Dralls der Hand im Unterarm; jeder Finger in der Ebene, in
  der die Prüfung der Bewegung beugt, Glied für Glied gebeugt, bis er das Rohr berührt (Halbierung, 2 mm Luft); der
  Daumen oben auf dem Kranz entlang. Fünf Stellungen des Rads (-40, -20, 0, 20, 40 Grad), die Hände drehen mit ihm.
  Werte (gerade): Hüfte 83 Grad, Knie 82, Ellbogen 60 (36 bis 63 in den Stellungen), die Hand 11 bis 33 Grad gegen den
  Unterarm, die Fersen 1 mm über dem Boden. Das Skript vergleicht die Pose mit `fahrer.jfs` (Euler-Winkel je Knochen wie
  `gang.jfs`, auf 0,01 Grad und 0,1 mm) und bricht mit den Zeilen ab, die dorthin gehören; gebaut und geprüft wird die
  Pose aus der Datei, wie das Spiel sie spielt: alle fünf Stellungen nebeneinander, je ein Wagen mit gedrehtem Rad und
  eine Figur. **Passung 0 Befunde** (1630 Stücke, 469 340 Dreiecke), **Bewegung 0 Befunde** (5 Figuren, je 26 Testposen
  und ihre Pose am Steuer). Erlaubt (oben im Skript, je mit Grund): die Hose 3 cm im Leder von Polster und Lehne, Weste
  und Hemd 12 mm in den Pfeifen, Sohle und Stiefel 4 mm in Pedal und Boden, Haut und Nägel 4 mm im Kranz; in der
  Bewegung „folgt nicht" an Schulterblatt und Brust mit den Beträgen, die `figur_bau.jfs` dort als „verrutscht" erlaubt
  (die gedrehte Wurzel bewegt jeden Bereich). Gefunden und behoben auf dem Weg: `beuge_finger` beugt zum Handteller des
  Käfigs, die Prüfung der Bewegung misst gegen ihre Handfläche (vom Daumen weg gekippt, 19 Grad daneben), Mittel- und
  Endglieder standen 13 bis 18 Grad zur Seite; bei 40 Grad drehte die Hand 33 Grad gegen den Unterarm (höchstens 30),
  mit 60 % im Unterarm nicht mehr. In der Suite: `apps/modeltool/tests/fahrer_passung.uis`.
- **Im Spiel** (`game2_core/fahrer.rs`, `szene.rs`). Im Wagen sitzt die Figur jetzt am Steuer: die Stellungen aus
  `fahrer.jfs` als ein Clip von `lib/anim`, dessen Zeit die Drehung des Lenkrads ist (slerp je Knochen zwischen den
  beiden nächsten), an die Wurzel im Bezug des Wagens gesetzt; das Lenkrad dreht sich um seine Achse, bei vollem
  Einschlag 40 Grad, und die Hände gehen mit dem Kranz. `Wagen::lenkrad` folgt der Lenkung des Fahrzeugs mit 5 je
  Sekunde (die Tasten lenken sofort; nur für das Bild, nicht in Prüfsumme und Spielstand). Die Gruppe `gang` prüft die
  Datei und an der gebackenen Figur jedes Handgelenk an seinem Platz neben dem gedrehten Kranz (an den Stellungen 0,0000
  m, dazwischen höchstens 0,0055 m daneben), den Sinn der Drehung (links lenken senkt die linke Hand) und die Fersen auf
  dem Boden des Wagens (0,636 m). `game2 --bilder` zeichnet den Fahrer von seiner Tür, durch die Scheibe, von der
  Rückbank und seine Hände am Rad, geradeaus und während das Skript lenkt (`fahrer_*`, `fahrer_lenkt_*`). **Nicht
  gebaut**: Ein- und Aussteigen mit Übergang. Die Türen des Wagens sind Fugen auf der Wanne, keine Blätter, die
  aufgehen; ein Übergang ohne offene Tür ginge mit den Beinen durch die Wand. Dafür brauchte es Türblätter mit Angeln im
  Modell (und ihre Passung offen) und eine Bewegung über das Trittbrett mit Prüfung je Schlüsselpose: ein Lauf für sich.
- **Die Kameras der Bilder** (gefunden an den Bildern des Fahrers): `bilder.rs` (`kamera`) und das Startmenü gaben
  render3d die Senkrechte der Welt als „oben"; render3d will sie rechtwinklig zum Blick, und ein Blick 26 Grad nach
  unten wurde fast waagerecht gezeichnet. Jetzt rechtwinklig; damit ändern sich auch `werkstatt_vom_flur` (11 Grad nach
  unten) und `markt_rathaus` ein wenig.
- **AO in halber Auflösung (S19)** (`szene.rs`, `einstellen`; `--ao-voll` zeichnet sie voll wie bisher, damit dasselbe
  Programm beide misst). `game2 --bench` (Release, 1920 x 1080, RTX 2070 SUPER, die CPU von anderen Sitzungen zu 68 bis
  71 % belegt), Median / 95. / 99. Perzentil in ms, vorher → nachher: das gespielte Skript (6294 Bilder) die GPU 5,24 /
  6,71 / 8,70 → 4,36 / 5,78 / 6,12, das ganze Bild 6,03 / 7,75 / 11,24 → 5,21 / 6,57 / 7,28, der Durchgang mit AO, HDR
  und FXAA 2,05 → 1,15, Bilder über 6,94 ms (144/s) 1336 → 104; die Ansichten (GPU) Markt 4,64 / 4,95 / 5,00 → 3,85 /
  4,09 / 4,17, Werkstatt 5,03 / 5,46 / 5,83 → 4,10 / 4,47 / 4,70, hinter dem Wagen 4,52 / 4,83 / 4,87 → 3,73 / 3,98 /
  4,07; beim Laden mit Budget die GPU 1,91 / 6,49 / 7,43 → 1,38 / 3,67 / 3,70. Die Bilder (`--bilder`, dazu neu nah
  unter der Traufe und an Stufen und Sockel der Werkstatt): im Mittel 0,07 bis 0,64 Stufen Unterschied, höchstens 0,97 %
  der Pixel um mehr als 8; was sich unterscheidet, sind die dünnen Linien der Verdeckung an Fensterflügeln und Sprossen,
  mit halber Auflösung etwas weicher; Ecken, Sockel, Stufen und Traufe sehe ich gleich. Die vier Kaskaden bleiben.
- **Der Zeiger (S20)** (`app.rs`). Bei gehaltener rechter Maustaste verlangt die Ansicht des Spiels keinen Zeiger
  (`ui.cursor_next(CUR_NONE)` vor der `gpu_view`): verborgen ist nur der eigene Zeiger des Fensters über dem Spiel,
  solange gespielt wird und das Fenster aktiv ist; beim Loslassen, außerhalb des Fensters (dort endet die Fläche der
  Ansicht) und wenn das Fenster den Fokus verliert (das lässt die Tasten los), ist er wieder da. Nichts wird gefangen,
  begrenzt oder gesperrt; `lib/` brauchte nichts Neues (`CUR_NONE` gibt es auf jedem Ziel mit Zeiger). Ein Lauf mit
  Skript zeigt „Zeiger: verborgen/sichtbar" (`ui.cursor_at` am Zeiger); `tests/kamera.uis` prüft es mit der rechten
  Taste des Skripts: sichtbar, gehalten verborgen, außerhalb des Fensters sichtbar, wieder drinnen verborgen,
  losgelassen sichtbar, ebenso im Wagen. Das Gefühl prüft der Nutzer von Hand.

**Prüfungen.** `game2 --check` 1757 von 1757 (8 neu in `gang`) unter Windows und Linux (WSL, llvmpipe); `build_rs.py
test game2`: Windows 7 von 7 (die gebackene Welt, 82 s), Linux 7 von 7 (177 s); `build_rs.py test modeltool`: Windows 21
von 21 (598 s), Linux 21 von 21 (644 s), darin neu `fahrer_passung.uis` (38 / 39 s); `build_rs.py check` (Lint und
Clippy) bestanden. Prüfsummen: `game2 --sums` unverändert unter Windows und Linux (`nachbau=006df978590d9e47`,
`welt=c882b89c23aef972`, values=2649), die Zellen unverändert (`zellen checksum=e6d6f6877dbc3721`); `modeltool
--checksum`: Zeile 1 `ff9e060c8233c600`, Zeile 3 `cf0ebaee5f34a01e` und Zeile 4 `0c0398cc7a7dbcfd` unverändert, **Zeile
2 (die Stilprobe) `a374e8c1599a5e30 results=6593730` → `e21b7241aec343c3 results=6593754`** (der Wagen), gleich unter
Windows und Linux (WSL).

**Offen**: Ein- und Aussteigen mit Übergang (oben); das Lenkrad dreht bei vollem Einschlag nur 40 Grad (die Vorderräder
35; weiter hielten die Handgelenke nicht, ein Umgreifen gibt es nicht); `welt.py` nimmt `fahrer.jfs` in seinen Stempel
und backt neu, wenn sich die Pose ändert (das Backen liest sie nicht; die Liste der Ausnahmen gehört zu den Optionen von
`welt.py`, die ich nicht anfasse).

## Vor Welle 5: Stadt (Stand 10.12.2026)

Zweig `claude/g2v5-stadt` (von 45eb6d100), noch nicht gemergt: die Antworten S23 bis S26 für die Stadt. Bilder in
`C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5-stadt\` (`s26\`, `s23_s24\`, `s25_kirche\`, `s25_bahnhof\`).

- **Die schwebende Linie (S26).** Es war der Fahrdraht der Linie 240: `markt.jfs` baut die Stücke der Linie, deren Mitte im
  Bereich des Viertels liegt (x -342 bis -170), aber nur die Masten in ihm. So lief der Draht im Osten 12 m (Zelle -2,-1, bis
  -165,67/-27,75) und im Westen 19 m (Zelle -3,-1, ab -345,53/-9,22) über die Klemme des letzten Masts hinaus bis an das Ende
  der Schienen und endete in der Luft; die gepunktete Linie in den Bildern vom Rathaus ist dieser Draht (7 mm dick, darum
  gepunktet), die dunkle Linie darüber der Ausleger des Masts bei (-176,0, -19,6), dessen Mast knapp rechts außerhalb des
  Bildes steht (in einem Bild mit 62 statt 55 Grad ist er da: `s26\rathaus_spiel_weit_nachher.png`). Nicht render3d, nicht
  die Detailstufen: der Inhalt. Behoben in `stadt_bau.bahn_bauen(b, gehalten)`: ein Bereich, der allein eine Welt ist
  (`markt.jfs`: `draht_gehalten`), spannt den Draht nur von der Klemme seines ersten bis zu der seines letzten Masts; die Läufe
  der Zellen der Stadt enden mit ihm weiter am Rand der Zelle (die Masten dahinter baut die Zelle daneben; in der ganzen Welt
  aus allen Zellen ist er gehalten). `--test stadt` prüft, dass jedes Ende des Drahts im Viertel in einer Klemme oder am
  nächsten Stück liegt. Der Ausleger am Bildrand bleibt (er ist gehalten): wenn er stört, ist es die Kamera des Bilds
  (`game2/src/bilder.rs`), nicht die Stadt. Bilder: `s26\rathaus_spiel_vorher/nachher.png` (dieselbe Kamera wie im Spiel in
  modeltool), `rand_vorher_nachher.png` (der rechte Rand, dreifach), `ost_nah_vorher/nachher.png` (das Ende des Drahts von
  der Straße), `zoom_vorher/nachher.png`; im Spiel `s26\spiel\markt_rathaus_*.png` (game2 --bilder, neu gebacken).
- **Drehen und Verschieben in einem Schritt (S23).** modeltool hat `m.transform(schritte)`: `[["move", x, y, z],
  ["rotate_y", Grad], ...]` (auch `rotate_x`, `rotate_z`, `rotate`, `scale`, `mirror`) als eine Abbildung, ein Mesh statt eines
  je Schritt; Drehen und dann Verschieben setzt die Punkte bitgleich wie `rotate_y(..).move(..)`. Die Stadt bringt damit jedes
  Teil an seinen Platz: die Bezüge der Fassaden (`haus._links_s`, `_rechts_s`, `_hinten_s`), die Fenster
  (`fassade.fenster(.., {lege})`: vom Bezug des Fensters bis an die Seite des Hauses in einem Schritt), Giebel, Reklamen, die
  Häuser in die Stadt, Stilprobe, Sonderbauten, Masten. Der Bericht von modeltool nennt die Dreiecke mit Zwischenständen
  (`arena_triangles`, bei `--waende` eine Zeile), `stadt_zellen.py` je Zelle.
- **Das Fenster der Stilprobe an jeder Seite, die man sieht (S23).** Die freien Stücke zwischen Nachbarn (`teil`), freie
  Giebel und ihre Luken (Satteldach, Mansarde, der Giebel zur Straße) und Zwickel an der Straße haben jetzt das Fenster der
  Stilprobe (Flügel, Sprossen, Oberlicht, Gardinen), an Seiten mit Läden, wo sie neben dem Fenster Platz haben (bis 10 cm vor
  das Ende des freien Stücks, hinten das Fallrohr frei: `haus._teil_platz`); Ecken und freie Seiten hatten es schon. Zum Hof
  bleibt das schlichte (`fenster_leicht`): Rückseiten, der hintere Giebel, Ställe im Weiler.
- **Reklamen (S24).** Höchstens eine je Brandwand, und nur auf etwa jeder zweiten freien (aus dem Samen des Hauses und der
  Seite). Die übrige freie Brandwand trägt **Maueranker** an ihren Balkenlagen (den Böden der Geschosse, der Traufe, im Giebel
  alle 2,2 m), alle 1,8 m ein Splint aus Flacheisen, 80 cm hoch, mit dem Kopf des Ankers; wo das Dach oder die Abdeckung des
  Nachbarn die Lage deckt, bis 50 cm tiefer oder einen Meter höher. So bleibt auch eine Brandwand ohne Reklame ohne kahles
  Feld von 2,5 m (die Prüfung der Wände findet keins), und die Reklamen sind wieder etwas Besonderes (vorher bis drei auf
  jeder freien Brandwand). Bilder: `s23_s24\ecke_hohe_strasse_vorher/nachher.png` (die Seite des grünen Hauses: schlichte
  Fenster | Fenster der Stilprobe mit Läden; sein Giebel: die Reklame „Möbel" | Maueranker), `nah_seite_og_vorher_nachher.png`,
  `nah_seite_eg_*`, `nah_anker_*` (aus der Nähe, 3 cm über 15 Pixel), `schraeg_m3_m1_*`, `ecke_markt_west_*`, `befund_*`
  (die Kameras der Seiten der Runde nach Welle 4).
- **Zwickel, die eine Seite nicht kannte.** Was eine Seite deckt (`stadt_bau.deckung`), suchte den Nachbarn eines Zwickels
  über `sp.fugen` auf den unversetzten Bauplätzen; `haeuser()` baut Zwickel aber nach den versetzten (an schmalen Gassen 70 cm
  zurück). In Zelle -3,0 stand so ein Zwickel vor einer Seite, deren Fenster hinter ihm lagen (die Regel, die Bänke und Rahmen
  von Fenstern in Zwickeln erlaubt, verbarg das bisher); erst die neuen Läden steckten sichtbar in ihm (192 Befunde). Jetzt
  sucht `deckung` den Nachbarn wie `haeuser()`, und an einer Biegung rechnet sie, wie weit die schräge Rückseite des Zwickels
  12 cm vor der Wand nach hinten reicht.
- **Kirche und Bahnhof (S25).** Die Stadtkirche: Kaff- und Traufgesims um Schiff und Chor, Wimperge über Süd- und Westportal,
  hohe Fenster an den Enden des Schiffs neben Turm und Chor, die Nordseite und der Schluss des Chors mit Fenstern; am Turm ein
  Fenster in die Halle nach Süden und Norden, Blendnischen neben Fenster und Portal, ein Gurtgesims, darüber drei Blendnischen
  (in der mittleren ein Lichtschlitz), neben den Uhren Nischen, unter ihnen ein Schlitz, im Norden drei Nischen, ein Gesims über
  den Schallöffnungen; im Ostgiebel eine gestaffelte Blendarkade über dem Dach des Chors und ein Okulus, im Westgiebel neben dem
  Turm je eine Nische. Die Nischen hell verputzt wie in der Backsteingotik (ohne Putz sah man sie im Licht von vorn kaum). Der
  Körper unter dem Dach des Schiffs endet im Osten hinter dem Giebel (sonst füllte er dessen Nischen). Der Bahnhof: die Flügel
  mit sechs Achsen ringsum (vorher fünf, an den Enden zwei), in den Flanken der Halle über den Walmen der Flügel je vier
  Fenster, zum Platz zwei schmalere Bogenfenster neben dem großen und zwei Fenster neben den Türen, im Giebel Lisenen und ein
  Ochsenauge, zum Bahnsteig Fenster neben den Türen, über seinem Dach ein Bogenfenster mit zwei kleineren daneben, Lisenen an
  den Ecken der Halle. `waende.txt` hat keine Ausnahme mehr und prüft auch die Räume unter den Dächern der Kirche; beide allein
  (`einzelstueck.jfs`, `--test stadt`) und in ihren Zellen (-2,-1, -6,0): 0 Befunde der Passung und der Wände. Ein Schriftzug
  am Bahnhof fehlt noch (der Name der Stadt ist offen).
- **Gemessen** (Release-Build, Windows, `stadt_zellen.py`, je Zelle ein Lauf mit Passung und Prüfung der Wände, 25 m Rand):
  72 Zellen (die 66 der Stadt und 6 des Weilers), 905 Häuser, 478 Höfe, **0 Befunde der Passung und 0 der Wände in jeder Zelle**
  (ohne Ausnahme), 43,6 Millionen Dreiecke (nach Welle 4 zusammengeführt 42,5), 2 701 Instanzen, alle nacheinander 31 min. Die
  dichten Zellen vorher (der Stand 45eb6d100, gemessen mit demselben modeltool) und nachher, Dreiecke der Zelle und Dreiecke mit
  Zwischenständen eines Laufs (die Grenze: 24 Millionen):

  | Zelle | Dreiecke vorher | nachher | Zwischenstände vorher | nachher |
  | --- | --- | --- | --- | --- |
  | -2,0 | 2 476 172 | 2 645 918 | 22 144 654 | 19 808 180 |
  | -4,-1 | 2 401 996 | 2 563 140 | 21 693 638 | 19 408 252 |
  | -2,-2 | 2 519 546 | 2 498 640 | 19 837 000 | 17 490 268 |
  | -1,-1 | 2 251 728 | 2 404 066 | 19 191 336 | 17 269 060 |
  | -3,-1 | 1 945 068 | 2 059 926 | 17 477 180 | 15 562 720 |
  | -3,0 | 1 898 918 | 1 974 754 | 17 558 968 | 15 339 520 |

  Die Budgets halten: die dichteste Zelle -2,0 mit 2,65 Millionen Dreiecken (Budget 3,5) und 193 Instanzen (400); ein Lauf
  bleibt mit den Fenstern der Stilprobe an jeder sichtbaren Seite bei höchstens 19,8 statt 22,1 Millionen (in -2,-2 weniger
  Dreiecke als vorher: dort fielen große Reklamen weg). Die Tabelle je Zelle: `JFLib-wip-archiv\g2v5-stadt\zellen.txt`.
- **Prüfsummen**: `modeltool --checksum` Zeilen 1, 2 und 4 unverändert (`ff9e060c8233c600 results=234941`,
  `a374e8c1599a5e30 results=6593730`, `pflanzen 0c0398cc7a7dbcfd results=2420774`), Zeile 3 `stadt` vorher
  `cf0ebaee5f34a01e results=19734663`, jetzt `cc601bf09818ff7a results=23662990` (die Fenster, Anker, Reklamen, Zwickel und der
  Draht des Marktviertels), unter Linux (WSL, Ubuntu 24.04) dieselben vier Zeilen. Die Zellen des Marktviertels (welt.txt)
  `zellen checksum=23a3fb6563d7e9d4` (vorher `e6d6f6877dbc3721`; Windows); `game2 --sums` unverändert (`nachbau=006df978590d9e47`,
  `welt=c882b89c23aef972 values=2649`: die Fahrt geht nicht an den geänderten Wänden entlang); `game2 --check` 1749 von 1749.
- **Tests**: `modeltool --test stadt` 100 von 100, Windows und Linux (vorher 87; neu: `m.transform` gegen von Hand gerechnete
  Ecken, bitgleich mit der Kette zweier Methoden, ein Mesh statt zweier, seine Meldungen; die Enden des Drahts; Kirche und
  Bahnhof allein ohne kahle Wand); `waende.uis` (Erlenried, Zelle 4,6) und `stadt_passung.uis` (das Marktviertel) mit Exit 0,
  Linux ebenso `waende`; `python build_rs.py check` (Lint, Clippy) grün.
- **Offen**: ein Schriftzug am Bahnhof (der Name der Stadt); die Maueranker sind Splinte einer Form (S- und X-Anker wären
  möglich); die Kamera des Bilds `markt_rathaus` schneidet den Mast am Rand ab (die Linie dort ist sein Ausleger).

## Vor Welle 5: Welt und Grün (Stand 10.12.2026)

Zweig `claude/g2v5-gruen` (Basis 45eb6d100), noch nicht gemergt: S21 (dichtere Kronen) und S22 (die ganze Stadt als eine Welt,
das Hochladen einer dichten Zelle verteilt). Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5-gruen\`. In
`apps/game2/src` angefasst, nur für das Laden der größeren Welt: `welt.rs`, `szene.rs` (`zellen_laden`, die Platte des Bodens,
Budgets, Reserve und Freigeben der Zellen, die Flügel der Tür, wenn ihre Zelle geht, `alles_da`; nicht Licht, Einstellungen des
Bildes und Kamera), `app.rs` (die Grenzen und ein Boden zwischen den Zellen), `bilder.rs` und `messung.rs` (warten auf die Zellen
des Streamers statt auf alle des Pakets; der neue Teil `stadt`); dazu `crates/game2_core/welt.rs` (`grenzen_bei`).

- **Kronen (S21)** (`content/pflanzen/arten.jfs`, `baum.jfs`, README dort). Die **Linde** hat 16 Massen und die des Leittriebs
  statt 11 und 1, etwas größer (0,36 statt 0,34 des Kronenradius), höher (Kissen 0,95 statt 0,8) und ganz nach innen gerückt
  (Lücke 0 statt 0,12), zwischen 6 und 80 % der Kronenhöhe, je 6 Klumpen mit 8 Blattkarten; die Hülle `ei` wird nach oben doppelt
  so stark schmaler, der Kronenradius 4,5 statt 4,3 m. Die Massen überlappen einander, durch die Krone sieht man keinen Himmel mehr,
  nur am Rand bleiben kleine Lücken; jede Masse ist oben hell und unten dunkel. Die **Kastanie** hat 9 statt 8 Massen, etwas
  größer und höher (0,43, Kissen 0,76): dichter, ihre Massen bleiben zu sehen. Platane und Obstbäume sind Bit für Bit wie vorher.
  `masse()`: Linde 16,9 / 5,6 m (vorher 16,5 / 5,8), Kastanie 13,6 / 9,1 m (13,5 / 9,2); die Stämme unverändert. Dreiecke (Samen
  1): Linde 44 608 (38 900), Kastanie 30 460 (27 348), Budget 48 000. Die Passung jedes Modells 0 Befunde; `modeltool --test
  pflanzen` 531 von 531, `--test pflanzen_samen` 3 249 von 3 249 (487 Pflanzen). Das Marktviertel hat keine Linde und keine
  Kastanie: seine Zellen (`zellen checksum=e6d6f6877dbc3721`) und die dritte Zeile von modeltool bleiben. Weil die Stadt ihre
  Bäume nach `masse()` in den Platz einpasst, lief die Prüfung der ganzen Stadt (`stadt_zellen.py`, je Zelle Passung und Wände):
  72 Zellen, 905 Häuser, 43,3 Millionen Dreiecke (vorher 42,5), **0 Zellen mit Befund** (21 min).
- **Eine Zelle je Lauf, was sie besitzt** (modeltool `--eine-zelle`, `--umgebung`): Die Runde nach Welle 4 hängte Läufe von
  `stadt.jfs` mit `--nur-zellen` an; dabei fiel weg, was ein Haus über seine Zelle hinaus baut (Hof, Rückwand, Schuppen: der Lauf
  von −4,−1 verlor so 155 000 Dreiecke in −5,−1, der von −3,−1 1 278 Instanzen), denn kein anderer Lauf baut es. Jetzt baut
  `content/welt/zelle.jfs` eine Zelle wie `stadt.jfs`, aber ohne den Boden der Nachbarn, und alles des Laufs kommt in seine Zelle;
  `content/welt/umgebung.jfs` gibt den Boden, die Brücken und Gleise der acht Nachbarn nur für die Kanten der Kollision. Gemessen
  sind an den Grenzen rund 80 % der Kanten aktiv, im alten Weg ebenso (der Boden der Stadt sind Platten, deren Seiten sich dort
  treffen). Texturen, die die Welt nach ihrer Quelle schon hat (`quellen.txt`), werden nicht noch einmal kodiert.
- **`welt.py --stadt`** backt die 72 Zellen von `stadt_zellen.py` in `build/game2-stadt` (60 min, 1,02 GB: 517,5 MB Zellen, 361
  Texturen mit 504,9 MB; 45,5 Millionen Dreiecke; `zellen checksum=a9c3443ee41152da`), dazu Werkstatt, Figur, Wagen und Anker des
  Viertels. `game2 --welt build/game2-stadt` spielt in ihr: Der Streamer lädt bis 260 m und verwirft ab 380 m, der Ursprung folgt
  der Kamera, die Grenzen sind die der Welt, wo zwischen Stadt und Weiler keine Zelle liegt, trägt ein Boden auf der Höhe der Platte.
  Die Vorgabe bleibt das Viertel.
- **Das Hochladen verteilt** (`CellScene::set_mesh_bytes_per_update`, das Spiel nimmt 4 MB je Bild): Eine dichte Zelle (bis 160 MB
  Ecken und Indizes) geht in 40 Bildern hoch und erst mit dem letzten ganz ins Bild; dazu gibt der Streamer verworfene Zellen und
  CellScene die Dateien der Texturen auf einem Arbeitsthread frei (`set_drop_off_thread`: vorher 35 bis 53 ms im Bild des
  Verwerfens), und die Pools der Meshes bekommen vorab Platz für die 28 größten Zellen (`reserve_meshes`: eine Verdopplung kostete
  0,7 s). Im Flug über die Stadt das Nachladen je Bild vorher bis 225 bis 771 ms (99 %: 29 bis 40 ms), mit den Einstellungen des
  Spiels höchstens 9,9 bis 12,3 ms (99 %: 4,9 bis 6,9 ms) ([GAMECORE.md, Die ganze Stadt als eine Welt](GAMECORE.md#die-ganze-stadt-als-eine-welt-spiel-2-vor-welle-5)).
- **Im Spiel** (`game2 --bench --bench-teil stadt`, die Strecke der Straßenbahn): gehen 15,9 ms im Median (GPU 9,5), fahren 14,5
  (GPU 8,6), fliegen 13,8 (GPU 7,1); keine Zelle bis 40 m fehlte je (das Dekodieren hält mit, ein schnelleres ist nicht gebaut).
  Bis zu 31 Zellen gleichzeitig: 4,3 GB Speicher, 2,1 GB Meshes und 505 MB Texturen auf der GPU. Was bremst, sind jetzt die
  Instanzen (bis 20 000 je Zelle, 300 000 bis 400 000 im Bild: die Szene vorbereiten 5,6 ms, Spitzen bis 128 ms, wenn Zellen kommen
  und gehen) und die Dreiecke (GPU 7 bis 11 ms statt 4 bis 5 im Viertel).

**Prüfungen** (Windows): `game2 --check` 1749 von 1749 im Viertel und in der ganzen Stadt; `render3dtest --test
cellmeshes,cells,celllods` grün (neu `cellmeshes`, Voll und Basis); `gametest --test assets,cells,cells2` 383 759 von 383 759 (neu
in `assets`: das Freigeben nebenher); `modeltool --test zellen` 2419 von 2419; `build_rs.py test game2` unter Windows und Linux je
7 von 7, `test modeltool` (Windows) 20 von 20, `test render3dtest` (Windows, mit der Validierung) 54 von 54. **Prüfsummen**: modeltool Zeile 1
`ff9e060c8233c600`, 2 `a374e8c1599a5e30`, 3 `cf0ebaee5f34a01e results=19734663` (alle unverändert), Zeile 4 `pflanzen
checksum=cbe7e95df6e52b02 results=2489828` (vorher `0c0398cc7a7dbcfd results=2420774`); `game2 --sums` `nachbau=006df978590d9e47`,
`welt=c882b89c23aef972` (unverändert), in der ganzen Stadt `welt=159302bf98d63ce2` (die Zellen am Markt tragen dort alle Häuser);
gametest `checksum=8edfe993e4ffcb65`, `storysum=cceb36ebd708b800`, `cellsum=438b7aa7a1bfaeda`, `cells2sum=d8ad5a6543da00be`
(unverändert). Die vier Zeilen von modeltool und beide Summen von game2 (Viertel und ganze Stadt) unter Linux (WSL) dieselben.
`python build_rs.py check` (Regeln, Clippy) grün, `gendoc --check` aktuell, `cargo check -p jflib` für Windows, Linux, wasm32 und
Android mit und ohne `std` grün.

**Bilder**: `vorher\linde\`, `nachher\linde\` (und `kastanie`): `beauty_front`, `_side`, `_34`, `_close`, `_nah`, `_rand`,
`_rinde`, `_fern`, `beauty_sheet`; `vorher\reihe\`, `nachher\reihe\` (alle Arten nebeneinander, `reihe_auge_morgen` in Augenhöhe);
`vorher\kirchplatz\`, `nachher\kirchplatz\` (die Zelle −2,−1 mit dem Kirchplatz: von oben, schräg, vom Markt); `stadt\spiel\` (das
Spiel in der ganzen Stadt, `game2 --bilder`).

**Offen / Vorschläge**: Teile eines Materials in den Zellen zusammenfassen und Detailstufen (`--stufen`) für die ganze Stadt, bevor
sie die Vorgabe wird; die CPU-Kopie der Meshes freigeben (die Hälfte der 4,3 GB); ein Boden ohne Seitenflächen an den Zellgrenzen
(Stadt); ein Lauf des Flugs zeigte einmal nur 32 von 91 Zellen (Ursache nicht gefunden); die ganze Stadt backt 60 min, das Viertel
4 min: für die Tests bleibt das Viertel.

## Vor Welle 5: zusammengeführt (Stand 10.12.2026)

Zweig `claude/g2-welle5` (Basis 45eb6d100; origin/main stand still): die Zweige `claude/g2v5-spiel` (a), `claude/g2v5-stadt` (c)
und `claude/g2v5-gruen` (b) gemergt. Konflikte gab es in den Abschnitten am Ende dieser Datei und im README von modeltool (beide
Seiten behalten) und in `apps/game2/src/szene.rs`: a's `ao_halb()` steht neben b's Budgets der Meshes, der Wagen als Platzhalter
hat kein Lenkrad, die Tür dort keine Flügel. Dazu vom Koordinator:

- **Die Pools der Meshes an der Grenze des Geräts** (render3d, `store.rs`): Unter Linux (WSL) schlug `game2 --check` (bild) mit
  „bind group: buffer range" fehl. b reserviert vorab Platz für die größten Zellen (`reserve_meshes`); mit c's dichteren Zellen
  des Markts wuchs der Pool der 16-Bit-Indizes über das, was das Gerät als einen Storage-Puffer bindet
  (`Limits::max_storage_binding`), und jede Szene bindet jeden Pool ganz. Jetzt wächst ein Pool höchstens bis zu dieser Grenze:
  `reserve` meldet darüber hinaus einen Fehler, `reserve_total` hält an ihr an. Danach unter Linux 1757 von 1757. Einen eigenen
  Test in render3dtest gibt es nicht (er bräuchte auf Karten mit großer Grenze Puffer von mehreren GB); abgedeckt ist der Fall durch
  `game2 --check` auf einem Gerät mit kleiner Grenze wie WSL.
- **`welt.py`**: `fahrer.jfs` gehört nicht mehr in den Stempel (a's offener Punkt); eine andere Pose des Fahrers backt die Welt
  nicht neu.
- **Die ganze Stadt mit allen drei Zweigen** (`welt.py --stadt --release`, Windows): 72 Zellen, 235 812 Instanzen, 46,8 Millionen
  Dreiecke (b allein 45,5: dazu c's Fenster, Anker, Reklamen und der Draht), Zellen 512,0 MB, Texturen 504,9 MB (361), zusammen
  1017 MB, 62 min; `zellen checksum=3c79ba8500108207` (b allein `a9c3443ee41152da`). Darin `game2 --welt build/game2-stadt
  --check` 1757 von 1757, `--sums` `welt=159302bf98d63ce2` wie bei b, `--bilder` 42 Bilder ohne Befund; in `markt_rathaus` stehen
  dort die Häuser der Nachbarzellen hinter dem Ausleger des Masts am rechten Rand, er schwebt nicht mehr vor dem Himmel. Die Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5-merge\stadt_spiel\`.

Prüfsummen auf diesem Stand, gleich unter Windows und Linux (WSL):

- modeltool: Zeile 1 `ff9e060c8233c600 results=234941` (unverändert), Zeile 2 (Stilprobe) `e21b7241aec343c3 results=6593754`
  (a: der Wagen), Zeile 3 `stadt checksum=cc601bf09818ff7a results=23662990` (c), Zeile 4 `pflanzen checksum=cbe7e95df6e52b02
  results=2489828` (b).
- `game2 --sums` im Viertel: `nachbau=006df978590d9e47`, `welt=c882b89c23aef972` (values=2649, unverändert). Die Zellen des
  Marktviertels: `zellen checksum=23a3fb6563d7e9d4` (wie bei c).
- `game2 --check`: 1757 von 1757 im Viertel unter Windows und Linux.

`python build_rs.py check` (Regeln, Clippy) grün, `gendoc --check` aktuell, `cargo check -p jflib` für Windows, Linux, wasm32 und
Android mit und ohne `std` grün. Die volle Testreihe auf 1805e4859 (Windows und Linux, 106 min): 1640 von 1647 Skripten, nur die
bekannten Fehler (jfWord `rich_fields` und `rich_field_remove` je zweimal, fonttest `selftest` zweimal, audiotest `play` unter
Windows: der Ton erreicht das Gerät über die Rückschleife); game2, modeltool, render3dtest und gametest bestanden auf beiden.

Offene Fragen an den Nutzer aus dieser Runde: die Kamera von `markt_rathaus` im Viertel (der Ausleger des Masts am Rand); die Form
der Maueranker (Splinte, S- oder X-Anker); der Schriftzug am Bahnhof (wartet auf den Namen der Stadt); was die ganze Stadt flüssiger
macht (Teile eines Materials zusammenfassen und Detailstufen beim Backen, die CPU-Kopie der Meshes freigeben); ein Boden ohne
Seitenflächen an den Zellgrenzen. Ein Lauf des Flugs mit nur 32 von 91 Zellen ist nicht erklärt. In der Ansicht `haende` steht
der Daumen innen etwas neben dem Kranz.

## Vor Welle 5: Kleinigkeiten (Stand 10.12.2026)

Zweig `claude/g2v5b-klein` (Basis 0670257be), noch nicht gemergt: S28 (Kamera und Daumen), S29 (Maueranker gemischt), S30
(Gerbersheim am Bahnhof). Kein Rust in `lib/`. Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5b-klein\` (`s28_kamera\`,
`s28_daumen\probe\`, `s28_daumen\spiel\`, `s29_anker\`, `s30_bahnhof\`).

- **Die Kamera von `markt_rathaus` (S28)** (`game2/src/bilder.rs`). Der Ausleger des Masts bei (-176,0, -19,6) ragte am rechten
  Rand 76 Pixel ins Bild (dort ist ein Grad rund 34 Pixel), der Mast knapp außerhalb. Die Kamera dreht sich jetzt um 4 Grad
  nach links um ihr Auge (`RATHAUS_DREHUNG`): Mast, Ausleger und Draht sind mit Abstand draußen; Rathaus, das Fachwerkhaus
  links (jetzt mehr davon) und die beiden Figuren bleiben, links schneidet der Rand die Säule des Brunnens an. Die übrigen
  Ansichten von `--bilder` im Viertel zeigen am Rand des gebackenen Bereichs nichts Schwebendes; `hafnergasse`, `fahrer_vorn`
  und `fahrer_lenkt_vorn` blicken eine Gasse hinunter auf den leeren Boden hinter dem Viertel (sein Ende, kein schwebendes
  Stück; in der ganzen Stadt stehen dort Häuser).
- **Der Daumen am Kranz (S28)** (`content/spiel/fahrer_probe.jfs`, Daten in `fahrer.jfs`). Beide Daumen standen 17 mm über dem
  Kranz: `daumen_auf` spreizte sie 25 Grad vom Zeigefinger und suchte die Drehung zur Handfläche zwischen -50 und 0 Grad,
  fand dort keine Berührung und blieb am Ende des Bereichs stehen. Jetzt legt das Skript den Daumen in drei Halbierungen auf:
  aus der freien Spreizung zum Zeigefinger hin, bis die Kuppe auf dem Rohr liegt (-9,5 Grad), das Grundgelenk zum Kranz
  gebeugt, bis das Endgelenk 4 mm über ihm steht (7 Grad), das Endglied zurück, bis sein Ballen auf dem Rohr liegt und nicht
  in ihm (16 Grad, leicht überstreckt wie ein Daumen, der auf etwas drückt). Der Daumen liegt oben auf dem Kranz zu 12 Uhr hin,
  der Ballen des Endglieds 60 % seiner Länge vor dem Gelenk auf, die Spitze 1,3 mm darüber; in allen fünf Stellungen gleich
  zur Hand. In `fahrer.jfs` ändern sich nur `thumb_01` bis `thumb_03`. **Passung 0 Befunde** (1630 Stücke), **Bewegung 0
  Befunde** (5 Figuren, 135 Posen). Die Kameras der Hände drehen mit `--param stellung=N` mit dem Rad, neu ist je Hand eine
  entlang des Kranzes von 12 Uhr her (`hand_*_kranz`). Der Wagen der Stilprobe bleibt (Zeile 2 von `--checksum` unverändert).
- **Maueranker gemischt (S29)** (`content/stadt/haus.jfs`, `maueranker.jfs`). Jedes Haus nimmt nach seinem Samen eine von drei
  Formen (`anker_form`, ein eigener Strom; `plan().anker`, Vorgabe `anker`), auf beiden Seiten dieselbe: den Splint wie in der
  ersten Vorrunde (Flacheisen 10 x 80 cm mit dem Kopf des Ankers), den **S-Anker** (Flacheisen 4,5 cm breit, 2,2 cm dick, 57
  cm hoch, zwei Bögen von 285 Grad, die Enden 7 cm vor der Mitte; mit 300 Grad las er sich wie eine 8; in der Mitte das Auge
  des Zugankers mit seinem Ende) oder den **X-Anker** (zwei gekreuzte Flacheisen von 62 cm, darauf eine Platte über Eck und die
  Mutter; 49 cm breit und hoch). Jede Form sucht so viel freie Wand, wie sie braucht, an denselben Balkenlagen alle 1,8 m; S und
  X liegen mit dem Rücken 5 mm im Putz, im Giebel (dort steht der Körper unter dem Dach 1 cm hinter der Grenze) 3 mm in ihm
  (der erste Bau schwebte dort 5 mm: 19 Befunde). Brandwände sind auch an Fachwerkhäusern verputzt; die Regel der Passung
  erlaubt Anker nicht mehr in `fachwerk` und `gefach`: ein Anker auf einem Balken wäre ein Befund (es gibt keinen). Im
  Marktviertel tragen 19 Wände Anker aller drei Formen, ihre Dreiecke 37 940 (der S-Anker hat mit seinen Bögen rund 1 080 je
  Stück, der X-Anker 350, der Splint 72). `maueranker.jfs` zeigt je Form ein hohes Haus zwischen zwei niedrigen (Putz,
  Fachwerk, Backstein): Passung 0 Befunde.
- **Die Prüfung der kahlen Wände sieht dünne Eisen** (modeltool `walls.rs`). Mit S- und X-Ankern fand die ganze Stadt auf drei
  Brandwänden mit Ankern kahle Quadrate von 2,5 m (Zellen -1,-2, -2,0, -2,1): eine Zelle war kahl, wenn keiner ihrer fünf
  Strahlen (die Mitte und vier Punkte 8,75 cm schräg daneben, gemacht für Teile ab 9 cm) etwas traf; die Flacheisen sind 4 bis
  5 cm breit, die Stäbe des X laufen entlang der Diagonalen dieses Musters, 12 cm zwischen seinen Strahlen. Auf einer Wand mit
  einem kahlen Quadrat fragt die Prüfung jetzt jede kahle Zelle noch einmal mit 36 Strahlen (6 x 6, 4,2 cm auseinander);
  Wände ohne ein solches Quadrat behalten die fünf, die Zeit bleibt. Sie kann nur weniger finden als vorher. Mehr Stellen,
  kleinere Anker oder eine höhere Suche in der Grammatik halfen nicht (versucht und verworfen). `--test stadt` prüft es an
  einem Eisen von 5 cm entlang der Diagonalen einer kahlen Wand, das die fünf Strahlen nie treffen.
- **Gerbersheim am Bahnhof (S30)** (`stadtplan.NAME`, `bahnhof.jfs`, `schild.jfs`: Arten `bahnhof` und `bahnsteig`). Bisher
  nannte kein Inhalt die Stadt; der Name steht jetzt an einer Stelle, die jeder nimmt. Zum Platz ein **Fries aus gelbem
  Sandstein** über den drei Türen der Halle (11,54 x 0,84 m, von Gewände zu Gewände der äußeren Türen, er trägt die Sohlbänke
  der Bogenfenster), darauf erhabene Versalien aus Gusseisen in DejaVu Serif Bold, 434 mm hoch, 2,5 cm tief und gefast, weit
  gesperrt wie eine Inschrift (320 Tausendstel): dort, wo der Reisende vom Platz auf den Eingang zugeht, wie an
  Empfangsgebäuden um 1910; dunkel auf hellem Stein (Kontrast etwa 8 : 1) auch im Schatten des Morgens zu lesen, auf dem roten
  Sandstein der Gewände (4 : 1) kaum. Am Bahnsteig **zwei Tafeln aus weißer Emaille** (3,73 x 0,6 m, Inter SemiBold in
  Versalien, schwarz, beidseitig, schwarzer Rahmen), an zwei Flacheisen unter dem Träger des Dachs in den Feldern neben der
  mittleren Säule, die Unterkante 3,25 m über dem Bahnsteig: aus dem Zug und vom Bahnsteig zu lesen (die Wand der Halle über
  dem Dach sieht man unter ihm nicht). **Gefunden**: das Dach des Bahnsteigs lag seit Welle 4c gespiegelt im Gebäude
  (`rotate_y(90)` statt `-90`); über dem Bahnsteig standen nur Säulen und Träger, und an der Rückwand schimmerte das Zink in 5
  m Höhe durch die Mauer (in den Bildern von S25 die grauen Flecken). Die Passung sah es nicht, weil alle Teile `bahnhof *`
  ineinander stecken dürfen. Der Bahnhof allein: Passung 0 Befunde (4339 Stücke, 151 020 Dreiecke, davon 9 362 für den Namen).
  Er steht nicht im Marktviertel: seine Bilder kommen von `einzelstueck.jfs --param art=station` (neue Kameras).

**Prüfungen.** Die ganze Stadt (`stadt_zellen.py`, Release, Windows, je Zelle Passung und Wände, 25 m Rand): 72 Zellen, 905
Häuser, 46,0 Millionen Dreiecke, 2 701 Instanzen, **0 Zellen mit Befund**, 35 min; die dichteste Zelle -2,0 hat 2 835 194
Dreiecke (vorher 2 645 918: die Bögen der S-Anker; Budget 3,5 Millionen) und 21,1 Millionen mit Zwischenständen (vorher 19,8;
die Grenze 24). Die Tabelle: `JFLib-wip-archiv\g2v5b-klein\zellen.txt`. `modeltool --test stadt` 110 von 110 unter Windows
und Linux (vorher 100; neu: die drei Formen der Anker, der Name am Bahnhof, das Dach über dem Bahnsteig, das dünne Eisen der
Prüfung der Wände); `fahrer_passung.uis`,
`stadt_passung.uis` (das Marktviertel: Passung 0 Befunde, 35 107 Stücke) und `waende.uis` (Erlenried 4,6: 0 Befunde) mit
Exit 0 (unter Linux ebenso `waende` und `fahrer_passung`); `game2 --check` 1757 von 1757 unter Windows und Linux (WSL,
llvmpipe); `python build_rs.py check` (Regeln, Clippy für Windows, Linux und Linux glibc) grün.

**Prüfsummen** (Windows und Linux (WSL) gleich): `modeltool --checksum` Zeile 1 `ff9e060c8233c600 results=234941`, Zeile 2
`e21b7241aec343c3 results=6593754` und Zeile 4 `pflanzen cbe7e95df6e52b02 results=2489828` unverändert, **Zeile 3 `stadt`
`cc601bf09818ff7a results=23662990` → `e7361058420e6a97 results=24023788`** (die Anker des Marktviertels); `game2 --sums`
unverändert (`nachbau=006df978590d9e47`, `welt=c882b89c23aef972`, values=2649); **die Zellen des Marktviertels (welt.txt)
`zellen checksum=23a3fb6563d7e9d4` → `7734daac9eb25adb`** (die Anker; Windows). Die ganze Stadt ist nicht neu gebacken (das
macht die Runde der ganzen Stadt).

**Offen / Vorschläge**: den Namen auch in `PACKAGE` (Beschreibung: „eine erfundene Kleinstadt“) und im Abschnitt „Inhalt“
dieser Datei („Name der Stadt: offen“) nennen; Schilder des Bahnhofs an den Enden des Bahnsteigs und ein „Bahnhof“ über dem
Namen, wenn gewünscht; der S-Anker könnte mit weniger Stücken je Bogen auskommen (heute 36). Ein- und Aussteigen bleibt eine
eigene Runde (S27).

## Vor Welle 5: die ganze Stadt (Stand 11.12.2026)

Zweig `claude/g2v5b-welt` (Basis 0670257be), noch nicht gemergt: S31, die ganze Stadt flüssig und die Welt des Spiels. Bilder und
Messungen in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5b-welt\`. In `apps/game2/content/stadt` nur der Boden angefasst
(`boden.jfs`, eine Zeile in `stadt_bau.jfs`); Häuser, Anker und Bahnhof sind Sache der anderen Runde. Was die Bibliothek dazu
bekam und alle Messungen: [GAMECORE.md, Die ganze Stadt flüssig](GAMECORE.md#die-ganze-stadt-flüssig-spiel-2-vor-welle-5-s31).

- **Die Welt des Spiels**: Das Fenster nimmt `game2-stadt` neben dem Programm, wenn `welt.py --stadt` sie gebacken und verlinkt
  hat, sonst das Viertel. `--check`, `--test`, `--sums`, `--bilder`, Skripte und die Messung bleiben im Viertel, außer mit
  `--welt` (und der Teil `stadt` der Messung). Das README von game2 sagt, wie man die Stadt backt und startet. Das Viertel wird
  zusammengefasst und mit offenen Grenzen gebacken, aber ohne Stufen (`welt.py --stufen`): Mit ihnen passten seine Meshes unter WSL
  nicht mehr in einen Storage-Puffer (`game2 --check`, `bild`).
- **Teile zusammengefasst** (modeltool `--zusammen 16`): je Material und Quadrat von 16 m ein Mesh; die Flügel der Tür der
  Werkstatt bleiben für sich (`--einzeln` mit ihrem Kasten aus `orte.jfs`). Die Stadt hat 25 743 Instanzen statt 235 812 (je
  Zelle höchstens 1 959 statt 21 409), in der Szene 20 000 statt 203 000; das Vorbereiten der Szene 3,0 statt 6,0 ms. 16 m statt 32 m: In vier dichten Zellen war die GPU mit 32 m
  langsamer (größere Kugeln sind seltener verdeckt), die CPU kaum schneller.
- **Detailstufen** für die ganze Stadt (`--stufen`, die Schwellen für einen Pixel am nächsten Punkt eines Meshes, nicht an
  seiner Mitte); das Spiel blendet sie über (Band 0,15). Sie kosten: 1,73 Mal so viele Dreiecke in den Meshes, 714 statt 512 MB
  Zellen, 4,1 statt 2,2 GB Meshes auf der GPU, 11 min mehr Backen, rund 1,4 ms CPU je Bild für das Überblenden. Gemessen bringen
  sie auf der RTX 2070 SUPER nichts: ohne sie (`game2 --ohne-stufen`) ist die GPU gleich schnell oder schneller (gehen 6,8 statt
  7,9 ms) und jedes Bild unter 17 ms, wenn Zellen kommen. Dazu zeigt die Messung der Stufen beim Gehen eine sichtbare Stelle: Der
  Sockel eines Hauses in 50 bis 60 m Entfernung verschwindet in der Stufe (die Wand steht bis zum Boden), der geometrische
  Fehler ist ein Pixel, der sichtbare ein Band von 10 Pixeln (`stufen_band0\ausschnitt_haus_mit_oben_ohne_unten.png`). Die Stufen
  bleiben an, wie S31 sie wollte; Vorschlag an den Nutzer: siehe die offenen Fragen.
- **Die CPU-Kopien frei**: Texturen sofort nach dem Hochladen, die Meshes einer Zelle, sobald sie in der Szene ist, auf dem
  Arbeitsthread des Streamers (im Bild freigegeben kosteten sie 90 bis 116 ms). Der Speicher der Zellen höchstens 2,5 bis 3,0 GB
  statt 4,5 GB (mit den Stufen und ohne Freigeben wären es 6,6 GB), der Prozess im Arbeitsspeicher 4,1 bis 5,1 GB statt 6,8 bis
  7,0 GB.
- **Der Boden an den Zellgrenzen**: Die Punkte der Platten auf den Grenzen rasten auf die des Nachbarn ein (`boden.jfs`), der
  Bäcker nimmt die Seitenflächen in den Ebenen des Rasters aus der Kollision (`--grenzen-offen`) und macht T-Stöße des Bodens
  flach. Aktive Kanten an den Grenzen: vorher 10 474 von 13 090 (80,0 %), jetzt 2 822 von 5 780 (48,8 %; die Seitenflächen
  zählen nicht mehr), die des Bodens 214 von 1 262 (17,0 %). Die Figur und der Wagen merkten von
  den aktiven Kanten schon vorher nichts (der Charakter-Controller und die Räder als Strahlen berühren sie nicht); eine Kiste, die
  ohne Reibung über die Grenze rutscht, blieb vorher an jeder Grenze hängen und kippte (0,8 m/s nach oben, 7,6 rad/s), jetzt
  rutscht sie durch (höchstens ein Hüpfer von 5 cm/s). Die neue Gruppe `game2 --test grenzen` prüft Figur, Wagen und Kiste.
- **Der Flug mit nur 32 von 91 Zellen** (die Runde davor): nachgestellt. Ohne Störung zeigten alter und neuer Flug alle 91
  Zellen. Mit Dateien, die für eine Weile nicht lesbar sind, blieb eine Zelle bis zum Verwerfen `Failed` und kam auf dem ganzen
  Durchgang nicht (alter Flug: 88 von 91, die drei Ausfälle nur als einzelne Zeilen, die die Messung nicht zählte). `plat::read_file`
  gibt `None`, wenn der Speicher für die Datei gerade nicht da ist (eine dichte Zelle sind 20 MB), vermutlich weil damals
  nebenher andere große Läufe den Speicher füllten. Bewiesen ist die Ursache nicht (kein Eintrag im Ereignisprotokoll), das
  Verhalten aber: Jetzt wird eine solche Zelle nach 60 Bildern neu gelesen (`Streamer::set_retry_failed`), und der Flug zählt
  fehlgeschlagene Zellen und endet mit Code 3 (`--zeigen`); mit derselben Störung kamen alle 91.
- **Die Ziele** (gemessen offscreen, CPU und GPU addiert; im Fenster überlappen sie): gehen im Median 11,2 ms (Ziel um 10;
  vorher 15,6), fahren 9,6 (14,1), fliegen 9,8 (14,4); die Bilder, in denen Zellen kommen, höchstens 34 bis 38 ms (vorher 49 bis
  60), davon 1 bis 3 je Teil über 33,3 ms; der Speicher der Zellen 2,5 bis 3,0 GB (Ziel deutlich unter 4,3). Ohne das Überblenden
  der Stufen (`--stufen-band 0`) 9,2 / 7,8 / 8,4 ms und höchstens 24 ms, ohne Stufen 8,1 / 6,9 / 7,5 ms und höchstens 17 ms.

**Prüfungen**: `game2 --check` im Viertel 1855 von 1855 unter Windows und Linux (WSL), in der ganzen Stadt 1855 von 1855 (Windows;
neu die Gruppe `grenzen` mit 98 Prüfungen); in der Welt von S22 scheitert `grenzen` an allen 8 Kisten. `gametest --test
cells3,assets,cells` 383 100 von 383 100 (Windows), `cells3` unter Linux 172 von 172 (die Zahl hängt bei Threads davon ab, wie
oft eine Zelle scheitert); `render3dtest --test cellfree,lodbias,levels,lods,cells,compressed,fade,celllods,cellmeshes` mit
Validierung grün (Voll und Basis, 0 Meldungen der Validierung); `modeltool --test zellen` 2628 von 2628; die Passung und die
Wände der ganzen Stadt (`stadt_zellen.py`, 24 min): 72 Zellen, 905 Häuser, 0 Zellen mit Befund. `build_rs.py test` unter
Windows: game2 7 von 7, modeltool 21 von 21, render3dtest 56 von 56, gametest 4 von 4; unter Linux ebenso (7, 21, 56, 4).
`python build_rs.py check` (Regeln, Clippy) grün, `gendoc --check` aktuell, `cargo check -p jflib` für Windows, Linux, wasm32 und
Android mit und ohne `std` grün.

**Prüfsummen**: modeltool Zeile 1 `ff9e060c8233c600 results=234941`, 2 `e21b7241aec343c3 results=6593754` und 4
`pflanzen checksum=cbe7e95df6e52b02 results=2489828` unverändert; Zeile 3 `stadt checksum=3a4d2845c249f6fe results=23662758`
(vorher `cc601bf09818ff7a results=23662990`: die Punkte des Bodens auf den Grenzen eingerastet). `game2 --sums` im Viertel
`nachbau=006df978590d9e47`, `welt=c882b89c23aef972` (values=2649), in der ganzen Stadt `welt=159302bf98d63ce2`, alle unverändert.
Die Zellen des Viertels `zellen checksum=cc86fe801603c165` (vorher `23a3fb6563d7e9d4`), der ganzen Stadt `5fde0ae801302260`
(vorher `3c79ba8500108207`). gametest `checksum=8edfe993e4ffcb65`, `storysum=cceb36ebd708b800`, `cellsum=438b7aa7a1bfaeda`,
`cells2sum=d8ad5a6543da00be` unverändert. Unter Linux (WSL) alle dieselben (modeltool, game2 im Viertel und in der Stadt, gametest).

**Bilder** (`C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5b-welt\`): `vorher\spiel\` und `nachher\spiel\` (`game2 --bilder` in der Welt von S22
und in der neuen Stadt, je 42): höchstens 0,62 % der Pixel um mehr als 8 anders (`werkstatt_traufe`, Kanten), nichts zu sehen.
`vergleich\markt\`, `vergleich\bahnhof\`, `vergleich\gasse\` (modeltool `--zeigen --gegen`, `_v1` vorher, `_v2` nachher,
`_unterschied` rot über 8): der Markt 0,29 bis 0,97 %, der Bahnhof 0,02 bis 0,16 %, die Gassen 0,29 bis 0,65 % der Pixel um mehr
als 8 anders, fast alles Kanten. Eine Stelle ist zu sehen: In der Webergasse stehen jetzt graue Bretter des Nachbarhauses vor der
Seitenwand des rosa Hauses (`vergleich\gasse\ausschnitt_webergasse_ecke_v1_oben_v2_unten.png`). Gesucht: Die Zelle −4,−1 für sich
gebacken, mit und ohne Zusammenfassen, mit dem alten und dem neuen Boden, mit dem alten modeltool und mit feineren Ecken
(`vergleich\gasse_*`), zeigt, dass beide Flächen bis auf einen Bruchteil eines Millimeters in einer Ebene liegen: Welche vorne ist,
entscheidet das Runden der Ecken in der Datei (das alte modeltool ohne Zusammenfassen: die Wand, jede andere Rundung: die
Bretter). Das ist eine Sache der Häuser (der anderen Runde). `stufen_band0\`, `stufen_band015\`, `stufen_faktor4\` (die drei
Orte, an denen die Stufen beim Gehen am meisten ändern: `stufen_K_mit`, `_ohne`, `_unterschied`), dazu
`stufen_band0\ausschnitt_haus_mit_oben_ohne_unten.png` (der Sockel) und `ausschnitt_ferne_mit_oben_ohne_unten.png`.

**Offen / Fragen an den Nutzer**: (1) Die Stufen: Standard lassen, wie S31 es sagte, oder ausschalten (`welt.py --stadt
--ohne-stufen`)? Auf dieser Grafikkarte ist die Stadt ohne sie schneller (gehen 8,1 statt 11,2 ms, Bilder mit neuen Zellen 15 statt
34 bis 38 ms), braucht 1,7 GB weniger auf der GPU, und der Sockel fehlt nirgends; ob sie auf schwächeren GPUs tragen, ist nicht gemessen (keine
anderen Maschinen in dieser Runde). (2) Wenn die Stufen bleiben: der Fehler zweiseitig messen (der Sockel), und das Überblenden
in render3d billiger machen (1,4 ms je Bild, die Spitzen von 34 bis 38 ms). (3) Die Bretter in der Webergasse (die Häuser).
(4) Was im Speicher bleibt, ist die Kollision; nur die nahen Zellen bräuchten sie. (5) Die Ecke von vier Zellen für eine rutschende
Kiste (seit dem 23.12.2026 behoben, ein Fehler der Physik).

## Vor Welle 5: zweite Vorrunde zusammengeführt (Stand 11.12.2026)

Die Zweige `claude/g2v5b-klein` (S28 bis S30) und `claude/g2v5b-welt` (S31) auf `claude/g2-vorrunde2` (Basis 0670257be, die
Zeilen S28 bis S31): die Kleinigkeiten vorgespult (b953d208d), die ganze Stadt gemergt (be0967b0b); ein Konflikt nur in dieser
Datei (beide Abschnitte angehängt). Der Name der Stadt steht jetzt auch unter „Inhalt“ und in `apps/game2/PACKAGE`.

**Prüfsummen** (Windows = Linux): modeltool Zeile 1 `ff9e060c8233c600 results=234941`, Zeile 2 `e21b7241aec343c3
results=6593754` und Zeile 4 `cbe7e95df6e52b02 results=2489828` unverändert; Zeile 3 (stadt) `55b0fb50d8149653
results=24023556` (die Anker der Kleinigkeiten +360 798 Ergebnisse, die eingerasteten Bodenpunkte der ganzen Stadt −232).
`game2 --sums` unverändert: `nachbau=006df978590d9e47`, `welt=c882b89c23aef972 values=2649`, in der Stadt
`welt=159302bf98d63ce2`. Die Zellen des Viertels (Teile zusammengefasst, offene Grenzen, ohne Stufen, mit den gemischten Ankern)
`zellen checksum=f912421de96106f3`, die der ganzen Stadt `zellen checksum=85804515257a7593`.

**Die ganze Stadt gebacken** (`welt.py --stadt --release`, 62 min): 72 Zellen, 25 745 Instanzen (vorher 235 812), 48 537 428
Dreiecke mit allen Stufen; Zellen 730,7 MB, Texturen 504,9 MB (361); von den Kanten der Kollision an den Zellgrenzen 2836 von
5794 aktiv (48,9 %), die des Bodens 218 von 1266.

**Prüfungen**: `game2 --check` im Viertel 1855 von 1855 auf Windows und Linux; in der Stadt 1855 von 1855 auf Windows. Unter
Linux (WSL, llvmpipe) in der Stadt 1851 von 1852: `bild` scheitert mit „the mesh pool is full (the device binds no larger
storage buffer)“, auch mit `--ohne-stufen`. Die nahen Zellen der ganzen Stadt passen nicht in einen Speicherpuffer, wie
llvmpipe ihn bindet; das Viertel passt. Wahrscheinlich war das schon vor dieser Runde so (die Meshes ohne Stufen sind so groß
wie vorher, 2,2 GB), nachgeprüft ist es nicht: die Stadt lief bisher nur unter Windows. Für Welle 6 (schwächere Geräte) heißt
das: mehrere Pools je Art oder Pools, die nur zum Teil gebunden werden. Die 42 Bilder des Spiels in der Stadt:
`C:\Users\jakob\Documents\JFLib-wip-archiv\g2v5b-merge\stadt_spiel\` (angesehen: der Mast ist auch in der Stadt aus
`markt_rathaus` heraus).

**Offen / Fragen an den Nutzer**: die Detailstufen der Stadt an lassen (S31) oder ausschalten (auf der RTX 2070 SUPER ohne sie
schneller und 1,7 GB weniger auf der GPU, ein Sockel fehlt mit ihnen in 50 bis 60 m); die Bretter in der Webergasse (zwei
Flächen fast in einer Ebene, für eine Runde der Häuser); weitere Schilder am Bahnhof; die ganze Stadt auf Geräten mit kleinen
Speicherpuffern (oben).

**Volle Testreihe** auf f6a340f8e (Windows und Linux, 83 min): 1644 von 1651 Skripten, 702 Unit-Tests; `build_rs.py check`
(Regeln und Clippy für win, linux, linux glibc), `tools/gendoc.py --check` und `cargo check -p jflib` für Windows, Linux,
wasm32 und Android mit und ohne `std` grün; `api-diff` mit denselben 115 Brüchen wie vorher (keiner aus game, game_render3d
oder render3d). Die Fehler: jfWord `rich_fields` und `rich_field_remove` (Windows und Linux) und fonttest `selftest` (beide),
bekannt; neu `render2dtest/window.uis` unter Linux (1904 Pixel anders zwischen Fenster und Offscreen), auch allein und genauso
auf origin/main 318dc7681: die Umgebung in WSL (seit gestern libc6 und libxi6 erneuert), nicht diese Runde.

## Vor Welle 5: die Detailstufen (Stand 13.12.2026)

Zweig `claude/g2-stufen` (Basis 8c8dd78ac), noch nicht gemergt: S32, die zwei Schwächen der Detailstufen der Stadt. Bilder und
Messungen in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2-stufen\`. Der Inhalt ist nicht angefasst. Was modeltool und die
Bibliothek dazu bekamen und alle Messungen: [GAMECORE.md, Die Detailstufen
nachgebessert](GAMECORE.md#die-detailstufen-nachgebessert-s32).

- **Der Sockel, der verschwand**, hatte in seiner Stufe nichts verloren; die Vermutung, der Fehler werde nur in einer Richtung
  gemessen, stimmt für ihn nicht. Er liegt in der Ebene der Wand: `haus.jfs` setzt ihn an Seiten, die an einen Nachbarn stoßen,
  bündig, und steht der Nachbar zurück, sieht man beide Flächen. Welche vorn ist, entschied das Runden der Ecken, für das ganze
  Mesh und für jede Stufe neu. Das Haus steht 26 m vor der Kamera. Solche Stellen gibt es in jeder dichten Zelle zu Tausenden
  (die meisten: Gewände und Putz in den Laibungen der Fenster).
- **Beim Backen mit Stufen** gehen sichtbare Flächen zweier Materialien in einer Ebene jetzt 2 mm auseinander, die kleinere nach
  vorn, und eine Stufe wechselt nicht, welche von zwei nahen Flächen vorn ist. Der Sockel steht in jeder Stufe, und auch ganz
  gezeichnet flimmert er nicht mehr.
- **Verloren haben die Bäume**: Die Zweige der Birnen endeten in der ersten Stufe bis zu 20 cm zu früh (8 Pixel). Der Fehler
  einer Stufe zählt jetzt auch, was sie verliert, und das Vereinfachen lässt nicht mehr verloren gehen. Ferne Masten behalten
  ihre Breite.
- **Das Überblenden** kostet auf der CPU im Median noch 0,1 bis 0,2 ms je Bild statt 0,9 bis 1,6 ms: render3d rechnet von Bild zu
  Bild nur noch die Listen, die sich änderten, statt aller 94 000. Ein Bild, in dem eine Zelle in die Szene kommt, bereitet 7 bis 11 ms
  vor statt 26 bis 30; das langsamste Bild beim Gehen dauert 19 statt 38 ms, das mittlere 8,9 statt 12,0 ms.

**Die Prüfung der Stufen** (`game2 --bench --bench-teil stufen`, 2 700 Orte beim Gehen, mit und ohne Stufen) sucht jetzt auch
Flecken: Quadrate von 12 × 12 Pixeln, die sich mindestens zur Hälfte ändern. Vorher an 458 Orten, der größte der Sockel (15
Quadrate); jetzt an 2 Orten je ein Quadrat, ferne Masten, die einen Pixel schmaler sind. Alle Flecken und die schlimmsten Orte sind
vierfach vergrößert angesehen: nirgends fehlt eine Fläche.

**Die ganze Stadt neu gebacken** (`welt.py --stadt --release`, 115 min auf acht logischen Kernen neben anderer Arbeit, zweimal für
Messungen angehalten): 72 Zellen, 25 745 Instanzen, mit allen Stufen 85,9 statt 83,5 Millionen Dreiecke; Zellen 721,1 MB (vorher 730,7 MB), Texturen 504,9 MB (361); auf der GPU die Meshes
höchstens 4 286 MB (vorher 4 221 MB).

**Prüfsummen**: die der ganzen Stadt ist neu: `zellen checksum=adce05264c86c7d2` (vorher `85804515257a7593`). Alle anderen sind
wie vorher: `modeltool --checksum` (alle vier Zeilen, Windows und Linux), das Viertel `zellen checksum=f912421de96106f3`, `game2 --sums`
(`nachbau=006df978590d9e47`, `welt=c882b89c23aef972 values=2649`, in der Stadt `welt=159302bf98d63ce2`).

**Prüfungen**: `game2 --check` 1855 von 1855 im Viertel auf Windows und in der ganzen Stadt auf Windows; die Skripte von
render3dtest (57), modeltool (21), gametest (4) und game2 (7) auf Windows und Linux grün; render3dtest ganz mit Validierung: 1721
Prüfungen, kein Fehler; die 42 Bilder des Spiels mit dem alten und dem neuen Programm in derselben Welt Byte für Byte gleich;
`build_rs.py check`, `tools/gendoc.py --check`, `cargo check -p jflib` für Windows, Linux, wasm32 und Android mit und ohne `std`.
Die volle Testreihe lief erst auf dem gemergten Stand (unten).

**Offen**: der Sockel in `haus.jfs` an der Quelle (bündig nur, wo der Nachbar wirklich anschließt): ohne Stufen, also auch im
Viertel, flimmert er weiter; der knappe Speicher der GPU mit der ganzen Stadt (rund 7,5 von 8 GB, mit Browser und Discord daneben).

**Durchgesehen und geprüft** (15.12.2026, nach dem Merge von origin/main 2a307c05c, der nichts am Spiel, an geom oder render3d
ändert): `modeltool --checksum` (alle vier Zeilen) auf Windows und Linux wie vorher; `game2 --sums` im Viertel und in der Stadt wie
vorher; `game2 --check` 1855 von 1855 im Viertel (Windows und Linux) und in der neu gebackenen Stadt (Windows); `render3dtest
--test lists` auf Windows und Linux, Voll und Basis, 0 falsche Zustände; die 42 Bilder des Spiels in der neuen Stadt angesehen
(`C:\Users\jakob\Documents\JFLib-wip-archiv\g2-stufen\stadt_spiel\`). Nicht geprüft: die Bretter in der Webergasse
(`modeltool --zeigen` der ganzen Stadt braucht mit seinem großen Vergleichsbild mehr als die 8 GB der Grafikkarte; das Spiel selbst
streamt und passt) – sie bleiben für eine Runde der Häuser, zusammen mit dem Sockel in `haus.jfs` an der Quelle.

**Volle Testreihe** (15.12.2026, auf 642f3196d, Windows und Linux, Monitor 3): 1645 von 1653 Skripten grün (2 übersprungen),
704 Einheitentests grün, die Crates grün. Rot, aber nicht aus dieser Runde: `jfWord/rich_fields` und `jfWord/rich_field_remove`
sowie `fonttest/selftest` (je auf beiden Systemen, wie bekannt); `audiotest/silent` unter Linux (345 ms Latenz in WSL bei sechs
Skripten zugleich); `coretest/all` unter Windows mit dem SFTP-Fehlerfall „a failed WRITE whose connection breaks while the
pipeline drains“ (`Ok(false)` statt des Fehlers des WRITE). Der kommt mit PR #78 (origin/main 2a307c05c), fällt auch allein
gelaufen, und diese Runde ändert nichts an netfs oder coretest. Danach origin/main e10246235 hereingemischt (nur
`cargo-jflib web`); `cargo test -p cargo-jflib` 38 von 38.

## Vor Welle 5: das Backen (Stand 15.12.2026)

Zweig `claude/g2-backen` (Basis 895fadd3b): S33, die Stadt backt schneller, und das laufende Spiel nimmt eine
frische Zelle. Messungen und Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2-backen\`. Die Stadt ist dieselbe, Byte für
Byte. Wie das Backen in Stufen geht: [modeltools README, „Der Vorrat"](../apps/modeltool/README.md#der-vorrat-game-2-before-wave-5-s33);
wie das Spiel eine Zelle tauscht: [GAMECORE.md, „Eine frische Zelle im laufenden
Spiel"](GAMECORE.md#eine-frische-zelle-im-laufenden-spiel-spiel-2-vor-welle-5-s33).

**Wohin die Zeit ging.** Vom Lauf der letzten Runde (115 min) waren die Skripte 72 min, und davon rund 60 min Texturen: Jede Zelle
erzeugte ihre Texturen neu, in der ganzen Stadt 10 000-mal eine von 121 verschiedenen, jedes Mal als PNG geschrieben und wieder
gelesen. Der Ausreißer −5,−1 (532 s) und die 1 168 s für die Stufen von −3,−3 waren keine Eigenheit dieser Zellen: Die Maschine stand
in der Zeit (dieselben Zellen brauchen allein 22 s und 27 s).

**Was jetzt anders ist**

- **Nur backen, was anders ist**: `welt.py` hebt das Ergebnis jeder Stufe auf (Auftrag, Skript, Textur, Zelle; `build/game2-vorrat`)
  und kennt genau, wovon es abhängt: welche Dateien der Lauf wirklich gelesen hat, seine Parameter und Daten, und den Teil des
  Programms, der es rechnet (eine Kennung je Stufe aus allen Quellen, die ihr Code erreicht). Im Zweifel wird gebacken.
- **Den Plan liest nur noch ein Lauf**: `content/welt/planen.jfs` sagt für alle Zellen, was dort zu bauen ist (die Aufträge, 3 s). Ein
  geändertes Haus im Plan ändert den Auftrag seiner Zelle und der Zellen, deren Wände es deckt, sonst keinen. Dafür ist
  `stadt_bau.jfs` in zwei Hälften geteilt (`stadt_planen.jfs`, `stadt_auftrag.jfs`).
- **Mehrere Läufe nebeneinander** mit niedriger Priorität, so viele, wie Kerne und freier Speicher hergeben, die langen zuerst.
  Strg+C oder ein Fehler beendet alle; die Welt bleibt, wie sie war, und der nächste Lauf macht weiter, wo dieser aufhörte.
- **Die Welt wird zum Schluss zusammengesetzt**, aus fertigen Stücken in fester Reihenfolge: dieselben Bytes wie von Grund auf, egal
  was vorher gebacken war; Dateien einer Zelle oder Textur, die es nicht mehr gibt, gehen.
- **Die Skripte selbst** sind rund dreimal so schnell: Fast die ganze Zeit waren abgeschrägte Kanten und Boolesche Operationen, und die
  meisten davon machten denselben Körper noch einmal.
- **`game2 --beobachten`**: Das Spiel merkt, dass die Welt neu gebacken ist, und tauscht die geänderten Zellen.

**Zeiten** (ganze Stadt, 72 Zellen, modeltool im Release-Bau, bis sechs Läufe nebeneinander auf zwölf logischen Kernen, daneben
die Arbeit anderer Sitzungen; CPU: die Summe über alle Läufe)

| Was sich ändert | vorher | jetzt | CPU jetzt | was läuft |
| --- | --- | --- | --- | --- |
| alles, aus dem Nichts | rund 87 min | **9 min 39 s** | 69 min | 144 Skripte, 121 Texturen, 72 Zellen |
| nichts | sofort | **8 s** | 4 s | nichts; jede Datei der Welt wird verglichen (vorher nur ein Stempel: eine verlorene oder beschädigte Datei fiel nicht auf) |
| ein Haus im Plan (Hutmacher Engel: zwei statt vier Geschosse) | alles | **50 s** | 2,8 min | eine Zelle (−3,0) |
| dieselbe Änderung zurück | alles | **9 s** | 4 s | nichts |
| `haus.jfs`, ohne dass ein Haus anders wird (ein Kommentar) | alles | **76 s** | 6 min | alle Skripte, keine Zelle |
| `haus.jfs`, viele Häuser anders (der Rand an der Rinne) | alles | **6 min 11 s** | 49 min | alle Skripte, 27 Zellen |
| nur der Code, der Zellen backt | alles | **6 min 27 s** | 53 min | 72 Zellen, kein Skript |
| das Marktviertel, aus dem Nichts mit den Texturen der Stadt | | 19 s | 17 s | ein Skript, ein Stück |

„Vorher" hieß jede Änderung: alles noch einmal, eine Zelle nach der anderen. Der Lauf vom 12.12. dauerte 115 min; darin stand die
Maschine rund 28 min (die Zellen −3,−3 und −5,−1), ohne sie sind es rund 87. Aus dem Nichts mit den Stufen und dem Vorrat allein,
noch ohne die schnelleren Skripte, waren es 15 min 23 s. Der Vorrat belegt nach einem Lauf 2,2 GB, nach allen Änderungen dieser Tabelle 5,3 GB; über 20 GB geht das am längsten nicht
Gebrauchte (`--vorrat-grenze`).

**Im laufenden Spiel** (offscreen, 1920 × 1080, die ganze Stadt, das Haus vom Plan oben; `tausch_stadt/vorher.png`, `nachher.png`): Eine
Zelle wird getauscht, 8 s vom Bemerken bis zum fertigen Bild, das langsamste Bild dazwischen 53 ms, das mittlere 7,6 ms. Die Figur
und der Wagen, die auf dieser Zelle stehen, bewegen sich nicht. Beim ersten Versuch stand das Bild 4,8 s: die Kollision der Zelle mit
der Ladentür wurde im Bild gebaut; jetzt baut sie ein eigener Thread.

**Prüfsummen**: die ganze Stadt von Grund auf mit sechs Läufen nebeneinander `zellen checksum=adce05264c86c7d2` und das Viertel
`f912421de96106f3`, jede Datei wie in der Welt der letzten Runde. `game2 --sums`, gametest und drei Zeilen von `modeltool
--checksum` wie vorher. **Die dritte Zeile ist neu**: `modeltool stadt checksum=461202c178feaaeb results=24023556` (vorher
`55b0fb50d8149653`). In ihr steckt, was der Lauf des Skripts kostete (die Befehle der virtuellen Maschine), und das geteilte
`stadt_bau.jfs` braucht 20 595 992 statt 20 621 427. Mit der alten Zahl an dieser Stelle kommt die alte Prüfsumme heraus: Körper,
Materialien und Prüfungen des Viertels sind dieselben.

**Prüfungen**: die Skripte von gametest (4), game2 (7), modeltool (22) und render3dtest (58) auf Windows und Linux grün; `game2
--check` 1890 von 1890 im Viertel (1855 wie vorher, 35 neue in `tausch`; nach der Durchsicht 1896); die Prüfsummen auf beiden Systemen gleich; `build_rs.py
check`, `tools/gendoc.py --check`, `cargo check -p jflib` für Windows, Linux, wasm32 und Android mit und ohne `std`. Strg+C, ein hart
beendeter Lauf und eine Zelle, deren Skript scheitert: kein Prozess bleibt, die fertige Welt bleibt, der nächste Lauf macht weiter; eine
gelöschte Zelle, eine verfälschte Textur und eine Datei zu viel in der Welt werden beim nächsten Lauf gerichtet. `game2 --beobachten`
selbst lief als Skript ohne Fenster im Viertel, nicht mit einem echten Fenster.

**Volle Testreihe** (15.12.2026, auf dem gemergten Stand 25fe9e311, Windows und Linux, Monitor 3, 93 min): 1650 von 1657 Skripten
grün (2 übersprungen), 705 Einheitentests grün, die Crates grün. Rot nur die bekannten: `jfWord/rich_fields`,
`jfWord/rich_field_remove` und `fonttest/selftest` (je auf beiden Systemen) und `audiotest/silent` unter Linux (374 ms Latenz in
WSL bei sechs Skripten zugleich). `coretest/all` ist unter Windows wieder grün (der SFTP-Testserver aus 7e0476c23).

**Nach der Durchsicht** (drei Fehler im Tausch, jeder zuerst mit einem Test gezeigt): Eine Zelle, die gelesen, aber noch nicht übergeben
war, blieb für immer aus, wenn ihre neue Datei in dem Moment nicht lesbar war; eine Zelle, die ein Stand wegnahm und der nächste vor
dem folgenden Update zurückbrachte, kam mit den alten Daten; eine Zelle, die in der Szene noch auf ihre Texturen wartete, konnte die
alten Detailstufen behalten. Die Detailstufen kamen in `render3dtest --test cellswap` bis dahin nie ins Bild, jetzt in jedes. Dazu die
Kollision der Zelle mit der Ladentür: Sie entsteht auch dann auf ihrem Thread, wenn man zu ihr zurückkommt oder ein neues Spiel
beginnt; vorher stand das Bild dafür Sekunden. `gametest --test swap` 2556 Prüfungen, `game2 --test tausch` 41.

**Auf dem gemergten Stand** (mit origin/main 1df54a9bb und der Behebung des SFTP-Tests, 7e0476c23) noch einmal von Grund auf mit leerem
Vorrat: Stadt und Viertel Datei für Datei wie zuvor (`adce05264c86c7d2`, `f912421de96106f3`). Die Stadt brauchte dabei 17 min 16 s bei
gleicher Rechenzeit (70 min CPU), weil die Maschine nebenbei zu tun hatte; die 9 min 39 s oben sind der günstige Fall.

**Offen**: Das Viertel ist ein einziges Stück aus vier
Zellen: Ändert sich ein Haus, tauscht das Spiel dort alle vier (in der Stadt genau eine). Drei Viertel der Rechenzeit des Backens sind
jetzt die Detailstufen und die Kollision der Zellen (3 100 von 4 100 s CPU). Die Möbel der Werkstatt, die Figur, der Wagen und die
Orte (`orte.jfs`) nimmt das Spiel nur beim Start. Ändert sich lib/geom oder ein anderes Crate unter den Skripten, gilt der ganze Vorrat
als alt; `--uebernehmen` behält ihn, wenn drei Zellen gleich herauskommen.

## Welle 5: Leben, der Zuschnitt (Stand 15.12.2026)

Zweig `claude/g2-leben` (Basis origin/main 1e927a9cd). Welle 5 läuft in **zwei Teilen** zu je drei Agenten, jeder Teil mit eigener
Durchsicht und eigenem Push: Fahrten, Schichten und Geschichte brauchen den Verkehr, die Bahn und die Leute, und kürzere Läufe sind
leichter durchzusehen. Der Inhalt ist der der Tabelle oben, nur anders verteilt.

| Teil | a | b | c |
| --- | --- | --- | --- |
| 1 | **Straßenbahn und Verkehr**: Linie 1 mit ihren acht Haltestellen, Mitfahren; die Fahrspuren der Straßen, Autos, Kutschen und Karren, die Abstand halten und für Menschen bremsen | **Die Leute der Stadt**: Männer, Frauen, Kinder; Wege über Gehwege und Plätze, ein Tagesablauf, sie weichen einander, dem Spieler und den Wagen aus | **Klang und Werkbank**: Schritte, Motor, Bahn, Glocken, Markt, Vögel, alles im Programm berechnet; die Reparaturen an der Werkbank |
| 2 | **Fahrten und Schichten**: Botengänge und Taxi mit dem Wagen, die Schicht auf der Straßenbahn | **Das Schützenfest**: die Festwiese und die Schießbude in der Ich-Sicht | **Die Geschichte in Kapiteln**, die drei Zwischensequenzen; ihr Umriss ist S34 |

**Die Basis** (damit drei Agenten nebeneinander arbeiten, ohne dieselben Dateien anzufassen): `game2_core` bekommt das Leben der
Stadt als drei Teile mit einer gemeinsamen Schnittstelle (`leben.rs`: Takt, Hindernisse, Laute, Benutzen, Speichern, Prüfsumme):
`verkehr.rs`, `bahn.rs`, `passanten.rs`. Sie sehen einander nur über `umfeld.rs`: Jeder Teil meldet einmal je Takt, was von ihm im Weg
ist, und jeder sieht die Liste des vorigen Takts samt der Figur und dem Wagen. `Spiel::beleben` schaltet das Leben ein (das Fenster in
der ganzen Stadt, die eigenen Tests der Teile); ohne es ist ein Spiel Bit für Bit wie vorher. Im Fenster zeichnen `bild_verkehr.rs` und
`bild_leute.rs`, `klang.rs` macht hörbar, was die Teile melden (in Skripten und Tests stumm). Weitere Modelle (Fahrzeuge, Leute, Geräte)
stehen je mit einer Zeile in `apps/game2/content/modelle.txt`; `welt.py` backt sie neben die Stadt, das Spiel liest sie mit
`Welt::modell`. Die Bausteine sind bis zu den Agenten leer; `game2 --sums` ist unverändert (`nachbau=006df978590d9e47`,
`welt=c882b89c23aef972 values=2649`), `game2 --check` im Viertel 1902 von 1902.

## Rückmeldung nach dem ersten Spielen (15.12.2026)

Der Nutzer ist durch die ganze Stadt gelaufen und gefahren. Seine zehn Punkte, was dahinter steckt und wo sie stehen (Zweig
`claude/g2-leben`):

| Nr. | Befund | Ursache | Stand |
| --- | --- | --- | --- |
| 1 | Man fällt durch den Markt | Seit b743b8757 baut das Spiel die Kollision einer Zelle an der Ladentür auf einem Thread, merkte sich aber nur eine; in der ganzen Stadt reichen zwei Zellen an die Tür (-3,0 und -3,-1), und eine bekam nie ihren Boden. Das Viertel der Tests hat diese zweite nicht | **behoben**; `--test boden` lädt die Stadt wie das Fenster, zu drei Zeitpunkten begonnen |
| 2 | 3 GB RAM, bis 80 % GPU | 22 Zellen im Umkreis von 260 m liegen in vollem Detail im Speicher (Platz für 28 der größten: 2,4 GB Ecken und Indizes), alle 361 Texturen der Stadt sind vorgehalten (505 MB), die Bildrate ist nicht begrenzt; 9,1 GB zugesagter Speicher im Messlauf | **neu gebaut** ([die Welt](#grundlagenrunde-die-welt-stand-16122026)), höchstens 80 Bilder je Sekunde |
| 3 | Flimmern, schwarze Ringe, die mitwandern | Das Überblenden der Detailstufen mit einem Punktmuster (ein Ring je Stufe um die Kamera), dazu nur FXAA: Drähte, Sprossen und Dachkanten zerfallen in Pixel, Texturen ohne anisotrope Filterung. Die Kamera selbst ist ruhig (0,000 mm beim Stehen und Gehen) | **neu gebaut** ([das ruhige Bild](#grundlagenrunde-das-ruhige-bild-und-das-pflaster-stand-16122026)) |
| 4 | Licht geht durch die Lampenschirme | Punktlichter in alle Richtungen | **behoben**: ein Kegel bis zum Rand des Schirms, dazu schwach, was der Boden zurückwirft |
| 5 | Pflaster nicht in Richtung der Straße | Alle Böden sind auf die Achsen der Welt gelegt | **neu gebaut** (ebenda): Reihen quer zur Straße, die mit ihr drehen |
| 6 | Das Auto kippt, Lenken bremst zu stark | Nicht die Kurve, sondern Bordsteine: 8 cm Federweg übrig, der Schwerpunkt 77 cm hoch. Und voller Einschlag bei jedem Tempo: die Vorderräder stellten sich quer | **behoben**: 25 cm Federweg, Schwerpunkt 52 cm, Einschlag nach Tempo (`--test auto`) |
| 7 | Ladebildschirm, zu früh gestartet fällt man | wie 1 | **gebaut** (neues Spiel, Spiel laden) |
| 8 | Die Sicht soll der Maus folgen | S20 hat das Einfangen des Zeigers ausgeschlossen | **gebaut** (S36, vom Nutzer erlaubt); das Bild dreht sich sofort mit, nicht erst mit dem nächsten Takt |
| 9 | Die Welt lädt schon im Menü | das Bild hinter dem Menü | **behoben**: das Menü lädt nichts |
| 10 | Springen | fehlte | **gebaut**: Leertaste, 55 cm hoch, eine eigene Pose (Prüfung der Bewegung ohne Befund) |

**Zahlen**: vom Klick bis zum Spielen 35 s in der ganzen Stadt, während drei andere Läufe bauten (`--test boden`, offscreen mit GPU;
auf der freien Maschine nicht gemessen). Das Auto: ein Bordstein von 15 cm mit 29 km/h unter 20 und 45 Grad legte es vorher auf die
Seite (90 und 75 Grad), jetzt neigt es sich bis 12 Grad; volle Lenkung mit Gas bei 58 km/h vorher auf 36 km/h bei 88 Grad Drehung in
6 s, jetzt 44 km/h bei 110 Grad. `game2 --sums` ist dadurch neu (das Standardspiel fährt): `nachbau=f20f4499a36535d3`,
`welt=2e6d556bba808174 values=2674`, in der Stadt `welt=67b1399e351573f7`. `game2 --check` im Viertel 1958 von 1958, die acht Skripte
unter Windows grün; Linux und ein echtes Fenster nicht geprüft.

**Die Grundlagenrunde** (S35, vor Teil 2): die Welt in zwei Ringen, nah mit vollem Detail in kleineren Stücken, fern je Zelle ein
gemeinsames einfaches Netz mit einer Textur; Texturen und Geometrie nur für das, was in Reichweite ist; eine Bildrate mit Grenze;
zeitliche Kantenglättung und anisotrope Filterung statt Punktmuster; die Böden entlang ihrer Straße. Ziele zum Messen: unter 1,5 GB
RAM, unter 3 GB GPU-Speicher, unter 40 % GPU bei 60 Bildern/s in 1080p auf der RTX 2070 SUPER, Laden unter 10 s.

## Welle 5: Klang und Werkbank (Stand 15.12.2026)

Zweig `claude/g2w5-klang` (Basis 516df5086). Man hört die Stadt, und die Werkstatt verdient Geld. Nach `claude/g2-leben` gemergt
(15.12.2026); dort fährt das Auto anders (S35), darum `szenen=2ecdf862667366c6` und `werkbank=7ebf31e3e8d20e67` statt der Werte unten.

### Klang

**Alles ist berechnet**, keine Aufnahme (wie in Spiel 1 beschlossen). Ein Thread rechnet beim Start 61 Klänge in 204 Varianten (166 s,
32 MB) in 0,2 bis 0,4 s; das Spiel wartet nicht darauf. Was dauert (Motoren, Räder, Wind, Wasser, Uhren, Vögel, Gemurmel), entsteht laufend.

| Teil | Was er tut |
| --- | --- |
| `klang/synth.rs` | die Klänge: Schritte und Landungen auf fünf Böden, Ladentür und Glocke, Wagen, Hupe, Geld, Werkbank, Kirchenglocke, Vögel, Schmied, Lok … |
| `klang/quellen.rs` | die Dauerklänge: Wagen, Autos, Gespanne, Bahn, Brunnen, Fluss, Wehr, Wind, Uhren, Grillen, Spieluhr |
| `klang/misch.rs` | das Pult: Stimmen nach Wichtigkeit (40 höchstens), gleitende Pegel, Raumhall, die Decke bei 0,95 mit Vorausschau |
| `klang/karte.rs` | was unter dem Fuß liegt (ein Feld je Quadratmeter, aus dem Plan) und wo Bäume, Wasser und Glocken sind |
| `klang/regie.rs` | was jetzt zu hören ist: der Spieler, die Umgebung nach Ort und Tageszeit, `Spiel::dauerlaute` und `Spiel::laute` |

Schritte folgen dem Gang der Figur, links und rechts, und dem Boden (`tools/klangkarte.py` liest ihn aus dem Plan; `--check` sagt, ob
die Karte noch stimmt). Sprung und Landung erkennt die Regie an `Spiel::figur` (am Boden oder nicht, wie schnell): je höher der Fall,
desto härter; eine Stufe hinab ist ein Schritt. In der Werkstatt wird der Markt dumpf, und zehn Uhren ticken, jede in ihrem Takt. Die
Turmuhr schlägt nur ab und zu eine volle Stunde, abends läutet es. Kein Klang wiederholt sich genau.

**Lautstärken** (gesamt, Umgebung, Geräusche) im Pausenmenü, sie bleiben in den Einstellungen. Still ist das Spiel in der Pause, ohne den
Fokus, in jedem Skript und Test und ohne Tongerät (es versucht es alle zehn Sekunden auf einem anderen Thread wieder). H oder Y am Pad hupt.

**Gemessen**: Im größten Gedränge (24 s) ist die lauteste Probe 0,86, die Decke greift nicht; bis 17 Stimmen und 24 Quellen. Regie und Pult
kosten 1,2 bis 2,5 ms je 16,7 ms Klang (Entwicklungsbau, Maschine beschäftigt), das Pult davon auf dem Thread des Tongeräts. Ohne
Gerät 0,01 ms je Bild. Schwerpunkt der Schritte: Dielen 202 Hz, Platten 1 382, Pflaster 1 735, Kies 4 474.

`game2 --klang DIR` schreibt jeden Klang, sieben Szenen und die Dauerklänge als WAV mit einer `liste.txt`: Ob es gut klingt, entscheidet
das Ohr des Nutzers; prüfen ließen sich nur Pegel, Spektren, Knackser und Prüfsummen.

### Werkbank

E an der Werkbank setzt die Figur hin, die Kamera fährt über die Bank, das Gerät liegt groß da. **Fünf Geräte** mit laufenden Werken:
Taschenuhr, Kaminuhr, Kuckucksuhr, Spieluhr, Blechkarussell, je drei oder vier mögliche Fehler (Bruch, abgenutzt, verbogen, fehlende
Schraube, Schmutz).

- **So geht eine Reparatur**: Teile kommen von außen nach innen heraus, jedes mit seinem Werkzeug (Hand, Schraubenzieher, Pinzette, Zange,
  Pinsel), und liegen in der Schale. Ein Fehler nennt sich, sobald sein Teil offen liegt. Vier Ersatzteile liegen mit ihren Maßen auf
  Zetteln da, eines passt; ein falsches kostet anderthalb Sekunden. Alles wieder hinein, dreimal aufziehen: es läuft, man hört es, es zeigt
  sein Blatt (die Taschenuhr dreht sich dafür um), die Kaminuhr schlägt, der Kuckuck kommt heraus.
- **Bedienung** mit Zeiger, Tasten oder Pad allein (`apps/game2/README.md`). Der Zeiger bleibt frei. Esc steht auf, alles bleibt liegen.
- **Daten**: `content/spiel/geraete/geraete.jfs` (Teile, was darüber liegt, Räder mit Zähnen, Fehler, Zettel), gelesen vom Spiel und von den
  Modellskripten. Die Drehzahlen rechnen beide aus den Zähnen. Ein weiteres Gerät ist ein Eintrag dort, ein `NAME_bau.jfs` und eine Zeile
  in `alle.jfs`.
- **Kunden** (`kunden.jfs`, Briefe in `geschichte/theke.txt`): Nach Lindners Uhr liegt ein Zettel mit dem Gerät auf der Theke, wenn niemand
  da war. Repariert steht es im Regal, bis es geholt wird. Sechs benannte Kunden zahlen zusammen 31,05 M (zwei später, Liesel legt Honig
  dazu), danach kommt Laufkundschaft zu 4 M mit Gerät und Fehlern aus dem Samen. Hagedorns 20 Mark sind nach Lindner und dem ersten
  Kunden beisammen.
- **Das alte Spiel bleibt**: Erst `Spiel::einrichten` (das Fenster und die eigenen Tests) schaltet die neue Werkbank ein. Ohne sie gelten die
  Regeln aus `benutzen.txt`, `game2 --sums` ist darum unverändert. Im Spielstand ein eigener Abschnitt `BANK`; alte Stände laden, eine
  Uhr mitten in der Reparatur fängt dann von vorn an.

**Passung und Bewegung** (modeltool, acht Stellungen eines Zahns, abwechselnd heil und kaputt; `apps/modeltool/tests/geraet_*.uis`): 0 Befunde.

| Gerät | Dreiecke (8 Stück) | Räder |
| --- | --- | --- |
| Taschenuhr | 263 616 | 5, Anker und Unruh |
| Kaminuhr | 211 744 | 4, Anker und Pendel |
| Kuckucksuhr | 419 072 | 3 am Kettenzug, Anker und Pendel, zwei Bälge |
| Spieluhr | 131 904 | Walze, Zwischenrad, Schnecke mit Windfang |
| Karussell | 126 272 | 4 im Sockel bis zur Drehung der Figuren |

Im Spiel ist alles ein Modell (rund 160 000 Dreiecke, eine Zeile in `modelle.txt`); seine Texturen gehen mit 512 Texeln auf die Grafikkarte.

**Geprüft** (Gruppe `reparatur`, 210 Prüfungen): jeder Fehler und jedes Paar von Fehlern mit den Tasten allein und mit dem Zeiger allein,
das falsche Teil zuerst, Aufstehen alle fünf Sekunden, Spielstände mittendrin und beschädigte, eine Stunde Kundschaft. Das Pad und alles
zusammen im Fenster: `tests/werkbank.uis`. Ein Takt kostet mit der Werkbank 21 bis 24 us statt 20.

**Prüfsummen**, unter Windows und Linux gleich: `klang toene=3ca83d968fbe6a9b`, `quellen=413a9132a3dcb9f7`, `szenen=6734c2ad59c15281`;
`werkbank=31282f8762b1e70c values=6414` (auch in `game2 --sums`), dasselbe Spiel im gebackenen Viertel `f9eeb111c65c9236`. Unverändert sind
`nachbau=006df978590d9e47`, `welt=c882b89c23aef972 values=2649` und die Zellen von Viertel und Stadt (`f912421de96106f3`,
`adce05264c86c7d2`).

### Offen

- Wie es klingt, hat noch niemand gehört. Pegel und Mischung stehen gesammelt in `regie.rs` (`angaben`, `PEGEL`).
- Ohne nachzudenken dauert eine Reparatur 4 bis 19 s; wie lange ein Mensch braucht, ist nicht gemessen. Eine fehlende Schraube außen am
  Karussell ist sehr schnell behoben.
- Auf der Theke und im Regal sieht man nur das Gerät, keinen Kunden: Personen dafür kommen mit den Leuten und der Geschichte (Teil 2).
- Im Nachbau ohne gebackene Welt ist die Werkbank nicht zu sehen; reparieren lässt sich trotzdem.
- Die Minuten- und Stundenzeiger der Geräte stehen; nur der kleine Sekundenzeiger der Taschenuhr läuft.

## Welle 5: Straßenbahn und Verkehr (Stand 15.12.2026)

Zweig `claude/g2w5-verkehr` (Basis 516df5086). Linie 1 fährt vom Bahnhof über den Markt zum Schloß, der Spieler steigt ein und fährt mit;
Autos, Droschken und Karren fahren durch die Straßen, halten Abstand und bremsen für jeden, der im Weg steht. Alles läuft nur mit dem
Leben der Stadt (`Spiel::leben`, im Fenster in der ganzen Stadt); ohne es ist ein Spiel Bit für Bit wie vorher.

**Die Daten aus dem Plan** (`apps/game2/tools/netz.py`, schreibt `content/fahrzeuge/linie.jfs` und `netz.jfs`; der Plan selbst bleibt, wie
er ist). Die Linie ist 1 185 m lang und hat ein Gleis ohne Ausweiche: Es kann nur **ein** Wagen fahren. Ihre Mitte liegt auf den
gebackenen Schienen, höchstens 16 mm daneben (386 Stellen); die Ecken des Plans sind zu Bögen gemacht, die ein zweiachsiger Wagen nimmt.
Die Straßen: 96 Spuren (11 km) und 215 Wege über 33 Kreuzungen, rechts gefahren, mit Vorfahrt der größeren Straße; Gassen unter 4 m und
die Fußwege haben keine.

**Die Bahn** (`game2_core/bahn.rs`). Höchstens 25 km/h, im Bogen so langsam, dass nichts umfällt, 15 km/h über den Markt. Ein Fahrplan
fährt sie: Er hält an den acht Haltestellen 9 s, klingelt vor dem Anfahren und wenn jemand im Weg ist, bremst für alles auf den Schienen;
an den Enden legt der Wagenführer die Stange um und geht auf die andere Plattform. Er benutzt dieselbe Bedienung, die in Teil 2 der
Spieler bekommt (`Fuehrung`: Fahrstufe, Bremse, Gitter, Glocke, Richtungswechsel; `Bahn::setze_fahrer`). Bis 90 m um die Figur hat der
Wagen eine Kollision innen und außen: Trittstufen, Plattformen, Bänke, Gitter. Die Figur geht hinein, geht darin herum und wird getragen,
ihr Blick dreht sich mit. Hinsetzen kann sie sich nicht (offen).

| Bahn | |
| --- | --- |
| Bahnhof bis Schloß | 387 s (Markt nach 2:41, Kalmeufer 4:29, Schloßberg 5:18), eine Runde rund 13 Minuten |
| Anfahren, Bremsen | 0,8 m/s² und 0,9 m/s²; im Bogen höchstens 0,81 m/s² zur Seite |
| Gefahrbremsung aus 24,8 km/h | 12 bis 13 m; steht jemand 18, 25 oder 40 m davor, hält sie 1,7 m vor ihm |
| Die Figur fährt die ganze Linie mit | 622 s, 0,00 mm verrutscht, 0,00 Grad verdreht |

Wer näher als 12 m vor die fahrende Bahn tritt, ist näher als ihr Bremsweg; dann hält sie, so schnell sie kann, und schiebt die Figur vor
sich her (überfahren wird niemand).

**Der Verkehr** (`game2_core/netz.rs`, `verkehr.rs`). Am Tag 18 Fahrzeuge in der ganzen Stadt, am Abend 8 (im Schnitt anderthalb im
Umkreis von 90 m um den Markt); von zehn sind zwei Tourer, einer ein Lieferwagen, drei Droschken, vier Karren. Sie kommen an den Rändern
des Plans und gehen dort, nie näher als 130 m an der Figur. Jedes fährt auf einer Route über Spuren und Kreuzungswege: so schnell wie
seine Art, die Straße und der Bogen erlauben, mit Abstand zum Vordermann, hinter der haltenden Bahn wartend. Auf eine Kreuzung fährt nur,
wer die Erlaubnis für seinen Weg hat: wenn kein kreuzender Weg vergeben ist, dahinter Platz für das ganze Fahrzeug ist und keine Bahn
kommt. Wer lange wartet, kommt vor denen dran, die kürzer warten. Darum wartet nie einer auf einen, der auf ihn wartet. Was in der Spur
steht, wird links umfahren, wenn die Straße breit genug und frei ist: der geparkte Wagen gleich, jemand, der stehen bleibt, nach drei
Sekunden. Der Bogen dafür beginnt an der Spitze des Fahrzeugs und ist 4 bis 10 m lang; bis es losgehen kann, hält es so weit davor. Wer
dem Wagen knapp vor die Nase tritt, vor dem bleibt er stehen, bis er weggeht. Die Fahrzeuge folgen ihrem Weg (kinematische Körper, keine
Fahrphysik): Das ist für 18 Wagen billig und läuft immer gleich.

**Verkehr und Leute zusammen** (16.12.2026, nach dem Zusammenführen mit `claude/g2w5-leute`). Jeder Teil lief für sich, zusammen verkeilten
sie sich an belebten Übergängen: Ein Karren hielt vor den Leuten auf dem Übergang, sie kamen nicht um ihn herum, er behielt dabei die
Erlaubnis für die Kreuzung, und hundert Meter weiter wartete ein Lieferwagen zehn Minuten auf sie. Der Grund: Die Leute schlossen aus
der Geschwindigkeit, was ein Wagen vorhat, und wer steht und losfahren will, hat keine. Jetzt gilt:

- **Wer fährt, zeigt seinen Weg** (`umfeld.rs`, `Absicht`): die nächsten 8,5 s vor seiner Spitze, so weit er käme, wenn niemand davor wäre,
  mit der Zeit, zu der er frühestens da ist. Die Bahn zeigt ihn, sobald sie läutet.
- **Die Leute** (`passanten.rs`, `vor_der_fahrt`) gehen über diesen Streifen, wenn sie eine Sekunde vor dem Wagen hinüber sind, sonst warten
  sie an seinem Rand. Vom Gehweg treten sie nur auf die Fahrbahn, wenn es über alle Spuren reicht und drüben Platz ist. Wer im Streifen ist,
  geht weiter, zurück oder zur Seite, was am schnellsten geht; wer am Rand wartet, macht ihm Platz. Um einen Wagen, der steht, gehen sie herum.
  Niemand bleibt mehr auf einem Fleck stehen, über den Wagen fahren.
- **Ein Wagen hält nicht auf einem Übergang und nicht auf den Schienen**: Ist dahinter kein Platz für ihn, bleibt er davor. Vor den Schienen
  sieht er noch einmal nach der Bahn, und sie lässt einem, der schon darauf ist, seinen Weg frei.
- **Abwechselnd**: Wer zwölf Sekunden vor Leuten steht, lässt sie zehn Sekunden lang gehen, dann zeigt er wieder, dass er fährt.
- **Über den Marktplatz** fahren mehrere zugleich: Wer erst dort ankommt, wo sich die Wege treffen, wenn der andere vorbei ist, fährt schon
  los und wartet zur Not davor. Vorher durfte immer nur einer, und ein Karren braucht eine Minute.
- Hat der Spieler die Bahn dicht vor einem Wagen stehen lassen, der über die Schienen will, fährt der Wagen im Schritt zurück.

`netz.py` legt die Wege über den Markt jetzt einen halben Meter weiter weg von den Wartenden der Haltestelle und vom Anfang des Spiels (und
prüft beides), und es rechnet die Stellen, an denen ein Weg der Bahn nahe kommt, mit den Umrissen von Wagen und Bahn: Am Kalmeufer schwenkte sie
im Knick bis auf einen Zentimeter an einen Karren heran.

| Die ganze Stadt lebt (Gruppe `leben --ganz`, vier Plätze, je 20 Minuten) | vorher | jetzt |
| --- | --- | --- |
| längstes Warten eines Fahrzeugs: Markt, Bahnhofstraße, Hohe Straße, Brückenstraße am Tor (morgens) | 567 s, 1 117 s, 448 s, 643 s | 117 s, 40 s, 46 s, 117 s |
| zu Fuß am längsten gewartet | 24 s | 24 s |
| jemand in einem Fahrzeug | nie (am nächsten 0,29 m) | nie (0,33 m) |
| acht Läufe von je drei Stunden, andere Anfänge (Markt dreimal, Bahnhofstraße zweimal, Hohe Straße zweimal, Brückenstraße) | | kein Stillstand, längstes Warten 45 bis 123 s; zwei Fahrzeuge kamen sich auf 0,28 m nahe, keine Berührung |
| ein Takt des ganzen Lebens, Markt am Morgen, 170 Leute nah (Median; 99 von 100 unter) | 1,09 ms; 1,85 ms | 0,26 ms; 0,45 ms |

Teuer war nicht die Zahl der Hindernisse, sondern dass jeder Mensch in jedem Takt gegen jedes Fahrzeug Sinus und Cosinus von dessen Richtung neu
rechnete, beim Platzmachen und beim Wählen für jede von 28 Geschwindigkeiten; mit der Zahl der Leute am Markt wuchs es mit. Jetzt stehen
sie einmal je Takt bereit, und ein Kreis um das Fahrzeug siebt die meisten vorher aus.

| 30 Minuten Verkehr mit der Bahn | |
| --- | --- |
| Fahrzeuge | 18 zugleich, 33 gekommen, 15 gegangen, zusammen 70 km |
| in Fahrt | 98 % der Zeit, das längste Warten 35 s |
| am nächsten kamen sich zwei | 0,61 m, keine Berührung |
| drei Läufe von sieben Stunden, andere Anfänge (Stand 15.12., mit den Regeln davor) | keine Berührung, niemand bleibt stecken; das längste Warten 127, 129 und 136 s (meist ein Karren, der die Bahn vorbeilässt) |
| Rechenzeit | rund 0,05 ms je Takt mit Bahn und Simulation |
| im Spielstand | 4,0 KB |

**Die Modelle** (`content/fahrzeuge`, alle mit der Prüfung der Passung ohne Befund, Figuren und Pferd auch mit der der Bewegung):

| Modell | Dreiecke | |
| --- | --- | --- |
| Straßenbahnwagen | 53 284 | zwei Achsen, offene Plattformen mit Gittern, Bänke, Zielschild „Schloß“/„Bahnhof“, Stange am Draht |
| Tourer, Lieferwagen | 39 284, 29 268 | die Karosserien auf dem Fahrgestell des Onkels; vier Lackfarben je Art als Tönung |
| Droschke, Karren mit Fässern, mit Säcken | 17 968, 10 640, 15 824 | Droschke mit gelenktem Vorderwagen und zurückgelegtem Verdeck |
| Pferd mit Geschirr | 31 744 | 30 Knochen, Kummetgeschirr, Zaum mit Scheuklappen; vier Fellfarben |
| Wagenführer, Autofahrer, Kutscher | je rund 55 000 | aus den Teilen der Figur der Stilprobe |

Die Gänge des Pferds rechnet `apps/game2/tools/pferdegang.py` aus den Hufen: Ein Huf steht und geht so schnell nach hinten, wie das Pferd
vorangeht (er rutscht nicht), rollt über die Spitze ab und schwingt vor. Schritt im Viertakt, Trab in diagonalen Paaren; 36
Schlüsselposen, jede durch beide Prüfungen (`pferd_gang_probe.jfs`). Im Spiel folgen die Schritte dem gefahrenen Weg. Die Leinen gehen von
den Händen des Kutschers durch die Ringe an Kammdeckel und Kummet zur Trense. Der Kutscher ist auf der Droschke und auf dem Karren geprüft
(`gespann.jfs --param probe=ja`): auf dem Polster, die Füße auf dem Brett, vor dem Spritzblech.

**Was die Prüfung der Bewegung am Pferd gelten lässt**: Sie endet ohne Befund, weil 226 Stellen von Regeln erlaubt sind
(`pferd_bau.jfs`, `beweglichkeit()`), und die Regeln entstanden aus den Befunden. Die Strähnen von Mähne und Schweif dürfen sich bis 40 cm
weit durchdringen, das Fell an Schulter und Flanke bis 30 cm, Knie, Sprunggelenk und Fessel bis auf die Hälfte ihres Querschnitts
einknicken (dort hält lineares Skinning nicht mehr), einzelne Kanten in der Achsel sich auf gut das Doppelte dehnen. Auf den Bildern fällt es
nicht auf; wer es genauer will, braucht dort mehr Knochen oder ein anderes Skinning.

**Im Bild** (`src/fuhrpark.rs`, `src/bild_verkehr.rs`). Die Teile eines Modells werden nach dem zusammengefasst, was sich bewegt, gleiche
Materialien aller Fahrzeuge gibt es nur einmal auf der GPU, Detailstufen rechnet lib/geom beim Start. Bahn und Verkehr werden einen Takt
später gezeichnet, als sie fahren: so, wie die Figur im Wagen steht (sie wird vor der Bahn bewegt).

**Gemessen** (`game2 --bench --bench-teil verkehr`, RTX 2070 SUPER, 1920 x 1080, Bilder mit und ohne Bahn und Verkehr abwechselnd; die
Maschine hatte nebenbei zu tun, Median in ms):

| | Markt (nur die Bahn nah) | Bahnhofstraße (Bahn, bis 7 Wagen nah) | Hohe Straße (Bahn, bis 3 nah) |
| --- | --- | --- | --- |
| GPU je Bild, mit / ohne | 6,87 / 6,73 | 7,30 / 7,09 | 8,71 / 8,64 |
| Szene vorbereiten (CPU), mit / ohne | 1,14 / 0,61 | 1,06 / 0,57 | 1,20 / 0,71 |
| Takt des ganzen Spiels, mit / ohne Leben | 0,133 / 0,017 | 0,154 / 0,017 | 0,133 / 0,017 |

Auf der GPU liegen 49,5 MB Texturen und 362 000 Dreiecke in voller Feinheit samt ihren Stufen. Die zehn Modelle liest das Spiel beim Start
auf Threads in 3,5 bis 6,8 s (vier Läufe, die Maschine hatte zu tun; hintereinander einmal 7,9 s); ihre Bilder (276 zu 1024², entpackt gerechnet 1,1 GB) bleiben nicht im Speicher.

**lib**: `physics::Simulation::set_moved` (neu): setzt einen Körper dorthin, wo ihn der letzte Schritt ließ, samt seiner Bewegung; ohne
das stünde eine Figur, die im Wagen mitfährt, nach dem Laden einen Takt lang still.

**Tests**: Gruppe `verkehr` (`src/t_verkehr.rs`): die Linie gegen die gebackenen Schienen; die ganze Fahrt mit Zeiten; Bremswege; die Figur
fährt die Linie ab, steigt ein und aus, gerät ins Gitter, steht auf den Schienen; das Straßennetz; eine halbe Stunde Verkehr; jemand
und ein geparkter Wagen im Weg jeder Art; mitten im Lauf gespeichert, geladen und mit derselben Prüfsumme weitergefahren; jedes Modell
einmal gezeichnet. In der Stadt 2 226, im Viertel 1 876 Prüfungen, alle bestanden. **Prüfsumme** (Windows und Linux gleich): `game2
verkehr bahn=3a087bc459007ac9 mitfahren=a01d8d8b0de95372 verkehr=1975dea4e0093d7f values=4854336` (Stand 16.12.2026, mit den Leuten). Ohne das Leben unverändert:
`nachbau=006df978590d9e47`, `welt=c882b89c23aef972 values=2649`; keine Zelle geändert (`adce05264c86c7d2`, `f912421de96106f3`). In der
Suite prüft modeltool dazu `bahn_passung`, `droschke_passung`, `karren_passung` und `pferd_gang`.

**Werkzeuge**: `python apps/game2/tools/netz.py [--pruefen] [--bild F.svg]`, `pferdegang.py [--pruefen]`, `game2 --verkehr-bilder DIR
[--nur NAME,..]`, `game2 --bench --bench-teil verkehr`.

**Offen**

- Eine Runde der Bahn dauert 13 Minuten: Am Markt kommt sie abwechselnd nach 5 und nach 8 Minuten vorbei, in dieselbe Richtung alle 13.
  Eine Ausweiche am Markt (im Plan) erlaubte zwei Wagen.
- Der Plan hat Ecken im Gleis, die es nicht gäbe: 16 Grad am Kalmeufer (100, -45), 10 Grad bei (-454, 8) und (-192, -21). Die Linie
  rundet sie, die Schienen liegen eckig (bis 16 mm daneben). Eine Laterne steht einen halben Meter in der Ulmenstraße (-565, 0,8).
- In der Bahn sitzen, Fahrgäste, ein Schaffner; die Laternen der Fahrzeuge leuchten am Abend noch nicht; niemand steigt in die Droschken.
- Die Fahrzeuge folgen ihrem Weg ohne Fahrphysik: Wer sie mit dem Auto rammt, prallt ab. Sie hupen und warten; wer ihnen dicht vor die
  Nase tritt und stehen bleibt, hält sie auf, solange er will.
- Nach dem Wechsel auf einen Stand mit neuen Modellen muss die Welt einmal neu zusammengestellt werden (`welt.py --stadt --release`, rund
  eine Minute); eine Welt ohne sie bleibt ohne Leben.

## Welle 5: die Leute (Stand 15.12.2026)

Zweig `claude/g2w5-leute` (Basis 516df5086). Gerbersheim ist bewohnt: 900 Männer, Frauen und Kinder von 1912 gehen aus ihren Häusern,
kaufen ein, bleiben an Schaufenstern stehen, reden am Brunnen und auf dem Markt, sitzen auf den Bänken, warten an den Haltestellen,
fegen vor der Tür und gehen wieder. Sie weichen einander, dem Spieler und allem auf Rädern aus; wen man grüßt, der bleibt stehen, dreht
sich um und sagt eine Zeile. Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2w5-leute\`.

**Die Wege** (`game2_core/wege.rs`, `content/leute/wege.bin`, 126 KB). Niemand hat sie gezeichnet: `python
apps/game2/tools/wege.py --release` leitet sie aus dem Plan und der gebackenen Stadt ab, in einer Minute und bei gleichem Stand Byte für
Byte gleich.

- Der Plan sagt, was der Boden ist (Gehweg, Gasse, Platz, Weg; auf der Alten Brücke die Gehwege), die gebackene Kollision, wo etwas
  steht: Jedes Dreieck wird auf ein Raster von 25 cm geschnitten, und was zwischen 4 cm und 1,9 m über dem Boden ragt, sperrt sein Feld.
  So kennen die Wege auch Stufen, Prellsteine, Masten, Laternen, Baumstämme und Auslagen, die im Plan nicht stehen.
- Über eine Fahrbahn führen nur **Übergänge** (150 Streifen von 2,5 m): an beiden Seiten jeder Einmündung, an den Haltestellen und
  sonst alle 45 m.
- Daraus entstehen 1486 Knoten und 1991 Wege (19,5 km), je dort, wo am meisten Platz ist. Jeder Punkt eines Wegs weiß, **wie weit die
  Mitte eines Menschen in jede Richtung von ihm entfernt sein darf**. Wer in diesen Kreisen bleibt, steckt in keiner Wand; das gilt
  immer, auch wenn ihn jemand schiebt oder er zur Seite springt, und es braucht keine geladene Zelle.
- 2079 **Ziele** liegen neben ihnen, jedes in gerader freier Linie zu erreichen: gut 1000 Türen (die Grammatik der Häuser sagt, wo sie
  sind: `tueren.jfs`), 518 Plätze vor Schaufenstern, 100 an Haltestellen, Brunnen, Bänke, Denkmal, Litfaßsäulen, Kirche, Rathaus,
  Bahnhof, Mühle, Plätze für Gruppen auf den Plätzen, der Blick vom Fluss. Schule, Post und Schloss stehen noch nicht; dort geht
  niemand hinein.

**Die Leute** (`passanten.rs`). Aus der Nummer eines Menschen folgt, was er ist (22 von 100 sind Arbeiter, 15 Bürger, 19 Damen, 18
Mägde, 11 Alte, 15 Kinder), wie er aussieht, wie schnell er geht (Alte 0,7 bis 0,9 m/s, Kinder bis 1,6), auf welcher Seite des Wegs, und
wo er wohnt. Wohin er will, entscheidet er nach der **Phase des Tages**, seiner Art und der Entfernung: morgens ziehen Läden und der Markt, abends
das Gasthaus, die eigene Tür und der Fluss. Der Markt zieht weniger, je voller er ist (Ziele für rund 105 Leute am Morgen, 60 am Abend):
Ohne das sammelte er in zwanzig Minuten 205. Die Phase wird von außen gesetzt (`Passanten::phase`: Morgen, Mittag, Nachmittag, Abend);
das Fenster setzt sie nach seinem Licht, in Teil 2 die Geschichte. Ein Weg ist die kürzeste Strecke (A* auf dem Graphen), höchstens
drei werden je Takt gesucht.

- **Nah** (bis gut 90 m um den Fokus) sieht jeder die anderen: Fünfzehnmal in der Sekunde wählt er aus 28 Geschwindigkeiten die, die am besten
  vorankommt, ohne in den nächsten Sekunden jemanden zu treffen. Zwei, die einander sehen, teilen sich das Ausweichen; darum zittern
  sie nicht. Auf dem Gehweg hält man sich rechts. Wo Stufen einen Gehweg auf 60 cm verengen (250 m von 19,5 km), geht einer nach dem anderen,
  und wer kann, nimmt einen anderen Weg. Wer vier Sekunden nicht weiterkommt, drückt sich seitlich vorbei, nach sieben bis elf kehrt er um.
- **Fern** rückt er nur alle acht Takte auf seinem Weg vor. Die ganze Stadt lebt so weiter, wenn niemand hinsieht.
- **Der Verkehr**: Vor einer Fahrbahn und vor dem Streifen, auf dem Wagen und Bahn über den Platz fahren, sieht jeder nach, ob etwas kommt, und
  wartet. Fahrzeuge und Bahn der Stadt zeigen dafür, wohin sie fahren (oben, „Verkehr und Leute zusammen“); beim Auto des Spielers sehen sie auf
  die Geschwindigkeit. Kommt es auf jemanden zu, geht er zur Seite, zur Not mit 3,8 m/s: auf die freie Seite, in der Enge (vor einem
  Schaufenster, zwischen Wagen und Bahn) dorthin, wo am meisten Luft bleibt. Die Wagen bremsen ihrerseits (`verkehr.rs`).
- **Die Bahn**: Wer an einer Haltestelle wartet, steigt in eine Bahn, die dort steht, einer nach dem anderen, fährt ein bis zwei Minuten und steigt
  an einer anderen Haltestelle aus, an der gerade eine Bahn steht. Dafür genügt, was die Bahn als Hindernis meldet.
- **Der Spieler** wird nie geschoben und nie eingesperrt: Wer ihm im Weg ist, tritt zur Seite, eher neben ihn als vor ihm her. Wer nicht
  kann (eine Ecke, eine Haustür), verliert nach einer Drittelsekunde für ihn seinen Körper, bis beide auseinander sind.
- **Türen**: Nur einer steht vor einer Tür; heraus kommt niemand, solange jemand davor steht. Die letzten Schritte auf den Stufen blendet das Bild ihn
  aus (die Türen der Häuser gehen nicht auf).
- **Grüßen** (E auf einen Menschen): 34 Zeilen nach Art und Tageszeit, deutsch und englisch. Lindner und Hagedorn stehen, wo sie standen.
- Für den Klang: `Gruss` einmal, `Gemurmel` je Gruppe, die redet, mit der Zahl der Leute.
- Wer allein in einem Kreis steht, redet nicht, bis ein zweiter kommt.
- Gespeichert wird alles (Abschnitt `PASS`, rund 150 KB): Ein Stand spielt sich weiter wie ohne ihn. Ändern sich später die Wege, beginnen die
  Leute neu.

**Die Figuren** (`content/leute/`). Sieben Modelle aus einem Baukasten (`mensch.jfs`): Arbeiter, Bürger, Dame, Magd, alter Mann, Junge,
Mädchen; die alte Frau ist die Magd in anderen Farben, gebeugt und kleiner. Kopf, Hände und Skelett (56 Knochen) sind die der Figur der
Stilprobe, auf die Maße von Mann, Frau und Kind gebracht, die Kleider eigene Hüllen aus Ringen, die in Schultern und Hüften ineinander
stecken. So sitzt derselbe Gang auf jedem, und ein gehobener Arm zieht keine Weste mit. Was nur manche tragen (Melone oder Strohhut,
Schnurrbart oder Vollbart, Kopftuch oder Haarknoten, Korb, Tasche, Stock, Zeitung), steht im Modell und wird je Mensch gewählt, die
Farben der Stoffe ebenso (die Texturen der Stilprobe, entfärbt, 256 Texel).

| Modell | Dreiecke nah (bis 9 m) | mittel (bis 28 m) | fern | Passung | Bewegung (Posen) |
| --- | ---: | ---: | ---: | --- | --- |
| Arbeiter | 17 288 | 3 260 | 868 | 0 Befunde | 0 (48), mit Besen 0 |
| Bürger | 17 968 | 3 384 | 868 | 0 | 0 (48) |
| Dame | 17 816 | 3 216 | 944 | 0 | 0 (44) |
| Magd | 17 772 | 3 192 | 852 | 0 | 0 (46), mit Besen 0 |
| alter Mann | 17 884 | 3 488 | 904 | 0 | 0 (44) |
| Junge | 16 232 | 2 848 | 864 | 0 | 0 (48) |
| Mädchen | 17 828 | 3 076 | 836 | 0 | 0 (44) |

Beide Prüfungen sind Regeln der Modelle (`model.expect_fit()` in jeder Stufe, `model.expect_motion()` nah) und stehen in der Suite
(`apps/modeltool/tests/leute_*.uis`). Geprüft werden die Testposen außer denen der Finger (Faust, Spreizen: das Spiel bewegt die Finger nicht)
und jede Schlüsselpose, die der Mensch im Spiel macht. Was erlaubt ist, steht mit Grund in `mensch.jfs` und `pruefung.jfs`; am meisten der Rock, der
zwischen beiden Beinen hängt: sitzend spannt er sich über die Knie, im Gehen kommt kein Bein durch ihn (die Bilder `gang_rock`).

**Die Bewegungen** (`content/leute/bewegungen.jfs`, `gesten.rs`): der Gang im langen Rock, der der Alten (gebeugt, kurze Schritte), Reden und
Zuhören im Wechsel, Schauen, Warten, Sitzen, Fegen, Grüßen; Männer und Kinder gehen wie die Figur des Spielers, mit Schritten nach ihren Beinen. Wie
einer steht, folgt allein aus seinem Zustand, der Phase des Schritts aus dem gegangenen Weg: kein Fuß rutscht, und wer in Sicht kommt, braucht keine
Vorgeschichte. Manche sehen dem Spieler nach, wenn er vorbeigeht.

**Im Bild** (`src/bild_leute.rs`) bekommt jeder bis 130 m um den Fokus eine von 273 vorbereiteten Figuren (je Modell 4 nahe, 9 mittlere, 26 ferne).
Posen entstehen nah in jedem Bild, mittel in jedem zweiten, fern in jedem vierten.

**Was sie kosten** (RTX 2070 SUPER, 1920 x 1080, Blick über den Markt am Morgen, 160 Figuren im Umkreis; die Maschine rechnete nebenbei für
andere, die Werte sind Mediane aus je 200 Bildern, zwei Runden):

| | ohne Leute | mit Leuten |
| --- | ---: | ---: |
| GPU je Bild | 8,64 und 8,79 ms | 9,25 und 9,02 ms |
| Vorbereiten des Bilds (CPU) | 0,90 und 0,84 ms | 2,69 und 2,41 ms |

Ihr Takt allein: 0,31 ms am Morgen (rund 170 nah), 0,19 ms am Abend. GPU-Speicher: 27 MB Netze, 1,4 MB Texturen. Der Skinning-Durchlauf
schreibt die 796 000 Ecken aller vorbereiteten Figuren in jedem Bild, auch die der unbenutzten; das steckt in beiden Spalten und ist nicht
für sich gemessen.

**Geprüft** (Gruppe `passanten`, auf Windows und Linux in `game2 --check`; mit `--ganz` zwanzig Minuten Morgen und zwanzig Minuten Abend):
Niemand steckt in einem anderen (am nächsten 0,34 m zwischen den Mitten, beim seitlichen Vorbeidrücken), in einem Wagen oder neben seinem
Weg; niemand springt; alle 7800 Ankünfte liegen höchstens 13 s hinter dem, was der Weg beim eigenen Schritt braucht. 91 Mal kehrte jemand um.
Der Spieler geht und läuft durch den Markt mit voller Geschwindigkeit und kommt aus jedem Ring heraus, auch in der Tür der Werkstatt. Sechs
nachgemachte Wagen und Bahnen (3 bis 11 m/s, keiner bremst) berühren niemanden. Ein Stand aus der Mitte spielt sich gleich weiter. Zwei Fehler hat
erst der lange Lauf gezeigt: Leute, die neben dem Knoten eines Platzes um einen Punkt kreisten (bis zu zwölf Minuten), und 600 Umkehrer in
zwanzig Minuten an den engen Stellen der Gehwege.

Mit `--welt build/game2-stadt` prüft die Gruppe jeden halben Meter der Wege gegen die gebackene Kollision: An keiner von 40 142 Stellen und an keinem
Ziel steht etwas im Weg, und überall stimmt die Höhe. Neun Höhen waren falsch (zwei Bordsteinecken und ein Platz um 15 cm, sechs im Weiler um
8 cm), weil sie aus dem Raster von 25 cm kamen; seit dem 16.12.2026 nimmt `wegebau.rs` sie aus den Dreiecken der Kollision am Punkt selbst und
setzt eine Stufe dorthin, wo der gebackene Bordstein liegt. An einer Stelle läuft ein Weg genau auf einer Bordsteinkante.

`game2 --sums`: `nachbau=006df978590d9e47`, `welt=c882b89c23aef972 values=2649` (ganze Stadt `159302bf98d63ce2`) wie vorher, neu
`leute=e5f641cc549450a8 values=172824` (je eine Minute Markt am Morgen und am Abend mit einem Wagen; seit dem 16.12.2026
`f672fea1a8f1db27`: andere Regeln vor dem Verkehr, andere Höhen). Stadt und Viertel gebacken wie zuvor
(`adce05264c86c7d2`, `f912421de96106f3`).

**Offen**

- In der mittleren Stufe (ab 9 m) haben die Hände keine Finger, und der Saum der Matrosenbluse schneidet im Gehen gezackt in die Hose.
- Das Ein- und Aussteigen ist mit einer nachgemachten Bahn geprüft (zwei Haltestellen im Wechsel); mit der echten (`bahn.rs`, ihre Türen)
  erst nach dem Zusammenführen. Die Leute in der Bahn sieht man nicht.
- Der Weiler Erlenried hat Wege, aber keine Bewohner (seine Höfe haben ihre Türen nicht in der Grammatik der Häuser).
- Marktstände gibt es nicht; niemand steht dahinter.
- Im Viertel (der Welt der Tests) und im Nachbau lebt niemand, nur in der ganzen Stadt.
- Ein Kind läuft für sich; Familien, Schulklassen, Hunde fehlen.

## Grundlagenrunde: das ruhige Bild und das Pflaster (Stand 16.12.2026)

Aus der Rückmeldung nach dem ersten Spielen (oben, Punkte 2 bis 4): Das Bild flimmert, es springt um ein paar Pixel, das Pflaster liegt
quer zu den Straßen.

### Woher das Flimmern kam

`game2 --ruhe DIR` misst es jetzt gegen eine Referenz mit 36 Proben je Pixel: Jede Ansicht wird über 14 Schritte eines Gangs (2,5 cm je
Bild) so gezeichnet, wie sie wirklich aussieht, wie das Spiel sie vorher zeichnete und wie es sie jetzt zeichnet. Was ein Bild neben
seiner Referenz zeigt, ist sein Fehler; ein Fehler, der auf seiner Fläche liegen bleibt, ist Unschärfe, einer, der von Bild zu Bild
wechselt, ist Flimmern. Die Fehler der Nachbarbilder werden dort genommen, wo die Fläche in ihnen liegt (aus Tiefe und Kameraweg). Das Maß
wird mitgemessen: die Referenz selbst, nur weicher gezeichnet, flimmert nicht; was das Maß dort anzeigt, steht neben jedem Ort. Eine
zweite Zahl („auf der Fläche“) fragt das Bild allein: wie sehr sich die Farbe einer Fläche von Bild zu Bild ändert, auf ihrem Weg verfolgt.
Auch die Referenz hat eine, denn Kanten geben etwas frei, Glas spiegelt anders, und 36 Proben im Quadrat eines Pixels lassen von einer
Fuge, die schmaler ist, noch etwas übrig.

Zwei frühere Fassungen des Maßes waren falsch: Die erste zählte die Bewegung scharfer Texturen, die zweite las Unschärfe als Flimmern (sie
verlor zwischen den Pixeln der Nachbarbilder feines Detail). Ihre Zahlen gelten nicht.

**Jede Ursache einzeln** (`--ruhe-teil ursachen`, die Stadt von vorher, 16 Proben; der Anteil der Pixel, die sich um mehr als 4 Stufen neben
der Referenz ändern):

| | Hohe Straße | ferne Dächer |
| --- | --- | --- |
| wie vorher (FXAA, trilinear) | 5,66 % | 3,79 % |
| ohne FXAA | 6,71 % | 4,88 % |
| ohne Texturen (jede ihre mittlere Farbe) | 5,57 % | 3,74 % |
| ohne Detailstufen, ohne deren Überblendung | 5,65 % | 3,79 % |
| ohne Umgebungsverdeckung | 5,38 % | 3,86 % |
| ohne Schatten | 7,24 % | 4,77 % |
| ohne Sonne (kein Glanz, keine Schatten) | 2,73 % | 1,44 % |
| nur anisotrope Filterung dazu | 5,79 % | 3,90 % |
| nur die Streuung der Normalen dazu | 5,65 % | 3,80 % |
| nur die zeitliche Kantenglättung statt FXAA | 0,97 % | 0,61 % |

Also: Sichtbar flimmerten die **Kanten der Geometrie**, die schmaler sind als ein Pixel oder an ihm entlanglaufen (Sprossen, Dachkanten,
Drähte, Masten), um so mehr, je heller die Sonne sie macht; FXAA nimmt davon ein Sechstel. Texturen, Schatten, Verdeckung und Detailstufen
tragen fast nichts dazu bei. Die schwarzen Ringe der Überblendung sind so wenige Pixel, dass sie im Mittel verschwinden; man sah sie, weil sie
als Linie mitwandern. Die anisotrope Filterung macht nichts ruhiger: Sie macht scharf (der Fehler fällt von 6,9 auf 4,7), und das Ruhige kommt
aus der Zeit.

Die Belichtung war keine Ursache: Das Spiel stellt die Uhr der automatischen Belichtung nie (`Scene::set_time`), sie bleibt beim Wert des
ersten Bilds stehen. Das Bild ist damit so abgestimmt, wie es freigegeben wurde; ich habe es so gelassen.

### Was das Bild jetzt ruhig macht

- **Zeitliche Kantenglättung** (`Antialias::Temporal` in render3d, [RENDER3D.md](RENDER3D.md#zeitliche-kantenglättung-game2-welle-5)): Jedes Bild
  wird um einen Teil eines Pixels verschoben gezeichnet und mit den Bildern davor gemittelt, jedes dorthin geholt, wo seine Punkte jetzt
  liegen. Figuren, Wagen und Bahn bringen ihre eigene Bewegung mit. Die schwarzen Ringe sind weg: Das Punktmuster der Überblendung wechselt
  von Bild zu Bild und mittelt sich aus.
- **Anisotrope Filterung** (8 Proben auf schnellen, 4 auf mittleren, 2 auf schwachen GPUs): Das Pflaster hat seine Steine bis zu den Häusern
  statt nach wenigen Metern zu verschwimmen.
- **Glanz in der Ferne**: Die Mip-Stufen der Normalenkarten behalten ihre Rauheit (`Scene::set_normal_spread`), feine Glanzlichter auf Glas
  und Ziegeln bleiben so breit, wie sie aus der Nähe sind.
- FXAA bleibt für schwache GPUs, Software und den Browser. Zum Vergleichen: `game2 --kanten zeitlich|fxaa|aus`, `--anisotropie N`.

**Gemessen** (RTX 2070 SUPER, 1920 x 1080, Flimmern in Stufen von 255):

| Ort | Pixel über 4 Stufen, vorher → jetzt | Mittel neben der Referenz | auf der Fläche (Referenz selbst) | Fehler |
| --- | --- | --- | --- | --- |
| Hohe Straße | 5,32 % → 0,60 % | 1,11 → 0,57 | 0,96 → 0,31 (0,50) | 5,8 → 4,3 |
| Markt zur Kirche | 2,66 % → 0,22 % | 0,69 → 0,40 | 0,55 → 0,21 (0,33) | 5,6 → 3,9 |
| Markt zur Brücke | 3,65 % → 0,28 % | 0,89 → 0,51 | 0,73 → 0,26 (0,42) | 5,5 → 3,9 |
| ferne Dächer | 3,62 % → 0,35 % | 0,86 → 0,48 | 0,72 → 0,28 (0,43) | 5,4 → 4,0 |
| Drähte | 3,34 % → 0,27 % | 0,92 → 0,53 | 0,81 → 0,27 (0,45) | 5,0 → 3,8 |
| Schaufenster | 1,52 % → 0,06 % | 0,57 → 0,29 | 0,50 → 0,16 (0,23) | 3,1 → 2,4 |
| Hafnergasse | 2,14 % → 0,17 % | 0,56 → 0,26 | 0,52 → 0,15 (0,21) | 1,8 → 1,6 |
| Markt am Abend | 1,83 % → 0,13 % | 0,46 → 0,23 | 0,38 → 0,12 (0,19) | 2,3 → 1,9 |

Was man sieht, sind die Pixel, die sich um mehr als vier Stufen neben ihrer Referenz ändern: Davon sind an allen acht Orten 4 bis 11 % übrig;
über 16 Stufen änderten sich vorher bis 0,4 % der Pixel, jetzt keiner mehr. Das Mittel über alle Pixel fiel neben der Referenz nur auf 47 bis
58 %, denn darin steckt, was die Referenz selbst flimmert: Auf der Fläche gemessen ist das Bild jetzt ruhiger als sie (29 bis 39 % von
vorher). Das Maß zeigt an einem Bild, das nicht flimmern kann, 0,05 bis 0,16 Stufen. Auch näher an der Referenz ist das Bild: Es ist schärfer,
nicht weicher.

Im Stehen stand das Bild vorher still, jetzt wechseln die Stellen im Pixel: Über 32 Bilder ändern sich 0,4 bis 1,5 % der
Pixel um mehr als 4 Stufen, unter 0,1 % um mehr als 16 (Kanten von Schatten unter Dachvorsprüngen, spiegelndes Glas, weit entfernte Sprossen).

Gemessen sind Ruhe und Kosten an der Stadt vor der letzten Korrektur des Pflasters (2 200 Dreiecke weniger); die Bilder des Pflasters zeigen den
letzten Stand.

**Kosten** (GPU, Median über 150 Bilder je Weg, die Wege abwechselnd):

| | Hohe Straße | ferne Dächer | Hafnergasse |
| --- | --- | --- | --- |
| ganzes Bild vorher → jetzt | 7,53 → 7,86 ms | 6,95 → 7,31 ms | 9,27 → 9,77 ms |
| zeitliche Kantenglättung | 0,35 ms | 0,35 ms | 0,37 ms |
| (zum Vergleich: FXAA) | 0,16 ms | 0,14 ms | 0,15 ms |
| anisotrope Filterung 8 und Streuung der Normalen | 0,14 ms | 0,16 ms | 0,27 ms |

Auf schwächeren GPUs ist es geschätzt, nicht gemessen: Die zeitliche Kantenglättung kostet je Pixel des Bildes, also etwa so viel mal, wie die
Karte langsamer füllt: auf einer Iris Xe (nach FXAA in RENDER3D.md rund das Dreifache) gut 1 ms in 1080p; dort rechnet das Spiel sie ein
(Klasse `Medium`, Anisotropie 4), auf `Low` und in Software nicht (FXAA, Anisotropie 2 und 1).

### Gleichmäßige Bilder

**Woher das Springen kam**: Das Fenster begann ein Bild, wenn seine Schleife herumkam. Das gab so viele
Bilder, wie die Maschine gerade schaffte (im Fenster gemessen 120 bis 170 je Sekunde auf einer Anzeige mit 60 Hz; wo Windows die Schleife nur im
Takt seiner Uhr weckt, 64), und jedes zeigte den Moment, in dem es begonnen wurde, nicht den, in dem man es sieht. Beim Gehen wandert der Boden vor den Füßen sechs Pixel je Bild; kam ein Bild einen Wechsel der Anzeige früher oder später,
sprang er um diese Pixel. Die Kamera selbst ist ruhig: 0,000 mm beim Stehen und beim Gehen über den Markt, am Bordstein steigt sie in rund 25
Takten um seine 15 cm.

**Jetzt** (`src/takt.rs`) gehört jedes Bild zu einem Wechsel der Anzeige: zu jedem, zu jedem zweiten, dritten ..., wie die Maschine mitkommt
(aus dem, was die Bilder CPU und GPU kosten), nie mehr als die Anzeige zeigt. Das Spiel geht um die Zeit zwischen zwei Wechseln weiter und
zeigt den Moment, in dem das Bild gesehen wird. Dafür sagt `plat::refresh_clock()` den Takt der Anzeige (Windows), und
`plat::precise_wait(true)` lässt die Schleife pünktlich aufwachen. Auf Linux kennt das Spiel nur die Länge des Takts, nicht seinen Moment: Die
Schritte sind so gleichmäßig, ein Bild kann aber einen Wechsel später erscheinen, wenn seine Fertigstellung gerade auf einen fällt.

**Gerechnet** (`game2 --test takt`, Anzeige, Schleife und Kosten in Zahlen gespielt, die Stadt mit 3 ms CPU und 8 ms GPU; um wie viel die
Schritte der Bewegung neben der Zeit liegen, zu der man sie sieht):

| Anzeige | vorher | jetzt | Bilder je Sekunde jetzt |
| --- | --- | --- | --- |
| 60 Hz | 3,9 ms (größter Fehler 14,6) | 0,0 ms | 60 |
| 120 Hz | 3,0 ms (9,4) | 0,6 ms | 60 |
| 144 Hz | 3,1 ms (12,2) | 0,7 ms | 72 |
| 165 Hz | 3,0 ms (9,6) | 0,5 ms | 83 |
| 60 Hz, andere Programme halten die Schleife auf | 4,7 ms (17,5) | 2,1 ms | 58 |
| 165 Hz, ebenso | 3,0 ms (9,6) | 1,2 ms | 76 |
| 165 Hz, die GPU schwankt um 25 % | 3,0 ms (9,6) | 0,2 ms | 83 |
| 165 Hz, die GPU schwankt um 45 % | 3,7 ms (9,6) | 2,9 ms | 83 |

Was bei 120 bis 165 Hz bleibt, sind die Bilder, die dreimal so lang rechnen (eins von 400): Sie kommen einen Wechsel später. Ohne die Uhr der
Anzeige (Linux) sind es im Mittel 1,3 bis 1,9 statt 3 bis 4 ms, mit aufgehaltener Schleife kaum weniger als vorher.

**Gemessen im Fenster** (`game2 --takt-fenster`, tests/takt.uis: Bilder, die die GPU 5 bis 7 ms kosten, sechs Sekunden wie vorher und sechs wie
jetzt, Anzeige 60 Hz). Die Maschine war dabei nie ganz frei:

| | vorher | jetzt |
| --- | --- | --- |
| Last 88 % | 162 Bilder je Sekunde, 3,6 ms daneben | 60,0 Bilder, 0,0 ms |
| Last 9 % | 123 Bilder, 4,3 ms | 58,6 Bilder, 2,3 ms |
| Last 70 % | 168 Bilder, 4,0 ms | 59,7 Bilder, 1,3 ms |
| in der Testreihe, neben den anderen Skripten | 160 Bilder, 3,8 ms | 60,0 Bilder, 0,0 ms |

Die beiden letzten Zeilen sind der heutige Stand, die beiden ersten der Stand vor der letzten Änderung. Das Fenster hat einen Fehler gezeigt, den die
Rechnung nicht kannte: Die erste Fassung halbierte die Bildrate, sobald vier Bilder ihren Wechsel verpassten, und fiel neben einer laufenden
Backung auf 29 Bilder je Sekunde (gerechnet bis auf 13). Jetzt bestimmen allein die Kosten, jeder wievielte Wechsel ein Bild bekommt; ein
verpasster lässt die nächsten Bilder früher beginnen.

### Das Pflaster folgt der Straße

Vorher lagen die Texturen im Gitter der Welt. Jetzt liegt über jeder Platte der Straßen, Gassen, Gehwege und Plätze ihr Belag
(`content/stadt/boden.jfs`, Teile „belag *“), gebaut mit zwei neuen Funktionen von modeltool: `geom.paving` schneidet eine Fläche entlang der
Wege und legt die Textur an ihnen entlang, `m.uv_path` tut dasselbe für Bordsteine und Rinnen.

- **Straßen**: Reihen aus Großpflaster quer von Bordstein zu Bordstein; an jeder Biegung drehen sie sich in Schritten von höchstens 2 Grad
  mit. An einer Kreuzung läuft die Hauptstraße (dann die breitere) durch, die andere endet an ihrer Kante.
- **Gassen und Wege**: gröbere, krummere Reihen. Die schmale Leitkante der Rillenschienen, bisher von der Platte verdeckt, ist zu sehen.
- **Plätze**: Reihen aus Kleinpflaster, ausgerichtet an der Straßenbahn, sonst an der längsten Seite; die Bahn darin auf einem Streifen
  von 3,5 m aus Großpflaster. Segmentbögen habe ich gebaut und verworfen: In der Schräge, aus der Höhe der Augen, sah der Markt damit
  gewellt aus, auch mit flacheren und ungleichen Bögen (Bilder im Archiv; die Textur „arcs“ bleibt in modeltool).
- **Gehwege** Sandsteinplatten in Bahnen längs, **Bordsteine** mit Fugen, **Rinnen** aus drei Reihen; die Brücken ebenso.
- **Höfe** behalten ihr rundes Pflaster, aber mit einer Kachel von 3 m statt 1 m: Man sah die Wiederholung.

Die alten Platten bleiben, unsichtbar, als das, worauf man geht und fährt: Dreieck für Dreieck dieselben (Material `nur_stoss`), und der Belag
ist nur im Bild (`zellkern.rs`). Keine Höhe und kein Schritt hat sich geändert. Er soll jede Fläche genau einmal
decken: In 18 der 72 Zellen nachgesehen, liegen an zwei Stellen noch Splitter von 70 cm² doppelt, und ein Spalt misst 0,6 cm²; die übrigen
Zellen sind darauf nicht geprüft. `model.sheet` sagt den Prüfungen, dass der Belag keine Rückseite hat.

Die Stadt wuchs dadurch um 21 000 von 48,6 Millionen Dreiecken und 8,4 MB Texturen. **Prüfsummen**: die Zellen sind neu, wie erwartet: die ganze
Stadt `zellen checksum=2b0eef7a812f8fbd` (vorher `adce05264c86c7d2`), das Viertel `9197e575e1584e07` (vorher `f912421de96106f3`), und die dritte
Zeile von `modeltool --checksum`, die das Viertel baut: `modeltool stadt
checksum=584ba94668c171f1 results=24146869` (vorher `461202c178feaaeb results=24023556`). Was man spielt, ist Bit für Bit wie vorher: `game2 --sums` mit allen
drei Zeilen, Straßenbahn, Verkehr und Klang. In der ganzen Stadt bestehen `boden` (11) und `grenzen` (98 Prüfungen).

Zum Ansehen ohne Backen, in einer halben Minute: `modeltool --szene apps/game2/content/stadt/boden_probe.jfs --out DIR --eye X,Y,Z --target
X,Y,Z`. Bilder vorher und nachher: `C:\Users\jakob\Documents\JFLib-wip-archiv\g2grund-bild`.

### Offen

- Die Uhr der Anzeige ist die des Windows-Compositors; steht das Spiel auf einem zweiten Monitor mit anderer Rate, und auf Linux, kennt es nur
  die Länge des Takts (oben).
- Die automatische Belichtung steht seit Welle 4 still (`Scene::set_time` fehlt): Soll sie folgen, ändert sich das Bild an hellen und dunklen
  Orten. Das ist eine Frage an den Nutzer.
- Durchsichtiges (Fensterglas, Wasser) bekommt die Bewegung dessen, was dahinter liegt; am Brunnen und an Scheiben sieht man davon nichts.
- Die Rillen der Schienen sind mit Pflaster gefüllt statt leer. Die Schienen selbst liegen an den Ecken des Plans eckig (wie zuvor).
- Segmentbögen für Plätze sind verworfen; die Bilder liegen im Archiv, falls der Nutzer sie doch will.
- Schwankt die GPU um mehr als einen Wechsel der Anzeige (45 % auf 165 Hz), sind einzelne Bilder zu früh fertig; dagegen hülfe nur, das Zeigen
  selbst zu verzögern.
- Die Zahl der Ruhe, die alle Pixel mittelt, liegt bei der Hälfte von vorher, nicht bei einem Drittel (oben).
- Nicht gemessen: andere GPUs als die RTX 2070 SUPER (Iris Xe, T500, UHD 615).

## Grundlagenrunde: die Welt (Stand 16.12.2026)

Zweig `claude/g2grund-welt` (Basis 43cf930e8), zu S35: wie die Stadt gespeichert, geladen und gezeichnet wird, von Grund auf neu. Der
Entwurf mit den Zahlen vorher steht in [GAMECORE.md, „Nah und fern"](GAMECORE.md#nah-und-fern-spiel-2-grundlagenrunde-s35), das Backen in
[modeltools README, „Near and far"](../apps/modeltool/README.md#near-and-far-game-2-foundation-round-s35). Bilder und Messungen in
`C:\Users\jakob\Documents\JFLib-wip-archiv\g2grund-welt\`.

**Was jetzt anders ist**

- **Nah**: volles Detail nur bis 80 m um den Spieler, in Stücken von 32 m (vorher 260 m in Zellen von 128 m). Was niemand sehen kann
  (die Rückseite eines Balkens an der Wand, die Unterseite der Ziegel, das Innere einer Krone), ist nicht mehr darin: 32,7 statt 48,5
  Millionen Dreiecke in der ganzen Stadt.
- **Fern**: jeder der 72 Blöcke hat einen Stellvertreter, die Form seiner Häuser mit einer gebackenen Farbtextur. Alle sind immer da;
  vom Dach aus sieht man jetzt bis zu den Feldern hinter der Stadt.
- **Der Tausch** von nah und fern geschieht in einem Bild, außerhalb der Sicht oder näher als 60 m. Detailstufen, Überblenden und
  Punktmuster gibt es in diesem Spiel nicht mehr.
- **Die Kollision der ganzen Stadt** ist immer im Speicher (1,2 Millionen Dreiecke, vorher jedes Dreieck des Bildes), so einfach, wie
  ein Fuß und ein Rad sie brauchen. Ein Loch im Boden kann nicht mehr entstehen, weil nichts davon nachgeladen wird. Die Flügel der
  Ladentür lässt schon das Backen weg.
- **Schatten** in drei statt vier Kaskaden: Die erste reicht 8 m weit (vorher 4 und 9), die anderen beiden sind wie vorher.
- **Die Modelle** (Werkstatt, Figur, Wagen, Geräte) bringen ihre Texturen fertig für die Grafikkarte mit. Bisher las das Spiel ihre Bilder
  bei jedem Start, rechnete sie um und behielt eine halbe Gigabyte davon im Speicher.
- **Bilder je Sekunde**: so viele, wie die Anzeige braucht, höchstens 80 (bei 144 Hz 72, jedes zweimal gezeigt). Bisher zeichnete das
  Fenster ohne Grenze, mit allem, was die Grafikkarte hergab. `game2 --rate N` wählt eine andere Zahl, 0 keine Grenze (`takt.rs`,
  `Takt::grenze`).

**Zahlen** (RTX 2070 SUPER, 1920 × 1080, die ganze Stadt; vorher und nachher auf derselben Maschine, auf der die ganze Zeit andere
Sitzungen bauten)

| | vorher | jetzt | Ziel |
| --- | --- | --- | --- |
| Arbeitsspeicher des Prozesses | 4,3 bis 4,5 GB | 0,65 GB am Markt, 0,8 GB beim Gehen, 1,1 GB beim Fahren | unter 1,5 GB |
| private Bytes | 10,7 bis 10,9 GB | **2,3 GB am Markt, 2,6 beim Gehen, 2,9 beim Fahren** | unter 1,5 GB, **verfehlt** |
| Grafikkarte | mindestens 5,7 GB (Texturen und Netze) | 1,8 GB im Ganzen (945 MB Texturen, bis 513 MB Netze in 624 MB Platz) | unter 3 GB |
| GPU je Bild, Gehen: Median / 95. Perzentil | 8,1 / 9,5 ms | 4,9 / 5,1, 4,9 / 5,1 und 4,9 / 5,2 ms (drei Läufe) | 5 / 7 ms |
| GPU je Bild, Fahren | 6,5 / 8,4 ms | 3,7 / 5,0 und 4,5 / 5,1 ms (zwei Läufe) | |
| GPU je Bild, Stehen am Markt | nicht gemessen | 3,9 / 4,7 ms (ein Lauf) | |
| langsamstes Bild, in dem nahe Stücke kommen oder gehen (CPU und GPU), Gehen | 16 ms | 9,3, **19,6** und 7,4 ms; über 12 ms 0, 1 und 0 von je 30 | keines über 12 ms, **in einem von drei Läufen verfehlt** |
| dasselbe beim Fahren | 50 ms | 8,6 und **12,1 ms**; über 12 ms 0 und 1 von je 317 | keines über 12 ms, **in einem von zwei Läufen verfehlt** |
| vom Start des Programms bis alles um den Spieler da ist | allein die Zellen um den Anfang 6,5 bis 17 s | 1,9 bis 2,5 s (5,4 s CPU), unter voller Last 12 s | unter 10 s |

Dateien: `vorher_stadt.txt`; `nachher_gehen_1.txt` bis `_3`, `nachher_fahren_1.txt`, `_2`, `nachher_stehen_1.txt`. Bei den Läufen nachher rechnete auf der
Grafikkarte sonst fast nichts, auf den Kernen bauten zeitweise andere mit; beim Lauf vorher war auch die Grafikkarte nicht allein, ein
Teil des Unterschieds kann daher kommen. Mit anderen Programmen auf der Grafikkarte waren es eine Stunde früher beim Gehen 5,1 / 6,9 ms. Fünf frühere Läufe mit mehr Last daneben (`frueher`, fast dieselbe Welt)
hatten schlechtere Ausreißer: Bilder mit Stücken beim Gehen bis 15,6, beim Fahren bis 34,8 ms, dort rund 30 von 317 über 12 ms.
Der Median liegt nur 2 bis 3 % unter dem Ziel: Was die Leute und der Verkehr dazu bringen, passt nicht mehr hinein. Auch Bilder, in
denen kein Stück kommt oder geht, dauerten bis 54 ms (beim Gehen 2 bis 80 von 5 370 über 12 ms). Die Ausreißer kommen also wenigstens zum
Teil von der belegten Maschine; getrennt gemessen ist das nicht. Der Start ist ohne Fenster und mit den Dateien im Cache von Windows
gemessen.

**Sieht man den Tausch?** Im gewöhnlichen Lauf (dreimal gefahren, einmal gegangen) stand kein Stellvertreter näher als 60 m, so wie es sein soll.
`--bench-teil horizont` vergleicht das Bild vor und nach jedem Tausch, sonst nichts geändert. Beim Gehen 30 Tausche im Blick: im
schlechtesten Bild 0,09 % der Pixel um mehr als 8 von 255 anders, kein Fleck von 12 × 12 Pixeln. Beim Fahren 386 bis 390: im Median 0,000 %, am 95.
Perzentil 0,4 %; in 30 von rund 307 Bildern ein Fleck, der größte 36 solcher Quadrate. Fast immer sind es Fassaden, die man ganz schräg
sieht (Bilder in `horizont`): Dort kann man den Tausch beim Fahren bemerken. In einem der drei Läufe dieser Messung wechselte auch ein
Stück Straße dicht vor dem Wagen (6,7 % der Pixel); sie nimmt Stücke nur in jedem vierten Bild an, im gewöhnlichen Lauf kam das nicht vor.

**Backen**: alle 72 Blöcke nah und fern in 21 Minuten (7 076 s Rechenzeit), während andere Sitzungen ebenfalls backten; Skripte, Texturen,
Kollision und Modelle kamen dabei aus dem Vorrat und kosten zusammen noch einmal rund 1 500 bis 2 000 s Rechenzeit. Aus dem Nichts wären
das auf zwölf freien Kernen 12 bis 15 Minuten: eine Schätzung, gemessen ist es nicht. Auf der Platte 1,0 GB (nah 746 MB, fern 278,
Kollision 11). Eine geänderte Zelle backt wie bisher allein.

**Ein geändertes Haus bei laufendem Spiel** (Hutmacher Engel in der ganzen Stadt, ein Stockwerk weniger): vom Anfang des Backens bis das Spiel
es bemerkt 87 s (366 s Rechenzeit, andere bauten mit; unter voller Last waren es 154 s; Ziel „etwa eine Minute"), getauscht in 0,8 s, das langsamste
Bild dabei 51 ms. Figur und Wagen blieben, wo sie waren (Bilder in `tausch`).

**Neue Werkzeuge**: `game2 --speicher` (was das Spiel hält und was ein Bild kostet), `--ansichten DIR [--gegen DIR2]` (sechzehn Orte
morgens und abends gegen einen früheren Lauf), `--bench --bench-teil horizont` (was der Tausch im Bild ändert), `--nah R`, `--rate N`;
`welt.py --zuegig` (das Backen mit gewöhnlicher Priorität, wenn andere alle Kerne beschäftigen).

**Prüfungen**: `build_rs.py check` in Ordnung; `cargo check` der Bibliothek für Windows, Linux, wasm32 und Android, mit und ohne `std`. Windows: game2 9 von
9 Skripten, gametest 4 von 4, render3dtest 59 von 59, modeltool 28 von 29 und das letzte (`ferne`) nach einer Korrektur an der Prüfung einzeln.
Linux: gametest 4 von 4, game2 9 von 9 auf einem etwas früheren Stand, auf dem letzten `--check` (4 154 Prüfungen) und die beiden Skripte zum
Laden; von modeltool nur `ferne` und `vorrat`, von render3dtest nur `horizon`, `gltf`, `cells`, `cellswap`, `lists`, `casters`.
`game2 --test boden` läuft jetzt im Viertel und in der ganzen Stadt: 294 912 Strahlen über alle 72 Blöcke, keiner ohne Boden; 1 934-mal die
Figur hingestellt, keinmal gefallen. Sechzehn Orte morgens und abends, vorher und nachher (`vorher`, `nachher`, je Ort ein Bild mit den
Unterschieden): am Boden 0,1 bis 2,0 % der Pixel um mehr als 8 anders, vom Dach aus 13 %, weil man dort jetzt die Landschaft bis
zum Rand sieht. Jeder Ort ist zu wenigstens einer Tageszeit nebeneinander angesehen, sechs davon auf einem
früheren Stand. An manchen Hausecken zeigt jetzt der Eckpfosten zum Giebel hin, wo vorher der Putz zu sehen war (beide liegen in
einer Ebene, das Backen legt jetzt das Holz 2 mm davor). Dabei fielen zwei Fehler auf, die behoben sind: Schlitze unter den Hauben
der Schornsteine und ein Zaunpfosten ohne Vorderseite (das Weglassen des Unsichtbaren sah schmale Ränder nicht; jetzt prüft es sie,
`modeltool --test ferne`, `raender`), und Schatten unter den Dächern, die fehlten, solange die Stellvertreter in die letzte Kaskade
warfen. Offen blieben die Fensterläden (seit dem Zusammenführen behoben, siehe dort). Die Helligkeit des Himmels schwankt zwischen zwei Läufen desselben Programms um bis
zu 4 von 255 (die automatische Belichtung).

**Prüfsummen**: `game2 --sums`: `nachbau=f20f4499a36535d3 values=2674` und `werkbank=7ebf31e3e8d20e67 values=6414` wie vorher; `welt=` im Viertel `fb3958b2782cb856
values=2673` (vorher `2e6d556bba808174 values=2674`), in der Stadt `be83b192e0b943ff values=2673` (vorher `67b1399e351573f7`): die Kollision ist eine
andere. Die Zellen: Stadt `27eb3b12383d657f` (vorher `adce05264c86c7d2`), Viertel `c0f2039de6c1e5eb` (vorher `f912421de96106f3`). Alle Zeilen
von `game2 --sums` sind auf Windows und Linux gleich. Unverändert, ebenfalls auf beiden: physicstest (alle fünf), game1, animtest, gametest
(`8edfe993e4ffcb65`; storysum, cellsum und cells2sum nur unter Windows nachgerechnet) und die vier Zeilen von `modeltool --checksum`.

**Offen**

- Private Bytes: Windows zählt dort mit, was der Treiber für die Grafikkarte hält (1,8 der 2,3 bis 2,9 GB). Weniger ginge mit der größten
  Stufe der nahen Texturen nur für die nächsten Stücke (rund 270 MB), Ecken mit 16 statt 32 Byte (rund 220 MB) und den fernen Texturen
  in BC1 (rund 100 MB). Das ergäbe 1,7 bis 2,2 GB, also auch noch nicht das Ziel. Außerdem wächst der eigene Teil beim Fahren von 0,5 auf
  1,0 GB; woran das liegt, ist nicht untersucht.
- **Schräge Fassaden** sind in der Ferne weicher als früher. Anisotrope Filterung (8fach, ausprobiert, nicht eingebaut) macht Fenster und Schilder
  klarer und kostet beim Gehen rund 0,1 ms; die schmalen Läden behebt sie nicht.
- Das Marktviertel der Tests hat dieselben drei Welten, aber weiter ein gemeinsames Skript: Ändert sich dort ein Haus, backen alle
  vier Blöcke.

## Grundlagenrunde: zusammengeführt (Stand 16.12.2026)

Zweig `claude/g2-leben`: Klang und Werkbank, Bahn und Verkehr, die Leute, das ruhige Bild mit dem Pflaster und die neue Welt zusammen. Was beim
Zusammenführen dazukam:

- **Ein Bildtakt statt zwei.** Beide Zweige der Grundlagenrunde hatten einen gebaut. Geblieben ist `takt.rs` (jedes Bild gehört zu einem Wechsel der
  Anzeige) mit der Grenze von 80 Bildern je Sekunde aus dem anderen (`Takt::grenze`, `--rate N`).
- **Das Pflaster in drei Welten.** Es liegt als reines Bild (Teile `belag *`) über Platten, auf denen man geht (Material `nur_stoss`). Nah gehört es
  in das Stück seiner Platte, die Kollision hat nur die Platte, der Stellvertreter die Platte mit den Farben des Pflasters. Ohne das lag
  es nah und fern in verschiedenen Stücken.
- **Fassaden in der Ferne.** Zwei Fehler der Hülle: Die Gewände einer ganzen Fassade sind eine Platte, so groß wie ihre Wand, und gleich große
  Körper wurden nie gegeneinander gehalten (die Platte stand vor der halben Breite jedes Ladens). Und ein dünnes Brett durfte 44 cm vor dem Grund
  einer Einfahrt liegen und fiel weg (Tore fehlten). Am Markt sind nah und fern jetzt auf 60 m kaum zu unterscheiden.
- **Kein Boden, den man nicht sieht.** Das Backen hält den Boden der Kollision alle halben Meter gegen das Gebaute (`kollision::zu_hoch`; Zeilen mit
  „ACHTUNG"). Es fand zwei Fehler: die 12 cm hohe Kante einer Ufermauer um eine Ecke als Platte über dem Weg innen, und großen Boden, der an
  nach innen gewölbten Ufern beim Vereinfachen über das Wasser wuchs. Was noch gemeldet wird, sind Holzstapel, die als Kasten gelten.
- **Leute und Fahrzeuge** nehmen ihre Texturen fertig aus dem Backen. Die Stoffe der Leute kamen aus den Bildern der Figur, die das neue Laden nicht
  mehr liest.

| RTX 2070 SUPER, 1920 × 1080, ganze Stadt **mit Leuten, Verkehr und Bahn**, offscreen | Stehen am Markt | Gehen | Fahren | Ziel |
| --- | --- | --- | --- | --- |
| GPU je Bild, Median / 95. Perzentil | 4,6 / 5,4 ms | 5,5 / 5,8 ms | 4,5 / 5,7 ms | unter 6,7 ms (40 % bei 60 Bildern/s) |
| CPU je Bild, Median / 95. Perzentil | 2,2 / 3,0 ms | 1,8 / 2,5 ms | 1,6 / 3,0 ms | |
| langsamstes Bild (CPU und GPU addiert) | 9,6 ms | 14,8 ms | 13,6 ms | |
| langsamstes Bild mit kommenden oder gehenden Stücken | | 9,2 ms | 10,7 ms | 12 ms |
| Arbeitsspeicher des Prozesses, höchstens | 0,67 GB | 0,97 GB | 1,21 GB | 1,5 GB |
| private Bytes, höchstens | 2,5 GB | 2,9 GB | 3,1 GB | 1,5 GB, **verfehlt** |
| Grafikkarte, höchstens | 1,9 GB | 1,9 GB | 1,9 GB | 3 GB |

Laden am Markt bis alles im Bild ist: 2,0 s (offscreen, Dateien im Cache von Windows). Backen der ganzen Stadt mit Skripten, Texturen und Modellen
aus dem Vorrat: 11 Minuten.

**Geprüft**: `game2 --check` im Viertel 12 013 679 von 12 013 679; die Gruppen welt, boden, grenzen, verkehr, passanten und bild in der ganzen Stadt
12 425 657 von 12 425 657; die zehn Skripte auf Windows und Linux. Prüfsummen der Zellen: Stadt `e7dbda1d0e904f29`, Viertel `2213632a6534c80d`. `game2 --sums`
auf der fertig gebackenen Welt: `welt=c183c47ae9e874bd` im Viertel, `c403816dac1bf0a1` in der Stadt; `nachbau` und `werkbank` wie vorher.

**Die Ruhe in der neuen Welt** (`game2 --ruhe`, dieselben acht Orte): Pixel über 4 Stufen vorher → jetzt: Hohe Straße 5,35 → 0,61 %, Markt zur
Kirche 2,55 → 0,19 %, Markt zur Brücke 3,65 → 0,28 %, ferne Dächer 3,54 → 0,31 %, Drähte 3,37 → 0,27 %, Schaufenster 1,47 → 0,06 %, Hafnergasse
2,08 → 0,17 %, Markt am Abend 1,81 → 0,12 %; über 16 Stufen keiner. Die Kamera steht im Stehen und auf dem Markt still; über Gleise und
Bordstein bewegt sie sich höchstens 7 mm je Takt.

**Volle Testreihe** auf 8e39ef8bb (Windows und Linux, 83 min): 1702 von 1709 Skripten, 705 Unit-Tests; `build_rs.py check`, `tools/gendoc.py --check`
und `cargo check` von render3d, game_render3d, plat, gltf und game für wasm32 und Android grün. Die Fehler, alle bekannt: jfWord `rich_fields` und
`rich_field_remove` (Windows und Linux), fonttest `selftest` (beide) und `render2dtest/window.uis` unter Linux (dieselben 1904 Pixel wie auf
origin/main 318dc7681: die Umgebung in WSL; render2d ist in diesem Zweig nicht angefasst).

**Offen**

- Private Bytes (siehe „die Welt"): größte Stufe der nahen Texturen nur ganz nah, kürzere Ecken, BC1 für die Ferne.
- Wo jemand dicht vor der Kamera vorbeigeht, kostet der Hauptdurchgang für einige Bilder 8 bis 9 statt 2,4 ms (17 von 5 400 Bildern über
  12 ms); nicht untersucht.
- Zwei Straßenbahnen, die sich begegnen, gibt es nicht: eine Ausweiche fehlt.

## Der Übungsplatz Munster (Stand 17.12.2026)

Ein eigener Teil des Programms, **getrennt von Gerbersheim und seiner Geschichte**: ein Truppenübungsplatz der Gegenwart in der Lüneburger Heide, im
Startmenü unter „Militär" (bis zur [Militär-Welle 1](#militär-welle-1-startseite-standort-und-spielerkarte-stand-18122026) „Truppenübungsplatz Munster"). Entstanden ist er als Experiment; der Nutzer wollte ihn im Spiel behalten, aber nichts davon in der Stadt. Darum
gilt: in Gerbersheim gibt es keine Panzer, keine Waffen und keine Tasten dafür, sein Bild und seine Prüfsummen sind dieselben wie ohne den
Übungsplatz (32 Ansichten Pixel für Pixel verglichen, `welt=c403816dac1bf0a1`). Modelle, Modellliste, gebackener Ordner, Werkzeug und Skripte sind
eigene; ohne sie fehlt nur der Eintrag im Menü.

- **Die Karte** (`game2_core/munster.rs`, `src/bild_munster.rs`): 2,5 × 2,5 km aus Rauschen und gesetzten Orten, kein Plan von GameCAD. Blühende Heide,
  Kiefern, Birken, Wacholder; ein Hof mit Hallen und Kaserne, ein Heliport, ein Panzergelände mit Hügeln, Furt und Panzergraben, sechs Schießbahnen
  mit festen und fahrenden Scheiben, ein Übungsdorf. 21 600 Bäume, die umfallen können; die Erde lässt sich graben und aufschütten.
- **25 Fahrzeuge und Hubschrauber** (`content/fahrzeuge`, Bauplan in `PANZER.md` und `FAHRZEUG.md`; ihre Werte in `game2_core/arten.rs`), jedes mit zwei
  Wracks: Kampf- und Schützenpanzer, Rad- und Flugabwehrfahrzeuge, eine Panzerhaubitze, vier Dienstfahrzeuge, sieben Hubschrauber. Ohne
  Hoheitszeichen und ohne Markennamen.
- **Ein Geschütz hinter dem Lkw** (`game2_core/anhaenger.rs`, unten): die Feldhaubitze, zweimal auf dem Platz.
- **Was sie können**: Panzerung aus Platten und inneren Teilen (`beschuss.rs`), Geschosse, Raketen und Lenkflugkörper (`waffen.rs`, `gefecht.rs`), ein
  Flugmodell (`flug.rs`), Feuerleitkarte der Haubitze, Radar der Flak, Bagger, Kran mit Winde, eine Brücke in zwei Hälften, Nachschub und
  Instandsetzung, Besatzungen für beide Seiten (`panzer_ki.rs`). Menschen kommen nicht zu Schaden, Getroffenes brennt leer aus.

```sh
python build_rs.py app modeltool --target win --release && python build_rs.py app game2 --target win --release
python apps/game2/tools/munster.py                    # alle Modelle nach build/game2-munster (etwa eine Stunde), neben das Programm verlinkt
python apps/game2/tools/munster.py --skripte          # die Fensterskripte (tests/munster): sie brauchen das Gebackene, die Testreihe kennt sie nicht
build/release/win/game2.exe --munster-bilder DIR --welt build/game2-stadt [--nur fahr_,heli_,bruecke,arbeit,schlacht,kosten]
build/release/win/game2.exe --munster-schlacht        # ein Gefecht ohne Bild
```

| RTX 2070 SUPER, 1600 × 900, offscreen | Heide am Boden | Hof | aus der Luft |
| --- | --- | --- | --- |
| GPU je Bild, Median | 8,1 ms | 3,2 ms | 2,8 ms |
| CPU je Bild, Median | 2,7 ms | 2,5 ms | 2,6 ms |

Ein Takt mit 35 Fahrzeugen im Gefecht: 3,3 ms. Laden: 6 s.

**Geprüft**: die Gruppen `panzer` (1968), `flug` (289) und `munster` (712) in `game2 --check`; die Passung jedes Modells, heil und als Wrack, ohne Befund.

**Volle Testreihe** auf d2c147dfd (Windows und Linux, 17.12.2026): 1748 von 1755 Skripten, 749 Unit-Tests. Bekannte Fehler: jfWord `rich_fields` und
`rich_field_remove` (beide Systeme), `render2dtest/window.uis` unter Linux. Dazu unter Windows `plattest/screen.uis` und `touch.uis`: sie fotografieren den
Bildschirm und lesen den Zeiger, und am Rechner wurde gearbeitet; `plat` und `plattest` sind in diesem Zweig nicht angefasst.

### Das Geschütz hinter dem Lkw (17.12.2026)

Der Lkw zieht die Feldhaubitze wie einen Anhänger, sie wird abgehängt, in Stellung gebracht und dann gespielt wie die Panzerhaubitze: dieselbe Karte,
dieselbe Granate. Sie ist ein Fahrzeug wie die anderen (`Art::Feldhaubitze` in `arten.rs`, mit den Bild-Tasten erreichbar); was nur ein Anhänger hat, steht in
`anhaenger.rs` und kennt kein bestimmtes Fahrzeug. Wessen Datei einen `HAKEN` nennt, zieht; wessen `ANTRIEB` `"gezogen"` ist, wird gezogen
(`FAHRZEUG.md`, „Anhänger“).

| Taste | im Lkw | am Geschütz | zu Fuß |
| --- | --- | --- | --- |
| V | anhängen, abhängen (steht die Öse hinter dem Haken, sagt ein Hinweis, wie weit es noch ist) | abhängen | an der Öse: anhängen, abhängen |
| T | | in Stellung gehen, fahrbereit machen (je 5 bis 7 s) | |
| B | | die Feuerleitkarte | |
| A D | | die Mannschaft dreht das ganze Geschütz (9° je Sekunde) | |
| Bild auf, Bild ab | das nächste Fahrzeug, auch die Geschütze | ebenso | in das letzte |

- **Wo sie stehen**: eine auf dem Hof, ihre Öse 3,5 m hinter dem Haken des Lkw (zurücksetzen, V); eine in Stellung in der Heide südlich des Panzergeländes.
- **Das Gespann**: ein Kugelgelenk von `lib/physics` am Haken, das sich 74° weit knickt; eigene Räder, 9 t, die Bremse des Lkw wirkt auch dort. Beim Anhängen
  hebt die Mannschaft die Öse hinüber: das Gelenk hält sie an einem Ort, der von ihr zum Haken gleitet. Geht eins von beiden verloren, löst es sich. An der
  Physik war nichts zu ergänzen.
- **In Stellung**: Die Holme gehen auseinander und senken sich, bis sie auf dem Boden liegen, wo der auch ist; das Rohr schwenkt nach vorn. Es schwenkt 20° zu
  jeder Seite (auf der Karte zwei gestrichelte Linien); liegt das Ziel daneben, dreht die Mannschaft die Lafette von selbst. 24 Schuss, 12 s zum Laden, der
  Lkw bringt neue. Nur in Stellung feuert sie, nur fahrbereit hängt sie am Haken.
- **Die Mannschaft**: sechs Mann, nur im Bild. Sie steht daneben, schiebt an den Holmen, steigt auf den Lkw, geht allem aus dem Weg, was dort fährt, und läuft vor
  Einschlägen davon. Im Gefecht bringt sie ihr Geschütz selbst in Stellung und feuert wie die der Panzerhaubitze.
- Der Wurfbogen beider Haubitzen wird flacher, wo das Geschütz schief steht und sein Rohr nicht weiter hochgeht (`Panzer::bogen`); vorher kam es dort nie zum Schuss.

| gemessen (`--test anhaenger`) | |
| --- | --- |
| Höchsttempo, auf 54 km/h | 77 km/h in 11,4 s (der Lkw allein: 90 km/h, 9,2 s) |
| Schlangenlinien und Vollbremsung bei 77 km/h | Knick höchstens 2,3°, 35 m Bremsweg |
| engster Kreis | der Lkw 18,0 m, der Anhänger 16,7 m |
| über Schwellen von 12 cm, über die Heide, durch die Furt (1,05 m Wasser) | die Öse nie mehr als 1 mm vom Haken |
| ein Takt mit Lkw und Anhänger | 40 µs statt 26 µs |

```sh
python apps/game2/tools/munster.py feldhaubitze                 # das Modell und seine zwei Wracks
build/release/win/game2.exe --munster-bilder DIR --welt build/game2-stadt --nur anhaenger,fahr_feldhaubitze
python apps/game2/tools/munster.py --skripte anhaenger          # im Fenster: an den Haken, fahren, abhängen, Karte, Schuss, fahrbereit
```

**Geprüft**: die Gruppe `anhaenger` (93), dazu `panzer` (1987), `flug` (289) und `munster` (787); die Passung des Modells auf dem Marsch, beim Herumschwenken,
in Stellung an allen Anschlägen und für beide Wracks ohne Befund. **Offen**: Die Holme stoßen gespreizt an nichts (nur der geschlossene Anhänger ist ein Körper bis zur Öse);
rollende Räder hört man nicht.

**Offen** auf dem Platz: der Baggerarm stößt nirgends an; der Kran hebt nichts; Bäume verdecken höher als 3,6 m nicht die Sicht der Besatzungen. (Das Raster des Bodens ist seit
der [Engine-Welle 1](#engine-welle-1-land-und-pflanzen-stand-17122026) 1 m.)

### Der Flugplatz und der Eurofighter (17.12.2026)

Der Wunsch: eine Startbahn auf den Platz, dann ein Eurofighter, mit dem man rollt, startet, kämpft und wieder landet. Einen Gegner in der Luft gibt es
nicht, und die Besatzungen des Spiels fliegen ihn nicht.

- **Der Flugplatz** (`game2_core/flugplatz.rs`, `src/bild_flugplatz.rs`) liegt im Westen: die Bahn 18/36 mit 1800 × 45 m und allem, was darauf gemalt ist, ein Rollweg
  mit drei Querwegen, Vorfeld, zwei Hallen, Flugleitung, Windsäcke, Lampen an den Kanten und je Anflug vier Lampen, die rot und weiß den Gleitweg zeigen. Vor und
  hinter der Bahn ist der Wald gefällt und das Land flach; die Straße zum Hof führt hin.
- **Das Land darum** (`src/bild_weite.rs`): wo früher ein Waldring aufhörte, liegen jetzt 36 km Land im Umkreis, aus Flurstücken gerechnet: Kiefern- und Laubwald,
  Äcker in Streifen mit Wegen und Baumreihen, Wiesen, Heide, drei Seen, neun Dörfer, Straßen. Das Spiel fragt dieselben Flurstücke, wenn etwas hineinfliegt. Über den
  Bäumen des Platzes hebt sich ab 70 m Augenhöhe ein Dach aus Kronen: von oben sah man sonst den braunen Boden zwischen ihnen.
- **Der Luftraum**: 13,5 km um die Mitte, 6500 m hoch. Ab 10,5 km steht ein Hinweis im Bild, und das Flugzeug dreht sanft um; gegen den Rand fliegt niemand.
- **Das Modell** (`content/fahrzeuge/eurofighter*.jfs`, `FAHRZEUG.md`): Delta mit Entenflügeln, Einlauf unter dem Bauch, Schubdüsen aus Lamellen, die sich mit dem Schub
  stellen, Fahrwerk mit Klappen, Luftbremse, Ruder, eine Haube zum Öffnen, Cockpit mit Sitz und Pilot, 16 Lasten, die beim Schuss verschwinden. 15,96 × 10,95 × 5,28 m
  nach veröffentlichten Maßen; Spur und Radstand nach Zeichnungen geschätzt. Keine Hoheitszeichen, nur eine neutrale 27.
- **Der Flug** (`game2_core/jet.rs`): Auftrieb, Widerstand, Schub mit Höhe und Mach als echte Kräfte; die Lage führt ein Regler, der die Nase dahin bringt, wohin die Maus
  zeigt. Darum überzieht es nur, wenn der Schub fehlt, und richtet sich von selbst auf. Zwei Triebwerke, Nachbrenner, 9 g, Strömungsabriss bei 27 Grad.
- **Landen ohne Pilotenschein**: B schaltet die Anflughilfe ein: Tore den Gleitweg hinab, zwei Nadeln für Seite und Höhe, der Schub hält 274 km/h, das
  Fahrwerk fährt aus. Kurz über dem Boden fängt es von selbst ab. V wirft den Bremsschirm aus.
- **Waffen** durch das vorhandene System: 27-mm-Kanone, IRIS-T, Meteor, Brimstone, Lenkbombe, Täuschkörper. Der Versorger lädt alles nach. Die Flugabwehr auf dem Platz
  schießt auf den Jet, wie auf die Hubschrauber; ihre Regeln sind dieselben.
- **Schaden**: jedes Triebwerk, jede Tragfläche, die Ruder und der Tank für sich; ein Triebwerk trägt es heim, mit einem Flügel nicht. Zweimal E wirft den Sitz aus; vor einem
  Aufschlag tut er es selbst. Der Pilot landet am Fallschirm und steht danach unversehrt am Boden, notfalls wieder am Flugplatz.

| Steuerung | |
| --- | --- |
| Maus | wohin es fliegt (der Ring); rechte Taste gehalten: umsehen; Rad: Abstand der Kamera |
| W, S | Schub; bei 100 % rastet er ein, noch einmal W: Nachbrenner |
| A, D | rollen; am Boden lenken |
| Leertaste | Luftbremse, am Boden die Radbremsen |
| linke Maustaste, 1 bis 5, X | Feuer, Waffe, Täuschkörper |
| T | Fahrwerk (geht auch von selbst), am Boden die Haube |
| B, V | Anflughilfe, Bremsschirm |
| E | aussteigen, wenn es steht; in der Luft zweimal: Schleudersitz |
| F1, F3 | Cockpit, von außen |

| Gemessen (Gruppe `jet`) | |
| --- | --- |
| Startstrecke | 229 m mit Nachbrenner, 319 m ohne |
| am Boden | 1249 km/h, mit Nachbrenner 1367 km/h |
| von 200 auf 4000 m | 23 s |
| Kurve | 90 Grad in 4,5 s mit 8,3 g, 179 Grad in 8,1 s; eine Rolle in 1,8 s |
| Landung | 77 m/s, 572 m mit Schirm, 721 m ohne |
| ohne Triebwerk | gleitet 8,5 : 1 |

```sh
build/release/win/game2.exe --test jet                    # 9927 Prüfungen: Startlauf, Steigen, Kurve, Abriss, Landung, Waffen, Schaden, Sitz, Platzrunde, Rand
build/release/win/game2.exe --munster-bilder DIR --nur jet --welt build/game2-stadt
python apps/game2/tools/munster.py eurofighter            # nur dieses Modell backen (etwa eine Minute)
python apps/game2/tools/munster.py --skripte jet          # einsteigen, starten, Kurve, Anflug, Waffen mit dem Blickfeld, ohne Fenster
```

| RTX 2070 SUPER, 1920 × 1080, offscreen, Median | vorher | jetzt |
| --- | --- | --- |
| Bild: Heide am Boden, Hof, aus der Luft | 10,3 / 4,1 / 3,6 ms | 10,4 / 4,2 / 3,6 ms |
| CPU je Bild | 2,8 ms | 2,9 ms |
| Laden | 6,3 bis 7,1 s | 6,6 bis 7,5 s |
| ein Takt im Gefecht | 3,4 ms | 3,6 ms |
| Bild vom Jet aus: Vorfeld, 150 m, 600 m, 3000 m | | 4,9 / 4,6 / 3,0 / 2,9 ms |

**Offen**: der Überschallknall fehlt; Wasser und Dörfer draußen tragen niemanden, der dort landet: er findet sich am Flugplatz wieder.

## Engine-Welle 1: Luft, Land, Rauch (Zuschnitt 17.12.2026)

Der Nutzer (17.12.2026): Die Engine wird erst einmal weiterentwickelt, bevor neuer Inhalt kommt; diese drei Teile zusammen. Alles entsteht in `lib/` als
Ergänzung, gleich gut für die Stadt und für den Übungsplatz; beide Teile des Spiels bleiben getrennt. Je Teil ein Agent (Opus 5.5 auf xhigh) in einem eigenen
Worktree, zusammengeführt auf `claude/eng-welle1`.

| | a Licht und Luft (`claude/eng-luft`) | b Land und Pflanzen (`claude/eng-land`) | c Rauch, Staub, Feuer (`claude/eng-rauch`) |
| --- | --- | --- | --- |
| heute | der Himmel der Stadt ist eine Farbe, der der Heide ein gerechnetes Bild auf einer Kuppel; Sonne, Himmelslicht und Farben je Tageszeit von Hand; ferne Wälder stehen hart am Horizont | der Boden liegt als viele Dreiecksnetze in der Physik; Heide und Gras sind einzelne Instanzen, die die CPU setzt (bis 115 m); Schatten enden bei 60 m | Partikel sind weiche Scheiben ohne Textur, Drehung, Licht und Schatten; Feuerbälle leuchten als Kugeln; sie schneiden Wände und Boden hart |
| danach | eine physikalische Atmosphäre: Himmel, Sonnenfarbe und Himmelslicht folgen aus dem Stand der Sonne, vom Morgen bis in die Dämmerung; Dunst in der Ferne; Bodennebel; eine Wolkenschicht, deren Schatten über das Land ziehen | Höhenfelder in `lib/physics`, änderbar im Lauf; Pflanzen als Felder, die die GPU setzt, aussortiert und im Wind bewegt, viel dichter und weiter; Schatten von Hügeln, Bäumen und Häusern auch jenseits von 60 m | Partikel mit erzeugten Bildfolgen, Drehung, Licht und Schatten der Sonne, weichen Übergängen an Flächen, Wind; Rauch, Staub, Feuer, Dampf und Explosionen daraus; in der Stadt Schornsteinrauch und Staub hinter Wagen |
| neue Dateien | `lib/render3d/air.rs`, `air.wgsl` | `lib/render3d/plants.rs`, `plants.wgsl`, `far_shadow.*`; `lib/physics/src/heights.rs` | `lib/render3d/particles.*`, `effects.rs` |
| Zeit auf der RTX 2070 SUPER in 1080p | höchstens 0,6 ms | die Heide am Boden von 8,1 auf höchstens 6,5 ms bei mehr Pflanzen | höchstens 0,4 ms in der Stadt, 1,5 ms im Gefecht |

**Was für alle gilt**

- Wer nichts davon einschaltet, bekommt dieselben Bilder Byte für Byte und dieselben Prüfsummen wie vorher. Keine Änderung, die Programme bricht.
- Die Regeln des Spiels ändern sich nicht: `game2 --sums` in der Stadt bleibt (`welt=c403816dac1bf0a1`, `nachbau`, `leute`, `werkbank`). Auf dem Übungsplatz
  dürfen sich Zahlen ändern, wo sein Boden es tut.
- Die Grenze der Stadt bleibt: höchstens 6,7 ms GPU je Bild im 95. Perzentil in 1080p, mit allem zusammen. Schwächere Klassen (`Quality`) bekommen weniger
  oder nichts davon, der Browser übersetzt die Shader (nicht dauerhaft länger als heute).
- **Die Nahtstelle zwischen a, b und c**: Die Luft kommt auf alles Deckende in einem Durchgang über das Bild (nach der Verdeckung, vor dem Durchsichtigen);
  Pflanzen und Gelände brauchen dafür nichts. Durchsichtiges und Partikel rufen am Ende ihres Fragment-Shaders genau eine Funktion,
  `air_over(farbe_vormultipliziert, ort)`; a baut sie, c lässt an genau einer Stelle Platz dafür. Den Wind (Richtung und Stärke, waagerecht) gibt die Szene
  vor: `Scene::set_wind([x, z])` in m/s; b baut ihn, a (Wolken) und c (Rauch) bekommen ihn bis zum Zusammenführen als eigenen Wert.
- `shaders_spv.rs` ist erzeugt: beim Zusammenführen wird es neu geschrieben, nicht von Hand verglichen.

**Nicht in dieser Welle**: Laternen mit Schatten bei Nacht (Cluster-Shading), Ketten- und Gelenkfahrzeuge in `lib/physics`, kleinere private Bytes, globale
Beleuchtung. Das kommt danach, mit einem eigenen Ja.

### Engine-Welle 1: Land und Pflanzen (Stand 17.12.2026)

Der Teil b der Welle. In `lib/`: Höhenfelder ([PHYSICS.md](PHYSICS.md#höhenfelder-game2-engine-welle-1)), Pflanzen als Felder
([RENDER3D.md](RENDER3D.md#pflanzen-game2-engine-welle-1)) und Schatten jenseits der Kaskaden ([RENDER3D.md](RENDER3D.md#ferne-schatten-game2-engine-welle-1)).
Was das Spiel daraus macht:

- **Der Boden des Übungsplatzes ist ein Feld** (`game2_core/munster.rs`, `Karte::boden`) statt 1600 Netzen, und sein Raster ist jetzt **1 m statt 2 m**: ein Löffel gräbt
  feiner, die Form der Karte ist geblieben (die Wände des Panzergrabens fallen weiter über 2 m ab). Die Höhen rechnen alle Kerne (`Vorarbeit::reihe`, 0,6 s); gegraben wird in dasselbe Feld hinein
  (`Simulation::set_heights`), kein Stück wird neu gebaut. Das Bild nimmt dieselben Punkte (sieben Stufen des Geländes statt sechs). Die Kollision der Stadt ist unverändert.
- **Heide, Gras, Blumen** (`bild_munster.rs` `kraut_arten`, `src/kraut.rs`): sieben Arten auf der GPU statt der Quadrate der CPU. Die Polster der Heide bis 320 m statt 115 m, ohne
  Ring; nah mit Rispen, dazwischen junge Heide; trockenes Gras, Halme, gelbe und weiße Blüten. Der Boden hat den Farbton dessen, was auf ihm wächst. Die Maske (ein Wert je
  Meter) hält Beton, Häuser, Gegrabenes und dichten Wald frei; im Hof ist gemäht. **Wo ein Fahrzeug fährt, bleibt seine Spur** (`Teile::spuren`).
- **Ferne Schatten** auf dem Platz (Gelände, Bäume, Häuser, das Waldmeer) und in der Stadt (`szene.rs` `ferne_schatten`): dort werfen die Platzhalter aller
  Blöcke, ob nah die echten Stücke stehen oder nicht. Abends liegen Straßen und Höfe auch hinter 60 m im Schatten, vorher standen sie dort im Licht.
- **In der Stadt wächst nichts Neues**: Ihre Wiesen sind gebackene Meshes, kein Gelände von `render3d`; dafür bräuchten die Pflanzen eine andere Quelle für die Höhe.
- Für Vergleiche: `--fern-schatten aus`, `--pflanzen aus`, `--belichtung X` (sonst hängt die Belichtung am ersten Bild, also daran, wie viel der Stadt da schon
  geladen war), `--munster-bilder DIR --zeit abend`; neue Bilder `16_wind*` und `17_spuren`; `--nur kosten` sagt jetzt, welcher Durchgang wie lange braucht.

| RTX 2070 SUPER, 1600 × 900, offscreen, Release, abwechselnd | Heide am Boden | Hof | aus der Luft |
| --- | --- | --- | --- |
| GPU je Bild vorher, Median | 8,1 ms | 3,2 ms | 2,8 ms |
| GPU je Bild jetzt, mit allem | **5,8 ms** | 3,2 ms | 2,6 ms |
| davon die fernen Schatten | 0,2 ms | 0,2 ms | 0,2 ms |
| CPU (Szene vorbereiten) vorher / jetzt, im selben Lauf unter Last | 4,0 / 3,4 ms | 3,7 / 3,2 ms | 3,6 / 2,9 ms |

Die Zeit der Heide kam von den Instanzen: Die Pflanzen der CPU gingen durch die Sicht, die Kaskaden und den ersten Durchgang. Jetzt liegen sie hinter der Verdeckung, werfen
nur aus Teilen ohne Löcher und haben in der Ferne gröbere Polster. Auf der CPU spart am meisten, dass ein Teil eines Fahrzeugs, das steht, nicht mehr hochgeht
(`Scene::set_transform` mit demselben Ort). In der Stadt (`--bench --bench-teil stadt --nur gehen`, 1080p, zweite Runde): Median 5,77 vorher, 5,79 ms jetzt, 95. Perzentil 6,56 und
6,55 ms; der Hauptdurchgang 0,07 ms länger; die CPU gleich. Ein Takt im Gefecht (`--munster-schlacht`, 60 s, zwei Runden unter Last): 5,8 und 3,9 ms vorher, 5,1 und 3,1 ms jetzt.
Der Boden in der Physik: 182 MB und 4 s beim Laden als Netze, jetzt 26 MB in 1 m (6,6 MB in 2 m) und wenige Millisekunden, dazu 0,6 s für die Höhen selbst.

**Geprüft**: `game2 --check`, darin `munster` (712), `panzer` (1968), `flug` (289); `--sums --welt build/game2-stadt`: alle vier wie vorher; die 32 Ansichten der Stadt mit
`--fern-schatten aus` gegen den Stand davor: gleich bis auf das Rauschen zweier Läufe (höchstens 0,7 % der Pixel um mehr als 8 Stufen); `--ruhe` an vier Orten mit und ohne
ferne Schatten: dasselbe Flimmern.

**Offen**: Kronen der Bäume im Wind; Gras auf den Wiesen der Stadt; die Besatzungen sehen durch hohes Gras wie vorher; Schatten von Fahrzeugen enden weiter mit der letzten Kaskade (114 m auf
dem Platz, 60 m in der Stadt).

## Engine-Welle 1: Rauch, Staub, Feuer

Der Teil c der Welle: was brennt, raucht, staubt und spritzt, aus `render3d`s fertigen Effekten ([RENDER3D.md](RENDER3D.md#rauch-staub-feuer-engine-welle-1)); beide Teile des Spiels
nehmen sie über [`bild_rauch.rs`](../apps/game2/src/bild_rauch.rs) (die Uhr des Rauchs, der Wind, die Lichter dessen, was brennt, neben denen der Szene).

**Auf dem Übungsplatz** ([`bild_panzer.rs`](../apps/game2/src/bild_panzer.rs)) ersetzen 17 Effekte die 23 Emitter aus Scheiben: Mündungsfeuer von Kanonen, Haubitzen und Maschinengewehren (die Mündungsbremse
wirft einen Teil zur Seite, der Boden davor staubt), Einschläge in Boden und Panzerung, Brände, das Abbrennen der Munition, Explosionen mit Stücken, die Rauch ziehen, Triebwerk und Fahne der Flugkörper,
Auspuff, Staub nach dem Boden (Beton kaum, Heide und Gras etwas, Sand viel, in seiner Farbe), der Abwind der Rotoren als Ring, Nebelwände. Die Regeln in `game2_core` sind unberührt, auch wann eine Nebelwolke
ein Fahrzeug verbirgt (7 m um ihre Mitte, 22 s); das Bild ist so breit und so dicht wie sie: von außen eine geschlossene Wand, mitten darin sieht man nichts. **Durch die Optik** bleibt es beim Wunsch des
Nutzers: Feuer und Funken des Schusses, kein Rauch, das Feuer ein Fünftel kleiner als von außen; 0,18 s nach dem Schuss ist die Sicht frei, wie vorher. Alle Fahrzeuge, die brennen, sind leer.

**In der Stadt** ([`stadtrauch.rs`](../apps/game2/src/stadtrauch.rs)): aus jedem vierten Schornstein steigt dünner Rauch (ein Hash seines Orts sagt, aus welchem; morgens das Frühstück, abends das Essen: Spiel 2 kennt
nur diese beiden Tageszeiten), höchstens 16 zugleich, die nächsten, bis 290 m; hinter Autos und Fuhrwerken staubt es ein wenig, wo die Straße aus Kies oder Erde ist (zehn Wege, die Landstraßen und Feldwege), und wo
die vier Strahlen des Marktbrunnens ins Wasser fallen, spritzt es. Eine Esse hat die Werkstatt nicht. Der Wind geht leicht, 0,8 m/s.

- `content/stadt/schornsteine.txt` (496 Köpfe, 10 kB): `game2 --schornsteine DATEI --welt build/game2-stadt` findet sie in der gebackenen Stadt (jedes einzelne Stück eines Netzes, das so groß ist wie der Kopf eines
  Schornsteins, über 4 m). Nach einem neuen Backen einmal laufen lassen; eine alte Datei lässt es nur rauchen, wo kein Schornstein mehr ist. Das Gebackene selbst bleibt, wie es war.
- `content/stadt/ungepflastert.txt` (1,2 kB): `python apps/game2/tools/ungepflastert.py` nimmt die Wege ohne Pflaster aus `citymap.jfs`.

**Ansehen**: `game2 --rauch-bilder DIR` zeichnet Reihen von zwölf Augenblicken (auf dem Platz `knall`, `brand`, `schuss`, `schuss_optik`, `mg`, `einschlag`, `sprengung`, `platte`, `fahrt`, `rotor`, `nebel`, `nebel_innen`; in der Stadt
`kamin`, `daecher`, `strasse`, `brunnen`).

**Kosten** (`--rauch-bilder DIR --kosten`: dieselben Orte reihum ohne Rauch, mit ihm und mit seiner Schicht in voller Größe; RTX 2070 SUPER, 1080p, Median der GPU-Zeit, höchste Stufe):

| | ohne | Rauch | erlaubt | Schicht in voller Größe |
| --- | --- | --- | --- | --- |
| Markt, Kirche, Stadt von oben | 4,0 bis 4,5 ms | +0,23 bis 0,27 | 0,4 | +0,23 bis 0,26 |
| Gefecht, fünf Augenblicke von 72 bis 144 s | 6,8 bis 10,0 ms | +0,14 bis 0,47 | 1,5 | +0,14 bis 1,04 |
| vor acht Nebelwolken | 9,2 ms | +0,46 | | +0,91 |
| mitten darin | 9,2 ms | +0,48 | 4 | +1,50 |

In der Stadt ist das fast nur der feste Anteil (Rechnen und Sortieren über 4 096 Plätze, die Entfernungen, das Zusammensetzen), der Rauch selbst deckt dort wenig.

**Nicht gebaut**: Rauch, der Schatten auf den Boden wirft; Rauch in Spiegelungen; Rauch, der an Häusern entlang zieht (er kennt nur den Boden unter seiner Quelle); Schlote der Fabrik und der Eisenbahn.

## Engine-Welle 1: Licht und Luft (Stand 17.12.2026)

Teil a der Welle (`claude/eng-luft`): die Luft der Engine ([RENDER3D.md](RENDER3D.md#luft-engine-welle-1)) in beiden Teilen des Spiels. Was der Nutzer sieht: ein Himmel mit ziehenden Schönwetterwolken statt einer Farbe, ihre Schatten auf Dächern und Heide, Dunst vor allem, was fern ist, Dunstschwaden am Fluss am Morgen; auf dem Übungsplatz vier Tageszeiten und drei Wetter.

- **`src/luft.rs`**: `licht(Ort, Tageszeit, Wetter)` beschreibt Sonnenstand, Dunst, Nebel, Wolken und die Maße des Bildes; `einstellen` (`szene.rs`) gibt die Luft der Szene und nimmt Sonnenfarbe und Himmelslicht aus dem Modell (`Scene::air_light`). Von Hand steht dort nur noch, wie viel davon auf das Land fällt.
- **Die Stadt** behält ihre zwei Tageszeiten (Sonne 33° und 12° hoch) und deren Licht: Der Nutzer hatte beide abgenommen. Die Sonne über der Luft ist so gewählt, dass eine weiße Wand in der Morgensonne so hell und so warm ist wie vorher; ebenso das Licht im Schatten (die Gruppe `munster` hält beide Zeiten auf 12 % an den abgenommenen Werten). An den 16 Orten von `--ansichten` liegt das Mittel der unteren Bildhälfte am Morgen und am Abend im Mittel 4 Stufen von 255 neben vorher, höchstens 14. Der Himmel und der Dunst sind doppelt so hell gemalt, wie es das Licht auf dem Land verlangt (`HELL`): physikalisch wäre er neben besonnten Häusern dunkel, die Stadt hatte immer einen freundlichen.
- **Am Fluss** liegt am Morgen Dunst (`Fog::along`: entlang einer Linie; die Stadt ist eben, nach der Höhe allein läge er auch auf dem Markt).
- **Der Übungsplatz**: Die gemalte Kuppel (`himmel`) ist fort. Im Pausenmenü stehen **Tageszeit** (Morgen, Mittag, Abend, Dämmerung) und **Wetter** (Klar, Dunstig, Nebel), jeder Druck das nächste, sofort hinter dem Menü zu sehen; als Argumente `--zeit` und `--wetter` (Fenster und `--munster-bilder`). Nach einem Wechsel belichtet die Szene neu und mischt nichts vom alten Bild hinein. In der Stadt bleibt die Belichtung stehen wie bisher.
- **Die Regeln ändern sich nicht**: Die Besatzungen der anderen sehen im Nebel so weit wie bei klarem Wetter (`panzer_ki.rs` kennt kein Wetter); der Nebel nimmt also nur dem Spieler die Sicht. Wärmebild- und Nachtsichtgeräte gibt es nicht.
- **Wind** (3,2 m/s am Boden, für Wolken und Nebel) setzt `einstellen`; die Uhr der Szene läuft in der Stadt mit dem Takt des Spiels (`szene.rs`), auf dem Übungsplatz setzt sie `bild_panzer.rs` wie bisher.

```sh
build/release/win/game2.exe --ansichten DIR --himmel                    # in die Sonne, vom Dach, am Fluss (dazu die 16 Orte ohne --himmel)
build/release/win/game2.exe --munster-bilder DIR --nur luft --zeit abend --wetter dunstig
build/release/win/game2.exe --bench --bench-teil luft                   # die Kosten der Luft und ihrer Teile, abwechselnd
build/release/win/game2.exe --klasse niedrig                            # gezeichnet wie auf einer schwächeren GPU
```

| RTX 2070 SUPER, 1920 × 1080, GPU je Bild (Median) | ohne Luft | mit |
| --- | --- | --- |
| Stadt, das gespielte Skript am Morgen | 5,43 ms | 5,60 ms |
| Übungsplatz, Hof, klar | 3,99 ms | 4,40 ms |
| Übungsplatz, Hof, Nebel | 4,00 ms | 4,54 ms |

Das Bild ist beim Gehen so ruhig wie vorher (`--ruhe`, fünf Orte: im Mittel 0,497 statt 0,492 Stufen Flimmern).

**Geprüft**: `game2 --sums` unverändert (`welt=c403816dac1bf0a1`, `nachbau`, `leute`, `werkbank`); die Skripte von `game2` (10) und `render3dtest` (63) unter Windows, `render3dtest --test air,look,shaders` unter Linux (lavapipe, dieselben Zahlen), 0 Fehler der Validierung; das Bild `air` der Galerie in Chrome; `tests/munster/wetter.uis` (das Pausenmenü). Die 16 Orte der Stadt und der Übungsplatz zu allen Tageszeiten und Wettern angesehen.

**Offen**: Das Wasser des Flusses ist grau wie vorher und spiegelt den Himmel nicht; von weit oben endet die Stadt an einem Streifen blasser Fläche (der Boden der gebackenen Welt), dahinter zeigt der Himmel dunstiges Land. Eine Nacht gibt es nicht.

## Engine-Welle 1: zusammengeführt (Stand 17.12.2026)

Zweig `claude/eng-welle1`: Land und Pflanzen, Rauch, Licht und Luft, dazu aus zwei eigenen Aufträgen die Feldhaubitze hinter dem Lkw und der Flugplatz mit dem
Eurofighter. Was beim Zusammenführen dazukam:

- **Ein Licht für alles.** Die Sonne einer Fläche ist an einer Stelle von `look.wgsl` das, was Kaskaden, ferne Schatten und Wolken übrig lassen; Pflanzen rechnen
  dasselbe einmal je Pflanze. Rauch, Funken und Leuchtspuren sieht man durch Dunst und Nebel.
- **Die Wolken** waren an den Rändern ausgefranst wie ein Kamm und sind jetzt weich ([RENDER3D.md](RENDER3D.md#luft-engine-welle-1)); ihre Schatten ziehen auch über die Heide.
- **Das ferne Ende der Heide** stand als helle Striche auf dem Boden: die letzten Polster nahmen seine Farbe, aber nicht, wie dunkel ihn seine Unebenheit macht.
- **Der Eurofighter** zieht Wirbel, Fackeln, Feuer und Qualm aus den fertigen Effekten; der gemalte Dunst auf seinem fernen Land ist durch den echten ersetzt. Fahrzeuge,
  Geschütz und Flugzeug teilen Boden, Gras, Spuren und Staub.
- **Feuer in der Dämmerung**: Ihr Bild ist viel länger belichtet als eins am Tag. Das Licht von Flammen auf ihre Umgebung nimmt deshalb mit der Belichtung ab (`bild_rauch.rs`).
- **Ein Wind je Ort** (`luft.rs`): 3,6 m/s über der Heide, 0,8 zwischen den Häusern, wo die Wolken trotzdem weiterziehen.

| RTX 2070 SUPER, offscreen, Release, andere Programme bei 12 bis 18 % der Karte | vor der Welle | jetzt | Ziel |
| --- | --- | --- | --- |
| Stadt, Stehen, 1080p, GPU Median / 95. Perzentil | 4,6 / 5,4 ms | 5,4 / 6,2 ms | |
| Stadt, Gehen, 1080p | 5,5 / 5,8 ms | 6,2 / 6,7 ms | 6,7 ms |
| Heide am Boden, 1600 × 900, GPU Median | 8,1 ms | 6,6 ms | 6,5 ms ohne die Luft |
| Hof, 1600 × 900 | 3,2 ms | 3,7 ms | |
| aus der Luft, 1600 × 900 | 2,8 ms | 2,9 ms | |
| Arbeitsspeicher in der Stadt, höchstens | 0,97 GB | 0,93 GB | 1,5 GB |

Die Stadt steht damit genau an ihrer Grenze: Was als Nächstes dazukommt, muss anderswo gespart werden.

**Prüfsummen** der Stadt unverändert (`welt=c403816dac1bf0a1`, `nachbau`, `leute`, `werkbank`).

**Volle Testreihe** über diesem Stand (17.12.2026, Windows und Linux): 1761 von 1769 Skripten, 749 Unit-Tests. Offen wie schon auf `main` sind die vier von
jfWord (`rich_fields`, `rich_field_remove`). Zwei Skripte von render3dtest und eins von audiotest (alle Linux) kamen unter der Last der anderen ins Zeitlimit und
bestehen allein; `audiotest/play` (Windows) hört den eigenen Ton über das Ausgabegerät ab und ist nicht wiederholt. Dazu die acht Fensterskripte des Platzes
(`tools/munster.py --skripte`).

Ein Testfenster ohne Bildschirm zeichnet nur, wenn ein Skript ein Bild verlangt. Der Glättung über die Zeit fehlen dann die Bilder davor, und an Wolkenrändern steht
ein feines Karo. Wer so ein Bild beurteilen will, lässt vorher acht und mehr `shot` im Abstand von `wait 16` laufen.

## Fehlerrunde nach Engine-Welle 1: Leute und Verkehr (Stand 18.12.2026)

Zweig `claude/g2fix-leben` (Basis 97caa6049). Der Nutzer nach dem Spielen: Die Leute werden langsamer, je weiter weg sie sind, „das ist nicht sauber
umgesetzt“; es sind zu viele Leute und zu wenige Autos, „die Runde davor gab es mehr Autos“. Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\g2fix-leben`.

### Langsamer in der Ferne

**Was falsch war.** Im Mittel gingen die fernen Leute so schnell wie die nahen: Wer weiter als gut 100 m vom Fokus war, rückte alle acht Takte um acht Takte
Weg vor. Gezeichnet stand er aber sieben Takte still und sprang dann 17 cm, 7,5-mal in der Sekunde; vom Weg zu seinem Ziel, aus einer Tür auf seinen Weg kam er
in einem Takt (bis 9 m). Näher machte das Fenster die Pose der Figuren ab 9 m nur in jedem zweiten Bild, ab 28 m in jedem vierten. Je weiter weg, desto weniger
Bilder hatte ein Gang: Das sieht aus wie langsamer. Fahrzeuge, Kutschen und die Bahn waren nicht betroffen: Sie fahren in jedem Takt, alle.

**Was jetzt gilt** (`passanten.rs`, `fern`): Wer fern ist, geht in jedem Takt mit seinem eigenen Tempo auf einen Punkt ein paar Schritte voraus auf seinem Weg zu,
wie ein naher, vom Ziel zum Weg und vom Weg zum Ziel, durch seine Tür im Tempo der Tür, aber ohne auf andere und auf den Verkehr zu sehen; nur wohin er als
Nächstes will, wählt er weiter alle acht Takte. Die Seite, an die er sich hält, nimmt er von der engsten Stelle seines Wegs (sonst ginge er mit dem Platz
neben dem Weg hin und her: 2 % mehr Weg). Wer zwischen nah und fern wechselt, behält sein Tempo; wer zu Beginn eines Spiels auf seinem Weg ist, steht bis
160 m um den Anfang gleich dort. Im Bild (`bild_leute.rs`) entsteht die Pose bis 20 m vom Auge in jedem Bild, bis 40 m in jedem zweiten, bis 60 m in jedem
dritten, danach in jedem vierten.

| Tempo der Gehenden gegen ihr eigenes (Gruppe `passanten`, 3 Minuten am Markt, Warten am Rand der Fahrbahn nicht gezählt) | 0–30 m | 30–80 m | 80–150 m | weiter |
| --- | --- | --- | --- | --- |
| über Grund, vorher | 0,997 | 0,993 | 1,025 | 1,029 |
| Takte ohne Fortkommen, vorher | 0,2 % | 0,6 % | 60,6 % | 87,5 % |
| längster Takt, vorher (in Takten des eigenen Tempos) | 3,6 | 6,9 | 446 | 578 |
| über Grund, jetzt | 0,997 | 0,986 | 0,997 | 1,000 |
| Takte ohne Fortkommen, jetzt | 0,1 % | 1,3 % | 0,3 % | 0,0 % |
| längster Takt, jetzt | 1,3 | 4,4 | 5,6 | 1,0 |

(Die Zahlen „jetzt“ mit 450 Leuten; mit 900 waren es 0,984, 0,993, 0,999 und 1,000.) Die Gruppe prüft das jetzt: jedes Band höchstens 2 % neben dem nahen, jenseits
von 150 m niemand still und kein Schritt länger als sein Tempo. Die Gruppe `leben` prüft die Leute so, wie das Fenster sie zeichnet, an den vier Plätzen
morgens und abends: Niemand kommt von einem Takt zum nächsten weiter als 0,3 m (jetzt höchstens 0,26 m, die Stufen einer Haustür).

### Warum weniger Autos

Am Code lag es nicht: Zahl und Regeln des Verkehrs sind seit dem 15.12.2026 dieselben (18 Fahrzeuge am Tag, 8 am Abend), die Munster-Änderungen in `fuhrpark.rs`
und `bild_verkehr.rs` betreffen nur Panzer, alle acht Modelle des Verkehrs stehen in der gebackenen Welt und in der Liste, die das Fenster lädt (wie auf
dddb3ec67). Gezählt (`game2 --test leben --zaehlen`, die Figur steht 5 Minuten, Stand vorher):

| vorher, 18 / 8 Fahrzeuge, 900 Leute | bis 30 / 60 / 100 m im Mittel | verschiedene bis 60 m | Leute nah |
| --- | --- | --- | --- |
| Markt morgens | 0,18 / 0,41 / 0,73 | 3 | 145 |
| Markt abends | 0 / 0 / 0 | 0 | 126 |
| Bahnhofstraße morgens | 0,83 / 1,60 / 4,15 | 11 | 53 |
| Bahnhofstraße abends | 0,71 / 1,34 / 2,82 | 6 | 49 |
| Hohe Straße morgens | 0,53 / 1,88 / 3,24 | 10 | 60 |
| Hohe Straße abends | 0,13 / 0,42 / 0,82 | 3 | 61 |
| Brückenstraße am Tor morgens | 0 / 0,03 / 0,25 | 1 | 72 |
| Brückenstraße am Tor abends | 0 / 0 / 0,08 | 1 | 80 |

96 bis 98 % der Fahrzeuge fahren; wer länger als eine Sekunde steht, steht an einer Kreuzung (59 bis 83 %), hinter einem anderen (bis 16 %), vor Leuten höchstens
9 %. **Die Leute halten den Verkehr nicht auf.** Der Grund in einfachen Worten: 18 Fahrzeuge sind für 11 km Fahrspuren zu wenige, und sie kommen und gehen nur am
Rand der Stadt; am Markt, wo das Spiel beginnt, sah man im Mittel 0,4 Fahrzeuge in 60 m, am Abend keines, dafür 145 Leute. Dass es in der Runde davor mehr waren,
ist mit dem Code nicht zu erklären; von Ort zu Ort und von Minute zu Minute schwankt es so stark (Bahnhofstraße 4,2 in 100 m, Markt 0,7), dass es am Spielen liegen
kann.

### Weniger Leute, mehr Fahrzeuge

**450 Leute statt 900, 30 Fahrzeuge am Tag statt 18, 14 am Abend statt 8**; der Markt zieht im selben Verhältnis wie vorher (seine Ziele gelten für 900 und
werden mit der Zahl geteilt). Die Mischung der Fahrzeuge bleibt (von zehn zwei Tourer, ein Lieferwagen, drei Droschken, vier Karren). Beide Zahlen gehen ohne neu
zu bauen: `game2 --leute N --autos N` (am Abend im selben Verhältnis) oder `--autos N,M` im Fenster, in `--bench`, `--leute-bilder` und in der Gruppe `leben`. Ein
Spielstand behält seine Leute.

| jetzt, 30 / 14 Fahrzeuge, 450 Leute | bis 30 / 60 / 100 m | verschiedene bis 60 m | Leute nah |
| --- | --- | --- | --- |
| Markt morgens | 0,69 / 1,49 / 2,60 | 8 | 64 |
| Markt abends | 0,07 / 0,21 / 0,45 | 3 | 55 |
| Bahnhofstraße morgens | 1,14 / 2,29 / 5,75 | 13 | 28 |
| Bahnhofstraße abends | 0,73 / 1,37 / 3,45 | 6 | 28 |
| Hohe Straße morgens | 1,00 / 2,29 / 3,87 | 11 | 36 |
| Hohe Straße abends | 0,37 / 1,22 / 2,33 | 7 | 35 |
| Brückenstraße am Tor morgens | 0,31 / 0,64 / 1,17 | 4 | 40 |
| Brückenstraße am Tor abends | 0 / 0,03 / 0,18 | 1 | 46 |

Auf den Bildern (`vorher` mit `--leute 900 --autos 18,8`, `nachher`; Markt aus Augenhöhe und von oben, Bahnhofstraße an der Kreuzung, Hohe Straße, eine Kreuzung,
morgens und abends) wirkt die Straße aus Augenhöhe noch belebt, der Markt von oben aber dünner, als ein Markt am Morgen sein sollte (rund 25 statt 60 Leute auf
dem Platz). 600 Leute (`--leute 600`) wären die Mitte; das entscheidet der Nutzer beim Spielen. Am Abend bleibt der Markt mit 14 Fahrzeugen fast leer
(`--autos 30,20` zum Probieren).

### Zahlen

Ein Takt des ganzen Lebens (Gruppe `leben --zaehlen`, Mittel über 5 Minuten, ein Kern, ohne andere Last): am Markt morgens vorher 0,221 ms, mit dem neuen
Gehen und den alten Zahlen 0,244 ms, jetzt (450 Leute, 30 Fahrzeuge) 0,264 ms; an den anderen Plätzen 0,08 bis 0,24 ms. Die Leute allein (Gruppe `passanten`, 900,
Median je Takt) 96 µs vorher, 104 µs danach: Das Gehen der fernen in jedem Takt kostet rund 10 µs.

`game2 --bench --bench-teil stadt --nur gehen` (RTX 2070 SUPER, 1920 × 1080, abwechselnd vorher, jetzt, vorher, jetzt; daneben lief auf derselben Karte das Spiel
einer anderen Sitzung mit rund 40 % der GPU, darum sind die GPU-Zahlen nicht zu gebrauchen):

| Median / 95. Perzentil in ms | vorher, 1. Lauf | jetzt, 1. Lauf | vorher, 2. Lauf | jetzt, 2. Lauf |
| --- | --- | --- | --- | --- |
| CPU je Bild | 2,40 / 4,11 | 2,77 / 5,20 | 2,44 / 3,84 | 2,36 / 3,44 |
| davon Takt des Spiels | 0,32 / 0,55 | 0,46 / 0,76 | 0,33 / 0,51 | 0,37 / 0,55 |
| davon Szene vorbereiten | 1,99 / 3,52 | 2,23 / 4,31 | 2,03 / 3,26 | 1,92 / 2,87 |
| GPU je Bild (gestört) | 10,88 / 18,41 | 7,62 / 13,38 | 11,93 / 16,51 | 12,68 / 15,70 |

Die CPU bleibt im Rauschen (die Posen öfter, dafür halb so viele Leute); ob die GPU die Grenze von 6,7 ms hält, ist auf einer freien Karte nachzumessen. Auf der
GPU liegen 7 MB mehr Netze (564 statt 557 MB).

**Prüfsummen** (Windows): `game2 --sums` in der Stadt `nachbau=f20f4499a36535d3`, `welt=c403816dac1bf0a1`, `werkbank=7ebf31e3e8d20e67` wie vorher; `leute=`
ist die eigene Zeile der Leute und ändert sich mit ihnen: `e09b31bf9af18002 values=86424` (vorher `f672fea1a8f1db27 values=172824`). Gruppe `passanten`: morgens `7a56d2f5d8d27060`,
abends `190a011652731857` (vorher `ab21c151f27be104`, `a2ab59a9265e37ee`). Gruppe `verkehr`: `bahn=3a087bc459007ac9 mitfahren=484ccb272b647b55 verkehr=6b023159df0f4fdc values=2729864` (vorher `bahn=3a087bc459007ac9 mitfahren=a01d8d8b0de95372
verkehr=1975dea4e0093d7f values=4854336`; die Bahn allein bleibt, das Mitfahren und der Verkehr hängen an den Zahlen). Ein Spielstand von vorher lädt (Abschnitte
`PASS` und `VERK` unverändert) und behält seine 900 Leute.

### Offen

- 450 oder 600 Leute, 14 oder mehr Fahrzeuge am Abend: beim Spielen zu entscheiden.
- Ferne Leute weichen weiter niemandem aus und Fahrzeuge bremsen nicht für sie (wie vorher): zu sehen zwischen 100 und 130 m, wo sie gezeichnet werden.
- Der Markt bekommt wenig Verkehr, weil die Fahrzeuge die Hauptstraßen vorziehen und nur am Rand der Stadt kommen und gehen; mehr Wagen über den Markt hieße,
  ihre Wege anders zu wählen.

## Fehlerrunde nach Engine-Welle 1: das Bild (Stand 18.12.2026)

Zweig `claude/g2fix-bild` (Basis 97caa6049). Der Nutzer hat den Stand nach der Engine-Welle im Fenster gespielt: Das Dach der Straßenbahn flimmert
und ein Seitenteil, die Fenstersprossen flimmern noch, und seit der Runde am Licht flimmert auch der Boden. Bilder und Messungen in
`C:\Users\jakob\Documents\JFLib-wip-archiv\g2fix-bild\`.

### Was `--ruhe` nicht sah

Die acht Orte von `--ruhe` gehen in gleichen Schritten von 2,5 cm geradeaus, die Uhr der Szene steht (Wolken und ihre Schatten ziehen nicht), es gibt
keine Leute, keinen Verkehr, keine Bahn und keinen Rauch. **`game2 --ruhe DIR --ruhe-teil fenster`** ([`ruhe_fenster.rs`](../apps/game2/src/ruhe_fenster.rs))
fährt dagegen ein Spiel in der ganzen Stadt mit ihrem Leben genau so, wie es das Fenster tut (`App2::frame`, `App2::bild`): 60 Takte je Sekunde,
gezeigt mit 72 oder 80 Bildern je Sekunde, jedes zwischen zwei Takten, die Kamera des Spiels hinter der Figur (Drehpunkt und Arm dazwischen gelegt),
die Uhr der Szene läuft mit. Jedes Bild behält seinen Zustand (das `Bild` und die Uhr, `Szene::uhr_stellen`), so lassen sich dieselben Bilder noch
einmal zeichnen: als Referenz mit 36 Proben je Pixel und mit je einem abgeschalteten Teil (`--ruhe-teil fenster-ursachen`). Den Rauch rechnet die GPU
als Simulation, er lässt sich nicht zweimal zeichnen: Er ist im Lauf, wie ihn das Fenster zeigt, dabei, in den nachgezeichneten nicht; was er ändert,
ist der Unterschied der beiden. Die Nachbarbilder eines Pixels werden dort genommen, wo seine Fläche in ihnen liegt (aus der Tiefe und den beiden
Kameras, auf der Bahn mit ihrer eigenen Bewegung); wo die Fläche dort nicht ist (etwas ging davor vorbei), zählt das Pixel für dieses Bild nicht.
Orte: die acht von `--ruhe` zu Fuß, der Boden am Markt, Fassaden in 10 bis 40 m, die Sicht von der Maus gedreht (gehend und stehend), der Brunnen,
ein Schornstein, Staub hinter dem Wagen auf dem Kiesweg nach Erlenried, die Bahn an der Haltestelle „Markt" vom Gehweg am vorderen Perron wie im Bild
des Nutzers (stehend, im Vorbeigehen), vorbeifahrend, langsam einfahrend und mitfahrend (die Kamera fährt mit, als stünde man auf dem Perron).
`--ruhe-teil fenster-verlauf` geht lange mit laufendem Streamer und sagt je Bild, was sich selbst bewegt hat.

### Die Straßenbahn

- **Das Seitenteil**: die Leiste neben dem Perron, wo die Tafeln der Seite beginnen. Die erste und die letzte Leiste der unteren Tafeln lagen in der
  Außenfläche des Eckpfostens der Stirnwand (beide bei x = H − 0,002, 5 cm entlang z gemeinsam): zwei Flächen in einer Ebene, Rot und Elfenbein wechselten
  von Bild zu Bild, je nachdem wohin die Glättung das Bild verschob. Stehend gemessen ein Strich über 16 Stufen. Die beiden Leisten stecken ohnehin im
  Pfosten und sind weggelassen (`bahn_bau.jfs`); die Prüfung der Passung: 0 Befunde. Das Modell ist in `build/game2-stadt/modelle/bahn` neu gebacken
  (die Stadt selbst nicht).
- **Das Dach**: Stehend war es schon ruhig. Fährt die Bahn und die Kamera mit, flimmerte die Unterseite des Perrondachs: Die zeitliche Kantenglättung
  zog die Geschichte jedes Pixels, das sich selbst bewegt, sofort in den Bereich seiner Nachbarn, ganz gleich, wie wenig es sich auf dem Bildschirm
  bewegte. So blieben das wandernde Rauschen von Schatten und Verdeckung (die Unterseite bekommt nur Himmelslicht) und die dünnen Kanten ungemittelt.
  Jetzt entscheidet allein die Bewegung auf dem Bildschirm (mehr als ein halbes Pixel je Bild), für Bewegtes wie für alles andere
  (`temporal.wgsl`, `fs_resolve`); was zu laufen beginnt oder stehen bleibt, beginnt wie bisher neu. Das gilt ebenso für eine Bahn, die langsam einfährt,
  und für Leute, die stehen.

| Bahn, 72 Bilder/s | neben der Referenz vorher → jetzt | Pixel über 4 Stufen | über 16 | auf der Fläche (Referenz selbst) |
| --- | --- | --- | --- | --- |
| steht, vom Gehweg (Bild des Nutzers) | 0,083 → 0,080 | 0,08 → 0,05 % | 0,00 → 0,00 % | 0,147 → 0,144 (0,136) |
| steht, im Vorbeigehen | 0,381 → 0,380 | 0,21 → 0,20 % | 0 | 0,274 → 0,273 (0,351) |
| fährt langsam ein | 0,211 → 0,207 | 0,10 → 0,08 % | 0 | 0,276 → 0,274 (0,254) |
| mitfahrend | 0,208 → 0,163 | 0,22 → 0,10 % | 0,04 → 0,00 % | 0,190 → 0,138 (0,150) |
| fährt vorbei | 0,146 → 0,143 | 0,04 → 0,04 % | 0 | 0,161 → 0,159 (0,138) |

Die Zahlen über das ganze Bild sind klein, weil die Fehler schmal sind; an ihrer Stelle sind sie deutlich: der Strich am Eckpfosten (über 16 Stufen)
ist fort, das Rauschen unter dem Dach auch (Bilder `bahn_ecke_vorher_nachher.png`: das Bild, dann die Karten des Flimmerns stehend vorher und jetzt,
mitfahrend vorher und jetzt; `bahn_mit_dach_vorher_nachher.png`). Bewegtes zieht kein Nachbild: Der Fehler neben der Referenz bleibt bei der
vorbeifahrenden Bahn (1,738 → 1,736) und bei den Leuten in der Hohen Straße (4,393 → 4,395) gleich.

### Der Boden

**Nicht gefunden.** Im Lauf, wie ihn das Fenster zeigt, ist der Boden an keinem der Orte unruhiger als der Rest des Bildes, und keiner der Teile der
Engine-Welle ändert sein Flimmern messbar (`fenster-ursachen`, das Bild allein, alle Pixel / nur der Boden, Pixel über 4 Stufen):

| abgeschaltet | Hohe Straße | Boden am Markt |
| --- | --- | --- |
| nichts (wie im Spiel, ohne Rauch) | 1,06 / 0,56 % | 0,68 / 0,35 % |
| mit Rauch (das Fenster) | 1,07 / 0,55 % | 0,68 / 0,35 % |
| Wolken | 1,05 / 0,54 % | 0,69 / 0,37 % |
| Schatten der Wolken | 1,05 / 0,53 % | 0,68 / 0,36 % |
| die Uhr steht (Wolken und Schatten stehen) | 1,05 / 0,52 % | 0,67 / 0,34 % |
| Nebel | 1,07 / 0,57 % | 0,69 / 0,36 % |
| die ganze Luft | 1,06 / 0,54 % | 0,69 / 0,36 % |
| ferne Schatten | 1,06 / 0,52 % | 0,68 / 0,37 % |
| Umgebungsverdeckung | 0,95 / 0,49 % | 0,57 / 0,31 % |
| weiche Schatten | 1,07 / 0,63 % | 0,68 / 0,37 % |
| Schatten der Sonne | 1,17 / 0,53 % | 0,83 / 0,40 % |
| Leute, Wagen, Bahn | 0,90 / 0,48 % | 0,56 / 0,26 % |
| zeitliche Glättung (FXAA statt ihrer) | 5,35 / 0,43 % | 3,37 / 0,72 % |

Ebenso ohne Befund: der Brunnen mit seinen Spritzern, ein rauchender Schornstein (mit Rauch 0,92 statt 0,91 % des Bildes), der Staub hinter dem Wagen
auf dem Kiesweg von hinten und von der Seite (0,268 statt 0,261 Stufen), 900 Bilder Gehen mit laufendem Streamer (kein Bild, das herausragt; jedes Bild
bewegen sich 440 bis 530 Instanzen selbst, die Leute, rund 585 000 Dreiecke im Bild der Bewegung), 72 und 80 Bilder je Sekunde. Am unruhigsten ist das
Bild, wenn die Maus die Sicht dreht (30 Grad je Sekunde am Markt: 0,80 % über 4 Stufen neben der Referenz, im Gehen geradeaus 0,29 %); das ist die
Glättung in Bewegung (höchstens 8 Bilder gemittelt), nicht die Luft. Was dem Rauch auffiel und nicht geändert ist: `fs_moved` markiert auch eine
Fläche vor dem Rauch als bewegt, sobald der Rauch hinter ihr 4 % deckt; in den gemessenen Bildern macht das nichts aus.

Was der Nutzer im Fenster sieht, kann also an etwas liegen, das dieser Lauf noch nicht nachspielt (eine andere Auflösung, ein anderer Ort, die Fahrt,
der Abend). **Frage an den Nutzer**: Wo genau, bei welcher Tageszeit, zu Fuß oder im Wagen, beim Drehen der Sicht oder auch im Stehen, und wie groß ist
das Fenster (Monitor und Hz)? Ein kurzes Video oder zwei Bilder kurz nacheinander würden reichen.

### Die Fenstersprossen

Gemessen, nicht geändert: An den Fassaden in 10 bis 40 m (zu Fuß, die Kamera des Spiels) liegen 0,18 und 0,51 % der Pixel über 4 Stufen neben der
Referenz, an den acht Orten 0,06 bis 0,67 %, über 16 Stufen keiner; die Referenz mit 36 Proben flimmert dort auf der Fläche selbst so stark wie das
Bild (0,89 und 1,08 % der Pixel über 4 Stufen, das Bild 0,87 und 1,14 %). Sichtbar mehr ist es beim Drehen der Sicht. Die Änderung an der Glättung betrifft nur, was sich
selbst bewegt; stehende Sprossen sehen aus wie vorher. Getrennt nach Teilen, Entfernungen, nahen Stücken und Stellvertretern ist es nicht ausgewertet.

### Zahlen und Prüfungen

- **Ruhe im Lauf des Fensters** (72 Bilder/s, neben der Referenz, Pixel über 4 Stufen): Hohe Straße 0,67 → 0,66 %, die Bahn wie oben; alle Orte vorher
  in `fenster_vorher/log.txt`, `fenster_vorher2/log.txt`, nachher in `fenster_nachher/`. Die Zahlen sind mit denen von `--ruhe-teil orte` nicht
  vergleichbar: Hier stehen die Figur des Spielers und die Leute im Bild, und die Kamera geht mit ihrem eigenen Takt.
- **Die 16 Orte von `--ansichten`** morgens und abends mit fester Belichtung (`--belichtung 1.0`) vorher und jetzt: höchstens 0,01 % der Pixel um mehr als
  8 Stufen anders; Licht, Dunst und Wolken sind dieselben (Bilder `ansichten_vorher`, `ansichten_nachher`). Ohne feste Belichtung lagen zwei Läufe
  im Mittel 9 bis 23 Stufen auseinander: Die Belichtung der Stadt steht auf der des ersten Bildes, und die hängt davon ab, wie viel schon geladen war.
- **Prüfsummen**: `game2 --sums` in der Stadt (`welt=c403816dac1bf0a1`, `nachbau=f20f4499a36535d3`, `leute=f672fea1a8f1db27`, `werkbank=7ebf31e3e8d20e67`) und
  im Viertel (`welt=c183c47ae9e874bd`) wie vorher; `modeltool --checksum` liest die Bahn nicht.
- **Kosten**: Die Änderung ist eine Bedingung weniger im Shader des Auflösens, kein Lesen mehr. Gemessen (`--bench --bench-teil stadt --nur gehen`, abwechselnd)
  war die Grafikkarte von anderen Sitzungen belegt: GPU im Median vorher 6,83 und 10,97 ms, jetzt 7,43 und 6,78 ms, der Hauptdurchgang 2,72 und 3,37 gegen
  2,80 und 2,74 ms. Ein Unterschied ist darin nicht zu erkennen; auf einer freien Karte nicht nachgemessen.

- **Geprüft**: `build_rs.py check` in Ordnung. Windows: game2 10 von 10 Skripten (darin `--check`), render3dtest 68 von 68 (darin `temporal` mit dem
  Kasten, der durchs Bild fährt, und `shaders`), modeltool 42 von 42 (darin `bahn_passung`). Linux: render3dtest 68 von 68, modeltool 42 von 42, game2
  10 von 10 im Viertel; mit der ganzen Stadt neben dem Programm scheitert dort `boden` beim Laden (der Mesh-Pool braucht einen größeren Speicherpuffer, als
  die Grafik in WSL bindet), das hängt nicht an dieser Runde und ist mit dem alten Programm nicht nachgeprüft. 80 Bilder je Sekunde laufen im Werkzeug,
  die Zahlen oben sind die von 72.

### Offen

- Der Boden: im Lauf des Fensters nicht nachgestellt (oben, die Frage an den Nutzer).
- Die Fenstersprossen: gemessen, nicht verbessert; beim Drehen der Sicht mittelt die Glättung nur 8 Bilder.
- Leute, die stehen, flimmern an ihren Kanten noch etwas (das Maß sieht ihre kleinen Bewegungen als Flimmern, getrennt ist es nicht).
- `fs_moved` (Rauch) markiert Flächen vor dem Rauch als bewegt; ohne messbare Folge, nicht geändert.
- Die Belichtung der Stadt hängt am ersten Bild (oben): Ein Spiel kann ein paar Stufen heller oder dunkler beginnen als das nächste.
- Andere Flächen der Bahn in einer Ebene: Die Prüfung der Passung sieht gleich liegende Flächen verschiedener Teile nicht; gefunden ist dieser eine Strich
  in der Karte des Flimmerns.

## Fehlerrunde nach Engine-Welle 1: zusammengeführt (Stand 18.12.2026)

Zweig `claude/g2-fix` (Basis 97caa6049): die zwei Teile oben. Die Straßenbahn ist in `build/game2-stadt` neu gebacken (nur `modelle/bahn`; ein Bäcken der
Stadt nimmt sie aus `bahn_bau.jfs`). Offen ist das Flimmern des Bodens, das der Nutzer sieht und die Messung nicht: beim Umsehen mit der Maus flimmert
fast dreimal so viel wie beim Geradeausgehen (0,8 % statt 0,3 % der Pixel über 4 Stufen), seit S36 folgt die Sicht der Maus.

**Geprüft**: `build_rs.py check` (Regeln, Clippy für win, linux, linux glibc), `tools/gendoc.py --check`; `game2 --check` 6 608 076 von 6 608 076; `game2 --sums`
in der Stadt `welt=c403816dac1bf0a1`, `nachbau` und `werkbank` unverändert, `leute=e09b31bf9af18002 values=86424` (vorher `f672fea1a8f1db27`: die Leute
selbst und ihre Zahl).

**Volle Testreihe** (Windows und Linux): auf der Fehlerrunde allein 1761 von 1769 Skripten, mit der Forschungswelle L1 dazu (`docs/ENGINE_LEISTUNG.md`)
1763 von 1769, 749 Unit-Tests; `cargo check -p jflib` für Windows, Linux, wasm32 und Android mit und ohne `std`, `modeltool --checksum` wie vorher. Die Fehler:
jfWord `rich_fields` und `rich_field_remove` (beide Systeme, bekannt), `audiotest/silent` unter Linux (bekannt); unter der Last der Forschungsagenten
`coretest`, `codectest`, `spelltest` und `render3dtest/srgb`, die allein bestehen. `api-diff`: 132 Brüche seit 0.2.2, keiner aus den Crates der Engine.

## Militär-Welle 1: Startseite, Standort und Spielerkarte (Stand 18.12.2026)

Der Wunsch des Nutzers (18.12.2026): Auf der Startseite steht „Militär" statt „Truppenübungsplatz Munster", dahinter eine eigene Startseite für das
Militärische: die Waffen, später die Wahl der Karte, und wo man beginnt (Flugplatz, Hubschrauberlandeplatz, Wald, Gegner, Panzer). Dazu eine Karte für den
Spieler, aber keine Vogelperspektive wie die Gefechtskarte; nicht Vollbild, etwa 60 % des Bildschirms; man sieht nur die eigenen Verbände sich bewegen, den
Feind nicht; man kann Markierungen setzen; still, zum Hinein- und Herauszoomen; oben rechts ein Kompass. „Gegner" heißt: auf der roten Seite spielen. Dieser
Teil der Welle entstand auf `claude/mil-start`, neben den Einschlägen und den Waffenmodellen.

**Die Startseite** der Stadt ist dieselbe bis auf den Knopf „Militär" (`tests/start.uis` unverändert). Er öffnet die **Militär-Startseite** (`src/militaer.rs`) im Stil
der Fahrzeuganzeigen: dunkles Oliv mit dem schwachen Raster eines Kartentischs, drei Tafeln mit bernsteinfarbenen Überschriften, unten Zurück und Starten.

- **Ausrüstung**: eine Haupt- und eine Zweitwaffe (auch keine) aus `content/militaer/ausruestung.txt`: G95, G36, M4A1, MP7A2, MG5, G28, HK69A1,
  Panzerfaust 3, FIM-92 Stinger, je mit Art, Munition und Länge, darunter die Waffenkammer mit den beiden gewählten. Ein Klick nimmt die nächste, auf das linke
  Drittel die vorige. Die Wahl steht in `config://militaer.ini` (ein Skript: `mem://`) in Zeilen `haupt=`, `zweit=` (`keine`), `karte=`, `standort=`, `fahrzeug=`;
  Tragen und Schießen kommen mit der zweiten Welle, die sie mit `militaer::Wahl::laden` liest. Die Modelle macht die Schwester in `content/waffen/ID.jfs`.
- **Karte**: nur der Truppenübungsplatz Munster, als Liste für weitere gebaut; darunter die ganze Karte klein (`spielerkarte::uebersicht`) mit den Standorten
  und dem gewählten in Bernstein.
- **Standort**:

| Standort | wo der Spieler beginnt | Seite |
| --- | --- | --- |
| Kasernenhof | wie bisher bei den Hallen (E8) | Blau |
| Flugplatz | 14 m neben dem Eurofighter auf dem Vorfeld (B7) | Blau |
| Hubschrauberlandeplatz | zwischen den Hubschraubern des Heliports | Blau |
| Waldrand | zu Fuß vor einem Kiefernwald: von einem Ort westlich der Kaserne aus der erste freie Platz, vor dem 15 bis 45 m weit dichter Wald steht (`militaer::waldrand`, jedes Mal derselbe: (-718, 743)) | Blau |
| Im Fahrzeug | gleich im darunter gewählten, an dessen Platz (alle gebackenen Arten, der Jet und die Feldhaubitze auch) | die des Fahrzeugs: T-90M, BMP-3, Ka-52 und Mi-28N sind Rot |
| Gegenseite | zu Fuß 24 m südlich der Reihe roter Fahrzeuge im Norden (F2) | Rot |

- Tastatur: Tab und die Pfeile auf und ab von Zeile zu Zeile, links und rechts auf einer Wahl, Enter oder Leertaste wählt, Esc zurück. Pad: das Kreuz ebenso,
  A wählt, B zurück, Start startet.
- Im Pausenmenü des Platzes führt „Militär-Menü" zurück auf diese Seite (statt „Hauptmenü"); der Ladebildschirm des Platzes hat ihr Aussehen.

**Die rote Seite.** `Gefecht::seite` (game2_core, neu) sagt, welche Seite der Spieler spielt. Wer Rot spielt, bleibt mit Bild auf und ab bei Rot, auch vor
dem Gefecht; auf der blauen Seite bleibt es wie bisher (vor dem Gefecht alle Fahrzeuge, in einem die eigene Seite). Beginnt das Gefecht im roten Fahrzeug,
kommen die anderen „von Süden". Die Besatzungen und die Regeln des Gefechts kennen die Seite des Spielers nicht.

**Die Spielerkarte** (`src/spielerkarte.rs`), nur auf dem Platz: M (Pad: Back) öffnet sie über der Mitte, 77,5 % je Seite, also 60 % der Fläche. Das Spiel
läuft dahinter weiter, der Zeiger ist frei, W A S D fahren weiter; die Maus, das Rad und 1 bis 4 gehören der Karte. M oder Esc schließt sie (Esc ohne die Pause).

- **Gezeichnet aus den Daten des Bodens**, nicht aus dem Bild: Relief (Licht von Nordwesten, 2,5-fach überhöht, die Heide ist flach), Höhenlinien alle 2,5 m
  (alle 10 m kräftiger; wo sie zu dicht liegen, blassen sie aus), Heide, Gras, Sand und Waldboden nach ihren Anteilen, Wald nach der Dichte, aus der auch die
  Bäume gesetzt werden, in der Nähe einzelne Bäume und Kronen, das Wasser der Furt mit Ufer, Beton, die Betonstraßen mit Rand, die Sandwege, die Gebäude aus
  ihren Kollisionskästen, der Gefahrenbereich der Schießbahn rot gestrichelt, die Grenze des Platzes, jenseits davon blasser; ein Gitter aus 256-m-Quadraten
  (A bis J von West nach Ost, 1 bis 10 von Nord nach Süd), Ortsnamen, Maßstab, oben der Name und das Planquadrat des Spielers.
- **Scharf bei jedem Zoom**: 16 Stufen von 6 m bis 0,21 m je Pixel, jede ein Fünftel näher. Jede Stufe hat ihre eigenen Quadrate von 256 px, die nachgemalt
  werden, wenn die Ansicht sie braucht (auf allen Kernen, die mittleren zuerst), und 1:1 auf ganze Pixel gesetzt werden; 160 bleiben (40 MB), die am längsten
  nicht gebrauchten gehen. Bis die einer Stufe da sind, liegt das grobe Ganze darunter. Die Ansicht bleibt auf der Karte; weiter heraus als die ganze Karte in
  der Höhe geht es nicht.
- **Eigene Verbände**: jedes Fahrzeug der eigenen Seite in ihrer Farbe als Zeichen nach Art der militärischen Zeichen (Kampfpanzer die Kette, Schützenpanzer
  dazu das Kreuz, Radpanzer, Aufklärung, Flugabwehr, Artillerie, Pioniere, Bergung, Versorgung, Hubschrauber, Flugzeug), Wracks grau und gekreuzt, wer fährt
  mit seiner Richtung; nah ihre Namen. Der Spieler in Bernstein: im Fahrzeug ein Rahmen, zu Fuß ein Pfeil. **Die andere Seite wird nie gezeichnet**, auch
  nicht, wenn sie gesehen wurde oder schießt; das Fahrzeug, in dem der Spieler sitzt, immer (`spielerkarte::einheiten`).
- **Marken**: 1 Ziel, 2 Sammelpunkt, 3 Gefahr, 4 Wegpunkt (auch als Knöpfe unten); ein Klick setzt eine, ein Rechtsklick nimmt die nächste weg, Ziehen
  verschiebt die Karte. Sie bleiben, bis ein neues Spiel beginnt. Pad: der rechte Stick verschiebt, das Kreuz zoomt, A setzt eine Marke in der Mitte, X die
  nächste Art, B schließt.
- **Kompass** oben rechts: Norden oben (die Karte dreht sich nicht), der Kurs des Spielers als bernsteinfarbener Zeiger mit Grad.

Was ein Quadrat kostet (Debug-Bau, ein Kern): 63 ms bei 6 m je Pixel (dort wird jedes Pixel ganz gerechnet), 21 ms bei 1,26 m, 16 ms bei 0,21 m; eine neue
Stufe braucht 12 bis 20 Quadrate, die nebeneinander entstehen. Im Release nicht gemessen.

```sh
build/win/game2.exe --test militaer                       # die Liste, die Datei, jeder Standort, Rot bleibt Rot, keine fremden Einheiten, Farben, Marken
python apps/game2/tools/munster.py --skripte militaer karte --spiel build/win/game2.exe
```

**Geprüft**: die Gruppe `militaer` (106 Prüfungen; mit einer Karte, die alle Seiten zeigt, schlagen 8 fehl und beide Skripte), `menu`, `munster`; die zehn
Fensterskripte des Platzes (die acht alten gehen jetzt über „Militär" und „Starten"), `tests/start.uis`; die Prüfsummen der Stadt unverändert
(`welt=c403816dac1bf0a1`, `nachbau=f20f4499a36535d3`, `leute=f672fea1a8f1db27`, `werkbank=7ebf31e3e8d20e67`).

**Nicht gebaut**: Tragen und Schießen zu Fuß (zweite Welle), weitere Karten. Die Karte ist still: gefällte Bäume, Gegrabenes und Krater sieht sie nicht; Marken
gibt es nur auf ihr, nicht im Bild. Auf der fernsten Stufe liegen die Zeichen im Hof aufeinander.

## Militär-Welle 1: Hängenbleiben auf Wegen und an Hängen

Der Nutzer (18.12.2026): „Bei diesen grauen Wegen und bei manchen Steigungen bleibt man mit den Fahrzeugen noch hängen.“ Auf seinem Bild fuhr ein Boxer mit
platten Reifen. Ein neuer Test (`game2 --test munster`, Gruppe `fahrt`) lässt jedes Bodenfahrzeug die Sandwege, die Betonstraßen und quer über den Platz fahren.
Sein Fahrer lenkt auf einen Punkt 14 m voraus und bremst vor Kurven. Heile Fahrzeuge blieben nirgends hängen, auch nicht an den 24 steilsten befahrbaren Hängen
(Steigung 0,28 bis 0,42, `--haenge 1`). Mit vier platten Vorderreifen liegt die Wanne des Boxers vorn auf, und auf einem Sandweg hielt ihn bei 7 % ein
Geisterkontakt fest: eine Ecke der Wanne bekam von der Ecke eines Nachbardreiecks einen Stoß fast waagerecht nach hinten. Behoben in der Physik
([PHYSICS.md](PHYSICS.md#innere-kanten-an-ecken-militär-welle-1)); der Test fährt den Boxer mit platten Reifen jetzt jeden Sandweg. Die Prüfsummen der Stadt sind
unverändert. Längere Läufe: `--fahrt NAME,..` (diese Fahrzeuge auf allen Strecken), `--platt N`.

## Militär-Welle 1: die Waffen des Spielers (Stand 18.12.2026)

Der Wunsch des Nutzers: Der Spieler bekommt zu Fuß eine Inventarleiste und neun Waffen, im Stil der Panzer und nicht in dem der Stadt. Dieser Teil
baut die Modelle und ihre Zahlen; Tragen, Zielen und Schießen baut die zweite Welle. Alles liegt in `content/waffen` (Bauplan in
[`WAFFE.md`](../apps/game2/content/waffen/WAFFE.md)), in der Stadt gibt es nichts davon.

| | Name | Art | Länge | Dreiecke | was sich bewegt |
| --- | --- | --- | --- | --- | --- |
| W01 | G95 | Sturmgewehr, RAL 8000, Rotpunktvisier mit Fenster | 0,89 m | 5 374 | Verschluss, Ladehebel, Fang, Abzug, Sicherung, Magazin, Schaft |
| W02 | G36 | Sturmgewehr, Zielfernrohr im Tragegriff, Rotpunkt darauf | 0,94 m | 4 046 | dieselben; der Schaft klappt nach rechts |
| W03 | M4A1 | Sturmgewehr, Rotpunktvisier als Rohr | 0,84 m | 4 790 | dieselben |
| W14 | MP7A2 | Kurzwaffe der Besatzungen, das Magazin im Griff | 0,64 m | 3 058 | dieselben |
| W21 | MG5 | Maschinengewehr, Gurt links, Rotpunkt auf dem Deckel | 1,19 m | 5 776 | Verschluss, Spannhebel, Deckel, Gurt, Abzug, Sicherung, Wechsellauf, Zweibein |
| W27 | G28 | Präzisionsgewehr, RAL 8000, Zielfernrohr 3-20 x 50 | 1,05 m | 6 494 | Verschluss, Ladehebel, Abzug, Sicherung, Magazin, Zweibein, Zielfernrohr |
| W42 | HK69A1 | 40-mm-Granatwerfer | 0,67 m | 1 814 | Lauf (kippt ab), Abzug, Sicherung, Klappvisier |
| W48 | Panzerfaust 3 | Panzerabwehr | 1,20 m | 3 008 | Rohr, Geschoss, Visier, Abzug, Vordergriff |
| W59 | FIM-92 Stinger | Schulter-Flugabwehr | 1,50 m | 3 916 | Startrohr, Flugkörper, Visier, Batterie; das Griffstück ist die Waffe selbst |

- **Requisiten, keine Nachbauten**: der Umriss in der richtigen Länge aus gefasten Seitenansichten (`waffe_werkzeug.jfs`, `profil`: zwei Hälften,
  jede außen gefast, damit beide Seiten Kanten haben), Drehkörpern und Schienen, die Teile, die man kennt (Auswurffenster mit Verschluss, Bolzen,
  Hebel, Visiere, Mündungen), kein Innenleben, keine Zeichen und keine Schrift. Matt, schwarz, RAL 8000 und oliv; die Texturen (`paint`, `rubber` an
  den Griffen, `armor_paint` auf den großen Rohren) sind fein gekachelt und 256 Texel groß, denn man sieht sie aus einer Armlänge.
- **Die Gruppen** liegen je in ihrem Gelenk, und die Zeile des Gelenks steht in `NAME_masse.jfs` (wie bei den Fahrzeugen in `FAHRZEUG.md`). Daraus
  baut das Modell sie, und daraus liest das Spiel, wo sie sitzen. 0 ist bei jedem Gelenk die Ruhe, so wie man die Waffe trägt; was abgenommen wird
  (Magazin, Rohr, Geschoss, Lauf), steckt bis `bis` noch, dann nimmt das Spiel es weg.
- **Die Punkte** für Tragen und Zielen: rechte Hand (der Ursprung), linke Hand, Schulter, Mündung, Auswurf mit Richtung, je Visier Auge und Zielpunkt
  mit der Vergrößerung, `HALTEN` (wo die Waffe nicht gezielt vor dem Auge liegt). Dazu die Zahlen für die einfache Ballistik und die Bedienung:
  Magazin oder Gurt, Arten zu feuern mit den Stellungen der Sicherung, Kadenz, Mündungsgeschwindigkeit, Nachladen, bei den Rohren Reichweite,
  Rückstrahl, Aufschalten und Batterie.
- **Das Spiel liest die Dateien selbst** (`game2_core/handwaffen.rs`, `Handwaffe::alle()`) und prüft dabei, was es braucht: alle Schlüssel, `FEUER`
  beginnt mit „sicher“, Achsen sind Einheitsvektoren, 0 liegt zwischen den Anschlägen, die Gelenke bilden einen Baum, das Visier sieht nach vorn,
  Mündung und Schulter passen zur Länge. Eine falsche Datei fällt so in den Tests auf.
- **Gebacken** werden sie mit dem Übungsplatz (`modelle_munster.txt`, `munster_waffe_NAME`, `teile=1`, je 1,4 bis 3,4 MB); `tools/munster.py` kennt
  dafür `tex=N` auf der Zeile eines Modells. Bis die zweite Welle sie lädt, liegen sie nur im gebackenen Ordner.

```sh
MT=build/win/modeltool.exe;  D=apps/game2/content/waffen
$MT $D/g95.jfs --out build/mil-waffen/g95 --cameras --tex 256              # links, rechts, schräg, hinten, nah, ich, zielen
$MT $D/g95.jfs --out build/mil-waffen/p --no-images --pruefen --param auf=1   # die Passung (auch ohne Parameter und mit halb=1)
python apps/game2/tools/munster.py munster_waffe_ --aus build/mil-waffen-bake --modeltool build/win/modeltool.exe
build/win/game2.exe --test waffen
```

**Geprüft**: die Passung jeder Waffe in Ruhe, mit allen Gelenken auf `bis` und auf halbem Weg ohne Befund; `game2 --test waffen` (68 Prüfungen, darunter
sieben kaputte Abschriften einer Datei, die alle abgewiesen werden), `menu` und `munster`; `--sums` der Stadt wie vorher; alle Bilder angesehen (die
Seiten, der Blick aus der Hand und durch das Visier).

**Nicht gebaut**: Tragen, Zielen, Schießen und die Inventarleiste (zweite Welle); Hände und Arme; das Bild durch das Zielfernrohr und der Punkt im
Rotpunktvisier (das Spiel zeichnet sie); Hülsen und Glieder, die fallen; Munitionsarten und Granaten außer der einen im Rohr; ferne Stufen der Modelle.

## Militär-Welle 1: Einschläge (Stand 18.12.2026)

Der Wunsch des Nutzers: Die Artillerie hinterlässt echte Löcher, deren Erde nicht verschwindet, sondern hochgeschleudert wird, liegen bleibt und einen Krater mit Rand
macht; Panzer können Bäume umschießen. Alles gilt auf dem Übungsplatz; die Stadt kennt keine Einschläge (`--sums` unverändert).

- **Die Ladung** (`game2_core/waffen.rs`, `Waffe::ladung`): kg Sprengstoff als TNT gerechnet. Sprenggranate der Kampfpanzer 2,3; 155 mm (Panzerhaubitze und Feldhaubitze) 9;
  100 mm des BMP-3 2; Raketen 1,5 und 1,6; Panzerabwehr-Lenkflugkörper 2, Brimstone 6, IRIS-T 5, Meteor 7; Lenkbombe 100; die Maschinenkanonen 0,03 bis 0,11. Unter 0,5 kg
  (`LADUNG_MIN`) gräbt ein Einschlag nichts und fällt keinen Baum.
- **Der Krater** (`munster.rs`, `Karte::einschlag`, `krater_mass`, `krater_profil`): Radius 1,07 · ∛Ladung, Tiefe 0,17 r + 0,075 r². Größer als echte, damit man sie sieht, und
  je größer, desto tiefer für ihre Breite. Kleine sind Schüsseln (1 − q²), große haben oben steile Wände (bis 1 − q⁴, am Rand viermal so steil wie tief über den Radius). Wer
  über dem Boden platzt, gräbt weniger, auf Höhe des Kraterradius nichts; wer an einem Fahrzeug platzt, gräbt keinen. **Auf Beton** bleibt nur ein schwarzer Fleck.

  | | Ladung | Radius × Tiefe | Brocken | Bäume fallen bis |
  | --- | --- | --- | --- | --- |
  | Sprenggranate eines Panzers | 2,3 kg | 1,4 × 0,39 m | 15 | 3,4 m |
  | 155 mm | 9 kg | 2,2 × 0,75 m | 24 | 5,4 m |
  | Lenkbombe 227 kg | 100 kg | 5,0 × 2,7 m | 64 | 12 m |

- **Die Erde bleibt.** Was die Schüssel aushebt, fliegt: drei Zehntel als Brocken (6 + 6 · √Ladung, höchstens 64 je Krater und 320 zugleich in der Luft), 43 bis 69 Grad
  hoch, mehr nah als fern, 1,6 bis 5 Radien weit; jeder liegt, wo er herunterkommt, als kleiner Haufen. Der Rest steigt als Wolke und kommt nach 0,7 · √r Sekunden als Rand
  herunter: am Kraterrand am dicksten, nach außen dünner wie 1/d³ bis 2,4 Radien. Was dort landet, wo keine Erde liegen kann (Beton, an Gebäuden, jenseits des Rands),
  zählt `Karte::verloren`; was ins Becken fällt, liegt auf seinem Grund. Die Würfel kommen aus der Nummer der Meldung (`Pcg32::derive`): überall dieselben Krater. Die
  Kollision folgt wie beim Graben (`Simulation::set_heights`): ein Leopard fährt durch einen Krater von 155 mm und neigt sich darin um 5 Grad zur Seite, ein Wolf kommt aus
  einem Bombenkrater nicht mehr heraus.
- **`Erde`** liegt jetzt in Blöcken von 32 × 32 Stellen, die sich Spiel und Bild teilen, bis einer sich ändert (vorher kopierte jede Änderung die ganze Karte, solange das
  Bild die alte hielt); ihre Spur hält 8192 Änderungen, ein Bild, das mehr verpasst hat, nimmt alles neu (`Erde::seit`, `alle`, `menge`).
- **Bäume.** Eine Granate ab 60 mm (`KALIBER_BAUM`), die einen Stamm trifft, fällt ihn in ihre Richtung (`Karte::stamm`); Maschinengewehre und Maschinenkanonen fällen keinen.
  Eine Sprengung fällt die Bäume bis 2,6 · ∛Ladung von sich weg, je höher über dem Boden, desto weniger, ab 10 m keinen (vorher 0,35 mal ihr Sprengradius, mindestens 2,1 m,
  auch bei den Maschinenkanonen). Gefallene Bäume zeichnen sich, werfen ferne Schatten und lassen Pflanzen wie die, die ein Panzer umfährt.
- **Das Bild** (`src/bild_krater.rs`): die Brocken als Klumpen (ein Würfel mit einer flachen Pyramide auf jeder Seite, drei Formen in Humus und hellem Sand), instanziert, sie
  drehen sich im Flug; am Boden steigt aus `render3d`s Effekt `Earth` eine Garbe Erde so breit wie der Krater, der Feuerball ist dort halb so groß (sonst verdeckte er sie). Der
  schwarze Fleck ist ein Netz auf den Stellen des Rasters mit einem Bild aus Ruß, neu gelegt, wenn sich der Boden darunter ändert (höchstens 96). Der Boden wird Erde, wo Erde
  bewegt wurde; die Pflanzen gehen, wo mehr als 15 cm ausgehoben oder aufgeworfen sind, und wachsen dünner durch eine dünne Schicht (3 bis 15 cm).

```sh
build/win/game2.exe --test munster                   # Gruppen krater und abschuss (dazu der Rest des Platzes)
build/win/game2.exe --munster-bilder DIR --welt build/game2-stadt --nur krater
                                                     # krater_eins_* (der Knall, die Brocken, der Staub, nah, aus der Luft), krater_bombe_*, krater_beton, krater_wald,
                                                     # krater_baum_0..2, krater_feld, krater_feld_luft; dazu die Kosten eines Sperrfeuers
build/win/game2.exe --munster-schlacht --sekunden 120  # zählt jetzt auch die Krater und die Brocken in der Luft
```

| Sperrfeuer: 30 Granaten in 6 s auf 80 × 80 m, Blick aus 70 m (RTX 2070 SUPER, 1920 × 1080, Median, beim Takt auch das 95. Perzentil; drei Läufe unter Last) | ohne | währenddessen |
| --- | --- | --- |
| ein Takt | 0,58 bis 0,90 / 0,97 bis 1,51 ms | 0,58 bis 0,83 / 0,81 bis 1,39 ms |
| Szene vorbereiten (CPU) | 2,55 bis 3,63 ms | 2,80 bis 3,69 ms |
| GPU je Bild | 5,9 bis 6,1 ms | 6,4 bis 7,7 ms |

Höchstens 160 Brocken flogen zugleich. Ein Gefecht von 120 s (`--munster-schlacht`) macht 30 Krater mit höchstens 48 Brocken in der Luft; sein Takt lag in drei Läufen bei
3,3 bis 4,2 ms (vorher 4,7 ms, beides unter der Last der anderen Sitzungen).

**Geprüft**: `game2 --test munster` (865 Prüfungen, davon 13 neue: Tiefe, Rand und Haufen des Kraters, die Menge der Erde auf 0,01 m³, die Kollision, zweimal derselbe Krater, keiner jenseits des Rands,
Leopard und Wolf, Beton, der Schuss durch den Stamm, daneben, die Maschinenkanone, die Sprengung im Wald); einmal gebrochen: ohne die Haufen der Brocken fehlen 1,72 m³ und
draußen liegt nichts, ohne `Karte::stamm` bleibt der Baum stehen. Dazu `panzer`, `flug`, `jet`, `anhaenger`, `menu`, `spiel` und die acht Fensterskripte (`tools/munster.py --skripte`) ohne Befund; `--sums` der Stadt
unverändert; unter Linux (WSL) `--test munster` mit denselben Zahlen bis zur sechsten Stelle (5,374881 m³ aus dem Krater von 155 mm).

**Nicht gebaut**: Die Besatzungen kennen keine Krater und fahren auch in einen Bombenkrater; Brocken fliegen durch Fahrzeuge hindurch und bleiben nicht als Klumpen liegen,
sie werden zu Boden; Krater bleiben nach R (wie Gegrabenes), verwittern nicht und stehen in keinem Spielstand; Häuser, Wracks und Fahrzeuge bekommen keine Rußflecken; die
fahrenden Scheiben der Schießbahn folgen dem Boden ohne Krater.

**Volle Testreihe** über der zusammengeführten Militär-Welle 1 (18.12.2026, Windows und Linux): 1761 von 1769 Skripten, 749 Unit-Tests, die Crates wie von
crates.io. Offen wie schon auf `main` sind die vier von jfWord und `render2dtest/window.uis` (Linux). `spelltest/hostile` und `audiotest/silent` (Linux) und
`updatetest/apply` (Windows) rissen unter der Last ihre Zeitgrenzen und bestehen allein. Die Prüfsummen der Stadt sind unverändert.

## Fehlerrunde nach L2: Flimmern beim Umsehen (Stand 22.12.2026)

Zweig `claude/g2-flimmern` (Basis a62d5a72f). Der Nutzer sieht in der Stadt noch zweierlei flimmern: die Fenster (Sprossen, Rahmen, Läden) und seit der
Runde am Licht den Boden. Die letzte Runde maß bei 72 und 80 Bildern je Sekunde und geradeaus und fand den Boden ruhig. Der Nutzer spielt anders: Sein
Bildschirm hat 165 Hz, das Spiel zeigte dort 55 Bilder je Sekunde, und die Sicht folgt der Maus. Genau das wird jetzt gemessen.
Bilder und Messungen: `C:\Users\jakob\Documents\JFLib-wip-archiv\g2-flimmern\`.

**Vorweg**: Wer eine Stadt von vorher hat, muss ihren Boden neu backen (`python -u apps/game2/tools/welt.py --stadt --release`), sonst bleiben die schwarzen Punkte an
den Nähten des Pflasters (unten). Alles andere wirkt ohne neues Backen.

### Was neu gemessen wird

`game2 --ruhe DIR --ruhe-teil fenster` ([`ruhe_fenster.rs`](../apps/game2/src/ruhe_fenster.rs), [`ruhe_maus.rs`](../apps/game2/src/ruhe_maus.rs)) dreht die Sicht wie eine
Hand: 10, 30 und 90 Grad je Sekunde, ungleichmäßig aus einem festen Würfel, als ganze Zählschritte einer Maus mit 125, 500 oder 1000 Meldungen je Sekunde,
dorthin gegeben, wo auch das Fenster sie nimmt (keine echte Eingabe). Dazu 55 und 82,5 Bilder je Sekunde. Boden und Fenster (die Pixel der Materialien von Rahmen,
Sprossen und Läden) haben eigene Zahlen. **Flimmern** ist, wie weit ein Punkt der Welt im mittleren von drei Bildern neben dem Mittel der beiden anderen liegt
(in Stufen von 255), dazu der Anteil der Punkte über 4 und über 16 Stufen. Neu sind auch der Abstand zur Referenz und die Schärfe (feine Zeichnung in Prozent
der Referenz), **Löcher im Boden**, und `fenster-schritte`: wie gleichmäßig die Kamera von Bild zu Bild geht. `fenster-ursachen` schaltet die Teile ab, während sich die Sicht dreht.

### Die Ursachen

Am Markt, 30 Grad je Sekunde, 55 Bilder je Sekunde, vorher. Punkte über 4 Stufen:

| abgeschaltet | Boden | Fenster |
| --- | --- | --- |
| nichts (wie im Spiel) | 0,13 % | 4,91 % |
| Wolken / ihre Schatten / die Uhr | 0,13 / 0,14 / 0,14 % | 4,65 / 4,71 / 4,86 % |
| Nebel / die ganze Luft | 0,13 / 0,14 % | 4,70 / 5,14 % |
| ferne Schatten / weiche Schatten / Schatten der Sonne | 0,15 / 0,13 / 0,09 % | 4,88 / 4,88 / 5,51 % |
| eine / zwei Kaskaden statt drei | 0,12 / 0,14 % | 4,99 / 5,00 % |
| Umgebungsverdeckung / in voller Auflösung | 0,14 / 0,12 % | 4,37 / 4,65 % |
| Normalenkarten / Leute, Wagen, Bahn | 0,14 / 0,09 % | 5,23 / 4,51 % |
| 16 / 32 statt 8 Bilder in Bewegung | 0,12 / 0,12 % | 3,83 / 3,62 % |
| FXAA statt der zeitlichen Glättung | 0,93 % | 50,88 % |

Das Licht, die Luft und die Schatten sind es also auch beim Drehen nicht. Gefunden wurden vier andere Dinge:

1. **Die Fenster: die Glättung verwarf beim Drehen ihre Geschichte.** Eine Sprosse ist schmaler als ein Pixel; in manchem Bild trifft die eine Probe des Pixels sie
   nicht. Im Stehen macht das nichts, weil die gemittelten Bilder davor erst nach mehreren Widersprüchen hintereinander aufgegeben werden. Für alles, was sich um
   mehr als ein halbes Pixel je Bild bewegt, galt das nicht: Es wurde für „eben erst frei geworden" gehalten. Beim Umsehen wandert aber das ganze Bild (30 Grad je Sekunde sind
   10 Pixel je Bild). **Jetzt entscheidet die Tiefe**: Die Glättung merkt sich je Pixel, wie weit weg das Nächste war; frei geworden ist nur, wo vorher etwas Näheres stand
   und seither einen anderen Weg ging (docs/RENDER3D.md, „Zeitliche Kantenglättung"). Dazu tastet sie die alten Bilder etwas schärfer ab, was die feine Zeichnung erhält.
2. **Der Boden vor den Füßen wippte.** Die Maus dreht die Sicht sofort, der Punkt, um den sich die Kamera dreht (die Schulter), kam aber aus den beiden letzten Takten:
   60 Takte und 55 Bilder gehen nicht ineinander auf, also lief er in jedem Bild um ein anderes Stück nach. Jetzt gehört er zur Drehung des Bilds (`Moment::blick`).
   Diese Unruhe ist erst sichtbar, seit die Maus zwischen den Takten dreht (S36).
3. **Schwarze Punkte im Pflaster.** Der Streifen der Straßenbahn und der Platz daneben werden für sich gepflastert, und ihre Ränder passen nur auf einen Zentimeter. Durch die Fugen
   sah man 15 cm tief ins Dunkle; beim Umsehen wanderten dort schwarze Punkte an den Schienen entlang. Jetzt liegt unter beiden Nähten, 2 mm tiefer, noch einmal Pflaster (`boden.jfs`, „belag naht").
4. **55 Bilder je Sekunde** machen jeden Schritt der Bewegung um die Hälfte größer als 82,5 (unten).

### Zahlen

Punkte über 4 und über 16 Stufen, wie im Fenster (mit Rauch), vorher → jetzt. Fehler (Stufen) und Schärfe neben der Referenz (Boden / Fenster) von jetzt:

| Ort | Bilder/s | Boden über 4 | Fenster über 4 | Fenster über 16 | Fehler | Schärfe |
| --- | --- | --- | --- | --- | --- | --- |
| Markt, 10 Grad/s | 55 | 0,23 → 0,07 % | 5,03 → 0,21 % | 0,012 → 0,004 % | 5,2 / 7,4 | 92 / 84 % |
| Markt, 30 Grad/s | 55 | 0,13 → 0,07 % | 4,91 → 0,52 % | 0,023 → 0,007 % | 5,0 / 7,5 | 92 / 83 % |
| Markt, 90 Grad/s | 55 | 0,31 → 0,19 % | 6,05 → 0,97 % | 0,060 → 0,000 % | 5,1 / 8,2 | 95 / 84 % |
| Markt im Gehen, 30 Grad/s | 55 | 0,39 → 0,12 % | 4,63 → 0,37 % | 0,001 → 0,000 % | 5,3 / 7,4 | 90 / 82 % |
| Hohe Straße, 30 Grad/s | 55 | 0,29 → 0,07 % | 3,68 → 0,20 % | 0,023 → 0,001 % | 5,0 / 6,2 | 92 / 82 % |
| Hohe Straße im Gehen, 30 Grad/s | 55 | 0,20 → 0,10 % | 3,40 → 0,19 % | 0,003 → 0,000 % | 5,3 / 6,1 | 90 / 83 % |
| Gasse, 30 Grad/s | 55 | 0,05 → 0,00 % | 0,15 → 0,02 % | 0,000 → 0,000 % | 1,9 / 1,3 | 100 / 90 % |
| Fassaden 10 bis 28 m, 30 Grad/s | 55 | 0,12 → 0,06 % | 0,64 → 0,06 % | 0,000 → 0,000 % | 5,4 / 3,1 | 92 / 88 % |
| Markt, 10 Grad/s | 82,5 | 0,23 → 0,08 % | 4,98 → 0,19 % | 0,005 → 0,000 % | 5,3 / 7,6 | 92 / 84 % |
| Markt, 30 Grad/s | 82,5 | 0,15 → 0,09 % | 4,68 → 0,45 % | 0,009 → 0,005 % | 5,1 / 7,6 | 92 / 83 % |
| Markt, 90 Grad/s | 82,5 | 0,29 → 0,19 % | 6,35 → 1,05 % | 0,030 → 0,002 % | 5,0 / 8,2 | 94 / 85 % |
| Markt im Gehen, 30 Grad/s | 82,5 | 0,35 → 0,16 % | 4,54 → 0,26 % | 0,015 → 0,003 % | 5,3 / 7,6 | 90 / 83 % |
| Hohe Straße, 30 Grad/s | 82,5 | 0,27 → 0,07 % | 3,66 → 0,14 % | 0,012 → 0,000 % | 5,1 / 6,1 | 92 / 83 % |
| Hohe Straße im Gehen, 30 Grad/s | 82,5 | 0,24 → 0,11 % | 3,66 → 0,20 % | 0,004 → 0,000 % | 5,2 / 6,2 | 91 / 83 % |
| Gasse, 30 Grad/s | 82,5 | 0,04 → 0,00 % | 0,16 → 0,01 % | 0,000 → 0,000 % | 1,9 / 1,3 | 100 / 91 % |
| Fassaden 10 bis 28 m, 30 Grad/s | 82,5 | 0,10 → 0,07 % | 0,51 → 0,03 % | 0,000 → 0,000 % | 5,4 / 3,1 | 91 / 87 % |

**Die Fenster** flimmern beim Umsehen noch zu einem Fünfundzwanzigstel bis einem Sechstel so oft; über 16 Stufen springt an keinem Ort mehr als vorher. **Der Boden** ist überall ruhiger, an
elf der sechzehn Zeilen auf der Hälfte oder darunter. Darüber liegen der Markt bei 30 und 90 Grad je Sekunde (0,13 → 0,07 und 0,31 → 0,19 % bei 55, 0,15 → 0,09 und 0,29 → 0,19 % bei 82,5 Bildern) und die Fassaden bei 82,5 (0,10 → 0,07 %).
Viel weiter herunter geht es nicht: Die Referenz mit 16 Proben je Pixel hat am Markt bei 30 Grad selbst 0,30 und 0,39 % (Fenster: 7,2 und 7,3 %), das Bild ist also schon ruhiger als sie. Was am Boden sonst auffiel, waren
vermutlich die Punkte 2 und 3 oben; sie stehen nicht in dieser Tabelle, weil sie an der Kamera und am Pflaster liegen.

Weicher ist es nicht geworden: Neben der Referenz liegt das ganze Bild am Markt 4,34 → 4,28 Stufen, seine feine Zeichnung 84,1 → 85,6 % (Hohe Straße im Gehen: 4,23 → 4,25 und 82,4 → 83,3 %).
Mehr Bilder zu mitteln (12 statt 8 in Bewegung) hätte noch einmal ein Viertel des Flimmerns genommen, aber die feine Zeichnung am Boden von 92 auf 84 % und an den Fenstern von 83 auf 75 % gedrückt: nicht gemacht.

Geradeaus, stehend und mit der Straßenbahn (55 Bilder je Sekunde, Punkte über 4 Stufen): nirgends schlechter.

| Ort | Boden | Fenster |
| --- | --- | --- |
| Hohe Straße im Gehen | 0,21 → 0,06 % | 0,76 → 0,11 % |
| unter den Drähten im Gehen | 0,24 → 0,05 % | 0,22 → 0,05 % |
| der Boden am Markt | 0,05 → 0,04 % | 0,47 → 0,14 % |
| nahe Fassaden | 0,12 → 0,05 % | 0,06 → 0,03 % |
| Bahn in der Haltestelle | 0,00 → 0,00 % | 0,07 → 0,07 % |
| Bahn, die vorbeifährt | 3,04 → 3,04 % | 0,19 → 0,17 % |
| in der Bahn mitfahrend | 0,11 → 0,00 % | 0,13 → 0,01 % |

Auf der Hohen Straße geradeaus verliert die obere Bildhälfte dabei zwei Punkte feiner Zeichnung (69,2 → 66,9 %; Fehler 3,87 → 3,94 Stufen); ein Teil davon war das Flimmern selbst.

**Rauch** hat keine Tiefe: Die neue Regel allein hätte ziehenden Rauch einige Bilder lang nachgezogen (`render3dtest smoke`: 1,19 → 2,60 Stufen neben der Referenz). Er sagt der Glättung deshalb jetzt, wo er ist; unter ihm gilt als frei,
was nicht mit ihm zieht (1,18).

Wie gleichmäßig die Kamera von Bild zu Bild geht (Punkt 2):

| Kamera, Maus mit 1000 Meldungen | 10 Grad/s | 30 Grad/s | 90 Grad/s |
| --- | --- | --- | --- |
| Boden vor den Füßen auf und ab, 55 Bilder/s (Pixel im Mittel, größter) | 0,08 (0,30) → 0,00 | 0,22 (0,90) → 0,00 | 0,67 (2,89) → 0,00 |
| 82,5 Bilder/s | 0,08 (0,25) → 0,00 | 0,16 (0,48) → 0,00 | 0,44 (1,13) → 0,00 |

Löcher im Boden (Pixel eines Bildes, das Viertel, alt und neu gebacken): am Markt beim Drehen 445 → 6, der Boden am Markt 199 → 3.

### Nachtrag: der Umriss der Figur

Der Nutzer fand das Bild danach fast ruhig, nur die eigene Figur flimmerte „jetzt". Die Messung konnte das nicht sehen: Sie folgt Punkten der Stadt, und die Figur geht mit der Kamera. Neu ist
`--ruhe-teil figur`: der Fehler neben der Referenz, Bild für Bild, innen, am Rand, im Saum (zwei Pixel außerhalb) und im Streifen daneben (bis 24 Pixel). 82,5 Bilder je Sekunde, Stufen, in Klammern
Pixel über 16 Stufen:

| Saum der Figur | vor der Runde (a62d5a72f) | danach (994662097) | jetzt | die Referenz selbst |
| --- | --- | --- | --- | --- |
| sie steht, niemand rührt die Maus an | wie danach | 1,83 (1,54 %) | 0,53 (0,21 %) | 0,19 |
| Markt, 30 Grad/s | 12,6 (26,6 %) | 12,8 (26,6 %) | 13,4 (28,1 %) | 19,5 |
| Markt, 90 Grad/s | 15,2 (32,8 %) | 16,5 (35,3 %) | 16,0 (34,4 %) | 31,6 |
| Markt im Gehen, 30 Grad/s | 13,4 (29,4 %) | 14,4 (31,5 %) | 14,2 (31,0 %) | 23,4 |
| Streifen daneben, 30 / 90 Grad/s | 5,8 / 7,2 | 5,7 / 7,1 | 5,6 / 6,9 | 17,8 / 29,4 |

Innen ist die Figur ruhig (0,1 bis 1,7 Stufen, jeweils unter der Referenz bis auf das Stehen: 0,10 gegen 0,04). **Der Umriss der stehenden Figur** flimmerte schon immer; aufgefallen ist er, seit der Rest ruhig ist. Sie atmet, um
Hundertstel eines Pixels je Bild. Am Umriss war das nächste der 3 x 3 Pixel, je nach Versatz des Bilds, einmal die Figur und einmal der Boden, also einmal „bewegt sich selbst" und einmal nicht, und jeder Wechsel warf die gemittelten
Bilder dieses Pixels weg. Jetzt bewegt sich selbst nur, was gegen die Kamera mehr als ein Viertel Pixel je Bild geht. Damit eine solche Figur beim Drehen trotzdem sauber frei gibt und verdeckt, sagt auch das jetzt die Tiefe; das
nützt nebenbei jeder Laterne und Hausecke (frisch aufgedeckt am Markt: Fehler 8,74 → 8,48 Stufen). Boden und Fenster sind wie vorher (0,694 → 0,695 und 1,821 → 1,827 Stufen).
Eine weichere Glättung für frisch aufgedeckte Pixel machte den Streifen schlechter (5,8 → 6,4) und ist wieder draußen.
`render3dtest temporal` hält es fest: Neben einem Brett, das atmet, ändert sich ein Pixel um 0,14 Stufen je Bild (vorher 0,42), neben einem stillen um 0,13.

### 82,5 Bilder je Sekunde

Mehr als 80 Bilder zeigt das Spiel nicht (S35), und bei 165 Hz geht es nur mit 82,5 oder 55 gleichmäßig. Die Grenze gibt jetzt um 3,5 % nach (`takt.rs`, `EBEN`): 165 Hz bekommt 82,5; 60, 75, 100, 120, 144 und
240 Hz bleiben bei 60, 75, 50, 60, 72 und 80. Mehr Bilder kosten mehr GPU: Ein Bild auf dem Weg durch die Stadt braucht auf der RTX 2070 SUPER im Mittel (Median) rund 7,0 ms, bei 55 Bildern ist sie also zu 39 % ausgelastet, bei 82,5 zu 58 %. Das Bild selbst kostet kaum mehr als vorher
(Median von fünf Läufen im Wechsel 6,86 ms, jetzt von vier 7,03, je Paar −1,18, +0,22, +0,53 und −0,16 ms: das ist die Last anderer Programme; der geänderte Durchgang allein 0,40 → 0,45 ms). Wer es ruhiger für die Karte will: `--rate 60` gibt bei 165 Hz wieder 55.

### Die Belichtung

Sie wurde am ersten Bild gemessen und blieb dann stehen. Im Fenster ist dieses erste Bild der Ladeschirm, dahinter leeres Land: Belichtung 0,70 (morgens, in der ganzen Stadt danach; mit einem echten Fenster
nachgemessen: der Boden am Markt auf eine Zehntelstufe gleich mit 0,70). In den Werkzeugen war es so viel Stadt, wie der Rechner in 40 ms je Bild geschafft hatte: bis 1,2, unter Last weniger; dasselbe Bild kam mit 77 oder
108 Stufen Helligkeit heraus. Mit der gemessenen Bildzeit hatte das nichts zu tun. Auf dem Übungsplatz hing sie am Ort, an dem man begann (Kasernenhof 0,70, Waldrand 1,36).

Jetzt ist sie eine Zahl je Ort, Tageszeit und Wetter (`luft.rs`, `Licht::stufe`), und zwar die, die das Fenster hatte: Stadt morgens 0,70, abends 0,828; Übungsplatz 0,70, im Nebel 0,40 (mittags 0,474), das sind die
Werte des Kasernenhofs, mit dem die Startseite beginnt. Das Spiel sieht aus wie bisher; die Bilder von `--ansichten` und `--munster-bilder` sind jetzt so hell wie das Spiel, also dunkler als die alten von einem freien Rechner.
Bewiesen: `--ansichten` (Markt, morgens und abends) und `--munster-bilder` (Heide, Hof, Luftbild) je zweimal, einmal mit `--lade-bremse 7` (nur jedes siebte Bild darf laden: 182 statt 21 Bilder, bis alles da war): Byte für Byte gleich.
`--ruhe-teil belichtung` sagt, was die Automatik für ein neues Licht nehmen würde.

### Geprüft

- `render3dtest` Windows 68 von 68 Skripten; Linux: die neun, die der Umbau berührt (Glättung, Rauch, Pflanzen, je auch mit Prüfschicht, dazu sRGB, Pixel, Bild), mit dem Endstand 9 von 9, dazu ein voller Lauf vor der Änderung am Rauch (65 von 68: zweimal der Rauch, der seither
  stimmt, einmal eine Zeitgrenze unter Last). `temporal` hat eine neue Prüfung: ein Zaun dünner Stäbe, während sich die Sicht dreht (0,44 Stufen neben der Referenz, FXAA 0,67; der Shader vorher 0,53, erlaubt sind 0,7 davon).
- `game2` Windows 10 von 10 Skripten, Linux 10 von 10; `--test takt` 191 Prüfungen (165 Hz und die krummen 164,83 und 165,08 geben 82,5, 60 bis 240 Hz sonst wie bisher), `--check` und `build_rs.py check` in Ordnung.
- Unverändert: die vier Prüfsummen der Stadt und die vier von `modeltool --checksum`. Die Form des Bodens (Kollision, ferne Stadt) bleibt; nur zwei nahe Zellen backen anders.

### Offen

- (erledigt) Die ganze Stadt ist seit dem 22.12.2026 neu gebacken: nur die zwei nahen Zellen am Markt sind anders, alle Prüfsummen gleich, 32 Ansichten außerhalb des Pflasters gleich.
  Löcher im Boden in der ganzen Stadt bei 82,5 Bildern je Sekunde: am Markt beim Drehen 448 → 15 Pixel, der Boden am Markt 223 → 32.
- **Die Maus selbst**: Ein Bild zeigt ganze Zählschritte (je 1,4 Pixel) und je nach Augenblick eine Meldung mehr oder weniger: 0,6 Pixel Unruhe bei 1000 Meldungen je Sekunde, 2 Pixel (bei schnellem Drehen 6 bis 7) mit einer
  Maus von 125. Das ließe sich nur mit Zeitstempeln der Meldungen glätten (lib/ui) und ist nicht geändert.
- Was der Rand eines nahen, sich bewegenden Dings freigibt, ist im ersten Bild danach so rau wie vorher (eine Probe je Pixel); es ist nach wenigen Bildern ruhig.
- Auf dem Übungsplatz begann ein Spiel an anderen Orten als dem Kasernenhof bisher heller (bis 1,5 statt 0,70). Soll die Heide heller sein, ist es eine Zahl in `luft.rs`.

## Welle 5, Teil 2: die Geschichte (Stand 22.12.2026)

Aus dem Umriss (S34) ist ein spielbarer Anfang geworden: ein Rahmen für Kapitel und Zwischensequenzen, die Kapitel 1 bis 3 ganz, Kapitel 4 bis
vor das Schloss. Das Schloss (Abschnitt „Schloss Hohenkalm“ unten) steht seit der Geländewelle in der Stadt, seine fünf Punkte sind in der Geschichte noch nicht gesetzt. Die Gespräche, Dinge und
Zwischensequenzen der Kapitel 4 bis 6 stehen als Dateien da und laufen im Kern durch; im Fenster beginnen sie, sobald die Orte des Schlosses einen Punkt haben. Die ganze Geschichte zum Lesen schreibt `game2 --kapitel-text DATEI` (rund 7200 Wörter, in der Reihenfolge des Spiels).

### Was man spielt

1. **Ankunft.** „Neues Spiel“ in der ganzen Stadt beginnt mit der ersten Zwischensequenz (57 s): Der Zug mit der Lokomotive KALME fährt ein, Stationsvorsteher Brandes ruft die
   Station aus, man steigt mit dem Koffer aus der dritten Klasse, liest den Brief des Großonkels und geht zur Straßenbahn. Sie lässt sich mit einer gehaltenen Taste überspringen,
   danach steht alles wie nach ihr. Man fährt zum Markt, bekommt von Hagedorn den Schlüssel und den Schuldbrief (1200 Mark), schließt auf, nimmt Lindners Taschenuhr an und
   repariert sie; im Deckel findet die Lupe das erste Zeichen. „Neues Spiel am Markt“ beginnt wie bisher ohne die Ankunft.
2. **Der Name Haberland.** Sechs Kunden kommen selbst in den Laden, jeder mit einem Gespräch und einer Uhr, in der ein Zeichen steckt: E. H., ein Tag, ein kleiner Turm. Das Notizbuch
   (N) hält sie fest. Im Kassenbuch auf dem Pult, das man blättert, steht an denselben Tagen „Nachts: … nach H.“, mit demselben Turm am Rand. H. kann Hagedorn sein, der Hirsch, die
   Hafnergasse; zwei Kunden wissen etwas, das nur zum Schloss passt. Wer es erschlossen hat, sagt es Hagedorn oder Lindner, und es wird einmal ausgesprochen.
3. **Über Land.** Stellmacher Grabow in Erlenried hat 22 Arme ohne Hände gedrechselt, Frau Achenbach am Vorwerk des Lindenhofs eine Welle aus einem Göpel verkauft: jeder weiß die Hälfte.
   Sie reden erst mit jemandem, der etwas bringt (die Marken `fahrt.erlenried` und `fahrt.lindenhof` oder irgendeine Fuhre, `fahrten.zahl`): Das Kapitel braucht die Fahrten.
4. **Linie 1** (bis an das Tor). Brandes sucht jemanden an die Kurbel (`schicht.frei`); die Schicht endet am Schloss (`schicht.schloss`). Verwalter Thiele lässt einen an die Turmuhr. Ihr
   Fehler ist ein Keil aus Lindenholz mit dem Zeichen.
5. **Das Schloss** (im Kern). Hinter der Bretterwand klopft jemand im Takt; dahinter sitzt der Großonkel mit gebrochenem Bein (Zwischensequenz 2). Sechs Dinge fehlen seiner Figurenuhr, jedes hat
   jemand, den man schon kennt.
6. **Das Stadtfest** (im Kern). Nachts bringt Lindner alles zum Rathaus, man baut die Uhr in der Kammer hinter der Nische ein, die Reihenfolge hat der Großonkel gesagt. Der Bürgermeister, der vor
   zwölf Jahren am lautesten gelacht hat, hört sie sich an. Um zwölf läuft sie (Zwischensequenz 3); die Stadt zahlt 1200 Mark, der Rest der Schuld ist getilgt, was man schon
   abgezahlt hatte, bekommt man zurück.

Kein Schritt hängt an einer Uhr, keiner verlangt eine Reihenfolge, die der Text nicht nennt, und was man zu früh erfährt, zählt. Raten von 20 Mark an Hagedorn sind freiwillig; jede
bringt ein Pfand zurück (Lupe, Fotografie, 10 Mark Zinsen, ein schwarzer Springer) und einen Satz mehr über die Donnerstage der beiden am Schachbrett.

### Der Rahmen

| Was | Wo |
| --- | --- |
| Kapitel, Notizbuch, Kassenbuch, Leute, Kunden im Laden, Zwischensequenzen im Takt | `game2_core/kapitel.rs`, ihre Daten gelesen in `erzaehlung.rs` |
| der Zug auf seinem Gleis (Lage, Tempo, Türen, Räder) | `game2_core/zug.rs` |
| Balken, Untertitel, Titel, Notizbuch, Kassenbuch, die Lupe | `src/zwischen.rs` |
| Zug, Koffer, Rauch und Dampf im Bild | `src/bild_zug.rs`, `src/stadtrauch.rs` |
| Texte, Orte, Zeichen, Kassenbuch, Zwischensequenzen | `content/spiel/geschichte/` (`kapitel.txt`, `kapitel_orte.jfs`, `k_*.txt`, `film_*.txt`, `zeichen.jfs`, `kassenbuch.*`) |
| Lokomotive, Abteilwagen, Koffer | `content/zug/` |
| die Bahnlinie durch die ganze Stadt | `content/welt/gleise.jfs` (vorher lag nur südlich des Bahnhofs ein Stück Gleis) |

- **Ein Kapitel ist ein Auftrag** der Geschichte (lib/game), dessen Schritte Marken und Zähler lesen. Ein Schritt ist erledigt, wenn seine Bedingung gilt, gleich in welcher Reihenfolge.
- **Alte Spielstände** (vor diesem Teil) laufen weiter: Wer Hagedorn und Lindner schon kennt, bekommt die passenden Marken, die Ankunft gilt als gesehen. Der neue Abschnitt `KAPI` des Spielstands und
  der Anteil an der Prüfsumme entstehen erst, wenn die Geschichte begonnen hat; die vier alten Zeilen von `--sums` sind deshalb unverändert.
- **Eine Zwischensequenz** ist eine Zeitleiste von lib/game (Kamera, Wege, Untertitel, Ereignisse); die Stadt lebt darin weiter, der Verkehr und die Leute weichen den Figuren aus. In jedem Takt
  geprüft: keine Figur in einer Wand, die Füße am Boden, die Kamera in keinem Haus, die Räder des Zugs auf der Schiene.
- **Ein Kunde** kommt von der Straße durch die Tür an die Theke, wartet, bis man mit ihm spricht, und geht wieder. Steht man ihm im Weg, sucht er sich einen Weg um einen herum; ist keiner frei, bittet er darum.
- **Ein Ort mit Namen ohne Punkt** (`nil` in `kapitel_orte.jfs`) heißt: gibt es noch nicht. Was an ihm steht, fehlt dann, und die Geschichte wartet dort. Wer ihn baut, setzt nur den Punkt ein.

```sh
build/win/game2.exe --test kapitel [--quick] [--welt build/game2-stadt]     # die Geschichte: im Nachbau und in der ganzen Stadt
build/win/game2.exe --test kapitel --nur-stadt --teil film                  # ein Teil der Stadt: orte, film, wege, kapitel1, besuch
build/win/game2.exe --test kapitel --nur-stadt --punkte "582.0,803.9"       # wie weit Hindernisse um einen Punkt weg sind
build/win/game2.exe --kapitel-text geschichte_lesen.md                      # alle Texte zum Lesen
build/win/game2.exe --kapitel-bilder DIR --blicke "NAME:ex,ey,ez,zx,zy,zz;.." --welt build/game2-stadt   # die Stadt von freien Punkten aus
build/win/game2.exe --bench --bench-teil stadt --ohne-geschichte            # die Messung in der Stadt ohne die Leute der Geschichte
build/win/game2.exe --kapitel 4                                              # ein neues Spiel beginnt am Markt in Kapitel 4 (2 bis 4), zum Ausprobieren
# in einem Skript: "cmd 17 N" stellt vor eine Person der Geschichte, "cmd 18 N" setzt einen Zustand, "cmd 19 N" stellt an die Orte der Fahrten (src/app.rs)
```

### Was das Schloss für die Geschichte braucht

Fünf Punkte in `kapitel_orte.jfs`, je Ort und Blick; mehr Code braucht es nicht, bis auf das Tuch und das Bild der Turmuhr. Gebaut ist alles aus der Tabelle; die
Punkte liegen in `content/spiel/schloss_orte.jfs` bereit (im Bezug des Schlosses). Seit der Geländewelle steht das Schloss in der Stadt; gesetzt werden sie mit dem Fest, denn mit
ihnen laufen auch die Kapitel 5 und 6 an, und deren Bilder fehlen noch.

| Ort | Was dort steht | Was man dort tut |
| --- | --- | --- |
| `schloss_tor` | Verwalter Thiele vor dem Tor, 2 m Platz für den Spieler vor ihm, in Sichtweite der Endhaltestelle | mit ihm sprechen; ist er einverstanden, steht das Tor offen |
| `schloss_hof` | der Hof mit weißem Kies (er steckte in Lottes Hufen), eine Droschke muss hinein und wenden können | hindurchgehen |
| Treppe im Turm | 112 Stufen; auf der neunzigsten ein Stuhl, daneben ein leerer Teller | hinaufgehen (etwa 20 m hoch, begehbar) |
| `turm_uhr` | die Uhrkammer, etwa 5 × 5 m, 3,5 m hoch: das Uhrwerk mit vier Rädern so groß wie ein Tisch, zwei Gewichte, ein Pendel; die Zeiger außen auf zehn nach vier, bis `turmuhr.heil` gesetzt ist, danach die Zeit | das Uhrwerk benutzen |
| `turm_wand` | eine Bretterwand neben dem Uhrwerk, sauber gefugt, mit einer Tür, die man nicht als Tür erkennt; offen, sobald `onkel.gefunden` steht | horchen und klopfen |
| `turm_werkstatt` | dahinter etwa 6 × 7 m, 3 m hoch. Der Punkt ist der Stuhl des Großonkels, sein Blick geht zur Tür, 5 m vor ihm. Vom Stuhl aus links: elf Figuren und ein Pferd unter einem Tuch (`tuch.ab` nimmt es fort); rechts das Fenster und eine Werkbank, vier Glocken, eine Kiste für das Bein, Suppenteller | Zwischensequenz 2, danach mit ihm sprechen und die sechs Dinge bringen |

Die Kamera der Sequenz 2 bewegt sich (vom Stuhl aus) zwischen 0,6 m links und 2,6 m rechts, bis 4,4 m vor ihm und in höchstens 1,8 m Höhe: Dort darf nichts Hohes stehen.

### Die Figurenuhr (für den Modellbau)

Über dem Portal des Rathauses, zum Markt hin: eine Nische 2,40 m breit und 1,90 m hoch, der Sims rund 5,5 m über dem Platz, dahinter eine Kammer. Darin ein Kranz auf einer Welle von
2,10 m, darüber ein Zifferblatt und der Spruch *Tempora labuntur* in Gold, so groß, dass man ihn vom Brunnen aus liest; vier Glocken, die kleinste wie ein Apfel. Bis zum Fest hängt ein Tuch davor.
Um zwölf gehen die Figuren aus Lindenholz, so hoch wie ein Kind (1,10 bis 1,25 m), bemalt, mit vergoldeten Hüten, rechts heraus, einmal herum und links hinein:

| Figur | Was sie tut |
| --- | --- |
| der Bäcker | verneigt sich als Erster und fällt dabei fast um |
| Bürgermeister Overbeck | setzt sich, steht auf, setzt sich wieder |
| Frau Wendt | dreht sich unter einem goldenen Hut |
| der Hirschwirt | hebt den Krug, dreimal, und trinkt |
| Lehrer Sommer | hebt den Zeigefinger |
| Brandes | hebt die Kelle, sieht auf die Uhr |
| Pfeiffer | läutet seine Schelle |
| Grabow | hobelt |
| Hagedorn | zieht einen Springer und zieht ihn zurück |
| Kutscher Lindner mit Lotte und der Droschke | Lotte nickt, er lüftet den Hut |
| Liesel mit dem Reifen, 1,21 m, mit Schleife | kommt als Letzte heraus und ist als Erste wieder drin |

Sie hört auf die Ereignisse `uhr.zwoelf` (zwölf Schläge, ein Umlauf, 32 s) und `uhr.halt`. Außerdem fehlen der dritten Sequenz noch ihre Bilder zu `gelaechter`, `abend` und
`feuerwerk`: Bis dahin läuft sie mit Leuten, Kamera und Text vor dem Rathaus am hellen Tag.

### Geprüft

- **Die Gruppe `kapitel`** (12303 Prüfungen, 67 s; `--ganz` spielt mehr zufällige Spieler): der Inhalt ohne Befund von lib/game; die Geschichte im Nachbau von der Ankunft bis nach
  dem Fest gespielt, mit einem Spielstand je Kapitel, der neu geladen gleich weiterläuft; sechs (mit `--ganz` 24) Spieler, die tun, was ihnen einfällt, kommen alle ans Ende; Spielstände von vorher.
  Die Fahrten, die Schicht und die Orte des Schlosses setzt dabei die Prüfung.
- **In der ganzen Stadt**: jeder Ort und jede Person gegen die gebackene Stadt; die Ankunft Takt für Takt (3447 Takte, der nächste Passant 7,1 m von der Kamera und 0,6 m von einer Figur); die Wege zu Fuß
  zwischen den Leuten; Kapitel 1 allein durch Eingaben gespielt (6 bis 7 Minuten mit einem Spieler, der nichts liest); zwei Kunden, die hereinkommen, auch um einen Spieler herum, der im Weg steht.
- `game2 --check` mit dem Viertel ohne Befund, dazu in der Stadt `spiel`, `speichern`, `welt`, `reparatur`, `klang`, `leben`, `passanten`, `verkehr`, `munster`; die Fensterskripte unter Windows und Linux; `geschichte/ankunft.uis`
  und `anfang.uis` von Hand (Windows).
- **Prüfsummen** (`--sums --welt build/game2-stadt`, Windows und Linux gleich): die vier Zeilen wie vorher, neu `kapitel=28cde248cd63979b`. `modeltool --checksum` unverändert.
- **Modelle**: Lokomotive (34564 Dreiecke), Abteilwagen (29984), Koffer (1912) bestehen die Passung ohne Befund (`apps/modeltool/tests/zug_*.uis`).

### Was es kostet

`game2 --bench --bench-teil stadt --nur gehen` (RTX 2070 SUPER, 1920 × 1080, Median; drei Runden abwechselnd, unter der Last anderer Sitzungen; hier je die ruhigste). „Ohne“ ist derselbe Bau mit
`--ohne-geschichte`, „vorher“ der Bau von `a62d5a72f`.

| ms | mit der Geschichte | ohne | vorher |
| --- | --- | --- | --- |
| CPU je Bild | 1,94 | 1,95 | 1,95 |
| davon der Takt | 0,36 | 0,34 | 0,35 |
| GPU je Bild | 6,36 | 6,39 | 6,33 |

Der Unterschied liegt unter dem, was die Läufe untereinander streuen.

### Nicht gebaut

- Kapitel 4 endet im Fenster nach der Schicht vor dem Tor des Schlosses: Seine fünf Punkte sind noch nicht gesetzt (oben). Die Figurenuhr ist als Modell gebaut, hängt aber noch nicht im
  Rathaus; in der dritten Sequenz fehlen Uhr, Abendlicht, Gelächter und Feuerwerk im Bild und im Ton.
- Während der Sequenz am Rathaus stehen die Leute, die in ihr vorkommen, nicht zugleich an ihrem Platz, aber Hagedorn und Lindner (Figuren aus Welle 4) stehen weiter vor der Werkstatt und am Brunnen.
- Die Flügel des Rathausportals sind gebacken und zu: Die Kammer hinter der Nische benutzt man vor ihm. Der Koffer verschwindet, wenn die Werkstatt aufgeschlossen ist.
- Wie lange ein Mensch braucht, ist nicht gemessen. Der Spieler der Prüfung, der nichts liest und zwischen den Leuten versetzt wird, braucht gut 8 Minuten; dazu kommen das Lesen (7200 Wörter),
  die Wege, das Basteln an sieben Uhren, die Fuhren und die Schicht.

## Welle 5, Teil 2: Botengänge, Fahrgäste und die Schicht auf der Straßenbahn (Stand 22.12.2026)

Drei Arten Arbeit außerhalb der Werkstatt, jede von Anfang bis Ende spielbar, in der ganzen Stadt mit ihren Leuten, dem Verkehr und der Bahn. Sie öffnen mit den
Marken der Geschichte: `fahrten.frei` am Ende von Kapitel 1, `schicht.frei` bei Brandes in Kapitel 4. Zum Ausprobieren: `--kapitel 2` und `--kapitel 4`.

### Botengänge

Neben der Tür der Werkstatt steht die Tafel „Botengänge und Fuhren“. An ihr hängen drei Zettel für die Stadt und einer über Land, aus einer gesäten Reihenfolge von
18 Botengängen; keiner kommt wieder, bevor 14 andere dran waren (`content/spiel/fahrten_orte.jfs`). Man nimmt einen Zettel, holt die Ware (Sack, Korb, Kiste, Uhr
im Kasten), bringt sie, und an beiden Enden steht jemand und sagt zwei oder drei Sätze dazu (`content/spiel/geschichte/fahrten.txt`).

- **Zu Fuß** liegt die Ware in den Händen. Wer trägt, geht, er rennt und springt nicht und setzt sich nicht ans Werk. **Im Wagen** steht sie links auf der
  Rückbank; man stellt sie von der Seite hinein und nimmt sie dort wieder heraus.
- **Über Land** geht es nach Erlenried und zum „Vorwerk des Guts Lindenhof“. Das Gut selbst ist im Plan nur ein Feld: Das Vorwerk ist ein Hof in Erlenried
  gegenüber dem Dorfplatz, bis es das Gut gibt.
- Zwischen dem Stadtrand und Erlenried hat die gebackene Stadt keine Zelle. Dort lag bis zur Geländewelle ein eigenes Modell (Kiesband, Bankette,
  Wiesen, Telegrafenstangen, Apfelbäume); seitdem gehört die Straße zum [Tal](#geländewelle-das-tal-um-die-stadt-stand-23122026). Der Verkehr
  fährt bis zum Dorfplatz und wendet dort.
- Lohn: 3 bis 5,50 Mark in der Stadt, 9 bis 13,50 über Land. Es gibt keine Uhr, die mitläuft, und keinen Abzug.

### Fahrgäste

Solange der Spieler im Wagen sitzt und nichts gefahren wird, hebt ab und zu jemand am Straßenrand den Arm (27 Halte vor Läden). Man hält daneben; der Gast geht zur
Wagentür auf der Gehwegseite, sie öffnet sich, er setzt sich auf die Rückbank und nennt sein Ziel. Steht dort etwas, bittet er, ein Stück weiter zu fahren. Am Ziel
steigt er aus, zahlt und geht zur Ladentür. Solange die Tür offen ist, hält die Handbremse.

- Der Fahrpreis folgt dem Weg (1,50 bis 4 Mark), dazu bis zu einer Mark Trinkgeld. Hartes Bremsen, der Bordstein und schnelle Bögen summieren sich zu einer
  „Unruhe“; gezeigt wird sie nicht, der Gast sagt, was er davon hält („Sachte, bitte.“).

### Der Weg

- **Der Stadtplan** (M, Pad: Zurück): der Plan von 1912 als gefaltetes Blatt, aus denselben Straßen wie die Stadt (`tools/karte.py` →
  `content/spiel/stadtplan.jfs`), mit der eigenen Stelle und dem Ziel.
- **Der Hinweis** (`game2_core/wegweiser.rs`): im Wagen steht die Straße, in der man ist, und davor ein Satz wie „Die nächste links, Mühlgasse.“ Sitzt ein Gast im Wagen,
  sagt er ihn und zeigt in die Richtung.

### Die Schicht

Am Bahnhof und am Schloß steht der Fahrmeister. Er bietet eine ganze Runde an (2 348 m, 14 Halte, etwa 13½ Minuten) oder den halben Weg. Das Bild wird kurz dunkel, dann
steht der Spieler auf dem vorderen Perron. Steht noch jemand auf dem Gleis, wartet das Spiel bei hellem Bild, höchstens 12 s, und die Leute gehen herunter (`platz_absicht`); dauert es
länger als eine Sekunde, sagt eine Zeile, worauf man wartet. (Bis zum 23.12.2026 wartete es im Dunkeln, bis zu 25 s, denn schon wer dicht am Bordstein stand, galt als im Weg.)

| | Tasten | Pad |
| --- | --- | --- |
| Kurbel eine Stufe weiter (löst zuerst die Bremse) | W | rechter Trigger |
| Kurbel zurück, dann Bremse anziehen | S | linker Trigger |
| schnell bremsen | Leertaste | B |
| Gitter öffnen und schließen, Stange umlegen, abrechnen | E | A |
| Glocke | H | Y |
| den Wagen dem Wagenführer zurückgeben | V | |

- **Die Hände liegen auf den Kurbeln** (`content/fahrzeuge/hebel.jfs`, `griffe.jfs`; Posen je 20 Grad, dazwischen gemischt, von `modeltool --pruefen` geprüft); die
  Kurbeln drehen sich mit Stufe und Bremse. Der Fahrplanführer hält sie wie bisher.
- **An der Haltestelle** gilt ein Halt bis 4 m neben dem Schild. Mit offenen Gittern steigen die Leute aus und ein, einer nach dem anderen durch die beiden Gitter der offenen
  Seite; wer mitfährt, sitzt auf den Bänken. Es sind die 450 der Stadt: 2 bis 5 von ihnen, die gerade weitab zu Hause sind, warten an den nächsten Haltestellen
  (`game2_core/fahrgaeste.rs`). Am Ende der Linie steigen alle aus.
- **Am Ende der Linie** geht der Spieler durch den Wagen und schwenkt die Stange herum, wie es der Wagenführer tut.
- **Eine Hilfe** hält den Wagen vor allem, was auf den Schienen steht, und vor dem Ende der Schienen und bremst, wenn man viel zu schnell in einen Bogen fährt. Mit
  dieser Bahn lässt sich niemand überfahren.
- **Der Lohn**: 8 bis 12 Mark die Runde, die Hälfte für den halben Weg, nach Pünktlichkeit und ruhigem Fahren. Beides sagt der Fahrmeister in Worten.
- **Wer nichts tut**, hört nach 55 s, dass die Leute auf ihre Uhren sehen; nach 150 s übernimmt der Wagenführer. V gibt den Wagen gleich ab, ohne Lohn. Der Verkehr
  geht in jedem Fall weiter.
- **Die Kamera** steht hinter und über dem Dach, damit die Schienen voraus immer zu sehen sind; wer sich umsieht, kommt herunter auf die Höhe des Perrons.

### Wo was steht

| Datei | Inhalt |
| --- | --- |
| `game2_core/fahrten.rs`, `griffe.rs`, `landstrasse.rs` | die Botengänge, die Leute an ihren Enden, die Posen der Hände, der Boden der Landstraße |
| `game2_core/taxi.rs`, `wegweiser.rs` | Fahrgäste; der Weg über das Netz und die Sätze |
| `game2_core/schicht.rs`, `fahrgaeste.rs` | die Schicht; die Leute an den Gittern |
| `src/bild_fahrten.rs`, `fahrten_hud.rs`, `stadtplan.rs` | das Bild, die Zeilen im Bild, der Plan |
| `src/t_fahrten.rs`, `t_schicht.rs`, `t_tag.rs`, `bilder_fahrten.rs` | die Prüfungen mit einem Spieler aus Regeln, die Bilder |

Für die Geschichte: die Zähler `fahrten.zahl`, `taxi.zahl`, `schicht.zahl` und die Marken `fahrt.erlenried`, `fahrt.lindenhof`, `schicht.schloss`. Der Zustand steht im Spielstand
in einem eigenen Abschnitt (`FAHR`) und zählt erst in der Prüfsumme, wenn der erste Zettel genommen, der erste Gast gefahren oder die erste Schicht begonnen ist.

```sh
python apps/game2/tools/welt.py --stadt --release --ohne-bau --modelle waren,bahn   # nur diese Modelle in die gebackene Stadt
build/win/game2.exe --test fahrten --welt build/game2-stadt [--nur orte,fuss,wagen,land,taxi,schicht,tag]
build/win/game2.exe --fahrten-bilder DIR --welt build/game2-stadt [--nur land,tafel,sack,korb,kiste,uhr,wagen,taxi,plan,schicht]
build/win/game2.exe --script apps/game2/tests/stadt/fahrten.uis --welt build/game2-stadt        # ein Botengang und der Anfang einer Schicht im Fenster (ohne sichtbares Fenster)
```

### Geprüft (22.12.2026)

- **Botengänge, Fahrgäste, Schicht**, jede von Anfang bis Ende über die Eingabe des Kerns (`--test fahrten`, ein Spieler aus Regeln): Brot zu Fuß in 2:49 min, Mehl
  im Wagen, ein Korb nach Erlenried, drei Gäste, eine Runde in 13 min 33 s (0,52 m neben dem Schild, längster Halt 30 s, höchstens 8 Fahrgäste, 0 s zu spät), eine
  halbe Schicht vom Schloß, unterwegs abgegeben. Gespeichert und geladen mitten in jeder: derselbe Zustand. Im Wagen ändert sich dabei das letzte Bit seiner Drehung (sie
  wird beim Aufstellen neu normiert), und die Federn setzen sich neu; zu Fuß und am Fahrschalter geht es Bit für Bit gleich weiter.
- **Ein ganzer Tag** mit allem nacheinander, dazu die Leute, der Verkehr und die Bahn: 99 Minuten Spielzeit (der Spieler aus Regeln überholt nie und fährt hinter jedem
  Karren her). Niemand bleibt hängen, das Geld ist die Summe der Löhne, nichts bleibt liegen. Sieben Fahrzeuge standen länger als eine Minute, das längste 191 s: am Markt mit
  Nachrang, hinter dem geparkten Wagen des Spielers und vor dem Gleis, wenn die Bahn kommt. Die Prüfung des Verkehrs erlaubt 240 s.
- **Im Fenster**: `tests/stadt/fahrten.uis` spielt einen Botengang ganz und die ersten Schritte einer Schicht mit den Tasten. Die Reihe lässt es aus (es braucht die ganze Stadt).
- **Prüfsumme**: `--sums` hat eine Zeile mehr, `fahrten=da3ae38519d68e85` (Brot zu Fuß und eine Schicht bis zur zweiten Haltestelle). Die vier Zeilen davor sind unverändert.

Dabei gefunden und behoben: Leute standen für immer neben dem Wagen, statt einzusteigen; der Fahrplanführer kam nach einer Übergabe 35 bis 50 cm vor dem Schild nicht mehr
los; die Haltestangen im Wagen drehten sich mit der Stange auf dem Dach (schon vorher so).

### Offen

- Das Gut Lindenhof, das Schloß, die Post und die Schule stehen nicht in der Stadt; die Botengänge meiden sie.
- Der Spieler ist beim Fahren der Bahn nur zu sehen, wenn man sich umsieht: Die Kamera hält die Schienen frei. Die andere Möglichkeit wäre ein Platz im Wagen hinter ihm.
- Mit einem Pad ist nichts davon von Hand gespielt.

## Welle 5 Teil 2: Schloss Hohenkalm, Gut Lindenhof, die Figurenuhr (Stand 22.12.2026)

Das Schloss, sein Turm mit der geheimen Werkstatt und das Gut stehen als Modelle fertig und begehbar da, dazu die große Figurenuhr des
Rathauses mit beweglichen Teilen. Schloss und Gut liegen auf Höhen (+20 und +23 m), die erst das Gelände brachte. Sie standen darum zuerst als
kleine Welten je auf einem Ersatzhügel; seit der Welle „Gelände" stehen sie in den Zellen der Stadt, und `welt.py --stadt` backt sie mit.

```sh
python build_rs.py app modeltool --target win --release
python apps/game2/tools/welt.py --stadt --release                                  # die ganze Stadt mit beiden
python apps/game2/tools/welt.py --stadt --release --nur "2,-4;3,-4;2,-3;3,-3"      # nur das Schloss, nach build/game2-auswahl (das Gut: "-7,-6")
build/win/game2.exe --test schloss --welt build/game2-stadt
build/win/game2.exe --schloss-bilder DIR --welt build/game2-stadt [--nur innenhof,werkstatt] [--zeiten morgen,abend] [--stand auf|zu|fest]
build/win/game2.exe --schloss-bilder DIR --welt build/game2-stadt --gut     # DIR muss es schon geben
build/win/game2.exe --schloss-bilder DIR --welt … --eye X,Y,Z --ziel X,Y,Z  # ein eigener Blick im Bezug des Schlosses
```

### Das Schloss

Der Bezug ist ein eigener: y = 0 ist der Innenhof, der Vorhof liegt 6 m tiefer, Mauern und Fels reichen 8 m unter den Hof. Alle Maße der äußeren
Form stehen in `schloss_masse.jfs`; am 22.12.2026 anhand von Bildern abgenommen.

- **Gewachsen, nicht entworfen**: ein runder Bergfried (30 m bis zur Traufe, Bruchstein in unregelmäßigen Lagen, behauen nur Ecken, Öffnungen und
  Kanten, später eine geschweifte Schieferhaube und vier Zifferblätter), daneben der schmale Hohe Bau, im Norden der Renaissanceflügel mit
  Treppengiebeln, Zwerchhäusern und Treppenturm, im Osten der schlichte Barockflügel, im Süden Ringmauer und Torhaus. Der Innenhof misst
  etwa 25 × 25 m und hat weißen Kies.
- **Der Aufgang**: eine Fahrrampe mit einer Kehre, 4,4 m breit, und eine Freitreppe mit 36 Stufen und Absatz, beide zwischen Brüstungen.
  Für die Füße ist eine Brüstung eine glatte, unsichtbare Wand bis 1,8 m (an der Treppe 2,4 m): Man fällt nicht aus Versehen 6 m tief.
- **Der Turm**: 112 Stufen; auf der 90. in einer Nische der Stuhl mit dem leeren Teller; oben die Uhrkammer mit dem Uhrwerk (vier große Räder, zwei
  Gewichte, Pendel). Hinter der Bretterwand liegt auf demselben Boden, unter dem Dach des Hohen Baus, die **Werkstatt**: der Stuhl mit Blick zur
  Tür, links elf Figuren und das Pferd unter dem Tuch, rechts Fenster und Werkbank, die vier Glocken, die Kiste für das Bein. Beides in den Bergfried zu
  legen hätte ihn 15 m dick gemacht.
- **Das Zimmer des Verwalters** neben dem Tor. Die Halle des Renaissanceflügels ist nicht gebaut; sein Portal ist zu.

**Was sich bewegt**, liegt in einem eigenen Modell (`schloss_teile.jfs`; ein Knoten heißt `NAME|Punkt|Achse`) und folgt den Zeichen der Geschichte;
einen eigenen Spielstand braucht es nicht:

| Zeichen | Was geschieht |
| --- | --- |
| `thiele.auftrag` | die Torflügel gehen auf |
| `turmuhr.pendel` | das Pendel schwingt zweimal und bleibt hängen |
| `turmuhr.heil` | der Keil ist fort, Räder, Pendel und die Zeiger draußen gehen; vorher stehen sie auf zehn nach vier |
| `onkel.gefunden` | die Tür in der Bretterwand steht offen |
| `tuch.ab` | das Tuch über den Figuren ist fort |

Die Orte der Geschichte mit Blickrichtung stehen in `content/spiel/schloss_orte.jfs` (`schloss_tor`, `schloss_hof`, `turm_uhr`, `turm_wand`, `turm_werkstatt`,
dazu Zimmer, Stufe 90, Turmtür, Treppe, Vorhof, Portal), im Bezug des Schlosses.

### Gut Lindenhof

`gut.jfs`: ein Gutshaus mit Mittelgiebel und grünen Läden, Scheune, Stall, Remise und Taubenhaus um einen Hof von 60 × 60 m, in der Mitte die Linde mit
einer Bank rundum; Mauer, Tor mit dem Namen, gepflasterte Fahrt, Brunnen, Trog, Misthaufen, Wagen, hinten der Garten. Die Häuser sind nicht begehbar.

### Die Figurenuhr

`figurenuhr.jfs`: das Gehäuse aus Sandstein mit der Nische von 2,40 × 1,90 m (Sims auf 5,5 m), der Spruch *Tempora labuntur* in Gold, das Zifferblatt und vier Glocken
unter einem Schieferdach. Auf dem Kranz stehen Bäcker, Overbeck, Frau Wendt, der Hirschwirt, Lehrer Sommer, Brandes, Pfeiffer, Grabow, Hagedorn, Lindner mit Lotte und
Droschke und Liesel mit dem Reifen. Kranz, Figuren, Köpfe, Arme, Zeiger, Hämmer und das Tuch sind eigene Teile mit Drehpunkt;
`GESTEN` nennt je Figur, welches Glied sich wie weit dreht, `VORN`, wie nah an der Mitte das geht (`--param geste=1` zeigt es; der Bäcker stieße sonst an Pfeiler und Vorhang). **Es fehlt** der Ablauf selbst (`uhr.zwoelf`,
32 s, die Gesten) und der Einbau: Sie ersetzt am Rathaus die mittleren Fenster beider Obergeschosse, `schnitt()` nennt die Öffnung. Der Kranz ist starr; dass
Liesel als Letzte kommt und als Erste geht, kann er nicht.

### Was dafür neu ist

- **modeltool**: die Texturen `rubble` (Bruchstein) und `gravel` (heller Kies); `--boden Y[,Y]` sagt dem Backen, auf welchen Höhen man geht (sonst gelten 0 und die Tiefe der
  Stadt); die Prüfung der kahlen Wände kennt den Boden eines Hangs. Das Gelände braucht beides.
- **`turm.aufrecht(profil, weg)`** in `schloss_turm.jfs`: ein Profil entlang eines steigenden Wegs mit Biegung, dessen Querschnitte senkrecht bleiben. `geom.sweep` dreht
  sie nach einer Kehre um seine Achse, die Rampe lag damit 13° schief.
- **`schloss_gruen.jfs`**: geschnittene Hecken und Buchskugeln mit Laub.

### Geprüft

- **`game2 --test schloss`** mit beiden Welten: 59 Prüfungen. Gespielt wird allein über die Eingabe des Kerns: von der Haltestelle über die Freitreppe ans Tor (23 s im
  Laufschritt), die 112 Stufen hinauf (24 s), durch die Tür in der Bretterwand in die Werkstatt und zurück bis zur Haltestelle (58 s); das Auto des Onkels die Rampe hinauf,
  im Hof herum und hinunter (113 s, höchstens 2,4 m neben der Linie); 408 Läufe mit Sprung über jede Kante, keiner fällt tief; am Gut mit dem Auto hinein, um die
  Linde und hinaus (67 s). Prüfsumme ohne gebackene Welt `schloss=9fa026d03821427b`, auch in `--sums`; unter Windows und Linux gleich, ebenso alle Zahlen hier.
- **Passung** ohne Befund: das ganze Schloss (23.776 Stücke, 895.584 Dreiecke, 427.140 nahe Paare), jedes Teil allein, das Gut (6457 Stücke), die Figurenuhr in Ruhe und in 21 Stellungen des Kranzes, jede Figur vorn am
  Ende ihrer Geste. Drei davon bleiben als Skripte in `apps/modeltool/tests` (`schloss_passung`, `gut_passung`, `figurenuhr_passung`). `--waende`: 0 Befunde für beide Orte.
- **Die Prüfung der kahlen Wände** kennt jetzt Boden in verschiedener Höhe. Die erste Fassung hielt jede Wand für verdeckt, über der Boden liegt, und die Dachrinnen heißen in den
  Regeln wie die Straßenrinne: In der Stadtzelle −1,−1 sah sie (mit `seite 1`) 2693 statt 4032 m². Jetzt ist eine Stelle nur verdeckt, wenn unter dem Blick kein Boden liegt, sondern allein
  darüber. Ohne die Rinnen in den Regeln stimmen alte und neue Fassung überein (je 225 Befunde, 2701 m²); mit ihnen sind es 230 statt 315, weil die alte auch Wände an Höfen zählte, über denen
  nur eine Dachrinne liegt. Drei Prüfungen in `modeltool --test stadt` halten das fest.
- **Kosten** (RTX 2070 SUPER, 1920 × 1080, GPU je Bild, Median aus 240 Bildern, ohne Leute und Verkehr, zwei Durchgänge; andere Sitzungen
  rechneten mit, davon sichtbar gestörte Messungen fehlen hier: einmal 69 ms im Innenhof, 8 ms in der Werkstatt, sechsmal 8 bis 33 ms am Markt):

| Blick | Morgen | Abend |
| --- | --- | --- |
| Innenhof, drei Richtungen | 3,9 bis 5,0 ms | 3,4 bis 4,7 ms |
| Vorhof, Park | 3,6 bis 4,8 ms | 3,8 bis 4,7 ms |
| Werkstatt | 4,1 ms | 4,0 bis 5,2 ms |
| Markt der Stadt, vier Richtungen, zum Vergleich | 4,9 bis 5,6 ms | 5,4 bis 6,9 ms |

- **Der Gang durch die Stadt** (`--bench --bench-teil stadt --nur gehen`, abwechselnd mit dem Stand davor, Median je Lauf): GPU 6,2 bis 7,4 ms davor (sieben Läufe), 6,2 bis 7,2 ms
  jetzt (fünf). CPU in den ruhigeren Läufen 2,4 / 2,4 / 2,5 / 2,6 / 2,6 ms davor, 2,5 / 2,5 ms jetzt; fünf Läufe, in denen andere Sitzungen die CPU belegten (2,8 bis 4,2 ms, beide Stände), sagen dazu nichts.
- **Nicht geprüft**: das Schloss zusammen mit Leuten, Verkehr und Straßenbahn; das geht erst, wenn es in der Stadt liegt.

### Offen

- `kapitel_orte.jfs` auf die Orte aus `schloss_orte.jfs` zeigen lassen; der Film muss `tuch.ab` setzen.
- Der Ablauf der Figurenuhr und ihr Einbau ins Rathaus; die Halle des Renaissanceflügels.
- Kies und Rasen der Stadt wiederholen sich auf großen Flächen sichtbar (Vorhof, Hof des Guts). Das sind die Texturen der Stadt, hier nicht geändert.
- Eine Figur, die in der Luft gegen eine geneigte überhängende Kante gedrückt wird, gleitet an ihr entlang, statt zu fallen (`lib/physics`). Die glatten Wände der Brüstungen
  umgehen das; der Fehler selbst ist nicht behoben.

## Gelände für die ganze Stadt: das Fundament (Stand 22.12.2026)

Die Stadt ist auf dem flachen Plan entworfen: y = 0 ist der Gehweg, die Fahrbahn liegt 15 cm tiefer. Das bleibt so. **Höhe in der Welt = Höhe
über dem flachen Plan + `hoehe(x, z)`.** Beim Bauen kommt das Gelände an einer einzigen Stelle dazu, beim Spielen aus derselben Zahlenreihe.

| Datei | Inhalt |
|---|---|
| `content/stadt/hoehenpunkte.jfs` | die freigegebenen Höhen (S38), von Hand: 89 Punkte, der ebene Markt, der Fluss, Straßen mit gegebener Höhe (`steigungen`), die Bahnlinie, ebene Flächen (`eben`), die vier Raster |
| `tools/gelaende.py`, `src/hoehenbau.rs` | rechnen daraus und aus dem Plan die Raster, in 4 Sekunden, auf jedem System dieselbe Datei; `--pruefen`, `--bild ORDNER` (Karten mit Höhenlinien) |
| `content/stadt/gelaende_daten.jfs` | das Ergebnis: Tal alle 8 m in cm, Stadt, Erlenried und Gut Lindenhof alle 4 m in mm; Spiegel des Flusses, Höhe der Bahnlinie, ihre Tunnel |
| `content/stadt/gelaende.jfs` | die Höhen für die Skripte: `hoehe`, `ausschnitt`, `bahnhoehen`, `spiegel` |
| `game2_core/gelaende.rs` | die Höhen für das Spiel: `Gelaende::eingebaut()`, `hoehe`, `neigung`, `wasser`, `bahn`, `tunnel` |

**So entsteht das Raster.** Durch die Punkte läuft eine glatte Fläche (Thin-Plate-Spline). In sie sind das Flussbett außerhalb der Stadt und die
Einschnitte und Dämme der Bahn geschnitten; wo der Boden mehr als 4,5 m über den Gleisen liegt, bleibt er stehen, dort ist ein Tunnel.
Dann gibt der Boden so wenig wie möglich nach, bis jede Straße quer waagrecht liegt (beide Gehwege gleich hoch) und längs keine Buckel hat
(ausgerundet auf 60 m). In den ebenen Flächen stimmt die Höhe genau, an ihren Rändern treffen sich die Raster.

| gemessen | |
|---|---|
| Markt, Bahnhof, Schloss, Vorhof, Gut, Dorfplatz | genau auf ihrer Höhe |
| Straßenbahn, steilste 12 m | 5,7 % (freigegeben 5,8 %) |
| Straßen | Schloßstraße 5,7 %, alle anderen unter 4,6 %; quer höchstens 4 cm auf 11 m |
| 919 Häuser, Gefälle entlang der Front | im Median 7 cm, 95 % unter 33 cm, höchstens 57 cm |
| 890 Parzellen, Gefälle über die ganze | im Median 38 cm, 95 % unter 1,2 m, höchstens 3,1 m |
| Fluss | Spiegel −9,4 m an der Alten Brücke, 3,6 m unter dem Ufer |
| Bahn | Tunnel nördlich von z −412 und südlich von z 984 |

**Der Boden ist die Fläche der Dreiecke des Rasters.** `modeltool` schneidet, was sich anlegt, an genau diesen Dreiecken (`geom.terrain`, `t.drape`,
[GEOM.md](GEOM.md#höhenfelder-game2-welle-1c)). Darum stimmen Bild, Kollision und `hoehe()` überein, ohne Spalt und ohne Schweben.

**Beim Bauen** bekommt jede Zelle mit ihrem Auftrag ihren Ausschnitt des Rasters (`planen.jfs`, `a.hoehen`). `stadt_auftrag.setze()` legt damit Boden,
Kanten und Schienen an (`GELEGT`), lässt Fahrdraht und Höfe Punkt für Punkt folgen (`GEFOLGT`) und hebt alles andere als Ganzes auf die Höhe
seines Orts. Ändert sich ein Hügel, bauen nur die Zellen neu, unter denen er liegt. `modeltool stadt.jfs` baut auf dem Gelände,
`--param gelaende=0` flach zum Vergleich.

**Auf dem Fundament bauten die drei Teile dieser Welle**: Häuser, Höfe, Ufer, Schloss und Gut
([die Stadt am Hang gebaut](#gelände-die-stadt-am-hang-gebaut-stand-23122026)); Verkehr, Straßenbahn und Leute
([was sich in der Stadt bewegt](#gelände-was-sich-in-der-stadt-bewegt-stand-23122026)); das Tal ringsum mit seinen Wäldern und den Tunneln
([das Tal um die Stadt](#geländewelle-das-tal-um-die-stadt-stand-23122026)).

**Höhen ändern**: `hoehenpunkte.jfs`, dann `gelaende.py --release`, `welt.py --stadt --release`, `wege.py --release`. In GameCAD lassen sie sich noch nicht
bearbeiten; das kommt als eigener Schritt (GC5).

## Militär-Welle 2: die Waffen des Spielers (Stand 21.12.2026)

Der Wunsch des Nutzers: Der Spieler bekommt zu Fuß eine Inventarleiste und seine Waffen, im Stil der Panzer. Dieser Teil der Welle (`claude/mil2-waffen`)
baut Tragen, Zielen, Schießen und Nachladen der neun Modelle der [Militär-Welle 1](#militär-welle-1-die-waffen-des-spielers-stand-18122026); die Haltung
(Ducken, Liegen) und der Soldat sind der Teil der Schwester (`claude/mil2-soldat`). Alles gilt nur auf dem Übungsplatz: In der Stadt gibt es keine Waffe, und
ihre Tasten tun, was sie taten (`--sums` unverändert).

| Taste zu Fuß | | Pad |
| --- | --- | --- |
| 1, 2, 3 | Hauptwaffe, Zweitwaffe, leere Hände; erst geht die eine weg, dann kommt die andere (0,35 s und 0,05 s je kg) | |
| Mausrad | die nächste Waffe; beim Zielen das nächste Visier (die G36 hat Zielfernrohr und Rotpunkt) | Y |
| linke Maustaste | Feuer: Einzelfeuer einmal je Druck, Dauerfeuer, solange sie gehalten wird; leer klickt es | rechter Trigger |
| rechte Maustaste | zielen, gehalten: das Auge geht an das Visier (0,15 s und 0,02 s je kg) | linker Trigger |
| R | mit einer Waffe in der Hand: nachladen; mit leeren Händen wie bisher: alle wieder an ihren Platz | X: nur nachladen |
| B | die nächste Feuerart (gesichert, Einzelfeuer, Dauerfeuer, wie die Datei sagt) | |
| F1, F3 | aus dem Auge, über die Schulter | |

**Die Leiste** (`src/handwaffe_hud.rs`) steht unten in der Mitte, im Stil der Fahrzeuge: drei Fächer mit Taste, Name, Schuss in der Waffe / am Mann und Feuerart; das
gewählte hell, darunter grün, wie weit die Waffe oben ist, orange, wie weit das Nachladen. Darüber eine Zeile mit den Tasten. Von der Hüfte ein Kreuz, dessen Lücke die
Streuung des nächsten Schusses ist; durch ein Rotpunktvisier der Punkt; durch ein vergrößerndes Visier (G28 sechsfach, G36 dreifach, Panzerfaust 2,5-fach) dessen
rundes Bild mit Absehen über dem ganzen Fenster, die Welt dahinter mit dem geteilten Blickfeld.

**Sicht.** Mit einer Waffe in der Hand ist die Kamera das Auge (`Spiel::ich_sicht`, `kamera.rs`): Zielen braucht das Auge am Visier, und eine Waffe, die man
aus 30 cm sieht, ist das Bild. Mit leeren Händen bleibt die Kamera über der Schulter wie bisher, denn dort sieht man sich, die Fahrzeuge und wo man
einsteigt. Wer lieber über die Schulter spielt, nimmt F3: Die Figur trägt die Waffe dann an der rechten Hand (vorerst schlicht dort, der Soldat und sein
Griff kommen von der Schwester), ein Kreuz in der Mitte zeigt, wohin es geht, und die Kugel fliegt vom Kopf zu dem, worauf die Mitte des Bildes zeigt; die
rechte Taste bringt die Waffe trotzdem ans Auge. Beim Wechsel zieht sich die Kamera aus dem Kopf zurück, wie sie es vor Wänden tut. Der Körper sieht mit der
Waffe in Blickrichtung, gehen geht dann seitwärts.

**Das Bild** (`src/bild_handwaffe.rs`): Aus dem Auge ist die Waffe das Viewmodel von `render3d` (G7f: eigene Linse, vor der Welt gezeichnet, also nie in einer
Wand, ohne Schatten), mit demselben Blickfeld wie die Welt, damit Mündungsfeuer und Hülsen dort in der Welt entstehen, wo man die Mündung und das
Auswurffenster sieht. Nicht gezielt sitzt der Griff bei `HALTEN`, gezielt das Auge des Visiers auf dem Auge; dazu schwankt sie mit den Schritten, bleibt
bei einer Drehung zurück, geht beim Ziehen nach unten weg, kippt beim Nachladen zum Auge und springt mit jedem Schuss zurück. Die Gruppen bewegen sich, wie
`Schuetze::gelenke` sagt: der Verschluss mit jedem Schuss (leer bleibt er hinten, der Fang oben), Abzug, Sicherung nach der Feuerart, das Magazin heraus
und weg, ein volles hinein, der Ladehebel nur, wenn sie leer war; beim MG5 Deckel auf, der alte Gurt weg, der neue hinein, Deckel zu, und der Gurt rückt je
Schuss eine Teilung; beim HK69A1 klappt das Visier zum Zielen auf. Das Fenster des Rotpunktvisiers ist Glas, das das Viewmodel nicht mischen kann: Dort
bleibt sein Rahmen offen. Hülsen fliegen aus dem Auswurf, drehen sich, springen auf und liegen 25 s (höchstens 60). Mündungsfeuer ist `Effect::Shot` in der
Größe des Kalibers, ohne Rauch durch das Zielfernrohr. Einschläge der Kugeln: am Boden und an Stämmen Splitter und Staub (`Effect::Chip`, an Stämmen in der
Farbe der Rinde), auf Panzerung ein paar Funken wie bei den Maschinengewehren der Fahrzeuge (`Vorfall::mass` unter 12 mm).

**Die Regeln** (`game2_core/schuetze.rs`):

- **Was er trägt**: die beiden Waffen der Militär-Startseite, voll: ein geschlossener Verschluss mit einer Patrone im Lauf und dem Rest im Magazin, dazu
  `VORRAT` Magazine (neu in den Dateien: G95, G36, M4A1 je 6, MP7A2 4, MG5 2 Gurte, G28 5, HK69A1 11 Granaten, Panzerfaust und Stinger je ein Rohr).
  Nachladen dauert `NACHLADEN` (mit einer im Lauf / leer), was im alten Magazin war, kommt zurück in die Tasche; danach sind es 31 Schuss in der G95.
- **Ein Schuss** braucht eine Feuerart außer „sicher“, die Waffe ganz oben, kein Nachladen, eine Patrone im Lauf (das MG5 schießt aus offenem
  Verschluss: eine im Gurt) und die Zeit der `KADENZ` seit dem letzten. Die Kugel (`waffen.rs`: `PATRONE_556`, `PATRONE_46`, `PATRONE_762`, mit dem `V0`
  der Datei) verlässt das Auge entlang des Blicks und fliegt mit den Granaten des Gefechts (`Gefecht::abfeuern`, `Geschoss::von` = `ZU_FUSS`): Sie
  fällt, braucht ihre Zeit, trifft Boden, Bäume und Fahrzeuge wie sie. Gehoben ist sie um den Winkel, mit dem sie auf `ANSCHUSS` wieder auf der
  Visierlinie liegt (300 m, die MP7A2 100 m).
- **Streuung** (halber Kegel): die der Waffe (`STREUUNG`, 0,15 bis 1 mrad) und die des Schützen: von der Hüfte 22 mrad, durch das Visier 0,8, beim
  Laufen bis 12 mehr, jeder Schuss einer Garbe 1,1 mehr (abklingend, höchstens 8). Die Würfel kommen aus der Nummer des Schusses: dieselben Schüsse auf jedem
  Rechner.
- **Rückstoß**: 0,0034 rad je m/s, mit der die Waffe zurückgeworfen wird (Impuls von Kugel und Gas über die Masse; bis zum 23.12.2026 0,006, das Bild schüttelte
  sich in der Garbe um 4 Pixel je Bild: [Das Bild in Bewegung](#das-bild-in-bewegung-stand-23122026)), höchstens 15 % davon zur Seite. 28 % davon bleiben im Blick
  (die Garbe steigt, man zieht nach) und kommen über einige Takte verteilt, der Rest schwingt kritisch gedämpft zurück.
- **Schwanken**: zwei langsame Wellen und der Atem, 1,1 mrad durch das Visier, von der Hüfte zweieinhalbmal so viel, beim Laufen dreimal, schwere Waffen
  langsamer und etwas weiter. Durch das Visier schwankt der Blick mit, von der Hüfte nur die Waffe.
- **Leuchtspur**: im Gurt des MG5 jede fünfte, in den Magazinen der Sturmgewehre die letzten drei (`Geschoss::leucht`; die Granaten der Fahrzeuge
  ziehen ihre Spur wie bisher).
- **Eine Kugel ist keine Granate** (`gefecht.rs`, `GEWEHR`: unter 12 mm): Sie weckt keine Besatzung (sonst finge ein Gewehrschuss auf einen Panzer das
  Gefecht an), reißt keine Kette, stößt nur wie eine MG-Kugel und klingt beim Einschlag nicht. Durch Panzerung geht sie nach `beschuss.rs` nicht (7,62 mm:
  9 mm Stahl), durch dünnes Blech schon, mit wenig Wirkung.
- **Die Schießbahn** zählt die Kugeln des Spielers zu Fuß, die Weite von dort, wo er steht. Dabei gefunden: Eine Granate, die im selben Takt durch eine
  Scheibe flog und hinter ihr einschlug, zählte nur, wenn der Einschlag höchstens 6 m dahinter lag; jetzt 30 m (ein Takt der schnellsten Granate).
- **R**: Mit einer Waffe in der Hand lädt R nach und stellt nichts auf; mit leeren Händen und im Fahrzeug stellt R wie bisher alle wieder auf
  (`Spiel::tick`: `zuruecksetzen` wird zu Fuß mit Waffe zum Nachladen).
- **Im Fahrzeug** sind die Hände leer; wer aussteigt, nimmt die Waffe wieder mit 1 oder 2.

**Anschlüsse.** Die Haltung der Schwester: `Spiel::ruhe` (Streuung und Schwanken, stehend 1; dort gibt die Haltung weniger) und `Spiel::augenhoehe`
(1,66 m stehend). Die Werfer (HK69A1, Panzerfaust 3, Stinger) werden getragen, gezogen und gezielt, ihr Abzug tut noch nichts: `schuetze::patrone` hat für
sie keine Patrone. Dort setzt die nächste Welle an: eine `Waffe` für Granate, Gefechtskopf und Flugkörper (`Flug::Geschoss` mit `ladung` und `spreng`,
`Flug::Rakete`, `Flug::Lenk` mit `sucht: Luft`) und `abfeuern` wie für die Kugeln; ihre Rohre (`rohr`, `geschoss`, `rakete`) nimmt `Schuetze::gelenke`
beim Nachladen ab wie die Magazine. Die Figur über der Schulter: `bild_handwaffe.rs` legt die Waffe an `hand_r`, der Soldat ersetzt das.

**Die Modelle im Spiel des Nutzers.** Sie liegen in `build/game2-munster` noch nicht. Beim Zusammenführen:
`python apps/game2/tools/munster.py munster_waffe_ --modeltool build/release/win/modeltool.exe` (backt nur die neun Waffen nach `build/game2-munster`, etwa eine
Minute; danach teilt `tools/teilen.py` die Texturen des ganzen Ordners, auf einem Ordner von vor L2 dauert das länger). Ohne sie gibt es die Regeln und die
Leiste, aber kein Bild der Waffe. Hier gebacken in `build/mil2-waffen-bake`, gespielt aus `build/mil2-munster` (Verbindungen auf die Ordner des Nutzers und
die neun Waffen).

```sh
build/win/game2.exe --test handwaffen       # voll, ziehen, kadenz, laden, sicht, bahn, panzer, werfer, stadt
python apps/game2/tools/munster.py --skripte waffen --aus build/mil2-munster --spiel build/win/game2.exe
```

`tests/munster/waffen.uis` geht ohne Fenster durch alle neun: von der Hüfte, gezielt, im Feuer; ein Treffer auf der Scheibe in 200 m, Nachladen der G95 und des
MG5, B bis „gesichert“, F3 und zurück (`cmd 24 N`: an der Feuerlinie vor der Scheibe N, `cmd 25 K`: die Waffe K als Hauptwaffe).
Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\mil2-waffen\`.

**Geprüft**: `game2 --test handwaffen` (120 Prüfungen; einmal gebrochen: Einzelfeuer, das beim Halten weiterschießt, fand `kadenz` an fünf Waffen, die Schießbahn
ohne die Kugeln zu Fuß fand `bahn`, eine Kugel, die die Besatzungen weckt, fand `panzer`), dazu `waffen` (72, zwei neue kaputte Abschriften: VORRAT, STREUUNG),
`munster` (866), `panzer` (2021), `militaer` (106), `menu` (2950), `spiel`, `kamera`, `jet`, `anhaenger`, `flug` ohne Befund; die elf Fensterskripte des Platzes
(`tools/munster.py --skripte`, darin `waffen.uis`); unter Linux (WSL) `handwaffen`, `waffen`, `munster`, `militaer`, `menu` ohne Befund, und eine Garbe des MG5
auf den Leopard trifft ihn auf beiden Systemen auf das letzte Bit gleich (Summe `188d27dd8693a773`); `--sums` der Stadt unverändert
(`welt=c403816dac1bf0a1`, `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `werkbank=7ebf31e3e8d20e67`); `build_rs.py check --quick`. Alle Bilder
angesehen, auch in einem Fenster von 800 × 450 (die Zeile der Tasten bricht dann um). Nicht gemessen: was Waffe, Hülsen und Mündungsfeuer an Zeit je Bild kosten.

**Nicht gebaut**: das Feuern der Werfer; Hände und Arme vor dem Auge; eigene Klänge (der Schuss ist der des Maschinengewehrs, Nachladen der neue Gurt, das
Klicken ist stumm); das Zweibein und der Laufwechsel des MG5; ein Magazin, das fällt und liegen bleibt (es geht nach unten aus dem Bild); Glieder des
Gurts; Hülsen, die an etwas anderem als dem Boden abprallen; Treffer an Häusern und Bauten des Platzes (sie sind Kästen ohne Bild der Einschläge). Die Figur
über der Schulter hält die Waffe nicht, sie hängt an ihrer Hand.

## Militär-Welle 2: der Soldat (Stand 21.12.2026)

Der Wunsch des Nutzers: „Der Spieler soll sich ducken und hinlegen können (Shift und Z für hinlegen)", dazu Strg zum Laufen (seit dem 22.12.
getauscht: Umschalt läuft, Strg duckt); und weil der Spieler jetzt Waffen trägt, ist er auf dem Übungsplatz ein Soldat, nicht der Mann von 1912. Dieser Teil der Welle entstand auf `claude/mil2-soldat`, neben dem Inventar und dem
Schießen der Schwester. In der Stadt bleibt alles, wie es war (Umschalt läuft, `--sums` unverändert).

**Der Soldat** (`content/militaer/soldat.jfs`, gebacken als `munster_soldat`) steht auf dem Skelett der Leute mit 56 Knochen, also mit denselben Gängen und
Sitzposen. Keine Hoheitszeichen, Namen oder Abzeichen. Auf dem Platz nimmt er überall den Platz der olivgrünen Figur ein: zu Fuß, in der Luke, am Geschütz, auf den
Sitzen. Bis zum 25.12.2026 war er aus den Bausteinen der Leute gebaut (`content/leute/mensch.jfs`), seitdem steht er halb zwischen ihnen und J4FFs Soldaten:
„Munster: der Soldat dazwischen“.

**Die Haltungen** (`game2_core/haltung.rs`, die Regeln; nur auf dem Platz, `Spiel::gehen` läuft in der Stadt wie vorher):

| Taste | | Kapsel | Kopf (Kamera) | Tempo |
| --- | --- | --- | --- | --- |
| – | stehen, gehen | 1,8 m | 1,62 m | 1,5 m/s |
| Umschalt gehalten | laufen (nur stehend), wie in der Stadt | 1,8 m | 1,62 m | 4,5 m/s |
| Strg gehalten | knien, in der Hocke gehen | 1,35 m (die Hocke des Controllers) | 1,2 m | 1,0 m/s |
| Z (noch einmal Z oder Leertaste: aufstehen) | liegen, kriechen | 0,5 m um die Hüfte, dazu der Leib am Boden | 0,34 m | 0,45 m/s vorwärts, 0,3 seitwärts und zurück |

- **Umschalt läuft, Strg duckt** (der Wunsch des Nutzers nach dem Spielen, vorher umgekehrt; `app.rs` `lauf_tasten`): Umschalt läuft damit hier wie in der Stadt.
  Beide zusammen: er duckt sich. Jede Taste des Spiels wirkt mit gehaltenem Strg oder Umschalt wie ohne. Strg+Q beendet das Spiel nur in den Menüs, nie, während
  gespielt wird, wo auch immer der Fokus liegt. Bekommt ein anderes Fenster die Tastatur, ist keine Taste mehr gehalten. Geprüft in `--test soldat` (`tasten`) und im
  Fenster mit `tests/munster/tasten.uis`. Was das System sich nimmt, kann das Spiel nicht aufhalten: Strg+Esc öffnet unter Windows das Startmenü.
- **Strg wird gehalten, nicht umgeschaltet**: eine Hocke ist meist kurz (hinter einer Mauer, unter einem Ast, ein Blick über Deckung). Lässt man unter
  etwas Niedrigem los, bleibt er unten, bis Platz ist, und ein Hinweis sagt es.
  Liegen ist ein Ort, an dem man bleibt: Z schaltet.
- **Z ist die Taste, auf der Z steht** (`app.rs` `liege_taste`): die Tasten des Spiels gehen nach ihrem Ort, auf einer deutschen Tastatur liegt am Ort des
  amerikanischen Z aber das Y. Dort tauschen die beiden, Y tut nichts. Jede andere Belegung bleibt beim Ort: auf einer französischen ist Z die Taste zum
  Vorwärtsgehen, dort legt W hin. Wo das System kein Zeichen nennt (Browser, Android), gilt der Ort.
- **Hinlegen** dauert 1 s, **Aufstehen** 1,15 s (aus dem Knien 0,75 und 0,8 s, Knien 0,3 s); solange geht er nicht. Springen nur stehend. Aufstehen geht nur, wo
  die Kapsel der Haltung Platz hat (unter 0,9 m bleibt er liegen, unter 1,5 m kniet er, steht aber nicht auf), Hinlegen nur, wo der Leib Platz hat.
- **Liegen**: ein eigener Controller mit niedriger Kapsel um die Hüfte und **der Leib** (`Spiel::leib`: eine Kapsel von den Stiefeln bis zum Kopf, 1,8 m) gegen
  alles außer dem Boden: wo Kopf oder Stiefel an eine Mauer, einen Baum oder ein Fahrzeug stießen, kriecht und dreht er nicht weiter. Kriechend dreht sich der
  Körper mit 1,4 rad/s zur Blickrichtung, solange er sich dreht, kriecht er langsamer. Am Hang liegt er entlang des Bodens (Neigung und Rollen aus dem Boden
  unter Kopf, Stiefeln und Seiten).
- **Die Kamera** über der Schulter sinkt mit dem Kopf (weich im Wechsel), ihr Drehpunkt bleibt über der Hüfte; liegend gilt für „zu nah" der Leib.
- **In ein Fahrzeug** aus jeder Haltung, mit E (der Blick vom tiefen Kopf aus) und mit Bild auf, Bild ab; drinnen und danach steht er.
- **`Spiel::haltung()`** ist die eine Stelle, an der der Rest des Spiels fragt (Streuung und Wackeln der Waffe beim Zusammenführen), `Spiel::kopf()` die Höhe des
  Kopfs, `Spiel::kapsel()` die der Kollision.

**Die Bewegungen** (`content/militaer/haltungen.jfs`, gelesen von `game2_core/soldat.rs`): Knien (rechtes Knie am Boden, links der Fuß vorn), in der Hocke gehen,
Liegen auf den Ellbogen, Kriechen (Ellbogen und das gegenüberliegende Knie im Wechsel; auf der Stelle drehend kriecht er auch), Hinlegen aus dem Stehen über beide
Knie und die Hände, aus dem Knien über die Hände; Aufstehen rückwärts. Jedes Bild legt den tiefsten Punkt, der den Boden berühren kann (Sohlen, Knieschoner,
Stiefelspitzen, Bauch, Brust, Ellbogen, Hände), auf den Boden und das Becken über den Ort. Geschrieben von `tools/soldat_posen.py` aus dem, was man in einer Pose
sieht (der Oberschenkel nach vorn, der Arm auf einen Punkt, der Ellbogen ein Scharnier), denn das Spiel liest nur Zahlen.

**Die Waffe in den Händen** (`content/militaer/waffenhaltung.jfs`): je Waffe, Haltung und Art (gehalten, gezielt) der Oberkörper; die Beine nimmt das Spiel aus der
Haltung, beim Gehen läuft der Unterkörper weiter. Gezielt liegt die Schulterstütze in der rechten Schultertasche (die Rohre auf der Schulter), der Kopf senkt sich
auf sie; gehalten liegt ein Gewehr schräg vor dem Körper, die Mündung nach unten links, ein Rohr auf der Schulter, die Mündung etwas hoch. Die rechte Hand hält
den Griff mit der Hand zwischen Daumen und Zeigefinger am Ursprung, die linke Handfläche liegt an `HAND_L` (aus `NAME_masse.jfs`); die Arme sind zwei Knochen mit
dem Ellbogen dort, wo sich das Handgelenk am wenigsten biegt und dreht, der Rumpf dreht nach rechts, bis die linke Hand den Handschutz erreicht. Die Hand ist
immer genau so gedreht, wie der Griff es verlangt: darum liegt die Waffe in jeder Pose an derselben Stelle der Hand, und **`soldat::waffe_iso(figur, model,
haltungen, waffe)`** sagt, wo sie in der Welt ist (der Ort der Figur, die Hand der Pose, der Griff). Das Zielen hoch und runter beugt die Brust. Welche Waffe er
hält und ob er zielt, steht in `Spiel::soldat_waffe` und `soldat_zielt`: Inventar und Abzug der Schwester setzen sie beim Zusammenführen.

```sh
build/win/game2.exe --test soldat          # die Tasten nur auf dem Platz, Kapsel und Kamera je Haltung, kein Aufstehen unter Niedrigem, am Hang, Tempo, Wand,
                                           # aus dem Liegen ins Fahrzeug, die Posen auf dem Skelett, die linke Hand an jeder Waffe
python apps/game2/tools/soldat_posen.py     # die beiden Dateien der Posen neu (und je Pose, wie weit die Hände und das Auge von ihren Punkten bleiben)
MT=build/win/modeltool.exe
$MT apps/game2/content/militaer/soldat.jfs --pruefen --bewegung --no-images          # Passung und Bewegung jeder Haltung: 0 Befunde
$MT apps/game2/content/militaer/soldat.jfs --param waffen=1 --bewegung --no-images   # die Bewegung in den 54 Posen der Waffen
python apps/game2/tools/munster.py munster_soldat     # das Modell backen
python apps/game2/tools/munster.py --skripte soldat   # im Fenster: stehen, knien, in der Hocke gehen, liegen, kriechen, aufstehen, laufen
```

**Geprüft**: `game2 --test soldat` (65 Prüfungen; einmal gebrochen: die linke Handfläche 4,4 cm zum Handrücken verschoben, dann fehlt die Hand an der Waffe;
`wand` und `dach` fanden beim Bau zweimal Fehler der Regeln), `spiel`, `kamera`, `menu`, `militaer`, `waffen`, `munster`, `speichern`; die Fensterskripte des Platzes
mit dem Soldaten; `--sums` der Stadt unverändert (`welt=c403816dac1bf0a1`, `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `werkbank=7ebf31e3e8d20e67`; `leute`
war auf `main` schon vorher dieser Wert); Passung und Bewegung des Soldaten in allen Haltungen ohne Befund.

**Offen**: Die Bewegungsprüfung der 54 Posen mit Waffe (`soldat.jfs --param waffen=1`) hat noch 34 Befunde in 12 Gruppen (vor allem liegend: der Kopf weit
im Nacken, die Rohre auf der Schulter vor dem Gesicht, das MG5 und die Stinger, deren linke Hand liegend 3 bis 12 cm vor ihrem Griff bleibt; dazu am Pistolengriff
die Drehung der rechten Hand, und am MG5 das Schlüsselbein); die Stellungen ohne Waffe sind ohne Befund. Die Finger halten wie die des Fahrers am Lenkrad. Die Waffe selbst zeichnet das Spiel
noch nicht an `waffe_iso` (das tut die Schwester beim Zusammenführen); die Bilder der Posen mit Waffe gibt es darum nur ohne die Waffe. Die Besatzungen tragen
weiter die olivgrüne Figur. Kein Pad für Knien und Liegen. Liegend stößt nur der Leib an, Arme und Waffe nicht.

## Militär-Welle 2: zusammengeführt (Stand 21.12.2026)

Die beiden Teile (`claude/mil2-waffen`, `claude/mil2-soldat`) liegen auf `claude/mil2` beisammen. Was beim Zusammenführen dazukam:

- **Die Haltung macht ruhiger** (`Spiel::ruhe`, `schuetze.rs`): Streuung und Schwanken mal `RUHE_STREUUNG` und `RUHE_SCHWANKEN`, stehend 1, kniend 0,7 und 0,6,
  liegend 0,45 und 0,35, im Wechsel weich wie der Kopf (`Stand::zwischen`). Stehend bleibt jede Zahl wie vorher (1 mal), darum trifft die Garbe des MG5 auf den
  Leopard weiter mit `188d27dd8693a773`.
- **Das Auge geht mit dem Kopf** (`Spiel::augenhoehe`): 1,66 m stehend, um so viel tiefer, wie der Kopf der Haltung tiefer ist (kniend 1,24 m, liegend 0,38 m);
  liegend sitzt es 0,7 m vor dem Ort, denn der Ort ist das Becken und der Leib liegt längs (`AUGE_LIEGEND`, entlang `Spiel::gier`). Aus dem Auge zielt und schießt
  man also kniend und liegend von dort, wo der Kopf des Soldaten ist. Liegend dreht der Körper mit der Waffe nicht mehr auf einen Schlag zum Blick, sondern so
  schnell, wie `haltung.rs` ihn kriechend drehen lässt (sonst drehte er sich durch eine Wand).
- **Der Soldat hält die Waffe**: `schuetze_tick` setzt `Spiel::soldat_waffe` (die Waffe in der Hand als Nummer in `soldat::WAFFEN`) und `soldat_zielt`, die
  Bewegungen des Soldaten nehmen daraus die Pose. Über der Schulter (F3) legt `bild_handwaffe.rs` die Waffe dorthin, wo `soldat::waffe_iso` sie sagt: der Ort
  der Figur, die rechte Hand der Pose, der Griff der Waffe. Ohne gebackenen Soldaten hängt sie wie vorher an der Hand der Figur.
- **Prüfung** `handwaffen` / `haltung`: kniend und liegend Streuung, Schwanken und Augenhöhe, liegend das Auge vor dem Leib, der Soldat hält das MG5 und zielt
  mit dem Spieler, und zwölf gezielte Schüsse der G28 streuen liegend zur Seite weniger als stehend (dieselben Würfel). Einmal gebrochen (liegend
  `RUHE_STREUUNG` 1): „die G28 streut liegend 23,31 mrad zur Seite, stehend 22,67“. Nebenbei: Vor der Feuerlinie steigt der Boden 25 m weit bis auf die Höhe des
  liegenden Auges, wer liegend waagerecht schießt, trifft dort den Boden; das ist richtig so, ein Schütze liegt hinter dieser Kuppe.

## Militär-Welle 2: die Werfer (Stand 21.12.2026)

Der Wunsch des Nutzers: Die drei Werfer, die der Spieler seit dem Schritt davor trägt, zieht und anlegt, feuern auch, im Stil der Fahrzeuge. Dieser Teil
entstand auf `claude/mil2-werfer` (von `claude/mil2`). Wie die Kugeln der Gewehre fliegen ihre Geschosse mit denen des Gefechts (`Gefecht::abfeuern`,
`von = ZU_FUSS`); was sie sind, steht in `game2_core/werfer.rs` und als `Waffe` in `waffen.rs` (`GRANATE_40`, `PANZERFAUST_3`, `STINGER`, neben den
`PATRONE_*`). In der Stadt gibt es nichts davon (`--sums` unverändert).

| Taste zu Fuß | HK69A1 | Panzerfaust 3 | FIM-92 Stinger |
| --- | --- | --- | --- |
| rechte Maustaste | ans Auge, das Klappvisier klappt auf | durch das Visier (2,5-fach, Striche für 100 bis 500 m) | ans Auge: der Suchkopf sucht |
| Mausrad am Auge | der Schieber auf die nächste Marke: 50 bis 350 m in 50-m-Schritten | – | – |
| linke Maustaste | Feuer | Feuer; liegend nicht (Hinweis) | nur aufgeschaltet, sonst ein Hinweis |
| R | Lauf ab, Granate hinein, Lauf zu (3,5 s) | das leere Rohr ab, das nächste an (8 s) | Rohr ab, das nächste an, frische Batterie (20 s) |

**Die Granate** (HK69A1, 40 mm): Sie verlässt das Auge entlang des Blicks, gehoben um den Winkel, mit dem sie auf der eingestellten Entfernung wieder
herunterkommt (`werfer::hebung`, der flachere der zwei Wege, nach der Bahn des Spiels ohne Luftwiderstand), und fliegt mit 76 m/s einen hohen, langsamen
Bogen: auf 250 m 12 m hoch und 3,4 s lang. Die Marken des Schiebers stehen in `hk69a1_masse.jfs` (`VISIERE … marken`); das Mausrad am Auge stellt sie, die
Leiste zeigt „Klappvisier 50 m“. Das Visier im Bild bleibt auf der Linie des Auges, gleich wie es steht: Der Schieber des Modells bewegt sich nicht, und das
Ziel muss durch seine Kimme zu sehen sein. Scharf wird sie erst 20 m vor der Mündung (`Waffe::scharf`); näher schlägt sie auf, ohne zu platzen. Dann
Splitter, Staub und ein kleiner Krater über den Code der Militär-Welle 1: Ihre Ladung (40 g) liegt unter `LADUNG_MIN`, und ein Krater ihrer Größe (0,37 m)
fiele zwischen die Punkte des Meter-Rasters und zeigte nicht, wo sie war. Darum gräbt sie den kleinsten, den es gibt (`Karte::granate`: den von `LADUNG_MIN`,
0,85 × 0,2 m), und fällt keinen Baum; der Vorfall trägt `zu_fuss`, daran erkennen ihn Karte und Bild (die Maschinenkanonen der Fahrzeuge graben weiter
nichts). Gegen Fahrzeuge: 18 mm Durchschlag, durch das Blech eines Wolfs oder Lkws ein wenig, an Panzerung nur Funken und Spuren; eine Kette reißt sie nicht,
und einen Annäherungszünder gegen Luftfahrzeuge hat sie nicht (die kleinen Granaten der Fahrzeuge schon).

**Die Panzerfaust 3**: Das Geschoss fliegt als Rakete des Gefechts (`Flug::Rakete`, es fällt mit 2,5 m/s²) mit 160 m/s fast flach; die Striche im Absehen
unter der Mitte zeigen nach derselben Bahn, wie viel man für 100 bis 500 m höher hält (auf 300 m 14,6 mrad; jeder zweite lang und beziffert). Die
Hohlladung (700 mm, auf jede Entfernung gleich) geht nach `beschuss.rs` durch Panzerung wie die Geschosse der Fahrzeuge: Treffermeldung für den Spieler (oben
in der Mitte wie im Fahrzeug, `Treffermeldung::zu_fuss`), die Besatzungen wachen auf, ein Fahrzeug kann brennen und Wrack werden. Am Leopard 2 auf 100 m:
durch Wannen- und Turmseite (60 und 220 mm), nicht durch die Turmfront neben der Kanone (Pfeilpanzerung, 814 mm wirksam); die Blende (420 mm) geht durch,
die Bugnase (480 mm unter 45°, 679 mm wirksam) mit den Würfeln von `beschuss.rs` drei von vier Mal. Scharf ab 15 m.

**Der Rückstrahl**: Beim Schuss tritt er hinten aus dem Rohr (`RUECKSTRAHL` der Datei; `Schuetze::rueckstrahl` sagt, wo und wohin): Feuer und Rauch nach
hinten, ein Ring aus Staub über den Boden. Der Soldat hat das Rohr in jeder Haltung auf der Schulter (die Posen der Schwester). **Liegend feuert ein Rohr
nicht**, ein Hinweis sagt es: Das Ende des Rohrs läge über den Beinen, der Strahl ginge in sie und in den Boden gleich dahinter. Wer mit einem Rohr liegt,
legt sich schräg zur Schussrichtung; dieser Soldat liegt entlang seines Blicks, und eine Pose dafür gehört zu den Posen der Schwester. Kniend geht es. Für
die Stinger gilt dasselbe; sie wird nie liegend abgefeuert.

**Die Stinger**: Am Auge sucht der Suchkopf entlang des Visiers die Wärme von dem, was fliegt (Hubschrauber und Jet in der Luft, keine Wracks), innerhalb von
2,5° um die Mitte, bis 4800 m, nicht hinter Boden, Häusern und Bäumen (`werfer::suchen`); mit leerem Rohr sucht er nicht, er sitzt im Flugkörper. Hält er
ein Ziel `AUFSCHALTEN` lang (2 s), ist es aufgeschaltet, und er hält es in 6°. Nur dann startet der Abzug den Flugkörper (`Flug::Lenk`, `sucht: Luft`,
750 m/s), der dem Ziel folgt wie die Lenkflugkörper des Gefechts und neben ihm platzt (`naehe` 1,5 m); sonst sagt ein Hinweis, was fehlt. Was fährt oder
steht, gibt keine Wärme zum Aufschalten. Ein Jet, der Täuschkörper wirft, lockt ihn mit der Regel des Gefechts weg (`Fackel`, `koeder`: je Gruppe vier von
zehn, nach der Nummer des Flugkörpers). Im Bild am Auge ein Kreis für den Suchkopf, eine Raute auf dem, was er hält (bernstein, aufgeschaltet grün), ein
Balken bis zum Aufschalten und darunter „Suchkopf erfasst …“ oder „Aufgeschaltet“.

**Wie die Luftfahrzeuge des Gefechts fliegen** (die Frage des Auftrags): Hubschrauber beider Seiten fliegen von selbst nur, wenn das Gefecht läuft (ihre
Besatzungen, `panzer_ki.rs`, `luft`: über den Platz zu ihrem Ziel, die Nase darauf, feuern, dann von einer anderen Seite); vorher stehen sie. Den Jet fliegt
keine Besatzung, und die rote Seite hat keinen. Für die Werfer gibt es darum **den Zielflug** (`Spiel::zielflug`, `werfer::Zielflug`, im Gefecht
`Gefecht::zielflug`): Ein Hubschrauber oder der Jet fliegt eine Linie quer über die Schießbahn und zurück, auf seiner Höhe und mit seinem Tempo, ob die
Besatzungen wachen oder nicht; der Jet wirft Täuschkörper, wenn ein Flugkörper kommt (wenn verlangt). Ein Treffer weckt die Besatzungen wie jeder andere, R
stellt alles wieder auf und beendet den Zielflug.

| Skript | |
| --- | --- |
| `cmd 26 N` | der Hubschrauber N (`arten.rs`) im Zielflug 300 m die Bahn hinab, 50 m hoch, ±450 m, 10 m/s; das Auge dorthin, wo er in 2,5 s ist. So langsam, damit ein Skript ihn ohne Maus lang genug im Kegel hält |
| `cmd 27 N` | das Fahrzeug N steht 100 m vor dem Spieler auf der Bahn, die Seite zu ihm (`Spiel::auf_die_bahn`), das Auge auf seinem Turm |

**Kleinigkeiten**: Ein Werfer hat seine Patrone im Rohr wie ein Magazin (eine; R die nächste, nur wenn es leer ist); seine Kadenz ist das Nachladen. Der
HK69A1 stößt den Blick um die Masse der Granate (2,3°), die Rohre gar nicht (die Gegenmasse der Panzerfaust, der kleine Ausstoßmotor der Stinger). Langsame
Geschosse stoßen, was sie treffen, mit ihrem eigenen Impuls (`Waffe::wucht`; nach dem Kaliber gerechnet stieße eine 40-mm-Granate wie eine Panzergranate).
Beim Nachladen kippt der Lauf des HK69A1 ab und zurück, das Rohr der Panzerfaust und der Stinger geht nach vorn ab und ein neues kommt, ihr Geschoss
und ihr Flugkörper sind nach dem Schuss fort, die Batterie der Stinger geht heraus und hinein (`Schuetze::gelenke`). Das Bild zeigt das Geschoss der
Panzerfaust und den Flugkörper der Stinger im Flug mit ihren Gruppen aus dem Modell der Waffe, dazu Flamme und Rauch der Raketen des Gefechts; die Granate
ist zu klein und zu schnell, um gesehen zu werden.

```sh
build/win/game2.exe --test werfer        # Bogen und Einschlag auf zwei Entfernungen, scharf erst nach 20 m, der Krater, die Panzerfaust am Leopard 2,
                                         # der Rückstrahl und liegend, die Stinger (ohne Aufschalten, Aufschalten in seiner Zeit, kein Panzer, Treffer,
                                         # Täuschkörper), Nachladen, nichts in der Stadt
python apps/game2/tools/munster.py --skripte werfer --spiel build/win/game2.exe
build/win/game2.exe --munster-bilder DIR --welt build/game2-stadt --nur krater_granate     # die Granate platzt, ihr kleiner Krater von nahem
```

`tests/munster/werfer.uis` geht ohne Fenster durch die drei: der HK69A1 von der Hüfte und am Auge, das Klappvisier auf 50 m, der Schuss von der Hüfte und
sein Einschlag, Nachladen; die Panzerfaust durch ihr Visier, ein Leopard 2 vor der Feuerlinie (`cmd 27 2`) mit den Strichen, über die Schulter der Schuss
mit Rückstrahl und die Treffermeldung, Nachladen; die Stinger auf die Ka-52 im Zielflug (`cmd 26 6`): Aufschalten, Abschuss, Treffer. Bilder in
`C:\Users\jakob\Documents\JFLib-wip-archiv\mil2-werfer\`.

**Geprüft**: `game2 --test werfer` (56 Prüfungen). Jede einmal gebrochen (`brueche.txt` im Ordner der Bilder): ungehoben kommt die Granate nach 28 und
30 m herunter; scharf an der Mündung platzt sie nah; ohne `Karte::granate` kein Krater; mit 150 mm Durchschlag hält die Turmseite; ohne die
Treffermeldung zu Fuß fehlen die Meldungen der Panzerfaust und der Stinger (zuerst fand nur die Stinger es: Der Leopard war das erste Fahrzeug, und auf
das, in dem der Spieler zuletzt saß, wird ohnehin gemeldet; jetzt steht ein Wolf davor); liegend ohne Sperre feuert das Rohr; ein Suchkopf, der Panzer
sieht, schaltet auf den Leopard auf; ohne Sperre startet die Stinger ohne Ziel; ohne Täuschkörper lockt keiner; ein Rohr, das beim Nachladen bleibt, und
das halbe `AUFSCHALTEN` fallen auf. Dazu `handwaffen` (121; die alte Prüfung, dass die Werfer nicht feuern, ging), `waffen`, `munster`, `panzer`,
`militaer`, `jet`, `flug`, `anhaenger`, `menu`, `spiel`, `kamera`, `soldat` ohne Befund. Die Ausgaben von `panzer`, `jet`, `munster` und `flug` sind Zeile für
Zeile die von vorher (bis auf die Zeiten), die Garbe des MG5 auf den Leopard bleibt `188d27dd8693a773`. Die dreizehn Fensterskripte des Platzes
(`tools/munster.py --skripte`, darin `werfer.uis`), `build_rs.py check --quick`, `--sums` der Stadt unverändert (`welt=c403816dac1bf0a1`,
`nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `werkbank=7ebf31e3e8d20e67`). Unter Linux (WSL) `werfer`, `handwaffen` und `munster` ohne Befund,
mit denselben Zahlen in allen Notizen wie unter Windows. Alle Bilder angesehen; die Granate auf 70 m und der Treffer der Stinger auf 300 m sind im Fenster
klein, wie sie sind (die Bilder `krater_granate_*` zeigen sie von nahem), und der Rückstrahl über die Schulter hüllt die Kamera dicht hinter dem Rohr in
Staub.

**Nicht gebaut**: der Ton des Suchkopfs (das Spiel könnte ihn mit eigenen Klängen spielen; die Klänge sind die vorhandenen: Raketenstart, Maschinenkanone,
Sprengung); die Batterie der Stinger, die nach `BATTERIE` Sekunden leer wäre; eine Hülse, die beim Nachladen des HK69A1 herausfällt; der Schieber des
Klappvisiers im Modell und am Pad (dort gibt es kein Mausrad am Auge); eine Pose für das Liegen mit Rohr; Freund oder Feind für den Suchkopf (er schaltet auf jedes Luftfahrzeug auf); Täuschkörper der
Hubschrauber (nur der Jet wirft welche, wie im Gefecht); Granaten anderer Art (nur Sprenggranaten) und die Panzerfaust gegen Bauten. Auf der Karte des
Spielers erscheinen die Krater nicht (wie die der Fahrzeuge).

## Militär-Welle 2: die Waffe in den Händen (Stand 21.12.2026)

Der Auftrag dieses Teils (`claude/mil2-posen`): Der Soldat hält jede der neun Waffen so, dass es aussieht wie ein Soldat mit dieser Waffe, und die
Bewegungsprüfung der 54 Posen mit Waffe hat keinen Befund mehr (vorher 34 in 12 Gruppen); dazu Bilder mit der Waffe in der Hand und Tasten für das Pad.

**Die Posen** (`content/militaer/waffenhaltung.jfs`) schreibt `tools/soldat_posen.py` jetzt mit einer Suche: Je Waffe, Haltung und Art sucht sie über das,
was man an einem Schützen sieht: den Rumpf nach rechts gedreht (die linke Schulter vor; reicht die Wirbelsäule mit 45° nicht, auch das Becken,
die Beine gehen mit; liegend dreht sich nur der ganze Körper um die Senkrechte, die Brust nicht), vorgebeugt (liegend die Brust gehoben), den Kopf
geneigt, zur Waffe gerollt und vorgeschoben (der Hals beugt sich, der Kopf nimmt es zurück: die Nase an die Waffe). **Gezielt** liegt die Visierlinie (`auge` zu `ziel` der Datei) durch das rechte Auge entlang
des Blicks, das Auge bis 14 cm hinter dem Augpunkt (beim Zielfernrohr bis 5 cm); die Waffe steht damit fest, und die Suche legt das Polster des
Schafts in die Schultertasche vor dem rechten Schultergelenk auf der Weste (ein Rohr mit seiner Stütze auf die Schulter). **Gehalten** zeigt ein
Gewehr aus der Tasche nach vorn unten und etwas nach links (liegend geradeaus, das Magazin über dem Boden), ein Rohr liegt auf der Schulter, die
Mündung etwas hoch, der Kopf schaut geradeaus. Beide Arme greifen zu (zwei Knochen, der Ellbogen dort, wo Handgelenk und Ellbogen am weitesten in
ihrem Bereich bleiben, der Unterarm nimmt vom Drall des Handgelenks so viel, wie beide darin hält); die linke Hand dreht sich dazu um den Handschutz.
Was die Suche fernhält, ist das, was die Prüfungen finden würden: die Bereiche der Gelenke, wie modeltool sie misst (`motion.rs`: Hand 80/70/35/30°,
Unterarm 150/10/15/90°, 4° Rand; der rechte Ellbogen höchstens 128° gebeugt, weiter knickt der Ärmel ein), die Waffe außerhalb von Kopf, Helm,
Körper, Armen und Beinen (Körper aus Ellipsoiden und Kapseln der Ruhe, am Soldaten gemessen; das Polster darf 1,5 cm in Weste und Ärmel drücken,
die Wange 2 cm auf dem Schaft), die Arme außerhalb des Kopfs, liegend und kniend die Waffe über dem Boden. Die Gestalt jeder Waffe kommt aus
modeltool (ihr glTF in `build/soldat_posen/NAME`, neu gebaut, wenn eine Datei der Waffen neuer ist). Die 54 Suchen laufen nebeneinander
(`--jobs`, sechs: etwa 15 Minuten), jede aus zwei oder drei Starts; danach prüft das Werkzeug selbst mit modeltools Bewegungsprüfung und sucht
jede Pose mit einem Befund zahmer noch einmal (Drehung und Beugung der Wirbelsäule, Vorschieben und Neigen des Kopfs kleiner), höchstens dreimal:
Liegend knickt die Weste zwischen den Wirbeln schon bei 6 bis 9° ein, je nach Lage der Arme; sechs liegende Posen wurden zahmer gesucht.

Warum so: Die Posen der Schwester legten den Kopf auf den Augpunkt des Visiers, 19 cm vor dem Polster (G95; MG5 30 cm), und schoben die Waffe zur
Mitte, damit die linke Hand den Handschutz erreicht: Der Schaft lag am Hals, der Kopf tief darüber. Ein Schütze bringt das Auge nur auf die Linie,
weiter hinten, und die Schulter mit dem gedrehten Rumpf nach hinten. Das Schlüsselbein dreht die Suche nicht: schon 6° lassen dem Querschnitt an
der Schulter nur 7 bis 40 % (Linear Blend Skinning; die alten Posen drehten es übrigens nach hinten).

**Die Waffe in der Hand im Prüfbogen** (`soldat.jfs --param waffe=NAME`, oder eine Pose `pose=waffe_NAME_...`): Der Soldat lädt das Skript der Waffe,
`waffe_bau.jfs` setzt dann nichts selbst (`in_die_hand()`, `zusammen()`, `budget()`), seine Teile liegen mit dem Griff in der rechten Hand der Ruhe
und hängen an `hand_r` – wie im Spiel (`soldat::waffe_iso`). Geprüft werden dann nur die sechs Posen dieser Waffe, die Bewegungsprüfung findet die
Waffe im Körper; erlaubt ist, was sein muss: die rechte Hand am Griff, die linke Faust (die des Fahrers, 3 cm) um Handschutze von 4 bis 6 cm bis 3 cm
tief, das Polster in Weste, Riemen, Bluse und Ärmel bis 2 cm, die Wange am Schaft bis 2,5 cm (das Gesicht der Leute ist rund, wo sich das eines
Mannes zum Kiefer verjüngt).

**Das Pad** zu Fuß auf dem Platz: den rechten Stick drücken kniet und steht wieder auf (umgeschaltet: ein gedrückter Stick lässt sich nicht halten,
während er zielt), liegend steht er damit aufs Knie auf; Kreuz unten legt sich hin und steht wieder auf (wie Z, B steht auch auf wie die
Leertaste). In der Stadt, im Fahrzeug und bei offener Karte nichts (`app.rs`: `pad_stand`, `pad_haltung`). Die Zeile der Tasten mit leeren Händen
nennt die Tasten des Pads, wenn eins da ist.

```sh
python apps/game2/tools/soldat_posen.py --jobs 6                     # beide Dateien neu (die Waffen baut modeltool: build/win/modeltool.exe)
MT=build/win/modeltool.exe
$MT apps/game2/content/militaer/soldat.jfs --param waffen=1 --bewegung --no-images   # die 54 Posen: 0 Befunde
$MT apps/game2/content/militaer/soldat.jfs --param waffe=g95 --bewegung              # mit der Waffe in der Hand, Prüfbogen mit der Waffe
$MT apps/game2/content/militaer/soldat.jfs --param pose=waffe_mg5_liegen_zielen --cameras
build/win/game2.exe --test soldat
python apps/game2/tools/munster.py --skripte soldat --spiel build/win/game2.exe
```

`tests/munster/soldat.uis` zeigt nach den Haltungen das Pad (rechter Stick: knien, Kreuz unten: liegen) und die G95 über der Schulter (F3) stehend,
kniend und liegend; gezielt geht die Kamera ans Auge, gezielte Posen zeigen darum die Bilder aus modeltool. Bilder in
`C:\Users\jakob\Documents\JFLib-wip-archiv\mil2-posen\` (je Pose die vier Ansichten und schräg, `vorher_*` die alten Posen mit der Waffe, `pruefbogen_hand_*`).

**Geprüft**: `soldat.jfs --param waffen=1 --bewegung`: 0 Befunde (vorher 34 in 12 Gruppen); ohne Waffen `--pruefen --bewegung`: 0; der Soldat selbst
ist unverändert (dasselbe glTF), darum nicht neu gebacken. `game2 --test soldat` (67 Prüfungen; die linke Hand höchstens 14 mm von `HAND_L`, auch
liegend mit MG5 und Stinger, das Auge gezielt höchstens 2,3 mm neben der Visierlinie; zweimal gebrochen: das Auge 3 cm zur Seite fand „fim_92_stinger
Liegen: das Auge 30 mm neben der Visierlinie“, ein Pad, das liegend nicht aufs Knie aufsteht, fand „das Pad: Hocken Stehen Liegen Liegen statt
Hocken“), `handwaffen`, `spiel`, `kamera`, `menu`, `militaer`, `munster`, `gang` ohne Befund; die zwölf Fensterskripte des Platzes; `--sums` der Stadt
unverändert (`welt=c403816dac1bf0a1`, `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `werkbank=7ebf31e3e8d20e67`); `check --quick`; unter
Linux (WSL) `soldat` ohne Befund. Die neun Waffen bauen mit `waffe_bau.jfs` neu auf das Bit wie vorher (G95, MG5, Stinger verglichen, mit und ohne
`teile=1`).

**Offen**: Mit der Waffe in der Hand (`--param waffe=NAME`) findet die Bewegungsprüfung noch 62 Stellen, an denen die Waffe tiefer im Körper liegt,
als die Regeln erlauben: MG5 23, G28 19, G36 10, G95 4, M4A1 4, MP7A2 1, Panzerfaust 3 1, HK69A1 und Stinger keine. Bei MG5 und G28 reicht die linke Hand
bis `HAND_L` (0,75 und 0,63 m vor dem Polster) gezielt nur mit dem Schaft hoch an der Wange und hinter der Schultertasche; stehend und kniend legt
die Suche beim MG5 dazu den Kopf zurück, liegend liegen Schaft und Gehäuse in Bluse und Hals. Eine Zweibeinstellung oder ein `HAND_L` weiter hinten
lösten das (beides nicht gebaut: das Gelenk `zweibein` stellt `Schuetze::gelenke`, `HAND_L` ist eine Angabe der Datei). Die Suche ist ein
Mustersuchen aus wenigen Starts, kein globales Optimum; das Körpermodell aus Ellipsoiden ist grob, die Wahrheit sagt die Prüfung mit der Waffe.
Die Zeile mit den Tasten des Pads erscheint nur mit leeren Händen: die Leiste der Waffen (`handwaffe_hud.rs`) nennt sie nicht. Die Besatzungen
tragen weiter die olivgrüne Figur; liegend stoßen Arme und Waffe weiter nicht an.

## Militär-Welle 2: die Waffe am Körper (Stand 22.12.2026)

Keine Waffe steckt mehr im Soldaten: Mit jeder der neun Waffen in der Hand finden Passungs- und Bewegungsprüfung in allen 54 Posen (stehend, kniend,
liegend, gehalten und gezielt) nichts mehr; vorher waren es 180 und 62 Stellen. Damit ist der erste offene Punkt des Abschnitts davor erledigt, der
mit der Zeile des Pads auch: Sie steht jetzt auch mit einer Waffe in der Hand da, über der Leiste der Waffen.

**Die Suche** (`tools/soldat_posen.py`) misst mit dem, was die Prüfung sieht: mit der Oberfläche des Soldaten, durch sein Skelett in die Pose
gebracht, gegen die der Waffe – nicht mehr mit Ellipsoiden. Gesucht wird mit einer Evolutionsstrategie (CMA-ES) aus mehreren Starts statt mit einem
Mustersuchen. Eine Pose, in der `modeltool` etwas findet, wird noch einmal gesucht, zahmer oder weiter vom Körper. Teile, deren Kanten sich vier Flächen
teilen (eine gefaltete Fase), gelten jetzt auch als geschlossen; vorher sah die Suche Schäfte, Griffe und Magazine nicht.

**An den Waffen** änderte sich, was keine Pose richten kann: beim MG5 liegt `HAND_L` näher am Gehäuse und der Schaft oben 13 mm tiefer, beim G28 die
Wangenauflage 1 cm tiefer und `HAND_L` näher, das Visier der Panzerfaust 3 steht 11 cm neben dem Rohr (vorher 8), damit der Helm Platz hat. Gezielt
neigt der Soldat den Kopf bis 26 Grad und nimmt ihn bis 14 cm zurück. Die Prüfung ist dabei strenger geworden: Der Schaft darf 5 mm in die Wange
drücken (vorher 2,5 cm) und 1 cm in den Kinnriemen (vorher 2 cm).

**Wer eine Waffe ändert**, lässt die Posen neu suchen: `waffenhaltung.jfs` merkt sich je Waffe ihre Punkte und die Prüfsumme ihres Skripts (`fuer`),
`game2 --test soldat` schlägt sonst an und nennt den Befehl.

```sh
python apps/game2/tools/soldat_posen.py --pruefen --jobs 8           # nur prüfen, alle 54 Posen (Ausgang 1 bei Befunden)
python apps/game2/tools/soldat_posen.py --nur mg5,g28 --jobs 8       # diese Waffen neu; alle neun dauern etwa anderthalb Stunden
build/win/game2.exe --munster-bilder DIR --welt build/game2-stadt --nur soldat         # jede Waffe im Spiel von außen und durchs Visier
build/win/game2.exe --munster-bilder DIR --welt build/game2-stadt --nur soldat_mg5     # nur eine
python apps/game2/tools/munster.py --skripte soldat tragen --spiel build/win/game2.exe
```

`--nur soldat` (`t_soldat_bilder.rs`) zeigt, was das Spiel selbst nie zeigt: den zielenden Soldaten von außen (gezielt ist die Kamera sein Auge).
`tests/munster/tragen.uis` geht mit jeder Waffe über der Schulter. Bilder in `C:\Users\jakob\Documents\JFLib-wip-archiv\mil2-hand\`.

**Nach dem Übernehmen neu backen**: `munster_soldat`, `munster_waffe_g28`, `munster_waffe_mg5`, `munster_waffe_panzerfaust_3` (alte Modelle laden
weiter, passen aber nicht genau zu den Posen).

**Geprüft**: `soldat_posen.py --pruefen`: 0 Befunde in 54 Posen; jede Waffe für sich und der Soldat ohne Waffe `--pruefen` und `--bewegung`: 0.
`game2 --test soldat,handwaffen,werfer,waffen,munster,jet,militaer,menu,spiel,kamera,daten,gang`: 14 888 Prüfungen ohne Fehler. Gebrochen: `HAND_L` des
G36 um 3 cm und ein Quader der M4A1 um 0,2 mm verändert fand `soldat` („waffenhaltung.jfs ist für eine andere Waffe geschrieben“), die Zeile des Pads
nur ohne Waffe fand `soldat.uis`. Die 14 Fensterskripte des Platzes (ohne Fenster), `check --quick`, `--sums` der Stadt unverändert. `t_waffen.rs`
lässt ein Visier jetzt bis 12 cm (vorher 10) neben dem Lauf zu, wegen der Panzerfaust. Unter Linux nicht geprüft.

**Offen**: Die Posen der sieben anderen Waffen stammen aus dem Lauf vor der Änderung an den geschlossenen Teilen, nur MG5 und G28 aus dem danach;
geprüft sind alle gleich. Das Zweibein klappt weiter nicht aus, liegend stoßen Arme und Waffe weiter nicht an der Umgebung an. Ausgenommen von der Passung
ist, was sein muss: die Waffe in der Hand (`AUSNAHMEN` in `waffe_bau.jfs`) und der Zug am Fach der
Weste, der sich beim Beugen einen Millimeter abhebt.

## Transportflugzeuge: der A400M neu modelliert (Stand 22.12.2026)

Der Wunsch des Nutzers: Das Transportflugzeug behält seine Funktion (hineinfahren, sichern, fliegen, ausladen), sieht aber aus wie die anderen
Fahrzeuge. Neu sind nur die Dateien `content/fahrzeuge/a400m*.jfs`; am Programm des Spiels ist nichts geändert. Namen, Zweck, Reihenfolge und
Drehsinn der Gelenke, der Laderaum aus `fracht.rs`, Gewichte und Flugwerte sind dieselben.

**Die Form** steht einmal als Tabelle in `a400m_form.jfs`: Querschnitte des Rumpfs mit hängender Nase, das Heck mit seiner Öffnung, der Heckkonus, der
Sattel über dem Flügel, die Fahrwerkswulst, die Gondel. Jedes Blech ist ein Stück dieser Fläche, 4 cm dick, mit Fuge zum nächsten. Spanten,
Verkleidung und Türen innen lesen dieselbe Fläche, darum passt innen zu außen, auch wenn sich eine Zahl der Tabelle ändert.

- **Außen**: 45 m lang, 42,4 m Spannweite, 14,9 m hoch. Bleche in drei Grautönen, Fugen, Nietreihen, Klappen, Tritte, Lüftungsschlitze, Lichter, Antennen,
  Tanksonde, Leuchtstreifen, der rote Propellerstrich, neutrale Nummer 41 und Warnschrift; keine Hoheitszeichen, keine Marken.
- **Cockpit**: Die Scheiben liegen in der Haut, dahinter Tafel mit Schirmen, Konsolen, Deckentafel und drei Sitze; die Besatzung setzt das Spiel wie bei den anderen auf `INSASSEN`.
- **Flügel und Antrieb**: Landeklappen mit Schienenverkleidungen, Störklappen, Enteisungskante; je Propeller acht Säbelblätter mit hellen Bändern,
  Gondeln mit Einlauf, Gitter, Hauben und Auslass.
- **Fahrwerk**: Schächte mit Spanten und Leitungen, sechs Beine mit Zwillingsrädern, Klappen, die eingefahren bündig in der Wulst liegen.
- **Laderaum**: Spanten, Dämmmatten, Sitze und Netze, Rollenbahnen, Zurrpunkte, gelbe Linien, Lampen, Kabelbühnen und Luftrohre unter der Decke,
  Schott mit Tür und Leiter, Warnstreifen an der Rampe.
- **Beschädigt**: auf dem Bauch gelandet. Radom ab, die Seite aufgerissen bis auf die Spanten, ein Triebwerk ohne Hauben, der rechte Außenflügel und das
  Leitwerk abgebrochen, Räder, Hauben und Bleche liegen herum. **Ausgebrannt**: Spanten und Holme, verkohlte Hautreste, Triebwerkskerne, Asche und
  erstarrtes Aluminium.

**Was sich an den Maßen bewegt hat**: Das Hecktor hängt an der Hinterkante der Öffnung (vorher vorn über der Rampe) und klappt 20 statt 49 Grad, nach oben in den
Rumpf; die Bugklappen sitzen 5 cm höher, weil der Bauch dort jetzt flach ist; die Trefferfläche des Heckkonus ist so breit wie das neue Heck (zwei Kästen
statt eines). Diese Zahlen übersetzt das Spiel mit, das Programm muss also neu gebaut werden, nicht nur das Modell neu gebacken.

**Was es kostet**: 214 178 Dreiecke heil, 174 470 beschädigt, 80 542 ausgebrannt; das Budget der Flugzeuge (110 000 und 170 000) ist für dieses eine
auf 220 000 und 230 000 angehoben, weil es 45 m lang ist und man hineingeht. Gemessen an vier Orten vor dem Flugzeug (vorn, Augenhöhe, dicht davor, 270 m weg),
RTX 2070 SUPER, 1920 × 1080, je Ort 180 Bilder, altes und neues Modell je zweimal, einmal in jeder Reihenfolge (der ferne Ort beim alten nur einmal), während andere Programme die Karte
mitbenutzten: Bild auf der GPU im Median alt 5,3 bis 9,4 ms, neu 4,6 bis 9,3 ms. Der Unterschied liegt im Rauschen. Die Kamera zeichnet vorn 1 121 000
statt 1 008 000 Dreiecke, die Schatten je Kaskade rund 100 000 mehr. Die Orte standen nur für die Messung im Programm und sind nicht eingecheckt.

**Geprüft**: Passungsprüfung mit 0 Befunden heil (Räder draußen, bei 0,8, 0,6, 0,5, 0,3, 0,15 und drin, alles offen, Türen und Rampe halb, Ruder an beiden
Anschlägen, Propeller gedreht) und in beiden Wracks. `game2 --test` `jet`, `flug`, `panzer`, `munster`, `anhaenger`, `militaer`, `menu`, `daten`; die
Fensterskripte `a400m`, `fracht`, `jet`, `militaer`, `munster`; `check --quick`; `--sums` der Stadt unverändert (`welt=c403816dac1bf0a1`,
`nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `werkbank=7ebf31e3e8d20e67`).

Beide Wracks sind seither auch im Spiel angesehen (`--munster-bilder DIR --nur wrack_a400m`).

**Offen**: Von Hand geflogen ist das neue Modell nicht. Die Fahrwerkswulst hat keine eigene Trefferfläche (wie vorher). In einem Lauf von `fracht`
blieb das erste Bild leer (nur die Anzeige, kein Gelände), während ein zweites Spiel lief. Der wahrscheinliche Grund: Für ein Bild liest `lib/ui` die Ansicht von der
Karte zurück und wartet höchstens 5 s (`gpu_view.rs`, `read_back`); danach zeichnet es ohne ein Wort den grauen Grund. Das erste Bild nach dem Laden braucht allein
rund 0,6 s, alle danach 0,2 s. Mit einer probeweise auf 0,3 s verkürzten Grenze sieht das Bild genauso aus wie das leere von damals; dass damals wirklich 5 s
vergingen, ist nicht gemessen. An `lib/ui` ist nichts geändert: Ein Skript sollte an dieser Stelle einen Fehler melden, statt ein leeres Bild zu schreiben.

## Transportflugzeuge: Lasten am Fallschirm (Stand 22.12.2026)

Der Wunsch des Nutzers: Paletten und Fahrzeuge sollen aus allen Transportflugzeugen auch am Fallschirm abgeworfen werden können. Es gibt dafür ein
gemeinsames System (`game2_core/fallschirm.rs`); das erste Flugzeug damit ist der A400M, jedes andere mit einem Laderaum in `fracht.rs` kann es ohne
weiteren Code.

**So geht es**: In der Luft öffnet **V** (Pad: Y) die Rampe, bis sie waagerecht liegt, nie bis zur Stellung am Boden. Das geht bis zum 1,4-fachen der
Anfluggeschwindigkeit (A400M: 360 km/h) und ab 40 m über Grund; sonst sagt ein Hinweis, warum nicht. Offen darf sie bleiben, sie bremst etwas; 12 %
darüber oder unter 14 m schließt sie von selbst. Die **linke Maustaste** (Pad: RB) wirft die hinterste Last ab, gehalten eine nach der anderen im
Abstand von einer Sekunde. Bei geschlossener oder halb offener Rampe, zu schnell, in Schräglage über 26 Grad, mit leerem Laderaum oder wenn die Last außerhalb
des Platzes herunterkäme, löst sich nichts, und es steht da, warum. Ebenso, was das offene Heck streifen würde (`Laderaum::faellt_frei`):
Der Panzir-S1 (3,83 m) fliegt in der C-5 mit, ist zum Kippen über die Kante aber zu hoch. Der SPRAT (3,49 m) auch: Sein Mast ragt 5 m hinter die
Mitte, und das Dach des Hecks fällt nach hinten ab. Beide müssen am Boden heraus. Der schwere Pickup (6,4 m lang, 2,4 m breit) fährt in die
Transall hinein, fällt dort aber nicht: Ihr Heck wird nach hinten schmal (`oeffnung`).

**Der Weg nach unten**: Ein kleiner Schirm zieht die Last über die Rampe, die Bremsen der Rollen halten sie dabei unter 6 m/s; an der Kante kippt sie und ist frei. Schneller
darf sie nicht sein: Bei 8 m/s streift ein HMMWV den Heckkegel der C-160 (dort am Modell gemessen). Nach 1,2 s öffnen die großen Schirme
nacheinander, einer je 5 t, höchstens zehn. Sie sind zusammen immer so groß, wie die Last es braucht; darum fällt jede nach demselben Gesetz, egal wie
schwer sie ist, und der Ort lässt sich vorausrechnen (dieselbe Rechnung ohne die Körper). Fahrzeuge stehen auf einer Plattform mit Luftkissen, die beim
Aufsetzen nachgeben. Danach sinken die Schirme daneben zusammen, liegen 50 s und verschwinden. Das Fahrzeug steht aufrecht auf dem Boden, wie der gerade
liegt, und fährt sofort. Unter etwa 90 m füllen sich die Schirme nicht mehr ganz: Dann schlägt es hart auf und nimmt Schaden nach den Regeln
für harte Landungen. Abgeworfene Fahrzeuge sind leer. Das Flugzeug wird um die Last leichter und steigt ein wenig.

**Was der Pilot sieht** (`abwurf_hud.rs`): rechts die Rampe, Tempo und Höhe mit der erlaubten Grenze, darunter der Laderaum mit der nächsten Last zuerst;
am Boden ein Ring mit einem Strich darüber, wo eine jetzt abgeworfene Last landet (grün; orange: zu tief; rot: außerhalb), unter dem Bild ein Pfeil dorthin. Auf der
Karte (M) steht derselbe Ring, außerhalb des Ausschnitts ein Pfeil am Rand, und ein kleiner Schirm für jede Last in der Luft.

**Wie es aussieht** (`bild_fallschirm.rs`): Alles ist gerechnet, nichts gebacken: Kappen aus 28 Bahnen mit 8 Feldern in vier ausgeblichenen Stofftönen und
Nähten, Leinen, Gurte, der kleine Schirm des Schleudersitzes (Bremsschirm des Eurofighters), die Holzplatte mit Aluminiumschienen, Kissen, Zurrgurte, das
liegende Tuch in Falten nach dem Boden darunter. Staub beim Aufsetzen, das Heidekraut unter der Plattform liegt flach.

**Für andere Lasten** (Paletten, Kisten): Ein neuer Arm von `Wer` in den drei Funktionen am Ende von `fallschirm.rs` (`verzurrt`, `losbinden`, `aufgesetzt`);
solange `Fallschirme::haelt(koerper)` wahr ist, fasst niemand sonst den Körper an.

**Geprüft** (`game2 --test abwurf`, 166 Prüfungen, 17 s): jedes Fahrzeug, das hineinpasst, aus 300 m:

| Last | Aufsetzen | neben der Vorhersage | Pendeln | Luft im Laderaum | Luft unter dem Heck |
|---|---|---|---|---|---|
| Wolf (2,35 t) | 6,5 m/s | 3 m | 6 Grad | 0,54 m | 1,56 m |
| HMMWV | 6,5 m/s | 3 m | 6 Grad | 0,56 m | 1,19 m |
| BMP-3 | 7,0 m/s | 1 m | 5 Grad | 0,41 m | 1,50 m |
| LKW HX | 7,0 m/s | 2 m | 5 Grad | 0,26 m | 0,16 m |
| Bradley | 7,3 m/s | unter 1 m | 5 Grad | 0,25 m | 1,11 m |
| Sherman | 7,4 m/s | unter 1 m | 5 Grad | 0,55 m | 1,09 m |
| Boxer | 7,5 m/s | unter 1 m | 5 Grad | 0,55 m | 0,80 m |

Die Luft ist mit Quadern für Wanne und Turm gerechnet, Tor offen. Dieselben Bahnen einmal am gebauten Modell nachgemessen (Zellen von 3 cm): Auf dem Weg hinaus kommt keine der
sieben Lasten an das Heck; nur die Peitschenantennen streifen das Dach, wie schon im Stehen. Alle stehen aufrecht, unbeschädigt und fahren; unten sind sie nach etwa 40 s. Drei Lasten nacheinander: 29 m Abstand, das Flugzeug ruckt mit 0,07 g. Aus 45 m
sind Wolf und Boxer zerstört, aus 100 m heil. Über dem Übungsplatz (Heide und Wald, uneben) höchstens 4,9 m neben der Vorhersage. Zweimal derselbe Abwurf gibt dieselbe Summe.
Jede Art der Prüfung ist einmal gebrochen worden, fünfzehn Brüche, alle gefunden. Fensterskript `tests/munster/abwurf.uis` (Rampe, Abwurf, Karte, Landung, Losfahren, dann dasselbe
mit dem Pad); Bilder: `--munster-bilder DIR --nur abwurf_wolf`, `abwurf_boxer`, `abwurf_drei`. Dazu ohne Befund `jet`, `flug`, `panzer`, `munster`, `anhaenger`, `militaer`,
`menu`, `daten`, die Fensterskripte `a400m`, `fracht`, `jet`, `militaer`, `munster` und `check --quick`; `--sums` der Stadt unverändert; unter Linux (WSL) `abwurf` und
`jet`, mit derselben Summe des Abwurfs wie unter Windows (`d2afbe37b68f2609`).

**Offen**: Paletten, Kisten, der Versorgungsanhänger und die C-5 stehen im Abschnitt „Paletten, Kisten und Anhänger am Fallschirm“ unten.
Griffe und Löscher am Schott stehen bis 14 cm in den Laderaum der A400M hinein: Ein Fahrzeug, das ganz vorn anstößt, steckt im Bild darin. Von Hand geflogen und abgeworfen hat noch niemand. Die Schirme sind Bilder: Sie bleiben nicht in Bäumen hängen und stoßen nirgends an; nur
die Last selbst tut das. Wind gibt es nicht. Während eines Gefechts lenkt niemand außer dem Spieler ein Transportflugzeug, die KI wirft nichts ab.

## Transporter: die Transall C-160 (Stand 22.12.2026)

Neben der A400M steht ein zweiter, kleinerer Transporter: zwei Propellerturbinen, ein hoher gerader Flügel, 32,4 m lang, 40 m Spannweite. Er kann, was die
A400M kann: Rampe und Türen öffnen (T), hineingehen, hineinfahren, sichern (V), fliegen, landen, ausladen, zerschossen und ausgebrannt daliegen.

**Der Laderaum gehört zur Art** (`game2_core/fracht.rs`): Was vorher als Konstanten der A400M dastand, ist ein `Laderaum` (Boden, Scharnier, Schott, Rampe,
feste Körper, Sperren, Nutzlast). Jede Stelle, die nach `Art::A400M` fragte, fragt jetzt `Art::laderaum()`. Die Werte der A400M sind dieselben, ihre Zahlen in
`--test jet` auch. Die Sperren am Scharnier und am Fuß der Rampe haben je Transporter eine eigene Ebene (`welt.rs`: `EBENE_SPERRE`, `EBENE_SPERRE_2`),
denn was in den einen passt, muss nicht in den anderen passen.

| | A400M | Transall C-160 |
|---|---|---|
| Laderaum (lang, breit, hoch) | 17,6 × 4,09 × 3,78 m | 13,5 × 3,15 × 2,95 m |
| Nutzlast im Spiel | 37 t | 16 t |
| was hineinpasst | Wolf, HMMWV, LKW HX, Boxer, BMP-3, Bradley, Sherman | Wolf, HMMWV (auch beide zusammen) |
| Masse im Spiel | 98 t | 42 t |
| Spitze unten | 684 km/h, 627 mit den Triebwerken einer Seite | 510 km/h, 443 mit einem Triebwerk |
| hebt ab nach | 676 m bei 62 m/s | 641 m bei 62 m/s, mit einem HMMWV 722 m |
| steigt mit | 9,8 m/s | 7,8 m/s |

**Warum es nicht passt**: Wer mit einem Fahrzeug vor einer offenen Rampe steht, die er nicht hinaufkommt, liest den Grund mit Zahlen: „Zu breit für die Transall
C-160: 3,40 m, höchstens 2,95 m.“ (`fracht::Grund`: zu schwer, kein Platz mehr, zu breit, zu hoch, zu lang; `panzer_hud::laden`). Das gilt auch für die A400M,
die bisher schwieg.

**Wo sie steht**: auf dem Vorfeld zwischen dem Eurofighter und der A400M (x −981, z 475, Nase nach Westen, eine eigene gelbe Linie), ein HMMWV auf der Linie
ihrer Rampe. Beide stehen am Ende der Liste (`munster_hinstellen`), die Art am Ende von `Art::ALLE` (Nummer 28, `cmd 16 28`): so behalten alle anderen
ihre Nummern, in Spielständen, Skripten und Tests.

**Der Weg hinaus in der Luft** (für Lasten am Fallschirm): Im Flug steht die Rampe eben mit dem Boden (`rampe`: 14 von 29,9 Grad), das obere Tor ganz offen,
die Seitentüren zu. Zuerst streifte der Schild eines HMMWV dabei das Tor. Jetzt dreht es an zwei gekröpften Armen um eine Achse hinter der Öffnung (y 3,63,
z −15,55; 22 Grad) und geht vorn auf 4,33 m und hinten auf 3,60 m hinauf. Nachgerechnet an den gebauten Modellen (alle Punkte der Fahrzeuge ohne ihre
Antennen, eine Plattform 0,1 m breiter je Seite, vorwärts und rückwärts geladen, über die Kante kippend): bis 6 m/s über die Kante bleiben Wolf und HMMWV
mindestens 15 cm frei, auf einer 10 cm hohen Plattform 12 cm. Bei 8 m/s sind es für den HMMWV noch 3 cm, auf der Plattform streift er: schneller als
6 m/s soll nichts hinausrollen. `--test jet` bewacht Rampe, Tor und Kanten für jede Art, die hineinpasst (`ausstoss`).

**Was `--pruefen` bei Gelenken nicht sieht**: `fahrzeug_bau.jfs` erlaubt jedem Gelenk 6 cm in dem, woran es hängt. Ein Blech ist dünner; ein Tor mitten in
der Rumpfwand hat darum 0 Befunde. Tor und Rampe der C-160 sind deshalb mit einer Kopie geprüft, die nur 3 mm erlaubt: frei auf ihrem ganzen Weg.

**Das Modell** (`content/fahrzeuge/c160*.jfs`, `FAHRZEUG.md`): 109 950 Dreiecke ganz, ein Laderaum mit Spanten, Matten, Sitzen, Netzen, Zurrpunkten
und Leuchten, das Cockpit mit 3 Plätzen. `modeltool --pruefen`: 0 Befunde in 21 Stellungen (ganz: 19, mit Fahrwerk ein, aus und dazwischen, Rudern an beiden
Anschlägen, Rampe und Türen halb und ganz, die Rampe eben wie im Flug; beide Wracks). Beschädigt liegt sie auf dem Bauch, das Heck hängt abgeknickt am Rücken, der rechte Außenflügel
liegt daneben; ausgebrannt stehen Cockpit und Spanten, der Flügel ist hindurchgefallen, das Leitwerk steht für sich.

**`WRACK_HECK`** (`bauart.rs`, freiwillig in `NAME_masse.jfs`): Birst ein Flugzeug, fliegt sein Heck als eigener Körper davon. Dessen Quader war immer der des
heilen Hecks; liegt das Heck im Wrack-Modell am Boden, versank es damit nach dem Aufschlag. Der Schlüssel sagt, wo es im Wrack liegt. Ohne ihn bleibt alles wie vorher.

**`camo_nato` mit zwei Farben**: `count: 2` lässt die schwarzen Flecken weg (`texgen_munster.rs`); ohne die Angabe dieselben Bilder wie vorher.

**`FEDER_JE`** (`bauart.rs`, freiwillig in `NAME_masse.jfs`): Die Last eines Flugzeugs liegt nicht mitten zwischen seinen Achsen; gleich harte Federn lassen
es vorn hoch stehen, und der Fuß der Rampe schwebte 23 cm über dem Boden. Der Schlüssel sagt, wie hart jede Achse gefedert ist. Die C-160 steht damit auf
0,12 Grad genau gerade. Ohne ihn bleibt alles wie vorher.

```bash
python -u apps/game2/tools/munster.py --aus build/mil-c160-bake munster_boden c160 --spiel build/win/game2.exe   # Modell und beide Wracks
build/win/game2.exe --test jet
build/win/game2.exe --script apps/game2/tests/munster/c160.uis --welt build/game2-stadt --munster WELT
build/win/game2.exe --munster-bilder ORDNER --nur fahr_c160,wrack_c160 --welt build/game2-stadt --munster WELT   # wrack_ nur auf Nachfrage
```

**Geprüft**: `modeltool --pruefen` 0 Befunde in allen 21 Stellungen; `game2 --test jet` 10 072 Prüfungen (Start, Flug, Landung, hineingehen, ein Flug mit
gesichertem Wolf, was von allen Arten hineinpasst, beide Transporter nebeneinander mit je einem Fahrzeug, der Weg hinaus über die ebene Rampe, Triebwerke einzeln aus, das Heck nach dem Brand),
die Zeilen von Eurofighter und A400M wie vorher; `flug`, `panzer`, `munster`, `anhaenger`, `militaer`, `menu`, `daten` ohne Befund; die Fensterskripte `c160`,
`a400m`, `fracht`, `jet`, `militaer`, `munster`; `--munster-schlacht` Zeile für Zeile wie vorher bis auf die beiden neuen Fahrzeuge; `--sums` der Stadt
unverändert (`welt=c403816dac1bf0a1`, `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `werkbank=7ebf31e3e8d20e67`); `check --quick`; `jet` unter
Linux (WSL). Gebrochen, und die Tests fanden es: Laderaum zu breit und zu tragfähig, beide Sperren auf einer Ebene (LKW HX, Boxer, Bradley und Sherman bleiben
vor der A400M hängen), der Hinweis stumm, ein Propeller steht, das Tor an seinem alten Scharnier (der HMMWV 26 cm zu hoch), `FEDER_JE` weg (0,58 Grad schief, die Rampe zu hoch), zu viel Leistung (576 km/h),
`WRACK_HECK` weg (das Heck 3,2 m im Boden; der erste Test dazu maß mit denselben Zahlen wie das Spiel und fand nichts, jetzt misst er am Wrack-Modell).

**Offen**: Von Hand geflogen hat sie noch niemand. Im Gefecht fährt der HMMWV hinter ihrer Rampe los und bleibt neben ihr stehen, wie der Wolf neben der A400M:
die Fahrer weichen abgestellten Flugzeugen nicht aus. A400M ohne `WRACK_HECK` und `FEDER_JE`: ihr abgerissenes Heck ist nicht nachgemessen. Ein Triebwerk
aus dreht sie im Flug nicht zur Seite (wie bei der A400M). Den Klang teilt sie mit der A400M.

## Das Aufklärungsflugzeug Pegasus (Stand 22.12.2026)

Der Wunsch: „Und den Pegasus-Aufklärungsflieger. Mit Kommandozentrale im Inneren. Das Flugzeug soll dann auch wirklich aufklären können.“ Vorbild ist
ein zweistrahliges Geschäftsreiseflugzeug mit Antennenverkleidungen, das Funk und Radar anhört. Es steht auf dem alten Vorfeld (x = -981, z = 365).

**Das Flugzeug** (`content/fahrzeuge/pegasus*.jfs`): 30,3 m lang, 28,7 m Spannweite, 7,8 m hoch; gepfeilter Tiefdecker mit Winglets, T-Leitwerk, zwei
Triebwerke am Heck, Fahrwerk zum Einziehen, die lange flache Verkleidung unter dem Rumpf, Wülste an den Seiten, Blattantennen auf Rücken und Bauch.
Mattes Grau mit Platten und Gebrauchsspuren, nur eine Nummer. Die Tür klappt mit ihrer Treppe herunter. Zwei Wracks (beschädigt, ausgebrannt).

**Innen** (Kabine etwa 13 m lang): Cockpit mit zwei Piloten, Teeküche an der Tür, vier Pulte an den Wänden, Gestelle mit Geräten, der Platz der Leitung
mit dem großen Lagebild, eine Ruheecke, Lampen in kühlem Licht (`schirme::licht`: fünf Punktlichter ohne Schatten, nur wenn das Auge nah ist). Die Pulte,
ihre Augen und Bildschirme stehen als Zahlen in `pegasus_masse.jfs` (`PULTE`, `PULT_AUGE`, `SCHIRME_PULT`, `SCHIRME_LEITUNG`); der Laufboden und
seine Wände sind Kästen in `pegasus.rs` (`KASTEN`): wer das Modell ändert, passt sie an. Zu Fuß schaut man in der Kabine aus den eigenen Augen: hinter
der Figur ist dort nur Wand.

**Die Bildschirme leben** (`src/schirme.rs`): fünf Bilder (Lage, Funde, Klangbild, Signale, Flug), gemalt aus dem Zustand des Spiels, höchstens alle
sieben Bilder des Spiels eines davon, gemalt und nach BC7 gepackt (eigener schneller Packer, nur Modus 6) von einem Faden im Hintergrund.

**Die Regel der Aufklärung** (`game2_core/aufklaerung.rs`, ohne Bild): eine Spielregel, keine Nachbildung echter Technik.
- Wer spricht, kann gefunden werden. Fahrzeuge der anderen Seite senden ab und zu Funk, fahrend öfter, im Gefecht noch öfter; wer ein Radar hat, auch damit.
  Ein stilles Fahrzeug und ein Wrack hört niemand.
- Jede Sekunde einer Sendung gibt eine **Peilung**: eine Richtung mit Fehler, keine Entfernung (nur grob, wie laut es ist). Peilungen von verschiedenen Orten
  kreuzen sich. 150 s um einen stehenden Panzer: Ellipse 165 m, 30 m daneben. Dieselbe Zeit gerade auf ihn zu: 1402 m, 1302 m daneben.
- Ein **Fund** wächst von „Signal“ über „Kettenfahrzeug“ zum Fahrzeug, geht mit ihm mit, solange man ihn hört, wird mit dem Alter größer und blasser und
  ist nach 180 s vergessen. Höhe hilft, Wald und Hügel dazwischen dämpfen.
- Die Besatzung arbeitet allein (erster Name nach etwa 65 s), der Spieler am Pult schneller (35 s). Nach vier Minuten um den Platz sind 11 von 11
  gefunden und erkannt, in der Mitte 22 m daneben.
- **Übung** ohne Gefecht: Die Fahrzeuge der anderen Seite, die auf dem Platz stehen, senden ab und zu, einige fahren eine kleine Runde.
- Die Funde gehören der Seite des Spielers, auch der roten. Der Pegasus fliegt für den, der einsteigt.

**Am Pult** (F2, noch einmal F2: das nächste): W S Fund wählen, linke Maustaste halten: abhören, 1 2 3 den Namen nach dem Klangbild, B auf die Karte,
T Funk oder Radar, A D ein Himmelsviertel, V Kreis oder Rennbahn. E: aufstehen (nur am Boden). **Fliegen** (F1): wie der Jet, sanfter; V schaltet den
Autopiloten (W S Höhe, A D Radius), B die Anflughilfe, T am Boden Tür und Treppe, in der Luft das Fahrwerk, X Täuschkörper im Gefecht. Verlässt der
Spieler das Flugzeug mit Bild ab in der Luft, kreist die Besatzung weiter und findet weiter.

**Wo man die Funde sieht**: auf der Karte (M) mit Ellipse, Raute, Zeichen, Sicherheit und Alter; ein Klick nahe einem Fund setzt die Marke darauf. Aus dem
Pegasus geht sie mit dem ganzen Platz auf und hat zwei Knöpfe mehr: Kreis und Rennbahn legen die Bahn des Autopiloten. In den anderen
Fahrzeugen stehen die sechs nächsten Funde klein im Bild und als Striche am Kompass. Auf der Karte der Haubitzen richtet eine Ziffer das Rohr auf den Fund.
Im Gefecht drehen Besatzungen ohne Ziel den Turm zu einem Fund in 900 m, und wer einen neuen Weg sucht, nimmt einen Fund in 1400 m zuerst
(`panzer_ki.rs`, `hinweis`). Fliegt kein Pegasus, gibt es keine Funde, und die Schlacht (`--munster-schlacht`) läuft Zahl für Zahl wie vorher.

**Neue Marken auf der Karte**: `spielerkarte.rs` hat `MARKEN` (für alle) und `BAHNEN` (nur im Pegasus), `arten()` zählt, was jetzt geht. Eine weitere Art von
Marke kommt als eigene Liste daneben; gezeichnet wird, was ein Flugzeug weiß, in seiner eigenen Datei (`pegasus_hud::karte`).

```sh
build/win/game2.exe --test pegasus       # weiter, kreisen, Start, Landung (dazu kabine, aufklaerung)
build/win/game2.exe --munster-bilder DIR --nur peg_kabine,peg_pult --welt build/game2-stadt   # auch peg_stand, peg_leitung, peg_flug, peg_landung
python apps/game2/tools/munster.py --skripte pegasus --spiel build/win/game2.exe
python apps/game2/tools/munster.py pegasus                # das Flugzeug und seine Wracks backen
```

**Geprüft**: `modeltool pegasus.jfs --pruefen` 0 Befunde in 17 Stellungen (Ruhe, Fahrwerk in zehn Stufen, Tür und Treppe, Ruder an beiden Anschlägen) und in beiden
Wracks (intakt 111 744 Dreiecke). `--test pegasus` 22, `kabine` 50 (Start nach 651 m, Kreis 40 m daneben, Landung mit 0,1 m/s Sinken; über die Treppe
hinein, auf jeden Platz, hinaus), `aufklaerung` 73, dazu `jet`, `flug`, `panzer`, `munster`, `anhaenger`, `militaer`, `menu`, `daten` ohne Befund; unter Linux
(WSL) `jet`, `pegasus`, `kabine`, `aufklaerung` mit derselben Summe der Funde (`0xf72ad4cf419c9913`). Fensterskripte `pegasus`, `karte`, `haubitze`,
`a400m`, `fracht`, `jet`, `militaer`, `munster`. `--sums` der Stadt unverändert, `check --quick`. Absichtlich gebrochen und gefunden: Kreis 400 m daneben,
kein Vergessen, der Spieler langsamer als die Besatzung, Funde für die falsche Seite, ein Wrack, das im Gefecht sendet, Marken, die nicht einrasten, die Kamera in
der Kabine hinter der Figur. Ein Bildschirm neu kostet den Faden 6 bis 50 ms (Entwicklungsbau), das Bild des Spiels nur das Hochladen.

Zwei Hinweise der C-160 nachgeprüft: mit einer strengen Kopie der Passprüfung (Gelenke dürfen nur 3 mm in ihren Träger) ragte die Strebe des Bugfahrwerks
eingefahren 33 mm in die Konsole des Cockpits, sie ist jetzt kürzer; übrig sind Bolzen, Scharniere und anliegende Kanten bis 13 mm. `WRACK_HECK`: nach einer
Explosion steht das abgerissene Leitwerk auf dem Boden (vorher rund 1,4 m darin), `--munster-bilder DIR --nur peg_wrack`.

**Offen**: Von Hand geflogen und gespielt hat es noch niemand. Die Karte der Haubitzen zeigt wie bisher auch ohne Pegasus alle Fahrzeuge als Dreiecke; damit der
Pegasus dort gebraucht wird, müsste sie nur Gesehenes zeigen (nicht geändert). Auf der Übersicht liegen dicht stehende Funde übereinander, ihre Namen
erscheinen erst näher heran. Die beiden Bildschirme am Tisch der Leitung sind breiter als ihr Bild. In der Luft kann man in der Kabine nicht umhergehen, nur
die Plätze wechseln.

## Geländewelle: das Tal um die Stadt (Stand 23.12.2026)

(Fertig und geprüft am 23.12.2026.) Rings um die Stadt liegt ein Flusstal: Felder, Wiesen, Obst, Wälder an den Hängen, die Kalme, zwei Landstraßen, die Bahn bis in ihre Tunnel. Man kann
überall hingehen und hinfahren, bis 1 500 m von der Mitte. Dahinter geht das Land im Bild weiter bis zum Dunst.

| Datei | Inhalt |
|---|---|
| `game2_core/tal.rs` | das Tal in Zahlen, ohne Bild: `Werk` (was wo liegt), `Tal` (Höhen und Farben alle 2 m, alles was wächst, Bänder, Kollision) |
| `src/bild_tal.rs` | zeichnet es: Gelände, Bänder, Schwellen und Schienen, Bäume, der Wald dahinter, was die Augen im Wald sehen |
| `src/bild_belag.rs` | rechnet drei Texturen beim Laden: Landstraße mit Fahrspuren, Schotter, Wellen |
| `content/landschaft/*.jfs` | die Modelle (`tal_*` in `modelle.txt`): Bäume, Sträucher, Tunnel, Heuhaufen, Garben, Masten, Schlagbaum, die fernen Dörfer |
| `content/landschaft/land.bin`, `tools/landschaft.py` | je Meter der Stadtzellen, was dort liegt (gebaut, Land, Feld, Fahrbahn und ihr Rand, Bahn, Fluss und die Punkte gleich hinter seiner Mauer, Rasen des Parks, Schloss), aus dem Plan |
| `game2_core/landstrasse.rs` | nur noch der Verlauf der Straße nach Erlenried und die Kollision des Tals (`boden`) |

**Der Boden.** Ein Raster von 2 m über ±1 536 m. In den Zellen der Stadt und unter den Straßen ist es `hoehe` auf das letzte Bit, draußen kommen
Ackerraine, Mulden und Gräben dazu (im Mittel 17 cm, höchstens 0,9 m neben den freigegebenen Höhen). Die Kollision sind dieselben Dreiecke, die das
Bild nah zeigt. Unter dem, was die Stadt gebaut hat, geht das gezeichnete Gelände wenige Zentimeter bis 120 m tiefer, je nachdem, was darüber liegt:
So stößt es überall dicht an und schaut nirgends heraus, auch nicht vor den Ufermauern: Deren Stirn steht nur 5 cm vor der Linie des Plans, und so nah
dahinter kann ein Punkt der Wiese liegen; das Gelände fällt dort 120 m auf einen Meter, sonst stand es als grünes Dreieck vor der Mauer. Die Wiesen
reichen bis an Bordstein und Bankett auf `hoehe`, unter dem Schotter der Stadt folgt es dem Gleis (vor dem Nordtunnel liegt das einen Meter tiefer als
der Boden daneben), im Teich des Schlossparks geht es unter dessen Grund, unter dem Schloss und seinem in den Hang geschnittenen Vorplatz 9 m tief. In
der Kollision trägt in den Zellen der Boden der Stadt, nur über dem Tunnel, wo sie nichts hat, der des Tals. Hinter ±1 536 m rechnet `fern` die Hänge
weiter (Raster 16 und 64 m), bis 18 km.

**Was darauf liegt.** Gewanne von etwa 215 m mit gemeinsamer Pflugrichtung, darin Streifen: Roggen, Stoppeln mit Garben, Acker, Klee, Wiesen mit
Heuhaufen in Schwaden; Obst und Gärten am Stadtrand nach dem Plan. Die Farben der Felder sind Farben des Geländes (`TerrainSource::tints`), auch das
Gras darauf nimmt sie an. Wo es wächst, sagt eine Maske auf den Meter genau (`Tal::maske`); im Schlosspark liegt eine Wiese über dem Rasen der Stadt,
an den Wegen gemäht. Die Bäume stehen nach einem festen Würfel je Rasterzelle, unter Windows und Linux gleich.

| | |
|---|---|
| Gewächse im Tal | 89 400, davon 50 100 hohe Bäume im Bestand |
| dahinter | 81 100 Waldstücke, nur ferne Bilder |
| Baumarten | Buche, Eiche, Fichte (je am Rand und im Bestand mit hoher Krone), Birke, Linde, Apfel, Birne, Weide, Pappel, Sträucher |
| Stufen eines Baums | nah bis etwa 56 m, zwei gröbere bis etwa 140 m, dann ein Bild aus 8 × 8 Richtungen der oberen Halbkugel |
| Texturen | 46 MB auf der Grafikkarte |

**Im Bestand** sind die Stämme hoch und kahl. Dort ist es dunkel wie unter Bäumen; die Belichtung steigt mit der Tiefe im Wald bis auf das 2,7-fache
(`Tal::waldtiefe`), allein nach dem Ort, also in jedem Bild gleich.

**Der Fluss** ist eine Fläche von Rand zu Rand der Welt auf `Gelaende::wasser(z)`, auch durch die Stadt. Seine Wellen treiben mit 0,5 m/s flussab
(`Detail::flow` in render3d). Draußen stehen Schilf, Weiden und Pappeln am Ufer; hinein kommt man nicht, die Kollision endet am Wasser.

**Die Bahn** liegt außerhalb der Stadtzellen auf einem Planum mit Gräben, darauf Schotter, Schwellen, Schienen und alle 48 m ein Telegrafenmast. Bei z
−408 und z 980 gehen beide Gleise in Tunnel: Portale aus Bruchstein mit Flügelmauern, dahinter 7 m Gewölbe, dann Schwarz. Die Straße nach Lindenhof
führt über den nördlichen.

**Der Rand der Welt** ist ein Dickicht aus Sträuchern, zwei tief. Wo eine Landstraße hinausführt, steht ein geschlossener Schlagbaum.

**Wetter.** Der Nebel am Morgen liegt im ganzen Tal auf den Uferwiesen statt nur an der Stadt (`luft.rs`), der Dunst und das Wetter Nebel füllen das
Tal; die Hänge stehen darüber. Im Wald ist die Belichtung bei Nebel kleiner (1,7-fach), denn sein Licht kommt von allen Seiten.

### Was render3d dafür kann

[RENDER3D.md](RENDER3D.md): Farben des Landes (`TerrainDesc::tints`), Pflanzen, die sie annehmen (`PlantKind::land`), fließendes Wasser
(`Detail::flow`), getönte Impostoren (`add_impostor_tinted`) und ihre vorgerechneten Stufen (`ImpostorBake::levels`), ausgeschnittene Blätter in zwei
Schritten (`Scene::set_mask_first`: erst was sie bedecken, dann einmal das Licht). Ohne diese Schalter ist jedes Bild Byte für Byte das alte.

### Kosten

Zeit der Grafikkarte je Bild, 1920 × 1080, RTX 2070 SUPER, Release, Welt a4, klarer Morgen; abwechselnd ohne und mit Tal (`--ohne-tal`), je drei Läufe
bei sonst ruhender Karte, der kleinste Median aus zwölf Bildern. Ziel (S39): 12,1 ms.

| Blick | ohne Tal | mit Tal | davon Schatten |
|---|---|---|---|
| Markt | 5,1 ms | 4,9 ms | 1,1 ms |
| Terrasse des Schlosses über Stadt und Tal | 4,7 ms | 4,9 ms | 0,9 ms |
| 16 m über dem Schlosspark | 5,3 ms | 5,5 ms | 0,8 ms |
| Bahnsteig nach Süden | 3,7 ms | 4,6 ms | 0,7 ms |
| Alte Brücke flussauf | 4,1 ms | 4,8 ms | 0,5 ms |
| Uferwiese im hohen Gras | 3,0 ms | 5,1 ms | 0,4 ms |
| Waldrand, die Stadt dahinter | 3,4 ms | 6,7 ms | 1,9 ms |
| mitten im Wald | 2,0 ms | 10,7 ms | 5,4 ms |

Ohne das Tal ist draußen leeres Land. Im Wald kostet der Schatten der Kronen die Hälfte; die zwei Schritte der ausgeschnittenen Blätter
(`set_mask_first`) sparen dort 4 ms (14,5 auf 10,4). Speicher am Markt (`--speicher`): Grafikkarte 2 107 auf 2 428 MB, Arbeitsspeicher 530 auf 673 MB.
Das Tal rechnet beim Laden 3 bis 5 s auf allen Kernen, neben dem Laden der Stadt her.

### Geprüft

| Prüfung | Ergebnis |
|---|---|
| `--test tal`, Windows und Linux | 32 von 32, Summe des Tals auf beiden `5201545fd3821389` |
| 27 absichtliche Fehler (Boden 2 cm zu hoch, Ufermauer fehlt, Baum auf der Straße, Gras im Tunnel, ein Keil Wiese vor der Ufermauer, Tal über dem Vorplatz, ein Bit anders ...) | jeder fällt auf |
| `--test boden` auf der Stadt a4 | 13 von 13; neu: meldet jede Stelle, an der das Tal über dem liegt, was die Stadt gebaut hat |
| `grenzen`, `gelaende`, `fahrten --nur land` | 98, 9 401, 252 ohne Fehler; die beiden letzten auch unter Linux |
| `daten`, `welt`, `spiel`, `bild`, `auto`, `takt` | ohne Fehler |
| `render3dtest` (shaders, look, detail, terrain, plants, impostor, lods, celllods), Windows und Linux, dazu WebGPU in Chromium | ohne Fehler |
| Truppenübungsplatz, 14 Bilder gegen das alte Programm | gleich; `11_dorf` und `02_heide_weit` streuen in fünf Punkten, das alte Programm gegen sich selbst ebenso |
| alle 40 Modelle des Tals mit `--pruefen` (`tests/landschaft_passung.uis` im modeltool, `--modelle modelle.txt --nur tal_`) | 0 Befunde |
| `tests/stadt/fahrten.uis` im Fenster, mit der Stadt a4 und dem Tal | bis zum Ende ohne Fehler |

Ruhe des Bildes im Gehen (`--ruhe --ruhe-teil orte`, Helligkeitsstufen von 255 zwischen zwei Bildern, die nicht von der Bewegung kommen):

| Ort | Flimmern | Pixel über 4 Stufen |
|---|---|---|
| über dem Schlosspark, die Stadt im Tal | 0,10 | 0,00 % |
| Schloss von der Straße | 0,18 | 0,04 % |
| Nordtunnel | 0,25 | 0,05 % |
| Schlossstraße über die Stadt | 0,28 | 0,08 % |
| Dorfrand von Erlenried | 0,29 | 0,18 % |

### Offen

- Neben einer Fahrbahn ohne Gehweg liegt die Wiese bis zu 12 cm unter dem Bordstein: Das Gelände hat einen Punkt je Meter.
- Gleich hinter der Ufermauer ist der Boden unter dem Gras dunkel, und ab 120 m Entfernung liegt dort ein schmaler dunkler Saum: So steil fällt das
  Gelände hinter ihr ab.
- Die Gärten und der Friedhof der Stadt haben noch ihren glatten, hellen Rasen ohne Gras; der Schotter im Bahnhof ist glatter als der draußen.
- Unmittelbar vor dem Auge flimmert Laub im Gehen noch sichtbar (Allee: 1,8 % der Pixel über vier Stufen).
- Schwächere Karten sind nur als Bild geprüft (`--klasse mittel`, `niedrig`), nicht gemessen; der Wald ist dort der teuerste Ort.
- `--test boden` läuft unter Linux nur mit einer echten Grafikkarte: Der Software-Treiber hat zu kleine Puffer für die Netze der Stadt, auch ohne Tal.
- Die Dörfer hinter dem Weltrand sind Umrisse, keine Orte.

## Munster: C-5 Super Galaxy, Geländestapler, Paletten und Versorgungsanhänger (Stand 22.12.2026)

Der Wunsch des Nutzers: „US Air Force C5 Super Galaxy Frachtflugzeug. Nicht verkleinert, Originalmaße. Dass man wirklich mit mehreren Fahrzeugen
reinfahren kann. + Ein Gabelstapler (einer von diesen extra starken Militärstaplern) + Paletten und Militärboxen, die man in das Flugzeug einladen
und ausladen kann. Und ein Anhänger mit Supplies, den man an den Truck anhängen kann.“

**Das schwere Vorfeld** (`flugplatz.rs`: `SCHWER`, `SCHWER_STAND`, `PARK`, `STAPLER_STAND`, `VERSORGUNG_STAND`): Beton nördlich des alten Vorfelds, x −1021
bis −900, z 60 bis 330, mit eigenem Rollweg zur Bahn und Wendeflächen an beiden Bahnenden. Die C-5 steht bei (−960, 190) und schaut nach Norden. Hinter ihrer
Rampe warten zwei Wölfe hintereinander, jeder auf der Seite, auf der er im Laderaum steht, links dahinter ein Lkw mit dem Versorgungsanhänger, rechts der Platz der Lasten mit dem Stapler davor.

### Die C-5 (`content/fahrzeuge/c5*.jfs`)

75,31 m lang, 67,9 m Spannweite, 19,84 m hoch, 28 Räder. Der Laderaum ist 37 m lang, 5,8 m breit und 4,1 m hoch, vorn und hinten offen, 127 t. Keine
Hoheitszeichen und keine Schrift einer Luftwaffe, nur Nummern und Warnhinweise.

- **T** am Boden: Bugtor und Hecktüren gehen auf, sie kniet 1,15 m tief, dann kommen beide Rampen (`FOLGT` und `KNIET` in `c5_masse.jfs`), zusammen gut 20
  Sekunden; zu in umgekehrter Folge. Solange etwas auf einer Rampe steht, bleibt sie offen, und der Hinweis sagt es.
- **Hinein am Heck, hinaus am Bug.** Der Laderaum ist eine Angabe je Art (`fracht.rs`: `Laderaum`, `Bug` für den zweiten Ausgang) statt einer Rechnung nur für die
  A400M; die Transall steht als `C160` schon darin. Geprüft sind fünf Fahrzeuge mit zusammen 123,5 t, zwei davon nebeneinander. Was zu hoch, zu breit, zu lang oder zu
  schwer ist, hält eine Sperre am Fuß der Rampe auf, der Hinweis nennt Maß und Grenze.
- **V** sichert das Fahrzeug, in dem man sitzt, und wechselt ins Cockpit; bei offenem Laderaum übernimmt V das hinterste. Lkw und Anhänger werden zusammen gesichert.
- **Der Blick** von außen geht beim Hinauffahren nicht in das Heck: `Laderaum::himmel` nennt dessen Unterseite nur für die Kamera, Fahrzeuge stoßen nicht daran.
- **Wrack**: Birst sie, reißt das Leitwerk ab und liegt hinter ihr auf dem Boden (`WRACK_HECK` in `c5_masse.jfs`, `bauart.rs`; ohne die Angabe lag es 6 m darin).
- **Fliegen**: vier Triebwerke, Schubumkehr; mit S rollt sie am Boden rückwärts. Leer hebt sie nach 513 m ab, mit 120 t nach 787 m, die Landung braucht 580 bis
  610 m. Das ist viel kürzer als in Wirklichkeit, damit die Bahn des Platzes reicht.

### Der Geländestapler (`stapler*.jfs`) und die Lasten (`ladung.rs`)

16,8 t, Allradlenkung, geschlossene Kabine, zweistufiger Mast mit 3,5 m Hub, trägt 6 t. **W A S D** fährt. **B** wechselt an die Gabel: **1** heben, **2** neigen, **3**
Zinkenabstand, **W S** bewegt das gewählte Gelenk, **A D** die Gabel zur Seite, **B** wieder fahren. Vor einer Last sagt der Hinweis, was sie ist und wiegt, wie weit, wie
hoch und wie weit zur Seite noch fehlt, dann „B: anheben“.

- Eine Last ist ein eigener Starrkörper mit Taschen (`Tasche`). Die Zinken greifen, wenn beide in den Taschen stecken und mindestens 62 % der Tiefe darunter
  liegen, sonst schieben sie. Angehoben hängt die Last an einem Gelenk, was darauf steht, kommt mit. Mehr als 6 t hebt die Gabel nicht.
- In der Fahrt steigt die Gabel vor einer Rampe von selbst und sinkt dahinter auf die gewählte Höhe zurück (`vor_der_gabel`, `Panzer::gehoben`).
- Neun Sorten (`content/militaer/ladung.jfs --param art=NAME`, `SORTEN`): zwei Luftpaletten unter Netz (3 400 und 2 650 kg), zwei Holzpaletten, drei Kisten, Fass, Stromaggregat
  (7 400 kg, zu schwer für den Stapler). 41 Stück stehen auf dem Platz, gezeichnet als Instanzen; hundert ruhende kosten 0,03 ms im Takt.
- Im Flugzeug liegt eine Last frei, bis T den Laderaum schließt. Dann ist sie verzurrt und fliegt als Teil des Flugzeugs mit. Wird es zerstört, ist sie weg; **R**
  stellt alles zurück. Dasselbe gilt für A400M und C-160.

### Paletten, Kisten und Anhänger am Fallschirm

Der Nachtrag des Nutzers: Paletten und Fahrzeuge sollen auch per Fallschirm abgeworfen werden können. Es ist dasselbe System wie für die Fahrzeuge („Lasten am
Fallschirm“ oben, dieselben Tasten); aus A400M, C-160 und C-5.

- **Eine Last ist, was auf dem Boden des Laderaums steht, mit allem, was darauf steht** (`Ladung::stapel`, `verzurrt`). Der Pilot liest „Palette mit Kisten +2“ und das Gewicht
  zusammen. In der Luft ist die unterste der Körper am Schirm (`Halt::Schirm`), die anderen folgen ihr (`Halt::Auf`); unten sind alle wieder frei, und der Stapler hebt sie. In der
  Luft nimmt er nichts.
- **Zu tief abgeworfen** (härter als 8,5 m/s) werden sie zerdrückt: auf 62 % der Höhe, ohne Taschen für die Gabel, was oben stand, liegt daneben. **R** macht sie wieder heil.
- **Der Versorgungsanhänger** geht mit seiner Ladung und mit deren Gewicht (11,7 t). Vom Lkw löst er sich dabei; unten hängt der Lkw ihn mit V wieder an.
- Eine Kiste, die im Laderaum auf einem Fahrzeug steht, geht mit dem Fahrzeug. Im Flugzeug hält der verzurrte Anhänger seine Ladung auch mit offenen Bordwänden: Ohne das
  fiel sie durch die Pritsche auf den Boden des Laderaums und blieb beim Abwurf an Bord.
- **Die C-5** wirft nur am Heck ab, der Bug bleibt im Flug zu. Erst schwingen die Hecktüren auf, dann liegt die Rampe eben, nach 13,3 s. Lasten rollen mit 7 m/s hinaus statt
  mit 5,8 (`Laderaum::rollt`): Ihre Öffnung ist 15 m lang, das Dach darüber fällt nach hinten ab, langsamer käme der Lkw ihm auf 6 cm nahe.

### Der Versorgungsanhänger (`versorgungsanhaenger*.jfs`)

Tandemachser, 4,9 t leer, beladen mit zwei Luftpaletten und einer Holzpalette (6 830 kg). Der Lkw steht einen halben Meter davor: **V** hängt an und ab. Gezogen wird er wie
die Haubitze (`anhaenger.rs`), auch rückwärts, bis 74 Grad geknickt.

- **T** (zu Fuß daneben oder auf seinem Platz) lässt die drei Bordwände herab, dann lädt der Stapler von beiden Seiten. In der Fahrt gehen sie nicht auf. Steht eine
  Last über den Rand, gehen sie nicht zu, und der Hinweis sagt es.
- Geschlossen ist die Ladung mit dem Anhänger verbunden, offen liegt sie frei. Auf den Federn rutschte lose Ladung 14 cm je Sekunde: Die Kräfte der Räder stecken
  im Tempo des Anhängers, wenn der Löser die Reibung rechnet. Darum wird er mit offenen Wänden festgehalten, und die Last steht auf einem eigenen, unbewegten Boden.
  Beladen und geschlossen kroch er im Stand; jetzt holen ihn die Bremsen dorthin zurück, wo er stehen blieb. Wird er zerstört, liegt seine Ladung frei.

### Prüfen und Zahlen

```
build/win/game2.exe --test c5,ladung,versorgung,lasten --welt build/game2-stadt --munster WELT
python apps/game2/tools/munster.py --skripte c5 stapler lasten --aus WELT --spiel build/win/game2.exe
build/win/game2.exe --munster-bilder build/bilder --nur ladung --welt build/game2-stadt --munster WELT      # auch: versorgung, fahr_c5, kosten,
                                                                    # abwurf_palette, abwurf_tief, abwurf_c5, abwurf_neben
```

`c5.uis` lädt zwei Wölfe nebeneinander und fährt einen am Bug hinaus. `stapler.uis` holt eine Kiste aus der Reihe, setzt sie in der C-5 ab, lässt sie verzurren und holt sie
wieder heraus. Beide nennen Arten mit ihrer Nummer (`cmd 16 29` die C-5, `cmd 16 31` der Stapler): Kommt in `arten.rs` davor eine Art dazu, müssen sie mit. `cmd 32 N` (nur
in Skripten) stellt das eigene Fahrzeug samt Last N Meter hinter die Rampe der C-5. `lasten.uis` wirft aus der C-5 einen Stapel ab, liest, was der Pilot liest, hebt ihn unten mit
dem Stapler an und wirft dann alles nacheinander (`cmd 28 3` die beladene C-5 in der Luft, `cmd 28 4` der Stapler, die Zinken unter der letzten Palette).

**Bildzeit** (`--munster-bilder … --nur kosten`, Release, RTX 2070 SUPER, Median, vorher und nachher abwechselnd je zweimal): am Vorfeld 4,08 und 4,08 ms vorher, 4,58 und
4,71 ms jetzt (GPU 3,6 und 4,0 ms), am Platz der Lasten 4,36 und 4,14 ms vorher, 4,64 und 4,69 ms jetzt (GPU 3,7 und 4,1 ms), auf der Heide unverändert 7,7 ms. Der Takt der
Regeln kostet 0,74 bis 0,76 ms statt 0,54 bis 0,80 ms. „Vorher“ ist dasselbe Programm auf der Welt ohne diese Modelle und ohne das neue Vorfeld. Nebenan liefen Builds, einzelne
Läufe waren davon gestört (Heide einmal 13,8 ms).

**Prüfung der Modelle** (`modeltool --pruefen`): C-5, Stapler und Anhänger 0 Befunde, heil und als beide Wracks, jedes Gelenk an beiden Enden und dazwischen; alle neun Lasten 0 Befunde.
Die Prüfung erlaubt einem Gelenk 6 cm in dem, woran es hängt. Eine strenge Kopie mit 3 mm zeigt an der C-5 außer Angeln und Wellen nur Kanten von Rampen und Türen, die
1 bis 5 cm in ihrem Rahmen stecken; durch eine Wand geht nichts.

**Der Abwurf in Zahlen** (`--test lasten`, 295 Prüfungen, 5 s; `abwurf` für die Fahrzeuge):

| | A400M | C-160 | C-5 |
|---|---|---|---|
| jede der neun Lasten aus 300 m: Aufsetzen | 6,4 bis 6,6 m/s | 6,4 bis 6,6 m/s | 6,4 bis 6,6 m/s |
| neben der Vorhersage | 1 bis 2 m | 4 bis 5 m | 4 m |
| kleinster Abstand im Laderaum und unter dem Heck | 0,12 m | 0,07 m (das Stromaggregat füllt ihn fast) | 0,12 m |

Die 0,12 m sind die Höhe der Rollen über dem Boden, sonst kommt nichts näher. Ein Stapel aus vier (1 458 kg, 2,72 m hoch) verrutscht in der Luft 1 mm und beim Aufsetzen 11 mm. Acht
Luftpaletten zu zweit nebeneinander, Taste gehalten: eine je Sekunde, nächster Abstand 1,0 m, die C-5 ruckt mit 0,06 g. Der beladene Anhänger (11,7 t) steht unten heil, seine Ladung
unverrutscht, und der Lkw zieht ihn weg. Aus 45 m sind alle vier eines Stapels zerdrückt. Zweimal derselbe Abwurf gibt dieselbe Summe, unter Windows und Linux (`6cecfe959941fa46`; bis zur Physik-Korrektur vom 23.12.2026 `b2f6d353713f47e4`).
Neunzehn Regeln sind je einmal gebrochen worden, alle hat `lasten` gefunden.

**Geprüft** (die C-5, vor dem Abwurf): `game2 --test` `jet` (9980), `flug` (289), `panzer` (2108), `munster` (1214), `anhaenger` (98), `militaer` (110), `menu` (3315), `daten` (55), `ladung` (108),
`c5` (58) und `versorgung` (29) ohne Befund; alle 17 Fensterskripte des Platzes; unter Linux (WSL) `jet`, `c5`, `ladung`, `versorgung`, `anhaenger`; `check --quick`; `--sums` der Stadt
unverändert (`welt=c403816dac1bf0a1`, `nachbau=f20f4499a36535d3`, `leute=e09b31bf9af18002`, `werkbank=7ebf31e3e8d20e67`). Die neuen Prüfungen sind einmal gebrochen: ohne
`himmel` steckt der Blick an 7 bis 9 von 48 Stellen im Heck, ohne das Zurücksinken steht die Gabel hinter der Rampe 32 cm hoch und schiebt die Kiste, ein umgesetzter Stapler
fährt mit den alten Körpern seiner Gabel im Bogen. `tiger.uis` zählte schon vorher zwei Fahrzeuge zu wenig.
Mit den Fahrzeugen der anderen Transporter steht dort jetzt 35 gegen 15; `anhaenger.uis` stellt den Spieler mit `cmd 16 125` (100 + Art: das letzte dieser Art) an seine Haubitze, statt
die Fahrzeuge bis zu ihr zu zählen.

**Geprüft** (alles zusammen, mit `claude/mil3` und dem Abwurf, auf einer Welt mit allen Modellen): 35 der 36 Gruppen von `game2 --test` ohne Befund (`tausch` läuft nur
auf dem Marktviertel und wurde übersprungen), darunter `jet` (10087), `abwurf` (657), `lasten` (295), `ladung` (108), `c5` (70) und `versorgung` (29); alle 22 Fensterskripte des Platzes; `check --quick`; `--sums` der Stadt unverändert;
unter Linux (WSL) `jet`, `abwurf`, `ladung`, `aufklaerung`, `lasten`, `versorgung` und `c5`. Dabei gefunden und behoben: Neben der Tür der C-160 stand nicht, dass man einsteigen kann.

**Offen**: Niemand ist sie bisher von Hand geflogen oder hat von Hand geladen. Eine Last im Laderaum lässt sich nicht einzeln verzurren, erst T sichert alle.
Der Stapler stapelt nach Augenmaß, eine Marke für die Stelle, an der eine Last stehen wird, gibt es nicht.
Zerdrückte Lasten sind dasselbe Modell, flacher und schief gezeichnet. Auf dem Pad liegt die Gabel nicht, sie braucht die Tastatur.

## Die Modellliste (Stand 22.12.2026, in Arbeit)

Der Wunsch: die Liste der Fahrzeuge, Flugzeuge und Waffen (`31_Modellliste.md`) nacheinander abarbeiten; der Fahrzeugplatz wird dafür nicht breiter,
die Fahrzeuge stehen enger. Modelliert nach `PANZER.md`, `FAHRZEUG.md` und `WAFFE.md`, jedes mit zwei Wracks, die Passungsprüfung ohne Befund.

**Der Platz.** Zwei Reihen (z = 766 und 816), immer 360 m breit: bis zwanzig Fahrzeuge stehen wie früher, bei 57 sind es 12,9 m von Mitte zu Mitte
(`app.rs` `stellplatz`). Der Heliport hat auf derselben Fläche fünfzehn statt acht Landeplätze (47 × 55 m Abstand, `munster.rs` `PADS`). Neue Jets
stehen auf einer eigenen Flugzeugreihe nördlich des Vorfelds (`flugplatz.rs` `LINIE`), einer neben dem anderen mit 7 m Luft.

**Im Gefecht warten sie.** Was aus der Liste kommt (`Art::aus_der_liste`: alles nach dem Versorgungsanhänger in der Tabelle), bleibt auch im großen Gefecht auf dem
Platz stehen, ohne eigene Besatzung, und zählt nicht für den Sieg (`Art::wartet`). So bleiben beide Seiten so stark, wie sie waren; fahren und
fliegen kann der Spieler alles, auch im Gefecht.

**Fahrzeuge und Flugzeuge:**

| Gerät | Datei | was es kann |
|---|---|---|
| 2S19 Msta-S | `2s19_msta_s` | Panzerhaubitze, 152 mm, Feuerleitkarte wie die PzH 2000 |
| AS90 | `as90` | Panzerhaubitze, 155 mm mit 39 Kaliberlängen, langsamer Turm; Feuerleitkarte wie die PzH 2000 |
| M109A7 Paladin | `m109a7_paladin` | Panzerhaubitze, 155 mm mit 39 Kaliberlängen, auf dem Fahrwerk des Bradley |
| BREM-1M | `brem_1m` | Bergepanzer auf der Wanne des T-90: Kran, Schild, Seil; repariert, was neben ihm steht |
| NH90, NH90 Caïman | `nh90`, `nh90_caiman` | Transporthubschrauber ohne Waffen, Kabine mit Klappsitzen, Schiebetüren, Heckrampe |
| Merlin HC4 | `merlin_hc4` | großer britischer Transporthubschrauber: drei Triebwerke, fünf Blätter, 16 Sitze, Heckrampe |
| H145M | `h145m` | leichter Hubschrauber auf Kufen, der Heckrotor in einem Ring: Schiebetüren, Hecktüren, 8 Sitze |
| UH-60M Black Hawk | `uh_60m_black_hawk` | amerikanischer Transporthubschrauber: zwei Schiebetüren, keine Rampe, 12 Sitze; der Heckrotor liegt 20 Grad schräg (`HECKROTOR_NEIGUNG`) |
| Mi-8AMTSch, Mi-8 | `mi_8amtsch`, `mi_8` | Transporthubschrauber mit 18 Sitzen: der eine mit Heckrampe und Raketenbehältern zum Ansehen, der andere mit zwei Hecktoren |
| C-130J | `c_130j` | viermotoriges Transportflugzeug, sechsblättrige Propeller: Laderaum 12,3 m lang, 3,0 m breit, 2,74 m hoch für leichte Fahrzeuge, Abwurf durch das Heck |
| An-26 | `an_26` | kleines Transportflugzeug mit zwei Propellern: Laderaum zum Hineingehen, mit 1,85 m zu niedrig für jedes Fahrzeug im Spiel; seine Rampe schwenkt nur (beim Vorbild gleitet sie zum Abwerfen auch unter den Rumpf) |
| Rafale | `rafale` | zwei Triebwerke, Deltaflügel mit Entenflügeln: Kanone, zwei und vier Flugkörper gegen Luftziele, vier Lenkbomben, Bremsschirm |
| Il-76MD | `il_76md` | vierstrahliges Transportflugzeug: Laderaum 20 m lang, 3,45 m breit, 3,4 m hoch für 47 t, Rampe mit klappbaren Auffahrten, Schubumkehr, Abwurf durch das Heck |
| Su-35S | `su_35s` | zwei weit auseinander liegende Triebwerke, Doppelleitwerk: Kanone, sechs Flugkörper gegen Luftziele, vier Lenkbomben; bremst mit beiden Seitenrudern |
| F-16AM | `f_16am` | ein Triebwerk mit Einlauf unter dem Bauch: Kanone, vier Flugkörper gegen Luftziele, vier Lenkbomben, fester Tank unter dem Rumpf |
| F-35A | `f_35a` | ein Triebwerk, Kanone, zwei Meteor-ähnliche Flugkörper, zwei Lenkbomben hinter Schachttoren |
| F-35B | `f_35b` | wie die F-35A, ohne Kanone; schwebt (V) auf Hubgebläse und Schwenkdüse |
| IMR-3 | `imr_3` | Räumpanzer auf der Wanne des T-90: Schild in zwei Flügeln, Teleskoparm auf drehbarer Kabine |
| Challenger 2 | `challenger_2` | Kampfpanzer, 120 mm mit gezogenem Rohr, zwei Munitionsarten |
| Leclerc | `leclerc` | Kampfpanzer: leicht und schnell, 120-mm-Kanone mit Ladeautomat, zwei Mann im Turm |
| FV510 Warrior | `fv510_warrior` | Schützenpanzer: 30-mm-Kanone mit zwei Ladestreifen zu drei Schuss, langsam und genau |
| BMP-2 | `bmp_2` | Schützenpanzer: 30-mm-Kanone, ein Lenkflugkörper auf dem Turmdach |
| VBCI | `vbci` | Schützenpanzer auf acht Rädern: 25-mm-Kanone, Ein-Mann-Turm, Heckrampe |
| BREM-1 | `brem_1` | Bergepanzer auf der Wanne des T-72: Kran links, Schild, Seil; repariert, was neben ihm steht |
| IMR-2 | `imr_2` | Räumpanzer auf der Wanne des T-72: Schild in zwei Flügeln, Teleskoparm mit Greifer neben der Kabine |
| FMTV M1083 | `fmtv_m1083` | amerikanischer Lastwagen, drei Achsen, Plane und Bordwände; füllt Munition auf |
| M-SHORAD | `m_shorad` | Flugabwehr auf acht Rädern: 30-mm-Kanone, vier kleine Flugkörper (die zwei großen sind nur zum Ansehen), vier Radare |
| VBL | `vbl` | kleiner französischer Spähwagen, 12,7-mm-MG offen über der Dachluke |
| CAESAR | `caesar` | 155-mm-Haubitze auf einem Lastwagen: schwenkt nur 17 Grad zu jeder Seite; der Sporn senkt sich, sobald das besetzte Fahrzeug steht (`nutzen: "sporn"`) |
| EBG | `ebg` | französischer Pionierpanzer auf der Wanne des AMX-30: Räumschild, Baggerarm mit Löffel |
| Serval Mistral | `serval_mistral` | gepanzerter Geländewagen: zwei Flugkörper gegen Fliegendes, daneben ein 12,7-mm-MG |
| 2S22 Bohdana | `2s22_bohdana` | 155-mm-Haubitze auf einem achträdrigen Lastwagen: schwenkt 30 Grad zu jeder Seite, zwei Stützen am Heck senken sich im Stand |
| Kosak-2 | `kosak_2` | gepanzerter Geländewagen mit acht Sitzen, 12,7-mm-MG in der Dachluke |
| GBC 180 | `gbc_180` | französischer Lkw mit Motorhaube und drei Achsen: Plane, Bordwände, MG über dem Fahrerhaus; bringt Munition |
| SPRAT | `sprat` | Brückenleger auf fünf Achsen: 26 m Brücke in zwei Hälften, sie fährt nach vorn hinaus |
| KrAZ-6322 | `kraz_6322` | ukrainischer Lkw mit langer Haube und drei Achsen: Plane, Bordwände, Bänke, MG über dem Fahrerhaus; bringt Munition und zieht Anhänger |
| MTU-20 | `mtu_20` | Brückenleger auf der Wanne des T-55: 20 m Brücke, deren Enden auf ihr gefaltet liegen |
| Panzir-S1 | `panzir_s1` | Flugabwehr auf Rädern: vier 30-mm-Rohre, zwölf Raketen, die nur Fliegendes suchen, zwei Radare |
| Stormer HVM | `stormer_hvm` | Flugabwehr auf Ketten: acht Starstreak in einem Werfer auf dem Dach, ohne Radar |
| Foxhound | `foxhound` | leichtes geschütztes Radfahrzeug, L7A2 im Drehring |
| Tigr-M | `tigr_m` | geschütztes Radfahrzeug, 12,7-mm-MG im Drehring |
| MAN SV | `man_sv` | Lkw mit zwei Achsen: Plane, Bordwände, L7A2 über dem Fahrerhaus; bringt Munition und zieht Anhänger |
| KamAZ-5350 | `kamaz_5350` | Lkw mit drei Achsen: Plane, Bordwände, Bänke, PKP über dem Fahrerhaus; bringt Munition und zieht Anhänger |
| CRARRV | `crarrv` | Bergepanzer auf der Wanne des Challenger: Kran, Schild, Seil; repariert, was neben ihm steht |
| Spike LR2, Kornet-EM | `spike_lr2`, `kornet_em` | Flugkörper auf dem Dreibein, ein Mann dahinter, dreht ringsum |
| Stugna-P, Akeron MP, Mistral 3 | `stugna_p`, `akeron_mp`, `mistral_3` | die der Ukraine (der Richtschütze ein paar Schritte daneben am Bildschirm) und Frankreichs; die Mistral 3 auf ihrem Mast gegen das, was fliegt |
| Pickup, Doppelkabine | `pickup_doppel` | ziviler Pickup, unbewaffnet: vier Türen, Haube und Heckklappe gehen auf, kurze Pritsche, Überrollbügel |
| Pickup, Einzelkabine | `pickup_einzel` | der alte Pickup: zwei Türen, lange Pritsche, nur die Hinterräder treiben |
| Schwerer Pickup | `pickup_schwer` | Zwillingsreifen hinten, Werkstattaufbau mit sechs Klappen, offene Mitte mit Heckklappe |
| Kastenwagen | `kastenwagen` | hohes Dach, drei Sitze, Laderaum mit Schiebetür rechts und zwei Hecktüren |
| Kleinbus | `kleinbus` | Fenster rundum, neun Sitze, Schiebetür rechts, Laderaum unter der Heckklappe am Dach |
| Geländebus | `gelaendebus` | kastig, der Fahrer über der Vorderachse, runde Scheinwerfer, Allrad, zwei Seiten- und zwei Hecktüren |
| Mörser 120 mm | `moerser_120` | auf der Grundplatte, schießt steil (45° bis 80°) über die Feuerleitkarte |
| 35-mm-Zwillingsflak | `flak_35_gdf` | am Haken eines Lastwagens, zwei Rohre, dreht ringsum, mit Radar wie der Gepard |
| MTU-90 | `mtu_90` | Brückenleger auf der Wanne des T-90: 24 m Brücke in drei Teilen |
| Trojan | `trojan` | Pionierpanzer auf der Wanne des Challenger: Minenpflug, Baggerarm, Faschinenträger, Waffenstation |
| Titan | `titan` | Brückenleger auf der Wanne des Challenger: Scherenbrücke von 26 m, klappt aufrecht auf und senkt sich dann |
| M1150 ABV | `m1150_abv` | Minenräumer auf der Wanne des Abrams: Pflug über die ganze Breite, zwei Werfer für Räumschnüre unter Klappen (V, siehe „Minen räumen“) |
| Keiler | `keiler` | der neue Minenräumer auf der Wanne des Leopard 2: Pflug mit ausklappenden Flügeln, zwei Werfer für Räumschnüre (V), Kran, Waffenstation |
| M1074 JAB | `m1074_jab` | Brückenleger auf der Wanne des Abrams: Scherenbrücke von 19 m, klappt in Schritten auf |
| M88A2 Hercules | `m88a2_hercules` | Bergepanzer: Bockkran, der über den Bug schwenkt, Räumschild, Winde |
| Leclerc DNG | `leclerc_dng` | Bergepanzer auf der Wanne des Leclerc: Kran, Räumschild, Winde |
| Orlan-10 | `orlan_10` | kleine Aufklärungsdrohne auf ihrer Startschiene am Rand des Vorfelds; sie fliegt, siehe „Aufklärungsdrohnen“ (`munster.rs`, Bau `drohne`) |
| LUNA, Spy'Ranger 330, Leleka-100, RQ-20 Puma, Desert Hawk III, Bayraktar TB2, Mavic 3, Lancet-3, FPV-Drohne | `luna`, `spy_ranger_330`, `leleka_100`, `rq_20_puma`, `desert_hawk_iii`, `bayraktar_tb2`, `mavic_3`, `lancet_3`, `fpv_drohne` | neun weitere Drohnen auf ihren Gestellen in derselben Reihe; sie fliegen, siehe „Aufklärungsdrohnen“ (`munster.rs`, `DROHNEN`) |

Ein Jet mit nur einem Triebwerk in der Mitte bekommt dessen Schub auf beiden Seiten der Rechnung (`jet.rs` `triebwerke`). Die Schachttore gehen auf,
solange der Suchkopf sein Ziel fasst, und schließen anderthalb Sekunden nach dem Abwurf. Die Nase folgt der Kanone beim Zielen jetzt enger.

**Schweben** (`jet.rs` `Jetwerte::schwebt`, `Jet::senkrecht`): V unter 460 km/h schwenkt in viereinhalb Sekunden die Düse nach unten und öffnet die Tore; so
viel, wie die Düse schon trägt, trägt der Flügel weniger. Dann sind W und S, A und D, Leertaste und Umschalt Geschwindigkeiten (26 vor, 9 zurück und zur
Seite, 4,5 hinauf, 5 hinab, unter 22 m langsamer), die Nase dreht zur Marke. Noch einmal V: es nimmt Fahrt auf, die Düse geht erst so weit zurück, wie die
Flügel tragen. Vom Boden steigt es nach V mit der Leertaste senkrecht. Geprüft in `--test jet` (`schweben`; `--art f_35b` für diesen Jet allein).

**Was Männer tragen** (`anhaenger.rs` `Gezogen::tragbar`: die Öse näher als 2 m): Dreibeine und Mörser stehen auf ihren Beinen und auf der Mitte, auf
steifen Federn, ohne Räder; kein Lastwagen hängt sie an. Auf dem Platz stehen sie feuerbereit in einer Linie hinter der ersten Reihe, auf der Karte
haben die Flugkörper ein eigenes Zeichen (`Zeichen::Panzerabwehr`).

**Die Waffenausgabe** (`game2_core/waffenausgabe.rs`, `content/munster/waffenausgabe.jfs`): ein offenes Dach an der Nordseite des Platzes, bei (-75, 708). Auf dem
vorderen Tisch liegt jede Handwaffe, an der Wand hängen die langen Rohre, auf dem hinteren Tisch das Gerät und die Munition (`content/geraet/`: Granaten,
Patronen und Hülsen, große Hülsen, Geschosse, Ausrüstung), daneben auf Böcken Bomben und Flugkörper. Zum Ansehen; genommen wird dort nichts. Wo etwas
liegt, steht in der Tabelle `GERAET` (Modell `munster_lag_…`, Ort, Drehung); was nicht gebacken ist, fehlt einfach. Bilder: `--nur ausgabe`.

**Der Soldat** hat eine Rolle, gewählt auf dem Militär-Schirm (`militaer.rs` `ROLLEN`): Schütze, MG- und Panzerabwehrschütze, Präzisionsschütze, Pionier,
Sanitäter, Führer, Panzerbesatzung. Geladen wird `munster_soldat_NATION_ROLLE`, ungebacken
`munster_soldat`. Die Rolle ändert das Aussehen, nicht die Fähigkeiten.

**Uniformen** (`militaer.rs` `NATIONEN`): Wer Blau spielt, wählt neben „Soldat“ zwischen Deutschland, USA, Großbritannien, Frankreich und Ukraine; Rot trägt immer die russische. Keine Abzeichen, keine Flaggen, nur Muster, Farben und Form von
Helm und Weste. Dazu zwei weitere Rollen, Hubschrauber- und Jetpilot (`rolle=pilot`, `helm=jet`). Das Modell heißt `munster_soldat_NATION_ROLLE`, geladen wird nur das gewählte. Der Sanitäter hat ein weißes Kreuz auf grünem Feld an
Tasche und Rucksack. Prüfen: `--test militaer` (zu jeder Wahl gibt es ein Modell), Bilder `--nur soldat_WAFFE --uniform us_mg`.

**Die Besatzungen** (`mannschaft.rs`, 25.12.2026) tragen dieselben Uniformen: Blau die gewählte Nation (spielt man Rot, die deutsche), Rot die russische. Bis dahin
saß dort die Stadtfigur in Oliv. Je Seite gibt es drei Kleidungen: Flecktarn mit Helm und Weste im Lastwagen, im offenen Wagen und am Geschütz, Kombi mit Sprechhaube im
Panzer und an den Pulten der Pegasus, Fliegerkombi am Steuer von Flugzeug und Hubschrauber. Die Seite kommt vom Fahrzeug (`Stand::seite`). Zu sehen sind wie
bisher höchstens acht zugleich, die nächsten zuerst, ob sie sitzen oder stehen (`naechste`); jede Figur bleibt bei ihrem Mann, solange man ihn sieht. Die rund hundert Stücke eines Soldaten werden beim
Laden je Stoff zu einem Netz (`verbinden`), das gilt auch für den Spieler. Sind die Soldaten nicht gebacken, bleibt es bei Oliv. Prüfen: `--test militaer`,
Bilder `--munster-bilder DIR --nur besatzung`.

**Schrift auf Schildern und Kisten** (25.12.2026): Die gröberen Stufen eines Modells (`STUFEN` in `fuhrpark.rs`) sind für ein Auto von 4 m gemacht. Auf einem Schild von 60 cm fielen damit ab
sechs Metern die Punkte des Ü weg, dahinter ganze Buchstaben. Ein Teil, das überwiegend Schrift ist (sein Knoten heißt `…schrift`, `…nummer`, `…zahl`, `…ziffer`), bekommt auf dem Platz seine
Stufen darum wie die feinen Waffen: Eine gröbere gilt erst, wenn sie um weniger als einen Bildpunkt danebenliegt. Prüfen: `--test raeumen --teil schrift`.

**Handwaffen** (`handwaffen.rs` `DATEIEN`): AK-12, PKP Petscheneg, P8, M870, M1014, G95SD, MP7SD, RGW 90, RPG-29, Igla-S. Neu dafür in den Dateien: `SCHROT`,
`SCHROT_STREUUNG` (neun Kugeln um die Mitte der Garbe), `JE_PATRONE` (die Röhre wird Patrone für Patrone gefüllt: nur so lange, wie welche fehlen),
`OHNE_SCHAFT` (Pistole), `SCHALLDAEMPFER` (leiser, dumpfer Schuss, kein Mündungsfeuer). Der Vorderschaft der M870 geht nach dem Schuss von Hand
zurück und vor und nimmt den Verschluss mit.

**Handgranaten** (`wurf.rs`): 4 wirft eine Splittergranate, 5 eine Nebelhandgranate (vier und zwei hat er dabei). Die Waffe geht für den Wurf
herunter und kommt danach wieder hoch. Die Granate fliegt gut 18 m weit, wenn man geradeaus wirft, prallt ab, rollt aus und liegt; vier Sekunden nach
dem Wurf platzt sie, gegen dünnes Blech und Reifen, nicht gegen Panzerung. Die Nebelhandgranate raucht eine Dreiviertelminute, und die Besatzungen
sehen nicht hindurch. Geprüft in `--test werfer` (`wuerfe`: Weite, Liegen, Zünder, Abprallen an einer Wanne, Wolken).

**Der Soldat hält sie.** `tools/soldat_posen.py` sucht für jede Waffe die sechs Haltungen (stehen, hocken, liegen; gehalten und gezielt). Neu ist der
Fall ohne Schaft (`PISTOLEN`): beide Hände um den Griff, die Arme gestreckt, die Waffe vor dem Auge; gehalten zeigt die Mündung vor dem Bauch nach
unten. Namen, die mit einer Ziffer beginnen (`9k338_igla_s`), stehen in den Datendateien in Anführungszeichen (`daten.rs`).

## Munster: Drohnen in Kisten (Stand 22.12.2026)
Eine Kiste ist eine ganze Drohne mit allem, was dazugehört. Acht Arten: Mavic 3, FPV, Desert Hawk III, Leleka-100, RQ-20 Puma, Lancet-3, Orlan-10, Spy'Ranger 330. LUNA und TB2 bleiben am Flugplatz, sie passen in keine Kiste, die jemand trägt.

| Was | Wo |
|---|---|
| Regeln: tragen, abstellen, stapeln, einladen, Umriss, aufstellen, einpacken, das Regal | `game2_core/drohnenkiste.rs` |
| die Kisten als Lasten (fallen, stapeln, festzurren) | `ladung.rs` SORTEN ab `ERSTE` |
| Maße, Massen, Griffe, Mulden | `content/geraet/drohnenkiste_masse.jfs`; Regal: `content/munster/kistenregal_masse.jfs` |
| Modelle | `content/geraet/drohnenkiste.jfs` (`art=NAME offen=0/1`), `content/munster/kistenregal.jfs` |
| Haltung des Soldaten | `content/militaer/kistenhaltung.jfs`, geschrieben von `tools/kisten_posen.py`, geprüft mit `--pruefen` (0 Befunde) |
| Bild, Umriss am Boden | `src/bild_drohnen.rs`; Tastenblatt in `tasten.rs` |

- **Tragen.** `E` an der Kiste, beide Hände sind voll: keine Waffe, kein Rennen, kein Springen, kein Hinlegen; knien geht. Die zwei kleinen hängen an ihren Griffen, die langen liegen auf den Handflächen (ihre Griffe sind weiter auseinander, als seine
  Arme reichen). Wo die Kiste vor ihm ist, steht in der Haltungsdatei; die Arme greifen in jedem Schritt nach ihr (`anim::ik::two_bone`), der Gang bewegt die Schultern, nicht die Kiste. Wer in ein Fahrzeug steigt, stellt sie vorher ab.
- **Abstellen und stapeln.** `E` stellt sie vor ihn. Auf einer gleichen Kiste rückt sie in deren Mulden. In Wände und Fahrzeuge geht sie nicht.
- **Einladen.** Hinter einem Fahrzeug mit `LADEFLAECHE` in seinen Daten kommt sie auf den nächsten freien Platz (so weit vorn wie möglich, quer vor längs, erst der Boden, dann darauf) und ist dort fest. `E` am Heck mit leeren Händen nimmt die zuletzt
  geladene heraus.
- **Pickups und Vans.** Sie stehen im westlichen Unterstand der Kaserne (`kaserne.rs` `REIHEN[1]`, `Art::zivil`), nicht auf dem Hof. Ihre Heckklappe muss zum Laden offen sein: `E` am Heck öffnet sie, leer schließt `E` sie wieder, beim Losfahren geht
  sie von selbst zu (`Panzer::klappe`, `Ladeflaeche::tore`; eine Tür „… r“ nimmt ihre linke Hälfte mit).
- **Aufstellen.** Linke Maustaste zeigt den Umriss vor ihm, das Rad dreht ihn, noch einmal links stellt auf (2,4 s, ein Schritt bricht ab). Rot mit dem Grund, wo es nicht geht: zu steil, Wasser, etwas steht dort. Dann steht der Platz wie am Flugplatz da,
  fest für alles, was dagegen fährt, die offene Kiste daneben. `E` packt wieder ein.
- **Das Regal** neben der Waffenausgabe hält je Art eine Kiste und gibt noch drei nach, wenn seine weg ist. `R` stellt alles zurück.

Prüfen: `game2 --test drohnenkisten` (Daten, Laderaum, Regal, Hände in jedem Schritt, tragen, stapeln, laden und 14 s Fahrt in Kurven, aufstellen und einpacken, Hang, zurück), Fensterskript `tests/munster/kisten.uis`, Bilder
`--munster-bilder DIR --nur kiste` (Regal, jede Kiste in der Hand mit allen drei Blicken, jeder Platz, Stapel, Lkw). Gespeichert wird nichts davon: Der Übungsplatz hat keinen Spielstand.

## Munster: Aufklärungs- und Kampfdrohnen (Stand 25.12.2026)
Alle zehn Drohnen fliegen und sehen nach: Mavic 3, FPV-Drohne, Desert Hawk III, Leleka-100, RQ-20 Puma, Lancet-3, Orlan-10, Spy'Ranger 330, LUNA und TB2. Die FPV-Drohne und die Lancet-3 tragen einen Sprengkopf und gehen beim Einschlag hoch, die TB2 wirft vier Bomben.

| Was | Wo |
|---|---|
| Regeln: Start, Flug, Heimweg, Landung, Akku, Funk, Kamera, Absturz, Sprengkopf, Bomben | `game2_core/drohnenflug.rs` (`ARTEN`: Tempo, Kreis, Höhe, Akku, Funk, Zoom, `spreng`, `bomben`) |
| Sprengköpfe und Bombe | `game2_core/waffen.rs` `FPV_SPRENGKOPF`, `LANCET_SPRENGKOPF`, `DROHNENBOMBE`; die Wirkung: `gefecht.rs` `sprengen`, Krater und Bäume: `munster.rs` `einschlag` |
| Suchen und Erkennen mit der Kamera | `fernglas.rs` `absuchen`, dieselbe Regel wie beim Fernglas; Funde stehen auf der Karte (`aufklaerung.rs`) |
| Besatzungen bemerken und beschießen sie | `panzer_ki.rs`, `gefecht.rs` `Luftziel` |
| Bild, Anzeige, Ton | `src/bild_drohnen.rs`, `src/drohnen_hud.rs`, `src/klang/` (`Art::Drohne`) |

- **Starten.** `E` an der aufgestellten Drohne: Er steht still mit der Fernsteuerung, das Bild kommt aus der Kamera. `E` gibt die Steuerung ab, die Drohne macht allein weiter; `E` am Platz nimmt sie wieder.
- **Die Mavic schwebt.** `W A S D` fliegt, Leertaste und Umschalt steigen und sinken, ohne Tasten steht sie. Vor einer Wand hält sie an.
- **Die FPV-Drohne fliegt, wohin ihre Kamera zeigt** (`Form::Wendig`), bis 115 km/h. Die Maus lenkt, `W A S D` fliegt, ohne Tasten steht sie. Das Bild neigt sich in der Kurve mit, einen Zoom hat sie nicht. Vor Hindernissen hält sie
  nicht an: Wer hängen bleibt, verliert sie. Ihr Sprengkopf geht hoch, sobald sie aufschlägt, an einer Wand wie auf einem Fahrzeug; er reißt mit, was um die Stelle steht und fährt (FPV-Drohne: 4 m, Lancet-3: 6 m), und gräbt auf der Erde einen Krater.
- **Die Flächendrohnen kreisen von selbst**, auch die Lancet. Links ins Bild geklickt: dort kreisen; bei der Lancet-3 stürzt sie stattdessen auf den Punkt im Bild (`Zustand::Angriff`, 12 m/s² bis auf 28 m/s). `W` und `S` ändern das Tempo, `A` und `D` kurven von Hand. Bei hohem Tempo wird der Kreis so weit, wie die Schräglage es verlangt (`Geraet::radius`). `R` bricht den Sturz ab und holt sie heim.
- **Die TB2 wirft Bomben** (`Flugart::bomben` = 4, rechte Maustaste am Pad LB): je Druck eine, höchstens vier, so lange sie fliegt. Eine Bombe nimmt die Fahrt der Drohne mit, fällt mit 9,81 m/s² und geht beim Aufschlag hoch (8 m Wirkung, 5 kg Ladung, Krater). Unter den Flügeln hängen die Bomben, bis sie fallen; die Lancet-3 hat nur einen Sprengkopf.
- **Start.** Die Mavic und die FPV-Drohne heben ab, die sieben Flächendrohnen gehen mit einem Stoß von 0,4 s in Richtung ihres Gestells los und steigen geradeaus. Die TB2 rollt zur Startbahn, startet dort und landet wieder auf ihr.
- **Heim.** `R` holt sie zurück. Von selbst kommt sie, wenn der Akku gerade noch reicht oder der Funk abreißt. Die Mavic, die FPV-Drohne und die TB2 kommen auf ihren Platz, die anderen Flächendrohnen landen daneben und werden geholt.
- **Verloren.** Abgeschossen oder abgestürzt bleibt sie liegen; ein Sprengkopf zerlegt sie an der Stelle des Einschlags. Ihre Kiste ist dann leer und wird am Regal getauscht, am Flugplatz wird eine neue aufgelegt.

Prüfen: `game2 --test drohnenflug` (Daten; je Drohne Start, Kreis bei Reise- und Höchsttempo, Erkennen, Heimweg, Landung; Fernsteuerung, Akku, Funk, Wand, die FPV-Drohne gegen die Wand, FPV-Drohne und Lancet auf einem Fahrzeug, vier Bomben der TB2 auf einem Fahrzeug, Absturz, Kisten von Mavic, FPV und Lancet, zweimal gleich), Fensterskript
`tests/munster/drohnenflug.uis`, Bilder `--munster-bilder DIR --nur drohne` (Stand, in der Luft, Kamerabild).

## Munster: Fahrwerk der Radfahrzeuge, Beobachter und Fernglas (Stand 22.12.2026)

**Warum sie umfielen.** Gemessen auf einer eigenen Ebene (`game2 --fahrwerk NAME|alle` schreibt die Tabelle, `--test fahrwerk` hält sie fest): Die
Lenkung verlangte in drei Takten so viel Querkraft, wie die Reifen höchstens halten; die Kraft griff am Boden an, gut 0,7 m unter dem Schwerpunkt, und nur die
Federn standen dagegen; und ein Reifen hielt gegen jedes Rutschen voll, bis er gar nicht mehr hielt, vorn und hinten im selben Augenblick. Der Wolf
wankte in der Kurve um 19° und stand danach quer.

**Was jetzt gilt** (`game2_core/fahrwerk.rs`, nur Räder; Ketten, Anhänger und Lafetten sind unberührt):

- Der Reifen hält nach seinem Schräglauf (`halt`, `PEAK`), die hinteren etwas mehr als die vorderen: Zu schnell schiebt er über die Vorderräder nach außen,
  das Heck bleibt, wo es ist. Rückwärts läuft die gelenkte Achse hinterher, dann ist es umgekehrt. Was der Reifen längs schiebt oder bremst, fehlt ihm quer.
- Ein Stabilisator verbindet die Räder einer Achse (`STABIL`, schwere Laster haben keinen und wanken mehr), und auf ebenem Boden greift die Querkraft
  näher am Schwerpunkt an (`HEBEL`). Am steilen Hang bleibt sie am Boden: Dort kann ein Fahrzeug noch umfallen.
- Die Tasten kennen nur ganz oder gar nicht. `einschlagen` lenkt so weit, wie es das Tempo erlaubt (`ZUG`), braucht dafür ein Drittel einer Sekunde und mehr,
  geht schneller zurück als hinaus und lenkt gegen, wenn das Heck kommt.
- Mit Absicht rutscht es weiter: die Leertaste (Handbremse) bei eingeschlagenen Rädern.
- Die Unterseite der Wanne steigt vor der ersten und hinter der letzten Achse an (`wanne`): Ein Trichterrand hält ihn nicht mehr mit der Kante auf. Hinter einem Haken
  (`HAKEN`) bleibt sie unter ihm, sonst rutscht eine Zugöse unter das Heck, statt anzustoßen.

Neue Radfahrzeuge brauchen dafür keine neuen Zahlen; alles folgt aus Masse, Achsen, Spur und Federn ihrer Datei. Die Gruppe `fahrwerk` nimmt jedes, das
auf eigenen Rädern fährt, von selbst auf und wird rot, wenn es auf ebenem Boden durch Lenken oder Bremsen kippt, eine Seite hebt, mehr als 5° wankt oder hinten
mehr als 9° wegrutscht, vorwärts wie rückwärts. Unter 13 km/h zählt statt des Winkels, wie schnell das Heck zur Seite geht (`SCHRITT`): Ein Vierachser dreht
beim Bremsen um die Achse, auf der sein Gewicht liegt, die Mitte der hinteren wandert dabei langsam, ohne dass er rutscht. Auf der Heide darf eines von acht Rennen mit einem Überschlag enden, wenn es schneller als 80 km/h war.

**Der Beobachter** (`Platz::Beobachter`, F4): ein vierter Platz für Fahrzeuge, deren Datei `BEOBACHTER = [x, y, z]` nennt, den Ort seiner Augen; bisher der
Wolf. Er steht hinten, sieht sich ganz um, die Besatzung fährt nach seinen Tasten (W A S D) wie beim Kommandanten.

**Das Fernglas** (`game2_core/fernglas.rs`; N, am Pad der linke Stick gedrückt) gehört dem Soldaten: zu Fuß auf dem Platz und am Beobachterplatz, nicht in der
Stadt von 1912. Die Waffe geht erst weg, dann kommt das Glas ans Auge, nach dem Weglegen ist sie wieder da. 8- und 15-fach mit dem Mausrad, die Maus dreht so viel
langsamer, wie das Bild näher ist. Die Hände zittern: im Liegen am wenigsten, kniend mehr, stehend mehr, im Gehen und im fahrenden Wagen am meisten. Laufen, Springen
und die Zifferntasten nehmen es herunter; beim Hinlegen und Kriechen senkt er es und hebt es danach wieder. F3 zeigt ihn von außen, F1 geht zurück. Unter dem
Strichkreuz (Tausendstel) stehen die Entfernung und die Vergrößerung. Ein Fahrzeug der anderen Seite, das er im Bild hält und das kein Hügel, Haus oder Wald
verdeckt, steht nach ein bis zwei Sekunden mit Namen auf der Karte, wie ein Fund des Pegasus (`aufklaerung.rs` `gesehen`); wie weit das geht, hängt an der Größe des
Fahrzeugs und an der Vergrößerung.

Das Modell ist `content/geraet/fernglas.jfs` (`munster_fernglas`; ohne es gebacken arbeitet das Glas, man sieht es nur nicht). Wie er es hält, sucht
`tools/glas_posen.py` und schreibt es nach `content/militaer/glashaltung.jfs`; geprüft mit `modeltool soldat.jfs --param glas=1 --pruefen --bewegung`. Für das Spiel ist es
die Nummer nach der letzten Waffe (`soldat::GLAS`). Bild davor und hindurch: `src/bild_fernglas.rs`, `src/fernglas_hud.rs`. Geprüft in `--test fernglas`,
Fensterskript `tests/munster/fernglas.uis`.

## Munster: Die Anzeige (Stand 22.12.2026)

Der Nutzer fand die Anzeige im Spiel „furchtbar und verbuggt“ und wollte alles neu. Aus drei Entwürfen (`Documents\JFLib-wip-archiv\hud-entwuerfe`) hat er C „Vier Ecken“
gewählt, ohne Teile der anderen: Auch im Flug stehen Tempo und Höhe unten links beim Flugzeug. Die Stadt von 1912 behält ihre Anzeige.

**Jede Ecke beantwortet eine Frage** (`src/ecken.rs`):

| Ort | Frage | was dort steht |
|---|---|---|
| oben links | Wo bin ich? | die Karte um den Spieler, Norden, Blickrichtung in Grad, Planquadrat; wer sehr schnell oder außerhalb des Platzes ist, sieht einen größeren Ausschnitt |
| oben rechts | Was ist los? | Gefecht „66 gegen 16“ oder, nur nahe der Schießbahn, die Treffer; darunter 5 s lang, was gerade geschah |
| unten links | Wie geht es mir? | das Fahrzeug von oben mit Turm, Rohr, eigenem Sitz und Schaden, Tempo (Flugzeuge: und Höhe über Grund), was beschädigt (gelb) und was ausgefallen ist (rot, durchkreuzt), die Sitze |
| unten rechts | Womit schieße ich? | die gewählte Waffe groß mit Schuss, Ladebalken und Geschoss, darüber die anderen; am Arm oder an der Gabel die Gelenke, im Laderaum eines Transporters Rampe und Lasten |
| Mitte | | nur Zielmarken; ein roter Bogen zeigt, woher der Treffer kam; Dringendes („Feuer!“, „Hochziehen!“) unter einem roten Strich |
| unten Mitte | | genau ein Hinweis: was eine Taste hier bewirkt, sonst 7 s lang die ersten Tasten des Platzes (dreimal je Platz und Spiel), danach nur „Tab Tasten“ |

**Tab** gehalten zeigt alle Tasten des Platzes und ihre Knöpfe auf dem Pad (`src/tasten.rs`). Der Hinweis unten nennt, was zuletzt benutzt wurde: Tasten oder Pad. Unter der offenen
Karte und in der Pause steht nichts von der Anzeige im Bild.

**Kein Teil fragt nach der Art eines Fahrzeugs.** Was es hat (Waffen, Gelenke, Laderaum, Sitze, Module), sagt, was gezeigt wird; ein neues Fahrzeug braucht keinen Eintrag. Das Bild von
oben und die Bilder der Waffen und Lasten von der Seite rechnet `src/hud_mini.rs` beim ersten Mal aus dem Modell selbst, in einem eigenen Thread. Schaden liegt dort, wo die Module
in den `_masse.jfs` liegen.

**Das Maß** (`src/hud.rs`): 1080 Einheiten sind die Höhe des Fensters, bei 4K ist also alles doppelt so groß wie bei 1080 Zeilen. In kleinen Fenstern bleibt die Schrift lesbar und die Platten
werden schmaler. Breiten kommen aus dem gemessenen Text. Was nicht passt, wird erst kleiner und bricht dann um.

**Auf dem Pad neu:** Y hängt an und löst (in jedem Fahrzeug), Kreuz links und rechts wechselt Waffe oder Gelenk, rechter Stick gedrückt wirft Täuschkörper, linker Stick gedrückt bedient
Rampe, Tür und Fahrwerk, LB lässt den Hubschrauber sinken.

**Dabei behoben** (unter anderem): Die Anzeige wuchs nicht mit dem Fenster, bei 4K war sie winzig, bei 1280 × 720 verdeckte sie das halbe rechte Bild. Die Hilfe lief aus ihrem Kasten,
weil Breiten geschätzt waren. Tempo und Höhe standen im Flugzeug mehrmals da und widersprachen sich. Fahrzeuge nur mit MG nannten eine „Kanone“. Die Abwurfmarke lag auf dem Kompass. Bei Flugzeugen mit vier Triebwerken hieß es „Beide Triebwerke aus“, sobald links und
rechts je eines fehlte; jetzt wird gezählt, auch bei der F-35 mit ihrem einen. Beim Schweben warnt nichts mehr „Zu langsam!“. Der Stapler hatte einen „Kommandanten“.

**Platz für mehr.** Drei Stellen nehmen ohne Umbau weitere Zeilen auf. Bis zu vier Sitze: Was `tasten.rs` `plaetze` nennt, steht in der Reihe über der Ecke unten links (F1 bis F4). Was ein
Fahrzeug außer seinen Waffen mitführt (`ecken.rs` `vorrat`: Nebel, Täuschkörper, später Räumschnüre), steht am Fuß dieser Ecke, eine Zeile je Art. Was der Spieler zu Fuß außer den zwei
Waffen hat (`handwaffen`: Handgranaten mit 4 und 5), steht über der Waffe in seiner Hand; beim Wurf steht die Granate selbst groß dort. Mit einem vierten Sitz in jedem Fahrzeug, einer
zweiten Vorratszeile und einem Fernglas passte alles in alle sechs Fenster (ein Probebau, nicht im Spiel). Die F-35B zeigt beim Schweben ihre eigenen Tasten.

**Prüfen:** `game2 --test hud` (rund 41 000 Prüfungen, 15 s, ohne Fenster) zeichnet jede Art auf jedem Platz heil, am Arm, in der Luft, mit allem Schaden zugleich, verloren und mit Tab, dazu
jede Handwaffe, in sechs Fenstern (640 × 400 bis 3840 × 2160) deutsch und englisch. Keine Platte liegt auf einer anderen oder reicht aus dem Fenster, kein Text aus seiner Platte oder auf
einem anderen, keiner ist abgeschnitten. Jedes Modul hat bei Schaden seine Zeile und seine Stelle am Fahrzeug, keine Taste steht zweimal im Blatt, Hinweise und Meldungen gehen von
selbst. `tests/munster/anzeige.uis` prüft im laufenden Spiel Tab, Karte, Pause, Schaden, Ende und die Größen, `schweben.uis` die Handgranaten und die schwebende F-35B; `cmd 33 K` (nur in Skripten) stellt das eigene Fahrzeug dafür hin (0 heil,
1 beschädigt, 2 eben getroffen und in Brand, 3 alles ausgefallen, 4 verloren).

**Zeit:** Die ganze Anzeige kostet 20 bis 50 µs CPU je Bild (Prüfgruppe `hud`, Leopard 2, nebenan liefen andere Programme).

## Militär-Welle 3: Visiere, Fahrersichten und das Zielen (Stand 22.12.2026)

Vorher sah jeder Fahrer durch denselben Panzerspiegel mit einem Kopf, der sich um 26 Grad drehte, auch im Wolf und im Lastwagen; jedes Dach-MG hatte die runde
Scheibe der Turmoptik; und fast keine Waffe traf auf kurze Entfernung, wohin ihr Visier zeigte. Gemessen (`game2 --visiere`): 239 Befunde an 51 von 64 Arten.

**Durch was man sieht** (`game2_core/sicht.rs`). `Fahrersicht`: der Schlitz des Tigers (Kopf ±10°), die Winkelspiegel der Kettenfahrzeuge (±12°, das Auge 25 cm
hinter dem Glas in der Wanne), die breiteren der gepanzerten Radfahrzeuge (±28°), die Luke (wo der eigene Schild vor den Spiegeln steht: Trojan, M1150, IMR-3;
der Deckel geht dafür auf), die Kabine (die eigenen Augen über Lenkrad und Armaturenbrett, ±115°, ohne Rahmen). `Zielart`: Fernrohr mit Strichbild, Rechner,
Kimme und Korn, Station, Luftfahrzeug. Was eine Art hat, folgt aus ihren Maßen; `FAHRERSICHT` und `ZIELART` nennen eine Ausnahme.

**Die Rahmen** (`src/visier.rs`). Schlitz und Spiegel gehören zur Wanne: dreht der Fahrer den Kopf, wandert das Fenster zur anderen Seite aus dem Bild und der
nächste Spiegel kommt herein. Die Station hat einen Bildschirm mit Kreuz, gemessener Entfernung, Vergrößerung und dem Umriss der Wanne unter ihr. Über Kimme und
Korn gibt es nichts als die Waffe: die Kornspitze steht in der Mitte (`OPTIK` hinter der Kimme auf ihrer Höhe), und dorthin geht der Schuss.

**Das Zielen** (`panzer.rs`). Der Schuss geht auf den Punkt, den die Mitte des Bildes zeigt, ab 7 m vor der Mündung (vorher 30 m vom Auge). Der Fall ist überall
eingerechnet außer beim Fernrohr ohne Rechner (Tiger, Sherman): dort stehen die Fallmarken jetzt auch bei der kleinsten Vergrößerung. Ungelenkte Raketen rechnen
ihren Fall mit und gehen dorthin, wo ihre Marke steht (die Behälter geben zur Seite nur wenig her). Die Bordkanone eines Hubschraubers und seine Lenkraketen
schießen nur, solange sie dem Visier folgen können (`Panzer::reicht`), sonst steht da „Dorthin reicht die Waffe nicht“.

**Das eigene Fahrzeug im Weg** (`content/fahrzeuge/schussfeld.txt`, `Bauart::frei`). Für jede fünfte Gradzahl des Turms steht dort, wie tief und wie hoch das
Rohr stehen darf, damit Schuss und Sichtlinie frei sind; ausgerechnet aus den gebackenen Modellen (`game2 --schussfeld DATEI --munster WELT`). Das Rohr hebt
sich über Kran, Plane oder Luke, der Turm wartet so lange. Wo keine Höhe frei ist, dreht er vorbei und schießt nicht („Das eigene Fahrzeug steht vor dem Rohr“).
Liegt die Brücke, gilt die Tabelle nicht.

**Geprüft** in `game2 --test visiere --munster WELT` (`src/t_visiere.rs`): jede Art, jeder Platz, jede Waffe, fünf Entfernungen, vier Seiten des Turms. Ein
Schuss auf eine Wand quer zur Blickrichtung muss das Visier treffen (2,5 Strich und die Streuung), gerade aus dem Rohr kommen und an allen eigenen Flächen
vorbei; jede Mündung liegt am Rohr des Modells; vom Bild darf nur ein Teil und nie die Mitte verdeckt sein, das Auge nicht im Festen stehen; der Abzug gehalten kommen so viele Schüsse, wie Tempo und
Nachladen hergeben, ohne dass das Bild springt. `--visiere DATEI [--nur NAME,..]` schreibt dieselben Zahlen als Tabelle.

## Munster: Der Blick des Hubschrauberpiloten (Stand 22.12.2026)

Wer im Hubschrauber vorn saß (F1) und Fahrt aufnahm, sah statt des Horizonts das Dach. Um schneller zu werden, neigt sich der Rumpf bis zu 37 Grad nach vorn, der Blick
bleibt dabei fast waagerecht. Vom Sitz aus endet die Frontscheibe aber je nach Typ schon 26 bis 35 Grad über den Augen. Eine andere Blickrichtung hätte also nichts geholfen: Der
Horizont lag wirklich hinter der Dachkante.

Der Pilot beugt sich jetzt mit der Nase vor (`flug::pilotenauge`): höchstens 16 cm nach vorn und 5 cm nach unten, ohne Sprung und ohne Taste. Wohin er blickt, ist geblieben, die Maus dreht
seinen Kopf wie bisher. `KOPF_VOR` in den `_masse.jfs` stellt das je Typ ein (sonst 0,27 m mal Sinus der Neigung). Die Ka-52 hat 0,13, ihre Scheibe reicht höher; weiter vorn sähe man durch eine
Fuge zwischen Dach und Frontrahmen ins Freie (hinter ihr fehlt im Modell ein Spant). Visier (F2), Blick von außen (F3), Flugzeuge und das Bremsen mit hoher Nase sind unverändert.

**Prüfen:** `game2 --test flug` (`pilotenblick`) fliegt jeden Hubschrauber 11 s voraus und zum Stand. Steht eine gebackene Welt bereit (`--munster`), gehen Strahlen vom Auge zum Horizont und
3 Grad darüber durch das Modell selbst, nur Scheiben dürfen im Weg sein. Ohne Welt zählt, wie weit der Kopf vorgeht. Dazu: kein Sprung von einem Takt zum nächsten, und die Maus dreht mit
gesenkter Nase genauso weit wie im Schweben. Die Gruppe hat 355 Prüfungen. Bleibt der Kopf am Sitz wie zuvor, scheitern 12 davon mit Welt und 6 ohne.

| Hubschrauber | Nase unten | Kopf vor | Horizont frei |
|---|---|---|---|
| Ka-52 | 34° | 7 cm | 67 % |
| UH Tiger, Tigre HAD | 37° | 16 cm | 94 % |
| AH-64E Apache | 36° | 16 cm | 94 % |
| Mi-24 | 34° | 15 cm | 100 % |
| Mi-28N | 35° | 15 cm | 100 % |

„Frei“ ist der schlechteste Augenblick des Flugs. Verlangt sind 60 %, denn die Streben der Scheiben stehen weiter im Bild.

## Militär-Runde 3: die Kaserne hinter dem Hof (Stand 22.12.2026)

Der Wunsch des Nutzers: „Die Kaserne und Garagen Stellplätze wird generell nach hinten ein wenig ausgebaut. Neue Gebäude wie z.B. eine Werkstatt."
Der Hof und die vier Hallen an seiner Südseite bleiben, wie sie waren; dahinter liegt bis z = 1112 ein Kasernengelände mit eigenem Zaun und Westtor. Vor dem Tor führt eine Straße außen am Zaun entlang nach
Norden zur Schießbahn der Infanterie; wo deren Sandweg den Zaun kreuzt (z = 739), hat er eine Lücke.

**Wo was steht** (`crates/game2_core/kaserne.rs`, alles in Tabellen; x nach Osten, z nach Süden):

| Tabelle | Inhalt |
|---|---|
| `FLAECHEN`, `ECKEN` | Straßen, Höfe und Wege als Rechtecke, die sich berühren und nie überlappen; die Innenkurven dazwischen mit ihrem Radius (meist 9 m) |
| `HAEUSER` | siebzehn Bauten mit Front und Grundfläche: Werkstatt, zwei Unterstände, Garagen, Waschplatte, Lagerhaus, Heizhaus, Trafo, Stab, vier Unterkünfte (drei Bauformen), Kantine, Sanitätsgebäude, Munitionsbunker, Westtor |
| `REIHEN` | die freien Stellplätze: 16 für Laster mit Anhänger (5 × 18 m), je zwölf in den beiden Unterständen (6,6 × 11 m) |
| `KLEIN`, `BAEUME` | Lampen, Bänke, Fahrradständer, Müllnischen, Hecken, Wegweiser, Schaukästen, Sportplatz mit zwei Toren, Hindernisbahn, Grillhütte; Birken, Kiefern, Wacholder |
| `WALL`, `GRUBE` | der Erdwall über dem Munitionsbunker (5 m, man kann hinauf); die Arbeitsgrube der Werkstatt, mit Rosten abgedeckt |

`munster.rs` fragt dort nur nach: `platte` (Beton, nichts wächst, niemand gräbt), `wall`, `grube`, `weg` (die Besatzungen fahren hinten nur auf den
Betonstraßen), `zaun`, `bauten`. Die Kästen für die Kollision stehen in `content/munster/masse.jfs`. Auf der Karte des Spielers erscheinen Straßen und
Häuser von selbst, dazu die Namen „Kaserne" und „Werkstatt".

**Die Werkstatt** (`content/munster/werkstatt.jfs`): fünf Spuren, jede mit offenem Tor nach Norden; hinter den Spuren 1 und 2 steht auch das Südtor offen, dort
fährt man durch. Was auf einer Spur steht und nicht rollt, wird instand gesetzt, gleich welcher Seite es gehört (`gefecht.rs` `versorgen`, nach denselben Regeln wie beim
Bergepanzer: `panzer.rs` `reparieren`). Ein Wrack bleibt ein Wrack.

**Das Bild** (`src/bild_kaserne.rs`): Straßen, Bordsteine, Striche und die Linien des Sportplatzes werden aus den Tabellen gebaut, in Stücken; die Stoffe kommen aus
`belag.jfs`. `lichter` stellt Lampen ans Auge: sechs in der Werkstatt, auch bei Tag, und in der Dämmerung die acht nächsten Laternen an Straßen und Wegen; sie werden mit dem Abstand
weich ein- und ausgeblendet. Die Bauten teilen sich zwei Bibliotheken: `kasernenbau.jfs` (Einrichtung, Mauern, Dächer) und `kasernenklein.jfs` (alle
Kleinteile, `art=`). Neu im `modeltool` sind die Texturen `clinker`, `pantile`, `asphalt` und `paver`.

**Prüfen:** `--test kaserne` (`src/t_kaserne.rs`, `--teil lage,fahren,hallen,gehen,werkstatt`): nichts steht ineinander, auf einer Straße oder schwebt, kein Bordstein kreuzt eine Straße, der Zaun ist nur an Straßen, Tor und Pforte offen; ein Leopard und ein
Lkw mit Anhänger fahren durch alle Straßen, in die Hallen hinein und wieder heraus, ohne etwas zu berühren; zu Fuß ist alles zu erreichen und man bleibt nirgends
hängen; die Werkstatt repariert, daneben nicht. Jeder Prüfung wird auch etwas Falsches gezeigt, das sie finden muss. Bilder: `--munster-bilder ORDNER --nur kaserne`.

**Was es kostet** (RTX 2070 SUPER, Stufe Voll, Median über 180 Bilder; gemessen wurde nur, wenn die Karte vorher ruhig war, „vorher" zweimal, „nachher" der
eine Lauf, den kein anderes Programm störte; Stand vor dem Zusammenführen, also mit denselben Fahrzeugen):

| Ort | GPU vorher | GPU nachher | Dreiecke der Kamera (Tausend) | Zeichenbefehle |
|---|---|---|---|---|
| Hof, Blick nach hinten von oben | 5,04 / 4,95 ms | 5,03 ms | 2442 → 2596 | 2793 → 3059 |
| Hof, vom Boden | 5,08 / 5,01 ms | 5,27 ms | 2929 → 3039 | 3531 → 3686 |
| Heide am Boden | 7,47 / 7,62 ms | 7,50 ms | gleich | gleich |
| Kaserne, vom Tor nach Osten | – | 4,39 ms | 1065 | 1477 |
| Kaserne, in der Werkstatt | – | 4,48 ms | 328 | 542 |

Dazu 232 000 Dreiecke in den Modellen des Platzes und 18 MB Texturen. Die beiden Gefechtsbilder derselben Messung taugen nicht zum Vergleich: ihre Kamera folgt dem nächsten Paar, und das Gefecht verläuft anders.

## Munster: die Schießbahn der Infanterie

Westlich des Tanklagers, x -430 bis -285, z 692 bis 1082, auf Höhe des Lagers (12 m); geschossen wird nach Süden in einen neun Meter hohen Kugelfang vor dem
Wald. Vom Hof führt ein Weg am Tanklager vorbei, gehend in knapp einer Minute (gemessen 59,8 s). Ein Sportplatz fürs Zielen: Pappe und Sperrholz, sonst nichts.

| Datei | was |
|---|---|
| `game2_core/schiessbahn.rs` | alle Maße, das Gelände (`hoehe`, `sand`), was dort steht (`bauten`), die Scheiben, die Übung, was geschossen werden darf (`richtung`) |
| `content/munster/schiess*.jfs` | Stand, Scheiben, Tafeln, Schiene, Munitionstisch, Fahne, Unterstand der Aufsicht, Werferstand, Betonklötze |
| `src/bild_schiessbahn.rs` | die Scheiben im Bild mit ihren Löchern, die Bildschirme, die Lampen |
| `src/schiessbahn_hud.rs` | die Anzeige am linken Rand; `schreiben` und `lesen` für die Bestwerte |
| `src/t_schiessbahn.rs`, `src/t_schiessbahn_bilder.rs`, `tests/munster/schiessbahn.uis` | die Prüfungen, die Bilder (`--munster-bilder DIR --nur schiessbahn`) |

**Die Bahnen.** Acht Bahnen von vier Metern unter einem Dach, jede mit Nummer, Auflage, Matte und Sandsäcken; Bahn 1 liegt links. Je Bahn stehen Ringscheiben auf 25 und
50 m und Klappscheiben mit schlichtem Umriss auf 100, 200 und 300 m; auf 75 und 150 m fahren zwei Läuferscheiben quer über alle Bahnen. Ringscheiben bleiben stehen und
behalten ihre Löcher (die letzten 60), Klappscheiben fallen und stehen nach drei Sekunden wieder auf. Rechts hinter einem Wall liegt die Werferbahn: Tafeln auf 30 bis 300 m
vor Betonklötzen und zwei ausgebrannten Lastwagen, für HK69, Panzerfaust und Handgranaten.

**Treffer.** `Bahn::verfolgen` sieht in jedem Takt, durch welche Scheibe der Schuss ging: von seinem Ort im Takt davor bis zu dem jetzt. Es zählt also der Ort, an dem
das Geschoss wirklich war, mit Fall und Streuung. `ringe` gibt den Wert: zehn Ringe gleicher Breite, ein Umriss zählt zehn. Der Bildschirm der Bahn zeigt die zuletzt
getroffene Scheibe mit ihren Löchern, das letzte rot.

**Die Übung** beginnt und endet am Bildschirm (E). Welche Scheiben kommen, hängt von der Waffe ab (`Klasse::folge`), die Reihenfolge von der Nummer der Übung. Gezählt werden
Treffer, Ringe und die Zeit, die die Scheiben standen. Wer den Stand verlässt oder die Waffe wechselt, bricht ab. Der Bestwert je Waffe steht in `config://schiessbahn.ini`
(`waffe=ringe treffer zehntelsekunden`). Der Knopf daneben gibt neue Scheiben, die Tische dahinter füllen alles auf.

**Was die Bahn nicht verlässt.** Auf der ganzen Fläche feuert eine Handwaffe nur vom Stand aus und nur in eine Richtung, die Wälle und Kugelfang auffangen, die Streuung der
Waffe eingerechnet (`richtung`); sonst sagt ein Satz, warum nicht. Knapp über dem Kugelfang darf eine Gewehrkugel in den Wald dahinter gehen, dort ist bis zum Kartenrand
nichts. Werfer und Handgranaten gehen nur auf der Werferbahn, Gewehre nur auf den anderen. Fahrzeuge fragt die Regel nicht; die Besatzungen eines Gefechts meiden die Fläche (`wege`).

**Prüfen:** `--test schiessbahn`. Für Skripte: `cmd 95 K` stellt an Bahn K (8: Werferbahn), `cmd 96 M` legt das Auge auf die Scheibe in M Metern, `cmd 97 T` wählt die Tageszeit,
`cmd 98 K` beginnt oder beendet die Übung.

## Minen räumen: Keiler, M1150 ABV, Räumschnur und Räumbahn (Stand 22.12.2026)

Zwei Fahrzeuge räumen Minen: der **Keiler** (`keiler*.jfs`, der neue auf dem Fahrgestell des Leopard 2) und der **M1150 ABV**. Beide haben vorn einen
Minenpflug und hinten zwei Räumschnüre. Minen gibt es nur auf der **Räumbahn**; auf dem übrigen Platz liegt keine.

**Die Räumbahn** (`game2_core/raeumbahn.rs`, Modelle `content/munster/raeumbahn.jfs`) liegt in der Senke zwischen Kaserne und Flugplatz, bei (-560, 674),
und läuft von Süden nach Norden: Start, Feld 1 für den Pflug, ein Stück zum Anhalten mit der weißen Linie, Feld 2 für die Räumschnur, Panzerigel, Ziel.
Sie hat zwei Spuren, je eine für ein Fahrzeug. Am Start warten der Keiler, der M1150 und ein Lkw mit neuen Schnüren (`src/raeumplatz.rs`). Auf dem
Militär-Schirm ist sie der Standort „Räumbahn“, auf der Karte steht ihr Name. Das Gelände ist dort eben, die Wege der Besatzungen führen darum herum. R legt
alle Minen neu und glättet den Boden.

**Die Minen** (`game2_core/minen.rs`): Übungsminen, etwa die Hälfte halb eingegraben. Fährt eine Kette darüber, reißt sie; ein Rad verliert seinen Reifen.
Zerstört wird davon nichts, zu Fuß löst man keine aus. Der gesenkte Pflug schiebt sie zur Seite, sie bleiben am Rand der Furche liegen.

**Die Räumschnur** (`game2_core/raeumschnur.rs`, das Bild `src/bild_raeumen.rs`, die Hinweise `src/raeum_hud.rs`): im Stand V halten. Der Deckel klappt auf,
der Werfer richtet sich auf, die Rakete zieht die Schnur in einem Bogen nach vorn. Die Schnur ist eine Reihe von Punkten im Abstand von einem Meter: Sie
folgen der Bahn der Rakete und hängen bis zum Fahrzeug durch; ist die Rakete unten, fällt jeder für sich und bleibt auf dem Gelände liegen. Die Schnur
schwenkt vom Werfer an der Seite vor die Mitte des Fahrzeugs, damit die Gasse genau vor ihm liegt. Fährt es unter ihr weg, bleibt das Seil auf dem Boden
zurück. Sechs Sekunden später läuft die Zündung an ihr entlang und räumt eine Gasse von gut fünf Metern. Wer V zu früh loslässt, klappt den Werfer wieder ein
und verliert nichts. Zwei Schnüre hat jedes Fahrzeug; neben einem Versorgungs-Lkw kommt alle acht Sekunden eine neue. Ein Streifen auf dem Boden zeigt vorher,
wohin sie fällt, danach die Sekunden bis zur Zündung. Wer daneben steht, nimmt Schaden wie von einer Sprengladung.

**Der Pflug** ist das Gelenk `schild` (B, dann W senken, S heben, B fahren). Unten läuft er auf seinen Gleitern: Er hält seine Tiefe, auch wenn sich
der Bug beim Anfahren hebt, und bremst das Fahrzeug auf etwa 14 km/h. Beim Keiler klappen die äußeren Schare beim Senken von selbst aus
(`nutzen: "mit"`: Drehen sich beide Gelenke, läuft das zweite im selben Verhältnis). Welche Fahrzeuge räumen, steht nur in ihrer `NAME_masse.jfs` (`RAEUMSCHNUR`).

Geprüft in `--test raeumen` (Bahn, Schaden ohne Räumen, Schnur und Pflug beider Fahrzeuge, danach ein Leopard ohne Schaden, Abstand, Neuauflegen),
Fensterskript `tests/munster/raeumen.uis`, Bilder `--munster-bilder DIR --nur raeumen`, die Kosten im Bild `--nur raeumen_kosten`.

## Das fliegende Radar E-3A AWACS (Stand 22.12.2026)

Der Wunsch: „Kannst du zusätzlich auf der gleichen Mechanik die E-3A AWACS hinzufügen“, mit einem Bild und der Seite der Luftwaffe dazu. Sie steht als letzte am
nördlichen Ende der Linie der Flugzeuge (`flugplatz::LINIE_X`, z = -324, `awacs::STAND_Z`) und als letzte in der Liste der Fahrzeuge: die Nummern der anderen bleiben.

**Das Flugzeug** (`content/fahrzeuge/e3a*.jfs`): 46,7 m lang, 44,4 m Spannweite, 13,0 m hoch; vierstrahliger Tiefdecker, die Kuppel mit dem Radar auf zwei Streben, sie
dreht sich in zehn Sekunden einmal. Hellgrau, nur Nummern und Warnschriften, keine Hoheitszeichen. Vierrädrige Hauptfahrwerke, deren Federbeine ohne Last ausfahren, große Klappen, die nur für
die Bewegung aufgehen. Die Tür schwenkt nach vorn, eine Treppe aus fünfzehn Stufen fährt heraus. Zwei Wracks.

**Innen**: Eingang mit Schrank und Kiste, der Funker, drei Reihen zu drei Pulten (der Gang links), die Wand und der Tisch der Leitung, Gestelle mit Geräten, Teeküche,
Sitze und Kojen; vorn das Cockpit mit zwei Piloten und dem Flugingenieur. Zu Fuß erreicht man das Pult am Gang jeder Reihe, die beiden dahinter mit F2.

**Dieselbe Mechanik wie beim Pegasus**: Was von dessen Kabine und Autopilot als Konstanten im Kern stand, ist je Art eine Tabelle (`pegasus::Raum`: Laufboden, Tür, Treppe als Schräge
oder Stufen, Gänge, Grenzen und erste Bahn des Autopiloten). Ein weiteres Flugzeug dieser Art braucht eine solche Tabelle, `PULTE` und `SCHIRME_…` in seiner
`_masse.jfs`, einen Eintrag in `awacs::gehoer`, Flugwerte in `jet.rs` und einen Platz in `munster_hinstellen`. Für den Pegasus kommen dieselben Zahlen heraus wie vorher.

**Was sie findet** (`game2_core/awacs.rs`, ohne Bild; eine Spielregel, keine Nachbildung echter Technik):
- **Am Boden** hört sie nach derselben Regel wie der Pegasus, aber anders gut (`Gehoer`): Radare bis 9,5 km, Funk nur bis 4,2 km und ungenauer. Dafür arbeiten sechs
  Leute an den Aufnahmen statt vier. Fliegen beide, kreuzen sich ihre Peilungen, und beide Besatzungen arbeiten an derselben Karte.
- **In der Luft** sieht ihr Radar, was fliegt, auch was schweigt: Der Strahl geht alle zehn Sekunden herum, bis 14 km weit. Der erste Treffer ist ein Ort, ab dem zweiten hat die **Spur**
  Höhe, Kurs und Tempo und wandert zwischen zwei Umläufen damit weiter. Wer tief und langsam hinter einem Hügel bleibt, wird oft nicht getroffen; nach 45 s ohne Treffer ist die Spur
  weg. Welches Flugzeug es ist, sagt das Klangbild am Pult wie bei den anderen Funden.
- Ist ihre Antenne zerschossen (Modul `optik`), hört sie nur noch.
- **Übung** ohne Gefecht: Solange eine E-3A schaut, starten die Hubschrauber der anderen Seite, die auf dem Platz stehen, und fliegen eine niedrige Runde (480 m Radius, 38 bis 58 m
  über Grund); danach landen sie. Eine Spur liegt dabei meist 140 m neben dem Hubschrauber: er kurvt, und zwischen zwei Umläufen läuft sie geradeaus weiter.
- Ein Fund auf dem Radar steht, wo das Radar ihn hat; sein Funk sagt nur noch, wer er ist. Hören zwei Flugzeuge denselben Sender in derselben Sekunde, wird er nur einmal unschärfer.
- Im Gefecht richten sich Flugabwehrwagen ohne Ziel nach einer Spur in 2400 m (`panzer_ki.rs`). Die Haubitzen bekommen nur, was am Boden steht.
- **Leer auf ihrem Platz ist sie kein Ziel** (`beschuss::Ziel::geparkt`, `Panzer::steht_leer`): Sonst war sie 50 s nach Beginn des Gefechts zerstört, ehe jemand sie starten konnte.
  War einmal jemand darin, ist sie ein Ziel wie die anderen. Die Schlacht (`--munster-schlacht`, 240 s) läuft damit Zeile für Zeile wie ohne sie.

**Am Pult**: dieselben Tasten; T geht hier durch Funk, Radar, Luftziele und alles. Sechs Bilder statt fünf: neu ist die **Luftlage** (`schirme.rs`, `luftbild`) mit Strahl, Ringen alle
zwei Kilometer, den Spuren mit Höhe und Fahrtstrich, den eigenen Flugzeugen und einer Liste. Sie steht groß am Pult am Gang jeder Reihe und an der Wand der Leitung. Auf der Karte (M) haben Luftziele
einen Strich voraus (15 s) und Höhe und Tempo statt der Sicherheit; eigene Flugzeuge in der Luft zeigt sie dann mit ihrer Höhe.

**Fliegen**: wie der Pegasus, schwerer und träger. Der Autopilot beginnt mit einer Rennbahn in 1700 m Höhe quer über den Platz. Die Startbahn reicht ihr.

```sh
build/win/game2.exe --test awacs         # Flug, Autopilot, Kabine, Plätze, vom Standplatz auf die Bahn und zurück, das Heck nach dem Brand
build/win/game2.exe --test luftlage      # Radar, Übung, beide Flugzeuge zusammen, Gefecht, Bildschirme
build/win/game2.exe --munster-bilder DIR --nur awacs_kabine,awacs_pult --welt build/game2-stadt   # auch awacs_stand, awacs_leitung, awacs_flug, awacs_landung, awacs_wrack
python apps/game2/tools/munster.py --skripte awacs --spiel build/win/game2.exe
```

**Geprüft**: `modeltool e3a.jfs --pruefen` 0 Befunde in 17 Stellungen (Ruhe, Fahrwerk in zehn Stufen, Tür und Treppe, Ruder an beiden Anschlägen) und in beiden Wracks
(intakt 204 792 Dreiecke). `--test awacs` 75 (Start nach 657 m, der Autopilot 1 m neben der Bahn, Landung mit 0,5 m/s Sinken), `luftlage` 59 (ein Hubschrauber
nach 16 s auf der Karte; Funde nach zwei Minuten auf 160 m genau mit beiden Flugzeugen, 186 der Pegasus allein, 351 die E-3A allein), dazu `aufklaerung`, `pegasus`,
`kabine`, `jet`, `flug`, `panzer`, `munster`, `anhaenger`, `menu`, `daten`, `c5`, `abwurf` ohne Befund; in `militaer` fehlten auf diesem Stand nur die Kartenzeichen von
Foxhound und Tigr-M. Unter Linux (WSL) `awacs`, `luftlage`, `aufklaerung`, `pegasus` ohne Befund, die Summen der Funde (`0x817ea860c21c66de`) und der Luftlage
(`0x7f2c24f5bee56e9a`) sind dieselben. Fensterskripte `awacs`, `pegasus`, `karte`, `militaer`, `munster`. `--sums` der Stadt unverändert, `check --quick`. Absichtlich gebrochen und gefunden: die eigene Seite auf dem Radar, Sicht durch Hügel, Funk, der eine Spur verschiebt, eine zu hohe
letzte Stufe, die leere Maschine als Ziel, ein Strahl, der überall zugleich ist.

**Was sie kostet** (`--munster-bilder DIR --nur awacs_zeit`, RTX 2070 SUPER, 1920 × 1080, Median): vor ihrem Platz 5,53 ms je Bild, dieselbe Ansicht ohne sie 4,69; in der Kabine 6,04,
am Pult in der Luft 4,22. Im Takt der Regeln (1 bis 2 ms) ist sie nicht zu messen. Die Luftlage neu zu malen kostet den Faden 28 ms (Entwicklungsbau).

**Offen**: Von Hand geflogen und gespielt hat es noch niemand. In der Luft wechselt man in der Kabine nur die Plätze, umhergehen kann man dort nicht.

## Rauch auf dem Übungsplatz, zweite Fassung (22.12.2026)

Größer, dichter, vom Wind bewegt; was der Rauch im Bild verdeckt, verdeckt er auch für die Besatzungen.

**Der Wind** steht an einer Stelle, `game2_core/nebel.rs` (`WIND`, `STEIGT`, `BOEEN`): 3,2 und 1,6 m/s am Boden, mit der Höhe mehr, in Böen, die mit ihm
über die Heide ziehen. `bild_rauch.rs` (`wetter`) gibt ihn an render3d weiter (`Scene::set_gusts`), mit der Uhr der Regeln: Bild und Regel haben dieselbe Böe
zur selben Zeit. In der Stadt weht es schwächer; ihre Schornsteine ziehen etwas mehr, dichter ist dort nichts geworden.

**Was es gibt** (`bild_panzer.rs`): Über einem Wrack steht eine Säule (`Effect::Pyre`), die sich umbiegt und eine Fahne zieht, je nach Größe des Fahrzeugs, eine
Minute voll und danach drei Minuten schwächer. Einschläge und Sprengungen lassen eine Wolke stehen (`Pall`), das Geschütz eine vor der Mündung (`Fume`), Ketten und
Räder eine lange Staubfahne (`Wake`). Nebelgranaten geben Wolken (`Wall`), die mit dem Wind ziehen; jede brennt ungleichmäßig und verschieden lang (11 bis 18 s), also
reißt eine Wand nach gut dreizehn Sekunden hier auf, während sie dort noch steht. Durch die eigene Optik sieht man vom eigenen Schuss wie bisher keinen Rauch.

**Eine Salve** (`nebel::salve`): Wer Rohre nach beiden Seiten hat, wirft acht Wolken gleichmäßig über den Bogen, den sie erreichen, höchstens 45 Grad nach jeder
Seite. Vorher flogen sie, wohin die Rohre gerade zeigten, und bei manchem Fahrzeug blieb genau vorn eine Lücke.

**Die Sicht** (`Nebelbild`): Jede Wolke und jede Säule ist eine Reihe von Kugeln, die mit derselben Formel ziehen wie die Bälle im Bild. `dichte(a, b)` ist die
optische Tiefe zwischen zwei Orten, ab `ZU` sieht niemand hindurch: keine Besatzung, kein Suchkopf. Das gilt in beide Richtungen und für Wände, Handgranaten und die
Säulen der Wracks. Kurzer Rauch (Schuss, Einschlag, Staub) verdeckt nur im Bild: Er ist nach wenigen Sekunden verweht. Alles rechnet mit `physics::math`, also
überall gleich.

**Was ihn rührt** (`Wirbelfeld`): Unter einem Rotor öffnet sich ein Loch, ein Fahrzeug zieht eine Gasse; beides schließt sich, wenn die Luft sich legt. Auch das gilt
für Bild und Regel.

**Was es kostet** (RTX 2070 SUPER, 1080p, das ruhigste Zehntel der Bilder, vorher -> nachher, je zweimal im Wechsel): acht Nebelwolken von außen 0,57 -> 1,22 bis 1,30 ms, mitten darin 0,50 -> 0,33;
zehn Wracks und sechzehn Wolken um die Kamera 1,39 -> 1,38 bis 1,58, quer dazu 1,18 -> 1,09, aus 200 m 0,33 -> 0,57; eine große Schlacht (fünf Zeitpunkte, nachher
mit den neuen Fahrzeugen der Modellliste) 0,16 bis 0,38 -> 0,40 bis 0,62, einzeln auch 1,71 und 1,91 gemessen, nicht wiederholt; die Stadt (je einmal) 0,25 wie vorher. Die Regel rechnet im schlimmsten Fall (24 Säulen, 40 Wolken, 24 Wirbel) eine halbe Millisekunde im Takt, ein Blick
0,6 µs. Der Platz für Teilchen (`bild_panzer.rs` `TEILCHEN`) ist sechsmal so groß (31 MB mehr auf der GPU): In einer großen Schlacht werden bis 6600 in der Sekunde geboren, mit dem alten Platz
wären die Säulen nach wenigen Sekunden abgerissen.

**Geprüft** in `--test nebel` (für den Vergleich mit dem Bild zusätzlich `--munster WELT --welt STADT`): die Formeln gegen die von render3d; eine Wand, die verdeckt und aufreißt;
jede Salve gegen den Blick von vorn; Rotor und Durchfahrt; zwei Besatzungen mit einer Wand dazwischen; und das Bild selbst: Vor einer Schachbrettwand wird gemessen, wie viel an
12 000 Stellen durch den Rauch kommt, gegen `dichte`. `--werte` schreibt die Messwerte heraus, `--tafel DIR` die Bilder. Bilderserien: `--rauch-bilder` mit `wand`, `heli`, `fern`; Kosten:
`--kosten --nur schlimm` (zehn Wracks und sechzehn Wolken um die Kamera).

## Militär-Runde 3: zusammengeführt (Stand 22.12.2026)

Visiere und Fahrersichten, Fahrwerk und Fernglas, Rauch, Minenräumen, Schießbahn, Kaserne, Anzeige, E-3A und die Modellliste liegen auf `claude/mil3` beisammen, dazu
Welle 5 Teil 2 der Stadt. Auf dem Platz sind es 86 Arten von Fahrzeugen und Flugzeugen statt 33.

- **Platz auf der Karte** (`fuhrpark::platz`): Die Netz- und Texturplätze wachsen von selbst durch Verdoppeln und halten dabei kurz den alten und den neuen Platz.
  Mit 258 Modellen waren das beim Laden 6,1 GB auf der Karte, danach 3,9 GB. Ab einem Viertel der Modelle sagt das Geladene, wie viel es wird, und der Platz wächst
  einmal auf dieses Maß: 4,9 GB in der Spitze, danach wie vorher 3,9 GB (die Fassung mit 33 Arten: 2,5 und 2,6 GB). Am Bild ändert das nichts. Gemessen je Prozess mit den
  Leistungszählern von Windows; die Summe der Karte taugt nicht, wenn nebenher andere rechnen.
- **Was die Arten im Bild kosten** (RTX 2070 SUPER, 1080p, `--munster-bilder … --nur zeichnen`, GPU, Median von 180 Bildern, 33 -> 86 Arten): Heide am Boden
  7,2 -> 8,2 ms, Heide weit 5,5 -> 6,7, über dem Hof 3,9 -> 6,1 (dreimal so viele Dreiecke), aus der Luft 3,6 -> 5,2, im Gefecht nach 73 s 8,2 -> 12,9. Gut eine halbe
  Millisekunde davon kommt auch dort, wo kein einziges Fahrzeug mehr zu sehen ist: Jedes Netz hat seinen Zeichenbefehl, auch ohne sichtbare Instanz. Im Gefecht kostet
  das Hochladen der bewegten Teile 1,3 statt 0,4 ms. Beides ist offen.
- **Anzeige:** Ein langer Name (UH-60M Black Hawk) bekommt die Zeile für sich, der Zustand steht dann über der Höhe.
- **Prüfung `visiere`:** Der Fahrer einer Kabine darf 82 % seines Blicks auf eigenen Teilen haben (kleine Panzerscheiben), ein Richtschütze 88 % (unter der eigenen Brücke).
  Vor jedem Schuss wird das Geschütz geheilt: Granaten, die nah einschlagen, beschädigten es, und ein beschädigtes streut mit Absicht.
- **Der volle Lauf** (Windows und Linux, 22.12.): 1785 von 1787 Skripten, rot nur `check.uis` auf beiden, das in einem Prozess länger als seine 15 Minuten brauchte. Seitdem hat `--check` sieben
  Teile, die nebeneinander laufen (`--check --teil NAME`, `main.rs` `TEILE`; der längste 11 Minuten auf einem vollen Rechner). Der Nachlauf mit beiden gebackenen Welten: 31 von 32. Unter Linux
  scheitert allein `boden` am Ladebildschirm der ganzen Stadt: der Speicherpuffer, den llvmpipe bindet, ist dafür zu klein (die Grenze aus Welle 5 Teil 1, siehe dort). Ohne die Stadt neben dem
  Programm wird es dort wie bisher übersprungen; alles vom Übungsplatz ist auch unter Linux grün.
- **Leere Gruppen** (gefunden und behoben 23.12., beim Zusammenführen mit dem Gelände): `--teil` hinter `--check` nennt einen Teil der ganzen Prüfung, `kaserne`, `raeumen`, `awacs`, `luftlage` und
  `kapitel` lasen das Wort aber auch selbst, als Teil der Gruppe, und fanden keinen dieses Namens. In der Testsuite prüften `kaserne`, `raeumen` und `awacs` darum nichts, `luftlage` nur sein `radar`,
  `kapitel` in der Stadt nur seine `wege`, und alle meldeten Erfolg. Jetzt laufen sie dort ganz (`main.rs` `nur_teil()`), und eine Gruppe, die nichts prüft und nicht sagt, warum, ist rot. Mit dem Gelände
  sind es zehn Teile (`--teil gelaende`: `tal`, `gelaende` und `rundgang`). Die Militär-Runde 4 fand denselben Fehler; geblieben ist eine Lösung für beide.


## Gelände: zusammengeführt (Stand 23.12.2026)

Die drei Teile liegen auf `claude/g2-gelaende` beisammen, dazu die Militär-Runden 3 und 4. Gebacken sind 73 Zellen, Schloss und Gut Lindenhof darin, und die 40 Modelle des Tals; `welt.py --stadt`
aus dem gemeinsamen Stand gibt dieselben Zellen wie die Stadt a4 des Teils „am Hang gebaut“.

- **Fehlen die Modelle `tal_*`** in einer Welt, stehen die Hänge braun und kahl da: Die Welt ist dann älter als das Tal und wird neu gebacken.
- **Licht am Morgen**: Der Nebel liegt jetzt mit dem Fluss 7 m tiefer als der Markt. Damit fehlte dem Schatten in der Stadt ein Drittel seines Lichts, das der Nebel vorher zurückwarf;
  `luft.rs` gibt es ihm wieder (`l.luft.ground`), der Markt sieht aus, wie er am 22.12. freigegeben wurde.
- **Alle zehn Teile von `--check`** mit der ganzen Stadt und dem Übungsplatz (Release, Windows): ohne Befund. Fensterskripte: die acht im Marktviertel und `stadt/fahrten.uis` ohne Befund.
- **Gefunden dabei**: Der Beginn einer Schicht blieb bis zu 25 s schwarz ([Die Schicht](#die-schicht)). Der Boden drückte rutschende Körper in sich hinein, ein Fehler der
  Physik-Bibliothek ([Physik-Korrektur](PHYSICS.md#die-seite-an-einer-flachen-kante-spiel-2-geländewelle)). Ein hochgehaltenes Räumschild grub, wenn der Bug einfederte: Ein Bergepanzer schob so 1,1 m Erde auf und saß darauf fest (`spiel.rs`, `karte_tick`).
- **Drei Prüfungen bestanden nur durch Glück** und sind neu geschrieben: `auto` fährt jetzt 28-mal gegen einen Bordstein aus Kästen und 28-mal gegen einen aus Dreiecken und bleibt immer auf den Rädern
  (mit der alten Physik blieb er in mindestens 10 der Fahrten gegen die Kästen nicht auf den Rädern); `fluss` stellt den Leopard vor die Brücke und nicht mehr auf einen Baum im Wald dahinter;
  `gametest cells` erlaubt zwei gleichen Läufen über Zellen und über ein Netz 1 cm Abstand statt 1 µm, denn von 60 Läufen gehen mit alter wie neuer Physik mehr als die Hälfte um einige Millimeter auseinander.
- **Unter 45° gegen einen 15 cm hohen Bordstein** fährt der Wagen des Spielers oft mit zwei Rädern oben an ihm entlang statt hinüber, solange niemand lenkt. Das war auf den Netzen der Stadt schon immer so.
- **Als Nächstes möglich**: die Geschichte im Schloss (fünf Punkte, [oben](#was-das-schloss-für-die-geschichte-braucht)) zusammen mit dem Schützenfest; Gras in den Gärten und auf dem Friedhof;
  die Höhen in GameCAD (GC5).

## Gelände: die Stadt am Hang gebaut (Stand 23.12.2026)

Das [Fundament](#gelände-für-die-ganze-stadt-das-fundament-stand-22122026) legte die Stadt grob auf ihre Hügel. Jetzt ist jedes Haus, jeder Hof und jedes Ufer für seinen Boden
gebaut. Der Plan bleibt flach, die Höhen kommen beim Bauen dazu. Der Markt liegt weiter auf 0.

| Was | Wie es am Hang gebaut ist | Datei |
|---|---|---|
| Haus | Die Geschosse sind waagrecht. Das Erdgeschoss liegt auf dem höchsten Gehweg vor der Front, bis 20 cm tiefer, wenn die Haustür sonst mehr als zwei Stufen bräuchte. Der Sockel reicht unter den tiefsten Boden; jede Tür hat ihre eigenen Stufen, jedes Tor und jeder Laden seine eigene Schwelle. Steht der Sockel hoch heraus, hat er Kellerfenster; steigt der Boden über ihn, steigt er in Stufen mit. | `hang.jfs`, `haus.jfs` |
| Hof | Alles steht aufrecht. Schuppen haben einen Sockel, der ausgleicht, ein Zaun geht von Pfosten zu Pfosten mit, eine Mauer in Stufen von 2,6 m. Fällt ein Hof mehr als 80 cm, teilt ihn eine Trockenmauer mit Stufen im Weg. | `hof.jfs`, `strassen.jfs` |
| Fluss und Mühlgraben | Ufermauern aus Quadern, 3 bis 4 m hoch, mit Fuß und Geländer; vier Treppen zum Wasser, zwei Stege mit Kahn. Die Pfeiler der Alten Brücke, die Joche der Stege und das Mühlrad reichen bis hinunter. | `ufer.jfs`, `bruecke.jfs`, `muehle.jfs` |
| Kirche, Bahnhof, Rathaus | auf der Höhe vor ihrem Eingang; Sockel und Strebepfeiler reichen bis in den Boden | `einzel.jfs`, `kirche.jfs` |
| Erlenried | Wohnhaus wie in der Stadt, Stall und Scheune eben auf einem Sockel | `weiler.jfs` |
| Schloss Hohenkalm | in vier Zellen der Stadt (2,−4 bis 3,−3), Vorhof auf 14 m, Innenhof auf 20 m. Wo Vorplatz und Rampe in den Hang schneiden, halten ihn Stützmauern. Durch den Park führt eine Schneise (7 Bäume des Plans weniger): von der Terrasse vor dem Tor sieht man über die Stadt. Seine Orte (`schloss_orte.jfs`) sind Anker der Stadt. | `schloss_hof.jfs`, `einzel_plan.jfs`, `stadt_planen.jfs` (`SCHNEISE`) |
| Bahn | Das Schotterbett liegt überall auf der Höhe der Bahnlinie, nicht auf dem Boden daneben: der liegt am Bahnhof bis 24 cm tiefer und vor dem Nordtunnel bis 80 cm höher. | `gelaende.jfs` (`bahn`), `boden.jfs` (`bettung`) |
| Straßenmöbel | Masten und Säulen stehen auf dem tiefsten Boden um ihren Fuß; die Stufe eines Brunnens gleicht die Schräge des Platzes aus. | `stadt_auftrag.jfs`, `moebel.jfs` |
| Gut Lindenhof | in einer eigenen Zelle (−7,−6) auf 23 m, nur der Hof mit seinen Bauten | `gut.jfs`, `stadtplan.jfs` (`GUT`) |

Gemessen um 901 Häuser: 835 stehen auf schrägem Boden, im Median fällt er um 20 cm, bei 95 % unter 52 cm, höchstens 71 cm. Die steilste Gasse ist die Kirchhofgasse mit
5,9 %. Treppen in Gassen braucht die Stadt darum keine.

**Wer zeichnet was.** Wiese, Feld, Obstwiese und das Wasser von Fluss und Mühlgraben sind in den Zellen nur Kollision (`nur_stoss`, Auftrag `tal: true`). Ihr Bild kommt vom Tal
des Spiels. Bett, Ufer, Wege, Höfe und der Rasen in der Stadt bleiben in den Zellen.

**Ohne Gelände** baut `--param gelaende=0` (`stadt.jfs`) die flache Stadt zum Vergleich; sonst liegt alles auf seinen Hügeln, auch das Marktviertel (`markt.jfs`).

### Das Backen kennt den Boden (`modeltool --grund`)

Kollision und ferne Stadt maßen ihre Höhen von y = 0. In der Unterstadt und auf dem Schloßberg galt deshalb vieles als „hoch oben“: Poller, Bänke und Stufen fehlten in der Kollision, und
an Zellgrenzen klafften beim Vereinfachen Spalten. `welt.py` schreibt jetzt zu jeder Zelle ihren Boden als Textdatei (`grund_von`), `modeltool` misst von ihm:

- Was man betritt oder befährt, behält in der Kollision seine Höhe auf 1 cm (bis dahin 3 cm).
- Punkte auf der Grenze einer Zelle bleiben, wo sie sind; T-Stöße einer schrägen Grenze sind glatt.
- Eine Platte nur für die Füße kommt nicht ins ferne Bild.
- Viele Stücke eines Teils werden nur dann eine Platte, wenn sie auch eben liegen: die Schienen einer Straße durch eine Senke waren ein gerades Brett, 4 cm über der Fahrbahn.
- Was betreten wird, bleibt auch dort, wo etwas darauf liegt: kleine Stücke eines Hofs unter zwei Beeten galten als verdeckt, und der Streifen zwischen den Beeten war ein Loch.
- Laub, das höher als 90 cm über dem Boden beginnt, hält niemanden auf; Stämme, Äste, Büsche und Hecken schon.

### Zahlen und Prüfung

| | flach (vor der Welle) | am Hang |
|---|---|---|
| Zellen | 72 | 73 (mit dem Gut) |
| Dreiecke aller Zellen (voller Stand) | 43,3 Millionen | 49,2 Millionen (mit Schloss und Gut) |
| dichteste Zelle | | −2,0 mit 2,95 Millionen |
| Befunde der Passung | 0 | 0 |
| kahle Wände | 0 | 0 |

Gebacken (`welt.py --stadt --release`, 73 Zellen):

| | flach | am Hang |
|---|---|---|
| nah | 424 MB | 462 MB |
| fern | 133 MB | 147 MB |
| Kollision | 9,9 MB, 1,14 Millionen Dreiecke | 12,1 MB, 1,36 Millionen Dreiecke |
| Dauer, alles neu | | 13,5 min |

Ein Bild kostet so viel wie in der grob aufgelegten Stadt des Fundaments (`--bench-teil stadt --nur fahren`, 1920 × 1080, RTX 2070 SUPER, Median der GPU): 5,7 ms gegen 5,6 ms.

In der gebackenen Welt geprüft:

| Prüfung | Ergebnis |
|---|---|
| Fahrbahnen (`--test gelaende --teil welt`) | 9273 Stellen, im Mittel 0,4 mm neben dem Gelände, 3 weiter als 2 cm |
| Schienen | 2370 Stellen, keine weiter als 2 cm |
| Gehwege | 10121 Stellen, keine weiter als 3 cm |
| Marktviertel (`--test boden`) | 81184 Strahlen, kein Loch, nichts zu tief |
| Kanten der Zellen (`--test grenzen`) | 98 von 98 |
| Wege zu Fuß (eine eigene Prüfung, `rundgang`, noch nicht im Repo: eine Figur läuft 86 Wege des Plans ab, dazu Bahnhof, Markt, Alte Brücke, Schloss am Stück) | 82 ohne Befund, kein Fall. Zwei Gehwege beginnen vor einem Mast (−176, −20) und vor dem Wagen des Onkels (−302, 13); Uferweg und Festplatzweg gehen hinter z 270 im Tal weiter, das diese Prüfung nicht lädt. |

In `modeltool --test ferne` stehen die neuen Prüfungen: ein Haus 20 m hoch am Hang gibt dieselbe Kollision wie unten, Gehwege an einem Buckel bleiben auf 1 cm, die Grenze zweier Zellen passt Punkt auf
Punkt, Schienen folgen einer Senke, zwischen zwei Beeten bleibt der Hof, das Laub eines Baums ist keine Wand, eine Hecke schon. Die dritte Zeile von `modeltool --checksum` heißt jetzt `stadt checksum=f5b4dee819289d33 results=25703614`.

**Eine Kiste schaukelte** im Marktviertel an der Zellgrenze (−256, −70) mit 1,19 rad/s, auf ebenem Boden mit glatten Kanten. Es war ein Fehler der Physik-Bibliothek, der jede Kiste auf jedem ebenen Netz traf
([PHYSICS.md](PHYSICS.md#die-seite-an-einer-flachen-kante-spiel-2-geländewelle)). Jetzt rutschen alle acht Kisten mit höchstens 0,0012 rad/s, auch über die Ecke von vier Zellen, die `--test grenzen` bis
dahin ausließ.

### Was das Raster der Höhen nicht hat

Die freigegebenen Höhen blieben, wie sie sind. An vier Stellen fehlt ihnen etwas; dort hilft der Bau:

- der Fuß der Freitreppe, der Streifen z 39,5 bis 42 des Vorhofs und die Kehre der Rampe: mit Mauern gelöst;
- die Bahnlinie: `hoehe` liegt neben ihr nicht auf ihrer Höhe (z −412 bis −330 und um z −86 und 94): mit dem eigenen Schotterbett gelöst.

### Der Plan aller Zellen in einem Lauf

`content/welt/planen.jfs` schreibt die Aufträge aller 73 Zellen in einem Lauf. Mit dem Gelände brauchte er mehr als die erlaubten 200 Millionen Schritte und brach ab. Ein Baum misst jetzt nur noch, was
in seiner Nähe steht (Netz über die Bauplätze, Umrisse der Sonderbauten und der Linien des Bodens), und die Platten einer Zelle, die ihre acht Nachbarn brauchen, werden einmal gerechnet. Die Aufträge sind
Byte für Byte dieselben, etwa 30 % der Schritte bleiben frei. Vor einem langen Backen zeigt `modeltool apps/game2/content/welt/planen.jfs --lauf` in 5 s, ob der Plan durchläuft.


## Gelände: was sich in der Stadt bewegt (Stand 23.12.2026)

Straßenbahn, Verkehr, Leute, der Wagen des Spielers, Geschichte, Botengänge, Fahrgäste und Schichten laufen auf dem Gelände. **Eine Höhe kommt immer aus
`Gelaende` oder aus der gebackenen Kollision.** `Orte` trägt das Gelände (`Orte.gelaende`, einmal gelesen, von allen geteilt).

| Hilfe in `game2_core/gelaende.rs` | |
|---|---|
| `welt(p)` | ein Punkt des flachen Plans (y = Höhe über dem Gehweg) in der Welt |
| `ueber(p)` | wie hoch ein Punkt der Welt über dem flachen Plan liegt: 0 auf jedem Gehweg, −0,15 auf jeder Fahrbahn |
| `aufgesetzt(ort, gier, räder, flach)` | ein Fahrzeug auf seinen Rädern, längs und quer geneigt |
| `gleis(z)` | die Strecke der Eisenbahn |

**Die Dateien bleiben flach**: `linie.jfs`, `netz.jfs`, `wege.bin` und `content/spiel/*.jfs` zählen über dem flachen Plan und werden beim Lesen einmal gehoben, die Punkte der
Zwischensequenzen beim Abspielen. Wer einen Hügel ändert, fasst sie nicht an; nur `wege.py --release` läuft noch einmal (es misst Bordsteine und Türschwellen
in der gebackenen Kollision).

- **Straßenbahn** (`bahn.rs`): beide Achsen liegen auf den Schienen. Die Steigung zieht mit 9,81 m/s² je Meter und Meter; der Fahrer nimmt bergauf mehr Stufen, hält den Wagen
  bergab mit der Bremse und bremst früher. Ein stehender Wagen ohne Stufe wird gehalten. Wer in der Schicht selbst fährt, braucht am Schloßberg Stufe 4 statt 1 und darf bergab
  nicht zu spät bremsen. Die Stange folgt dem Fahrdraht auch im Knick.
- **Verkehr** (`verkehr.rs`): Wagen, Karren und Pferd liegen je für sich auf der Fahrbahn; bergauf ziehen sie langsamer an, bergab bremsen sie früher.
  Um einen geparkten Wagen fahren sie am Hang wie auf der Ebene (siehe unten).
- **Leute** (`passanten.rs`, `wege.rs`, `bild_leute.rs`): sie gehen auf dem Boden ihrer Wege, die Füße folgen der Neigung, der Körper bleibt aufrecht (jedes Gelenk rückt um die Höhe
  des Bodens unter ihm). Dasselbe gilt für die Figur des Spielers. In eine Tür steigen sie Stufe für Stufe bis zur gebackenen Schwelle.
  Wer am Rand eines Platzes nicht weiterkommt, weil ein Durchgang zwischen zwei Ständen erst um die Ecke beginnt, geht jetzt um die Ecke (`um_die_ecke`); vorher zielte er 4,5 m
  voraus und lehnte am Stand, am Markt einmal 52 s.
- **Wagen des Spielers** (`spiel.rs`): die Feder und der Motor waren schon richtig; neu hält der Fuß auf der Bremse den stehenden Wagen, wenn niemand eine Taste drückt.
- **Spielstände**: Abschnitt `SPIE` Version 3. Ein Stand von früher bekommt die Höhen für Figur, Wagen, Kamera, Verkehr, die Leute der Geschichte, Kunden und Fahrgäste; die
  übrigen Leute beginnen neu, weil ihre Wege neu gebaut sind.
- **Zug der Ankunft** (`zug.rs`, `kapitel_orte.jfs`): er fährt nach Süden bis in den Tunnel und ist erst dort fort (z 992, vorher z 470 auf freiem Feld).

### Hinter einem geparkten Wagen

Wer an einem Wagen vorbei will, der in der Spur steht, hält rund 11 m davor, wartet den Gegenverkehr ab und schert links aus. Zwei Fälle, in denen ein Fahrzeug
trotzdem sehr lange stand, mit den Hügeln und ohne sie; die Steigung ändert den Abstand um höchstens 1 cm:

- **Zwei hintereinander** (behoben): das zweite sah nur das Nächste vor sich, also das erste, folgte ihm bis dicht an den Wagen und hatte keinen Platz mehr zum Ausscheren. Der
  Wagen des Spielers zählt jetzt für sich, auch wenn ein anderes Fahrzeug davor ist.
- **Am Ende der Spur** (so geblieben): hinter dem Wagen muss das Fahrzeug vor der Kreuzung wieder in seiner Spur sein. In der Bahnhofstraße (10 m breit, Spur 63 m lang) geht das,
  solange die Mitte des Wagens mindestens 18 m vor dem Ende der Spur steht; näher an der Kreuzung steht die Spur, bis der Spieler wegfährt. Dasselbe gilt für ein Fahrzeug,
  das schon näher als 10 m dahinter ist, wenn der Spieler abstellt. Ob es dort enger vorbei, zurück oder über den Gehweg darf, ist noch zu entscheiden.

Die 122 bis 199 s mitten in der Spur sind Warten auf Gegenverkehr und Straßenbahn: solange der Bahnwagen näher als rund 140 m ist, auch wenn er am Bahnhof steht, schert niemand aus.

| Ein Wagen steht 30 Minuten in der Bahnhofstraße, der ganze Verkehr: das längste Stehen | vorher | jetzt |
|---|---|---|
| mitten in der Spur (23 von 63 m), Hügel und flach | 1375 s, 958 s | 199 s, 122 s |
| am Ende der Spur (62 von 63 m), Hügel und flach | 1722 s, 1670 s | unverändert |

### Prüfen und Zahlen

```
build/win/game2.exe --test gelaende [--teil eben,naehte,strecken,bahn,verkehr,parken,leute,wagen,stand,welt] --welt build/game2-stadt
build/win/game2.exe --test rundgang --welt build/game2-stadt                       # die Figur läuft die 86 Wege des Plans ab (tests/rundgang.txt), 9 s
build/win/game2.exe --verkehr-bilder DIR --nur hang_ --welt build/game2-stadt       # Fahrzeuge und Straßenbahn am steilsten Stück
build/win/game2.exe --leute-bilder DIR --nur hang --welt build/game2-stadt          # Leute am Hang und auf den Stufen einer Tür
build/win/game2.exe --fahrten-bilder DIR --nur film --welt build/game2-stadt        # die Zwischensequenzen, der Zug nach Süden
python apps/game2/tools/wege.py --release --welt build/game2-stadt                  # nach jedem Backen, das Bordsteine oder Türen ändert
```

Die Gruppe `gelaende` prüft den Markt (genau 0), die ebenen Flächen, die Ränder der Raster (0,0 mm), die Neigungen, eine Runde der Bahn, zwölf Minuten Verkehr, das Vorbeifahren an
einem geparkten Wagen in zwölf Spuren (`--minuten 30`: die Tabelle oben), die Leute an vier Orten, den Wagen an drei steilen Stellen in drei Richtungen, einen alten Spielstand und in der gebackenen Stadt Fahrbahnen, Schienen und Gehwege an rund 21 000 Stellen gegen `hoehe`.
Dreizehn Fehler sind je einmal eingebaut worden (Höhen 2 mm höher, ein Raster verschoben, Höhen mal 1,1, Bahn 3 cm zu hoch, Bahn ungehalten, Rad 6 cm zu hoch, Fahrzeug kriecht im Stand,
Füße springen, Leute 1 m zu hoch, Wagen ohne Bremse, alter Stand ungehoben, Kollision 5 cm höher, Fahrzeug liegt eben auf dem Hang), alle hat die Gruppe gefunden; dazu zwei für den geparkten Wagen
(das Fahrzeug hält am Hang zu nah davor, das zweite sieht nur das erste).

| | flache Stadt | Gelände |
|---|---|---|
| Straßenbahn, steilstes Stück | | 5,7 % (über 12 m), 5,9 % zwischen den Achsen |
| Räder neben der Schiene | | höchstens 2 mm |
| Bahnhof – Schloß mit allen Halten | 387 s | 406 s |
| Straßenbahn von Hand, alle Stufen, 6 s | | bergauf (5,9 %) 1,5 m/s, bergab 4,8 m/s |
| Notbremsung aus 6,9 m/s | | 18 m, bergauf und bergab |
| Verkehr: Räder neben der Fahrbahn | | höchstens 3 mm; Neigung bis 6,5 % längs, 1,0 % quer |
| Verkehr, 30 Minuten | 107,8 km, 97 % in Fahrt | 106,1 km, 97 % in Fahrt |
| Leute: Tempo nah, fern | | 0,995 und 1,000 ihres eigenen |
| Wagen, Vollgas aus dem Stand, 6 s | | bergauf (6,1 %) 6,5 m/s, bergab 10,3 m/s |
| ein Takt des ganzen Spiels mit 450 Leuten (abwechselnd gemessen, je der kleinste Median) | 0,44 ms | 0,49 ms |
| Wagen geparkt, mit Handbremse, ohne Taste, je 10 bis 20 s bei 6,1 % | | 0 mm |

| Prüfsumme (`--sums`) | vorher | jetzt | warum |
|---|---|---|---|
| `nachbau` | `f20f4499a36535d3` | `18d4566d887111a5` | der stehende Wagen wird gehalten; Physik (vorher `bb192cc4059f8478`) |
| `welt` | `c403816dac1bf0a1` | `27d520f332a9f18a` | dasselbe, in der ganzen Stadt auf den Hügeln (Stadt a4); Physik (vorher `9157b4f5d064c9da`) |
| `leute` | `e09b31bf9af18002` | `6de6a256fe16ff98` | die Höhen, neue Wege und Türschwellen in `wege.bin` (Stadt a2), das Vorbeifahren am geparkten Wagen, die Leute gehen um die Ecke |
| `fahrten` | `da3ae38519d68e85` | `b53cab4633ad7f3a` | die Höhen, die neuen Wege, die Leute (Stadt a4); Physik (vorher `aa6ffd2d999ab9e0`) |
| `kapitel` | `28cde248cd63979b` | `63ef4afcfd01e52f` | die Höhen, der Zug bis in den Tunnel; Physik (vorher `80106668e85eb485`) |
| Szenen von `klang` | `2ecdf862667366c6` | `f19377ab7a88408d` | die Quellen liegen auf den Hügeln; Physik (vorher `77fd14d9d7edfa0d`) |
| `werkbank` | `7ebf31e3e8d20e67` | `7f241023cb15779b` | Physik |
| `schloss` | `9fa026d03821427b` | unverändert | |
| `lasten` (Übungsplatz) | `b2f6d353713f47e4` | `6cecfe959941fa46` | Physik |

„Physik“ ist die [Physik-Korrektur](PHYSICS.md#die-seite-an-einer-flachen-kante-spiel-2-geländewelle) vom 23.12.2026: Mit der alten Physik gibt derselbe Stand bei `werkbank`, `klang` und `lasten` wieder die alten Werte. Windows und Linux (WSL) rechnen alle dieselben Summen (Stadt a4).

**Stand**: auf a4 mit dem Tal sind `gelaende`, `rundgang`, `passanten`, `verkehr`, `leben`, `fahrten`, `schloss` (mit Gut Lindenhof), `boden`, `grenzen`, `tal` und `kapitel --nur-stadt` ohne Befund.

**Offen**:
- Ob ein Fahrzeug hinter einem Wagen, der am Ende der Spur steht, enger vorbei, zurück oder über den Gehweg darf (oben).

## Die drei Kranwagen (Stand 22.12.2026)

Drei geländegängige Autokrane mit Teleskopausleger. Anders als die Kräne der Bergepanzer heben sie wirklich: Paletten, Kisten, Fässer, Fahrzeuge und Wracks. Regeln in
`game2_core/kran.rs`, Anzeige in `kran_hud.rs`; Maße, Tempo und Tragkraft stehen je Fahrzeug in seiner `_masse.jfs` (`KRAN`).

| | Dateien | Achsen | Gewicht | hebt höchstens | Ausleger |
|---|---|---|---|---|---|
| Kranwagen, schwer | `kranwagen*.jfs` | vier, zwei lenken; geschützte Kabine | 44 t | 70 t bei 3 m | bis 38 m |
| Kranwagen, mittel | `kran_mittel*.jfs` | drei, alle lenken | 29 t | 20 t bei 3 m | bis 26 m |
| Kranwagen, leicht | `kran_leicht*.jfs` | zwei, beide lenken gegeneinander | 16 t | 10 t bei 2,5 m | bis 18 m |

Beim mittleren und beim leichten lenkt die Hinterachse nur im Schritt gegen (`GEGEN_BIS`: bis 12 km/h, ab 24 km/h steht sie gerade). Ohne das warf sie den leichten auf der Heide herum.

Sie stehen im Kasernenbereich auf dem Beton hinter der Werkstatt (`kranplatz.rs`, x -34 bis 34, z 944 bis 968). Dabei stehen zwei Lkw mit offener Ladefläche, ein leichter Spähwagen
und neben jedem Kran einige Lasten zum Üben; vor den Toren der Werkstatt bleibt der Hof frei. Alle schauen nach Süden zur Straße, man fährt also vorwärts vom Hof. Die zwei Lkw stehen auch
nach dem Zurücksetzen wieder offen da (`Panzer::offen_da`).

**Bedienen.** Drei Plätze: Fahrer (F1), Kranführer (F2, in der Krankabine), von außen (F3; steht der Kran, wirken die Hebel auch von dort).

| Taste | Pad | |
|---|---|---|
| B (auch X) | rechter Stick gedrückt | Stützen ausfahren; noch einmal: Der Kran packt sich selbst ein (Haken hoch, Ausleger ein, herum, ab, Stützen ein) |
| A D | linker Stick quer | drehen, rundum |
| W S | linker Stick hoch, tief | Ausleger heben, senken |
| linke, rechte Maustaste | RT, LT | Ausleger aus-, einfahren |
| Leertaste, Umschalt | B, LB | Haken hoch, tief |
| V | Y | Last anschlagen, lösen |
| 1, 2 | Steuerkreuz quer | die Last am Haken drehen |

**Abstützen** (`abstuetzen`, `ebene`): Die vier Träger fahren aus, die Teller gehen auf den Boden, der Wagen hebt sich rund 25 cm über seine Lage auf den Rädern und richtet sich
waagrecht. Danach hält ihn das Spiel genau dort (keine Schwerkraft, keine Federn), gleich was am Haken hängt. Es geht nicht im Fahren, nicht mit Anhänger, nicht ohne Platz
neben dem Wagen und nicht, wo die Stempel den Hang nicht ausgleichen. Solange etwas draußen oder oben ist, fährt er nicht an, und der Hinweis sagt, was.

**Haken und Seil** (`am_seil`): Der leere Haken ist ein gerechnetes Pendel; er legt sich auf den Boden oder auf die Last. Eine angeschlagene Last bleibt der Körper, der sie
war. Das Seil ist eine steife Feder, die nur zieht, vom Kopf des Auslegers zu dem Punkt, an dem die Ketten zusammenlaufen. So pendelt sie, dreht sich, setzt auf und stößt an
nach den Regeln der Physik. Pendeln und Drehen klingen ab; steht der Kran, hängt nach einer Weile alles still. Fahrzeuge hängen an einer Traverse über ihrem Schwerpunkt.
Lösen geht erst, wenn das Seil schlaff ist. Fährt der Ausleger ein, sinkt die Last mit seinem Kopf: vorher den Haken nachziehen, sonst schleift sie
am nächsten Lkw.

**Tragkraft** (`Kranbau::traegt`): eine Tabelle nach Ausladung, dazwischen gerade Linien, runde Zahlen des Spiels. Der schwere: 70 t bei 3 m, 25 t bei 8 m, 10 t bei 15 m,
3,2 t bei 30 m; der mittlere: 20 t, 7,6 t bei 8 m, 2,7 t bei 15 m; der leichte: 3 t bei 8 m, 1,1 t bei 14 m. Gewogen wird, was das Seil zieht. Bei 100 % hält jede Bewegung an,
die es schlimmer machte, der Rückweg bleibt frei. Er kippt nie. Ausleger und Gegengewicht stoßen an Wänden und Fahrzeugen an und halten.

**Die Ladeflächen der Lkw** (`ladung.rs` `lkw_bett`): Die fünf Lkw mit Pritsche (MAN SV, KamAZ-5350, FMTV, GBC 180, KrAZ-6322) lassen sich mit T öffnen und im Stand beladen,
vom Kran wie vom Stapler. Ihr Rumpf ist für Treffer ein Kasten; solange die Fläche offen ist, bekommen Lasten stattdessen Boden, Fahrerhaus, Schienen und Bänke zu spüren. Beim
Schließen oder Anfahren ist die Ladung verzurrt.

**Anzeige:** unten rechts Gewicht, erlaubtes Gewicht und Auslastung in Prozent, darunter Ausladung, Ausleger und Höhe über Grund. Im Bild ein Ring auf dem Boden genau unter
dem Haken mit gestricheltem Lot und Höhe, eine Marke an dem, was sich anschlagen ließe. Unten der nächste Schritt.

**Prüfen:** `--test kran`, jede Übung mit jedem der drei, `--nur kran_leicht` nur mit einem: fahren und nicht kippen, abstützen am Hang und neben einer Mauer, Palette auf den Lkw
und mitfahren, Wolf versetzen, Wrack heben, zu schwer, zu weit, ohne Stützen, Last und Ausleger gegen die Mauer, ruhiges Seil, zwei gleiche Läufe; am Stellplatz abstützen, einmal
rundum, einpacken, die Palette auf den Lkw daneben, vorwärts vom Hof. `--bruch WAS` macht absichtlich etwas falsch, das eine Prüfung finden muss (`lahm`, `flach`, `schief`, `stark`, `geist`, `zittert`, `anders`,
`zugestellt`, `schleift`). Dazu `--test hud` (jeder Platz mit und ohne Last in jedem Fenster), `tests/munster/kran.uis`, Bilder mit `--munster-bilder ORDNER --nur kran` (oder `kran_mittel`,
`kran_leicht`).

**Kosten im Bild** (RTX 2070 SUPER, 1080p, `--munster-bilder ... --nur zeichnen`, abwechselnd mit und ohne den ganzen Kranplatz, je zwei bis drei Läufe, der bessere Wert): Heide am
Boden 8,5 -> 8,5 ms, in der Werkstatt 7,2 -> 7,2, vor den drei Kränen 8,0 -> 7,2, vom Tor nach Osten 6,6 -> 8,8. Die Karte war dabei nicht ruhig, die Werte streuen um zwei
Millisekunden in beide Richtungen; ein Aufpreis der Kräne hebt sich davon nicht ab, ein kleinerer wäre so nicht zu sehen.

**Grenzen:** Die Besatzungen des Computers benutzen sie nicht. Sie heben keine Hubschrauber und Flugzeuge, nichts, in dem noch jemand sitzt oder das auf der Seite liegt. Ein Fahrzeug, das man
auf die Ladefläche eines Lkw setzt, steht auf dessen Rumpfkasten; Fahrzeuge gehören auf den Tieflader.

## Munster: der Fluss, der Testgraben und das Wasser (Stand 22.12.2026)

Am Ostrand des Platzes fließt ein Fluss von Norden nach Süden, daneben liegt am Hubschrauberlandeplatz ein Testgraben für die Brückenleger. Das Gefechtsfeld (x -470 bis
680, z -1060 bis 640) ist geblieben, wie es war. Der Auftrag: breite und schmale Stellen, an denen sich jede Brücke prüfen lässt, dazu Wasser, das sich wie Wasser verhält.

**Wo was liegt** (`game2_core/fluss.rs`, alles aus wenigen Listen; der Spiegel steht überall auf 6,0 m):

- **Der Fluss** (`FLUSS`): 20 bis 33 m breit im Wald, 65 bis 86 m am Uferplatz, 26 bis 36 m im Süden, in der Mitte bis 5,5 m tief (`TIEF`, ein Schild warnt davor). Die Strömung ist im Schmalen
  schneller. Am Rand Schilf, Sand, Steine; der Wald weicht zurück.
- **Der Uferplatz** (`PLATZ`): 90 × 230 m Beton, drei Rampen ins Wasser, zwei am anderen Ufer. `uferplatz(k)` gibt die Stellplätze, zwei Reihen zu 16. Im Startbild ist er der neunte Standort.
- **Der Testgraben** (`UEBERGAENGE`): sechs befestigte Übergänge, 8, 12, 16, 21, 24 und 32 m weit, jeder mit senkrechten Wänden, Vorplatz aus Beton, Schild und Pegel. Über den Damm mit Rohren
  (`DAMM`) führt die Straße vom Landeplatz.
- **Die Furt** (`FURT`, 1,0 m tief, mit Pfählen ausgesteckt) und **die feste Brücke** (`BRUECKE`, zwei Pfeilerreihen, trägt alles).
- **Jenseits des Geländes** fließt er weiter bis in den Dunst (`NORD`, `SUED`, je 15 km; `draussen`, `tal`): `bild_weite.rs` schneidet seine Aue, 72 m breit, aus Wäldern und Feldern, zeichnet Ufer, Wasser und Büsche; die Landstraßen gehen auf Brücken darüber. Man sieht das nur aus der Luft; dort ist es einfaches spiegelndes Wasser, das mit Wellen und Tiefe reicht bis 1.690 m.
- **Die Karte** zeigt den Fluss, die Weiten der Übergänge und die Tiefen von Furt und tiefer Stelle, wenn man heranholt.

**Welche Brücke wie weit reicht** (geprüft an allen Übergängen, danach fährt jedes Mal ein Leopard 2 hinüber):

| Brückenleger | Länge | 8 | 12 | 16 | 21 | 24 | 32 |
|---|---|---|---|---|---|---|---|
| Titan, Leguan, SPRAT | 26,0 m | ja | ja | ja | ja | ja | nein |
| MTU-90 | 24,0 m | ja | ja | ja | ja | nein | nein |
| MTU-20 | 20,0 m | ja | ja | ja | nein | nein | nein |
| M1074 JAB | 19,2 m | ja | ja | ja | nein | nein | nein |

Auf jeder Seite muss gut ein halber Meter aufliegen. Liegt ein Ende nicht auf, fährt die Brücke wieder ein und das Spiel sagt es.

**Was Wasser tut** (`wasser.rs`, `waten.rs`; die Rechnung läuft über `physics::math` und ist überall dieselbe):

- `Gelaende::spiegel(x, z)` (steht dort Wasser, wie hoch), `wasser(x, z)` (wie tief), `stroemung(x, z)`. Den alten Tümpel am Sandweg kennen sie auch.
- `wasser::Rumpf` sind Kästen, die Wasser verdrängen. `wasser::wirken` teilt sie in Zellen von etwa einem Meter und gibt jeder Auftrieb und Widerstand an ihrem Ort: Ein Rumpf liegt so tief, wie er wiegt, neigt sich
  unter einseitiger Last, treibt mit der Strömung, dreht sich.
- **Fahrzeuge** waten so tief, wie ihre `*_masse.jfs` sagt (`WASSER`, siehe `FAHRZEUG.md`; ohne Angabe nach Art und Gewicht). Tiefer läuft Wasser ein, der Motor säuft nach einigen Sekunden ab, es rollt
  nicht am Grund weiter. Die Besatzung steigt aus, für das Gefecht ist es verloren, aber kein Wrack: Ein Bergepanzer zieht es heraus, dann läuft es leer und fährt wieder. Ein Leopard 2 säuft nach 8 s ab.
- **Durch die Furt** kommen Kampfpanzer und Radpanzer trocken, ein HMMWV nicht. Der LKW HX watet 1,5 m (Angabe des Herstellers für die Reihe); mit den 0,8 m eines Lastwagens ohne Angabe wäre er im alten
  Tümpel stehen geblieben.
- **Der Spieler** geht langsamer, je tiefer er steht, und schwimmt, wo er nicht mehr stehen kann; über den breiten Fluss braucht er gut anderthalb Minuten und treibt 20 m ab.
- **Geschosse** schlagen an der Oberfläche auf, mit Zünder gehen sie dort los und reißen kein Loch. Nebelhandgranaten verlöschen. Was von der Ladefläche fällt, schwimmt erst und sinkt nach etwa einer Minute, ein dichtes
  Fass schwimmt weiter. Hubschrauber und Flugzeuge gehen unter, ein Feuer verlischt, sobald ihre Mitte unter Wasser liegt.
- **Mannschaften des Computers** fahren nicht in Wasser, das ihnen zu tief ist, über Brücken aber schon (`voraus` sieht mit einem Strahl nach, ob etwas trägt). Ihre Wege führen nirgends hindurch.

**Wie es aussieht**: [docs/RENDER3D.md, Wasser](RENDER3D.md#wasser-game2-der-fluss). `bild_wasser.rs` macht aus dem Gelände die Karte des Wassers (Strömung, Schaum an Furt, Pfeilern, Steinen und Rohren, die Höhe
des Waldes ringsum) und sagt je Bild, was die Fläche rührt: Rümpfe, Räder, Ketten, Schwimmer, Einschläge, der Wind eines Rotors. Schilf ist eine achte Pflanzenart, die nur in einem Band um den Spiegel wächst.
Den Beton des Uferplatzes, der Rampen und der Vorplätze legt `platte`. Die Stadt bekommt nichts davon.

**Was es kostet** (RTX 2070 SUPER, 1080p, GPU, Median von 180 Bildern): das Wasser selbst am Ufer 1,7 ms, am Graben 1,5, im Wald 0,8, aus 30 m Höhe 1,3, aus der Luft 0,6; ein ganzes Bild am Ufer 9,3 ms.
Abseits des Flusses, abwechselnd mit dem Stand davor gemessen, je zweimal, der bessere Wert: Heide am Boden 8,6 -> 9,2 ms (0,25 davon die Pflanzen), Heide weit 7,3 -> 7,6, Hof 6,3 -> 6,3, Gefecht nach 73 s
10,9 -> 11,6. Auf der Karte sind es am Hof 53 MB mehr (3.918 -> 3.971), im Gefecht 119. Die Stadt kostet so viel wie vorher (6,1 und 5,8 ms am Markt), ihre Summen sind dieselben.

**Geprüft** in `--test fluss` (14 Teile, je einzeln mit `--teil NAME`, die Brückenleger mit `--art NAME`), im Fensterskript `fluss` und in `render3dtest --test water` und `plants`. Bilder: `--munster-bilder DIR --nur fluss`
(`fluss_ufer`, `_graben`, `_furt`, `_sinkt`, `_schwimmt`, `_treffer`, `_hubschrauber`, `_leger`, …), Kosten `--nur fluss_kosten`. Zwölf absichtliche Fehler in einer Kopie des Kerns, jeder gefunden: Auftrieb zu
schwach, ein vollgelaufener Rumpf trägt, nichts läuft voll, keine Strömung am Schwimmer, Mannschaften sehen das Wasser nicht oder halten die Brücke für Wasser, Geschosse fallen durch, Lasten sinken nie, eine zu kurze
Brücke liegt, ein Übergang ist zu weit, Wege durchs Wasser, Feuer unter Wasser. Beim letzten fiel ein echter auf: Ein umgekipptes Wrack brannte unter Wasser weiter.

## Der Schwerlasttransporter SLT Mammut (Stand 22.12.2026)

Eine Zugmaschine 8x8 und ein Tieflader mit sieben Achsen, auf dem Panzer wirklich verladen und gefahren werden. Regeln: `game2_core/tieflader.rs`, das Gespann selbst
rechnet weiter `anhaenger.rs`. Die Modelle `slt_mammut*.jfs` und `slt_tieflader*.jfs` (heil und je zwei Wracks) haben keine Marken, Hoheitszeichen oder
Kennzeichen; Länge, Breite und Traglast folgen den Angaben der Bundeswehr, alles Übrige ist nach einem Foto geschätzt. Er steht aufgesattelt am Südrand des Hofs
(`schwertransport.rs`), voraus der Weg hinaus, hinter ihm Platz zum Auffahren.

**Tasten**

| | in der Zugmaschine | zu Fuß am Tieflader | im Fahrzeug darauf |
|---|---|---|---|
| V | aufsatteln, absatteln; am Seil: Winden an, halt | an einem Fahrzeug: Seil einhängen; Winden an, halt | |
| T | Rampen herunter, hoch; Seil aushängen | dasselbe | |
| B | verzurren, losmachen | dasselbe | dasselbe |
| X | Rundumleuchten | | |

**Verladen.** Mit eigener Kraft fährt alles hinauf, was passt. Vor den Rampen steht unten, wie weit es noch ist und wie viele Zentimeter zu welcher Seite, oder warum es nicht geht:
zu schwer, zu breit, zu lang, mit dem, was schon steht, zusammen zu schwer (70 t), jeweils mit beiden Zahlen. Auf den Rampen fährt niemand schneller als Schritt. Mehrere
kleine Fahrzeuge stehen hintereinander, solange Platz und Gewicht reichen.

**Verzurren** gilt für alles, was still und ganz auf dem Deck steht, gleich wie es dorthin kam. Setzt es ein Kranwagen dort ab, muss erst dessen Haken gelöst sein. Danach ist die Ladung ein Teil des Tiefladers:
`Simulation::set_mass` gibt ihm Masse, Schwerpunkt und Trägheit beider, und was die Ladung stößt, stößt ihn. Ketten mit Spannern gehen von ihr zu den Ösen im Rand des Decks. Lose
hält sie nur die Reibung (0,30): In einer Vollbremsung rutscht ein Leopard fast einen Meter, die Anzeige warnt vorher. Wer in dem verladenen Panzer sitzt, bleibt darin.

**Die Winden** ziehen, was nicht fährt, auch ausgebrannte Wracks: zu Fuß an sein Ende treten, V hängt die zwei Seile ein, noch einmal V zieht. Stehen darf es bis 34 m
hinter dem Deck und nicht zu schräg; sonst steht da, warum nicht.

**Das Gespann** knickt am Sattel, die Achsen des Tiefladers lenken nach dem Knick, sein Hals drückt auf die hinteren Achsen der Zugmaschine. Beladen ist es träge (Zahlen unten).
Steht es, wird es gehalten, auch am Hang und auch mit offenen Rampen; mit offenen Rampen fährt es nicht los. Allein steht der Tieflader auf seinen Stützen. Wird die Zugmaschine
zerstört, bleibt die Ladung fest; wird es der Tieflader, steht sie frei darauf. Fremde Besatzungen benutzen ihn nicht, schießen aber darauf.

```sh
build/win/game2.exe --test tieflader                 # nur die Regeln, ohne gebackene Welt
build/win/game2.exe --test hud --munster WELT --welt build/game2-stadt
build/win/game2.exe --munster-bilder DIR --nur slt --munster WELT --welt build/game2-stadt    # auch einzeln: slt_leer, slt_rampen, slt_beladen, slt_winde ...
python apps/game2/tools/munster.py --skripte slt --aus WELT --spiel build/win/game2.exe
```

**Was er kann** (`--test tieflader`, mit einem Leopard 2 von 66,5 t auf 28 t Tieflader, gerechnet, nicht vom Vorbild gemessen):

| | leer | beladen |
|---|---|---|
| 30 km/h nach | 6 s | 14 s |
| Bremsweg aus 30 km/h | 7,5 m | 9,9 m |
| höchstens auf der Ebene | | 58 km/h |
| 12 % bergauf | | 11 km/h |
| engster Kreis (Zugmaschine, Tieflader) | | 12,1 m, 10,3 m |

Rampen herunter: 6 s. Der Leopard ist nach 9 s oben und fährt dabei bis 15 Grad steil, mit der Winde dauert es 32 s. In einer Vollbremsung aus 29 km/h rutscht er lose 0,91 m,
verzurrt gar nicht. Über die Heide (105 s, 14 m Höhenunterschied) neigt sich der Zug höchstens 4,2 Grad gegen den Boden. 68 Arten passen auf das Deck; zu lang sind
der Brückenleger SPRAT (14,3 m) und der schwere Kranwagen (10,5 m).

**Geprüft**: `tieflader` in 15 Teilen mit 158 Prüfungen (ein Kranwagen setzt einen Wolf auf das Deck, dort wird er verzurrt; auf dem Hof unter allen Fahrzeugen
ist der Zug vom ersten Takt an und nach dem Aufstellen aufgesattelt, seine Rampen haben Platz, voraus ist frei), physicstest `mass` (1414). Absichtlich gebrochen und gefunden, sechzehnmal: zu schwer, zu breit, zu lang und zusammen zu schwer
erlaubt; Ketten, die nicht halten; eine Ladung ohne Gewicht; lose Ladung, die klebt; starre Achsen; ein Zug, den im Stand nichts hält; kein Schritttempo auf den Rampen; zu schwache
Winden; schräger Zug; Stöße, die verpuffen; Rampen, die durch ein Fahrzeug klappen; Verzurren am Kranhaken; ein Zug, der erst
nach einer Sekunde aufgesattelt ist. `modeltool --pruefen`: 0 Befunde an beiden Modellen heil (Räder an beiden Anschlägen, Rampen
in drei Stellungen, Türen offen) und an allen vier Wracks; mit `teile=1` 73 596 Dreiecke die Zugmaschine, 28 220 der Tieflader.

Der linke Stick am Pad klappt zu Fuß überall dort die Rampen, wo der Hinweis es sagt, auch hinter ihnen und auf dem Deck; erst weiter weg nimmt er das Fernglas
(`app::pad_glas`, geprüft in `hud`).

**Offen**: Auf dem Pad liegen nur Rampen und Winden, nicht das Verzurren. Hängen an einem ausgebrannten Wrack lose Teile, stehen sie auf dem Deck neben dem Rand
in der Luft.

## Der Spähwagen Fennek (Stand 23.12.2026)

Ein Radspähwagen, der hinter einer Kuppe steht und nur mit dem Kopf auf seinem Mast darüber schaut. `content/fahrzeuge/fennek*.jfs`, Art `Fennek`, gebaut nach
`FAHRZEUG.md`; Form und Maße nach öffentlichen Bildern und Angaben (5,58 m lang, 2,55 m breit, Dach 1,79 m, Radstand 3,00 m, 10,3 t, 115 km/h, drei Mann; der
Kopf bis 3,30 m über dem Boden). Er steht in einer Lücke am Hof bei (-30, 741), Nase nach Norden; der Fahrzeughof ist nicht breiter geworden.

**Die Plätze**: F1 Fahrer hinter der großen Frontscheibe, F2 Waffenstation (12,7 mm, Bildschirm wie die Nachbarn), F3 außen, F4 Beobachter. Die sechs Nebelbecher
sitzen an der Wanne (`NEBEL_AN = "wanne"`): Die Salve dreht sich nicht mit der Waffenstation.

**Der Mast** (`game2_core/mast.rs`). Das Modell nennt ihn mit seinen Gelenken: `nutzen: "mast"` (das untere Rohr, `schub`; das obere geht mit `"mit"` mit), zweimal
`nutzen: "kopf"` (drehen, nicken) und `MAST_AUGE`, das Auge im Kopf. Mehr braucht ein anderes Fahrzeug dafür nicht (`bauart.rs`: `Bauart::mast`).

- **B** fährt ihn aus und ein, an jedem Platz (am Pad das Steuerkreuz zur Seite). Hinaus geht er nur bis Schritt; solange er draußen ist, fährt der Wagen höchstens
  1,4 m/s, was auch das Pedal sagt, und die Anzeige sagt, warum.
- Das MG kommt an den Rohren nicht vorbei: Steht es darüber, dreht die Station erst zur Seite, danach bleibt sie davor stehen (`Technik::sperrt`, aus Rohrlänge und
  Ort des Mastes gerechnet). Ist der Mast
  eingefahren, hebt sich das Rohr über dem Kopf, den Luken und den Kästen auf dem Dach (`schussfeld.txt`).
- **Durch den Kopf** (F4): die Maus dreht ihn ganz herum, um so viel langsamer, wie das Bild näher ist (2-, 6-, 14-fach, Mausrad). Er bleibt auf seiner Richtung und
  waagerecht, während der Wagen unter ihm fährt. Unter dem Kreuz stehen Entfernung, Vergrößerung und Bildart, am Rand die Höhe des Masts.
- **N** schaltet das Wärmebild ein: Fahrzeuge, Motoren und Einschläge hell, Himmel und Gelände grau (`szene.rs` `waermebild`, `bild_panzer.rs`). Damit wird ein Fahrzeug
  ein Viertel weiter weg erkannt.
- **Der Fund**: Was der Kopf im Bild hat, wird nach einer halben bis zwei Sekunden mit Namen genannt und steht genau auf der Karte (`aufklaerung.rs` `vom_mast`), wenn
  kein Hügel, Haus, Wald oder Rauch dazwischen liegt. Die Feuerleitkarte der Haubitzen legt sich darauf, und die eigenen Besatzungen wissen davon (`hinweise`), auch
  ohne den Pegasus.
- Sitzt der Spieler am Steuer oder an der Waffe, schwenkt der Beobachter den Kopf selbst über 78 Grad nach jeder Seite und meldet.
- Der Kopf ist ein eigenes Teil im Schaden (`optik` der Wanne). Ohne ihn bleibt der Schirm dunkel; das MG behält sein Visier.

**Im Gefecht** (`spaeher.rs`): Seine Besatzung nimmt den Weg, auf dem der nächste Gegner zu den eigenen kommt, und sucht in der Nähe einen Ort, von dem der Kopf ein
Stück dieses Wegs sieht und der Wagen selbst nicht zu sehen ist (kein Wald dazwischen, nicht näher als 370 m daran). Findet sie keinen, sucht sie weiter ringsum. Dort
fährt sie den Mast aus, schwenkt den Kopf um die Richtung, aus der er kommt, wartet so lange, wie er bis dahin brauchen kann, und meldet. Steht der Wagen selbst in Sicht
von etwas, das ihm schaden kann, wird er getroffen oder kommt ihm jemand auf 330 m nah: Mast ein, Nebel, weg hinter die nächste Kuppe. Mit dem MG schießt sie nur auf das,
was es durchschlägt.

Dabei fiel ein älterer Fehler auf: Die Besatzungen aller Radfahrzeuge wollten auf der Stelle drehen wie ein Panzer, wenn ihr Weg hinter ihnen begann, und blieben dann
stehen (`panzer_ki.rs` `dreht_im_stand`). Jetzt fahren sie im Bogen herum, und wer dabei hängen bleibt, setzt zurück.

**Gemessen**: Das Auge steht mit dem Mast 1,59 m über dem Dach, eingefahren 0,34 m, dazwischen liegen 3,0 s. Mit dem Mast draußen fährt er höchstens 1,5 m/s, sonst
113 km/h, ohne von selbst zu kippen oder zu schleudern. Hinter einer Kuppe steht ein T-90M in 621 m Entfernung mit ausgefahrenem Mast auf der Karte und sonst nicht. In
einem Gefecht zwei gegen zwei meldet er von fünf der sechs versuchten Startplätze aus, zuerst nach 52 bis 77 s.

**Geprüft** in `--test mast` (`t_mast.rs`, 51 Prüfungen: Gelenke, Fahren und MG am Mast, Blick, Kuppe, was nicht gesehen werden darf, Schwenk der Besatzung, Nebel, Wenden auf Rädern, Gefecht; `--werte`
schreibt den Lauf des Gefechts mit), dazu das Fensterskript `fennek` und die Bilder `--munster-bilder DIR --nur fennek`.
Zwanzig absichtliche Fehler in einer Kopie des Kerns, jeder gefunden: Sicht durch Hügel, Rauch oder Wald, eigene Fahrzeuge als Fund, Tempo und MG am Mast, ein Kopf, der sich mit dem
Wagen dreht, ein zu kurzer Mast, falscher Ort und falsche Entfernung, kein Schwenk, ein zerstörter Kopf oder ein leerer Wagen, der weiter sieht, Wenden auf der Stelle.

**Offen**: Im Wald und hinter ihm nützt der Mast nichts, er ist niedriger als die Bäume. Der eingefahrene Kopf steht sichtbar auf dem Dach, nur sein Kasten liegt darin.

## Munster: Schwimmbrücken und Fähren (Stand 23.12.2026)

Am Uferplatz stehen Brückenfahrzeuge, die ins Wasser fahren, ihre Schwimmkörper ausklappen und sich aneinanderhängen: zwei sind eine Fähre für einen Kampfpanzer, so viele wie nötig eine
Brücke über den Fluss. Dazu kommen die Faltbrücken, deren Glieder ein Lastwagen ins Wasser gleiten lässt und ein Boot zusammenschiebt. Einer allein kann alles von Hand tun oder die Besatzungen des
Computers bauen und abbauen lassen.

| Gerät | Nation | am Platz | je Glied | Brücke über den Fluss (83 m) | Aufbau, Abbau | Fähre für den Leopard 2 |
|---|---|---|---|---|---|---|
| Amphibie M3 | DE, GB | 10 | 6,57 m | 10 Glieder | 397 s, 350 s | zwei |
| EFA | FR | 4 | 23,6 m | 3 Glieder | 200 s, 316 s | eine allein |
| PMM-2M | RU | 7 | 10,0 m | 7 Glieder | 337 s, 267 s | zwei |
| IRB mit M1977 CBT und Boot M30 BEB | US | 3 | 6,95 m | keine, nur die Fähre | 389 s, 621 s | drei |
| PMP mit KrAZ-6322 und Boot BMK-130M | UA | 3 | 6,80 m | keine, nur die Fähre | 376 s, 584 s | drei |

(Zeiten im Spiel, gemessen von der Prüfgruppe; über der Brücke ist der Leopard 2 in 36 bis 38 s.)

**Bedienen** (unten steht immer, was gerade geht und was fehlt; in der Ecke die Reihe von oben, das eigene Glied hell, je Glied wie hoch die Fahrbahn über dem Wasser liegt):

| Taste | Brückenfahrzeug | Lastwagen der Faltbrücke | Boot |
|---|---|---|---|
| W S A D | vor, zurück, drehen; an Land lenken | fahren | vor, zurück, drehen |
| Umschalt + A D | seitwärts | | seitwärts |
| B | Schwimmkörper aus und ein | Glied abladen, aufladen | |
| V | koppeln, lösen | | Glied fassen, koppeln, lösen |
| T | Rampen legen, heben | | Rampen der Reihe |
| 1 | Brücke bauen lassen | Fähre bauen lassen | Fähre bauen lassen |
| 2 | Brücke abbauen lassen | Fähre abbauen lassen | Fähre abbauen lassen |

**Wie es sich verhält** (`game2_core/schwimmbruecke.rs`; nichts darin kennt ein bestimmtes Fahrzeug, alles steht in `PONTON`, siehe [FAHRZEUG.md](../apps/game2/content/fahrzeuge/FAHRZEUG.md)):

- **Halten:** Ausgeklappt halten die Düsen das Glied, wo es ist, auch gegen die Strömung. Die Tasten verschieben diesen Platz; bei einer gekoppelten Reihe den aller zugleich.
- **Koppeln:** Liegen zwei nah und gerade genug (bis 1,7 m und 13°), zieht V sie in knapp 4 s mit höchstens 0,6 m/s zusammen. Vorher sagt der Hinweis, wie weit es noch ist oder dass sie schief oder verkehrt liegen.
  Verschiedene Bauarten koppeln nicht.
- **Tragen:** Jedes Glied ist ein eigener Körper im Wasser, zwischen zweien sitzt ein Gelenk, das sich um wenige Grad biegt: Unter dem Panzer sinkt eines und zieht die Nachbarn mit. Die Fahrbahn der M3 liegt leer
  1,05 m über dem Wasser, unter dem Leopard 2 noch 0,51 bis 0,76 m. Kommt die Kante unter Wasser, läuft das Glied voll: Eine einzelne M3 unter einem Leopard 2 ist nach 15 s gesunken.
- **Treffer:** Ein zerstörtes Glied reißt aus der Reihe, sinkt und lässt eine Lücke; die übrigen schwimmen weiter.
- **Rampen:** T legt sie, wenn fester Boden in Reichweite ist, sonst sagt das Spiel „Näher ans Ufer“. Eine Fähre hält dabei die am anderen Ende schon angehoben bereit. Noch einmal T hebt sie zum Ablegen, ein
  drittes Mal fern vom Ufer holt sie ganz ein. Während der Fahrt sind sie angehoben (M3, EFA) oder stehen steil (PMM-2M, IRB, PMP).
- **Zu Fuß** geht man über die Decks. In die Brückenfahrzeuge, Lastwagen und Boote steigt man ein, in ein Glied der Faltbrücke nicht: Es hat keinen Motor.

**Die Besatzungen** (`brueckenbau.rs`): Auf 1 fahren so viele, wie die Stelle braucht, nacheinander über die Gasse zur Rampe, schwimmen auf, klappen auf und legen sich von unterstrom an die Reihe; das erste legt seine
Rampen ans nahe Ufer, das letzte ans ferne. Was schon frei und leer im Wasser schwimmt, macht als Erstes mit. Wer in einem sitzt, fährt mit; wer selbst steuert, hat es für sich, 1 gibt es der Besatzung zurück. Auf 2 geht alles rückwärts, jedes steht danach wieder auf seinem Platz.
Ist ein Glied verloren oder steht etwas darauf, sagt das Spiel es.

**Die Faltbrücken** (`faltbruecke.rs`): Das Glied liegt gefaltet auf dem Lastwagen. Der setzt rückwärts die nördliche Rampe hinunter, bis es hinter seinem Heck tief genug ist; auf B gleitet es über die Rollen, kippt, schwimmt und klappt
von selbst auf. Zurück geht es ebenso: Heck davor, B, es faltet sich und die Winde zieht es herauf. Das Boot fasst mit dem Bug die Seite eines Glieds und schiebt die ganze Reihe. **Vereinfacht:** Wirkliche Fähren aus diesen
Gliedern sind länger (fünf bis sechs) und haben eigene Uferglieder; hier hat jedes Glied Rampen, und drei tragen den Leopard 2, weil die Rampen am Ufer sehr steif stützen. Es gibt je Nation drei Glieder und ein Boot, also keine ganze Brücke.

**Woher die Maße** kommen, steht oben in jeder `*_masse.jfs`. Es sind Spielmodelle: außen und in der Bewegung nach öffentlichen Bildern und Angaben, innen nichts.

**Kosten** (RTX 2070 SUPER, abwechselnd mit der Welt ohne die neuen Modelle gemessen): 35 Fahrzeuge mehr auf dem Platz. Wo der Uferplatz nicht im Bild ist (Heide, Gefecht, Schießbahn), sind Dreiecke und
Zeichenbefehle dieselben. Mit ihm im Bild kommen bis zu 1,3 Millionen Dreiecke und 480 Befehle dazu: am Graben 7,2 -> 8,0 ms, von oben 6,6 -> 8,2, aus der Luft 5,4 -> 7,6, am Ufer 9,1 -> 9,2 (GPU, Median, der beste von drei Läufen). Geladen sind 45 MB Texturen und 1,5 Millionen Dreiecke mehr. Dabei
fiel auf, dass der Übungsplatz damit auf 8 GB nicht mehr lud, weil `Renderer::trim` beim Aufräumen alles kurz doppelt hielt; jetzt wartet es nach jedem Feld auf die GPU, und die Spitze liegt bei 5,4 GB.

**Geprüft** in `--test schwimmbruecke` (Teile `angaben`, `einfahrt`, `koppeln`, `lang`, `faehre`, `bruecke`, `mitten`, `treffer`, `abladen`, `boot`, `allein`, `aussteigen`, `faehrbau`, einzeln mit `--teil NAME`, eine Art mit `--art NAME`) und im Fensterskript
`schwimmbruecke`. Bilder: `--munster-bilder DIR --nur schwimmbruecke [--art amphibie_m3|efa|pmm_2m]` und `--nur faltbruecke [--art irb|pmp]`. 
Zwanzig absichtliche Fehler in einer Kopie des Kerns, jeder gefunden: falsche Teilung, fremde Bauarten koppeln, Koppeln aus der Ferne oder mit einem Ruck, eine Last, die nichts wiegt, ein Glied, das nie vollläuft,
Aufklappen an Land, Düsen ohne Schub, Rampen durch den eigenen Aufbau, ein zerstörtes Glied, das in der Reihe bleibt, Mitwasser, das mit untergeht, Abladen an Land und Aufladen aus der Ferne, ein verdeckter Lastwagen, Einsteigen
in ein Glied ohne Motor, ein falscher Platz nach dem Rückbau, eine Besatzung, die auf der Brücke vor dem Wasser hält, Gischt auf der Fahrbahn, ein schwimmendes Glied, das niemand mitnimmt, eine Fähre, die nicht abgebaut wird.


## Munster: Fahrzeuge, die schwimmen (Stand 23.12.2026)

Acht Fahrzeuge schwimmen über den Fluss. Fünf sind neu und stehen am Uferplatz mit der Nase zum Wasser (`src/schwimmplatz.rs`); BMP-3, BMP-2 und VBL stehen
weiter auf dem Kasernenhof und fahren hin. Ob die Ausführung wirklich schwimmt und wie sie aussieht, ist vorher nachgelesen; ersetzt werden musste keines.

| Gerät | Datei | im Wasser |
|---|---|---|
| Transportpanzer Fuchs (Deutschland) | `fuchs` | frühe, schwimmfähige Ausführung: zwei Ruderpropeller, Schwallbrett in zwei Teilen, MG3 auf der Luke |
| ACV-P (USA) | `acv` | acht Räder, zwei Propeller im Heck, Ansaugmast, Schwallbrett auf der Haube, 12,7-mm-Waffenstation |
| BvS10 Viking (Großbritannien) | `viking`, `viking_hinten` | zwei Wagen mit Lenkgelenk; die Ketten paddeln, kein Propeller |
| BTR-82A (Russland) | `btr_82a` | ein Wasserstrahl hinter zwei Deckeln, 30-mm-Kanone außen auf dem Turm |
| BTR-4E (Ukraine) | `btr_4` | zwei Propeller in Düsen, Waffenstation mit 30-mm-Kanone und zwei Flugkörpern |
| BMP-3 (Russland) | `bmp_3` | zwei Wasserstrahlen, sie lenken mit ihrem Unterschied; Ansaugmast |
| BMP-2 (Ukraine) | `bmp_2` | die Ketten paddeln |
| VBL (Frankreich) | `vbl` | eine Schraube, gelenkt mit den Vorderrädern |

**Schwimmbereit machen: Z** (am Gamepad Y). Schwallbrett, Strahldeckel, Lenzrohre und Ansaugmast fahren in einigen Sekunden heraus, die Lenzpumpen laufen. Wem
das Schwallbrett die Sicht nimmt, dem geht die Luke auf, und er schaut darüber hinweg (`WASSER.auge`). Noch einmal Z: wieder fahrbereit. Die
Besatzung sagt es an, der Hinweis am Ufer nennt die Taste, die Tastenhilfe hat im Wasser eigene Zeilen. In der Ecke des Fahrzeugs steht, ob es schwimmbereit ist,
wie viel Prozent Wasser im Rumpf stehen und wie viele Lecks er hat (`src/wasser_hud.rs`).

**Die Regeln** (`game2_core/schwimmen.rs`, auf den Kräften von `wasser.rs`):

- **Antrieb.** Jeder Propeller oder Strahl schiebt an seiner Stelle am Heck (`WASSER.schub`), Ketten am unteren Lauf. Wie stark, folgt aus dem Tempo der Maße: so
  stark, wie das Wasser den Rumpf bei diesem Tempo bremst. Beim Hineinfahren greift er erst, wenn er im Wasser ist; Räder und Ketten treiben, solange sie Grund
  haben. Ruder schwenken den Schub, zwei Strahlen und Ketten lenken mit ihrem Unterschied. Die Bremse schiebt gegen die Fahrt.
- **Dicht oder nicht.** Bereit halten die Pumpen den Rumpf trocken. Ohne Schwallbrett drückt die Bugwelle Wasser hinein, es läuft langsam voll, und ein
  Propeller, der nicht bereit ist, schiebt kaum. Liegt das Deck unter Wasser, geht es schnell.
- **Treffer.** Was unter dem Deck durchschlägt, macht ein Loch an dieser Stelle; wie viel hineinläuft, hängt von Kaliber und Tiefe unter dem Spiegel ab. Löcher
  eines schweren MG schaffen die Pumpen, eine Panzergranate nicht. Der Rumpf sinkt an der Seite tiefer, der Motor geht aus, die Besatzung steigt aus. Ein
  Bergepanzer schließt die Löcher.
- **Bewegung.** Der Fluss nimmt es mit, kleine Wellen schaukeln es, das Kielwasser anderer Fahrzeuge auch, ein Schuss zur Seite lässt es schwanken. An der Rampe
  und an den flachen Ufern des Flusses kommt es hinaus (keines steigt mehr als 22 cm je Meter), an den Betonwänden des Testgrabens nicht.
- **Schwimmlage.** Das Spiel kennt vom Gewicht nur die Mitte des Kastens. Damit läge der BMP-3 mit der Nase unter Wasser. Ein echtes Fahrzeug ist so beladen, dass es
  waagerecht schwimmt; `schwimmen::trimm` verschiebt deshalb im Wasser das Gewicht dorthin, wo der Rumpf es trägt. Schief liegt es erst durch Löcher, Wellen und Schub.
- **Zwei Wagen** (`glied.rs`): Der Viking schwimmt als Gespann, der hintere Wagen paddelt mit. Die Zylinder am Gelenk drücken beide in den Winkel, den der
  Fahrer lenkt, an Land wie im Wasser; ohne sie blieb rückwärts ein Knick von 32 Grad stehen. Kran und Tieflader nehmen die zwei gekoppelten Wagen nicht.

**Der Computer** (`schwimmen::besatzung`, `netz`): Fahrzeuge, die schwimmen, haben ein eigenes Wegenetz mit den Rampen und Kanten über den Fluss. Am Ufer hält die
Besatzung, macht schwimmbereit, quert mit vollem Schub, auch wenn drüben ein Ziel auftaucht (sie hält erst, wenn sie drei Sekunden aus dem Wasser ist), und klappt fünf Sekunden nach dem Aussteigen aus dem Wasser alles
wieder ein. Alle anderen Fahrzeuge meiden tiefes Wasser wie bisher. Im Gefecht mit eigener Besatzung fährt der BMP-3; die anderen sieben warten wie alles aus
der Modellliste auf ihrem Platz (`Art::wartet`), damit beide Seiten so stark bleiben, wie sie waren.

**Das Bild:** Schraubenwasser am Heck so stark wie der Schub, Strahlen aus den Lenzrohren, solange etwas zu lenzen ist, Schaum und Ringe im Kielwasser
(`bild_wasser.rs`, `bild_panzer.rs`). Eine Scheibe, deren Mitte unter Wasser ist, wird nicht gezeichnet (`Eins::glas`).
In der Kabine liegt keine Wasserfläche: `WASSER.innen` sagt, was innen trocken ist (`bild_wasser::innen`, `Scene::set_water_dry`), für den eigenen Wagen oder den nächsten.

**Gemessen** (`--test schwimmen`; über den Fluss: von der mittleren Rampe zur Rampe gegenüber, 85 m Wasser und die Strömung dazu):

| Fahrzeug | im Wasser | zurück | Deck über Wasser | schwimmbereit nach | hinüber in | ohne Vorbereitung verloren nach |
|---|---|---|---|---|---|---|
| Fuchs | 10,0 km/h | 4,0 | 0,45 m | 2,5 s | 52 s | 112 s |
| ACV-P | 11,1 km/h | 4,6 | 0,41 m | 3,0 s | 48 s | 96 s |
| BvS10 Viking | 5,0 km/h | 1,9 | 0,85 m | 2,5 s | 83 s | 251 s |
| BTR-82A | 9,4 km/h | 3,5 | 0,31 m | 3,0 s | 55 s | 87 s |
| BTR-4E | 10,1 km/h | 3,9 | 0,34 m | 3,4 s | 55 s | 85 s |
| BMP-3 | 10,1 km/h | 3,4 | 0,19 m | 3,1 s | 58 s | 46 s |
| BMP-2 | 7,2 km/h | 2,7 | 0,28 m | 2,6 s | 70 s | 93 s |
| VBL | 5,8 km/h | 2,1 | 0,35 m | 2,1 s | 76 s | 134 s |

Ein Loch von 120 mm unter der Wasserlinie versenkt den Fuchs in 108 s, drei von 12,7 mm halten die Pumpen. Die Besatzung des BMP-3 ist nach 122 s am Ostufer, zurück nach 96 s.

**Geprüft** in `--test schwimmen` (217 Prüfungen in 11 Teilen, einzeln mit `--teil NAME`, die meisten mit `--art DATEI`; läuft in `--check` im Teil `radar`), im Fensterskript `schwimmen`
und auf Bildern (`--munster-bilder DIR --nur schwimmen`, Kosten `--nur schwimmen_kosten`). Zwölf absichtliche Fehler in einer Kopie des Kerns, jeder gefunden: das Auge unter dem
Schwallbrett, der Kopf bleibt drin, zu viel Schub, keine Schwimmlage, ohne Vorbereitung dicht, Löcher ohne Wasser, Schüsse ohne Rückstoß, ein Propeller verkehrt herum, keine Pumpen,
eine Besatzung, die nie bereit macht, Zylinder, die falsch herum drücken, eine zu niedrige Wand.

**Kosten** (RTX 2070 SUPER, dasselbe Programm mit und ohne die achtzehn neuen Modelle, je zwei Runden, `--munster-bilder DIR --nur zeichnen`, `--speicher --uebungsplatz`): die Bildzeit ändert
sich nicht messbar (Heide am Boden 8,7 und 8,8 ms mit, 8,6 und 10,3 ms ohne; Hof 6,7 und 8,0 gegen 7,6 und 7,5; Gefecht nach 109 s 14,0 und 14,7 gegen 13,6 und 13,7; die Streuung zwischen zwei
Runden ist größer als der Unterschied). Ein schwimmendes Fahrzeug vor der Kamera: 7,97 ms, ohne 7,90. Grafikspeicher 4864 statt 4755 MB, also 109 MB mehr, davon 74 MB Netze.

**Offen**: Der BMP-3 liegt am tiefsten, bei der Einfahrt ist sein Deck kurz nur 12 cm über dem Wasser. Der vordere Wagen des Viking taucht dort bis 16 Grad ein, solange der hintere
ihn mit den Ketten schiebt. Eine Scheibe, die nur halb im Wasser steht, liegt im Bild mit ihrer unteren Hälfte über der Oberfläche: Glas wird nach dem Wasser gezeichnet.

## Container, Ladepritschen, der Container-LKW und der Containerheber (Stand 23.12.2026)

Container und flache Pritschen für Paletten, die ein LKW mit einem Hakenarm allein auf seinen Rücken zieht und absetzt, und ein großer Radlader, der sie von oben greift,
dreht, auf LKW setzt und stapelt. Sie stehen auf dem Ladehof der Kaserne (`src/containerplatz.rs`, x 120 bis 200, z 938 bis 968): ein leerer Container-LKW mit einem Container
dicht hinter sich, ein beladener, der Heber, sechs Container (zwei davon gestapelt), drei Pritschen, zwei davon mit Munition, Kisten und Fässern, eine unverzurrt.

**Was steht** (`game2_core/container.rs`). Container und Pritsche sind dasselbe Ding auf denselben Ecken (20 Fuß: 6,06 m lang, 2,44 m breit), ein „Aufsatz“; die Datei kennt
kein Fahrzeug. Abgesetzt bewegt ihn die Physik nicht mehr: Seine Wände sind kinematische Körper an einem festen Ort. Er kriecht, sinkt und wackelt deshalb nicht, was auch
dagegen fährt oder daneben einschlägt, und nach Laden eines Spielstands steht er bis auf das letzte Bit am selben Ort. Er steht waagerecht: die Unterseite auf der Höhe des
höchsten Punkts unter ihm, vier Füße gehen bis 60 cm hinunter auf den Boden. Reicht das nicht, heißt es „Hier ist es zu steil.“ Gras und Heide unter ihm liegen platt
(`bild_container.rs` `aufgesetzt`), nichts wächst durch seinen Boden.

**Die Schnittstelle für das, was später kommt** (Gefechtsstände, Raketenwerfer, Radar, Munition; noch nichts davon ist gebaut):

- `SORTEN` und `INHALTE`: Eine neue Sorte ist eine Zeile (Modell, Gewicht, Wände, Raum), ein neuer Inhalt auch (Name, Gewicht, Modell, was davon im Weg ist).
  `Aufsaetze::fuellen(sim, n, "Kisten")` tauscht den Inhalt eines stehenden Containers.
- `Aufsaetze::stand(n)`: Wo er steht, ob er ruht, wie schief, was darin ist, ob die Türen offen sind, ob einer auf ihm steht. `Aufsaetze::innen(n)`: der freie Raum darin
  (Bezug und halbe Größe). Ein Gefechtsstand fragt also „ruht er, ist er offen“ und setzt seine Tische in `innen`.
- `Aufsaetze::stelle(sim, sorte, ort, gier, ohne)`: Kann hier einer stehen, wie, sonst warum nicht. Dieselbe Frage stellt der Umriss am Boden.
- `Halt` sagt, wer ihn hat: der Boden, ein anderer Container, ein Fahrzeug, ein Haken, ein Rahmen, niemand. Wer einen bewegt, tut es über `nehmen`, `bewegen`, `absetzen`,
  `verriegeln`, `fallen`.
- Fahrzeuge melden sich mit Zahlen in ihrer Datei (`AUFLAGE`, `HAKENARM`, `GREIFER`, siehe `FAHRZEUG.md`).

**Der Container-LKW** (`content/fahrzeuge/container_lkw*.jfs`, `hakenlader.rs`): vier Achsen, 17,5 t, die Kabine des Lkw der HX-Reihe, ein Hakenarm, der 14,5 t zieht.

- Rückwärts vor den Bügel fahren. Unten rechts steht von oben gesehen, wie man dazu steht, mit Abstand, Seite (bis 28 cm) und Winkel (bis 10 Grad); passt es, ist alles grün.
- **V** nimmt auf und setzt ab, jeder Schritt ist zu sehen: Der Arm schwenkt aus, der Haken greift unter den Bügel, der Container kippt bis 39,7 Grad, rollt über die zwei
  Rollen auf den Rahmen und verriegelt, zusammen 27,8 s. V hält jederzeit an, **B** kehrt um.
- Hinauf und hinunter sind derselbe Weg, eine reine Funktion der Zeit: Hundertmal nacheinander steht er am selben Ort, ohne Abweichung. Steht er etwas schief davor, zieht der
  Haken den Container im ersten Drittel gerade.
- Beladen zeigt der Umriss hinter dem Wagen, wo er stehen wird: grün, oder rot mit dem Grund. Steht jemand oder etwas im Weg, hält der Ablauf an und geht von selbst weiter,
  sobald es frei ist. Auf dem Rahmen gehört die Last zum Wagen: Gewicht, Schwerpunkt und Umriss zählen mit.

**Die Ladepritsche**: Paletten, Kisten und Fässer stellt der Stapler oder ein Kran darauf. Verzurrt (zu Fuß mit E, am Steuer mit B) sind sie ein Teil der Pritsche und haben Gurte;
unverzurrt rutschen sie beim Ankippen herunter. Davor warnen die Anzeige und die Meldung beim Start.

**Der Containerheber** (`containerheber*.jfs`, `containerheber.rs`): zwei Achsen, beide gelenkt, Teleskoparm, 24 t. Quer vor den Container fahren, V: Der Rahmen geht darüber,
verriegelt in den vier Ecken (bei der Pritsche greifen vier Arme unter ihren Rand), hebt, dreht und holt ihn heran. V setzt ihn ab: auf den Boden, auf einen LKW oder obenauf,
je nachdem, was davor steht; 1 heißt immer auf den Boden. B gibt den Rahmen von Hand: W, S heben und senken (1) oder aus- und einfahren (2), A, D drehen. Er prüft vorher den
ganzen Weg: Reichweite, Abstand zu den eigenen Rädern und dass der Arm nicht auf den eigenen Rahmen kommt. Leer fährt er mit dem Rahmen längs vor sich; vor einer Wand oder
einem Fahrzeug hält er damit an, Bäume drückt er um wie jedes andere Fahrzeug.

**Wer sie sonst nimmt** (`aufsatz_kran.rs`): Die drei Kranwagen schlagen sie an wie jede Last. Über einem Sitz, also Container-LKW, Tieflader oder einem anderen Container, führen
ihn die Halteseile an seinen Platz; beim Lösen verriegelt er dort. Auf dem Boden steht er danach waagerecht auf seinen Füßen. In die Laderäume fährt der Container-LKW, soweit
Höhe und Gewicht passen: mit einem Container (4,0 m hoch) nur in die C-5, mit einer Pritsche auch in A400M und Il-76MD.

**Speichern**: Der Abschnitt „AUFS“ hält jeden Container fest, dazu die Fahrzeuge, die gerade einen haben, samt der Stellung ihres Arms. Ein Spielstand mitten im Ablauf geht
genau dort weiter.

**Geprüft** in `--test container` (`t_container.rs`, `t_containerplatz.rs`, `t_container_kran.rs`): hundertmal auf und ab bis auf das letzte Bit gleich, schief herangefahren,
Hänge bis 5 Grad in alle Richtungen, gefahren, jederzeit angehalten und umgekehrt, etwas oder jemand im Weg, verzurrte und lose Paletten, zerstört in jeder Phase, Türen, Beschuss,
Spielstände mitten im Ablauf; für den Heber dasselbe, dazu Stapeln, auf den Wagen und herunter, von Hand, Balken und Wände; kein Sprung zwischen zwei Takten; der Platz auf seinem
echten Boden, Absetzen auf der Heide; Kran, Tieflader, Laderäume. Beide Fahrzeuge stehen in `hud` in jedem Zustand, dazu das Fensterskript `container` und die Bilder
`--munster-bilder DIR --nur container`. Einundzwanzig absichtliche Fehler in einer Kopie des Kerns, jeder gefunden (fünf davon erst, nachdem die Prüfungen nachgeschärft waren).

**Gemessen** (RTX 2070 SUPER, 1920 x 1080, dieselbe Welt einmal ohne und einmal mit den Fahrzeugen und Containern): am Hof 6,5 und 6,7 ms, in der Kaserne vom Tor nach Osten,
wo man den Ladehof sieht, 5,6 und 6,45 ms, auf der Heide und im Gefecht kein Unterschied über dem Rauschen. Auf der Grafikkarte rund 45 MB mehr (Netze 31 MB, Texturen 14 MB).
Ein Takt mit laufendem Heber 0,04 ms, was die Anzeige fragt höchstens 0,16 ms (beides im Prüfbau ohne Optimierung). Die Prüfsumme eines festen Ablaufs (auf, fahren, ab, heben,
stapeln) ist unter Windows und Linux gleich.

**Offen**: Ein beladener Wagen sinkt beim Loslassen knapp 15 mm ein. Wer mit dem Heber eine halbe Minute mit Vollgas gegen einen Balken drückt, schiebt sich langsam darunter
durch. Mit einer Last am Rahmen ist nur vorwärts langsam, rückwärts nicht. Im Laderaum eines Flugzeugs wird nicht abgesetzt, nur hinein- und hinausgefahren. Auf der Betonstraße 4
kommt der Container-LKW am Ende die steile Böschung nicht hinauf.


## Der Bergewagen Bison (Stand 23.12.2026)

Ein Lastwagen mit vier Achsen, der liegengebliebene Radfahrzeuge vorn anhebt und abschleppt, dazu Kran und Heckwinde. Regeln: `game2_core/abschleppen.rs`; der Kran ist der aus `kran.rs`,
nur kleiner. Das Modell `bison*.jfs` (heil und zwei Wracks) hat keine Marken, Hoheitszeichen oder Kennzeichen; Länge, Breite, Höhe, Gewicht, Motor und die 7,5 t des Krans folgen den Angaben der
Bundeswehr, alles Übrige ist nach Fotos geschätzt, auch die 16 t des Hubarms. Er steht am Südostrand des Hofs (`bergeplatz.rs`), gleich hinter ihm ein liegengebliebener Geländewagen, ein
liegengebliebener LKW mit vier Achsen neben der Straße zum Hof.

**Tasten**

| | der Fahrer | am Kran (F2) |
|---|---|---|
| T | Hubarm ausklappen, einklappen; am Seil: Seil aushängen | |
| V | mit ausgeklapptem Arm: anheben, absetzen; sonst Seil der Winde einhängen, Winde an, halt | anschlagen, lösen |
| B | Stützen ausfahren | einpacken |
| X | Rundumleuchten (gehen beim Schleppen von selbst an) | |

**Abschleppen.** Hubarm heraus, rückwärts an die Vorderachse. Unten rechts zeigt eine Skizze von oben, wo die Achse vor der Hubbrille steht, darunter wie weit es noch ist, wie viele Zentimeter
das Heck nach links oder rechts muss und wie schräg es steht; im Bild liegt die Spur der Brille auf dem Boden. Passt es, fährt die Brille unter die Achse, hebt sie an und Ketten halten sie fest.
Hinten rollt das Fahrzeug auf seinen Rädern mit; ist es heil genug, bremst es mit. Es darf 58 Grad einschwenken, seine Last liegt auf den hinteren Achsen des Bison. Schneller als
54 km/h fährt er so nicht. Absetzen geht jederzeit im Stand.

Es geht mit heilen Fahrzeugen, liegengebliebenen und beschädigten Wracks auf Rädern. Sonst steht da, warum nicht: Ketten, ein Luftfahrzeug, ein Anhänger, zu schwer (mit beiden Zahlen),
ausgebrannt (es steht auf den Felgen), falsch herum, auf der Seite, noch jemand darin, noch an etwas anderem.

**Liegengeblieben** heißt: Der Motor ist hin, ein Reifen platt. Das repariert nur die Werkstatt in der Kaserne; daneben zu halten hilft nicht. Alles andere flickt die Besatzung des Bison vor
Ort, wie die eines Bergepanzers.

**Winde und Kran.** Die Winde zieht mit 24 t, was bis 30 m hinter dem Heck steckt oder ausgebrannt ist, und gibt nach fünf Sekunden auf, wenn etwas es festhält. Der Kran hebt bis 7,5 t nach den
Regeln der Kranwagen; er arbeitet nur mit eingeklapptem Hubarm und ohne Seil und legt sich über der eigenen Kabine hinweg zusammen.

```sh
build/win/game2.exe --test abschleppen               # nur die Regeln, ohne gebackene Welt
build/win/game2.exe --test hud --munster WELT --welt build/game2-stadt
build/win/game2.exe --munster-bilder DIR --nur bison --munster WELT --welt build/game2-stadt    # auch einzeln: bison_vorn, bison_arm, bison_lkw, bison_wolf, bison_wrack1 ...
python apps/game2/tools/munster.py --skripte bison --aus WELT --spiel build/win/game2.exe
```

**Was er kann** (`--test abschleppen`, gerechnet, nicht vom Vorbild gemessen):

| | LKW mit vier Achsen (SLT Mammut, 28 t) | Wolf (2,4 t) |
|---|---|---|
| auf der Hubbrille | 12,2 t | 1,0 t |
| ausklappen, unterfahren und anheben | 10 s, 10 s | 10 s, 8 s |
| Vorderräder über dem Boden | 20 cm | 19 cm |
| Bremsweg aus 54 km/h | 17,2 m | 16,6 m |
| engster Knick beim Schleppen | 58 Grad (Anschlag) | 41 Grad |
| an 11 Grad Steigung in 8 s weggerollt | 8 cm | 9 cm |
| über die Heide und die Straße in die Werkstatt | 822 m in 178 s | 783 m in 171 s |

Beim Bremsen in der Kurve aus 32 km/h wird der Knick kleiner, nicht größer. Auf dem Weg zur Werkstatt neigt sich der Bison am steilsten Hang 21 Grad, der LKW 18, beide höchstens 7 Grad mehr als der Boden.
Von 107 anderen Arten hebt der Arm 28; zu schwer sind auf Rädern der Kranwagen mit vier Achsen, der Skyranger 35 (16,2 t vorn) und der Brückenleger SPRAT (26,5 t vorn). Die Winde zieht einen
LKW von 19,5 t mit höchstens 103 kN aus einer Grube mit 26 Grad steilem Rand, den SLT Mammut mit 149 kN.

Der Arm folgt dem Boden: Kommen die Vorderräder an einem Buckel tiefer als 14 cm oder höher als 42 cm, hebt oder senkt er nach und geht danach zurück.

**Geprüft**: `abschleppen` in zehn Teilen mit 577 Prüfungen (`--teil daten,heben,schleppen,werkstatt,nein,wracks,winde,kran,schaden,gleich`), auf dem echten Gelände und auf Rampen, Buckeln und
Schwellen; zwei Läufe gleichen sich bis aufs Bit. Die Anzeige in `hud`, die Tasten im Fensterskript `bison`. Absichtlich gebrochen und gefunden: Ketten und zu schwere Fahrzeuge erlaubt; nichts, was den Bison an der Winde und am Hang hält; kein Anschlag für den Knick (er kippt dann bergab beim Bremsen um), dazu ein Arm, der dem Boden nicht folgt.
`modeltool --pruefen`: 0 Befunde am heilen Bison (Räder an beiden Anschlägen, Hubarm, Kran und Stützen in allen Stellungen, Türen offen) und an beiden Wracks; 89 980 Dreiecke.

**Offen**: Wo eine steile Rampe mit einem scharfen Knick beginnt (11 Grad), streifen die angehobenen Räder kurz den Boden, bevor der Arm nachkommt. Die 16 t des Hubarms sind eine Annahme, eine
öffentliche Angabe dazu fand sich nicht. Die Räder eines Wracks drehen sich beim Schleppen nicht mit, weil jedes Wrack ein starres Modell ist; bei einem liegengebliebenen Fahrzeug drehen sich die
hinteren, die angehobenen stehen. Am Pad liegen die Stützen des Krans nicht auf einem Knopf. Eine Laterne steht mitten in der Straße zum Hof bei (0, 727), schon länger; wer schleppt, muss um sie herum.

**Offen**: Auf dem Pad liegen nur Rampen und Winden, nicht das Verzurren.

## Munster: Sanitätsfahrzeuge und der LKW mit zwei Achsen (Stand 23.12.2026)

Drei Sanitätsfahrzeuge und der leere LKW, nach fünf Fotos des Nutzers. Regeln in `game2_core/sanitaet.rs`, Anzeige in `sanitaet_hud.rs`, Blaulicht im Bild in `bild_sanitaet.rs`, der
Stellplatz in `sanplatz.rs`.

| | Dateien | Achsen | Gewicht | Tempo | Plätze |
|---|---|---|---|---|---|
| LKW, zwei Achsen | `lkw_zwei*.jfs` | zwei, offene Pritsche mit Bänken | 8,9 t | 90 km/h | 2 + 6 auf den Bänken |
| Sanitäts-LKW | `lkw_sani*.jfs` | dasselbe Fahrgestell, Koffer mit zwei Hecktüren | 11 t | 90 km/h | 4 |
| Sanitätsgeländewagen | `sani_gelaende*.jfs` | zwei, geschützt, eine breite Hecktür zur Seite | 9,5 t | 100 km/h | 3 |
| Sanitätswagen 6x6 | `sani_dreiachs*.jfs` | drei, geschützt, zwei Hecktüren | 13 t | 97 km/h | 4 |

**Das Zeichen** ist ein weißes Kreuz auf grünem Grund (Entscheidung des Nutzers). Das rote Kreuz ist gesetzlich geschützt und kommt nirgends vor. Das weiße ist Geometrie, keine Textur, und
steht nur an einer Stelle: `zeichen` in `sani_teile.jfs`. Auf der Karte ist das Zeichen der Sanitätsfahrzeuge ebenso weiß auf grün. Von den Fotos sind keine Marken, Kennzeichen und
Flaggen übernommen.

**Bedienen.** Sie sind unbewaffnet.

| Taste | Pad | |
|---|---|---|
| T | linker Stick gedrückt | Türen und Trage: erst gehen die Türen auf, dann fährt die Trage auf ihren Schienen heraus und neigt sich am Ende; noch einmal: alles zurück. Auch zu Fuß, am Heck und neben dem Wagen |
| X | rechter Stick gedrückt | Blaulicht an und aus (kein Ton) |

Offen wird nur im Stand. Wer mit der Trage draußen Gas gibt, schließt damit: Die Bremse hält, bis die Trage drin ist. Steht hinten etwas im Weg (Mauer, Fahrzeug, Ladung) oder der Spieler
selbst, bleibt die Trage drin, bis Platz ist; der Hinweis sagt es. Auf der Trage liegt eine zugedeckte Übungspuppe aus Kunststoff ohne Gesicht oder nichts. Verletzte und Blut gibt es nicht.

**Blaulicht** (`blitz`): je Lampe ein Doppelblitz alle 0,8 s, benachbarte Lampen im Wechsel. Im Bild leuchtet die Haube in drei Stufen, dazu ein Schein und je Lampe ein schwacher
Lichtkegel, der vom Wagen weg zeigt (ein Punktlicht schiene durch das Dach auf den Boden unter dem Wagen). Es läuft weiter, wenn der Fahrer aussteigt.

**Niemand zielt auf sie.** Für die Besatzungen ist ein Sanitätsfahrzeug, was sonst ein leeres Fahrzeug ist (`Ziel::geparkt`): Es wird nie ausgewählt, auch nicht als nächstes Ziel, eine Meldung der
Aufklärung schickt niemanden hin (`hinweise`), und geschossen wird nicht, solange eines in der Schusslinie steht. Ein verirrter Treffer beschädigt es wie jedes Fahrzeug.

**Wieder fit werden** (`hilfe`) ist nur vorbereitet: Der Spieler zu Fuß kann im Spiel noch nicht angeschlagen sein. `Gefecht::hilfe(sim, ort)` nennt schon heute das Fahrzeug, das helfen würde: Es
steht, seine Türen sind offen, und man ist an seinem Heck.

**Der LKW mit zwei Achsen** hat ein Bett wie die anderen Lkw mit Pritsche (T: Bordwände; vom Kran, vom Stapler oder von Hand beladen; geschlossen ist alles verzurrt). Er hat keine Plane: `LADEFLAECHE`
ohne Gelenk `plane`, aber mit `bordwand l`, gilt als offene Pritsche ohne Schienen (`bauart.rs`).

**Der Stellplatz**: auf der Straße vor dem Sanitätsgebäude der Kaserne (x 26 bis 76, z 1058), hintereinander mit dem Bug nach Osten, hinter jedem Platz für die Trage.

**Prüfen:** `--test sanitaet`, `--nur NAME` nur mit einem, `--teil NAME` nur eine Übung: fahren, Kurve, Slalom, Bremsen, rückwärts; Türen vor Trage und zurück, mit der Trage losfahren, im Fahren öffnen, Mauer und Spieler
dahinter, zu Fuß; Blaulicht; Ladung und Plätze des LKW; ein Gefecht, in dem den Besatzungen ein Sanitätsfahrzeug am nächsten steht; verirrte Treffer bis zum Wrack; das Zeichen: jede gebackene
Farbtextur beider Welten wird nach einem roten Kreuz abgesucht, dazu die Farben der Modelle und die Texte; der Stellplatz; zwei gleiche Läufe. `--bruch WAS` macht absichtlich etwas falsch, das eine Prüfung finden muss
(`lahm`, `glatt`, `hastig`, `ziel`, `bett`, `heil`, `kreuz`, `zugestellt`, `anders`). Dazu `tests/munster/sanitaet.uis`, Bilder mit `--munster-bilder ORDNER --nur sani` (oder `lkw_zwei`,
`lkw_sani`; mit `--zeit abend` für das Blaulicht).

**Grenzen:** Die Besatzungen des Computers fahren die Sanitätsfahrzeuge nicht. Auf den Bänken des LKW sitzen Mitfahrer, solange der Motor läuft, wie bei den anderen Lkw, und nur, wo vor ihnen keine Ladung steht (`beinfreiheit` in `bild_ladung.rs`, gilt für alle Fahrzeuge); der Spieler selbst fährt vorn mit.

## Munster: Pflanzen und Uniformen von J4FF (Stand 23.12.2026)

Farne und Kräuter im Wald, die Nadeln und Blätter der Bäume und der Stoff aller Soldaten kommen aus J4FFs Spiel DAY ZERO, mit J4FFs Zustimmung. Pflanzen und Waffen
dürfen auf dem Übungsplatz als Einziges etwas feiner sein als der Rest; Fahrzeuge, Bauten und Gelände bleiben, wie sie sind. In Gerbersheim ist nichts geändert.

**Wie es hereinkommt.** Zwei Listen sagen, was welche Datei nimmt, `tools/vorlagen.py` macht es daraus, und `tools/munster.py` ruft es bei jedem Modell auf:

| Liste | Was sie sagt |
|---|---|
| `content/vorlagen_munster.txt` | ein Modell ganz aus J4FFs Datei: Höhe, Drehung, Name und Farbton der Stoffe, wie viele Büschel für die fernere Stufe bleiben |
| `content/vorlagen_stoffe.txt` | nur neue Oberflächen auf unserem Modell: eine nahtlose Kachel (`kachel`) oder ein Zweig mit seinen Löchern (`ausschnitt`), und welches Material sie nimmt (`stoff`) |

Der Ordner kommt aus `--vorlagen DIR`, sonst aus der Umgebung (`JF_VORLAGEN`), sonst ist es `content/vorlagen`. Fehlt er, entsteht jedes Modell wie bisher aus
seinem Skript, und der Wald hat keine Farne. `vorlagen.py --liste` zeigt jede Zeile mit Dreiecken und Maßen, `--sammeln` legt nach `content/vorlagen` nur das, was die
Listen brauchen (49 MB statt des ganzen Ordners). An J4FFs Dateien wird nie geschrieben.

**Die Uniformen.** (Seit dem 25.12.2026 tragen die Soldaten auch J4FFs Schnitte, siehe „Munster: der Soldat dazwischen“; die Kacheln gelten weiter für alles aus Stoff.) J4FFs Bilder sind aber für J4FFs eigene Schnitte gemalt, mit Nähten, Taschen und Abzeichen an festen
Stellen. `modeltool --kachel` (`kachel.rs`) legt deshalb aus den sauberen Feldern eines Bildes eine nahtlose Kachel zusammen: Stücke überlappen und werden dort
geschnitten, wo sie sich am wenigsten unterscheiden, Relief und Rauheit an denselben Stellen. So gibt es keine Abzeichen und keine Flaggen darauf. Alle sechs Nationen haben
Tarnstoff und Kombi, die Piloten dazu eine Fliegerkombi.

**Die Bäume.** J4FFs Bäume wurden ganz eingebaut und daneben gestellt. Ihre Kronen sind gröber als unsere: ein geschlossener Kern mit abstehenden Büscheln. Blätter und
Nadeln sind dagegen feiner gemalt. Deshalb behalten Kiefer, Birke und Wacholder unsere Krone und unseren Stamm und tragen J4FFs Zweige auf ihren Karten. Wind, Umfallen,
Zerbrechen, Stufen und Fernbilder laufen damit weiter wie bisher.

**Der Boden.** Neu sind Farne und Kräuter im Wald (`munster_waldboden`, eine eigene Pflanzenart in `bild_munster.rs`). render3d nimmt acht Arten; dafür sind
gelbe und weiße Blumen jetzt eine Art, jede Pflanze zwischen Gelb und Weiß. Zwei Dinge brauchten J4FFs Dateien dafür:

- `einfach=1`: J4FFs Halme liegen doppelt, je ein Dreieck für jede Seite. render3d zeichnet Bodenpflanzen von beiden Seiten, die zwei stritten sich, und die Rückseiten wurden
  braun. Das zweite fällt weg, und die Normalen folgen stärker dem Boden (`soft`).
- `viertel=1`: Auf J4FFs Bildern (2048 Texel) stehen vier Pflanzen, jede nutzt genau ein Viertel. Nur dieses kommt mit, gleich scharf bei einem Viertel des Speichers.

Das trockene Gras bleibt unseres (Entscheidung des Nutzers, 23.12.2026): J4FFs war eingebaut und wirkte aus der Nähe wie ein Getreidefeld, unseres ist feiner.
Auch das Schilf bleibt unseres. J4FFs steht in dunklen Klötzen, unseres ist höher und feiner. Heidekraut gibt es bei J4FF nicht, die Blumen dort haben
keine Stiele: Auch dort sind unsere geblieben.

**Speicher.** Nach dem Laden belegt der Übungsplatz 4790 MB auf der Grafikkarte, vorher 4765 MB (`--speicher --uebungsplatz`, RTX 2070 SUPER). Beim Laden wachsen die Texturstapel
durch Verdoppeln, `Renderer::trim` verkleinert sie danach und hält dabei alte und neue kurz zugleich; der Grafikspeicher steht dann bei 7,6 von 8 GB. Mit J4FFs ganzen
2048er-Bildern kam ein neuer Stapel dazu, und das Laden brach mit „out of GPU or host memory“ ab. Deshalb gibt es `viertel`. Wer weitere große Texturen bringt, muss diese Spitze
im Blick haben.

**Bildzeit.** Gleich geblieben: Heide am Boden 8,6 ms, Heide weit 7,1 ms, Hof 6,5 ms, jeweils vorher und nachher (Median der Grafikkarte, im Wechsel gemessen, 1080p, `--nur zeichnen`).
Bilder: `--munster-bilder DIR --nur pflanze` (`t_pflanzen_bilder.rs`: jede Baumart nah, mittel und fern, jeder Boden in drei Höhen, Waldboden, Ufer, Schilf).

**Geprüft.** `modeltool --pruefen` 0 Befunde an den sieben Bäumen und an 13 Soldaten (jede Nation als Schütze und als Jetpilot, dazu der ohne Nation, mit Bewegung).
`modeltool --test kachel` 125 Prüfungen. `game2 --test` waffen, handwaffen, werfer, soldat, militaer, munster ohne Fehler unter Windows und Linux. Die Summen der Stadt sind unverändert.

## Munster: der Soldat dazwischen (Stand 25.12.2026)

J4FFs Soldaten haben schönere Schnitte, Köpfe und Ausrüstung als unsere Figur aus Bausteinen, aber fremde Proportionen und mehr Einzelheiten als der Rest des Platzes.
Der Nutzer hat aus drei Stichproben die mittlere gewählt („Muster B“): J4FFs Figur, halb auf die Maße unserer Leute gebogen, mit etwa der Hälfte ihrer Dreiecke und
unseren Tarnstoffen. Sie gilt für alle: den Spieler, die Besatzungen, die Sanitäter, sechs Nationen, acht Rollen.

| Was | Wo |
|---|---|
| Skelett: dieselben 56 Knochennamen wie die Leute, die Maße halb zwischen beiden | `content/militaer/soldat_masse.jfs` |
| J4FFs Dateien umrechnen: Teile, Knochengewichte, Bilder | `tools/soldat_vorlagen.py --aus DIR` schreibt `content/vorlagen/soldaten` |
| wer was trägt, die Stoffe, was die Prüfungen gelten lassen | `content/militaer/soldat_koerper.jfs` |
| das Modell und seine Prüfbögen | `content/militaer/soldat.jfs` |

**Umrechnen.** Jeder Knochen bekommt seine Drehung, Länge und Dicke, die Haut folgt ihm. Danach wird vereinfacht: Tuch nach dem Abstand der Flächen, alles mit eigenem Bild mit
`modeltool --vorlage --dreiecke`. Tuch (Jacke, Hose, Kombi, Weste, Taschen) nimmt die Kachel seiner Nation und Koordinaten in Metern; Köpfe, Helme, Stiefel, Handschuhe und die Sachen
der Rollen behalten J4FFs Bilder. Von diesen bleibt nur, was getragen wird: Flaggen und Abzeichen sind nicht darin. Das rote Kreuz des Sanitäters wird weiß auf grün.

**Gewichte.** `modeltool --vorlage` legt neben jede `.cell` eine `.haut`: je Ort vier Knochen. `model.skin(sk, teil, {weights: DATEI, group: NAME})` hängt das Teil daran, und
Passung und Bewegung prüfen es wie jedes andere. J4FFs eigene Gewichte taugten für die Kleidung nicht: Seine Ärmel setzen eine Handbreit unter der Achsel an, ein gehobener
Arm zog die Seite der Jacke wie einen Flügel mit. Das Werkzeug schiebt die Naht deshalb in die Achsel und gewichtet Jacke, Hose, Kombi und alles auf dem Rumpf nach einer
gemeinsamen Regel (`rumpf`, `arme`): So bewegen sich Jacke, Weste und Taschen miteinander, und nichts kommt durch.

**Prüfen.** Alle 55 Modelle der Liste: `modeltool soldat.jfs --param nation=.. --param rolle=.. --pruefen --bewegung`, 0 Befunde. Nach einer Änderung am Körper:

```
python apps/game2/tools/soldat_vorlagen.py --aus DIR                              # Netze, Gewichte, Bilder (anderthalb Minuten)
python apps/game2/tools/soldat_posen.py --von build/soldat_posen/stand.json      # die Haltungen aller Waffen neu, von den alten aus
python apps/game2/tools/glas_posen.py; python apps/game2/tools/kisten_posen.py   # Fernglas und Drohnenkisten
```

Eine Suche, der der Arbeitsspeicher ausgeht, macht `--fort` dort weiter, wo sie stand. Liegt der Soldat ohne Waffe, stehen die Ellbogen weit neben den Schultern: Steil darunter hielten sie den
ganzen Körper 12 cm über dem Boden. Mit einer Waffe trägt ein Ellbogen darunter die Brust, bis
17 cm hoch. Das Spiel beugt die Beine dann in der Hüfte, bis sie auf dem Boden liegen (`soldat.rs`, `beine_ablegen`); Brust, Augen und Waffe bleiben, wo die Suche sie hingelegt hat.

## Munster: Waffen von J4FF (Stand 24.12.2026)

J4FFs Waffen aus DAY ZERO kamen einen Tag nach den Pflanzen. Seit dem 24.12. haben alle 58 Waffen der Hand (`munster_waffe_*`) J4FFs Gestalt, mit allen rund 50 000 Dreiecken: in der Hand, am
Boden, an der Waffenausgabe und bei allen Soldaten. Sie sind zehnmal so fein wie unsere, und ihre Teile (Verschluss, Ladehebel, Magazin, Gurt, Abzug, Sicherung, Klappen) sind eigene Knoten auf
ihrem Drehpunkt. Deshalb bewegt sich alles weiter, was sich bei uns bewegt hat. Wie eine Waffe hereinkommt, steht in `content/waffen/WAFFE.md` („Nach J4FFs Modellen“), was in den Dateien liegt, in
`content/vorlagen/README.md`. Handgranaten, Mörser, Panzerabwehr auf Dreibein und alle Fahrzeuge bleiben unsere eigenen.

| Schritt | Wo |
|---|---|
| J4FFs GLB packen: Teile nach ihren Namen, Bilder auf 1024 Texel, Aufschriften weg | `content/vorlagen_waffen.txt`, `tools/waffen_vorlagen.py`, `modeltool --vorlage` |
| Teile lesen, auf unseren Ursprung im Griff setzen, unsere Rotpunkte und Zielfernrohre auf J4FFs Schiene | `content/waffen/vorlage.jfs`, `visier_fein.jfs`, `optik_fein.jfs`, `VORLAGE` in `NAME_masse.jfs` |
| Griffe, Schulter, Mündung, Auswurf, Visier neu gemessen, Haltungen neu gesucht | `NAME_masse.jfs`, `tools/soldat_posen.py`, `content/militaer/waffenhaltung.jfs` |

**Detailstufen.** J4FFs Bilder bestehen aus Hunderten kleiner Felder, an jeder harten Kante stößt eines ans andere. An solchen Nähten darf der Vereinfacher keinen Punkt bewegen, und die
fernen Stufen hatten so viele Dreiecke wie die nahe. `geom::simplify::simplify_across_seams` vereinfacht deshalb zuerst die Form allein und gibt danach jedem Dreieck das Feld zurück, auf
dem es liegt. Liegt es über mehreren, lief ein Streifen des falschen Felds darüber (schwarz quer über das sandfarbene Gehäuse des MG5). Darum bleiben Nähte stehen, an denen links und
rechts verschiedene Farben liegen, und was dann noch nicht passt, bekommt eine einzige, passende Farbe. Körper, die sich an einer Kante berühren (die Glieder des Gurts), werden vorher
getrennt. Eine Stufe erscheint erst, wo ihre Abweichung unter 0,7 Bildpunkten liegt.

Zweimal hielt das zuerst nicht, was es verspricht, und erst der Vergleich aus 2,4 m zeigte es (`--munster-bilder ORDNER --nur soldat_g95`, dasselbe mit `--waffen-voll` ohne Stufen): Der Abstand
galt nur für das, was verloren geht, und Dreiecke legten sich quer über die Schlitze des Handschutzes; `two_sided` misst jetzt auch die neuen Dreiecke. Und Ecken auf einer schmalen Kante, die in der
Stufe fehlt, gaben dem ganzen Dreieck deren Licht. So sind es nun:

| Dreiecke aus | 0,3 m | 1 m | 3 m | 10 m | 30 m | unser altes Modell, überall |
|---|---|---|---|---|---|---|
| G95 | 49 557 | 23 923 | 11 763 | 2 337 | 2 151 | 5 374 |
| MG5 (mit Gurt) | 53 847 | 25 454 | 21 733 | 12 451 | 11 865 | 5 776 |
| P8 | 51 816 | 5 834 | 2 228 | 460 | 328 | 4 250 |
| Panzerfaust 3 | 53 542 | 27 614 | 11 300 | 2 170 | 1 678 | 3 008 |
| M240B (mit Gurt) | 55 058 | 35 782 | 16 047 | 2 675 | 1 951 | |
| GP-34 am AK-12 | 94 122 | 28 062 | 12 448 | 2 562 | 2 172 | |
| Javelin | 53 490 | 36 400 | 18 584 | 5 012 | 4 166 | |
| M17 | 45 510 | 5 878 | 2 540 | 734 | 670 | |

Beim MG5 bleibt der Gurt fein: J4FFs Glieder haben viele kleine Durchbrüche, und Löcher schließt der Vereinfacher nicht. `modeltool --vorlage … --dreiecke N` (`dreiecke=N` in der Liste)
macht dasselbe schon beim Packen.

**Texturen.** Von einer Waffe liegen 128 Texel im Speicher, die vollen Bilder nur für die in der Hand (`szene.rs`, `waffen_strom`; `--speicher` nennt beide Zahlen).

**Kosten.** RTX 2070 Super, `--speicher` auf der Heide, alle 58 Waffen gegen unsere alten:

| | unsere alten | J4FF |
|---|---|---|
| Grafikspeicher in Blöcken | 5 311 MB | 5 420 MB |
| davon Netze | 2 051 MB | 2 245 MB |
| davon Texturen | 2 385 MB | 2 392 MB |
| J4FFs Dateien im Repo | – | 74 MB |
| gebacken in der Welt | – | 0,4 GB, rund zwei Stunden Rechenzeit |

Gepackt sind J4FFs Bilder mit Güte 65 (Farbe) und 50 (Normalen, Rauheit) statt 80 und 70: 74 MB statt 92, neben den größeren Dateien auch dreifach vergrößert und eine Handbreit vor dem Auge ohne
sichtbaren Unterschied. Die Netze (38 MB) sind schon dicht gepackt.

Die Ansichten von `--nur zeichnen` zeigen keine dieser Waffen und sagen deshalb nichts über sie. Gemessen ist neben einem Soldaten und an seinem Auge (`--munster-bilder ORDNER --nur
soldat_g95,soldat_mg5 --bench-detail`): Das Bild hat 1 bis 3 % mehr Dreiecke als mit den alten Waffen, die Waffe in der Hand kostet beim G95 0,13 bis 0,15 ms statt 0,16 ms, beim MG5 0,20 ms statt
0,15 ms. Auf der Karte liefen dabei andere Programme mit, kleine Unterschiede der ganzen Bildzeit (5 bis 7 ms) sind so nicht zu sehen.

**Mit weniger Dreiecken** schon beim Packen: Das G95 verliert mit 20 000 fast nichts und ist mit 10 000 noch brauchbar. Die P8 bekommt am Schlitten Schlieren, wo ein Dreieck über mehreren Feldern
der Bilder liegt. Das MG5 trägt 20 000 mit kleinen Fehlern an Deckel und Griff, mit 10 000 zerfällt es.

**Visiere.** Wo unsere Waffe ein Rotpunktvisier oder ein Zielfernrohr hat, sitzt es auf J4FFs Schiene; die Rohre haben J4FFs Optik. Die Leitern der Granatwerfer (HK69A1, M320, HK269) sind J4FFs,
aber ohne ihre Zahlen (`putzen` in `content/vorlagen_waffen.txt`): Man schaut im Spiel für eine Entfernung durch eine andere Kerbe, als dort stand; es gilt, was die Anzeige sagt.

**Haltungen.** Alle 58 × 6 Haltungen der Soldaten sind neu gesucht (`tools/soldat_posen.py`). Zwei Dinge machten Mühe: J4FFs Gurtkästen sind groß, und der linke Unterarm kam ihnen in den Weg; die Hand
liegt nun beim M240B, L7A2, MAG 58, PKM und PKP unter dem Kasten wie beim MG5. Und die Rohre haben ihr Visier dicht über oder neben dem Rohr: im Liegen dreht sich der Körper weit zur
Seite, damit das Rohrende an der Schulter vorbeigeht. Das Rohr der Javelin sitzt 3,5 cm weiter rechts und 2 cm tiefer als in J4FFs Modell, sonst steckte der Helm darin; zielend liegt es
trotzdem noch rund 10 cm über der Schulter. Drei benannte Ausnahmen mit Maß und Grund stehen in `militaer/soldat.jfs`: die Bluse unter dem Griffstück der Stinger (stehend zielend 25 statt
20 mm), der linke Ärmel an der Javelin (43 bis 45 % seines Querschnitts) und eine Schnalle, die kniend mit NLAW und Starstreak 2 bis 3 mm absteht.

**Waffenausgabe.** Jedes Rohr liegt auf seinen zwei Wandhaltern mit seiner eigenen Unterseite auf (`waffenausgabe.rs`, `ROHRE`): J4FFs Rohre haben Griffstücke, Kappen und Riemen, die sonst darin steckten.

## Munster: die eigenen Hände (Stand 30.12.2026)

Aus dem Auge schwebte die Waffe frei vor der Kamera, das Fernglas auch: Von außen hält der Soldat beides seit der zweiten Militär-Welle, vom Spieler selbst war nie etwas zu sehen. Jetzt
sieht er seine Unterarme und Hände, in Ärmeln und Handschuhen der Uniform, die er gewählt hat.

| Was | Wo |
|---|---|
| Arme aus dem gebackenen Soldaten schneiden, an die Waffe legen, beim Nachladen führen | `src/bild_arme.rs` |
| wie die Finger an jeder Waffe liegen und wohin eine Hand beim Nachladen greift | `content/militaer/armhaltung.jfs`, geschrieben von `tools/arm_posen.py` |
| Prüfung und Bilder | `src/t_arme.rs` (`game2 --test arme`), `src/t_arme_bilder.rs` (`game2 --arme-bilder DIR`) |

**Kein zweites Modell.** Die Arme sind die Dreiecke des Soldaten, deren Ecken an Oberarm, Unterarm, Hand und Fingern hängen, mit seinen Texturen, die ohnehin auf der Karte liegen. Dazu kommt
nur ein weiterer Satz Netze (5.200 bis 5.500 Dreiecke, rund 620 kB für Ecken und Indizes). Sie stehen im Viewmodel von `render3d` neben der Waffe, stecken also nie in einer Wand.

**Die Haltung.** Schultern und Ellbogen liegen zur Waffe wie in der Pose, in der der Soldat sie stehend zielt (`waffenhaltung.jfs`). Damit gehen sie überall mit, wohin die Waffe geht: an der
Hüfte, beim Zielen, Ziehen, Wegstecken, Schwanken und im Rückstoß. Von außen genügt diese Pose, eine Handbreit vor dem Auge sieht man aber, wo eine Handfläche absteht oder ein Finger im
Griff steckt. `arm_posen.py` sucht deshalb jeden Griff noch einmal: Die rechte Hand umfasst den Pistolengriff, die linke den Handschutz, den Kasten oder an einer Pistole die Finger der
rechten; der Handschuh gibt 1,5 mm nach, jeder Finger wird gebeugt, bis er aufliegt. Der Zeigefinger liegt gestreckt neben dem Abzug und geht beim Zielen und Schießen darauf. Um jede
Visierlinie bleibt ein Streifen frei, und bei einem Visier mit Rohr, Fenster oder Ring die ganze Öffnung, 4 mm über ihren Rand hinaus.

**Nachladen.** An jeder Waffe gibt es die Stellen, die sie braucht: Magazin, Ladehebel, Deckel, Gurt, Rohr, Kammer, Klappe. Jede hängt an ihrem Gelenk, die Hand geht also mit dem Teil mit,
das `Schuetze::gelenke` bewegt. Dazwischen schwingt sie mit offenen Fingern hinüber (`ablauf`, `weg`), der Arm folgt mit zwei Knochen (`anim::ik::two_bone`). Während er die Waffe kippt oder
eine Hand ihren Griff verlässt, sinkt der Ellbogen, und die Schulter bleibt neben dem Auge: So kommt der Unterarm von unten ins Bild und nicht quer davor. Der Ellbogen neigt sich dabei halb
dorthin, wo das Handgelenk gerade wäre. Ist der Arm zu kurz, kommt die Schulter mit; die ist nie zu sehen. Den Deckel eines Maschinengewehrs hebt die Hand nur an, den Rest fällt er von selbst
auf. Flinten laden Patrone um Patrone; liegt der Ladehebel rechts, holt ihn die rechte Hand.

**Der Ärmel.** Das Skelett hat im Unterarm einen Knochen. Dreht sich nur die Hand, wird der Ärmel am Handgelenk ausgewrungen; von außen fällt das nicht auf, aus dem Auge schon. Hier dreht
sich deshalb der ganze Arm mit der Hand um seine Achse, und die Verwindung landet an der Schulter, die nie im Bild ist.

**Hände nah am Auge.** Ladehebel, Deckel, Gurt und Kammer liegen bei vielen Waffen eine Handbreit vor dem Gesicht; eine Hand dort füllte das halbe Bild. Solange sie dort arbeitet, hält er
die Waffe weiter von sich weg, bis die Handfläche 36 cm vor dem Auge ist, höchstens 22 cm weiter als sonst (`Armwerk::lage`; Waffe und Arme gehen zusammen). Den Granatwerfer unter dem Lauf
lädt er von vorn; dafür nimmt er die Waffe bis zu 14 cm an sich heran, sonst wäre der Arm zu kurz.

**Das Fernglas** hat eigene Griffe (`fernglas` in `armhaltung.jfs`): beide Hände von den Seiten, die Daumen unten, nichts vor den Linsen.

**Was es kostet** (`--messen`, 1920 x 1080, abwechselnd mit und ohne Arme, Median von elf Runden zu 60 Bildern; auf der Karte lief nebenher anderes):

| Waffe | an der Hüfte | am Auge |
|---|---|---|
| G95 | +0,11 ms | +0,07 ms |
| MG5 | +0,02 ms | +0,02 ms |
| P8 | +0,06 ms | +0,03 ms |
| Stinger | +0,07 ms | +0,08 ms |

**Geprüft** (`--test arme`, Teil `heer`): 58 Waffen und das Fernglas, die ganze Nachladebewegung Bild für Bild. Die Ärmel und Handschuhe selbst: eine Uniform durch
jede Bewegung, die fünf anderen beim Zielen und Schießen und in Stichproben. Die Hände sitzen an ihrem
Platz (Toleranz 1 mm), kein Handgelenk ist über 100 Grad gebeugt (höchstens 97), keine Hand springt (höchstens 3,9 m/s). Beim Zielen bleibt die Visierlinie auf 12 mm frei, und bis 64:27,
also auch bei 16:9, 21:9 und 4:3, ist nirgends das Ende eines Ärmels im Bild. Ohne gebackene Welt entfällt die Prüfung der Ärmel selbst.

**Die Öffnung des Visiers** (30.12.2026): Der Streifen um die Visierlinie genügt nur bei Kimme und Korn. Am M4A1 stand der Daumen im Rohr des Rotpunktvisiers, am M4A1 mit Schalldämpfer
und am Mk 18 ragte der Handschuh hinein, und die Prüfung war grün. Jetzt zeichnet sie die gebackene Waffe so, wie das Auge am Visier sie sieht, in Zellen von etwa einem Bildpunkt (720
Zeilen). Was die Waffe neben der Visierlinie frei lässt und ringsum schließt, ist die Öffnung; kein Dreieck von Hand, Handschuh oder Ärmel darf eine ihrer Zellen treffen, an keiner Waffe
und in keiner Uniform. 33 Visiere ohne Vergrößerung haben eine, 13 sind nach oben offen; findet die Prüfung an einem Rotpunktvisier keine, schlägt sie an. Visiere mit Vergrößerung bleiben
außen vor, ihr Bild liegt über allem. `arm_posen.py` rechnet die Öffnung genauso und hält die Hände heraus. Zwischen Öffnung und Handschutz ist wenig Platz, und der Handschutz ist hohl
und voller Löcher: Der Daumen ging dort durch die Schiene, ohne dass die Suche es sah. Kommt eine Hand der Öffnung nahe (12 mm), gilt der Handschutz deshalb als massiv, und unter mehreren
Griffen gewinnt der, bei dem alle Finger am wenigsten eindringen und die Daumenkuppe aufliegt. An den drei Waffen liegt der Daumen seither seitlich am Handschutz.
Dasselbe gilt für den Gurtkasten, der oben offen ist: Am M240B stach die Daumenkuppe durch die Wand und war beim Zielen im Kasten zu sehen; MG5, MAG 58 und L7A2 sind mit neu gesucht.

```
python apps/game2/tools/arm_posen.py [--nur g95,mg5] [--netze build/soldat_posen]     # die Griffe neu, nach einer Änderung an einer Waffe oder am Soldaten
build/win/game2.exe --test arme                                                       # mit --munster ORDNER auch die Ärmel und Handschuhe selbst
build/win/game2.exe --arme-bilder DIR --welt build/game2-stadt [--nur g95] [--uniform us_mg] [--uniformen] [--einzeln --res 1920x1080] [--messen]
```

## Spectator Cam (Stand 23.12.2026)

Wunsch des Nutzers: Esc → „Spectator Cam“, durch die Welt fliegen und sie ansehen, das Mausrad schneller und langsamer, eine Taste holt die Figur dorthin, sonst
geht es zurück zum Startpunkt. Sie steht im Pausenmenü der Stadt, des Übungsplatzes und des Landstrichs.

| | Tastatur | Pad |
|---|---|---|
| fliegen, wohin man schaut | W A S D | linker Stick |
| umsehen | Maus, Pfeile | rechter Stick |
| hoch, runter | Leertaste (E), C (Q) | RT, LT |
| schneller, langsamer | Mausrad | RB, LB |
| Figur hierher | T | Y |
| zurück zum Startpunkt | Esc | B, Start |

**Das Spiel steht solange.** `Spiel::tick` läuft nicht, die Kamera liest das Spiel nur (`game2_core/spectator.rs`, `Kamera::schritt(&Spiel, ..)`): Wer zurückkommt,
findet Ort, Blick, Fahrzeug und jede Uhr aufs Bit wie vorher, auch im fliegenden Jet. Leute, Bahn und Fahrzeuge stehen also still. Weiter gehen Himmel, Wolken, Wind,
Wasser und Rauch, denn die hat nur das Bild: `LebenBild::takt` läuft voraus und kommt mit dem Blick zurück. Die Leute der Stadt weiterlaufen zu lassen, hieße Uhr,
Geschichte und Aufträge mitlaufen zu lassen, sie hängen an demselben Takt.

**Der Flug.** Sie beginnt am Auge des Spielers mit 41 km/h. Jede Raste ist ein Schritt um √2, von 1,8 km/h bis 326 km/h in der Stadt, 1 303 auf dem Platz und
5 213 im Landstrich (100 km in 69 s). Anfahren und Bremsen dauern gut zwei Zehntelsekunden, bei jeder Bildrate gleich. Grenzen: der Rand der Welt (auf dem Platz 9 km um die Mitte, so weit reicht
das Bild des Landes), 400 m Höhe in der Stadt, sonst 6 500 m; der Boden und das Wasser, bei hohem Tempo mit mehr Abstand (bis 18 m). In der Stadt sind auch die Wände fest,
denn die Häuser sind hohl; nach oben ist immer frei, damit sie nirgends eingeschlossen ist. Auf dem Platz und im Landstrich fliegt sie durch Häuser und Bäume hindurch. In die Tunnel des Landstrichs
kommt sie durch die Mündung hinein, seine Wände halten sie.

**Der Teleport** (`Spiel::teleport`). Die Figur steht zu Fuß auf dem Boden unter der Kamera, sonst auf dem nächsten freien Platz (Ringe um sie, bis 30 km): trocken, höchstens
35° steil, unter freiem Himmel, nichts im Weg, im Landstrich mit fertigen Kacheln darunter. Über einer Brücke steht sie auf dem Deck, darunter am Ufer, im Tunnel auf seinem Boden. In der Stadt
zählt nur ein Platz, von dem man zu Fuß wegkommt: Er sieht einen Weg der Leute (`wege.rs`), oder eine Suche in Schritten von einem Meter findet einen oder kommt 40 m weit. Also kein Dach, kein geschlossener
Hof, kein hohles Haus; dazu die Werkstatt, wenn die Kamera darin ist. Das Fahrzeug bleibt stehen, wo es war,
auch wenn es fuhr. Kein Teleport aus einem fliegenden Flugzeug oder Hubschrauber, am Fallschirm, im Laderaum eines fliegenden Flugzeugs, in einer Szene, im Gespräch, an der Werkbank, in der Schicht auf der Bahn,
im Zug des Landstrichs: Das Bild sagt, warum (`Spiel::teleport_grund`).

**Das Fenster** (`src/spectator.rs`, ein Modul von `app.rs`). Gelände, Straßen, Häuser, Wald, Stufen und Schatten folgen ohnehin dem Auge des Bildes. Die Zellen der Stadt
und die Leute auf ihren Straßen kommen solange um die Kamera statt um den Spieler. Auf dem Rückweg über mehr als 60 m in der Stadt, 150 m draußen, liegt ein dunkles Blatt über dem Bild, bis am Start
wieder alles da ist, höchstens 12 s.

**Geprüft.** `game2 --test spectator` in sieben Teilen (`--teil flug|stand|nachbau|stadt|platz|land|tunnel`, 3 758 Prüfungen): der Zustand nach dem Abbruch aufs Bit gleich, zu Fuß, im Auto, im Panzer und im
fliegenden Jet; Tempostufen und Grenzen; der Teleport. Wie weit die Figur höchstens neben der Kamera steht: in der Stadt 16 m (160 Orte, meist 0,0 m), auf dem Übungsplatz 21 m über Bauten und Bäumen und 33 m über Wasser, im Landstrich 0 m auf Straßen und Feldern, 0,8 m im Wald, 6,2 m
über Dächern, 7,9 m am Rand der Welt, 12,8 m an den steilsten Hängen, 33,3 m über Wasser, 16 m an 150 beliebigen Orten. Fensterskripte: `tests/spectator.uis` (Nachbau, in der Prüfreihe),
`tests/stadt/spectator.uis`, `tests/munster/spectator.uis` und `tests/munster/spectator_land.uis` (mit den gebackenen Karten). Den Rückweg mit dem Nachladen des Fensters zeichnen die Teile
`rueckweg` (Stadt) und `rueckland` (Landstrich), nur mit Namen: sie brauchen die gebackenen Karten und die Grafikkarte für sich.

## Der Landstrich: 100 × 60 km um zwei Flugplätze (Stand 23.12.2026)

Auftrag des Nutzers (23.12.2026): eine Karte von 100 km (West–Ost) × 60 km (Nord–Süd, die Breite der Front) aus einem Startwert, links und rechts je die
Kaserne mit Flugplatz. Nach der Probekarte vom selben Tag der volle Generator: „richtige hochwertige Maps", jedes Land ein anderes, echte Städte und Dörfer,
ein Straßennetz mit Sinn, Felder, Flüsse, Seen, Brücken (manche gesprengt), Wälder, Hütten im Gebirge, je Stadt eine kleine Kaserne, ein Schienennetz.
Der Entwurf mit allen Abfragen steht in `apps/game2/crates/landstrich/ENTWURF.md`.

**Herkunft.** Die Idee, eine Karte aus einem Startwert zu erzeugen, stammt aus einem anderen Spiel, der Quelltext ist eigener.

### Aufbau (`apps/game2/crates/landstrich`, ohne Abhängigkeiten, no_std, nur ganze Zahlen und einfaches f32)

- **Landschaft** (`entwurf`, `form`, `stroeme`, `wasser`, `seen`, `gelaende`): 16 Arten Land (`seed % 16`: Kammgebirge, Hochgebirgsrand, Seenplatte, Küste,
  Heide und Moor, Karst, Vulkanland, Stromland …), jedes aus neun Landschaften (Börde, Gäu, Hügelland, Heide, Niederung …) und mehreren Gebirgszügen mit Lücken und Vorland; 150 Pläne je Startwert, der fairste gilt.
  Abtragung auf Rastern von 200 bis 25 m; Flüsse in weiten, ruhigen Bögen, enge Schlingen mit Altarmen nur auf rund einem Zehntel ihrer Länge, Inseln, Deiche, Schleusen; wenige Seen mit Form (3 bis 15, im Seenland 15 bis 35).
  Jede Stelle hat Bodengüte, Nässe, Gestein und Höhenstufe; danach richten sich Orte, Felder und Wälder.
- **Orte** (`orte`, `siedlung/`): 5 oder 7 Großstädte (eine in der Mitte, je Seite zwei oder drei), je Seite 9 bis 12 Städte, vier Stützpunkte, um 550 bis 640 Dörfer, um 400 Weiler, um 1 100 einzelne Plätze (Hütten, Burgruinen,
  Türme, Mühlen …). 21 Stadtarten (Großstadt mit Bürotürmen, Gitterstadt, Residenz, Hafen, Zeche mit Halden, Sternfestung, Gartenstadt in Kreisen, Kurort …), jede mit eigenem Grundriss, eigenen Farben,
  Höhen, Vierteln und Plätzen, für das ganze Land zusammen verteilt (`arten`, `siedlung/gesicht.rs`; ENTWURF.md „Jede Stadt ist eine andere“); 31 Arten Viertel, 14 Dorfarten. Jede Stadt wächst von ihrem Kern nach außen: Hauptlinien, Viertel,
  Blöcke, Grundstücke, Häuser.
  Zu jeder Reihe Stellplätze, jedem Tor, jedem Hof führt eine Zufahrt, kein Block ist Rasen von Bordstein zu Bordstein (`siedlung/zufahrt.rs`, `zweck.rs`; ENTWURF.md „Was Räder hat, kommt hin“; `--test landstrich --teil orte`).
- **Netz** (`netz`): erst die Bahn, dann Autobahnen, Haupt-, Nebenstraßen, Wege, Pass- und Waldwege, gesucht über ein gebogenes Netz von 60 m, das keine
  Klasse steiler steigen lässt, als sie darf (eine Bahn 3 von 100): Lieber gibt es einen Umweg, einen Einschnitt, einen Tunnel oder eine Talbrücke, was am wenigsten kostet (`gradiente`). Autobahnen liegen auf einem Damm
  von gut 2 m, den Panzer und Lastwagen überall hinauf- und hinunterfahren. Zwischen beiden Hauptkasernen fährt immer
  eine Bahn, und **sie kommt in jede Stadt**: ein Gleisstück am Stadtrand mit Bahnhof und einer Rampe, an der Panzer abladen (`Kaserne::rampe`; an etwa
  der Hälfte der Kasernen ein eigenes Anschlussgleis). Über Wasser sind Brücken in der Mitte des Landes häufiger gesprengt; jede Lücke ist höchstens
  21 m weit, ein Brückenleger reicht hinüber.
- **Flur** (`flur`, `wildnis`): Wälder mit Buchten und Zungen nach Hang, Boden und Bach, Wiesenbänder, Heide, Moor; dazwischen Felder als Blöcke von meist 100 bis 260 m Breite und 2 bis 11 ha,
  die an Straßen, Bächen und Waldrändern enden und zu denen immer ein Weg führt; wenige kleine Lichtungen mit einer Art (Wildwiese, Kahlschlag, Kultur, Windwurf, Kuppe, Moorauge); Wein an Südhängen. Wald auf rund 20 bis 40 % des Landes, auf beiden Seiten ähnlich viel.
- **Prüfen** (`pruefen::alles`): Ist jeder Ort zu erreichen, mit und ohne Brückenleger? Passen Straße und Schiene aufeinander, steht nichts auf der Fahrbahn
  oder im Wasser, wie steil, wie hoch, wie tief? Das sagt jeder Lauf von `game2 --landkarte ORDNER --landstrich SAMEN [--ort X,Z,BREITE] [--breite PIXEL]`,
  der auch die Karte als PNG schreibt.

Koordinaten: Der Übungsplatz behält seinen Ursprung (0, 0) und ist der westliche Platz; der östliche ist derselbe Platz, 88 km weiter östlich
(`flugplatz::OST`, `flugplatz::platz(x)`). Das Land reicht von x −8 bis 96 km und z −30 bis 30 km. Es entsteht in rund einer Minute und bleibt dann auf der Platte (`land_lager.rs`, `data://landstrich`, die letzten vier,
je rund 190 MB): Beim nächsten Mal ist es in ein bis zwei Sekunden da. Eine Datei gilt nur für das Programm, das sie schrieb. Läufe mit `--script` legen nichts ab, außer mit `--landlager`.

### Das Spielfeld (Runde 2, 23.12.2026)

Der Nutzer nach dem ersten Spielen: Kasernen an den Rand der Welt, dahinter nur Grün zum Wenden; hinter den roten Linien keine Städte, dafür je Seite ein Hauptquartier und zwei kleinere Stützpunkte; auf der
Mittellinie immer eine große Stadt; beide Seiten gleich gut, ohne Spiegelbild.

- **Von West nach Ost**: Wiese (x < −1,9 km), Kaserne (0), Dörfer bis zur roten Linie (5,5), Städte, die große Stadt in der Mitte (44 ± 4,5), Städte, rote Linie (82,5), Kaserne (88), Wiese. Flugzeuge drehen erst
  4,1 km hinter dem Zaun um, Fahrzeuge werden dort langsamer und bleiben stehen; keine Wand.
- **Stützpunkte** (`siedlung/stuetzpunkt.rs`): 1,25 × 0,77 km mit Zaun, befestigter Bahn von 1 150 m (A400M und C-160 landen darauf, die Landehilfe kennt sie: `flugplatz::anflug_im`), Vorfeld, drei Hallen, Turm, drei
  Hubschrauberplätzen, Fahrzeughallen, Unterkünften, Tank- und Munitionslager, Verladerampe am Gleis. Man nimmt sie ein wie eine Stadtkaserne und kann dort beginnen.
- **Besitz am Anfang**: Kasernen westlich der Mitte Blau, östlich Rot, die Stadt in der Mitte niemandem. **Die Front** (`Kasernen::front`) steht als doppelte Linie auf der Landkarte, blau und rot auf je ihrer Seite, und
  wandert mit; daneben, wie viele Kasernen wer hat. Wer der Gegenseite alle nimmt, auch Stützpunkte und Hauptquartier, bekommt eine Meldung.
- **Gleichgewicht**: `pruefen::spiel` misst es. Über 30 Länder (0 bis 27, 1912, 1929; Stand 24.12.2026), Unterschied der Seiten, mittlerer Wert / größter: Straße vom Hauptquartier zu den ersten drei Städten
  3 / 10 %, zur Mitte 4 / 12 %, Bahn 3 / 8 % und 5 / 15 %, Flussbrücken 7 / 16 %, Häuser der Städte 1 / 5 %. Zahl der Städte und Großstädte immer gleich, die Stadt der Mitte immer die größte, an Fluss und Bahn.

**Geprüft** (30 Startwerte, 24.12.2026): Jedes Dorf und jede Stadt hängt am Netz, keine Straße ab Nebenstraße endet im Leeren, keine Autobahn im Feld oder im Meer. In 19 Ländern hält jede Regel; in den übrigen
bleiben einzelne Fundstellen, meist eine Bahnbrücke über 1 bis 3,6 km (Länder 1, 5, 8, 14) oder ein paar enge Kreuzungen zu viel.

### Im Spiel

- Militär → Karte → **Landstrich**, dazu der Startwert (jeder ist ein anderes Land). Auf der Befehlszeile `--landstrich [SAMEN]`.
- `bild_land/`: ein Gelände und eine Bodenkarte vom Rad bis zum Horizont, darauf nahebei Netze; alles aus einer Warteschlange („Ein Boden aus einem
  Guss" unten). Jenseits des Randes geht das Land weiter, wie es am Rand ist, nach 4,3 km werden Hügel daraus, weit draußen ein Höhenzug.
- Der Luftraum ist das Rechteck des Landes: 2,6 km vor dem Rand dreht ein Flugzeug um. Die Landehilfe nimmt den Platz, der voraus liegt.
- M zeigt außerhalb des Übungsplatzes und in der Luft die Landkarte mit Ortsnamen, + und − wechseln zwischen Land und Umgebung.

### Ein Boden aus einem Guss (Runde 2, 23.12.2026)

Vorher lagen fünf Böden übereinander: das Gelände, zwei gemalte Quadrate um das Auge, Netze für Felder und Ortsböden, ferne Quadrate mit einem Bild von
22 m je Texel, das Kronendach. Jeder hatte seine Farben und seine Lücken, jeder Wechsel war zu sehen. Jetzt gibt es **ein Gelände und eine Karte**.

- **Die Bodenkarte** (`bild_land/karte/`, render3ds `GroundMap`): elf Stufen um das Auge, 6 cm bis 64 m je Texel, jede ein Fenster von 2048 × 2048 Texeln aus
  16 × 16 Kacheln. Je Texel Farbe, Neigung, Höhe darüber (Kronen, Häuser), Nässe; auf den feinen Stufen dazu, woraus er ist und was dort wächst.
  `karte/malen.rs` malt jede Kachel aus den Daten des Landes: Felder mit Furchen und Fahrgassen, Wiesen, Wege, Straßen, Gleise, Ufer, Höfe, Dächer,
  Kronen. **Eine Stelle hat auf jeder Stufe dieselbe Farbe**, sie wird nur schärfer: Was kleiner als ein Texel ist, geht mit seinem Mittel ein. Dieselben
  Farben haben die Netze, die nahebei darauf liegen (`karte/farben.rs`: `Toene` sind die Mittel ihrer Texturen, `krone` und `bestandsfarbe` die der Bäume).
- **Fern** (`karte/ferne.rs`): Die drei gröbsten Stufen des ganzen Landes entstehen beim Laden (rund 12 s, 200 MB Hauptspeicher) und sind immer da; feinere
  Kacheln malen die Arbeiter in 10 bis 30 ms, sie blenden in 0,4 s ein. Fehlt eine, zeigt sich die gröbere. 3 600 Kacheln bleiben im Speicher.
- **Nah** (`karte/stoffe.rs`): 15 gemalte Stoffe (Gras, Rasen, Erde, Scholle, Saat, Stoppeln, Sand, Kies, Laub, Nadeln, Fels, Asphalt, Pflaster, Beton, Moos) mit
  Normalen und Höhe; wo zwei aneinanderstoßen, ragt der höhere in den anderen: keine Kante wie mit dem Lineal.
- **Höhen**: Ab 16 m Abstand der Punkte (gut 1 km weit) hebt das Gelände sich um die Höhe der Kronen (`dachhoehe`), im Wasser sinkt es unter den Spiegel
  (`unter_wasser`), auch am Fluss des Übungsplatzes. Jenseits der Schattenkaskaden wirft die Karte die Schatten selbst: ein Strahl zur Sonne über ihre Höhen.
- **Wald von weitem** ist so hell wie seine Bäume: Licht wie auf Blättern, ohne Glanz, die Flanken des gehobenen Geländes als Waldrand (`GroundMap::crowns`). Von der Seite sieht
  man mit der Sonne im Rücken nur besonnte Kronen, gegen sie nur Schatten (`woods_seen` in `look_ground.wgsl`, gemessen an den Bäumen in allen vier Himmelsrichtungen); mit
  `--ohne-baeume` lässt sich beides vergleichen. Auch den Wald der beiden Übungsplätze malt die Karte (ab 0,5 m je Texel); das eigene Kronendach darüber gibt es mit einem Landstrich nicht mehr.
- **Halme und Heide** nahebei nehmen ihre Farbe aus der Karte unter sich (`PlantKind::toned`); wie viel heller eine Art dafür sein muss, weil sie sich selbst beschattet, steht in `felder/pflanzen.rs` (`licht`)
  und `heide.rs`, nachgemessen mit `--felder zufall,farben`: Dann malt die Karte auch nahebei nur sich selbst, und die Ausgabe sagt je Frucht und Abstand Pflanzen gegen Karte.
- **Die Warteschlange** (`schlange.rs`): Jede Art Ding sagt in jedem Bild neu, was ihr fehlt und wie breit es im Bild ist (`Blick::fehlt`: Größe, Abstand,
  Blick- und Flugrichtung, bis 7 s voraus). Arbeiter nehmen immer das Dringendste von allem, keiner wartet auf einen Schub. Was fertig ist, geht mit einem festen
  Zeitmaß hinauf (`Zeitmass`: 2 ms je Bild, 9 ms nach einem Sprung). Die Arbeiter sind eigene Fäden, die selbst nachsehen; der Bildfaden weckt niemanden und wartet nie auf
  ihre Sperre: Ist der Rechner voll, warten die Kacheln, nicht das Bild. Ein neues Ding hängt sich mit `Strom::neu(Art::…)` und `weiter(…)` an.
- **Luft** (`luft.rs`, `Ort::Land`): eigener Himmel, siehe „Himmel, Wolken, Licht“. Der Übungsplatz ohne Landstrich ist, wie er war.
- **Bilder ohne Grafikkarte**: `game2 --bodenkarte ORDNER --landstrich SAMEN --ort NAME:X,Z[;…] --je 0.25,1,4 [--kacheln N]` malt Stücke der Karte als PNG, sagt die Zeit je Kachel und
  das Mittel je Stufe (mit `--seite M` überall dasselbe Quadrat); `--stoffe` zeigt die Stoffe.
- **Messen**: `--landstrich-bilder ORDNER --messen laden [--nur a400m,jet,sprung_…]` fliegt an, setzt auf, springt und sagt je Art, was wie lange fehlt und welcher
  Teil die langsamsten Bilder aufhält. `--film steigen,sinken,anflug,kreisen` bewegt das Auge in kleinen Schritten und zählt, wo ein Bild sich mehr ändert als seine Nachbarn.

**Gemessen** (Land 1929, RTX 2070 SUPER, 1280 × 720; vorher = Stand der ersten Runde, nachher auf einem Rechner, der daneben voll zu tun hatte):

| | vorher | nachher |
|---|---|---|
| Eurofighter setzt vor einer Stadt auf: alles bis 1 km da | nach 5,0 s | beim Aufsetzen |
| Sprung in die Großstadt, an eine Kaserne: alles da | nach 10 s | nach 1,6 s |
| Sprung auf 800 m Höhe: bis 3 km / alles | 25 s / 25 s | 1,0 s / 5 s |
| Grafikspeicher des ganzen Spiels mit Landstrich, höchstens beim Laden | 5,8 GB, 7,6 GB | 5,4 GB, 6,1 GB |

Beim Ausrollen fehlen hin und wieder bis zu zehn von 2 816 Kacheln der Karte für einen Augenblick; es zeigt sich so lange die gröbere. Ein Bild kostet bei 1920 × 1080 auf der GPU 4 bis 10 ms
(im Wald und auf der Wiese 8 bis 10, aus der Luft 4 bis 8).

### Himmel, Wolken, Licht (Runde 2, 23.12.2026)

- **Wolken mit Körper** (render3ds `Clouds::body`, [RENDER3D.md](RENDER3D.md) „Wolken mit Körper“): ebene Unterseite in 1 350 m, gequollene Köpfe bis 2 700 m, in Gruppen und Reihen mit dem Wind, darüber Schleier in 8,5 km. Man sieht sie von unten, von der Seite und von oben, fliegt
  hinein (hell und dunstig) und wieder heraus. Sie ziehen, quellen und wachsen oder schrumpfen über rund zehn Minuten um 90 m; ihr Schatten auf dem Land kommt aus demselben Feld. Jedes Land hat seine eigenen (241 Himmel, nach dem Startwert).
- **Sieben Himmel zur Wahl** (`luft::HIMMEL`): Quellwolken (Voreinstellung), klarer Tag, Morgen mit Talnebel, bedeckt, Schauer und Gewitter, Abend, Mondnacht. Militär → Karte → Landstrich → **Himmel**; im Pausenmenü Tageszeit und Wetter einzeln (`Tageszeit::LAND`, `Wetter::LAND`), auf der Befehlszeile
  `--zeit` und `--wetter`. Die Wahl steht in der Datei der Startseite (`himmel=`). Der Nebel liegt in den Tälern dieses Landes: auf der Höhe, unter der ein Fünftel von ihm liegt (`talhoehe`).
- **Licht im Schatten**: Das Modell kennt nur einen blauen Himmel; jeder Schatten war blau, Heide und Wiese violett. Was von oben fällt, ist jetzt das Licht eines Himmels mit weißen Wolken, dazu mehr vom besonnten Boden. Der Himmel ist nur noch ein Fünftel heller gemalt als das Licht auf dem Land
  (vorher fast die Hälfte): Was fern ist, wird weniger blau.
- **Horizont**: Der Dunst schluckt fast kein Licht mehr (`haze_albedo` 0,99) und ist weniger blau: rundum hell statt eines braungrauen Bandes auf der Schattenseite.
- **Wasser im Gegenlicht**: Windfelder machen Seen streckenweise rauer und glatter; ihr Glanz wird nie heller als eine weiße Wand in der Sonne. Auch auf der Bodenkarte jenseits der Wasserblätter.
- **Bilder**: `--landstrich-bilder ORDNER --landstrich SAMEN --himmel [NAME,…|alle]` (`t_himmel_bilder.rs`): dieselben Ansichten unter jedem Himmel; `--rund` acht Richtungen aus vier Höhen; `--durch` in eine Wolke hinein und nach oben heraus.
- **In Bewegung** (die Maßstäbe von „Das Bild in Bewegung“): kein Rauschen je Bildpunkt, wer sich umsieht oder fliegt, sieht das neue Bild allein, und die Kantenglättung weiß, wo eine Wolke war und was sie freigegeben hat. `--bewegung --ort feld`, nur der Himmel, gegen die Fassung mit den flachen
  Wolken: Schwenk 91 % der Schärfe (91), Geister 0,71 (0,79), Flimmern 0,35 (0,35); schneller Schwenk 97 % (94), 0,45 (0,55), 0,23 (0,28); Gehen 81 % (88), 1,29 (2,35), 0,21 (0,25); Rennen 90 % (88), 1,26 (1,53), 0,47 (0,54). Endstand auf dem Land mit den neuen Orten und Flüssen (dort liegt „feld“ woanders): 92 bis 102 %, Geister 0,26 bis 0,45, Flimmern 0,03 bis 0,26.
- **Bodenkarte und Kronen**: Unter diesem Licht passen sie so gut zusammen wie vorher (`--wald --farben --ohne-wolken`: je Baumart und Blick verschiebt sich das Verhältnis im Mittel um 0,012, höchstens um 0,08); `krone` blieb, wie es war.

**Kosten** (Land 1929, RTX 2070 SUPER, 1920 × 1080, GPU je Bild in ms, Median aus 40 Bildern, fünf Läufe abwechselnd vorher und nachher, hier je Ansicht der ruhigste: andere Programme zeichneten zeitweise mit, darum taugt der mittlere Lauf nicht). Luft, Wasser und Glättung zusammen: 0,35 bis 0,70 ms mehr:

| Ansicht | vorher | nachher |
|---|---|---|
| Heide, Augenhöhe | 6,5 | 7,2 |
| aus 150 m / 800 m / 3 000 m | 5,5 / 5,6 / 4,3 | 6,6 / 6,2 / 5,0 |
| Flugplatz aus 900 m gegen die Sonne | 7,1 | 8,3 |
| gegen die Sonne / mit ihr im Rücken | 5,5 / 6,9 | 6,0 / 6,8 |
| zwischen den Wolken, 1 900 m | 4,4 | 5,8 |

**Offen**: keine Blitze, kein Regen auf der Scheibe und kein nasser Boden unter den Schauern; Fahrzeuge haben nachts kein Licht; Wolken werfen keine Strahlen in den Dunst; unter 150 m Abstand sind Wolken weich, ohne feine Fasern. Die geschlossene Decke zeigt aus 6 500 m schwache Reihen (die Kachel des Rauschens kommt alle 2,3 km wieder).

### Das Bild der Städte und Dörfer (23.12.2026)

`apps/game2/src/bild_land/haeuser/`: alles, was `typen.rs` an Häusern, Flächen, Zäunen, Dingen und Bäumen kennt, im Stil des Spiels. Farben kommen aus einer
Tafel (`farben.rs`), feinere Muster aus Feintexturen (`stoffe.rs`), Fenster, Türen und Läden aus der Tafel des Tischlers (`rahmen.rs`), Tore und kleine Kästen aus einem Atlas (`fenster.rs`).

- **Vier Stufen**, dahinter die Karte: *fern* je km² ein Netz mit Baukörper und Dach; *weit* ab 720/980 m bis 1 900 m, mager (Sockel im Geschossbild, Giebel und Attika nur als
  Umriss, keine Gauben von hinten, nur Hecken und große Mauern); *mittel* davor, die Geschosse als Bild; *nah* bis 155 m mit eingesetzten Fenstern,
  Gewänden, Läden, Balken, Gauben. Alle in Zellen von 100 m, jede eine Zeichnung für Wände und Dächer (`stoffe::FAMILIE`, `buendeln`; [RENDER3D.md](RENDER3D.md) „Fenster mit Räumen“, Familien) und eine für die Fenster. Kleine Flächen teilen sich in den mittleren Stufen ihre Ecken (`Bauplatz::sparsam`). Andere Weiten zum Vergleichen: `--haus-stufen NAH,MITTEL`. Eine Stufe geht erst, wenn die nächste da
  ist (`zellen.rs`).
- **Flächen** (`flaechen.rs`): beliebige Vielecke; die Bodenkarte malt sie. Was keine Fläche deckt (neben den Straßen), ist kurzer Rasen, zwischen Gepflastertem
  Pflaster.
- **Bild und Körper**: gleiche Fußbodenhöhe, gleiche Dinge. `--test landstrich --teil deckung` (`t_land_haus.rs`) vergleicht für jede Hausart Dach und
  Körper von oben und jedes feste Ding mit seinem Modell; dazu sagt es, was die dichtesten Quadrate an Zeit und Speicher kosten.
- **Tiefe der Fassaden** (`tiefe.rs`): wie weit ein Fenster in der Wand liegt (`rueckt`, 6 bis 32 cm), Sohlbänke, Gurte und Traufgesimse als gezogene Profile (`profil`: ein Umriss aus Punkten, halb so teuer
  wie ein Kasten), Balkone aus Stein und Eisen zur Straße mit Türen dahinter, vorstehender Sockel (`SOCKEL_VOR`), Sparrenköpfe und runde Rinnen. Ein Haus der Gründerzeit hat **eine** Art, sich zu zeigen (`zier`): Giebel und Bögen im
  Wechsel über den Fenstern des ersten Stocks, Gesimse auf einem Fries oder Schlusssteine, dazu Bossen im Erdgeschoss (`stoffe::BOSSE`), Eckquader, ein oder zwei Gurte, ein Portal. So ist es nur an der Straße
  (`Fluegel::schau`: die Front und jede Seite, an der eine Straße liegt), zum Hof ist es schlicht. In der mittleren Stufe steht der Schatten von Sturz, Laibung und Fensterbank im Geschossbild (`stoffe.rs::umrahmt`), was
  darüber hinaus vorsteht, sind einzelne Flächen (`zier_fern`), damit die Wand beim Wechsel der Stufe nicht flach wird.
- **Fenster mit Räumen** (`rahmen.rs`, `raeume.rs`; wie es geht: [RENDER3D.md](RENDER3D.md) „Fenster mit Räumen“): `rahmen.rs` ist der Tischler: 64 Fenster, Türen, Schaufenster und Läden auf einer Tafel, mit Relief, in Metern beschrieben
  (Zarge, Flügel, Sprossen, Füllungen). Welches Fenster ein Haus hat, folgt aus Art und Farbe; die Geschossbilder der mittleren Stufe sind aus denselben Zellen gemalt. `raeume.rs` malt, was dahinter ist: Vorhänge, Möbel, Wände, sechs
  Arten Läden mit Auslage. `raeume::raum` sagt, welcher Raum in welchem Haus liegt; `stoffe::bucht` sagt je Fenster, was darin hängt und ob abends Licht brennt, für nah und mittel dasselbe. Wie hell die Lampen zu welcher
  Tageszeit sind: `bild_munster::fensterlicht`. Gemalt wird mit `pinsel.rs`. Ansehen: `game2 --hausbild ORDNER --tafeln`.
- **Alterung**: Über allen Wänden und Dächern liegt eine Textur in Weltkoordinaten (`stoffe::jahre`, render3ds `Weather`): Flecken, Bahnen, Moos auf Nordseiten, Flechten. Wie sehr ein Stoff es zeigt: `stoffe::verwittert`.
- **Wo man Häuser weiter ausbaut**: Jeder Teil einer Fassade ist eine Funktion an `Fluegel` (Wand) oder `Dach` und bekommt nur den Rahmen der Wand (`Rahmen`: entlang, hoch, davor).
  Ein neuer Teil ist eine Funktion in `tiefe.rs` (steht vor oder zurück) oder `zierde.rs` (liegt flach auf, kleine Dinge) und eine Zeile in `wand.rs::geschoss` (je Fenster: `am_fenster`),
  `gesimse` (je Wand nah), `vorbauten` (nah und mittel) oder `dach.rs`. `achse` und `felder` sagen, wo Fenster sitzen. Was das Haus trägt, sagen `Trakt::merkmale`, Fassade, Farbe und
  `Haus::wurf`; `wuerfel(wurf, nr)` würfelt je Haus immer gleich (Nummern: `zierde` 500 bis 599, `tiefe` 610 bis 649). Ein neues Fenster ist eine Zelle in `rahmen.rs`, eine neue Einrichtung eine Kachel in `raeume.rs`, ein neuer Stoff für
  Wand oder Dach eine Zeile in `stoffe()` und in `FAMILIE` (höchstens 31). Flächen, die schmaler sind als `zellen::KLEIN`, teilen sich ihre Ecken und sehen gerundet aus. Was es an Punkten kostet, sagt
  `--test landstrich --teil deckung --teile` je Hausart und für ein Stadthaus nach Stoff und Größe.
- **Hausschau** (`t_hausbild.rs`): `game2 --hausbild ORDNER --landstrich SAMEN [--rundgang .. | --blicke .. | --vor villa,plattenbau,.. [--weit 14] [--je N]] [--zeit abend,nacht] [--bogen 3] [--messen [teile]] [--fahrt M] [--munster WELT]`
  zeichnet nur Häuser, Straßen und gemalten Boden mit dem Licht des Spiels: ein halbes Gigabyte Grafikspeicher statt fünf, zwei Sekunden je Bild. `--vor` stellt sich vor Häuser einer Art, `--bogen` legt alles auf ein Blatt,
  `--fahrt` fährt darauf zu, `--haus-stufen NAH,MITTEL` verschiebt die Stufen zum Vergleichen.
- **Was die Jahre hinterlassen** (`zierde.rs`): ein durchscheinender Stoff (`SPUREN`, `Stoffbild::misch`) liegt auf Wand und Dach: Regenfahnen unter Fenstern, dunkler Fuß, Risse,
  abgeplatzter Putz, Flicken, Efeu, gemalte Brandwände ohne Schrift und Marken. Dazu Läden, Blumenkästen, Schüsseln, Antennen, Dachfenster, Sonnenfelder, Lampen, Kellerfenster.
- **Durchfahrten** (`haus.rs::torhaus`, 5,4 m breit, 4,3 m hoch): ein Panzer passt durch in den Hof; Dach und Wand gehen darüber weiter.
- **Kleine Dinge der Höfe und Gärten** (`hofdinge.rs`): Wäsche, Schaukel, Sandkasten, Beete, Gewächshaus, Mülltonnen, Fahrräder, Kiosk, Wohnwagen, Zelt, Zapfsäule, Steg, Baukran ..;
  die Maße der festen stehen in `land_boden.rs::ding_halb`.
- **Werke, Höfe, Bäder, Parkplätze** (`technik/`, 25.12.2026): 48 Arten Geräte in 123 Spielarten, vom Klärbecken mit Räumerbrücke über Schaltfeld und Umspanner bis zu Schüttbox, Schrotthaufen, Reifenstapel und Zapfinsel;
  `maschinen.rs` Traktor, Kipper, Bagger, Stapler. Maße kommen aus `landstrich::siedlung::technik`, Stoffe aus `stoffe_anlagen.rs` (abgeplatzter Lack, Zink, Rost, vier Wasser, Schüttgut mit Korn, ein Blatt mit
  Schildern). Körper: `game2_core/land_technik.rs`. Jedes Ding allein, nah und fern: `game2 --dingbild ORDNER --arten rundbecken,umspanner,.. [--fern] [--zahlen]` (`t_dingbild.rs`).
- **Nah ist eine Farbe ein Stoff** (`dinge.rs::stoff_von`): Was in den Farben von Holz, Stein, Stahl, Rost oder Lack gebaut ist, bekommt nah Maserung, Poren, Zink, Rost, Kratzer; fern bleibt es ein Netz in einem Stoff.
- **Böden** (`karte/belaege.rs`): Betonplatten mit Fugen, Flicken und Risse im Asphalt, Fahrspuren und Pfützen auf Höfen, Unkraut am Rand,
  Becken mit Rand. Teiche, Zierbecken und Stadtgräben sind Wasser des Landes (`landstrich/weiher.rs`) und werden wie Flüsse und Seen gezeichnet, nicht auf den Boden gemalt. Striche (`plaetze.rs::striche`): Buchten, Ladezonen, Antreteplätze, das Vorfeld der Stützpunkte.
- **Gärten und was an einem Haus wächst** (`karte/garten.rs`, 29.12.2026): Ein Garten ist ein ruhiger Rasen mit Mähbahnen, Stück für Stück anders gemäht; Beete mit Stauden und Büschen in Horsten, am Rand abgestochene Erde, liegen
  nur an Hauswänden (nicht vor Türen) und an Gartenzäunen. Näher als 75 cm je Bildpunkt der Bodenkarte, wo die Häuser kein Teil der Karte sind, wächst nichts unter ihren Grundrissen (`Maler::unter_haeusern`), ab 30 cm auch nichts
  unter Auffahrten, Rampen, Stufen und Vorbauten (`platten`, je Haus einmal gerechnet). Bis an die Wand wächst es weiter; hinter dünnen Wänden endet es eine Handbreit davor, weil die Karte ihre Pflanzen über 25 cm ausblendet.
  In Ruinen und unter Masten wächst es.
- **Was fällt**: gefallene Bäume liegen, überfahrene Mauern liegen als Steine da, Zäune als Latten und Draht (Autos: eigener Abschnitt unten) (`Zellen::gefallen`; Bilder `ort_vorher`,
  `ort_umgefahren`, `ort_neu`).
- **Bilder**: `--landstrich-bilder ORDNER --nur ort_..` (Gasse, Markt, Kaserne, jede Hausart, Dorfformen, aus 60 bis 600 m), beliebige Stelle mit
  `--blicke NAME:x,z,h,x,z,h`, `--messen` misst die GPU, `--flug kamera` fliegt schnell darüber und langsam hindurch.
- **Messen ohne**: `--haus-ohne dinge,baeume,spuren` lässt Gruppen weg, `--messen teile` nennt jeden Durchgang der Grafikkarte.
- **Rundgang**: `--landstrich-bilder ORDNER --landstrich SAMEN --rundgang [--je N] [--wurf W] [--art strasse,front,hof,block,luft,senk,ufer,kai,dorf,dorfluft,rand,basis,<Hausart>,<Boden>]`
  (`t_rundgang.rs`) sucht sich Stellen in den Orten und nennt sie so, dass `--blicke` sie wiederholt.
- **Ohne Grafikkarte**: `game2 --malen ORDNER --landstrich SAMEN [--rundgang .. | --blicke ..] [--res 960x540]` (`t_malen.rs`) malt dieselben Netze und Stoffe auf dem Prozessor: eine Sonne mit
  Schatten, ebener Himmel, Bäume als Bälle, kein Gras. Es zeigt, ob eine Wand richtig steht und bemalt ist, nicht wie das Spiel aussieht.
- **Speicher**: `bild_land::platz` legt den Platz in den Netzbecken nach `Renderer::trim` an. Reicht er nicht, verdoppelt sich das Becken (und das Bild stockt):
  wer viele Netze dazutut, zieht `PLATZ` nach.

### Kirchen, Türme, Baustellen, Ruinen (25.12.2026)

Der Nutzer: Kirchen und andere Sonderbauten waren glatte Kästen mit Tapete, kaputte Häuser und Rohbauten zu einfach. Jetzt hat jeder dieser Bauten einen Plan aus Bauteilen, und **Bild und Körper lesen
denselben Plan**. Die Pläne stehen in der Crate `landstrich` und kennen nichts vom Bild (kein `Bauplatz`): Wände (`Wand`: Mitte, Richtung, Außenseite, halbe Länge), Öffnungen (`Oeffnung`: Ort, Breite, Höhe, Form des
Bogens), Klötze.

| Plan (`crates/landstrich`) | Bild (`bild_land/haeuser`) | was |
|---|---|---|
| `kirchenbau.rs` | `kirche.rs` | sechs Baustile (romanisch, gotisch, barock, Backsteingotik, neugotisch, nach 1950): Fenster je Wand, Portal, Strebepfeiler, Uhr und Schallöffnungen am Turm, Helme |
| `ruinen.rs` | `ruine.rs`, `bruch.rs` | was von einer Wand steht, wo sie bricht, Schutthaufen |
| `rohbau.rs` | `rohbau.rs`, `baudinge.rs` | fünf Stände: Bodenplatte, Mauern, Decke auf Stützen, Dachstuhl, Stahlbetonskelett; Gerüste, auch an fertigen Häusern (`einruesten`) |
| `vorbau.rs` | `vorbau.rs`, `turm.rs` | Säulenvorbau mit Giebel, Lauben mit Balkon, Kreuzgang, der Bogen zwischen zwei Tortürmen |
| – | `turm.rs`, `sonder.rs`, `werkbau.rs`, `technik.rs`, `flachdach.rs` | Wehrtürme, Wasser- und Aussichtstürme; Kühlturm, Schlot, Tank, Silo, Gewächshaus, Stadion ..; Backsteinwände der Werke; Türen und Lamellen an Wänden ohne Fenster; Lichtkuppeln, Sonnenfelder, Lüfter |

- **Welche Kirche wo**: `siedlung/haus.rs::kirche` wählt nach Gegend (im Norden Backstein), Größe und Zufall; der Baustil steht in den oberen vier Bits von `Trakt::farbe` (`Baustil::von`). Dieselben Bits sagen bei anderen
  Häusern, ob gebaut wird (`Stand::von`, 9 bis 13) oder ein Gerüst davor steht (14 vorn, 15 hinten). Wer die Farbe liest, nimmt `& 15`.
- **Bögen** (`bogen.rs`): eine Wand mit Löchern (`wand`), Gewände als Folge von Stufen, Maßwerk, Lisenen, Friese, Quader an den Ecken, Pfeiler, Fialen, Turmspitzen (`Krone`: Kreuz und Hahn nur auf Kirchen, sonst eine Fahne).
- **Bruchkanten** (`bruch.rs`): `schichten(Fassade, Bauart)` sagt, woraus eine Wand von außen nach innen ist, `kante(..)` zieht den Bruch entlang einer Linie: jede Schicht bricht in ihren Steinen, Putz weiter zurück als Mauerwerk.
  Gedacht auch für Häuser, die im Spiel getroffen werden.
- **Verband**: Ziegel und Quader enden an beiden Ecken einer Wand mit ganzen Steinen, die nächste beginnt mit einem halben (`Rahmen::verband`); die Schichten eines Giebels gehen aus der Wand weiter.
- **Feintexturen haben 1, 2, 4, 8 oder 16 Schichten je Wiederholung** (`stoffe.rs::fein`). Mit 13 Ziegelschichten in 16 Texeln verlor jede kleinere Stufe der Textur einige davon, und eine Ziegelwand sah ab 60 m aus wie aus
  dreimal so großen Blöcken. Ziegel 24 × 7,5 cm, Quader 60 × 30 cm, Dachpfannen 30 × 30 cm, Biberschwänze und Schiefer 16 cm.
- **Baustelle** (`siedlung/baustelle.rs`): Bauzaun mit Tor, Schild, Bauwagen, Steine auf Paletten, Sand, Aushub, Stahl, Schalholz, Mulde, bei großen ein Kran; nichts davon steht im Haus oder ineinander.
- **Geprüft** (`pruefen_bauten.rs`, `--test landstrich --teil bauten`): kein Pfeiler, keine Säule auf einem Weg oder in einem anderen Haus, jedes Kirchenfenster ganz in seiner Wand und nicht hinter einem Anbau, jede Turmuhr frei
  von Dach und Schallöffnung, jedes Tor mit zwei Türmen hat seinen Bogen (mindestens 4,2 m), jeder Stand eines Rohbaus kommt vor, kein Gerüst und kein Schutt einer Ruine auf einem Weg (Fahrbahn, Zufahrt, Gehweg).
- **Ansehen**: `--hausbild ORDNER --schau ART[/MERKMAL],.. [--je N] [--seiten vorn,rechts,hinten,luft,turm,tuer,ecke] [--stufe nah|mittel|weit|fern]` stellt einzelne Bauten allein hin; `baustelle/dachstuhl` und `geruest` gehen auch.
- **Breite Flächen einer Farbe** gibt es nahebei nicht mehr: `stoffe::maserung` gibt jeder Fläche des schlichten Stoffs ab 0,5 m² und 45 cm Breite den Stoff ihrer Farbe (Beton, Bretter, Blech, Putz ..), ebenso runden
  Körpern und Trägern ab 21 cm. Eingeschaltet über `Bauplatz::maserung`, nur für Häuser in der nahen Stufe; `--teil deckung --glatte` zählt auf, was noch glatt ist (von 3180 m² je Kühlturm blieb nichts, was gemeint war).
- **Die mittlere Stufe** (155 bis 980 m) spart Ecken, keine Formen: Wände tragen dort ihr Muster nicht mehr (es ist ab 170 m verblasst, `NAH`), Dächer sind gefaltet statt gestückelt (`Bauplatz::gefaltet`), Wände mit
  Löchern bestehen aus Lagen mit gemeinsamen Ecken (`bogen::wand_in_lagen`), Fensterreihen im Giebel sind ein Stück aus dem Bild eines Geschosses, Ruinen haben 850 statt 3000 Punkte. Dichtester km² je Land, vorher und
  jetzt (nahebei / ab 980 m, MB): 1929 17,2 / 9,2 und 14,2 / 7,1; 4: 21,8 / 12,2 und 17,8 / 9,0; 9: 20,3 und 16,2 / 6,5. Die Grenze der Prüfung (14,5 / 10,0) halten 1912, 1929, 13 und 21. Über ihr bleiben Städte mit
  über 3000 Häusern je km² oder lauter reichen Fassaden, und das ist so entschieden: Samen 4 (17,8 / 9,0), 9 (16,2 / 6,5; ein zweites Quadrat 15,9 / 9,7), 26 (19,5 / 10,2) und 27 (17,3 / 9,4).
  Heute gilt 18,5 / 10,0; 1929 braucht mit den geschlossenen Reihen 18,4 / 9,1. Hecken, Markisen und geschweifte Giebel teilen dort ihre Ecken, Brandwände von Ruinen hinter einem stehenden Haus haben keine Außenseite.
- **Fachwerk** (`fachwerk.rs`) steht nur an Wohn-, Bauern- und Gasthäusern, Scheunen und kleinen Amtshäusern (bis drei Geschosse und 340 m²) und nur unter Sattel-, Walm- oder Krüppelwalmdach. `ordnen` läuft, wenn alles
  geplant ist: Ein Haus bekommt ein solches Dach, alles andere (Anbauten mit Terrasse, Bahnhöfe, breite Bauten) andere Wände. Geprüft an jedem Trakt.
- **Kein Dach glänzt** (`stoffe.rs`): Ein Stoff hat eine Rauheit für alle Entfernungen, sein Relief verblasst aber. Was nahe halb glatt ist, wird darum ab 150 m zum Spiegel. Ziegel, Schiefer und Pappe liegen über 0,9,
  Blech bei 0,84 mit 5 % Metall; Falze, Stöße der Tafeln, Schrauben und Schmutzläufer trägt die Feintextur. Die Prüfung `daecher` misst alle nach oben gewandten Flächen: keine glatter als 0,80 (außer Glas), unter 2 % heller
  als 0,70.
- **Kein Haus steht im anderen** (`siedlung/reihe.rs`, 26.12.2026): In geschlossenen Reihen werden Häuser zwischen ihre Nachbarn eingepasst, Brandwand an Brandwand; vorher standen je Land 13 500 bis 17 300 Paare tiefer als
  10 cm ineinander, jetzt keines (Prüfung `bauten`, auch gegen Stadtmauern, Bahnsteigdächer und Ortsbrücken; Samen 1912, 1929, 4, 7, 9, 13). Die Fronten sind dabei geschlossener als zuvor: offen waren 1912 am Gehweg 22,1 km
  von 656 km, jetzt sind es 8,3 von 742, die Ortsmitten sind zu 21 statt 20 % überbaut, die Zahl der Häuser ist gleich (−0,8 bis +1,4 % je Land). An Biegungen und stumpfen Ecken schließt ein Keil die Front (7 000 bis 9 500 je Land): ein
  schmaler flacher Trakt, bündig mit einem der beiden Häuser, nur Fassade, niemand kommt hinein. `ENTWURF.md` im Krate beschreibt den Weg.
  Hofflügel, deren Fenster aus weniger als 5 m auf die Wand eines anderen Hauses sähen, gibt es nicht (das nimmt je Land 2 200 bis 2 800 weg, die Ortsmitten bleiben dichter als vor der Änderung).
- **Wände, die ein Nachbar deckt**, fehlen nur, wo er sie ganz deckt (`haeuser::verdeckt` rechnet aus, welches Stück der Wand jeder Nachbar deckt und wie hoch);
  sonst steht dort eine Brandwand ohne Fenster in einem Stück, ebenso ein Giebel, neben dem das Dach nicht genau gleich weitergeht und den kein Nachbar mit Wand und Dach ganz deckt (`giebel_zu`). Die Prüfung `waende` schießt von innen durch jede Wand: Kommt ein Strahl ins Freie, bevor
  er etwas trifft, sieht man von dort ins Haus. Vorher waren es 39 807 von 849 968 Wänden (Samen 1929), jetzt 0 (1912 und 4: je 1, eine Naht, wo drei Dächer zusammenstoßen). Ab 980 m gilt die gröbere Regel von früher (`davor`).
- **Tore am Hang** (`wand::schwelle`): die Auffahrt ist so breit wie das Tor, höchstens 12 % steil und 4 m lang. Reicht das nicht bis zum Boden des Hauses, sitzt das Tor tiefer in der Wand. Die Rampen sind nur Bild, kein Körper.
- **Ruß** über Fenstern ist weich gemalt (vier Fahnen im Blatt der Spuren), je Fenster anders stark, jedes vierte hat keinen. Bruchkanten von Fachwerk zeigen Lehm mit Stroh und einzelne Balken, die stehen blieben.
- **Turmdächer** (`kirche.rs::dachlinie`): der Fuß eines steilen Daches ist flacher und läuft über das Gesims hinaus. Ein gerades Dach schneidet das Gesims, und es steht als Balken quer im Dach. Dach, Dachluken und
  Prüfung (`gesims_im_dach`) lesen dieselbe Linie; über einer Apsis sitzt das Gesims um so viel tiefer, wie das Dach bis dorthin fällt.
- **Körper**: Schuppendächer der Werke haben ihre Zähne, achteckige Turmhelme ihre acht Seiten und die Ecken darunter, umlaufende Mansarddächer keine Giebel, Strebepfeiler, Säulen, Gerüste und Mauerreste stehen fest (`land_boden.rs`).
- **Jedes Haus gebaut**: `--teil bauten` baut jedes Haus des Landes in allen vier Stufen und fällt durch, wenn ein Punkt keine Zahl ist oder weit neben dem Haus liegt. Das Land der Prüfungen wählt `--boden-samen N` (sonst 1912).
- **Im Ort ansehen**: `--schau ART --umgebung [--ort NAME] --seiten turmvorn,flug` stellt das Haus mit allem, was um es steht, hin (`flug`: aus 35 m Höhe); `kaputt` und `geruest` sind Arten wie andere.

### Das Bild der Wälder und Felder (23.12.2026)

**Wo jeder Baum steht** sagt `landstrich::baeume`: `im_kasten(land, kasten, hin)` (Bäume), `kleines` (Stümpfe, liegende Stämme, Windwurf, Holzpolter, Reisig,
Steine, Ameisenhaufen), `staemme` (was ein Fahrzeug aufhält; `Landstrich::staemme`, daraus baut `land_boden.rs` die Körper). Bild und Körper fragen dasselbe,
immer mit demselben Ergebnis. Der Wald besteht aus **Beständen** (`bestand`, um 180 m groß): Arten nach Boden, Höhe und Nässe, ein Alter (Dickung,
Stangen, Baumholz, Altholz; ganz junge Bäume stehen auf den Lichtungen), Reihen mit Rückegassen oder freier Stand, ein Waldboden. 250 bis 500 Bäume je Hektar, dazu Jungwuchs. Ein Bestand geht in den nächsten über, Arten und Alter wechseln über rund einen Kilometer, keine Grenze ist gerade. Wege, Wasser und
Orte bleiben frei. Außerhalb: Alleen, Ufergehölz, Hecken, Obstwiesen, Einzelbäume, Heide, Moor, Baumgrenze. `Landstrich::kronen` nennt die Höhe des Bestands.
Ein Wald hat einen **Mantel**: außen Sträucher, dahinter Haseln und junge Bäume mit Lücken, darunter Unterholz. Hecken stehen, wo die Gegend sie hat
(`flur::hecken`), am ehesten auf den Rainen zwischen zwei Feldern, alte Bäume auf Feldecken, Gruppen auf Weiden. `einzelne` gibt nur die Bäume, die man von weit sieht (allein, in Reihen, am Waldrand), `Bestaende::stuecke` teilt den Wald in Stücke von
rund 36 Bäumen. `baeume::orte_raeumen` nimmt am Ende jeden Baum eines Orts weg, der in einem Haus, einer Mauer, auf Schienen oder im Wasser stünde; die Straßen räumt `wege/raeumen.rs`.
`landstrich::pruefen::baeume` hält alle Bäume eines Lands dagegen (rund 3,4 Millionen im Land, 0,3 Millionen in den Orten: keiner steht falsch).

Das Bild (`apps/game2/src/bild_land/`):

- **Bäume** (`baeume/`, `wald/waldung.rs`): 34 Baumformen aus Code, auch für die Bäume der Übungsplätze (nur mit einem Landstrich) und der Orte. `zweige.rs` zeichnet die Zweige im Raum, Blatt für Blatt, mit
  Farbe und Relief (16 Bogen mit je vier Zweigen); `wuchs.rs` stellt Stamm und Äste und hängt die Zweige in Runden daran, außen hell, innen dunkel.
- **Nichts springt**, auch nicht bei 25 m/s oder durch ein Fernglas ([RENDER3D.md](RENDER3D.md), „Bäume ohne sichtbare Stufen"): Mit dem Abstand gehen die Karten der Krone einzeln, die übrigen wachsen; dann übernimmt
  über ein Drittel des Wegs ein Bild mit Tiefe (95 bis 165 m, je nach Größe; durch ein Glas so viel später, wie es vergrößert). Bäume im Bestand haben ihr Bild bis 1,4 km, einzelne und die am Waldrand bis 5 km.
  Zwischen 0,9 und 1,4 km treten an die Stelle der Bestandsbäume **Waldstücke** (`horste.rs`: rund 36 Bäume mit Unterholz als ein Bild, sechs Arten Dach); die blenden von 3,4 bis 5,4 km in die Bodenkarte über.
  Was eine Baumart für eine Farbe hat, steht an zwei Stellen, die zusammenpassen müssen: `baeume/mod.rs` `ton` und `karte/farben.rs` `krone` (nachmessen: `--wald --farben`).
- **Kein Loch beim Wechsel.** Ein Baum geht, wenn er klein auf dem Bildschirm wird, ein Waldstück kommt nach seiner eigenen Größe. Lärchen und Dickungen aus Kiefern waren fort, ehe ihr Waldstück da war: In
  einem Band der Entfernung blieb auf einem Fünftel der Waldfläche nur der dunkle Boden. Beides sagt jetzt `dach::abloesung`; `--test landstrich --teil flur` fragt es an über 120 000 Stellen und prüft auch, dass kein Bestand
  von oben viel dunkler ist als die übrigen. Der Schatten am Boden richtet sich danach, wie viel die Kronen decken (`farben::lichte`).
- Ein Kronendach je Bestand (`wald/dach.rs`) ist nie zu sehen und wirft bis 2 km die fernen Schatten; ein Baum für sich wirft seinen selbst.
- **Waldboden und Wiesen** (`grund.rs`): Die Bodenkarte sagt, was wo wächst (kurzes und hohes Gras, Blumen, Farn, Heidelbeeren, Falllaub, Schilf). Mit einem Landstrich ersetzen sie überall die des
  Übungsplatzes, auch auf den beiden Plätzen: Deren Boden malt dann ebenfalls die Karte (`karte/malen.rs`, `platzboden`).
- **Felder nah** (`felder/pflanzen.rs`, `beete.rs`, `halme.rs`): 16 Früchte, Halm für Halm in den Reihen ihres Feldes gesät (`Scene::set_plant_beds`): Jeder steht genau dann, wenn sein Fuß in der Feldlinie liegt, am
  Rand lehnen einige hinaus. Fahrgassen bleiben frei, zwischen Weg und Korn liegt ein Streifen Gras (`SAUM`), am Feldrand eine Furche; am Ende der Reihen das Vorgewende mit eigenen Reihen (`landstrich::feldbau`). Von 2,5 m Höhe reichen sie rund 300 m, von oben kürzer.
- **Felder fern** (`felder/mod.rs`): wie jede Frucht von oben aussieht; die Bodenkarte malt sie mit denselben Fahrgassen und mit Lagerkorn.
- **Heide** (`heide.rs`, `karte/heide.rs`): Inseln aus blühender, verblühter, grüner und grauer Heide, Drahtschmiele, Ginster, Sandflecken und Trampelpfade. Eine Funktion (`Heide::an`) sagt für jeden Ort, was dort
  wächst und welche Farbe es hat; danach malt die Karte, und danach stehen die Polster. Was feiner ist als ein Texel, geht in ihr Mittel über, darum ist sie auf jeder Stufe gleich hell.
- **Spuren** (`spuren.rs`): Was Ketten und Räder berühren, wird ein Strich mit Breite und Richtung, eine Kurve viele kurze; die Wanne streift nur, was höher ist als sie. Wege von Leuten richten sich in rund 95 s
  wieder auf, Einschläge machen ein rundes Loch. Die Striche liegen in Feldern von 64 m, über 60 000 werden alte zusammengefasst, mehr als 110 000 werden es nie. Gemalt werden sie um das Auge in sieben Stufen ab
  0,125 m (`Scene::set_ground_tracks`), Boden und Pflanzen lesen dasselbe. Sie gehören nur zum Bild: Der Spielzustand kennt sie nicht, ein geladenes Spiel beginnt ohne. `--ohne-spuren` lässt sie weg. Der Übungsplatz
  ohne Landstrich hat sie auf seinen Pflanzen.
- **In der Flur** (`wald/kleines.rs`): Strohballen, Weidezäune mit Tor, Tränken, Heuraufen, Lesesteinhaufen, Bienenstöcke an blühenden Feldern, Hochsitze am Waldrand. Nichts davon ist ein Körper: Was ein
  Fahrzeug überfährt, fällt in Fahrtrichtung um oder wird platt und bleibt so bis zum neuen Spiel; eine Vogelscheuche steht danach nur schief.
- **Drähte** (Weidezäune in `wald/kleines.rs`, Oberleitung in `feines.rs`): Sie sind nach wenigen Schritten dünner als ein Pixel und wären in der Ferne Reihen kurzer dunkler Striche. Darum werden sie
  zuerst etwas dicker und verschwinden dann, am Zaun ab 40 m, über den Gleisen ab 60 m; durch ein Fernglas entsprechend später.
- **Fels und Matten** (`karte/malen.rs`, `grund`): Welcher Stein, wie steil, wie hoch es ist, steht an 9 × 9 Stellen einer Kachel und geht dazwischen ineinander über; Gras wächst in Senken und auf Flachem und läuft in die Steine aus.
  Ein Stein je Kachel, wie vorher, machte aus Hochflächen ein Schachbrett. Moore haben Tümpel nur, wo es am nassesten ist, und werden zum Feld hin Wiese.
- **Um die Lichtungen der Plätze** (`game2_core/lichtung.rs`, `vorwald.rs`): Der Übungsplatz lässt seine Bäume entlang eines Quadrats beginnen, hinter der Startbahn liegt ein Rechteck. Mit einem Landstrich hat der Waldrand Buchten
  und Zungen: Die Karte malt danach, und die Bäume mit Stamm stehen danach (`Gelaende::mit_land` versetzt sie). Davor junge Birken, Kiefern und Wacholder, nur im Bild.
- **Bilder davon**: `--landstrich-bilder ORDNER --landstrich SAMEN --felder zufall,kante,spur,dinge,farben [--art weizen,heide,..] [--je N] [--wurf W] [--hoch 2.8,30,..] [--messen]`: zufällige Felder aus mehreren Höhen, ihre
  Kanten, eine Fahrt (geradeaus, Kurve, Drehen auf der Stelle) als Filmstreifen und dieselbe Stelle aus der Luft; `dinge` zeigt je eines der Dinge aus der Flur, auch nachdem ein Panzer darüber fuhr.
  In Zahlen: `--test spuren`. Bewegung: `--bewegung ORDNER --landstrich --ort feld` und `--ort heide`.
- **Unter Bäumen** gewöhnt sich das Auge an das Dunkel (`Teile::unten`, höchstens fast doppelte Belichtung).
- **Prüfen**: `--test baeume` (Modell gegen Bild, Bäume gegen Waldstücke), `--landstrich-bilder ORDNER --baumfilm fahrt,abstieg,glas` verfolgt einzelne Bäume Bild für Bild, während man näher kommt, und zeigt ihre
  größten Änderungen vorher und nachher nebeneinander.
- **Bilder und Messen**: `--landstrich-bilder ORDNER --wald [--nur wald_fichten,feld_mais,luft_0800 ..]`, `--blick NAME:x,z,h,x,z,h`, `--messen`; `fahrt` (Waldweg, 25 m/s) und
  `flug` (230 m/s) sagen für jedes langsame Bild, welcher Teil es aufhielt.

### Fester Boden, Kasernen einnehmen (23.12.2026)

- **Boden** (`game2_core/land_boden.rs`, `land_spiel.rs`): Kacheln von 64 × 64 m um alles, was sich bewegt: Höhen im Meterraster (dieselben Punkte wie das
  nahe Gelände im Bild), Häuser als ein Körper je Trakt mit Dach, Mauern, große Dinge, Baumstämme, Brücken mit Seitenwänden, Pfeilern und Lücke. Was am
  Boden steht, behält seine Kachel, wie weit der Spieler auch weg ist. Ein Takt baut höchstens 8 Reihen Höhen und 14 Körper; was sofort da sein muss, wird
  sofort fertig. Alles folgt aus dem Spielstand, nie aus der Uhr: zwei gleiche Läufe sind bitgleich.
- **Flugzeuge** brauchen Boden erst unter 70 m und unter 135 m/s (`Panzer::unten` ist gesetzt, solange keiner da ist: die Höhe von Kronen, Dächern, Wasser).
  Sie landen und starten, wo es eben genug ist. Fallschirmlasten, Schleudersitz, Schwimmen, Waten, Brückenleger gehen überall; Geschosse und Blicke treffen
  auch ohne Kachel das Land und seine Häuser (`land_boden::strahl`). Was Treffer an Häusern, Straßen und Boden bewirken, steht im nächsten Abschnitt.
- **Brüstungen** der Brücken (`EBENE_BRUEST`): fest wie jede Mauer und so glatt, dass man an ihnen entlangschrammt; kein Rad, keine Laufrolle steht auf ihnen (`welt::unter_dem_rad`), außer der Rumpf liegt höher als sie.
  An ihren Enden sind sie dünn und führen nach innen: Vorher fuhr man die niedrigen Enden wie eine Rampe hinauf und blieb oben hängen.
- **Quer im Bach**: Ein Kettenfahrzeug, das mit Bug und Heck auf beiden Ufern liegt, blieb dort für immer. Im Land reibt seine Wanne nicht, solange es fast steht (`spiel.rs`); auf den Plätzen selbst ist alles wie zuvor.
- **Wracks** bleiben Körper, auch wenn sie an einer Hauswand lehnen und ihr Nullpunkt unter dem Boden liegt (`jet.rs`); vorher fiel jedes achte zwischen Häusern für immer durch das Land.
- **Tunnel**: Sohle, Wände, Decke als Körper, an jedem Mund ein Loch in der Kachel (`land_boden::loch`, `TUNNELHOCH`); unter Tage zählt kein Wasser, das darüber
  steht (`Gelaende::unter_tage`, `Gewaesser::spiegel_an`). Um einen Brückenleger liegt der Boden so weit, wie seine Brücke reicht.
- **Fragen an die Kiste** (`landstrich/abfragen.rs`): `staemme(kasten)`, `gleisbetten`, `fahrbahn`, `wege` (das Wegenetz, siehe unten), `bruecken`, `ortsbruecken` (die der Ortsstraßen, mit Höhen), `kronen`. Für das Bild: `LandBoden::gefallen`,
  `liegt(x, z)`, `ist_platt(..)` sagen, welche Bäume liegen und welche Mauern und Autos überfahren sind; `gesprengt`, welche Brücken im Spiel fielen.
- **Kasernen** (`land_kaserne.rs`): je Stadt eine (`Bestand::kaserne`, sonst eine Attrappe am Ortsrand), dazu die beiden großen: West gehört am Anfang Blau, Ost
  Rot. Wer 30 s im Umkreis von 16 m am Fahnenmast bleibt, zu Fuß oder im Fahrzeug, ohne wachen Gegner im Umkreis von 200 m, nimmt sie ein; die Fahne wechselt.
  Die Runde bleibt, solange das Programm läuft: Im Militär-Menü beginnt man an jeder eigenen Kaserne („Neue Runde" setzt sie zurück).
- **Mit der Bahn** (`land_bahn.rs`, `landstrich/bahn.rs`): Wer mit seinem Fahrzeug an einer Verladerampe steht (Verladebahnhof jeder Hauptkaserne, Bahnhof
  jeder Stadt), öffnet mit M die Landkarte, wählt mit den Pfeiltasten ein Ziel und fährt mit Enter ab: Das Bild wird 3 s dunkel, das Fahrzeug steht an der
  anderen Rampe. Die Entfernung ist die der Gleise. Es geht in jede Stadt, die nicht dem Gegner gehört; Anhänger und Ladung müssen vorher herunter. Der Zug
  selbst ist nicht zu sehen. Prüfen: `--teil bahn`, im Fenster `tests/munster/landbahn.uis`.
- **Ausfahrt**: Mit einem Landstrich führt eine Betonstraße vom Westtor der Kaserne zum Südrand der Karte (120, 1280), Höhe 12,70 m (`munster::AUSFAHRT`);
  dort beginnt die Hauptstraße der Kaserne (`netz::AUSFAHRT`).
- **Prüfen**: `--test landstrich`, einzelne Teile mit `--teil kachel|quer|strasse|landen|abwurf|schlag|wald|fuss|tunnel|bruecke|kaserne|rand|kosten|gleich|autos|auffahrt|haufen|masten|wracks|land|regeln|waende|deckung|querung|rand_wasser|aufbau|zerstoerung|truemmerbild|schweben|reste|innenbild|betreten|tordecken|feuerauftrag|schutt|plaetze|orte`,
  in einem anderen Land mit `--boden-samen N`;
  das Fenster dazu: `tests/munster/landkaserne.uis`.

### Zerstörung: Treffer, Einsturz, Feuer, Schutt, Krater (25.12.2026)

`game2_core/zerstoerung/` (die Regeln, reine Daten), `land_boden/schaden.rs` (Körper und Boden danach), `gefecht.rs` (`fliegen`), `spiel.rs` (`karte_tick`). Der Nutzer will nach Wochen Gefecht eine zerstörte Stadt,
die gut aussieht, mit Schutt überall; Panzer fahren durch Häuser; Bomben und Artillerie machen auch in Beton und Straßen Löcher. Es sind grobe Spielregeln, keine Angaben zu echten Waffen; niemand kommt zu Schaden.

- **Häuser aus Kacheln**: Ein getroffenes Haus wird zu Tafeln (`landstrich::aufbau`), jede Kachel ist ganz, ohne Putz und Außenschale, gerissen oder weg (`GANZ`, `SCHALE`, `RISS`, `WEG`). Bei Fenstern, Türen, Toren heißt
  das: gesprungen, Scheibe oder Blatt heraus (der Rahmen trägt weiter), auch der Rahmen weg. Von einem Haus, dem nur Scheiben fehlen, merkt sich das Spiel die Orte der Druckwellen, nicht die Kacheln.
- **Treffer** (`treffer.rs`): Reichweiten gehen mit der dritten Wurzel der Ladung und hängen vom Baustoff ab (Blech und Leichtbau am weitesten, Beton am wenigsten; in geschlossenen Räumen weiter). Geschosse fliegen durch
  Fenster, Löcher und dünne Wände weiter, bis ihr Durchschlag verbraucht ist; daneben treffen sie die Wand. Haubitzengranaten und Lenkbomben haben einen Verzug (`Waffe::verzug`): Sie platzen erst 3 oder 9 m hinter dem ersten
  Dach. Kugeln nehmen Scheiben, sechs Treffer in eine Kachel öffnen eine leichte Wand. Minen, Drohnen, Mörser und Handwaffen gehen denselben Weg, weil jeder `Vorfall` ihn geht.
- **Tragwerk** (`tragwerk.rs`): Kraft fließt vom Boden durch jede Kachel, die steht; Decken und Dächer liegen auf Wänden, Unterzügen, Stützen, Stürze tragen ein Stück weit. Was keine Kraft mehr hat, fällt nach kurzem Zögern
  in Stücken; fällt genug auf eine Decke, bricht auch sie. Schornsteine kippen, einzelne Wände ohne Halt auch.
- **Feuer** (`feuer.rs`): Holz, Fachwerk und Dachstühle fangen Feuer; ein Brand hat zwanzig Stufen in 4 bis 10 Minuten, springt auf Nachbarn über und ist nach wenigen Häusern aus. Übrig bleiben Mauern ohne Dach und Decken.
- **Schutt und Krater** (`schutt.rs`, `auflage.rs`): eine Schicht im Meterraster über dem Land, in Zentimetern. Gefallenes liegt ein Drittel lockerer da, als es war, und rutscht, bis es flach genug liegt. Krater in Wiese,
  Asphalt, Pflaster und Beton sind verschieden tief. Räder, Ketten, Füße und Körper folgen der Schicht (`LandBoden::hoehe`), unter Fahrzeugen langsam. Ketten drücken Schutt auf 22 cm nieder und schieben ihn zur Seite
  (`walzen`), so bleiben Straßen befahrbar.
- **Niemand bleibt im Schutt hängen** (`rammen.rs`, `schutt.rs`; 26.12.2026). Was Fahrzeuge für immer festhielt, und was jetzt geschieht: Eine Kette drückte sich einen Graben, der Haufen davor blieb als Wand stehen; wird
  eine Stelle niedriger, rutscht jetzt nach, was daneben zu steil steht (`nachgeben`). Die Wanne lag auf einem Grat, die Rollen hingen frei; loser Schutt, der höher liegt als die Wanne von unten, weicht dorthin aus, wo es
  um sie am tiefsten ist (`bauch`), und Ketten ziehen auch an dem, worauf die Wanne liegt (`Panzer::raupen`). Bei Rädern rutscht solange nichts unter die Wanne nach (`haelt`), sonst kommt es so schnell zurück, wie
  es weicht. Eine große Betonplatte vor dem Bug sammelt die Kraft vieler Takte, bis sie bricht (`gestemmt`); der Rest einer oberen Decke in einem beschädigten Haus trägt keinen Panzer mehr (`DECKE_TRAEGT`). An
  stehenden Wänden blieb der Boden in 0,9 m Breite blank, ein Graben so tief wie der Schutt daneben; er liegt dort jetzt so hoch wie vor der Wand (`LandBoden::soll`).
- **Durchfahren** (`rammen.rs`): Was gepanzert ist und ab 12 t wiegt, bricht mit seiner Wanne durch Wände, jeder Kubikmeter kostet Fahrt; vor einem hohen Sockel schiebt es sich eine Rampe auf. Leichte Fahrzeuge schaffen Bretter,
  Türen und Leichtbau, an Mauerwerk bleiben sie stehen.
- **Mauern und Brücken** (`mauern.rs`): Garten- und Stadtmauern brechen in Feldern von acht Spalten. Eine Brücke hält einzelne Granaten aus; eine große Bombe oder viele Treffer an einer Stelle nehmen ihr ein Stück Fahrbahn
  (`gesprengt`, wie bisher, ein Brückenleger reicht hinüber).
- **Körper**: Ein beschädigtes Haus bekommt statt des Klotzes je Tafel wenige Kästen (`aufbau::kaesten`), höchstens drei Häuser je Takt neu, beim Rammen sofort. Wer auf Boden ruht, der sich ändert, wird geweckt (`geweckt`).
- **Ablegen und holen** (`ablage.rs`): `Zerstoerung::ablegen(kennung)` gibt Bytes mit Prüfsumme, `holen` liest sie; ein Haus, dessen Kräfte gerade gerechnet werden, beginnt dabei von vorn. Das Spiel ruft es noch nicht auf.
- **Alles gezählt, nichts nach der Uhr**: Jeder Takt hat ein Budget (`LAST`, in Kacheln), das Treffer, Körper und Rammen seit dem letzten Takt schon anzehren; was nicht hineinpasst, kommt später dran. Zwei gleiche
  Läufe sind gleich bis aufs letzte Bit.
- **Kosten**: eine Minute in der Mitte der größten Stadt, acht Panzer, von denen immer einer fährt, drei Granaten je Sekunde, dazu Bomben (je Teil eines Takts das Kleinste aus fünf gleichen Läufen): der Schaden 0,24 ms je
  Takt im Mittel, 1,6 ms bei 99,9 %, im längsten 3,7 ms: die erste Granate in der größten Kirche, die dann in Tafeln zerlegt wird. Die Regeln zerlegen ohne Möbel (`aufbau::leer`, halb so teuer wie `aufbau`, dieselben Kacheln);
  48 Häuser bleiben zerlegt, keines geht, das eben noch gebraucht wurde. Körper bekommen nur die Tafeln neu, deren Kacheln sich geändert haben. Ruht alles, kostet es unter einer Mikrosekunde. 3 000 Granaten und 60 Bomben auf
  eine Großstadt mit 28 000 Häusern sind in gut 20 s gerechnet und 2,8 MB groß.
- **Für das Bild**: `Zerstoerung::seit(lauf)` (Häuser, die sich änderten: `Schaden::stand`, `klasse`, `brand`), `mauern_lauf`, `mauer(nr)` mit `mauern::form`, `auflage.seit(lauf)`, `stuecke` (fallen gerade, `lage(takt)`), `staub`,
  `kraters`, `LandBoden::entkront` (Bäume in Schutt und an Kratern: nur noch ein Stumpf, dazu der Boden an seinem Fuß), `land_boden::im_schutt` (was nach der Schicht allein liegt oder fehlt).
- **Bäume unter Beschuss** (`land_boden/schaden.rs`, `Baumrest`): Jeder Einschlag ab 0,4 kg gibt jedem Baum eine Dosis, (Fällweite / Abstand)², in einem Haus und hinter einem Haus weniger; Dosen zählen zusammen. Nach ihr und
  nach seiner Zähigkeit (fest je Baum) ist er ein gesplitterter Stamm, kahl, versengt oder heil. Eine 155-mm-Granate im Wald wirft um, was bis 5 m steht, lässt bis etwa 7 m Stämme, bis 12 m Kahles, bis 19 m Versengtes
  (längstens 26 m). Es sind dieselben Einschläge wie an den Häusern, auch die von Tagen und Wochen vor dem Spiel; im Spiel rechnet jeder Takt ein Quadrat von 12 m, von der Mitte nach außen (der längste Takt nach einer Granate im dichtesten Wald 1,4 ms, der mittlere 0,03 ms).
- **Dinge unter Beschuss** (`land_boden/umgelegt.rs`, `schaden.rs` `druck`): `ding_druck` sagt je Art, bis zu welchem Abstand (Vielfache der dritten Wurzel der Ladung) ein Einschlag sie zerlegt und bis wohin er sie umwirft: Stoff, Draht
  und dünne Bretter am weitesten, Buden und Bänke näher, Container, Stapel nur nah; Masten und Kräne knicken am Fuß und fallen vom Einschlag weg, ein Kran quer zu seinem Ausleger, damit der flach liegt. `zaun_druck` dasselbe für Stücke von Zäunen und Hecken. Jedes Stück ist etwas
  zäher oder schwächer als das nächste, immer dasselbe. Mauern halten viel ab. Was neben einem ausgebrannten Haus steht und brennen kann, verbrennt mit (`brennt`). Fahrräder, Container und Mulden sind Wagen (`autos.rs`): Nach
  Wochen Beschuss sind Fahrradständer ein Haufen, Container und Autos verschoben und verdreht, nie in ein Haus oder ineinander (`ausgebrannt`). Das Spiel und die Wochen davor gehen denselben Weg, zwei Läufe sind gleich.
  Im Bild hat jedes Modell, das zerbrechen kann, ein zweites aus seinen eigenen Teilen (`haeuser/wrack.rs`): jedes zusammenhängende Stück legt sich auf seine flache Seite in die Nähe, Großes bleibt schief stehen, manches ist
  verrußt. Gleich viele Netze, gleiche Stoffe: Eine Instanz wechselt nur ihr Netz, aus der Ferne wie aus der Nähe. Die Liste wandert nur ins Bild, wenn sich etwas ändert (`Liste`); dort
  gilt nur, was neu darin ist (`zellen::unterschied`), und ein umgelegtes Stück Zaun lässt sein Quadrat neu bauen, nicht den Kilometer.
- **Was der Krieg schon vor dem Spiel traf** (`zerstoerung/vorher.rs`): Bauten, die der Plan als getroffen führt (`Bestand::gebrannt`), sind gewöhnliche Häuser mit einem Schaden aus ihrer Nummer: einige Granaten oder
  Bomben, manches brennt aus, alles nach denselben Regeln und mit demselben Bild. Es wird einmal je Land gerechnet (etwa 4 s, dann liegt es mit 3 MB neben der Landdatei und ist in 1 s wieder da), jedes Spiel beginnt mit einer Kopie. Ihr Schutt liegt nie auf einem Weg und bleibt daneben
  so flach, dass nichts auf ihn herunterkommt; Krater gibt es keine. Danach zerlegt sie weiterer Beschuss wie jedes andere Haus. Auch Burgruinen und Rohbauten haben Tafeln für das, was steht; ein Gerüst stürzt, sobald ein
  Stück seiner Wand fehlt (`rohbau::gestuerzt`), der Ausleger eines Krans mit seinem Mast.
- **Brücken unter Beschuss**: Was auf der Fahrbahn platzt und sie nicht durchschlägt, hinterlässt eine aufgebrochene Stelle mit Eisen, Brocken und Ruß (`Belag::Bruecke`, `bild_land/brueckenmale.rs`). Was sie trägt, bleibt, wie es war.
- **Unverändert** bleiben der Übungsplatz, beide Flugplätze mit ihren Bahnen (`auf_karte`) und Gerbersheim. Die gebackenen Kasernen haben keine Tafeln und bleiben ganz.
- **Prüfen**: `--test landstrich --teil zerstoerung` oder einzeln `truemmer|durchbruch|durchschuss|gefecht|krater` (`t_zerstoerung.rs`; `--spur` schreibt die Fahrt durch das Haus Takt für Takt).
  `--teil hausfahrt` (`t_hausfahrt.rs`, auch in `schutt`): neun zerschossene Häuser verschiedener Orte und Arten, Kampfpanzer und Geländewagen, die Front entlang und quer hindurch, höchstens 3 s Halt am Stück; wo ein Geländewagen
  vor einer Mauer steht, muss er rückwärts wieder heraus (`--nur 3,5`: nur diese Häuser, `--spur`). `--teil splitter` (`t_splitter.rs`): eine Granate im Wald, 3 000 und 20 000 Einschläge auf die Stadt des Gefechts.

### Das Bild beschädigter Häuser, ihr Inneres (25.12.2026)

`bild_land/haeuser/`: `kaputt.rs` (welche es sind, eigene Netze, Wechsel), `schnitt.rs` (was von der Fassade bleibt), `truemmer.rs` (Bruchkanten, Decken, Dachstuhl), `schutt.rs` (Schutt, drinnen und draußen derselbe),
`halt.rs` (was an nichts mehr hängt), `durchgang.rs` (Türen und Übergänge in der Fassade), `innen.rs`, `tueren.rs`, `moebel.rs`, `feuer.rs`, `fallen.rs`. Der Nutzer: kaputte Gebäude waren viel zu einfach und passten nicht zum Rest. Ein beschädigtes Haus entsteht jetzt aus **demselben Netz wie das ganze**, geschnitten an den Kacheln, die fehlen.

- **Schnitt**: `Bauplatz::koerper` merkt sich beim Bauen, was als Ganzes steht oder geht (Gaube, Balkon, Schornstein, Blumenkasten). `Blaetter` legt jede Fläche auf ihre Tafel, `schneiden` nimmt heraus, was über fehlenden
  Kacheln liegt. Die Bruchlinie (`Riss`) läuft nicht am Raster entlang, ihre Punkte sind mit Rauschen versetzt; fehlt nur die Außenschale, sieht man Mauerwerk mit einem Rand aus Putz. Ohne Schaden kommt das Netz bitgleich
  heraus.
- **Was dazukommt**: Bruchkanten mit allen Schichten der Wand (`bruch::kante`), Innenseiten, Decken mit Balken und Dielen oder als Platte mit Bewehrung, hängende Stücke, Sparren und Latten, Schornsteinschäfte, leere
  Fensterhöhlen mit Resten von Rahmen, Ruß über Fenstern, verkohltes Holz, Schutt auf den Böden, der auf jeder Decke liegen bleibt, die ihn trägt.
- **Schutt** (`schutt.rs`): `Haufen::von` rechnet aus den fehlenden Kacheln, wie viel wovon wo liegt (mal 1,35, ein Drittel fällt nach draußen); er rutscht, bis er nirgends steiler als 31° ist, und durch Wände, die fehlen, bis
  auf den Gehweg. Nahebei hat jedes Dreieck seine eigene Seite zum Licht, Körnung und Farbe gehen über die Stücke hinweg, keine Kante ist länger als 85 cm, darauf Ziegel, Putzbrocken, Platten, Balken; weiter weg derselbe Haufen in gröberen Feldern. Für den
  Schutt draußen gibt es dieselben Teile: `Decke` und `decke`, `farbe`, `unruhe`, `brocken`, `korn`, `scholle`.
- **Nichts schwebt**: `schnitt::geerdet` nimmt Kacheln heraus, die an nichts mehr hängen, und Streifen unter 35 cm, neben denen die breiten fehlen (sonst bliebe ein Deckenrand als langer Balken stehen). `halt::absturz` sieht danach
  die fertigen Netze an, ab 46 m samt den Innenseiten der Wände, Decken und Dächer (`innenseiten`): sonst fiele heraus, was an ihnen hängt, oder man sähe durch eine Wand von hinten. Abgebrochene Wände haben überall eine
  Krone (`kronen`). Was in einem Gitter von 16 cm nichts berührt, das auf dem Boden steht, und nahe an einer fehlenden Kachel liegt, fällt heraus (Lampen, Rinnen, Gesimse). Es sind nur Bilder: Die Regeln der Kräfte bleiben,
  wie sie sind.
- **Wechsel im selben Bild**: Jedes Haus merkt sich, wo seine Dreiecke in den Netzen des Quadrats liegen (`Marke`). Ist sein eigenes Netz oben, blendet `Renderer::blank_indices` sie im selben Bild aus. Ein Nachbar, der dahinter
  bisher verdeckt war, bekommt dabei auch ein eigenes Netz (`nackt`), denn in der Stadt fehlen verdeckte Wände. Eine ganze Stadt kostet nichts.
- **Stufen**: bis 155 m das geschnittene Netz (ab 46 m Bruchkanten Stein für Stein, bis 12 Häuser mit Räumen); bis 720 m und 1 900 m gröbere Löcher aus denselben Tafeln; dahinter ein Klotz mit abgebrochener Oberkante.
  Die mittleren Stufen werden je 100-m-Quadrat neu gebaut, nicht je Kilometer. Große Teile aus einem Stoff gehen mit 16 statt 32 Bytes je Punkt hinauf (`stoffe::aufteilen`, `kurz`), aber nur ab 46 m: Ihre Muster liegen
  dann um wenige Zentimeter versetzt.
- **Innen** (`innen.rs`): Wände mit Farbe oder Tapete, Fußleisten, Böden (Dielen, Buche, Fliesen, Linoleum, Beton), Treppen, Podeste, Rampen, je Raum ein Grundlicht nach seiner Fensterfläche, abends Lampen. Räume haben eigene Stoffe
  (`RAUM`, `RAUMBRETT`, `RAUMFLIESE`, `RAUMBETON`), die `abendlicht` an ihrer Rauheit erkennt und mit der Tageszeit dunkler macht. Zu sehen bei Häusern, die offen sind oder betreten werden. Türen und Übergänge zwischen Flügeln
  schneidet `durchgang.rs` aus der Fassade; Türen, die nur der Plan kennt, sieht man bei Schuppen, Jagdhütten und Forsthäusern auch von außen, bei den übrigen erst mit den Räumen (ab 45 m): Ein Plan kostet bei großen Häusern bis zu
  7 ms. Betretene stehen in `Stand::land_betreten`: das Haus und seine Türen, die nicht zu sind, mit Winkel (`Aufbau::tueren`). Türblätter sind aus der Fassade geschnitten und drehen sich, breite Tore fahren hoch.
- **Wo Flügel aneinanderstoßen** (Kirche, Markthalle, Hof): `Innenraum` kennt von jedem Flügel den Raum zwischen Wänden, Decke und Dachschrägen. Von der Wand des einen bleibt genau das stehen, was nicht vor dem Raum des
  anderen liegt (`vor_der_wand`), an der Schräge entlang und nicht in Kacheln; was von der Fassade in einem fremden Raum stünde, fehlt (`oeffnen`). Bögen zwischen Schiffen haben ihren Umriss aus dem Plan
  (`tafeln::durchgaenge`, `schnitt::Bogen`). In hohen Räumen hängen die Lampen an langen Schnüren. Steht ein Erker bündig mit
  der Seitenwand, sind zwei Wände an einer Stelle; das Bild zeigt nur eine davon (`doppelt`).
- **Fallende Stücke und Staub** (`fallen.rs`, `Feuerbild::staub`): ein Stück hat Farbe und Kern der Wand, aus der es kommt; wo es aufschlägt, steigt Staub in der Farbe des Materials auf, höchstens 22 Wolken. Stücke
  einer Fachwerkwand bringen ihre Balken mit. Was zusammen herunterkommt (ab 1,8 m³ auf 8 × 8 m), wirft dazu eine große Wolke auf, die gut zehn Sekunden steht.
- **Feuer** (`feuer.rs`): an den zwölf nächsten brennenden Häusern Flammen, Rauchsäule, später Glut, die nachlässt. Sie stehen nie höher als das, was im selben Viertel des Hauses noch
  steht (`Schaden::hoch`); fällt es zusammen, brennt der Haufen.
- **Was vor der Wand steht** (Gerüste, Strebepfeiler, Säulen; `land_boden::beiwerk_an`), hält keinen Panzer auf: Es fällt mit einem Stück der Wand dahinter, sobald die Wanne daran kommt (`rammen.rs`). Leichte Fahrzeuge bleiben daran
  stehen. Geprüft in `--teil durchbruch`; `--spur` sagt, was im Weg steht und was die Wanne berührt.
- **Burgruinen** bleiben, wie sie waren (`ruine.rs`), bis etwas sie trifft; ihre Mauern haben Tafeln wie andere auch. Bauten, die der Krieg vor dem Spiel traf, sind beschädigte Häuser (`vorher.rs`).
- **Das Dach von innen** (`schnitt::umrisse`): Wie weit eine Dachfläche reicht, sagt die Hülle der Flächen, die das Bild von außen dort hat. Sie wird in Zehntelmillimetern und ganzen Zahlen gerechnet: Mit einer Toleranz verlor sie
  Ecken, die ein Haar neben der Kante lagen, und in vier von zehn Kirchen fehlte innen das halbe Dach. Steile Mansarden mit weitem Überstand, Flachdächer hinter ihrer Brüstung und runde Dächer haben eigene Regeln dort.
- **Licht durch Löcher**: Ein Loch in Außenwand oder Dach macht einen Raum hell wie ein Fenster seiner Größe (`Raumbild::beleuchten`, `Licht::frei`), seit dem 29.12.2026 auch eines in Decke oder Innenwand, so viel wie der Raum
  dahinter selbst bekommt. Dunkel bleiben Schutt und Balken im Raum: Sie haben die Stoffe von draußen und nehmen das Licht des Renderers, nicht das der Räume.
- **Was auf eine Decke fiel, liegt flach** (`holz_am_boden`) und endet vor Wänden und Bruchkanten. Schräg wie im Schutthaufen ragte es unten aus heilen Zimmerdecken.
- **Prüfen**: `--test landstrich --teil innenbild` (`t_innen.rs`): über jedem Raum ist Dach oder Decke, in Räumen, auf Stufen und Auffahrten wächst nichts, vor den Wänden schon, Rasen hat keine Flecken, Wohnräume sind keine Säle, nach
  Treffern ragt nichts durch heile Decken. `--was dach,bewuchs,rasen,wohnungen,decken` wählt aus, `--nur ORT/NR,…` einzelne Häuser, `--jedes N`, `--alles`, `--lang`; zum Gegenprüfen `--gras-im-haus`, `--flecken`, `--holz-schief`. `--dachplan`
  schreibt die Dachflächen eines Hauses auf.
- **Prüfen**: `--test landstrich --teil truemmerbild` (ohne Schaden bitgleich, zwei Läufe gleich, keine Fassade über einer fehlenden Kachel, keine Lücke, nichts hängt in der Luft, keine Brüche am Raster, Punkte je Stufe).
  Dazu: nichts von der Fassade in einem Raum, keine Wand vor einem Fenster, kein zugemauerter Durchgang zwischen Flügeln, kein Raum, dem eine Wand fehlt, der Schutt so hoch wie die Schicht, auf der man geht. Zum Gegenprüfen `--pixelrand`, `--schweben` und `--ohne-ausblenden`. Ansehen: `--ruinen DIR` (zwölf Hausarten in fünf Stufen), `--hausbild DIR --schau KIND --schaden 26x25`, `--landstrich-bilder DIR --truemmer [--einsturz]` (die Stadt
  ganz, zu 30 % und zu 80 % zerstört; drei Häuser, während sie fallen). `--schaden 0` zeigt ein ganzes Haus von innen mit offenen Türen, `--seiten raeume`
  jeden seiner Räume (`--raeume 0,3,12` nur diese), `--planvon ORT/NR,…` schreibt Tafeln und Räume eines Hauses auf, `--seiten 'auge:u;v;h;nach u;v;h'` den Blick von einer Stelle, `--stufe mittel|weit|fern` die gröberen Netze; `--plan` und `--tafelstand` schreiben auf, was der Aufbau sagt.

### Häuser, in die man hineingeht (25.12.2026)

`landstrich/aufbau/` (`fassade.rs`, `tafeln.rs`, `grundriss.rs`, `raeume.rs`, `moebel.rs`, `davor.rs`: Daten, ohne Physik), `game2_core/betreten.rs` (wer hineingeht, Türen), `land_boden/hohl.rs` (Körper). Der Nutzer will in
jedes Haus hineingehen können, die Grundrisse dürfen einfach sein. Alles folgt aus den Trakten eines Hauses und seinem Wurf, nichts wird abgelegt.

- **Ein Fensterplan für Bild und Körper** (`fassade.rs`): Fenster, Türen, Tore, Schaufenster und Gauben stehen an einer Stelle; das Bild und die Tafeln lesen beide dort. Die Netze aller Häuser zweier Länder sind dabei bitgleich
  geblieben (`--teil netze`).
- **Tafeln** (`tafeln.rs`): Außenwände, Innenwände, Decken, Dächer, Kamine und Stützen als Raster, dessen Linien auf den Kanten der Öffnungen liegen. `huelle` sind die ersten Tafeln von `aufbau`, ihre Kacheln haben dieselben
  Nummern.
- **Räume** (`raeume.rs`): je nach `Zweck` ein anderer Grundriss: Flur mit Treppe und Zimmern (Wohnhaus), Wohnungen links und rechts der Treppe (Stadthaus), Mittelflur (Amt, Schule, Kaserne), ein Raum bis unters Dach
  (Kirche, Theater, Markthalle), eine offene Fläche je Geschoss (Kaufhaus, Speicher), Halle mit Toren, Tenne und Boxen (Hof), Turm mit umlaufender Treppe. Innenwände meiden Fenster, auch die eines Trakts, der bündig in der Wand des anderen steht (Villen), und die Rückwand eines Ladens steht zwischen
  den Seitenfenstern. Trakte sind durch Türen verbunden, durch
  Türme geht man hindurch. Tiefe Zonen eines Hochhauses (über 7,2 m) sind Wohnungen in zwei Reihen (`grundriss::wohnung`): Zimmer an den Fenstern, dahinter Diele und Küche; in eine Küche kommt man aus der eigenen Diele, nicht vom
  Hausflur. Glasfronten teilen sich dabei an ihren Sprossen. Ein Anbau hinter einer ganzen Hauszeile hat so viele Räume, wie er braucht. Ein Erker hat die Decken des Trakts, zu dem er offen ist, auch die über dem obersten Geschoss (`bucht`). Ein Trakt, in den kein Weg führt, und ein Haus, vor dessen Türen allen ein anderes steht (zwei von fünf Ställen), bekommen eine Tür nach draußen (`Tuer::neu`); im Bild des ganzen Hauses sieht man sie
  nur bei Schuppen, Jagdhütten und Forsthäusern, bei den anderen erst, wenn jemand nah genug für die Räume ist.
- **Tore, die tiefer liegen als der Boden** (`Schraeg`): dahinter führt eine Rampe hinauf, so breit wie die Halle. Steht ein anderer Trakt in ihrer Front (der Mittelbau eines Hofs vor dem Stall), lässt sie dessen Breite
  aus, denn dort ist die Tür zwischen beiden, und die Halle geht neben ihm bis zu ihren Toren weiter (`vor_toren`). Liegt das Tor eines Bauernhauses
  im Giebel des Wohntrakts selbst, ist dahinter eine Tenne (`tenne`): ein Geschoss hoch, mit Decke, der Heuboden darüber; die Zimmer beginnen an der Wand dahinter und haben eine eigene Haustür an der Seite.
  Balkone enden an der Wand eines Trakts, der neben ihnen vorsteht, und fehlen, wo er das Feld verdeckt: Vorher ragten sie in Hochhäusern mit Quertrakten je Geschoss ein Stück in ein Zimmer. Der Bühnenturm eines Theaters
  beginnt dort, wo der Saal endet; ein Boden darunter hing als Streifen im Saal.
  Eine Tür, die ein Trakt nachträglich bekommt, führt in den Flur oder in die Küche: Läge dahinter ein Schlafzimmer oder Bad, tauscht der Raum mit der Küche (`empfang`). Beim Winzer steht das Kelterhaus neben dem Hoftrakt, nicht
  dahinter, sein Tor sieht in den freien Hof (vorher war es in rund 1 650 Höfen halb verdeckt).
- **Möbel** (`moebel.rs`): 34 Arten Kästen. Fabriken und Werkstätten haben Reihen aus Drehbänken, Pressen und Bohrwerken, Paletten daneben, Werkbänke und Regale an den Wänden, in Hallen ohne Stützen einen Laufkran unter dem Dach (er hängt an
  den Wänden und fällt mit ihnen); Klassen Bankreihen vor der Tafel, das Pult davor; Lager Hochregale; lange Flure alle paar Schritte etwas. Was hoch hängt, hält niemanden auf. Eine Front aus Loggien (Plattenbau, Hochhaus)
  liegt so tief im Zimmer, wie das Bild sie von außen zeigt: ihre Glaswand ist ein Stück wie die anderen (`LOGGIA`). Ein Stück bleibt nur stehen, wenn man danach noch von jeder Tür zu jeder anderen und in fast den ganzen Raum kommt (`geht`), eine Reihe nie vor einer Tür (`lichten`).
- **Hohl und wieder zu** (`hohl.rs`): Ein ganzes Haus ist ein Klotz. Kommt jemand zu Fuß näher als 9 m oder ein Fahrzeug in den nächsten 1,5 s an ein Haus mit Toren, werden daraus Kästen: höchstens 60 neue je Takt, der Klotz
  bleibt, bis alle da sind, dann wechselt alles in einem Takt. Sechs Sekunden nach dem Letzten ist es wieder ein Klotz, außer es steht noch etwas Bewegliches darin. Höchstens 40 zugleich, eines alle sechs Takte.
  Ein Haus, das ein Fahrzeug einrennt, bekommt keine Möbel und Treppen als Körper, sonst hielten sie es auf; Möbel fallen mit der Decke unter ihnen weg. Nach einem Treffer entstehen nur die Kästen der Tafeln neu, an denen sich
  etwas geändert hat (`Formen::gleich`).
- **Auf dem, was übrig ist** (`land_boden::oberstes`, `LandBoden::bedacht`): Fallschirmlast, Schleudersitz, Zuschauerkamera, Drohnen, abstürzende Flugzeuge und die Höhe über Grund fragen nach dem Dach oder dem, was davon noch steht, und nach dem
  Schutt. Durch ein Loch fliegt die Zuschauerkamera in die Räume und sieht dort dasselbe wie jemand zu Fuß.
- **Tore**: ein Tor nimmt sein Bild mit, wenn es aufgeht. Steht ein anderes Haus dicht davor, bleibt es zu, und das Haus bekommt eine eigene Tür.
- **Türen** (`betreten.rs`): zu sind sie Körper, in Bewegung keine (sie schieben niemanden). E öffnet und schließt, zwei Flügel zusammen; wer in der Öffnung steht, hält sie auf. Vor einem Fahrzeug im Schritttempo (unter 5 m/s)
  geht ein Tor von selbst hoch, ein schnelleres fährt es ein. Offene Blätter sind auch für die Wanne kein Hindernis (`Zerstoerung::offen_tueren`), eingefahrene und zerschossene bleiben weg.
  Zu hören sind sie wie die Werkstatttür in der Stadt, Tore tiefer und lauter (`LautArt::Haustuer`).
- **Treppen** sind Schrägen; steiler als 38° sind sie Stufen, denn eine Figur steht nur auf Flächen bis 40°. Zwischen zwei Läufen nebeneinander steht eine Wange (`aufbau::wangen`), sonst fängt sich ein Fuß
  an den Stufen daneben. An den Kanten von Schräge und Deckenloch blieb sie hängen, das ist im Controller behoben
  ([PHYSICS.md](PHYSICS.md#schräge-kanten-auf-einem-hang-spiel-2-häuser)).
- **Vor den Wänden** (`davor.rs`): Auffahrten vor Toren und Laderampen sind jetzt immer Körper (bisher nur im Bild, Räder sanken bis zu einem halben Meter ein). Liegt die Schwelle einer Tür mehr als 29 cm über dem Boden, kommt
  man über Stufen hinauf; an einer Laderampe stehen sie an einem Ende. Das Bild zeigt sie (`haeuser/tueren.rs`, `stufen`): die an Laderampen und vor Schuppen immer, die vor den übrigen Türen mit den Räumen.
- **Kamera**: in Räumen unter 3 m Höhe ist ihr Arm höchstens 1,6 m lang (`kamera::ZIMMER`).
- **Gemessen** in drei Ländern (Samen 1929, 1912, 7): 1106 Häuser aller Arten, 22 Stunden Weg der Figur, 1100 betreten, 20 061 von 20 070 Räumen erreicht, durch 1279 von 1289 Türen wieder hinaus (sonst parkt meist etwas davor).
  200 Häuser nacheinander: höchstens 40 zugleich offen, rund 8000 Kästen, danach so viele Körper wie in einem frischen Spiel. Beim Rennen durch die dichteste Stadt kosten Land und Figur je Takt 0,05 statt 0,04 ms, höchstens 2,7;
  wer gleich in einem sehr großen Haus steht (Laden eines Spielstands), zahlt es in einem Takt (15 bis 70 ms), wer hingeht, verteilt über viele.
- **Kein Inneres** haben Häuser, die offen oder voll sind (`betreten::kann`): Kran, Stadion, Parkhaus, Bahnsteigdach, Silo, Tank, Schlot, Kühlturm, Windrad, Sendemast, dazu Ruinen und Rohbauten.
- **Prüfen**: `--test landstrich --teil aufbau` (ohne Physik: durch 120 Häuser jeder Art, jeder Raum), `--teil betreten` oder einzeln `hinein|taste|hallen|zweihundert|strassen` (`t_betreten.rs`, `t_hallen.rs`; mit Physik).
  `--haus ORT/NR`, `--art KIND`, `--je N` wählen aus. Grundrisse ansehen: `--hausbild DIR --aufgeschnitten KIND,..|alle [--stock N] [--wege]`.

### Gefecht um eine Stadt: Artillerie fährt vor und schießt (26.12.2026)

`game2_core/feuerauftrag.rs` (Aufträge, Fahren, Schießen, Flugzeuge), `zerstoerung/raffer.rs` (Wochen auf einmal), `src/feuerkarte.rs` (die Karte), `militaer.rs` (die Wahl). Haubitzen beider Seiten fahren über Straßen und
Feldwege in eine Feuerstellung, schießen im hohen Bogen auf ein Gebiet, wechseln die Stellung, laden anderswo nach. Es sind Spielregeln: keine Schießverfahren, keine Tabellen; Bewohner gibt es nicht, niemand kommt zu Schaden.

**Im Spiel**
- **Gefecht um eine Stadt**: Militär → Landstrich → Standort „Gefecht um eine Stadt". Zwei Geschütze jeder Seite stehen schon im Feld und richten sofort, die übrigen fahren vor; die erste Granate schlägt nach 20 bis 25 s ein. Die eine Seite hat fünf
  selbstfahrende und bis zu zwei gezogene Haubitzen, die andere fünf selbstfahrende, jede dazu ein Flugzeug mit Bomben; alles geschieht von selbst und ohne Ende. Darunter zwei Zeilen statt des Fahrzeugs: „Die Stadt" („Noch unversehrt", „Seit Tagen
  umkämpft": 3 000 Einschläge vorher, „Seit Wochen umkämpft": 20 000) und „Startplatz" (unten). Ein Hinweis auf die Karte steht die ersten 15 s im Bild.
- **Startplatz** (`startplatz.rs`; `Wahl::start`): **Mitten in der Stadt** (Vorgabe): auf einem Gehweg mit Häusern auf beiden Seiten, ohne Schutt, nicht unter einem Baum, auch keinem gefallenen, mindestens 120 m neben den ersten Zielstellen
  (`Feuerauftrag::zielstellen`), Blick die Straße entlang; nach 90 Schuss wandert das Feuer weiter, auch dorthin. **Am Stadtrand**: auf offenem Feld ohne hohe Frucht, 80 bis 250 m vor den ersten Häusern, 150 m außerhalb der beschossenen Kreise, nichts über
  Augenhöhe in den ersten 30 m. Zeigt kein Feld genug Stadt (`GENUG`: Häuser 6 %, beschädigte 3,5 % des Bildes), beginnt man auf dem Gehweg der letzten Straße, 97 % der Häuser voraus (94, 88, wenn dort zu wenig zu sehen ist: `AUSSEN`, `STRASSE`: Häuser 24 %, ausgebrannte und eingestürzte 13 % des Bildes), Blick hinein; so ist es bei den meisten Städten. **Bei den Geschützen**:
  am Ende der eigenen Reihe, die Stadt ist einige Kilometer weit weg.
  Gemessen wird das Bild selbst (`schau`): 62° hoch, 16:9, Spalte für Spalte vom Auge in die Ferne, was näher steht, verdeckt, was dahinter ist; gezählt wird, wie viel davon heile, löchrige und zerstörte Häuser füllen. Zerstörte zählen sechsfach, gegen die Sonne
  zählt ein Blick weniger, ein Hang etwas mehr. Die Höhen kommen aus Quadraten (`Umsicht`: Boden, Feldfrucht, Dächer oder was davon steht, Kronen): alle Plätze grob, die besten 200 fein, das Ergebnis mit den Höhen des Landes selbst (`genau_an`). Das kostet
  0,1 bis 0,5 s auf allen Kernen und gibt auf einem Kern denselben Platz. Beschädigte Häuser zählen mehr, darum kann der Platz nach Wochen ein anderer sein als vorher. Gibt es keinen, steht man bei den Geschützen.
  Der Ladeschirm bleibt, bis die beschädigten Häuser im Umkreis von 140 m im Bild stehen (`Szene::stadt_steht`; was weiter weg ist, kommt beim Spielen nach; gemessen 3 bis 20 s), höchstens 60 s wie sonst auch; die Zeit im Spiel läuft solange nicht. Sonst sähe man zuerst heile Häuser, die
  eins nach dem anderen zerfallen.
- **Feuer anfordern**: M (im Landstrich, außerhalb des Übungsplatzes; dort zweimal M) öffnet die Landkarte, der Mauszeiger ist frei. Klick auf eine Stelle, dann „Wenig" (2 Geschütze, 12 Schuss, 120 m) oder „Viel" (bis 6, 72 Schuss,
  280 m), auch mit 1 und 2; Rechtsklick nimmt das Ziel weg. N nimmt die nächste Stadt, noch einmal die danach: So geht es auch im Flug, wo der Zeiger beim Steuern bleibt. Geschütze der eigenen Seite, die von ihrem Platz aus
  hinreichen, schießen sofort; die anderen kommen 1 bis 3 km hinter dem Feld auf die Straße, nie vor den Augen des Spielers, und fahren vor. Der Funk sagt, wenn sie losfahren, wenn die erste Salve fliegt, wenn alles verschossen ist.
  Laufende Aufträge stehen als rote Ringe auf der Karte, mit dem, was die Geschütze gerade tun. Geht es nicht, steht da warum.

**Regeln**
- **Stellung**: ein ebenes, freies Feld 2,5 bis 4,3 km vor dem Ziel auf der eigenen Seite, nicht in einem Ort, nicht in Mais, Sonnenblumen, Raps oder Roggen (nur wenn sonst nichts zu finden ist), nie in Wein, Hopfen, Obst, bis zu sieben Plätze mit 48 m Abstand, ein Nebenweg 16 bis 190 m dahinter. Gesucht wird mit Würfen aus der Nummer des Auftrags,
  im Spiel mit einem kleinen Vorrat je Takt (`ARBEIT`); ein Feld, zu dem der Weg weit außen herum führt, zählt erst, wenn sich kein näheres findet (`UMWEG`). Nach Bäumen auf dem Weg fragt jeder Schritt nur 20 m weit: `Landstrich::staemme` rechnet einen Kasten jedes Mal neu, ein ganzer Weg auf einmal kostete
  25 bis 40 ms.
- **Weg** (`Netz`): die Straßen im Umkreis von 7 km als `panzer_ki::Strassen`, dazu, was eine Straße teurer macht (`Strassen::verteuern`): Feldwege etwas, Schutt und Krater viel (`belag` liest `Auflage`, wenn sich dort etwas ändert,
  zwölf Straßen je Viertelsekunde). Darum fahren sie um verschüttete Straßen herum. Autobahnen und Waldwege nimmt niemand.
- **Fahren** (`Dienst::fahren`): Kurven, Abstand in der Kolonne, langsam über Brücken und Feld, um den Spieler zu Fuß herum. Wer feststeckt, setzt zurück, nimmt dann eine andere Straße; hilft auch das nicht und der Spieler ist über 350 m weg, wird er weitergesetzt.
- **Schießen**: 14 bis 20 Schuss je Stellung, die erste Salve gemeinsam. Gerichtet wird höchstens so steil, wie der eigene Turm es zulässt (`Panzer::bogen` fragt jetzt `Bauart::frei`; vorher blieben drei der sechs Arten
  ewig beim Richten). Alle zielen auf dieselben drei Stellen im Gebiet und nach 90 Schuss auf andere, wo am meisten steht; die Streuung wächst mit der Entfernung. Was die Artillerie trifft,
  weckt keine geparkten Mannschaften (`Artillerie::schiesst`).
- **Flugzeuge** (`Bomber`): im Flug wie die Zieldarstellung (`werfer::Zielflug`), vier freifallende Bomben je Überflug, jedes Mal eine andere Linie; aufmunitioniert wird beim Wenden. Sie starten und landen nicht, zerstörte Bahnen
  stören sie deshalb nicht.
- **Wochen auf einmal** (`raffen`): Das Land wird in Quadrate von 128 m geteilt, jedes rechnet seine Einschläge für sich auf einem Kern, jeder bis zur Ruhe; dann werden die Quadrate zusammengelegt (je Kachel das Schlimmere, Schutt
  addiert), und was zwei Quadrate trafen, wird noch einmal auf Halt geprüft. Danach fallen Bäume, Mauern, Zäune, Laternen, entstehen Krater, brennen Autos aus (`Spiel::umkaempft`). Was brannte, ist aus.
- **Ohne Auftrag** tut nichts davon etwas (`Artillerie::ruht`). Neu auch ohne Auftrag: Eine Explosion weit weg von allen fällt jetzt auch die Bäume dort und trifft die Autos (vorher nur, wo gerade Boden gebaut war), und das Bild
  bekommt jeden gefallenen Baum mindestens 8 s lang gesagt, auch wenn es mehr als 400 sind.
- **Zahlen** (vier Länder, der Rechner war nebenbei belegt; je Takt der schnellste von bis zu vier gleichen Läufen): 24 Städte mit je fünf Haubitzen, 12 Minuten: 265-mal in Stellung, viermal weitergesetzt, 3 384 von 3 384 Einschlägen
  im Gebiet, die erste Granate meist nach 150 bis 230 s, einmal nach 529 s. 218 von 224 Stadtseiten haben Platz für vier Geschütze. Gefecht beider Seiten: 484 bis 527 Einschläge in 14 Minuten; ein Takt mit allem kostet
  0,6 bis 0,7 ms im Mittel, 1,8 ms bei 99 %, 2,9 ms bei 99,9 %, der längste 4,7 bis 6,6 ms (die erste Granate in einer Kirche; ein Bodenstück, das hereinkommt). 20 000 Einschläge vorher: 3,5 bis 7,5 s, 3 bis 4 MB, von 2 323 Häusern
  sind dann 175 fast heil, 315 durchlöchert, 1 375 ausgebrannt, 220 Stümpfe. Zwei Stunden Gefecht danach: der Prozess wächst von 919 auf 931 MB, ein Takt kostet am Ende so viel wie am Anfang.
- **Bilder** (1929, die dichte Stadt nach 20 000 Einschlägen, 204 Fahrzeuge; zwei andere Läufe teilten sich Rechner und Karte, darum nur als Anhalt): ohne Gefecht 30,4 ms je Bild samt Schritt im Median, im Gefecht 35,2 ms, bei 99 % 64 und
  189 ms, das längste 95 und 322 ms. Das Ziel „kein Bild über 25 ms" ist damit nicht gezeigt; es braucht eine Messung auf freiem Rechner. In den längsten Bildern wartet das Spiel vor allem auf die Karte (200 bis 250 ms, während die eigene
  Zeit der Karte höchstens 73 ms war) und setzt Fahrzeuge (bis 103 ms). Karte 10,9 und 11,5 ms im Median. Der Schritt: 5,3 und 6,9 ms im Mittel, in einem früheren Lauf 6,35 und 6,56 ms. Speicher der Karte 4 660 und 4 679 MB.
- **Prüfen**: `--test landstrich --teil feuerauftrag` oder einzeln `stellungen|vorfahren|raffer|anfordern|startplatz|stadtgefecht` (`t_feuerauftrag.rs`; `--spur` schreibt mit, wo jeder fährt, `--stadt N` nur eine Stadt, `--uhren` woraus die längsten Takte bestehen, `--laeufe N` je Takt der schnellste von N gleichen Läufen), im Fenster `tests/munster/gefecht.uis`.
  Bilder: `--landstrich-bilder DIR --landstrich 1929 --nur gefecht_start|gefecht_stufen|gefecht_stunde|gefecht_messen` (`t_gefecht_bilder.rs`): dieselben Orte vor dem Gefecht und nach 200, 2 000, 20 000 Einschlägen, eine Stunde Gefecht, was Takt und Bild kosten. `gefecht_start` zeigt den ersten Blick von jedem Startplatz; `--stand heil|tage|wochen` lädt nur diesen Stand.

### Schutt und Krater im Bild (26.12.2026)

Der Nutzer: überall Schutt, der sich wie echter Schutt um das Haus legt, und Löcher auch in Beton, in die man hineinfahren kann. Alles hier folgt aus der Schicht der Regeln (`Auflage`, `kraters`); das Bild rechnet keine eigene Höhe.

- **Der Weg** (`bild_land/erde.rs`): Das Spiel gibt `Zerstoerung::boden_bild()` heraus, `Erdwerk` macht daraus im Hintergrund einen `Stand` (Höhe, Art, Krater, eine Nummer je Kachel). Gelände, Karte, Schuttnetz und Straßenlöcher
  lesen denselben `Stand`, deshalb wechseln sie zusammen. Zwischen zwei Kratern bleibt keine Wand von einem Meter stehen (`SPITZE`). Im Krater geht das Gelände selbst hinunter; unter Schutt bleibt es, wo es war, darauf liegt das Netz.
  Schaden kennen nur die drei feinsten Stufen des Geländes (bis 500 m); Geändertes fragt es dort in Portionen neu, das Nächste zuerst (`HOEHEN`, einige Millisekunden je Bild). Die Karte erfährt jede Änderung einmal, Fernes
  einmal je Sekunde. So kostet das Heranfliegen an eine zerstörte Stadt nichts extra: Was nah wird, steht schon auf der Karte, und das Gelände liest es, wenn sein Fenster dort ankommt.
- **Schutt** (`schuttnetz.rs`): je 32 m ein Netz über der Schicht, bis 74 m im halben Meter, bis 215 m im Meter, dahinter grob, ab 540 m nur noch die Karte. Die Punkte sitzen neben dem Raster, die Oberfläche ist unruhig und
  geht am Rand unter den Boden: kein gerader Rand. Darauf bis 86 m einzelne Stücke, höchstens 6 000: Ziegel, Mauerstücke, Platten, Balken, Eisen, Asphaltschollen, Pflastersteine, Erdklumpen, je nachdem, was dort fiel; Kleines
  nur bis 48 m. Stoffe und Stücke sind dieselben wie in den Häusern (`haeuser/schutt.rs`): Drinnen und was aus den Lücken quillt, gehört dem Haus, draußen liegt dieses Netz.
- **Staub und Auswurf**: vier Dichten, deren Grenzen Höhenlinien sind, nicht Rasterzellen (`schleier`). Der Auswurf trägt Klumpen und Relief der Kratererde am selben Ort; nahe am Auge liegt er auch auf Wiesen und Feldern.
  Bis 11 m rechnet er im Viertelmeter, aber nur, wo etwas anfängt oder aufhört; wo Schotter und Erde aufeinandertreffen, fransen die Dreiecke des Netzes aus (`dreiecke`), ebenso der Rand befestigter Höfe (`hof`). Steile Dreiecke haben ihr Bild von der Seite (`schuttstoffe::seite`), sonst stünden dort lange Streifen.
- **Kein Rand geht verloren**: Das Spiel behält 24 000 Krater (`schutt::KRATER`), und wenn es mehr werden, gehen von den 2 000 ältesten die kleinsten zuerst; das Bild nimmt nur, was nah ist (`erde.rs` `Korb`, nach Quadraten).
- **Löcher in Belägen** (`krater_land.rs`): Dreiecke von Straßen und befestigten Höfen über einem Krater fallen im selben Bild heraus (`Renderer::blank_indices`), ein Flicken je Achtelkilometer bringt den Rest zurück, geschnitten an
  einer gebrochenen Linie. An ihr steht die Bruchkante mit ihren Schichten: Asphalt auf Schotter, Pflaster in Sand, Beton mit Eisen, Platten, darunter ein Streifen Erde bis in die Kraterwand. Markierungen und Bordsteine enden
  dort. Auch auf Startbahnen und Höfen des Landes. Grobe und feine Dreiecke eines Flickens haben an gemeinsamen Kanten dieselben Ecken (`mit_nachbarn`): keine Haarrisse.
  Jenseits von 230 m geht der Schnitt in halben Metern, die Bruchkante ist dort eine Fläche (`GROB`); Kanten und Erde haben 16 Byte je Ecke (`kaputt::kompakt`), sonst reichte eine Karte mit 8 GB nach 20 000 Einschlägen nicht.
  Ein Straßennetz verliert Dreiecke nur paarweise; was nicht beieinander liegt, bekommt schon beim Bauen einen leeren Partner (`paarweise`).
- **Was dort stand**: In drei Handbreit Schutt oder einem Loch liegen Zäune, Lampen, Schilder, Bänke; mitten in einem Loch ist nichts mehr da, auch keine Container, Stapel, Buden (`schaden::im_loch`, Körper und Bild). Bäume
  verlieren die Krone (`stuempfe.rs`). Autos tief im Schutt sind begraben. Becken, Masten und Türme bleiben.
- **Bäume, die Beschuss abbekamen** (`stuempfe.rs`): Alles, was nicht mehr heil ist, steht dort und sonst nirgends, in Feldern von 64 m. Versengte sind dasselbe Modell in Braun, Kahle haben eigene Modelle mit Ästen und dürren Zweigen
  (`KahlHoch`, `KahlBreit`, `KahlKlein`; Nadelbäume `TotNadel`), Stämme die Rinde ihrer Art und Splitter am Bruch. Kahle und Versengte haben ihr Bild für die Ferne wie jeder Baum (einzelne bis 5 km), Stämme sieht man bis
  420 m. Waldstücke, von denen zwei Fünftel der Bäume kein Laub mehr haben, wechseln den Ton (`Waldung::ton`): Ein beschossener Wald ist auch aus 2 km braun. Die drei Modelle kosten 9 MB; ohne Schaden bleibt alles nach
  einem Vergleich stehen. Einen Teil eines Bauplans aus `FAMILIE` darf man nicht ungleich strecken: Welcher Stoff es ist, sagt die Länge der Normalen, und halbe Stämme waren aus blauem Blech.
- **Aus der Ferne**: Die Karte des Bodens malt Schutt, Staub, Auswurf, Kratergrund und statt der Dächer Ruinen (`karte/truemmer.rs`); das Fernnetz eines Quadratkilometers wird nach zwölf neuen Ruinen oder 20 s neu gebaut, höchstens
  eines je Sekunde (`umbau.rs`). Auf der Landkarte (M) und der kleinen Karte sind zerstörte Viertel dunkel. Damit man eine umkämpfte Stadt aus 3 km erkennt und 30 % anders aussehen als 80 %: Ausgebrannte sind innen schwarz, zwei von dreien
  haben rußige Wände (`feuer::russig`, Spalte 7 der Palette), alles ohne Dach staubige; im Fernnetz haben Ruinen gezackte Mauern und einen hellen Kranz Schutt, auf der Karte liegt heller Staub 13 m weit. Bäume dicht an Ausgebranntem und
  Eingestürztem haben keine Krone mehr (`LandBoden::sengen`, auch für die Körper).
- **Rauch** steht bis 10,5 km: höchstens zwölf Säulen, die mit der Entfernung auseinanderrücken; jede steht dann für die Brände um sie herum und ist entsprechend größer. Ab 700 m besteht sie aus bis zu fünf Stücken übereinander, jedes
  beginnt, wo der Rauch des unteren nach seinem halben Leben ist (`nebel::zieht`), größer, grauer, dünner (`haeuser/feuer.rs`). Ein einziges großes `Effect::Pyre` wird breit, aber kaum höher, und sah aus wie ein Ballen.
- **Ohne Schaden** kehrt alles nach einem Vergleich um. Nur die Stoffe des Schutts liegen immer auf der Karte: Erst beim ersten Treffer geladen, hielten sie das Bild eine Sekunde auf.
- **Ein getroffenes Haus** verschwindet aus dem Netz seines Quadrats. Weil dieses ferne Schatten wirft, ging die Szene danach über alle 830 000 Instanzen (50 ms); jetzt meldet `herausnehmen` die eine Instanz des Netzes als geändert, dann sieht sie nur diese an.
- **Gemessen** (RTX 2070 SUPER, 1280 × 720, Startwert 1912; andere Programme liefen mit; Millisekunden vor der Karte: Median, 99 %, längstes Bild): ein Gang über heile Straßen 4,0, 7,7, 9,1, durch die Trümmer (die Hälfte der Häuser im Umkreis
  von 300 m) 4,1, 8,9, 11,2; still 4,0, 5,9, 6,3, unter Beschuss 7,9, 16,2, 31,7 (3 von 1 200 Bildern über 25 ms, in jedem ein anderer Abschnitt, der sonst 1 ms braucht; in einem früheren Lauf keines). Vorher waren es still 10,6, 71,2, 98,4 und unter
  Beschuss 13,4, 69,3, 130,9. Den Unterschied machen Fahrzeuge, die stehen (`bild_panzer::Eins::steht_da` lässt sie, wo sie sind; sonst kostete jedes Teil jedes geparkten Panzers in jedem Bild 5 bis 6 ms, wie weit weg er auch stand), und das Gelände, das
  beschossenen Boden in Portionen neu fragt. Grafikkarte über der Stadt 8,1 bis 8,9 ms aus 300 m, 6,6 bis 7,0 ms aus 800 m, 4,7 bis 4,9 ms aus 3 km. Offen: Im schnellen Flug
  über eine Stadt mit 2 200 Ruinen bleiben einzelne lange Bilder (100 m/s: 13,9, 27,0, 40,3, 30 von 1 800 über 25 ms; 230 m/s: 13,1, 29,4, 49,8, 57 von 1 800; über der heilen Stadt mit 100 m/s 6,1, 14,6, 33,3, eines).
- **Speicher**: Ohne Schaden 21 MB mehr Texturen. Beim Gang durch Trümmer bleibt das Netzbecken bei 1,9 GB, im schnellen Flug (100 und 230 m/s) über eine Stadt mit 2 200 Ruinen wächst es einmal um ein Achtel auf 2,1 GB, die Karte hat dann 5,0 GB belegt.
  Bilder mit `--landstrich-bilder` laden alles auf einmal; auch dort wächst ein volles Becken jetzt um ein Achtel (`bild_land::raum`), statt sich auf 3,7 GB zu verdoppeln.
- **Rauschen**: `aufbau::rauschen` war nördlich von z = -10 650 falsch, Krater waren dort Quadrate; das prüft jetzt `schutt` im ganzen Land.
- **Prüfen**: `--test landstrich --teil schutt` (sucht sich seine Orte in jedem Land, `--boden-samen 4`: Krater rund im ganzen Land; das Netz liegt auf dem Boden der Körper; um die Krater schaut kein bloßes Gelände durch; keine Straße hängt über einem Loch; Karte und Fernnetz zeigen die Ruinen; Geländewagen und Panzer kommen über
  Schuttkegel und durch Krater). Ansehen: `--hausbild DIR --beschuss 0.5,200` (Anteil der Häuser, Umkreis) oder `--beschuss beton|autobahn|landstrasse|acker|wiese` (fünf Krater in einer Reihe), im Spiel
  `--landstrich-bilder DIR --truemmer` (`--brennt 60`: eine Minute nach dem Beschuss, es brennt noch; `--zeiten abend,nacht`: dieselben Bilder auch dann), mit `--salve` die Zeit jedes Bildes und was darin die längste brauchte (`--phasen Gang,Kamera,Jet,Ruhe,Beschuss,danach,Truemmergang,Truemmerkamera,Truemmerjet`: diese Abschnitte, `--weit`, `--anteil`: wie weit und wie sehr zerstört);
  `--nur gefecht_stufen --stufen 3000,20000` (dazu Bäume neben den Ruinen; `--ohne-splitter`: wie es ohne ihren Schaden aussah), `--nur gefecht_wald` ein Wald vor und nach 90 Granaten aus 2 000, 1 100, 300, 60 m und von innen;
  `--teil schweben` (`t_schweben.rs`): 160 beschädigte Häuser einer Stadt nach 20 000 Einschlägen in allen fünf Stufen, gezählt werden Stücke ohne Verbindung zum Boden, Leisten, die mit einem Ende mehr als 2,5 m ins Leere ragen, und Blicke, die eine Fläche von hinten treffen
  (`--ohne-innenseiten`: wie es vorher war; `--nur 33/325 --spur` oder `--enden`). Damit nichts ragt: Eine Fläche, die weit über die Tafel an ihrer Mitte hinausreicht (Rinne, Gesims), wird dort zerschnitten, und jedes Stück gehört zu dem,
  woran es liegt (`schnitt::aufteilen`); Balken unter einem Boden gehen mit ihm. Gleiche Ecken eines beschädigten Hauses sind eine (`zellen::schweissen`, ein Sechstel weniger Punkte auf der Karte). `--teil reste` (`t_reste.rs`): kein Bau ist nach zwei Treffern im Inneren heil, auch keine Ruine und kein Rohbau; kein Ding, kein Zaunstück steht heil neben einem Einschlag;
  kein Loch ohne seinen Krater; der Zustand vor dem Spiel und die Wochen Beschuss sind zweimal gleich.
  `--teil schutt --karte-bild DIR` malt die Landkarte (M) mit einer zerstörten Stadt; `--ohne-schutt` lässt den Schaden am Boden weg, zum Messen.

### Stehengelassene Fahrzeuge und was sonst nachgibt (24.12.2026)

Das Land ist geräumt; in keinem Auto sitzt jemand. `game2_core/autos.rs` (Spiel), `bild_land/autos/` (Bild), `content/fahrzeuge/ziv_*.jfs` (Modelle).

- **59 Arten** (`Wagenart`), davon hier die 23 der Straße: Kleinwagen, Kompakter, Limousine, Kombi, Geländewagen, Van, Hochdachkombi, Sportwagen, Oldtimer, Taxi, Streifenwagen (ohne Hoheitszeichen), Pickup, Lieferwagen, Kastenwagen,
  Pritsche; dazu Koffer-Lastwagen, Stadtbus, Reisebus, Schlepper, Bagger, Motorrad, Wohnwagen, Ackerwagen. Erfunden, ohne Marken; auf den Schildern stehen Zeichen, die es nirgends gibt.
- **Die ersten fünfzehn** sind je eine Tabelle, aus der `ziv_wagen.jfs` alles baut (`content/fahrzeuge/FAHRZEUG.md`, „Zivile Wagen“): Bleche mit Fugen und Sicken, Lampen mit Topf, Linse und Glas, Räder mit
  Profil und Bremse, ein Innenraum für den Blick des Fahrers, Achsen und Motor. Fünf Stufen (nah 26 000 bis 33 500 Dreiecke, dann 4 000, 1 000, 500, 90) und das ausgebrannte Wrack in zweien. Türen, Haube,
  Klappe, Räder, Lenkrad, Zeiger und Lampen sind eigene Teile; was man zum Fahren wissen muss, gibt `Wagenart::texte()`. Die übrigen Arten stehen im nächsten Abschnitt.
- **Farben** (`autos/stoffe.rs`): vierzehn Lacke, je gepflegt oder verwittert (Staub über dem Schweller, matter Lack, kleine Rostblasen unten, Kratzer). Sieben von zehn sind silbern, grau, schwarz oder weiß, drei
  von zehn verwittert (auf den Dörfern vier), Kastenwagen meist weiß. Alles Kleine (Felgen, Uhren, Waben, Lampen, Schilder) teilt sich ein Bild (`tafel.rs`). Gebacken wird mit der Munster-Welt
  (`modelle_munster.txt`, Namen `zivil_*`); fehlen sie dort, stehen die alten einfachen Modelle da. `--zivil ORDNER`: Modelle von woanders.
- **Wo welche stehen**: `autos::von_ding` macht aus `Ding` Art und Farbe (in Städten andere als in Dörfern), gleich für Körper und Bild. Große Fahrzeuge stellt `landstrich/abgestellt.rs` als letzten Schritt
  dazu, mit eigenem Würfel, ohne an den Orten etwas zu ändern: Lastwagen mit dem Heck an Hallen und Lagern, Reisebusse vor Bahnhof, Hotel, Stadion, Stadtbusse an Haltestellen breiter Straßen, Anhänger hinter
  Schleppern, Bagger neben Baukränen und auf dem **Standstreifen der Autobahnen**, was nicht weiterkam (`ist_streifen`: jede Gruppe ein Ort für sich). Rastplätze gibt es im Land nicht.
- **Zustand** (`Delle`): 6 × 16 Felder mit der Höhe des Blechs, wohin es mitging, bis zu 6 Stöße, Reifen, Scheiben, Brand. Das rechnet das Spiel, auf jedem Rechner gleich. Das Bild leitet die Form daraus ab
  (`knautsch.rs`: Dach und Falten, Türen gehen auf, die Haube wölbt sich, Krümel und Teile liegen) und verformt je Bild höchstens einen nahen Wagen (im Mittel 2,5 ms). Alle 59 Arten zusammen: 94 MB
  Netze und 57 MB Bilder auf der Karte, 123 MB zum Verformen im Hauptspeicher (gepackt, `packen.rs`; die ersten 23 allein: 27, 34 und 67 MB); im vollsten Stadtkern kosten die Autos 0,2 bis 0,35 ms der Grafikkarte bei 1920 × 1080 (`--nur autos_kosten`: mit und ohne im selben Lauf).
- **Darüberfahren**: Ketten ab 18 t (`autos::walzt`) drücken nieder, was unter Bug, Kette und Wanne liegt; dabei hebt es den Bug, und jeder gestauchte Kubikmeter kostet Fahrt (`Stell`, `Mass::kostet`,
  probieren mit `--test autos --stell ..`). Ein Leopard behält quer über einen Kleinwagen bei 40 km/h 58 %, über einen Kastenwagen 44 %; aus dem Stand klettert er langsam. Busse und Lastwagen schiebt er nur.
  Räder schieben und beulen; ein Wolf bleibt hängen. Der Rest unter 0,56 m (`FLACH`) ist Boden, auch für Räder. Vor einer Wand steigt niemand auf: Wer mindestens dreimal so schwer ist und auf dem Wagen
  steht, drückt ihn langsam platt (`quetschen`), der Wagen selbst richtet sich wieder auf. Den Kasten eines Autos übergeht eine Kette nur, solange solche Autos in der Nähe sind (`Panzer::ueber_autos`): Bahnen
  und Züge in Gerbersheim halten sie auf wie zuvor.
- **Beschuss**: Kugeln nehmen Scheiben, eine Sprengung reicht nach ihrer Ladung, ein Treffer zündet an; nach einer Viertelminute ist der Wagen schwarz (`Autos::beschuss`, `kugel`).
- **Zäune, Mauern, Laternen, Schilder** geben in Stücken von etwa 4 m nach (`land_boden::stuecke`), nach Energie: v' = √(v² − 2E/m), die Werte stehen in `zaun_haelt` und `ding_haelt`. Gartenmauern hält nur auf,
  was unter 20 t wiegt. Laternen und Schilder kippen in Fahrtrichtung, an parkenden Autos und Häusern vorbei, so wenig zur Seite wie nötig (`LandBoden::fallrichtung`). Über Haufen aus Sand und Mist fährt man
  hinweg: Ihr Körper ist rund und ein wenig flacher als das Bild.
- **Leitplanken** (`landstrich/wege/geraet.rs`, eine Antwort für Bild und Spiel): Sie halten Leichtes (330 kJ quer dazu) und geben Schwerem in Stücken von 4 m nach. Was sonst an Landstraßen steht (Pfosten,
  Zeichen, Tafeln, Ampeln), liegt, wo jemand neben der Fahrbahn fuhr (`land_boden::Rand`: gefahrene Meter); es kostet keine Fahrt. Die Zelle von `feines.rs` wird dann neu gebaut.
- **Dinge der Flur** (`landstrich/flurdinge.rs`, wieder eine Antwort für Bild und Spiel): Weidezaun 2,5 kJ je Stück, Tor 9, Hochsitz 16, Ballen 22 (`flur_haelt`). Umgelegt oder platt zeichnet sie
  `wald/kleines.rs`.
- **Bild und Ton**: Glaskrümel, Staub, Flammen und Rauch (`bild_autowolken.rs`), eigene Klänge für Blech und Glas, der Blick nickt beim Aufprall einmal (`Panzer::anstoss`).
- **Prüfen**: `--test autos` (Ebene, ohne Land; am Modell: `--teil fahren`: aus dem Auge des Fahrers kein Loch, `--teil felgen`: nichts steht vor einer Felge), `--test landstrich --teil autos`; Bilder `--autos-bilder ORDNER [--nur bogen,film,wracks,stufen] [--art kompakt,..]` (kleine Bank, ohne Welt) und
  `--landstrich-bilder ORDNER --nur autos_strasse,autos_film_0,autos_zaun_mauer,..` (`t_autoland.rs`).

### Boote, Lastwagen, Maschinen, Bahn (25.12.2026)

Dieselbe Bauweise wie bei den Autos (`content/fahrzeuge/FAHRZEUG.md`, „Lastwagen, Busse, Maschinen, Boote, Bahn“): fünf Stufen, ausgebranntes Wrack, Gelenke, Tabellen zum Fahren.

- **Straße**: Koffer, Kühl-, Tank-, Müllwagen, Kipper, Fahrmischer, Sattelzug, Feuerwehr, Rettungswagen (weißes Kreuz auf Grün, sonst ohne Zeichen), Autokran, Stadt- und Reisebus mit Sitzen und Fahrerplatz, Wohnmobil,
  Wohnwagen, Anhänger, Motorrad, Fahrräder im Ständer
  (sie stehen im Parkstreifen statt quer über den Gehweg). **Arbeit**: Gabelstapler, Bagger auf Ketten und Rädern, Radlader, Raupe, Walze, Schlepper, Mähdrescher, Ladewagen, Pflug, Egge, Container, Mulde.
  **Wasser**: Ruder-, Motor-, Segel-, Kajütboot, Ausflugsschiff, Fischkutter, Hausboot, Frachtkahn, Fähre. **Schiene**: Rangierlok, gedeckter, offener, Kessel- und Flachwagen.
- **Rumpf**: Lack mit Planken- und Plattenstößen, Wasserpass, Algen auf Höhe des Wassers, Unterwasserfarbe; Kiel, Scheuerleiste, Fender, Klampen, Reling, Steuer, Ruder, Motor, Plane. Boote schaukeln leicht auf ihrer
  Stelle (`taue.rs` spannt die Taue zum Poller in jedem Bild neu).
- **Wo Boote liegen** (`landstrich/boote.rs`): an Kais mit 16 bis 50 cm Spalt für die Fender, an Stegen, an Bojen; mit Wasser unter dem Kiel, nicht im Schilf, nicht ineinander. Seen ab 70 m Halbmesser haben an Wegen
  Bootsstege (`OrtArt::Einzel`, „Bootssteg“), Flüsse ab 29 m Breite Frachtkähne. In den Ländern 1929, 4 und 9 liegen 1 050 bis 1 380 Boote; vorher waren es 416 (Land 1929).
  Segelboote liegen an Seen und an Flüssen über 60 m Breite; an jedem See ab 120 m Halbmesser gibt es Stege, je rund 2 600 m Ufer einen, auch wo der nächste Weg weit ist.
- **Wo Fahrzeuge stehen** (`landstrich/abgestellt.rs`): Löschfahrzeuge vor der Feuerwehr, Rettungswagen vor dem Krankenhaus, Tankwagen an Tankstellen, Lader in Sägewerken und Steinbrüchen, Geräte an Scheunen, Sattelzüge an
  Hallen, Wohnmobile auf Campingplätzen, die Lok an einem Ende ihrer Wagen. Am Schluss rückt `aufraeumen` beiseite oder nimmt weg, was ineinander, in einem Haus oder im Wasser stünde (Land 1929: vorher 772 und 143
  Fälle, jetzt keiner), dazu Gartenmöbel, Paletten und Fässer in Containern, Mulden und unter Kränen (995), Fahrzeuge in Baumstämmen (627), in Hecken und Zäunen (374)
  und mit einer Ecke oder der Schaufel in einer Wand (71). Bagger und zweite Maschinen eines Krans stehen nur auf festem Grund,
  nicht im Garten daneben; Autokran, Walze, Raupe auch auf den Höfen großer Hallen und Lager.
- **Baukran, Betonmischer**: `bild_land/haeuser/baugeraet.rs` (Turm mit Fundament, Leiter, Kabine, Laufkatze, Ballast).
- **Prüfen**: `--test landstrich --teil regeln` zählt Boote und Fahrzeuge an falscher Stelle (`boote::pruefen`, `abgestellt::pruefen`), `--teil autos`, dass alle 59 Arten vorkommen, Boote schwimmen und der Rest trocken steht;
  `--test autos --teil fahren` liest die Tabellen von 37 Fahrzeugen. Bilder: `--landstrich-bilder ORDNER --nur gleis_0,see_0_nah,baustelle_0,rohbau_0,yard_0,steht_NAME_0,..`.
- **Offen**: Boote und Lok kann man noch nicht fahren (ihre Maße liegen bereit).

### In jedes Auto einsteigen und losfahren (25.12.2026)

37 der 59 Arten haben einen Fahrerplatz (`Wagenart::texte()`). Wer neben einem davon steht, sieht denselben Hinweis wie bei den Militärfahrzeugen („In den Kombi steigen“, E) und fährt los.
`game2_core/gefahren.rs` (Regeln, Fahren), `auflieger.rs`, `bild_land/autos/fahren.rs` (Bild), `land_fahren`-Prüfungen in `t_land_fahren.rs`.

- **Ein Wagen, zwei Zustände.** Abgestellt ist er ein Eintrag in `Autos::wagen` und kostet je Takt nichts. Beim Einsteigen kommt an genau dieser Stelle ein `Panzer` ans **Ende** von `Gefecht::panzer`
  (`Art::Zivil(Wagenart)`, Nummern nach `Art::ZAHL`; `Art::ALLE` kennt sie nicht, `Bauart::mit_zivilen` schon), mit derselben Farbe und denselben Dellen. Der Eintrag bleibt und zeigt, wie er steht
  (`Wagen::haltung`: Räder, Lenkung, Türen, Lampen). Steht er nach dem Aussteigen 360 Takte still, ist er wieder nur ein Eintrag, an seinem neuen Platz, auch nach Wegfliegen und Wiederkommen.
- **Türen**: Eine Fahrertür muss frei sein, sonst die andere Seite, am Bus vorn, am Motorrad links; ist alles zugestellt, sagt es das Spiel. Heraus kommt man, wo Platz ist, ins Wasser nur, wenn sonst nichts bleibt.
  Eine Maschine, die in Paletten oder an einer Wand steht, bekommt erst eine kleinere Hülle (`eng`), bis sie frei ist, statt herausgeworfen zu werden.
- **Fahren** auf dem Fahrwerk der Militärfahrzeuge (`fahrwerk.rs`: Federn je Rad, Bordstein, Gelände) mit eigenem Antrieb (`zivil_tick`): Gänge mit Schaltpause, Zug bis zur Leistung, Luft, Motorbremse,
  Haftung und Rollwiderstand je Untergrund (`Untergrund`: Asphalt, Pflaster, Kopfstein, Kies, Erde, Acker, Wiese, Wald; nass bei Gewitter). Werte je Art in `fahrart`. Bergauf zieht der erste Gang nach, damit
  auch ein Sattelzug 12 % schafft; weicher Boden hält nie mehr zurück, als die Räder dort nach der Steigung noch ziehen (das Schwerste kriecht, bleibt aber nicht liegen); im Stand hält die Bremse auf der Steigung.
- **Der Sattelzug** hat einen Auflieger mit eigenem Körper am Drehzapfen (`auflieger.rs`: sechs Räder, bremst mit, drückt am Hang mit einem Teil des Gases nach, sonst zöge die Zugmaschine ihn auf nasser Wiese nicht); abgestellt merkt sich der Eintrag, wie er stand. **Das Motorrad** legt sich in die Kurve,
  steht auf dem Ständer mit eingeschlagener Gabel und kippt nicht um (`zivil_aufrecht`). Gabelstapler und Mähdrescher lenken hinten, der Radlader im Knick, Bagger und Raupe mit den Ketten.
- **Kein Rad steigt höher als seine Nabe**: Ein ziviles Rad tastet nur bis 12 cm über der Achse nach Boden (`UEBER_NABE` in `fahrwerk.rs`); vor einer Kiste oder Mülltonne bleibt der Wagen stehen, über Bordsteine und
  flachen Schutt fährt er. Beim Motorrad gehören die Räder zur Hülle (`huelle_gefahren`), sonst stiege es daran hoch.
- **Arbeiten**: B und Pfeiltasten wie bei den Pioniergeräten; was B dort sagt, der Titel und die Namen der Gelenke kommen von dem, was sich bewegt (`tasten::arbeit`, `arbeitsgelenk`: am Arm arbeiten,
  Mulde kippen, Schaufel, Schild, Gabel, Schneidwerk, Hubwerk, Stützen bewegen, Trommel drehen). Die Trommel des Mischers dreht sich von selbst; mit B dreht sie der Fahrer in jede Richtung. T öffnet Heck- und Bustüren, Ladebordwand. **Licht** X, bei Dunkelheit geht es von selbst an;
  Bremslicht, Rückfahrlicht, Blinker, Taxischild gehen mit; **Hupe** H, vier Stimmen.
- **Schaden**: Der Stoß (`aufprall`) macht Dellen wie der Beschuss, Scheiben, Reifen und Motor gehen nach und nach kaputt, bis er steht; brennt er oder wird er überrollt, ist der Fahrer schon draußen.
  Fahrzeuge ab 18 t drücken auch einen gefahrenen Wagen nieder.
- **Bild**: Der nahe Wagen wird in seine Teile zerlegt (`Zerlegt`: Räder, Türen, Gelenke, Lenkrad, Zeiger, Lampen, Scheiben; 20 bis 50 Stücke, einmal 4 bis 16 ms beim Einsteigen), die Figur sitzt am Steuer.
  Von innen sind die Scheiben klar, und die Stoffe der Kabine haben bei Tag ein eigenes schwaches Licht (`stoffe::hell`), sonst wäre sie schwarz. Scheinwerfer sind je Lampe ein starker, flacher Kegel
  unter ihrer Höhe längs der Straße, ein breiterer und ein weiter davor: Die Fahrbahn ist von 5 bis 25 m etwa gleich hell. Steht etwas davor (`Haltung::frei`, je Takt ein Blick voraus), werden sie schwächer,
  sonst wären Heck und Wand ein weißer Fleck; Lichter hat nur, was jemand fährt.
- **Anzeige**: unten links wie bei den anderen, Bild von oben, Tempo, Gang, Licht, Schäden; Tasten in der Leiste (`tasten.rs`), auf dem Fahrerplatz rechts unten, damit die Uhren frei bleiben (`ecken.rs`, `unten_breit`). F1 Fahrerplatz, F3 von außen.
  Alle Uhren haben dasselbe gemalte Blatt (bis 240 km/h, 8 000 Umdrehungen); wohin ein Zeiger im Modell zeigt, misst `Zerlegt` und dreht ihn auf die Null, Schwarz lackiertes ist von innen heller (`SCHWARZ_INNEN`).
- **Auf einer Einfahrt abgestellt**: Vor Toren liegt der Keil der Auffahrt (`aufbau::davor`) über dem Gelände; wer dort parkt, steht mit allen Rädern darauf (`hohl::standflaeche`), nicht halb im Beton.
- **Prüfen**: `--test gefahren` (Ebene: arten, kippen, aufprall, stufe, tueren, wechsel, arbeit, gleich, ruhe; mit `--munster` zerlegt), `--test landstrich --teil einsteigen,wagenstrasse,wagenacker,wagensteil,wagenwasser,wagenhalle,wagenschutt [--art NAME] [--ort X,Z] [--spur]`
  (durch Tore in Garagen, Werkstätten, Hallen und Scheunen und wieder heraus; durch eine beschossene Stadt über das, was auf der Straße liegt); Der Fahrer der Prüfung weicht Abgestelltem aus (`vorbei`)
  und schlägt nur so weit ein, wie der Bogen zu seinem Punkt braucht (ein lernendes Lenken warf den Sattelzug hin und her);
  Bilder `--autos-bilder ORDNER --nur fahrer,dellen,gesicht,spiegel --art zivil_NAME`, im Land mit der Anzeige `--landstrich-bilder ORDNER --nur gefahren_ein,gefahren_stadt,gefahren_land,gefahren_nacht,gefahren_acker,gefahren_dellen,gefahren_halle,gefahren_hof,gefahren_schutt --art kompakt,..`.
- **Spiegel** zeigen kein zweites Bild: Ihr Glas ist gemalt (`tafel::spiegelglas`: Himmel, Baumreihe, die Straße hinter einem), nimmt das Licht der Stunde an und ist nachts dunkel. Blankes Metall warf den
  hellsten Himmel zurück, wohin es auch sah.
- **Keine Marken**: Vorn und hinten sitzt eine glatte Chromplatte ohne Zeichen, das Lenkrad trägt keins. Nichts soll an einen Hersteller erinnern: keine senkrechten Chromstäbe im verchromten Rahmen,
  kein Grün oder Blau mit gelben Felgen und gelber Haspel, keine weiße Zierlinie auf der Haube des Schleppers.
- **Offen**: Boote, Lok, Anhänger hinter dem Schlepper (sie bleiben stehen), Mitfahrer, echte Spiegelbilder, Bergen und Verladen abgestellter ziviler Wagen.

### Wege und Wasser im Bild (23.12.2026)

`apps/game2/src/bild_land/wege/`, `wasser.rs`, `ufer.rs`, `feines.rs`. Netze gibt es bis rund 500 m um das Auge (Quadrate von 1 km), Feines in Quadraten von 250 m bis 620 m; weiter weg zeigt die Bodenkarte Straßen, Gleise und Ufer.

- **Straßen**: Region und Ortsstraßen sind **ein Netz** (`landstrich/wege`, `Landstrich::wege`): Kanten mit Profil (Fahrbahn, Parkstreifen, Mittelgrün, Baumstreifen, Gehweg oder Bankett), Knoten mit ihrer
  Fläche. Bild (`belag`), Körper (`land_boden.rs`), Boden (`Landstrich::hoehe`), Karte und Fragen (`an`, `nah`, `feld`, `route`) nehmen dieselben Formen; die Regeln stehen in `ENTWURF.md`. Kreuzungen sind eine Fläche mit
  gerundetem Bordstein, der an Zufahrten und Überwegen abgesenkt ist; Haltlinien, Überwege, Pfeile, Ampeln in Städten, Kreisverkehre, wo Platz ist. Rampen beginnen als Spur neben der Autobahn. Je Klasse eigener Belag;
  nahebei Leitpfosten, Leitplanken, Verkehrszeichen (`zeichen`), Flicken, Risse, Pfützen (`zubehoer`); an breiten Straßen vor großen Kreuzungen eine Spur für Linksabbieger.
- **Tafeln mit Namen** (`tafeln`, `landstrich/wege/schilder.rs`): Ortstafeln an jedem Ortsende (hinten durchgestrichen), Wegweiser mit Entfernungen an Kreuzungen ab Nebenstraße, Vorwegweiser an Hauptstraßen, Ankündigung,
  Ausfahrt und Entfernungstafel an der Autobahn. Die Namen sind die der Landkarte. Jeder Buchstabe ist ein Stück eines Bildes aus der Schrift des Programms, also von nah scharf. Tafeln haben keinen Körper: Wer hindurchfährt, legt sie um.
- **Nichts steht im Weg**: `wege/raeumen.rs` hält Mauern, Bäume, Autos, Häuser gegen das fertige Netz. `--teil waende` schickt 20 Mio. Strahlen über alle Straßen eines Landes (0,5, 1,2, 2,5 m hoch) und vergleicht
  rundum Körper mit dem Bild („unsichtbare Wände") und die gemalte Bodenkarte Texel für Texel mit dem Netz; `--teil regeln` prüft das Netz selbst. Mehrere Teile auf einmal: `--teil tunnel,regeln,waende`.
- **Gleich weit für beide Seiten**: `landstrich/ausgleich.rs` legt der Seite, die weiter zu ihren ersten Städten und zur Mitte hat, Bahnlinien, Straßen und Brücken dazu (`ENTWURF.md`).
- **Kreuzungen ansehen**: `--landstrich-bilder ORDNER --landstrich SAMEN --kreuzungen [--art gross,stadt,dorf,land,ufer,bruecke,rampe,ampel,kreisel,bahn] [--je N] [--wurf W] [--sicht luft,fahrer,mensch]` (`t_strassen.rs`).
- **Brücken** (`bruecken`): Platte, Balken, Steinbogen, Fachwerk, Stahlbogen, Schrägseil, Holz, Talbrücken. **Maße stehen einmal, in der Kiste** (`landstrich/bruecken.rs`): `Bruecke::koerper`, `stuetzen`,
  `schollen`; Bild und Körper (`land_boden.rs`) nehmen dieselben. Gesprengte haben abgebrochene Enden mit Bewehrung, liegende Schollen (auch als Körper), hängende Schienen, Absperrungen.
- **Unter jeder Brücke läuft das Wasser durch** (Runde 3, 25.12.2026): Bett und Ufer gehen weiter, kein Damm steht darin. Über Schiffbarem sind mindestens 4,5 m frei, über anderem Wasser 2 m, über Straßen 4,7, über Gleisen 6;
  die Straßen steigen dafür an, im Ort höchstens 5,5 von 100, wo der Platz reicht. Pfeiler stehen am Ufer, ein Boot von 3,5 m Breite und Höhe kommt durch. Neben den Widerlagern gepflasterte Böschungen, an Kais Leitern und Ringe.
- **Der Streifen der Bahn bleibt frei** (`siedlung/bahnstreifen.rs`): Ortsstraßen kreuzen nur an Toren, möglichst quer, nicht an Kreuzungen und nicht im Bahnhof. Der Übergang hat Platten über die ganze Breite, bündig mit den
  Schienen, eine Kante am Schotter, Haltlinie, Schranke, Kreuz. Gezählt von `landstrich/querungen.rs`, gehalten von `--test landstrich --teil querung [--boden-samen N]` (dazu fährt ein Leopard über Brücken jeder Art).
  Bilder: `--kreuzungen --art steg,stadtsteg,bahn,bahnort`.
- **Kurven für einen Lastwagen von 10 m** (Runde 3, 25.12.2026): Zwischen zwei Kreuzungen hat keine Straße eine Ecke. `siedlung/bogen.rs` weitet jede Kette von Punkten, bis ihr Halbmesser zur Straßenart passt (Gasse 11 m,
  Sammelstraße 20, Hauptstraße 24, Ring 32), im Ort vor dem Bauen der Häuser und noch einmal danach; über Wasser und Schienen läuft sie gerade, davor und dahinter rund eine Fahrzeuglänge. Wo kein Platz ist, bleibt sie, wie sie
  war, oder wird enger. Die Straßen der Region (`trassen.rs::weite_boegen`) und die Wege vom Ortsrand dorthin (`wege/anbindung.rs`) laufen durch dieselbe Rechnung. `wege/schlepp.rs` fährt jede Kurve mit einem Lastwagen ab und misst,
  wie weit ein Hinterrad neben die Bahn gerät; `--teil querung` hält die Zahlen.
- **Ortsränder** (`siedlung/plan.rs::rand`): Eine Stadt wächst an ihren Ausfallstraßen hinaus und bleibt dazwischen, an Hängen, an Wasser und nassen Wiesen zurück; ihre Fläche bleibt dabei die alte. `Ort::radius` reicht deshalb
  `orte::AUSLAUF` weiter als die gedachte Größe (`Ort::gedacht`). `siedlung::pruefen::rand_streuung` sagt, wie weit ein Rand von einem Kreis entfernt ist.
- **Fugen im Belag** (`bild_land/wege/belag.rs`): Über eine Kreuzung läuft der Belag der durchgehenden Straße (`Wegenetz::belag`). Wer mit Pflaster auf Asphalt trifft oder umgekehrt, endet an einer Reihe Läufersteine quer zu seiner
  eigenen Richtung. Gepflasterte Parkstreifen (`Kante::parkstreifen`) enden 5 m vor Kreuzungen und vor Überwegen; zwischen ihnen und dem Asphalt liegt ebenfalls eine Reihe Steine.
- **Hofgleise über Bäche**: jedes auf einer eigenen dünnen Platte (`bruecken::hofgleise`), die eines Bahnhofs auf einer Höhe. Vor Wasser, auf dem Boote fahren, und wo unter der Platte kein Meter frei bliebe, enden sie am Prellbock.
- **Brücken aus einem Stück** (`netz.rs`, `bruecken.rs`, `trassen.rs`): Abschnitte eines Viadukts, die ineinander greifen, sind eine Brücke; zwei Straßen gleicher Art, die am Fluss aneinander stoßen, eine Straße
  (`ueber_wasser_eins`); jeder als Brücke gemeldete Meter hat seine Platte (`fehlende_decks`). Wo unter einer Brücke kein Boot durchkäme, fällt ein Pfeiler weg, oder ein Feld reicht über das ganze Wasser (`frei_fuer_boote`).
  Straßen im Ort queren einen Bach, statt ihm auf einer Brücke zu folgen (`bogen.rs::quer`). Vor einer Brücke parkt niemand, Einfahrten zweigen nicht von ihr ab, und ihre Brüstungen öffnen sich an den Enden auf 3,4 m Länge nach
  außen (`land_boden.rs`, `BRUST_KEIL`): Wer etwas daneben ankommt, gleitet auf die Platte.
- **Straßen neben und über Schienen** (`trassen.rs`): Wer nur neben der Bahn herläuft, hält 13 m Abstand (`neben_der_bahn`), wer sie quert, tut es mit mindestens rund 57 Grad, wo Platz ist (`steiler_queren`).
- **Unter Brücken und an losen Enden** (`wege/bauen.rs`, `netz.rs`, `siedlung/plan.rs`): Ein Uferweg, der unter eine Brücke geriete, unter der niemand aufrecht steht, endet auf beiden Seiten davor; keine Straße endet unter einer
  Platte. Um das Ende eines Bachs führt der Uferweg herum (`ufer_linien`). Eine Straße ins Nichts endet, bevor sie sich auf eine andere legt (`enden_frei`). Sandkästen, Schaukeln und Gartenmöbel stehen nicht über der Böschung (`ding_eben`).
- **Kurven auf dem Damm** (`netz.rs`, `trassen.rs`): Auf der Innenseite einer Kurve ist das Bankett einer Landstraße breiter (100 durch den Halbmesser, höchstens 2,2 m, auslaufend auf 24 m; `Stueck::innen`), sonst rutschten die Hinterräder eines
  langen LKW die Böschung hinab. Eine Straße, die ein Gleis quert und kurz darauf zurück, bleibt auf ihrer Seite (`nicht_zweimal_hinueber`). Vor einer schrägen Brücke läuft die Gasse gerade, bis auch die Ecken der Platte über dem Ufer sind (`bogen.rs`).
- **Der Straßenrand** (`karte/malen.rs::bankett`, 29.12.2026): Das Bankett einer Landstraße gehört zur Bodenkarte und hat ihre Schärfe: Schotter am Asphalt, Erde mit Büscheln, Gras, ohne eine Linie dazwischen;
  Halme wachsen bis an den Asphalt. Das eigene Netz mit einem über 24 m gezogenen Bild gibt es nicht mehr, nur noch die abfallende Kante des Asphalts.
- **Brücken als Kuppe** (`netz.rs`, `kuppen`): Eine Haupt- oder Nebenstraße liegt über Wasser und über anderen Wegen als weiter Bogen (Halbmesser bis 900 m, enger, wo Kreuzung, Gleis oder Ort nah sind), die Dämme davor bis 1,6 m höher. Vorher war es
  oft ein Buckel mit unter 200 m, auf dem eine Legebrücke nicht auflag und ein schneller Wagen abhob.
- **Häuser an engen Kurven** (`wege/kurven.rs`): Wer lenkt, sieht 15 m voraus und schneidet die Kurve. Was ein langer LKW, der seine Spur hält, dabei streift, weicht: Ein schlichtes Haus wird auf einer Seite bis 6 m kürzer, der Streifen davor ist
  gepflastert wie ein Vorplatz; sonst rückt es als Ganzes bis 3,2 m weg; ganz selten (etwa ein Dutzend je Land) steht dort statt des Hauses ein kleiner Platz mit Baum und Bank. Mauern laufen herum oder haben eine Lücke. `regeln` zählt solche Kurven (Grenze 0).
- **Fußwege führen irgendwohin** (`wege/fusswege.rs`): Wo ein Weg vor den Türen einer Zeile oder in einem Park im Rasen aufhörte, geht er bis zur nächsten Straße oder zum nächsten Weg weiter, sonst zur Hauswand oder zu einer Bank auf einem kleinen Rund.
- **Bahn** (`schienen`): zweigleisig zwischen den großen Städten, vor Bahnhöfen laufen die Gleise zusammen; Schotterbett, Schwellen, Schienen, Masten mit Fahrdraht, Signale, Übergänge mit Schranken und Andreaskreuz; auch die Gleise der Orte und Werke.
- **Verladebahnhof** je Hauptkaserne (`landstrich/ladehof.rs`): ein Ort für sich mit zwei Ladegleisen, Kopf- und Seitenrampe (`Bestand::rampen`, `Rampe::koerper`: befahrbar, 1,25 m), Halle, Straße zum Tor.
- **Tunnel** (`tunnel`): Portale, Röhre mit Lampen, das Gelände davor ausgespart (`Scene::set_terrain_holes`).
- **Wasser** (`wasser`, `ufer`): zwei Blätter um das Auge (2,5 und 20 m je Zelle, `WaterSheet`), im Hintergrund gerechnet; nach 8 bis 10 km gehen sie in die Bodenkarte über (`WaterSheet::fading`). Das Ufer läuft auch zwischen groben Zellen, wo es soll (`WaterCell::deep` unter 0); vier Arten Wasser; das Meer geht am Rand des Landes weiter. Ufer aus Schilf, Kies,
  Sand, Wiese; Staumauern, Deichwege, Schleusen, Stege mit Booten, Durchlässe unter Dämmen. Ein See endet an seinem Damm, dahinter geht das Tal weiter.
- **Bilder dazu**: `game2 --landstrich-bilder ORDNER --landstrich SAMEN --wege [--nur strasse_,bruecke_weg2] [--messen] [--liste] [--blick "NAME:x,z,h,x,z,h"]` (`t_wege_bilder.rs`); `--leicht` lädt nur drei Fahrzeuge;
  `--durch` zählt, wo der Boden durch Brücken und Wege kommt, `--profil X,Z,X,Z` zeigt die Höhen entlang einer Linie.

### Grenzen dieser Probekarte

- Fallende Bäume sieht man nur am westlichen Platz; im Land fallen die Stämme (als Körper), im Bild bisher nur die Bäume der Orte.

## Das Bild in Bewegung (Stand 23.12.2026)

Der Nutzer am 23.12.2026: „mittlerweile ist es fast unspielbar geworden … furchtbare Bewegungsunschärfe und Flimmern überall. Die Figuren, der Boden, der Himmel,
der Wald, alles was sich bewegt“, und beim Schießen „wackelt das ganze Bild“. Die Prüfungen bis dahin sahen das stehende oder langsam gehende Bild an, ohne Fenster und
mit vollen 82 Bildern je Sekunde; dort war fast nichts davon zu sehen.

**Zu wenige Bilder, erste Ursache: der Bildtakt (`takt.rs`).** Er wählt, bei jedem wievielten Wechsel der Anzeige ein Bild kommt, nach dem, was die Bilder kosten. Fünf langsame
unter den letzten 48 (Nachladen, ein Build nebenher) schickten ihn alle acht Bilder eine Stufe hinauf, bis an die Grenze von zwölf Wechseln; hinunter ging es eine Stufe
je 90 Bilder, bei 14 Bildern je Sekunde also alle sechs Sekunden. Und wenige Bilder haben je mehr Schritte des Spiels nachzuholen, waren also teurer: Das hielt ihn oben.
Gemessen im Fenster auf dem Übungsplatz: **13 bis 18 Bilder je Sekunde**, bei 25 ms Prozessor und 16 ms Grafikkarte je Bild; im Spiel der Zahlen (`--test takt`) fällt ein
ruhiges Spiel mit 82 Bildern durch sechs langsame Bilder alle drei Sekunden dauerhaft auf 22. Bei so wenigen Bildern steht jedes vier- bis zwölfmal so lange, und fast kein Pixel
hat eine Vergangenheit, die passt: alles Bewegte ist verwischt, treppig und unruhig. Ohne Fenster gibt es keinen Bildtakt; darum sah es keine Prüfung.

Jetzt zählt nur die letzte Sekunde (und nur, was seit der letzten Änderung kam), ein Fünftel der Bilder darf zu spät sein, und seltene, viel längere zählen höchstens ein
Drittel mehr als das mittlere (auf einem Rechner voller anderer Arbeit braucht jedes fünfte drei- bis sechsmal so lang: kein Takt macht die pünktlich). Die Schritte des Spiels zählen für sich
(`gebraucht_mit`: ein früheres Bild hat weniger davon), und der Takt geht in einem Zug dorthin, wo es passt, nach einer halben Sekunde auch hinunter. Hält ein kürzerer Takt
nicht, wartet der nächste Versuch länger (bis 4 s). Eine Grafikkarte, die mangels Arbeit ihren Takt senkt, braucht je Bild länger, als sie müsste: Ist nur sie knapp darüber, wird
es versucht. Dasselbe Spiel der Zahlen: 78 statt 22 Bilder je Sekunde. `--mitschnitt` schreibt nach `takt.txt`, was der Takt bei jedem Bild wusste und tat.
Im Fenster (Übungsplatz ohne Landstrich, 2400 × 1280, Fassung zum Entwickeln, Rechner zu 30 bis 46 % belegt, alt und neu im Wechsel, je zwei Läufe): im Mittel über sieben Lagen alt 30 und 29 Bilder je
Sekunde, neu 52 und 39. Im Stehen sind es 21 und 21 gegen 55 und 32, im Dauerfeuer 33 und 41 gegen 41 und 33, also kein Unterschied.
Bei ganz ausgelastetem Rechner gibt es vom fertigen Takt nur zwei gestörte Läufe (eigene Prüfungen liefen auf Prozessor und Karte mit): 23 bis 28 und 4 bis 18 Bilder je Sekunde.

**Zweite Ursache: die Grafikkarte ist voll.** Mit dem Landstrich belegt das Spiel im Fenster knapp 6 GB. Zeichnet nebenher ein anderes Programm (ein Bilderlauf eines anderen Arbeitsbaums hält 1 bis 5 GB),
passt es nicht mehr auf eine Karte mit 8 GB, und Windows lagert einen Teil des Spiels in den Arbeitsspeicher aus. Gemessen mit dem Release-Build im Dorf (`--landstrich 1912 --ort dorf`, 2400 × 1280):

| | Bilder je Sekunde | Grafikkarte je Bild | ausgelagert |
|---|---|---|---|
| zwei andere Programme zeichnen mit | 6 bis 11 | 93 bis 161 ms | 1,6 bis 2,3 GB |
| die Karte fast für sich | 33 bis 41 | 8 bis 10,5 ms | 0,1 GB |

Dagegen hilft kein Takt und keine Glättung. Welche der beiden Ursachen der Nutzer beim Spielen vor sich hatte, ist nicht gemessen. Wer Bilder rechnen lässt, sieht vorher nach, ob er spielt.

**Was dazukam.**

| Was man sah | Warum | Jetzt |
|---|---|---|
| Treppen an allen Umrissen (Figuren, Bäume, Schatten), sobald sich viel bewegt | Ein Pixel ohne brauchbare Vergangenheit zeigte eine einzige Stelle: ein Bild ohne Kantenglättung. Je weniger Bilder je Sekunde oder je schneller der Blick, desto mehr Pixel | Solche Pixel werden im einen Bild entlang ihrer Kante geglättet (`along_edge`, render3d) |
| Boden, Wald und Figuren ziehen nach, sobald sich etwas bewegt | Feinere Texturstufen und volle Schärfung auch in Bewegung, acht gemittelte Bilder aus verschiedenen Orten | Vier Bilder in Bewegung, feinere Stufen nur im Stehen, Schärfung erst mit genug Bildern |
| Die Wolken zerfallen beim Drehen in ein Punktraster | Rauschen je Pixel, das erst über viele Bilder verschwindet | Ohne dieses Rauschen gerechnet; es verdeckte nichts |
| Ein Schuss schüttelt das ganze Bild | Kamerazittern (Leopard 10 Umkehrungen, 24 Pixel; Puma 19 Umkehrungen) und ein Rückstoß der Handwaffe, der je Takt sprang | Ein einziger Stoß, der ausläuft (`ruck`); Handwaffe 1,0 statt 4,1 Pixel je Bild |

**Gemessen** (`--bewegung`, Schwenk, Gehen, Rennen auf der Heide, 16 Proben je Pixel in der Referenz; beide Fassungen aus demselben Code, nur die Glättung verschieden; Stufen von 255):

| | Nachbilder alt | neu | FXAA | Flimmern alt | neu | FXAA |
|---|---|---|---|---|---|---|
| 82 Bilder je Sekunde | 2,21 bis 2,83 | 1,10 bis 1,44 | 1,5 bis 2,6 | 0,27 bis 0,49 | 0,28 bis 0,53 | 0,8 bis 1,2 |
| 20 Bilder je Sekunde | 2,67 bis 2,90 | 1,60 bis 1,87 | 2,2 bis 3,1 | 0,37 bis 0,82 | 0,37 bis 0,74 | 0,8 bis 1,2 |

Die Nachbilder gehen also um ein Drittel bis die Hälfte zurück und liegen jetzt unter denen von FXAA; vorher lagen sie meist darüber. Das **Flimmern** im Spiel hat die neue Glättung kaum
geändert (bei 82 Bildern eine Spur mehr, bei 20 eine Spur weniger). Die feinen Einzelheiten in Bewegung liegen bei 84 bis 94 % der Referenz, vorher bei 99 bis 122 %: mehr als da war, durch Schärfung und
doppelte Kanten. Im Landstrich (Samen 1912; Dorf, Feld, Strom, Straße; `--landstrich 1912 --ort dorf`) dasselbe Bild. Wer vergleicht: gleiche `--proben` für beide, sonst flimmert die Referenz selbst verschieden stark.
Die Grafikkarte braucht dafür 0,03 bis 0,09 ms mehr je Bild (1 bis 2 %; Schlosstor 3,47 → 3,52 ms, Park 4,39 → 4,46 ms, 1080p, je drei Läufe im Wechsel).
In den ersten Bildern nach einem Schuss (41 Bilder je Sekunde) bewegt sich der Blick je Bild um 0,03 statt 0,25 Grad (Kanone des Leopard) und 0,01 statt 0,06 Grad (G36 durch das Visier). An Umrissen
bleiben dabei für ein, zwei Bilder kleine Reste stehen.

**Prüfungen.** `render3dtest --test temporal` (Teile `swinging`, `clouds`, `thicket`; `--part NAME,..` nur diese) und `game2 --test handwaffen,panzer` fallen mit dem alten
Stand durch, `game2 --test takt` mit neun Prüfungen. `game2 --bewegung DIR [--nur schwenk_schnell,..] [--rate 41,82.5]` hält jedes Bild ohne Fenster gegen eine Referenz aus vielen Stellen je Pixel;
`game2 --mitschnitt DIR --stumm` spielt sich selbst im echten Fenster, behält die Bilder und sagt, wie viele es je Sekunde sind und was sie kosten.
