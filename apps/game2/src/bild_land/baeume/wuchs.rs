// bild_land/baeume/wuchs -- how the trees grow: their meshes, in metres, the foot at the origin.  Wood and leaves apart: a bark that repeats, cards
// with twigs on them (zweige.rs)
//
//   Bau         the mesh under way: tubes for what is wood, cards for what is green.  A card has four points of its own, round it one after the other;
//               they say how deep in the crown it hangs and when it goes as one goes away (render3d's Leaves::cards): the crown grows thinner card by
//               card and the others larger, nothing steps
//   laubbaum    a trunk that parts, limbs; on their ends lobes: rounds of twigs, light above and dark below, with the sky between them
//   nadelbaum   a trunk to the top, whorls of boughs round it
//   kiefer      a bare trunk, few crooked boughs, flat rounds of tufts
//   busch, kopfweide, tot
//   Holzstufe   the wood in three finenesses: thin boughs go first

use alloc::vec::Vec;

use landstrich::math::{cos, sin};

use super::zweige::{self, Bogen, FELDER};
use crate::bild_land::haeuser::form::{einheit, kreuz, mal, minus, mitte, plus, punkt, wuerfel, wurzel, V};
use crate::bild_weite::Netz;

const TAU: f32 = core::f32::consts::TAU;
/// turns a card can have (render3d's Leaves::cards)
pub const REIHEN: u32 = 64;

#[derive(Clone, Default)]
pub struct Baumnetz {
    /// the wood, fine, without its twigs, its trunk and limbs alone
    pub holz: [Netz; 3],
    pub laub: Netz,
}

pub struct Bau {
    n: Baumnetz,
    salz: u32,
    z: core::cell::Cell<u32>,
    /// how many cards there are: each its own turn
    karten: u32,
}

/// a direction square to d and as level as can be
fn quer(d: V) -> V {
    einheit(kreuz(if d[1].abs() > 0.96 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, d))
}

/// d turned about the axis a (a unit) by w
fn drehen(d: V, a: V, w: f32) -> V {
    let (s, c) = (sin(w), cos(w));
    plus(plus(mal(d, c), mal(kreuz(a, d), s)), mal(a, punkt(a, d) * (1.0 - c)))
}

impl Bau {
    fn neu(salz: u32) -> Bau {
        Bau { n: Baumnetz::default(), salz: salz.wrapping_mul(7919), z: core::cell::Cell::new(0), karten: 0 }
    }

    fn w(&self, a: f32, b: f32) -> f32 {
        self.z.set(self.z.get().wrapping_add(1));
        a + (b - a) * wuerfel(self.salz.wrapping_add(self.z.get()), 710)
    }

    fn richtung(&self) -> V {
        let (a, y) = (self.w(0.0, TAU), self.w(-1.0, 1.0));
        let r = wurzel((1.0 - y * y).max(0.0));
        [r * cos(a), y, r * sin(a)]
    }

