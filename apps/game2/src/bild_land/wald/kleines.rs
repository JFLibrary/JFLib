// bild_land/wald/kleines -- what lies on the ground of the woods, on clearings, at the tree line: stumps, logs, trees a storm laid down, stacks of
// timber beside the ways, brushwood, boulders, ant hills (landstrich's baeume.rs says where); on the fields bales, along pastures fences.  Each a
// mesh made here, put in within WEIT of the eye square by square

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::baeume::Kleinart;
use landstrich::geo;
use landstrich::math::{cos, sin};
use landstrich::noise::{floor_i, hash2, unit};
use landstrich::typen::{Decke, Frucht};
use physics::math::sqrt;
use physics::Vec3;
use render3d::{Instance, InstanceId, Lod, Material, MaterialDesc, MaterialId, MeshId, Renderer, Sampling, Scene, TextureData, TextureRef, Transform};

use super::super::baeume::blatt::{self, Rinde};
use super::super::baeume::wuchs::{nadelbaum, Nadel};
use super::super::haeuser::form::{einheit, wuerfel, V};
use super::super::{am_platz, boden, netz_hin, Welt, X0, X1, Z0, Z1};
use super::strom::{Nr, Strom};
use crate::bild_weite::Netz;

const SEITE: f64 = 50.0;
const WEIT: f64 = 170.0;
const FORT: f64 = 215.0;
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
}
const MODELLE: usize = M::Scheuche as usize + 1;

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
}
const STOFFE: usize = S::Stoff as usize + 1;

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
            let t = nadelbaum(&Nadel { hoch: 1.0, ab: 0.42, breit: 0.085, spitz: 0.8, stamm: 0.0072, je: 0.030, zahl: 4, unten: -0.2, oben: 0.8, haengt: 0.5, feld: blatt::F_FICHTE, vorhang: false, duerr: 0 }, 77, 1);
            for (s, m) in [(S::Rinde, t.holz), (S::Nadeln, t.laub)] {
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
                b.walze(S::Draht, None, [-1.5, y, 0.05], [1.5, y, 0.05], [0.0045, 0.0045], 3, 1.0);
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

pub struct Kleinkram {
    modelle: Vec<Vec<(MeshId, u8)>>,
    stoffe: Vec<MaterialId>,
    strom: Strom<Vec<Stelle>>,
    kacheln: BTreeMap<Nr, Vec<InstanceId>>,
}

/// turned about the vertical so that +x looks to (c, s) in (x, z), then leaned with the ground
fn drehung(hin: (f32, f32), n: Vec3) -> [f32; 4] {
    let q = physics::Quat::from_axis_angle(Vec3::Y, -physics::math::atan2(hin.1 as f64, hin.0 as f64));
    let achse = Vec3::Y.cross(n);
    let w = physics::math::atan2(achse.length(), n.y);
    let q = if w > 1e-4 { physics::Quat::from_axis_angle(achse.normalize_or_zero(), w).mul(q) } else { q };
    [q.x as f32, q.y as f32, q.z as f32, q.w as f32]
}

fn rechnen(w: &Welt, (i, k): Nr) -> Vec<Stelle> {
    let l = w.l;
    let (x0, z0) = ((X0 + i as f64 * SEITE) as f32, (Z0 + k as f64 * SEITE) as f32);
    let kasten = [x0, z0, x0 + SEITE as f32, z0 + SEITE as f32];
    let (mut out, mut zaeune) = (Vec::new(), Vec::new());
    let normale = |x: f64, z: f64, d: f64| Vec3::new(boden(l, x - d, z) - boden(l, x + d, z), 2.0 * d, boden(l, x, z - d) - boden(l, x, z + d)).normalize_or_zero();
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
    // ---- bales on stubble and mown meadows, a scarecrow here and there, fences round pastures
    for n in l.fluren.korb.kasten([kasten[0] - 3.0, kasten[1] - 3.0, kasten[2] + 3.0, kasten[3] + 3.0]) {
        let f = &l.fluren.felder[n as usize];
        let e = l.fluren.ecken(f);
        let g = geo::kasten(e);
        if g[0] > kasten[2] || g[2] < kasten[0] || g[1] > kasten[3] || g[3] < kasten[1] || am_platz(g[0] as f64, g[1] as f64) {
            continue;
        }
        let wurf = hash2(n as i32, 17, 0x6D1);
        let innen = |x: f32, z: f32| x >= kasten[0] && x < kasten[2] && z >= kasten[1] && z < kasten[3];
        let frei = |x: f32, z: f32, r: f32| l.netz.nah(x, z, 0.0) > r && l.fluren.pfad(x, z) > r && !l.wasser.nass(x, z, r) && l.fluren.decke(x, z) != Decke::Ort;
        if f.frucht == Frucht::Stoppel && unit(wurf, 0) < 0.65 {
            // (they lie where the press let them go: along its ways)
            let (r, q) = (f.reihe, (-f.reihe.1, f.reihe.0));
            for a in -40..40 {
                for b in -40..40 {
                    let h = hash2(a, b, wurf);
                    let (p, s) = (a as f32 * 27.0 + 16.0 * unit(h, 0), b as f32 * 13.0 + 1.5 * unit(h, 1));
                    let m = geo::mitte(e);
                    let (x, z) = (m.0 + p * r.0 + s * q.0, m.1 + p * r.1 + s * q.1);
                    if innen(x, z) && geo::drin(e, x, z) && unit(h, 2) > 0.25 && frei(x, z, 2.5) {
                        let w = 6.28 * unit(h, 3);
                        hin(M::Rundballen, x, z, (cos(w), sin(w)), [1.0; 3], true, 0.04);
                    }
                }
            }
        }
        if matches!(f.frucht, Frucht::Weizen | Frucht::Mais | Frucht::Kohl | Frucht::Kartoffeln | Frucht::Gerste) && unit(wurf, 1) < 0.05 {
            let m = geo::mitte(e);
            if innen(m.0, m.1) && frei(m.0, m.1, 4.0) {
                hin(M::Scheuche, m.0, m.1, f.reihe, [1.12; 3], false, 0.0);
            }
        }
        if f.frucht == Frucht::Weide {
            for j in 0..e.len() {
                let (a, b) = (e[j], e[(j + 1) % e.len()]);
                let lang = landstrich::math::sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
                let zahl = (lang / 3.0 + 0.5) as i32;
                let r = ((b.0 - a.0) / lang.max(0.1), (b.1 - a.1) / lang.max(0.1));
                for q in 0..zahl {
                    let t = (q as f32 + 0.5) / zahl as f32;
                    let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    // (a gap for the gate)
                    if innen(x, z) && !(j == 0 && (q - zahl / 2).abs() < 2) && frei(x, z, 0.6) {
                        let n = normale(x as f64, z as f64, 1.5);
                        // (leaned along the fence alone: its posts stand upright across)
                        let steigt = -(n.x * r.0 as f64 + n.z * r.1 as f64) / n.y.max(0.2);
                        let q = physics::Quat::from_axis_angle(Vec3::Y, -physics::math::atan2(r.1 as f64, r.0 as f64)).mul(physics::Quat::from_axis_angle(Vec3::Z, physics::math::atan2(steigt, 1.0)));
                        zaeune.push(Stelle { was: M::Zaun, t: Transform { pos: [x as f64, boden(l, x as f64, z as f64), z as f64], rot: [q.x as f32, q.y as f32, q.z as f32, q.w as f32], scale: [lang / zahl as f32 / 3.0, 1.0, 1.0] } });
                    }
                }
            }
        }
    }
    out.append(&mut zaeune);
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
        let stoffe = alloc::vec![rinden[0], rinden[1], stoff(r, Some(moos), [1.0; 3])?, stoff(r, Some(schnitt), [1.0; 3])?, stoff(r, Some(erde), [1.0; 3])?, stoff(r, Some(fels), [1.0; 3])?, blaetter, stoff(r, Some(stroh), [1.0; 3])?, stoff(r, None, [0.16, 0.16, 0.16])?, blaetter, stoff(r, Some(tuch), [1.0; 3])?];
        debug_assert!(stoffe.len() == STOFFE);
        let mut modelle = Vec::with_capacity(MODELLE);
        for n in [M::Stumpf, M::Stamm, M::Moosstamm, M::Windwurf, M::Polter, M::Reisig, M::Stein1, M::Stein2, M::Stein3, M::Ameisen, M::Rundballen, M::Zaun, M::Scheuche] {
            let mut v = Vec::new();
            for (s, mut m) in modell(n) {
                crate::bild_weite::richten(&mut m);
                let mesh = netz_hin(r, &m)?;
                r.set_lods(mesh, &[Lod { mesh: None, below: 0.0045 }])?;
                v.push((mesh, s));
            }
            modelle.push(v);
        }
        Ok(Kleinkram { modelle, stoffe, strom: Strom::default(), kacheln: BTreeMap::new() })
    }

    pub fn wartet(&self) -> usize {
        self.strom.wartet()
    }

    pub fn zahl(&self) -> usize {
        self.kacheln.values().map(|k| k.len()).sum()
    }

    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, auge: Vec3, hoch: f64, sofort: bool) -> gpu::Result<()> {
        let weg = |(i, k): Nr| {
            let (x, z) = (X0 + i as f64 * SEITE, Z0 + k as f64 * SEITE);
            let (a, b) = ((x - auge.x).max(auge.x - x - SEITE).max(0.0), (z - auge.z).max(auge.z - z - SEITE).max(0.0));
            sqrt(a * a + b * b + hoch * hoch)
        };
        let mut frei = if sofort { usize::MAX } else { JE_BILD };
        let fort: Vec<Nr> = self.kacheln.keys().copied().filter(|&n| weg(n) > FORT).collect();
        for n in fort {
            if frei == 0 {
                break;
            }
            if let Some(k) = self.kacheln.remove(&n) {
                for id in &k {
                    s.remove(*id)?;
                }
                frei = frei.saturating_sub(k.len());
            }
        }
        if hoch > WEIT {
            self.strom.warten.clear();
            return Ok(());
        }
        let n = (WEIT / SEITE) as i32 + 2;
        let (a, b) = (((auge.x - X0) / SEITE) as i32, ((auge.z - Z0) / SEITE) as i32);
        let (nx, nz) = (((X1 - X0) / SEITE) as i32, ((Z1 - Z0) / SEITE) as i32);
        let mut soll: Vec<(Nr, f64)> = ((b - n).max(0)..=(b + n).min(nz - 1)).flat_map(|k| ((a - n).max(0)..=(a + n).min(nx - 1)).map(move |i| (i, k))).filter(|q| !self.kacheln.contains_key(q)).map(|q| (q, weg(q))).filter(|q| q.1 < WEIT).collect();
        soll.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        let nummern: Vec<Nr> = soll.iter().map(|q| q.0).collect();
        {
            let w = w.clone();
            self.strom.weiter(&nummern, 12, sofort, move |n| rechnen(&w, n));
        }
        while frei > 0 {
            let Some((n, k)) = self.strom.warten.pop() else { break };
            let mut ids = Vec::new();
            for st in &k {
                for &(mesh, stoff) in &self.modelle[st.was as usize] {
                    ids.push(s.add(Instance { mesh, material: self.stoffe[stoff as usize], transform: st.t })?);
                }
            }
            frei = frei.saturating_sub(ids.len().max(1));
            self.kacheln.insert(n, ids);
        }
        Ok(())
    }
}

/// which barks it wants (../baeume)
pub const RINDEN: [Rinde; 2] = [Rinde::Fichte, Rinde::Buche];
