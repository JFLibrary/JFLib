// bild_land/wald/kleines -- what lies on the ground of the woods, on clearings, at the tree line: stumps, logs, trees a storm laid down, stacks of
// timber beside the ways, brushwood, boulders, ant hills (landstrich's baeume.rs says where); on the fields bales and scarecrows, heaps of stones at their
// corners, hives by what flowers; round pastures fences with a gate, on them troughs and racks; high seats at the woods' edges.  Each a mesh made here,
// put in square by square: what stands high within 900 m of the eye (hohes), the rest within 170 (niedriges).  Nothing of it has a body: what a vehicle
// runs over falls or is pressed flat, and stays so (ueberfahren)

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::baeume::Kleinart;
use landstrich::flurdinge::{self, Flurart, Flurding};
use landstrich::math::{cos, sin};
use landstrich::noise::{floor_i, hash2, unit};
use physics::Vec3;
use render3d::{Instance, InstanceId, Lod, Material, MaterialDesc, MaterialId, MeshId, Renderer, Sampling, Scene, TextureData, TextureRef, Transform};

use super::super::baeume::blatt::{self, Rinde};
use super::super::baeume::wuchs::{self, nadelbaum, Nadel};
use super::super::baeume::zweige::Bogen;
use super::super::haeuser::form::{einheit, wuerfel, V};
use super::super::schlange::{Art, Blick, Nr, Schlange, Strom, Zeitmass};
use super::super::{am_platz, boden, netz_hin, ringe, Welt, X0, Z0};
use crate::bild_weite::Netz;

/// the squares of what lies low, of what stands high enough to be seen from afar: a side, within so much there are any, beyond that they go (m)
const NAH: [f64; 3] = [50.0, 170.0, 215.0];
const HOCH: [f64; 3] = [200.0, 900.0, 1050.0];
const JE_BILD: usize = 500;

/// the models' numbers
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum M {
    Stumpf,
    Stamm,
    Moosstamm,
    Windwurf,
    Polter,
    Reisig,
    Stein1,
    Stein2,
    Stein3,
    Ameisen,
    Rundballen,
    Zaun,
    Scheuche,
    /// a pasture's gate, a hunter's high seat, a rack with hay, a trough, beehives, a heap of the stones a field gave
    Tor,
    Hochsitz,
    Raufe,
    Traenke,
    Bienen,
    Lesehaufen,
}
const ALLE: [M; 19] = [M::Stumpf, M::Stamm, M::Moosstamm, M::Windwurf, M::Polter, M::Reisig, M::Stein1, M::Stein2, M::Stein3, M::Ameisen, M::Rundballen, M::Zaun, M::Scheuche, M::Tor, M::Hochsitz, M::Raufe, M::Traenke, M::Bienen, M::Lesehaufen];

/// what a vehicle does to it: nothing, it is pressed flat, it falls over
#[derive(Clone, Copy, PartialEq, Eq)]
enum Haelt {
    Steht,
    Platt,
    Faellt,
}

impl M {
    fn haelt(self) -> Haelt {
        match self {
            M::Zaun | M::Scheuche | M::Tor | M::Hochsitz | M::Raufe => Haelt::Faellt,
            M::Reisig | M::Ameisen | M::Rundballen | M::Traenke | M::Bienen => Haelt::Platt,
            _ => Haelt::Steht,
        }
    }
}

/// what a part is made of
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum S {
    Rinde,
    Buche,
    Moos,
    Schnitt,
    Erde,
    Fels,
    Nadeln,
    Stroh,
    Draht,
    Zweige,
    Stoff,
    Brett,
    Bunt,
    /// a fence's wires
    Zaundraht,
}
const STOFFE: usize = S::Zaundraht as usize + 1;

#[derive(Default)]
struct Bau {
    teile: Vec<(u8, Netz)>,
    z: u32,
}

impl Bau {
    fn w(&mut self, a: f32, b: f32) -> f32 {
        self.z += 1;
        a + (b - a) * wuerfel(self.z, 977)
    }

    fn an(&mut self, s: S) -> &mut Netz {
        let i = match self.teile.iter().position(|t| t.0 == s as u8) {
            Some(i) => i,
            None => {
                self.teile.push((s as u8, Netz::default()));
                self.teile.len() - 1
            }
        };
        &mut self.teile[i].1
    }

    /// a round thing from a to b with these radii, its ends closed with `schnitt`
    #[allow(clippy::too_many_arguments)]
    fn walze(&mut self, s: S, schnitt: Option<S>, a: V, b: V, r: [f32; 2], n: usize, je: f32) {
        use super::super::haeuser::form::{kreuz, mal, minus, plus, punkt, wurzel};
        let d = einheit(minus(b, a));
        let u = einheit(kreuz(if d[1].abs() > 0.95 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, d));
        let t = kreuz(d, u);
        let l = { let e = minus(b, a); wurzel(punkt(e, e)) };
        let m = self.an(s);
        let o = m.0.len() as u32;
        let um = ((core::f32::consts::TAU * r[0] / je + 0.5) as i32).max(1) as f32;
        for i in 0..=n {
            let w = i as f32 * core::f32::consts::TAU / n as f32;
            let e = plus(mal(u, cos(w)), mal(t, sin(w)));
            for (p, r, v) in [(a, r[0], 0.0), (b, r[1], l / je)] {
                m.0.push(plus(p, mal(e, r)));
                m.1.push(e);
                m.2.push([um * i as f32 / n as f32, v]);
            }
        }
        for i in 0..n as u32 {
            let k = o + 2 * i;
            m.3.extend([k, k + 3, k + 1, k, k + 2, k + 3]);
        }
        if let Some(s) = schnitt {
            for (p, r, d) in [(a, r[0], mal(d, -1.0)), (b, r[1], d)] {
                let m = self.an(s);
                let o = m.0.len() as u32;
                m.0.push(p);
                m.1.push(d);
                m.2.push([0.5, 0.5]);
                for i in 0..=n {
                    let w = i as f32 * core::f32::consts::TAU / n as f32;
                    m.0.push(plus(p, plus(mal(u, r * cos(w)), mal(t, r * sin(w)))));
                    m.1.push(d);
                    m.2.push([0.5 + 0.48 * cos(w), 0.5 + 0.48 * sin(w)]);
                }
                for i in 1..=n as u32 {
                    m.3.extend([o, o + i, o + i + 1]);
                }
            }
        }
    }