    /// a tube through points, each with its radius, in the finenesses from 0 to `bis` with so many sides
    fn rohr(&mut self, p: &[(V, f32)], bis: usize, seiten: [usize; 3]) {
        // (whole repeats of the bark round it, some 1.1 m each)
        let um = ((TAU * p[0].1 / 1.1 + 0.5) as i32).max(1) as f32;
        for (stufe, seiten) in seiten.into_iter().enumerate().take(bis + 1) {
            let m = &mut self.n.holz[stufe];
            let o = m.0.len() as u32;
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
    }

    /// the turns go over all cards evenly (the golden section); `eher`: 0 .. 1, those above a half go earlier
    fn reihe(&mut self, eher: f32) -> u32 {
        self.karten += 1;
        let g = self.karten as f32 * 0.618_034;
        let g = g - g as i32 as f32;
        ((0.72 * g + 0.28 * eher.clamp(0.0, 0.999)) * REIHEN as f32) as u32 % REIHEN
    }

    /// four corners (left below, right below, right above, left above) with a piece of a field on them; `tief`: steps of darkness (0 ..= 7)
    #[allow(clippy::too_many_arguments)]
    fn viereck(&mut self, p: [V; 4], n: [V; 4], feld: u32, u: [f32; 2], v: [f32; 2], tief: f32, reihe: u32) {
        let m = &mut self.n.laub;
        let k = m.0.len() as u32;
        let je = 1.0 / FELDER as f32;
        let (fx, fy) = ((feld as usize % FELDER) as f32, (feld as usize / FELDER) as f32);
        // (never on a whole number: that says something else)
        let e = |v: f32| 0.004 + 0.992 * v;
        // (a part of a step: some cards take one more)
        let tief = tief.clamp(0.0, 7.0);
        let tief = (tief as i32 as f32 + if wuerfel(self.salz ^ k, 77) < tief - tief as i32 as f32 { 1.0 } else { 0.0 }).min(7.0);
        for (i, (a, b)) in [(u[0], v[0]), (u[1], v[0]), (u[1], v[1]), (u[0], v[1])].into_iter().enumerate() {
            m.0.push(p[i]);
            m.1.push(n[i]);
            m.2.push([(fx + e(a)) * je + tief + 8.0 * i as f32, (fy + e(b)) * je + reihe as f32]);
        }
        m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    /// a card: the middle of its lower edge, along it to its upper one, half its breadth
    #[allow(clippy::too_many_arguments)]
    fn karte(&mut self, fuss: V, auf: V, halb: V, n: V, feld: u32, tief: f32, reihe: u32) {
        let o = plus(fuss, auf);
        self.viereck([minus(fuss, halb), plus(fuss, halb), plus(o, halb), minus(o, halb)], [n; 4], feld, [0.0, 1.0], [1.0, 0.0], tief, reihe);
    }

    /// a trunk's lower end: broader where its roots go out
    fn fuss(r: f32) -> [(V, f32); 4] {
        [([0.0, -0.5, 0.0], 1.95 * r), ([0.0, 0.05, 0.0], 1.55 * r), ([0.0, 0.40, 0.0], 1.22 * r), ([0.0, 1.10, 0.0], 1.03 * r)]
    }

    /// ivy round a trunk up to `hoch`
    fn efeu(&mut self, achse: &dyn Fn(f32) -> V, r: f32, hoch: f32) {
        let n = (hoch * 2.6) as i32;
        for i in 0..n {
            let t = (i as f32 + self.w(0.0, 1.0)) / n as f32;
            // (thinner towards its top)
            if self.w(0.0, 1.0) < t * t * 0.8 {
                continue;
            }
            let w = i as f32 * 2.399_963 + self.w(-0.4, 0.4);
            let g = self.w(0.85, 1.25);
            let c = achse(t * hoch);
            let aus = [cos(w), 0.0, sin(w)];
            let p = plus(c, mal(aus, r * 1.05 + self.w(0.03, 0.12)));
            let halb = mal([-sin(w), 0.0, cos(w)], 0.42 * g);
            let n = einheit([aus[0], 0.35, aus[2]]);
            let reihe = self.reihe(0.5);
            let tief = self.w(1.0, 3.0);
            self.karte([p[0], p[1] - 0.5 * g, p[2]], [0.10 * aus[0], g, 0.10 * aus[2]], halb, n, 3, tief, reihe);
        }
    }

    fn fertig(self) -> Baumnetz {
        self.n
    }
}

/// a round of twigs: where, how large, how flat, which way its bough comes in
#[derive(Clone, Copy)]
struct Lappen {
    m: V,
    r: f32,
    flach: f32,
    von: V,
}

/// how much of the sky the other rounds take from a place (0 .. 1), looking up and outwards
fn verdeckt(l: &[Lappen], selbst: usize, p: V, aus: V) -> f32 {
    let mut zu = 0.0;
    for d in [[0.0, 1.0, 0.0], einheit([aus[0], 1.0, aus[2]]), einheit([aus[0], 0.35, aus[2]]), einheit([0.7 * aus[0] - 0.7 * aus[2], 0.7, 0.7 * aus[2] + 0.7 * aus[0]]), einheit([0.7 * aus[0] + 0.7 * aus[2], 0.7, 0.7 * aus[2] - 0.7 * aus[0]])] {
        // (the longest way through a round: a little of one lets the light through)
        let mut weg = 0.0f32;
        for (i, q) in l.iter().enumerate() {
            let e = minus(q.m, p);
            let t = punkt(e, d);
            let ab = punkt(e, e) - t * t;
            let r = 0.86 * q.r;
            if ab < r * r && (t > 0.0 || i == selbst) {
                let h = wurzel(r * r - ab);
                weg += ((t + h).max(0.0) - (t - h).max(0.0)) / r;
            }
        }
        zu += (weg * 0.62).min(1.0) * 0.2;
    }
    zu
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
    /// rounds of twigs, cards to a round of 1 m radius (they go with its square), how large a round is against the crown's radius
    pub lappen: i32,
    pub dicht: f32,
    pub gross: f32,
    pub blatt: Bogen,
    /// how steeply the limbs rise (1: as far up as out), how flat the rounds are, how far the twigs hang
    pub steil: f32,
    pub flach: f32,
    pub haengt: f32,
    /// how crooked, how uneven its outline (0 .. 1)
    pub krumm: f32,
    pub wild: f32,
    /// up to where ivy goes (a share of the trunk below the crown; 0: none)
    pub efeu: f32,
}

fn umriss(g: &Laub, t: f32) -> f32 {
    if t < g.wo {
        let q = 1.0 - t / g.wo.max(0.01);
        g.breit * wurzel((1.0 - q * q * 0.90).max(0.0))
    } else {
        let q = (t - g.wo) / (1.0 - g.wo);
        g.breit * (g.voll * wurzel((1.0 - q * q).max(0.0)) + (1.0 - g.voll) * (1.0 - q)).max(0.03)
    }
}

pub fn laubbaum(g: &Laub, salz: u32) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let h = g.hoch;
    let hk = h - g.ab;
    // ---- the trunk, its parts
    let mut achse: Vec<(V, f32)> = Bau::fuss(g.stamm).to_vec();
    let yg = g.gabel * h;
    let schief = [b.w(-0.035, 0.035) * h, b.w(-0.035, 0.035) * h];
    let am = |t: f32| [schief[0] * t * t, yg * t, schief[1] * t * t];
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        let mut p = am(t);
        if i < 5 {
            p[0] += b.w(-0.7, 0.7) * g.krumm;
            p[2] += b.w(-0.7, 0.7) * g.krumm;
        }
        if p[1] > 1.5 {
            achse.push((p, g.stamm * (1.0 - 0.34 * t)));
        }
    }
    b.rohr(&achse, 2, [11, 7, 5]);
    let gabel = achse[achse.len() - 1];
    let mut leiter: Vec<Vec<(V, f32)>> = Vec::new();
    let a0 = b.w(0.0, TAU);
    for i in 0..g.zinken.max(1) {
        let w = a0 + i as f32 * TAU / g.zinken.max(1) as f32 + b.w(-0.35, 0.35);
        let (weit, hoch) = if g.zinken <= 1 { (0.0, 0.94 * h) } else { (g.breit * b.w(0.28, 0.56), g.ab + hk * b.w(0.62, 0.88)) };
        let e = [gabel.0[0] + weit * cos(w), hoch, gabel.0[2] + weit * sin(w)];
        let r = gabel.1 * if g.zinken <= 1 { 1.0 } else { 0.92 / wurzel(g.zinken as f32) + 0.12 };
        let mut v = alloc::vec![(gabel.0, r)];
        for k in 1..=4 {
            let t = k as f32 / 4.0;
            let mut p = mitte(gabel.0, e, t);
            // (first outwards, then up)
            let bogen = weit * 0.55 * t * (1.0 - t) + if k < 4 { b.w(-1.0, 1.0) * g.krumm } else { 0.0 };
            let neben = if k < 4 { b.w(-1.0, 1.0) * g.krumm } else { 0.0 };
            p[0] += bogen * cos(w) - neben * sin(w);
            p[2] += bogen * sin(w) + neben * cos(w);
            v.push((p, r * (1.0 - 0.84 * t)));
        }
        b.rohr(&v, 2, [7, 5, 3]);
        leiter.push(v);
    }
    // ---- where the rounds are: over the crown's outline by its surface, a few inside
    let mut summe = [0.0f32; 33];
    for i in 0..32 {
        summe[i + 1] = summe[i] + umriss(g, (i as f32 + 0.5) / 32.0) + 0.12 * g.breit;
    }
    let mut lappen: Vec<Lappen> = Vec::new();
    let mut staemme: Vec<(V, f32)> = Vec::new();
    for i in 0..g.lappen {
        let s = (i as f32 + b.w(0.1, 0.9)) / g.lappen as f32 * summe[32];
        let q = summe.iter().position(|v| *v > s).unwrap_or(32).max(1);
        let t = ((q as f32 - 1.0 + (s - summe[q - 1]) / (summe[q] - summe[q - 1]).max(1e-6)) / 32.0).clamp(0.0, 1.0);
        let w = i as f32 * 2.399_963 + b.w(-0.35, 0.35);
        // (large ones at its broadest place, smaller ones at the top and below; its outline in bays)
        let ganz = umriss(g, t);
        let r = (g.gross * g.breit * b.w(0.76, 1.20) * (0.62 + 0.38 * ganz / g.breit)).min(0.95 * ganz.max(0.35 * g.breit));
        let bucht = 1.0 + g.wild * (b.w(-0.30, 0.16) + 0.14 * sin(2.0 * w + a0) + 0.10 * sin(3.0 * w + 2.0 * a0 + 4.0 * t));
        let innen = i % 7 == 5;
        let weit = (ganz * bucht - 0.80 * r).max(0.0) * if innen { b.w(0.1, 0.5) } else { 1.0 };
        let y = g.ab + t * hk;
        let y = y.clamp(g.ab + 0.45 * r, h - 0.72 * r * (1.0 - 0.45 * g.flach));
        let c = [schief[0] * t + weit * cos(w), y, schief[1] * t + weit * sin(w)];
        // ---- the limb that bears it, from the part of the trunk that is nearest to it
        let mut best = (f32::MAX, gabel.0, gabel.1);
        for l in leiter.iter().map(|l| &l[..]).chain([&achse[3..]]) {
            for x in l.windows(2) {
                for z in 0..3 {
                    let p = mitte(x[0].0, x[1].0, z as f32 / 3.0);
                    let d = minus(c, p);
                    let weg = wurzel(d[0] * d[0] + d[2] * d[2]);
                    // (it leaves the trunk below where it ends)
                    let tief = d[1] - g.steil * weg;
                    let k = weg + 1.6 * tief.abs() + if p[1] < 0.80 * g.ab { 6.0 } else { 0.0 };
                    if k < best.0 {
                        best = (k, p, x[0].1 + (x[1].1 - x[0].1) * z as f32 / 3.0);
                    }
                }
            }
        }
        let d = minus(c, best.1);
        let lang = wurzel(punkt(d, d));
        let r0 = (0.013 * lang + 0.010 * r + 0.010).min(0.62 * best.2);
        let mut m = mitte(best.1, c, 0.5);
        m[1] -= 0.09 * lang * (1.0 - g.haengt).max(0.0);
        let q = quer(einheit(d));
        let knick = b.w(-0.10, 0.10) * lang;
        m = plus(m, mal(q, knick));
        b.rohr(&[(best.1, r0), (m, 0.68 * r0), (c, 0.34 * r0)], if r0 > 0.05 { 2 } else { 1 }, [5, 4, 3]);
        lappen.push(Lappen { m: c, r, flach: g.flach, von: einheit(minus(c, m)) });
        staemme.push((m, 0.60 * r0));
    }
    // ---- the twigs on each round
    let kmitte = [0.6 * schief[0], g.ab + 0.40 * hk, 0.6 * schief[1]];
    let karte = zweige::mass(g.blatt);
    for i in 0..lappen.len() {
        let l = lappen[i];
        // ---- boughs of the limb into it: what one sees in the gaps
        let aeste = ((2.2 * l.r) as i32).clamp(2, 6);
        for k in 0..aeste {
            let e = b.richtung();
            let e = einheit(plus(mal(l.von, 0.9), [e[0], 0.55 * e[1] + 0.25, e[2]]));
            let von = mitte(staemme[i].0, l.m, 0.35 + 0.6 * k as f32 / aeste as f32);
            let bis = plus(l.m, [0.72 * l.r * e[0], 0.72 * l.r * e[1] * (1.0 - 0.5 * l.flach), 0.72 * l.r * e[2]]);
            let r = (0.42 * staemme[i].1).min(0.010 * l.r + 0.012);
            let mut m = mitte(von, bis, 0.55);
            m[1] += 0.06 * l.r;
            b.rohr(&[(von, r), (m, 0.6 * r), (bis, 0.2 * r)], 0, [3, 3, 3]);
        }
        let zahl = (g.dicht * l.r * l.r * (1.0 - 0.25 * l.flach)) as i32 + 5;
        for k in 0..zahl {
            // (evenly over its surface, few beneath it)
            let y = 1.0 - 1.62 * (k as f32 + b.w(0.2, 0.8)) / zahl as f32;
            let w = k as f32 * 2.399_963 + b.w(-0.5, 0.5);
            let q = wurzel((1.0 - y * y).max(0.0));
            let e = [q * cos(w), y, q * sin(w)];
            let gr = karte * b.w(0.80, 1.18);
            let tiefe = b.w(0.0, 1.0);
            // (its surface is uneven too)
            let rr = l.r * (0.90 + 0.10 * sin(3.0 * w + 5.0 * y + i as f32)) * (1.0 - 0.34 * tiefe * tiefe);
            let p = plus(l.m, [rr * e[0], rr * e[1] * (1.0 - 0.55 * l.flach), rr * e[2]]);
            // ---- which way it points: along the surface, down it or round it, and out of it; some straight out (they make its edge ragged)
            let tangente = { let t = minus([0.0, 1.0, 0.0], mal(e, e[1])); if punkt(t, t) < 0.02 { quer(e) } else { einheit(t) } };
            let dreh = b.w(-1.0, 1.0);
            let t = drehen(tangente, e, core::f32::consts::PI + 1.35 * dreh);
            let raus = if b.w(0.0, 1.0) < 0.46 { b.w(0.9, 2.4) } else { b.w(0.15, 0.75) };
            let mut auf = einheit(plus(t, mal(e, raus)));
            // (beech and spruce lie in level layers)
            auf = einheit([auf[0], auf[1] * (1.0 - 0.72 * l.flach) - g.haengt * b.w(0.3, 1.2), auf[2]]);
            // ---- its breadth: its face to the outside and up, turned as it comes
            let gesicht = einheit(plus(plus(e, [0.0, 0.42 + 0.9 * l.flach, 0.0]), mal(b.richtung(), 0.85)));
            let s = einheit(kreuz(auf, gesicht));
            let fuss = plus(p, mal(auf, -0.46 * gr));
            let ort = plus(fuss, mal(auf, 0.5 * gr));
            if ort[1] < 0.35 {
                continue;
            }
            // ---- its normal: mostly its round's, some of the whole crown's
            let d = minus(ort, kmitte);
            let ganz = einheit([d[0] / g.breit, d[1] / (0.55 * hk), d[2] / g.breit]);
            let rund = einheit(minus(ort, plus(l.m, [0.0, -0.25 * l.r, 0.0])));
            let n = einheit([0.62 * rund[0] + 0.32 * ganz[0], 0.60 * rund[1] + 0.26 * ganz[1] + 0.16, 0.62 * rund[2] + 0.32 * ganz[2]]);
            // ---- how much light gets there
            let zu = verdeckt(&lappen, i, plus(l.m, mal(minus(ort, l.m), 1.02)), einheit([ganz[0], 0.0, ganz[2]]));
            if zu > 0.93 && b.w(0.0, 1.0) < 0.75 {
                continue;
            }
            let tief = 7.4 * zu * zu + 1.1 * tiefe * tiefe + b.w(-0.6, 0.7);
            let feld = if g.efeu > 0.0 || matches!(g.blatt, Bogen::Eiche | Bogen::Esche) { (b.w(0.0, 2.999)) as u32 } else { (b.w(0.0, 3.999)) as u32 };
            let reihe = b.reihe(0.65 * zu + 0.5 * tiefe);
            b.karte(fuss, mal(auf, gr), mal(s, 0.5 * gr * if k % 2 == 0 { 1.0 } else { -1.0 }), n, feld, tief, reihe);
        }
    }
    if g.efeu > 0.0 {
        let (r, bis) = (0.92 * g.stamm, g.efeu * yg.max(g.ab));
        let bis = bis.min(0.96 * yg);
        b.efeu(&|y| am((y / yg).min(1.0)), r, bis);
    }
    b.fertig()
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
    pub blatt: Bogen,
    pub vorhang: bool,
    /// dead twigs on the trunk below the crown
    pub duerr: i32,
}

