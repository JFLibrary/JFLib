# Animations-Test

The tests, the determinism checksums, the measurements and the pictures of
[lib/anim](../../lib/anim/README.md) ([ANIM.md](../../docs/ANIM.md)), of the skins and animations
lib/gltf reads ([GLTF.md](../../docs/GLTF.md)) and of lib/game_render3d's figures of rigid parts and
skinned figures (a smooth figure skinned on the GPU through render3d). A
console program without a window; it builds for Windows, Linux, the browser, Android and macOS. Its
figure group, the measurement of render3d and the pictures use a GPU when there is one (offscreen).

## Run

```sh
python build_rs.py test animtest                          # tests/check.uis: --check on Windows and Linux
python build_rs.py run animtest -- --test machine         # one group (xform hierarchy sample events blend
                                                          # space machine root ik look gltf interp rig broken
                                                          # figure skin), --quick: a tenth
python build_rs.py run animtest -- --checksum             # the determinism checksums (figure, glTF)
python build_rs.py run animtest -- --trace                # the checksum's walk, a line every half second
python build_rs.py app animtest --release
build/release/win/animtest.exe --bench --runs 5           # the numbers of ANIM.md
build/win/animtest.exe --pictures DIR                     # the demo figure's pictures as PNG files into DIR
build/win/animtest.exe --skin-pictures DIR                # the smooth skinned figure's pictures
build/release/win/animtest.exe --bench-skin [--basis]     # skinning: 100 figures of 21 536 triangles and 60
                                                          # joints, 300 of 4 040; CPU and GPU per frame
```

Both checksum lines must be the same on every target:

```sh
wsl.exe -d Ubuntu-24.04 -- build/linux/animtest --checksum              # Linux
python build_rs.py app animtest --target web
node apps/animtest/tests/web.mjs build                                  # the WebAssembly builds in Node
```

On a Mac: `python build_rs.py run animtest --target mac -- --checksum`.

## Files

| File | What it is |
|---|---|
| `src/main.rs` | the arguments, the counters of a test group, the random numbers (xorshift64*) |
| `src/refs.rs` | the references: 4 x 4 matrices, arccos by bisection, slerp through the relative axis, the cubic spline as a Bezier curve |
| `src/t_core.rs` | the groups of lib/anim: xform, hierarchy, sample, events, blend, space, machine, root, ik, look |
| `src/gltf_t.rs` | the glTF groups: the test file (JSON by hand, the buffer byte by byte), gltf, interp, rig, broken |
| `src/t_figure.rs` | the figure group: lib/game_render3d's Figure, without and with a GPU |
| `src/figure.rs` | the demo figure (16 bones, 18 parts, clips idle, walk, run, wave, turn), its state machine, Walker |
| `src/checksum.rs` | the determinism harness and `--trace` |
| `src/bench.rs` | the measurements |
| `src/pictures.rs` | the pictures; the shared GPU parts (device, offscreen target, box mesh, materials) |
| `src/skinfig.rs` | the smooth figure for render3d's skinning (20 or 60 joints), the group skin, its pictures and measurement |
| `tests/check.uis` | the test `build_rs.py test` runs |
| `tests/web.mjs` | the WebAssembly builds in Node |
| `PERMISSIONS` | `fs.user`: `--pictures` and `--skin-pictures` write into the folder named on the command line |
| `PACKAGE`, `TARGETS`, `GLIBC` | name, version, app id; the targets; linked against glibc on Linux (the GPU) |
