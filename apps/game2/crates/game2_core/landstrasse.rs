//! (Wave 5, part 2) The country road to Erlenried where the baked town has no cell: its ground.  The picture is a model of its own
//! (content/spiel/landstrasse.jfs, one line in content/modelle.txt); here are the same middle and the same cross-section as a
//! static net, from inside the town's last cell to inside the hamlet's first.

use alloc::vec::Vec;

use physics::math::sqrt;
use physics::{BodyId, Simulation};

/// the road's middle [x, z] (landstrasse.jfs: PUNKTE)
pub const PUNKTE: [[f64; 2]; 4] = [[161.6, 240.0], [200.0, 400.0], [330.0, 650.0], [390.0, 710.0]];
/// how far before and after a corner its bend begins (T)
const BOGEN: f64 = 14.0;
/// the road's surface from its middle to one side: [across, height] (landstrasse.jfs: the gravel, the verge, the meadow)
const QUER: [[f64; 2]; 7] = [[0.0, -0.15], [3.0, -0.15], [3.7, -0.025], [4.4, -0.004], [8.0, -0.005], [66.0, -0.008], [80.0, -0.31]];
/// the wedge of meadow between the strip's end and the edge of the hamlet's first cell (landstrasse.jfs), its height
const ZWICKEL: ([[f64; 2]; 3], f64) = ([[384.5, 715.5], [343.3, 756.7], [384.5, 790.0]], -0.018);
/// so much lower inside the cells, whose ground is the one that counts there
const TIEFER: f64 = 0.012;

/// inside a cell: the town ends at z = 256, the hamlet begins at x = 384
fn in_der_zelle(p: [f64; 2]) -> bool {
    p[1] < 258.0 || p[0] > 382.0
}

/// the middle as the model's script lays it
pub fn mitte() -> Vec<[f64; 2]> {
    let hin = |a: [f64; 2], b: [f64; 2], l: f64| {
        let g = sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        [a[0] + (b[0] - a[0]) * l / g, a[1] + (b[1] - a[1]) * l / g]
    };
    let mut v = Vec::new();
    let strecke = |v: &mut Vec<[f64; 2]>, a: [f64; 2], b: [f64; 2]| {
        let l = sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        let n = (l / 12.0) as usize + 1;
        for k in 0..n {
            let t = k as f64 / n as f64;
            v.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    };
    let mut ab = PUNKTE[0];
    for i in 1..PUNKTE.len() - 1 {
        let e = PUNKTE[i];
        let (von, nach) = (hin(e, PUNKTE[i - 1], BOGEN), hin(e, PUNKTE[i + 1], BOGEN));
        strecke(&mut v, ab, von);
        for k in 0..12 {
            let t = k as f64 / 12.0;
            let u = 1.0 - t;
            v.push([0, 1].map(|i| u * u * von[i] + 2.0 * u * t * e[i] + t * t * nach[i]));
        }
        ab = nach;
    }
    strecke(&mut v, ab, PUNKTE[PUNKTE.len() - 1]);
    v.push(PUNKTE[PUNKTE.len() - 1]);
    v
}

/// the road's ground into the world
pub fn boden(sim: &mut Simulation) -> Option<BodyId> {
    let m = mitte();
    let q: Vec<[f64; 2]> = QUER.iter().skip(1).rev().map(|p| [-p[0], p[1]]).chain(QUER).collect();
    let mut pos: Vec<[f32; 3]> = Vec::new();
    for i in 0..m.len() {
        // (across: the mean of the two pieces that meet there; the bends are fine enough)
        let (a, b) = (m[i.saturating_sub(1)], m[(i + 1).min(m.len() - 1)]);
        let l = sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        let (dx, dz) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
        let tief = if in_der_zelle(m[i]) { TIEFER } else { 0.0 };
        pos.extend(q.iter().map(|p| [(m[i][0] - dz * p[0]) as f32, (p[1] - tief) as f32, (m[i][1] + dx * p[0]) as f32]));
    }
    let n = q.len() as u32;
    let mut idx: Vec<u32> = Vec::new();
    for i in 0..m.len() as u32 - 1 {
        for k in 0..n - 1 {
            let (a, b, c, d) = (i * n + k, i * n + k + 1, (i + 1) * n + k, (i + 1) * n + k + 1);
            idx.extend([a, b, d, a, d, c]);
        }
    }
    let k = pos.len() as u32;
    pos.extend(ZWICKEL.0.iter().map(|p| [p[0] as f32, ZWICKEL.1 as f32, p[1] as f32]));
    idx.extend([k, k + 1, k + 2]);
    crate::welt::statisch(sim, &pos, &idx)
}
