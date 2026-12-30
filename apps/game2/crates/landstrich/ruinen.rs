// landstrich/ruinen -- what still stands of a building that burnt, fell in, or was a castle: up to which line each of its walls stands, which of its
// windows are still holes in it, where it fell.  One plan for the picture and for the bodies.  Heights are over the building's floor, places the place's.
//
//   rest        a wing's walls
//   Seite       one of them: its line from the left to the right as one stands before it (steps go straight up), its holes
//   kloetze     the same in a few boxes
//   haufen      the rubble at its foot
//
// A wall falls from its weakest place outwards: every wing has one, there little stands, far from it all of it does, its gable too.

use alloc::vec::Vec;

use crate::kirchenbau::{self, Form, Oeffnung, Wand};
use crate::math::sqrt;
use crate::typen::{merkmal, Dachform, Haus, Hausart, Trakt, P};

/// how thick a wall is (m)
pub const DICK: f32 = 0.40;

#[derive(Clone, Debug)]
pub struct Seite {
    pub wand: Wand,
    pub linie: Vec<[f32; 2]>,
    pub loecher: Vec<Oeffnung>,
}

#[derive(Clone, Debug)]
pub struct Rest {
    pub seiten: Vec<Seite>,
    /// its eaves when it was whole
    pub voll: f32,
    /// where it fell; so far from there it stands whole
    pub bruch: P,
    pub weit: f32,
}

/// a heap: its middle, one of its directions, half its length along that and across, how high
#[derive(Clone, Copy, Debug)]
pub struct Haufen {
    pub m: P,
    pub u: P,
    pub halb: [f32; 2],
    pub hoch: f32,
}

/// is a wing drawn and stood on as what is left of it
pub fn steht_offen(art: Hausart, t: &Trakt) -> bool {
    t.ab < 0.05 && (t.hat(merkmal::ZERSTOERT) || t.dach == Dachform::Ohne && (!t.hat(merkmal::RUND) || art == Hausart::Ruine))
}

