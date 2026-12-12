// stufenmass -- (GAME2 before wave 5, S32) modeltool --zellen WELT --stufen-messen: every level of detail of a baked world
// measured against its mesh in both directions, where the game first shows it
//
//   modeltool --zellen WELT --stufen-messen [--nur-zellen X0,Z0,X1,Z1] [--ort X,Z,R] [--schlimmste N] [--grenze P]
//        reads the cells' files and their levels (cells/X_Z.lod) and measures per level
//          hin      how far the level's surface lies from the mesh's (what it moved)
//          zurück   how far the mesh's surface lies from the level's (what it lost), without the pieces the level left out
//                   whole
//          Stück    the largest piece left out whole (the diagonal of its box)
//        in metres and in pixels of an image 1080 rows high, seen from where the level shows first: the mesh's nearest point
//        at the distance its threshold gives; and the area of the mesh's faces the level lies more than RELIEF behind or
//        before (a surface near behind them may then show in their place: umgebung.rs).  --ort: only the meshes whose sphere
//        reaches into the circle of R metres about (X, Z) in the world; --material NAME: only that material's.  The N worst
//        levels (20) and how many lie above 1, 2, 4 and 8 pixels; --grenze P: exit 3 when a level moves, loses or leaves out
//        more than P pixels.
//   modeltool --zellen WELT --stufen-neu OUT [--nur-zellen X0,Z0,X1,Z1]
//        the levels of the cells made again from their meshes into another folder: a change in making them shows without
//        running the scripts and encoding the textures (these, and the cells' collision as read, stay the first world's)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::cellfile::{CellData, CellMesh, Pack, cell_path};
use game_render3d::cells::CellLods;
use geom::simplify::deviation;
use geom::{Mesh, Vec3};

use crate::out;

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

/// a level against its mesh (metres)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mass {
    /// the level's surface from the mesh's
    pub hin: f64,
    /// the mesh's surface from the level's, the pieces left out whole not counted
    pub zurueck: f64,
    /// where (in the mesh's frame)
    pub wo: [f64; 3],
    /// the largest piece left out whole, how many of them
    pub stueck: f64,
    pub stuecke: usize,
    /// how far the level's surface lies behind the mesh's at most (against the mesh's normal), and the area of the mesh's
    /// faces it lies more than RELIEF behind (square metres)
    pub dahinter: f64,
    pub flaeche: f64,
    /// the same before it (along the mesh's normal)
    pub davor: f64,
    pub vorn: f64,
}

/// what lies before a wall lies this far before it at least (metres): a surface that steps back by more may go behind what it
/// covers, over its whole area, however small the step is in pixels
pub const RELIEF: f64 = 0.01;

/// the points a mesh's faces are looked at, 0.2 m apart -> (point, the triangle's normal, the area it stands for)
fn proben(m: &Mesh) -> Vec<(Vec3, Vec3, f64)> {
    let mut out = Vec::new();
    for t in 0..m.triangle_count() {
        let c = m.corners(t);
        if let Some(n) = (c[1] - c[0]).cross(c[2] - c[0]).try_normalize() {
            crate::umgebung::proben(&c, 0.2, &mut |p, area| out.push((p, n, area)));
        }
    }
    out
}

