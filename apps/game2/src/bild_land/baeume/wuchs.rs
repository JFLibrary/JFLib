// bild_land/baeume/wuchs -- how the trees grow: their meshes, in metres, the foot at the origin.  Wood and leaves apart (a bark that repeats, cards
// with twigs on them); each tree in three steps of fineness of the same shape
//
//   Bau         the mesh under way: tubes for what is wood, cards for what is green.  A card's u carries in its whole number how deep in the crown it
//               hangs (render3d's Leaves::step)
//   laubbaum    a trunk that parts, boughs, on their ends clumps of twigs
//   nadelbaum   a trunk to the top, whorls of boughs round it
//   weide, busch, tot

use alloc::vec::Vec;

use landstrich::math::{cos, sin};

use super::blatt::*;
use crate::bild_land::haeuser::form::{einheit, kreuz, mal, minus, mitte, plus, punkt, wuerfel, wurzel, V};
use crate::bild_weite::Netz;

/// steps of fineness
pub const STUFEN: usize = 3;
const TAU: f32 = core::f32::consts::TAU;

#[derive(Default)]
pub struct Baumnetz {
    pub holz: Netz,
    pub laub: Netz,
}

struct Bau {
    n: Baumnetz,
    salz: u32,
    z: u32,
}

fn ecke(feld: u8, x: f32, y: f32, tief: u8) -> [f32; 2] {
    let e = |v: f32| 0.008 + 0.984 * v;
    [(feld % 4) as f32 * 0.25 + e(x) * 0.25 + tief as f32, (feld / 4) as f32 * 0.25 + e(y) * 0.25]
}

/// a direction square to d and as level as can be
fn quer(d: V) -> V {
    einheit(kreuz(if d[1].abs() > 0.96 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, d))
}

impl Bau {
    fn neu(salz: u32) -> Bau {
        Bau { n: Baumnetz::default(), salz: salz.wrapping_mul(7919), z: 0 }
    }

    /// (the same numbers in every step: the shape stays)
    fn w(&mut self, a: f32, b: f32) -> f32 {
        self.z += 1;
        a + (b - a) * wuerfel(self.salz.wrapping_add(self.z), 710)
    }

    fn richtung(&mut self) -> V {
        let (a, y) = (self.w(0.0, TAU), self.w(-1.0, 1.0));
        let r = wurzel((1.0 - y * y).max(0.0));
        [r * cos(a), y, r * sin(a)]
    }

    /// a tube through points, each with its radius
    fn rohr(&mut self, p: &[(V, f32)], seiten: usize) {
        let m = &mut self.n.holz;
        let o = m.0.len() as u32;
        // (whole repeats of the bark round it, some 1.1 m each)
        let um = ((TAU * p[0].1 / 1.1 + 0.5) as i32).max(1) as f32;
        let mut u = quer(einheit(minus(p[1].0, p[0].0)));
        let mut weg = 0.0;
        for i in 0..p.len() {
            let (a, b) = (p[i.saturating_sub(1)].0, p[(i + 1).min(p.len() - 1)].0);
            let d = einheit(minus(b, a));
            u = einheit(minus(u, mal(d, punkt(u, d))));
            let t = kreuz(d, u);
            if i > 0 {
                let e = minus(p[i].0, p[i - 1].0);
                weg += wurzel(punkt(e, e));
            }
            for k in 0..=seiten {
                let w = k as f32 * TAU / seiten as f32;
                let e = plus(mal(u, cos(w)), mal(t, sin(w)));
                m.0.push(plus(p[i].0, mal(e, p[i].1)));
                m.1.push(e);
                m.2.push([um * k as f32 / seiten as f32, -weg / 1.1]);
            }
        }
        let s = seiten as u32 + 1;
        for i in 0..p.len() as u32 - 1 {
            for k in 0..seiten as u32 {
                let a = o + i * s + k;
                m.3.extend([a, a + 1, a + s, a + 1, a + s + 1, a + s]);
            }
        }
    }

