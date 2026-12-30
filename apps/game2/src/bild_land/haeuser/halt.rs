// bild_land/haeuser/halt -- what of a broken building's picture hangs on nothing any more: a lamp under a ceiling that is gone, a picture on a wall that fell, a
// gutter, a cornice, a windmill's sails.  The sheets say what stands (schnitt::geerdet); this looks at the meshes themselves, whatever drew them.
//
//   Anfang        how much of a Bauplatz was there before
//   absturz       takes out of what came since each piece that touches nothing which stands on the ground, where something near it is gone
//
// Pieces touch when they come into the same cell of a grid or into two that share a side.  It is in blocks of 8 x 8 x 8 cells, made where something is.

use alloc::vec::Vec;

use super::bruch::Lage as _;
use super::form::{Bauplatz, V};
use super::schnitt::{Blaetter, SCHALE, WEG};
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;
use landstrich::aufbau::Fuell;

pub struct Anfang(Vec<(Stoff, usize)>);

impl Anfang {
    pub fn von(bp: &Bauplatz) -> Anfang {
        Anfang(bp.teile.iter().map(|t| (t.0, t.1.3.len())).collect())
    }

    fn ab(&self, s: Stoff) -> usize {
        self.0.iter().find(|t| t.0 == s).map_or(0, |t| t.1)
    }
}

const B: i32 = 8;

struct Gitter {
    null: V,
    n: [i32; 3],
    /// each block's cells in `zellen` (0: none)
    block: Vec<u32>,
    zellen: Vec<[u32; (B * B * B) as usize]>,
}

impl Gitter {
    fn neu(lo: V, hi: V, je: f32) -> Gitter {
        let n = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / (je * B as f32)) as i32 + 2);
        Gitter { null: lo.map(|v| v - 0.5 * je), n, block: alloc::vec![0; (n[0] * n[1] * n[2]) as usize], zellen: alloc::vec![[0; (B * B * B) as usize]] }
    }

    fn in_block(z: [i32; 3]) -> usize {
        ((z[0] & 7) | (z[1] & 7) << 3 | (z[2] & 7) << 6) as usize
    }

    fn nr(&self, z: [i32; 3]) -> Option<usize> {
        let b = z.map(|v| v >> 3);
        (0..3).all(|k| b[k] >= 0 && b[k] < self.n[k]).then(|| (b[0] + self.n[0] * (b[1] + self.n[1] * b[2])) as usize)
    }

    fn an(&self, z: [i32; 3]) -> u32 {
        self.nr(z).map_or(0, |b| self.zellen[self.block[b] as usize][Gitter::in_block(z)])
    }

    /// what is in a cell already; else `was` is
    fn hinein(&mut self, z: [i32; 3], was: u32) -> u32 {
        let Some(b) = self.nr(z) else { return was };
        if self.block[b] == 0 {
            self.block[b] = self.zellen.len() as u32;
            self.zellen.push([0; (B * B * B) as usize]);
        }
        let k = &mut self.zellen[self.block[b] as usize][Gitter::in_block(z)];
        if *k == 0 {
            *k = was;
        }
        *k
    }
}

fn wurzel(v: &mut [u32], mut i: u32) -> u32 {
    while v[i as usize] != i {
        v[i as usize] = v[v[i as usize] as usize];
        i = v[i as usize];
    }
    i
}

fn eins(v: &mut [u32], a: u32, b: u32) {
    let (p, q) = (wurzel(v, a), wurzel(v, b));
    v[p.max(q) as usize] = p.min(q);
}

