// bild_land/haeuser/form -- faces into meshes: a Bauplatz collects a mesh per material about one middle, a Rahmen is a wing's own frame

use alloc::vec::Vec;

use landstrich::typen::{Trakt, P};

use super::farben::{Fach, HOCH};
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

pub type V = [f32; 3];

/// what is left of a number (not negative) without its whole ones (the machine's own remainder would need the C library)
pub trait Bruch {
    fn br(self) -> Self;
}

impl Bruch for f64 {
    #[inline]
    fn br(self) -> f64 {
        self - self as i64 as f64
    }
}

impl Bruch for f32 {
    #[inline]
    fn br(self) -> f32 {
        self - self as i32 as f32
    }
}

pub fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn mal(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn kreuz(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn punkt(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn wurzel(v: f32) -> f32 {
    landstrich::math::sqrt(v)
}

pub fn einheit(a: V) -> V {
    let l = wurzel(punkt(a, a));
    if l < 1e-9 { [0.0, 1.0, 0.0] } else { mal(a, 1.0 / l) }
}

pub fn mitte(a: V, b: V, t: f32) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// how a face takes its colour from farben.rs
#[derive(Clone, Copy, Debug)]
pub enum Muster {
    /// one colour, uneven along its length: no pattern
    Farbe(Fach),
    /// the pattern of its material in metres
    Meter(Fach),
}

trait Ganz {
    fn floor_i(self) -> i32;
}

impl Ganz for f32 {
    fn floor_i(self) -> i32 {
        let i = self as i32;
        if (i as f32) > self { i - 1 } else { i }
    }
}

/// after how many metres upwards a material's pattern comes back (its courses)
fn takt(s: Stoff) -> f32 {
    use super::stoffe as m;
    match s {
        m::ZIEGEL => 1.2,
        m::QUADER => 0.6,
        m::PLATTENBLECH | m::SCHALUNG => 3.0,
        m::HOHLZIEGEL => 0.5,
        m::GLASDACH => 1.2,
        m::BOSSE => 0.4,
        m::SCHINDEL | m::BIBER | m::SCHIEFER => 0.32,
        m::DACHZIEGEL => 0.3,
        m::BRUCH | m::BETON => 1.0,
        _ => 0.25,
    }
}

/// a thousand numbers from one (0 .. 1)
pub fn wuerfel(n: u32, k: u32) -> f32 {
    let mut h = n ^ k.wrapping_mul(0x9E37_79B9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    ((h ^ (h >> 16)) & 0xFF_FFFF) as f32 / 16_777_216.0
}

#[derive(Default)]
pub struct Bauplatz {
    /// the middle its points are about (in the region)
    pub um: [f64; 2],
    pub teile: Vec<(Stoff, Netz)>,
    /// faces narrower than this share the corners of the body they belong to, their normals the mean of both sides: ledges, small boxes, a
    /// chimney look as if their edges were a little round and cost half (0: no face does)
    pub klein: f32,
    /// broad faces of the plain material get the grain of what their colour is (stoffe.rs `maserung`): boards, concrete, dressed stone ..
    pub maserung: bool,
    /// the last corners of such faces: where, which colour, the point's number, the sum of its normals
    ecken: Vec<(V, Fach, u32, V)>,
    /// (for a building that is cut: schnitt.rs) what stands out from its walls and roofs as a body of its own, one after the other; None: nobody asks
    pub koerper: Option<Vec<Koerper>>,
    /// without the door that only its plan has (tueren.rs): whoever cuts the building makes it
    pub ohne_neu: bool,
    /// scaffolds are not drawn but noted here: where the building is hit they fall (rohbau.rs `gestuerzt`)
    pub gerueste: Option<Vec<Geruest>>,
}

/// a scaffold: its wall, the floor it is counted from, its foot, how high, its number
pub type Geruest = (Rahmen, f32, f32, f32, u32);

/// a dormer, a chimney, a balcony: it stays or goes as a whole.  How many indices each mesh had before it and after it
#[derive(Clone, Debug)]
pub struct Koerper {
    pub von: Vec<usize>,
    pub bis: Vec<usize>,
    pub hin: V,
    /// where the building burnt it is gone
    pub brennt: bool,
}

impl Bauplatz {
    pub fn neu(um: [f64; 2]) -> Bauplatz {
        Bauplatz { um, ..Bauplatz::default() }
    }

    /// for a part of a town: faces narrower than `klein` share corners
    pub fn sparsam(um: [f64; 2], klein: f32) -> Bauplatz {
        Bauplatz { um, klein, ..Bauplatz::default() }
    }

    /// what `f` makes is one body (Koerper) that hangs on what looks to `hin`
    pub fn als_koerper(&mut self, hin: V, f: impl FnOnce(&mut Bauplatz)) {
        self.koerper_von(hin, false, f);
    }

    pub fn koerper_von(&mut self, hin: V, brennt: bool, f: impl FnOnce(&mut Bauplatz)) {
        let Some(mut k) = self.koerper.take() else { return f(self) };
        let lang = |b: &Bauplatz| b.teile.iter().map(|t| t.1.3.len()).collect::<Vec<usize>>();
        let von = lang(self);
        f(self);
        let bis = lang(self);
        k.push(Koerper { von, bis, hin, brennt });
        self.koerper = Some(k);
    }

    /// a small face in one colour: corners that were there a moment ago are taken again
    fn kleine(&mut self, s: Stoff, f: Fach, p: &[V], n: V, q: &[[f32; 2]]) {
        let mut ecken = core::mem::take(&mut self.ecken);
        let m = self.netz(s);
        let mut nr = [0u32; 12];
        for (i, v) in p.iter().enumerate() {
            let da = ecken.iter().position(|e| e.1 == f && (e.0[0] - v[0]).abs() + (e.0[1] - v[1]).abs() + (e.0[2] - v[2]).abs() < 2e-3 && punkt(e.3, n) > -0.3);
            nr[i] = match da {
                Some(k) => {
                    let e = &mut ecken[k];
                    e.3 = plus(e.3, n);
                    m.1[e.2 as usize] = einheit(e.3);
                    e.2
                }
                None => {
                    let k = m.0.len() as u32;
                    m.0.push(*v);
                    m.1.push(n);
                    m.2.push(f.mitte(q[i][0]));
                    if ecken.len() > 23 {
                        ecken.remove(0);
                    }
                    ecken.push((*v, f, k, n));
                    k
                }
            };
        }
        let mut g = [0.0; 3];
        for i in 1..p.len() - 1 {
            g = plus(g, kreuz(minus(p[i], p[0]), minus(p[i + 1], p[0])));
        }
        let um = punkt(g, n) < 0.0;
        for i in 1..p.len() - 1 {
            m.3.extend(if um { [nr[0], nr[i + 1], nr[i]] } else { [nr[0], nr[i], nr[i + 1]] });
        }
        self.ecken = ecken;
    }

    pub fn netz(&mut self, s: Stoff) -> &mut Netz {
        let i = match self.teile.iter().position(|t| t.0 == s) {
            Some(i) => i,
            None => {
                self.teile.push((s, Netz::default()));
                self.teile.len() - 1
            }
        };
        &mut self.teile[i].1
    }

    /// a face of three or more corners in one plane, seen from where n points
    pub fn flaeche(&mut self, s: Stoff, p: &[V], n: V, uv: &[[f32; 2]]) {
        let m = self.netz(s);
        let o = m.0.len() as u32;
        // (its corners turned so that it is seen from outside)
        let mut f = [0.0; 3];
        for i in 1..p.len() - 1 {
            f = plus(f, kreuz(minus(p[i], p[0]), minus(p[i + 1], p[0])));
        }
        let um = punkt(f, n) < 0.0;
        m.0.extend_from_slice(p);
        m.1.extend(core::iter::repeat_n(n, p.len()));
        m.2.extend_from_slice(uv);
        for i in 1..p.len() as u32 - 1 {
            m.3.extend(if um { [o, o + i + 1, o + i] } else { [o, o + i, o + i + 1] });
        }
    }

    /// the same coloured from farben.rs: q each corner's place in metres (along, up)
    pub fn wand(&mut self, s: Stoff, m: Muster, p: &[V], n: V, q: &[[f32; 2]]) {
        // (one of many corners, a church's roof as far as its verges' steps go: in pieces, so that none of it is missing)
        if p.len() > 12 {
            self.wand(s, m, &p[..12], n, q.get(..12).unwrap_or(q));
            let rest = |v: &[V]| -> Vec<V> { v[..1].iter().chain(&v[11..]).copied().collect() };
            let qq: Vec<[f32; 2]> = q.iter().take(1).chain(q.iter().skip(11)).copied().collect();
            return self.wand(s, m, &rest(p), n, &qq);
        }
        let mut uv: [[f32; 2]; 12] = [[0.0; 2]; 12];
        let k = p.len();
        if self.maserung && s == super::stoffe::GLATT && let Muster::Farbe(f) = m && let Some((st, lage)) = maserung(f, &p[..k], n) {
            return self.wand(st, Muster::Meter(f), &p[..k], n, &lage[..k]);
        }
        match m {
            Muster::Farbe(f) if self.klein > 0.0 && s == super::stoffe::GLATT && k > 2 && { let l = |a: V, b: V| { let d = minus(a, b); punkt(d, d) }; l(p[0], p[1]).min(l(p[1], p[2])) < self.klein * self.klein } => self.kleine(s, f, &p[..k], n, q),
            Muster::Farbe(f) => {
                for (a, b) in uv.iter_mut().zip(q) {
                    *a = f.mitte(b[0]);
                }
                self.flaeche(s, &p[..k], n, &uv[..k]);
            }
            Muster::Meter(f) => {
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for b in q {
                    (lo, hi) = (lo.min(b[1]), hi.max(b[1]));
                }
                // (its courses go on from one piece to the next: each begins where the pattern does)
                let takt = takt(s);
                let ab = |v: f32| (v / takt).floor_i() as f32 * takt;
                if hi - ab(lo) <= HOCH {
                    let a = ab(lo);
                    for (u, b) in uv.iter_mut().zip(q) {
                        *u = f.an(b[0], b[1] - a);
                    }
                    self.flaeche(s, &p[..k], n, &uv[..k]);
                    return;
                }
                // (higher than a colour's field: in pieces, one over the other)
                let je = ab(HOCH - 0.01);
                let mut a = ab(lo);
                if self.klein > 1.0 {
                    return self.gefaltet(s, f, &p[..k], n, &q[..k], [a, je]);
                }
                while a < hi - 1e-3 {
                    let (mut pp, mut qq): (Vec<V>, Vec<[f32; 2]>) = (Vec::with_capacity(k + 2), Vec::with_capacity(k + 2));
                    schnitt(&p[..k], &q[..k], a, a + je, &mut pp, &mut qq);
                    if pp.len() >= 3 {
                        let uv: Vec<[f32; 2]> = qq.iter().map(|b| f.an(b[0], (b[1] - a).clamp(0.0, HOCH))).collect();
                        self.flaeche(s, &pp, n, &uv);
                    }
                    a += je;
                }
            }
        }
    }

    /// (farther off) a face higher than a colour's field: every other piece has the pattern upside down, so that both meet in the same points
    fn gefaltet(&mut self, s: Stoff, f: Fach, p: &[V], n: V, q: &[[f32; 2]], [von, je]: [f32; 2]) {
        let hi = q.iter().fold(f32::MIN, |a, b| a.max(b[1]));
        let (mut pp, mut qq): (Vec<V>, Vec<[f32; 2]>) = (Vec::with_capacity(8), Vec::with_capacity(8));
        let m = self.netz(s);
        let anf = m.0.len();
        let (mut a, mut kehrt) = (von, false);
        while a < hi - 1e-3 {
            pp.clear();
            qq.clear();
            schnitt(p, q, a, a + je, &mut pp, &mut qq);
            let mut nr = [0u32; 16];
            let k = pp.len().min(16);
            for i in 0..k {
                let t = (qq[i][1] - a).clamp(0.0, je);
                let uv = f.an(qq[i][0], if kehrt { je - t } else { t });
                nr[i] = match (anf..m.0.len()).find(|&j| { let d = minus(m.0[j], pp[i]); punkt(d, d) < 1e-6 && (m.2[j][0] - uv[0]).abs() + (m.2[j][1] - uv[1]).abs() < 2e-6 }) {
                    Some(j) => j as u32,
                    None => {
                        m.0.push(pp[i]);
                        m.1.push(n);
                        m.2.push(uv);
                        m.0.len() as u32 - 1
                    }
                };
            }
            if k >= 3 {
                let mut g = [0.0; 3];
                for i in 1..k - 1 {
                    g = plus(g, kreuz(minus(pp[i], pp[0]), minus(pp[i + 1], pp[0])));
                }
                let um = punkt(g, n) < 0.0;
                for i in 1..k - 1 {
                    m.3.extend(if um { [nr[0], nr[i + 1], nr[i]] } else { [nr[0], nr[i], nr[i + 1]] });
                }
            }
            a += je;
            kehrt = !kehrt;
        }
    }

    /// a box about o (its foot's middle): u, v its sides' directions, half its sides, from y0 to y1; without its bottom unless asked for
    #[allow(clippy::too_many_arguments)]
    pub fn kasten(&mut self, s: Stoff, m: Muster, o: V, u: P, v: P, [a, b]: [f32; 2], [y0, y1]: [f32; 2], boden: bool) {
        let e = |p: f32, q: f32, y: f32| [o[0] + u.0 * a * p + v.0 * b * q, o[1] + y, o[2] + u.1 * a * p + v.1 * b * q];
        let h = y1 - y0;
        for (n, x, y, l) in [([v.0, 0.0, v.1], (-1.0, 1.0), (1.0, 1.0), a), ([-v.0, 0.0, -v.1], (1.0, -1.0), (-1.0, -1.0), a), ([u.0, 0.0, u.1], (1.0, 1.0), (1.0, -1.0), b), ([-u.0, 0.0, -u.1], (-1.0, -1.0), (-1.0, 1.0), b)] {
            self.wand(s, m, &[e(x.0, x.1, y0), e(y.0, y.1, y0), e(y.0, y.1, y1), e(x.0, x.1, y1)], n, &[[0.0, 0.0], [2.0 * l, 0.0], [2.0 * l, h], [0.0, h]]);
        }
        self.wand(s, m, &[e(-1.0, -1.0, y1), e(1.0, -1.0, y1), e(1.0, 1.0, y1), e(-1.0, 1.0, y1)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 2.0 * b], [0.0, 2.0 * b]]);
        if boden {
            self.wand(s, m, &[e(-1.0, -1.0, y0), e(1.0, -1.0, y0), e(1.0, 1.0, y0), e(-1.0, 1.0, y0)], [0.0, -1.0, 0.0], &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 2.0 * b], [0.0, 2.0 * b]]);
        }
    }

    /// a box that lies as it fell: o its middle, its three directions times half its size
    pub fn kasten_schraeg(&mut self, s: Stoff, f: Fach, o: V, a: V, b: V, c: V) {
        for (n, u, v) in [(a, b, c), (b, c, a), (c, a, b)] {
            let (lu, lv) = (wurzel(punkt(u, u)), wurzel(punkt(v, v)));
            for d in [1.0f32, -1.0] {
                let e = |p: f32, q: f32| [0, 1, 2].map(|i| o[i] + n[i] * d + u[i] * p + v[i] * q);
                self.wand(s, Muster::Meter(f), &[e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 1.0), e(-1.0, 1.0)], einheit(mal(n, d)), &[[0.0, 0.0], [2.0 * lu, 0.0], [2.0 * lu, 2.0 * lv], [0.0, 2.0 * lv]]);
            }
        }
    }

    /// a bar from a to b, square, `dick` thick (its ends open)
    pub fn stab(&mut self, s: Stoff, f: Fach, a: V, b: V, dick: f32) {
        self.rohr(s, f, a, b, [0.5 * dick, 0.5 * dick], 4);
    }

    /// a tube of n sides from a to b, its radius at both ends
    pub fn rohr(&mut self, s: Stoff, f: Fach, a: V, b: V, r: [f32; 2], n: usize) {
        let d = einheit(minus(b, a));
        let q = if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = einheit(kreuz(d, q));
        let v = kreuz(d, u);
        let duenn = if self.klein > 1.0 { 0.20 } else { 0.075 };
        if self.maserung && s == super::stoffe::GLATT && n == 4 && r[0].min(r[1]) > 0.21 && let Some(st) = super::stoffe::traeger(f) {
            // (a girder: its plates along it)
            let lang = wurzel(punkt(minus(b, a), minus(b, a)));
            for i in 0..4 {
                let (p, q, nn) = (richtung_um(u, v, 4, i as f32 + 0.5), richtung_um(u, v, 4, i as f32 + 1.5), richtung_um(u, v, 4, i as f32 + 1.0));
                let e = |o: V, w: V, r: f32| plus(o, mal(w, r * 1.414));
                self.wand(st, Muster::Meter(f), &[e(a, p, r[0]), e(a, q, r[0]), e(b, q, r[1]), e(b, p, r[1])], nn, &[[0.0, 0.0], [0.0, 2.0 * r[0]], [lang, 2.0 * r[1]], [lang, 0.0]]);
            }
            return;
        }
        let m = self.netz(s);
        let o = m.0.len() as u32;
        // (a square bar has edges, a tube is smooth; a thin bar's edges nobody sees, in the middle distance no beam's)
        let kantig = n <= 4;
        if kantig && r[0].max(r[1]) < duenn {
            let e = |i: u32| einheit(richtung_um(u, v, n, i as f32 + 0.5));
            for i in 0..n as u32 {
                let p = e(i);
                m.0.extend([plus(a, mal(p, r[0] * 1.414)), plus(b, mal(p, r[1] * 1.414))]);
                m.1.extend([p; 2]);
                m.2.extend([f.mitte(0.5 * (a[0] + a[2]).abs()); 2]);
            }
            for i in 0..n as u32 {
                let (k, j) = (o + 2 * i, o + 2 * ((i + 1) % n as u32));
                m.3.extend([k, j, j + 1, k, j + 1, k + 1]);
            }
            return;
        }
        let richtung = |i: f32| { let w = i * core::f32::consts::TAU / n as f32; let (c, s) = (landstrich::math::cos(w), landstrich::math::sin(w)); plus(mal(u, c), mal(v, s)) };
        let uv = f.mitte(0.5 * (a[0] + a[2]).abs());
        if kantig {
            for i in 0..n {
                let (p, q) = (richtung(i as f32 + 0.5), richtung(i as f32 + 1.5));
                let nn = richtung(i as f32 + 1.0);
                let k = m.0.len() as u32;
                m.0.extend([plus(a, mal(p, r[0] * 1.414)), plus(a, mal(q, r[0] * 1.414)), plus(b, mal(q, r[1] * 1.414)), plus(b, mal(p, r[1] * 1.414))]);
                m.1.extend([nn; 4]);
                m.2.extend([uv; 4]);
                m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
            }
        } else {
            for i in 0..=n {
                let p = richtung(i as f32);
                m.0.extend([plus(a, mal(p, r[0])), plus(b, mal(p, r[1]))]);
                m.1.extend([p; 2]);
                m.2.extend([uv; 2]);
            }
            for i in 0..n as u32 {
                let k = o + 2 * i;
                m.3.extend([k, k + 2, k + 3, k, k + 3, k + 1]);
            }
        }
    }

    /// the same of a material with a pattern: `profil` [radius, height over o] from below; its courses run round it, its upright joints up it (as many at
    /// its top as at its foot).  Smooth round, an edge where the outline has one
    pub fn drehen(&mut self, s: Stoff, m: Muster, o: V, profil: &[[f32; 2]], n: usize) {
        self.drehen_teil(s, m, o, profil, n, [0.0, core::f32::consts::TAU]);
    }

    /// a part of it only: from one angle to the other
    pub fn drehen_teil(&mut self, s: Stoff, m: Muster, o: V, profil: &[[f32; 2]], n: usize, [w0, w1]: [f32; 2]) {
        let f = match m {
            Muster::Farbe(f) => f,
            Muster::Meter(f) => f,
        };
        let (mut s, mut muster) = (s, matches!(m, Muster::Meter(_)));
        if self.maserung && s == super::stoffe::GLATT && profil.iter().any(|p| p[0] > 0.8) && let Some(st) = super::stoffe::maserung(f, 0.0) {
            (s, muster) = (st, true);
        }
        let r = profil.iter().fold(0.0f32, |a, p| a.max(p[0]));
        let takt = takt(s);
        // (no piece higher than a colour's field, each begins where the pattern does)
        let je = (HOCH / takt) as i32 as f32 * takt;
        let je = if je < 0.01 { takt } else { je };
        let kreis: Vec<P> = (0..=n).map(|i| landstrich::math::sin_cos(w0 + (w1 - w0) * i as f32 / n as f32)).map(|q| (q.1, q.0)).collect();
        // (which way a piece of the outline goes; where two meet nearly straight on, between them: a dome is no stack of rings)
        let richtung = |i: usize| -> [f32; 2] { let (a, b) = (profil[i], profil[i + 1]); let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])).max(1e-4); [(b[0] - a[0]) / l, (b[1] - a[1]) / l] };
        let an = |i: usize, neben: Option<usize>| -> [f32; 2] {
            let a = richtung(i);
            let Some(b) = neben.map(richtung) else { return a };
            if a[0] * b[0] + a[1] * b[1] < 0.80 { a } else { [a[0] + b[0], a[1] + b[1]] }
        };
        let mut weg = 0.0f32;
        for (nr, w) in profil.windows(2).enumerate() {
            let (r0, r1) = (an(nr, nr.checked_sub(1)), an(nr, (nr + 2 < profil.len()).then_some(nr + 1)));
            let (dr, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l = wurzel(dr * dr + dy * dy);
            if l < 1e-4 {
                continue;
            }
            let mut a = weg;
            while a < weg + l - 1e-4 {
                let grund = ((a + 1e-4) / je).floor_i() as f32 * je;
                let e = if muster { (grund + je).min(weg + l) } else { weg + l };
                let netz = self.netz(s);
                let k = netz.0.len() as u32;
                for t in [a, e] {
                    let q = (t - weg) / l;
                    let (p, h) = (w[0][0] + dr * q, w[0][1] + dy * q);
                    let d = [r0[0] + (r1[0] - r0[0]) * q, r0[1] + (r1[1] - r0[1]) * q];
                    let k = wurzel(d[0] * d[0] + d[1] * d[1]).max(1e-4);
                    for (i, c) in kreis.iter().enumerate() {
                        netz.0.push([o[0] + p * c.0, o[1] + h, o[2] + p * c.1]);
                        netz.1.push([c.0 * d[1] / k, -d[0] / k, c.1 * d[1] / k]);
                        let u = (w1 - w0) * i as f32 / n as f32 * r;
                        netz.2.push(if muster { f.an(u, (t - grund).clamp(0.0, HOCH)) } else { f.mitte(u) });
                    }
                }
                let z = n as u32 + 1;
                for i in 0..n as u32 {
                    let b = k + i;
                    netz.3.extend([b, b + z, b + 1, b + 1, b + z, b + z + 1]);
                }
                a = e;
            }
            weg += l;
        }
    }

    /// a body turned about the vertical through o: `profil` [radius, height] from below, n sides; smooth
    pub fn dreh(&mut self, s: Stoff, f: Fach, o: V, profil: &[[f32; 2]], n: usize) {
        if self.maserung && s == super::stoffe::GLATT && profil.iter().any(|p| p[0] > 0.8) && let Some(st) = super::stoffe::maserung(f, 0.0) {
            return self.drehen(st, Muster::Meter(f), o, profil, n);
        }
        let m = self.netz(s);
        let e = n as u32 + 1;
        // (an edge in the outline is an edge: each piece has its own points)
        for w in profil.windows(2) {
            let k = m.0.len() as u32;
            let (dr, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l = wurzel(dr * dr + dy * dy).max(1e-6);
            for p in w {
                for i in 0..=n {
                    let a = i as f32 * core::f32::consts::TAU / n as f32;
                    let (c, s) = (landstrich::math::cos(a), landstrich::math::sin(a));
                    m.0.push([o[0] + p[0] * c, o[1] + p[1], o[2] + p[0] * s]);
                    m.1.push([c * dy / l, -dr / l, s * dy / l]);
                    m.2.push(f.mitte(i as f32 * core::f32::consts::TAU / n as f32 * p[0]));
                }
            }
            for i in 0..n as u32 {
                let a = k + i;
                m.3.extend([a, a + e, a + 1, a + 1, a + e, a + e + 1]);
            }
        }
    }
}

