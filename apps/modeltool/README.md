# Modellier-Werkzeug (modeltool)

The feedback loop for modelling in JFScript ([GEOM.md](../../docs/GEOM.md), stage G7g of
[GAME.md](../../docs/GAME.md)): a script describes a model from building blocks and parameters,
[lib/geom](../../lib/geom/README.md) builds the meshes, modeltool checks them, draws them from fixed
cameras and writes a machine-readable report and a glTF file. It is made for an AI that models with the
pictures as its only view, and for people who want to see what a script builds: `--watch` opens a window
that builds the model again whenever the script is saved. A console program with that one window; it
builds for Windows, Linux, macOS and the browser (the browser's build runs the checks and the checksum,
it draws no pictures and has no window).

## Run

```sh
python build_rs.py app modeltool
build/win/modeltool.exe apps/modeltool/examples/kiste.jfs              # -> apps/modeltool/examples/kiste.out/
build/win/modeltool.exe kiste.jfs --out out/kiste --param groesse=1.2  # parameters: params.get("groesse", 0.8)
build/win/modeltool.exe --report kiste.jfs                             # only the report, to stdout
build/win/modeltool.exe --watch kiste.jfs                              # a window: built again when saved
build/win/modeltool.exe --api                                          # the script's functions
python build_rs.py test modeltool                                      # tests/*.uis
build/win/modeltool.exe --checksum                                     # the determinism checksum
build/win/modeltool.exe --checksum-parts                               # its style sample line step by step
build/win/modeltool.exe --examples apps/modeltool/examples/out         # the examples' pictures and reports
build/release/win/modeltool.exe --bench apps/modeltool/examples/siedlung.jfs --runs 7   # JFScript's speed target
build/win/modeltool.exe SCRIPT.jfs --lauf --profil                     # (game 2) where a script's time goes, by function
```

`--bench` is the measurement of JFScript's speed target for modeltool (G6 of JFScript's direction paper, stage
S5: the script part of a model with 1000 parts under 1 s): the script runs N times without files or pictures,
each run split into compiling, the VM, the host functions (by name in one more run), finishing the parts and the
checks, then small loops show what the VM and a host call cost per round. `examples/siedlung.jfs` (a village of
28 houses from `haus_teile.jfs`, 1023 parts) is its model; it is no reference example (not in `examples.rs`, not
in the checksum). The results: [docs/S5_MEASUREMENTS.md](../../docs/S5_MEASUREMENTS.md).

A build writes into its folder (`--out`, else the script's name with `.out`): `report.json`, `model.glb`,
`front.png` (from +Z), `side.png` (from +X, the right side), `top.png` (from above, the front at the
bottom), `iso.png` (from front right above) and `sheet.png` with the four (front | side over top |
three-quarter). Front, side and top have one scale, like the views of a drawing; the grid's spacing is
in the report and the console line. Exit code 0: built and every check passed; 1: the script failed;
3: built, but a check failed (open, inside out, degenerate, over the budget, other dimensions than
`model.expect_size` says; such a finding names the line of its rule, `haus.jfs:71: Maße …`); 2: a wrong
command line. Warnings leave the exit code. A script that has not changed (with the same parameters and
modules) is not built again: the report's `key` is the SHA-256 of all of them (`--force` builds anyway).

## A script

```js
// a table: a top on four legs
model.name("Tisch")
model.material("eiche", {color: "#b8864e", roughness: 0.7})
let h = params.get("hoehe", 0.75)
let platte = geom.box(1.2, 0.04, 0.8).move(0, h - 0.04, 0)
let bein = geom.cylinder(0.025, h - 0.04, 24).move(0.55, 0, 0.35)
let beine = geom.merge(bein, bein.mirror("x"))
model.add(platte, "eiche", "platte")
model.add(geom.merge(beine, beine.mirror("z")), "eiche", "beine")
model.budget(1000)
model.expect_size(1.2, h, 0.8)
```

Every primitive stands on y = 0, centred over the origin; metres, Y up, the front is +Z. Meshes never
change: `m.move(..)` gives a new one. Convex solids (and the results of earlier Boolean operations) go
into `geom.union`, `geom.difference` and `geom.intersection`, which give one closed solid (a window cut
out of a wall: `geom.difference(wand, fenster)`); `m.bevel(width, segments)` chamfers or rounds the edges
of a convex solid. `import()` reads modules only from the script's folder and below. `modeltool --api`
lists every function, the members of a mesh and of a vector and the operators;
[GEOM.md](../../docs/GEOM.md) describes them and what the checks mean.

A mesh and a vector are objects of the host (JFScript S2): `type(m)` is `"mesh"`, `print(m)` shows
`mesh(12 Dreiecke)`, `m.tris` is a property, and the script cannot open or change one; a mesh the script
no longer holds is freed during the run. Points and vectors are `vec`s with operators, or lists as
before:

```js
let a = vec(0.45, 0.18, 1.9)              // also vec([x, y, z])
let b = a + vec(0, 1.5, -2.4)             // + - between vectors, * / with a number, -v
let richtung = (b - a).normalized()       // length, dot, cross, normalized, distance, lerp
let rohr = geom.sweep(profile.circle(0.025, 16), [a - richtung * 0.1, b + richtung * 0.1])
let kugel = geom.sphere(0.03, 16).move(a)  // every point argument takes a vec or [x, y, z]
print(rohr.bounds().size.y, b.x)          // bounds() gives vecs; v.x instead of v[0]
```

Every function and method also takes named arguments (JFScript S3), after the ones by position, with the
parameter names `--api` shows; what is left out gets its default:

```js
let platte = geom.box(w: 1.2, h: 0.04, d: 0.8)
let kegel = geom.cone(0.3, 1.2, r_top: 0.1)            // segments stays 32
let fase = platte.bevel(0.01, segments: 3)
model.add(fase, name: "platte")                        // the material stays "grau"
model.expect_size(y: 0.04)                             // only the height
```

A name the function does not have is an error before the run, with the closest one (`geom.cone hat keinen
Parameter segmens – meinst du segments?`); for a method of a mesh or a vector a warning before the run and
an error at the call.

The names of functions and parameters are English (decision G9.3 of JFScript's direction paper: with
named arguments they are part of the interface), the descriptions and messages German (modeltool has no
choice of language, so it does not call `script::set_language`); the names in a script (variables,
`--param` keys) are its author's. One description in `src/host.rs` (`host::api()`, a `script::Api` with
TypeScript-like signatures, one per form of a function: `m.move(x, y, z)` and `m.move(v: vec | list)`)
gives `--api`, the compiler (`script::compile_api`) its names and the named arguments, and JFScript's
language services their view of the host. What is very likely a mistake is a warning, and the script goes
on: those of the language services from the same parse that compiles the script (a member a mesh or a
vector does not have, `vec.ad` for `vec.add`, `geom.move` with what to take instead, a division of two
ints), a module's when it is imported, and the host's at the call (more arguments than a function reads,
a value for `geom.sweep`'s `closed` that is no bool, a second `model.name`, `model.budget` or
`model.uv_scale` with another value, a material defined again differently). The console shows each like an
error (`kiste.jfs:3:7: Warnung: model.name: …` with the source line), `report.json` lists them under
`warnings` (file, line, column, message), the watch window in a bar of their own.

## Shaped forms, skins and textures (game 2, wave 2c)

For the style sample of game 2 ([GAME2.md](../../docs/GAME2.md), S10-S12; the assets in
[apps/game2/content/stilprobe](../game2/content/stilprobe/README.md)) modeltool models in the target detail:

```js
// a cage: polygons for Catmull-Clark subdivision; boxes, sheets, lofts through rings, lathes
let k = cage.box(0.34, 0.53, 0.21, 4, 6, 4).move(0, 0.93, 0)
let arm = k.faces_in([0.16, 1.27, -0.2], [0.18, 1.46, 0.2])        // faces by a box
k = k.extrude(arm, [{offset: [0.05, 0, 0], scale: [1, 0.5, 0.6]}, {offset: [0.2, -0.2, 0], scale: 0.4}], "haut")
k = k.soft_move([0, 1.3, 0.12], 0.2, [0, 0.01, 0.02])              // a soft brush on the points
k = k.tag_in([-0.2, 1.04, -1], [0.2, 1.47, 1], "weste").crease_border("weste", 1.5)
model.add(k.mesh(2, "weste"), "weste", "figur weste")              // 2 levels, limit surface, one tag
let sk = rig.skeleton([{name: "pelvis", head: [0, 0.95, 0], tail: [0, 1.06, 0]}, ...])
model.skin(sk, ["figur haut", "figur weste"], {rules: [{min: [..], max: [..], only: ["head"]}]})
model.pose(sk, {upperarm_r: {aim: [-0.1, 0.05, 0.2]}, head: [3, -10, 0]})
model.material("putz", {texture: "plaster", color: "#ebdcb6", tile: 2.0, wear: 0.45})
model.camera("markt", [8.5, 2.1, 16.5], [-6.5, 4.2, 0], 50, 1920, 1080)
```

