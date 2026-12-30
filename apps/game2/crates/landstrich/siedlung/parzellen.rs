//! A block divided into plots along its streets: borders run square to the front (or along the side street at a corner) as deep as half the
//! block, a plot or the open land allows.

use super::geo::*;
use super::linien::Block;
use super::strassen::{self, KEINE};
use crate::rng::Rng;
use crate::typen::P;
use alloc::vec::Vec;

/// how plots are cut
#[derive(Clone, Copy, Debug)]
pub struct Regel {
    /// a front: from, to
    pub breit: (f32, f32),
    pub tief: f32,
    pub mindest: f32,
    /// closed rows: a corner plot so wide and only so deep, the houses go on round the corner
    pub eck: Option<(f32, f32)>,
    /// so far a plot may go beyond the town's edge
    pub ueber: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Parzelle {
    /// front left, front right (from left to right along u), back right, back left
    pub e: [P; 4],
    /// out to the street
    pub hin: P,
    pub breit: f32,
    pub tief: f32,
    /// the street before it
    pub typ: u16,
    /// at its left or right end lies another street
    pub ecke: [bool; 2],
    /// its row (the side of the block), its number there, how many there are
    pub seite: u16,
    pub nr: u16,
    pub von: u16,
}

impl Parzelle {
    pub fn u(&self) -> P {
        (-self.hin.1, self.hin.0)
    }

    /// the middle of its front
    pub fn vorn(&self) -> P {
        mi(self.e[0], self.e[1], 0.5)
    }

    /// a place in it: d in from the front, u from the middle of the plot there (a plot askew: its middle moves)
    pub fn ort(&self, u: f32, d: f32) -> P {
        hin(hin(self.vorn(), self.u(), u + self.schub(d)), self.hin, -d)
    }

    /// where a house t deep begins that stands d behind the front, in the middle of the plot
    pub fn haus_ort(&self, u: f32, d: f32, t: f32) -> P {
        hin(hin(self.vorn(), self.u(), u + self.schub(d + 0.5 * t)), self.hin, -d)
    }

    pub fn mitte(&self) -> P {
        mi(mi(self.e[0], self.e[1], 0.5), mi(self.e[3], self.e[2], 0.5), 0.5)
    }

    /// where its middle lies d m behind the front (a plot askew): along u
    pub fn schub(&self, d: f32) -> f32 {
        let t = (d / self.tief.max(1.0)).clamp(0.0, 1.0);
        let (a, b) = (mi(self.e[0], self.e[3], t), mi(self.e[1], self.e[2], t));
        skalar(minus(mi(a, b, 0.5), self.vorn()), self.u())
    }

    /// how wide it is d m behind the front
    pub fn breit_in(&self, d: f32) -> f32 {
        let t = (d / self.tief.max(1.0)).clamp(0.0, 1.0);
        let (a, b) = (mi(self.e[0], self.e[3], t), mi(self.e[1], self.e[2], t));
        skalar(minus(b, a), self.u())
    }
}

pub struct Seite {
    pub p: Vec<P>,
    pub typ: u16,
    pub lang: f32,
}

/// the block inside its pavements, its sides from corner to corner
pub struct Baufeld {
    pub p: Vec<P>,
    pub k: Vec<u16>,
    pub seiten: Vec<Seite>,
}

const KNICK: f32 = 0.87;

pub fn baufeld(b: &Block) -> Option<Baufeld> {
    let mut b = b.clone();
    b.putzen();
    let w: Vec<f32> = b.k.iter().map(|k| strassen::flucht(*k)).collect();
    let (p, von) = einruecken(&b.p, &w).or_else(|| {
        // (as wide all round as its widest street)
        let breit = w.iter().copied().fold(0.0f32, f32::max);
        einruecken(&b.p, &alloc::vec![breit; w.len()])
    })?;
    let k: Vec<u16> = von.iter().map(|i| b.k[*i]).collect();
    let n = p.len();
    // (where a side begins: a corner, another kind of line)
    let ecke = |i: usize| {
        let (a, b) = (einheit(minus(p[i], p[(i + n - 1) % n])), einheit(minus(p[(i + 1) % n], p[i])));
        skalar(a, b) < KNICK || (k[i] >= KEINE) != (k[(i + n - 1) % n] >= KEINE) || (strassen::rang(k[i]) != strassen::rang(k[(i + n - 1) % n]))
    };
    let start = (0..n).find(|&i| ecke(i)).unwrap_or(0);
    let mut seiten = Vec::new();
    let mut s = Seite { p: alloc::vec![p[start]], typ: k[start], lang: 0.0 };
    for t in 1..=n {
        let i = (start + t) % n;
        s.lang += abstand(s.p[s.p.len() - 1], p[i]);
        s.p.push(p[i]);
        if t == n || ecke(i) {
            let naechste = Seite { p: alloc::vec![p[i]], typ: k[i], lang: 0.0 };
            seiten.push(core::mem::replace(&mut s, naechste));
        }
    }
    Some(Baufeld { p, k, seiten })
}

impl Baufeld {
    /// a ray from o until it leaves the block: (how far, the edge)
    fn strahl(&self, o: P, r: P, weit: f32) -> (f32, usize) {
        let e = hin(o, r, weit);
        let mut best = (weit, usize::MAX);
        for i in 0..self.p.len() {
            if let Some((t, _)) = schnitt(o, e, self.p[i], self.p[(i + 1) % self.p.len()]) && t * weit > 0.6 && t * weit < best.0 {
                best = (t * weit, i);
            }
        }
        best
    }

