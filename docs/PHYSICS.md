# PHYSICS -- Kollision für Spiele

`lib/physics` (`jflib-physics`, in der Fassade `jflib::physics`) ist die Physik der Spiel-Engine ([GAME.md](GAME.md), Stufe G7c,
Entscheidung E5: eine eigene, keine Portierung). Formen (Kugel, Kapsel, Quader, konvexe Hülle, statisches Dreiecksnetz), eine
Breitphase (ein fester BVH je Netz, dynamische AABB-Bäume für die Körper) und die Abfragen, aus denen Treffer und der
Character-Controller entstehen: Strahlen (erster Treffer und alle), bewegte Formen mit Zeitpunkt, Normale und Kontaktpunkt,
Überlappung, Kontakte mit Eindringtiefe, der nächste Punkt. Ohne GPU und ohne Betriebssystem (`#![no_std]`,
`#![forbid(unsafe_code)]`, keine fremden Crates, abhängig nur von `rt`): Der Server von Spiel 1 rechnet ohne Fenster, unter
Linux statisch ohne libc. Und vor allem **bitgleich auf allen Zielen**, damit die Vorhersage eines Clients genau das rechnet,
was der Server rechnet (G7e).

Stand: G7c Teil 1 (Formen, Breitphase, Abfragen, Prüfsummen) und Teil 2: der kinematische Character-Controller
([Der Character-Controller](#der-character-controller)) und eine einzige portable Wurzel in `rt`. Seit G7h Teil 2, Welle 4
bewegte Plattformen und `World::set_shape` ([Bewegte Plattformen](#bewegte-plattformen)). Seit U18 (ROADMAP
Abschnitt 13) die Starrkörper mit Kontakten und Gelenken ([Starrkörper](#starrkörper)), der Teil „Physik 2“ von G7i. Seit Spiel 2,
Welle 1b Fahrzeuge auf den Starrkörpern ([Fahrzeuge](#fahrzeuge)), und die Bewegung der Körper einer `Simulation` trägt
und schiebt den Character-Controller, wenn das Spiel es einschaltet.

| Teil | Wo |
| --- | --- |
| Vektoren, Drehungen, Lagen, Boxen; Wurzel, sin, cos, atan2 | [`math.rs`](../lib/physics/src/math.rs) |
| Formen | [`shape.rs`](../lib/physics/src/shape.rs), Hülle: [`hull.rs`](../lib/physics/src/hull.rs), Netz: [`mesh.rs`](../lib/physics/src/mesh.rs) |
| Breitphase | BVH der Netze: [`bvh.rs`](../lib/physics/src/bvh.rs); dynamischer Baum: [`tree.rs`](../lib/physics/src/tree.rs) |
| Schmalphase | GJK, EPA, Cast: [`gjk.rs`](../lib/physics/src/gjk.rs); Stützfunktionen: [`convex.rs`](../lib/physics/src/convex.rs); Strahlen: [`ray.rs`](../lib/physics/src/ray.rs) |
| Abfragen | eine Form gegen eine: [`query.rs`](../lib/physics/src/query.rs); über alle Körper: [`world.rs`](../lib/physics/src/world.rs) |
| Character-Controller | [`character.rs`](../lib/physics/src/character.rs) |
| Starrkörper, Kontakte, Gelenke | [`sim.rs`](../lib/physics/src/sim.rs), [`solver.rs`](../lib/physics/src/solver.rs), [`manifold.rs`](../lib/physics/src/manifold.rs), [`joint.rs`](../lib/physics/src/joint.rs), [`mass.rs`](../lib/physics/src/mass.rs) ([Starrkörper](#starrkörper)) |
| Fahrzeuge | [`vehicle.rs`](../lib/physics/src/vehicle.rs) ([Fahrzeuge](#fahrzeuge)) |
| Tests, Prüfsummen, Messung | [`apps/physicstest`](../apps/physicstest/README.md): Referenzen [`refs.rs`](../apps/physicstest/src/refs.rs), Gruppen [`tests.rs`](../apps/physicstest/src/tests.rs), der Controller [`character.rs`](../apps/physicstest/src/character.rs), die Fahrzeuge [`vehicle.rs`](../apps/physicstest/src/vehicle.rs), [`checksum.rs`](../apps/physicstest/src/checksum.rs), [`bench.rs`](../apps/physicstest/src/bench.rs), im Browser [`tests/web.mjs`](../apps/physicstest/tests/web.mjs) |

## Ein Beispiel

```rust
use jflib::physics::{Filter, Iso, Shape, TriMesh, Vec3, World};

// die Karte: dieselben f32-Positionen und Indizes wie ein Mesh von render3d
let karte = TriMesh::new(&positionen, &indizes).expect("gültige Indizes");
let mut welt = World::new();
welt.add(Shape::mesh(karte), Iso::IDENTITY);
let figur = welt.add(Shape::capsule(0.5, 0.3), Iso::at(Vec3::new(0.0, 1.0, 0.0)));

// Hitscan: der erste Körper auf 100 m, ohne die eigene Figur
let auge = Vec3::new(0.0, 1.7, 0.0);
if let Some((koerper, treffer)) = welt.ray_cast(auge, Vec3::new(0.0, 0.0, -1.0), 100.0, &Filter::ALL.excluding(figur)) {
    // treffer.t (Meter bei einer Richtung der Länge 1), treffer.point, treffer.normal, treffer.triangle
}

// die Kapsel um die Bewegung dieses Takts verschieben: wo sie zuerst etwas berührt
let schritt = Vec3::new(0.1, -0.05, 0.0);
if let Some((_, k)) = welt.cast(&Shape::capsule(0.5, 0.3), &Iso::at(Vec3::new(0.0, 1.0, 0.0)), schritt, &Filter::ALL.excluding(figur)) {
    // bis k.fraction der Bewegung gehen, an k.normal entlanggleiten; k.depth > 0: steckte schon drin
}
welt.set_iso(figur, Iso::at(Vec3::new(0.1, 0.95, 0.0)));
```

## API-Überblick

- **Mathematik** (`physics::math`, die Typen auch an der Wurzel): `Vec3` (f64; `dot`, `cross`, `length`, `try_normalize`,
  `normalize_or_zero`, `min`, `max`, `abs`, `lerp`, `any_perpendicular`, Operatoren; `From<[f64; 3]>`, `From<[f32; 3]>`),
  `Quat` (x, y, z, w wie render3d; `from_axis_angle`, `from_yaw_pitch`, `from_rotation_arc`, `mul`, `rotate`,
  `inverse_rotate`, `normalize`, `conjugate`, `to_mat3`, `from_f32`, `to_f32`), `Mat3`, `Iso { pos, rot }` (erst drehen, dann
  verschieben; `transform_point`, `inverse_transform_point`, `mul`, `inv_mul`), `Aabb`. Funktionen: `sqrt` (korrekt gerundet,
  `rt::fx::sqrtd`), `sqrt_portable` (`rt::fx::sqrt_portable`), `sin`, `cos`, `sincos` (Sinus zuerst), `atan2`, `min`, `max`,
  `clamp`.
- **Formen**: `Shape::{Sphere { radius }, Capsule { half_height, radius }, Box { half }, Hull(Arc<ConvexHull>),
  Mesh(Arc<TriMesh>)}` mit `sphere`, `capsule`, `cuboid`, `hull`, `hull_from_points`, `mesh`, `is_convex`, `margin`,
  `aabb(&Iso)`. Die Kapsel steht auf der Y-Achse. `ConvexHull::new(&[Vec3]) -> Result<_, HullError::{Count, NotFinite,
  Flat}>` (4 bis `MAX_HULL_POINTS` = 65 536 Punkte), `points`, `faces`, `planes`, `support`, `volume`, `tolerance`, `aabb`.
  `TriMesh::from_heights(nx, nz, spacing, hoehen)` (ein [Höhenfeld](#höhenfelder-game2-engine-welle-1); `set_heights`, `heights() -> Option<&HeightGrid>`),
  `TriMesh::new(&[[f32; 3]], &[u32])`, `with_options(.., &MeshOptions { active_edge_cos, max_leaf })`, `MeshError::{IndexCount,
  IndexRange, NotFinite}`, `triangle_count`, `stored_triangle_count`, `vertices`, `aabb`, `nodes` (`BvhNode`), `depth`,
  `triangles()`, `edge_flags(id)`, `memory_bytes`; `ACTIVE_EDGE_COS` (cos 5°), `MAX_TRIANGLES` (2^28).
- **Welt**: `World::new()` (Rand 0,05 m um bewegte Körper), `with_margin`, `add(shape, iso) -> BodyId` (Ebene 1),
  `add_with_layers`, `remove`, `body(id) -> Option<&Body { shape, iso, layers, user, is_moving(), moved_from() }>`, `set_iso`,
  `set_moving(id, von, nach)` (ein Körper, den das Spiel bewegt), `set_shape`, `set_layers`, `set_user`, `len`, `bodies()`,
  `trees()`. Abfragen: `ray_cast(origin, dir, max_t, &Filter) -> Option<(BodyId, RayHit)>`,
  `ray_cast_all(.., &mut Vec<(BodyId, RayHit)>)`, `cast(&shape, &iso, motion, &Filter) -> Option<(BodyId, CastHit)>`,
  `overlap(&shape, &iso, &Filter, &mut Vec<BodyId>)`, `contacts(&shape, &iso, margin, &Filter, &mut Vec<(BodyId, Contact)>)`,
  `closest_point(point, max_dist, &Filter) -> Option<(BodyId, PointHit)>`. `Filter { mask, exclude }` (`Filter::ALL`,
  `Filter::mask(m)`, `.excluding(id)`), `BodyId` (Index und Generation, geordnet). Für Landschaften aus Zehntausenden Körpern
  `settle()`, für viele kurze Strahlen an einer Stelle `Nearby` (`look`, `ray_cast`), `still_stamp()`
  ([Viele stille Körper](#viele-stille-körper)).
- **Eine Form gegen eine** (`physics::query`): `ray`, `ray_all`, `cast`, `separation` (Abstand oder Eindringtiefe, beide
  Punkte, Normale), `intersects`, `contacts`, `closest_point`; `query::brute::*` dasselbe ohne den Baum eines Netzes.
  Ergebnisse: `RayHit { t, point, normal, triangle }`, `CastHit { fraction, point, normal, triangle, depth }`, `Contact {
  point, normal, depth, triangle }`, `Separation { distance, point_a, point_b, normal, triangle }`, `PointHit { point,
  distance, inside, triangle }`; `NO_TRIANGLE` bei allem außer Netzen. `CAST_SKIN` (1 µm), `cast_fallbacks()` (Statistik).
- **Character-Controller**: `CharacterController::new(CharacterParams)`, `step(&state, &world, &filter, &input, dt) ->
  (CharacterState, StepEvents)`, `params`, `jump_speed`, `walkable_y`, `walkable`, `height`, `capsule`, `capsule_iso`;
  `CharacterState { position, velocity, crouched, grounded, ground_normal, ground_body }` (`new`), `CharacterInput { wish,
  run, jump, crouch }`, `StepEvents { landed, impact_speed, jumped, left_ground, hit_ceiling, walls, stepped_up, snapped_down,
  stand_blocked, pushed_out, casts, carried_by, carried, turned, pushed, crushed }` (`walls()`, `wall_count()`; die letzten
  fünf seit den [bewegten Plattformen](#bewegte-plattformen)), `Touch { body, point, normal, triangle }`,
  `MAX_WALL_TOUCHES` ([Der Character-Controller](#der-character-controller)).
- **Starrkörper**: `Simulation`, `RigidBody`, `MassProps`, die Gelenke und Ereignisse ([Starrkörper](#starrkörper), API).
- **Fahrzeuge**: `Simulation::add_vehicle`, `VehicleParams`, `WheelParams`, `Tyre`, `Engine`, `Gearbox`, `WheelCast`,
  `VehicleInput`, `Vehicle`, `WheelState`; `Simulation::set_world_motion` ([Fahrzeuge](#fahrzeuge), API).
- **Bäume**: `DynamicTree` (`insert`, `remove`, `update`, `query`, `ray`, `height`, `validate`) und `BvhNode` sind öffentlich,
  damit Tests und spätere Stufen sie sehen; die Welt verwaltet sie selbst.

Konventionen: Meter, rechtshändig, Y oben. Normalen sind Einheitsvektoren und zeigen von dem getroffenen Körper zur
Abfrageform (bei Strahlen gegen den Strahl). Konvexe Formen sind massiv: Ein Strahl, der innen beginnt, trifft bei t = 0 mit
der Normale gegen den Strahl, ein Punkt innen hat den Abstand 0. Dreiecke haben zwei Seiten. Die Abfrageform eines Casts, einer
Überlappung, eines Kontakts muss konvex sein (ein Netz als Abfrageform gibt nichts). Der erste Treffer ist das kleinste
(t, Körper, Dreieck), Listen sind nach Körper und Dreieck sortiert (Strahlen zuerst nach t).

## Entscheidungen

### f64 für alles, f32 für die Ecken eines Netzes

Positionen, Drehungen und alle Rechnungen sind `f64`. Gründe: render3d hält Positionen auf der CPU schon in `f64` (mit einem
Ursprung für die GPU), spätere Stufen wollen große Welten (G7j), und die Physik soll dafür ihren Ursprung nicht verschieben
müssen; GJK und EPA brauchen Reserve in der Genauigkeit (Abstände nahe 0, Richtungen aus kleinen Differenzen). Skalar kostet
`f64` auf x86-64, ARM64 und in WebAssembly so viel wie `f32`; SIMD nutzt die Crate nicht. Die Ecken eines Netzes sind `f32` im
eigenen Rahmen des Netzes (wie die Meshes von render3d), dessen Lage `Iso` mit `f64` setzt: das spart Speicher, und die Boxen
des BVH sind damit exakt in `f32`.

Bereich und Genauigkeit:

| Größe | Wert |
| --- | --- |
| Abstand zweier `f64` bei 1 km / 100 km / 1000 km | 1,1 · 10⁻¹³ / 1,5 · 10⁻¹¹ / 1,2 · 10⁻¹⁰ m |
| Toleranz eines Casts (Lücke am Ziel) | 1 · 10⁻⁹ m; zwischen zwei Formen ohne Radius `CAST_SKIN` = 1 · 10⁻⁶ m |
| GJK hört auf, wenn ein neuer Stützpunkt den Abstand um weniger als | 10⁻¹² relativ |
| dieselbe Szene bei 10⁶ m verschoben | dieselben Casts auf 10⁻⁸ m (Test `edge`) |
| Raster der Ecken eines Netzes (f32) 1 km / 4 km / 16 km vom Ursprung des Netzes | 0,06 / 0,24 / 0,98 mm |

Abfragen rechnen im Rahmen der Zielform: Die große Zahl der Weltposition fällt einmal weg (in der relativen Lage), nicht in
jedem Stützpunkt. Bis 10⁶ m vom Weltursprung bleiben die Toleranzen im Nanometerbereich. Netze sollten nicht weiter als etwa
4 km von ihrem eigenen Ursprung reichen (eine Karte in Stücken mit eigener `Iso`), sonst werden ihre Ecken gröber als ein
Viertelmillimeter.

### Bitgleich auf allen Zielen

- **Nur `+ − × ÷` und korrekt gerundete Wurzeln** auf `f64`. Rust zieht `a * b + c` nie zu einem FMA zusammen, `mul_add`
  kommt nicht vor. `math::sqrt` ist `rt::fx::sqrtd`: auf x86-64 und ARM64 die Wurzel des Prozessors (`sqrtsd`, `fsqrt`), im
  Browser und im x86-64-Emulator von Android `rt::fx::sqrt_portable`: vier Newton-Schritte in `f64` aus einer Schätzung über
  die Bits, dann ein Test auf der Mantisse in 128-Bit-Ganzzahlen ((R − ½)² < X ≤ (R + ½)²), der den richtigen Nachbarn wählt.
  IEEE 754 verlangt die korrekt gerundete Wurzel, also ist das Ergebnis überall dasselbe; Sonderwerte (±0, Unendlich, NaN,
  negative Zahlen) gibt sie wie `sqrtsd`, NaN eingeschlossen. Bis G7c Teil 1 hatten `lib/physics` und `lib/geom` je eine
  Kopie davon und `rt` im Browser eine Wurzel Bit für Bit (fünf- bis elfmal langsamer, [Messwerte](#messwerte)); seit Teil 2
  gibt es die eine in `rt` (vom Nutzer entschieden am 18.11.2026), `physics::math::sqrt_portable` und
  `geom::math::sqrt_portable` reichen sie durch. Geprüft gegen eine Ganzzahl-Wurzel der Tests (`refs::sqrt_ref`) an rund
  1,5 Mio. Eingaben, Bit für Bit mit NaN: Sonderwerte, zufällige Bitmuster über alles, Subnormale, jede Zweierpotenz mit
  Nachbarn, Quadrate k²·4ʲ mit Nachbarn, die schwersten Fälle (Doubles nächst am Quadrat eines Mittelpunkts).
- **sin, cos, atan2** kommen aus `rt`s portabler Mathematik (`portable/math.rs`, auf ein halbes ulp genau, ARM64.md, ARM2),
  auf x86-64 ausdrücklich nicht aus `rt::x87`, das dort die x87-Einheit ist. Die Abfragen selbst brauchen sie nicht; sie sind
  für die Drehungen eines Controllers da (`Quat::from_axis_angle`, `from_yaw_pitch`).
- **Keine ungeordneten Container, keine Threads, keine Uhr.** Sortiert wird mit eindeutigen Schlüsseln (bei Gleichstand der
  Index), jede Schleife hat eine feste Grenze, jede Wahl einen Gleichstandsbrecher.
- **Ergebnisse hängen nicht von den Bäumen ab.** Ein erster Treffer ist das kleinste (t, Körper, Dreieck), über alle Kandidaten
  in beliebiger Reihenfolge. Die Tests prüfen das Bit für Bit gegen Schleifen über alle Körper und Dreiecke; eine andere Form
  des Baums (die Aufteilung der Welt auf drei Bäume kam spät dazu) ließ die Prüfsumme unverändert. Ein Client, der nur einen
  Teil der Körper des Servers kennt, bekommt dieselben Antworten, wo nur diese Körper beteiligt sind, solange sie dieselben Ids
  haben (bei exakt gleichem t entscheidet die Id).
- **Geprüft** mit einer Prüfsumme über die Bits aller Ergebnisse fester Szenarien ([Prüfsummen](#prüfsummen)), auch zwischen
  Entwicklungs- und Release-Build (fat LTO).

### Schmalphase: GJK, EPA, Cast

- **GJK** (Gilbert, Johnson, Keerthi) für Abstände zwischen konvexen Formen, mit Ericsons Voronoi-Regionen für Strecke, Dreieck
  und Tetraeder. Jede Form ist ein Kern mit Stützfunktion (Punkt, Strecke, Quader, Hülle, Dreieck) und ein Rand (der Radius von
  Kugel und Kapsel). Der Rand bleibt außerhalb von GJK: Kugeln und Kapseln sind damit exakt rund, und ihre Kerne sind bei
  Berührung noch einen Radius auseinander, was jeden Cast gut konditioniert.
- **Der nächste Punkt eines Dreiecks** (der Schritt von GJK mit drei Punkten): Ericsons Voronoi-Regionen, die Tripelprodukte der
  Gewichte (va = n · (b × c) mit n = ab × ac) aber aus Kreuzprodukten, die Fläche als Projektion des Ursprungs auf die Ebene
  (seit dem 6.12.2026). Ericson bildet sie mit der Identität von Lagrange aus Skalarprodukten (vc = d1 d4 − d3 d2); das löscht
  Produkte der Größe |ab| |ac| |a|² aus, die Gewichte irren um rund ε |a|² |ab| |ac| / |n|², die Kreuzprodukte um ε |a|² / |n|:
  um den Sinus des Dreieckswinkels weniger. Lange, dünne Dreiecke fern vom Ursprung entstehen auf jeder Fläche einer großen Form
  (ein Quader von 400 m, die Breite eines kleinen Quaders); dort irrte die Identität um Zentimeter, und GJK hielt neben dem
  nächsten Punkt an. Kein Tor zwischen beiden Wegen hielt die alten Bits und war genau: Auch in den Szenen der Prüfsummen
  (Formen um 1 m) wich die Identität bei rund 300 Dreiecken um mehr als 100 ε |a| ab.
- **GJK meldet keine Überlappung mehr, nachdem es eine trennende Ebene gesehen hat**: Ein Stützpunkt w mit v · w > 0 legt die
  ganze Differenz jenseits von v · w / |v|. GJK hört auf, wenn |v|² − v · w unter 10⁻¹² |v|² fällt; v trägt aber Rundung von der
  Größe der Punkte der Differenz (ε |w|), v · w also rund ε |w|², und unter einer Lücke von etwa |w| √(ε / 10⁻¹²) greift diese
  Grenze nie (1,5 cm zwischen Formen von 1 m, Meter zwischen Quadern von einigen hundert Metern). GJK nahm dann weitere Punkte
  derselben Fläche, und ein vierter in ihrer Ebene ergab ein flaches Tetraeder, das den Ursprung durch Rundung „enthielt“: eine
  Überlappung, die EPA zu 3,4 m machte. Nach einer solchen Ebene (weiter als 10⁻¹² m) gilt das, wie ein v nahe 0, nicht mehr als
  Überlappung; der Simplex davor ist so nah, wie es geht. In den Szenen der Prüfsummen geschah das einmal (eine Hülle 11 µm über
  einem Dreieck der Karte, die als Überlappung galt).
- **EPA** aus dem letzten Simplex von GJK, wenn sich die Kerne überlappen: ein Polyeder in der Minkowski-Differenz, je Schritt
  die nächste Fläche, ihr Stützpunkt, die sichtbaren Flächen weg, der Horizont neu verbunden. Eine flache Differenz (der
  Mittelpunkt einer Kugel genau in der Ebene eines Dreiecks) hat keinen Tetraeder; dann ist die Normale die der Ebene, auf der
  Seite eines Hinweises (Mitte gegen Mitte).
- **Cast** (eine Form bewegt sich gerade gegen eine andere): GJK-Strahlwurf mit konservativem Vorrücken (van den Bergen 2004,
  wie Box2Ds `b2ShapeCast`, hier in 3D): Die Stützebene der Differenz in Richtung des nächsten Punkts begrenzt den Abstand für
  jeden späteren Zeitpunkt, die Zeit rückt bis dahin vor, wo diese Grenze den Zielabstand erreicht, und nie über den ersten
  Kontakt hinaus. Ziel ist der Radius der beiden Formen, zwischen zwei Formen ohne Radius `CAST_SKIN`: Ein positiver Abstand
  hält die Richtung der nächsten Punkte definiert. Ein Vorrücken beginnt einen neuen Simplex; eine Ebene, die keinen Schritt
  mehr erlaubt (Rundung), ändert nichts, GJK rechnet bei dieser Zeit weiter. Bleibt GJK hängen oder gehen die 64 Schritte aus,
  übernimmt ein Newton-Verfahren auf dem Abstand: Er ist entlang einer geraden Bewegung eine konvexe Funktion der Zeit mit der
  Steigung n · r, also kommen Newton-Schritte von unten nie über den ersten Kontakt und konvergieren quadratisch. In allen Tests
  zusammen geschah das einmal; mit den Rädern als Zylinderhüllen 49 761-mal, seit dem genaueren Dreieck (oben) 18-mal.
- **Kontakt am Start**: Berühren oder überlappen sich die Formen schon, meldet ein Cast einen Treffer bei 0 genau dann, wenn
  die Bewegung tiefer hineinführt (n · r < 0, mit der Normale aus GJK oder EPA). Weil der Abstand konvex in der Zeit ist, wird
  er bei n · r ≥ 0 nie kleiner: Gleiten an einer Fläche und Weggehen sind frei, ohne dass die Form erst um einen Rand
  abgehoben werden muss. Wer aus einer Überlappung heraus muss, fragt `contacts`.
- **Strahlen** analytisch: Kugel in der stabilen Form aus Ray Tracing Gems (Kap. 7, ohne b² − c), Kapsel als Zylinder und zwei
  Kugeln, Quader mit Slabs, Hülle durch Schneiden mit ihren Ebenen, Dreieck wasserdicht nach Woop, Benthin und Wald (JCGT 2013):
  Die Kantenfunktionen einer gemeinsamen Kante sind in beiden Dreiecken dieselben Produkte, kein Strahl rutscht zwischen zwei
  Dreiecken durch, ein Strahl genau auf einer Kante trifft beide.
- **Nicht SAT** für die Paare: GJK deckt alle Paare einschließlich der Hüllen einheitlich ab. Trennachsen nutzt nur die Referenz
  der Tests.

### Netze, Nähte und aktive Kanten

Jedes Dreieck wird als das geschlossene Dreieck getestet, das es ist, also bleibt zwischen zwei Dreiecken mit gemeinsamer Kante
keine Lücke: Eine Form, die über die Naht fährt, trifft die Kante des einen oder des anderen. Das umgekehrte Problem sind
**Geisterkollisionen**: Gleitet eine Form über eine flache Naht und steckt dabei ein Haar in der Fläche, trifft sie die Kante
des nächsten Dreiecks mit einer Normale, die nach hinten kippt, und bleibt hängen. Dagegen hat jedes Netz **aktive Kanten**
(wie Jolts „active edges"): Eine Kante ist aktiv, wenn die Fläche dort um mehr als den Schwellwinkel (5°) nach außen knickt,
wenn sie offen ist oder mehr als zwei Dreiecke sie teilen; flache und nach innen geknickte Kanten sind inaktiv. Die Seite zählt:
Eine von vorn konkave Kante ist von hinten konvex, also trägt jedes Dreieck sechs Bits (drei Kanten, zwei Seiten). Liegt ein
Kontakt auf einer inaktiven Kante (oder auf einer Ecke, deren beide Kanten in diesem Dreieck inaktiv sind; erkannt an den
baryzentrischen Gewichten, ein Gewicht bis 10⁻⁹ zählt als 0), bekommt er die Normale des Dreiecks; ein Cast meldet ihn dann nur,
wenn die Bewegung in diese Fläche hineinführt. Kontakte behalten dabei ihren wahren Abstand (die Tiefe über der Ebene würde den
Knick einer leicht konvexen flachen Kante als Eindringen zählen). Die Nachbarn findet der Bau über die Positionen der Ecken
(gleiche Position, gleiche Ecke), nicht über die Indizes. Dreiecke ohne Fläche fallen beim Bau heraus. `MeshOptions {
active_edge_cos: 2.0 }` schaltet das ab (jede Kante aktiv); der Test zeigt so, dass es wirkt: Von 800
Gleitbewegungen einer 0,1 bis 10 µm eingesunkenen Kugel über ein flaches Gitter blieben ohne aktive Kanten 794 an einer Naht hängen, mit ihnen keine.

### Breitphase

- **BVH eines Netzes**: binned SAH mit 16 Fächern auf jeder Achse (Kosten eines Knotens 1, eines Dreiecks 1, höchstens 4 Dreiecke
  je Blatt), unterhalb der Tiefe 40 der Median auf der breitesten Achse, was die Tiefe für jede Eingabe begrenzt. Knoten zu 32
  Byte mit Boxen in `f32` (exakt, weil die Ecken `f32` sind), die Kinder eines Knotens nebeneinander, die Dreiecke in der
  Reihenfolge der Blätter. Strahl- und Box-Test der Knoten sind robust nach Ize („Robust BVH Ray Traversal", JCGT 2013): das
  Intervall eines Slabs um 2γ₃ < 10⁻¹⁵ geweitet, damit kein Strahl durch die Fläche oder Kante einer Box um ein ulp abgewiesen
  wird (sonst gingen Treffer auf Dreiecken an der Grenze eines Knotens verloren: der Test `ray` fand 113 von 3445 Strahlen, die
  an Kanten eines Gitters durchgingen, bevor das drin war).
- **Dynamische AABB-Bäume** der Welt nach dem Schema von Box2Ds `b2DynamicTree` (neu geschrieben): Blätter mit Boxen, eingefügt,
  wo die Oberfläche am wenigsten wächst, auf dem Weg nach oben durch Rotationen ausgeglichen. Ein Körper beginnt in einem Baum
  der stillen Körper, mit seiner genauen Box: Netze in einem, die übrigen Formen in einem zweiten. Beim ersten `set_iso`
  wechselt er in den Baum der bewegten Körper, mit einer um 0,05 m größeren Box, damit kleine Bewegungen sein Blatt behalten
  (auch ein Netz, etwa eine fahrende Plattform; eine Karte bleibt besser still).
  Grund: In einem einzigen Baum vergrößert die Box der Karte jeden Knoten über ihr, und Strahlen, die in diesen großen Boxen
  beginnen, gehen viele Knoten ab, bevor die Karte sie kürzt: Strahlen durch Karte und 500 Körper schaffen in einem Baum
  354 000 je Sekunde, in den drei Bäumen 714 000 (Ryzen 5 3600; auf dem M2 444 000 gegen 947 000). Strahlen und
  Casts fragen die Bäume in dieser Reihenfolge; der Treffer auf der Karte kürzt die anderen.

### Viele stille Körper

Ein Übungsplatz mit 21 420 Baumstämmen als einzelnen Körpern und 174 Fahrzeugen: Ein Strahl eines Rads (1,3 m nach unten) brauchte durch die
Bäume rund 3 µs, und in einem Gefecht waren es 2600 je Schritt. Vier Dinge machen das billig, keines ändert ein Ergebnis (dieselben Tests
auf denselben Formen, der erste Treffer bleibt das kleinste (t, Körper, Dreieck)):

- **`Nearby`**: Wer viele kurze Strahlen an einer Stelle braucht, sieht einmal nach, was dort ist (`look(&welt, &box, raum, &filter)`), und
  fragt dann nur diese Körper (`ray_cast`). Was still steht, bleibt von einem `look` zum nächsten stehen, solange die Stelle im `raum`
  darum bleibt und sich kein stiller Körper geändert hat; bewegte sucht jedes `look` neu. Ein Strahl, der die Box verlässt, geht durch die Bäume.
- **`still_stamp()`**: eine Zahl, die sich mit jeder Änderung der stillen Körper ändert (einer kommt, geht, bewegt sich zum ersten Mal, bekommt
  eine andere Box oder andere Ebenen). Sie wird aus den Änderungen gemischt, nicht gezählt: Zwei Kopien einer Welt, die verschiedene
  Wege gehen, haben verschiedene.
- **`settle()`** (Welt und `Simulation`): baut die Bäume der stillen Körper auf einmal neu, mit der SAH eines Netzes und den Kindern
  eines Knotens nebeneinander. Einmal nach dem Laden einer Landschaft; danach kommen und gehen Körper wie zuvor.
- **Ein Schritt der `Simulation`** geht nur noch die Körper durch, die sich bewegen können, und merkt sich je Körper, was still um ihn steht:
  für die Suche nach Paaren und für den Strahl, der den Schwerpunkt nicht durch eine Wand lässt.

## Tests

`python build_rs.py test physicstest` führt `apps/physicstest/tests/check.uis` aus (`--check`, Windows und Linux, 10 bis 15 s im
Entwicklungs-Build; mit den Fahrzeugen 6 bis 15 s mehr). Die Referenzen in `refs.rs` teilen keinen Code mit der Crate: nächste Punkte über Projektion und Minimum über
die Kanten, Strecken über Ericsons geklemmte Lösung, Kreuzungen über Möller-Trumbore; eine konvexe Form ist dort eine Menge von
Ecken, Flächennormalen, Kanten und Dreiecken. Der Abstand zweier solcher Formen ist ohne Schnitt das Minimum über alle Paare von
Merkmalen (exakt für getrennte konvexe Polyeder), mit Schnitt (eine Kante kreuzt ein Dreieck, eine Ecke liegt innen) die
Eindringtiefe über die Trennachsen (Flächennormalen beider, Kreuzprodukte ihrer Kanten; exakt für konvexe Polyeder). Der erste
Kontakt einer Bewegung kommt aus einer Dreiteilungssuche nach dem Minimum der konvexen Lückenfunktion und einer Halbierung davor.

| Gruppe | Prüft | Ergebnis |
| --- | --- | --- |
| `math` | `sqrt_portable`, `sqrt`, `rt::fx::sqrtd` und `rt`s portables `sqrtd` gegen die Ganzzahl-Wurzel `refs::sqrt_ref` Bit für Bit, NaN eingeschlossen: 25 Sonderwerte (NaN mit Vorzeichen und Nutzlast, signalisierende), 200 000 zufällige Bitmuster über alles, 200 000 positive, 200 000 Zahlen unter 10⁴, 20 000 Subnormale, jede Zweierpotenz mit je vier Nachbarn, 50 000 Quadrate k²·4ʲ mit Nachbarn, 100 000 Doubles nächst am Quadrat eines Mittelpunkts mit je vier Nachbarn; sin/cos/atan2 auf Plausibilität; Drehungen, `Iso`, `from_rotation_arc` | 1 530 516 Prüfungen, 0 falsch |
| `hull` | 1500 Wolken aus 4 bis gut 200 Punkten (Würfel, Kugeloberfläche, Quaderflächen mit koplanaren Punkten, flach 1:1000, bei 10⁵ m, viele Doppelte): kein Punkt außerhalb, Ecken sind Eingabepunkte, geschlossen (jede Kante zweimal, gegenläufig, V − E + F = 2), Flächen nach außen, Stützpunkt gegen alle Punkte; Volumen von Quadern; was verweigert wird | 0 falsch |
| `ray` | 6000 Strahlen gegen Kugel, Kapsel, Quader, Hülle (Treffer auf der Oberfläche, nicht nach dem Eintritt der Referenz, kein Fehlen), die Kugel auch gegen die geometrische Formel (10⁻¹²); 20 000 gegen Dreiecke gegen Möller-Trumbore; Wasserdichtheit: Strahlen auf jede Ecke, Kante und Fläche eines Gitters mit wechselnden Diagonalen (senkrecht und schräg, von oben und unten; schräg nicht auf den offenen Rand) und 20 000 zufällige, dazu 20 000 aus einem geschlossenen Quader heraus, auch genau auf seine Ecken | 0 durchgerutscht |
| `distance` | 8000 Paare aus allen Formen und Dreiecken: Abstand (10⁻⁹ m), Eindringtiefe von EPA gegen die Trennachsen (10⁻⁷), die Normale trennt, Punkte auf den Oberflächen; `intersects`, `contacts`; analytisch Kugel–Kugel, Kapsel–Kapsel, Kugel–Quader; 8000 nächste Punkte | größter Fehler 2,7 · 10⁻¹⁵ m getrennt, 1,3 · 10⁻¹⁵ m überlappend |
| `cast` | 4000 Casts aller Formen gegen alle Formen und Dreiecke: am gemeldeten Zeitpunkt Lücke zwischen 0 und Ziel + 10⁻⁸ m, nie nach dem ersten Kontakt, kein verpasster Kontakt, Start-Kontakte nach der Regel; Kugel gegen Kugel gegen die exakte Zeit | 0 falsch |
| `tunnel` | 20 000 kleine Kugeln (1 bis 50 mm) mit bis zu 10 km je Schritt durch Dreiecke, 10 000 Kapseln und Quader durch eine 1 mm dünne Wand, 5000 Fälle aus 25 m bis 10 km Höhe auf die Karte | 0 durchgetunnelt (bis 9991 m je Schritt) |
| `seams` | 6000 Gleitbewegungen von Kugel, Kapsel und gedrehtem Quader über ein flaches Gitter, 1 mm darüber bis 10 µm darin; dasselbe ohne aktive Kanten als Gegenprobe; Fallen auf jede Ecke und Kante des Gitters (Normale genau nach oben); 3000 Kugeln auf Hügel fallen lassen (Kontakte in Ruhe zeigen nach oben, ≤ 10⁻⁸ m tief); 40 Läufer mit Kollidieren und Gleiten über die Karte, je bis 1500 Schritte | 0 blockiert, 0 eingesunken |
| `bvh` | der Baum einer Karte aus 3050 Dreiecken (jedes in einem Blatt, Boxen halten alles); 8000 Strahlen, 1000 `ray_all`, 1000 Casts, Kontakte, `intersects`, `separation`, nächste Punkte gegen `query::brute`, Bit für Bit | 0 anders |
| `world` | Karte und 400 Körper in zufälligen Ebenen; 60 Runden mit Verschieben, Entfernen, Hinzufügen und `validate` der Bäume; je 40 Abfragen aller Arten mit vier Filtern gegen Schleifen über alle Körper, Bit für Bit (in jeder dritten nach `settle`); sechs Stellen mit `Nearby` über alle Runden, neben denen Körper kommen, gehen, Form und Ebene wechseln, gegen `ray_cast`; Generationen | 0 anders |
| `fuzz` | 40 000 zufällige Paare mit Größen von 3 mm bis 300 m, ein Fünftel bei bis zu 10⁵ m: keine Panik, nichts nicht Endliches, Normalen der Länge 1, Brüche in [0, 1], `intersects` passt zum Abstand, Abstand symmetrisch | größte Asymmetrie 5 · 10⁻¹⁵ der Größe |
| `bigbox` | große Quader in beiden Reihenfolgen gegen `refs::box_box` (Trennachsen über die 15 Achsen, entscheidet exakt über Überlappung und gibt die Tiefe; getrennt das Minimum über Ecken gegen den anderen Quader und Kantenpaare, beides in A's Rahmen): die Lage vom Hang des 6.12.2026 (400 m, ein Quader 0,48 m darüber) samt einer `Simulation` ohne Schwerkraft, in der sich nichts bewegt; 10 000 Lagen darum (0,5 m, 10⁻⁵ rad); 20 000 Quader bis 3,2 km gegen kleine und große, nahe einer Fläche, Kante oder Ecke, 1 mm bis 1 m getrennt oder überlappend, die Flächen fast parallel, leicht gekippt oder beliebig, bis 5 km vom Ursprung: Abstand auf 10⁻¹⁰ m + 10⁻¹² der Größe, `intersects`, die Normale trennt, die Punkte; 500 Casts solcher Paare gegen die Referenz der Gruppe `cast`; mit dem alten GJK 300 falsch (38 davon Casts) | größter Fehler 5,6 · 10⁻¹⁰ m getrennt, 2,0 · 10⁻¹⁰ m überlappend (1,9 · 10⁻¹³ der Größe) |
| `character` | der Controller in Szenen mit genauen Erwartungen ([Tests des Controllers](#tests-des-controllers)) | 447 Prüfungen, 0 falsch |
| `charfuzz` | 86 400 Schritte zufälliger Figuren auf 24 zufälligen, dichten Karten, Würfe bis 1000 m/s ([Tests des Controllers](#tests-des-controllers)) | 0 in etwas, 0 durch eine Wand |
| `mass` bis `dynfuzz` | die Starrkörper ([Tests der Starrkörper](#tests-der-starrkörper)) | 1796 Prüfungen, 0 falsch |
| `vehicle`, `vehiclefuzz` | die Fahrzeuge und Figuren zwischen den Körpern einer `Simulation` ([Tests der Fahrzeuge](#tests-der-fahrzeuge)) | 146 Prüfungen (125 und 21), 0 falsch |
| `heights` | ein Boden als Gitter aus Höhen gegen dasselbe Land als Netz, Bit für Bit ([Höhenfelder](#höhenfelder-game2-engine-welle-1)) | 114 769 Prüfungen, 0 falsch |
| `edge` | Netze, die verweigert werden, leere und flache Netze, ein Netz als Abfrageform, Casts ohne Bewegung, Berühren und Weggehen/Entlanggleiten/Hineinfahren, Strahl ohne Richtung, 3000 Casts bei 10⁶ m gegen dieselben am Ursprung, eine Bewegung von 1000 km, sortierte Kontakte an einer Ecke | 0 falsch |

## Prüfsummen

`physicstest --checksum` rechnet feste Szenarien und faltet die Bits jedes Ergebnisses (FNV-1a über `f64::to_bits`) in drei
Zahlen; die dritte, über Starrkörper und Gelenke, steht unter [Prüfsumme der Starrkörper](#prüfsumme-der-starrkörper). Die Tabelle nennt den Stand bis zum 22.12.2026, die neuen Werte stehen unter [Die Seite an einer flachen Kante](#die-seite-an-einer-flachen-kante-spiel-2-geländewelle). Die erste (Zeile `physicstest checksum=`): 20 000 Wurzeln (beide Wege), Sinus, Kosinus, atan2 und Drehungen; 20 Hüllen; der Baum und die Kantenbits einer Karte aus
7778 Dreiecken; eine Welt aus Karte und 300 Körpern über 10 Runden mit Verschieben, Entfernen und Hinzufügen, darin 3000 Strahlen,
300 `ray_cast_all`, 1500 Casts, Überlappungen, Kontakte, nächste Punkte; 3000 Paare mit Abstand und Cast; sechs Läufer mit
Kollidieren und Gleiten über 600 Schritte. Zusammen 294 963 Werte. Die zweite (`physicstest controller checksum=`, seit Teil 2):
zwölf Figuren aus vier Parametersätzen (Vorgabe, schnell, klein, groß) als Körper einer Welt aus der Karte mit einem Zaun und
40 Körpern, zufällige Eingaben (alle 20 Takte neu) und Würfe bis 30 m/s, 600 Takte; je Takt und Figur Lage, Geschwindigkeit,
Bodennormale, die Ereignisse und die berührten Wände, zusammen 113 214 Werte. Die vierte steht unter
[Tests der Plattformen](#tests-der-plattformen), die fünfte (`physicstest vehicles checksum=`) unter
[Prüfsumme der Fahrzeuge](#prüfsumme-der-fahrzeuge), die sechste (`physicstest heights checksum=`) unter [Höhenfelder](#höhenfelder-game2-engine-welle-1).

| Ziel | Build | Prüfsumme | Controller (Teil 2) | `--check` (Teil 2) |
| --- | --- | --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung und Release (fat LTO) | `0c7267a7636aaf7b` | `13dd288c669c6eaa` | 2 047 737 bestanden |
| Linux x86-64, statisch ohne libc, in WSL Ubuntu 24.04 | Entwicklung | `0c7267a7636aaf7b` | `13dd288c669c6eaa` | 2 047 737 bestanden |
| macOS ARM64 (Mac mini M2, macOS 27.2.1), Rust 1.98.1 | Entwicklung und Release | `0c7267a7636aaf7b` | `13dd288c669c6eaa` | 2 047 737 bestanden |
| macOS x86-64 unter Rosetta 2 (derselbe Mac) | Entwicklung | `0c7267a7636aaf7b` (Teil 1) | nicht gelaufen: Rosetta fehlt seit dem Update auf 27.2.1 | – |
| Linux ARM64, statisch, unter `qemu-aarch64` in WSL | Entwicklung | `0c7267a7636aaf7b` (Teil 1) | nicht gelaufen | nicht gelaufen |
| WebAssembly in Node 22 (V8): einfach, SIMD, Threads | Entwicklung und Release | `0c7267a7636aaf7b` | `13dd288c669c6eaa` | 2 047 737 bestanden |
| Android 15 x86_64 im Emulator, aus `adb shell` und im Prozess einer App (`untrusted_app`, seccomp) | Entwicklung und Release | `0c7267a7636aaf7b` | `13dd288c669c6eaa` | 2 047 737 bestanden (`adb shell`) |

Auf x86-64 und ARM64 rechnet die Wurzel der Prozessor, im Browser und im Android-Emulator `rt::fx::sqrt_portable`; zwei
Rust-Versionen, zwei Optimierungsstufen. Nicht gelaufen: ein echtes Android-Gerät mit ARM64 (nur mit einem Ja des Nutzers je
Gerät), iOS (`cargo check` der Crate für `aarch64-apple-ios` geht, gestartet nicht), Windows auf ARM64, Firefox und Safari
(die WebAssembly-Arithmetik ist spezifiziert; nur V8 lief).

### Seit GJK für große Formen (6.12.2026)

Auf `main` seit dem 23.12.2026, zusammen mit der [Seite an einer flachen Kante](#die-seite-an-einer-flachen-kante-spiel-2-geländewelle). Dort stehen die Prüfsummen von heute; die Tabelle hier nennt die des
einzelnen Zweigs.

Alle fünf Zeilen änderten sich. Jede Szene rechnet in GJK den nächsten Punkt von Dreiecken (Abstände, Kontakte, Casts), und
der kommt jetzt aus Kreuzprodukten statt aus Lagranges Identität ([Schmalphase](#schmalphase-gjk-epa-cast)): andere Rundung,
also andere Bits, auch wo beide genau sind. In der Szene der Starrkörper kommt der eine Fall hinzu, in dem GJK eine
Überlappung meldete, nachdem es eine trennende Ebene gesehen hatte (eine Hülle 11 µm über einem Dreieck der Karte); diese
Korrektur allein, mit dem alten Dreieck, ergab dort `ff77f8d6668a2946` und ließ die vier anderen Zeilen gleich. Controller und
Plattformen falten eine wechselnde Zahl Werte (die berührten Wände): 113 148 statt 113 214 und 94 967 statt 94 969. Die neuen
Rechnungen sind wie die alten nur `+ − × ÷`. In Spiel 1 änderten sich `move`, `match` und `net`
([GAME1.md](GAME1.md#prüfsummen)).

| Ziel | Build | Abfragen | Controller | Starrkörper | Plattformen | Fahrzeuge |
| --- | --- | --- | --- | --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung | `af78eb76bc2e82bc` | `5529d78ab7156e53` | `a0ac4bdd832bb057` | `01d831630f9e340d` | `865c27f67a3e25a1` |
| Linux x86-64, statisch ohne libc, in WSL Ubuntu 24.04 | Entwicklung | gleich | gleich | gleich | gleich | gleich |
| WebAssembly in Node 22.17.0 (V8): einfach, SIMD, Threads | Entwicklung | gleich (alle drei) | gleich | gleich | gleich | gleich |

`build_rs.py test physicstest` (`--check`, mit `bigbox` 2 290 859 Prüfungen) bestand unter Windows und Linux (WSL). Nicht
gelaufen: Release-Builds, macOS, Android, ARM64 unter `qemu-aarch64`.

## Messwerte

`physicstest --bench --runs 3` im Release-Build, Mediane. Die Karte: ein Hügelgelände aus 155 × 155 Feldern zu 1 m mit 160
Kisten, Stufen und einer Rampe, 50 068 Dreiecke, 25 684 Ecken. Strahlen: 200 000 von 2 bis 8 m Höhe nach unten und schräg,
40 m lang (79 % treffen). Kapsel-Casts: 40 000 Kapseln (Halbhöhe 0,5, Radius 0,3) knapp über dem Boden, 0,5 bis 3 m zur Seite
und 0,2 m nach unten (96 % treffen). Ein Kern, der Entwicklungsrechner wird von anderen Agenten mitbenutzt: Die Läufe
schwankten bis zum Fünffachen, die Tabelle nimmt den ruhigsten Lauf (die drei Wiederholungen darin lagen innerhalb 3 %).

| Messung | Ryzen 5 3600, Windows | M2, macOS | WebAssembly in Node 22, Ryzen 5 3600 |
| --- | ---: | ---: | ---: |
| Bau des BVH, 50 068 Dreiecke | 60 ms | 39 ms | 83–99 ms |
| Speicher | 2,76 MB, 55,2 Byte je Dreieck | gleich | gleich |
| Strahlen gegen die Karte (`query::ray`) | 1,32 Mio./s | 1,78 Mio./s | 0,67–0,77 Mio./s |
| Kapsel-Casts gegen die Karte (`query::cast`) | 285 000/s | 421 000/s | 150 000–180 000/s |
| Strahlen durch eine Welt nur mit der Karte | 1,18 Mio./s | 1,62 Mio./s | 0,62–0,73 Mio./s |
| Kapsel-Casts durch Karte und 500 Körper (`World::cast`) | 225 000/s | 354 000/s | 140 000–153 000/s |
| Strahlen durch Karte und 500 Körper (`World::ray_cast`) | 714 000/s | 947 000/s | 365 000–386 000/s |
| dasselbe mit Karte und Körpern in einem Baum | 354 000/s | 444 000/s | 111 000–199 000/s |
| `math::sqrt` / `sqrt_portable` / `rt::fx::sqrtd` | 2,2 / 26 / 2,2 ns | 1,0 / 16,5 / 0,9 ns | 39–44 / 38–41 / 210–236 ns |

Der Baum hat 50 053 Knoten bei Tiefe 21: Die SAH macht Blätter mit meist ein bis zwei Dreiecken (die Knoten sind 32 der 55
Byte je Dreieck; Ecken 6, Indizes 12, Ids 4, Kantenbits 1). Im Browser braucht die Physik rund das 1,7- bis 2-Fache der Zeit
nativ; ohne `sqrt_portable` (mit `rt`s Wurzel, 5,5-mal langsamer) wären es die Casts deutlich mehr. Für Spiel 1 heißt das:
16 Figuren mit je vier Casts in jedem Takt bei 60 Hz sind 3840 Casts in der Sekunde, gut 1 % eines Kerns des Servers, im
Browser für die eigene Figur samt Abgleich (zehn Takte nachrechnen) unter 1 ms je Bild.

**Seit Teil 2** (`--bench sqrt`, `--bench controller`; der Entwicklungsrechner lief dabei unter Volllast anderer Agenten, seine
Werte schwankten bis zum Fünffachen und taugen nur für Verhältnisse im selben Lauf; der M2 war ruhiger):

| Messung | M2, macOS (Release) | Ryzen 5 3600, Windows (Release, unter Last) | WebAssembly in Node 22 (Release, unter Last) | Android-Emulator x86_64 (Release) |
| --- | ---: | ---: | ---: | ---: |
| Character-Controller: Schritte je ms, 32 Figuren als Körper auf der Karte aus 50 068 Dreiecken, zufällige Eingaben, 600 Takte | 178 | 31–69 | 15–29 | 21–40 |
| Casts je Schritt im Mittel | 3,02 | 3,02 | 3,02 | 3,02 |
| `rt::fx::sqrt_portable` | 15,8 ns | 42 ns | 74–273 ns | 60–90 ns |
| `rt::fx::sqrtd` vorher (Bit für Bit) / nachher | 0,9 ns (Prozessor) | Prozessor | 474–1888 / 66–343 ns | 700–1201 / 46–76 ns |
| die Ganzzahl-Wurzel der Tests (wie `rt`s alte) | 110 ns | 188 ns | 574–1819 ns | 627–1048 ns |

Im Browser und im Emulator ist `rt::fx::sqrtd` jetzt so schnell wie `sqrt_portable`: im selben Lauf war es vorher 4,9- bis
8,2-mal langsamer als `sqrt_portable` (Node) und 9- bis 20-mal (Emulator; in einem ruhigeren Lauf 493 gegen 44 ns). Das betrifft alles, was dort `rt::fx::sqrtd` rechnet (`gfx`, `fx`,
`render2d` und andere), nicht die Physik, die dort schon `sqrt_portable` nahm. Der Controller braucht auf dem M2 für 32 Figuren
bei 60 Hz rund 1 % eines Kerns (5,6 µs je Schritt); im Wechsel mit dem nativen Programm gemessen braucht er im Browser
rund das 1,5- bis 3-Fache (nativ 65 und 31, WebAssembly 22 und 21 Schritte je ms, alles unter Last).

## Was nicht getestet ist

- Die Ziele oben, die nicht liefen: ARM64 auf Android und Windows, iOS, andere JavaScript-Engines; `--check` unter
  `qemu-aarch64`.
- Hüllen aus mehr als 200 Punkten (der Bau nimmt bis 65 536; die Bergsteigersuche der Stützfunktion ab 33 Ecken läuft in den
  Tests nur mit Kugelwolken bis 200 Punkten), Netze über 50 000 Dreiecke, Welten über 10⁶ m vom Ursprung.
- Netze mit uneinheitlichem Umlaufsinn und nicht-mannigfaltige Kanten (beide gelten als aktiv, gezielt geprüft ist es nicht),
  sehr dünne Splitterdreiecke neben großen.
- EPA mit flachen Minkowski-Differenzen außer dem Fall Kugelmitte in der Dreiecksebene (Kapselachse genau in einer
  Dreiecksebene, zwei koplanare Dreiecke: Netze sind keine Abfrageformen).
- Die Rückfalllösung der Casts (Newton auf dem Abstand) lief vor den Fahrzeugen in allen Tests einmal, seit dem genaueren
  Dreieck in GJK 18-mal (die Zylinderhüllen der Räder); geprüft ist sie durch diese Fälle und denselben Vergleich mit der
  Referenz.
- Große Formen außer Quadern: `bigbox` prüft Abstände und Casts von Quadern bis 3,2 km gegen exakte Trennachsen; große
  Hüllen, Kapseln und Kugeln nur über denselben Code (das Dreieck und die Ebene in GJK sind für alle Formen dieselben).
- Gleichzeitige Abfragen aus mehreren Threads (`World`, `Shape` und `TriMesh` sind `Send` und `Sync`, das prüft der Test beim
  Übersetzen; Abfragen nehmen `&self`, der Zähler `cast_fallbacks` ist atomar).
- Das Gefühl der Bewegung (die Vorgaben des Controllers): das prüft der Nutzer von Hand, wenn eine Demo die Figur steuert.
- Der Controller: bewegte Plattformen in einem Spiel mit Netz (die Welt je Takt im Abgleich, [Bewegte Plattformen](#bewegte-plattformen)), Figuren in großer Zahl gegeneinander (die Prüfsumme hat zwölf, die Messung
  32, gezielte Tests von Begegnungen keine), Netze mit uneinheitlichem Umlaufsinn als Boden, Takte anders als 60 Hz (die
  Rechnung hängt nicht daran; geprüft ist nur 1/60 s), Figuren fern vom Ursprung (die Messung reicht bis 155 m).

## Was nicht gebaut ist

- Was den Starrkörpern fehlt, steht unter [Grenzen der Starrkörper](#grenzen-der-starrkörper).
- Am Controller (seit G7h Teil 2, Welle 4 trägt und schiebt ihn, was das Spiel mit `World::set_moving` bewegt, und
  `World::set_shape` ändert Formen: [Bewegte Plattformen](#bewegte-plattformen)): die Kräfte einer `Simulation` auf
  ihn und von ihm, eine liegende oder
  gedrehte Kapsel, Schwimmen, Leitern, Rutschen beim Ducken. In einer V-Rinne aus zwei zu steilen Flächen ruht die Figur,
  gilt aber nicht als am Boden (kein Sprung). Unter rund 0,33 m/s nimmt sie keine Stufe.
- Drehende Casts (eine Form dreht sich während der Bewegung), Netz gegen Netz, ein Netz als Abfrageform,
  zusammengesetzte Formen (mehrere Formen je Körper), skalierte Formen (`Iso` hat keine Skalierung; ein skaliertes Mesh von
  render3d braucht ein eigenes `TriMesh`).
- Zwei bewegte Körper gegeneinander: Ein Cast bewegt eine Form gegen ruhende; für zwei bewegte zieht der Aufrufer die
  Bewegung des einen von der des anderen ab.
- In den Abfragen der `World`: Kontakt-Mannigfaltigkeiten (ein Punkt je Paar und Dreieck), Ereignisse, Schlafen (das hat die
  `Simulation`).
- Netze ändern (der BVH wird neu gebaut, 60 ms für 50 000 Dreiecke; nur die Höhen eines [Höhenfelds](#höhenfelder-game2-engine-welle-1)
  ändert `set_heights` an Ort und Stelle), ein Refit, ein gespeicherter BVH, komprimierte Knoten,
  SIMD. Größere Blätter sparten bis zu 16 Byte je Dreieck (`MeshOptions::max_leaf` begrenzt nur nach oben; die SAH wählt die
  Größe), kosteten aber Tests von Dreiecken.
- Flächen einer Hülle zusammenfassen: koplanare Dreiecke bleiben einzeln (der Strahl schneidet dann mit mehreren gleichen
  Ebenen, das ist richtig, nur etwas langsamer).

## Der Character-Controller

`CharacterController` ([`character.rs`](../lib/physics/src/character.rs), G7c Teil 2) bewegt eine aufrechte Kapsel kinematisch
durch eine `World`: gehen, laufen, springen, ducken, Stufen bis `step_height`, Rampen bis `max_slope_deg` (steilere Flächen sind
Wände, an denen die Figur herabrutscht), an Wänden und in Ecken entlanggleiten, am Boden bleiben auf dem Weg Rampen und Treppen
hinunter, Steuerung in der Luft. Ein Schritt ist eine Funktion von Zustand, Eingabe, Welt und `dt` allein, mit denselben Bits auf
jedem Ziel: dieselbe Rechnung wie die Abfragen (`f64`, `+ − × ÷`, die korrekt gerundete Wurzel; der Kosinus des Grenzwinkels
einmal in `new` aus `rt`s portabler Mathematik), keine ungeordneten Container, feste Grenzen für jede Schleife.

```rust
use jflib::physics::{CharacterController, CharacterInput, CharacterParams, CharacterState, Filter, Vec3, math};

let figur = CharacterController::new(CharacterParams::default());
let mut zustand = CharacterState::new(Vec3::new(10.0, 2.0, 10.0)); // die Füße: der tiefste Punkt der Kapsel
// als Körper der Welt, damit Strahlen und andere Figuren sie treffen
let koerper = welt.add(figur.capsule(false), figur.capsule_iso(&zustand));

// in jedem Takt (60 Hz): die Richtung aus dem Gierwinkel (0 schaut nach -Z), nur mit physics::math
let (s, c) = math::sincos(gier);
let eingabe = CharacterInput { wish: Vec3::new(-s, 0.0, -c), run: true, jump: springen, crouch: ducken };
let (neu, ereignisse) = figur.step(&zustand, &welt, &Filter::ALL.excluding(koerper), &eingabe, 1.0 / 60.0);
welt.set_iso(koerper, figur.capsule_iso(&neu));
zustand = neu;
// ereignisse.landed und .impact_speed, .jumped, .left_ground, .hit_ceiling, .walls(), .stepped_up, .snapped_down, ...
```

### Ein Schritt

1. **Herausdrücken**, wenn die Kapsel in etwas steckt (nach einem Teleport, einem bewegten Körper, einer gerundeten Position aus
   dem Netz): der tiefste Kontakt aus `World::contacts` zuerst, entlang seiner Normale um Tiefe und Haut, als Cast (so geht das
   Herausdrücken durch nichts anderes hindurch), höchstens vier Runden. Die eigenen Bewegungen des Controllers sind Casts und
   enden nie in etwas.
2. **Boden**: ein Cast um drei Häute nach unten. Er trägt, wenn die Normale begehbar ist (`y ≥ cos(max_slope_deg)`), oder wenn
   der Kontakt auf der Kante einer begehbaren Fläche liegt (Stufe, Sims): ein Strahl knapp hinter dem Kontakt (2 cm, weg von
   der Achse) findet diese Fläche, ihre Normale gilt. Nicht, wenn sich die Figur schneller als 0,25 m/s von ihm entfernt
   (Sprung, ein Stoß von außen).
3. **Ducken und Aufstehen**: Am Boden kommt beim Ducken der Kopf herunter, in der Luft kommen die Beine hoch (ein Sprung mit
   Ducken erreicht 0,6 m Höheres). Aufstehen nur mit Platz: Ein Cast der geduckten Kapsel um den Höhenunterschied nach oben
   überstreicht genau die stehende Kapsel; in der Luft gehen zuerst die Beine nach unten, so weit Platz ist.
4. **Springen, Beschleunigen, Bremsen**: Ein Sprung setzt die senkrechte Geschwindigkeit auf `sqrt(2 · gravity ·
   jump_height)`. Am Boden mit Eingabe nähert sich die Geschwindigkeit der Wunschgeschwindigkeit (Wunschrichtung entlang des
   Bodens mal Wunschgeschwindigkeit) um höchstens `accel` · Wunschgeschwindigkeit · `dt`; ohne Eingabe bremst Quakes Reibung
   (um `friction` · max(Geschwindigkeit, `stop_speed`) · `dt`). In der Luft Quakes Beschleunigung: Die Geschwindigkeit entlang
   der Wunschrichtung wächst um höchstens `air_control` · `accel` · Wunschgeschwindigkeit · `dt`, nicht über die
   Wunschgeschwindigkeit. Danach die Grenzen `max_speed` (waagrecht) und `max_fall_speed`.
5. **Bewegen**: Gleiten mit bis zu vier Casts, jeder hält `skin` vor dem Kontakt (entlang der Bewegung), die Geschwindigkeit
   gedreht nach Quake 3s Clip-Ebenen (`PM_SlideMove`): die Ebene des Bodens und die ursprüngliche Richtung von Anfang an, jede
   getroffene Fläche dazu; geht die geclippte Geschwindigkeit in eine zweite Ebene, gleitet sie entlang der Kante beider, geht
   diese in eine dritte, hält die Figur. Am Boden zählen steile Flächen als senkrechte Wände (gegen sie drücken klettert
   nichts hinauf), eine begehbare dreht die Geschwindigkeit auf sich bei gleichem Betrag (Rampen hinauf ohne Verlust). Bleibt
   die Figur am Boden an etwas hängen, versucht sie eine **Stufe**: hoch (höchstens `step_height`, so weit Platz ist),
   waagrecht vor mit derselben Geschwindigkeit (alles als senkrechte Wand: sie rutscht an keiner Kante hoch), hinunter auf
   tragenden Boden höchstens `step_height` über den Füßen; genommen, wenn sie so weiter kommt.
6. **Boden am Ende**: Stand sie am Anfang und sprang nicht, rastet sie auf Boden bis `step_height` darunter ein (Rampen und
   Treppen hinunter, ohne abzuheben); sonst landet sie auf Boden innerhalb der drei Häute. Beim Landen bleibt die waagrechte
   Geschwindigkeit, entlang des Bodens. Kein Boden: Sie fällt weiter, und wer stand, hat ihn verlassen (`left_ground`).

Die Schwerkraft rechnet in der Luft mit der mittleren Geschwindigkeit des Takts (`v − g · dt / 2`): Nach k freien Takten ist die
Höhe genau `y₀ + v₀ t − g t² / 2` mit `t = k · dt` (bis auf Rundung), bei jeder Taktrate.

### Parameter

`CharacterParams::default()` ist für einen schnellen Cartoon-Arena-Shooter gestimmt; `CharacterController::new` begrenzt, was
keinen Sinn ergibt (Radius ab 1 cm, Höhen ab dem doppelten Radius, Haut 0,1 mm bis ein Viertel des Radius, Winkel 0 bis 89°,
nichts Negatives; nicht Endliches nimmt die Vorgabe).

| Feld | Vorgabe | Warum |
| --- | --- | --- |
| `radius` | 0,4 m | eine Breite von 0,8 m wie Quakes 32 Einheiten; Cartoon-Figuren sind breit |
| `height`, `crouch_height` | 1,8 m, 1,2 m | geduckt ein Drittel kleiner: unter Decken ab 1,2 m hindurch |
| `walk_speed`, `run_speed`, `crouch_speed` | 5, 9, 3 m/s | laufen (die übliche Gangart) etwas schneller als Quakes 320 Einheiten/s (8,1 m/s); gehen ist der leise Modus |
| `accel` | 12 /s | mit Eingabe in 1/12 s auf voller Geschwindigkeit (fünf Takte bei 60 Hz), Richtungswechsel ebenso schnell |
| `friction`, `stop_speed` | 6 /s, 2,5 m/s | Quakes Werte: ohne Eingabe aus vollem Lauf in rund 0,4 s zum Stand |
| `air_control` | 0,3 | in der Luft 30 % der Beschleunigung am Boden; wie in Quake 3 bringt Lenken schräg zur Bewegung Geschwindigkeit (Strafe-Jumping) bis `max_speed`, Bunny-Hopping verliert nichts |
| `gravity`, `jump_height` | 20 m/s², 1,2 m | doppelt so stark wie auf der Erde: kurze, knackige Sprünge (Absprung 6,93 m/s, 0,69 s in der Luft) auf eine Kiste |
| `step_height` | 0,4 m | Treppen und Kanten ohne Springen (Quake: 18 Einheiten, 0,46 m) |
| `max_slope_deg` | 45° | Quakes Grenze (Normale y ≥ 0,7, 45,6°) |
| `skin` | 5 mm | der Abstand zu allem: unsichtbar, hält die Casts aus dem Berühren; nach einer schrägen Landung zwischen 0 und `skin` |
| `max_speed`, `max_fall_speed` | 30 m/s, 50 m/s | Obergrenzen, auch gegen unsinnige Geschwindigkeiten von außen |

### Entscheidungen

- **Am Boden Annäherung statt Quakes Beschleunigung.** Quakes Formel (Geschwindigkeit entlang des Wunsches wächst bis zur
  Wunschgeschwindigkeit, Reibung in jedem Takt) macht eine Figur, die schräg gegen eine Wand drückt, schneller als frei (bei
  45° rund 10,6 statt 9 m/s), und ein Stick unter `stop_speed` · `friction` / `accel` (1,25 m/s) käme gegen die Reibung nie in
  Gang. Mit der Annäherung bleibt an der Wand genau der Anteil der Wunschgeschwindigkeit entlang der Wand, und jeder Stick
  erreicht seine Geschwindigkeit. Die Reibung bremst nur ohne Eingabe; in der Luft bleibt Quakes Modell (Luftsteuerung,
  Strafe-Jumping), und ein Sprung im ersten Takt am Boden kommt vor jeder Reibung: Bunny-Hopping hält die Geschwindigkeit
  Bit für Bit.
- **Quake 3s Clip-Ebenen** statt einfachem Projizieren auf die zuletzt getroffene Fläche: In einem spitzen Winkel zwischen zwei
  Wänden würde das Projizieren hin und her springen. Mit den Ebenen ruht die Figur in jeder Ecke (Test: 60 Takte ohne die
  kleinste Bewegung, beide Wände innerhalb der Haut).
- **Stufen ohne Hochrutschen.** Die Bewegung nach vorn auf Stufenhöhe ist waagrecht, und der Auflagepunkt der Landung darf
  höchstens `step_height` über den Füßen liegen: Sonst rollte die Kugel der Kapsel über höhere Kanten (zuerst kam die Figur so
  0,45 und 0,6 m hohe Stufen hinauf). Jetzt ist die höchste Stufe `step_height` plus die Haut.
- **Kanten tragen.** Ohne das hinge die Kugel nach einer Stufe auf der Kante, rutschte
  zurück, und langsam (1 m/s) käme die Figur keine Treppe hinauf. So steht sie auch an einem Sims, bis die Kugel ganz darüber
  hinaus ist, wie in Quake mit dem Quader. Erst unter rund 0,33 m/s reicht ein Takt nicht über die Haut hinaus, und eine
  Stufe geht nicht.
- **Der Zustand ist Lage, Geschwindigkeit und Ducken.** `grounded`, `ground_normal`, `ground_body` sind Ausgaben; jeder Schritt
  findet den Boden neu (ein Cast mehr). So muss das Netz (G7e) nur diese drei abgleichen, und eine gerundete Lage passt von
  selbst wieder zum Boden.
- **Die Haut ist 5 mm.** Die Casts halten sie entlang der Bewegung, also senkrecht zur Fläche `skin` · cos(Winkel): an einer
  Wand, die die Figur schräg trifft, und nach einer schrägen Landung weniger, nie 0 (bis auf 10⁻⁹ m der Casts). Das Einrasten
  am Boden zieht nur nach unten (kein Cast nach oben), eine Figur in Ruhe kriecht nicht (Schwelle 10⁻⁹ m).

### Tests des Controllers

`physicstest --test character` (Szenen) und `--test charfuzz` (zufällige Läufe), in `--check` enthalten:

| Szene | Erwartung | Ergebnis |
| --- | --- | --- |
| Sprung auf einem Gitter (auf einer Ecke, einer Kante, einer Fläche) | Scheitel = Maximum von `y₀ + v₀ t − g t²/2` über die Takte (10⁻⁹ m), höchstens `g dt² / 8` unter `jump_height`; Landung genau im ersten Takt, der innerhalb von drei Häuten endet, Aufprall `g (k − ½) dt − v₀` (10⁻⁹) | gleich |
| Fall aus 3 m, Bunny-Hopping | Landetakt und Aufprall nach der Formel; mit gehaltenem Sprung bleiben 9 m/s waagrecht über vier Sprünge (10⁻⁹) | gleich |
| Treppen mit Stufen 0,15 / 0,25 / 0,375 m bei 9, 5, 3 und 1 m/s | oben, nie in der Luft, auf `n · Stufe + skin` (10⁻⁹) | alle 12 |
| Stufen 0,45 und 0,6 m | angehalten mit der Achse bei `x₀ − r` (10⁻⁹), am Boden | gleich |
| Rampen 20°, 30°, 40°, 44° (begehbar) | oben auf `Höhe + skin`, nie in der Luft; halb oben abgesetzt: steht still (200 Takte ohne Bewegung) | alle |
| Rampen 46°, 50°, 60°, 75° (zu steil) | die Kugel hält dort, wo sie die Ebene berührt: Achse bei `x₀ + ((skin + r) cos θ − r) / sin θ` (bis 2 Häute davor), nie höher; halb oben abgesetzt: rutscht hinunter, nie am Boden auf der Rampe | alle |
| Wand (gedrehter Quader in der Welt, gedrehtes Prisma im Netz) unter 9 Winkeln 0° bis 89°, vier Drehungen | ohne Reibung und Beschleunigung: Geschwindigkeit danach genau der Anteil entlang der Wand (10⁻⁹), Weg entlang der Wand bis auf die Haut, Abstand zwischen 0 und `skin`; mit dem Vorgabegefühl: `run_speed` · sin φ entlang der Wand (10⁻⁹), 10 Takte ohne Bewegung zur Wand hin (10⁻⁹) | 72 Fälle gleich |
| V-Ecken 30°, 60°, 90°, 120°, 150°, entlang der Winkelhalbierenden und 10° daneben | 60 Takte ohne Bewegung (10⁻⁹), Abstand zu beiden Wänden zwischen 0 und `skin` | 15 Fälle |
| Decke auf 1,5 m | stehend angehalten an ihrer Unterkante (Achse bei `4 − r_rand`); geduckt hindurch; Aufstehen genau, wenn die stehende Kapsel passt (jeder Takt gegen die Rechnung, 10⁻⁶ Randzone ausgenommen); Sprung mit Ducken genau 0,6 m höher | gleich |
| Rampen 15°, 30°, 44° und eine Treppe hinunter, laufend, gehend, langsam | nie in der Luft, immer innerhalb der Haut an etwas, eingerastet | alle |
| Sims von 1 m | einmal `left_ground`, einmal `landed` | gleich |
| Teleport bis zu einem halben Radius in einen Quader oder den Boden (200 Fälle) | nach einem Schritt in nichts mehr (10⁻⁹), `pushed_out` > 0 | alle |
| dieselbe Figur als Körper der Welt (vom Filter ausgelassen) | 240 Takte Bit für Bit gleich ohne ihn | gleich |
| `dt` 0, negativ, NaN, unendlich; Lage NaN; Geschwindigkeit NaN; unsinnige Parameter | nichts ändert sich; Geschwindigkeit 0; begrenzt | gleich |

**Zufällige Läufe** (`charfuzz`): 24 zufällige Karten, je eine dichte Arena von 24 × 24 × 8 m aus Hügeln, Wänden und Decke, quer
geteilt durch eine Wand von 2 bis 30 cm Dicke ohne Lücke; darin Kisten, Rampen von 10° bis 70° in allen vier Richtungen,
Treppen mit Stufen bis 0,45 m, niedrige Decken, dünne Wände (1 bis 5 cm), schräge Platten und 8 bis 17 konvexe Körper. In
jeder Karte sechs Figuren mit je einem der Parametersätze Vorgabe, schnell (bis 1000 m/s), klein (Radius 0,1 m), groß
(Radius 0,8 m, 3 m hoch), leicht (Schwerkraft 2), Eis (ohne Reibung, 30°), 600 Takte mit zufälligen Eingaben und Würfen (je
Takt mit 1/150 eine zufällige Geschwindigkeit bis 60 m/s, für die schnelle Figur bis 1000 m/s, also 16,7 m je Takt). Nach
jedem Schritt: endlich, in nichts (Tiefe ≤ 10⁻⁶ m), noch in der eigenen Hälfte der Arena, nicht unter den Hügeln. Ergebnis:
86 400 Schritte, 0 Fehler, tiefste Überlappung 0; dabei 990 Landungen, 772 Sprünge, 2166 Stufen, 7853 Einrasten, 35 670
Wandkontakte, 655 Decken. **Nichts tunnelt bis 1000 m/s** (schnellster Wurf 965 m/s). Die Gegenprobe: eine Figur, die sich
ohne Casts bewegt, fangen dieselben Prüfungen.

### Für G7e und G7h

- **Vorhersage**: Der Client ruft `step` mit denselben Eingaben, `dt` und derselben Welt wie der Server und bekommt dieselben
  Bits (Prüfsumme auf allen Zielen). Abzugleichen sind `position`, `velocity` und `crouched`; alles andere leitet der Schritt
  ab. Quantisiert der Server Lagen für das Netz (G7e), rechnet er selbst mit dem quantisierten Stand weiter, sonst weichen
  Client und Server ab. Steckt eine gerundete Lage in etwas, drückt der nächste Schritt sie heraus (`pushed_out`); bei einer
  Rundung bis rund 1 mm geschieht das nie (die Haut ist 5 mm).
- **Die Welt der Vorhersage**: Karte und Körper mit denselben Ids und Lagen (bei exakt gleichem Abstand entscheidet die Id).
  Andere Figuren kennt der Client nur interpoliert; was daraus folgt, ist ein Vorhersagefehler, kein Determinismusfehler.
  Der Server bewegt die Figuren in einer festen Reihenfolge (nach Id) und setzt nach jedem Schritt `set_iso` der Kapsel; die
  Reihenfolge bestimmt, wer bei einer Begegnung zuerst ausweicht.
- **Eine geduckte Figur als Körper**: seit G7h Teil 2, Welle 4 mit `World::set_shape` ein Körper, der nach jedem Schritt die
  Kapsel des Zustands bekommt ([Formen ändern](#formen-ändern)); Spiel 1 hat je Figur zwei Kapseln in zwei Ebenen und
  bleibt dabei. Für Treffer (G7h) sind ohnehin eigene Trefferzonen besser als die Kapsel.
- **Kosten**: auf dem M2 178 Schritte je ms mit 32 Figuren auf 50 000 Dreiecken (rund 3 Casts je Schritt): der Server von
  Spiel 1 braucht für 32 Figuren bei 60 Hz rund 1 % eines Kerns, ein Client für zehn Takte Abgleich der eigenen Figur rund
  0,06 ms. Im Browser rund das Doppelte ([Messwerte](#messwerte)).
- **Ereignisse** für Klang und Animation: `landed` mit `impact_speed`, `jumped`, `left_ground`, `stepped_up`, `snapped_down`,
  `hit_ceiling`, `walls()` (Körper, Punkt, Normale, Dreieck; für Wandsprünge später).
- **Eingabe**: `wish` aus dem Gierwinkel nur mit `physics::math::sincos` (oder `Quat::from_yaw_pitch`), nie mit `f64::sin` aus
  std.

## Bewegte Plattformen

G7h Teil 2, Welle 4 (2026-12-05), für Spiel 2 (eine Stadt mit Straßenbahn und Aufzügen); bis dahin offen in G7c. Spiel 1
nimmt sie nicht: Seine Karten haben nichts, das fährt.

```rust
// in jedem Takt, vor den Schritten der Figuren: die Bahn fährt von ihrer Lage im letzten Takt zu der in diesem
welt.set_moving(bahn, bahn_lage(takt - 1), bahn_lage(takt));
let (neu, ereignisse) = figur.step(&zustand, &welt, &filter, &eingabe, 1.0 / 60.0);
gier += ereignisse.turned;                  // eine Drehscheibe dreht die Figur mit, das Spiel ihre Ansicht
if ereignisse.crushed { /* eingeklemmt: Schaden, die Bahn hält oder fährt zurück */ }
```

- **`World::set_moving(id, von, nach)`**: Der Körper fährt in diesem Takt von `von` nach `nach` (eine Plattform, ein
  Aufzug, eine Bahn, eine Tür, die das Spiel Takt für Takt bewegt). Abfragen sehen ihn bei `nach`, `Body::moved_from()`
  sagt `von`. Die Bewegung gilt, bis `set_iso`, `remove` oder `set_moving` mit `von == nach` sie beendet: Ein Spiel setzt
  sie in jedem Takt, in dem der Körper fährt (eine Vorhersage, die einen Takt neu rechnet, setzt dessen `von` und `nach`
  wieder).
- **Tragen**: Stand die Figur, als der Takt begann, auf einem solchen Körper (der erste Kontakt eines Casts drei Häute nach
  unten unter den Körpern, wie sie da waren: die stillen und die fahrenden bei `von`; Boden wie im Controller, auch die
  Kante), trägt er sie: Ihre Füße gehen dorthin, wohin der Körper ihren Punkt bringt (`nach ∘ von⁻¹`), auch gedreht. Ihre
  Geschwindigkeit ist relativ zu ihm und dreht sich mit. `StepEvents::carried_by`, `carried` (der Weg der Füße),
  `turned`: die Drehung um die senkrechte Achse (Bogenmaß, von oben gegen den Uhrzeigersinn, wie eine Gier, die bei 0
  nach −Z und bei π/2 nach −X blickt). Der Weg ist ein Cast, der den tragenden Körper auslässt: Er geht durch nichts
  anderes, eine Decke hält die Figur auf.
- **Schieben**: Jeder andere fahrende Körper, der die Figur auf seinem Weg trifft, schiebt sie vor sich her. Ein Cast der
  Kapsel gegen den Körper bei `nach`, von dort aus, wo sie relativ zu ihm stand, als der Takt begann, rückwärts entlang
  seiner Bewegung am Mittelpunkt der Kapsel, findet, wann er sie erreicht; die Figur geht den Rest dieses Wegs und eine
  Haut weiter, so weit die anderen Körper sie lassen (`pushed`). Ein Cast und kein Test am Ende: Kein Körper geht durch eine
  Figur, auch nicht mit 300 m/s (5 m je Takt) und 1 cm dünn. Ihre Geschwindigkeit ändert das Schieben nicht (wie Quakes
  Mover).
- **Abspringen behält die Geschwindigkeit der Plattform** (entschieden in dieser Welle, wie Unreals „Impart Base
  Velocity“): Wer einen fahrenden Körper verlässt (Sprung, über die Kante, weggeschoben), hat danach seine Geschwindigkeit
  auf ihm plus die des Körpers an seinen Füßen. Ein Sprung von einem steigenden Aufzug geht höher, ein Sprung in der
  fahrenden Bahn landet dort auf ihr, wo er abging. Wer auf einem landet, dessen Geschwindigkeit wird relativ zu ihm (die
  des Körpers geht ab), der Aufprall auch. Gegenweg (Quake 3): Die Geschwindigkeit bliebe die eigene, und wer in der
  fahrenden Bahn springt, bliebe in der Luft hinter ihr zurück.
- **Mitfahren in beide Richtungen**: Auch ein Aufzug, der schneller sinkt, als die Figur fällt, trägt sie. Eine Figur knapp
  über einem Körper, der sich schneller von ihr entfernt, als sie fällt, bleibt in der Luft und landet später (ihre
  Geschwindigkeit ist dann die der Welt: Nur wer auf einem Körper stand, hat eine Geschwindigkeit entlang seiner Fläche).
- **Eingeklemmt** (`crushed`): Ein fahrender Körper trug oder schob die Figur in etwas, das sie aufhielt; die beiden
  überlappen nun. Was dann geschieht, entscheidet das Spiel (Schaden, die Plattform hält oder fährt zurück); der nächste
  Schritt drückt die Figur heraus, wo Platz ist.
- **Der Zustand bleibt Lage, Geschwindigkeit und Ducken**: Ob die Geschwindigkeit relativ zu einem fahrenden Körper ist,
  folgt aus der Lage (der Cast am Anfang). Der Netcode gleicht also nichts Neues ab. Ohne fahrende Körper (oder nur
  solche, die der Filter nicht sieht) rechnet `step` Bit für Bit wie vorher: Prüfsumme des Controllers `13dd288c669c6eaa`
  unverändert, und in der Gruppe `platform` ändert ein fahrender Körper 100 m weg keinen von 10 800 Schritten.
- **Grenzen**: Eine Drehung je Takt geht am Mittelpunkt der Kapsel als gerade Strecke ein (der Fehler ist der Stich des
  Bogens, r θ² / 8: bei 1 rad/s und 5 m Abstand 0,2 mm je Takt); eine aufrechte Kapsel auf einer kippenden Plattform
  bleibt aufrecht. Gleiten und Landen sehen die Körper dort, wo sie am Ende des Takts sind: Wer auf eine waagrecht
  fahrende Plattform fällt, landet wie schräg auf festem Boden zwischen 0 und einer Haut über ihr. `max_speed` gilt in der
  Luft für die Geschwindigkeit in der Welt. Eine `Simulation` setzt ihre Körper mit `set_iso`: Auf ihren Körpern fährt der
  Controller nicht mit, außer das Spiel ruft `set_moving` auf der Welt, die es ihm gibt, oder schaltet
  `Simulation::set_world_motion` ein (seit Spiel 2, Welle 1b: dann meldet jeder Schritt die Bewegung jedes Körpers,
  [Fahrzeuge](#fahrzeuge)).
- **Für den Netcode** (G7e, Spiel 2): Der Controller braucht je Takt die Lage jedes fahrenden Körpers am Anfang und am Ende
  des Takts. `game::net` gibt `Movement::step` eine Welt für alle Takte eines Abgleichs; ein Spiel mit Plattformen braucht
  dort die Welt je Takt (eine Änderung in `lib/game`, offen).

### Formen ändern

- **`World::set_shape(id, form)`** ändert die Form eines Körpers an Ort und Stelle: Id, Lage, Ebenen, `user` und eine
  Bewegung dieses Takts bleiben. Ein Körper, der sich nie bewegt hat, behält seine genaue Box im Baum seiner Art (wechselt
  er zwischen Netz und konvexer Form, wechselt er den Baum), ein bewegter wächst in seinem Baum, wenn die neue Form mehr
  braucht.
- **Wenn eine Form wächst**: Die Welt lehnt keine Form ab, wie `set_iso` keine Lage ablehnt. Wächst ein Körper in einen
  anderen, überlappen die beiden, und die Abfragen behandeln das wie jede Überlappung: `overlap` und `contacts` melden sie
  (mit der Tiefe), ein Cast von dort meldet einen Treffer bei 0 nur, wenn er tiefer hineinführt (weg und entlang ist frei),
  ein `CharacterController` daneben wird beim nächsten Schritt herausgedrückt (`pushed_out`). Wer nur wachsen will, wo
  Platz ist, fragt vorher `overlap` mit der neuen Form.
- **Eine duckende Figur als ein Körper**: Der Controller steht nur auf, wo die stehende Kapsel Platz hat. Folgt ihr Körper
  nach jedem Schritt mit `set_shape(id, figur.capsule(neu.crouched))` und `set_iso(id, figur.capsule_iso(&neu))`, steckt er
  nie in etwas (Gruppe `shape`). Spiel 1 hat je Figur zwei Kapseln in zwei Ebenen (`crowd.rs`) und bleibt dabei: Eine
  Kapsel weniger je Figur gäbe andere Ids, bei gleichem Abstand eine andere Reihenfolge und andere Prüfsummen.

### Tests der Plattformen

| Gruppe | Prüft | Ergebnis |
| --- | --- | --- |
| `platform` | Szenen mit genauen Erwartungen, die Referenzen im Test ausgeschrieben (die Lage der Plattform je Takt, die Drehung über Sinus und Kosinus, der freie Flug `y₀ + v t − g t² / 2`, die Abstände aus `refs.rs`): getragen von Plattformen, die entlang x, hinauf, hinunter (auch 30 m/s, schneller als ein Fall), schräg und mit 25 m/s fahren (die Füße bleiben auf der Plattform an ihrem Platz, 10⁻⁹ m, `carried` gleich dem Weg der Plattform) und von Drehscheiben mit 1, −2,5 und 6 rad/s (die Füße gedreht, 10⁻⁹ m, `turned` auf 10⁻¹² rad); über eine Plattform mit 10 m/s laufen wie auf festem Boden; Abspringen entlang x, von einem steigenden Aufzug und schräg (der Flug nach der Formel auf 10⁻⁹ m, die Landung auf der Plattform dort, wo der Sprung abging); über die Kante (die Geschwindigkeit danach die auf ihr plus die der Plattform); Landen auf einer fahrenden, einer steigenden und einer sinkenden Plattform (die Geschwindigkeit relativ, der Aufprall); Wände mit 1 bis 300 m/s, 1 m und 1 cm dick, schieben eine stehende Figur (nie in der Wand oder dahinter, danach eine Haut davor, auf 10⁻⁶ m); eine Wand gegen eine feste und ein Aufzug unter einer Decke klemmen ein (nie durch die feste Wand, die Decke); eine Figur fällt auf einen steigenden Aufzug, landet einmal und fährt mit; ein fahrender Körper 100 m weg ändert keinen Schritt (6 Karten, 6 Figuren, 300 Takte, Bit für Bit) | 33 Prüfungen, 0 falsch |
| `platfuzz` | die zufälligen Karten von `charfuzz` (16), darin 3 bis 6 Körper aller Formen, die hin- und herfahren (bis 49 m/s) und sich drehen (bis 3 rad/s, auch um schräge Achsen), dazu 2 bis 3 Plattformen zum Stehen (Schieber, Aufzüge, Drehungen), sechs Figuren der sechs Arten mit zufälligen Eingaben, 600 Takte: nie in der Karte oder einem Körper (die fahrenden gegen die Referenz), nie durch einen fahrenden Körper (der Weg des Kapselmittelpunkts im Rahmen des Körpers, 64 Proben gegen die Referenz), nie im anderen Raum; eine eingeklemmte Figur darf im Körper stecken, bis sie wieder frei ist | 57 600 Schritte, 2207 getragen, 860 geschoben, 496 eingeklemmt, 0 falsch |
| `shape` | 20 Welten mit Karte und 80 Körpern, je 12 Runden mit 30 zufälligen Änderungen (`set_shape` auch zwischen Netz und konvex und stark wachsend, `set_iso`, `set_moving`): die Bäume gültig, jede Abfrage (Strahl, alle Strahlen, Cast, Überlappung, Kontakte, nächster Punkt; 60 je Runde, mit zwei Filtern) Bit für Bit wie in einer neu gebauten Welt mit den neuen Formen; eine tote Id, der Baum eines stillen Körpers, der Netz wird und zurück; die Regeln beim Wachsen (Überlappung, die Tiefe gegen die Referenz, ein Cast nur tiefer, eine Figur daneben genau um Tiefe und Haut herausgedrückt); eine duckende Figur als ein Körper unter niedrigen Decken (8 Karten, 3 Figuren, 400 Takte): nie in etwas | 24 Prüfungen, 0 falsch |

**Ein Bruch** (gebaut, gesehen, zurückgenommen): ohne das Schieben schlagen 8 der 33 Prüfungen von `platform` an (Wände mit
60 und 300 m/s gehen durch die Figur, langsame drücken sie nur heraus statt zu schieben, an der festen Wand klemmt nichts)
und 52 von `platfuzz`.

**Prüfsumme** (`physicstest platforms checksum=`, die vierte Zeile von `--checksum`): ein Hof mit einem Aufzug, einer Bahn,
die hin- und herfährt, einer Drehscheibe, einer Wand, die quer durchfährt, und einer Hülle, die sich um eine schräge Achse
dreht; acht Figuren mit zufälligen Eingaben, 600 Takte (je Takt und Figur Lage, Geschwindigkeit, Boden, getragen, gedreht,
geschoben, eingeklemmt und die übrigen Ereignisse); dann ein Körper, der 100-mal seine Form ändert, mit Strahlen und Casts:
94 969 Werte.

| Ziel | Build | Plattformen | die drei anderen |
| --- | --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung | `9608532cd3913bf2` | unverändert `0c7267a7636aaf7b`, `13dd288c669c6eaa`, `aa7dc55444fa40ef` |
| Linux x86-64, statisch ohne libc, in WSL Ubuntu 24.04 | Entwicklung | `9608532cd3913bf2` | unverändert |
| WebAssembly in Node 22.17 (V8): einfach, SIMD, Threads | Entwicklung | `9608532cd3913bf2` (alle drei) | unverändert |
| macOS ARM64 (Mac mini M2), Rust 1.98.1 | Entwicklung | `9608532cd3913bf2` | unverändert |

`--check` mit den drei neuen Gruppen: 2 049 608 Prüfungen, bestanden unter Windows und Linux (WSL). Nicht gelaufen: der
Android-Emulator (die Bibliothek baut für `aarch64-linux-android`, `cargo check`).

## Starrkörper

Seit U18 (ROADMAP Abschnitt 13, der Teil „Physik 2“ von G7i) bewegt eine `Simulation` die Körper ihrer `World`: statische
(eine Karte), kinematische, die nur ihre Geschwindigkeit bewegt (eine Tür, eine Plattform, ein Aufzug), und dynamische, die
Schwerkraft, Kräfte, Kontakte und Gelenke bewegen. Rays, Casts und der Character-Controller fragen `sim.world()` und sehen
jeden Körper dort, wo er nach dem letzten Schritt ist.

| Teil | Wo |
| --- | --- |
| Masse, Schwerpunkt, Trägheitstensor | [`mass.rs`](../lib/physics/src/mass.rs) |
| Kontaktpunkte (Manifolds) | [`manifold.rs`](../lib/physics/src/manifold.rs) |
| Löser: Körper des Schritts, weiche Kontakte | [`solver.rs`](../lib/physics/src/solver.rs) |
| Gelenke | [`joint.rs`](../lib/physics/src/joint.rs) |
| Simulation: Körper, Schritt, Paare, Sweeps, Schlaf, Ereignisse | [`sim.rs`](../lib/physics/src/sim.rs) |
| Tests, Prüfsumme, Messung | [`apps/physicstest/src/dynamics.rs`](../apps/physicstest/src/dynamics.rs) |

```rust
use jflib::physics::{ContactEvent, Iso, JointKind, Quat, RigidBody, Shape, Simulation, Vec3};

let mut welt = Simulation::new(); // Schwerkraft 9,81 m/s² nach -Y, vier Teilschritte je Schritt
welt.add(RigidBody::fixed(Shape::mesh(karte), Iso::IDENTITY))?;
let kiste = welt.add(RigidBody::dynamic(Shape::cuboid(Vec3::splat(0.5)), Iso::at(Vec3::new(0.0, 5.0, 0.0))))?;
let fass = welt.add(RigidBody::dynamic(Shape::capsule(0.4, 0.3), Iso::at(Vec3::new(1.0, 6.0, 0.0)))
    .with_density(400.0)
    .with_rolling_resistance(0.05))?;

// eine Tür an einem Scharnier (die X-Achse des Gelenks ist seine Achse), bis 100 Grad offen
let pfosten = welt.add(RigidBody::fixed(Shape::sphere(0.05), Iso::at(Vec3::new(4.0, 1.0, 0.0))).with_layers(0, 0))?;
let tuer = welt.add(RigidBody::dynamic(Shape::cuboid(Vec3::new(0.5, 1.0, 0.05)), Iso::at(Vec3::new(4.5, 1.0, 0.0))))?;
let hoch = Quat::from_axis_angle(Vec3::Z, core::f64::consts::FRAC_PI_2);
welt.add_joint(pfosten, tuer, Iso::new(Vec3::new(4.0, 1.0, 0.0), hoch), JointKind::Hinge { limits: Some((0.0, 1.75)), motor: None, spring: None })?;

welt.step(1.0 / 60.0);
let lage = welt.iso(kiste); // für den Renderer
for e in welt.events() {
    if let ContactEvent::Begin { speed, .. } = e { /* ein Geräusch so laut wie der Aufprall */ }
}
```

### API

- **Körper**: `RigidBody::{fixed, dynamic, kinematic}(shape, iso)` mit `with_velocity`, `with_angular_velocity`,
  `with_density` (kg/m³, Vorgabe 1000), `with_mass(MassProps)`, `with_friction` (Vorgabe 0,6; zwei Körper nehmen die Wurzel
  des Produkts), `with_restitution` (0; das Größere), `with_rolling_resistance` (0), `with_damping` (linear 0, Drehung 0,05
  je Sekunde), `with_gravity_scale`, `with_layers(layers, mask)` (zwei Körper stoßen, wenn jede Maske eine Ebene des anderen
  hat), `with_user`, `sensor()`, `bullet()`, `sleepless()`, `gyroscopic()`, `fixed_rotation()`, `asleep()`. Ein Netz kann
  statisch oder kinematisch sein, nicht dynamisch. `BodyError::{DynamicMesh, Mass, NotFinite}`.
- **Simulation**: `new`, `with_params(SimParams)`, `add`, `remove` (mit seinen Gelenken; was ihn berührte, wacht auf),
  `world`, `state(id) -> BodyState { kind, iso, center, linear_velocity, angular_velocity, mass, awake }`, `iso`, `velocity`,
  `velocity_at`, `mass`, `is_awake`, `set_iso`, `set_velocity`, `apply_impulse`, `apply_angular_impulse`, `apply_force`,
  `apply_torque` (für den nächsten Schritt), `move_kinematic(id, ziel, dt)` (setzt die Geschwindigkeiten so, dass er nach
  einem Schritt dort ist, und endet genau dort), `wake`, `set_material`, `set_layers`, `set_gravity_scale`, `hold(id)` (vor jedem
  Schritt: ohne Gewicht und Geschwindigkeit gehalten, bitgleich mit `set_gravity_scale(id, 0)` und `set_velocity(id, 0, 0)`, die ihn
  jedes Mal wecken; liegt er allein, schläft er dabei weiter und kostet nichts), `step(dt)`,
  `events()`, `manifolds()`, `stats()`. `Simulation` ist `Clone`: eine Kopie ist ein Schnappschuss, der zu denselben Bits
  weiterrechnet (die Impulse für den nächsten Schritt und die schlafenden Inseln eingeschlossen) – für einen Client, der
  zurückspult und neu vorhersagt (G7e).
- **Masse**: `Shape::mass_properties(dichte) -> Option<MassProps { mass, center, inertia }>`, `MassProps::new`, `point`,
  `transformed`, `inertia_about` (Steiner), `scaled`, `is_valid`. Neu in `math`: an `Mat3` `inverse`, `transpose`, `mul`, `add`,
  `sub`, `scale`, `determinant`, `rotated(q)` (R M Rᵀ), `outer`, `skew`, `trace`, `diagonal`, `from_cols`, `at`; an `Quat`
  `from_scaled_axis` (genau: Winkel = Betrag), `to_scaled_axis`, `dot`, `is_finite`.
- **Gelenke**: `add_joint(a, b, rahmen, kind)` (der Rahmen in Weltkoordinaten bei den Lagen von jetzt; sein Ursprung ist der
  Anker, seine X-Achse die Achse), `add_distance_joint(a, b, pa, pb, kind)`, `add_joint_local(Joint { a, b, frame_a,
  frame_b, kind, collide_connected, user })`, `remove_joint`, `joint`, `set_joint(id, kind, collide_connected)`, `joints()`,
  `joint_position` (Winkel eines Scharniers, Lage eines Schiebers, Länge eines Abstandsgelenks, Verdrehung eines
  Kugelgelenks), `joint_force` (Kraft und Moment auf b im letzten Teilschritt). `JointKind::{Ball { cone, twist }, Hinge {
  limits, motor, spring }, Fixed, Slider { limits, motor, spring }, Distance { min, max, spring }}`, `JointKind::{BALL, HINGE,
  SLIDER, rod(l), rope(l)}`, `Motor { speed, max_force }`, `Spring { target, hertz, damping_ratio }`, `JointError::{DeadBody,
  SameBody, NothingMoves, NotFinite, Range}`. Ein Gelenk an der Welt hängt an einem statischen Körper (eine kleine Kugel mit
  `with_layers(0, 0)`, die mit nichts stößt).
- **Ereignisse**: `ContactEvent::{Begin { a, b, point, normal, speed }, End { a, b }, SensorBegin { sensor, other },
  SensorEnd { sensor, other }}`; `speed` ist die Annäherung entlang der Normale vor dem Stoß (für die Lautstärke). Ein
  entfernter Körper gibt `End` mit seiner toten Id.
- **Parameter** (`SimParams`): Schwerkraft, 4 Teilschritte, Kontakte 30 Hz mit Dämpfung 10, Gelenke 60 Hz mit Dämpfung 2,
  höchstens 3 m/s Herausdrücken, Restitution ab 1 m/s, 5 mm Schlupf, 2 cm spekulativer Abstand, höchstens 1000 m/s, Schlaf
  nach 0,5 s unter 0,05 m/s, Sweeps an.

### Ein Schritt

1. Kinematische Ziele werden zu Geschwindigkeiten.
2. **Paare**: Jeder wache Körper fragt die Bäume der Welt mit seiner Box, vergrößert um den spekulativen Abstand und um das,
   was er im Schritt zurücklegen kann (|v| dt + |ω| dt · Radius, höchstens sein Radius). Statische Körper suchen nie selbst.
   Ebenen, Sensoren und Gelenke ohne `collide_connected` werden hier gefiltert.
3. **Manifolds** ([Kontaktpunkte](#kontaktpunkte)): bis zu vier Punkte je Normale, gegen ein Netz je Dreieck.
4. **Warmstart**: Jeder neue Punkt übernimmt die Impulse des alten Punkts desselben Paars, der in a’s Rahmen höchstens 2 cm
   (vier Schlupf) entfernt liegt und dessen Normale um weniger als 18° abweicht; die Reibung als Vektor, auf die neue
   Tangentialebene projiziert.
5. **Wecken**: Berührt ein Paar einen schlafenden Körper, wacht dessen Insel auf und sucht im selben Schritt ihre Paare.
6. **Teilschritte** (h = dt / 4), nach dem Soft Step von Box2D v3: Geschwindigkeiten (Schwerkraft, Kräfte, Dämpfung,
   Kreiselkräfte), Warmstart (Gelenke, dann Kontakte), Lösen mit Bias (Gelenke, dann Kontakte), Geschwindigkeiten begrenzen,
   Positionen, Lösen ohne Bias („relax“). Danach einmal Restitution.
7. **Neue Lagen**: Schwerpunkt und Drehung aus den Teilschritten, kinematische Körper genau auf ihr Ziel.
8. **Sweep** eines Körpers, der weiter kam, als seine spekulativen Kontakte reichten: ein Cast gegen das, was sich nicht
   bewegt (für ein `bullet` auch schlafende dynamische Körper), und mit der Bewegung relativ zu ihnen gegen bewegte
   kinematische Körper (ein `bullet` auch gegen bewegte dynamische, die vorher ihren eigenen Sweep hatten). Halt 5 mm vor der
   Fläche entlang ihrer Normale; trifft er einen bewegten Körper, trägt dieser ihn für den Rest des Schritts mit, so
   passieren die beiden einander nicht, aber nur so weit, wie das, was sich nicht bewegt, ihn lässt (ein zweiter Cast über
   diesen Weg). Dann ein Strahl des Schwerpunkts gegen das, was sich nicht bewegt, entlang dieses Wegs: Der Schwerpunkt geht
   nie durch eine Fläche.
9. **Schlaf**: Inseln aus Kontakten und Gelenken (Union-Find über die wachen dynamischen Körper); eine Insel, deren Körper
   alle 0,5 s lang an jedem Punkt langsamer als 0,05 m/s waren, schläft. Ein Körper auf einer bewegten kinematischen Plattform
   bleibt wach.
10. **Ereignisse** aus dem Vergleich mit dem letzten Schritt; die Manifolds schlafender Paare bleiben (für den Warmstart nach
    dem Aufwachen und für `manifolds()`).

### Kontaktpunkte

GJK und EPA geben eine Normale und ein Paar nächster (oder tiefster) Punkte. Ein Quader auf einer Fläche braucht seine vier
Ecken, sonst kippelt er. Wie in Jolt wird deshalb von jeder Form die Fläche genommen, die am meisten entlang der Normale schaut:
die Seite eines Quaders, das Polygon der koplanaren Dreiecke einer Hülle (gegen den Uhrzeigersinn sortiert ohne Winkel, über
Halbebene und Kreuzprodukt), ein Dreieck eines Netzes, die Achse einer Kapsel, sonst ein Punkt. Die Fläche, die paralleler zur
Normale liegt, ist die Referenz; die andere wird an ihren Seitenebenen geschnitten (Sutherland–Hodgman, die Ebenen entlang der
Normale projiziert). Jeder geschnittene Punkt, dessen Abstand zur Referenzebene entlang der Normale höchstens der spekulative
Abstand ist, wird ein Kontakt. Mehr als vier werden auf die vier reduziert, die die größte Fläche aufspannen (der tiefste, der
fernste davon, das größte Dreieck, der größte Zuwachs). Schneiden ergibt nichts (eine Ecke, eine Kugel): der Punkt von GJK.

Gegen ein Netz entsteht ein Manifold je Dreieck, mit der Normale des Dreiecks auf einer inaktiven Kante
([Netze, Nähte und aktive Kanten](#netze-nähte-und-aktive-kanten)); Dreiecke mit gleicher Normale (innerhalb 2,6°) werden ein
Manifold. Ein Quader über der Naht zweier Bodendreiecke hat einen mit vier Punkten (Test `contact`).

Eine Kapsel gibt beide Enden ihrer Achse, außer sie steht entlang der Normale: Gab sie schräg nur das untere Ende, kippte sie in
einem Schritt mit dem oberen Ende in den Boden und ritt dann auf den zweiseitigen Dreiecken hindurch (gefunden im Haufen des
Tests `stack`: eine Kapsel von 2,6 cm Radius fiel durch das Netz).

### Entscheidungen

- **Soft Step** (Box2D v3, Catto: „Solver2D“, 2024), in 3D: Kontakte und Gelenke sind gedämpfte Federn, implizit über einen
  Teilschritt gelöst; der Bias drückt Überlappungen mit höchstens 3 m/s auseinander, ohne zu überschießen, der Relax-Durchgang
  nimmt die Geschwindigkeit des Drückens wieder heraus. Kontakte mit 30 Hz (gegen Unbewegtes 60 Hz) und Dämpfung 10, Gelenke
  mit 60 Hz und Dämpfung 2, wie in Box2D. Gemessen: Kontakte mit 60 Hz sinken viermal weniger ein, aber ein Turm aus 12
  Kisten zitterte 1 cm zur Seite und schlief nicht ein, der Haufen auch nicht; Gelenke mit 120 Hz dehnten sich im Aufprall von
  Ragdolls weniger (2,5 statt 3,8 cm), gewannen aber bei 1:100 Masse an langen Hebeln bis zum 120-fachen an Energie.
- **Spekulative Kontakte**: Ein Punkt mit Spalt erlaubt dem Paar, sich im Teilschritt genau bis zur Berührung zu nähern, starr
  (Bias = Spalt / h). Der Spalt folgt den Körpern durch die Teilschritte – an den **Punkten der Kerne**: dem Mittelpunkt einer
  Kugel, einem Punkt der Kapselachse, der Oberfläche sonst. Folgte er dem Kontaktpunkt auf der Oberfläche, öffnete eine
  rollende Kugel einen Spalt, der nicht da ist (r (1 − cos θ) je Teilschritt): ein Kügelchen mit 500 m/s, das der Sweep auf eine
  1 mm dünne Wand gesetzt hatte, drehte sich mit 200 rad/s und ging durch sie hindurch.
- **Die Reichweite** der Paare und Punkte wächst mit dem, was ein Körper im Schritt zurücklegen kann, höchstens sein Radius;
  darüber hinaus sweept der Schritt. So hält eine fallende Kiste genau am Boden, ohne erst einzusinken.
- **Sweeps** halten 5 mm vor der Fläche, entlang ihrer Normale: So beginnt der nächste Schritt mit einem Spalt, also starr.
  Ein Halt genau auf der Fläche (Spalt −2 · 10⁻¹⁶ durch Rundung) fiel in den weichen Zweig, der von 500 m/s nur 97 % nimmt; der
  Rest trug das Kügelchen durch ein Dreieck. Ein Halt zurück entlang der Bewegung bremste Körper, die eine Fläche streifen.
- **Der Strahl des Schwerpunkts**: Eine Kiste, die mit 120 m/s und 30 rad/s aufschlägt, dreht sich mit bis zu 190 rad/s, drei
  Radiant je Schritt; keine Kontaktpunkte vom Anfang des Schritts folgen dem, eine Ecke kann einen Schritt lang 15 cm im Boden
  stecken. Solange der Schwerpunkt auf der richtigen Seite bleibt, drückt der Kontakt sie heraus. Ein zweiseitiges Dreieck,
  über das der Schwerpunkt schon hinaus ist, drückte sie dagegen hindurch.
- **Kontakte gegen Unbewegtes zuletzt**, und eine Überlappung tiefer als ein Viertel der kleinsten Ausdehnung des bewegten
  Körpers starr: Eine Kugel von 2,5 cm unter einem 100 kg schweren Körper sank sonst mit der weichen Feder (Last / m_eff ·
  g / ω²) mehr als ihren Radius in das Netz und fiel hindurch.
- **Gelenke**: die Teile nacheinander, das Wichtigste zuletzt (Motor und Feder, Grenzen, gesperrte Drehungen, der Anker).
  Grenzen sind einseitig und spekulativ wie Kontakte. Von einem Fehler geht je Durchgang höchstens 0,2 m und 8° in den Bias
  (wie `maxLinearCorrection` und `maxAngularCorrection` in Box2D 2.4): Ein Gelenk, das 2 rad außerhalb seiner Grenzen
  angelegt wird, kommt zurück, statt seinen Körper mit 136 rad/s herumzureißen. Die Impulse der Gelenke gehen zu 85 % in den
  nächsten Teilschritt (Bullets `warmstartingFactor`): Ein Körper zwischen zwei Gelenken, die einander widersprechen (eine
  Kugel, an zwei schwere Körper geschweißt), sammelt große Impulse, die sich aufheben; dreht er sich, heben sie sich nicht mehr
  auf. In 24 zufälligen Szenen mit allen Gelenkarten gewann eine das 60-fache an Energie, mit 85 % keine (mit 80 % hingen die
  Ketten 7 mm durch).
- **Geschwindigkeiten** werden nach dem Lösen noch einmal begrenzt (1000 m/s, eine Achteldrehung je Teilschritt), nicht nur
  vorher: Widersprüchliche Gelenke an einem leichten Körper mit langen Hebeln drehten ihn sonst mit 8000 rad/s.
- **Drehen**: `Quat::from_scaled_axis(ω h)` ist genau (eine Drehung mit fester Rate dreht um Rate · Zeit, Test `motion`); der
  Trägheitstensor in Weltkoordinaten bleibt über den Schritt der vom Anfang (ihn je Teilschritt neu zu drehen machte die
  Zufallsszenen schlechter, nicht besser). **Kreiselkräfte** (`gyroscopic()`) nach Jolt: ein expliziter Schritt des Drehimpulses
  im Körperrahmen, auf seinen Betrag zurückgesetzt. Bullets impliziter Schritt verlor in 20 s 8,6 % des Drehimpulses, Jolts
  weniger als 2 %; die Kiste dreht sich um ihre mittlere Achse wie im All um (Dschanibekow-Effekt).
- **Rollwiderstand** (wie in Box2D 3.1): Die gegenseitige Drehung wird mit höchstens c × Normalkraft × kleinster Radius
  gebremst. Ohne ihn rollt eine Kugel, gebremst nur von der Dämpfung, eine Minute weiter.
- **Massen**: Kugel, Kapsel (Zylinder und Halbkugeln, deren Schwerpunkt 3r/8 jenseits des Zylinders liegt) und Quader
  geschlossen; eine Hülle über die Tetraeder zwischen einem inneren Punkt und ihren Dreiecken (das zweite Moment eines
  Tetraeders mit einer Ecke im Ursprung ist det / 120 · (a aᵀ + b bᵀ + c cᵀ + s sᵀ), s = a + b + c), dann Steiner zum
  Schwerpunkt.
- **Bitgleich** wie die Abfragen: nur `+ − × ÷`, korrekt gerundete Wurzeln und `rt`s portables `sin`, `cos`, `atan2`; alles in
  der Reihenfolge der Slots, keine ungeordneten Container, keine Threads. Gelöst wird in der Reihenfolge der Paare (a, b), über
  einen sortierten Index: in der Reihenfolge ihres Entstehens kamen die Kontakte von Inseln, die mitten in der Suche aufwachen,
  zuletzt, und der Haufen des Tests `stack` schlief nie ein (in der Reihenfolge der Paare nach 367 Schritten).

### Tests der Starrkörper

| Gruppe | Prüft | Ergebnis |
| --- | --- | --- |
| `mass` | Kugel und Quader gegen die geschlossene Form (10⁻¹⁴), Kapseln gegen Scheiben mit Simpson (400 000 Scheiben, 10⁻⁶), 200 Hüllen aus den Ecken gedrehter und verschobener Quader gegen den Quader (10⁻⁹), 500 Tetraeder gegen die Formeln von Tonon (2004, 10⁻⁸), ein Polyeder aus 3200 Punkten gegen die Kugel (1 %), Steiner; was verweigert wird: negative Größen und ein Tensor, dessen Diagonale gut aussieht, der aber ein negatives Hauptmoment hat (auch von `Simulation::add`), während ein gedrehter Quader gültig bleibt; Tensoren jeder Größe (ein gültiger von 2⁶⁰⁰, der ungültige bei 2⁻⁶⁰⁰), einer 10⁻⁵ neben der Dreiecksungleichung (verweigert), die Grenze von 10⁻⁹ der Summe (2⁻²⁷ darüber verweigert, 2⁻²⁹ nicht), Stab, Platte und die Grenze in 100 Drehungen (gültig, eine Platte 10⁻⁷ darüber nicht); die Inverse einer Diagonale aus 10⁻¹⁰⁵ (10⁻¹²), von diag(2⁻³⁰⁰, 2⁻³⁰⁰, 2³⁰⁰) (genau) und einer Matrix, deren Zeilen 2⁶⁰⁰ auseinander liegen (10⁻¹²) | 1409 Prüfungen, 0 falsch |
| `motion` | freier Fall und Wurf gegen die genaue Summe des Integrators (y = y₀ + v₀ h k + g h² k (k+1)/2 nach k Teilschritten; 10⁻⁹), eine feste Drehung genau, Dämpfung genau, Kräfte, Impulse, ein kinematischer Körper genau auf seinem Ziel, Schwerkraftfaktor 0, Kreiselkräfte (Drehimpuls auf 2 %, die Kiste schlägt um; ohne sie bleibt ω), ein kinematischer Körper mit fester Drehung bleibt ungedreht, eine Bewegung über unendliche Zeit wird verweigert | 26, 0 falsch |
| `contact` | Kugel, Quader, Kapsel kommen auf dem Boden zur Ruhe (höchstens 6 mm darin) und schlafen ein; Restitution 0,5, 0,8, 1 (Steighöhe e² h auf 4–5 %); Reibung auf 20°: 0,6 hält (unter 5 mm in 1,5 s), 0,2 und 0 gleiten mit g (sin − μ cos) (3 %); eine Kugel rollt mit 5/7 g sin (2 %); Rollwiderstand bremst mit 5/7 c g, ohne ihn rollt sie weiter; Kugeln stoßen frontal (Impuls auf 10⁻⁹, elastisch tauschen sie, plastisch gemeinsam); ein Quader auf einem Netz: ein Manifold mit vier Punkten über die Nähte; eine Kugel in einem Tal aus zwei Flächen 2° auseinander: ein Manifold, jeder Punkt auf der Linie durch ihren Mittelpunkt (10⁻⁹ m; ohne das Umrechnen auf die Normale der Gruppe 3,5 cm daneben); eine kinematische Plattform trägt und hebt eine Kiste; Massen 1:10 (mm) und 1:100 (bleibt oben) | 27, 0 falsch |
| `stack` | Türme aus 5 und 12 Kisten stehen (Spitze 0,1 und 5,6 mm zur Seite) und schlafen ein, eine Pyramide aus 12 Reihen (78 Kisten), ein Haufen aus 120 Formen aller Arten mit Rollwiderstand in einer Grube auf einem Netz: nichts verlässt sie oder steckt im Boden, alles schläft ein (nach 367 Schritten); `hold` gegen die beiden Aufrufe, für die es steht: 24 Szenen zu 500 Schritten, in denen auf zehn gehaltene Quader etwas fällt, sie gestoßen, losgelassen, versetzt und verbunden werden, jeder Körper und jedes Ereignis nach jedem Schritt Bit für Bit | 0 falsch |
| `joint` | Pendel (Periode gegen 2π √(I/(m g L)) mit der Reihe in der Amplitude, 5° und 60°, 0,5 %), die Kraft des Gelenks (m g auf 1 %), eine Kette aus 20 Gliedern (im Schwung 1,7 cm, in Ruhe 4,9 mm), eine Tür in ihren Grenzen (2°), Motoren (Drehzahl auf 1 %, ein schwacher auf sein Moment), Federn an Scharnier, Schieber und Abstand (Periode 3 %), Schweißen im Sturz (1 cm, 1,5°), ein Kragbalken, ein Schieber an seiner Grenze und mit Motor, Seil und Stange, Kugelgelenk mit Kegel und Verdrehung (3°), acht Ragdolls auf einem Boden mit Kisten (im Aufprall 3,5 cm und 10,9°, in Ruhe 0,9 mm und 0,9°), Gelenke außerhalb ihrer Grenzen angelegt, eine Stange aus einem Punkt (kommt auf ihre Länge), ein Seil, das eine Last hielt und dessen Anker dann zusammengelegt werden (zieht nichts: freier Fall auf 10⁻⁹), ein Schieber, dem der Motor genommen wird, während er noch beschleunigt (gleitet weiter, statt vom alten Impuls getrieben zu werden), eine Last an einem kinematischen Träger mit 0,01 m/s (bleibt wach und fährt mit), Achsen gegeneinander (der Kegel holt sie zurück); was verweigert wird, auch Grenzen, die keine Lage erfüllt, und ein Rahmen, der nicht endlich ist (eine Feder von 10²⁰⁰ Hz nicht) | 43, 0 falsch |
| `ccd` | ein Kügelchen von 1 cm mit 500 m/s gegen eine 1 mm dünne Wand und gegen ein Netz (ohne Sweep geht es durch, die Gegenprobe), ein `bullet` gegen eine leichte Kiste (sie bewegt sich; ohne `bullet` geht es durch), 200 Formen aus bis zu 20 m mit 50 bis 150 m/s und 30 rad/s auf den Boden geworfen: kein Schwerpunkt im Boden, nach 4 s keiner mehr als 2 cm darin; zwei Kugeln 1,5 m auseinander, die je 1 m im Schritt aufeinander zufliegen (sie finden einander), ein `bullet` quer über die Bahn eines bewegten Körpers (es hält, wo sie sich treffen), ein `bullet` gegen eine schlafende Kiste außer Reichweite seiner Kontakte (es hält an ihr, sie wacht auf und bewegt sich), ein `bullet` und eine kinematische Kiste, die aufeinander zufliegen (sie trägt es weiter, die beiden passieren einander nicht), eine schnelle Kiste, die eine kinematische quer mitnimmt, nicht durch einen kleinen statischen Block auf diesem Weg (ohne ihn ganz mit) | 13, 0 falsch |
| `events` | ein `Begin` beim Aufprall mit der Geschwindigkeit √(2 g h) (5 %), keines in Ruhe, `End` beim Abheben und beim Entfernen; ein Sensor meldet Eintritt und Austritt und bremst nicht (die Fallgeschwindigkeit bitgenau), auch für einen kinematischen Körper (in dieser Reihenfolge); eine Kiste in einem Sensor schläft ein; ein Sensor, der von einer schlafenden Kiste weg und auf sie zurück versetzt wird, meldet Austritt und Eintritt; ein Boden mit neuen Ebenen beendet den Kontakt einer schlafenden Kiste | 11, 0 falsch |
| `dynfuzz` | 24 zufällige Szenen (Kiste oder Netz als Boden, 50 Körper aller Formen, Dichten 50 bis 20 000, bis 15 m/s und 20 rad/s, Gelenke aller Arten mit Grenzen, Motoren, langen Hebeln, auch mehrere an einem Körper): nichts nicht Endliches, kein Schwerpunkt im Boden, keine Energie außer der, die Motoren geben können (2 %); dieselbe Szene zweimal Bit für Bit gleich, eine Kopie rechnet gleich weiter; Hinzufügen und Entfernen im Lauf; was verweigert wird | 140, 0 falsch |

Wo eine Grenze im Test steht, ist sie gemessen und begründet; was die weichen Federn kosten, steht unter
[Grenzen der Starrkörper](#grenzen-der-starrkörper).

### Prüfsumme der Starrkörper

Die dritte Zeile von `physicstest --checksum` (`physicstest dynamics checksum=`) rechnet die Szene `showcase` 600 Schritte
lang: die Karte der Tests, ein Haufen aus 80 Formen mit Rollwiderstand, eine Pyramide aus 6 Reihen auf einem Sockel, zwei
Ragdolls, eine Kette aus 12 Gliedern, ein Rad mit Motor, ein Schieber mit Feder, ein Ball an einem Seil, eine kinematische
Plattform mit vier Kisten, ein Sensor. Je Schritt und Körper Schwerpunkt, Lage, Drehung, beide Geschwindigkeiten und ob er wach
ist, jedes Ereignis, alle 10 Schritte Lage und Kraft jedes Gelenks und die Zähler: 1 547 713 Werte.

| Ziel | Build | Starrkörper (U18) | Abfragen, Controller |
| --- | --- | --- | --- |
| Linux x86-64 (statisch ohne libc) | Entwicklung und Release (fat LTO) | `aa7dc55444fa40ef` | unverändert `0c7267a7636aaf7b`, `13dd288c669c6eaa` |
| Windows x86-64 unter Wine | Entwicklung und Release | `aa7dc55444fa40ef` | unverändert |
| WebAssembly in Node 22 (V8): einfach und SIMD | Entwicklung | `aa7dc55444fa40ef` | unverändert |

Seit den [inneren Kanten an Ecken](#innere-kanten-an-ecken-militär-welle-1) (18.12.2026): `0619665da48872b8` mit 1 547 738 Werten unter Windows und Linux;
die anderen Ziele sind dafür nicht gelaufen. Seit der [Seite an einer flachen Kante](#die-seite-an-einer-flachen-kante-spiel-2-geländewelle) (23.12.2026): `b7e9733e3ff19ad0`
mit 1 547 773 Werten.

`--check` bestand auf allen drei mit 2 049 533 Prüfungen. Nicht gelaufen: macOS (kein Mac in dieser Sitzung), Android
(kein Emulator), ARM64 unter `qemu-aarch64` (nicht installiert), der Threads-Build für den Browser (braucht `rust-src`).

### Messwerte der Starrkörper

`physicstest --bench dynamics --runs 3` im Release-Build unter Linux, ein Kern eines i7-1165G7 (der Rechner wird von anderen
Sitzungen mitbenutzt, die Werte schwanken um 10 bis 20 %), Mediane. Die Szene `showcase` in drei Größen: die erste Sekunde (alles
fällt und stößt, der teure Teil) und die vier danach.

| Szene | Körper | ms je Schritt, 1. Sekunde | ms je Schritt, danach | nach 5 s wach | Manifolds / Punkte |
| --- | ---: | ---: | ---: | ---: | ---: |
| 100 Formen, Pyramide aus 8 Reihen, 4 Ragdolls | 207 | 0,65 | 0,88 | 63 | 385 / 1007 |
| 300 Formen, 12 Reihen, 8 Ragdolls | 493 | 1,8 | 3,2 | 228 | 1040 / 2685 |
| 1000 Formen, 16 Reihen, 16 Ragdolls | 1339 | 6,8 | 14,8 | 731 | 3175 / 7330 |
| eine Pyramide aus 10 Reihen (nie schlafend) | 55 | 0,47 | | | |
| eine Pyramide aus 20 Reihen (nie schlafend) | 210 | 2,1 | | | |

Bei 60 Schritten je Sekunde brauchen 207 Körper rund 5 % eines Kerns, 493 rund 19 %, 1339 rund 90 %. Ein Profil (callgrind) des
Benchmarks vor den letzten Umbauten: Kopien (`memcpy`) 27 %, das Lösen der Kontakte 19 % (darin die Impulse auf die Körper,
Matrix mal Vektor, 8 %), GJK und EPA der Manifolds 17 %, die Suche der Paare in den Bäumen 14 %. Die Umbauten brachten 15 bis
20 %: die Löserkörper werden an Ort und Stelle gelöst statt kopiert (184 Byte je Körper, acht Durchgänge je Teilschritt), die
Constraints (je rund ein Kilobyte) entstehen an Ort und Stelle und werden über einen sortierten Index gefunden statt
umsortiert. Offen sind die Kopien des Simplex in GJK (rund 6 %); GJK gehört auch den Abfragen, ein Umbau dort ist ein eigener Schritt.

### Grenzen der Starrkörper

- **Weiche Kontakte sacken unter Last**: um Last / m_eff · g / ω², bei 30 Hz 0,28 mm je Vielfaches der eigenen Masse. Ein
  Turm aus 12 Kisten ist an der Spitze 3,6 cm niedriger, als er gestapelt wurde (5 Kisten: 5,5 mm); ein schwerer Körper auf
  einem 100-mal leichteren drückt sich 4 cm in ihn, der leichte 1 cm in den Boden (bei 1:10 sind es Millimeter). Wie in Box2D:
  Mehr Teilschritte helfen erst zusammen mit einer höheren Frequenz, und 60 Hz zittern (oben).
- **Weiche Gelenke geben nach**: Eine Kette aus 20 Gliedern geht im Schwung bis 1,7 cm auseinander, in Ruhe 4,9 mm; ein
  Ragdoll, der aus bis zu 4 m aufschlägt, für ein paar Schritte bis 3,5 cm und 11° über eine Grenze (der Boden wird zuletzt
  gelöst und drückt das Glied über den Kegel); in Ruhe halten sie auf 1 mm und 1°.
- **Drehung im Sweep fehlt**: Sweeps verschieben, sie drehen nicht. Die Drehung decken nur die spekulativen Kontakte ab,
  und die reichen höchstens `max(extent_max, speculative_distance)` weit: Ein langer Körper, der sich mehr als etwa einen
  Radiant je Schritt dreht, kann ein Ende durch eine dünne Wand schieben, eine Ecke einen Schritt lang im Boden stecken; der
  Schwerpunkt geht nie hindurch.
- **Kontaktereignisse** nur `Begin` und `End` je Paar (mit der Annäherung); kein Rückruf, der einen Kontakt ändert oder
  verwirft (Plattformen, durch die man von unten springt), keine Kräfte je Punkt außer über `manifolds()`.
- Nicht gebaut: mehrere Formen je Körper, dynamische Netze und konvexe Zerlegung, ein elliptischer Kegel und ein Gelenk mit
  sechs frei wählbaren Achsen, Zahnräder und Riemen, weiche Körper und Stoff, Auftrieb, Threads (Inseln oder
  Graphfärbung), SIMD (Fahrzeuge seit Spiel 2, Welle 1b: [Fahrzeuge](#fahrzeuge)). Der Character-Controller schiebt keine
  Körper (das Spiel gibt ihnen Impulse) und fährt auf den Körpern einer `Simulation` nur mit, wenn das Spiel sie mit
  `World::set_moving` meldet ([Bewegte Plattformen](#bewegte-plattformen)) oder `Simulation::set_world_motion` einschaltet.

## Fahrzeuge

Spiel 2, Welle 1b ([GAME2.md](GAME2.md)): Autos von etwa 1912 (50 bis 70 km/h, Hinterradantrieb, drei Gänge und ein
Rückwärtsgang, schmale Reifen, Pflaster und Landstraßen), später viel Verkehr (Welle 4). Ein Fahrzeug
([`vehicle.rs`](../lib/physics/src/vehicle.rs)) ist kein eigener Körper: Es treibt einen dynamischen Körper einer
`Simulation` an (das Fahrgestell) und wirkt in deren Löser. Seine Räder sind Abfragen entlang ihrer Federung, keine
Körper.

```rust
use jflib::physics::{Iso, MassProps, Mat3, RigidBody, Shape, Simulation, Vec3, VehicleInput, VehicleParams, WheelParams};

// das Fahrgestell: ein Quader, der die Räder umschließt (er trifft Wände und andere Körper), 1200 kg, Schwerpunkt tief
let fahrgestell = welt.add(RigidBody::dynamic(Shape::cuboid(Vec3::new(0.8, 0.45, 2.1)), Iso::at(Vec3::new(0.0, 0.96, 0.0)))
    .with_mass(MassProps::new(1200.0, Vec3::new(0.0, -0.2, 0.0), Mat3::diagonal(Vec3::new(1845.0, 2020.0, 337.0)))))?;
// vier Räder im Rahmen des Fahrgestells (+X rechts, +Y oben, −Z vorn): vorn gelenkt, hinten angetrieben und gebremst
let mut raeder = Vec::new();
for (x, z, vorn) in [(-0.7, -1.6, true), (0.7, -1.6, true), (-0.7, 1.3, false), (0.7, 1.3, false)] {
    let mut rad = WheelParams::at(Vec3::new(x, -0.46, z)); // die Nabe am Anschlag
    if vorn { rad.steer = 1.0 } else { rad.driven = true; rad.brake = 700.0; rad.handbrake = 600.0 }
    raeder.push(rad);
}
let auto = welt.add_vehicle(fahrgestell, VehicleParams { wheels: raeder, mask: !FIGUREN, ..VehicleParams::default() })?;

// in jedem Takt: was der Fahrer tut, dann der Schritt
welt.set_vehicle_input(auto, VehicleInput { throttle: 0.6, brake: 0.0, steer: -0.2, gear: 2, handbrake: 0.0 });
welt.step(1.0 / 60.0);
let a = welt.vehicle(auto).unwrap();
// a.speed(), a.rpm(), a.gear(); je Rad: contact, body, triangle, point, normal, compression, load, spin, angle, steer,
// slip_ratio, slip_angle, longitudinal, lateral, slip_speed; a.wheel_iso(k, &welt.iso(fahrgestell).unwrap()) zum Zeichnen
```

### API

- **`Simulation`**: `add_vehicle(fahrgestell, VehicleParams) -> Result<VehicleId, VehicleError::{DeadBody, NotDynamic,
  Taken, Wheels, NotFinite, Range}>`, `remove_vehicle`, `vehicle(id) -> Option<&Vehicle>`, `vehicles()`,
  `set_vehicle_input(id, VehicleInput { throttle, brake, steer, gear, handbrake })` (außerhalb des Bereichs begrenzt, NaN
  als 0; eine geänderte Eingabe weckt das Fahrgestell), `set_world_motion(bool)`, `world_motion()`, `set_moved(id, von,
  nach)` (seit Spiel 2, Welle 5: setzt einen Körper dorthin, wo ihn ein Schritt ließ, samt dessen Bewegung; für Stände, die
  zwischen zwei Schritten gespeichert werden, wenn eine Figur auf dem Körper mitfährt). Wer das Fahrgestell
  entfernt, entfernt sein Fahrzeug mit. Eine Kopie der `Simulation` enthält ihre Fahrzeuge und rechnet zu denselben Bits
  weiter.
- **`VehicleParams`**: `wheels` (1 bis `MAX_WHEELS` = 16 `WheelParams`), `engine: Engine { torque: Vec<(U/min, N m)>,
  idle_rpm, launch_rpm, braking }` (`torque_at`, `max_rpm`), `gearbox: Gearbox { forward, reverse, final_drive, efficiency
  }`, `max_steer`, `ackermann` (0 bis 1), `drag` (½ ρ c_w A), `rolling_resistance`, `cast: WheelCast::{Ray, Sphere,
  Cylinder}`, `mask` (was die Räder berühren). `Default` ist der Antrieb des Testautos ohne Räder.
- **`WheelParams`** (`default`, `at(nabe)`): `position` (die Nabe am Anschlag, im Rahmen des Fahrgestells), `direction`
  (wohin die Nabe beim Ausfedern geht, Vorgabe −Y), `travel`, `radius`, `width`, `stiffness`, `preload`, `bump_damping`,
  `rebound_damping`, `inertia`, `steer` (Anteil am Lenkwinkel), `driven`, `brake`, `handbrake` (N m), `tyre: Tyre {
  friction, lateral, slip_peak, angle_peak, slide }`.
- **`Vehicle`**: `chassis`, `params`, `input`, `wheels() -> &[WheelState]`, `speed` (entlang −Z des Fahrgestells),
  `rpm`, `gear`, `wheel_iso(k, &lage_des_fahrgestells)` (das Rad zum Zeichnen: Achse entlang X, gelenkt und gedreht, die
  Nabe, wo die Feder sie hält).
- **`WheelState`**: `contact`, `body`, `triangle`, `point`, `normal`, `compression`, `load` (N entlang der Normale),
  `spin` (rad/s, vorwärts positiv), `angle` (0 bis 2π), `steer`, `slip_ratio`, `slip_angle`, `longitudinal`, `lateral`
  (N, links positiv), `slip_speed` (m/s, wie schnell die Aufstandsfläche rutscht: Bremsspuren, Quietschen).

### Ein Schritt

1. **Casts** am Anfang des Schritts, in der Lage, mit der er beginnt: Jedes Rad schiebt seine Form (Strahl, Kugel oder
   Zylinder) von einem Radius über dem Anschlag entlang der Federung nach unten, gegen die Welt ohne das Fahrgestell und
   ohne Sensoren, gefiltert mit `mask`. Ein Treffer ist sein Kontakt für den Schritt: der Körper, das Dreieck, die Normale,
   die Einfederung. Die Kräfte greifen dort an, wo die Achse der Federung die Ebene des Kontakts durchstößt. Ein Kontakt,
   dessen Normale um mehr als 84° gegen die Federachse kippt, trägt nicht (eine Wand neben dem Rad: die trifft der Quader).
2. In jedem **Teilschritt**, vor Gelenken und Kontakten: der **Luftwiderstand** am Fahrgestell; der **Motor**: die Drehzahl
   aus dem Mittel der angetriebenen Räder und dem Gang, darunter `launch_rpm` mit Gas die schleifende Kupplung (der Motor
   hält diese Drehzahl), ohne Gas über `idle_rpm` die Motorbremse, darunter offen; das Moment zu gleichen Teilen auf die
   angetriebenen Räder (offenes Differential), über dem letzten Punkt der Kurve nichts (Regler).
3. **Warmstart**: die Impulse des letzten Teilschritts (auch über den Schritt hinweg, als Kräfte gespeichert).
4. **Federn und Anschläge aller Räder**: die Feder entlang der Normale, implizit über den Teilschritt gelöst mit ihrer
   eigenen Steifigkeit und Dämpfung (Catto, „Soft Step“: Steifigkeit k / cos² und Dämpfung d / cos² entlang der Normale, die
   Kraft (Vorspannung + k x) / cos; jede Steifigkeit ist stabil); die Einfederung folgt den Teilschritten aus der Bewegung
   des Fahrgestells gegen die Ebene des Kontakts. Am Anschlag ein starrer Kontakt, vorher spekulativ.
5. **Reifen aller Räder**: der Schlupf ohne die eigenen Impulse des Rads in diesem Teilschritt; daraus die Kraft der
   Reifenkurve als Grenze; die Impulse halten den Schlupf an, wenn weniger genügt. Längs bilden Reifen (Aufstandsfläche
   gegen Straße) und Bremse (Rad gegen Fahrgestell, dazu Rollwiderstand und Motorbremse) einen Block aus zwei Reibungen,
   genau gelöst; quer eine Reibung.
6. Nach den Lagen drehen sich die Räder um ihren Spin; die Entspannung („relax“) löst nur die Anschläge noch einmal.
7. Nach den Teilschritten: der Zustand jedes Rads, die Impulse für den nächsten Schritt; ein Fahrzeug mit Gas im Gang
   oder drehenden Rädern hält sein Fahrgestell wach.

Die Kräfte wirken auf das Fahrgestell, ihre Gegenkräfte auf den Körper unter dem Rad, wenn er sich im Löser bewegt (ein
Auto auf einer Kiste, auf einem anderen Auto); ein schlafender wacht auf. Ein kinematischer Körper (eine Plattform)
nimmt die Räder mit seiner Geschwindigkeit mit.

### Das Reifenmodell

Schlupf längs s = (Umfangsgeschwindigkeit − Geschwindigkeit über Grund) / die größere von beiden, quer t = v_quer / dieselbe
Geschwindigkeit (der Tangens des Schräglaufwinkels). Skaliert auf ihre Spitzen: x = s / `slip_peak`, y = t /
tan(`angle_peak`), σ = √(x² + y²). Die Kraft ist μ N g(σ) in Richtung (x, y), in einer Ellipse mit μ längs und μ ·
`lateral` quer; g(σ) = σ (2 − σ) bis zur Spitze bei σ = 1, dann glatt hinunter auf `slide` bei σ = 3. μ = `friction` mal
die Reibung des Körpers unter dem Rad (`RigidBody::friction`: der Grip der Straße).

Im Löser ist diese Kraft die **Grenze** einer Reibung, die den Schlupf anhält: Ist sie größer als nötig, steht die
Aufstandsfläche (der Reifen haftet: kein Kriechen am Hang, bei jeder Geschwindigkeit stabil); ist sie kleiner, gibt der
Reifen genau sie (der Reifen arbeitet auf seiner Kurve: Schräglauf in der Kurve, Schlupf beim Anfahren). Explizit wäre die
Kraft der Kurve bei langsamer Fahrt instabil (bei 1 m/s ändert ein Teilschritt den Schlupf um mehr, als er ist); so ist sie
es nie.

### Parameter: das Testauto von 1912

| Teil | Wert | Warum |
| --- | --- | --- |
| Masse, Schwerpunkt | 1200 kg, 0,75 m hoch, 1,3 m vor der Hinterachse (45 % vorn) | ein Tourenwagen der Zeit mit Fahrer |
| Radstand, Spur | 2,9 m, 1,4 m | |
| Fahrgestell | Quader 1,6 × 0,9 × 4,2 m, Unterkante 0,5 m über dem Boden | umschließt die Räder: Wände trifft er zuerst |
| Räder | 820 mm (Radius 0,41 m), 120 mm breit, 2 kg m², Zylinder-Cast (32 Seiten) | Holzspeichenräder mit Luftreifen 820 × 120 |
| Federn | 42 000 N/m, Weg 0,15 m, Dämpfer 1800 / 3000 N s/m (Einfedern / Ausfedern) | in Ruhe 63 / 77 mm eingefedert, 1,9 Hz, Dämpfungsgrad 0,25 / 0,4 (Blattfedern mit Reibungsdämpfern) |
| Reifen | μ 1 (mal die Straße), Spitze bei 15 % Schlupf und 10° Schräglauf, gleitend 70 % | Diagonalreifen: weich, Spitze spät |
| Motor | Vierzylinder: 80 N m bei 450 U/min, 112 N m bei 1100, 102 N m bei 1500 (16 kW, 22 PS), Regler bei 1900; Leerlauf 450, Kupplung greift ab 900; Motorbremse 25 N m | |
| Getriebe | 3,2 / 1,8 / 1,0, rückwärts 3,8, Achse 3,4, Wirkungsgrad 0,85 | Höchstgeschwindigkeit 26,8 / 46,9 / 68,1 km/h, rückwärts 22,6 km/h (gemessen) |
| Lenkung | 35°, voller Ackermann | die Mitte der Hinterachse auf einem Kreis von 4,1 m Radius |
| Bremsen | nur hinten: Fußbremse 700 N m je Rad, Handbremse 600 N m | 1912 meist ohne Vorderradbremse: rund 0,3 g (aus 50 km/h 32 m), kein Rad blockiert auf trockenem Pflaster |
| Luft, Rollen | ½ ρ c_w A = 1,35 (c_w 0,9, 2,5 m²), c_r 0,02 | offene Karosserie, schmale Reifen auf rauer Straße |

### Entscheidungen

- **Im Löser der `Simulation`, nicht daneben.** Ein Fahrzeug außerhalb (Kräfte vor dem Schritt, wie Bullets
  `btRaycastVehicle`) kann die Schwerkraft eines Teilschritts nicht aufheben: ein gebremstes Auto am Hang kriecht
  (überschlagen rund 2 cm/s bei 20 %), und steife Federn und Reifen sind bei 60 Hz explizit instabil. Im Löser wirken Federn und Reifen
  in jedem Teilschritt nach der Schwerkraft und vor den Lagen, also kriecht nichts, und eine Kopie der `Simulation` nimmt
  die Fahrzeuge mit.
- **Räder als Zylinder** (`WheelCast::Cylinder`, Vorgabe), gemessen gegen Strahl und Kugel (`--bench casts`,
  [Messwerte](#messwerte-der-fahrzeuge)): Ein Strahl sieht eine Bordsteinkante erst, wenn die Nabe darüber ist, und setzt
  das Rad dann in einem Schritt oben ab: Über einen Bordstein von 12 cm bremst er das Auto mit 1 m/s², bei 3 wie bei 6
  m/s (als wäre dort eine Rampe ohne Länge), und auf Pflaster nimmt er jeden Stein als Stufe (senkrecht im Mittel 6,5
  m/s²). Runde Räder treffen die Kante vor der Nabe, werden gebremst und gehoben wie ein echtes Rad (10 bis 25 m/s² bei 3
  m/s, mit der Geschwindigkeit stark steigend) und rollen über die Steine (2,2 bis 2,8 m/s²). Die Kugel ist so breit wie
  hoch: Sie trifft einen Bordstein 5 cm neben dem Reifen (116 Radschritte auf 18 m), der Zylinder nicht. Der Zylinder ist
  eine Hülle aus 2 × 32 Punkten, eine Ecke unten: Mit 16 Seiten lagen seine Flächen bis 8 mm innerhalb des Kreises (ein
  Drittel der Höhe eines Steins) und das Pflaster rüttelte mit 3,8 statt 2,8 m/s². Er kostet je Rad am meisten (Messung);
  Strahlen bleiben für ferne Fahrzeuge des Verkehrs.
- **Die Kraft greift auf der Federachse an**, wo sie die Ebene des Kontakts durchstößt, nicht am Punkt des Casts: Der liegt
  beim Zylinder an einem Ende der unteren Kante, eine halbe Reifenbreite neben der Achse. Dort passten Hebel der Federkraft
  und Messung der Einfederung nicht zusammen, und das Fahrgestell schaukelte mit 3 Hz um die Längsachse, ohne je zu ruhen.
- **Erst alle Federn, dann alle Reifen** (wie in einem Manifold erst alle Normalen, dann die Reibung): Je Rad nacheinander
  nahm die Seitenführung des linken Reifens das Rollen zurück, das seine eigene Feder dem Fahrgestell gerade gegeben hatte,
  die rechte Feder machte es gleich danach rückgängig, und beide Reifen drückten gegeneinander weiter (je rund 40 % der
  Radlast, die am Hang den Grip fürs Halten aufzehrten: das Auto rutschte mit 5,5 mm/s). Jetzt bleiben davon 0,3 %.
- **Die Grenze des Reifens über den Schlupf des Teilschritts.** Innerhalb eines Teilschritts bewegen die eigenen Momente
  des Rads (Motor, Bremse) seinen Schlupf; die Grenze ist der größte Wert der Kurve über diesen Bereich (die Spitze, wenn
  der Bereich sie kreuzt). Nur am Schlupf vor der Bremse blockierte ein unter seinem Grip gebremstes Rad bei Schritttempo:
  Ein Teilschritt Bremse trug den Schlupf von unter der Spitze bis weit dahinter, und die Gleitkraft drehte das Rad nicht
  wieder an.
- **Reifen und Bremse als ein Block.** Längs hängen die Haftung der Aufstandsfläche und die der Bremse über die Drehung
  des Rads aneinander; nacheinander gelöst (Gauss-Seidel mit zwei Durchgängen) bliebe ein Rest, und das Auto kröche.
  Gelöst wird genau, als Minimum der Energie über das Rechteck der beiden Impulse (das Minimum innen, sonst das beste der
  vier Kanten).
- **Warmstart ganz.** Mit 85 % der Reibungsimpulse (wie die Gelenke) wäre ein Restdruck der Reifen gegeneinander
  abgeklungen, aber das Auto am Hang kroch (3 bis 4 mm in 10 s, gemessen vor der Reihenfolge „Federn zuerst“: der Löser
  endet so nie ganz in Ruhe). Seit die Federn zuerst
  gelöst werden, entsteht kaum noch Druck.
- **Automatische Kupplung, keine Motorträgheit, offenes Differential, Bremsen nur hinten.** Die einfachste Kupplung, mit
  der ein Auto anfährt (auch am Hang) und im Stand nicht abstirbt; die Drehzahl folgt aus den Rädern. Die Trägheit des Motors
  fehlt (in tiefen Gängen wäre sie spürbar: das Schwungrad wirkt im ersten Gang wie rund 350 kg mehr). Das offene
  Differential gibt beiden Rädern dasselbe Moment: Hebt das innere ab, dreht es durch (auf dem Kreis gemessen). Die
  Vorderradbremse fehlt den meisten Autos von 1912; ein Spiel gibt sie seinen Autos mit `brake` an den Vorderrädern.
- **`set_world_motion`** meldet die Bewegung jedes Körpers, den die `Simulation` in einem Schritt bewegt, an ihre `World`
  wie `World::set_moving` (von der Lage am Anfang des Schritts zu der am Ende): Der Character-Controller schiebt und trägt
  Figuren damit wie bei Plattformen. Ausgeschaltet als Vorgabe, damit nichts Bestehendes anders wird; die `Simulation`
  rechnet in beiden Fällen dieselben Bits (Test). Die Figur wirkt nicht zurück: Ihre Kapsel gehört (wenn sie überhaupt
  Körper der `Simulation` ist) in eine Ebene, mit der die Körper nicht stoßen und die die Räder nicht berühren. Die
  Straßenbahn ist ein kinematischer Körper der `Simulation`, bewegt mit `move_kinematic`; so stoßen auch Autos mit ihr.
- **Die Achsen des Fahrgestells sind fest**: +X rechts, +Y oben, −Z vorn (wie die Gier 0 einer Figur), X = 0 die Mitte.
  Ein Modell, das nach +Z schaut, bekommt eine Drehung um 180° in seiner Lage.
- **Grip der Straße = Reibung des Körpers.** Ein Spiel teilt Straßen nach Belag in Körper (trockenes Pflaster 0,8, nasses
  0,5, Feldweg 0,6, Wiese 0,4). Reibung je Dreieck gibt es nicht (offen).

### Tests der Fahrzeuge

`physicstest --test vehicle` und `--test vehiclefuzz` ([`vehicle.rs`](../apps/physicstest/src/vehicle.rs)), in `--check`
enthalten. Die Referenzen sind im Test ausgeschrieben und teilen mit der Bibliothek nur die Zahlen: die Statik eines starren
Fahrgestells (Newton-Verfahren), Bewegungsgleichungen mit RK4, Gleichgewichte per Bisektion, Ackermanns Winkel, die
Momentenkurve noch einmal interpoliert. Boden und Hang sind Netze wie die Welt eines Spiels.

| Szene | Erwartung | Ergebnis |
| --- | --- | --- |
| Ruhe auf der Ebene, mit jedem Cast, und ein Auto mit Schwerpunkt seitlich, anderen Federn vorn und hinten, Vorspannung | die Einfederung jedes Rads aus der Statik des starren Fahrgestells (Höhe, Nicken, Rollen aus Kraft- und Momentengleichgewicht, die Federachsen kippen mit, Newton) auf 0,02 mm; die Lasten zusammen das Gewicht (10⁻⁵) | 0,6 bis 1,5 µm, 4 · 10⁻⁶ |
| aus 0,5 m und 2 m fallen gelassen | der Quader nie im Boden, höchstens drei Sprünge, nach 5 s in Ruhe auf 0,1 mm der Statik; aus 2 m auf den Anschlägen | gleich |
| Vollbremsung mit blockierenden Rädern (alle gebremst, ohne Luft) aus 10 und 20 m/s auf μ 0,8, 15 m/s auf 0,5, 5 m/s auf 1 (nach einer Sekunde Rollen: 9,4 / 19,1 / 14,2 / 4,6 m/s) | Bremsweg v² / (2 μ g · gleitend) auf 3 %, geradeaus (1 cm) | 0,3 bis 1,0 % kürzer (die Räder blockieren nicht sofort: kurz die Spitze der Kurve) |
| die Hinterradbremsen des Testautos aus 8 und 15 m/s | der Weg der Bewegungsgleichung (m + Σ I / r²) dv/dt = −(Σ M / r + c_r m g + Luft) auf 1,5 %; kein Rad blockiert | 9,362 gegen 9,376 m, 32,408 gegen 32,429 m |
| Rollen im Leerlauf 20 s aus 10 und 18 m/s | die Geschwindigkeit der Bewegungsgleichung (Luft, Rollwiderstand, Trägheit der Räder) auf 0,5 % | 4,5149 gegen 4,5149 m/s, 9,4091 gegen 9,4096 m/s |
| Vollgas in jedem Gang, zwei Minuten | die Geschwindigkeit des Gleichgewichts von Motormoment (durch Gang, Achse, Verluste) und Widerstand, per Bisektion, auf 0,5 % | 10⁻⁵ in den Gängen am Regler, 0,07 % im dritten (Schlupf der Hinterräder) |
| 20 % Hang: bergauf und bergab mit Fuß- und Handbremse, quer mit und ohne Bremse | 10 s lang keine Bewegung über 1 µm (nach 5 s Ruhe der Federn) | bis 2 · 10⁻⁹ m, quer 9 · 10⁻⁸ m |
| 20 % Hang ohne Bremse, vorwärts und rückwärts hinunter | die Geschwindigkeit nach 4 s aus der Bewegungsgleichung auf 2 % | gleich |
| 60 % Hang auf μ 0,5, blockiert, längs und quer | rutscht mit g (sin θ − μ · gleitend · cos θ) auf 3 % | gleich |
| Lenkung 0,2 / 0,5 / 1 / −0,7 | jeder Radwinkel nach Ackermann (tan δ = L / (R ± x)) auf 10⁻¹²; bei 1 m/s ein Kreis der Hinterachse mit L / tan δ₀ auf 1,5 % | Kreise 0,16 bis 0,5 % größer (Schräglauf) |
| Kreisfahrt, Schwerpunkt auf Achshöhe, gezogen, μ 0,8 und 0,5 | die größte Querbeschleunigung (aus der Änderung der Geschwindigkeit) 0,95 bis 1,01 μ g | 0,973 und 0,969 μ g |
| Kreisfahrt mit dem Testauto, Gas steigend im zweiten Gang | 0,75 bis 1,01 μ g: Der hohe Schwerpunkt entlastet die inneren Räder (vorn bis auf 300 N), das innere Hinterrad dreht durch (offenes Differential), die Vorderreifen sättigen zuerst | 0,851 μ g |
| Bordstein 12 cm bei 2 und 5 m/s, Stufe 30 cm bei 1,5 m/s, Pflaster bei 8 m/s | hinauf, ohne dass der Quader ihn berührt; die Stufe hält das Auto auf, nie mehr als 1 cm im Quader; über 34 m Pflaster gerade (30 cm, 3°), die Räder in 95 % der Radschritte am Boden | Pflaster: 4 cm zur Seite, 0,12°, alle Räder in allen Radschritten am Boden |
| 1 cm dünne Wand und eine Wand aus zwei Dreiecken bei 19 und 40 m/s | nie hindurch, nie mehr als 2 cm hinein | gleich |
| zwei Autos über Pflaster mit Gas, Lenkung, Bremse, Handbremse | dieselbe Szene zweimal und eine Kopie ab Schritt 300 Bit für Bit gleich | gleich |
| was verweigert wird | ein statisches, kinematisches, totes, schon belegtes Fahrgestell; keine, zu viele Räder; NaN, Radius 0, Breite 0 beim Zylinder, Trägheit 0, Spitze 90°, fallende Momentenkurve, Übersetzung 0, Wirkungsgrad 1,5; Eingaben begrenzt; ein schlafendes Auto wacht bei Gas auf; mit dem Fahrgestell geht das Fahrzeug | gleich |
| Figuren (`set_world_motion`): ein Auto mit 3, 8, 19, 40 m/s gegen eine stehende Figur | geschoben, nie im Quader, nie dahinter, am Ende vor ihm | gleich; dabei 8 bis 17 Takte `crushed` ([Grenzen](#grenzen-der-fahrzeuge)) |
| dasselbe gegen eine Wand | nie durch die Wand, `crushed` | gleich |
| ohne die Meldung (8 und 100 m/s) | kein Schritt schiebt die Figur; bei 100 m/s fährt das Auto an ihr vorbei | gleich |
| ein Wagen (dynamisch, auf Eis), eine Straßenbahn (kinematisch, `move_kinematic`, Bogen von 20 m bei 5 m/s) | tragen die Figur in jedem Takt; ihr Platz darauf bleibt (10⁻⁵ m, die Füße höchstens drei Häute über dem Boden); die Drehung `turned` in der Kurve auf 10⁻⁹ rad | gleich |
| die Szene der Starrkörper mit und ohne Meldung | Bit für Bit dieselben Bahnen; mit Meldung bewegte Körper in der Welt | gleich |

**Zufällige Läufe** (`vehiclefuzz`): 20 zufällige Karten (Hügel, Kisten, Bordsteine, schwebende Rampen, ein Stück
Pflaster), je sechs zufällige Autos (drei bis sechs Räder, alle Casts, zufällige Federn, Reifen, Motoren, Gänge, Lenkung,
Ackermann-Anteil, 300 bis 3000 kg, mit bis zu 25 m/s losgeschickt), alle halbe Sekunde zufällige Eingaben, dann und wann
ein Stoß bis 10 m/s, 600 Takte: nichts nicht Endliches, kein Schwerpunkt durch die Karte, unter 120 m/s und 150 rad/s.
2400 Eingabefolgen, 72 000 Fahrzeugschritte, schnellstes Auto 84 m/s: 0 falsch.

**Zwei Brüche** (gebaut, gesehen, zurückgenommen): Ohne den Seitenimpuls der Reifen schlagen 16 der 125 Prüfungen von
`vehicle` an (die Kreise 60 bis 77 % zu groß, das Auto quer am Hang rutscht 177 m in 10 s, der seitliche Rutsch, die Hänge
längs um 2 mm, der Fall auf die Anschläge), `vehiclefuzz` bleibt grün (es prüft nur, dass nichts explodiert). Meldet der
Schritt die Bewegung nicht an die Welt, schlagen 8 an (keine Figur geschoben, keine eingeklemmt, Wagen und Straßenbahn tragen
nicht, keine bewegten Körper in der Welt).

### Prüfsumme der Fahrzeuge

Die fünfte Zeile von `physicstest --checksum` (`physicstest vehicles checksum=`): eine zufällige Karte, drei Testautos
(Zylinder, Kugel, Strahl) und drei zufällige Autos mit festen, zufälligen Eingaben, eine Figur vor dem ersten Auto, eine auf
einer Straßenbahn im Bogen, `set_world_motion` an, 600 Takte; je Takt die Lagen, Geschwindigkeiten und Drehungen der
Fahrgestelle, Drehzahl, Geschwindigkeit, alles von jedem Rad, die Figuren mit ihren Ereignissen: 263 400 Werte.

| Ziel | Build | Fahrzeuge | die vier anderen |
| --- | --- | --- | --- |
| Windows x86-64 (Ryzen 5 3600), Rust 1.100 | Entwicklung und Release | `41df1324afb92fa0` | unverändert `0c7267a7636aaf7b`, `13dd288c669c6eaa`, `aa7dc55444fa40ef`, `9608532cd3913bf2` |
| Linux x86-64, statisch ohne libc, in WSL Ubuntu 24.04 | Entwicklung | `41df1324afb92fa0` | unverändert |
| WebAssembly in Node 22.17 (V8): einfach, SIMD, Threads | Entwicklung | `41df1324afb92fa0` (alle drei) | unverändert |
| macOS ARM64 (Mac mini M2, macOS 27.2), Rust 1.98.1 | Entwicklung und Release | `41df1324afb92fa0` | unverändert |

`--check` mit den beiden neuen Gruppen: 2 049 754 Prüfungen, bestanden unter Windows, Linux (WSL) und auf dem M2. Nicht
gelaufen: Android (die Bibliothek baut für `aarch64-linux-android`, `cargo check` mit und ohne `std`).

### Messwerte der Fahrzeuge

`physicstest --bench vehicles --runs 3` im Release-Build, Mediane: ein Auto und 50 Autos (das Testauto, je Cast) auf der
Karte der Messungen (50 068 Dreiecke), mit zufälligen Eingaben im ersten und zweiten Gang, 600 Schritte; die Zeit des ganzen
`step` (also auch der Fahrgestelle als Körper, ihrer Kontakte, wenn sie anstoßen). Der Entwicklungsrechner lief dabei unter
voller Last anderer Sitzungen (100 % vor und nach der Messung); seine Werte taugen nur grob, der M2 war ruhig.

| Messung | M2, macOS (Release) | Ryzen 5 3600, Windows (Release, 100 % Last) |
| --- | ---: | ---: |
| ein Auto, Zylinder | 29,9 µs je Schritt | 147 µs |
| 50 Autos, Zylinder | 2,46 ms (49 µs je Auto) | 9,6 ms |
| ein Auto, Kugel | 10,8 µs | 25 µs |
| 50 Autos, Kugel | 0,93 ms (19 µs je Auto) | 6,3 ms |
| ein Auto, Strahl | 7,6 µs | 14 µs |
| 50 Autos, Strahl | 0,63 ms (13 µs je Auto) | 1,8 ms |

Bei 60 Schritten je Sekunde brauchen 50 Autos mit Zylindern auf dem M2 rund 15 % eines Kerns, mit Strahlen rund 4 %. Der
Zylinder kostet je Rad am meisten: eine Hülle aus 64 Punkten, und seine Casts endeten oft in der Rückfalllösung von GJK
(bis zum 6.12.2026, [Grenzen](#grenzen-der-fahrzeuge)). Für Spiel 2 heißt das: das eigene Auto und die nahen mit Zylindern, der ferne Verkehr
(Welle 4) mit Strahlen; eine eigene Form „Zylinder“ in GJK wäre schneller, aber eine neue Variante des öffentlichen
`Shape`.

**Die Casts verglichen** (`--bench casts`, auf beiden Rechnern dieselben Zahlen): ein Bordstein von 12 cm, bei 3 und 6
m/s überfahren (die größte senkrechte Beschleunigung des Fahrgestells und seine größte Verzögerung in einem Schritt),
Pflaster aus Steinen von 15 cm mit bis 3 cm Höhe bei 8 m/s (die senkrechte Beschleunigung im Mittel), ein Bordstein 5 cm
neben der Außenseite der Reifen, 18 m entlang (Radschritte, die ihn berühren).

| Cast | Bordstein bei 3 m/s: senkrecht, Verzögerung | bei 6 m/s | Pflaster | Bordstein daneben |
| --- | ---: | ---: | ---: | ---: |
| Strahl | 5,4 und 1,0 m/s² | 5,4 und 1,0 m/s² | 6,52 m/s² | 0 |
| Kugel | 9,6 und 10,4 | 132,6 und 124,2 | 2,19 | 116 |
| Zylinder, 32 Seiten | 25,8 und 25,4 | 127,9 und 74,2 | 2,78 | 0 |
| Zylinder, 16 Seiten (verworfen) | 29,3 und 23,4 | 83,9 und 60,4 | 3,79 | 0 |

### Grenzen der Fahrzeuge

- **Der Character-Controller meldet `crushed` zu früh**, wenn ein Auto eine Figur schiebt und sich seine Front dabei senkt
  (es bremst, federt ein): Der Schub ist ein gerader Cast entlang der Bewegung, und ein Bruchteil eines Millimeters in den
  Boden hält ihn auf. Die Figur kommt trotzdem vor dem Auto heraus (aus der Überlappung, im nächsten Schritt), aber das
  Spiel sähe ein Einklemmen. Abhilfe wäre, den Schub an begehbarem Boden entlanggleiten zu lassen; das ändert das
  Verhalten bestehender Plattformen (und wohl ihre Prüfsumme), also ist es eine Frage an den Nutzer.
- **GJK irrte bei sehr großen Quadern** (behoben am 6.12.2026): Mit einem Quader von 400 m als erster Form meldete
  `query::separation` für einen kleinen Quader 0,48 m darüber eine Überlappung von 3,4 m (`intersects` sagte wahr), in
  umgekehrter Reihenfolge stimmte es; die `Simulation` baute daraus ein Manifold und stieß den kleinen Quader 4 cm weg. Zwei
  Ursachen: GJK nahm nach einer trennenden Ebene einen vierten Punkt in der Ebene der Fläche und hielt das flache Tetraeder
  für eine Überlappung, und der nächste Punkt eines langen, dünnen Dreiecks irrte um Zentimeter
  ([Schmalphase](#schmalphase-gjk-epa-cast)). Die Gruppe `bigbox` prüft Quader bis 3,2 km in beiden Reihenfolgen.
- **Die Hülle des Zylinders und GJK**: Casts einer Hülle, deren Kante parallel auf einer Fläche liegt (ein Rad auf ebenem
  Boden), endeten oft in der Rückfalllösung (Newton auf dem Abstand): in den Tests 49 761 Mal (vorher einmal in allen
  Tests). Ursache war dieselbe Ungenauigkeit des Dreiecks in GJK; seit dem 6.12.2026 sind es 18, und `vehicle` und
  `vehiclefuzz` brauchen statt 15 und 18 s rund 5 s (Entwicklungs-Build). Die Messwerte oben sind von vorher.
- **Bordsteine sind hart**: Ein starres rundes Rad trifft eine starre Kante; bei 6 m/s über 12 cm misst das Fahrgestell
  für einen Schritt bis 13 g senkrecht (Kugel und Zylinder; ohne den starren Anschlag beim Zylinder die Hälfte). Ein
  echter Luftreifen federt ein paar Zentimeter. Eine Federung des Reifens oder ein Gummianschlag wären der nächste Schritt,
  wenn es sich beim Fahren hart anfühlt.
- Nicht gebaut: Trägheit des Motors und eine Kupplung mit eigenem Zustand, Sperrdifferential, Allrad mit Verteilung,
  Stabilisatoren, Lastabhängigkeit des Reifens, Sturz, Achsgeometrie (Rollzentrum: die Kräfte greifen am Boden an, das
  Auto neigt sich so stark, wie die Federn es lassen), Abtrieb, Reifenverschleiß und -temperatur, ABS, Reibung je Dreieck,
  Gangwechsel mit Zeit, Anhänger (mit einem Gelenk an zwei Fahrgestellen möglich, nicht getestet), Räder als Hindernisse
  zur Seite (das Fahrgestell muss sie umschließen), das Gewicht einer Figur auf einem Fahrzeug, Kettenfahrzeuge.
- Nicht getestet: Fahrzeuge auf bewegten Körpern (ein Auto auf der Straßenbahn), Räder auf anderen Autos (die
  Gegenkräfte sind gebaut), Fahrzeuge fern vom Ursprung, mehr als sechs Räder, `dt` anders als 1/60 s, das Gefühl beim Fahren
  (prüft der Nutzer von Hand).

## Höhenfelder (GAME2 Engine-Welle 1)

**`TriMesh::from_heights(nx, nz, spacing, hoehen)`**: ein Boden als Gitter aus Höhen statt als Dreiecke. Es ist dieselbe Form (`Shape::Mesh`), mit einem zweiten
Inneren: kein Baum, keine gespeicherten Dreiecke, Ecken oder Kantenbits; jede Abfrage geht die Zellen selbst durch.

```rust
let boden = TriMesh::from_heights(2561, 2561, 1.0, hoehen)?;        // x läuft am schnellsten; Zelle (i, k) in zwei Dreiecken an der Diagonalen
let id = sim.add_body(Body::fixed(Shape::mesh(boden), Iso::from(Vec3::new(-1280.0, 0.0, -1280.0))));
sim.set_heights(id, [x0, z0], [5, 5], &neue);                        // gegraben: im Lauf, was darauf liegt, wacht auf
```

- **Dieselben Antworten wie das gleiche Dreiecksnetz, Bit für Bit**: Strahlen, Casts, Kontakte, nächste Punkte, Überlappungen, aktive Kanten, dieselben Nummern der
  Dreiecke (Zeile für Zeile, je Zelle zwei). Dafür entscheidet ein Strahl, der zwei Dreiecke im selben Punkt trifft, jetzt auch im Netz nach der
  Nummer und nicht nach der Reihenfolge im Baum (`ray.rs`); die Prüfsummen der fünf alten Reihen sind dieselben geblieben.
- **Blöcke statt Baum**: Je 16 × 16 Zellen stehen die kleinste und die größte Höhe. Ein Strahl geht Block für Block über das Gitter und in denen, die er der Höhe nach
  treffen kann, Zelle für Zelle; eine Box sieht die Blöcke an, über denen sie liegt. Aktive Kanten rechnet die Abfrage aus den Nachbarzellen,
  nach derselben Regel wie beim Bau eines Netzes.
- **Im Lauf zu ändern**: `World::set_heights` und `Simulation::set_heights` (ein Rechteck von Höhen). Teilen sich mehrere Körper das Feld, bekommt dieser seine eigene
  Kopie. Die `Simulation` weckt, was über dem geänderten Land liegt, und vergisst dort die Kontakte. Aufschütten in Schritten: Wessen Mitte danach
  unter dem Boden liegt, der fällt hindurch, wie durch jedes Netz.
- **Grenzen**: 2 bis 32 769 Punkte je Seite (`MAX_GRID`), ein gleichmäßiger Abstand, keine Löcher und keine Überhänge (dafür bleibt das Netz).
  `vertices()`, `nodes()` und `tree_order()` sind bei einem Feld leer; `heights()` gibt das `HeightGrid`.

**Gemessen** (Ryzen 5 3600, Release, ein Hügelland von 1281 × 1281 Punkten zu 2 m, also 2,5 km; andere Builds liefen mit, beide Formen abwechselnd):

| | 1600 Kacheln als Dreiecksnetze | ein Höhenfeld |
| --- | ---: | ---: |
| bauen | 3993 ms | 2,5 ms |
| Speicher | 181,9 MB (109,5 Byte je Punkt) | 6,6 MB (4,03 Byte) |
| Strahl eines Rads (kurz, nach unten) | 2464 ns | 402 ns |
| Strahl aus 40 m nach unten | 2465 ns | 505 ns |
| Strahl über 1200 m | 4623 ns | 1694 ns |
| Cast einer Kapsel | 4221 ns | 2246 ns |
| 5 × 5 neue Höhen | die Kachel neu bauen | 1,3 µs |

**Geprüft** (`physicstest --test heights`, 114 769 Prüfungen): jede Abfrage gegen dasselbe Land als `TriMesh` Bit für Bit (zufällige, flache und steile Felder, Rand und Ecken,
gedreht und verschoben, mit aktiven Kanten und ohne), geänderte Höhen gegen ein neu gebautes Feld, geteilte Felder, ein Auto und Kisten auf Land, das sich
unter ihnen ändert, was verweigert wird. Prüfsumme `physicstest heights checksum=a9d5d36fcfd75576` unter Windows und Linux, seit den inneren Kanten an Ecken `8603622d5f656532`; andere Ziele nicht gelaufen. Bruchtest: sieht die
Abfrage eine Zelle zu wenig an, sind 20 150 der 114 769 falsch.

**Nicht gebaut**: Reibung je Zelle, Löcher, mehrere Auflösungen in einem Feld.

## Innere Kanten an Ecken (Militär-Welle 1)

Der Anlass (18.12.2026): Auf dem Übungsplatz von Spiel 2 blieb ein Radpanzer mit platten Reifen auf einem Sandweg stehen, bei 7 % Steigung. Seine
Wanne lag vorn auf, und eine ihrer Ecken bekam vom Boden einen Stoß fast waagerecht nach hinten, als stünde dort eine Wand. Der Boden ist ein Höhenfeld zu 1 m.

**Warum.** Gegen ein Netz entsteht je nahem Dreieck ein Kontakt aus GJK und EPA, jedes Dreieck für sich als geschlossenes Dreieck. Liegt eine Ecke flach auf
Dreieck B und streift dabei die Ecke V eines Nachbarn A, die auch eine Ecke von B ist, dann ist für A allein der Weg hinaus seitwärts. Die aktiven Kanten fangen das
auf einer Kante ab (eine flache Kante gibt dem Kontakt die Normale ihres Dreiecks), an einer Ecke aber nur, wenn beide Kanten des Dreiecks dort flach sind. Ein
Höhenfeld mit kleinen Buckeln knickt fast überall um mehr als 5°, und so blieb die seitliche Normale stehen.

**Was jetzt geschieht** (`manifold.rs`, `mesh_pair`, wie Jolts `InternalEdgeRemovingCollector`): erst die Kontakte mit der eigenen Normale ihres Dreiecks (auf der Fläche
oder einer flachen Kante); ihre drei Ecken gelten als „belegt“. Dann die übrigen, die tiefsten zuerst: Liegt ein Kontakt auf einer Kante oder Ecke, deren Ecken alle
belegt sind, fällt er weg, denn eine Fläche darum hält den Körper schon. Sonst bleibt er und belegt die Ecken seines Merkmals. Die Ecken vergleicht der Schritt
nach ihren Bits; Feld und Netz geben dieselben, also bleiben beide Formen Bit für Bit gleich. Die Abfragen (`query::contacts` und die anderen) sind unverändert,
nur die Manifolds der Simulation.

**Geprüft.** `physicstest --test heights`, Gruppe `dragged`: eine Wanne mit 45° schrägen Seiten (20 t, 3 × 0,8 × 6 m) wird mit 0,6 g über ebenes Land mit
niedrigen Buckeln gezogen, Feld und Netz, 16 Läufe. Im Mittel schafft sie in 6 s jetzt 22,8 m, vorher etwa 13 m, weil die Geisterkontakte zwar nicht ganz
waagerecht standen, aber bremsten. Der Test verlangt mehr als 18 m. In Spiel 2 fährt `game2 --test munster` (Gruppe `fahrt`) jedes Bodenfahrzeug einen Sandweg und
quer über den Platz und den Boxer mit vier platten Vorderreifen jeden Sandweg. Vorher hing er auf einem davon fest, jetzt kommt er überall durch.
`physicstest --check`, alle Gruppen, besteht unter Windows. Die Prüfsummen unter Windows und Linux: Abfragen `0c7267a7636aaf7b`, Controller `13dd288c669c6eaa`,
Plattformen `9608532cd3913bf2` und Fahrzeuge `41df1324afb92fa0` sind unverändert. Neu sind die Starrkörper `0619665da48872b8` und die Höhenfelder
`8603622d5f656532`, denn in beiden Szenen liegen Körper auf Netzen. `game2 --sums` der Stadt ist unverändert.

**Nicht gebaut und gefunden.**
- Eine senkrechte Fläche, die gegen einen spitzen Buckel stößt, bekommt weiterhin eine waagerechte Normale. Das ist kein Geist: Das Höhenfeld hat dort wirklich
  eine Spitze. Ein Quader mit senkrechter Stirn, über Buckel gezogen, stößt sich daran; Fahrzeuge fahren auf ihren Rädern darüber.
- Kontakte, deren Normale bei einigen Zentimetern Abstand an einer flachen Kante auf die Rückseite eines Dreiecks zeigt, gab es weiterhin. Seit dem 23.12.2026 sind sie
  behoben: [Die Seite an einer flachen Kante](#die-seite-an-einer-flachen-kante-spiel-2-geländewelle).
- Der Fix für GJK an großen Formen (ef047ba45 vom 06.12.2026) fehlte hier noch; seit dem 23.12.2026 ist er drin. Bei gleichem Abstand wählten Feld und Netz mit ihm in einem Fall von
  114 769 verschiedene Dreiecke; `separation` lässt den Kästen jetzt ein Haar Spiel, und beide nennen dasselbe.

## Die Seite an einer flachen Kante (Spiel 2, Geländewelle)

Der Anlass (23.12.2026): `game2 --test grenzen` lässt Kisten ohne Reibung über die Grenzen der Zellen rutschen. Eine schaukelte mit 1,19 rad/s. Nachgesehen drückte der ebene
Boden sie 1,4 cm in sich hinein. Mit einer Zellgrenze hatte das nichts zu tun: Auf jedem ebenen Netz sprang eine rutschende Kiste, bis 0,45 m/s hoch und 32 mm tief.

**Warum.** Vier Ursachen kamen zusammen:

1. Eine ruhende Kiste steckt 0,1 mm im Boden. Kommt ihre Stirn an das nächste Dreieck, liegt der kürzeste Weg waagerecht, die Normale läuft also am Dreieck entlang. An einer
   flachen Kante bekommt der Kontakt dafür die Normale des Dreiecks, und zwar auf der Seite, zu der GJKs Normale neigt. Bei einer waagerechten ist diese Neigung Rauschen.
   Jedes zweite Mal zeigte der Boden nach unten.
2. Solange sich die Kiste dem nächsten Dreieck nur von der Seite nähert, gibt es dort einen einzelnen Punkt mit dem Abstand zur Seite, als wäre es der Abstand nach unten. Der lag genau an
   der Ecke der Kiste und verdrängte deren echten Kontakt aus den vieren. Die Ecke sackte ein.
3. EPA findet selten den Weg durch die Oberseite des Körpers hinaus, 37 cm, obwohl unten 4 mm genügen.
4. Der Boden der Stadt hat Dreiecke von über 20 m Länge. An ihnen gab GJK einen Kontakt 20 m neben der Kiste an. Das behebt der ältere Fix für
   [große Formen](#seit-gjk-für-große-formen-6122026), der nie zusammengeführt war.

**Was jetzt geschieht.**

- **Abfragen und Controller** (`mesh.rs`, `fix_normal`): Neigt sich die Normale weniger als 5° aus der Ebene des Dreiecks, entscheidet der Mittelpunkt des Körpers über die Seite. An einer
  Kante, die von einer der beiden Seiten aktiv ist, behält ein Körper neben dem Dreieck GJKs Normale. Sonst wäre die Unterkante eines Bretts in einer Wand ein Sims:
  78 von 4000 Körpern, die an so einer Wand hinunterfielen, blieben vorher daran hängen.
- **Manifolds** (`manifold.rs`, `mesh_pair`): Steht die Normale des Dreiecks mehr als 45° neben der von GJK, oder steckt ein Quader oder eine Hülle über 5 mm tief, wird das Stück des Körpers über dem
  Dreieck von beiden Seiten gemessen. Es gilt die Seite des Mittelpunkts, außer der Körper steckte dort mit 80 % seiner Dicke hindurch; dann gilt die andere. Das braucht ein
  langer Körper, dessen Bug auf einem Hang liegt und dessen Mitte unter der verlängerten Ebene dieses Hangs. Ist kein Teil des Körpers über dem Dreieck, entfällt der Kontakt.

**Geprüft.**

| Prüfung | vorher | jetzt |
| --- | --- | --- |
| `contact`: 400 Kisten über ebenen Boden, ein Netz: hoch und runter, Drehung, Tiefe | 0,45 m/s, 2,9 rad/s, 32 mm | 0,0001 m/s, 0,0007 rad/s, 0,1 mm |
| dieselben über vier Netze, die in einem Punkt zusammenstoßen | 0,73 m/s, 2,9 rad/s, 20 mm | 0,0006 m/s, 0,004 rad/s, 0,17 mm |
| `heights`: Schlitten von 0,6 bis 7 m Länge über welliges Land, Feld und Netz: Schritte, in denen der Boden nach unten drückt | 1058 von 28 800 | 0 |
| `heights`: die gezogene Wanne ([Innere Kanten](#innere-kanten-an-ecken-militär-welle-1)) | 22,8 m | 22,8 m |
| `seams`: Fallen an einer Bretterwand, Halt an einer Kante | 78 von 4000 | 0 |
| `game2 --test grenzen`: acht Kisten über Zellgrenzen, auch über die Ecke von vier Zellen | bis 1,19 rad/s | bis 0,0012 rad/s |

| `game2 --test auto`: ein Wagen gegen einen Bordstein, der Boden zwei Kästen von 1,8 km Breite | in mindestens 10 von 28 Fahrten nicht mehr auf den Rädern, einmal 1,1 km hoch | 28 von 28 auf den Rädern |

Die letzte Zeile kommt von GJK an großen Formen: Die Casts der Räder verfehlten auf so großen Kästen. Jetzt fährt der Wagen auf Kästen von 60 m, 200 m und 900 m halber Breite und auf einem Netz derselben
Form fast gleich.

Der Aufwand liegt im Rauschen der Messung (`--bench`, alt und neu dreimal im Wechsel).

Prüfsummen mit beiden Korrekturen, gleich unter Windows und Linux (`gametest --checksum` und `--storysum` sowie `animtest` blieben):

| Abfragen | Controller | Starrkörper | Plattformen | Fahrzeuge | Höhenfelder | `gametest --netsum` |
| --- | --- | --- | --- | --- | --- | --- |
| `c21c8155359d305f` | `5529d78ab7156e53` | `b7e9733e3ff19ad0` | `0d401143355c18ea` | `865c27f67a3e25a1` | `8cd25cf25dbdd6b5` | `688a4cc620a55f05` (176 821 Werte) |

Die sechs Zeilen von physicstest sind auch in den drei WebAssembly-Bündeln in Node gleich. macOS, Android und ARM64 sind dafür nicht gelaufen; die Tabellen oben nennen dort den Stand davor. `--check` besteht mit 2 405 680 Prüfungen (Windows).

**Geworfene Körper** (Gruppe `ccd`): Der Test nahm eine einzige Startzahl, bei der zufällig keiner einsank. Über 24 Startzahlen liegen 6 von 1570 Körpern mehr als 2 cm im Boden, vorher 8 von 1644. Sie
kamen mit ihrer Mitte in der Ebene des Netzes zur Ruhe. Ein Netz ist eine Fläche ohne Inneres und hält sie dort. Der Test verlangt jetzt weniger als 1 von 150.

**Offen.** EPA selbst ist nicht geändert. Die Abfragen (`query::contacts`, Casts) können den falschen Weg bei tiefem Eindringen weiterhin melden.

## Schräge Kanten auf einem Hang (Spiel 2, Häuser)

Der Anlass (25.12.2026): Figuren gehen durch die Häuser des Landes, die Treppen sind dort Schrägen. Zwei Stellen hielten sie für immer fest: die Kante des Deckenlochs über der Treppe, wenn man
nah an ihr hinaufgeht, und die Seite der Schräge an ihrem Fuß, wenn man dort schräg heruntergeht.

**Warum.** Auf dem Boden zählt eine steile Fläche als senkrechte Wand, damit niemand an ihr hochgeschoben wird. Beide Kanten sind aber schräg. Gegen die senkrecht gestellte Wand lief die Figur nicht, ihre
Geschwindigkeit entlang der Schräge führte trotzdem in die Kante hinein: Der nächste Cast traf sofort wieder, viermal je Takt, und sie blieb stehen.

**Was jetzt geschieht** (`character.rs`, `slide`): Trifft die Figur dieselbe Fläche noch einmal und geht es immer noch in sie hinein, bewegt sie sich entlang der Falte aus Boden und wirklicher Fläche. In
einem Keil, dessen Falte quer liegt, steht sie still wie vorher.

**Geprüft** (Gruppe `character`, 300 Treppen mit Deckenloch, 27° bis 37°, zufällig gedreht): vorher kamen 149 hinauf und 283 über die Seite hinunter, jetzt alle 300, ohne Überlappung. Von den sechs
Prüfsummen ändert sich nur die der Höhenfelder: `4e56ae4b97d6af2b` (vorher `8cd25cf25dbdd6b5`), bisher nur unter Windows gerechnet.
