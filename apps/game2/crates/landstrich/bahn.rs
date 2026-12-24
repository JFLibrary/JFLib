//! How far it is by train: along the tracks of the region from one place beside them to others.

use crate::math::sqrt;
use crate::noise::floor_i;
use crate::typen::{Klasse, P};
use crate::Landstrich;
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

/// a place farther from every track than this is on none (m)
pub const NAH: f32 = 450.0;
/// a line that ends this near to another's joins it
const WEICHE: f32 = 26.0;
const FELD: f32 = 60.0;

fn weit(a: P, b: P) -> f32 {
    sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

fn feld(p: P) -> (i32, i32) {
    (floor_i(p.0 / FELD), floor_i(p.1 / FELD))
}

impl Landstrich {
    /// from `von` to each of `nach` along the railway (m; None: no track leads there)
    pub fn bahnwege(&self, von: P, nach: &[P]) -> Vec<Option<f32>> {
        // ---- every point of the lines: line by line
        let mut p: Vec<P> = Vec::new();
        let mut zug: Vec<u32> = Vec::new();
        let mut enden: Vec<usize> = Vec::new();
        // (and where two go through one junction: there are switches)
        let mut knoten: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (n, s) in self.netz.strassen.iter().enumerate().filter(|s| s.1.klasse == Klasse::Bahn) {
            enden.push(p.len());
            for k in &s.knoten {
                knoten.entry(k.1).or_default().push(p.len() + k.0 as usize);
            }
            p.extend(&s.punkte);
            zug.resize(p.len(), n as u32);
            enden.push(p.len() - 1);
        }
        let mut korb: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        for (i, q) in p.iter().enumerate() {
            korb.entry(feld(*q)).or_default().push(i as u32);
        }
        let nah = |q: P, r: f32, ohne: u32| {
            let (f, n) = (feld(q), (r / FELD) as i32 + 1);
            let mut best = (r, None);
            for k in f.1 - n..=f.1 + n {
                for i in f.0 - n..=f.0 + n {
                    for &j in korb.get(&(i, k)).map_or(&[][..], |v| v) {
                        let d = weit(p[j as usize], q);
                        if d < best.0 && zug[j as usize] != ohne {
                            best = (d, Some(j as usize));
                        }
                    }
                }
            }
            best.1
        };
        // ---- where the lines join
        let mut quer: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &e in &enden {
            if let Some(j) = nah(p[e], WEICHE, zug[e]) {
                quer.entry(e).or_default().push(j);
                quer.entry(j).or_default().push(e);
            }
        }
        for v in knoten.values() {
            for w in v.windows(2) {
                quer.entry(w[0]).or_default().push(w[1]);
                quer.entry(w[1]).or_default().push(w[0]);
            }
        }
        // ---- the nearest first
        let mut lang = vec![f32::MAX; p.len()];
        let mut haufen = BinaryHeap::new();
        if let Some(a) = nah(von, NAH, u32::MAX) {
            lang[a] = 0.0;
            haufen.push(Reverse((0u32, a)));
        }
        while let Some(Reverse((d, i))) = haufen.pop() {
            let g = lang[i];
            if d > g.to_bits() {
                continue;
            }
            let vor = i.checked_sub(1).filter(|&j| zug[j] == zug[i]);
            let nach = Some(i + 1).filter(|&j| zug.get(j) == Some(&zug[i]));
            for j in vor.into_iter().chain(nach).chain(quer.get(&i).into_iter().flatten().copied()) {
                let w = g + weit(p[i], p[j]);
                if w < lang[j] {
                    lang[j] = w;
                    haufen.push(Reverse((w.to_bits(), j)));
                }
            }
        }
        nach.iter().map(|&q| nah(q, NAH, u32::MAX).map(|j| lang[j]).filter(|&l| l < f32::MAX)).collect()
    }
}