/// a broad face of the plain material: what it is made of, each corner's place on it in metres (along, up; the same for faces beside each other)
fn maserung(f: Fach, p: &[V], n: V) -> Option<(Stoff, [[f32; 2]; 12])> {
    let st = super::stoffe::maserung(f, n[1])?;
    let (mut g, mut lang, mut richtung) = ([0.0; 3], 0.0f32, [1.0, 0.0, 0.0]);
    for i in 0..p.len() {
        if i > 0 && i + 1 < p.len() {
            g = plus(g, kreuz(minus(p[i], p[0]), minus(p[i + 1], p[0])));
        }
        let d = minus(p[(i + 1) % p.len()], p[i]);
        let l = punkt(d, d);
        if l > lang {
            (lang, richtung) = (l, d);
        }
    }
    let (flaeche, lang) = (0.5 * wurzel(punkt(g, g)), wurzel(lang));
    // (at least 45 cm broad, half a square metre large: a ledge has none)
    if flaeche < 0.5 || flaeche < 0.45 * lang {
        return None;
    }
    let quer = if n[1].abs() > 0.95 { einheit(richtung) } else { einheit(kreuz([0.0, 1.0, 0.0], n)) };
    let auf = kreuz(n, quer);
    let auf = if auf[1] < 0.0 { mal(auf, -1.0) } else { auf };
    let mut lage = [[0.0f32; 2]; 12];
    for (q, v) in lage.iter_mut().zip(p) {
        *q = [punkt(*v, quer), punkt(*v, auf)];
    }
    Some((st, lage))
}

