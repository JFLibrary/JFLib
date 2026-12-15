// stufenkern -- (GAME2 before wave 5, S33) the levels of detail of one mesh (geom::simplify, measured, the thresholds): what
// gruppen.rs describes, on its own because the bake of a cell (zellkern.rs) needs only this of it and no renderer.  The bake's
// cache (README, "Der Vorrat") keys a cell by the sources it was made with: the fewer files those are, the longer it lasts.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::cellfile::CellMesh;
use geom::simplify::{Options, deviation, simplify};
use geom::{Mesh, Vec3};

use crate::umgebung::Nachbarn;

/// the most levels a mesh may have (render3d::LODS_MAX; gruppen.rs holds the two together)
pub const LODS_MAX: usize = 8;

/// how a scene is grouped
#[derive(Clone, Copy, Debug)]
pub struct Opts {
    /// the side of a square of the town that is one group per material (metres)
    pub cell: f64,
    /// levels of detail
    pub lod: bool,
    /// the error a level may show, in pixels of an image `height` pixels high
    pub pixel: f64,
    pub height: f64,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { cell: 16.0, lod: true, pixel: 1.0, height: 1080.0 }
    }
}

/// the errors (metres) the levels are simplified to, in turn: the mean error of a collapse (simplify's max_error)
pub const LEVEL_ERRORS: [f64; 5] = [0.01, 0.025, 0.06, 0.15, 0.4];

/// what a level may lose for a mean error: pieces smaller than this many times it go whole, and no surface ends up farther
/// than this many times it from where it was
const LOSS: f64 = 2.5;

/// a level of a group: its mesh, the error measured against the group's mesh (metres), the size below which it shows
pub struct Level {
    pub mesh: Mesh,
    pub error: f64,
    pub below: f64,
}

/// (follow-up of wave 4b) a threshold at least this much below the one before: a level whose threshold is not 5 % lower
/// than its predecessor's would show for a few metres at most, and two thresholds that differ only in their last bits are
/// one in f32, which Renderer::set_lods refuses (town 2's cell -3,-1: two levels of a group with errors 0.18704352825254286
/// and ...367, both 0.6746943 in f32)
const STEP: f64 = 0.95;

/// a level onto a chain: when its threshold is not STEP below the last one's it replaces the last if it has fewer
/// triangles (with the lower threshold of the two), else it is left out -> whether it was taken
pub fn push_level(levels: &mut Vec<Level>, l: Level) -> bool {
    match levels.last_mut() {
        Some(last) if l.below > last.below * STEP => {
            if l.mesh.triangle_count() < last.mesh.triangle_count() {
                let below = l.below.min(last.below);
                *last = Level { below, error: l.error.max(last.error), mesh: l.mesh };
                true
            } else {
                false
            }
        }
        _ => {
            levels.push(l);
            true
        }
    }
}

/// whether Renderer::set_lods takes a chain: at most LODS_MAX levels, thresholds finite, above 0 and falling in f32
pub fn chain_ok(levels: &[Level]) -> Result<(), String> {
    if levels.len() > LODS_MAX {
        return Err(format!("{} Stufen (höchstens {})", levels.len(), LODS_MAX));
    }
    let mut before = f32::INFINITY;
    for (k, l) in levels.iter().enumerate() {
        let b = l.below as f32;
        if !(b.is_finite() && b > 0.0 && b < before) {
            return Err(format!("Stufe {}: Schwelle {b:e} nach {before:e}", k + 1));
        }
        before = b;
    }
    Ok(())
}

/// (GAME2 before wave 5, S32) a connected piece of a mesh on its own, the diagonal of its box (metres), how thick it is (four
/// times its volume over its surface: a pole's diameter, twice a board's thickness)
pub struct Stueck {
    pub mesh: Mesh,
    pub size: f64,
    pub dick: f64,
}

