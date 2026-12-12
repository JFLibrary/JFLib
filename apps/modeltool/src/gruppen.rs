// gruppen -- (GAME2 wave 4b) a scene's parts merged by material and place, with levels of detail: the market is 8500
// parts, each its own mesh and instance (a list and a draw per pass in render3d); merged, a 16 m square of the town is one
// mesh per material.  Each merged mesh gets a chain of levels from geom::simplify (half-edge collapses: the original
// vertices, borders of parts locked, small pieces dropped whole), each level's error measured (geom::simplify::deviation,
// both ways) and turned into the projected size below which it may show (render3d::Lod::below): an error of e metres on a
// mesh of radius r is p pixels of an image H pixels high at the size 2 p r / (e H).
//
// (GAME2 before wave 5, S32) A level is made piece by piece (pieces_of, level_of), and its error is the largest of three: how
// far its surface moved from the mesh's, how far the mesh's surface lies from the level's (what it lost), the largest piece
// left out whole (it vanishes, and its own size is what shows of that, however far the next surface is).  Until then only the
// first was measured, and the twigs of a pear tree ended up to 20 cm short where the level claimed 2.5 cm: what is left of a
// twig lies in the old surface.  The simplification may not take a surface farther than the level's error from where it was
// (simplify's max_distance), so a level keeps what can be seen instead of showing much later.
//
// And a level does not change which of two surfaces is in front (umgebung.rs): in a cell a piece that would go behind another
// material's surface near it, or come before one, is simplified with more care.  The plinth of a house that vanished 26 m
// away on the walk through the town had lost nothing: it lies in the plane of its wall, and the rounding of the level's
// corners decided; two materials in one plane are a step apart before the levels are made (umgebung::trennen).
//
//   groups(doc, &opts)                  the merged meshes (skinned primitives left out: figures are not the world's)
//   upload(&mut r, &mut s, doc, &imported, &groups)   into a renderer and scene: a mesh per group and level, set_lods, an
//                                       instance per group at its centre; the meshes of gltf::upload removed
//
// Deterministic: groups in the order of (material, square), parts in the order of the document, the same levels on every
// target (geom).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::simplify::{Options, deviation, simplify};
use geom::{Mesh, Vec3};
use render3d::{Instance, Lod, MeshData, Renderer, Scene, Transform};

use crate::umgebung::Nachbarn;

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
    if levels.len() > render3d::LODS_MAX {
        return Err(format!("{} Stufen (höchstens {})", levels.len(), render3d::LODS_MAX));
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

/// the parts of one material in one square
pub struct Group {
    /// the document's material (None: glTF's default)
    pub material: Option<usize>,
    /// where its instance stands; the meshes relative to it
    pub centre: Vec3,
    pub mesh: Mesh,
    pub levels: Vec<Level>,
}

/// what grouping made
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub parts: usize,
    pub groups: usize,
    pub triangles: usize,
    /// triangles of each level summed over the groups that have it
    pub level_triangles: Vec<usize>,
    pub level_groups: Vec<usize>,
    /// the largest error measured of each level (metres)
    pub level_error: Vec<f64>,
    pub ms: f64,
}

fn apply(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
    [m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]]
}

/// a normal through the inverse transpose of the 3 x 3 part, unit length
fn apply_normal(m: &[f64; 16], n: [f32; 3]) -> Vec3 {
    let a = [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]];
    // the cofactors are the inverse transpose times the determinant (its sign is fixed below by the winding)
    let c = |r0: usize, r1: usize, c0: usize, c1: usize| a[r0][c0] * a[r1][c1] - a[r0][c1] * a[r1][c0];
    let cof = [[c(1, 2, 1, 2), -c(1, 2, 0, 2), c(1, 2, 0, 1)], [-c(0, 2, 1, 2), c(0, 2, 0, 2), -c(0, 2, 0, 1)], [c(0, 1, 1, 2), -c(0, 1, 0, 2), c(0, 1, 0, 1)]];
    let det = a[0][0] * cof[0][0] + a[0][1] * cof[0][1] + a[0][2] * cof[0][2];
    let v = Vec3::new(n[0] as f64, n[1] as f64, n[2] as f64);
    let w = Vec3::new(cof[0][0] * v.x + cof[0][1] * v.y + cof[0][2] * v.z, cof[1][0] * v.x + cof[1][1] * v.y + cof[1][2] * v.z, cof[2][0] * v.x + cof[2][1] * v.y + cof[2][2] * v.z);
    let w = if det < 0.0 { w * -1.0 } else { w };
    w.try_normalize().unwrap_or(Vec3::Y)
}

