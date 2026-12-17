# Ein Panzer für das Spiel (Experiment)

Der Bauplan, dem jeder Panzer folgt: welche Dateien er hat, in welchen Gruppen das Modell entsteht, welche Zahlen das Spiel aus ihm
liest, wie Panzerung und innere Teile beschrieben sind und was seine zwei Wracks zeigen. Das Vorbild ist der Tiger (`tiger*.jfs`).
Der Bezug ist überall derselbe: Meter, y nach oben, **vorn +z, +x links**, der Boden auf y = 0, z = 0 die Mitte der aufliegenden Kette.

## Dateien

`NAME` ist klein geschrieben: `tiger`, `sherman`, `leopard`, `abrams`.

| Datei | Inhalt |
| --- | --- |
| `NAME.jfs` | das Hauptskript: Materialien, die Map `T` seiner Gruppen, `bau.bauen(M, T, "…")`, `bau.kameras(M, l)`, `model.budget` |
| `NAME_masse.jfs` | die Zahlen (unten); nur Literale: Zahlen, Texte, `true`/`false`, Listen, Maps. Das Spiel liest die Datei selbst |
| `NAME_panzerung.jfs` | Panzerung und innere Teile (unten); ebenso nur Literale |
| `NAME_material.jfs` | nur sein Anstrich, heil und angebrannt; Namen `NAME_…`, große Flächen enden auf `_tarn` oder `_lack` |
| `NAME_fahrwerk.jfs`, `NAME_wanne.jfs`, `NAME_turm.jfs`, `NAME_wrack.jfs` | die Gruppen, aufgeteilt wie es passt |

Für alle da und nicht zu ändern: `panzer_werkzeug.jfs` (Profile, Drehkörper, Schrauben, Nähte, Platten, Durchschüsse),
`panzer_material.jfs` (Stahl, Kette, Gummi, Holz, Plane, Glas, Optik, Rost, Ruß, Asche), `panzer_kette.jfs` (der Weg der Kette, Glieder
auf einen Weg legen), `panzer_bau.jfs` (stellt alles zusammen, hat die Passung und die Kameras).

## Die Gruppen

Jede Gruppe ist eine Funktion, die eine Liste von Teilen `{m, mat, name}` gibt; jeder Name beginnt mit dem Namen der Gruppe und einem
Leerzeichen (`"turm kuppel"`). Jede entsteht in ihrem eigenen Bezug, denn das Spiel bewegt sie:

| Gruppe | Ursprung |
| --- | --- |
| `wanne` | Boden y = 0, z = 0 die Mitte der aufliegenden Kette; mit Schürzen, Werkzeug, Motordeck, Lampen |
| `turm` | die Mitte des Turmkranzes auf dem Wannendach; mit allem, was sich mitdreht |
| `rohr` | die Schildzapfen: Blende, Wulst, Koaxial-MG; hebt und senkt sich |
| `lauf` | derselbe Bezug wie `rohr`: das Rohr; läuft beim Schuss um `RUECKLAUF` nach hinten |
| `luke` | das Scharnier der Luke des Kommandanten im Ursprung (entlang x), der geschlossene Deckel nach +z |
| `antenne` | der Fuß; der Stab nach oben (das Spiel lässt ihn schwingen) |
| `laufrad a` (und `b`) | die Achse entlang x, die Mitte der Kette x = 0, außen +x; das Spiel nimmt sie für die rechte Seite um 180 Grad gedreht |
| `treibrad`, `leitrad`, `stuetzrolle` | wie die Laufräder |
| `kette` | **ein** Glied: der Bolzen im Ursprung, der nächste bei z = +`TEILUNG`; innen, zu den Rollen, +y; Führungszähne innen, Profil außen |
| `schwinge` | der Drehpunkt im Ursprung, die Achse der Rolle bei (0, 0, −`ARM`) |
| `bugmg` | (nur wo es eins gibt) die Mitte der Kugel, das MG nach +z |

Die Zähne des Triebrads stehen alle 360/`ZAEHNE` Grad, einer genau bei +z; sie greifen durch Fenster oder zwischen Glieder in der
Mitte eines Glieds.

## `NAME_masse.jfs`