fn zufall(n: u32, k: u32) -> f32 {
    let mut h = n ^ k.wrapping_mul(0x9E37_79B9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    ((h ^ (h >> 16)) & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// even noise over the ground, 0 .. 1, a wave so long
fn rausch(p: P, je: f32, salz: u32) -> f32 {
    let (x, z) = (p.0 / je + 4096.0, p.1 / je + 4096.0);
    let (i, k) = (x as u32, z as u32);
    let (a, b) = (x - i as f32, z - k as f32);
    let (a, b) = (a * a * (3.0 - 2.0 * a), b * b * (3.0 - 2.0 * b));
    let q = |di: u32, dk: u32| zufall(salz, (i + di).wrapping_mul(7919) ^ (k + dk).wrapping_mul(104_729));
    let (o, u) = (q(0, 0) + (q(1, 0) - q(0, 0)) * a, q(0, 1) + (q(1, 1) - q(0, 1)) * a);
    o + (u - o) * b
}

struct Fall {
    c: P,
    weit: f32,
    unten: f32,
    salz: u32,
}

impl Fall {
    /// what share of its height stands at a place of the wing's own frame (over 1: whole, its gable too)
    fn steht(&self, p: P) -> f32 {
        let (dx, dz) = (p.0 - self.c.0, p.1 - self.c.1);
        let w = sqrt(dx * dx + dz * dz) / self.weit;
        let (grob, fein) = (rausch(p, 2.7, self.salz), rausch(p, 0.9, self.salz ^ 0x55));
        (self.unten + (1.0 - self.unten) * (0.12 + 0.62 * w) * (0.30 + 1.05 * grob) + 0.10 * (fein - 0.5)).min(0.98)
    }
}

/// how high a line stands at x (of two at one place the lower one)
pub fn an(l: &[[f32; 2]], x: f32) -> f32 {
    for w in l.windows(2) {
        if x <= w[1][0] {
            let b = w[1][0] - w[0][0];
            return if b < 1e-4 { w[0][1].min(w[1][1]) } else { w[0][1] + (w[1][1] - w[0][1]) * ((x - w[0][0]) / b).clamp(0.0, 1.0) };
        }
    }
    l.last().map_or(0.0, |p| p[1])
}

/// the lowest place of a line from x0 to x1
pub fn tiefste(l: &[[f32; 2]], x0: f32, x1: f32) -> f32 {
    l.iter().filter(|p| p[0] >= x0 && p[0] <= x1).map(|p| p[1]).fold(an(l, x0).min(an(l, x1)), f32::min)
}

/// cut down to a height from x0 to x1
fn einschnitt(l: &[[f32; 2]], x0: f32, x1: f32, y: f32) -> Vec<[f32; 2]> {
    let mut v: Vec<[f32; 2]> = l.iter().copied().filter(|p| p[0] < x0 - 0.02).collect();
    v.extend([[x0, an(l, x0)], [x0, y], [x1, y], [x1, an(l, x1)]]);
    v.extend(l.iter().filter(|p| p[0] > x1 + 0.02));
    v
}

/// the openings a house's wall had when it was whole
fn oeffnungen(h: &Haus, teile: &[Trakt], i: usize, n: usize, w: &Wand) -> Vec<Oeffnung> {
    let t = &teile[i];
    let gerade = |x: f32, halb: f32, u: f32, o: f32| Oeffnung { x, halb, unten: u, kaempfer: o, form: Form::Gerade };
    if matches!(h.art, Hausart::Kirche | Hausart::Kapelle) || h.art == Hausart::Kloster && i == 0 {
        let mut v = if t.hat(merkmal::RUND) { kirchenbau::rundfenster(teile, i, n).into_iter().collect() } else { kirchenbau::fenster(teile, i, n) };
        if !t.hat(merkmal::RUND) {
            let s = kirchenbau::turm(teile, i, n);
            if kirchenbau::teil(teile, i) == kirchenbau::Teil::Turm {
                v.extend(s.glocken);
                v.extend(s.fenster);
            }
            if n == 0 {
                v.extend(kirchenbau::portal(teile, i).map(|p| p.o));
            }
        }
        return v;
    }
    let mut v = Vec::new();
    let a = w.halb;
    if t.hat(merkmal::RUND) || a < 1.0 {
        // (a round tower's slits: over each other on every third side)
        if n % 3 == 1 && a > 0.6 {
            v.extend((0..t.geschosse as usize).step_by(2).map(|g| gerade(0.0, 0.13, (g as f32 + 0.45) * t.hoch, (g as f32 + 0.45) * t.hoch + 1.1)));
        }
        return v;
    }
    if t.hat(merkmal::TORE) || matches!(h.art, Hausart::Scheune | Hausart::Halle) {
        if n == 0 {
            let (b, o) = ((0.30 * a).clamp(1.3, 2.4), (0.72 * t.traufe()).clamp(2.2, 4.4));
            v.push(gerade(0.0, b, 0.0, o));
        }
        return v;
    }
    let schlitz = t.hat(merkmal::FENSTERLOS);
    let zahl = ((2.0 * a - 0.8) / if h.art == Hausart::Ruine { 3.6 } else { 2.5 }) as i32;
    for g in 0..t.geschosse as i32 {
        let y = g as f32 * t.hoch;
        for k in 0..zahl {
            let x = (k as f32 - 0.5 * (zahl - 1) as f32) * 2.0 * a / (zahl as f32 + 0.3);
            if g == 0 && n == 0 && k == zahl / 2 && (t.hat(merkmal::TUER) || h.art == Hausart::Ruine) {
                v.push(gerade(x, 0.60, 0.0, 2.15f32.min(0.8 * t.hoch)));
            } else if schlitz {
                if (k + g) & 1 == 0 { v.push(gerade(x, 0.14, y + 0.42 * t.hoch, y + 0.42 * t.hoch + 1.0)); }
            } else if h.art == Hausart::Ruine {
                v.push(Oeffnung { x, halb: 0.48, unten: y + 0.95, kaempfer: y + 0.58 * t.hoch, form: if t.farbe & 1 == 0 { Form::Rund } else { Form::Spitz(1.0) } });
            } else {
                v.push(gerade(x, 0.54, y + 0.32 * t.hoch, y + 0.80 * t.hoch));
            }
        }
    }
    v
}

pub fn rest(h: &Haus, teile: &[Trakt], i: usize) -> Rest {
    let t = &teile[i];
    let salz = h.wurf ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9);
    let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
    let rund = t.hat(merkmal::RUND);
    let voll = t.traufe();
    // ---- where it fell: somewhere on its edge, at a small wing outside of it
    let (w0, w1) = (zufall(salz, 1), zufall(salz, 2));
    let q = 2.0 * zufall(salz, 3) - 1.0;
    let c = if w0 < 0.5 { (q * a, if w1 < 0.5 { b } else { -b }) } else { (if w1 < 0.5 { a } else { -a }, q * b) };
    let weit = 1.2 * sqrt(a * a + b * b);
    let f = Fall { c, weit, unten: if voll > 1.4 * t.breit { 0.70 } else { 0.10 + 0.14 * zufall(salz, 4) }, salz };
    let zahl = if rund { 16 } else { 4 };
    let mut seiten = Vec::with_capacity(zahl);
    for n in 0..zahl {
        let w = if rund { kirchenbau::rundwand(t, n, zahl) } else { kirchenbau::wand(t, n) };
        let l = w.halb;
        let quer = if t.laengs { n & 1 == 1 } else { n & 1 == 0 };
        let giebel = !rund && quer && matches!(t.dach, Dachform::Sattel | Dachform::Krueppelwalm | Dachform::Mansarde);
        let hoehe = |x: f32| -> f32 {
            let p = w.ort(x, 0.0);
            let s = f.steht(t.innen(p.0, p.1));
            let h = voll * s.clamp(0.0, 1.0);
            // (its gable stands where the wall under it is far from the fall)
            h + if giebel && s > 1.0 { (t.dachhoch * (1.0 - x.abs() / l)).min(t.dachhoch * ((s - 1.0) * 4.0).min(1.0)) } else { 0.0 }
        };
        // (its places: no two pieces of a broken edge are as long, no two steps as high)
        let wurf = |k: usize, q: u32| zufall(salz, 700 + 97 * n as u32 + 5 * k as u32 + q);
        let mut linie: Vec<[f32; 2]> = Vec::with_capacity(48);
        let (mut x, mut k) = (-l, 0usize);
        loop {
            // (what stands whole ends in a straight line; the rest here and there a hand or an arm lower)
            let y = hoehe(x);
            let ganz = (y - voll).abs() < 0.02;
            let y = if ganz { y } else { y - 0.75 * wurf(k, 1) * wurf(k, 1) }.max(0.12);
            if let Some(v) = linie.last().copied().filter(|v| (v[1] - y).abs() > 0.22) {
                let (d, h) = (x - v[0], y - v[1]);
                let (g, art) = (0.12 + 0.62 * wurf(k, 2), wurf(k, 3));
                if art > 0.80 && h.abs() > 0.6 {
                    // (in two steps)
                    let t = 0.25 + 0.5 * wurf(k, 4);
                    linie.extend([[v[0] + 0.5 * g * d, v[1] + 0.06 * h], [v[0] + (0.5 * g + 0.08) * d, v[1] + t * h], [v[0] + (g + 0.16) * d, v[1] + (t + 0.05) * h], [v[0] + (g + 0.24) * d, y - 0.05 * h]]);
                } else if art > 0.26 {
                    // (along, then up)
                    linie.extend([[v[0] + g * d, v[1] + (0.05 + 0.25 * wurf(k, 4)) * h], [v[0] + (g + 0.05 + 0.18 * wurf(k, 4)) * d, y - 0.12 * h]]);
                }
                // (else aslant: it broke along a rafter, a crack)
            }
            linie.push([x, y]);
            if x > l - 1e-3 {
                break;
            }
            let je = 0.22 + 1.45 * wurf(k, 0) * wurf(k, 0).max(0.35);
            x = if x + je > l - 0.18 { l } else { x + je };
            k += 1;
        }
        // ---- what is over an opening falls with it, unless enough of the wall is there to hold its lintel
        let mut loecher = Vec::new();
        for o in oeffnungen(h, teile, i, n, &w) {
            if o.x.abs() + o.halb > l - 0.2 {
                continue;
            }
            let ab = tiefste(&linie, o.x - o.halb - 0.2, o.x + o.halb + 0.2);
            if ab > o.scheitel() + 0.35 {
                loecher.push(o);
            } else if ab > o.unten + 0.05 {
                linie = einschnitt(&linie, o.x - o.halb, o.x + o.halb, o.unten.max(0.03));
            }
        }
        seiten.push(Seite { wand: w, linie, loecher });
    }
    // (in the place's coordinates)
    let bruch = (t.x - t.hin.1 * c.0 + t.hin.0 * c.1, t.z + t.hin.0 * c.0 + t.hin.1 * c.1);
    Rest { seiten, voll, bruch, weit }
}

impl Seite {
    /// boxes for it: from .. to, so high (a gap to the ground is one)
    pub fn kloetze(&self) -> Vec<[f32; 3]> {
        let l = self.wand.halb;
        let n = ((2.0 * l / 1.6) as usize).clamp(1, 24);
        let mut v: Vec<[f32; 3]> = Vec::new();
        for k in 0..n {
            let (a, e) = (-l + 2.0 * l * k as f32 / n as f32, -l + 2.0 * l * (k + 1) as f32 / n as f32);
            let h = (tiefste(&self.linie, a, e) + an(&self.linie, 0.5 * (a + e))) * 0.5;
            match v.last_mut() {
                Some(w) if (w[2] - h).abs() < 0.35 => (w[1], w[2]) = (e, w[2].min(h)),
                _ => v.push([a, e, h]),
            }
        }
        v.retain(|w| w[2] > 0.25);
        v
    }
}

/// buildings the war was at: from here on they are whole in every plan, their damage is the game's (Bestand::gebrannt).  A castle in ruins stays one
pub fn merken(orte: &mut [crate::orte::Ort]) {
    for b in orte.iter_mut().map(|o| &mut o.bestand) {
        let hin: Vec<u32> = (0..b.haeuser.len() as u32).filter(|n| { let h = &b.haeuser[*n as usize]; h.art != Hausart::Ruine && b.teile(h).iter().any(|t| t.hat(merkmal::ZERSTOERT)) }).collect();
        for n in &hin {
            let (a, z) = { let h = &b.haeuser[*n as usize]; (h.erster as usize, h.zahl as usize) };
            b.trakte[a..a + z].iter_mut().for_each(|t| t.merkmale &= !merkmal::ZERSTOERT);
        }
        b.gebrannt = hin;
    }
}

/// does a heap reach onto a way
pub fn liegt_im_weg(w: &crate::wege::Wegenetz, ort: P, h: &Haufen) -> bool {
    [(0.0f32, 0.0f32), (1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7)].iter().any(|q| {
        let (a, b) = (1.05 * q.0 * h.halb[0], 1.05 * q.1 * h.halb[1]);
        w.nah(ort.0 + h.m.0 + h.u.0 * a - h.u.1 * b, ort.1 + h.m.1 + h.u.1 * a + h.u.0 * b) < 0.05
    })
}

/// the rubble of a wing: most of it inside, under where it fell; some before the wall there
pub fn haufen(t: &Trakt, r: &Rest) -> Vec<Haufen> {
    let mut v = Vec::new();
    let (a, b) = (0.5 * t.breit - DICK, 0.5 * t.tief - DICK);
    if a < 0.8 || b < 0.8 {
        return v;
    }
    let c = t.innen(r.bruch.0, r.bruch.1);
    let k = |k: f32| (t.x - t.hin.1 * c.0 * k + t.hin.0 * c.1 * k, t.z + t.hin.0 * c.0 * k + t.hin.1 * c.1 * k);
    let u = (-t.hin.1, t.hin.0);
    v.push(Haufen { m: k(0.42), u, halb: [0.56 * a, 0.56 * b], hoch: 0.55 });
    v
}
