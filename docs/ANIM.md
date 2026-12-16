# ANIM -- Skelettanimation für Spiele

`lib/anim` (`jflib-anim`, in der Fassade `jflib::anim`) ist die CPU-Seite der Bewegung von Figuren ([GAME.md](GAME.md), Stufe
G7i; für Spiel 2 Welle 1a in [GAME2.md](GAME2.md)): Skelette, Posen, Clips mit den drei Interpolationen von glTF, Überblenden
(Gewichte, Masken je Knochen, additive Schichten, ein Mischraum über einen Parameter), ein Zustandsautomat, Bewegung aus der
Wurzel, IK für Beine und Arme und ein Blick mit Grenzen. Ohne GPU und ohne Betriebssystem (`#![no_std]`,
`#![forbid(unsafe_code)]`, keine fremden Crates, abhängig von `physics` für die Mathematik und `gltf` für den Import) und
**bitgleich auf allen Zielen** wie `lib/physics`: Ein Spiel kann seine Figuren über die Bewegung aus der Wurzel in seiner
Simulation führen und bleibt auf jedem Rechner im Takt.

Dazu gehören zwei Ergänzungen anderer Crates: `lib/gltf` liest seit dieser Stufe Skins, Animationen und Morph-Ziele
([GLTF.md](GLTF.md)), und `lib/game_render3d` setzt Figuren aus starren Teilen in eine Szene von `render3d` (`Figure`: jedes
Teil ein Mesh an einem Knochen, je Bild bewegen die Knochen die Instanzen; Stil 1 von Spiel 2, kein Skinning auf der GPU).

| Teil | Wo |
| --- | --- |
| Lagen (`Transform`), nlerp, slerp, Gier | [`xform.rs`](../lib/anim/src/xform.rs) |
| Skelett, Pose, Modellraum | [`skeleton.rs`](../lib/anim/src/skeleton.rs) |
| Spuren, Clips, Ereignisse, Bewegung aus der Wurzel | [`clip.rs`](../lib/anim/src/clip.rs) |
| Überblenden, Masken, additive Schichten, Mischraum | [`blend.rs`](../lib/anim/src/blend.rs) |
| Zustandsautomat | [`machine.rs`](../lib/anim/src/machine.rs) |
| Zwei-Knochen-IK, Blick, Ausrichten | [`ik.rs`](../lib/anim/src/ik.rs) |
| Skelette und Clips aus glTF | [`import.rs`](../lib/anim/src/import.rs); das Lesen: [`lib/gltf/rig.rs`](../lib/gltf/rig.rs) |
| Figuren aus starren Teilen | [`lib/game_render3d/src/figure.rs`](../lib/game_render3d/src/figure.rs) |
| (GAME2 Welle 2a) Figuren mit Haut: Pose → Gelenke für das Skinning von `render3d` | [`lib/game_render3d/src/skinned.rs`](../lib/game_render3d/src/skinned.rs); die glatte Demo-Figur: [`apps/animtest/src/skinfig.rs`](../apps/animtest/src/skinfig.rs) |
| Tests, Prüfsummen, Messung, Bilder, die Demo-Figur | [`apps/animtest`](../apps/animtest/README.md) |

## Ein Beispiel

```rust
use jflib::anim::{BlendSpace1D, Bone, Clip, Cond, Machine, State, Skeleton, Transform, Transition, Vec3, Wrap};
use jflib::anim::ik::{self, TwoBone};

// ein Skelett: jeder Elternknochen vor seinen Kindern, Y oben, die Figur schaut nach +Z
let skelett = Skeleton::new(vec![
    Bone::new("wurzel", None, Transform::IDENTITY),
    Bone::new("becken", Some(0), Transform::at(Vec3::new(0.0, 0.95, 0.0))),
    // ... Rumpf, Kopf, Arme, Beine
])?;
let clips: Vec<Clip> = vec![stehen, gehen, laufen];       // aus Spuren gebaut, aus JFScript, oder Rig::clip aus glTF

// stehen; gehen und laufen gemischt nach der Geschwindigkeit (Parameter 0)
let bewegen = BlendSpace1D::new(vec![(1.4, 1), (4.0, 2)])?;
let automat = Machine::new(
    vec![State::clip("stehen", 0, Wrap::Loop, 1.0), State::blend("bewegen", bewegen, 0)],
    vec![
        Transition::new(Some(0), 1, &[Cond::Above(0, 0.05)], 0.3),
        Transition::new(Some(1), 0, &[Cond::Below(0, 0.05)], 0.3),
    ],
    0, // Startzustand
    1, // Parameter
)?;

// je Figur ihr Abspielen; je Takt: Schritt (Ereignisse, Bewegung aus der Wurzel), Pose, IK, Modellraum
let mut ablauf = automat.runtime(&skelett);
let (mut pose, mut modell, mut ereignisse) = (skelett.rest_pose(), Vec::new(), Vec::new());
let bewegung = automat.step(&mut ablauf, &skelett, &clips, &[tempo], 1.0 / 60.0, &mut ereignisse);
(ort, blick) = bewegung.apply(ort, blick);              // die Figur in der Welt bewegt
automat.pose(&mut ablauf, &skelett, &clips, &mut pose);
skelett.model(&pose, &mut modell);
ik::two_bone(&skelett, &mut pose, &mut modell, TwoBone { upper: 10, lower: 11, end: 12 }, fuss_ziel, knie_vorn, 1.0)?;
// modell[i]: die Lage jedes Knochens; game_render3d::Figure::update bewegt damit die Teile
```

## API-Überblick

