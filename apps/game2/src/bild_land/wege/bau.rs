// bild_land/wege/bau -- beams, blocks and swept sections: what bridges, tunnels, rails and signs are put together from
//
// Everything in the region's coordinates (Vec3, y up); a `Bau` puts it about its square's middle.


use physics::Vec3;

use crate::bild_land::{Bau, Stoff, Wann};

/// a place along a way: where its middle's surface lies, to its left (level), up, how far along
#[derive(Clone, Copy, Debug)]
pub struct Station {
    pub p: Vec3,
    pub links: Vec3,
    pub s: f64,
}

impl Station {
    /// `ab` to the left, `hoch` over the surface
    pub fn an(&self, ab: f64, hoch: f64) -> Vec3 {
        self.p + self.links * ab + Vec3::new(0.0, hoch, 0.0)
    }
}

pub fn v3(a: [f32; 3]) -> Vec3 {
    Vec3::new(a[0] as f64, a[1] as f64, a[2] as f64)
}

/// a section (to the left, up) drawn along stations: a face between each two of its points, their outsides to the left of the section's way as one
/// looks along the stations; `je`: metres of the picture
pub fn zug(b: &mut Bau, stoff: Stoff, wann: Wann, st: &[Station], schnitt: &[(f64, f64)], je: f64) {
    zug_hoch(b, stoff, wann, st, schnitt, je, &|_, y| y);
}

/// the same, its heights at a station (m along) as `hoch` says
pub fn zug_hoch(b: &mut Bau, stoff: Stoff, wann: Wann, st: &[Station], schnitt: &[(f64, f64)], je: f64, hoch: &dyn Fn(f64, f64) -> f64) {
    let mut u = 0.0;
    for k in 1..schnitt.len() {
        let (a, c) = (schnitt[k - 1], schnitt[k]);
        let (dx, dy) = (c.0 - a.0, c.1 - a.1);
        let l = physics::math::sqrt(dx * dx + dy * dy);
        if l < 1e-6 {
            continue;
        }
        for w in st.windows(2) {
            let (p, q) = (w[0], w[1]);
            let e = [p.an(a.0, hoch(p.s, a.1)), q.an(a.0, hoch(q.s, a.1)), q.an(c.0, hoch(q.s, c.1)), p.an(c.0, hoch(p.s, c.1))];
            let n = (e[1] - e[0]).cross(e[3] - e[0]).normalize_or_zero();
            // (which way it looks: away from the section's inside, which lies to the right of its way)
            let aus = p.links * -dy + Vec3::new(0.0, dx, 0.0);
            let n = if n.dot(aus) < 0.0 { n * -1.0 } else { n };
            b.viereck(stoff, wann, e, n, [[p.s / je, u / je], [q.s / je, u / je], [q.s / je, (u + l) / je], [p.s / je, (u + l) / je]]);
        }
        u += l;
    }
}

/// the section's own face at a station (convex; `vorn`: it looks along the way)
pub fn deckel(b: &mut Bau, stoff: Stoff, wann: Wann, st: &Station, vor: Vec3, schnitt: &[(f64, f64)], je: f64) {
    for k in 2..schnitt.len() {
        let e = [schnitt[0], schnitt[k - 1], schnitt[k], schnitt[k]];
        b.viereck(stoff, wann, e.map(|q| st.an(q.0, q.1)), vor, e.map(|q| [q.0 / je, q.1 / je]));
    }
}

/// a block: its middle, its axes (units), half its lengths; its six faces
pub fn quader(b: &mut Bau, stoff: Stoff, wann: Wann, m: Vec3, x: [Vec3; 3], h: [f64; 3], je: f64) {
    for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
        for z in [-1.0, 1.0] {
            let o = m + x[i] * (h[i] * z);
            let (u, v) = (x[j] * h[j], x[k] * h[k]);
            // (the picture lies along the longer edge)
            let (p, q) = (2.0 * h[j] / je, 2.0 * h[k] / je);
            let t = if h[j] >= h[k] { [[0.0, 0.0], [p, 0.0], [p, q], [0.0, q]] } else { [[0.0, 0.0], [0.0, p], [q, p], [q, 0.0]] };
            b.viereck(stoff, wann, [o - u - v, o + u - v, o + u + v, o - u + v], x[i] * z, t);
        }
    }
}

