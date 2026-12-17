// selftest_stufen -- (follow-up of wave 4b) the group stufen of modeltool's checks: levels of detail as modeltool --szene
// (gruppen::groups), --zellen --stufen and --park (gruppen::levels_of, levels_above) make them.  push_level keeps the
// thresholds of a chain at least 5 % apart (two thresholds that differed only in their last bits were one in f32: town 2's
// cell -3,-1 stopped --szene with "set_lods: ... falling"); every group of the market quarter and of that cell, and every
// part's chain of the market, has a chain Renderer::set_lods takes (gruppen::chain_ok).  Not in the browser (simplify on
// documents of a million triangles; the cell's script read from the disk).
//
// ((GAME2 before wave 5, S32) verlust: no level loses a surface beyond the error it claims.  The bark of the pear tree (its twigs'
// ends went back up to 20 cm where the level claimed 2.5); the plinths of the town's houses as haus.jfs makes them
// (a box round the house with a bevel of 15 mm, the doors cut out), alone and as a merged square of a cell holds them (several
// houses, steps, small stones far from the rest): each level measured against the mesh without the pieces it left out, the
// plinths' fronts probed on a grid of 5 cm; small pieces dropped whole are not a loss at their distance from the rest; a closed
// box stays as it is.  vorn: no level changes which of two surfaces is in front: a house's side with its plinth in the plane of
// the wall (haus.jfs where a neighbour stands: the plinth that vanished 26 m away on the walk) and bevelled beams 8 mm before
// the plaster, turned as the town's houses are so that positions round, baked as a cell (cellbake::cell_lods) and read back:
// in every pair of levels the plinth is seen before the wall and the beams before the plaster)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::{Mesh, Vec3};

use crate::gruppen::{Level, Opts, chain_ok, groups, levels_of, push_level};
use crate::selftest::Ctx;

fn level(tris: usize, below: f64) -> Level {
    // (a mesh of `tris` triangles: their number is all push_level looks at)
    let mut m = Mesh::new();
    for k in 0..tris {
        let x = k as f64;
        let n = m.positions.len() as u32;
        for p in [Vec3::new(x, 0.0, 0.0), Vec3::new(x + 1.0, 0.0, 0.0), Vec3::new(x, 1.0, 0.0)] {
            m.positions.push(p);
            m.normals.push(Vec3::new(0.0, 0.0, 1.0));
            m.uvs.push([0.0, 0.0]);
            m.points.push(m.points.len() as u32);
        }
        m.indices.extend_from_slice(&[n, n + 1, n + 2]);
    }
    Level { mesh: m, error: 0.0, below }
}

/// the chains of a document: every group's (and with parts every primitive's levels_of) taken by set_lods
fn check_doc(c: &mut Ctx, was: &str, doc: &gltf::Document, parts: bool) {
    let o = Opts::default();
    let (gs, st) = groups(doc, &o);
    let bad: Vec<String> =
        gs.iter().filter_map(|g| chain_ok(&g.levels).err().map(|e| format!("{:.1} {:.1} {:.1}: {e}", g.centre.x, g.centre.y, g.centre.z))).collect();
    c.check(bad.is_empty() && st.groups > 0 && st.level_groups.first().is_some_and(|n| *n > 0),
            || format!("{was}: {} von {} Gruppen mit Stufen, die set_lods nicht nimmt: {:?}", bad.len(), st.groups, &bad[..bad.len().min(3)]));
    crate::out(&format!("  {was}: {}\n", crate::gruppen::line(&st)));
    if !parts {
        return;
    }
    let (mut n, mut bad) = (0usize, Vec::new());
    for (mi, m) in doc.meshes.iter().enumerate() {
        for (pi, p) in m.primitives.iter().enumerate() {
            if p.indices.len() < 3 * 64 {
                continue;
            }
            let nv = p.positions.len();
            let raw = Mesh {
                positions: p.positions.iter().map(|q| Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64)).collect(),
                normals: p.normals.iter().map(|q| Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64)).collect(),
                uvs: p.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect(),
                points: (0..nv as u32).collect(),
                indices: p.indices.clone(),
            };
            if raw.validate().is_err() {
                continue;
            }
            let g = raw.weld(0.0);
            let Some(b) = g.bounds() else { continue };
            let ctr = b.center();
            let radius = g.positions.iter().map(|q| (*q - ctr).length()).fold(0.0, f64::max);
            n += 1;
            if let Err(e) = chain_ok(&levels_of(&g, radius, &o, 1.5, None)) {
                bad.push(format!("mesh {mi} primitive {pi}: {e}"));
            }
        }
    }
    c.check(bad.is_empty() && n > 0, || format!("{was}: {} von {n} Teilen mit Stufen, die set_lods nicht nimmt: {:?}", bad.len(), &bad[..bad.len().min(3)]));
}