- **Lagen** (`xform.rs`): `Transform { pos, rot, scale }` (glTFs T · R · S, `scale` je Achse in `f64`) mit `mul` (erst das
  Kind, dann die Lage selbst), `transform_point`, `transform_vector`, `to_matrix`, `from_matrix` (über `gltf::decompose`),
  `lerp`; `nlerp`, `slerp` (beide auf dem kürzeren Weg), `yaw` (die Richtung der gedrehten +Z-Achse von oben), `from_yaw`,
  `turn_y`, `wrap_angle`, `floor`. `Vec3` und `Quat` sind die von `lib/physics`.
- **Skelett** (`skeleton.rs`): `Bone { name, parent, rest }`, `Skeleton::new(bones)` (Eltern vor Kindern, Ruhelagen endlich mit
  Drehungen der Länge 1, höchstens `MAX_BONES` = 4096), `find`, `parent`, `is_ancestor`, `rest_pose`, `model(&pose, &mut out)`
  (Modellraum über die Hierarchie, `out` behält seinen Speicher), `model_from(&pose, ab, &mut out)` (ab einem Knochen neu);
  `Pose { local }` mit `rest`, `copy_from`, `set_rest`.
- **Clips** (`clip.rs`): `Track { bone, path, interp, times, values }` (`Path::{Translation, Rotation, Scale}`,
  `Interp::{Step, Linear, Cubic}`; Werte wie in glTF, bei `Cubic` je Schlüssel Eintangente, Wert, Austangente), gebaut mit
  `Track::new`, `vec3`, `rotation`, `cubic3`, `cubic_rotation`; `sample(t)`. `Clip::new(name, dauer, spuren)`,
  `with_events(Vec<ClipEvent { time, id }>)`, `with_root_motion(knochen)`; `sample(&skelett, t, Wrap::{Loop, Clamp}, &mut pose)`,
  `events_in(t0, t1, wrap, f)`, `root_motion(t0, t1, wrap) -> RootMotion`, `split`, `local_time`. Zeiten eines Clips sind
  Sekunden seit seinem Anfang, nicht umgebrochen: Der Clip bricht sie selbst um und zählt so die Runden dazwischen.
- **Bewegung aus der Wurzel**: `RootMotion { translation, yaw }` (auf dem Boden, im Rahmen der Figur am Anfang des Schritts)
  mit `then` (hintereinander), `weighted`, `plus`, `repeated(n)`, `apply(ort, blick)`.
- **Überblenden** (`blend`): `blend`, `blend_into`, `blend_masked` (mit `Mask`: `none`, `all`, `subtree(&skelett, knochen)`,
  `get`, `set`), `blend_weighted(&[(&pose, gewicht)], &mut out)`, `additive_delta(&pose, &bezug, &mut delta)`,
  `add_layer(&mut pose, &delta, gewicht, maske)`; `BlendSpace1D::new(vec![(wert, clip)])` mit `weights(x) -> (a, b, w)`.
- **Zustandsautomat** (`machine.rs`): `State::clip(name, clip, wrap, tempo)`, `State::blend(name, mischraum, parameter)`,
  `Cond::{Above, Below, Set, Unset, Ended, After}`, `Transition::new(von, nach, &bedingungen, dauer)` (von `None`: aus jedem
  anderen Zustand), `Machine::new(zustände, übergänge, start, parameter)`, `runtime(&skelett) -> Runtime`,
  `step(&mut ablauf, &skelett, &clips, &parameter, dt, &mut ereignisse) -> RootMotion`, `pose(...)`;
  `Event::{Clip { state, clip, id, weight }, Enter { state, from }}`; `Runtime::state`, `time`, `elapsed`, `fading`.
- **IK** (`ik`): `two_bone(&skelett, &mut pose, &mut modell, TwoBone { upper, lower, end }, ziel, pol, gewicht) -> IkResult
  { reached, error }`, `look_at(..., &LookAt { bone, forward, up, max_yaw, max_pitch }, ziel, gewicht) -> LookResult { yaw,
  pitch, limited }`, `look_chain(..., &[(LookAt, anteil)], ...)`, `align(..., knochen, achse, richtung, gewicht)`, `model_of`.
- **glTF** (`import.rs`): `Rig::from_skin(&doc, skin)`, `Rig::from_node(&doc, knoten)` mit `skeleton`, `nodes` (der Knoten je
  Knochen), `base` (die Weltlage des Elternknotens der Wurzeln), `bone_of(knoten)`, `clip(&doc, animation) -> (Clip,
  ausgelassene Kanäle)`.
- **Figuren** (`game_render3d`): `FigurePart { mesh, material, bone, offset }`, `Figure::add(&mut szene, teile, &ort,
  &modell)`, `update(&mut szene, &ort, &modell) -> FigureStats { moved, failed }`, `transforms`, `remove`, `instances`;
  `part_transform(&ort, &knochen, &versatz)`, `placement(&game::Transform)`.
- **Figuren mit Haut** (`game_render3d`, GAME2 Welle 2a): `SkinnedPart { mesh, material }` (ein gehäutetes Mesh von `render3d`),
  `SkinnedFigure::add(&mut renderer, &mut szene, teile, knochen_je_gelenk, inverse_bindematrizen, &ort, &modell)`,
  `update(&mut szene, &ort, &modell)`, `remove(&mut renderer, &mut szene)`, `parts`, `posed_meshes`, `instances`, `palette`;
  `joint_palette(&modell, &knochen, &inverse_bindematrizen, &mut gelenke)`, `skin_bones(&rig, &skin)`.