fn weite(a: V, b: V) -> f32 {
    landstrich::math::sqrt((0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum())
}

/// takes out what hangs on nothing; `je`: how wide a gap still holds (m).  The boxes of what it took
pub fn absturz(bp: &mut Bauplatz, seit: &Anfang, bl: &Blaetter, je: f32) -> Vec<(V, V)> {
    // ---- where something is gone, where only its outer layer is: a tile's box, how far about it things fall
    let mut fehlt: Vec<(V, V, f32)> = Vec::new();
    for b in &bl.v {
        let (x, y) = (bl.w.a.linien_x(&b.t), bl.w.a.linien_y(&b.t));
        for j in 0..b.t.nv() {
            for i in 0..b.t.nu() {
                let k = b.t.nr(i, j);
                if bl.w.a.fuell[k] != Fuell::Leer && (bl.w.stand[k] >= WEG || bl.w.stand[k] >= SCHALE && bl.w.a.fuell[k] == Fuell::Stoff) {
                    let (p, q) = (b.e.p(x[i], y[j], 0.0), b.e.p(x[i + 1], y[j + 1], 0.0));
                    fehlt.push(([0, 1, 2].map(|c| p[c].min(q[c])), [0, 1, 2].map(|c| p[c].max(q[c])), if bl.w.stand[k] >= WEG { 2.1 } else { 0.4 }));
                }
            }
        }
    }
    if fehlt.is_empty() || crate::flag("--schweben") {
        return Vec::new();
    }
    let teile: Vec<(usize, usize)> = bp.teile.iter().enumerate().map(|(n, t)| (n, seit.ab(t.0))).filter(|t| t.1 < bp.teile[t.0].1.3.len()).collect();
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for (n, ab) in &teile {
        let m: &Netz = &bp.teile[*n].1;
        for i in &m.3[*ab..] {
            let p = m.0[*i as usize];
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
            }
        }
    }
    if lo[0] > hi[0] {
        return Vec::new();
    }
    let uhr = crate::flag("--stoffliste").then(plat::time_us);
    // ---- each triangle into the cells it goes through
    let mut g = Gitter::neu(lo, hi, je);
    let hin = 1.0 / je;
    let mut eltern: Vec<u32> = alloc::vec![0];
    let mut kasten: Vec<(V, V)> = alloc::vec![([0.0; 3], [0.0; 3])];
    for (n, ab) in &teile {
        let m = &bp.teile[*n].1;
        for d in m.3[*ab..].chunks_exact(3) {
            let mut p = [d[0], d[1], d[2]].map(|i| m.0[i as usize]);
            let nr = eltern.len() as u32;
            eltern.push(nr);
            kasten.push(([0, 1, 2].map(|k| p[0][k].min(p[1][k]).min(p[2][k])), [0, 1, 2].map(|k| p[0][k].max(p[1][k]).max(p[2][k]))));
            // (from its shortest side to the corner across)
            let l = [weite(p[0], p[1]), weite(p[1], p[2]), weite(p[2], p[0])];
            let kurz = if l[0] <= l[1] && l[0] <= l[2] { 0 } else if l[1] <= l[2] { 1 } else { 2 };
            p.rotate_left(kurz);
            // (a strip narrower than a cell: one line through its middle.  All of it in cells)
            let (quer, lang) = (if l[kurz] < 0.5 * je { 0 } else { (l[kurz] / je) as usize + 1 }, (l[(kurz + 1) % 3].max(l[(kurz + 2) % 3]) / je) as usize + 1);
            let p = p.map(|p| [0, 1, 2].map(|k| (p[k] - g.null[k]) * hin));
            let mut vor = [i32::MIN; 3];
            for i in 0..=quer {
                let u = if quer == 0 { 0.5 } else { i as f32 / quer as f32 };
                let mut a = [0, 1, 2].map(|k| p[0][k] + (p[1][k] - p[0][k]) * u);
                let d = [0, 1, 2].map(|k| (p[2][k] - a[k]) / lang as f32);
                for _ in 0..=lang {
                    let z = [a[0] as i32, a[1] as i32, a[2] as i32];
                    a = [a[0] + d[0], a[1] + d[1], a[2] + d[2]];
                    if z == vor {
                        continue;
                    }
                    vor = z;
                    let da = g.hinein(z, nr);
                    if da != nr {
                        eins(&mut eltern, da, nr);
                    }
                }
            }
        }
    }
    let uhr1 = uhr.map(|_| plat::time_us());
    // ---- cells beside each other
    for b in 0..g.block.len() {
        if g.block[b] == 0 {
            continue;
        }
        let hier = g.block[b] as usize;
        let b0 = b as i32;
        let o = [b0 % g.n[0], b0 / g.n[0] % g.n[1], b0 / (g.n[0] * g.n[1])].map(|v| v << 3);
        for c in 0..B * B * B {
            let da = g.zellen[hier][c as usize];
            if da == 0 {
                continue;
            }
            let z = [c & 7, c >> 3 & 7, c >> 6];
            for k in 0..3 {
                let q = if z[k] < 7 { g.zellen[hier][(c + (1 << (3 * k))) as usize] } else { let mut p = [o[0] + z[0], o[1] + z[1], o[2] + z[2]]; p[k] += 1; g.an(p) };
                if q != 0 && q != da {
                    eins(&mut eltern, da, q);
                }
            }
        }
    }
    // ---- the pieces: what reaches down stands, what is far from the damage was made that way
    let mut stueck: Vec<Option<(V, V)>> = alloc::vec![None; eltern.len()];
    for i in 1..eltern.len() {
        let w = wurzel(&mut eltern, i as u32) as usize;
        let k = kasten[i];
        let q = stueck[w].get_or_insert(k);
        for c in 0..3 {
            (q.0[c], q.1[c]) = (q.0[c].min(k.0[c]), q.1[c].max(k.1[c]));
        }
    }
    let boden = bl.null[1] + 0.3;
    let mut fort: Vec<(V, V)> = Vec::new();
    for s in &mut stueck {
        if let Some(k) = *s {
            let nah = |p: &(V, V, f32)| (0..3).map(|c| { let d = (k.0[c] - p.1[c]).max(p.0[c] - k.1[c]).max(0.0); d * d }).sum::<f32>() < p.2 * p.2;
            if k.0[1] > boden && fehlt.iter().any(nah) {
                fort.push(k);
            } else {
                *s = None;
            }
        }
    }
    if let Some((a, b)) = uhr.zip(uhr1) {
        crate::out(&alloc::format!("    lose Stücke: {} Dreiecke, {} Zellen in {} Blöcken von {}; {} us, dann {} us, {} fort\n", eltern.len(), g.zellen.iter().map(|z| z.iter().filter(|c| **c != 0).count()).sum::<usize>(), g.zellen.len(), g.block.len(), b - a, plat::time_us() - b, fort.len()));
    }
    if fort.is_empty() {
        return fort;
    }
    let mut nr = 0usize;
    for (n, ab) in &teile {
        let m = &mut bp.teile[*n].1;
        let mut hin = *ab;
        for i in (*ab..m.3.len()).step_by(3) {
            nr += 1;
            if stueck[wurzel(&mut eltern, nr as u32) as usize].is_none() {
                for c in 0..3 {
                    m.3[hin + c] = m.3[i + c];
                }
                hin += 3;
            }
        }
        m.3.truncate(hin);
    }
    fort
}