/// a scene of one house's plinth (haus.jfs: "der Sockel"), w x d metres, sh high, 4 cm before the walls, doors cut out of its
/// front
fn plinth(w: f64, d: f64, sh: f64, doors: &[[f64; 2]]) -> Result<Mesh, String> {
    let mut src = format!("let t = [geom.box({}, {sh}, {}).move({}, 0, {}).bevel(0.015, 1)]\n", w + 0.08, d + 0.08, w / 2.0, -d / 2.0);
    for x in doors {
        src.push_str(&format!("t.push(geom.box({}, 2.1, 1.0).move({}, 0.2, 0))\n", x[1] - x[0], (x[0] + x[1]) / 2.0));
    }
    src.push_str("model.add(geom.difference(t).uv(1), \"stein\", \"sockel\")\n");
    let mut none = |p: &str| Err(format!("kein Modul {p}"));
    let doc = crate::cellbake::script_doc("sockel.jfs", &src, &[], &mut none, 16)?;
    let prim = doc.meshes.first().and_then(|m| m.primitives.first()).ok_or("kein Mesh")?;
    let m = Mesh {
        positions: prim.positions.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
        normals: prim.normals.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
        uvs: if prim.uvs.is_empty() { prim.positions.iter().map(|_| [0.0; 2]).collect() } else { prim.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect() },
        points: (0..prim.positions.len() as u32).collect(),
        indices: prim.indices.clone(),
    };
    m.validate().map_err(|e| format!("{e:?}"))?;
    Ok(m.weld(0.0))
}

/// every level of `m` (levels_of) against it: what it lost (without the pieces it left out), its error, and the distance of
/// a grid of points on the front of `fronts` ([x0, x1, y1] at z, from 2 cm up: above its lower bevel) from it -> what is wrong
fn losses(m: &Mesh, fronts: &[[f64; 4]]) -> Vec<String> {
    let mut bad = Vec::new();
    let Some(b) = m.bounds() else { return bad };
    let ctr = b.center();
    let radius = m.positions.iter().map(|q| (*q - ctr).length()).fold(0.0, f64::max);
    let levels = levels_of(m, radius, &Opts::default(), 1.5, None);
    if levels.len() < 2 {
        bad.push(format!("nur {} Stufen", levels.len()));
    }
    for (k, l) in levels.iter().enumerate() {
        if l.mesh.triangle_count() == 0 {
            continue;
        }
        let x = crate::stufenmass::messen(m, &l.mesh, 1e-9);
        if x.zurueck > l.error * 1.000001 || x.hin > l.error * 1.000001 || x.stueck > l.error * 1.000001 {
            bad.push(format!("Stufe {} ({} Dreiecke, Fehler {:.3} m): {:.3} m bewegt, {:.3} m verloren, {:.3} m großes Stück weg", k + 1, l.mesh.triangle_count(), l.error, x.hin, x.zurueck, x.stueck));
        }
        // the front as a viewer sees it: every point of it has the level's surface within the error
        let mut worst = (0.0f64, [0.0; 3]);
        for f in fronts {
            let (nx, ny) = (((f[1] - f[0]) / 0.05) as usize, (f[2] / 0.05) as usize);
            let pts: Vec<Vec3> = (0..=nx).flat_map(|i| (0..=ny).map(move |j| Vec3::new(f[0] + (f[1] - f[0]) * i as f64 / nx as f64, 0.02 + (f[2] - 0.02) * j as f64 / ny as f64, f[3]))).collect();
            for (q, p) in l.mesh.closest_points(&pts).iter().zip(&pts) {
                if q.2 > worst.0 {
                    worst = (q.2, [p.x, p.y, p.z]);
                }
            }
        }
        // (3 mm: the front's points themselves lie up to a bevel's corner from the mesh)
        if worst.0 > l.error + 0.003 {
            bad.push(format!("Stufe {} (Fehler {:.3} m): die Vorderseite fehlt bei {:.2} {:.2} {:.2}, {:.3} m bis zur nächsten Fläche", k + 1, l.error, worst.1[0], worst.1[1], worst.1[2], worst.0));
        }
    }
    bad
}