- **Fehler**: `Error::{Skeleton, Clip, Machine, Ik, Gltf}` (`#[non_exhaustive]`) mit einem Text, der sagt wo.

## Entscheidungen

### Die Mathematik von `lib/physics`

`Vec3` und `Quat` kommen aus `lib/physics` (wie in `lib/game`, das sie wieder ausgibt): Figur, Körper und Entität rechnen mit
denselben Zahlen, ohne Umwandeln, und die Rechenregeln für gleiche Bits (nur `+ - * /`, die korrekt gerundete Wurzel, `sin`,
`cos`, `atan2` aus `rt`s portabler Mathematik) gelten von selbst. `physics` hängt nur an `rt`; dass `anim` damit die Kollision
mitbringt, kostet beim Bauen wenig und nichts zur Laufzeit. Die eigene `Transform` hat, anders als `physics::Iso`, eine
Skalierung je Achse (glTF hat sie, Knochen dürfen sie haben) und in `f64` statt `game::Transform`s `[f32; 3]`. Lagen setzen sich
ohne Scherung zusammen: genau bei gleichförmiger Skalierung des Elternknochens, wie in `render3d` und `game_render3d`.

### slerp in den Spuren, nlerp beim Überblenden

Spuren mit `LINEAR` drehen mit slerp, weil glTF es so verlangt und weil Schlüssel von Hand weit auseinander liegen können: nlerp
liefe dort ungleich schnell. slerp nimmt den kürzeren Weg (das Vorzeichen von `a · b`), den Winkel als `2 atan2(|a − b|, |a +
b|)` (auch für nahe Drehungen genau, ohne `acos`), unter 10⁻⁷ rad nlerp; Schlüssel werden vorher auf Länge 1 gebracht (aus
`f32` und normierten Ganzzahlen sind sie es nur fast), das Ergebnis danach. Beim Überblenden ist ein Gewicht kein Winkel:
nlerp genügt, kostet keinen Sinus und lässt mehrere Posen über eine gewichtete Summe zusammenlegen (`blend_weighted`, zwei
Eingaben geben Bit für Bit dasselbe wie `blend`). `Cubic` normiert das Ergebnis wie glTF; Tangenten bleiben, wie sie sind.

### Bewegung aus der Wurzel

Ein Clip mit `with_root_motion(knochen)` hält diesen Knochen (eine Wurzel des Skeletts, in der Demo ein eigener Knochen `root`
am Boden unter dem Becken) beim Abtasten über dem Ursprung der Figur (x und z = 0) und bei seiner Gier zur Zeit 0; was er sich
bewegt, gibt `root_motion(t0, t1)`: der Weg auf dem Boden, gedreht in den Rahmen der Figur zu `t0`, und die Drehung um +Y. Die
Figur bewegt sich damit (`RootMotion::apply`), die Pose bleibt an Ort. Eine Schleife springt nicht zurück: Ein Schritt über das
Ende nimmt den Rest der Runde, die ganzen Runden dazwischen (`repeated`, durch Quadrieren) und den Anfang der nächsten. So ist
die Summe aller Schritte die Strecke des Clips, über beliebig viele Runden (geprüft bis 10⁻⁹ m). Die Höhe bleibt in der Pose
(das Wippen beim Gehen). Ein eigener Wurzelknochen statt des Beckens: Das Becken dreht sich beim Gehen hin und her; als Wurzel
hätte es die Figur mitgedreht.

Im Zustandsautomaten zählt die Bewegung jedes spielenden Zustands mit seinem Gewicht. Während einer Überblendung zählt der neue
Zustand also nur anteilig: Die Drehung um 90° des Demo-Clips „turn“ (0,9 s, weich ein- und ausgeschwungen) dreht die Figur nach
0,2 s Einblenden um 86,8°. Das ist die übliche Regel; wer genau 90° braucht, blendet mit Dauer 0 ein oder dreht die Figur selbst.

### Mischraum

`BlendSpace1D` legt Clips auf Werte eines Parameters (gehen bei 1,4 m/s, laufen bei 4 m/s). Seine Clips spielen in einer Phase
(normierte Zeit): Ein Zyklus dauert das gewichtete Mittel ihrer Dauern, so bleiben Gehen (1 s) und Laufen (0,7 s) im Schritt,
und die Ereignisse beider fallen zusammen. Unter dem ersten Wert (über dem letzten) spielt der Clip am Ende mit der Rate Wert /
sein Wert: Bei 1,1 m/s geht die Figur langsamer und legt 1,1 m/s zurück statt 1,4. Ein Stand im Mischraum (Wert 0) wäre
möglich, verzerrte aber die Phase (stehen dauert 4 s); die Demo hat Stehen als eigenen Zustand.

### Zustandsautomat

Die Definition (`Machine`) teilen alle Figuren, die sich so bewegen; jede hat ihr `Runtime` mit vier Posen als Zwischenspeicher,
so verlangen `step` und `pose` keinen Speicher. Ein Schritt prüft zuerst die Übergänge in ihrer Reihenfolge (der erste, dessen
Bedingungen alle gelten; nie in den eigenen Zustand), dann laufen die Zeiten um `dt`, dann die Überblendung. Das Gewicht des
neuen Zustands ist die Zeit seit dem Übergang durch seine Dauer, linear. Kommt ein Übergang, während eine Überblendung läuft,
friert die gemischte Pose dieses Augenblicks ein und die neue Überblendung beginnt von ihr: kein Sprung (geprüft: der größte
Schritt bleibt der einer Überblendung). Parameter sind Zahlen (`&[f64]`), Schalter gesetzt, wenn nicht 0. Ereignisse kommen mit
dem Gewicht ihres Zustands; ob ein Schritt bei 30 % noch klingt, entscheidet das Spiel.

