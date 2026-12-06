# Spiel 2: Plan

Stand 2026-12-05, auf Basis von `main` 6e458bf6. Spiel 1 ([GAME1.md](GAME1.md)) ist technisch abgeschlossen; Spiel 2 ist
der nächste Schritt der Engine ([GAME.md](GAME.md)): kein Shooter, eine Stadt. Arbeitsname `game2` („Spiel 2“), App-ID
vorläufig `org.jfreund.game2`, bis der Nutzer einen Namen wählt.

## Entscheidungen

Vom Nutzer am 05.12.2026:

| Nr. | Entscheidung |
| --- | --- |
| S1 | Spiel 1 bekommt keine tiefere Arbeit mehr; Welle 4 war seine letzte technische Welle. |
| S2 | Spiel 2 ist „Stil 1“: Cartoon- und Bauklotz-Stil, aber deutlich detaillierter, in Richtung eines echten Spiels. Spiel 3 wird das erste sehr realistische („Stil 2“). Gehen beide auf, bleiben die zwei Stile als Stile in Engine und Bibliothek. |
| S3 | Kein Shooter: eine deutsche Altstadt 1880–1930. Die Waffen bleiben, aber ohne größere Bedeutung. |
| S4 | Inhalt nach der Skizze (unten, [Inhalt](#inhalt)), angenommen am 05.12.2026. |
| S5 | Einzelspieler, aber so gebaut, dass Mehrspieler später dazukommen kann: der Spielzustand getrennt von Bild und Eingabe, deterministisch wie in Spiel 1. |
| S6 | Dritte Person: die Kamera hinter der Figur, beim Fahren hinter dem Auto; an der Schießbude die Ich-Sicht. |
| S7 | Erst der Desktop (Windows, Linux, macOS); der Browser folgt, wenn die Stadt steht. |
| S8 | Eine große Welt von mehreren km²: Stadt und Landschaft, also Nachladen in Zellen, Gelände und Vegetation von Anfang an (mein Vorschlag war 600 × 600 m). |
| S9 | Fahrzeuge im Stil der 1910er Jahre mit erfundenen Marken: keine echten Namen oder Logos (Mercedes, Opel) im öffentlichen Repository. |

## Inhalt

**Ort und Zeit.** Eine erfundene Kleinstadt im Sommer 1912, in einem Flusstal. Es gibt frühe Autos, eine elektrische
Straßenbahn, Gaslaternen und schon elektrische. Name der Stadt: offen (Fragen).

**Geschichte.** Man kommt mit dem Zug an. Der Großonkel, Uhrmacher und Tüftler, ist verschwunden und hat einem seine
Werkstatt am Markt hinterlassen, samt Schulden. Um die Werkstatt zu halten, verdient man Geld; dabei findet man nach und
nach Hinweise, die zum Schloss führen. Der Schluss ist das Stadtfest.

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

**Figuren (G7i, `lib/anim`, neu).** Skelette, Clips, Überblenden, ein Zustandsautomat, Bewegung aus der Wurzel,
einfache IK für Füße und Blick. Im Bauklotz-Stil sind Figuren starre Teile an Knochen: Jeder Knochen bewegt eine
Instanz von `render3d`, ohne Skinning auf der GPU. Skinning auf der GPU bleibt für Spiel 3 (Stil 2). Clips entstehen
in JFScript als Schlüsselbilder; `lib/gltf` liest dazu Skins und Animationen, damit Clips auch von außen kommen
können.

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

**Bild (Stil 1).** Das Cartoon-Material und die Umrisse aus G7f bleiben die Grundlage, dazu mehr Materialien und
Texturen für Fachwerk und Pflaster. Für Laternen in der Dämmerung braucht es viele Lichter: das Cluster-Shading aus
G7k wird dafür vorgezogen. Die Fernsicht über die Landschaft bekommt einen einfachen Höhennebel. Das Feuerwerk sind
die Partikel aus G7f.

**Klang.** Im Programm berechnet wie in Spiel 1: Schritte auf Pflaster und Holz, Motoren, die Klingel der
Straßenbahn, Kirchenglocken, Stimmengewirr auf dem Markt, Vögel.

## Wellen

Jede Welle beginnt mit einem Ja des Nutzers. Je Welle höchstens drei Agenten (Opus 5.5 auf xhigh), so geschnitten,
dass keine zwei dieselben Dateien anfassen. Danach: Durchsicht, Merge auf einem Prüf-Zweig, eine volle Suite, Push nach
einem Ja. `lib/` wächst dabei mit Ergänzungen; eine Änderung, die bestehende Programme bricht, wird vorher gefragt.

| Welle | a | b | c |
| --- | --- | --- | --- |
| 1 Grundlagen | `lib/anim` und Figuren aus starren Teilen; `lib/gltf` liest Skins und Animationen | Fahrzeuge in `lib/physics`, Test-App mit Brute-Force-Referenzen | Gelände in `render3d`: Höhenfeld, Clipmaps, gemischte Materialien |
| 2 Welt | Zellen und Nachladen (`lib/game`, `game_render3d`): Bild, Kollision, Ursprung; komprimierte Texturen (BC7, KTX2) | Stadt 1 in JFScript: Straßen, Parzellen, die Grammatik der Häuser, Straßenmöbel; der Markt als erstes Viertel | Spielsysteme in `lib/game`: Benutzen, Dialoge, Aufträge, Geld und Inventar, Speichern, Zeitleiste für Zwischensequenzen |
| 3 Spielbar | `game2` Teil 1: die Figur in der dritten Person auf dem Markt, die Werkstatt zu betreten, ein Dialog, ein Auftrag, Geld, Speichern, ein Auto fahren | Vegetation mit Detailstufen und Impostoren, Netze vereinfachen, Verdeckung der Schatten | Stadt 2: Kirche, Rathaus, Bahnhof, Schloss, Brücke, Fluss, Innenräume aus Modulen, die Landschaft |
| 4 Leben | Figuren der Stadt (Wege, Tagesablauf, Ausweichen), Verkehr, die Straßenbahn mit Haltestellen | die Wege zum Geld: Reparaturen, Fahrten, Schichten, die Schießbude | Geschichte in Kapiteln, die drei Zwischensequenzen, der Klang der Stadt |
| 5 Abend | viele Lichter (Cluster-Shading aus G7k), Dämmerung, Feuerwerk, Höhennebel | Messungen auf Iris Xe, HD 610, T500 und M2; Budgets je Zelle | Feinschliff nach dem Spielen von Hand |

Danach, je mit einem eigenen Ja: der Browser (S7), Mehrspieler (S5; dafür braucht `game::net` je
vorhergesagtem Tick eine eigene Welt, damit bewegte Plattformen stimmen).

Geschätzt sind das rund 15 Läufe in fünf Wellen; eine Welle dauert mit Durchsicht und Suite etwa einen Tag. Welle 1
hängt von nichts ab und kann sofort beginnen.

## Tests und Messungen

- Jede neue Bibliothek bekommt eine Test-App ohne Fenster mit unabhängigen Referenzen: `animtest` (Clips gegen
  ausgerechnete Posen), Fahrzeuge in `physicstest` (gegen kleine Schritte), Gelände und Zellen in `render3dtest`
  (gegen den Strahlenwerfer).
- `game2 --check` wie in Spiel 1: Gruppen ohne Fenster, Prüfsummen gleich auf Windows, Linux und macOS.
- Ziele: 60 Bilder/s in 1080p auf der Iris Xe mit den automatischen Einstellungen, über 144 auf der RTX 2070 SUPER;
  Speicher und Ladezeit je Zelle gemessen. Gemessen wird auf den Rechnern aus [GAME.md](GAME.md).
- Echte Fenster sparsam, keine echten Eingaben durch Agenten; das Gefühl von Gehen, Fahren und Kamera prüft der
  Nutzer von Hand.

## Fragen an den Nutzer

Keine davon hält Welle 1 auf.

- **Namen**: des Spiels und der Stadt (heute Arbeitsnamen).
- **Größe der Welt**: rund 3 × 3 km wie vorgeschlagen, oder größer?
- **Länge**: wie lange soll die Geschichte tragen (Vorschlag: zwei bis drei Stunden)?
- **Musik**: keine, oder im Programm berechnete Musik wie die Klänge?

## Welle 1c: Gelände (Stand 2026-12-06)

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