    /// four corners (from below on the left round: left below, right below, right above, left above) with a piece of a field on them
    fn viereck(&mut self, p: [V; 4], n: [V; 4], feld: u8, u: [f32; 2], v: [f32; 2], tief: u8) {
        let m = &mut self.n.laub;
        let k = m.0.len() as u32;
        m.0.extend(p);
        m.1.extend(n);
        m.2.extend([ecke(feld, u[0], v[0], tief), ecke(feld, u[1], v[0], tief), ecke(feld, u[1], v[1], tief), ecke(feld, u[0], v[1], tief)]);
        m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    /// a card: the middle of its lower edge, along it to its upper one, half its breadth
    fn karte(&mut self, fuss: V, auf: V, halb: V, n: V, feld: u8, tief: u8) {
        let o = plus(fuss, auf);
        self.viereck([minus(fuss, halb), plus(fuss, halb), plus(o, halb), minus(o, halb)], [n; 4], feld, [0.0, 1.0], [1.0, 0.0], tief);
    }

    /// a trunk's lower end: a little broader where its roots go out
    fn fuss(r: f32) -> [(V, f32); 3] {
        [([0.0, -0.5, 0.0], 1.75 * r), ([0.0, 0.12, 0.0], 1.38 * r), ([0.0, 0.75, 0.0], 1.06 * r)]
    }
}

/// what of a crown keeps the sun away: in each card the square between its edges' middles
pub fn schatten(m: &Netz) -> Netz {
    let mut out = Netz::default();
    for e in m.0.chunks_exact(4) {
        let o = out.0.len() as u32;
        for k in 0..4 {
            out.0.push(mitte(e[k], e[(k + 1) % 4], 0.5));
            out.1.push([0.0, 1.0, 0.0]);
            out.2.push([0.5, 0.5]);
        }
        out.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
    }
    out
}

/// a broad-leaved tree (m)
#[derive(Clone, Copy)]
pub struct Laub {
    pub hoch: f32,
    /// where its crown begins, its largest radius, at which share of the crown's height that is, how full it is above that (1: an ellipsoid)
    pub ab: f32,
    pub breit: f32,
    pub wo: f32,
    pub voll: f32,
    pub stamm: f32,
    /// at which share of its height the trunk parts, into how many
    pub gabel: f32,
    pub zinken: i32,
    /// clumps of twigs, cards in each, a card's size, a clump's radius
    pub klumpen: i32,
    pub je: i32,
    pub karte: f32,
    pub dick: f32,
    pub feld: u8,
    /// how steeply the boughs rise (1: as far up as out), how level its twigs lie (0 .. 1), how far they hang
    pub steil: f32,
    pub flach: f32,
    pub haengt: f32,
    /// how crooked
    pub krumm: f32,
}

fn umriss(g: &Laub, t: f32) -> f32 {
    if t < g.wo {
        let q = 1.0 - t / g.wo.max(0.01);
        g.breit * wurzel((1.0 - q * q * 0.86).max(0.0))
    } else {
        let q = (t - g.wo) / (1.0 - g.wo);
        g.breit * (g.voll * wurzel((1.0 - q * q).max(0.0)) + (1.0 - g.voll) * (1.0 - q)).max(0.03)
    }
}

pub fn laubbaum(g: &Laub, salz: u32, grob: usize) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let h = g.hoch;
    let hk = h - g.ab;
    // ---- the trunk, its parts
    let seiten = [9usize, 6, 4][grob];
    let mut achse: Vec<(V, f32)> = Bau::fuss(g.stamm).to_vec();
    let yg = g.gabel * h;
    let schief = [b.w(-0.035, 0.035) * h, b.w(-0.035, 0.035) * h];
    let am = |t: f32| [schief[0] * t * t, yg * t, schief[1] * t * t];
    for i in 1..=4 {
        let t = i as f32 / 4.0;
        let mut p = am(t);
        if i < 4 {
            p[0] += b.w(-1.0, 1.0) * g.krumm;
            p[2] += b.w(-1.0, 1.0) * g.krumm;
        }
        if p[1] > 1.0 {
            achse.push((p, g.stamm * (1.0 - 0.36 * t)));
        }
    }
    b.rohr(&achse, seiten);
    let gabel = achse[achse.len() - 1];
    // (its parts: each up to near the top or into the crown's side)
    let mut leiter: Vec<Vec<(V, f32)>> = Vec::new();
    let a0 = b.w(0.0, TAU);
    for i in 0..g.zinken.max(1) {
        let w = a0 + i as f32 * TAU / g.zinken.max(1) as f32 + b.w(-0.35, 0.35);
        let (weit, hoch) = if g.zinken <= 1 { (0.0, 0.93 * h) } else { (g.breit * b.w(0.34, 0.62), g.ab + hk * b.w(0.66, 0.90)) };
        let e = [gabel.0[0] + weit * cos(w), hoch, gabel.0[2] + weit * sin(w)];
        let r = gabel.1 * if g.zinken <= 1 { 1.0 } else { 0.92 / wurzel(g.zinken as f32) + 0.12 };
        let mut v = alloc::vec![(gabel.0, r)];
        for k in 1..=3 {
            let t = k as f32 / 3.0;
            let mut p = mitte(gabel.0, e, t);
            // (first outwards, then up)
            let bogen = weit * 0.55 * t * (1.0 - t) + if k < 3 { b.w(-1.0, 1.0) * g.krumm } else { 0.0 };
            p[0] += bogen * cos(w);
            p[2] += bogen * sin(w);
            v.push((p, r * (1.0 - 0.84 * t)));
        }
        b.rohr(&v, seiten.saturating_sub(2).max(3));
        leiter.push(v);
    }
    // ---- where the clumps are: over the crown's outside, some inside
    let mut summe = [0.0f32; 33];
    for i in 0..32 {
        summe[i + 1] = summe[i] + umriss(g, (i as f32 + 0.5) / 32.0);
    }
    let kmitte = [0.6 * schief[0], g.ab + 0.42 * hk, 0.6 * schief[1]];
    for i in 0..g.klumpen {
        let s = (i as f32 + b.w(0.1, 0.9)) / g.klumpen as f32 * summe[32];
        let q = summe.iter().position(|v| *v > s).unwrap_or(32).max(1);
        let t = ((q as f32 - 1.0 + (s - summe[q - 1]) / (summe[q] - summe[q - 1]).max(1e-6)) / 32.0).clamp(0.02, 0.985);
        let w = i as f32 * 2.399_963 + b.w(-0.4, 0.4);
        let r = umriss(g, t) * if i % 5 == 4 { b.w(0.25, 0.55) } else { b.w(0.70, 0.96) };
        let k = b.w(0.0, 1.0);
        let c = [schief[0] * t + r * cos(w), g.ab + t * hk + (k - 0.5) * 0.5 * g.dick, schief[1] * t + r * sin(w)];
        // ---- the bough that bears it, from the part of the trunk that is nearest to it
        let mut best = (f32::MAX, gabel.0, gabel.1);
        for l in leiter.iter().map(|l| &l[..]).chain([&achse[2..]]) {
            for x in l.windows(2) {
                for z in 0..3 {
                    let p = mitte(x[0].0, x[1].0, z as f32 / 3.0);
                    let d = minus(c, p);
                    let weg = wurzel(d[0] * d[0] + d[2] * d[2]);
                    // (it leaves the trunk below where it ends)
                    let tief = d[1] - g.steil * weg;
                    let k = weg + 1.6 * tief.abs() + if p[1] < 0.85 * g.ab { 6.0 } else { 0.0 };
                    if k < best.0 {
                        best = (k, p, x[0].1 + (x[1].1 - x[0].1) * z as f32 / 3.0);
                    }
                }
            }
        }
        let ast = b.w(0.0, 1.0);
        if grob == 0 || grob == 1 && i % 2 == 0 {
            let lang = { let d = minus(c, best.1); wurzel(punkt(d, d)) };
            let r0 = (0.016 * lang + 0.012).min(0.62 * best.2);
            let mut m = mitte(best.1, c, 0.5);
            m[1] -= 0.07 * lang * (1.0 - g.haengt);
            m[0] += (ast - 0.5) * 0.14 * lang;
            if grob == 0 {
                b.rohr(&[(best.1, r0), (m, 0.62 * r0), (c, 0.22 * r0)], if r0 > 0.05 { 5 } else { 3 });
            } else {
                b.rohr(&[(best.1, r0), (c, 0.25 * r0)], 3);
            }
        }
        // ---- its twigs: they go out from its end to all sides, outwards most
        let von = einheit(minus(c, mitte(best.1, kmitte, 0.3)));
        let dick = g.dick * b.w(0.82, 1.22);
        for k in 0..g.je {
            let (z1, z2, z3, z4) = (b.richtung(), b.w(0.0, 1.0), b.w(0.0, 1.0), b.w(0.0, 1.0));
            let (dreh, gr) = (b.w(-1.0, 1.0), b.w(0.80, 1.20));
            // (coarser: fewer and larger ones, always the same)
            let je = [g.je, (g.je * 2 + 4) / 5, (g.je * 4 + 24) / 25][grob];
            if k >= je {
                continue;
            }
            let gross = g.karte * gr * [1.0, 1.48, 2.20][grob];
            let mut auf = einheit([1.05 * z1[0] + 0.75 * von[0], 0.85 * z1[1] + 0.55 * von[1] - g.haengt, 1.05 * z1[2] + 0.75 * von[2]]);
            if g.flach > 0.0 {
                auf = einheit([auf[0], auf[1] * (1.0 - 0.75 * g.flach), auf[2]]);
            }
            let fuss = plus(plus(c, mal(auf, -0.38 * gross * (1.0 - 0.3 * z2))), mal(z1, 0.42 * dick * z3));
            // (its breadth: level for twigs that lie in layers, else as it comes)
            let q = quer(auf);
            let oben = kreuz(q, auf);
            let s = dreh * (1.0 - g.flach) * 1.5;
            let halb = plus(mal(q, cos(s)), mal(oben, sin(s)));
            let ort = plus(fuss, mal(auf, 0.5 * gross));
            let d = minus(ort, kmitte);
            let aus = einheit([d[0] / g.breit, d[1] / (0.55 * hk), d[2] / g.breit]);
            let n = einheit([0.70 * aus[0] + 0.30 * auf[0], 0.62 * aus[1] + 0.22 * auf[1] + 0.36, 0.70 * aus[2] + 0.30 * auf[2]]);
            // (how deep it hangs: from the outside inwards, under its clump, low in the crown)
            let ty = ((ort[1] - g.ab) / hk).clamp(0.0, 1.0);
            let aussen = wurzel(d[0] * d[0] + d[2] * d[2]) / umriss(g, ty).max(0.3);
            let tief = 3.4 * (1.0 - aussen).clamp(0.0, 1.0) + 1.3 * (0.5 - 0.5 * (ort[1] - c[1]) / dick).clamp(0.0, 1.0) + 1.5 * (1.0 - ty) + 0.9 * z4 - 0.7;
            b.karte(fuss, mal(auf, gross), mal(halb, 0.5 * gross), n, g.feld, tief.clamp(0.0, 6.0) as u8);
        }
    }
    b.n
}

