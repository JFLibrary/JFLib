// bild_land/baeume/zweige -- the twigs the trees are covered with: for each family a sheet of 2 x 2 fields (N texels a side), its colours and its
// relief.  A twig is grown in space (stalks, leaves of their true size, each turned and folded), looked at from straight before it and drawn with its
// depths: what lies behind is darker, each leaf has its own slope towards the light.  From it a card of a crown (wuchs.rs)
//
//   Bogen     the families; `mass` how large a field is (m)
//   bogen     a sheet: colours (sRGB, alpha: there is something), normals
//   Feld      one field while it is drawn: S x S points with their depths
//
// Units: metres; x to the right, y up from the twig's foot (the middle of the field's lower edge), z out of the picture.

use alloc::vec;
use alloc::vec::Vec;

use landstrich::math::{cos, exp, sin};

use crate::bild_land::haeuser::form::{einheit, kreuz, mal, minus, plus, punkt, wuerfel, wurzel, V};

/// a sheet's side, fields a side, a field's
pub const N: usize = 1024;
pub const FELDER: usize = 2;
const F: usize = N / FELDER;
/// twice as fine while it is drawn
const S: usize = 2 * F;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Bogen {
    Buche,
    Linde,
    Ahorn,
    /// (the fourth field of this one and of the ash's: ivy)
    Eiche,
    Esche,
    Weide,
    Pappel,
    Birke,
    Kastanie,
    Busch,
    Apfel,
    /// two boughs from above, twigs that hang from one, a tip
    Fichte,
    Tanne,
    Laerche,
    Kiefer,
    /// dead twigs
    Duerr,
}
pub const BOEGEN: [Bogen; 16] = [Bogen::Buche, Bogen::Linde, Bogen::Ahorn, Bogen::Eiche, Bogen::Esche, Bogen::Weide, Bogen::Pappel, Bogen::Birke, Bogen::Kastanie, Bogen::Busch, Bogen::Apfel, Bogen::Fichte, Bogen::Tanne, Bogen::Laerche, Bogen::Kiefer, Bogen::Duerr];

type Farbe = [f32; 3];