pub fn nadelbaum(g: &Nadel, salz: u32) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let h = g.hoch;
    let schief = [b.w(-0.012, 0.012) * h, b.w(-0.012, 0.012) * h];
    let am = |y: f32| { let t = (y / h).max(0.0); [schief[0] * t, y, schief[1] * t] };
    let mut achse: Vec<(V, f32)> = Bau::fuss(g.stamm).iter().map(|p| (p.0.map(|v| v * (0.25 + 0.75 * (h / 12.0).min(1.0))), p.1)).collect();
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        if t * h > 1.6 {
            achse.push((am(t * h * 0.97), (g.stamm * (1.0 - t) + 0.010).max(0.010)));
        }
    }
    if achse.len() < 6 {
        achse.push((am(0.97 * h), 0.008));
    }
    b.rohr(&achse, 2, [10, 6, 4]);
    let hk = h - g.ab;
    // ---- the dead boughs below
    for _ in 0..g.duerr {
        let (t, w, l, f) = (b.w(0.0, 1.0), b.w(0.0, TAU), b.w(0.4, 1.0), b.w(-0.35, 0.10));
        let y = 1.7 + (g.ab + 0.12 * hk - 1.7) * wurzel(t);
        let lang = (0.35 + 1.45 * y / g.ab.max(1.0)) * l;
        let d = einheit([cos(w), f, sin(w)]);
        let p = am(y);
        let e = plus(p, mal(d, lang));
        let mut m = mitte(p, e, 0.55);
        m[1] += 0.06 * lang;
        b.rohr(&[(p, 0.014 + 0.004 * lang), (m, 0.009), (e, 0.003)], 0, [3, 3, 3]);
        let q = quer(d);
        for s in [-1.0f32, 1.0] {
            let k = b.w(0.35, 0.8);
            let von = mitte(p, e, k);
            let bis = plus(von, plus(mal(d, 0.28 * lang), plus(mal(q, s * 0.30 * lang), [0.0, b.w(-0.15, 0.1) * lang, 0.0])));
            b.rohr(&[(von, 0.007), (bis, 0.002)], 0, [3, 3, 3]);
        }
    }
    // ---- the whorls
    let quirle = ((hk / g.je) as i32).max(3);
    let mut dreh = 0.0;
    for q in 0..quirle {
        let t = (q as f32 + 0.3) / quirle as f32;
        dreh += 0.7 + b.w(-0.2, 0.2);
        // (the lowest are thin already: they get no light)
        let kurz = if g.ab > 2.0 { 0.50 + 0.50 * (t / 0.16).min(1.0) } else { 0.90 + 0.10 * (t / 0.1).min(1.0) };
        let voll = g.breit * landstrich::math::powf((1.0 - t).max(0.001), g.spitz) * kurz + 0.14;
        // (the whole tree a little uneven: one side of a stretch longer than the other)
        let seite = b.w(0.0, TAU);
        for i in 0..g.zahl {
            let z = [b.w(-0.28, 0.28), b.w(0.68, 1.14), b.w(-0.16, 0.16), b.w(-0.5, 0.5), b.w(0.0, 1.0)];
            if z[4] < 0.05 {
                continue;
            }
            let w = dreh + i as f32 * TAU / g.zahl as f32 + z[0];
            let lang = voll * z[1] * (1.0 + 0.10 * cos(w - seite));
            let y = g.ab + t * hk + z[3] * g.je * 0.8;
            let steigt = g.unten + (g.oben - g.unten) * t * t + z[2];
            let aus = [cos(w), 0.0, sin(w)];
            let quer = [-sin(w), 0.0, cos(w)];
            let p0 = am(y);
            let p1 = plus(p0, plus(mal(aus, 0.52 * lang), [0.0, 0.52 * lang * steigt, 0.0]));
            let p2 = plus(p1, plus(mal(aus, 0.46 * lang), [0.0, lang * (0.46 * steigt - 0.42 * g.haengt), 0.0]));
            if lang > 1.3 {
                b.rohr(&[(p0, 0.012 + 0.008 * lang), (p1, 0.006 + 0.004 * lang), (p2, 0.003)], 0, [3, 3, 3]);
            }
            // (a bough is a roof: its sides hang)
            let halb = 0.44 * lang;
            let sinkt = 0.30 * halb * (0.35 + g.haengt);
            let seite = |p: V, s: f32, k: f32| plus(p, plus(mal(quer, s * halb * k), [0.0, -sinkt * k, 0.0]));
            let n = |s: f32, u: f32| einheit([aus[0] * u + quer[0] * s * 0.42, 0.74, aus[2] * u + quer[2] * s * 0.42]);
            // (under other boughs it is dark, above all near the trunk)
            let dunkel = 1.3 * (1.0 - t) * if g.ab > 2.0 { 1.0 } else { 0.75 };
            let (innen, vorn) = (3.0 + dunkel + 0.8 * z[4], 0.1 + dunkel + 0.9 * z[4]);
            let feld = u32::from(z[4] > 0.5);
            let reihe = b.reihe(0.4 + 0.4 * (1.0 - t));
            for s in [-1.0f32, 1.0] {
                let (u0, u1) = (0.5, 0.5 + 0.5 * s);
                b.viereck([p0, seite(p0, s, 1.0), seite(p1, s, 1.0), p1], [n(0.0, 0.3), n(s, 0.3), n(s, 0.6), n(0.0, 0.6)], feld, [u0, u1], [1.0, 0.46], innen, reihe);
                b.viereck([p1, seite(p1, s, 1.0), seite(p2, s, 1.0), p2], [n(0.0, 0.6), n(s, 0.6), n(s, 0.9), n(0.0, 0.9)], feld, [u0, u1], [0.46, 0.0], vorn, reihe);
            }
            // ---- its twigs hang from it like a curtain
            if g.vorhang && lang > 0.6 {
                let (a, e) = (mitte(p0, p1, 0.20), mitte(p1, p2, 0.94));
                let u = [0.0, -0.46 * lang * (0.55 + 0.45 * g.haengt), 0.0];
                let s = if (q + i) % 2 == 0 { 0.5 } else { -0.5 };
                let n = einheit([0.60 * aus[0] + s * quer[0], 0.36, 0.60 * aus[2] + s * quer[2]]);
                let reihe = b.reihe(0.75);
                b.viereck([plus(a, u), plus(e, u), e, a], [n; 4], 2, [0.0, 1.0], [1.0, 0.0], 0.5 * (innen + vorn) + 0.8, reihe);
            }
        }
    }
    // ---- the leader
    let k = g.je.min(1.0) * 1.9 + 0.12;
    let s = am(h - 0.80 * k);
    for q in [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.7, 0.0, 0.7]] {
        b.karte(s, [0.0, k, 0.0], mal(q, 0.36 * k), [0.0, 1.0, 0.0], 3, 0.0, 0);
    }
    b.fertig()
}