    /// a lump: a ball with dents, `flach` so high against its breadth
    fn klumpen(&mut self, s: S, o: V, r: f32, flach: f32, wild: f32, ringe: usize, salz: u32, je: f32) {
        let seg = ringe * 2;
        let p = |i: usize, k: usize| -> V {
            let (a, b) = (core::f32::consts::PI * i as f32 / ringe as f32, core::f32::consts::TAU * (k % seg) as f32 / seg as f32);
            let e = [sin(a) * cos(b), cos(a), sin(a) * sin(b)];
            // (faces broken out of it: planes that cut it)
            let mut h = 1.0f32;
            for q in 0..9u32 {
                let w = |k: u32| wuerfel(salz * 31 + q, 70 + k) * 2.0 - 1.0;
                let n = einheit([w(0), 0.8 * w(1), w(2)]);
                let d = e[0] * n[0] + e[1] * n[1] + e[2] * n[2];
                let schnitt = 1.0 - wild * wuerfel(salz * 31 + q, 74);
                if d > 0.05 {
                    h = h.min(schnitt / d);
                }
            }
            [o[0] + r * h * e[0], o[1] + r * h * e[1] * flach, o[2] + r * h * e[2]]
        };
        use super::super::haeuser::form::{kreuz, minus};
        for i in 0..ringe {
            for k in 0..seg {
                let (a, b, c, d) = (p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1));
                let n = einheit(kreuz(minus(d, b), minus(c, a)));
                let n = if n[0] * (a[0] + c[0] - 2.0 * o[0]) + n[1] * (a[1] + c[1] - 2.0 * o[1]) + n[2] * (a[2] + c[2] - 2.0 * o[2]) < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
                let m = self.an(s);
                let q = m.0.len() as u32;
                for e in [a, b, c, d] {
                    m.0.push(e);
                    m.1.push(n);
                    m.2.push([(e[0] + 0.6 * e[1]) / je, (e[2] + 0.6 * e[1]) / je]);
                }
                m.3.extend([q, q + 2, q + 1, q, q + 3, q + 2]);
            }
        }
    }

    /// a box from corner to corner, seen from its middle turned by `w` about the vertical
    fn kiste(&mut self, s: S, a: V, b: V, w: f32) {
        let (sn, cs) = (sin(w), cos(w));
        let m = [0.5 * (a[0] + b[0]), 0.5 * (a[2] + b[2])];
        let dreh = |p: V| { let (x, z) = (p[0] - m[0], p[2] - m[1]); [m[0] + x * cs - z * sn, p[1], m[1] + x * sn + z * cs] };
        let nd = |n: V| [n[0] * cs - n[2] * sn, n[1], n[0] * sn + n[2] * cs];
        for (n, e) in [
            ([0.0f32, 1.0f32, 0.0f32], [[a[0], b[1], b[2]], [b[0], b[1], b[2]], [b[0], b[1], a[2]], [a[0], b[1], a[2]]]),
            ([0.0, -1.0, 0.0], [[a[0], a[1], a[2]], [b[0], a[1], a[2]], [b[0], a[1], b[2]], [a[0], a[1], b[2]]]),
            ([0.0, 0.0, 1.0], [[a[0], a[1], b[2]], [b[0], a[1], b[2]], [b[0], b[1], b[2]], [a[0], b[1], b[2]]]),
            ([0.0, 0.0, -1.0], [[b[0], a[1], a[2]], [a[0], a[1], a[2]], [a[0], b[1], a[2]], [b[0], b[1], a[2]]]),
            ([1.0, 0.0, 0.0], [[b[0], a[1], b[2]], [b[0], a[1], a[2]], [b[0], b[1], a[2]], [b[0], b[1], b[2]]]),
            ([-1.0, 0.0, 0.0], [[a[0], a[1], a[2]], [a[0], a[1], b[2]], [a[0], b[1], b[2]], [a[0], b[1], a[2]]]),
        ] {
            // (its boards along its longer side)
            let uv = e.map(|p| if n[1].abs() > 0.5 { [p[0], p[2]] } else if n[0].abs() > 0.5 { [p[2], p[1]] } else { [p[0], p[1]] });
            self.karte(s, e.map(dreh), nd(n), uv);
        }
    }

    fn karte(&mut self, s: S, p: [V; 4], n: V, uv: [[f32; 2]; 4]) {
        let m = self.an(s);
        let k = m.0.len() as u32;
        m.0.extend(p);
        m.1.extend([n; 4]);
        m.2.extend(uv);
        m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }
}

fn feld(f: u8) -> [[f32; 2]; 4] {
    let e = |x: f32, y: f32| [(f % 4) as f32 * 0.25 + 0.25 * x, (f / 4) as f32 * 0.25 + 0.25 * y];
    [e(0.01, 0.99), e(0.99, 0.99), e(0.99, 0.01), e(0.01, 0.01)]
}