/// a conifer (m)
#[derive(Clone, Copy)]
pub struct Nadel {
    pub hoch: f32,
    pub ab: f32,
    /// its longest boughs, how pointed it is (1: a cone; more: its flanks hollow)
    pub breit: f32,
    pub spitz: f32,
    pub stamm: f32,
    /// metres from whorl to whorl, boughs in one
    pub je: f32,
    pub zahl: i32,
    /// how the lowest and the highest boughs rise (m a metre), how far their ends sink
    pub unten: f32,
    pub oben: f32,
    pub haengt: f32,
    pub feld: u8,
    pub vorhang: bool,
    /// dead twigs on the trunk below the crown
    pub duerr: i32,
}

pub fn nadelbaum(g: &Nadel, salz: u32, grob: usize) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let h = g.hoch;
    let schief = [b.w(-0.012, 0.012) * h, b.w(-0.012, 0.012) * h];
    let am = |y: f32| { let t = (y / h).max(0.0); [schief[0] * t, y, schief[1] * t] };
    let mut achse: Vec<(V, f32)> = Bau::fuss(g.stamm).to_vec();
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        if t * h > 1.0 {
            achse.push((am(t * h * 0.97), (g.stamm * (1.0 - t) + 0.012).max(0.012)));
        }
    }
    b.rohr(&achse, [9usize, 6, 4][grob]);
    let hk = h - g.ab;
    // ---- the dead twigs below
    for i in 0..g.duerr {
        let (t, w, l, f) = (b.w(0.0, 1.0), b.w(0.0, TAU), b.w(0.5, 1.0), b.w(-0.35, 0.10));
        let dreh = b.w(-0.9, 0.9);
        if grob == 2 || grob == 1 && i % 3 != 0 {
            continue;
        }
        let y = 1.7 + (g.ab + 0.10 * hk - 1.7) * wurzel(t);
        let lang = (0.35 + 1.25 * y / g.ab.max(1.0)) * l;
        let d = einheit([cos(w), f, sin(w)]);
        let q = quer(d);
        let o = kreuz(q, d);
        b.karte(am(y), mal(d, lang), mal(plus(mal(q, cos(dreh)), mal(o, sin(dreh))), 0.34 * lang), einheit([d[0], 0.4, d[2]]), F_DUERR, 1);
    }
    // ---- the whorls
    let quirle = (hk / g.je) as i32;
    let mut dreh = 0.0;
    for q in 0..quirle {
        let t = (q as f32 + 0.3) / quirle as f32;
        dreh += 0.7 + b.w(-0.2, 0.2);
        // (the lowest are thin already: they get no light)
        let kurz = if g.ab > 2.0 { 0.50 + 0.50 * (t / 0.16).min(1.0) } else { 0.90 + 0.10 * (t / 0.1).min(1.0) };
        let voll = g.breit * landstrich::math::powf((1.0 - t).max(0.001), g.spitz) * kurz + 0.16;
        for i in 0..g.zahl {
            let (z0, z1, z2, z3) = (b.w(-0.28, 0.28), b.w(0.70, 1.14), b.w(-0.14, 0.14), b.w(-0.5, 0.5));
            let z4 = b.w(0.0, 1.0);
            let nr = q * g.zahl + i;
            if grob == 2 && nr % 3 != 0 || z4 < 0.05 {
                continue;
            }
            let w = dreh + i as f32 * TAU / g.zahl as f32 + z0;
            let lang = voll * z1 * [1.0, 1.04, 1.35][grob];
            let y = g.ab + t * hk + z3 * g.je * 0.8;
            let steigt = g.unten + (g.oben - g.unten) * t * t + z2;
            let aus = [cos(w), 0.0, sin(w)];
            let quer = [-sin(w), 0.0, cos(w)];
            let p0 = am(y);
            let p1 = plus(p0, plus(mal(aus, 0.52 * lang), [0.0, 0.52 * lang * steigt, 0.0]));
            let p2 = plus(p1, plus(mal(aus, 0.46 * lang), [0.0, lang * (0.46 * steigt - 0.42 * g.haengt), 0.0]));
            // (a bough is a roof: its sides hang)
            let halb = 0.44 * lang;
            let tief = 0.30 * halb * (0.35 + g.haengt);
            let seite = |p: V, s: f32, k: f32| plus(p, plus(mal(quer, s * halb * k), [0.0, -tief * k, 0.0]));
            let n = |s: f32, u: f32| einheit([aus[0] * u + quer[0] * s * 0.42, 0.80, aus[2] * u + quer[2] * s * 0.42]);
            let dunkel = 1.5 * (1.0 - t) * if g.ab > 2.0 { 1.0 } else { 0.7 };
            let (innen, vorn) = ((2.3 + dunkel + 0.8 * z4) as u8, (0.1 + dunkel + 0.8 * z4) as u8);
            if grob == 0 {
                for s in [-1.0f32, 1.0] {
                    let (u0, u1) = (0.5, 0.5 + 0.5 * s);
                    b.viereck([p0, seite(p0, s, 1.0), seite(p1, s, 1.0), p1], [n(0.0, 0.3), n(s, 0.3), n(s, 0.6), n(0.0, 0.6)], g.feld, [u0, u1], [1.0, 0.46], innen);
                    b.viereck([p1, seite(p1, s, 1.0), seite(p2, s, 1.0), p2], [n(0.0, 0.6), n(s, 0.6), n(s, 0.9), n(0.0, 0.9)], g.feld, [u0, u1], [0.46, 0.0], vorn);
                }
            } else {
                let e = mitte(p1, p2, 0.5);
                let e = plus(e, minus(e, p1));
                let m = ((innen as f32 + vorn as f32) * 0.5) as u8;
                if grob == 1 {
                    for s in [-1.0f32, 1.0] {
                        b.viereck([p0, seite(p0, s, 1.0), seite(e, s, 1.0), e], [n(0.0, 0.4), n(s, 0.4), n(s, 0.9), n(0.0, 0.9)], g.feld, [0.5, 0.5 + 0.5 * s], [1.0, 0.0], m);
                    }
                } else {
                    b.viereck([seite(p0, -1.0, 1.0), seite(p0, 1.0, 1.0), seite(e, 1.0, 1.0), seite(e, -1.0, 1.0)], [n(-1.0, 0.4), n(1.0, 0.4), n(1.0, 0.9), n(-1.0, 0.9)], g.feld, [0.0, 1.0], [1.0, 0.0], m);
                }
            }
            // ---- its twigs hang from it like a curtain
            if g.vorhang && lang > 0.7 && (grob == 0 || grob == 1 && nr % 2 == 0) {
                let (a, e) = (mitte(p0, p1, 0.25), mitte(p1, p2, 0.92));
                let u = [0.0, -0.42 * lang * (0.55 + 0.45 * g.haengt), 0.0];
                let s = if nr % 2 == 0 { 0.5 } else { -0.5 };
                let n = einheit([0.55 * aus[0] + s * quer[0], 0.42, 0.55 * aus[2] + s * quer[2]]);
                b.viereck([plus(a, u), plus(e, u), e, a], [n; 4], F_HAENGT, [0.0, 1.0], [1.0, 0.0], (innen + 1).min(6));
            }
        }
    }
    // ---- the leader
    let s = am(h - 0.9 * g.je.min(1.0));
    for k in 0..2 {
        let q = if k == 0 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        b.karte(s, [0.0, 1.05 * g.je.min(1.0) + 0.1, 0.0], mal(q, 0.24), [0.0, 1.0, 0.0], g.feld, 0);
    }
    b.n
}

