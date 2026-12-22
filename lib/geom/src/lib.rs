// geom -- the modelling kernel of the game engine (docs/GEOM.md, GAME.md stage G7g): indexed triangle meshes
// built from primitives, profiles and operations, checked, the same bits on every target
//
//   Mesh           positions, normals, UV (f64), indices and points (the topology: a hard edge does not
//                  open a surface, touching parts stay apart); transformed, translated, rotated (degrees,
//                  exact at multiples of 90), scaled, mirrored, flipped, merge, array, radial, weld; flat,
//                  smooth (angle threshold), uv_box (box projection in metres); bounds, area, volume,
//                  fingerprint; check() -> Report
//   build          cuboid, cylinder, cone, sphere, torus, stairs, arch (standing on y = 0, centred over
//                  the origin), extrude (front-view profile along Z), prism (floor plan up along Y), sweep
//                  (profile along a path, mitred corners, rotation-minimising frames), lathe (profile about Y)
//   poly           2D profiles: area, cleaning, triangulation (ear clipping), rect, circle, arc, rounded_rect
//   Solid          convex cells as brushes: from_convex, union, difference, intersection (exact decisions:
//                  points are where three planes meet, sides are signs of determinants), to_mesh (closed,
//                  corners rounded once at the end), bevel (chamfer or round edges and corners)
//   exact          expansions (Shewchuk), orient2d, the side of a plane at a meeting of three planes,
//                  the correctly rounded quotient
//   region         plane regions with holes (JD21): union, intersection, difference, xor and the
//                  decomposition of an overlay (Visio's Fragment) of contour sets, non-zero or even-odd,
//                  open polylines as cutters; every output edge marks the input edge it lies on;
//                  decided by snap rounding on an integer grid (exact, the same bits everywhere)
//   fill           (GAME2 lettering) Fill: a region of contours with holes (any rule) cut into triangles (pieces
//                  without holes by region's decomposition, each by ear clipping), its boundary moved inward
//                  (mitred), extruded into a closed solid with a chamfered front edge (raised letters of a sign)
//   Report         closed, manifold, outward, degenerate triangles, normals, bounds, area, volume, Euler
//                  characteristic, components; json()
//   height         (GAME2 wave 1c) Heightfield: a grid of f32 heights with spacing and origin, bilinear height and
//                  normal, the surface of its triangles, a mesh of a region, material weights in layers, halving with a
//                  tent filter, checksum; (the terrain wave) its heights as whole steps for a file, a part of it; a model
//                  built on flat ground laid on it (drape: cut along the grid's triangles, raise: without cuts), its slope
//                  without steps, the range and the one height of a box; Landscape: game 2's deterministic test landscape (a river valley, a hill,
//                  fields, roads) from an integer hash
//   subdiv         (GAME2 wave 2c) Cage: polygons with a UV per corner, a tag per face and creases; Catmull-Clark
//                  with sharp and semi-sharp creases and boundaries, limit positions, triangle meshes per tag;
//                  builders (box of quads, sheet, loft with caps, lathe), extrude a region along steps, solidify,
//                  soft moves, weld, mirror, select and tag faces, crease by box or along a tag's border
//   skin           (GAME2 wave 2c) Skeleton of bone segments with parents; weights per vertex (at most four,
//                  summing to 1) by bone heat with visibility, rules per region (only these bones, fixed to one),
//                  transfer to another mesh by the closest point, linear blend skinning for pictures and checks
//   shape          (GAME2 wave 2c) copies along a path, jitter of the points, a bend about Z; an ellipse profile
//   simplify       (GAME2 wave 4b) fewer triangles for levels of detail: half-edge collapses on the points by quadric
//                  error, borders and seams (UV, hard edges) slide along themselves or stay, small pieces dropped, the
//                  surface kept a surface; a chain of levels; the sampled distance between two surfaces
//   math           Vec3, Aabb, Affine in f64; sqrt correctly rounded, sin / cos / atan2 from rt's portable
//                  math, sin_cos_deg exact at multiples of 90 degrees
//
// Metres, right-handed, Y up, faces counter-clockwise from outside (render3d, lib/physics, glTF).  A script
// describes a model (apps/modeltool binds JFScript), this crate does the geometry: it has a plain Rust API and
// knows no script.  Deterministic: only + - * / and correctly rounded square roots in f64, trigonometry from
// rt's portable math, sorting with unique keys, no unordered containers, no threads, so the same calls give the
// same mesh bits on every target (the checksum of apps/modeltool).  Error texts are German, like JFScript's: they
// end up in front of whoever wrote the script.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