```js
let NAME = "Tiger"
// das Laufwerk, eine Seite
let ACHSEN_Z = [1.8025, ...]      // die Achsen der Laufräder, von vorn nach hinten (5 bis 8)
let ROLLEN_ART = ["a", "b", ...]  // welches Laufrad an jeder Achse
let ROLLE_R = 0.40                // über dem Gummi
let ROLLE_Y = 0.487               // ihre Mitte in Ruhe: genau BOLZEN_Y + AUF_ROLLE + ROLLE_R
let AUS = 0.13                    // so weit fällt ein Laufrad unter die Ruhelage, so weit federt es ein
let EIN = 0.17
let SPUR = 1.415                  // x der Mitte der Kette
let ARM = 0.430                   // der Schwingarm: Länge, x der Mitte, Höhe des Drehpunkts
let ARM_X = 1.020
let ARM_Y = 0.700
let ARM_NACH = [1, 1, ...]        // 1: der Drehpunkt vor der Achse (der Arm zeigt nach hinten), -1: dahinter
let ARM_GEGEN = false             // true: auf der rechten Seite umgekehrt (nur der Tiger)
// die Kette
let GLIEDER = 96
let TEILUNG = 0.130               // von Bolzen zu Bolzen
let KETTENBREITE = 0.725
let BOLZEN_Y = 0.052              // die Linie der Bolzen über dem Boden (die Dicke des Profils)
let AUF_ROLLE = 0.035             // die Linie der Bolzen über der Lauffläche der Rollen
let DURCHHANG = 0.010             // zwischen zwei Auflagen oben
let ZAEHNE = 20                   // Teilkreis = ZAEHNE * TEILUNG / 2 pi
let TRIEB = [2.550, 0.760]        // z, y des Triebrads (vorn oder hinten)
let LEIT = [-2.450, 0.660]        // z, y des Leitrads (am anderen Ende)
let LEIT_R = 0.300
let STUETZROLLEN = [[1.2, 0.95, 0.12], ...]  // z, y, r von vorn nach hinten; [] wenn die Kette oben auf den Laufrollen liegt
// Wanne, Turm, Rohr
let DACH = 1.780                  // y des Turmkranzes
let TURM_Z = 0.150                // z seiner Mitte (x ist 0)
let ZAPFEN = [0.425, 0.860]       // y, z der Schildzapfen im Bezug des Turms
let MUENDUNG = 4.300              // z der Mündung im Bezug von rohr
let RUECKLAUF = 0.580
let KUPPEL = [0.460, -0.300]      // x, z des Kommandanten im Turm, die Höhe des Lukenrands
let KUPPEL_Y = 1.100
let LUKE = [0.845, 1.104, -0.300, -90, 112]  // das Scharnier (x, y, z im Turm), wohin der geschlossene Deckel zeigt (Grad um y, 0: +z), so weit öffnet er
let ANTENNEN = [[-1.300, 1.780, -1.000]]
let ANTENNEN_AM_TURM = false      // true: ihr Ort ist im Bezug des Turms
// die Augen (nie in einem Teil, das die Sicht verdeckt)
let SEHSCHLITZ = [0.620, 1.555, 1.780]   // der Fahrer in der Wanne, innen hinter seinem Schlitz oder Winkelspiegel
let OPTIK = [0.445, 0.055, 0.360]        // die Zieloptik des Richtschützen im Bezug von rohr, knapp vor ihrer Öffnung
let TURM_MG = [-0.420, 0.030, 0.360]     // die Mündung des Koaxial-MGs im Bezug von rohr
let BUG_MG = [-0.620, 1.535, 1.865]      // die Kugel des Bug-MGs in der Wanne, oder nil
// womit es zusammenstößt: zwei Quader (Mitte, halbe Größe); die Unterkante der Wanne etwa auf Bodenfreiheit + 5 cm
let WANNE_MITTE = [0.0, 1.180, 0.0]
let WANNE_HALB = [1.800, 0.620, 3.000]
let TURM_MITTE = [0.0, 0.450, -0.200]
let TURM_HALB = [1.030, 0.420, 1.250]
```

Weitere Zahlen nur für das Modell dürfen darunter stehen.

## `NAME_panzerung.jfs`