fn hell(c: Farbe, k: f32) -> Farbe {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn misch(a: Farbe, b: Farbe, t: f32) -> Farbe {
    core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// how large a field is (m)
pub fn mass(b: Bogen) -> f32 {
    match b {
        Bogen::Buche | Bogen::Linde | Bogen::Pappel => 1.0,
        Bogen::Ahorn | Bogen::Eiche => 1.12,
        Bogen::Esche => 1.25,
        Bogen::Kastanie => 1.45,
        Bogen::Weide | Bogen::Birke => 1.05,
        Bogen::Busch | Bogen::Apfel => 0.85,
        Bogen::Fichte | Bogen::Tanne => 1.9,
        Bogen::Laerche => 1.5,
        Bogen::Kiefer => 1.05,
        Bogen::Duerr => 1.5,
    }
}

/// a leaf's half breadth at `u` of its length (0 .. 1) as a share of its greatest
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Oval,
    Rund,
    Lanzett,
    /// lobed: an oak's
    Lappen,
    /// five points
    Stern,
    /// three-cornered: a birch's, a poplar's
    Dreieck,
    /// ivy
    Efeu,
}

fn rand(f: Form, u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    match f {
        Form::Oval => 2.45 * wurzel(u) * (1.0 - u) * (1.0 - 0.12 * u) * 1.06,
        Form::Rund => 2.6 * wurzel(u) * wurzel(1.0 - u) * (1.0 - 0.42 * u) * 0.98,
        Form::Lanzett => 4.0 * u * (1.0 - u) * (1.1 - 0.35 * u),
        Form::Lappen => (0.18 + 2.25 * u * (1.12 - u)) * (1.0 + 0.27 * cos(u * 25.0 + 0.6)) * (1.0 - u * u * u * u * 0.55) * 0.92,
        Form::Dreieck => if u < 0.26 { wurzel(u / 0.26) } else { (1.0 - u) / 0.74 * (1.12 - 0.12 * u) },
        Form::Stern | Form::Efeu => 1.0,
    }
}

/// is (u along it 0 .. 1, v across it -1 .. 1) in a leaf
fn drin(f: Form, u: f32, v: f32) -> bool {
    match f {
        Form::Stern | Form::Efeu => {
            // (points about its lower middle: a radius that depends on the direction)
            let (x, y) = (u - 0.36, 0.62 * v);
            let r = wurzel(x * x + y * y);
            if r > 0.62 {
                return false;
            }
            let w = landstrich::math::atan2(y, x);
            let (zahl, tief) = if f == Form::Stern { (2.55f32, 0.40) } else { (2.0, 0.26) };
            let a = w.abs() * zahl / core::f32::consts::PI;
            let a = 2.0 * (a - landstrich::noise::floor_i(a) as f32);
            let zacke = (1.0 - a).abs();
            let gross = if f == Form::Stern { 0.62 } else { 0.60 } * (1.0 - 0.30 * (w.abs() / core::f32::consts::PI));
            r < gross * (1.0 - tief + tief * zacke * zacke * (1.4 - 0.4 * zacke))
        }
        _ => (0.0..=1.0).contains(&u) && v.abs() < rand(f, u),
    }
}

struct Feld {
    tief: Vec<f32>,
    farbe: Vec<Farbe>,
    normal: Vec<V>,
    /// points a metre, the field's side (m)
    je: f32,
    mass: f32,
    /// the bays of the outline the leaves keep to
    bucht: [f32; 4],
    salz: u32,
    z: core::cell::Cell<u32>,
}

impl Feld {
    fn neu(mass: f32, salz: u32) -> Feld {
        Feld { tief: vec![f32::NEG_INFINITY; S * S], farbe: vec![[0.0; 3]; S * S], normal: vec![[0.0, 0.0, 1.0]; S * S], je: S as f32 / mass, mass, bucht: core::array::from_fn(|k| wuerfel(salz.wrapping_mul(7919), 830 + k as u32) * 6.2832), salz: salz.wrapping_mul(7919), z: core::cell::Cell::new(0) }
    }

    fn w(&self, a: f32, b: f32) -> f32 {
        self.z.set(self.z.get().wrapping_add(1));
        a + (b - a) * wuerfel(self.salz.wrapping_add(self.z.get()), 811)
    }

    /// is a place in the round the leaves of a twig keep to (a card must not show its edge)
    fn im_rund(&self, p: V, blatt: f32) -> bool {
        let r = 0.485 * self.mass - 0.75 * blatt;
        let (x, y) = (p[0] / r, (p[1] - 0.505 * self.mass) / r);
        let q = x * x + y * y;
        if q < 0.12 {
            return true;
        }
        // (no round: twigs reach out, between them it is open)
        let w = landstrich::math::atan2(y, x);
        let b = self.bucht;
        let rand = 0.70 + 0.15 * sin(3.0 * w + b[0]) + 0.13 * sin(5.0 * w + b[1]) + 0.12 * sin(8.0 * w + b[2]) + 0.08 * sin(13.0 * w + b[3]);
        wurzel(q) < rand.min(1.0)
    }

    /// where a point lies in the field
    fn ort(&self, p: V) -> (f32, f32) {
        (S as f32 * 0.5 + p[0] * self.je, S as f32 - p[1] * self.je)
    }

    fn punkt(&mut self, x: i32, y: i32, z: f32, c: Farbe, n: V) {
        // (a rim stays empty: the levels of the sheet mix no other field in)
        const R: i32 = 6;
        if x < R || y < R || x >= S as i32 - R || y >= S as i32 - R {
            return;
        }
        let i = y as usize * S + x as usize;
        if z > self.tief[i] {
            self.tief[i] = z;
            self.farbe[i] = c;
            self.normal[i] = if n[2] < 0.0 { mal(n, -1.0) } else { n };
        }
    }

    /// a leaf from its stalk's end `p` along `d`, its face towards `oben`: length, breadth, how far its halves are folded up, how far its tip hangs
    #[allow(clippy::too_many_arguments)]
    fn blatt(&mut self, p: V, d: V, oben: V, l: f32, b: f32, falte: f32, form: Form, c: Farbe) {
        let d = einheit(d);
        let q = einheit(kreuz(oben, d));
        let n = kreuz(d, q);
        // (its middle rib and its edges in the picture; a leaf seen from its edge is a line)
        let (dx, dy) = (d[0] * l * self.je, -d[1] * l * self.je);
        let (qx, qy) = (q[0] * 0.5 * b * self.je, -q[1] * 0.5 * b * self.je);
        let det = dx * qy - dy * qx;
        if det.abs() < 1.5 {
            return;
        }
        let (ox, oy) = self.ort(p);
        let r = dx.abs().max(dy.abs()) + qx.abs() + qy.abs() + 1.0;
        let (nl, nr) = (einheit(plus(n, mal(q, falte))), einheit(minus(n, mal(q, falte))));
        // (young ones at the twig's end are lighter; each is a little its own)
        for y in (oy - r) as i32..=(oy + r) as i32 {
            for x in (ox - r) as i32..=(ox + r) as i32 {
                let (a, e) = (x as f32 + 0.5 - ox, y as f32 + 0.5 - oy);
                let u = (a * qy - e * qx) / det;
                let v = (dx * e - dy * a) / det;
                if !drin(form, u, v) {
                    continue;
                }
                let rippe = v.abs() < 0.07;
                // (veins run off the middle rib towards the tip)
                let ader = { let t = (u - 0.55 * v.abs()) * 7.0; let t = t - landstrich::noise::floor_i(t) as f32; if t < 0.16 { 1.0 } else { 0.0 } };
                let h = 1.0 + if rippe { 0.16 } else { 0.05 * ader } + 0.10 * (u - 0.5) + if v > 0.0 { 0.035 } else { -0.035 };
                let z = p[2] + d[2] * l * u + q[2] * 0.5 * b * v + n[2] * falte * 0.5 * b * v.abs();
                self.punkt(x, y, z, hell(c, h), if v > 0.0 { nr } else { nl });
            }
        }
    }

    /// wood from a to b (its radii)
    fn stiel(&mut self, a: V, b: V, r: [f32; 2], c: Farbe) {
        let (p, q) = (self.ort(a), self.ort(b));
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = wurzel(dx * dx + dy * dy).max(1e-3);
        let (nx, ny) = (-dy / l, dx / l);
        let n = (l * 1.5) as i32 + 1;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (x, y, z) = (p.0 + dx * t, p.1 + dy * t, a[2] + (b[2] - a[2]) * t);
            let w = ((r[0] + (r[1] - r[0]) * t) * self.je).max(0.75);
            let k = (w * 1.5) as i32 + 1;
            for j in -k..=k {
                let v = j as f32 / k as f32;
                let rund = wurzel((1.0 - v * v).max(0.0));
                self.punkt((x + nx * w * v) as i32, (y + ny * w * v) as i32, z + w / self.je * rund, hell(c, 0.72 + 0.34 * rund), [nx * v, -ny * v, rund.max(0.2)]);
            }
        }
    }

    /// a needle: thinner than a point or two
    fn nadel(&mut self, a: V, b: V, dick: f32, c: Farbe) {
        let (p, q) = (self.ort(a), self.ort(b));
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = wurzel(dx * dx + dy * dy).max(1e-3);
        let (nx, ny) = (-dy / l, dx / l);
        let n = (l * 1.2) as i32 + 1;
        let w = dick * self.je;
        let k = if w > 1.3 { 1 } else { 0 };
        for i in 0..=n {
            let t = i as f32 / n as f32;
            for j in -k..=k {
                let v = j as f32 * 0.7;
                self.punkt((p.0 + dx * t + nx * v * w) as i32, (p.1 + dy * t + ny * v * w) as i32, a[2] + (b[2] - a[2]) * t, hell(c, 0.90 + 0.22 * t), [0.7 * nx * v, -0.7 * ny * v, 1.0]);
            }
        }
    }

    /// what is behind other things gets less light; then two points to a texel: colours (linear, how much is there), normals
    fn fertig(&self, stark: f32) -> (Vec<[f32; 4]>, Vec<V>) {
        // ---- a mean of the depths round about, twice (a hole is far behind)
        let mut lo = f32::MAX;
        for t in &self.tief {
            if *t > f32::NEG_INFINITY {
                lo = lo.min(*t);
            }
        }
        let grund = lo - 0.02;
        let dunkel = |r: usize| -> Vec<f32> {
            // (how high what is higher than a floor stands: a running mean along the rows, then along the columns)
            let mut a: Vec<f32> = self.tief.iter().map(|t| if *t > f32::NEG_INFINITY { *t } else { grund }).collect();
            for _ in 0..2 {
                for quer in [false, true] {
                    let mut b = vec![0.0f32; S * S];
                    for i in 0..S {
                        let at = |k: usize| if quer { k * S + i } else { i * S + k };
                        let mut s = 0.0f32;
                        for k in 0..=r.min(S - 1) {
                            s += a[at(k)];
                        }
                        let mut zahl = r + 1;
                        for k in 0..S {
                            b[at(k)] = s / zahl as f32;
                            if k + r + 1 < S {
                                s += a[at(k + r + 1)];
                                zahl += 1;
                            }
                            if k >= r {
                                s -= a[at(k - r)];
                                zahl -= 1;
                            }
                        }
                    }
                    a = b;
                }
            }
            a
        };
        let weit = (0.050 * self.je) as usize;
        let (eng, breit) = (dunkel((weit / 4).max(2)), dunkel(weit.max(6)));
        let mut farbe = vec![[0.0f32; 4]; F * F];
        let mut normal = vec![[0.0f32, 0.0, 1.0]; F * F];
        for y in 0..F {
            for x in 0..F {
                let (mut c, mut n, mut da) = ([0.0f32; 3], [0.0f32; 3], 0.0f32);
                for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = (2 * y + b) * S + 2 * x + a;
                    let t = self.tief[i];
                    if t == f32::NEG_INFINITY {
                        continue;
                    }
                    let ueber = 14.0 * (eng[i] - t).max(0.0) + 9.0 * (breit[i] - t).max(0.0);
                    let frei = 0.36 + 0.64 * exp(-stark * ueber);
                    // (what stands out of the rest gets a little more)
                    let k = frei * (1.0 + 0.9 * (t - breit[i]).clamp(0.0, 0.12));
                    for q in 0..3 {
                        c[q] += self.farbe[i][q] * k;
                        n[q] += self.normal[i][q];
                    }
                    da += 1.0;
                }
                if da > 0.0 {
                    farbe[y * F + x] = [c[0] / da, c[1] / da, c[2] / da, 0.25 * da];
                    normal[y * F + x] = einheit(n);
                }
            }
        }
        (farbe, normal)
    }
}