/// a bush: stems out of the ground, on them twigs down to the grass
pub fn busch(hoch: f32, breit: f32, klumpen: i32, je: i32, karte: f32, feld: u8, salz: u32, grob: usize) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let kiefer = feld == F_KIEFER || feld == F_TANNE;
    for i in 0..klumpen {
        let w = i as f32 * 2.399_963 + b.w(-0.4, 0.4);
        let t = (i as f32 + 0.5) / klumpen as f32;
        // (a dome: the first ones low and far out, the last ones on top)
        let r = breit * wurzel((1.0 - t * t).max(0.0)) * b.w(0.62, 1.0);
        let y = hoch * (0.16 + 0.72 * t) * b.w(0.85, 1.12);
        let c = [r * cos(w), y, r * sin(w)];
        let ast = b.w(0.5, 1.0);
        if grob < 2 && (grob == 0 || i % 2 == 0) {
            let r0 = (0.010 + 0.007 * hoch) * ast;
            let m = [0.42 * c[0], (0.62 * y).min(0.6 * hoch), 0.42 * c[2]];
            let f = [0.07 * breit * cos(w), -0.08, 0.07 * breit * sin(w)];
            b.rohr(&[(f, r0), (m, 0.7 * r0), (c, 0.3 * r0)], 3);
        }
        for k in 0..je {
            let (z1, z2, z4) = (b.richtung(), b.w(0.0, 1.0), b.w(0.0, 1.0));
            let (dreh, gr) = (b.w(-1.4, 1.4), b.w(0.8, 1.2));
            let n_je = [je, (je * 2 + 4) / 5, (je * 4 + 24) / 25][grob];
            if k >= n_je {
                continue;
            }
            let gross = karte * gr * [1.0, 1.5, 2.2][grob];
            let aus = einheit([c[0] / breit, 0.9 * c[1] / hoch, c[2] / breit]);
            let auf = einheit([z1[0] + 0.8 * aus[0], (if kiefer { 0.55 } else { 0.25 }) + 0.7 * z1[1].abs() + 0.4 * aus[1], z1[2] + 0.8 * aus[2]]);
            let mut fuss = plus(c, mal(auf, -0.45 * gross * (1.0 - 0.4 * z2)));
            fuss[1] = fuss[1].max(-0.10);
            let q = quer(auf);
            let o = kreuz(q, auf);
            let halb = plus(mal(q, cos(dreh)), mal(o, sin(dreh)));
            let n = einheit([0.7 * aus[0] + 0.4 * auf[0], 0.5 * aus[1] + 0.45, 0.7 * aus[2] + 0.4 * auf[2]]);
            let tief = 2.6 * (1.0 - (fuss[1] + 0.5 * gross * auf[1]) / hoch).clamp(0.0, 1.0) + 0.9 * z4;
            b.karte(fuss, mal(auf, gross), mal(halb, 0.5 * gross), n, feld, tief.clamp(0.0, 6.0) as u8);
        }
    }
    b.n
}

