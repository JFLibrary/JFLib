// verborgen -- (GAME2 foundation round, S35) what nobody can ever see of a near piece goes out of its mesh: the back of a beam on its wall,
// the underside of every tile, the boughs and lumps inside a tree's crown.  The scripts build whole closed bodies, as they should;
// a game that draws them 60 times a second pays for a good part of them for nothing, in the picture and once more in every cascade of
// the sun's shadow.
//
//   weglassen(&mut geo, ..)   triangles from which no ray comes 1.2 m far (rays in 28 directions from points 18 cm apart and from its
//                             rim, a few millimetres before them, none of which may lie inside a closed body) go, with the points only they
//                             used.  What stands in the way: everything that is not seen through (glass, leaves with holes) and does
//                             not move (a door's leaves the game turns: neither they nor what is behind them count as hidden)
//
// Nothing changes in the picture: a ray of light or sight from outside meets a face that is seen before one that is not.  A
// triangle over 0.4 m2 always stays (there are few, and a narrow part of one might be seen between two points).

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::geodatei::Geo;
use crate::strahl::{Baum, Dreieck, P, add, eins, kreuz, laenge, mal, punkt, richtungen, sub};
use crate::umgebung::auf_allen_kernen;

/// a face is seen when a ray from it comes this far (metres)
const WEIT: f32 = 1.2;
/// larger triangles stay (square metres)
const GROSS: f32 = 0.4;
/// points on a triangle this far apart, at most so many along a side
const ABSTAND: f32 = 0.18;
const PUNKTE: usize = 9;
/// the points of its rim lie this far inside
const RAND: f32 = 0.006;

/// whether a triangle is seen from the side its normal shows (`beide`: from either)
fn gesehen(t: &Dreieck, baum: &Baum, richt: &[P], beide: bool) -> bool {
    let (a, b, c) = (t[0], sub(t[1], t[0]), sub(t[2], t[0]));
    let q = kreuz(b, c);
    let n = eins(q);
    if n == [0.0; 3] {
        return false;
    }
    if 0.5 * laenge(q) > GROSS {
        return true;
    }
    let l = laenge(b).max(laenge(c)).max(laenge(sub(t[2], t[1])));
    let k = ((l / ABSTAND) as usize + 1).min(PUNKTE);
    let probe = |u: f32, v: f32, n: P| -> bool {
        let o = add(add(a, add(mal(b, u), mal(c, v))), mal(n, 0.003));
        // (a way that ends at the back of a face began inside a closed body: along a wall, in it)
        richt.iter().any(|&r| punkt(r, n) > 0.08 && (r[1] >= 0.0 || o[1] > 0.3) && !baum.verdeckt(o, r, WEIT) && baum.treffer(o, r, WEIT, 30.0, &|_| true).is_none_or(|h| !h.hinten))
    };
    // its rim: a few millimetres inside its corners and along its sides.  What stands out of something else does so there, often by
    // less than the points inside are apart: the underside of a chimney's cap, a fence's post above the boards
    let am_rand = |u: f32, v: f32| -> (f32, f32) {
        let (x, y) = (1.0 / 3.0 - u, 1.0 / 3.0 - v);
        let w = laenge(add(mal(b, x), mal(c, y)));
        let f = if w > 0.0 { (RAND / w).min(0.2) } else { 0.0 };
        (u + x * f, v + y * f)
    };
    let seite = |n: P| {
        [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0)].iter().any(|&(u, v)| {
            let (u, v) = am_rand(u, v);
            probe(u, v, n)
        }) || (0..k).any(|i| {
            let x = (i as f32 + 0.5) / k as f32;
            [(x, 0.0), (0.0, x), (x, 1.0 - x)].iter().any(|&(u, v)| {
                let (u, v) = am_rand(u, v);
                probe(u, v, n)
            })
        }) || (0..k).any(|i| (0..k - i).any(|j| probe((i as f32 + 1.0 / 3.0) / k as f32, (j as f32 + 1.0 / 3.0) / k as f32, n)))
    };
    seite(n) || (beide && seite(mal(n, -1.0)))
}

/// the triangles nobody sees out of every part (see the module header).  `durchsichtig`: per material, what does not stand in the way;
/// `beweglich`: parts the game moves -> triangles before, after
pub fn weglassen(geo: &mut Geo, durchsichtig: &[bool], beweglich: &dyn Fn(&[[f32; 3]]) -> bool) -> (usize, usize) {
    let vorher = geo.triangles();
    let fest: Vec<bool> = geo.parts.iter().map(|p| !beweglich(&p.positions)).collect();
    let dicht = |m: u32| !durchsichtig.get(m as usize).copied().unwrap_or(false);
    let ecken = |p: &crate::geodatei::GeoPart, t: &[u32]| -> Dreieck { [t[0], t[1], t[2]].map(|i| p.positions[i as usize]) };
    let mut d = Vec::new();
    for (p, _) in geo.parts.iter().zip(&fest).filter(|(p, f)| **f && dicht(p.material)) {
        d.extend(p.indices.chunks_exact(3).map(|t| ecken(p, t)));
    }
    let baum = Arc::new(Baum::neu(&d));
    drop(d);
    let richt = Arc::new(richtungen(28));
    // ---- lots of triangles, so that a tree's crown is not one thread's work
    const LOS: usize = 512;
    let parts = Arc::new(core::mem::take(&mut geo.parts));
    let mut lose: Vec<(u32, u32)> = Vec::new();
    for (k, p) in parts.iter().enumerate().filter(|(k, _)| fest[*k]) {
        lose.extend((0..(p.indices.len() / 3).div_ceil(LOS)).map(|l| (k as u32, l as u32)));
    }
    let lose = Arc::new(lose);
    let beide: Arc<Vec<bool>> = Arc::new(parts.iter().map(|p| !dicht(p.material)).collect());
    let bleibt = {
        let (parts, lose) = (parts.clone(), lose.clone());
        auf_allen_kernen(lose.len(), move |x| {
            let (k, l) = lose[x];
            let p = &parts[k as usize];
            p.indices.chunks_exact(3).skip(l as usize * LOS).take(LOS).map(|t| gesehen(&[t[0], t[1], t[2]].map(|i| p.positions[i as usize]), &baum, &richt, beide[k as usize])).collect::<Vec<bool>>()
        })
    };
    let mut parts = Arc::try_unwrap(parts).unwrap_or_else(|a| a.to_vec());
    let mut maske: Vec<Vec<bool>> = vec![Vec::new(); parts.len()];
    for ((k, _), b) in lose.iter().zip(bleibt) {
        maske[*k as usize].extend(b);
    }
    for (p, m) in parts.iter_mut().zip(maske) {
        if m.iter().all(|&x| x) {
            continue;
        }
        let mut neu = vec![u32::MAX; p.positions.len()];
        let (mut pos, mut nrm, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (t, _) in p.indices.chunks_exact(3).zip(&m).filter(|(_, m)| **m) {
            for &i in t {
                let i = i as usize;
                if neu[i] == u32::MAX {
                    neu[i] = pos.len() as u32;
                    pos.push(p.positions[i]);
                    nrm.push(p.normals[i]);
                    uv.push(p.uvs[i]);
                }
                idx.push(neu[i]);
            }
        }
        (p.positions, p.normals, p.uvs, p.indices) = (pos, nrm, uv, idx);
    }
    // (a part nothing is left of: a beam inside a wall; a plate that is only walked on never had anything here, its place counts)
    parts.retain(|p| !p.indices.is_empty() || crate::zellkern::only_collision(geo, p));
    geo.parts = parts;
    (vorher, geo.triangles())
}