// ---- the broad-leaved ones

/// a twig with its side twigs and leaves
#[derive(Clone, Copy)]
struct Laub {
    /// leaves: length, breadth as a share of it, their shape, their fold
    l: [f32; 2],
    b: f32,
    form: Form,
    falte: f32,
    /// metres from leaf to leaf along a twig, how far they stand off it (rad)
    je: f32,
    ab: f32,
    /// side twigs, how far they reach (a share of the field), how far they stand off the stem (rad), in how flat a layer it all lies (1: flat)
    seiten: i32,
    weit: f32,
    winkel: f32,
    flach: f32,
    /// how far leaves hang
    haengt: f32,
    /// colours (linear): old leaves, young ones at the ends, now and then one of another
    alt: Farbe,
    jung: Farbe,
    selten: Farbe,
    holz: Farbe,
}

/// (0 .. 1 as one sees it to light)
fn lin(c: Farbe) -> Farbe {
    c.map(|v| if v <= 0.04045 { v / 12.92 } else { landstrich::math::powf((v + 0.055) / 1.055, 2.4) })
}

fn laub(b: Bogen) -> Laub {
    let holz = lin([0.36, 0.29, 0.21]);
    let v = |l: [f32; 2], b, form, falte, je, ab, seiten, weit, winkel, flach, haengt, alt: Farbe, jung: Farbe, selten: Farbe| Laub { l, b, form, falte, je, ab, seiten, weit, winkel, flach, haengt, alt: lin(alt), jung: lin(jung), selten: lin(selten), holz };
    match b {
        //                       length          broad  shape          fold  each   off   side reach angle flat hang   old                    young                  rare
        Bogen::Linde => v([0.070, 0.105], 0.86, Form::Rund, 0.18, 0.045, 1.05, 9, 0.60, 0.85, 0.45, 0.35, [0.345, 0.455, 0.205], [0.500, 0.590, 0.270], [0.560, 0.600, 0.330]),
        Bogen::Ahorn => v([0.110, 0.155], 1.05, Form::Stern, 0.12, 0.070, 1.00, 8, 0.60, 0.80, 0.50, 0.30, [0.340, 0.450, 0.175], [0.490, 0.580, 0.230], [0.560, 0.570, 0.260]),
        Bogen::Eiche => v([0.095, 0.135], 0.62, Form::Lappen, 0.16, 0.042, 0.85, 9, 0.56, 0.95, 0.25, 0.10, [0.325, 0.425, 0.180], [0.490, 0.560, 0.235], [0.550, 0.520, 0.270]),
        Bogen::Pappel => v([0.060, 0.085], 0.90, Form::Dreieck, 0.12, 0.042, 1.25, 9, 0.58, 0.60, 0.20, 0.45, [0.360, 0.465, 0.225], [0.510, 0.590, 0.300], [0.600, 0.630, 0.420]),
        Bogen::Birke => v([0.042, 0.060], 0.80, Form::Dreieck, 0.10, 0.030, 0.95, 10, 0.60, 0.70, 0.25, 0.85, [0.400, 0.500, 0.215], [0.550, 0.620, 0.290], [0.660, 0.620, 0.270]),
        Bogen::Busch => v([0.045, 0.072], 0.68, Form::Oval, 0.16, 0.030, 0.95, 10, 0.62, 0.90, 0.20, 0.10, [0.345, 0.445, 0.200], [0.510, 0.580, 0.275], [0.590, 0.540, 0.300]),
        Bogen::Apfel => v([0.055, 0.085], 0.62, Form::Oval, 0.24, 0.036, 0.90, 9, 0.58, 0.95, 0.15, 0.20, [0.365, 0.460, 0.235], [0.510, 0.580, 0.330], [0.620, 0.590, 0.330]),
        // (a beech: small leaves in level layers)
        _ => v([0.060, 0.090], 0.62, Form::Oval, 0.16, 0.036, 0.90, 10, 0.60, 0.92, 0.70, 0.12, [0.330, 0.445, 0.170], [0.500, 0.600, 0.230], [0.590, 0.580, 0.260]),
    }
}