/// a willow: a short thick trunk, boughs that arch, strands down from them
pub fn weide(hoch: f32, breit: f32, stamm: f32, salz: u32, grob: usize) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let mut achse: Vec<(V, f32)> = Bau::fuss(stamm).to_vec();
    let yg = 0.24 * hoch;
    let s = [b.w(-0.3, 0.3), b.w(-0.3, 0.3)];
    achse.push(([s[0], yg, s[1]], 0.95 * stamm));
    b.rohr(&achse, [10usize, 6, 4][grob]);
    let kopf = [s[0], yg, s[1]];
    for i in 0..30 {
        let w = i as f32 * 2.399_963 + b.w(-0.3, 0.3);
        let t = (i as f32 + 0.5) / 30.0;
        let r = breit * wurzel(1.0 - 0.92 * t * t) * b.w(0.55, 0.98);
        let y = hoch * (0.52 + 0.44 * t) * b.w(0.92, 1.05);
        let c = [s[0] + r * cos(w), y, s[1] + r * sin(w)];
        let z = b.w(0.6, 1.0);
        if grob == 0 || grob == 1 && i % 2 == 0 {
            let m = [s[0] + 0.45 * r * cos(w), yg + 0.80 * (y - yg), s[1] + 0.45 * r * sin(w)];
            let r0 = 0.30 * stamm * z;
            b.rohr(&[(kopf, r0), (m, 0.6 * r0), (c, 0.15 * r0)], if grob == 0 { 5 } else { 3 });
        }
        for k in 0..9 {
            let (z1, z2, z3, z4) = (b.richtung(), b.w(0.0, 1.0), b.w(-0.8, 0.8), b.w(0.0, 1.0));
            if k >= [9, 4, 2][grob] {
                continue;
            }
            let g = [1.0, 1.4, 2.0][grob];
            let o = plus(c, mal(z1, 0.9));
            let lang = ((1.6 + 2.6 * z2) * if grob == 2 { 1.25 } else { 1.0 }).min(o[1] - 0.5);
            let q = w + z3 + 1.5708;
            let halb = mal([cos(q), 0.0, sin(q)], 0.62 * g);
            let aus = einheit([c[0] - s[0], 0.6 * (y - 0.5 * hoch), c[2] - s[1]]);
            let n = einheit([0.8 * aus[0] + 0.2 * z1[0], 0.34 + 0.4 * aus[1].max(0.0), 0.8 * aus[2] + 0.2 * z1[2]]);
            let tief = 2.6 * (1.0 - wurzel(c[0] * c[0] + c[2] * c[2]) / breit).clamp(0.0, 1.0) + 1.2 * z4;
            b.karte([o[0] + 0.12 * aus[0], o[1] - lang, o[2] + 0.12 * aus[2]], [0.0, lang, 0.0], halb, n, F_WEIDE, tief as u8);
        }
    }
    b.n
}