/// a pine: how high, where its crown begins, its radius, its trunk's, rounds of tufts
pub fn kiefer(hoch: f32, ab: f32, breit: f32, stamm: f32, runden: i32, krumm: f32, salz: u32) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let hk = hoch - ab;
    let schief = [b.w(-0.045, 0.045) * hoch, b.w(-0.045, 0.045) * hoch];
    let (k1, k2) = (b.w(-1.0, 1.0) * krumm, b.w(-1.0, 1.0) * krumm);
    let am = |y: f32| { let t = (y / hoch).clamp(0.0, 1.0); let s = sin(3.1416 * t); [schief[0] * t * t + k1 * s, y, schief[1] * t * t + k2 * s] };
    let mut achse: Vec<(V, f32)> = Bau::fuss(stamm).to_vec();
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        if t * hoch > 1.5 {
            achse.push((am(0.965 * t * hoch), stamm * (1.0 - 0.80 * t * t) + 0.01));
        }
    }
    b.rohr(&achse, 2, [10, 6, 5]);
    let mut lappen: Vec<Lappen> = Vec::new();
    for i in 0..runden {
        let t = (i as f32 + b.w(0.2, 0.8)) / runden as f32;
        let w = i as f32 * 2.399_963 + b.w(-0.5, 0.5);
        let rund = wurzel((1.0 - (t - 0.35) * (t - 0.35) * if t > 0.35 { 2.05 } else { 3.2 }).max(0.02));
        let r = breit * b.w(0.30, 0.46) * (0.65 + 0.35 * rund);
        let weit = (breit * rund - 0.7 * r).max(0.0) * b.w(0.72, 1.12);
        let y = ab + hk * (0.06 + 0.90 * t);
        let c0 = am(y);
        let c = [c0[0] + weit * cos(w), y.min(hoch - 0.35 * r), c0[2] + weit * sin(w)];
        // ---- a crooked bough: level or down at first, then up
        let von = am((y - 0.32 * weit).max(0.62 * ab));
        let d = minus(c, von);
        let lang = wurzel(punkt(d, d));
        let r0 = 0.016 * lang + 0.012;
        let m = plus(mitte(von, c, 0.55), [b.w(-0.09, 0.09) * lang, -0.10 * lang, b.w(-0.09, 0.09) * lang]);
        b.rohr(&[(von, r0), (m, 0.72 * r0), (c, 0.36 * r0)], if r0 > 0.05 { 2 } else { 1 }, [5, 4, 3]);
        for _ in 0..3 {
            let e = b.richtung();
            let bis = plus(c, [0.7 * r * e[0], 0.10 * r + 0.18 * r * e[1], 0.7 * r * e[2]]);
            b.rohr(&[(mitte(m, c, 0.6), 0.34 * r0), (bis, 0.10 * r0)], 0, [3, 3, 3]);
        }
        lappen.push(Lappen { m: c, r, flach: 0.62, von: einheit(d) });
    }
    // ---- dead stubs below the crown
    for i in 0..9 {
        let y = ab * b.w(0.45, 0.98);
        let w = i as f32 * 2.4 + b.w(-0.5, 0.5);
        let l = b.w(0.3, 1.3);
        let p = am(y);
        b.rohr(&[(p, 0.022), (plus(p, [l * cos(w), l * b.w(-0.25, 0.15), l * sin(w)]), 0.005)], 0, [3, 3, 3]);
    }
    let karte = zweige::mass(Bogen::Kiefer);
    let kmitte = [am(ab + 0.45 * hk)[0], ab + 0.45 * hk, am(ab + 0.45 * hk)[2]];
    for i in 0..lappen.len() {
        let l = lappen[i];
        let zahl = (24.0 * l.r * l.r) as i32 + 8;
        for k in 0..zahl {
            let y = 1.0 - 1.35 * (k as f32 + b.w(0.2, 0.8)) / zahl as f32;
            let w = k as f32 * 2.399_963 + b.w(-0.5, 0.5);
            let q = wurzel((1.0 - y * y).max(0.0));
            let e = [q * cos(w), y, q * sin(w)];
            let tiefe = b.w(0.0, 1.0);
            let rr = l.r * (1.0 - 0.35 * tiefe * tiefe);
            let p = plus(l.m, [rr * e[0], 0.42 * rr * e[1], rr * e[2]]);
            let gr = karte * b.w(0.72, 1.12);
            // (tufts look up and out; the card lies across that)
            let blick = einheit([0.75 * e[0] + b.w(-0.5, 0.5), 0.75 + 0.5 * e[1] + b.w(-0.3, 0.3), 0.75 * e[2] + b.w(-0.5, 0.5)]);
            // (some stand on end: its edge is a brush)
            let blick = if k % 3 == 0 { einheit([e[0] + b.w(-0.8, 0.8), 0.25, e[2] + b.w(-0.8, 0.8)]) } else { blick };
            let s = quer(blick);
            let auf = kreuz(blick, s);
            let s = drehen(s, blick, if k % 3 == 0 { b.w(-0.3, 0.3) } else { b.w(0.0, TAU) });
            let auf = if k % 3 == 0 { if auf[1] < 0.0 { mal(auf, -1.0) } else { auf } } else { kreuz(blick, s) };
            let fuss = plus(p, mal(auf, -0.5 * gr));
            let d = minus(p, kmitte);
            let ganz = einheit([d[0] / breit, d[1] / (0.55 * hk), d[2] / breit]);
            let n = einheit([0.55 * e[0] + 0.30 * ganz[0], 0.55 * e[1] + 0.20 * ganz[1] + 0.42, 0.55 * e[2] + 0.30 * ganz[2]]);
            let zu = verdeckt(&lappen, i, p, einheit([ganz[0], 0.0, ganz[2]]));
            let tief = 6.0 * zu * zu + 1.0 * tiefe + b.w(-0.5, 0.6);
            let feld = b.w(0.0, 3.999) as u32;
            let reihe = b.reihe(0.6 * zu + 0.4 * tiefe);
            b.karte(fuss, mal(auf, gr), mal(s, 0.5 * gr), n, feld, tief, reihe);
        }
    }
    b.fertig()
}