/// a direction round an axis: the i-th of n, u and v square to it
fn richtung_um(u: V, v: V, n: usize, i: f32) -> V {
    let w = i * core::f32::consts::TAU / n as f32;
    plus(mal(u, landstrich::math::cos(w)), mal(v, landstrich::math::sin(w)))
}

/// the part of a face between two heights of its own measure
fn schnitt(p: &[V], q: &[[f32; 2]], a: f32, e: f32, pp: &mut Vec<V>, qq: &mut Vec<[f32; 2]>) {
    let mut alt: (Vec<V>, Vec<[f32; 2]>) = (p.to_vec(), q.to_vec());
    for (grenze, z) in [(a, 1.0f32), (e, -1.0)] {
        let n = alt.0.len();
        let mut neu: (Vec<V>, Vec<[f32; 2]>) = (Vec::with_capacity(n + 1), Vec::with_capacity(n + 1));
        for i in 0..n {
            let j = (i + 1) % n;
            let (di, dj) = ((alt.1[i][1] - grenze) * z, (alt.1[j][1] - grenze) * z);
            if di >= 0.0 {
                neu.0.push(alt.0[i]);
                neu.1.push(alt.1[i]);
            }
            if (di > 0.0 && dj < 0.0) || (di < 0.0 && dj > 0.0) {
                let t = di / (di - dj);
                neu.0.push(mitte(alt.0[i], alt.0[j], t));
                neu.1.push([alt.1[i][0] + (alt.1[j][0] - alt.1[i][0]) * t, grenze]);
            }
        }
        alt = neu;
    }
    (*pp, *qq) = alt;
}