/// ((GAME2 before wave 5, S32) see the header)
fn verlust(c: &mut Ctx) {
    // the bark of the pear tree (the plants are built in), its trunk and every branch down to the twigs' ends
    let mut bark = None;
    if let Some(&(name, src)) = crate::pflanzen::MODELLE.iter().find(|m| m.0.ends_with("birne.jfs")) {
        let mut loader = crate::pflanzen::loader;
        if let Ok(doc) = crate::cellbake::script_doc(name, src, &[], &mut loader, 16) {
            let of = |m: &gltf::Primitive| m.material.and_then(|k| doc.materials.get(k)).is_some_and(|m| m.name.starts_with("rinde"));
            bark = doc.meshes.iter().flat_map(|m| &m.primitives).find(|p| of(p)).map(|p| game::cellfile::CellMesh { positions: p.positions.clone(), normals: p.normals.clone(), uvs: p.uvs.clone(), indices: p.indices.clone() });
        }
    }
    match bark.as_ref().and_then(crate::stufenmass::cell_mesh) {
        Some(m) => {
            let bad = losses(&m, &[]);
            c.check(bad.is_empty(), || format!("die Rinde der Birne ({} Dreiecke): {}", m.triangle_count(), bad.join("; ")));
        }
        None => {
            c.check(false, || String::from("die Rinde der Birne"));
        }
    }
    let doors = [[1.2, 2.3], [6.0, 8.6]];
    let one = match plinth(11.3, 9.4, 0.47, &doors) {
        Ok(m) => m,
        Err(e) => {
            c.check(false, || format!("der Sockel: {e}"));
            return;
        }
    };
    let bad = losses(&one, &[[0.0, 1.2, 0.45, 0.04], [2.3, 6.0, 0.45, 0.04], [8.6, 11.3, 0.45, 0.04]]);
    c.check(bad.is_empty(), || format!("ein Sockel ({} Dreiecke): {}", one.triangle_count(), bad.join("; ")));
    // a merged square: three houses' plinths, steps before the doors, 40 stones of 6 cm far from them (they go whole)
    let mut parts: Vec<Mesh> = Vec::new();
    let mut fronts = Vec::new();
    let mut x0 = 0.0;
    for (w, d, sh, door) in [(8.2, 9.0, 0.35, [3.0, 4.1]), (11.3, 8.0, 0.52, [1.0, 2.1]), (6.4, 10.2, 0.41, [4.0, 5.1])] {
        match plinth(w, d, sh, &[door]) {
            Ok(m) => parts.push(m.translated(Vec3::new(x0, 0.0, 0.0))),
            Err(e) => {
                c.check(false, || format!("die Sockel: {e}"));
                return;
            }
        }
        fronts.push([x0, x0 + door[0], sh - 0.02, 0.04]);
        fronts.push([x0 + door[1], x0 + w, sh - 0.02, 0.04]);
        if let Ok(step) = geom::cuboid(1.3, 0.16, 0.6) {
            parts.push(step.translated(Vec3::new(x0 + 0.5 * (door[0] + door[1]), 0.08, 0.3)).weld(0.0));
        }
        x0 += w;
    }
    for k in 0..40 {
        if let Ok(stone) = geom::cuboid(0.03, 0.03, 0.03) {
            parts.push(stone.translated(Vec3::new(0.6 * k as f64, 0.02, 9.0 + (k % 5) as f64)).weld(0.0));
        }
    }
    let refs: Vec<&Mesh> = parts.iter().collect();
    let Ok(all) = Mesh::merge(&refs) else {
        c.check(false, || String::from("Mesh::merge der Sockel"));
        return;
    };
    let bad = losses(&all, &fronts);
    c.check(bad.is_empty(), || format!("drei Sockel, Stufen und Steine ({} Dreiecke): {}", all.triangle_count(), bad.join("; ")));
    // the stones are dropped whole, and that does not push the level's threshold out to their distance from the houses
    let b = all.bounds().map_or(Vec3::ZERO, |b| b.center());
    let radius = all.positions.iter().map(|q| (*q - b).length()).fold(0.0, f64::max);
    let levels = levels_of(&all, radius, &Opts::default(), 1.5, None);
    let without = levels.iter().find(|l| l.mesh.triangle_count() > 0 && l.mesh.positions.iter().all(|p| p.z < 5.0));
    c.check(without.is_some_and(|l| l.error < 0.2), || format!("die Steine (5 cm) fehlen in keiner Stufe mit einem Fehler unter 20 cm: {:?}", levels.iter().map(|l| (l.mesh.triangle_count(), l.error)).collect::<Vec<_>>()));
    // a closed box: nothing to take away, every level it might get keeps its eight corners (its error: what a level of that
    // coarseness may lose)
    if let Ok(q) = geom::cuboid(2.0, 1.0, 0.5) {
        let kasten = q.weld(0.0);
        let parts = crate::gruppen::pieces_of(&kasten);
        let l = crate::gruppen::level_of(&parts, 0.15, usize::MAX / 200, None);
        c.check(parts.len() == 1 && l.as_ref().is_some_and(|(m, e)| m.triangle_count() == 12 && *e == 2.5 * 0.15), || format!("ein Kasten: {} Stücke, {:?}", parts.len(), l.map(|(m, e)| (m.triangle_count(), e))));
    }
}