/// a bush: stems out of the ground, rounds of twigs on them down to the grass.  `schmal`: a pillar (a juniper, a yew)
#[derive(Clone, Copy)]
pub struct Busch {
    pub hoch: f32,
    pub breit: f32,
    pub lappen: i32,
    /// cards to a round of 1 m radius
    pub dicht: f32,
    pub gross: f32,
    pub blatt: Bogen,
    pub schmal: bool,
    pub karte: f32,
}

pub fn busch(g: &Busch, salz: u32) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let mut lappen: Vec<Lappen> = Vec::new();
    let (h, br) = (g.hoch, g.breit);
    for i in 0..g.lappen {
        let t = (i as f32 + 0.5) / g.lappen as f32;
        let w = i as f32 * 2.399_963 + b.w(-0.4, 0.4);
        // (a dome: the first ones low and far out, the last ones on top)
        let r = g.gross * br * b.w(0.78, 1.22) * if g.schmal { 1.0 - 0.45 * t } else { 1.0 };
        let weit = (br * if g.schmal { (1.0 - 0.75 * t * t).max(0.1) } else { wurzel((1.0 - t * t).max(0.0)) } * b.w(0.80, 1.10) - 0.62 * r).max(0.0);
        let y = (h * if g.schmal { 0.08 + 0.90 * t } else { 0.14 + 0.80 * t * b.w(0.85, 1.1) }).clamp(0.45 * r, (h - 0.55 * r).max(0.45 * r));
        let c = [weit * cos(w), y, weit * sin(w)];
        let r0 = (0.008 + 0.006 * h) * b.w(0.6, 1.0);
        let m = [0.40 * c[0], (0.62 * y).min(0.6 * h), 0.40 * c[2]];
        let f = [0.07 * br * cos(w), -0.08, 0.07 * br * sin(w)];
        b.rohr(&[(f, r0), (m, 0.7 * r0), (c, 0.3 * r0)], usize::from(i % 2 == 0), [4, 3, 3]);
        lappen.push(Lappen { m: c, r, flach: 0.0, von: einheit(minus(c, m)) });
    }
    for i in 0..lappen.len() {
        let l = lappen[i];
        let zahl = (g.dicht * l.r * l.r) as i32 + 4;
        for k in 0..zahl {
            let y = 1.0 - 1.7 * (k as f32 + b.w(0.2, 0.8)) / zahl as f32;
            let w = k as f32 * 2.399_963 + b.w(-0.5, 0.5);
            let q = wurzel((1.0 - y * y).max(0.0));
            let e = [q * cos(w), y, q * sin(w)];
            let gr = g.karte * b.w(0.80, 1.20);
            let tiefe = b.w(0.0, 1.0);
            let p = plus(l.m, mal(e, l.r * (1.0 - 0.35 * tiefe * tiefe)));
            let mut auf = einheit([0.9 * e[0] + b.w(-0.7, 0.7), 0.55 + 0.6 * e[1] + b.w(-0.3, 0.4), 0.9 * e[2] + b.w(-0.7, 0.7)]);
            if g.schmal {
                auf = einheit([0.5 * auf[0], auf[1] + 0.8, 0.5 * auf[2]]);
            }
            let gesicht = einheit(plus(plus(e, [0.0, 0.3, 0.0]), mal(b.richtung(), 0.5)));
            let s = einheit(kreuz(auf, gesicht));
            let mut fuss = plus(p, mal(auf, -0.5 * gr));
            fuss[1] = fuss[1].max(-0.10 * gr);
            let ort = plus(fuss, mal(auf, 0.5 * gr));
            let aus = einheit([ort[0] / br, 0.7 * ort[1] / h, ort[2] / br]);
            let n = einheit([0.50 * e[0] + 0.45 * aus[0], 0.45 * e[1] + 0.25 * aus[1] + 0.28, 0.50 * e[2] + 0.45 * aus[2]]);
            let zu = verdeckt(&lappen, i, ort, einheit([aus[0], 0.0, aus[2]]));
            let tief = 5.0 * zu * zu + 1.6 * (1.0 - (ort[1] / h).clamp(0.0, 1.0)) + b.w(-0.6, 0.6);
            let feld = match g.blatt { Bogen::Fichte | Bogen::Tanne | Bogen::Laerche => k as u32 % 2, _ => b.w(0.0, 3.999) as u32 };
            let reihe = b.reihe(0.7 * zu + 0.3 * tiefe);
            b.karte(fuss, mal(auf, gr), mal(s, 0.5 * gr), n, feld, tief, reihe);
        }
    }
    b.fertig()
}