/// `level` measured against `mesh`: a piece of the mesh none of whose points is one of the level's (within `same` metres: the
/// cells' files quantize each mesh in its own box) is one the level left out
pub fn messen(mesh: &Mesh, level: &Mesh, same: f64) -> Mass {
    let mut out = Mass { hin: deviation(level, mesh), ..Mass::default() };
    let pieces = geom::simplify::pieces(mesh);
    let points = crate::gruppen::Nearest::new(&level.positions, same);
    let mut keep = Mesh { indices: Vec::new(), ..mesh.clone() };
    for p in &pieces {
        let there = p.triangles.iter().any(|&t| mesh.corners(t as usize).iter().any(|&c| points.has(c)));
        if there {
            for &t in &p.triangles {
                keep.indices.extend_from_slice(&mesh.triangle(t as usize));
            }
        } else {
            out.stuecke += 1;
            out.stueck = out.stueck.max(p.size());
        }
    }
    // (deviation's points, with the place of the worst)
    let mut ecken = Vec::new();
    for t in 0..keep.triangle_count() {
        let [a, b, c] = keep.corners(t);
        ecken.extend_from_slice(&[a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5, (a + b + c) / 3.0]);
    }
    for (q, p) in level.closest_points(&ecken).iter().zip(&ecken) {
        if q.2 > out.zurueck {
            (out.zurueck, out.wo) = (q.2, [p.x, p.y, p.z]);
        }
    }
    let p = proben(&keep);
    let pts: Vec<Vec3> = p.iter().map(|x| x.0).collect();
    for (q, (at, n, area)) in level.closest_points(&pts).iter().zip(&p) {
        let back = (*at - q.0).dot(*n);
        out.dahinter = out.dahinter.max(back);
        if back > RELIEF {
            out.flaeche += area;
        }
        out.davor = out.davor.max(-back);
        if back < -RELIEF {
            out.vorn += area;
        }
    }
    out
}

struct Zeile {
    zelle: (i32, i32),
    material: String,
    mitte: [f64; 3],
    radius: f64,
    stufe: usize,
    dreiecke: (usize, usize),
    ab: f64,
    m: Mass,
    /// pixels: hin, zurück, the largest piece; square pixels that stepped back
    px: [f64; 5],
}

impl Zeile {
    /// what the level moved, lost, left out (pixels)
    fn fehler(&self) -> f64 {
        self.px[0].max(self.px[1]).max(self.px[2])
    }

    /// the order of the list: that, or the side of the area that stepped back or came forward
    fn schlimm(&self) -> f64 {
        self.fehler().max(geom::math::sqrt(self.px[3] + self.px[4]))
    }
}

/// (S32) the levels of a baked world made again from its cells' meshes into another folder (--stufen-neu OUT, see the header)
pub fn neu(dir: &str, ziel: &str, args: &[String]) -> i32 {
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).map(|s| s.as_str());
    let only = arg("--nur-zellen").map(|t| t.split(',').filter_map(|x| x.trim().parse::<i32>().ok()).collect::<Vec<i32>>()).filter(|v| v.len() == 4);
    let Some(Ok(mut pack)) = plat::read_file(&format!("{dir}/world.pack")).map(|b| Pack::decode(&b)) else {
        out(&format!("modeltool: kann {dir}/world.pack nicht lesen\n"));
        return 2;
    };
    let want = |c: &game::cellfile::PackCell| only.as_ref().is_none_or(|v| c.id.x >= v[0] && c.id.z >= v[1] && c.id.x <= v[2] && c.id.z <= v[3]);
    pack.cells.retain(want);
    for c in &mut pack.cells {
        let Some(Ok(mut cell)) = plat::read_file(&format!("{dir}/{}", cell_path(c.id))).map(|b| CellData::decode(&b)) else {
            out(&format!("modeltool: kann {dir}/{} nicht lesen\n", cell_path(c.id)));
            return 2;
        };
        let n = cell.instances.iter().map(|i| i.mesh as usize + 1).max().unwrap_or(0);
        cell.meshes.truncate(n);
        let t0 = plat::time_us();
        let (file, per, g) = crate::cellbake::cell_lods(&mut cell);
        let bytes = cell.encode_compact(&game::cellfile::CompactOptions::default());
        out(&format!("Zelle {},{}: Stufen {per:?} in {:.1} s; {} Paare in einer Ebene ({:.1} mÂ²), {} FlÃ¤chen davor; {:.2} MB\n", c.id.x, c.id.z, (plat::time_us() - t0) as f64 / 1e6, g.paare, g.flaeche, g.gehoben,
            bytes.len() as f64 / 1e6));
        c.bytes = bytes.len() as u64;
        c.counts = cell.counts();
        if !(plat::write_file(&format!("{ziel}/{}", cell_path(c.id)), &bytes) && plat::write_file(&format!("{ziel}/{}", CellLods::path(c.id)), &file)) {
            out(&format!("modeltool: kann nicht nach {ziel} schreiben\n"));
            return 2;
        }
    }
    if plat::write_file(&format!("{ziel}/world.pack"), &pack.encode()) { 0 } else { 2 }
}

