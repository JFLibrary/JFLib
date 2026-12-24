// bild_land/wege/linien -- plane vectors in the region's coordinates (f64), and what the picture adds to the net of ways the region has
// (landstrich::wege: edges, junctions, their surfaces): the bridges of the places' streets with their heights

use alloc::vec::Vec;

use landstrich::Landstrich;
use physics::math::sqrt;

pub type V2 = [f64; 2];

pub fn plus(a: V2, b: V2, k: f64) -> V2 {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

pub fn weit(a: V2, b: V2) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1]];
    sqrt(d[0] * d[0] + d[1] * d[1])
}

fn skalar(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// to the left of a way (x east, z south: north of one that runs east)
pub fn links(r: V2) -> V2 {
    [r[1], -r[0]]
}

/// from a place to a piece: how far, the share of the way along it
pub fn lot(p: V2, a: V2, b: V2) -> (f64, f64) {
    let e = [b[0] - a[0], b[1] - a[1]];
    let l = skalar(e, e);
    let t = if l > 1e-9 { (skalar([p[0] - a[0], p[1] - a[1]], e) / l).clamp(0.0, 1.0) } else { 0.0 };
    (weit(p, plus(a, e, t)), t)
}

/// a place of the net (about its place's middle) in the region
pub fn welt(um: landstrich::typen::P, p: landstrich::typen::P) -> V2 {
    [um.0 as f64 + p.0 as f64, um.1 as f64 + p.1 as f64]
}

pub struct Netzplan {
    l: &'static Landstrich,
    /// the bridges of the places' streets, with their heights
    pub ortsbruecken: Vec<landstrich::typen::Bruecke>,
}

impl Netzplan {
    pub fn neu(l: &'static Landstrich) -> Netzplan {
        Netzplan { l, ortsbruecken: l.ortsbruecken() }
    }

    /// how far a place lies outside the nearest way with its pavement or verge (< 0: on it; f64::MAX: none within some metres)
    pub fn nah(&self, x: f64, z: f64) -> f64 {
        let d = self.l.wege.nah(x as f32, z as f32);
        if d == f32::MAX { f64::MAX } else { d as f64 }
    }
}