impl Feld {
    /// a twig from p along d, `lang` long, with leaves by turns; `ende`: how far out in the whole it begins and ends (0 .. 1: young leaves)
    #[allow(clippy::too_many_arguments)]
    fn zweig(&mut self, g: &Laub, p: V, d: V, lang: f32, r: f32, ende: [f32; 2], dicht: f32) {
        let n = (lang / g.je / 1.0) as i32 + 1;
        let je = lang / n as f32;
        let (mut p, mut d) = (p, einheit(d));
        let mut seite = if self.w(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 };
        for i in 0..n {
            let t = i as f32 / n as f32;
            let k = [self.w(-0.10, 0.10), self.w(-0.10, 0.06), self.w(-0.06, 0.06)];
            d = einheit(plus(d, k));
            let q = plus(p, mal(d, je));
            let rr = |t: f32| r * (1.0 - 0.75 * t) + 0.0011;
            self.stiel(p, q, [rr(t), rr(t + 1.0 / n as f32)], g.holz);
            p = q;
            let am_ende = i + 1 == n || !self.im_rund(plus(p, mal(d, je)), g.l[1]);
            let zahl = if am_ende { 3 } else { 1 };
            for j in 0..zahl {
                if !am_ende && self.w(0.0, 1.0) > dicht {
                    seite = -seite;
                    continue;
                }
                // ---- the way it points: off the twig to one side, a little out of the layer, hanging
                let quer = einheit([-d[1], d[0], 0.0]);
                let ab = if am_ende { (j as f32 - 1.0) * 0.75 } else { seite * g.ab } + self.w(-0.28, 0.28);
                let raus = (1.0 - g.flach) * self.w(-1.0, 1.0) + 0.25 * self.w(-1.0, 1.0);
                let mut e = plus(plus(mal(d, cos(ab)), mal(quer, sin(ab))), [0.0, 0.0, raus]);
                e[1] -= g.haengt * self.w(0.5, 1.3);
                // (its face: towards the light that falls on the card, turned a little)
                let oben = [self.w(-0.45, 0.45), self.w(-0.10, 0.60), 1.0];
                let l = self.w(g.l[0], g.l[1]) * if t < 0.3 { 0.86 } else { 1.0 };
                let aussen = ende[0] + (ende[1] - ende[0]) * t;
                let c = {
                    let j = (aussen * 1.15 - 0.42 + self.w(-0.22, 0.22)).clamp(0.0, 1.0);
                    let c = misch(g.alt, g.jung, j);
                    let c = if self.w(0.0, 1.0) < 0.05 { misch(c, g.selten, 0.75) } else { c };
                    // (some greyer, some deeper)
                    let v = self.w(0.80, 1.16);
                    [c[0] * v * self.w(0.92, 1.08), c[1] * v, c[2] * v * self.w(0.85, 1.12)]
                };
                let stiel = plus(p, mal(einheit(e), 0.12 * l));
                self.stiel(p, stiel, [0.0011, 0.0010], misch(g.holz, g.alt, 0.6));
                self.blatt(stiel, e, oben, l, l * g.b, g.falte * self.w(0.4, 1.6), g.form, c);
                seite = -seite;
            }
            if am_ende {
                break;
            }
        }
    }