### Ereignisse

Ein Ereignis feuert, wenn die Zeit es überschreitet: `t0 ≤ Zeit < t1`, also in jedem Schritt höchstens einmal und über viele
Schritte genau einmal je Runde. Ein Ereignis bei 0 feuert im ersten Schritt, eines genau am Ende einer Schleife zählt als 0 der
nächsten Runde; geklemmt feuert eines am Ende, sobald `t1` das Ende erreicht, und danach nie wieder. Ein Aufruf über viele
Runden gibt die Ereignisse jeder Runde, höchstens `MAX_EVENT_ROUNDS` (1024).

### IK

`two_bone` rechnet im Modellraum: der Kosinussatz gibt den Winkel am oberen Gelenk, der Pol (ein Punkt: wohin das Knie oder der
Ellbogen zeigt) die Ebene; jeder der zwei Knochen dreht sich um den kürzesten Bogen in seine neue Richtung, seine Verdrehung um
die eigene Achse bleibt die der Animation. Außer Reichweite streckt sich die Kette zum Ziel hin, näher als |oben − unten| faltet
sie sich. Das Ende trifft ein erreichbares Ziel bis auf Rundungsfehler (geprüft: auf 10⁻⁹ der Kettenlänge). `look_at` misst
Gier (um die Hochachse des Knochens) und Nicken von der animierten Lage aus und begrenzt beide; ohne Grenze zeigt die Achse genau
auf das Ziel. Füße auf unebenem Boden sind ein Rezept aus diesen Teilen (die Demo, `Walker::plant_feet`): je Fuß die Höhe des
Bodens darunter, das Becken um die tiefere gesenkt, beide Beine mit `two_bone` (Knie nach vorn), der Fuß mit `align` um die
Neigung des Bodens gekippt, auf seine eigene Neigung aus der Animation. Die Abfrage des Bodens macht das Spiel (`lib/physics`),
`anim` kennt keine Welt.

### Skins, Animationen und Morph-Ziele aus glTF

`lib/gltf` liest sie so streng wie den Rest, aber getrennt davon (Einzelheiten in [GLTF.md](GLTF.md)): Bricht einer eine Regel,
lädt die Datei wie vor G7i und sagt in `Document::animation_error` warum. Neue Felder gibt es nur am `Document` und an `Limits`,
weil Programme `Node`, `Mesh` und `Primitive` als Literale mit allen Feldern bauen. `Rig` macht aus einem Skin die Gelenke und die
Knoten zwischen ihnen zu Knochen (die Ruhelage aus der lokalen Matrix des Knotens), Clips nehmen Zeiten und Werte aus `f32`
genau; Morph-Gewichte und Kanäle auf anderen Knoten werden gezählt und ausgelassen. Morph-Ziele liest `gltf`, angewendet
werden sie nicht.

### Figuren aus starren Teilen

Stil 1 braucht kein Skinning: jedes Teil (Kopf, Unterarm, Fuß) ist ein Mesh an einem Knochen. `game_render3d::Figure` hält je
Teil eine Instanz von `render3d` und schreibt mit `update` nur die Lagen, die sich geändert haben (Ort · Knochen · Versatz, die
Position in `f64` wie `render3d`). Die Brücke liegt in `game_render3d`, das schon Entitäten auf Instanzen abbildet; `lib/game`
bleibt ohne `render3d`. Eine Komponente für die Welt von `lib/game` (wie `ModelRef`) gibt es noch nicht: Die Figuren von Spiel 2
kommen in Welle 3 und mit ihnen die Frage, wer die Posen hält.

### Figuren mit Haut (GAME2 Welle 2a)