/// the generators: primitives, extrude, prism, sweep, lathe
pub mod build;
mod check;
mod csg;
/// exact arithmetic: expansions, orientation, planes meeting in a point, correctly rounded quotients
pub mod exact;
/// Vec3, Aabb, Affine in f64 and the scalar functions, the same bits on every target
pub mod math;
mod mesh;
mod normals;
/// 2D profiles: area, orientation, triangulation and the profiles of the modelling API
pub mod poly;
/// (GameCAD GC3) plane geometry of plans: networks of centre lines, street areas, blocks, parcels, bridges
pub mod plan;
/// plane regions with holes: Boolean operations and the decomposition of an overlay (snap rounding)
pub mod region;
/// (GAME2 wave 1c) heightfields and the test landscape
pub mod height;
/// (GAME2, the terrain wave) a flat model laid on a heightfield
mod drape;
mod bvh;
/// (GAME2 wave 2c) subdivision surfaces: cages, Catmull-Clark with creases, the builders of shaped forms
pub mod subdiv;
/// (GAME2 wave 2c) skin weights from a skeleton of bone segments
pub mod skin;
/// (GAME2 wave 2c) copies along a path, jitter, bend; more profiles
pub mod shape;
/// (GAME2 lettering) a region with holes in triangles and extruded into a solid with a chamfered front edge
pub mod fill;
/// (GAME2 wave 4b) fewer triangles for levels of detail: quadric-error collapses that keep borders, seams and hard edges
pub mod simplify;

pub use build::{DEFAULT_SMOOTH_DEG, arch, cone, cuboid, cylinder, extrude, lathe, prism, sphere, stairs, sweep, torus};
pub use check::{DEGENERATE_RATIO, NORMAL_TOLERANCE, Report, fnum};
pub use csg::{MAX_CELLS, MAX_PLANES, Plane, Solid, WELD_RATIO, bevel, difference, intersection, union};
pub use fill::Fill;
pub use height::{Heightfield, Landscape};
pub use math::{Aabb, Affine, Axis, Vec3};
pub use mesh::{Fnv, Mesh};
pub use subdiv::{Cage, Cap, Crease, Step};

use alloc::string::String;

/// The most triangles a mesh may have (2^24): a limit against runaway parameters, far above a game model.
pub const MAX_TRIANGLES: usize = 1 << 24;

/// The most segments of a round primitive, a lathe or stairs.
pub const MAX_SEGMENTS: usize = 4096;

/// The most copies of an array.
pub const MAX_COPIES: usize = 100_000;

/// Why an operation made no mesh; the text (German) says what to change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// a parameter out of range: a length not above 0, a segment count, an arch that does not fit
    Param(String),
    /// a profile with too few points, no area, crossing edges or one that cannot be triangulated
    Profile(String),
    /// a path with too few points or one that turns back on itself
    Path(String),
    /// more triangles, points or copies than the limits allow
    TooBig(String),
    /// arrays of a mesh that do not fit together (from_triangles, validate)
    Invalid(String),
}

impl Error {
    /// the text
    pub fn message(&self) -> &str {
        match self {
            Error::Param(s) | Error::Profile(s) | Error::Path(s) | Error::TooBig(s) | Error::Invalid(s) => s,
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

#[cfg(test)]
mod tests;