/// (S32) the pieces of a mesh: a level is made piece by piece (no collapse goes from one to another), so each is measured
/// against itself and one that needs more care gets it alone
pub fn pieces_of(mesh: &Mesh) -> Vec<Stueck> {
    let mut vert = alloc::vec![u32::MAX; mesh.vertex_count()];
    let mut point: BTreeMap<u32, u32> = BTreeMap::new();
    let mut out = Vec::new();
    for p in geom::simplify::pieces(mesh) {
        let mut m = Mesh::new();
        point.clear();
        for &t in &p.triangles {
            for v in mesh.triangle(t as usize) {
                let v = v as usize;
                if vert[v] == u32::MAX {
                    vert[v] = m.positions.len() as u32;
                    m.positions.push(mesh.positions[v]);
                    m.normals.push(mesh.normals[v]);
                    m.uvs.push(mesh.uvs[v]);
                    let n = point.len() as u32;
                    m.points.push(*point.entry(mesh.points[v]).or_insert(n));
                }
                m.indices.push(vert[v]);
            }
        }
        // (a vertex belongs to one piece: pieces are joined through its point)
        let dick = 4.0 * geom::math::abs(m.volume()) / m.area().max(1e-12);
        out.push(Stueck { mesh: m, size: p.size(), dick });
    }
    out
}

/// (S32) the area in square pixels (of a level's error across) over which a piece may change places with a surface of
/// another material: a beam's edge, not its face
const KIPPT: f64 = 3.0;

/// (S32) how far the surface of `m` lies from its level's (geom::simplify::deviation's points), and the triangles of `m` of
/// which a point lies half a millimetre or more from it
fn verloren(m: &Mesh, level: &Mesh) -> (f64, Vec<u32>) {
    let mut pts = Vec::with_capacity(7 * m.triangle_count());
    for t in 0..m.triangle_count() {
        let [a, b, c] = m.corners(t);
        pts.extend_from_slice(&[a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5, (a + b + c) / 3.0]);
    }
    let (mut most, mut changed) = (0.0f64, Vec::new());
    for (t, q) in level.closest_points(&pts).chunks_exact(7).enumerate() {
        let d = q.iter().map(|x| x.2).fold(0.0, f64::max);
        most = most.max(d);
        if d >= 0.0005 {
            changed.push(t as u32);
        }
    }
    (most, changed)
}

/// (GAME2 before wave 5, S32) a level of a mesh for a mean error of `e` from its pieces (see the module header): the pieces
/// smaller than LOSS times e gone whole, the others simplified without a loss beyond that, and where a piece is a few pixels
/// thick beyond an eighth of its thickness (a pole three pixels wide kept one of them: a pixel of error on each side; a quarter
/// of a pixel it may always lose) -> the level and its error (metres; LOSS times e at least: what it shows from); None when it
/// would keep more than 85 % of the `before` triangles of the level before it (not worth a list).  `nb`, what stands around the mesh: a piece whose faces would go behind another material's surface, or come before one, over
/// more than KIPPT square pixels is simplified again with a tenth of the loss, and so on; at last it stays as it is
pub fn level_of(parts: &[Stueck], e: f64, before: usize, nb: Option<&Nachbarn>) -> Option<(Mesh, f64)> {
    let loss = LOSS * e;
    let mut out = Mesh::new();
    let mut points = 0u32;
    // (Mesh::append counts the points anew for every piece)
    let mut add = |m: &Mesh| {
        let base = out.positions.len() as u32;
        out.points.extend(m.points.iter().map(|&p| p + points));
        points += m.points.iter().map(|&p| p + 1).max().unwrap_or(0);
        out.positions.extend_from_slice(&m.positions);
        out.normals.extend_from_slice(&m.normals);
        out.uvs.extend_from_slice(&m.uvs);
        out.indices.extend(m.indices.iter().map(|&i| i + base));
    };
    let mut err = loss;
    for p in parts {
        if p.size < loss {
            continue;
        }
        let mut opt = Options::new(0);
        opt.lock_border = true;
        let mut part = if p.dick > loss { loss.min((p.dick / 8.0).max(loss / 4.0)) } else { loss };
        let mut made: Option<(Mesh, f64)> = None;
        for _ in 0..4 {
            opt.max_error = e.min(part);
            opt.max_distance = part;
            let s = simplify(&p.mesh, &opt).ok()?;
            if s.collapses == 0 {
                break;
            }
            let (lost, changed) = verloren(&p.mesh, &s.mesh);
            let off = deviation(&s.mesh, &p.mesh).max(lost).max(s.error);
            let kippt = match nb {
                Some(n) if off >= 0.0005 => n.kippt(&p.mesh, &changed, &s.mesh, (6.0 * loss).clamp(0.15, 1.5), KIPPT * loss * loss),
                _ => Some(0.0),
            };
            if let Some(area) = kippt {
                // (what changes places shows as KIPPT square pixels at most where the level shows first)
                made = Some((s.mesh, off.max(geom::math::sqrt(area / KIPPT))));
                break;
            }
            part *= 0.1;
        }
        match made {
            Some((m, off)) => {
                err = err.max(off);
                add(&m);
            }
            None => add(&p.mesh),
        }
    }
    if out.triangle_count() * 100 > before * 85 {
        return None;
    }
    Some((out, err))
}