/// modeltool --zellen WELT --stufen-messen: 0, 2 usage or a file not read, 3 above --grenze
pub fn run(dir: &str, args: &[String]) -> i32 {
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).map(|s| s.as_str());
    let numbers = |n: &str| arg(n).map(|t| t.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect::<Vec<f64>>());
    let dir = dir.trim_end_matches(['/', '\\']);
    let Some(Ok(pack)) = plat::read_file(&format!("{dir}/world.pack")).map(|b| Pack::decode(&b)) else {
        out(&format!("modeltool: kann {dir}/world.pack nicht lesen\n"));
        return 2;
    };
    let only = numbers("--nur-zellen").filter(|v| v.len() == 4);
    let ort = numbers("--ort").filter(|v| v.len() == 3);
    let material = arg("--material");
    let n = arg("--schlimmste").and_then(|v| v.parse::<usize>().ok()).unwrap_or(20);
    let grenze = arg("--grenze").and_then(|v| v.parse::<f64>().ok());
    let fy = crate::cellbake::LEVEL_FY;
    let mut rows: Vec<Zeile> = Vec::new();
    let (mut meshes, mut chains) = (0usize, 0usize);
    let (mut full, mut first, mut all) = (0u64, 0u64, 0u64);
    for c in &pack.cells {
        if only.as_ref().is_some_and(|v| (c.id.x as f64) < v[0] || (c.id.z as f64) < v[1] || (c.id.x as f64) > v[2] || (c.id.z as f64) > v[3]) {
            continue;
        }
        let Some(Ok(cell)) = plat::read_file(&format!("{dir}/{}", cell_path(c.id))).map(|b| CellData::decode(&b)) else {
            out(&format!("modeltool: kann {dir}/{} nicht lesen\n", cell_path(c.id)));
            return 2;
        };
        let Some(Ok(lods)) = plat::read_file(&format!("{dir}/{}", CellLods::path(c.id))).map(|b| CellLods::decode(&b)) else {
            out(&format!("  Zelle {},{}: keine Stufen\n", c.id.x, c.id.z));
            continue;
        };
        meshes += cell.instances.len();
        // (the meshes on every core, their rows in the meshes' order)
        let (cell, lods) = (Arc::new(cell), Arc::new(lods));
        let names: Vec<String> = pack.materials.iter().map(|m| m.name.clone()).collect();
        let (ort, material) = (ort.clone(), material.map(String::from));
        let per = crate::umgebung::auf_allen_kernen(lods.meshes.len(), move |i| {
            let (mi, levels) = &lods.meshes[i];
            let mut rows: Vec<Zeile> = Vec::new();
            let inst = cell.instances.iter().find(|i| i.mesh == *mi)?;
            let name = names.get(inst.material as usize).cloned().unwrap_or_default();
            if material.as_ref().is_some_and(|m| *m != name) {
                return None;
            }
            let mesh = cell.meshes.get(*mi as usize).and_then(cell_mesh)?;
            let k = mesh.bounds()?.center();
            let o = cell.origin();
            let radius = mesh.positions.iter().map(|p| (*p - k).length()).fold(0.0, f64::max);
            let mitte = [k.x + o[0] + inst.pos[0], k.y + o[1] + inst.pos[1], k.z + o[2] + inst.pos[2]];
            if let Some(v) = &ort {
                let (dx, dz) = (mitte[0] - v[0], mitte[2] - v[1]);
                if geom::math::sqrt(dx * dx + dz * dz) > v[2] + radius {
                    return None;
                }
            }
            for (s, (lm, below)) in levels.iter().enumerate() {
                let Some(level) = lm.and_then(|lm| cell.meshes.get(lm as usize)).and_then(cell_mesh) else { continue };
                // (the distance of its nearest point where it first shows; a pixel there)
                let ab = (radius * fy / *below as f64 - radius).max(1e-6);
                let pixel = 2.0 * ab / (fy * 1080.0);
                let m = messen(&mesh, &level, 0.002);
                rows.push(Zeile { zelle: (cell.id.x, cell.id.z), material: name.clone(), mitte, radius, stufe: s + 1, dreiecke: (mesh.triangle_count(), level.triangle_count()), ab, m,
                                  px: [m.hin / pixel, m.zurueck / pixel, m.stueck / pixel, m.flaeche / (pixel * pixel), m.vorn / (pixel * pixel)] });
            }
            Some((mesh.triangle_count() as u64, rows))
        });
        for (triangles, r) in per.into_iter().flatten() {
            chains += 1;
            full += triangles;
            first += r.iter().filter(|r| r.stufe == 1).map(|r| r.dreiecke.1 as u64).sum::<u64>();
            all += r.iter().map(|r| r.dreiecke.1 as u64).sum::<u64>();
            rows.extend(r);
        }
    }
    rows.sort_by(|a, b| b.schlimm().total_cmp(&a.schlimm()).then(a.zelle.cmp(&b.zelle)).then(a.stufe.cmp(&b.stufe)));
    out(&format!("{chains} Meshes mit Stufen von {meshes} Instanzen, {} Stufen; Dreiecke: ganz {full}, die erste Stufe {first}, alle Stufen {all}\n", rows.len()));
    for (name, k) in [("hin", 0usize), ("zurück", 1), ("Stück", 2)] {
        let over = |p: f64| rows.iter().filter(|r| r.px[k] > p).count();
        let worst = rows.iter().map(|r| r.px[k]).fold(0.0, f64::max);
        out(&format!("  {name:<7} über 1,05 / 2 / 4 / 8 Pixel: {} / {} / {} / {} Stufen, höchstens {worst:.1} Pixel\n", over(1.05), over(2.0), over(4.0), over(8.0)));
    }
    let over = |p: f64| rows.iter().filter(|r| r.px[3] > p).count();
    out(&format!("  Flächen, die mehr als {:.0} mm zurücktreten, über 10 / 50 / 200 / 1000 Pixel groß: {} / {} / {} / {} Stufen, höchstens {:.0} Pixel\n", RELIEF * 1000.0, over(10.0), over(50.0), over(200.0),
        over(1000.0), rows.iter().map(|r| r.px[3]).fold(0.0, f64::max)));
    for r in rows.iter().take(n) {
        out(&format!(
            "  {:>5.1} px  Zelle {:>2},{:>2} {:<22} bei {:>7.1} {:>5.1} {:>7.1} r {:>4.1}: Stufe {} ({} von {} Dreiecken) ab {:>6.1} m: hin {:.3} m ({:.1} px), zurück {:.3} m ({:.1} px, bei {:.2} {:.2} {:.2}), {} Stücke weg bis {:.3} m ({:.1} px), bis {:.3} m zurück, {:.2} m² ({:.0} px²), bis {:.3} m vor, {:.2} m² ({:.0} px²)\n",
            r.schlimm(), r.zelle.0, r.zelle.1, r.material, r.mitte[0], r.mitte[1], r.mitte[2], r.radius, r.stufe, r.dreiecke.1, r.dreiecke.0, r.ab, r.m.hin, r.px[0], r.m.zurueck, r.px[1], r.m.wo[0], r.m.wo[1], r.m.wo[2], r.m.stuecke,
            r.m.stueck, r.px[2], r.m.dahinter, r.m.flaeche, r.px[3], r.m.davor, r.m.vorn, r.px[4]
        ));
    }
    match grenze {
        Some(g) if rows.iter().any(|r| r.fehler() > g) => {
            out(&format!("FEHLER: {} Stufen über {g} Pixel\n", rows.iter().filter(|r| r.fehler() > g).count()));
            3
        }
        _ => 0,
    }
}