/// a model, one metre large (its length, a bale's breadth), its foot at the origin, along +x
fn modell(n: M) -> Vec<(u8, Netz)> {
    let mut b = Bau { z: n as u32 * 1000, ..Bau::default() };
    match n {
        M::Stumpf => {
            // (as broad as 1: its cut a little slanting)
            b.walze(S::Rinde, None, [0.0, -0.3, 0.0], [0.0, 0.10, 0.0], [0.78, 0.56], 9, 0.8);
            b.walze(S::Rinde, Some(S::Schnitt), [0.0, 0.10, 0.0], [0.02, 0.62, 0.0], [0.56, 0.48], 9, 0.8);
            for i in 0..5 {
                let w = i as f32 * 1.2566 + b.w(-0.3, 0.3);
                b.walze(S::Rinde, None, [0.35 * cos(w), 0.12, 0.35 * sin(w)], [1.0 * cos(w), -0.12, 1.0 * sin(w)], [0.17, 0.05], 5, 0.8);
            }
        }
        M::Stamm | M::Moosstamm => {
            let s = if n == M::Stamm { S::Rinde } else { S::Moos };
            b.walze(s, Some(S::Schnitt), [-0.5, 0.018, 0.0], [0.5, 0.012, 0.0], [0.020, 0.012], 8, 0.10);
            for i in 0..5 {
                let (x, w, l) = (b.w(-0.2, 0.48), b.w(0.3, 2.8), b.w(0.015, 0.05));
                b.walze(s, None, [x, 0.02, 0.0], [x + 0.4 * l, 0.02 + l * sin(w), l * cos(w)], [0.005, 0.002], 4, 0.10);
                let _ = i;
            }
        }
        M::Windwurf => {
            // ---- a tree on its side: its trunk along +x, its roots with the earth they tore out
            let t = nadelbaum(&Nadel { hoch: 1.0, ab: 0.42, breit: 0.085, spitz: 0.8, stamm: 0.0072, je: 0.030, zahl: 4, unten: -0.2, oben: 0.8, haengt: 0.5, blatt: Bogen::Fichte, vorhang: false, duerr: 0 }, 77);
            // (its cards on the ground's sheet of twigs: a spruce's bough from above there)
            let [_, holz, _] = t.holz;
            let mut laub = wuchs::anteil(&t.laub, 1.0, &|_, _| 1.0);
            for u in &mut laub.2 {
                let e = [0, 1].map(|k| { let v = 2.0 * (u[k] - floor_i(u[k]) as f32); v - floor_i(v) as f32 });
                *u = [(blatt::F_FICHTE % 4) as f32 * 0.25 + 0.25 * e[0], (blatt::F_FICHTE / 4) as f32 * 0.25 + 0.25 * e[1]];
            }
            for (s, m) in [(S::Rinde, holz), (S::Nadeln, laub)] {
                let q = b.an(s);
                *q = m;
                for (p, n) in q.0.iter_mut().zip(&mut q.1) {
                    // (up becomes along; half of the boughs are pressed flat)
                    *p = [p[1] - 0.02, (0.016 + p[0] + 0.0).max(0.004), p[2]];
                    *n = [n[1], n[0].max(0.35), n[2]];
                }
                let w: Vec<u32> = q.3.chunks_exact(3).flat_map(|t| [t[0], t[2], t[1]]).collect();
                q.3 = w;
            }
            b.klumpen(S::Erde, [-0.028, 0.045, 0.0], 0.075, 1.0, 0.45, 5, 5, 0.06);
            let m = b.an(S::Erde);
            for p in &mut m.0 {
                p[0] = -0.028 + (p[0] + 0.028) * 0.30;
            }
            for i in 0..9 {
                let (w, l) = (i as f32 * 0.7 + b.w(-0.2, 0.2), b.w(0.05, 0.10));
                b.walze(S::Rinde, None, [-0.03, 0.045, 0.0], [-0.05, 0.045 + l * sin(w), l * cos(w)], [0.006, 0.0015], 4, 0.05);
            }
        }
        M::Polter => {
            // ---- trunks of 5 m in a heap, two posts before it; as long as 1 across the logs' own way: they lie along +x
            let mut y = 0.0;
            for lage in 0..5 {
                let zahl = 8 - lage;
                for i in 0..zahl {
                    let r = b.w(0.026, 0.036);
                    let z = (i as f32 - 0.5 * (zahl - 1) as f32) * 0.066 + b.w(-0.004, 0.004);
                    let x = b.w(-0.02, 0.02);
                    b.walze(if (lage + i) % 5 == 0 { S::Buche } else { S::Rinde }, Some(S::Schnitt), [-0.5 + x, y + 0.034, z], [0.5 + x, y + 0.034, z], [r, 0.9 * r], 7, 0.12);
                }
                y += 0.056;
            }
        }
        M::Reisig => {
            for i in 0..16 {
                let (w, x, z, l) = (b.w(0.0, 6.28), b.w(-0.25, 0.25), b.w(-0.2, 0.2), b.w(0.35, 0.55));
                let (c, s) = (cos(w), sin(w));
                let h = 0.26 * (1.0 - 2.0 * (x * x + z * z));
                let q = 0.34 * l;
                b.karte(S::Zweige, [[x - c * 0.3 * l - s * q, 0.02, z - s * 0.3 * l + c * q], [x - c * 0.3 * l + s * q, 0.02, z - s * 0.3 * l - c * q], [x + c * 0.7 * l + s * q, h, z + s * 0.7 * l - c * q], [x + c * 0.7 * l - s * q, h, z + s * 0.7 * l + c * q]], [0.0, 1.0, 0.0], feld(if i % 3 == 0 { blatt::F_FICHTE } else { blatt::F_DUERR }));
            }
        }
        M::Stein1 | M::Stein2 | M::Stein3 => b.klumpen(S::Fels, [0.0, 0.10, 0.0], 0.52, [0.62, 0.80, 0.50][n as usize - M::Stein1 as usize], 0.34, 6, n as u32 * 7, 0.9),
        M::Ameisen => {
            // (a heap of needles)
            let form = |i: usize, k: usize| -> V { let (t, w) = (i as f32 / 5.0, k as f32 * core::f32::consts::TAU / 11.0); let r = 0.5 * t.min(1.0); [r * cos(w), 0.52 * (1.0 - t * t) - 0.03 * t, r * sin(w)] };
            for i in 0..5 {
                for k in 0..11 {
                    let p = [form(i, k), form(i, k + 1), form(i + 1, k + 1), form(i + 1, k)];
                    let w = (k as f32 + 0.5) * core::f32::consts::TAU / 11.0;
                    b.karte(S::Erde, p, einheit([0.7 * cos(w), 0.7, 0.7 * sin(w)]), p.map(|p| [p[0] * 1.6, p[2] * 1.6]));
                }
            }
        }
        M::Rundballen => b.walze(S::Stroh, Some(S::Stroh), [-0.60, 0.72, 0.0], [0.60, 0.72, 0.0], [0.74, 0.74], 18, 1.6),
        M::Zaun => {
            // ---- three metres of a pasture's fence: a post, three wires
            b.walze(S::Rinde, Some(S::Schnitt), [-1.5, -0.3, 0.0], [-1.49, 1.18, 0.01], [0.055, 0.045], 6, 0.6);
            for y in [0.42, 0.76, 1.08] {
                b.walze(S::Zaundraht, None, [-1.5, y, 0.05], [1.5, y, 0.05], [0.0045, 0.0045], 3, 1.0);
            }
        }
        M::Tor => {
            // ---- nine metres between two posts: two leaves of five bars that meet in the middle
            for x in [-4.45, 4.45] {
                b.walze(S::Rinde, Some(S::Schnitt), [x, -0.4, 0.0], [x, 1.42, 0.0], [0.10, 0.09], 8, 0.6);
            }
            for s in [-1.0f32, 1.0] {
                let (a, e) = (4.30 * s, 0.06 * s);
                for y in [0.26, 0.50, 0.74, 0.98, 1.22] {
                    b.kiste(S::Brett, [a.min(e), y, -0.02], [a.max(e), y + 0.09, 0.02], 0.0);
                }
                for x in [a, 0.5 * (a + e), e] {
                    b.kiste(S::Brett, [x - 0.05, 0.20, 0.02], [x + 0.05, 1.34, 0.06], 0.0);
                }
                // (a brace from below at the post to the leaf's end)
                b.walze(S::Brett, None, [a, 0.30, 0.05], [e, 1.24, 0.05], [0.035, 0.035], 4, 0.6);
            }
        }
        M::Hochsitz => {
            // ---- four legs that lean together, rungs up its front, a box with a roof; it looks along +x
            for (x, z) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                b.walze(S::Rinde, None, [0.98 * x, -0.4, 0.98 * z], [0.60 * x, 3.05, 0.60 * z], [0.075, 0.06], 6, 0.6);
            }
            for s in [-1.0f32, 1.0] {
                b.walze(S::Rinde, None, [-0.92, 0.35, 0.92 * s], [0.66, 2.65, 0.66 * s], [0.035, 0.035], 5, 0.6);
                b.walze(S::Rinde, None, [0.92, 0.35, 0.92 * s], [-0.66, 2.65, 0.66 * s], [0.035, 0.035], 5, 0.6);
                b.walze(S::Rinde, None, [-1.75, -0.2, 0.24 * s], [-0.72, 3.35, 0.24 * s], [0.045, 0.04], 5, 0.6);
            }
            for i in 0..10 {
                let t = (i as f32 + 0.6) / 10.5;
                let (x, y) = (-1.75 + 1.03 * t, -0.2 + 3.55 * t);
                b.walze(S::Rinde, None, [x, y, -0.30], [x, y, 0.30], [0.025, 0.025], 4, 0.6);
            }
            b.kiste(S::Brett, [-0.80, 3.00, -0.80], [0.80, 3.08, 0.80], 0.0);
            // (walls up to the breast, open above, the way in behind)
            for (a, e) in [([0.70, 3.08, -0.76], [0.76, 3.98, 0.76]), ([-0.76, 3.08, -0.76], [0.76, 3.98, -0.70]), ([-0.76, 3.08, 0.70], [0.76, 3.98, 0.76])] {
                b.kiste(S::Brett, a, e, 0.0);
            }
            for (x, z) in [(-0.72f32, -0.72f32), (-0.72, 0.72), (0.72, -0.72), (0.72, 0.72)] {
                b.kiste(S::Brett, [x - 0.04, 3.98, z - 0.04], [x + 0.04, 4.72 + 0.14 * (1.0 + x), z + 0.04], 0.0);
            }
            let dach = |x: f32, y: f32| [[x, y, -1.0], [x, y, 1.0]];
            let ([a0, a1], [b0, b1]) = (dach(-1.0, 4.66), dach(1.05, 5.06));
            b.karte(S::Moos, [a1, b1, b0, a0], einheit([-0.19, 1.0, 0.0]), [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
            b.karte(S::Brett, [a0, b0, b1, a1].map(|p| [p[0], p[1] - 0.05, p[2]]), einheit([0.19, -1.0, 0.0]), [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
        }
        M::Raufe => {
            // ---- a rack: a trough on legs, slats that lean outwards, hay between them, a little roof
            for (x, z) in [(-1.1f32, -0.45f32), (-1.1, 0.45), (1.1, -0.45), (1.1, 0.45)] {
                b.kiste(S::Brett, [x - 0.05, -0.2, z - 0.05], [x + 0.05, 1.95, z + 0.05], 0.0);
            }
            b.kiste(S::Brett, [-1.15, 0.42, -0.50], [1.15, 0.50, 0.50], 0.0);
            for s in [-1.0f32, 1.0] {
                for i in 0..12 {
                    let x = -1.05 + 0.19 * i as f32;
                    b.walze(S::Rinde, None, [x, 0.50, 0.12 * s], [x, 1.42, 0.52 * s], [0.016, 0.016], 4, 0.6);
                }
                b.kiste(S::Brett, [-1.15, 1.40, 0.50 * s - 0.03], [1.15, 1.48, 0.50 * s + 0.03], 0.0);
                let o = [[-1.35, 2.30, 0.0], [1.35, 2.30, 0.0], [1.35, 1.88, 0.85 * s], [-1.35, 1.88, 0.85 * s]];
                b.karte(S::Brett, if s > 0.0 { [o[3], o[2], o[1], o[0]] } else { o }, einheit([0.0, 0.85, 0.42 * s]), [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0]]);
            }
            for (k, x) in [-0.70f32, -0.25, 0.22, 0.68].into_iter().enumerate() {
                b.klumpen(S::Stroh, [x, 0.92 + 0.05 * (k % 2) as f32, 0.0], 0.46, 0.92, 0.10, 8, 41 + k as u32, 0.5);
            }
        }
        M::Traenke => {
            // ---- an old tub, water in it
            b.kiste(S::Fels, [-1.0, -0.1, -0.35], [1.0, 0.16, 0.35], 0.0);
            for (a, e) in [([-1.0, 0.16, -0.35], [1.0, 0.56, -0.27]), ([-1.0, 0.16, 0.27], [1.0, 0.56, 0.35]), ([-1.0, 0.16, -0.27], [-0.92, 0.56, 0.27]), ([0.92, 0.16, -0.27], [1.0, 0.56, 0.27])] {
                b.kiste(S::Fels, a, e, 0.0);
            }
            b.karte(S::Draht, [[-0.92, 0.47, 0.27], [0.92, 0.47, 0.27], [0.92, 0.47, -0.27], [-0.92, 0.47, -0.27]], [0.0, 1.0, 0.0], [[0.0; 2]; 4]);
        }
        M::Bienen => {
            // ---- six hives on a beam, each painted another colour (so that each bee finds hers), stones on their lids
            b.kiste(S::Brett, [-2.2, 0.22, -0.16], [2.2, 0.30, -0.08], 0.0);
            b.kiste(S::Brett, [-2.2, 0.22, 0.10], [2.2, 0.30, 0.18], 0.0);
            for x in [-1.9, 0.0, 1.9] {
                b.kiste(S::Fels, [x - 0.14, -0.1, -0.2], [x + 0.14, 0.22, 0.2], 0.0);
            }
            for i in 0..6 {
                let (x, h) = (-1.85 + 0.74 * i as f32, 0.48 + 0.22 * (i * 7 % 3) as f32);
                let vor = b.an(S::Bunt).0.len();
                b.kiste(S::Bunt, [x - 0.24, 0.30, -0.24], [x + 0.24, 0.30 + h, 0.26], b_w(i));
                // (its colour: a field of the paint box)
                for q in &mut b.an(S::Bunt).2[vor..] {
                    *q = [(i as f32 + 0.5) / 6.0, 0.5];
                }
                b.kiste(S::Draht, [x - 0.28, 0.30 + h, -0.28], [x + 0.28, 0.36 + h, 0.30], b_w(i));
                b.kiste(S::Draht, [x - 0.10, 0.33, 0.26], [x + 0.10, 0.36, 0.33], b_w(i));
            }
        }
        M::Lesehaufen => {
            for i in 0..22 {
                let (w, d) = (i as f32 * 2.4, 1.25 * landstrich::math::sqrt(i as f32 / 22.0));
                let r = b.w(0.16, 0.34);
                b.klumpen(S::Fels, [d * cos(w), 0.45 * (1.0 - d / 1.4) + 0.05, 0.75 * d * sin(w)], r, 0.8, 0.30, 4, 60 + i, 0.9);
            }
        }
        M::Scheuche => {
            b.walze(S::Rinde, None, [0.0, -0.3, 0.0], [0.03, 1.75, 0.0], [0.035, 0.03], 5, 0.5);
            b.walze(S::Rinde, None, [-0.05, 1.32, -0.75], [0.05, 1.40, 0.75], [0.025, 0.025], 5, 0.5);
            // (an old coat, a hat)
            for (y0, y1, r0, r1) in [(0.62, 1.12, 0.32, 0.24), (1.12, 1.50, 0.24, 0.17)] {
                b.walze(S::Stoff, None, [0.0, y0, 0.0], [0.02, y1, 0.0], [r0, r1], 9, 0.6);
            }
            for s in [-1.0f32, 1.0] {
                b.walze(S::Stoff, None, [0.0, 1.42, 0.12 * s], [0.02, 1.30, 0.62 * s], [0.10, 0.12], 7, 0.6);
            }
            b.klumpen(S::Stroh, [0.02, 1.66, 0.0], 0.14, 1.15, 0.12, 5, 3, 0.4);
            b.walze(S::Stoff, Some(S::Stoff), [0.02, 1.76, 0.0], [0.02, 1.78, 0.0], [0.25, 0.25], 11, 0.6);
            b.walze(S::Stoff, Some(S::Stoff), [0.02, 1.78, 0.0], [0.03, 1.94, 0.0], [0.13, 0.11], 9, 0.6);
        }
    }
    b.teile
}

/// each hive stands a little askew
fn b_w(i: usize) -> f32 {
    0.05 * ((i * 5 % 7) as f32 - 3.0) / 3.0
}

/// a picture from a colour at (u, v), each 0 .. 1; `rau`: how much its grain
fn malen(r: &mut Renderer, f: &dyn Fn(f32, f32) -> [f32; 3]) -> gpu::Result<TextureRef> {
    const N: usize = 128;
    let mut p = alloc::vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let c = f((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
            for q in 0..3 {
                p[(y * N + x) * 4 + q] = (c[q].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    Ok(TextureRef { texture: r.add_texture(&TextureData { width: N as u32, height: N as u32, rgba: &p, srgb: true, nearest: false })?, sampling: Sampling::LINEAR })
}

struct Stelle {
    was: M,
    t: Transform,
}

/// a square of it in the scene: each thing with its instances
type Kachel = Vec<(Stelle, Vec<InstanceId>)>;

/// what lies in squares of one size (NAH, HOCH)
struct Lage {
    mass: [f64; 3],
    rechnen: fn(&'static landstrich::Landstrich, Nr) -> Vec<Stelle>,
    strom: Strom<Vec<Stelle>>,
    kacheln: BTreeMap<Nr, Kachel>,
}

pub struct Kleinkram {
    modelle: Vec<Vec<(MeshId, u8)>>,
    stoffe: Vec<MaterialId>,
    lagen: [Lage; 2],
    /// what a vehicle ran over, by its place (tenths of a metre): the way it went
    um: BTreeMap<(i32, i32), [f32; 2]>,
}

fn stelle(x: f64, z: f64) -> (i32, i32) {
    (floor_i((x * 10.0) as f32), floor_i((z * 10.0) as f32))
}

impl Stelle {
    /// as it stands, or as it lies since something ran it over that went `hin`
    fn lage(&self, hin: Option<&[f32; 2]>) -> Transform {
        let mut t = self.t;
        let Some(h) = hin else { return t };
        match self.was.haelt() {
            Haelt::Platt => {
                // (straw gives way and springs back a little)
                let [hoch, breit] = if self.was == M::Rundballen { [0.38, 1.40] } else { [0.20, 1.12] };
                t.scale[1] *= hoch;
                t.scale[0] *= 1.12;
                t.scale[2] *= breit;
            }
            Haelt::Faellt => {
                // (over its foot the way it was pushed, a little of it still off the ground)
                let achse = Vec3::new(h[1] as f64, 0.0, -h[0] as f64).normalize_or_zero();
                let q = physics::Quat::new(t.rot[0] as f64, t.rot[1] as f64, t.rot[2] as f64, t.rot[3] as f64);
                // (a scarecrow springs back and stands askew: lying in the corn it would look like somebody)
                let q = physics::Quat::from_axis_angle(achse, if self.was == M::Scheuche { 0.55 } else { 1.47 }).mul(q);
                t.rot = [q.x as f32, q.y as f32, q.z as f32, q.w as f32];
                t.pos[1] += if self.was == M::Scheuche { 0.0 } else { 0.06 };
            }
            Haelt::Steht => {}
        }
        t
    }
}

/// turned about the vertical so that +x looks to (c, s) in (x, z), then leaned with the ground
fn drehung(hin: (f32, f32), n: Vec3) -> [f32; 4] {
    let q = physics::Quat::from_axis_angle(Vec3::Y, -physics::math::atan2(hin.1 as f64, hin.0 as f64));
    let achse = Vec3::Y.cross(n);
    let w = physics::math::atan2(achse.length(), n.y);
    let q = if w > 1e-4 { physics::Quat::from_axis_angle(achse.normalize_or_zero(), w).mul(q) } else { q };
    [q.x as f32, q.y as f32, q.z as f32, q.w as f32]
}

fn normale(l: &'static landstrich::Landstrich, x: f64, z: f64, d: f64) -> Vec3 {
    Vec3::new(boden(l, x - d, z) - boden(l, x + d, z), 2.0 * d, boden(l, x, z - d) - boden(l, x, z + d)).normalize_or_zero()
}

/// a thing of the fields (landstrich's flurdinge.rs) on the ground there
fn aus_flur(l: &'static landstrich::Landstrich, d: Flurding) -> Stelle {
    let (x, z) = (d.x as f64, d.z as f64);
    // (which model, does it lean with the ground, how deep it sits in that)
    let (was, neigt, tief) = match d.art {
        Flurart::Hochsitz => (M::Hochsitz, false, 0.05),
        Flurart::Rundballen => (M::Rundballen, true, 0.04),
        Flurart::Tor => (M::Tor, false, 0.0),
        Flurart::Traenke => (M::Traenke, true, 0.02),
        Flurart::Raufe => (M::Raufe, true, 0.02),
        Flurart::Lesehaufen => (M::Lesehaufen, true, 0.05),
        Flurart::Bienen => (M::Bienen, true, 0.02),
        Flurart::Scheuche => (M::Scheuche, false, 0.0),
        Flurart::Zaun => (M::Zaun, false, 0.0),
    };
    let g = d.gross;
    let (rot, scale) = if matches!(d.art, Flurart::Tor | Flurart::Zaun) {
        // (leaned along the fence alone: its posts stand upright across)
        let n = normale(l, x, z, if d.art == Flurart::Tor { 4.0 } else { 1.5 });
        let steigt = -(n.x * d.hin.0 as f64 + n.z * d.hin.1 as f64) / n.y.max(0.2);
        let q = physics::Quat::from_axis_angle(Vec3::Y, -physics::math::atan2(d.hin.1 as f64, d.hin.0 as f64)).mul(physics::Quat::from_axis_angle(Vec3::Z, physics::math::atan2(steigt, 1.0)));
        ([q.x as f32, q.y as f32, q.z as f32, q.w as f32], [g, 1.0, 1.0])
    } else {
        (drehung(d.hin, if neigt { normale(l, x, z, 1.5) } else { Vec3::Y }), if d.art == Flurart::Lesehaufen { [g, g * 0.9, g] } else { [g; 3] })
    };
    Stelle { was, t: Transform { pos: [x, boden(l, x, z) - tief, z], rot, scale } }
}

/// what stands high enough on fields, pastures and at the wood's edge to be seen from afar
fn hohes(l: &'static landstrich::Landstrich, (i, k): Nr) -> Vec<Stelle> {
    let seite = HOCH[0];
    let mut out = Vec::new();
    flurdinge::hohe(l, ((X0 + i as f64 * seite) as f32, (Z0 + k as f64 * seite) as f32), seite as f32, (i, k), &mut |d| out.push(aus_flur(l, d)));
    out
}

/// what lies low, and what stands in the fields
fn niedriges(l: &'static landstrich::Landstrich, (i, k): Nr) -> Vec<Stelle> {
    let seite = NAH[0];
    let (x0, z0) = ((X0 + i as f64 * seite) as f32, (Z0 + k as f64 * seite) as f32);
    let kasten = [x0, z0, x0 + seite as f32, z0 + seite as f32];
    let mut out = Vec::new();
    let normale = |x: f64, z: f64, d: f64| normale(l, x, z, d);
    let mut hin = |was: M, x: f32, z: f32, richt: (f32, f32), gross: [f32; 3], neigt: bool, tief: f64| {
        let (px, pz) = (x as f64, z as f64);
        let n = if neigt { normale(px, pz, 1.5) } else { Vec3::Y };
        out.push(Stelle { was, t: Transform { pos: [px, boden(l, px, pz) - tief, pz], rot: drehung(richt, n), scale: gross } });
    };
    landstrich::baeume::kleines(l, kasten, &mut |p| {
        let g = p.gross;
        let q = unit(p.wurf, 3);
        match p.art {
            Kleinart::Stumpf => hin(M::Stumpf, p.x, p.z, p.hin, [g, g * (0.7 + 0.5 * q), g], false, 0.0),
            Kleinart::Stamm => hin(if q < 0.55 { M::Moosstamm } else { M::Stamm }, p.x, p.z, p.hin, [g, g.min(9.0) * (1.0 + 0.6 * q), g.min(9.0) * (1.0 + 0.6 * q)], true, 0.03),
            Kleinart::Windwurf => hin(M::Windwurf, p.x, p.z, p.hin, [g; 3], true, 0.0),
            Kleinart::Polter => hin(M::Polter, p.x, p.z, p.hin, [g, 7.0, 7.0], true, 0.05),
            Kleinart::Reisig => hin(M::Reisig, p.x, p.z, p.hin, [g, 0.8 * g, g], true, 0.0),
            Kleinart::Stein => hin([M::Stein1, M::Stein2, M::Stein3][(p.wurf >> 11) as usize % 3], p.x, p.z, p.hin, [g, g * (0.7 + 0.5 * q), g * (0.75 + 0.4 * q)], true, 0.12 * g as f64),
            Kleinart::Ameisen => hin(M::Ameisen, p.x, p.z, p.hin, [g; 3], false, 0.0),
        }
    });
    flurdinge::niedrige(l, (x0, z0), seite as f32, &mut |d| out.push(aus_flur(l, d)));
    out
}

impl Kleinkram {
    /// `blaetter`: a material with the twigs' picture; the barks as the trees have them
    pub fn neu(r: &mut Renderer, blaetter: MaterialId, rinden: [MaterialId; 2]) -> gpu::Result<Kleinkram> {
        let koern = |u: f32, v: f32, n: f32, s: u32| wuerfel(floor_i(u * n) as u32 * 131 + floor_i(v * n) as u32 * 7919, s);
        let stoff = |r: &mut Renderer, t: Option<TextureRef>, c: [f32; 3]| -> gpu::Result<MaterialId> {
            let mut m = Material::color(c[0], c[1], c[2]);
            (m.base_color_texture, m.roughness) = (t, 0.95);
            let mut d = MaterialDesc::new(m);
            d.double_sided = true;
            r.add_material_desc(&d)
        };
        let moos = malen(r, &|u, v| { let k = 0.8 + 0.35 * koern(u, v, 64.0, 1); if koern(u, v, 9.0, 2) > 0.36 { [0.30 * k, 0.38 * k, 0.16 * k] } else { [0.36 * k, 0.30 * k, 0.22 * k] } })?;
        let schnitt = malen(r, &|u, v| { let (x, y) = (u - 0.5, v - 0.5); let d = landstrich::math::sqrt(x * x + y * y); let k = 0.90 + 0.10 * sin(d * 150.0) + 0.06 * koern(u, v, 64.0, 3); if d > 0.45 { [0.34, 0.26, 0.18] } else { [0.72 * k, 0.58 * k, 0.40 * k] } })?;
        let erde = malen(r, &|u, v| { let k = 0.74 + 0.40 * koern(u, v, 64.0, 4) + 0.12 * koern(u, v, 13.0, 5); [0.36 * k, 0.27 * k, 0.19 * k] })?;
        let fels = malen(r, &|u, v| { let k = 0.80 + 0.22 * koern(u, v, 64.0, 6) + 0.16 * koern(u, v, 7.0, 7); if koern(u, v, 11.0, 8) > 0.80 { [0.34 * k, 0.37 * k, 0.24 * k] } else { [0.44 * k, 0.42 * k, 0.385 * k] } })?;
        let stroh = malen(r, &|u, v| { let k = 0.72 + 0.34 * wuerfel(floor_i(v * 128.0) as u32 * 31 + floor_i(u * 14.0) as u32, 9) + 0.10 * koern(u, v, 64.0, 10); [0.74 * k, 0.62 * k, 0.36 * k] })?;
        let tuch = malen(r, &|u, v| { let k = 0.8 + 0.2 * koern(u, v, 64.0, 11); if koern(u, v, 4.0, 12) > 0.8 { [0.42 * k, 0.30 * k, 0.20 * k] } else { [0.25 * k, 0.27 * k, 0.32 * k] } })?;
        let brett = malen(r, &|u, v| {
            // (boards beside each other along u, weathered, a knot here and there)
            let n = floor_i(v * 5.0);
            let rille = { let t = v * 5.0 - n as f32; if t < 0.05 { 0.45 } else { 1.0 } };
            let k = rille * (0.80 + 0.22 * wuerfel(n as u32, 13) + 0.14 * wuerfel(floor_i(u * 9.0) as u32 * 7 + floor_i(v * 64.0) as u32 * 131, 14) + 0.06 * koern(u, v, 64.0, 15));
            [0.46 * k, 0.40 * k, 0.325 * k]
        })?;
        let bunt = malen(r, &|u, v| { let k = 0.92 + 0.10 * koern(u, v, 32.0, 16); let c = [[0.62, 0.70, 0.74], [0.78, 0.66, 0.30], [0.70, 0.36, 0.26], [0.76, 0.75, 0.68], [0.36, 0.52, 0.42], [0.32, 0.45, 0.62]][(u * 6.0) as usize % 6]; c.map(|c: f32| c * k) })?;
        let stoffe = alloc::vec![rinden[0], rinden[1], stoff(r, Some(moos), [1.0; 3])?, stoff(r, Some(schnitt), [1.0; 3])?, stoff(r, Some(erde), [1.0; 3])?, stoff(r, Some(fels), [1.0; 3])?, blaetter, stoff(r, Some(stroh), [1.0; 3])?, stoff(r, None, [0.16, 0.16, 0.16])?, blaetter, stoff(r, Some(tuch), [1.0; 3])?, stoff(r, Some(brett), [1.0; 3])?, stoff(r, Some(bunt), [1.0; 3])?, stoff(r, None, [0.30, 0.295, 0.24])?];
        debug_assert!(stoffe.len() == STOFFE);
        let mut modelle = Vec::with_capacity(ALLE.len());
        for n in ALLE {
            let mut v = Vec::new();
            for (s, mut m) in modell(n) {
                crate::bild_weite::richten(&mut m);
                let mesh = netz_hin(r, &m)?;
                if s == S::Zaundraht as u8 {
                    // (thinner than a pixel after a few steps, and then a row of dark strokes over the field behind: from 12 m and from 20 m on thicker,
                    // about as broad as a pixel, from 40 m on only the posts stand there)
                    let mut dicker = |um: f32| -> gpu::Result<MeshId> {
                        let mut d = m.clone();
                        for (p, n) in d.0.iter_mut().zip(&d.1) {
                            *p = core::array::from_fn(|k| p[k] + um * n[k]);
                        }
                        netz_hin(r, &d)
                    };
                    let (a, b) = (dicker(0.006)?, dicker(0.014)?);
                    r.set_lods(mesh, &[Lod { mesh: Some(a), below: 0.22 }, Lod { mesh: Some(b), below: 0.135 }, Lod { mesh: None, below: 0.068 }])?;
                    r.set_lod_band(mesh, 0.4)?;
                    v.push((mesh, s));
                    continue;
                }
                r.set_lods(mesh, &[Lod { mesh: None, below: 0.0045 }])?;
                v.push((mesh, s));
            }
            modelle.push(v);
        }
        let lage = |mass, rechnen, art| Lage { mass, rechnen, strom: Strom::neu(art, 0), kacheln: BTreeMap::new() };
        Ok(Kleinkram { modelle, stoffe, lagen: [lage(HOCH, hohes, Art::Hohes), lage(NAH, niedriges, Art::Kleines)], um: BTreeMap::new() })
    }

    /// (for the measurements)
    pub fn fehlt(&self, auge: Vec3, hoch: f64) -> [usize; 3] {
        let mut out = [0; 3];
        for l in &self.lagen {
            let v = super::super::zaehlen(auge, l.mass[0], l.mass[1], hoch, &|n| l.kacheln.contains_key(&n));
            for (o, v) in out.iter_mut().zip(v) {
                *o += v;
            }
        }
        out
    }

    pub fn wartet(&self) -> usize {
        self.lagen.iter().map(|l| l.strom.warten.len()).sum()
    }

    pub fn zahl(&self) -> usize {
        self.lagen.iter().flat_map(|l| l.kacheln.values()).map(|k| k.len()).sum()
    }

    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass) -> gpu::Result<()> {
        let mut frei = if sofort { usize::MAX } else { JE_BILD };
        for l in &mut self.lagen {
            let [seite, weit, zu_weit] = l.mass;
            let weg = |(i, k): Nr| b.weg(X0 + i as f64 * seite, Z0 + k as f64 * seite, seite);
            let fort: Vec<Nr> = l.kacheln.keys().copied().filter(|&n| weg(n) > zu_weit).collect();
            for n in fort {
                if frei == 0 {
                    break;
                }
                for id in l.kacheln.remove(&n).into_iter().flatten().flat_map(|t| t.1) {
                    s.remove(id)?;
                    frei = frei.saturating_sub(1);
                }
            }
            let soll: Vec<(Nr, f32)> = ringe(b.auge, weit + 300.0, seite).filter(|q| !l.kacheln.contains_key(q)).filter_map(|q| {
                let (x, z) = (X0 + q.0 as f64 * seite, Z0 + q.1 as f64 * seite);
                (b.weg_bald(x, z, seite, 3.0) < weit).then(|| (q, b.fehlt(x, z, seite, if seite > 100.0 { 2.0 } else { 0.5 })))
            }).collect();
            {
                let (land, f) = (w.l, l.rechnen);
                l.strom.weiter(sch, soll, sofort, move |n| f(land, n));
            }
            l.strom.warten.sort_by(|a, b| weg(b.0).total_cmp(&weg(a.0)));
            while frei > 0 && zeit.frei() {
                let Some((n, k)) = l.strom.warten.pop() else { break };
                if weg(n) > zu_weit {
                    continue;
                }
                let mut da = Vec::with_capacity(k.len());
                for st in k {
                    let t = st.lage(self.um.get(&stelle(st.t.pos[0], st.t.pos[2])));
                    let ids = self.modelle[st.was as usize].iter().map(|&(mesh, stoff)| s.add(Instance { mesh, material: self.stoffe[stoff as usize], transform: t })).collect::<gpu::Result<Vec<_>>>()?;
                    frei = frei.saturating_sub(ids.len().max(1));
                    da.push((st, ids));
                }
                l.kacheln.insert(n, da);
            }
        }
        Ok(())
    }

    /// a vehicle went over a place, `r` m to each side, the way `hin` (x, z; a unit): what is light there falls or is pressed flat, and stays so
    pub fn ueberfahren(&mut self, s: &mut Scene, x: f64, z: f64, r: f64, hin: [f64; 2]) -> gpu::Result<()> {
        for l in &self.lagen {
            let seite = l.mass[0];
            let n = |v: f64, o: f64| floor_i(((v - o) / seite) as f32);
            for k in n(z - r - 5.0, Z0)..=n(z + r + 5.0, Z0) {
                for i in n(x - r - 5.0, X0)..=n(x + r + 5.0, X0) {
                    for (st, ids) in l.kacheln.get(&(i, k)).map_or(&[][..], |v| &v[..]) {
                        let art = st.was.haelt();
                        if art == Haelt::Steht {
                            continue;
                        }
                        // (how far it reaches along itself: a fence's piece, a gate)
                        let halb = match st.was { M::Zaun => 1.5, M::Tor => 4.5, M::Bienen => 2.2, M::Raufe | M::Traenke => 1.0, M::Hochsitz => 0.8, _ => 0.4 } * st.t.scale[0] as f64;
                        let (dx, dz) = (st.t.pos[0] - x, st.t.pos[2] - z);
                        // (the model's x in the world)
                        let [qx, qy, qz, qw] = st.t.rot.map(f64::from);
                        let (ax, az) = (1.0 - 2.0 * (qy * qy + qz * qz), 2.0 * (qx * qz - qy * qw));
                        let t = (-(dx * ax + dz * az)).clamp(-halb, halb);
                        let (px, pz) = (dx + t * ax, dz + t * az);
                        if px * px + pz * pz > r * r {
                            continue;
                        }
                        let nr = stelle(st.t.pos[0], st.t.pos[2]);
                        if self.um.contains_key(&nr) {
                            continue;
                        }
                        self.um.insert(nr, hin.map(|v| v as f32));
                        let t = st.lage(self.um.get(&nr));
                        for id in ids {
                            s.set_transform(*id, &t)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// (a new game) everything stands again
    pub fn aufrichten(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if core::mem::take(&mut self.um).is_empty() {
            return Ok(());
        }
        for (st, ids) in self.lagen.iter().flat_map(|l| l.kacheln.values()).flatten() {
            for id in ids {
                s.set_transform(*id, &st.t)?;
            }
        }
        Ok(())
    }
}

/// (pictures, tests) one of each thing on the fields and at the woods' edges: its name, where it stands, the way of its x; `wurf` another one each time
pub fn beispiele(l: &'static landstrich::Landstrich, wurf: u32) -> Vec<(&'static str, [f64; 3], [f64; 2])> {
    let mut fehlt = alloc::vec![(M::Tor, "tor"), (M::Hochsitz, "hochsitz"), (M::Raufe, "raufe"), (M::Traenke, "traenke"), (M::Bienen, "bienen"), (M::Lesehaufen, "lesehaufen"), (M::Scheuche, "scheuche"), (M::Rundballen, "rundballen"), (M::Zaun, "zaun")];
    let mut out = Vec::new();
    for n in 0..60_000u32 {
        if fehlt.is_empty() {
            break;
        }
        let h = hash2(n as i32, wurf as i32, 0xD1);
        let (x, z) = (90_000.0 * unit(h, 0) as f64 - 2000.0, 54_000.0 * unit(h, 1) as f64 - 27_000.0);
        if am_platz(x, z) {
            continue;
        }
        let nr = |m: [f64; 3]| (floor_i(((x - X0) / m[0]) as f32), floor_i(((z - Z0) / m[0]) as f32));
        for t in hohes(l, nr(HOCH)).into_iter().chain(niedriges(l, nr(NAH))) {
            if let Some(k) = fehlt.iter().position(|f| f.0 == t.was) {
                let [qx, qy, qz, qw] = t.t.rot.map(f64::from);
                out.push((fehlt.remove(k).1, t.t.pos, [1.0 - 2.0 * (qy * qy + qz * qz), 2.0 * (qx * qz - qy * qw)]));
            }
        }
    }
    out
}

/// which barks it wants (../baeume)
pub const RINDEN: [Rinde; 2] = [Rinde::Fichte, Rinde::Buche];