/// a pollarded willow: a short thick trunk, on its head a brush of shoots
pub fn kopfweide(hoch: f32, breit: f32, stamm: f32, salz: u32) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let yk = 0.42 * hoch;
    let s = [b.w(-0.25, 0.25), b.w(-0.25, 0.25)];
    let mut achse: Vec<(V, f32)> = Bau::fuss(stamm).to_vec();
    achse.push(([0.6 * s[0], 0.75 * yk, 0.6 * s[1]], 0.98 * stamm));
    achse.push(([s[0], yk, s[1]], 1.38 * stamm));
    achse.push(([s[0], yk + 0.55 * stamm, s[1]], 0.90 * stamm));
    achse.push(([s[0], yk + 0.70 * stamm, s[1]], 0.10 * stamm));
    b.rohr(&achse, 2, [11, 7, 5]);
    let kopf = [s[0], yk + 0.3 * stamm, s[1]];
    let karte = zweige::mass(Bogen::Weide);
    let triebe = 46;
    for i in 0..triebe {
        let t = (i as f32 + 0.5) / triebe as f32;
        let w = i as f32 * 2.399_963 + b.w(-0.3, 0.3);
        // (upright in the middle, out to the sides round it)
        let y = 1.0 - 0.86 * t;
        let q = wurzel((1.0 - y * y).max(0.0));
        let d = [q * cos(w), y, q * sin(w)];
        let lang = (hoch - yk) * b.w(0.72, 1.0) * (0.78 + 0.22 * y).min(1.0);
        let e = plus(kopf, [d[0] * lang * breit / (hoch - yk), d[1] * lang + 0.10 * lang, d[2] * lang * breit / (hoch - yk)]);
        let m = plus(mitte(kopf, e, 0.5), [0.0, 0.10 * lang * q, 0.0]);
        b.rohr(&[(plus(kopf, mal(d, 0.8 * stamm)), 0.030), (m, 0.017), (e, 0.006)], usize::from(i % 3 == 0), [4, 3, 3]);
        for k in 0..9 {
            let u = 0.22 + 0.78 * (k as f32 + b.w(0.0, 1.0)) / 9.0;
            let p = mitte(mitte(kopf, m, u), mitte(m, e, u), u);
            let gr = karte * b.w(0.75, 1.10);
            let z = b.richtung();
            let auf = einheit([0.9 * d[0] + 0.6 * z[0], 0.9 * d[1] + 0.35 + 0.3 * z[1] - 0.5 * q * u, 0.9 * d[2] + 0.6 * z[2]]);
            let g = einheit(plus(plus(d, [0.0, 0.3, 0.0]), mal(b.richtung(), 0.8)));
            let s = einheit(kreuz(auf, g));
            let aus = einheit([d[0], 0.6 * (u - 0.4) + 0.3 * d[1], d[2]]);
            let n = einheit([0.8 * aus[0] + 0.2 * auf[0], 0.6 * aus[1] + 0.35, 0.8 * aus[2] + 0.2 * auf[2]]);
            // (dark inside, near the head)
            let tief = 5.0 * (1.0 - u) * (0.4 + 0.6 * y) + 1.2 * y + b.w(-0.5, 0.9);
            let feld = b.w(0.0, 3.999) as u32;
            let reihe = b.reihe(1.0 - u);
            b.karte(plus(p, mal(auf, -0.4 * gr)), mal(auf, gr), mal(s, 0.5 * gr), n, feld, tief, reihe);
        }
    }
    b.fertig()
}