/// dead: what is left of a tree, bare, its top broken
pub fn tot(hoch: f32, stamm: f32, nadel: bool, salz: u32, grob: usize) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let mut achse: Vec<(V, f32)> = Bau::fuss(stamm).to_vec();
    let s = [b.w(-0.5, 0.5), b.w(-0.5, 0.5)];
    for i in 1..=4 {
        let t = i as f32 / 4.0;
        achse.push(([s[0] * t * t + b.w(-0.08, 0.08), 1.0 + (hoch - 1.0) * t, s[1] * t * t + b.w(-0.08, 0.08)], stamm * (1.0 - 0.72 * t)));
    }
    b.rohr(&achse, [8usize, 6, 4][grob]);
    let zahl = if nadel { 34 } else { 15 };
    for i in 0..zahl {
        let t = (i as f32 + 0.5) / zahl as f32;
        let w = i as f32 * 2.399_963 + b.w(-0.4, 0.4);
        let (l, z) = (b.w(0.35, 1.0), b.w(-0.3, 0.3));
        let y = hoch * if nadel { 0.18 + 0.78 * t } else { 0.36 + 0.60 * t };
        let o = [s[0] * (y / hoch) * (y / hoch), y, s[1] * (y / hoch) * (y / hoch)];
        let lang = l * if nadel { 0.10 * hoch * (1.15 - t) } else { 0.24 * hoch * (1.1 - 0.7 * t) };
        let steigt = if nadel { -0.25 + z } else { 0.75 + z };
        let d = einheit([cos(w), steigt, sin(w)]);
        if nadel {
            if grob < 2 || i % 3 == 0 {
                let q = quer(d);
                b.karte(o, mal(d, 1.6 * lang), mal(q, 0.55 * lang * [1.0, 1.1, 1.6][grob]), einheit([d[0], 0.5, d[2]]), F_DUERR, 0);
            }
            continue;
        }
        if grob == 2 && i % 2 == 0 {
            continue;
        }
        let m = plus(o, mal(d, 0.5 * lang));
        let e = plus(m, mal(einheit([d[0] + z, d[1] + 0.3, d[2] - z]), 0.5 * lang));
        let r0 = 0.30 * stamm * (1.1 - 0.7 * t);
        b.rohr(&[(o, r0), (m, 0.6 * r0), (e, 0.15 * r0)], if grob == 0 { 5 } else { 3 });
        if i % 2 == 0 && grob < 2 {
            b.karte(m, mal(einheit(minus(e, m)), 0.8 * lang), mal(quer(d), 0.34 * lang), einheit([d[0], 0.5, d[2]]), F_DUERR, 0);
        }
    }
    b.n
}