Die Figuren von Spiel 2 sind glatte Modelle mit Haut (S11 in [GAME2.md](GAME2.md)): `render3d` skinnt sie auf der GPU
([RENDER3D.md](RENDER3D.md#skinning-g7i)), `game_render3d::SkinnedFigure` bringt die Pose dorthin. Je Teil der Figur (ein
gehäutetes Mesh, etwa je Material) macht `add` ein posiertes Mesh und eine Instanz; `update` rechnet je Gelenk des Skins
Modelllage des Knochens · inverse Bindematrix (`joint_palette`, 4 × 4 in `f64`, nur + − ·, einmal nach `f32` gerundet: auf
allen Zielen dieselben Bits), setzt sie an jedem Teil (`Scene::set_joints`) und bewegt die Instanzen, wenn der Ort sich
änderte. Der Ort setzt den Modellraum des Skeletts in die Welt; für ein `Rig` aus glTF ist das Ort · `Rig::base`.
`skin_bones` ordnet die Gelenke eines glTF-Skins den Knochen des `Rig` zu (`Rig::from_skin`). Die Figuren aus starren Teilen
bleiben für Dinge mit Gelenken, die sich nicht biegen (Räder, Türen, Uhrwerke, Werkzeug).

## Die Demo-Figur

[`apps/animtest/src/figure.rs`](../apps/animtest/src/figure.rs): ein Mensch aus Klötzen, 1,85 m, 16 Knochen (eine Wurzel am
Boden, Becken, Rumpf, Kopf, je Seite Ober- und Unterarm, Hand, Ober- und Unterschenkel, Fuß) und 18 Teile (dazu Nase, Mütze
und Schirm für die Blickrichtung), in Farben um 1912 (Hemd, Weste, braune Hose, Schiebermütze). Clips: stehen (4 s, Atmen,
Umschauen, leichtes Wiegen), gehen (1 s, 1,4 m/s), laufen (0,7 s, 4 m/s), winken (eine Schicht auf dem rechten Arm, 1,6 s)
und drehen (90° nach links auf der Stelle, 0,9 s, geklemmt). Gehen und Laufen kommen aus Tabellen der Gelenkwinkel je Achtel
des Zyklus (Hüfte, Knie, Knöchel), gegen­gleich schwingende Arme, wippendes und drehendes Becken, ein Rumpf dagegen; die Beine
als kubische Spuren (Tangenten nach Catmull-Rom), die Arme linear, das Wippen kubisch, die Wurzel linear (Bewegung aus der
Wurzel), Schritte als Ereignisse. Der Automat: stehen, bewegen (Mischraum gehen–laufen über die Geschwindigkeit), drehen.
`Walker` führt eine Figur durch die Welt: Automat, Winken als Schicht, Füße auf dem Boden, der Kopf (mit etwas Rumpf) blickt
auf einen Punkt.

Die Bilder (`animtest --pictures DIR`, Cartoon-Material und Umrisse von Spiel 1, Schatten der Sonne) liegen in
`Documents\JFLib-wip-archiv\g2w1-anim\`: `gehen.png` und `laufen.png` (je 8 Bilder eines Zyklus von der Seite und von vorn),
`extras.png` (stehen, winken, drehen, ein Fuß auf einer Stufe, der Blick), `bewegung.png` (die Figur der Prüfsumme in 8
Augenblicken).

(GAME2 Welle 2a) **Die glatte Figur** ([`skinfig.rs`](../apps/animtest/src/skinfig.rs)): dasselbe Skelett und vier Gelenke mehr
(Hals, zwei Zehen, Kiefer; für die Messung 40 mehr: drei je Finger, zehn im Gesicht, zusammen 60), ein Körper aus
verjüngten Röhren mit runden Enden und Ellipsoiden, die an den Gelenken ineinander übergehen (Haut, Hemd, Hose, Schuhe: vier
Teile), je Ecke die vier nächsten Knochen ihrer Form, gewichtet mit 1 / (d² + 4 · 10⁻⁴)² des Abstands zum Stück des Knochens.
Mehr nicht: Die echten Figuren modelliert Welle 2c. Die Bilder (`animtest --skin-pictures DIR`, PBR, Sonne mit Schatten, ohne
Umrisse) liegen in `Documents\JFLib-wip-archiv\g2w2-skin\`: `haut_gehen.png` und `haut_laufen.png` (je 8 Bilder eines Zyklus von
der Seite und von vorn), `haut_nah.png` (drei Augenblicke des Gehens, zweimal winken: der Ellbogen in beide Richtungen
gebeugt). Wo ein erhobener Arm die Seite des Rumpfs mitzog (das Gurtband des Linear Blend Skinning), nimmt der Rumpf jetzt nur
seine eigenen Knochen.

## Tests

`python build_rs.py test animtest` führt `apps/animtest/tests/check.uis` aus (`--check`, Windows und Linux). Die Referenzen in
[`refs.rs`](../apps/animtest/src/refs.rs) teilen keinen Code mit der Crate: 4 × 4-Matrizen zeilenweise ausmultipliziert, der
Arkuskosinus durch Halbieren auf dem Kosinus, slerp als Drehung um die Achse der relativen Drehung, die kubische Spline als
Bézier-Kurve nach de Casteljau.

| Gruppe | Prüft | Ergebnis |
| --- | --- | --- |
| `xform` | 2000 Fälle: `Transform::mul` gegen das Matrixprodukt (gleichförmige äußere Skalierung), `transform_point`, `to_matrix`, `from_matrix` zurück; slerp gegen die Drehung um die Achse der relativen Drehung, gleichförmige Winkelgeschwindigkeit (Winkel zu `a` = t mal der ganze), die Enden, der kürzere Weg (`-b` gibt dasselbe); nlerp ausgeschrieben; `yaw` gedrehter und geneigter Drehungen, `turn_y`, `wrap_angle`, `floor`; `RootMotion::then` assoziativ, `repeated(n)` gleich n-mal `then` | 28 009 Prüfungen, 0 falsch; slerp auf 10⁻¹², Matrizen auf 10⁻¹² |
| `hierarchy` | 400 zufällige Skelette mit 1 bis 40 Knochen (Eltern zufällig, gleichförmige Skalierungen, Blätter auch ungleichförmig): jede Modelllage gegen das ausmultiplizierte Produkt der Matrizen entlang der Kette; `model_from` nach Ändern eines Knochens Bit für Bit gleich `model`; `is_ancestor` gegen das Ablaufen der Eltern; eine zu kurze Pose (der Rest in Ruhe); vier verweigerte Skelette, `MAX_BONES` | 12 182 Prüfungen, 0 falsch |
| `sample` | 300 Spuren mit 2 bis 11 Schlüsseln: an den Schlüsseln Bit für Bit der Wert, dazwischen linear und Stufe; Drehungen um eine Achse gegen den Winkel in geschlossener Form; beliebige Drehungen gegen die Referenz-slerp; ein kubisches Polynom mit seiner Ableitung als Tangenten wird genau wiedergegeben (geschlossene Form); beliebige Tangenten gegen die Bézier-Form, auch für Drehungen; Schleifen (k Runden vorher und nachher, genau am Ende, zwei Dauern, kurz vor dem Ende, negative Zeiten), Klemmen; Knochen ohne Spur in Ruhe; acht verweigerte Spuren und Clips | 28 001 Prüfungen, 0 falsch; 10⁻¹¹ bis 10⁻¹² |
| `events` | 300 Clips mit 1 bis 7 Ereignissen (auch bei 0 und genau am Ende), zufällige Schrittweiten über bis zu sechs Runden (darunter Schritte über mehrere Runden): jedes Ereignis genau einmal je Runde gegen das Abzählen aller Runden, in zeitlicher Reihenfolge; geklemmt jedes genau einmal, das am Ende eingeschlossen; fünf Runden in einem Aufruf | 1200 Prüfungen, 0 falsch |
| `blend` | 400 Fälle mit 1 bis 20 Knochen: `blend` gegen die Rechnung von Hand, Gewicht 0 und 1, drei Posen nach Gewichten gegen gewichtete Mittel und die normierte Summe, zwei Gewichte Bit für Bit gleich `blend`; eine Maske aus einem Teilbaum gegen `is_ancestor`, Knochen außerhalb Bit für Bit unverändert; additiv: der Unterschied zurückaddiert gibt die Pose, mit Gewicht und Maske gegen die Rechnung von Hand | 25 740 Prüfungen, 0 falsch |
| `space` | `BlendSpace1D::weights` an den Punkten, in der Mitte, außerhalb, NaN; 1000 Werte: das gewichtete Mittel der zwei Punkte gibt den Wert zurück; verweigerte Mischräume | 1013 Prüfungen, 0 falsch |
| `machine` | ein Automat aus vier Zuständen mit `Above`, `Ended`, einem Übergang aus jedem Zustand mit `Set` und `After` ohne Überblenden, Schritte von 1/64 s (genaue Summen): der Übergang im Schritt, in dem seine Bedingung gilt; das Gewicht der Überblendung k · dt / Dauer und die Pose dazwischen; das Ereignis eines Clips mit Tempo 2 im 9. Schritt; `Ended` nach 16, `After(0,3)` nach 20 Schritten; eine unterbrochene Überblendung ohne Sprung; ein Mischraum aus 1 s und 0,5 s mit dem Zyklus 0,75 s und halber Rate unter seinem ersten Wert; verweigerte Automaten | 19 Prüfungen, 0 falsch |
| `root` | 200 Clips: eine gerade Strecke über zufällige Schritte und bis zu sieben Runden gegen D · t / T (geschlossene Form), ein Aufruf über alles, geklemmt eine Runde; die Wurzel über dem Ursprung; eine Kreisbahn mit Drehung: die Figur steht nach jedem Schritt bei p(t) mit der Richtung yaw(t) − yaw(0), über bis zu vier Runden gegen die Summe der gedrehten Runden; die Wurzel bei ihrer Gier der Zeit 0; ohne Wurzel und rückwärts keine Bewegung; ein Mischraum aus gehen und laufen über den Automaten: 2 s bei 0,7 bis 5 m/s gegen die gewichtete Rechnung | 1408 Prüfungen, 0 falsch; 10⁻⁹ m |
| `ik` | 1000 zufällige Ketten (Längen 0,2 bis 0,8, zufällige Drehungen und gleichförmige Skalierungen der Eltern): erreichbare Ziele auf 10⁻⁹ der Kettenlänge getroffen, das Knie auf der Seite des Pols und in seiner Ebene, die Längen bleiben, das obere Gelenk bleibt; außer Reichweite gestreckt zum Ziel, das Knie auf der Linie; zu nah gefaltet; die Modelllagen danach gleich einem frischen `model`; Gewicht 0 ändert nichts; `align`; verweigerte Ketten | 6740 Prüfungen, 0 falsch |
| `look` | 1000 Fälle mit zufälligen Achsen und Grenzen, Ziele innerhalb und außerhalb der Grenzen: innerhalb zeigt die Achse genau auf das Ziel (10⁻⁹), außerhalb `limited` und die Winkel genau an der Grenze; die neue Achse im alten Rahmen hat Gier und Nicken der Grenze; Gewicht 0,5 halbiert; Hals und Kopf (`look_chain`) treffen das Ziel, wo der Kopf nicht begrenzt ist; verweigerte Achsen | 4623 Prüfungen, 0 falsch |
| `gltf` | eine Datei aus diesem Test (Armatur mit Hüfte, Rücken, Kopf, Bein; ein Mesh mit Skin, zwei Morph-Zielen und eigenen Gewichten des Knotens; ein Knoten mit Matrix; ein Mesh mit flachen Normalen und einem Ziel; drei Skins; zwei Animationen mit allen drei Interpolationen, `float` und jeder normierten Ganzzahl, einem Zeit-Accessor mit Schrittweite, einer dünn besetzten Ausgabe, einem Kanal ohne Knoten, einem mit `pointer`): jede Zahl Bit für Bit wie geschrieben, als `.glb` und als `.gltf` mit Puffer daneben gleich; die Ziele mit den geteilten Ecken; dieselbe Datei ohne diese Teile gibt dieselben Meshes, Knoten und Szenen; `write_document` verweigert | 33 Prüfungen, 0 falsch |
| `interp` | beide Animationen als Clips eines `Rig` der Armatur, an 400 Zeiten von −0,2 bis 1,4 s gegen glTFs Formeln, im Test aus den geschriebenen `f32`-Zahlen gerechnet (Stufe, linear, slerp, Hermite; normierte Ganzzahlen nach glTF umgerechnet) | 4404 Prüfungen, 0 falsch; Drehungen auf 10⁻¹¹ |
| `rig` | `Rig::from_skin`: Knochen und Eltern, die Basis der Armatur, Basis · Modelllage jedes Knochens gegen die Weltmatrix der Datei (10⁻¹²); ein Skin mit einem Knoten zwischen zwei Gelenken; Gelenke unter verschiedenen Knoten verweigert; `from_node` über alle sechs Knoten | 19 Prüfungen, 0 falsch |
| `broken` | 46 gebrochene Regeln, je eine (Gelenke leer, fremd, doppelt, negativ; Wurzel fremd, über keinem Gelenk; Bindematrizen falschen Typs, zu wenige, fremd; ein Skin als Zahl; Skin eines Knotens fremd, ohne Mesh; Gewichte falscher Zahl, ohne Morph-Ziele, als Text; Mesh-Gewichte falscher Zahl; ein Ziel falscher Länge, als Text, als Objekt, als `VEC2`; Primitive mit 2 und 0 Zielen; Animationen ohne Sampler oder Kanäle; Interpolation `QUADRATIC`; Zeiten rückwärts, unter 0, gleich, `VEC2`, `short`, NaN; Ausgabe `MAT4`, vier Werte für drei Schlüssel, normierte Bytes für eine Verschiebung, fremd; ohne Eingabe; Kanal mit fremdem Sampler oder Knoten, ohne Ziel, ohne Pfad, Drehung über `VEC3`, Gewichte ohne Morph-Ziele, doppelt, auf einem Knoten mit Matrix; Spline mit einem Wert je Schlüssel; eine Animation als Text; 2 · 10⁹ Werte ohne Pufferansicht): jede lädt, mit der erwarteten Art in `animation_error`, leeren Listen, einer Notiz und dem Rest wie zuvor; `animation_values` 50 gibt `Limit`; 1539 abgeschnittene Dateien; 1500 mit 1 bis 6 geänderten Bytes, was lädt, wird in Clips umgewandelt und abgetastet | 50 Prüfungen, 0 falsch; abgeschnitten keine lädt; geändert 106 laden (26 ohne ihre Animationen), 1394 Fehler, keine Panik |
| `skin` (GAME2 Welle 2a) | 2000 Fälle: `joint_palette` gegen das Produkt Modelllage · inverse Bindematrix (`refs.rs`, auch Knochen außerhalb der Modelllagen und Gelenke ohne Knochen); `skin_bones` an einem Skin, dessen Gelenke anders geordnet sind als die Knochen; mit GPU: die glatte Figur (20 Gelenke, 10 328 Dreiecke) 1e6 vom Ursprung, 16 Bilder des Gehens über `SkinnedFigure::update`, die Ecken der posierten Meshes zurückgelesen gegen Linear Blend Skinning hier (4 × 4-Produkte aus `refs.rs`), die Lagen der Instanzen, `remove` | 16 068 Prüfungen, 0 falsch; die Ecken auf 6,5 · 10⁻⁶ m (die 16-Bit-Gewichte der GPU) (RTX 2070 SUPER, Iris Xe, T500, HD 610, Apple M2, llvmpipe in WSL) |
| `figure` | 2000 Fälle: `part_transform` gegen das Produkt Ort · Knochen · Versatz (Position in `f64` auf 10⁻⁹), die 18 Teile der Demo-Figur nach 37 Schritten gegen die Ecken ihrer Kästen, Knochen für Knochen aus den lokalen Lagen gerechnet; mit GPU: die Figur in einer Szene, die Lagen der Instanzen zurückgelesen (`Scene::transform`) gleich den geschriebenen, ein Update ohne Änderung schreibt nichts, ein bewegter Knochen nur seine Teile, ein Schritt alle; ein Teil an einem fehlenden Knochen am Ort; `remove`; ein NaN-Knochen wird gezählt, der Rest geschrieben | 4044 Prüfungen, 0 falsch (RTX 2070 SUPER, llvmpipe in WSL, Apple M2) |

Zusammen 117 485 Prüfungen in 15 Gruppen, auf Windows, Linux und macOS (M2) alle bestanden; im Browser (Node, ohne
WebGPU: der GPU-Teil der Gruppe `figure` übersprungen) 117 459, alle bestanden. (GAME2 Welle 2a) Mit `skin` 133 553 in 16
Gruppen auf Windows, alle bestanden; die Gruppe `skin` auch unter Linux (WSL, ThinkPad, Fedora) und auf dem M2; die
Prüfsummen unverändert, auf Windows, Linux und macOS.

## Prüfsummen

`animtest --checksum` faltet die Bits (FNV-1a über `f64::to_bits`) zweier Läufe in je eine Zahl. Die erste
(`animtest checksum=`): die Demo-Figur 20 s bei 60 Hz (`Walker`, siehe `--trace`): 1 s stehen, auf 1,4 m/s und 4 m/s
beschleunigen, langsamer werden, stehen, sich um 90° drehen, mit 1,1 m/s weitergehen und dabei winken; über unebenem Boden
mit einer Stufe von 12 cm, die Füße mit IK auf dem Boden, der Kopf ab 4 s auf einen Punkt gerichtet; je Takt die
Modelllage jedes Knochens, Ort, Richtung, die Bewegung aus der Wurzel und die Ereignisse, zusammen 201 762 Werte. Die zweite
(`animtest gltf checksum=`): die Testdatei der glTF-Gruppen gelesen, beide Animationen als Clips an je 300 Zeiten abgetastet,
36 159 Werte.

| Ziel | Build | Figur | glTF | `--check` |
| --- | --- | --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung und Release | `2f9d553c89116990` | `6bad68ba2a7e6aa1` | 117 485 bestanden |
| Linux x86-64 (glibc, WSL Ubuntu 24.04), Rust 1.100 | Entwicklung | `2f9d553c89116990` | `6bad68ba2a7e6aa1` | 117 485 bestanden (GPU: llvmpipe) |
| macOS ARM64 (Mac mini M2, macOS 27.2.1), Rust 1.98.1 | Entwicklung und Release | `2f9d553c89116990` | `6bad68ba2a7e6aa1` | 117 485 bestanden (GPU: Apple M2) |
| WebAssembly in Node 22 (V8): einfach, SIMD, Threads | Entwicklung | `2f9d553c89116990` | `6bad68ba2a7e6aa1` | 117 459 bestanden (ohne GPU) |

Zwei Prozessorarchitekturen, zwei Rust-Versionen, zwei Optimierungsstufen und WebAssembly geben dieselben Bits. Nicht gelaufen:
Android (`animtest` gebaut für arm64-v8a, nicht gestartet), iOS, Windows auf ARM64.

## Messwerte

`animtest --bench --runs 5` im Release-Build, Mediane. 100 Demo-Figuren mit je 18 Teilen, jede mit eigener Geschwindigkeit
(0; 0,8; 1,4; 2,5; 4 m/s) und Phase, ein Drittel winkt, alle blicken auf einen Punkt und stehen mit den Füßen auf dem
unebenen Boden; 120 Bilder je Lauf. „Automat“ ist `Machine::step` und `pose` (Abtasten und Mischen von ein bis zwei Clips,
Überblenden), die Schicht und `Skeleton::model`; „IK“ das Aufsetzen der Füße (zwei `two_bone`, zwei `align`, die Höhe des
Bodens) und der Blick (`look_chain` über Rumpf und Kopf); „Teile“ die 1800 Lagen aus Ort · Knochen · Versatz; danach
`Figure::update` (render3ds `set_transform` je bewegtem Teil) und `Scene::prepare` (was sich geändert hat, zur GPU).

| Messung je Bild, 100 Figuren | M2, macOS (Release) | Ryzen 5 3600, Windows (Release, unter Last) |
| --- | ---: | ---: |
| Automat, Schicht, Modellraum | 247 µs | 426–564 µs |
| IK (Füße, Blick) | 245 µs | 310–404 µs |
| Lagen der Teile | 30 µs | 53–65 µs |
| zusammen auf der CPU (je Figur) | 522 µs (5,2 µs) | 882–939 µs (8,8–9,4 µs) |
| `Figure::update`, 1800 Teile (je Teil) | 40 µs (0,022 µs) | 58–65 µs (0,032–0,036 µs) |
| `Scene::prepare` danach | 43 µs | 77 µs |

Der Windows-Rechner lief dabei unter der Last anderer Agenten (69 % vor dem Start); der Mac hatte eine Last um 5. Hundert
Figuren mit IK kosten also ein halbes bis ein Millisekunde eines Kerns je Bild, rund 3 bis 6 % eines Bildes bei 60 Hz. Den
größten Teil nimmt slerp (ein `atan2` und drei Sinus aus `rt`s portabler Mathematik je Drehspur und Clip); ferne Figuren
seltener zu posieren oder sie ohne IK zu lassen, spart das meiste.

## Was nicht getestet ist

- Die Ziele, die nicht liefen: Android (gebaut, nicht gestartet), iOS, Windows auf ARM64, andere JavaScript-Engines
  als V8; der GPU-Teil von `figure` im Browser (Node hat kein WebGPU).
- Nicht gleichförmige Skalierung über gedrehten Kindern: Lagen setzen sich ohne Scherung zusammen, geprüft ist der genaue
  Fall (gleichförmig, ungleichförmig nur an Blättern). Gespiegelte Knochen (negative Skalierung).
- Echte Dateien aus Blender oder anderen Werkzeugen: die glTF-Tests nehmen nur selbst geschriebene Dateien (keine Downloads).
  Skins mit Hunderten Gelenken, Animationen mit Zehntausenden Schlüsseln.
- Der Zustandsautomat mit vielen Zuständen und Übergängen, Übergänge zwischen Mischräumen mit gleicher Phase, Ketten von
  Unterbrechungen schneller als eine Überblendung (geprüft ist eine).
- IK mit Ketten, deren Knochen nicht gleichförmig skaliert sind; Ziele genau auf der Achse (Pol auf der Linie zum Ziel:
  der Rückfall auf die alte Kniebeuge ist nur durch Zufallsfälle abgedeckt).
- Wie es aussieht: Die Bilder prüft der Nutzer; das Gefühl von Gehen und Laufen in einem Spiel erst mit Spiel 2.

## Was nicht gebaut ist

- Skinning auf der GPU (Spiel 3, Stil 2), die Eckattribute `JOINTS_n` und `WEIGHTS_n`, Morph-Ziele anwenden; Ragdolls aus
  einem Skelett (die Gelenke sind in `lib/physics` da, der Bau aus `lib/anim` noch nicht).
- 2D-Mischräume (Geschwindigkeit und Richtung), Synchronisationsgruppen über Zustände hinweg, Unterzustände und Ebenen im
  Automaten, Kurven der Überblendung außer linear.
- IK mit mehr als zwei Knochen (FABRIK, CCD), Grenzen der Gelenke in der IK, ein Blick von den Augen statt vom Drehpunkt des
  Kopfes; ein fertiges Rezept „Füße auf den Boden“ in der Crate (heute in der Demo, `Walker::plant_feet`).
- Eine Komponente für die Welt von `lib/game` (Figuren wie `ModelRef` über die Brücke), Detailstufen der Animation (ferne
  Figuren seltener), Kompression von Clips, Clips aus JFScript (die echten Figuren von Spiel 2 kommen später von dort).