/// dead: what is left of a tree, bare, its top broken
pub fn tot(hoch: f32, stamm: f32, nadel: bool, salz: u32) -> Baumnetz {
    let mut b = Bau::neu(salz);
    let mut achse: Vec<(V, f32)> = Bau::fuss(stamm).to_vec();
    let s = [b.w(-0.5, 0.5), b.w(-0.5, 0.5)];
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        achse.push(([s[0] * t * t + b.w(-0.08, 0.08), 1.1 + (hoch - 1.1) * t, s[1] * t * t + b.w(-0.08, 0.08)], stamm * (1.0 - 0.72 * t)));
    }
    b.rohr(&achse, 2, [9, 6, 4]);
    let zahl = if nadel { 36 } else { 13 };
    for i in 0..zahl {
        let t = (i as f32 + 0.5) / zahl as f32;
        let w = i as f32 * 2.399_963 + b.w(-0.4, 0.4);
        let (l, z) = (b.w(0.35, 1.0), b.w(-0.3, 0.3));
        let y = hoch * if nadel { 0.18 + 0.78 * t } else { 0.36 + 0.60 * t };
        let o = [s[0] * (y / hoch) * (y / hoch), y, s[1] * (y / hoch) * (y / hoch)];
        let lang = l * if nadel { 0.10 * hoch * (1.15 - t) } else { 0.26 * hoch * (1.1 - 0.7 * t) };
        let steigt = if nadel { -0.25 + z } else { 0.75 + z };
        let d = einheit([cos(w), steigt, sin(w)]);
        let m = plus(o, mal(d, 0.5 * lang));
        let e = plus(m, mal(einheit([d[0] + z, d[1] + 0.25, d[2] - z]), 0.5 * lang));
        let r0 = if nadel { 0.10 * stamm + 0.006 * lang } else { 0.30 * stamm * (1.1 - 0.7 * t) };
        b.rohr(&[(o, r0), (m, 0.6 * r0), (e, 0.15 * r0)], if r0 > 0.03 { 1 } else { 0 }, [4, 3, 3]);
        // (twigs on it: cards)
        for k in 0..if nadel { 1 } else { 3 } {
            let u = 0.30 + 0.30 * k as f32;
            let p = if u < 0.5 { mitte(o, m, 2.0 * u) } else { mitte(m, e, 2.0 * u - 1.0) };
            let r = b.richtung();
            let auf = einheit(plus(mal(d, 1.1), mal(r, 0.6)));
            let gr = (0.62 * lang).clamp(0.6, 1.9);
            let halb = drehen(quer(auf), auf, b.w(-1.2, 1.2));
            let reihe = b.reihe(0.5);
            b.karte(p, mal(auf, gr), mal(halb, 0.42 * gr), einheit([d[0], 0.5, d[2]]), (i * 3 + k) as u32 % 4, 0.5, reihe);
        }
    }
    b.fertig()
}