    /// a whole field: a stem with its side twigs, as broad as the field
    fn laubfeld(&mut self, g: &Laub, mass: f32) {
        // (first behind, then before: three layers one over the other)
        for lage in 0..3 {
            for b in &mut self.bucht {
                *b += 1.9;
            }
            let z = [-0.10, 0.0, 0.09][lage] * mass;
            let schief = self.w(-0.16, 0.16) + [0.16, -0.14, 0.03][lage];
            let hoch = mass * [0.80, 0.90, 0.74][lage];
            let mut p = [0.0, 0.0, 0.3 * z];
            let mut d = einheit([schief, 1.0, 0.0]);
            let n = g.seiten;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let q = plus(p, mal(d, hoch / n as f32 * if i == 0 { 1.4 } else { 0.96 }));
                self.stiel(p, q, [0.0075 * (1.0 - 0.8 * t) + 0.0015, 0.0075 * (1.0 - 0.8 * (t + 0.1).min(1.0)) + 0.0015], g.holz);
                p = [q[0], q[1], q[2] + (z - q[2]) * 0.35];
                d = einheit(plus(d, [self.w(-0.10, 0.10) - 0.35 * p[0] / mass, 0.10, self.w(-0.05, 0.05)]));
                if i == n {
                    self.zweig(g, p, d, 0.17 * mass, 0.002, [0.85, 1.0], 1.0);
                    break;
                }
                // (longest a little below the middle: the whole is round)
                let s = if (i + lage as i32) % 2 == 0 { 1.0 } else { -1.0 };
                for s in [s, -s] {
                    let rund = wurzel((1.0 - (t - 0.42) * (t - 0.42) * 2.5).max(0.05));
                    let lang = g.weit * mass * rund * self.w(0.62, 1.0) * if s < 0.0 { 0.92 } else { 1.0 };
                    let w = g.winkel * self.w(0.80, 1.20) * (1.0 - 0.25 * t) * s;
                    let quer = [d[1], -d[0], 0.0];
                    let e = plus(plus(mal(d, cos(w)), mal(quer, sin(w))), [0.0, 0.0, (1.0 - g.flach) * self.w(-0.55, 0.65)]);
                    self.zweig(g, p, e, lang.min(0.52 * mass), 0.003, [0.25 + 0.3 * t, 1.0], 0.80);
                    if self.w(0.0, 1.0) < [0.72, 0.62, 0.55][lage] {
                        break;
                    }
                }
            }
        }
    }

    /// leaflets in pairs along a stalk (an ash), or seven about a point (a chestnut)
    fn fiederblatt(&mut self, p: V, d: V, lang: f32, paare: i32, c: Farbe, stiel: Farbe) {
        let d = einheit(d);
        let quer = einheit([-d[1], d[0], 0.2 * self.w(-1.0, 1.0)]);
        let oben = [self.w(-0.35, 0.35), self.w(-0.1, 0.5), 1.0];
        let e = plus(p, mal(d, lang));
        self.stiel(p, e, [0.0018, 0.0010], stiel);
        for i in 0..paare {
            let t = 0.28 + 0.66 * i as f32 / (paare - 1).max(1) as f32;
            let o = plus(p, mal(d, lang * t));
            for s in [-1.0f32, 1.0] {
                let w = s * self.w(0.80, 1.10);
                let r = plus(mal(d, cos(w)), mal(quer, sin(w)));
                let l = lang * 0.33 * (1.0 - 0.25 * t) * self.w(0.85, 1.1);
                let v = self.w(0.86, 1.12);
                self.blatt(o, r, oben, l, 0.36 * l, 0.22, Form::Lanzett, hell(c, v));
            }
        }
        self.blatt(e, d, oben, 0.31 * lang, 0.12 * lang, 0.22, Form::Lanzett, c);
    }

    fn handblatt(&mut self, p: V, d: V, l: f32, c: Farbe, stiel: Farbe) {
        let d = einheit(d);
        let e = plus(p, mal(d, 0.7 * l));
        self.stiel(p, e, [0.0025, 0.0018], stiel);
        let oben = einheit([self.w(-0.5, 0.5), self.w(-0.1, 0.7), 1.0]);
        let quer = einheit(kreuz(oben, d));
        for i in 0..7 {
            let w = (i as f32 - 3.0) * 0.62;
            let r = plus(plus(mal(d, cos(w)), mal(quer, sin(w))), mal(oben, -0.12));
            let k = l * [0.55, 0.78, 0.95, 1.05, 0.95, 0.78, 0.55][i];
            let v = self.w(0.86, 1.10);
            self.blatt(e, r, oben, k, 0.40 * k, 0.20, Form::Oval, hell(c, v));
        }
    }

    // ---- needles

    /// a twig with needles all round it
    #[allow(clippy::too_many_arguments)]
    fn nadelzweig(&mut self, a: V, b: V, l: f32, je: f32, dick: f32, kamm: f32, c: [Farbe; 2], holz: Farbe) {
        let d = minus(b, a);
        let lang = wurzel(punkt(d, d)).max(1e-4);
        let d = mal(d, 1.0 / lang);
        let quer = einheit([-d[1], d[0], 0.0]);
        self.stiel(a, b, [0.0022, 0.0012], holz);
        let n = (lang / je) as i32 + 1;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let p = plus(a, mal(d, lang * t));
            for s in [-1.0f32, 1.0, 0.0] {
                // (those along the upper side stand towards the eye)
                let w = self.w(0.55, 1.10);
                let raus = if s == 0.0 { self.w(0.5, 1.0) } else { self.w(-0.35, 0.55) * (1.0 - kamm) };
                let e = plus(plus(mal(d, cos(w)), mal(quer, s * sin(w) + if s == 0.0 { self.w(-0.4, 0.4) } else { 0.0 })), [0.0, 0.0, raus]);
                let k = l * self.w(0.75, 1.10) * (1.0 - 0.25 * t);
                let v = self.w(0.78, 1.18);
                let farbe = hell(misch(c[0], c[1], (t * 0.8 + self.w(-0.2, 0.3)).clamp(0.0, 1.0)), v);
                self.nadel(p, plus(p, mal(einheit(e), k)), dick, farbe);
            }
        }
        let e = plus(b, mal(d, 0.6 * l));
        self.nadel(b, e, dick, c[1]);
    }

    /// a conifer's bough from above: its stem from below, side twigs with twigs of their own
    fn bough(&mut self, g: &Zapfen, mass: f32) {
        let schief = self.w(-0.05, 0.05);
        let mut stamm = vec![[0.0, 0.0, 0.0]];
        let n = g.zahl;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            stamm.push([schief * mass * t + 0.012 * mass * self.w(-1.0, 1.0), 0.95 * mass * t, 0.02 * mass * sin(3.0 * t)]);
        }
        for i in 0..n as usize {
            let t = i as f32 / n as f32;
            self.stiel(stamm[i], stamm[i + 1], [0.010 * mass * (1.0 - 0.85 * t), 0.010 * mass * (0.96 - 0.85 * t)], g.holz);
            for s in [-1.0f32, 1.0] {
                // (short at its foot, then longest, narrower to the tip)
                let breit = (0.50 + 1.6 * t).min(1.0) * (1.0 - landstrich::math::powf(t, 1.6)) + 0.04;
                let lang = 0.47 * mass * breit * self.w(0.78, 1.04);
                let w = s * (g.winkel + self.w(-0.10, 0.10)) * (1.0 - 0.25 * t);
                let z = self.w(-0.020, 0.010) * mass;
                let d = [sin(w), cos(w), 0.0];
                let mut p = stamm[i];
                let k = ((lang / (g.je * mass)) as i32).max(1);
                for j in 0..k {
                    let u = j as f32 / k as f32;
                    let q = plus(p, plus(mal(d, lang / k as f32), [0.0, -g.haengt * lang / k as f32 * u, (z - 0.04 * lang) / k as f32]));
                    self.nadelzweig(p, q, g.l, g.dicht, g.dick, 0.3, g.farbe, g.holz);
                    // (its own twigs, shorter towards its end)
                    if k > 1 {
                        for r in [-1.0f32, 1.0] {
                            let m = 0.34 * lang * (1.0 - 0.75 * u) * self.w(0.6, 1.05);
                            if m < 0.02 {
                                continue;
                            }
                            let w = w + r * (0.75 + self.w(-0.15, 0.15));
                            let e = plus(p, [m * sin(w), m * cos(w), self.w(-0.10, 0.12) * m]);
                            self.nadelzweig(p, e, g.l, g.dicht, g.dick, 0.3, g.farbe, g.holz);
                        }
                    }
                    p = q;
                }
            }
        }
        let (a, b) = (stamm[n as usize - 1], stamm[n as usize]);
        self.nadelzweig(a, b, g.l, g.dicht, g.dick, 0.0, [g.farbe[1], g.farbe[1]], g.holz);
    }

    /// what hangs from a bough, seen from its side: the bough along the upper edge
    fn vorhang(&mut self, g: &Zapfen, mass: f32) {
        let zahl = (13.0 * mass / 1.9) as i32 + 8;
        self.stiel([-0.49 * mass, 0.955 * mass, 0.0], [0.49 * mass, 0.93 * mass, 0.0], [0.007 * mass, 0.002 * mass], g.holz);
        for lage in 0..2 {
            for i in 0..zahl {
                let t = (i as f32 + self.w(0.1, 0.9)) / zahl as f32;
                let x = (t - 0.5) * 0.96 * mass;
                let lang = mass * (0.20 + 1.05 * t * (1.0 - t)) * self.w(0.62, 1.0) * if lage == 0 { 1.1 } else { 0.9 };
                let z = [-0.05, 0.02][lage] * mass;
                let mut p = [x, 0.94 * mass, z];
                let k = 5;
                let neigt = self.w(-0.16, 0.16);
                for j in 0..k {
                    let u = j as f32 / k as f32;
                    let q = plus(p, [neigt * lang / k as f32, -lang / k as f32, 0.0]);
                    self.nadelzweig(p, q, g.l, g.dicht, g.dick, 0.0, g.farbe, g.holz);
                    for r in [-1.0f32, 1.0] {
                        let m = 0.24 * lang * (1.0 - 0.6 * u) * self.w(0.5, 1.0);
                        let e = plus(p, [r * 0.62 * m, -0.80 * m, self.w(-0.2, 0.3) * m]);
                        self.nadelzweig(p, e, g.l, g.dicht, g.dick, 0.0, g.farbe, g.holz);
                    }
                    p = q;
                }
            }
        }
    }

    /// a pine's: tufts of long needles at the ends of a few twigs
    fn schopf(&mut self, mass: f32, zahl: i32, farbe: [Farbe; 2]) {
        let holz = lin([0.45, 0.33, 0.22]);
        for i in 0..zahl {
            let t = (i as f32 + 0.5) / zahl as f32;
            // (over a round, the outer ones first: those in the middle lie on them)
            let r = 0.33 * mass * wurzel(1.0 - t);
            let w = i as f32 * 2.399_963 + self.w(-0.3, 0.3);
            let o = [r * cos(w), 0.50 * mass + 0.98 * r * sin(w), (0.02 + 0.13 * t) * mass];
            let von = [0.35 * o[0], 0.15 * mass + 0.35 * o[1], -0.06 * mass];
            self.stiel(von, o, [0.0055, 0.0035], holz);
            let aus = einheit(minus(o, von));
            let l = self.w(0.115, 0.185) * mass / 1.05;
            for k in 0..150 {
                let (a, y) = (k as f32 * 2.399_963 + self.w(-0.2, 0.2), 1.0 - 1.35 * (k as f32 + 0.5) / 150.0);
                let q = wurzel((1.0 - y * y).max(0.0));
                // (a brush: most of them forwards)
                let (u, v) = (einheit(kreuz([0.13, 0.21, 0.97], aus)), kreuz(aus, einheit(kreuz([0.13, 0.21, 0.97], aus))));
                let e = plus(mal(aus, y * 0.75 + 0.25), plus(mal(u, q * cos(a)), mal(v, q * sin(a))));
                let e = [e[0], e[1] + 0.10, e[2] + 0.25];
                let v = self.w(0.76, 1.22);
                let c = hell(misch(farbe[0], farbe[1], (0.5 * y + 0.5) * self.w(0.5, 1.1)), v);
                self.nadel(o, plus(o, mal(einheit(e), l * self.w(0.82, 1.08))), 0.0021, c);
            }
        }
    }

    /// twigs without a leaf
    fn duerr(&mut self, p: V, d: V, lang: f32, r: f32, tiefe: i32, c: Farbe) {
        let n = 6;
        let (mut p, mut d) = (p, einheit(d));
        for i in 0..n {
            let t = i as f32 / n as f32;
            let q = plus(p, mal(d, lang / n as f32));
            self.stiel(p, q, [r * (1.0 - 0.8 * t), r * (0.87 - 0.8 * t)], hell(c, self.w(0.85, 1.12)));
            p = q;
            d = einheit(plus(d, [self.w(-0.24, 0.24), self.w(-0.20, 0.16), self.w(-0.10, 0.10)]));
            if tiefe > 0 && i > 0 {
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                let w = s * self.w(0.6, 1.1);
                let e = [d[0] * cos(w) - d[1] * sin(w), d[0] * sin(w) + d[1] * cos(w), self.w(-0.3, 0.3)];
                self.duerr(p, e, lang * (0.62 - 0.35 * t) * self.w(0.6, 1.0), 0.55 * r * (1.0 - 0.6 * t), tiefe - 1, c);
            }
        }
    }
}

