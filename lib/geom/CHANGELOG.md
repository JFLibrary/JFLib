# Changelog of jflib-geom

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

### Added

- `geom::height` (game 2 wave 1c): `Heightfield` (f32 heights with spacing, origin and up to 8 weight layers; bilinear `height` and `normal`, `surface` on render3d's triangle split, `mesh` of a region for collision, `layer_weights`, `downsampled`, `checksum`) and `Landscape`, game 2's deterministic test landscape
- (game 2 wave 2c) `geom::subdiv`: Catmull-Clark subdivision surfaces from cages (`Cage`, `Crease`, `Step`) with semi-sharp creases, builders, extrude / solidify / offset; `geom::skin`: bone-heat weights (`Skeleton`, `Bone`, `Rule`, `Options`, `weights`), `transfer` between meshes, `rigid`, linear blend skinning (`deform`), `bone_distance`; `geom::shape`: copies along a path, jitter, bend, ellipse
- (GameCAD GC3) `plan`: the plan geometry of a town from a network of drawn ways: `Network::build` (lines with widths and corner radii, rings; issues as `Issue`), `streets()` (the street area as pieces with clean junctions and squares, without round caps), `Streets::blocks` (the land between the streets), `parcels` (`ParcelOptions`: front widths, depth, seed; slivers, spikes and land-locked pieces go to a neighbour or the yard; each parcel's fronts are what it holds at the end; `MIN_LAND_TIP`), `bridges` (where a way crosses water) and queries (`Nearest`, `Components`)
- (game 2 lettering) `geom::fill::Fill`: a region of contours with holes (even-odd or non-zero) cut into triangles (`new`: pieces without holes by region's decomposition with cutters, each by ear clipping), its boundary moved inward with mitred corners (`inset`), extruded into a closed solid with a chamfered front edge (`extrude`: raised letters of a sign); `MAX_CUT_ROUNDS`, `MITRE_LIMIT`, `SLIVER_RATIO`
- (game 2 wave 4b) `geom::simplify`: levels of detail by quadric-error half-edge collapses -- `simplify(mesh, &Options)` -> `Simplified { mesh, error, dropped, .. }` (`Options`: a triangle target, a largest error, pieces below a size dropped whole, borders and UV seams locked or sliding along themselves), `deviation(a, b)` (how far one surface is from the other, both ways), `lod_chain(mesh, ratios, &Options)`; hard edges, material borders and silhouettes kept (link condition, flip check); the same bits on every target
- (game 2 wave 4b) `Mesh::closest_points(points)`: for each point the closest point of the surface, the outward normal of its triangle and the distance (one bounding volume hierarchy for all points; ties go to the lower triangle, the same answers on every target)
- (game 2 before wave 5, S32) `simplify::Options::max_distance`: no point of the surface a collapse takes away ends up farther than this from the surface that stays (default: no limit, the same results as before); `simplify::pieces(mesh)` and `Piece`: a mesh's connected pieces as simplify drops them
- (GAME2, the terrain wave) A model laid on a heightfield: `Heightfield::drape` (cut along the grid's triangles, every point raised by the ground below it; closed stays closed, neighbours still meet), `raise` (without cuts), `slope` (without steps between triangles), `range`, `level`; the heights as whole steps for a file (`to_steps`, `set_steps`) and a part of them (`cut`)
- (Munster) `simplify::simplify_across_seams`: levels of detail for a mesh painted on an atlas of many small charts, where `simplify` can move almost nothing: the shape is simplified alone, then every triangle takes the chart it lies on and its corners that chart's nearest UV and normal; seams are kept only where the picture would slip farther than asked, with a `Picture` only between places that do not look alike; bodies that touch along an edge are cut apart first; a corner whose normal belongs to a bevel that is gone takes the light of what is left there
- (Munster) `simplify::Options::two_sided`: with `max_distance` no triangle ends up farther than that from the original either, so slots and holes stay open (off by default: the same bits as before); `Bvh::any_near`: whether anything lies within a distance, done at the first triangle found

### Changed

- (game 2 before wave 5, S33) Boolean operations and `geom::bevel` take about a fifth less time, with the same bits: a corner's coordinates come from pairs of f64 where these decide the nearest f64 (else from the exact quotient, as before), and a face that a plane does not cut is moved, not copied

## [0.2.2] - 2026-12-02

First release on crates.io.

### Added

- The modelling kernel of the game engine (G7g part 1), deterministic to the bit on every target. `Mesh`: positions, normals, UV in f64, indices, points (the topology: hard edges and UV seams do not open a surface, touching parts stay apart); `transformed`, `translated`, `rotated` (degrees, exact at multiples of 90), `scaled`, `mirrored`, `flipped`, `merge`, `append`, `array`, `radial`, `weld`; `flat`, `smooth` (an angle threshold, corner-angle weights), `uv_box` (box projection in metres); `bounds`, `area`, `volume`, `fingerprint`. Generators standing on y = 0: `cuboid`, `cylinder`, `cone` (also a frustum), `sphere`, `torus`, `stairs`, `arch`; `extrude` (a front-view profile along Z), `prism` (a floor plan up along Y), `sweep` (a profile along a path: rotation-minimising frames, mitred corners, closed loops with their twist spread), `lathe` (a profile about Y, poles on the axis). `poly`: signed area, cleaning, `check_simple`, ear-clipping `triangulate`, `rect`, `circle`, `arc`, `rounded_rect`. `Mesh::check` gives a `Report`: closed and manifold (open, non-manifold and flipped edges, pinched points), outward (inverted components), degenerate triangles, bad normals, bounds, area, volume, components, Euler characteristic; `Report::json`. `math`: Vec3, Aabb, Affine in f64, a correctly rounded `sqrt`, `sin`, `cos`, `atan2` from rt's portable math, `sin_cos_deg`. docs/GEOM.md

### Fixed

- Boolean operations: a convex cell has at most MAX_PLANES (4096) planes, else TooBig at once (a cell costs the square of its planes: a sphere of 256 x 128 took 284 s, a bevel of 64 segments minutes). Mesh::weld uses a grid of cells as wide as the tolerance (the x-sorted window tested every pair within it: a tolerance taking in every point never ended).

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
- Boolean operations on convex solids, as brushes in a map editor (G7g part 2): `Solid` (convex cells that do not overlap, sharing their planes) from a convex mesh (`from_convex`), `union`, `difference`, `intersection`, `transformed`, `to_mesh` (one closed surface: where cells touch their faces cancel, points on a neighbour's edge go into it); on meshes `geom::union`, `difference`, `intersection`. Exact where it decides: a point is where three planes meet, never rounded during the operation, its side of a plane the sign of a 4x4 determinant (f64 with an error bound, Shewchuk expansions near 0: the new module `exact` with `Exp`, `orient2d`, `Meet`, `div_round`); every corner rounded once to the nearest f64; faces triangulated on the exact geometry alone; planes within `WELD_RATIO` (1e-9 of the extent) are one, also between the operands. Bevel: `geom::bevel` and `Solid::bevel` chamfer or round edges and corners of a convex solid (segments per quarter turn, corner patches where three faces meet, normals tangent where an arc meets a face, edges along one axis only). `Report::problem_at`: where the first problem of a mesh lies. docs/GEOM.md
- (JD21) `region`: Boolean operations on plane regions with holes for every 2-D app (JFDiagrammer's shape operations first): `boolean` / `union` / `intersection` / `difference` / `xor` of operands made of closed contours (outer contours and holes nested to any depth, filled non-zero or even-odd, several operands), `decompose` into the faces of the overlay with the operands that cover each (open polylines as cutters), `Contour` with a `Mark` per edge (the input edge it lies on, so that callers find their flattened curves again), `Piece`, `area`. Decided by iterated snap rounding on an integer grid of 2^30 steps across the input with exact integer predicates (i128): no crossings in the output, touching edges and points, identical operands, holes on their outer contour and self-overlap need no special cases; the same bits on every target; limits `MAX_EDGES`, `MAX_HOT`. Unit tests in `src/tests.rs` (the crate's first; they run in the suite), docs/GEOM.md "Ebene Regionen"

### Changed

- `math::sqrt_portable` is a thin wrapper of rt's one portable square root (`rt::fx::sqrt_portable`, before a copy of its own), `math::sqrt` is `rt::fx::sqrtd` on every target; the same bits as before for numbers, and NaN results follow `sqrtsd` now (the negative default NaN for a negative number, a quieted NaN for a NaN)