/// a wing's frame: a to the right along its front as one stands in it looking out .. here simply along u, b towards the front, y the height
#[derive(Clone, Copy, Debug)]
pub struct Rahmen {
    pub o: V,
    pub u: P,
    pub v: P,
    /// half its breadth (along u) and depth (along v)
    pub a: f32,
    pub b: f32,
}

impl Rahmen {
    /// of a wing in a place whose middle lies at `ort` in the Bauplatz
    pub fn von(t: &Trakt, ort: P) -> Rahmen {
        Rahmen { o: [ort.0 + t.x, 0.0, ort.1 + t.z], u: (-t.hin.1, t.hin.0), v: t.hin, a: 0.5 * t.breit, b: 0.5 * t.tief }
    }

    #[inline]
    pub fn p(&self, a: f32, y: f32, b: f32) -> V {
        [self.o[0] + self.u.0 * a + self.v.0 * b, y, self.o[2] + self.u.1 * a + self.v.1 * b]
    }

    /// a direction of its frame
    #[inline]
    pub fn d(&self, a: f32, y: f32, b: f32) -> V {
        [self.u.0 * a + self.v.0 * b, y, self.u.1 * a + self.v.1 * b]
    }

    /// turned so that a runs along `laengs` or across
    pub fn laengs(&self, laengs: bool) -> Rahmen {
        if laengs { *self } else { Rahmen { u: self.v, v: (-self.u.0, -self.u.1), a: self.b, b: self.a, ..*self } }
    }