/// a mesh in a cell's frame: turned by `deg` about +y, set to `at`, in f32
fn in_cell(m: &Mesh, deg: f64, at: Vec3) -> game::cellfile::CellMesh {
    let m = m.rotated(geom::Axis::Y, deg).translated(at);
    game::cellfile::CellMesh { positions: m.positions_f32(), normals: m.normals_f32(), uvs: m.uvs_f32(), indices: m.indices.clone() }
}

/// the largest area (square metres) of `face` (a, b, c: a corner and two sides; n out of it) on which the mesh `own` is not seen
/// first from outside among `own` and `other`, over every pair of their levels, or `own` is missing there
fn verdeckt(own: &[Mesh], other: &[Mesh], a: Vec3, b: Vec3, c: Vec3, n: Vec3) -> (f64, usize, usize) {
    let tree = |m: &Mesh| crate::fitgeom::Mesh3::new((0..m.triangle_count()).map(|t| m.corners(t)).collect());
    let (own, other): (Vec<_>, Vec<_>) = (own.iter().map(tree).collect(), other.iter().map(tree).collect());
    let (nb, nc) = ((b.length() / 0.05) as usize, (c.length() / 0.05) as usize);
    let part = b.length() * c.length() / (nb * nc) as f64;
    let mut worst = (0.0, 0, 0);
    for (i, x) in own.iter().enumerate() {
        for (j, y) in other.iter().enumerate() {
            let mut area = 0.0;
            for u in 0..nb {
                for v in 0..nc {
                    let p = a + b * ((u as f64 + 0.5) / nb as f64) + c * ((v as f64 + 0.5) / nc as f64) + n * 0.5;
                    let hit = |m: &crate::fitgeom::Mesh3| m.ray_hit(p, n * -1.0, 1.0).map_or(f64::INFINITY, |h| h.0);
                    if hit(x) >= hit(y) {
                        area += part;
                    }
                }
            }
            if area > worst.0 {
                worst = (area, i, j);
            }
        }
    }
    worst
}