/// tubes with bark round them (../stuempfe.rs), each through points with their radius, with so many sides
pub fn rohre(v: &[(Vec<(V, f32)>, usize)]) -> Netz {
    let mut b = Bau::neu(0);
    for (p, seiten) in v {
        b.rohr(p, 0, [*seiten; 3]);
    }
    let [n, ..] = b.fertig().holz;
    n
}

// ---- what is made of the cards

/// how much larger a card of this turn is where `share` of them are there (render3d's Leaves::card_size)
pub fn anteil(m: &Netz, share: f32, groesse: &dyn Fn(u32, f32) -> f32) -> Netz {
    let mut out = Netz::default();
    for k in (0..m.0.len()).step_by(4) {
        let reihe = m.2[k][1] as u32;
        let g = groesse(reihe, share);
        if g <= 0.0 {
            continue;
        }
        let o = out.0.len() as u32;
        let c = mitte(m.0[k], m.0[k + 2], 0.5);
        for i in 0..4 {
            out.0.push(plus(c, mal(minus(m.0[k + i], c), g)));
            out.1.push(m.1[k + i]);
            // (without what the corners say: a picture of it is made of it)
            out.2.push([m.2[k + i][0] - 8.0 * i as f32, m.2[k + i][1] - reihe as f32]);
        }
        out.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
    }
    out
}

/// the largest diagonal of its cards (m)
pub fn diagonale(m: &Netz) -> f32 {
    (0..m.0.len()).step_by(4).map(|k| { let d = minus(m.0[k], m.0[k + 2]); wurzel(punkt(d, d)) }).fold(0.0, f32::max)
}

/// the faces of the cards whose turn is below `bis`
pub fn bis_reihe(m: &Netz, bis: u32) -> Vec<u32> {
    m.3.chunks_exact(6).filter(|t| (m.2[t[0] as usize][1] as u32) < bis).flatten().copied().collect()
}

/// what of a crown keeps the sun away: of some of its cards the square between their edges' middles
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