/// a conifer's bough: side twigs, their angle, metres from twig to twig on them (a share of the field), how far they hang; needles: length, from one to
/// the next, breadth; colours
struct Zapfen {
    zahl: i32,
    winkel: f32,
    je: f32,
    haengt: f32,
    l: f32,
    dicht: f32,
    dick: f32,
    farbe: [Farbe; 2],
    holz: Farbe,
}

fn zapfen(b: Bogen) -> Zapfen {
    let holz = lin([0.38, 0.28, 0.20]);
    match b {
        Bogen::Tanne => Zapfen { zahl: 17, winkel: 1.12, je: 0.052, haengt: 0.05, l: 0.034, dicht: 0.0068, dick: 0.0040, farbe: [lin([0.190, 0.300, 0.190]), lin([0.330, 0.450, 0.260])], holz },
        Bogen::Laerche => Zapfen { zahl: 14, winkel: 0.95, je: 0.070, haengt: 0.25, l: 0.034, dicht: 0.0095, dick: 0.0030, farbe: [lin([0.370, 0.470, 0.220]), lin([0.500, 0.590, 0.290])], holz: lin([0.46, 0.36, 0.24]) },
        _ => Zapfen { zahl: 19, winkel: 0.86, je: 0.050, haengt: 0.12, l: 0.030, dicht: 0.0062, dick: 0.0038, farbe: [lin([0.205, 0.300, 0.165]), lin([0.350, 0.455, 0.225])], holz },
    }
}