Die Panzerung als wenige **konvexe** Prismen, die dem Umriss des Modells folgen (auf etwa 5 cm), je Prisma die Dicke jeder Platte in
Millimetern. Ein Geschoss trifft die erste Fläche, durch die es eintritt; ihre Schräge rechnet das Spiel aus der Geometrie, also gehört
hier die **Dicke der Platte** hinein, nicht die Wirkung. Für Verbundpanzerung die Schutzwirkung gegen Wuchtgeschosse, umgerechnet
auf Stahl und **senkrecht zur Fläche** (RHAe mal Kosinus der Schräge).

```js
let KOERPER = [
  // art "zy": ein Profil [[z, y], ...] in der Ansicht von links, gegen den Uhrzeigersinn (vorn ist rechts), von x = von bis x = bis
  {gruppe: "wanne", art: "zy", von: -0.96, bis: 0.96, punkte: [[-2.72, 0.50], [2.22, 0.50], [2.86, 0.86], [2.66, 1.30], [1.90, 1.42], [-2.82, 1.50]],
   platten: ["Wannenboden", "Unterbug", "Bug", "Bugdach", "Wannendach", "Heck"], dicke: [25, 100, 100, 60, 25, 80], seite: 60, seitenname: "Wannenseite"},
  // art "xz": ein Grundriss [[x, z], ...] von oben gesehen, gegen den Uhrzeigersinn (x nach rechts im Blatt, z nach oben), von y = von bis y = bis
  {gruppe: "turm", art: "xz", von: 0.045, bis: 0.83, punkte: [...], platten: [...], dicke: [...], seite: 25, seitenname: "Turmdach"},
]
// die Platte i liegt zwischen punkte[i] und punkte[i + 1]; seite/seitenname: die zwei Stirnflächen des Prismas
let MODULE = [
  {name: "motor", gruppe: "wanne", lo: [-0.55, 0.60, -2.60], hi: [0.55, 1.50, -1.20]},
]
```

`gruppe` ist `wanne`, `turm` oder `rohr`; die Zahlen stehen in ihrem Bezug. Die Blende ist ein eigener Körper der Gruppe `rohr`. Schürzen
zählen zur Seite (ihre Wirkung in die Dicke einrechnen).

Die Module (achsenparallele Quader, `lo` und `hi`): `motor`, `getriebe`, `tank` (Kraftstoff, einer oder mehrere), `munition` (jedes Lager
einzeln; `abblasen: true`, wenn es hinter Schotts mit Abblasplatten liegt), `turmkranz`, `geschuetz` (Gruppe `rohr`: Verschluss und Rohr
hinter der Blende), `optik`. Sie liegen ganz innerhalb der Körper, wo sie beim Vorbild sitzen.

## Die Wracks

`T.wrack(zustand)` gibt `{wanne: Teile, turm: Teile}`. Das Wrack bewegt sich nicht mehr, darum sind es nur zwei Gruppen: in `wanne` alles,
was zur Wanne gehört (samt Laufwerk und Kette beider Seiten, in ihrem Bezug), in `turm` Turm, Blende, Rohr und Luke im Bezug des Turms.
Alle Namen beginnen mit `wrack wanne ` und `wrack turm `. Das Spiel kann den Turm getrennt wegschleudern: er braucht eine geschlossene
Unterseite mit Kranz und abgerissenem Drehkorb, die Wanne unter ihm ein offenes, dunkles Loch mit Rand.

- **`beschaedigt`**: getroffen und aufgegeben, nicht verbrannt. Der Anstrich ist da, mit Ruß um Luken, Motordeck und Einschläge; zwei bis
  vier Durchschüsse und Abpraller (Schrammen), verbogene oder fehlende Bleche und Schürzen, eine Kette gerissen und von den Rollen
  gelaufen (sie liegt neben und hinter dem Panzer), eine Laufrolle fehlt oder steht schief, Luken offen, das Rohr etwas gesenkt.