- **Cages** (`cage.box`, `sheet`, `loft` with caps `"pole"`, `"ngon"`, `{grid: a, bulge}`, `{point}`, `lathe`, `ring`,
  `merge`): `c.subdivide(n)`, `c.mesh(levels, tag?)` (subdivided, on the limit surface, triangles with their own UV
  in metres, normals over the whole surface), `extrude(faces, steps, tag?, cap?)` (box modelling: the region's
  faces move to the end and keep their numbers at the end of the list), `solidify(thickness, rim)`, `offset(d)`,
  `keep(faces)`, `soft_move`, `soft_scale`, `weld`, transforms, `faces_in`, `faces_tagged`, `tag`, `tag_in`,
  `crease(min, max, sharpness)` (1, 2, 3 levels sharp, from 10 always), `crease_border(tag, sharpness)`.
- **Meshes**: `m.soft_move`, `m.jitter(amount, seed)`, `m.bend(radius)`, `m.uv(meters)` (box UV now, kept: the grain
  of a beam follows it when it is turned), `geom.along(m, path, count, up)`, `profile.ellipse`.
- **Skins** are computed after the run on the final meshes: `model.skin(sk, parts, {heat, influences, rules})` welds
  the named parts into one surface (a body split by garments) and runs the bone heat; `{from: parts}` carries the
  weights of other parts by the closest point; `{bone: name}` binds rigidly. `model.pose` (Euler degrees relative
  to the parent, or `{aim, twist}` in the figure's frame) deforms the parts for the pictures through lib/anim.
  `model.surface(parts)`: these parts are one closed surface, checked welded.
- **Textures**: `model.material(name, {texture: kind, color, color2, seed, wear, tile, relief, roughness, count,
  alpha})`; the kinds (`--api` lists them under the materials): brick, plaster, oak, boards, sett, cobble, slab,
  granite, sandstone, ashlar, beaver_tile, slate, cast_iron, brass, zinc, glass, lacquer, rubber, wool, linen,
  leather, skin, hair, paint, rubble, gravel (`src/texgen_schloss.rs`). Generated on the CPU (`src/texgen.rs`), deterministic, seamless; written to
  `DIR/tex/MATERIAL_{albedo,normal,orm}.png`.
- **Pictures for people**: `--beauty` draws `beauty_front`, `_side`, `_34`, `_close` and `beauty_sheet.png` in
  perspective with the textures, the pose, the sun's shadows and a sky (`model.sun`), plus every `model.camera`;
  `--cameras` only the script's cameras; `--tex N` the textures' size (512).
- **glTF**: a model with textures or skins is written by `src/export_rich.rs`: the maps as PNG in the file,
  JOINTS_0/WEIGHTS_0, a skin per skeleton with its inverse bind matrices, the joints as nodes carrying the pose.
- **The style sample in game 2's picture** (`--stilprobe DIR`, `src/sample_look.rs`; docs/GAME2.md "Stilprobe"):
  the built-in street corner through its .glb into render3d as a game loads it (`render3d::gltf::upload`,
  `upload_skins`; the figure skinned on the GPU, its joints from lib/anim), drawn at 1920 x 1080 with every part of
  render3d's look at the device's `Quality` (ambient occlusion, soft shadows, sky light, HDR with exposure, bloom,
  grade) in the views `markt`, `ecke`, `erker`, `figur`, `auto`, morning and evening (`NAME_morgen.png`,
  `NAME_abend.png`), and the same with none of it (`NAME_*_alt.png`). Checks on the way (exit 3): the file's skin
  against the CPU deformation, the GPU's figure against the same skinned in f64 on each of render3d's four paths.
  `--views`, `--light morgen,abend`, `--res WxH`, `--tex N` (1024), `--no-alt`, `--eye X,Y,Z --target X,Y,Z
  [--fov]` (a view of one's own), `--sun X,Y,Z`, `--key`, `--warmth`, `--sat`, `--contrast`, `--ao R`,
  `--ao-strength`, `--bloom` (trying settings without a build); `--bench` the GPU's time per frame of each view.

## The fit check (game 2, quality round)

Whether the pieces of a model fit together, before anyone looks at pictures: what a person sees as "something
overlaps, is shifted, or a part is missing" (`src/fit.rs`, `src/fitgeom.rs`). A **piece** is one connected shell of a
part's mesh (a part merged from many boxes has many; the parts of one `model.surface` are welded into one first),
posed as the model's pose poses it. The check reports:

- **durchdringt** (`penetrates`): a surface lies deeper than 3 mm inside another closed piece, measured as the largest
  distance to the other's surface of a point of the one's surface inside it (a coarse grid of the overlap, fine
  grids around the deepest candidates: about 1 mm exact), named smaller piece first, with the place;
- **schwebt** (`floats`): a group of pieces that touch each other (within 2 mm) but nothing that reaches the ground
  (the model's lowest point), with the gap to the nearest other piece;
- **verdeckt** (`hidden`): a piece completely inside another closed one (glass hides nothing), and
  **deckungsgleich** (`coincident`): two pieces on each other;
- **Ende frei** (`free_end`): a straight bar (five times longer than wide, filling its box) one of whose ends touches
  nothing although something lies within three widths of it (a muntin that stops in front of a pane, a post half way
  up); a bar standing free in the air is no finding;
- **Öffnung leer** (`open`): a hole of at least 20 cm through a flat wall (an inner border of a flat face that a ray
  along the normal passes both ways) through which rays at its middle and around it meet nothing within 30 cm: no
  glass, frame or door.

What it cannot say: whether a piece is in the right place when it touches something (a shutter on the wrong side of a
window), whether a part that is not there should be (only openings are checked), whether a piece hidden behind (not in)
another can be seen, and the bounds an assembly should keep (`model.expect_size` checks the whole model).

A script states what is meant; the rules name parts by their names with `*` as a wildcard, or `@material`:

```js
model.allow("fachwerk", ["fachwerk", "gefach"])         // beams set into each other and into the plaster, any depth
model.allow("glas", "fensterrahmen", 0.012)             // the pane 12 mm in the frame's rebate, no deeper
model.exempt(["hebel", "ranke"], ["free_end"])          // these may end free; kinds: floats, hidden, coincident,
                                                         // free_end, open, penetrates (= allow(parts, "*"))
model.expect_fit()                                      // the check as a rule of this model: exit 3 on a finding
model.expect_fit(gap: 0.004, depth: 0.005)              // with other tolerances
```

The rules belong next to the names they mean (a module that makes windows states that its glass sits in its frames);
they apply in every model that builds the parts. A file of rules alone (a script that only calls these) can be given
with `--regeln`.

```sh
build/win/modeltool.exe haus.jfs --pruefen                    # the check in the build: console, report.json "fit",
                                                               # DIR/pruefung.txt, DIR/pruefbogen_N.png; exit 3 on a finding
build/win/modeltool.exe --report haus.jfs --pruefen            # the JSON alone
build/win/modeltool.exe --stilprobe DIR --pruefen --regeln apps/modeltool/tests/stilprobe_regeln.jfs [--no-images]
                                                               # the built-in style sample of game 2, posed as its pictures
build/win/modeltool.exe --modelle apps/game2/content/modelle.txt --nur tal_ --pruefen --no-images
                                                               # every model of a list (NAME SCRIPT [PARAM=VALUE ...]), here the
                                                               # valley's; reports and sheets in build/modelle/NAME, or --out DIR
```

The findings come grouped: the same kind between parts of the same two names is one construction's defect repeated
(every window of a house), shown by its deepest. `pruefung.txt` lists the groups with every finding numbered; the
report's `fit` has the tolerances, the counts (pieces, pairs near each other, contacts, allowed, exempted, groups), a
fingerprint and per finding its kind, the parts (`a`, `b` with their numbers), mm, the place (`at`) and the point it
refers to (`to`), the rule that limited it. The **inspection sheet** (`pruefbogen_N.png`, twelve groups to a page) shows
each group in two close-ups from one camera (the side with the fewest pieces between, at a distance that frames the
pieces): the model in light grey with the finding's piece orange and the other blue, and the two pieces alone, the
blue one translucent, so what lies inside a wall shows; a red ring marks the place, a yellow one the point it refers
to; the caption says the group's number, kind, count, range, parts and place.

Deterministic (no hashing, every tree and search in a fixed order, no clock in the result): the same findings on every
target; the time goes to the report's `timing` (`fit_ms`). The style sample (186 792 triangles, 2700 pieces, 33 964
pairs near each other) takes about 3.5 s in a release build with its rules, 19 s without any rule (then every set-in
beam is a finding, measured finely).

## The motion check (game 2, quality round 2)

The fit check's sibling for skinned bodies (`src/motion.rs`, `src/motionmeasure.rs`): every figure with a skeleton
goes through a set of test poses before anyone looks at pictures. Each pose is put on the parts exactly as the
pictures and render3d pose them (lib/anim places the bones, `geom::skin::deform` moves the vertices: linear blend
skinning with the parts' own weights), and the posed surface is measured against the rest pose. A point's **region**
is the bone it belongs to by where it lies, not by the weights under test: the nearest bone it sees (the segment to
the bone crosses none of its surface's triangles, as the bone heat chooses its sources), among the bones its surface
uses; a point bound to one bone belongs to it; a part that took its weights from others (a sleeve's roll, the
buttons) by its largest weight. The check reports:

- **verrutscht** (`drift`): a point outside the reach of the pose's turned joints (`falloff` = 3 thicknesses of the
  turned limb around its joint, and the points between the joint's two sides) that moves away from where its
  region's bone carries it, by more than the tolerance (a fifth of the region's thickness, 1 to 3 mm) and more than
  5 % of how its bones move it (what the bone heat leaves on a clean limb): a still region that moves although
  nothing should move it, with the bones whose weights leak (the torso when the arm rises); **folgt nicht** (`lag`):
  the same in a region the pose moves (it bends beside its joint);
- **Gewicht fremd** (`leak`, at rest): a weight of at least 5 % on a bone the point lies farther from than that bone's
  reach (3 of its thicknesses), noted when the bone belongs to another limb (three or more steps in the tree);
- **knickt ein** / **verdreht** (`collapse`, `twist`): rings of points across the limb around a turned joint, each a
  polygon in the order around the axis; in the pose the same points in the plane across the limb turned by the
  ring's weights between the parent's and the bone's rotation; the smallest ratio of the areas, a loss over 30 % is a
  finding. Each says what linear blend skinning keeps at half weights (a bend by σ: cos(σ/2); a twist by τ:
  cos²(τ/2), the candy wrapper) and whether the joint is at that limit (no weights help) or below it;
- **gedehnt** (`stretch`): edges stretched over 1.5 times or squashed under 2/3 of their length, **umgeklappt**
  (`flip`): triangles turned against the way their bones turn them; both outside the reach of the turned joints (the
  fold of a bend is the cross-section's and the self-crossing's business);
- **durchdringt sich** (`self`): triangles of one skinned surface that cross in the pose and not at rest (the arm into
  the torso, fingers into each other or the palm; an edge through the other's inside by more than a nanometre, a
  touch is none), in crossings of triangles that share a point (an armpit and an elbow are two; two of the same
  regions that reach the same points inside are one), each with how deep one side goes into the other: from the
  crossing over the surface to every point behind the other side, within twice its size of it; **faltet sich im
  Gelenk** when the two sides meet at a turned joint (the inside of a bend);
- **durchdringt** (`penetrates`): the fit check's pieces of the figure in the pose: a point of one inside another
  deeper than at rest (by more than 3 mm and a quarter of its depth at rest) and than `model.allow` allows;
- **Gelenk daneben** (`joint`, at rest): where half the weight of a joint has gone to the child lies farther from the
  joint than a third of the limb's thickness (the limb bends there, not in its joint); **Knochen daneben** (`bone`,
  at rest): a bone that runs outside every closed surface of the body, or a finger whose surface ends before three
  quarters of its last bone or beyond 1.3 times it;
- **außerhalb des Gelenks** (`range`): the model's pose or a pose of the script turns a joint beyond its range (by
  default the fingers, thumbs, wrists, elbows and knees of a humanoid: a finger bent backwards, twisted against the
  hand, a wrist bent sideways), split into the bend toward the joint's front (the palm, the front of the elbow, the
  back of the knee), back, sideways and twist.