    /// the plots; `front(kind of line)`: does one front on it
    pub fn parzellen(&self, r: &Regel, front: &dyn Fn(u16) -> bool, rng: &mut Rng) -> Vec<Parzelle> {
        let n = self.seiten.len();
        let mut reihe: Vec<usize> = (0..n).filter(|&i| front(self.seiten[i].typ) && self.seiten[i].lang > 0.7 * r.breit.0).collect();
        reihe.sort_by(|&a, &b| {
            let w = |i: usize| self.seiten[i].lang - if r.eck.is_some() { 60.0 * strassen::rang(self.seiten[i].typ) as f32 } else { 12.0 * strassen::rang(self.seiten[i].typ) as f32 };
            w(b).total_cmp(&w(a)).then(a.cmp(&b))
        });
        let mut out: Vec<Parzelle> = Vec::new();
        // (how deep the plots of each side are at its beginning and end)
        let mut enden: Vec<[f32; 2]> = alloc::vec![[0.0; 2]; n];
        for i in reihe {
            let s = &self.seiten[i];
            let (vor, nach) = ((i + n - 1) % n, (i + 1) % n);
            let d_an = |t: f32| an_stelle(&s.p, t).1;
            let (d0, d1) = (d_an(0.05), d_an(s.lang - 0.05));
            let ring = n == 1;
            // ---- its two ends: (where its plots begin, which way the border runs there, a street beside it)
            // (Some: how far beside the other side of the block the border runs, which side that is)
            type Entlang = Option<(usize, f32)>;
            let ende = |anders: usize, eigen: P, fremd: P, hinten: bool| -> (f32, P, bool, Entlang) {
                let normal = innen(eigen);
                if ring {
                    return (0.0, normal, false, None);
                }
                let konvex = if hinten { kreuz(eigen, fremd) } else { kreuz(fremd, eigen) };
                let knick = skalar(eigen, fremd) < KNICK;
                if !knick || konvex < 0.0 {
                    let m = einheit(plus(normal, innen(fremd)));
                    return (0.0, m, false, None);
                }
                if self.seiten[anders].typ == strassen::RAND {
                    return (0.0, normal, false, None);
                }
                // (along the other side, away from the corner)
                let laengs = if hinten { fremd } else { mal(fremd, -1.0) };
                let schief = skalar(laengs, normal) > 0.5;
                let w = if schief { laengs } else { normal };
                let tief = enden[anders][usize::from(!hinten)];
                if tief > 0.0 {
                    let o = &self.seiten[anders];
                    let kante = if hinten { (o.p[0], o.p[1]) } else { (o.p[o.p.len() - 2], o.p[o.p.len() - 1]) };
                    // (round an open corner no farther than that one's side wall comes along here)
                    let mut t = if skalar(eigen, fremd) > 0.1 { tief * kreuz(eigen, fremd).abs() + 0.05 } else { 0.0 };
                    while t < s.lang && skalar(eigen, fremd) <= 0.1 {
                        let p = an_stelle(&s.p, if hinten { s.lang - t } else { t }).0;
                        let ab = kreuz(einheit(minus(kante.1, kante.0)), minus(p, kante.0)).abs();
                        if ab >= tief - 0.05 {
                            break;
                        }
                        t += 0.5;
                    }
                    (t, w, false, schief.then_some((anders, tief)))
                } else {
                    (0.0, w, front(self.seiten[anders].typ) || strassen::rang(self.seiten[anders].typ) < 9, schief.then_some((anders, 0.0)))
                }
            };
            let fremd0 = { let o = &self.seiten[vor]; einheit(minus(o.p[o.p.len() - 1], o.p[o.p.len() - 2])) };
            let fremd1 = { let o = &self.seiten[nach]; einheit(minus(o.p[1], o.p[0])) };
            let (a, ra, ecke_a, laengs_a) = ende(vor, d0, fremd0, false);
            let (e, re, ecke_e, laengs_e) = ende(nach, d1, fremd1, true);
            let rest = s.lang - a - e;
            if rest < 0.75 * r.breit.0 {
                continue;
            }
            // ---- the borders along the front
            let mut stellen = alloc::vec![a];
            let (mut von, mut bis) = (a, s.lang - e);
            let mut nachher = None;
            if let Some((w, _)) = r.eck && rest > 2.6 * w {
                if ecke_a {
                    von += w * rng.range_f32(0.9, 1.25);
                    stellen.push(von);
                }
                if ecke_e {
                    nachher = Some(bis);
                    bis -= w * rng.range_f32(0.9, 1.25);
                }
            }
            let mittel = 0.5 * (r.breit.0 + r.breit.1);
            let zahl = (((bis - von) / mittel + 0.5) as usize).max(1);
            let breiten: Vec<f32> = (0..zahl).map(|_| rng.range_f32(r.breit.0, r.breit.1)).collect();
            let sum: f32 = breiten.iter().sum();
            let mut t = von;
            for (k, b) in breiten.iter().enumerate() {
                t += b * (bis - von) / sum;
                stellen.push(if k + 1 == zahl { bis } else { t });
            }
            stellen.extend(nachher);
            // ---- each border inwards
            let z = stellen.len();
            let mut grenzen: Vec<(P, P, f32)> = Vec::with_capacity(z);
            for (k, &t) in stellen.iter().enumerate() {
                let o = an_stelle(&s.p, t).0;
                let w = 0.45 * mittel;
                let m = einheit(minus(an_stelle(&s.p, (t + w).min(s.lang)).0, an_stelle(&s.p, (t - w).max(0.0)).0));
                let mut r_n = innen(m);
                // (near an end they turn to the border there)
                let (x, y) = ((t - a) / (3.0 * mittel), (s.lang - e - t) / (3.0 * mittel));
                if !ring {
                    if x < 1.0 {
                        r_n = einheit(mi(ra, r_n, x.max(0.0)));
                    }
                    if y < 1.0 {
                        r_n = einheit(mi(re, r_n, y.max(0.0)));
                    }
                }
                // (the first and the last run beside the other side as it bends, not into it)
                let mut start = o;
                let mut hoechstens = f32::MAX;
                for (wer, am_ende) in [(laengs_a.filter(|_| k == 0), false), (laengs_e.filter(|_| k == z - 1), true)] {
                    if let Some((s2, ab)) = wer {
                        let q = &self.seiten[s2];
                        let ziel_t = match r.eck { Some((_, et)) if (k == 0 && ecke_a) || (k == z - 1 && ecke_e) => et, _ => r.tief };
                        let l = ziel_t.min(0.96 * q.lang);
                        let (p, d) = an_stelle(&q.p, if am_ende { l } else { q.lang - l });
                        let p = hin(p, innen(d), ab + 0.15);
                        r_n = einheit(minus(p, o));
                        hoechstens = abstand(p, o);
                        start = hin(hin(o, r_n, 0.5), innen(m), 0.0);
                    }
                }
                let (weit, kante) = if hoechstens < f32::MAX {
                    // (what lies opposite, seen from a little inside)
                    let i = hin(start, if k == 0 { m } else { mal(m, -1.0) }, 2.5);
                    let (w, kante) = self.strahl(i, r_n, 2.3 * r.tief + 12.0);
                    let gegen = kante != usize::MAX && front(self.k[kante]) && skalar(innen(einheit(minus(self.p[(kante + 1) % self.p.len()], self.p[kante]))), r_n) < -0.5;
                    if gegen { (w.min(2.0 * hoechstens), kante) } else { (hoechstens, usize::MAX) }
                } else {
                    self.strahl(o, r_n, 2.3 * r.tief + 12.0)
                };
                let mut tief = weit;
                if kante != usize::MAX && self.k[kante] == strassen::RAND {
                    tief += r.ueber;
                }
                tief = tief.min(hoechstens);
                if kante != usize::MAX {
                    let q = einheit(minus(self.p[(kante + 1) % self.p.len()], self.p[kante]));
                    if front(self.k[kante]) && skalar(innen(q), r_n) < -0.5 && weit > 1.6 * r.mindest {
                        tief = 0.5 * weit;
                    }
                }
                tief = tief.min(r.tief);
                // (a corner plot of a closed row is shallow)
                if let Some((_, et)) = r.eck && ((k == 0 && ecke_a) || (k == z - 1 && ecke_e)) {
                    tief = tief.min(et);
                }
                let ziel = hin(o, r_n, tief);
                for q in out.iter().filter(|q| q.seite as usize != i) {
                    for j in 0..4 {
                        if let Some((t, _)) = schnitt(o, ziel, q.e[j], q.e[(j + 1) % 4]) && t * tief > 0.6 {
                            tief = tief.min(t * abstand(o, ziel));
                        }
                    }
                }
                grenzen.push((o, r_n, tief));
            }
            // (borders that would cross inside)
            for k in 0..z - 1 {
                let (p, q) = (grenzen[k], grenzen[k + 1]);
                let c = kreuz(p.1, q.1);
                if c > 1e-4 {
                    let t = kreuz(minus(q.0, p.0), q.1) / c;
                    let u = kreuz(minus(q.0, p.0), p.1) / c;
                    if t > 0.0 && u > 0.0 {
                        grenzen[k].2 = grenzen[k].2.min(0.8 * t);
                        grenzen[k + 1].2 = grenzen[k + 1].2.min(0.8 * u);
                    }
                }
            }
            let mut erste = true;
            for k in 0..z - 1 {
                let (p, q) = (grenzen[k], grenzen[k + 1]);
                let (mut tp, mut tq) = (p.2, q.2);
                if let Some((_, et)) = r.eck && ((k == 0 && ecke_a) || (k + 2 == z && ecke_e)) {
                    tp = tp.min(et);
                    tq = tq.min(et);
                }
                // (a corner of the block that juts into it from behind ends it)
                {
                    let d = einheit(minus(q.0, p.0));
                    let breit_roh = abstand(q.0, p.0);
                    let e = [p.0, q.0, hin(q.0, q.1, tq), hin(p.0, p.1, tp)];
                    for v in &self.p {
                        let t = skalar(minus(*v, p.0), innen(d));
                        // (its own front may bulge)
                        if t > 0.02 * breit_roh * breit_roh / 8.0 + 4.0 && t < tp.max(tq) && drin(&e, *v) {
                            tp = tp.min((t - 0.4).max(0.0) / skalar(p.1, innen(d)).max(0.3));
                            tq = tq.min((t - 0.4).max(0.0) / skalar(q.1, innen(d)).max(0.3));
                        }
                    }
                }
                if tp.min(tq) < r.mindest {
                    continue;
                }
                // (not much deeper on one side than on the other)
                (tp, tq) = (tp.min(1.8 * tq), tq.min(1.8 * tp));
                let e4 = [p.0, q.0, hin(q.0, q.1, tq), hin(p.0, p.1, tp)];
                let d = minus(q.0, p.0);
                let breit = laenge(d);
                if breit < 0.6 * r.breit.0 || skalar(minus(e4[2], e4[3]), einheit(d)) < 0.3 * breit || inhalt(&e4) < 0.5 * breit * r.mindest {
                    continue;
                }
                let raus = aussen(einheit(d));
                let tief = 0.5 * (skalar(minus(e4[0], e4[3]), raus) + skalar(minus(e4[1], e4[2]), raus));
                out.push(Parzelle { e: e4, hin: raus, breit, tief: tief.min(skalar(minus(e4[0], e4[3]), raus)).min(skalar(minus(e4[1], e4[2]), raus)), typ: s.typ, ecke: [k == 0 && ecke_a, k + 2 == z && ecke_e], seite: i as u16, nr: k as u16, von: z as u16 - 1 });
                if erste {
                    enden[i][0] = if k == 0 { tp } else { 0.0 };
                    erste = false;
                }
                enden[i][1] = if k + 2 == z { tq } else { 0.0 };
            }
        }
        out
    }
}
