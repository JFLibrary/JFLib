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

use geom::{Mesh, Vec3};
use render3d::{Instance, Lod, MeshData, Renderer, Scene, Transform};

pub use crate::stufenkern::{LEVEL_ERRORS, Level, Nearest, Opts, chain_ok, level_of, levels_above, levels_of, pieces_of, push_level};

// ((S33) stufenkern.rs has no renderer to ask)
const _: () = assert!(crate::stufenkern::LODS_MAX == render3d::LODS_MAX);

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