/// ((GAME2 before wave 5, S32) who is in front stays in front, in every level: see the header)
fn vorn(c: &mut Ctx) {
    use game::cellfile::{CellData, CellInstance};
    let (deg, at) = (-11.9, Vec3::new(83.21, 0.0, 47.9));
    let turn = |v: Vec3| {
        let m = Mesh { positions: alloc::vec![v], normals: alloc::vec![Vec3::Y], uvs: alloc::vec![[0.0; 2]], points: alloc::vec![0], indices: Vec::new() };
        m.rotated(geom::Axis::Y, deg).positions[0]
    };
    // the side wall of a house 9.4 m deep with windows, the plinth in its plane (x = 0), both as haus.jfs cuts them
    let src = "let w = [geom.box(11.3, 6.0, 9.4).move(5.65, 0, -4.7)]\nfor i in 0..3 { for k in 0..2 { w.push(geom.box(1.0, 1.4, 1.1).move(0, 0.9 + k * 2.7, -1.5 - i * 3.1)) } }\nmodel.add(geom.difference(w).uv(1), \"weiss\", \"wand\")\n\
               model.add(geom.difference([geom.box(11.3, 0.47, 9.48).move(5.65, 0, -4.7).bevel(0.015, 1), geom.box(1.1, 2.1, 1.0).move(3.0, 0.2, 0)]).uv(1), \"stein\", \"sockel\")\n\
               // the plaster of another wall (its front at z = 0), beams 14 cm wide 8 mm before it, bevelled by 1 cm\n\
               model.add(geom.box(6.0, 2.8, 0.2).move(40.0, 0, -0.1).uv(1), \"beton\", \"putz\")\n\
               for k in 0..7 { model.add(geom.box(0.14, 2.77, 0.15).move(37.1 + k * 0.97, 0.01, -0.067).bevel(0.01, 1).uv(1), \"holz\", \"balken ${k}\") }\n";
    let mut none = |p: &str| Err(format!("kein Modul {p}"));
    let doc = match crate::cellbake::script_doc("seite.jfs", src, &[], &mut none, 16) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("die Seite: {e}"));
            return;
        }
    };
    let mut meshes: Vec<Mesh> = Vec::new();
    for m in &doc.meshes {
        for p in &m.primitives {
            let g = game::cellfile::CellMesh { positions: p.positions.clone(), normals: p.normals.clone(), uvs: if p.uvs.len() == p.positions.len() { p.uvs.clone() } else { alloc::vec![[0.0; 2]; p.positions.len()] }, indices: p.indices.clone() };
            meshes.extend(crate::stufenmass::cell_mesh(&g));
        }
    }
    if meshes.len() != 10 {
        c.check(false, || format!("die Seite: {} Meshes", meshes.len()));
        return;
    }
    let beams = meshes.split_off(3);
    let refs: Vec<&Mesh> = beams.iter().collect();
    meshes.extend(Mesh::merge(&refs));
    let mut data = CellData::new(game::cells::CellId::new(0, 0), 128.0);
    for (k, m) in meshes.iter().enumerate() {
        data.meshes.push(in_cell(m, deg, at));
        data.instances.push(CellInstance { mesh: k as u32, material: k as u32, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
    }
    // what stands around the meshes, moved along with the faces that went apart, as made anew: the same rays hit
    let vorher = CellData { id: data.id, size: data.size, meshes: data.meshes.clone(), instances: data.instances.clone(), colliders: Vec::new() };
    let mut cell = CellData { id: data.id, size: data.size, meshes: data.meshes.clone(), instances: data.instances.clone(), colliders: Vec::new() };
    let mut u = alloc::sync::Arc::new(crate::umgebung::Umgebung::new(&cell));
    crate::umgebung::trennen(&mut cell, &u);
    if let Some(u) = alloc::sync::Arc::get_mut(&mut u) {
        u.nachziehen(&cell);
    }
    let neu = crate::umgebung::Umgebung::new(&cell);
    let alt = crate::umgebung::Umgebung::new(&vorher);
    let (mut same, mut moved, mut rays) = (true, 0, 0);
    let (o, n) = (turn(Vec3::new(0.0, 0.0, -9.35)) + at, turn(Vec3::new(-1.0, 0.0, 0.0)));
    for i in 0..60 {
        for j in 0..40 {
            let p = o + turn(Vec3::new(0.0, 0.011 + 0.0117 * j as f64, 0.153 * i as f64)) + n * 0.0025;
            // (1.5 mm deep: the plinth's face 2 mm before the wall, not the wall)
            let hit = |u: &crate::umgebung::Umgebung| u.trifft(p, n * -1.0, 0.0015, &|_| true);
            same &= hit(&u) == hit(&neu);
            moved += (hit(&neu) && !hit(&alt)) as usize;
            rays += 1;
        }
    }
    c.check(same && moved > rays / 2, || format!("die Umgebung nach dem Trennen: wie neu gebaut: {same}, {moved} von {rays} Strahlen treffen den Sockel vor der Wand"));
    let (file, _, getrennt) = crate::cellbake::cell_lods(&mut data);
    // (as the game reads it: the cell's file quantizes every mesh in its own box)
    let data = match CellData::decode(&data.encode_compact(&game::cellfile::CompactOptions::default())) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("die Zelle: {e}"));
            return;
        }
    };
    let Ok(lods) = game_render3d::cells::CellLods::decode(&file) else {
        c.check(false, || String::from("die Stufen der Zelle"));
        return;
    };
    let chain = |k: u32| -> Vec<Mesh> {
        let more = lods.meshes.iter().find(|m| m.0 == k).map(|m| m.1.iter().filter_map(|l| l.0).collect::<Vec<u32>>()).unwrap_or_default();
        core::iter::once(k).chain(more).filter_map(|i| data.meshes.get(i as usize).and_then(crate::stufenmass::cell_mesh)).collect()
    };
    let (wand, sockel, putz, balken) = (chain(0), chain(1), chain(2), chain(3));
    // (both sides and the bottom: the plinth reaches as far as the house)
    c.check(getrennt.paare == 3 && getrennt.gehoben == 3 && wand.len() > 1, || format!("die Ebenen zweier Materialien: {getrennt:?}, {} Stufen der Wand, {} des Sockels", wand.len() - 1, sockel.len() - 1));
    let a = turn(Vec3::new(0.0, 0.02, -9.3)) + at;
    let (area, i, j) = verdeckt(&sockel, &wand, a, turn(Vec3::new(0.0, 0.0, 9.2)), Vec3::new(0.0, 0.42, 0.0), turn(Vec3::new(-1.0, 0.0, 0.0)));
    c.check(area < 0.02, || format!("der Sockel in der Ebene der Wand: Stufe {i} von ihm, Stufe {j} der Wand: {area:.2} m² von 3.86 hinter ihr"));
    let mut worst = (0.0, 0, 0);
    for k in 0..7 {
        let a = turn(Vec3::new(37.045 + k as f64 * 0.97, 0.05, 0.008)) + at;
        let x = verdeckt(&balken, &putz, a, turn(Vec3::new(0.11, 0.0, 0.0)), Vec3::new(0.0, 2.7, 0.0), turn(Vec3::Z));
        if x.0 > worst.0 {
            worst = x;
        }
    }
    c.check(worst.0 < 0.02, || format!("ein Balken vor dem Putz: Stufe {} von ihm, Stufe {} des Putzes: {:.2} m² von 0.30 hinter ihm", worst.1, worst.2, worst.0));
    // once apart, nothing is left to part
    let mut again = CellData { id: data.id, size: data.size, meshes: data.meshes.clone(), instances: data.instances.clone(), colliders: Vec::new() };
    let u = alloc::sync::Arc::new(crate::umgebung::Umgebung::new(&again));
    let g = crate::umgebung::trennen(&mut again, &u);
    c.check(g.paare == 0, || format!("noch einmal: {g:?}"));
}

