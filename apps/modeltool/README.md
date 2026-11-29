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
build/win/modeltool.exe --examples apps/modeltool/examples/out         # the examples' pictures and reports
build/release/win/modeltool.exe --bench apps/modeltool/examples/siedlung.jfs --runs 7   # JFScript's speed target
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
| `src/json.rs` | the report's JSON |
| `src/selftest.rs`, `src/selftest_csg.rs`, `src/refs.rs` | the checks of `--check` (the Boolean operations and bevels in their own file) and their independent references |
| `src/checksum.rs` | the determinism harness |
| `src/examples.rs`, `examples/` | the reference scripts (crate, stairs, door, house from modules, column, tower) and in `examples/out/` their sheets and reports; `examples/siedlung.jfs` is the model of `--bench`, not a reference script |
| `src/bench.rs` | `--bench`: JFScript's speed target (G6, S5), the run split up, the host functions by name, the small loops |
| `tests/geom.uis`, `tests/csg.uis`, `tests/examples.uis` | the checks `build_rs.py test` runs |
| `tests/watch.uis`, `tests/watch_fehler.uis`, `tests/kaputt.jfs` | the window headless: the views, dragging, building again; a script with a warning and an error |
| `tests/web.mjs` | the WebAssembly builds in Node |
| `PACKAGE`, `TARGETS`, `GLIBC` | name, version, app id; the targets; linked against glibc on Linux (the GPU) |

JFScript comes from its own repository by git, as for editortest; the root `Cargo.toml` takes its
`jflib-agent-core` from this workspace.