/// (S32) points found again within a distance: a grid of cells that wide
pub struct Nearest {
    cells: BTreeMap<[i64; 3], Vec<Vec3>>,
    near: f64,
}

impl Nearest {
    pub fn new(points: &[Vec3], near: f64) -> Nearest {
        let mut cells: BTreeMap<[i64; 3], Vec<Vec3>> = BTreeMap::new();
        for &p in points {
            cells.entry(Self::at(p, near)).or_default().push(p);
        }
        Nearest { cells, near }
    }

    fn at(p: Vec3, near: f64) -> [i64; 3] {
        [geom::math::floor(p.x / near) as i64, geom::math::floor(p.y / near) as i64, geom::math::floor(p.z / near) as i64]
    }

    /// whether one of the points lies within the distance of p
    pub fn has(&self, p: Vec3) -> bool {
        let k = Self::at(p, self.near);
        (-1..=1).any(|x| (-1..=1).any(|y| (-1..=1).any(|z| self.cells.get(&[k[0] + x, k[1] + y, k[2] + z]).is_some_and(|v| v.iter().any(|q| (*q - p).length() <= self.near)))))
    }
}

/// (GAME2 wave 4b) the levels of one mesh in its own frame: geom::simplify to the errors of LEVEL_ERRORS (borders locked,
/// pieces below 2.5 times the error dropped), each kept only when it saves 15 % of the one before, its error measured
/// (level_of: what moved, what was lost, the pieces dropped), and last no mesh at all below the size at which the whole mesh
/// is `none_pixels` pixels high
pub fn levels_of(mesh: &Mesh, radius: f64, o: &Opts, none_pixels: f64, nb: Option<&Nachbarn>) -> Vec<Level> {
    let mut levels = levels_above(mesh, radius, o, 0.0, nb);
    // the whole mesh gone below none_pixels: its diameter is that many pixels
    let none = none_pixels / o.height;
    push_level(&mut levels, Level { mesh: Mesh::new(), error: 2.0 * radius, below: none });
    levels
}

/// (GAME2 wave 4b) the simplified levels of levels_of whose thresholds lie above `floor` (no level of nothing: the caller
/// ends the chain, with an impostor or none).  (S32) nb: what stands around the mesh in its cell (level_of)
pub fn levels_above(mesh: &Mesh, radius: f64, o: &Opts, floor: f64, nb: Option<&Nachbarn>) -> Vec<Level> {
    let mut levels: Vec<Level> = Vec::new();
    if mesh.triangle_count() >= 64 {
        let parts = pieces_of(mesh);
        let mut before = mesh.triangle_count();
        for &e in &LEVEL_ERRORS {
            let Some((level, err)) = level_of(&parts, e, before, nb) else { continue };
            let n = level.triangle_count();
            if n == 0 {
                break;
            }
            let below = 2.0 * o.pixel * radius / (err * o.height);
            if below <= floor {
                break;
            }
            if push_level(&mut levels, Level { mesh: level, error: err, below }) {
                before = n;
            }
        }
    }
    levels
}

/// a cell's mesh in geom (positions at the same place one point); None: not a valid mesh
pub fn cell_mesh(m: &CellMesh) -> Option<Mesh> {
    let n = m.positions.len();
    let raw = Mesh {
        positions: m.positions.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
        normals: m.normals.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
        uvs: m.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect(),
        points: (0..n as u32).collect(),
        indices: m.indices.clone(),
    };
    raw.validate().ok()?;
    Some(raw.weld(0.0))
}