/// the parts of `doc`'s scene merged by material and square (see the module header)
pub fn groups(doc: &gltf::Document, o: &Opts) -> (Vec<Group>, Stats) {
    let t0 = plat::time_us();
    let mut st = Stats::default();
    // (material, square) -> the parts' meshes in world coordinates
    let mut by: BTreeMap<(usize, i64, i64), Vec<Mesh>> = BTreeMap::new();
    for i in doc.instances(None) {
        if doc.skin_of(i.node).is_some() {
            continue;
        }
        let Some(prim) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
        if prim.positions.is_empty() || prim.indices.len() < 3 {
            continue;
        }
        let w = &i.world;
        let det = w[0] * (w[5] * w[10] - w[9] * w[6]) - w[4] * (w[1] * w[10] - w[9] * w[2]) + w[8] * (w[1] * w[6] - w[5] * w[2]);
        let positions: Vec<Vec3> = prim.positions.iter().map(|p| Vec3::from(apply(w, [p[0] as f64, p[1] as f64, p[2] as f64]))).collect();
        let normals: Vec<Vec3> = prim.normals.iter().map(|n| apply_normal(w, *n)).collect();
        let uvs: Vec<[f64; 2]> = prim.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect();
        let mut indices = prim.indices.clone();
        if det < 0.0 {
            for t in indices.chunks_exact_mut(3) {
                t.swap(1, 2);
            }
        }
        let n = positions.len();
        let raw = Mesh { positions, normals, uvs, points: (0..n as u32).collect(), indices };
        if raw.validate().is_err() {
            continue;
        }
        // the part's own topology: vertices at the same place are one point (its seams and hard edges)
        let part = raw.weld(0.0);
        let Some(b) = part.bounds() else { continue };
        let c = b.center();
        let sq = (geom::math::floor(c.x / o.cell) as i64, geom::math::floor(c.z / o.cell) as i64);
        let mat = prim.material.filter(|&m| m < doc.materials.len()).unwrap_or(usize::MAX);
        by.entry((mat, sq.0, sq.1)).or_default().push(part);
        st.parts += 1;
    }
    let mut out = Vec::with_capacity(by.len());
    for ((mat, sx, sz), parts) in by {
        let refs: Vec<&Mesh> = parts.iter().collect();
        let Ok(merged) = Mesh::merge(&refs) else { continue };
        let Some(b) = merged.bounds() else { continue };
        let centre = b.center();
        let mesh = merged.translated(centre * -1.0);
        st.triangles += mesh.triangle_count();
        let mut levels: Vec<Level> = Vec::new();
        if o.lod {
            let radius = mesh.positions.iter().map(|p| p.length()).fold(0.0, f64::max);
            let parts = pieces_of(&mesh);
            let mut before = mesh.triangle_count();
            for &e in &LEVEL_ERRORS {
                let Some((level, err)) = level_of(&parts, e, before, None) else { continue };
                // (a level that dropped everything is off by the whole mesh, its diameter)
                let empty = level.triangle_count() == 0;
                let err = if empty { 2.0 * radius } else { err };
                let below = 2.0 * o.pixel * radius / (err * o.height);
                let n = level.triangle_count();
                if !push_level(&mut levels, Level { mesh: level, error: err, below }) {
                    continue;
                }
                before = n;
                if empty {
                    break;
                }
            }
        }
        for (k, l) in levels.iter().enumerate() {
            if st.level_triangles.len() <= k {
                st.level_triangles.push(0);
                st.level_groups.push(0);
                st.level_error.push(0.0);
            }
            st.level_triangles[k] += l.mesh.triangle_count();
            st.level_groups[k] += 1;
            st.level_error[k] = st.level_error[k].max(l.error);
        }
        let _ = (sx, sz);
        out.push(Group { material: (mat != usize::MAX).then_some(mat), centre, mesh, levels });
    }
    st.groups = out.len();
    st.ms = (plat::time_us() - t0) as f64 / 1000.0;
    (out, st)
}

/// a mesh of geom into render3d (positions, normals, uv in f32)
fn add(r: &mut Renderer, m: &Mesh) -> Result<Option<render3d::MeshId>, String> {
    if m.triangle_count() == 0 {
        return Ok(None);
    }
    let (p, n, u) = (m.positions_f32(), m.normals_f32(), m.uvs_f32());
    r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &u, indices: &m.indices }).map(Some).map_err(|e| format!("add_mesh: {e}"))
}

/// the groups into a renderer and its scene (see the module header) -> instances added
pub fn upload(r: &mut Renderer, s: &mut Scene, imported: &render3d::gltf::Imported, groups: &[Group]) -> Result<usize, String> {
    let n = upload_keep(r, s, imported, groups)?;
    // the document's own meshes are not drawn: their room goes back
    for per in &imported.meshes {
        for &m in per {
            let _ = r.remove_mesh(m);
        }
    }
    Ok(n)
}

