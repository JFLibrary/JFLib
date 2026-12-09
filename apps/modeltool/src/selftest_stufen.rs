// selftest_stufen -- (follow-up of wave 4b) the group stufen of modeltool's checks: levels of detail as modeltool --szene
// (gruppen::groups), --zellen --stufen and --park (gruppen::levels_of, levels_above) make them.  push_level keeps the
// thresholds of a chain at least 5 % apart (two thresholds that differed only in their last bits were one in f32: town 2's
// cell -3,-1 stopped --szene with "set_lods: ... falling"); every group of the market quarter and of that cell, and every
// part's chain of the market, has a chain Renderer::set_lods takes (gruppen::chain_ok).  Not in the browser (simplify on
// documents of a million triangles; the cell's script read from the disk).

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
            if let Err(e) = chain_ok(&levels_of(&g, radius, &o, 1.5)) {
                bad.push(format!("mesh {mi} primitive {pi}: {e}"));
            }
        }
    }
    c.check(bad.is_empty() && n > 0, || format!("{was}: {} von {n} Teilen mit Stufen, die set_lods nicht nimmt: {:?}", bad.len(), &bad[..bad.len().min(3)]));
}

pub fn stufen(c: &mut Ctx) {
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