/// one field of a sheet: n from the upper left
fn feld(b: Bogen, n: usize) -> Feld {
    let m = mass(b);
    let mut f = Feld::neu(m, b as u32 * 64 + n as u32 + 1);
    match b {
        Bogen::Eiche | Bogen::Esche if n == 3 => {
            // ---- ivy as it covers a trunk: leaf over leaf
            let (alt, jung, st) = (lin([0.215, 0.315, 0.150]), lin([0.370, 0.470, 0.210]), lin([0.40, 0.36, 0.22]));
            for i in 0..230 {
                let (x, y) = (f.w(-0.44, 0.44) * m, f.w(0.04, 0.93) * m);
                let z = 0.10 * i as f32 / 230.0;
                let w = f.w(-2.3, 2.3);
                let l = f.w(0.060, 0.100);
                let k = f.w(0.0, 1.0);
                let c = hell(misch(alt, jung, k * k), f.w(0.85, 1.12));
                let d = [sin(w), -0.55 - 0.5 * cos(w).abs(), 0.1];
                f.stiel([x, y + 0.02, z - 0.03], [x, y, z], [0.0014, 0.0014], st);
                let o = [f.w(-0.4, 0.4), f.w(0.0, 0.7), 1.0];
                f.blatt([x, y, z], d, o, l, 1.05 * l, 0.12, Form::Efeu, c);
            }
        }
        Bogen::Esche => {
            let (alt, jung, st) = (lin([0.340, 0.455, 0.185]), lin([0.490, 0.590, 0.250]), lin([0.45, 0.48, 0.26]));
            let holz = lin([0.42, 0.38, 0.30]);
            for lage in 0..2 {
                let z = [-0.08, 0.04][lage];
                f.stiel([0.0, 0.0, z], [0.02, 0.55 * m, z], [0.010, 0.004], holz);
                for i in 0..13 {
                    let t = (i as f32 + 0.5) / 13.0;
                    let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let w = s * (1.45 - 1.25 * t) + f.w(-0.15, 0.15);
                    let c = hell(misch(alt, jung, (t * 0.9 + f.w(-0.2, 0.2)).clamp(0.0, 1.0)), f.w(0.85, 1.1));
                    let l = m * f.w(0.27, 0.36);
                    let p = [0.0, m * (0.10 + 0.47 * t), z];
                    let d = [sin(w), cos(w) - 0.12, f.w(-0.3, 0.45)];
                    f.fiederblatt(p, d, l, 5, c, st);
                    // (some stand towards the eye: short to see, before the stalk)
                    if i % 3 == 1 {
                        let d = [0.5 * sin(w), 0.4, 1.0];
                        f.fiederblatt([p[0], p[1], p[2] + 0.03], d, l, 5, c, st);
                    }
                }
            }
        }
        Bogen::Kastanie => {
            let (alt, jung, st) = (lin([0.300, 0.415, 0.165]), lin([0.450, 0.550, 0.220]), lin([0.44, 0.46, 0.25]));
            let holz = lin([0.36, 0.30, 0.24]);
            for lage in 0..3 {
                let z = [-0.14, -0.02, 0.10][lage];
                f.stiel([0.0, 0.0, z], [0.0, 0.60 * m, z], [0.012, 0.006], holz);
                for i in 0..6 {
                    let t = (i as f32 + 0.5) / 6.0;
                    let s = if (i + lage) % 2 == 0 { 1.0 } else { -1.0 };
                    let w = s * (1.55 - 1.35 * t) + f.w(-0.2, 0.2);
                    let c = hell(misch(alt, jung, (t * 0.8 + f.w(-0.2, 0.2)).clamp(0.0, 1.0)), f.w(0.86, 1.1));
                    let p = [0.0, m * (0.14 + 0.44 * t), z];
                    let d = [sin(w), cos(w) - 0.15, f.w(-0.2, 0.5)];
                    let l = m * f.w(0.150, 0.195);
                    f.handblatt(p, d, l, c, st);
                    if i % 2 == 0 {
                        let d = [f.w(-0.5, 0.5), 0.35, 1.0];
                        f.handblatt([p[0], p[1] + 0.05 * m, p[2]], d, 0.9 * l, c, st);
                    }
                }
            }
        }
        Bogen::Weide => {
            // ---- a white willow's: slender shoots up and out, narrow leaves, silver beneath
            let (alt, jung, silber) = (lin([0.400, 0.490, 0.290]), lin([0.530, 0.600, 0.370]), lin([0.640, 0.690, 0.560]));
            let holz = lin([0.48, 0.42, 0.25]);
            for lage in 0..3 {
                for i in 0..9 {
                    let t = (i as f32 + f.w(0.2, 0.8)) / 9.0 * 2.0 - 1.0;
                    let mut p = [0.02 * t, 0.02, [-0.09, 0.0, 0.08][lage]];
                    let mut d = einheit([0.95 * t, 1.0, f.w(-0.2, 0.2)]);
                    let lang = m * (0.92 - 0.28 * t.abs()) * f.w(0.75, 1.0);
                    let zahl = (lang / 0.024) as i32;
                    for k in 0..zahl {
                        let u = k as f32 / zahl as f32;
                        let q = plus(p, mal(d, lang / zahl as f32));
                        f.stiel(p, q, [0.004 * (1.0 - 0.8 * u), 0.004 * (0.98 - 0.8 * u)], holz);
                        p = q;
                        d = einheit(plus(d, [0.030 * t + f.w(-0.04, 0.04), -0.034 * u - 0.012 * t.abs(), 0.0]));
                        if u < 0.12 {
                            continue;
                        }
                        for s in [-1.0f32, 1.0] {
                            let quer = [-d[1] * s, d[0] * s, 0.0];
                            let e = plus(plus(mal(d, 0.85), mal(quer, f.w(0.35, 0.85))), [0.0, -0.15, f.w(-0.4, 0.4)]);
                            let l = f.w(0.060, 0.092) * (1.0 - 0.3 * u);
                            let c = if f.w(0.0, 1.0) < 0.28 { silber } else { misch(alt, jung, u * f.w(0.5, 1.2)) };
                            let v = f.w(0.84, 1.12);
                            let o = [f.w(-0.6, 0.6), f.w(-0.2, 0.6), 1.0];
                            f.blatt(p, e, o, l, 0.19 * l, 0.10, Form::Lanzett, hell(c, v));
                        }
                    }
                }
            }
        }
        Bogen::Fichte | Bogen::Tanne | Bogen::Laerche => {
            let g = zapfen(b);
            match n {
                0 | 1 => f.bough(&g, m),
                2 => f.vorhang(&g, m),
                _ => {
                    // ---- the tip: a leader with a few whorls, seen from its side
                    f.stiel([0.0, 0.0, 0.0], [0.0, 0.92 * m, 0.0], [0.012, 0.003], g.holz);
                    for i in 0..15 {
                        let t = i as f32 / 15.0;
                        let y = m * (0.02 + 0.86 * t);
                        for s in [-1.0f32, 1.0, 0.35, -0.4] {
                            let lang = m * 0.45 * (1.0 - 0.86 * t) * f.w(0.7, 1.0) * s;
                            let p = [0.0, y, 0.04 * s];
                            let e = [lang, y + lang.abs() * (0.05 + 0.75 * t), 0.06 * s];
                            f.nadelzweig(p, e, g.l, g.dicht, g.dick, 0.0, g.farbe, g.holz);
                            for r in [0.45f32, 0.75] {
                                let q = plus(p, mal(minus(e, p), r));
                                let h = [q[0] + 0.12 * lang, q[1] - 0.16 * lang.abs(), q[2]];
                                f.nadelzweig(q, h, g.l, g.dicht, g.dick, 0.0, g.farbe, g.holz);
                            }
                        }
                    }
                    f.nadelzweig([0.0, 0.70 * m, 0.0], [0.0, 0.95 * m, 0.0], g.l, g.dicht, g.dick, 0.0, [g.farbe[1]; 2], g.holz);
                }
            }
        }
        Bogen::Kiefer => f.schopf(m, 10 + 2 * n as i32, [lin([0.215, 0.310, 0.175]), lin([0.390, 0.480, 0.270])]),
        Bogen::Duerr => {
            let g = f.w(0.42, 0.54);
            let c = lin([g, 0.94 * g, 0.85 * g]);
            for i in 0..4 {
                let t = (i as f32 - 1.5) * 0.42 + f.w(-0.1, 0.1);
                f.duerr([0.0, 0.0, 0.02 * i as f32], [t, 1.0, 0.0], m * f.w(0.62, 0.88), 0.010, 2, c);
            }
        }
        _ => {
            let g = laub(b);
            f.laubfeld(&g, m);
            if b == Bogen::Apfel {
                for _ in 0..5 {
                    let (x, y, rot) = (f.w(-0.30, 0.30) * m, f.w(0.25, 0.80) * m, f.w(0.0, 1.0));
                    let c = lin([0.62 + 0.10 * rot, 0.48 - 0.26 * rot, 0.18]);
                    let (r, o) = (0.030 * f.je, f.ort([x, y, 0.0]));
                    for py in -(r as i32)..=r as i32 {
                        for px in -(r as i32)..=r as i32 {
                            let (u, v) = (px as f32 / r, py as f32 / r);
                            let q = 1.0 - u * u - v * v;
                            if q > 0.0 {
                                f.punkt(o.0 as i32 + px, o.1 as i32 + py, 0.10 + 0.03 * wurzel(q), c, [u, -v, wurzel(q)]);
                            }
                        }
                    }
                }
            }
        }
    }
    f
}