pub fn stufen(c: &mut Ctx) {
    verlust(c);
    vorn(c);
    // push_level: a threshold not 5 % below the last replaces it when it has fewer triangles (the lower threshold), else
    // stays out; the case of the cell -3,-1
    let mut l = Vec::new();
    push_level(&mut l, level(138, 0.6746943238985105));
    push_level(&mut l, level(110, 0.6746943238985076));
    push_level(&mut l, level(84, 0.22891652624566242));
    c.check(l.len() == 2 && l[0].mesh.triangle_count() == 110 && l[0].below == 0.6746943238985076 && chain_ok(&l).is_ok(),
            || format!("push_level: {:?}", l.iter().map(|x| (x.mesh.triangle_count(), x.below)).collect::<Vec<_>>()));
    let mut l = Vec::new();
    push_level(&mut l, level(50, 0.5));
    let taken = push_level(&mut l, level(60, 0.49));
    c.check(!taken && l.len() == 1 && l[0].mesh.triangle_count() == 50, || String::from("push_level: a level with more triangles at the same threshold"));
    c.check(chain_ok(&[level(10, 0.5), level(5, 0.5)]).is_err() && chain_ok(&[level(10, 0.5), level(5, f64::NAN)]).is_err() && chain_ok(&[level(10, 0.5), level(5, 0.25)]).is_ok(),
            || String::from("chain_ok: equal thresholds, NaN, a good chain"));
    // the market quarter (built in)
    let (name, src) = crate::stadt::SCENE;
    let mut loader = crate::stadt::loader;
    match crate::cellbake::script_doc(name, src, &[], &mut loader, 16) {
        Ok(doc) => check_doc(c, "markt.jfs", &doc, !c.quick),
        Err(e) => {
            c.check(false, || format!("markt.jfs: {e}"));
        }
    }
    if c.quick {
        return;
    }
    // town 2's cell -3,-1 (stadt.jfs from the disk, its modules built in)
    let file = "apps/game2/content/stadt/stadt.jfs";
    let Some(src) = plat::read_file(file).and_then(|b| String::from_utf8(b).ok()) else {
        c.check(false, || format!("kann {file} nicht lesen (aus dem Ordner des Repositorys starten)"));
        return;
    };
    let params = [(String::from("i0"), String::from("-3")), (String::from("k0"), String::from("-1"))];
    match crate::cellbake::script_doc(file, &src, &params, &mut loader, 16) {
        Ok(doc) => check_doc(c, "stadt.jfs Zelle -3,-1", &doc, false),
        Err(e) => {
            c.check(false, || format!("stadt.jfs -3,-1: {e}"));
        }
    }
}