/// the same, the document's own meshes kept (another scene of the renderer may draw them: vergleich.rs)
pub fn upload_keep(r: &mut Renderer, s: &mut Scene, imported: &render3d::gltf::Imported, groups: &[Group]) -> Result<usize, String> {
    let mut n = 0;
    for g in groups {
        let material = match g.material {
            Some(m) => imported.materials[m],
            None => match imported.default_material {
                Some(d) => d,
                None => continue,
            },
        };
        let Some(base) = add(r, &g.mesh)? else { continue };
        if !g.levels.is_empty() {
            let mut lods = Vec::with_capacity(g.levels.len());
            for l in &g.levels {
                lods.push(Lod { mesh: add(r, &l.mesh)?, below: l.below as f32 });
            }
            chain_ok(&g.levels).map_err(|e| format!("die Stufen der Gruppe bei {:.2} {:.2} {:.2}: {e}", g.centre.x, g.centre.y, g.centre.z))?;
            r.set_lods(base, &lods).map_err(|e| format!("set_lods: {e}"))?;
        }
        s.add(Instance { mesh: base, material, transform: Transform::at([g.centre.x, g.centre.y, g.centre.z]) }).map_err(|e| format!("Scene::add: {e}"))?;
        n += 1;
    }
    Ok(n)
}

/// the stats as a line for the console
pub fn line(st: &Stats) -> String {
    let mut s = format!("{} Teile in {} Gruppen, {} Dreiecke; Stufen:", st.parts, st.groups, st.triangles);
    for (k, t) in st.level_triangles.iter().enumerate() {
        // (the largest error of a level over the groups, metres; a level of nothing is off by its group's diameter)
        s.push_str(&format!(" {} ({} Gruppen, {} Dreiecke, Fehler bis {:.3} m)", k + 1, st.level_groups[k], t, st.level_error[k]));
    }
    s.push_str(&format!("; {:.1} s", st.ms / 1000.0));
    s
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

/// (GAME2 wave 4b) levels of detail for every mesh of a document as render3d::gltf::upload put it up (each primitive in its own
/// frame, so the instances that share a mesh share its levels): levels_of, uploaded and set on the mesh (copy: on a copy of
/// it, in the returned table meshes[mesh][primitive], so that another scene of the renderer keeps the meshes without
/// levels) -> what it made
pub fn part_levels(r: &mut Renderer, doc: &gltf::Document, imported: &render3d::gltf::Imported, o: &Opts, copy: bool) -> Result<(Stats, Vec<Vec<render3d::MeshId>>), String> {
    let mut table = imported.meshes.clone();
    let t0 = plat::time_us();
    let mut st = Stats::default();
    for (mi, m) in doc.meshes.iter().enumerate() {
        for (pi, prim) in m.primitives.iter().enumerate() {
            let Some(&id0) = imported.meshes.get(mi).and_then(|v| v.get(pi)) else { continue };
            if prim.positions.is_empty() || prim.indices.len() < 3 {
                continue;
            }
            let n = prim.positions.len();
            let raw = Mesh {
                positions: prim.positions.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
                normals: prim.normals.iter().map(|q| Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64)).collect(),
                uvs: prim.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect(),
                points: (0..n as u32).collect(),
                indices: prim.indices.clone(),
            };
            if raw.validate().is_err() {
                continue;
            }
            let part = raw.weld(0.0);
            let Some(info) = r.mesh_info(id0) else { continue };
            let id = if copy {
                let c = r.add_mesh(&MeshData { positions: &prim.positions, normals: &prim.normals, uvs: &prim.uvs, indices: &prim.indices }).map_err(|e| format!("add_mesh: {e}"))?;
                table[mi][pi] = c;
                c
            } else {
                id0
            };
            st.parts += 1;
            st.triangles += part.triangle_count();
            let levels = levels_of(&part, info.radius, o, 1.5, None);
            let mut lods = Vec::with_capacity(levels.len());
            for (k, l) in levels.iter().enumerate() {
                if st.level_triangles.len() <= k {
                    st.level_triangles.push(0);
                    st.level_groups.push(0);
                    st.level_error.push(0.0);
                }
                st.level_triangles[k] += l.mesh.triangle_count();
                st.level_groups[k] += 1;
                if l.mesh.triangle_count() > 0 {
                    st.level_error[k] = st.level_error[k].max(l.error);
                }
                lods.push(Lod { mesh: add(r, &l.mesh)?, below: l.below as f32 });
            }
            r.set_lods(id, &lods).map_err(|e| format!("set_lods: {e}"))?;
        }
    }
    st.groups = st.parts;
    st.ms = (plat::time_us() - t0) as f64 / 1000.0;
    Ok((st, table))
}
