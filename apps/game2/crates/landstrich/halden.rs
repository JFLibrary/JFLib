//! What a mine or a great works has heaped up beside its town: hills of spoil with a flat top and a berm, seen from many kilometres away and as steep as a
//! tank can climb.  They are part of the land's own heights (Feld), poured before any house stands and after the roads have found their way: whoever asks for
//! the ground needs not know of them.

use crate::form::Feld;
use crate::netz::Netz;
use crate::noise::{hash2, sin_cos, unit};
use crate::orte::{Ort, OrtArt};
use crate::typen::{Ortstyp, P};
use crate::wasser::Wasser;
use alloc::vec::Vec;

/// a hill of spoil about its town's middle: where, the way it is long, half as long and broad as it is at its foot, how high
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halde {
    pub m: P,
    pub u: P,
    pub a: f32,
    pub b: f32,
    pub hoch: f32,
}

/// a slope of 24 degrees: tracks and wheels get up it
const STEIL: f32 = 0.445;

impl Halde {
    /// how high it is over the ground there
    pub fn an(&self, p: P) -> f32 {
        let d = (p.0 - self.m.0, p.1 - self.m.1);
        let (x, y) = (d.0 * self.u.0 + d.1 * self.u.1, d.1 * self.u.0 - d.0 * self.u.1);
        // (as far as it is from its edge: a stadium's distance)
        let k = self.a - self.b;
        let x = (x.abs() - k).max(0.0);
        let t = self.b - crate::math::sqrt(x * x + y * y);
        if t <= 0.0 {
            return 0.0;
        }
        // (up, a berm 14 m broad halfway, up again, the flat top)
        let halb = 0.5 * self.hoch;
        let s = halb / STEIL;
        if t < s { t * STEIL } else if t < s + 14.0 { halb } else { (halb + (t - s - 14.0) * STEIL).min(self.hoch) }
    }

    /// its foot as a ring, `mehr` m farther out
    pub fn ring(&self, mehr: f32, n: usize) -> Vec<P> {
        let (k, r) = (self.a - self.b, self.b + mehr);
        (0..n).map(|i| {
            let (s, c) = sin_cos((i as f32 + 0.5) * core::f32::consts::TAU / n as f32);
            let (x, y) = (r * c + if c >= 0.0 { k } else { -k }, r * s);
            (self.m.0 + self.u.0 * x - self.u.1 * y, self.m.1 + self.u.1 * x + self.u.0 * y)
        }).collect()
    }
}

/// pours them into the land; what each place has (by its number)
pub fn schuetten(f: &mut Feld, w: &Wasser, netz: &Netz, orte: &[Ort], salz: u32) -> Vec<Vec<Halde>> {
    let mut out: Vec<Vec<Halde>> = alloc::vec![Vec::new(); orte.len()];
    for (nr, o) in orte.iter().enumerate() {
        let gross = o.art == OrtArt::Grossstadt;
        let zahl = match (o.typ, gross) { (Some(Ortstyp::Zechenstadt), true) => 3, (Some(Ortstyp::Zechenstadt), false) => 2, (Some(Ortstyp::Werkstadt), true) => 1, _ => 0 };
        for i in 0..zahl {
            let h = |k: i32| unit(hash2(nr as i32 * 64 + i, k, salz ^ 0x4A1D), 0);
            let hoch = if gross { 52.0 + 34.0 * h(1) } else { 34.0 + 24.0 * h(1) };
            let b = hoch / STEIL + 14.0 + 26.0 + 22.0 * h(2);
            let lang = b * (1.0 + 0.9 * h(3));
            let mut best: Option<(f32, Halde)> = None;
            for k in 0..160 {
                let q = |j: i32| unit(hash2(nr as i32 * 64 + i, 100 + 4 * k + j, salz ^ 0x4A1D), 0);
                let (s, c) = sin_cos(core::f32::consts::TAU * q(0));
                let d = o.radius * (0.50 + 0.42 * q(1));
                let (us, uc) = sin_cos(core::f32::consts::PI * q(2));
                let e = Halde { m: (c * d, s * d), u: (uc, us), a: lang, b, hoch };
                if e.ring(12.0, 16).iter().any(|p| p.0 * p.0 + p.1 * p.1 > 0.9 * o.radius * o.radius) || out[nr].iter().any(|v| { let (x, y) = (v.m.0 - e.m.0, v.m.1 - e.m.1); x * x + y * y < (v.a + e.a + 30.0) * (v.a + e.a + 30.0) }) {
                    continue;
                }
                let welt = |p: P| (o.x + p.0, o.z + p.1);
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                let gut = [e.ring(34.0, 28), e.ring(-0.4 * b, 16), e.ring(-0.8 * b, 10)].iter().flatten().all(|p| {
                    let (x, z) = welt(*p);
                    let y = f.spline(x, z);
                    (lo, hi) = (lo.min(y), hi.max(y));
                    netz.nah(x, z, 0.0) > 26.0 && !w.nass(x, z, 45.0)
                });
                if !gut || hi - lo > 14.0 {
                    continue;
                }
                // (as far out as the town reaches, near another of its kind)
                let wert = -0.05 * (hi - lo) - (d / o.radius - 0.78).abs() + 0.2 * q(3) - out[nr].first().map_or(0.0, |v| { let (x, y) = (v.m.0 - e.m.0, v.m.1 - e.m.1); 0.3 * (crate::math::sqrt(x * x + y * y) / o.radius) });
                if best.is_none_or(|b| wert > b.0) {
                    best = Some((wert, e));
                }
            }
            if let Some((_, e)) = best {
                out[nr].push(e);
            }
        }
        for e in &out[nr] {
            let r = e.a + 2.0 * f.schritt;
            let (i0, j0) = (f.knoten(o.x + e.m.0 - r, o.z + e.m.1 - r), f.knoten(o.x + e.m.0 + r, o.z + e.m.1 + r));
            for j in i0 / f.nx..=j0 / f.nx {
                for i in i0 % f.nx..=j0 % f.nx {
                    let p = (f.x(i) - o.x, f.z(j) - o.z);
                    // (a little rough: it was tipped, not built)
                    let rau = 1.0 + 0.05 * crate::noise::grad(p.0 / 60.0, p.1 / 60.0, salz ^ 0x71);
                    f.v[j * f.nx + i] += e.an(p) * rau;
                }
            }
        }
    }
    out
}