The **test poses** every humanoid figure must pass (bones named as in the style sample: `upperarm_l`, `forearm_l`,
`hand_l`, `index_01_l` ... `toe_r`; a pose whose bones a skeleton lacks is listed as not checked): `rest`;
`arm_forward_l/_r`, `arm_side_l/_r` (90 degrees), `arm_up_l/_r` (the shoulder raised 20 degrees); `elbow_l/_r` (120
degrees); `forearm_twist_l/_r` (80 degrees); `wrist_l/_r` (60 degrees toward the palm); `fist_l/_r`, `spread_l/_r`,
`thumb_across_l/_r`; `head_turn` (60), `head_nod` (40); `spine_bend` (60), `spine_twist` (45); `sit` (hips and knees
90); `stride`; and `modell`, the model's own pose (`model.pose`: the greeting of the style sample). The palm is the side
the thumb lies in front of (a hand hanging with the thumb forward has its palm to the thigh).

```js
model.expect_motion()                                  // the check as a rule of this model: exit 3 on a finding
model.expect_motion(drift: 0.002, poses: ["arm_*", "fist_*", "winken"])
model.motion_pose("winken", sk, {upperarm_r: {aim: [-0.3, 1, 0.2]}, forearm_r: [0, 0, 40]})   // as model.pose
model.joint_range("forearm_*", 100)                    // standard poses cut to 100 degrees, a pose beyond is a finding
model.joint_range(["index_0*", "middle_0*"], 90, back: 10, twist: 10)
model.motion_allow("clavicle_*", "drift", 0.01)        // the region of these bones may move 1 cm
model.motion_allow("forearm_*", ["collapse", "twist"], 0.45)   // a share; "flip" a count, "range" degrees
```

They name bones (with `*`), as the fit check's rules name parts; which parts may pass into each other in a pose says
`model.allow`. A file of rules alone (`--regeln`) may hold both.

```sh
build/win/modeltool.exe figur.jfs --bewegung                    # in the build: console, report.json "motion",
                                                                # DIR/bewegung.txt, DIR/bewegungsbogen_N.png; exit 3
build/win/modeltool.exe figur.jfs --bewegung --posen fist_*,modell   # only these poses
build/win/modeltool.exe --report figur.jfs --bewegung           # the JSON alone
build/win/modeltool.exe --stilprobe DIR --bewegung [--regeln R.jfs] [--no-images]   # the built-in style sample's figure
```

The findings come grouped: the same kind in the same region (through the same bone, for a leak) over all poses, shown
by its worst. `bewegung.txt` lists the poses (what each moves) and the groups with every finding; the report's
`motion` has the tolerances, the poses, the counts, a fingerprint and per finding its kind, pose, region, the bones
with their weights, mm (or percent, degrees), the place at rest and in the pose, the part. The **inspection sheet**
(`bewegungsbogen_N.png`, twelve groups to a page) shows each group from one camera (along the surface's normal at the
place, a little from above), the rest pose left and the pose right: the figure light grey, the finding's region
orange, the bones the pose turns drawn over it as bones in blue (for a finding at rest the bones it names, in the
pose that moves them most), a red ring at the worst place; the caption says the kind, the amount, the pose, the
region, the bones and their weights.

Every geometric decision is made in the figure's own frame (the skeleton's, before the script placed it): the same
figure turned and moved in a scene finds the same (`--test motion` turns five cases by 15 to 90 degrees). For the
same reason the box UV of a figure's parts without UV of their own (eyes, pupils, lids, buttons, the sleeve's roll,
the watch chain) is projected in that frame (`run.rs`, `uv_box_in`): projected in the world, a turned figure got other
seams and so other vertices.