/// a sheet: its colours (sRGB; alpha: how much of the texel is covered), its normals (y up in the picture)
pub fn bogen(b: Bogen) -> (Vec<u8>, Vec<u8>) {
    let mut farbe = vec![0u8; N * N * 4];
    let mut normal = vec![255u8; N * N * 4];
    let srgb = |v: f32| if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * landstrich::math::powf(v, 1.0 / 2.4) - 0.055 };
    // (a table does: a million powers are slow)
    let tafel: Vec<u8> = (0..4096).map(|i| (srgb(i as f32 / 4095.0) * 255.0 + 0.5) as u8).collect();
    let nadel = matches!(b, Bogen::Fichte | Bogen::Tanne | Bogen::Laerche | Bogen::Kiefer);
    for n in 0..FELDER * FELDER {
        let (c, v) = feld(b, n).fertig(if nadel { 1.35 } else { 1.0 });
        // (where nothing is the field's own mean: no dark rim where the levels mix)
        let mut s = [0.0f64; 4];
        for q in c.iter().filter(|q| q[3] > 0.0) {
            for k in 0..3 {
                s[k] += (q[k] * q[3]) as f64;
            }
            s[3] += q[3] as f64;
        }
        let leer: [f32; 3] = core::array::from_fn(|k| (s[k] / s[3].max(1e-9)) as f32);
        let (x0, y0) = (n % FELDER * F, n / FELDER * F);
        for y in 0..F {
            for x in 0..F {
                let (i, o) = (y * F + x, ((y0 + y) * N + x0 + x) * 4);
                let q = if c[i][3] > 0.0 { [c[i][0], c[i][1], c[i][2]] } else { leer };
                for k in 0..3 {
                    farbe[o + k] = tafel[(q[k].clamp(0.0, 1.0) * 4095.0 + 0.5) as usize];
                }
                farbe[o + 3] = (c[i][3] * 255.0 + 0.5) as u8;
                let w = v[i];
                for k in 0..3 {
                    normal[o + k] = ((w[k] * 0.5 + 0.5) * 255.0 + 0.5) as u8;
                }
            }
        }
    }
    (farbe, normal)
}