    /// where this wall's places lie in the bond of what it is made of: (x + the second) * the first.  Stretched by a hair, so that whole stones end at its two
    /// corners; the wall round the corner begins with half a one, as a mason lays them
    pub fn verband(&self, s: Stoff) -> [f32; 2] {
        use super::stoffe as m;
        let stein = match s {
            m::ZIEGEL => 0.24,
            m::HOHLZIEGEL => 0.5,
            m::QUADER => 0.6,
            m::BOSSE => 0.8,
            _ => return [1.0, self.a + 8.0],
        };
        let lang = 2.0 * self.a;
        let zahl = (lang / stein + 0.5).floor_i().max(1);
        // (two walls that meet stand across each other: one of them runs rather along x)
        let (x, z) = (self.u.0.abs(), self.u.1.abs());
        let quer = x > z || x == z && self.u.0 * self.u.1 > 0.0;
        // (24 m: a whole number of any of these)
        [zahl as f32 * stein / lang.max(0.01), self.a + 24.0 * lang / (zahl as f32 * stein) + if quer { 0.5 * lang / zahl as f32 } else { 0.0 }]
    }

    /// one of its four walls as a frame: a along the wall from its left to its right end as seen from outside, b outwards (0 on the wall).
    /// 0 the front, 1 the right side, 2 the back, 3 the left side
    pub fn seite(&self, n: usize) -> Rahmen {
        let (u, v) = (self.u, self.v);
        let neg = |p: P| (-p.0, -p.1);
        let (aus, laengs, tief, halb) = match n & 3 { 0 => (v, neg(u), self.b, self.a), 1 => (u, v, self.a, self.b), 2 => (neg(v), u, self.b, self.a), _ => (neg(u), neg(v), self.a, self.b) };
        Rahmen { o: [self.o[0] + aus.0 * tief, self.o[1], self.o[2] + aus.1 * tief], u: laengs, v: aus, a: halb, b: 0.0 }
    }
}