Deterministic (no hashing, every loop in order, no clock in the result). The style sample's figure (56 bones, 28 502
points, 56 888 triangles, 26 poses) takes 5 to 8 s in a development build beside other sessions; most of it is the
self-crossing of the surface (3 to 5 s) and the fit in the poses (1.4 to 2 s). The same findings on Windows and Linux
(the report's fingerprint).

## Watch

`modeltool --watch FILE.jfs [--param NAME=VALUE ...]` shows the model in a window and builds it again when
the script or one of its modules is saved: the three plan views and the three-quarter view of the
pictures, and a free view (drag with the left button turns, the wheel zooms). An error in the script shows
above the view with its place and line, the warnings below it; the last model that was built stays. F5
builds by hand, Ctrl+Q ends.

## Files

| File | What it is |
|---|---|
| `src/main.rs` | the command line, a build (report, glTF, pictures), the cache |
| `src/host.rs` | the script's functions (`geom.*`, `profile.*`, `vec.*`, `model.*`) and its objects (a mesh, a vector) as JFScript host objects, their description (`host::api()`: `--api`, the language services), the materials |
| `src/run.rs` | compile with the description (and the language services' warnings of the same parse), run, the errors and warnings with the source line, the measurements and the report |
| `src/render.rs` | the pictures offscreen through render3d; the cameras, grid and light the window shares |
| `src/watch.rs`, `src/watch_ui.rs` | the observation mode: the watched files and the builds; the window |
| `src/export.rs` | the model as glTF (lib/gltf's `write_document`) |
| `src/host/cage.rs` | (game 2) cages, skeletons, skins, poses, cameras, the sun, textured materials, the new mesh methods |
| `src/texgen.rs` | (game 2) the texture generator |
| `src/skinning.rs` | (game 2) the skins after the run, poses through lib/anim, the CPU deformation |
| `src/beauty.rs` | (game 2) `--beauty`: perspective pictures with textures, shadows, sky |
| `src/export_rich.rs` | (game 2) glTF with textures, skins and the pose |
| `src/sample_look.rs` | (game 2) `--stilprobe`: the style sample through its glTF in render3d's full picture, the checks, the measurement |
| `src/stilprobe.rs`, `src/selftest_subdiv.rs` | (game 2) the style sample built in; the checks of subdivision, skins, textures and the assets |
| `src/fit.rs`, `src/fitgeom.rs` | (game 2) the fit check: pieces, rules, contacts, depths, hidden and floating pieces, free ends, openings, the report; the trees, distances and samples under it |
| `src/fitrun.rs`, `src/fitsheet.rs` | (game 2) `--pruefen` and `--regeln`; the inspection sheet |
| `src/gruppen.rs`, `src/umgebung.rs`, `src/stufenmass.rs`, `src/selftest_stufen.rs` | (game 2) levels of detail: making and measuring them; what stands around a mesh in its cell (surfaces in one plane, who is in front); a baked world's levels measured and made again; their checks (group `stufen`) |
| `src/again.rs` | (game 2 before wave 5) the bevels and Boolean operations of a run by what they were made of: the same one again is a copy |
| `src/geo.rs`, `src/geotex.rs`, `src/zellstufe.rs`, `src/weltbau.rs` | (game 2 before wave 5) the stages of a bake, each a command of its own: `--lauf`, `--texturen`, `--zellteil`, `--fuegen` |
| `src/geodatei.rs`, `src/texkern.rs`, `src/texquelle.rs`, `src/farbe.rs`, `src/bild.rs` | (game 2 before wave 5) the files between the stages (a run's geometry `.geo`, a texture's levels), where a bake's textures come from, colours and PNGs without a renderer |
| `src/zellkern.rs`, `src/stufenkern.rs` | (game 2 before wave 5) the bake of a scene into cells and the levels of one mesh, without scripts, renderer and encoder (until then in cellbake.rs and gruppen.rs) |
| `src/strahl.rs`, `src/huelle.rs`, `src/fern.rs`, `src/kollision.rs`, `src/verborgen.rs`, `src/glbbilder.rs`, `src/grund.rs` | (game 2, foundation round) rays through triangles, the shell of a block, its far stand-in (`--fernteil`), its collision (`--kollteil`), what nobody sees out of a near piece, a model's textures (`--glb-bilder`); (terrain wave) the ground the block stands on (`--grund`) |
| `src/kachel.rs`, `tests/kachel.uis` | (Munster) a seamless tile of cloth out of a picture painted for one garment (`--kachel`), its tests (group `kachel`) |
| `src/vorlage.rs`, `src/host/parts.rs`, `tests/vorlage.uis` | (Munster) models made elsewhere as parts a script builds with: packing (`--vorlage`, `--vorlage-bild`), `geom.parts`, a material with pictures, a figure's bones and weights; its tests (group `vorlage`) |
| `src/teilen.rs` | (L2) a world's textures once by their content, cut and packed (`--bilder-teilen`) |
| `src/gemeinsam.rs`, `src/selftest_gemeinsam.rs`, `tests/gemeinsam.uis` | (L3, B1) materials that share their relief and their roughness (`--gemeinsam`, `--werkstoffe`), their tests (group `gemeinsam`) |
| `tests/ferne.uis`, `src/selftest_ferne.rs` | (game 2, foundation round) their tests (group `ferne`) |
| `src/kennung.rs`, `build.rs` | (game 2 before wave 5) the marks of the stages (`--stufen-kennung`): a hash over every source a stage's code can reach |
| `tests/vorrat.uis`, `src/selftest_vorrat.rs` | (game 2 before wave 5) the stages' tests (group `vorrat`) |
| `src/json.rs` | the report's JSON |
| `src/selftest.rs`, `src/selftest_csg.rs`, `src/refs.rs` | the checks of `--check` (the Boolean operations and bevels in their own file) and their independent references |
| `src/checksum.rs` | the determinism harness |
| `src/examples.rs`, `examples/` | the reference scripts (crate, stairs, door, house from modules, column, tower) and in `examples/out/` their sheets and reports; `examples/siedlung.jfs` is the model of `--bench`, not a reference script |
| `src/bench.rs` | `--bench`: JFScript's speed target (G6, S5), the run split up, the host functions by name, the small loops |
| `tests/geom.uis`, `tests/csg.uis`, `tests/examples.uis`, `tests/stilprobe.uis`, `tests/stilprobe_bild.uis` | the checks `build_rs.py test` runs (the last one `--stilprobe` small: the close view at 480 x 270, morning) |
| `tests/fit.uis`, `src/selftest_fit.rs`, `tests/stilprobe_passung.uis` | (game 2) the fit check's tests (group `fit`); the check of the built-in scene in the suite (the style sample's intended overlaps are `model.allow` in the modules that build the parts; every model calls `model.expect_fit`) |
| `src/motion.rs`, `src/motionmeasure.rs`, `src/motiongeom.rs` | (game 2) the motion check: the body, the regions, the test poses and the joints' ranges, the run; the measurements; the geometry under them |
| `src/motionreport.rs`, `src/motionrun.rs`, `src/motionsheet.rs`, `src/host/motion_api.rs` | (game 2) its report, `--bewegung`, the inspection sheet, the script's `model.expect_motion`, `motion_pose`, `joint_range`, `motion_allow` |
| `tests/motion.uis`, `src/selftest_motion.rs` | (game 2) the motion check's tests (group `motion`) |
| `src/host/paving.rs`, `src/pflaster.rs`, `src/texgen_pflaster.rs`, `src/selftest_pflaster.rs`, `tests/pflaster.uis` | (game 2, wave 5) `geom.paving`, `m.uv_path`: ground paved along its ways, and the texture kinds for it; their checks (group `pflaster`) |
| `src/host/terrain.rs` | (game 2, the terrain wave) `geom.terrain` and what is laid on it; checked in group `script` |
| `src/host/lettering.rs`, `src/selftest_schrift.rs`, `tests/schrift.uis` | (game 2) `geom.text`, `geom.text_size`, `geom.region`: text from font outlines and regions with holes as solids; their checks (group `schrift`) |
| `tests/watch.uis`, `tests/watch_fehler.uis`, `tests/kaputt.jfs` | the window headless: the views, dragging, building again; a script with a warning and an error |
| `tests/web.mjs` | the WebAssembly builds in Node |
| `PACKAGE`, `TARGETS`, `GLIBC` | name, version, app id; the targets; linked against glibc on Linux (the GPU) |

JFScript comes from its own repository by git, as for editortest; the root `Cargo.toml` takes its
`jflib-agent-core` from this workspace.

## The cells of a streamed world (game 2, wave 3a)

```sh
modeltool apps/game2/content/stilprobe/strassenecke.jfs --zellen build/zellen/bc7     # the style sample in cells of 128 m
modeltool SCENE.jfs --zellen OUT --zelle 64 --tex 512 --bc7 aus                       # other cells, textures, RGBA8
modeltool --zellen OUT --gelaende [--region X0,Z0,X1,Z1]                              # the test landscape's collision per cell
modeltool --zellen OUT --zeigen DIR [--vergleich OUT_RGBA] [--no-pictures]            # the baked world in render3d: measured, drawn
modeltool SCENE.jfs --zellen OUT --bc7-messen 7                                       # img_dds's three BC7 levels on every 7th texture
```

`--zellen OUT` runs a scene script (models placed in a scene, as `strassenecke.jfs`), writes its glTF in memory and cuts it into
the cells lib/game's `Streamer` loads: `OUT/world.pack` (the materials, the textures, the list of cells), `OUT/cells/X_Z.cell`
(each primitive whole in the cell of its centre, skinned ones left out; one collision mesh per cell with the active edges of the
whole scene) and `OUT/tex/NAME.ktx2` (render3d's mip levels, BC7 at img_dds's level `normal` unless `--bc7` says otherwise). The
same scene gives the same bytes (`zellen checksum=` on the console). The format and the decisions are in
[docs/GAMECORE.md, Zellen und Nachladen](../../docs/GAMECORE.md#zellen-und-nachladen-spiel-2-welle-3a).

| File | What |
| --- | --- |
| `src/cellbake.rs` | (game 2) `--zellen`: the baker (a glTF document into cells, the test landscape's collision), `--bc7-messen`, the group `zellen` |
| `src/cellshow.rs` | (game 2) `--zeigen`: a baked world streamed into render3d (lib/game's `Streamer`, game_render3d's `CellScene`), the time and memory per cell, the frames while cells stream in, the pictures against the big scene, BC7 against its decoding on the CPU, the origin's steps |
| `tests/zellen.uis` | (game 2) `--test zellen`: the style sample baked twice (the same bytes), its cells read back, the textures, the landscape's edges |
## The town and any scene in game 2's picture (game 2, wave 3b)

The first quarter of game 2's town lives in [apps/game2/content/stadt](../game2/content/stadt/README.md): a grammar of
houses, streets, the tram, street furniture and the market quarter as a scene script, built from the style sample's parts.

- **Shared folders.** `import()` reads modules from the script's folder and below, and (since wave 3b) from the folders
  beside it that the folder names in a file `importe.txt` (one folder per line, relative to the folder, `#` starts a
  comment; `run.rs`, `SHARED_FILE`): the town imports `../stilprobe/haus_teile.jfs` this way, the style sample stays as it
  is. The file is asked for only when an import would be refused otherwise and the module lies beside the script's folder;
  a folder above it, an absolute path or the folder itself is never shared, and the modules of a shared folder import
  beside themselves under the same rule. A script that imported before loads exactly what it loaded.
- **A scene in game 2's picture** (`src/szene.rs`): `modeltool --szene FILE.jfs --out DIR` builds the script from its
  file, writes it as a .glb with the generated textures and reads it into render3d as a game would, and draws the
  script's cameras (`model.camera`; `--views a,b` picks some, `--eye X,Y,Z --target X,Y,Z [--fov] [--name]` is a view of
  one's own) in the light of the style sample (`sample_look.rs`: sun, sky light, exposure, grade, occlusion, soft shadows,
  bloom; `--light morgen,abend`), the cascades as far as the view needs (`--schatten M`); `--res WxH`, `--tex N` (1024),
  `--param K=V`, `--alt` (each view also on render3d's old path); `--bench` the GPU's time per frame of each view.
- **Checks.** The group `stadt` of `--check` (`src/selftest_stadt.rs`, the scripts built in by `src/stadt.rs`, so they run
  on every target): the quarter builds with what its plan says, closed, outward, within its budget, the reserved parcels
  empty, and the fit check finds nothing; eight houses of the grammar over its kinds and two rows of eight wall to wall
  build and fit; (before wave 5, S29, S30) the wall anchors in each of their three forms (`maueranker.jfs`) are placed and fit,
  the station carries the town's name on its frieze and on two boards, its platform roof over the platform. `--checksum`
  prints a third line, `modeltool stadt checksum=... results=...` (the quarter's parts), the
  first two unchanged. In the suite: `tests/stadt.uis` (the group) and `tests/stadt_passung.uis` (the quarter from its
  file with `model.expect_fit`).
- **Limits.** A run may make 24 million triangles in all its meshes, intermediate ones included (4 million before wave
  3b; the quarter makes about 6 million).

## Lettering from font outlines (game 2, signs of the town)

The signs of the town (`apps/game2/content/stadt/schild.jfs`) set their text from the outlines of real fonts instead of
boxes along strokes:

- **`geom.text(text, font, cap, depth, options)`** (`src/host/lettering.rs`): one line, shaped by lib/text_shape
  (kerning from GPOS or kern, ligatures), each glyph's outline from lib/text flattened in font units to a tolerance
  (`text::outline::Outline::polygons`), scaled uniformly so that the font's cap height is `cap` metres, the baseline on
  y = 0, the line's start at x = 0; all contours of the line one region (non-zero), cut into triangles and extruded
  (`geom::fill::Fill`) from z = 0 (the back, on the board) to z = depth. Options: `tracking` (thousandths of an em,
  between glyphs), `tolerance` (metres, default cap / 400), `bevel` (a 45 degree chamfer on the front edge; where it
  does not fit, half of it, a quarter, none: the bevel taken comes back), `smooth` (degrees, 35). It returns
  `{m, w, cap, xh, asc, desc, ink: {x0, y0, x1, y1}, glyphs, bevel}`; `geom.text_size(text, font, cap, tracking)` the
  measures without the solid (cheap, for fitting a text). Fonts: `"DejaVu Serif Bold"` (lib/doc_view/assets, Bitstream
  Vera licence, DejaVu changes public domain) and `"Inter SemiBold"` (styles/netlab/assets, SIL OFL 1.1), built in from
  where they lie (no copies); both licences allow embedding in a program and using the outlines for models (their texts
  beside the files). A character the font lacks, a line break or an unknown font is an error naming it.
- **`geom.region(contours, depth, options)`**: any region of contours (outer contours and holes, `rule` `"evenodd"`
  (default) or `"nonzero"`) as such a solid, with the same `bevel` and `smooth`: the border line of an enamel plate, a
  ring, a cut-out ornament.
- **Deterministic**: integer font units in, positions only through + - * / (and the correctly rounded square root of
  the chamfer's normals), the region decided by geom::region's exact snap rounding: the same bits on Windows, Linux and
  the browser (the town's checksum line covers every sign).
- **Checks**: the group `schrift` of `--check` (`tests/schrift.uis`): Fill against exact areas and Euler characteristics,
  the inset exact on axis-parallel edges, a chamfer too wide refused; the flattening against a fine one; every character
  the kinds set in both fonts closed and outward with open holes, the bevel kept, geom.text_size equal to the solid,
  kerning and tracking; the sample of every kind (`schilder.jfs`) fits with strict tolerances (0.5 mm), its broken
  variant (`--param fehler=1`) is found at every kind, a text that does not fit stops the build with a message.


## Models laid on a terrain (game 2, the terrain wave)

- **`geom.terrain(data)`** (`src/host/terrain.rs`): a ground of heights on a grid, lib/geom's `Heightfield`. `data` is `{x0, z0, step, nx, nz,
  unit, rows}`: `nz` rows (from north to south) of `nx` whole numbers (from west to east), each by how many steps of `unit` metres the
  point lies higher than its predecessors say (left + above - above left; 0 outside the grid). Its surface is that of the grid's
  triangles, every cell cut from (i, j) to (i + 1, j + 1).
- `t.height(x, z)`, `t.slope(x, z)` (metres a metre along x and z, without steps between the triangles), `t.range(points)` (`[lowest, highest]`),
  `t.x0`, `t.z0`, `t.x1`, `t.z1` (its area).
- **`t.drape(m)`** lays a model built on y = 0 on it: cut along the grid's triangles, every point raised by the ground below it (streets,
  kerbs, rails). Vertical faces stay vertical, a closed model stays closed, neighbours with a common edge still share it.
  **`t.raise(m)`** raises the points without cutting: for short things and for wires between their masts. What stands as a whole
  (a house, a lamp) is moved by `t.height` at its place instead.
- `t.cut(x0, z0, x1, z1)`: the part under a box as data again, so a run that reads the whole ground hands each other run its own piece
  (`model.write_data`; game 2's `content/welt/planen.jfs`).
- What lies outside the grid stops the script with both areas in the message: the border's height would be a silent mistake.

## Ground paved along its ways (game 2, wave 5)

- **`geom.paving(contours, ways, y, options)`** (`src/host/paving.rs`, `src/pflaster.rs`): a region of the ground (contours and holes,
  `[[[x, z], ...], ...]`) as one mesh facing up, its UV running along the ways. A way is `{points: [[x, z], ...], half: half its
  width, on: true}` (`on`: straight on beyond its ends); each takes its strip, the first one first, so it runs through a crossing
  and the others end at its edge; the last one also takes what no way took. Its segments meet on the bisectors of its bends, and
  between two of them the place along the way runs evenly at every distance from its middle: rows of stones turn with the bend
  (in strips of at most 2 degrees). Options: `tile` (the metres of the material's tile: neighbouring strips lie a whole tile
  apart, which nobody sees and which keeps their edges through the simplifier of the detail levels), `rows: true` (u across the way:
  rows from kerb to kerb; else u along it: slabs), `across`, `along` (metres of ground a metre of texture covers), `without` (ways
  whose strips stay out), `only: true` (nothing but the strips). Watertight: corners on another strip's edge are in that edge.
- **`m.uv_path(path, options)`**: UV along a path instead of by box projection, for what `geom.sweep` made (a kerb, a gutter).
- **`model.sheet(parts)`**: these parts are sheets without a back, lying on other parts (the paving): the build's checks do not ask them
  to be closed; the rest (no flipped, no degenerate triangles, normals with their faces) holds for them too.
- **Texture kinds** (`src/texgen_pflaster.rs`): `rows` (setts in rows along u), `arcs` (small setts in segment arcs side by side along u),
  `curb` (kerb stones with joints), `flags` (slabs in courses along u).
- (Munster) `src/texgen_munster.rs`: the kinds of a heath with a training area (ground, pine, birch, juniper, heather and grass as
  masses and as sprays cut out, a boulder, shuttered concrete, ribbed sheet, wire mesh), for `apps/game2/content/munster`; in no checksum.
- **Seen and walked on** (`src/zellkern.rs`): a part of the material `nur_stoss` goes into a cell's collision only, a part whose name
  begins with `belag ` into its picture only. Game 2's plates stay triangle for triangle what they were under their paving.

## Levels of detail, plants, impostors (game 2, wave 4b)

- **Levels of a scene** (`src/gruppen.rs`): `--szene` merges a scene's parts by material in squares of 16 m (`--gruppe M`)
  and gives each merged mesh a chain of levels from `geom::simplify` (borders of parts locked, pieces below 2.5 times the
  error dropped whole, errors of 1, 2.5, 6, 15 and 40 cm; each level's error measured with `geom::simplify::deviation` and
  turned into the projected size at which it is a pixel of 1080 rows: render3d's `Lod::below`). `--einzeln` draws every
  part as its own instance as before wave 4b, `--keine-stufen` merges without levels.
- **A/B measurement** (`src/vergleich.rs`): `--szene FILE --bench --vergleich einzeln,einzeln-stufen,gruppen,...` measures
  several ways in turns in one renderer (the load of other programs falls on all alike); `+fade` the levels' cross-fade
  (`Scene::set_lod_fade`), `+schattenwurf` the shadow casters' test (`Scene::set_shadow_casters`). Per view and way: the
  median over `--runden` rounds and where the time goes (culling, shadows, phase 1, the pyramid, phase 2 and the passes
  after it).
- **Cells with levels** (`--zellen OUT --stufen`): every mesh of a cell gets its levels as more meshes of the cell and a file
  `cells/X_Z.lod` (`game_render3d::cells::CellLods`) that links them; `CellScene::set_lods(true)` reads them. The console
  shows each cell's triangles at full detail and at each level (the budgets). Without `--stufen` the bake is byte for byte
  what it was. (S32, `src/gruppen.rs`, `src/umgebung.rs`) A level is made piece by piece; its error, which sets the distance it
  shows from, is the largest of what its surface moved, what the mesh's surface lost (both measured) and the largest piece left
  out whole, and no surface ends farther from where it was than the level may err. A level does not change which of two surfaces
  is in front: a piece whose faces would go behind another material's surface near it, or come before one, over more than 3
  square pixels is simplified with more care. Where two materials lie in one plane and can be seen (the plinth of a house whose
  side is flush with its neighbour's lies in the plane of the wall), rounding decided which one showed, for the mesh and each of
  its levels anew: the face with the smaller area goes 2 mm out of the plane, in the mesh and so in its levels (not in the
  collision); the console tells the pairs and the faces. The meshes are worked on every core; the bytes do not depend on it.
- **A world's levels measured** (S32, `src/stufenmass.rs`): `--zellen WORLD --stufen-messen [--nur-zellen X0,Z0,X1,Z1]
  [--ort X,Z,R] [--material NAME] [--schlimmste N] [--grenze P]` measures every level of a baked world against its mesh, both
  ways, in metres and in pixels from where it shows first, and the area of the faces that step back or come forward by more than
  a centimetre; `--grenze P` exits with 3 above P pixels. `--stufen-neu OUT` makes the levels of a baked world again from its
  cells into another folder, without running the scripts and encoding the textures.
- **Plants** (`apps/game2/content/pflanzen`, README there): trees, bushes, hedges and grass in JFScript; the texture kinds
  `bark`, `leaves`, `foliage`, `grass` (`src/texgen_pflanzen.rs`, beside texgen's kinds: the style sample's checksum stays);
  `m.normals_from(center, amount)` turns normals away from a centre (a crown of clumps shades as one body). The files are
  built in (`src/pflanzen.rs`); `--test pflanzen` checks every model (closed, budget, fit, trunk on the ground, branches
  into the crown, height as `masse()` says, the same seed the same bits); `--checksum` has a fourth line `pflanzen`.
- **The park** (`src/park.rs`): `modeltool --park DIR` draws ten plant variants as instances in an avenue and a park, each
  part with its levels, the crown's last level its impostor (`render3d::impostor::bake`, `Renderer::add_impostor`), the
  other parts gone at the same distance, the cross-fade and the casters' test on; `vergleich_VIEW.png` beside each view
  shows every tree as a full mesh on the left; `--bench` measures full meshes, levels, levels and impostors, with the fade
  and with the casters' test; `--fade B` sets the band (0.15), `--weg voll|stufen` draws the pictures another way. A part's
  last level switches where the crown's does: render3d takes the projected size of the sphere that holds every level (the
  crown's holds its impostor), so the thresholds come from those spheres (`Renderer::cull_sphere`).
- **Streaming** (`--zellen OUT --zeigen DIR`): `--bytes-je-bild N` puts at most N bytes of textures up per frame
  (`CellScene::set_bytes_per_update`), `--reservieren SIZE` makes the arrays' room for every texture first
  (`CellScene::reserve_textures`), `--stufen [--fade B]` reads the levels of a world baked with `--stufen`.

## Compact cells, one world from several runs, greenery in style 1 (game 2, round after wave 4)

```sh
modeltool SCENE.jfs --zellen OUT                          # the cells in version 2 (compact) unless --zellformat 1
modeltool SCENE.jfs --zellen OUT --normalen 8 --lz4       # 8-bit normals, LZ4 instead of Zstandard 3 (--zstd N)
modeltool stadt.jfs --param i0=-4 --param k0=-1 --zellen OUT --anhaengen --nur-zellen -4,-1,-4,-1   # a block into a world
modeltool --zellen OUT --zeigen DIR --gegen OTHER [--sicht NAME:X,Y,Z:X,Y,Z[:FOV] ...]  # two worlds from the same views
modeltool --zellen OUT --zeigen DIR --flug X,Y,Z:X,Y,Z --flugbilder 6 --no-pictures     # a flight anywhere, pictures on the way
modeltool --park DIR --pflanzen OLD_FOLDER                # the park with the plants of another folder (an older state)
modeltool --szene apps/game2/content/pflanzen/reihe.jfs --out DIR   # every kind of plant side by side
```

- **Version 2 of the cell file** (lib/game `cellfile/compact.rs`, docs/GAMECORE.md "Kompakte Zellen"): positions in 16 or 24
  bits on a power-of-two grid per mesh (at most 0.12 mm off), octahedral normals, uv in 16-bit steps or f32, indices as
  differences, the colliders lossless with their trees (physics `TriMesh::with_tree`), every section Zstandard 3 (or LZ4).
  The market's cells: 76.9 MB -> 9.8 MB, loading 3.8 times faster. `--zellformat 1` writes version 1 byte for byte as before.
- **Appending** (`--anhaengen`): the world in OUT is read; the run's textures with the same bytes and colour space and its
  materials equal after that are taken, the others added (a texture under a name of its own if the name is taken); cells of
  the same id are replaced; `--nur-zellen` writes only the block a run is for. The script's printed lines (the town's
  "Anker ...") go to the console.
- **The cells' table** (`--zeigen`): the file's version, decoding, the collision (built in version 1, checked from its tree in
  version 2), what the streamer's load takes, memory, the vertices on the GPU and what a quantized vertex format would take.
- **Plants** (apps/game2/content/pflanzen, README there): crowns of leaf masses with gaps on visible limbs, each kind by its
  outline and leaves (`texgen_pflanzen.rs`: `count` from 100 gives the leaf's outline in the hundreds), bushes to the ground.

## Bare walls (game 2 after wave 4, S16)

- **The wall check** (`src/walls.rs`): `modeltool FILE.jfs --waende [--out DIR] [--param ...] [--waende-bereich X0,Z0,X1,Z1]
  [--waende-regeln R.txt]` builds the script without pictures, runs the build's checks and the fit check, then finds every
  wall area that is seen from public ground and holds a plain square of `seite` metres (2.5 m in the town) without an
  opening or a detail in front of it. The rules are a text file beside the script (`waende.txt`, or `--waende-regeln`):
  `wand` the plain wall parts, `oeffentlich` and `privat` the ground, `durchsichtig` what one sees through (trees, masts,
  wires), `seite`, `raster`, `weit`, and `ausnahme PART reason` (the reason is required). A wall is rastered in cells of
  `raster` m; a cell is plain when five rays from 70 cm in front of it (its middle and four points around it, so that
  nothing 9 cm wide slips between them) meet only the wall's own outward face; (before wave 5, S29) on a wall that has a
  plain square, each plain cell is asked again with 36 rays (6 x 6, 4.2 cm apart), so that the flat irons of forged wall
  anchors (4 to 5 cm, an X's bars at 45 degrees) count, and only then the square is measured; a plain square asks whether it is seen:
  eleven level rays (the normal and 15 to 75 degrees to either side) that cross public ground before anything opaque,
  within `weit` m; (wave 5 part 2) not in the earth (ground above the ray and none below it), and not inside another body (a garden wall
  that runs into the house). `--waende-bereich` counts only findings in that area (a cell built with a margin of houses around it).
  `DIR/waende.txt` lists each finding with its part, square, wall and a camera (`--eye`, `--target`) to look at it; the
  exit code is 3 on a finding of any check. Deterministic like the fit check. `--test stadt` checks it (the town's rules
  read, broken rules refused, a bare house found on its four sides, one with frames all round not, an exception, an area,
  a flat iron of 5 cm along a diagonal that the five rays miss; a roof's gutter over a wall hides nothing, a wall in the earth or
  inside another body is not seen);
  `tests/waende.uis` runs it on a cell of game 2's hamlet; `apps/game2/content/stadt/stadt_zellen.py` on the whole town.
- **Views from a file** (`--szene FILE --kameras K.txt`): a line per view, `NAME X,Y,Z X,Y,Z [FOV]` (eye, target; `#` a
  comment), all drawn from one build: pictures before and after, close-ups of findings.

| File | What it is |
|---|---|
| `src/walls.rs`, `tests/waende.uis` | (game 2 after wave 4) `--waende`: bare walls seen from public ground; its run on a cell of the town |

## A turn and a move in one step (game 2 before wave 5, S23)

- **`m.transform(steps)`** (`src/host.rs`, `steps_map`): the steps in order, `[["move", x, y, z] | ["move", v], ["rotate_x" |
  "rotate_y" | "rotate_z", deg], ["rotate", deg, axis], ["scale", s] | ["scale", sx, sy, sz], ["mirror", "x" | "y" | "z"]]`,
  composed into one map and applied once: one new mesh where `m.rotate_y(a).move(..)` made two. A turn followed by a move
  puts the points where the two methods put them, bit for bit (the normals are normalized once instead of twice); longer
  chains round once per point instead of once per step. A step with more values than it takes, an unknown step or a factor
  0 is an error with the step's number. Game 2's town places its windows, the sides and gables of its houses and the
  houses themselves this way (`fassade.fenster(.., {lege: steps})`, `haus._links_s` ...): the run's limit (`ARENA_TRIANGLES`,
  24 million triangles of all meshes made, intermediate ones included) then holds the style sample's window on every side
  seen from public ground.
- **The run's triangles** (`Run::arena`): the report's timing has `arena_triangles`, and `--waende` prints the line
  "Dreiecke mit Zwischenständen: N (die Grenze eines Laufs: 24000000)"; `stadt_zellen.py` puts it into its table per cell.
  `--test stadt` checks `m.transform` against corners worked out by hand (90 degrees exact, 30 degrees with cos and sin written
  out, a mirror keeps the faces out, scale and an axis) and the chain of two methods bit for bit, with one mesh made instead
  of two, and its messages.

| File | What it is |
|---|---|
| `src/host.rs` (`steps_map`), `src/selftest_stadt.rs` (`transform_steps`) | (game 2 before wave 5) `m.transform`: several maps in one step; its checks |

## Der Vorrat (game 2 before wave 5, S33)

```sh
modeltool SCRIPT.jfs --lauf --geo F.geo [--param N=W] [--daten NAME=FILE.json] [--daten-nach DIR] [--gelesen FILE] [--profil]
modeltool --texturen --tex 1024 --bc7 normal --textur DIR/t=KEY [--textur ...]          # generated textures, once each
modeltool --zellteil PIECE --geo F.geo [--geo-umgebung U.geo] --texturliste FILE --eine-zelle X,Z [--stufen ...]   # a cell
modeltool --zellen WORLD --fuegen LIST [--stand STATE] [--summe]                          # the world from its pieces
modeltool --stufen-kennung [--mit-quellen]                                                # what each stage's results hang on
```

A bake in one run (`--zellen OUT [--anhaengen]`, below) runs the script, makes its textures, bakes the cell and adds it to the
world. The stages do the same one by one with files between them, so that a tool can keep each result and make again only what
changed (apps/game2/tools/welt.py; the world's files are the same bytes either way, which the group `vorrat` checks):

- **The script's run** (`--lauf`): what it built as one file (`.geo`: parts with their meshes, materials with the generator's key
  of their texture, not its texels; LZ4). A run has no clock, no random numbers of the system and no other way to a file than
  `import` and `model.read_data`; `--gelesen` writes down every file it read with its SHA-256 (line ends as LF). So a run
  whose script, modules, data and parameters are the same, with a program of the same mark, would give the same file.
- **Data between runs**: `model.write_data(name, value)` gives numbers, texts, lists and maps to another run as JSON,
  `model.read_data(name)` takes them (`--daten NAME=FILE`). Game 2's town uses it to read its plan in one run for all cells
  (`content/welt/planen.jfs`), so that a cell's run depends on its own order alone and not on the whole plan.
- **A texture** (`--texturen`) by the generator's key, made once for the world: before, each cell's run generated its textures anew
  (the town: 10 000 times a texture for 121 different ones, four fifths of the time its scripts took).
- **A piece** (`--zellteil`): the cell's files, its materials and textures numbered as if it were alone.
- **The world** (`--fuegen`): the pieces of the list in its order. Materials and textures get the numbers they would have got had
  the cells been appended one run after the other (`game::cellfile::renumber_materials` writes them into the finished cell files).
  Files are written beside and renamed, only where they differ; files no piece has are removed; `--stand` writes the world's state
  for a running game last (`game::worldstate`).
- **The mark of a stage** (`--stufen-kennung`, build.rs): a hash over every source file its code can reach, over the crates
  these name with all their files, JFScript and the other foreign crates by their entry in Cargo.lock, and the compiler's version. A
  change of the cells' baking code gives the stage of the cells another mark and leaves the scripts' alone. What is left out of a
  mark is listed in build.rs with its reason; a name of main.rs that a stage uses and the list does not know stops the build.

**Where a script's time goes** (`--profil`): in a dense cell of the town 22 of 46 s were 30 000 `mesh.bevel`, 7 s 5 200
`geom.difference`, and most of them made the same body again (a window's frame, sill, moulding). A run now keeps them by what they
were made of (`src/again.rs`; found by the whole input, not its hash alone), and a bevel itself takes less (lib/geom: a corner's
coordinates in pairs of f64 where that decides the last bit, faces that are not cut moved instead of copied). The same bits.

## Near and far (game 2, foundation round, S35)

```sh
modeltool --zellteil PIECE --geo F.geo --texturliste FILE --eine-zelle X,Z --stueck 32 --ohne-kollision --zusammen 16   # near: a block in pieces of 32 m
modeltool --fernteil PIECE --geo F.geo --texturliste FILE --eine-zelle X,Z --stueck 32 [--fern-texel WALL,ROOF,GROUND] [--fern-bild FILE.png] [--grund FILE]
modeltool --kollteil PIECE --geo F.geo [--geo-umgebung U.geo] --eine-zelle X,Z --grenzen-offen [--einzeln BOX ...] [--boden Y[,Y ..]] [--grund FILE]
```

A streamed world whose full detail is only near the player needs two more things of every block: what it looks like from afar, and
what one walks on. All three come from the same `.geo` and are put together as three worlds (apps/game2/tools/welt.py; why, and what
the game does with them: [docs/GAMECORE.md, "Nah und fern"](../../docs/GAMECORE.md#nah-und-fern-spiel-2-grundlagenrunde-s35)).

- **The near pieces** (`--stueck S`): the cell's parts in pieces of S metres that are the world's cells; each part is whole in the
  piece its middle lies in. `--ohne-kollision`: their collision is a world of its own. Two things are done to the parts first: what
  nobody can see goes out (`src/verborgen.rs`: the backs of beams, the undersides of tiles, what lies inside a crown; a third of a
  dense block's triangles), and where two materials' surfaces lie in one plane one goes 2 mm before the other (`src/umgebung.rs`;
  until S35 only with levels of detail).
- **The shell** (`src/huelle.rs`), what the other two are made of: the parts' connected bodies from the largest to the smallest;
  one that lies on larger ones within some centimetres (a beam, a shutter, a sign, a window's frame) is left to the texture, one
  smaller than the measure is left out; openings of a flat face (windows, doors) are closed; a part of many bodies in one layer
  (the rows of tiles of a roof's side) is one plate, one that fills a box (a stack of logs) that box; triangles that no ray
  reaches from outside, and those inside another body, go; the rest is simplified within a few centimetres.
- **The far stand-in** (`--fernteil`, `src/fern.rs`): the shell and one atlas of its colours. Every flat part of the shell is a chart;
  each texel is looked up by rays from a little before the shell inwards (`src/strahl.rs`), so what lies on a wall is in the picture where
  it was. One picture from above holds the block's ground; a narrow strip has one colour. Trees keep their own materials at 128
  texels, their crowns simplified, few and larger leaves. One instance per near piece and material, at the piece's corner: a game
  takes a piece's stand-in away when the near one is there. `--fern-bild` writes the atlas' first page and lists which kinds of parts
  take its texels and triangles.
- **The collision** (`--kollteil`, `src/kollision.rs`): the shell with a foot's measures (6 cm; a door stays open, a window is
  closed), no leaves, no branches above 2.3 m; the active edges as before, with the surroundings of `--geo-umgebung`. The parts
  wholly in a box of `--einzeln` are not in it (game 2's shop door: the game turns its leaves itself). `--boden Y[,Y ..]` (game 2,
  wave 5 part 2): one walks not at 0 but on these heights, the ground outside first (a castle on its hill, a chamber up in its
  tower, foundations far below the doors): openings that begin there stay open, nothing is made coarser for lying high.
- **The ground under a block** (`--grund FILE`, `src/grund.rs`; game 2, terrain wave): until then every height of the two bakes counted
  from y = 0. The text file (`tools/welt.py` writes it from the cell's order) has the heights as a grid (`feld`, `h`), further floors
  (`boden Y`: a chamber in a tower) and boxes where nothing is made coarser for lying high (`fein`: a tower one climbs). "Above 2.3 m", "a
  door begins at the ground", "this plate is the ground" are then asked at the place itself. What is walked and driven on (by its names in
  the town: `gehweg`, `fahrbahn`, `bordstein`, `schiene` ...) keeps to 1 cm instead of 3; with `--grenzen-offen` the points on a block's
  border stay where they are and an open edge moves by no more than 4 mm, so two blocks' ground meets without a gap on a slope too; the
  T-junctions of a sloped border are made flat like those of a level one. A plate only for the feet (`nur_stoss`) without a paving over it
  is not in the stand-in.
- **A model's textures** (`--glb-bilder DIR --glb FILE.glb`, `src/glbbilder.rs`): the pictures of a .glb as KTX2 files in BC7 with their
  levels, for a game that puts them on the GPU as they are (`gltf::load_without_images`, `render3d::gltf::upload_with`).
- **A tile of cloth** (`--kachel ZIEL --farbe A --normal B --orm C --felder X,Y,W,H;.. [--n 1024] [--teile 8] [--ueber 64] [--drehen]
  [--ton R,G,B] [--samen 1]`, `src/kachel.rs`): a picture painted for one garment has its seams, pockets and badges on it; from its clean
  fields a tile without a seam is quilted (pieces laid over each other and cut where they differ least), the normals and the roughness from
  the same places (`--normal` and `--orm` may be left out). `--kachel ZIEL --farbe A --ausschnitt X,Y,N,N [--kopf]` takes a square of a
  picture as it is instead, with its holes (`--kopf`: upside down): a twig for the cards of a tree. `apps/game2/tools/vorlagen.py` makes the
  soldiers' cloth and the leaves of the trees so.
- **Shared relief** (`SCRIPT.jfs --out DIR --gemeinsam`, `src/gemeinsam.rs`; L3, docs/LEISTUNG_PLAN.md B1): the materials whose texture kind
  is a vehicle's surface (paint, steel, rubber, canvas, ...) take their normals and their roughness from a few pictures all models share;
  what the script's metres, `relief` and `roughness` make of them stands in the glTF (`normalTexture.scale`, `roughnessFactor`). The colour
  stays the material's own, a camouflage's patches where they were; only the grain, dust and scratches lie elsewhere. Without the switch every
  byte is as before. `SCRIPT.jfs --werkstoffe [--gemeinsam]` prints the materials with the generator's keys of their textures.
- **A model made elsewhere as parts** (`--vorlage A.glb --out ZIEL.cell [--ohne NAME,..] [--dreiecke N]`, `src/vorlage.rs`): the meshes of the
  glTF's nodes as groups of their names, small (positions, normals and uv quantized, about a fifth of the glTF); `--dreiecke` simplifies them
  together, the surface off by the same everywhere (with `--farben A.png,B.png`, the materials' colour pictures, seams between like colours
  may go). `--vorlage-bild A.png --out ZIEL.jxl --n 1024 [--art farbe|normal|orm] [--guete 90]
  [--putzen X,Y,B,H;..] [--nur A.cell,..] [--gruen X,Y,B,H;..]` makes the pictures (JPEG XL; squares of the original lose their lettering,
  filled from their rims; `--nur` keeps only what the parts of these files wear of the picture; `--gruen` turns a red cross on white into a
  white one on green), with a .jxl it writes the PNG again. In a script `geom.parts(file, sum)` gives the parts `[{group, material, m}]` and
  `model.material(name, {pictures: "../ordner/name"})` wears `name_farbe/_normal/_orm.jxl` at their own size, whatever `--tex` says (`pictures:
  [a, b]`: the colour of `a`, the other two of `b`, which several colours share). Game 2's
  weapons use it (`content/waffen/vorlage.jfs`). A figure (a glTF with a skin) leaves its bones and weights in `ZIEL.haut` beside the `.cell`;
  `model.skin(sk, part, {weights: "ZIEL.haut", group: NAME})` hangs a part of it on the script's skeleton, bone by bone of the same name: the
  fit and the motion checks see it as any other. Game 2's soldiers use that (`content/militaer/soldat_koerper.jfs`).
- **A world's textures once** (`--bilder-teilen WELT [--kappen DATEI] [--zstd N]`, `src/teilen.rs`; L2, docs/ENGINE_LEISTUNG.md
  "Umsetzung L2: Platte, Teil 1"): every texture the models' `bilder/liste.txt` name goes once by its content into `WELT/texturen/HASH.ktx2`,
  the lists name it there; `--kappen` cuts the levels the game does not take, `--zstd` packs the levels with Zstandard (KTX2 scheme 2).
  `apps/game2/tools/teilen.py` calls it at the end of `munster.py` and `welt.py`.
- `--ausschnitt`: the `.geo` holds several blocks (the market quarter's script); only the parts whose middle lies in this one count.

Group `ferne` (`src/selftest_ferne.rs`, `tests/ferne.uis`) checks them on a small house.

## The whole town as one world (game 2 before wave 5, S22)

```sh
modeltool apps/game2/content/welt/zelle.jfs --param i=-4 --param k=-1 --zellen OUT --anhaengen \
          --eine-zelle -4,-1 --umgebung apps/game2/content/welt/umgebung.jfs     # one cell of the town into a world
python apps/game2/tools/welt.py --stadt --release        # all 72 cells of the town and the hamlet (build/game2-stadt)
modeltool --zellen OUT --zeigen DIR --flug X,Y,Z:X,Y,Z --laden 260,380 --bilder 4200 --meshes-je-bild 8000000 --no-pictures
```

- **One cell per run** (`--eine-zelle X,Z`): every primitive of the run goes into that cell, wherever its centre lies. A
  cell's run builds what the cell owns (a house by the middle of its front); its courtyard and rear walls can reach 25 m
  into the next square. Cut by centres with `--nur-zellen`, those parts were dropped and no other run built them (the run
  of -4,-1 lost 155 000 triangles in -5,-1 that way).
- **Context for the edges** (`--umgebung FILE.jfs`): a second script with the same parameters whose triangles count for the
  collision's active edges only and are not written (the neighbours' ground, bridges and rails): an edge on a cell's
  border stays flat as inside one mesh. The bake prints the collision's edges on the cells' borders and how many are active.
- **Textures by their source** (`quellen.txt` beside `world.pack`, not one of the world's files): per texture the hash of
  its file and of its levels with the encoder's level; appending, a texture whose source the world has is not encoded
  again and a world texture with another file hash is not read to compare. The world's bytes are the same with and without.
- **Streaming** (`--zeigen`): `--meshes-je-bild N` puts at most N bytes of meshes up per frame
  (`CellScene::set_mesh_bytes_per_update`), `--nebenher-freigeben` frees dropped cells and textures on a worker thread
  (`set_drop_off_thread`), `--meshes-reservieren N` makes room in the mesh pools for the N largest cells first
  (`CellScene::reserve_meshes`), `--laden R,V` loads within R metres and drops beyond V, `--bilder N` sets the flight's frames;
  the flight prints the streaming's own time per frame (median, 95 and 99 %, the most, ms per MB of meshes), the most bytes of
  meshes in a frame, the parts of the worst frame and of the worst frame that dropped a cell, the frames over 16.7 and 33.3 ms,
  the most memory the live cells held and the most textures up. (S31) `--wiederholen N` reads a failed cell again N frames
  later (`Streamer::set_retry_failed`), `--freigeben` lets the CPU's copies of textures and meshes go once they are on the
  GPU (`CellScene::set_free_uploaded`, `release_meshes`); the cells that failed are counted in the summary, and a flight
  with failures exits with 3.
- **Merged parts** (S31, `--zusammen B [--einzeln X0,Y0,Z0,X1,Y1,Z1 ...]`): a cell's static parts (each with its own mesh in
  the cell's frame) become one mesh per material and square of B metres of the world (the square of a part's box's centre),
  split at 65 536 vertices (16-bit indices on the GPU), with an instance at the cell's corner; parts of shared meshes and
  parts wholly inside a kept box (`--einzeln`, up to 8: game 2's shop door's leaves, which the game finds and turns) keep
  their own instances. The collision is built from the parts as before (the same bytes). With `--stufen` the merged meshes
  get the levels; a level's threshold is set for a pixel of error at the mesh's nearest point, not at its centre (r + e H fy
  / 2 from the centre, fy for 55 degrees: a merged square's near side would otherwise show a level of 1 cm at arm's length).
  The bake prints the parts merged and the instances the cells have then.
- **Open borders** (S31, `--grenzen-offen`): triangles that lie wholly in a vertical plane of the grid (x or z a multiple of
  the cell's side) stay out of the collision and out of the active edges, the context's too: the side faces of the town's
  ground plates where two cells meet (the plates stay closed in the model and in the picture). The tops of two cells' plates
  then meet at edges of two triangles, flat for the character controller. Where their corners on the border differ (a
  T-junction: one side's edge from 0 to 33.7 m, the other's split at 0.66 and 2.86 m) an edge of a triangle facing up that
  the floor beyond the border covers in the same plane is made flat too; a real step (a kerb, another height) stays
  active. The bake prints the triangles left out, the T-junctions made flat and the collision's edges on the borders, all
  and those of ground (a triangle facing up), with the active ones; `--grenzkanten` lists the active ones in the world's
  coordinates with their triangle's normal.

| File | What it is |
|---|---|
| `apps/game2/content/welt/zelle.jfs`, `umgebung.jfs` | (game 2 before wave 5) a cell of the town to bake, its neighbours' ground for the edges; (S33) from their orders, or read from the plan when run by hand |
| `apps/game2/content/welt/planen.jfs` | (game 2 before wave 5, S33) the orders of all cells, the only one that reads the plan |