/// a beam from a to e, `breit` and `hoch`: its section stands up as `oben` says
pub fn balken(b: &mut Bau, stoff: Stoff, wann: Wann, a: Vec3, e: Vec3, breit: f64, hoch: f64, oben: Vec3, je: f64) {
    let d = e - a;
    let l = d.length();
    if l < 1e-4 {
        return;
    }
    let u = d * (1.0 / l);
    let q = { let q = u.cross(oben); if q.length() < 1e-3 { u.cross(Vec3::X) } else { q } }.normalize_or_zero();
    let o = q.cross(u).normalize_or_zero();
    // (without its ends: they are in others)
    let (p, r) = (q * (0.5 * breit), o * (0.5 * hoch));
    for (n, v, w) in [(q, p, r), (q * -1.0, p * -1.0, r), (o, r, p), (o * -1.0, r * -1.0, p)] {
        b.viereck(stoff, wann, [a + v - w, e + v - w, e + v + w, a + v + w], n, [[0.0, 0.0], [l / je, 0.0], [l / je, 0.5], [0.0, 0.5]]);
    }
}

/// a rod: three faces
pub fn stab(b: &mut Bau, stoff: Stoff, wann: Wann, a: Vec3, e: Vec3, r: f64) {
    let u = (e - a).normalize_or_zero();
    let q = { let q = u.cross(Vec3::Y); if q.length() < 1e-2 { u.cross(Vec3::X) } else { q } }.normalize_or_zero();
    let o = q.cross(u);
    let p = |k: usize| { let (s, c) = physics::math::sincos(k as f64 * core::f64::consts::TAU / 3.0); q * c + o * s };
    for k in 0..3 {
        let (v, w) = (p(k), p(k + 1));
        let n = (v + w).normalize_or_zero();
        b.viereck(stoff, wann, [a + v * r, e + v * r, e + w * r, a + w * r], n, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    }
}

/// a post with so many sides from `unten` to `oben` about a place, its half width below and above; its top closed
pub fn saeule(b: &mut Bau, stoff: Stoff, wann: Wann, ort: Vec3, oben: f64, r: [f64; 2], seiten: usize, je: f64) {
    let ring = |k: usize, r: f64, y: f64| { let (s, c) = physics::math::sincos((k as f64 + 0.5) * core::f64::consts::TAU / seiten as f64); Vec3::new(ort.x + c * r, y, ort.z + s * r) };
    let breit = core::f64::consts::TAU * r[0] / seiten as f64;
    for k in 0..seiten {
        let e = [ring(k, r[0], ort.y), ring(k + 1, r[0], ort.y), ring(k + 1, r[1], oben), ring(k, r[1], oben)];
        let m = (e[0] + e[1]) * 0.5 - ort;
        let n = Vec3::new(m.x, 0.0, m.z).normalize_or_zero();
        let (u, v) = (k as f64 * breit / je, (oben - ort.y) / je);
        b.viereck(stoff, wann, e, n, [[u, 0.0], [u + breit / je, 0.0], [u + breit / je, v], [u, v]]);
        b.viereck(stoff, wann, [Vec3::new(ort.x, oben, ort.z), e[3], e[2], e[2]], Vec3::Y, [[0.0; 2]; 4]);
    }
}

/// a sheet between two edges of equally many points, looking as `n` says
pub fn haut(b: &mut Bau, stoff: Stoff, wann: Wann, a: &[Vec3], e: &[Vec3], n: impl Fn(Vec3) -> Vec3, je: f64) {
    let mut s = 0.0;
    for i in 1..a.len().min(e.len()) {
        let l = (a[i] - a[i - 1]).length().max((e[i] - e[i - 1]).length());
        let (h0, h1) = ((e[i - 1] - a[i - 1]).length(), (e[i] - a[i]).length());
        let m = (a[i] + a[i - 1] + e[i] + e[i - 1]) * 0.25;
        b.viereck(stoff, wann, [a[i - 1], a[i], e[i], e[i - 1]], n(m), [[s / je, 0.0], [(s + l) / je, 0.0], [(s + l) / je, h1 / je], [s / je, h0 / je]]);
        s += l;
    }
}