- **`ausgebrannt`**: Rost, Asche und Ruß statt Anstrich (`panzer_brand`, `panzer_stahl_brand`, `panzer_kette_brand`, `panzer_russ`,
  `panzer_asche`, der eigene angebrannte Anstrich an einzelnen Stellen). Was brennt, ist weg: Gummi der Rollen, Holz, Planen, Schläuche. Die
  Federung ist ausgeglüht: Die Wanne liegt tiefer, einzelne Räder stehen schief. Gitter durchgesackt, Luken aufgesprengt, das Rohr hängt und
  ist ganz zurückgelaufen, Löcher mit aufgeworfenen Rändern, Asche auf dem Deck, beide Ketten am Boden oder zerfallen.

Ein Wrack ist erkennbar dasselbe Fahrzeug: Es entsteht aus den Funktionen des heilen, mit Weglassen, Drehen, Verbiegen und anderem Material.

Alle zwölf Modelle (heil, `_wrack1`, `_wrack2`) stehen in `content/modelle.txt`; `python apps/game2/tools/panzer.py [NAME ..]` backt nur sie
in eine Stadt, die es schon gibt.

## Im Spiel

| Datei | Was sie tut |
| --- | --- |
| `game2_core/bauart.rs` | liest `NAME_masse.jfs` und `NAME_panzerung.jfs`; die Tabelle `WERTE` sagt, was ein Panzer kann (Tempo, Turm, Optik, Kanone, Durchschlag) |
| `game2_core/panzer.rs` | ein Panzer: Federn, Ketten, Plätze, Turm, Rohr, Gewehre, sein Schaden; der Weg der Kette, auch der gerissenen |
| `game2_core/beschuss.rs` | ein Geschoss trifft: welche Platte, wie schräg, prallt es ab, kommt es durch, was trifft es innen |
| `game2_core/gefecht.rs` | alle Panzer, Geschosse in der Luft, Feuer, Flicken, das Ende; wer wo steht, das Gefecht |
| `game2_core/panzer_ki.rs` | die Besatzungen: Straßen, Sehen, Zielen, Fahren |
| `src/bild_panzer.rs`, `src/panzer_hud.rs` | das Bild mit Funken, Feuer, Rauch, Treffermarken und Wracks; Optiken und Anzeigen |
| `src/t_panzer.rs`, `src/t_gefecht.rs` | `--test panzer`, `--panzer-bilder DIR`, `--panzer-schlacht N` (N Gefechte in der gebackenen Stadt ohne Bild) |

Ein neuer Panzer braucht seine Dateien hier, einen Eintrag in `Art`, `WERTE` und `DATEIEN` (`bauart.rs`) und einen Platz in `app.rs` (`PANZER`).

## Der Stil

Wie die Fahrzeuge des Spiels: klar gebaute Formen mit gefasten Kanten, gemalt wirkende Texturen, **etwas feiner** als dort; erkennbar
am Umriss und an den richtigen Einzelheiten (Luken, Winkelspiegel, Optiken, Nebelwerfer, Werkzeug, Gitter, Schäkel, Schrauben, Nähte).
Keine Hoheitszeichen, keine Schriftzüge außer einer Turmnummer.

| | Dreiecke |
| --- | --- |
| heil mit `teile=1` (jede Gruppe einmal) | höchstens 90 000; das Kettenglied höchstens 700, ein Laufrad höchstens 3 500 |
| ein Wrack (beide Gruppen) | höchstens 170 000 |

## Prüfen

```sh
MT=build/win/modeltool.exe;  D=apps/game2/content/fahrzeuge
$MT $D/NAME.jfs --out build/mod/NAME --cameras --tex 1024       # Bilder beauty_*.png aus allen Kameras (zusammengesetzt)
$MT $D/NAME.jfs --out build/mod/p --no-images --pruefen         # die Passung: 0 Befunde
$MT $D/NAME.jfs --out build/mod/t --no-images --param teile=1   # so liest es das Spiel (die Zahl der Dreiecke)
$MT $D/NAME.jfs --out build/mod/b --cameras --param zustand=beschaedigt
$MT $D/NAME.jfs --out build/mod/a --cameras --param zustand=ausgebrannt [--param daneben=1]
$MT $D/NAME.jfs --out build/mod/q --cameras --param turm=70 --param rohr=12   # der Turm gedreht: nichts stößt an
```

`--pruefen` gilt für das heile Modell in jeder Stellung und für die Wracks; mit `teile=1` liegen alle Gruppen im Ursprung, dort sagt sie nichts.
