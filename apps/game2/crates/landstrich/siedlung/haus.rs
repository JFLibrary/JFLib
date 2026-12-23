//! Buildings of one or more wings.  A house is drawn in the frame of its front: u along it (from the left to the right as the street's edge
//! runs), d behind it.

use super::charakter::Charakter;
use super::geo::*;
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec::Vec;

/// how a house is dressed: the same for all its wings
#[derive(Clone, Copy, Debug)]
pub struct Kleid {
    pub fassade: Fassade,
    pub farbe: u8,
    pub dach: Dachform,
    pub dachfarbe: u8,
    /// a storey's height
    pub hoch: f32,
    /// the ridge's height by half the span
    pub steil: f32,
    pub merkmale: u16,
}

pub struct Riss {
    pub o: P,
    pub hin: P,
    pub k: Kleid,
    pub t: Vec<Trakt>,
}

fn dachhoehe(dach: Dachform, spann: f32, steil: f32) -> f32 {
    match dach {
        Dachform::Flach | Dachform::Ohne => 0.0,
        Dachform::Mansarde => (0.42 * spann).clamp(2.6, 5.0),
        Dachform::Pult => 0.24 * spann,
        Dachform::Shed => 2.4,
        Dachform::Tonne => 0.28 * spann,
        Dachform::Kuppel => 0.5 * spann,
        Dachform::Zelt | Dachform::Sattel | Dachform::Walm | Dachform::Krueppelwalm => 0.5 * spann * steil,
    }
}

impl Riss {
    pub fn neu(o: P, hin: P, k: Kleid) -> Riss {
        Riss { o, hin, k, t: Vec::new() }
    }

    pub fn u(&self) -> P {
        (-self.hin.1, self.hin.0)
    }

    pub fn ort(&self, u: f32, d: f32) -> P {
        hin(hin(self.o, self.u(), u), self.hin, -d)
    }

    /// a wing over u0 .. u1, d0 .. d1, its front to the street, its ridge along its longer side
    pub fn fluegel(&mut self, u: (f32, f32), d: (f32, f32), geschosse: u8) -> &mut Trakt {
        let (breit, tief) = (u.1 - u.0, d.1 - d.0);
        self.mit(u, d, geschosse, breit >= 0.98 * tief)
    }

    pub fn mit(&mut self, u: (f32, f32), d: (f32, f32), geschosse: u8, laengs: bool) -> &mut Trakt {
        let m = self.ort(0.5 * (u.0 + u.1), 0.5 * (d.0 + d.1));
        let (breit, tief) = (u.1 - u.0, d.1 - d.0);
        let spann = if laengs { tief } else { breit };
        let k = self.k;
        self.t.push(Trakt { x: m.0, z: m.1, hin: self.hin, breit, tief, ab: 0.0, geschosse, hoch: k.hoch, dach: k.dach, dachhoch: dachhoehe(k.dach, spann, k.steil), laengs, fassade: k.fassade, farbe: k.farbe, dachfarbe: k.dachfarbe, merkmale: k.merkmale });
        let n = self.t.len() - 1;
        &mut self.t[n]
    }

    /// a wing whose front looks to the side: rechts (+u) or links
    pub fn seite(&mut self, u: (f32, f32), d: (f32, f32), geschosse: u8, rechts: bool) -> &mut Trakt {
        let m = self.ort(0.5 * (u.0 + u.1), 0.5 * (d.0 + d.1));
        let (breit, tief) = (d.1 - d.0, u.1 - u.0);
        let laengs = breit >= 0.98 * tief;
        let spann = if laengs { tief } else { breit };
        let h = if rechts { self.u() } else { mal(self.u(), -1.0) };
        let k = self.k;
        self.t.push(Trakt { x: m.0, z: m.1, hin: h, breit, tief, ab: 0.0, geschosse, hoch: k.hoch, dach: k.dach, dachhoch: dachhoehe(k.dach, spann, k.steil), laengs, fassade: k.fassade, farbe: k.farbe, dachfarbe: k.dachfarbe, merkmale: k.merkmale });
        let n = self.t.len() - 1;
        &mut self.t[n]
    }

    /// a tower: its middle, how wide, how high up to the eaves, its roof
    pub fn turm(&mut self, u: f32, d: f32, breit: f32, hoch: f32, dach: Dachform, spitz: f32, rund: bool) -> &mut Trakt {
        let m = self.ort(u, d);
        let k = self.k;
        let g = ((hoch / 3.6) as u8).max(1);
        self.t.push(Trakt { x: m.0, z: m.1, hin: self.hin, breit, tief: breit, ab: 0.0, geschosse: g, hoch: hoch / g as f32, dach, dachhoch: spitz, laengs: true, fassade: k.fassade, farbe: k.farbe, dachfarbe: k.dachfarbe, merkmale: if rund { merkmal::RUND } else { 0 } });
        let n = self.t.len() - 1;
        &mut self.t[n]
    }

    /// something on a roof or on another wing: over u, d, from `ab` on
    pub fn aufsatz(&mut self, u: (f32, f32), d: (f32, f32), ab: f32, hoch: f32, dach: Dachform, spitz: f32) -> &mut Trakt {
        let t = self.fluegel(u, d, 1);
        t.ab = ab;
        t.hoch = hoch;
        t.dach = dach;
        t.dachhoch = spitz;
        t
    }
}

fn eins<T: Copy>(r: &mut Rng, v: &[T]) -> T {
    v[((r.next_u64() >> 20) as usize) % v.len()]
}

pub fn farbe(r: &mut Rng) -> u8 {
    (r.next_u64() >> 24) as u8 & 15
}

// ---- how houses of each time are dressed

pub fn alt(c: &Charakter, r: &mut Rng) -> Kleid {
    let f = c.alte_wand(r);
    let dach = if r.chance(c.weise.krueppel) { Dachform::Krueppelwalm } else if r.chance(0.07) { Dachform::Walm } else if r.chance(0.07) { Dachform::Mansarde } else { Dachform::Sattel };
    Kleid { fassade: f, farbe: farbe(r), dach, dachfarbe: c.dachfarbe(r), hoch: r.range_f32(2.6, 3.1), steil: c.weise.steil[0] * r.range_f32(0.92, 1.1), merkmale: merkmal::SCHORNSTEIN }
}

pub fn gruenderzeit(c: &Charakter, r: &mut Rng) -> Kleid {
    let f = if c.weise.alt[2] > 0.3 && r.chance(0.55) { Fassade::Backstein } else { eins(r, &[Fassade::Putz, Fassade::Putz, Fassade::Putz, Fassade::Klinker, Fassade::Sandstein]) };
    Kleid { fassade: f, farbe: farbe(r), dach: eins(r, &[Dachform::Sattel, Dachform::Sattel, Dachform::Mansarde, Dachform::Mansarde, Dachform::Flach]), dachfarbe: c.dachfarbe(r), hoch: r.range_f32(3.3, 3.8), steil: r.range_f32(0.6, 0.85), merkmale: merkmal::SCHORNSTEIN }
}

/// jahrzehnt: 2 the twenties, 5 the fifties, 7, 9 and later
pub fn siedlung(c: &Charakter, r: &mut Rng, jahrzehnt: u8) -> Kleid {
    let nord = c.weise.alt[2] > 0.3;
    let f = match jahrzehnt {
        2 => if nord || r.chance(0.2) { Fassade::Klinker } else { Fassade::Putz },
        5 => if nord && r.chance(0.6) { Fassade::Klinker } else { Fassade::Putz },
        7 => if r.chance(if nord { 0.7 } else { 0.25 }) { Fassade::Klinker } else { Fassade::Putz },
        _ => eins(r, &[Fassade::Putz, Fassade::Putz, Fassade::Putz, Fassade::Klinker, Fassade::Holz]),
    };
    Kleid { fassade: f, farbe: farbe(r), dach: Dachform::Sattel, dachfarbe: c.dachfarbe(r), hoch: 2.75, steil: c.weise.steil[1] * r.range_f32(0.88, 1.12), merkmale: merkmal::SCHORNSTEIN }
}

pub fn halle(r: &mut Rng) -> Kleid {
    Kleid { fassade: eins(r, &[Fassade::Blech, Fassade::Blech, Fassade::Blech, Fassade::Beton, Fassade::Klinker]), farbe: farbe(r), dach: Dachform::Flach, dachfarbe: 8 + (farbe(r) & 7), hoch: r.range_f32(5.0, 8.0), steil: 0.22, merkmale: merkmal::TORE }
}

// ---- the old town

/// a house in a closed row: as wide as its plot, a wing into the yard behind, a workshop
pub fn altstadthaus(c: &Charakter, r: &mut Rng, breit: f32, tief: f32, o: P, h: P, geschosse: u8, laden: bool) -> Riss {
    let k = alt(c, r);
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let vorn = r.range_f32(8.5, 12.5).min(tief);
    let giebel = breit < 12.5 && breit < vorn + 2.5 && r.chance(c.weise.giebel);
    let t = x.mit((-b, b), (0.0, vorn), geschosse, !giebel);
    t.merkmale |= merkmal::TUER | if laden { merkmal::LADEN } else { 0 };
    if giebel && geschosse >= 3 && r.chance(0.3) {
        t.merkmale |= merkmal::ZIERGIEBEL;
        t.dach = Dachform::Sattel;
    } else if !giebel && r.chance(0.5) {
        t.merkmale |= merkmal::GAUBEN;
    }
    if geschosse >= 3 && r.chance(0.12) {
        t.merkmale |= merkmal::ERKER;
    }
    // ---- into the yard
    let rest = tief - vorn;
    if rest > 6.0 && r.chance(0.62) {
        let w = r.range_f32(4.2, 5.6).min(0.62 * breit);
        let l = r.range_f32(5.0, 13.0).min(rest - 1.0);
        let rechts = r.chance(0.5);
        let g = (geschosse - 1).max(1);
        let t = x.seite(if rechts { (b - w, b) } else { (-b, -b + w) }, (vorn - 0.4, vorn + l), g, !rechts);
        t.dach = if r.chance(0.4) { Dachform::Pult } else { Dachform::Sattel };
        t.dachhoch = if t.dach == Dachform::Pult { 1.3 } else { 0.42 * w };
        t.merkmale = 0;
        t.fassade = if r.chance(0.5) { Fassade::Putz } else { k.fassade };
    }
    x
}

// ---- closed blocks

#[allow(clippy::too_many_arguments)]
pub fn mietshaus(c: &Charakter, r: &mut Rng, breit: f32, tief: f32, o: P, h: P, geschosse: u8, laden: bool, ecke: [bool; 2]) -> Riss {
    let k = gruenderzeit(c, r);
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let an_ecke = ecke[0] || ecke[1];
    let vorn = if an_ecke { tief } else { r.range_f32(11.5, 13.5).min(tief) };
    let t = x.mit((-b, b), (0.0, vorn), geschosse, breit > 9.0);
    t.merkmale |= merkmal::TUER | if laden { merkmal::LADEN } else { 0 } | if r.chance(0.45) { merkmal::ERKER } else { 0 } | if r.chance(0.35) { merkmal::BALKONE } else { 0 } | if k.dach != Dachform::Flach && r.chance(0.5) { merkmal::GAUBEN } else { 0 };
    let traufe = t.traufe();
    if an_ecke && r.chance(0.42) {
        // (a turret over the corner)
        let u = if ecke[0] { -b + 1.9 } else { b - 1.9 };
        let kuppel = r.chance(0.4);
        let t = x.turm(u, 1.9, 4.4, traufe + 2.6, if kuppel { Dachform::Kuppel } else { Dachform::Zelt }, if kuppel { 2.6 } else { 5.2 }, r.chance(0.5));
        t.merkmale |= if laden { merkmal::LADEN } else { 0 };
    } else if !an_ecke && breit > 15.0 && r.chance(0.3) {
        // (a gable in the middle of the front)
        let w = 0.17 * breit;
        let t = x.mit((-w, w), (-0.7, 6.0), geschosse, false);
        t.dach = Dachform::Sattel;
        t.dachhoch = 1.3 * w;
        t.merkmale |= merkmal::ZIERGIEBEL | merkmal::TUER;
    }
    let rest = tief - vorn;
    if !an_ecke && rest > 8.0 && r.chance(0.75) {
        let w = r.range_f32(5.2, 6.4).min(0.45 * breit);
        let l = r.range_f32(8.0, 18.0).min(rest - 1.5);
        let rechts = r.chance(0.5);
        let t = x.seite(if rechts { (b - w, b) } else { (-b, -b + w) }, (vorn - 0.4, vorn + l), geschosse, !rechts);
        t.dach = Dachform::Pult;
        t.dachhoch = 1.5;
        t.merkmale = 0;
        t.fassade = Fassade::Putz;
        // (both sides, or one across behind the yard)
        if rest > 21.0 && r.chance(0.5) {
            let d = vorn + l + if r.chance(0.6) { 0.0 } else { 3.0 };
            let q = r.range_f32(8.5, 10.5);
            if d + q < tief - 0.5 && l > 8.5 {
                let t = x.fluegel((-b, b), (d - 0.4, d + q), geschosse.saturating_sub((r.next_u64() & 1) as u8).max(2));
                t.dach = Dachform::Flach;
                t.dachhoch = 0.0;
                t.merkmale = merkmal::TUER;
                t.fassade = Fassade::Putz;
            }
        }
    }
    x
}

/// a workshop, a stable, a shed at the back of a yard
pub fn hofbau(r: &mut Rng, breit: f32, tief: f32, o: P, h: P) -> Riss {
    let k = Kleid { fassade: eins(r, &[Fassade::Backstein, Fassade::Putz, Fassade::Holz, Fassade::Blech]), farbe: farbe(r), dach: eins(r, &[Dachform::Pult, Dachform::Flach, Dachform::Sattel]), dachfarbe: 8 + (farbe(r) & 7), hoch: r.range_f32(2.8, 4.2), steil: 0.6, merkmale: merkmal::TORE };
    let mut x = Riss::neu(o, h, k);
    x.fluegel((-0.5 * breit, 0.5 * breit), (0.0, tief), 1);
    x
}

// ---- houses by themselves

pub fn villa(c: &Charakter, r: &mut Rng, o: P, h: P, gross: f32) -> Riss {
    let mut k = gruenderzeit(c, r);
    k.dach = eins(r, &[Dachform::Walm, Dachform::Walm, Dachform::Mansarde, Dachform::Sattel, Dachform::Krueppelwalm, Dachform::Flach]);
    k.steil = r.range_f32(0.7, 1.05);
    k.hoch = r.range_f32(3.2, 3.7);
    let mut x = Riss::neu(o, h, k);
    let (b, t) = (r.range_f32(11.0, 16.0) * gross, r.range_f32(10.0, 13.5) * gross);
    let g = if r.chance(0.3) { 3 } else { 2 };
    let hb = 0.5 * b;
    x.fluegel((-hb, hb), (0.0, t), g).merkmale |= merkmal::TUER | merkmal::GAUBEN;
    let traufe = g as f32 * k.hoch;
    // (a bay with its own gable, a turret, a veranda, a wing)
    if r.chance(0.6) {
        let w = r.range_f32(2.2, 3.0);
        let u = if r.chance(0.5) { hb - w } else { -hb + w };
        let q = x.mit((u - w, u + w), (-1.6, 0.6 * t), g, false);
        q.dach = Dachform::Sattel;
        q.dachhoch = 1.15 * w;
        q.merkmale = merkmal::ZIERGIEBEL | merkmal::BALKONE;
    }
    if r.chance(0.35) {
        let u = if r.chance(0.5) { hb - 1.2 } else { -hb + 1.2 };
        let rund = r.chance(0.5);
        x.turm(u, t - 1.2, 4.2, traufe + 2.2, Dachform::Zelt, 5.0, rund);
    }
    if r.chance(0.4) {
        let q = x.fluegel((-0.32 * b, 0.32 * b), (t - 0.2, t + 3.4), 1);
        q.dach = Dachform::Flach;
        q.dachhoch = 0.0;
        q.fassade = Fassade::Glas;
        q.merkmale = 0;
    }
    if r.chance(0.35) {
        let l = r.range_f32(5.0, 8.0);
        let q = if r.chance(0.5) { x.fluegel((hb - 0.2, hb + l), (0.25 * t, 0.85 * t), 1) } else { x.fluegel((-hb - l, -hb + 0.2), (0.25 * t, 0.85 * t), 1) };
        q.merkmale = 0;
    }
    x
}

/// a small house for one family: (its wings, how wide it is with what stands beside it)
pub fn eigenheim(c: &Charakter, r: &mut Rng, jahrzehnt: u8, o: P, h: P, platz: f32) -> Riss {
    let mut k = siedlung(c, r, jahrzehnt);
    let mut x;
    match jahrzehnt {
        2 => {
            k.dach = eins(r, &[Dachform::Walm, Dachform::Zelt, Dachform::Sattel, Dachform::Mansarde, Dachform::Krueppelwalm]);
            k.hoch = 3.0;
            k.steil = r.range_f32(0.8, 1.1);
            let (b, t) = (r.range_f32(8.0, 10.5).min(platz), r.range_f32(8.5, 10.5));
            x = Riss::neu(o, h, k);
            let g = if r.chance(0.7) { 2 } else { 1 };
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), g).merkmale |= merkmal::TUER | merkmal::GAUBEN;
            if r.chance(0.4) {
                let q = x.fluegel((-0.25 * b, 0.25 * b), (-1.3, 0.2), g);
                q.dach = Dachform::Flach;
                q.dachhoch = 0.0;
                q.merkmale = 0;
            }
            if r.chance(0.3) {
                x.fluegel((-0.5 * b, 0.1 * b), (t - 0.2, t + 3.0), 1).merkmale = 0;
            }
        }
        5 => {
            k.steil = r.range_f32(0.85, 1.15);
            let giebel = r.chance(0.42);
            let (b, t) = if giebel { (r.range_f32(7.6, 9.0), r.range_f32(9.0, 11.5)) } else { (r.range_f32(9.0, 11.5).min(platz), r.range_f32(7.8, 9.2)) };
            x = Riss::neu(o, h, k);
            let g = if r.chance(0.25) { 2 } else { 1 };
            x.mit((-0.5 * b, 0.5 * b), (0.0, t), g, !giebel).merkmale |= merkmal::TUER | if r.chance(0.5) { merkmal::GAUBEN } else { 0 };
            if r.chance(0.35) {
                x.fluegel((-0.15 * b, 0.5 * b), (t - 0.2, t + r.range_f32(2.5, 4.5)), 1).merkmale = 0;
            }
        }
        7 => {
            if r.chance(0.48) {
                // a bungalow, often at an angle
                k.dach = eins(r, &[Dachform::Flach, Dachform::Walm, Dachform::Sattel]);
                k.steil = 0.42;
                x = Riss::neu(o, h, k);
                let (b, t) = (r.range_f32(11.0, 15.0).min(platz), r.range_f32(8.5, 10.5));
                x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), 1).merkmale |= merkmal::TUER;
                if r.chance(0.6) {
                    let w = r.range_f32(5.5, 7.0);
                    let l = r.range_f32(4.0, 7.0);
                    if r.chance(0.5) { x.mit((0.5 * b - w, 0.5 * b), (t - 0.3, t + l), 1, false).merkmale = 0 } else { x.mit((-0.5 * b, -0.5 * b + w), (t - 0.3, t + l), 1, false).merkmale = 0 }
                }
            } else {
                k.steil = r.range_f32(0.55, 0.8);
                x = Riss::neu(o, h, k);
                let (b, t) = (r.range_f32(9.5, 12.5).min(platz), r.range_f32(8.8, 10.8));
                let g = if r.chance(0.4) { 2 } else { 1 };
                let giebel = r.chance(0.4);
                x.mit((-0.5 * b, 0.5 * b), (0.0, t), g, !giebel).merkmale |= merkmal::TUER | merkmal::BALKONE;
                if r.chance(0.35) {
                    let q = x.fluegel((0.5 * b - 0.2, (0.5 * b + r.range_f32(3.2, 6.0)).min(0.5 * platz + 1.0).max(0.5 * b + 1.5)), (1.5, t - 1.0), 1);
                    q.dach = Dachform::Flach;
                    q.dachhoch = 0.0;
                    q.merkmale = merkmal::TORE;
                }
            }
        }
        _ => {
            match r.next_u64() % 4 {
                0 => {
                    // a town villa: square, two floors under a pyramid
                    k.dach = Dachform::Zelt;
                    k.steil = 0.5;
                    x = Riss::neu(o, h, k);
                    let b = r.range_f32(8.8, 10.5).min(platz);
                    x.fluegel((-0.5 * b, 0.5 * b), (0.0, b + r.range_f32(-0.5, 1.0)), 2).merkmale |= merkmal::TUER | merkmal::SOLAR;
                }
                1 => {
                    // white cubes
                    k.dach = Dachform::Flach;
                    k.fassade = Fassade::Putz;
                    k.farbe &= 3;
                    x = Riss::neu(o, h, k);
                    let (b, t) = (r.range_f32(8.5, 11.0).min(platz), r.range_f32(8.5, 11.0));
                    x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), 2).merkmale |= merkmal::TUER | merkmal::BALKONE;
                    let q = x.fluegel((-0.5 * b - 1.5, 0.1 * b), (t - 0.3, t + 3.5), 1);
                    q.fassade = Fassade::Glas;
                    q.merkmale = 0;
                }
                _ => {
                    k.steil = r.range_f32(0.75, 1.0);
                    let giebel = r.chance(0.35);
                    x = Riss::neu(o, h, k);
                    let (b, t) = if giebel { (r.range_f32(8.0, 9.2), r.range_f32(9.5, 11.5)) } else { (r.range_f32(9.0, 11.5).min(platz), r.range_f32(8.2, 9.8)) };
                    let q = x.mit((-0.5 * b, 0.5 * b), (0.0, t), 1, !giebel);
                    q.hoch = r.range_f32(2.8, 4.0);
                    q.merkmale |= merkmal::TUER | merkmal::GAUBEN | if r.chance(0.45) { merkmal::SOLAR } else { 0 };
                    let e = q.hoch;
                    if !giebel && r.chance(0.55) {
                        // (a gable across the roof)
                        let w = r.range_f32(1.8, 2.4);
                        let q = x.mit((-w, w), (-0.6, 0.55 * t), 1, false);
                        q.hoch = e + 1.6;
                        q.dachhoch = 0.9 * w;
                        q.merkmale = merkmal::TUER;
                    }
                }
            }
        }
    }
    x
}

/// two or more houses under one roof, `je` wide each
pub fn hausreihe(c: &Charakter, r: &mut Rng, jahrzehnt: u8, o: P, h: P, zahl: usize, je: f32, tief: f32, geschosse: u8) -> Riss {
    let mut k = siedlung(c, r, jahrzehnt);
    if jahrzehnt >= 7 && r.chance(0.3) {
        k.dach = Dachform::Flach;
    }
    if jahrzehnt == 2 {
        k.steil = r.range_f32(0.95, 1.25);
    }
    let mut x = Riss::neu(o, h, k);
    let b = zahl as f32 * je;
    // (staggered, or one straight front)
    let versatz = if zahl > 2 && jahrzehnt >= 7 && r.chance(0.5) { r.range_f32(0.8, 1.8) } else { 0.0 };
    let bunt = r.chance(0.35);
    if versatz > 0.0 || bunt || zahl > 3 {
        for i in 0..zahl {
            let u = -0.5 * b + i as f32 * je;
            let d = if i & 1 == 1 { versatz } else { 0.0 };
            let f = farbe(r);
            let t = x.mit((u, u + je), (d, d + tief), geschosse, true);
            t.merkmale |= merkmal::TUER | if jahrzehnt >= 7 { merkmal::BALKONE } else { 0 };
            if bunt {
                t.farbe = f;
            }
        }
    } else {
        x.fluegel((-0.5 * b, 0.5 * b), (0.0, tief), geschosse).merkmale |= merkmal::TUER | merkmal::GAUBEN;
    }
    if jahrzehnt == 2 && zahl <= 4 {
        // (gables at the ends or one in the middle)
        if zahl == 4 && r.chance(0.6) {
            for s in [-1.0f32, 1.0] {
                let m = s * (0.5 * b - 0.5 * je);
                let t = x.mit((m - 0.42 * je, m + 0.42 * je), (-0.9, tief - 0.4), geschosse, false);
                t.dachhoch = 0.42 * je * k.steil;
                t.merkmale |= merkmal::TUER;
            }
        }
        // (a stable for the goat behind)
        if r.chance(0.7) {
            for s in [-1.0f32, 1.0] {
                let m = s * 0.25 * b;
                let t = x.fluegel((m - 1.7, m + 1.7), (tief - 0.2, tief + 4.6), 1);
                t.hoch = 2.3;
                t.merkmale = 0;
            }
        }
    }
    x
}

/// flats in a long bar: `lang` along u, in steps if it is long
pub fn zeile(c: &Charakter, r: &mut Rng, o: P, h: P, lang: f32, tief: f32, geschosse: u8, platte: bool) -> Riss {
    let nord = c.weise.alt[2] > 0.3;
    let flach = platte || r.chance(0.45);
    let k = Kleid {
        fassade: if platte { Fassade::Platte } else if nord && r.chance(0.5) { Fassade::Klinker } else { Fassade::Putz },
        farbe: farbe(r),
        dach: if flach { Dachform::Flach } else if r.chance(0.2) { Dachform::Walm } else { Dachform::Sattel },
        dachfarbe: c.dachfarbe(r),
        hoch: 2.8,
        steil: r.range_f32(0.5, 0.8),
        merkmale: merkmal::BALKONE,
    };
    let mut x = Riss::neu(o, h, k);
    let teile = if lang > 44.0 { ((lang / r.range_f32(17.0, 26.0)) as usize).max(2) } else { 1 };
    let versatz = if teile > 1 && r.chance(0.35) { r.range_f32(1.5, 3.5) } else { 0.0 };
    let je = lang / teile as f32;
    for i in 0..teile {
        let u = -0.5 * lang + i as f32 * je;
        let d = if i & 1 == 1 { versatz } else { 0.0 };
        x.fluegel((u, u + je), (d, d + tief), geschosse).merkmale |= merkmal::TUER;
    }
    if platte && geschosse >= 6 {
        // (lifts and stairs on the roof)
        for i in 0..teile {
            let m = -0.5 * lang + (i as f32 + 0.5) * je;
            x.aufsatz((m - 2.2, m + 2.2), (0.3 * tief, 0.7 * tief), geschosse as f32 * 2.8, 2.6, Dachform::Flach, 0.0).merkmale = merkmal::FENSTERLOS;
        }
    }
    x
}

pub fn hochhaus(r: &mut Rng, o: P, h: P, geschosse: u8) -> Riss {
    let k = Kleid { fassade: eins(r, &[Fassade::Platte, Fassade::Beton, Fassade::Putz, Fassade::Glas]), farbe: farbe(r), dach: Dachform::Flach, dachfarbe: 10, hoch: 2.85, steil: 0.0, merkmale: merkmal::BALKONE };
    let mut x = Riss::neu(o, h, k);
    let hoch = geschosse as f32 * 2.85;
    match r.next_u64() % 4 {
        0 => {
            let b = r.range_f32(19.0, 24.0);
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, b), geschosse).merkmale |= merkmal::TUER;
            x.aufsatz((-3.0, 3.0), (0.5 * b - 3.0, 0.5 * b + 3.0), hoch, 3.2, Dachform::Flach, 0.0).merkmale = merkmal::FENSTERLOS;
        }
        1 => {
            // a cross
            let (b, w) = (r.range_f32(26.0, 32.0), r.range_f32(11.0, 13.0));
            x.fluegel((-0.5 * b, 0.5 * b), (0.5 * (b - w), 0.5 * (b + w)), geschosse);
            x.mit((-0.5 * w, 0.5 * w), (0.0, b), geschosse.saturating_sub(1), false).merkmale |= merkmal::TUER;
        }
        2 => {
            // two slices against each other
            let (b, w) = (r.range_f32(24.0, 34.0), 9.5);
            x.fluegel((-0.5 * b, 0.32 * b), (0.0, w), geschosse).merkmale |= merkmal::TUER;
            x.fluegel((-0.32 * b, 0.5 * b), (w - 0.1, 2.0 * w), geschosse.saturating_sub(3));
        }
        _ => {
            let (b, t) = (r.range_f32(24.0, 30.0), r.range_f32(16.0, 19.0));
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), geschosse).merkmale |= merkmal::TUER;
            let s = x.fluegel((-0.5 * b - 6.0, 0.5 * b + 8.0), (-4.0, t + 5.0), 1);
            s.merkmale = merkmal::LADEN;
            s.hoch = 3.8;
        }
    }
    x
}

// ---- churches: `ost` where the choir points; o the middle of the west front, hin westwards

pub fn kirche(c: &Charakter, r: &mut Rng, o: P, westen: P, gross: f32, art: u8) -> Riss {
    let stein = if c.weise.alt[2] > 0.3 { Fassade::Backstein } else { eins(r, &[Fassade::Bruchstein, Fassade::Sandstein, Fassade::Putz]) };
    let k = Kleid { fassade: stein, farbe: farbe(r), dach: Dachform::Sattel, dachfarbe: c.dachfarbe(r), hoch: 9.0 * gross, steil: r.range_f32(1.1, 1.5), merkmale: 0 };
    let mut x = Riss::neu(o, westen, k);
    let g = gross;
    match art {
        // a village church: tower, nave, a lower choir
        0 => {
            let (b, l) = (r.range_f32(8.5, 11.0) * g, r.range_f32(15.0, 21.0) * g);
            let tb = r.range_f32(5.6, 7.0) * g;
            let th = r.range_f32(15.0, 22.0) * g;
            let q = x.mit((-0.5 * b, 0.5 * b), (tb - 0.6, tb + l), 1, false);
            q.hoch = 6.6 * g;
            q.merkmale = merkmal::TUER;
            let q = x.mit((-0.36 * b, 0.36 * b), (tb + l - 0.3, tb + l + 6.5 * g), 1, false);
            q.hoch = 5.4 * g;
            q.dach = Dachform::Walm;
            let zwiebel = c.weise.alt[0] > 0.6 && r.chance(0.5);
            let q = x.turm(0.0, 0.5 * tb, tb, th, if zwiebel { Dachform::Kuppel } else { Dachform::Zelt }, if zwiebel { 1.1 * tb } else { tb * r.range_f32(0.9, 2.3) }, false);
            q.merkmale = merkmal::UHR | merkmal::KREUZ | merkmal::TUER;
        }
        // a hall church: wide, one great roof
        1 => {
            let (b, l) = (r.range_f32(19.0, 25.0) * g, r.range_f32(34.0, 46.0) * g);
            let tb = r.range_f32(9.0, 11.0) * g;
            let q = x.mit((-0.5 * b, 0.5 * b), (tb - 1.0, tb + l), 1, false);
            q.hoch = 11.5 * g;
            q.dachhoch = 0.62 * b;
            q.merkmale = merkmal::TUER;
            let q = x.mit((-0.24 * b, 0.24 * b), (tb + l - 0.5, tb + l + 12.0 * g), 1, false);
            q.hoch = 10.0 * g;
            q.dach = Dachform::Walm;
            let q = x.turm(0.0, 0.5 * tb, tb, r.range_f32(34.0, 46.0) * g, Dachform::Zelt, r.range_f32(14.0, 26.0) * g, false);
            q.merkmale = merkmal::UHR | merkmal::KREUZ | merkmal::TUER;
        }
        // a basilica: high nave, low aisles, a transept, two towers
        2 => {
            let (m, s, l) = (r.range_f32(10.0, 13.0) * g, r.range_f32(5.0, 6.5) * g, r.range_f32(38.0, 54.0) * g);
            let tb = 7.6 * g;
            let q = x.mit((-0.5 * m, 0.5 * m), (1.0, l), 1, false);
            q.hoch = 16.0 * g;
            q.merkmale = merkmal::TUER;
            for v in [-1.0f32, 1.0] {
                let (a, b) = (v * 0.5 * m, v * (0.5 * m + s));
                let q = x.seite((a.min(b), a.max(b)), (tb, 0.66 * l), 1, v > 0.0);
                q.hoch = 7.0 * g;
                q.dach = Dachform::Pult;
                q.dachhoch = 2.6 * g;
            }
            let q = x.fluegel((-0.5 * m - s - 4.0 * g, 0.5 * m + s + 4.0 * g), (0.66 * l, 0.66 * l + m), 1);
            q.hoch = 15.5 * g;
            let q = x.mit((-0.42 * m, 0.42 * m), (l - 0.5, l + 9.0 * g), 1, false);
            q.hoch = 13.0 * g;
            q.dach = Dachform::Walm;
            let (h, sp) = (r.range_f32(28.0, 42.0) * g, r.range_f32(8.0, 24.0) * g);
            for v in [-1.0f32, 1.0] {
                let q = x.turm(v * (0.5 * m + 0.42 * tb), 0.5 * tb, tb, h, Dachform::Zelt, sp, false);
                q.merkmale = merkmal::KREUZ | merkmal::TUER | if v > 0.0 { merkmal::UHR } else { 0 };
            }
            if r.chance(0.4) {
                x.turm(0.0, 0.66 * l + 0.5 * m, 0.7 * m, 22.0 * g, Dachform::Zelt, 7.0 * g, true).merkmale = merkmal::RUND;
            }
        }
        // baroque: a broad house, onion towers
        3 => {
            x.k.fassade = Fassade::Putz;
            let (b, l) = (r.range_f32(16.0, 21.0) * g, r.range_f32(26.0, 36.0) * g);
            let q = x.mit((-0.5 * b, 0.5 * b), (0.0, l), 1, false);
            q.hoch = 12.0 * g;
            q.dach = Dachform::Walm;
            q.dachhoch = 0.42 * b;
            q.merkmale = merkmal::TUER | merkmal::ZIERGIEBEL;
            x.turm(0.0, l + 2.0 * g, 0.7 * b, 10.5 * g, Dachform::Kuppel, 5.0 * g, true);
            let zwei = r.chance(0.5);
            let h = r.range_f32(24.0, 34.0) * g;
            for v in if zwei { &[-1.0f32, 1.0][..] } else { &[0.0][..] } {
                let q = x.turm(v * (0.5 * b - 2.4 * g), 3.0 * g, 6.4 * g, h, Dachform::Kuppel, 6.8 * g, false);
                q.merkmale = merkmal::UHR | merkmal::KREUZ | merkmal::TUER;
            }
        }
        // after the war: a plain hall, a tower by itself
        _ => {
            let k2 = Kleid { fassade: eins(r, &[Fassade::Beton, Fassade::Klinker, Fassade::Putz]), dach: eins(r, &[Dachform::Flach, Dachform::Pult, Dachform::Sattel, Dachform::Zelt]), steil: 0.6, ..k };
            x.k = k2;
            let (b, l) = (r.range_f32(15.0, 20.0) * g, r.range_f32(20.0, 28.0) * g);
            let q = x.fluegel((-0.5 * b, 0.5 * b), (0.0, l), 1);
            q.hoch = 8.5;
            q.merkmale = merkmal::TUER;
            let q = x.fluegel((0.5 * b - 0.2, 0.5 * b + 16.0), (0.4 * l, 0.4 * l + 9.0), 1);
            q.hoch = 3.4;
            q.dach = Dachform::Flach;
            q.dachhoch = 0.0;
            let q = x.turm(-0.5 * b - 5.0, 3.0, 3.6, 21.0, Dachform::Flach, 0.0, false);
            q.merkmale = merkmal::KREUZ | merkmal::FENSTERLOS;
        }
    }
    x
}

// ---- offices and shops

pub fn kontor(r: &mut Rng, o: P, h: P, breit: f32, tief: f32, geschosse: u8) -> Riss {
    let k = Kleid { fassade: eins(r, &[Fassade::Glas, Fassade::Beton, Fassade::Klinker, Fassade::Putz, Fassade::Sandstein]), farbe: farbe(r), dach: Dachform::Flach, dachfarbe: 11, hoch: 3.4, steil: 0.0, merkmale: 0 };
    let mut x = Riss::neu(o, h, k);
    let (b, t) = (0.5 * breit, tief.min(15.0));
    x.fluegel((-b, b), (0.0, t), geschosse).merkmale |= merkmal::TUER | if r.chance(0.4) { merkmal::LADEN } else { 0 };
    if tief > 30.0 {
        match r.next_u64() % 3 {
            0 => { let w = 13.0; x.seite((-b, -b + w), (t - 0.2, tief), geschosse.max(2) - 1, true); }
            1 => { let w = 13.0; x.seite((-b, -b + w), (t - 0.2, tief), geschosse, true); x.seite((b - w, b), (t - 0.2, tief), geschosse, false); }
            _ => { let q = x.fluegel((-b, b), (t - 0.2, tief), 1); q.hoch = 4.5; q.merkmale = merkmal::FENSTERLOS; }
        }
    }
    x
}

/// a hall for trade: an office at its front corner, gates at its side
pub fn gewerbehalle(r: &mut Rng, o: P, h: P, breit: f32, tief: f32) -> Riss {
    let mut k = halle(r);
    k.dach = eins(r, &[Dachform::Flach, Dachform::Flach, Dachform::Sattel, Dachform::Shed]);
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let vor = if r.chance(0.7) { r.range_f32(7.0, 11.0) } else { 0.0 };
    x.fluegel((-b, b), (vor, tief), 1);
    if vor > 0.0 {
        let w = breit * r.range_f32(0.35, 0.8);
        let links = r.chance(0.5);
        let g = 1 + (r.next_u64() % 3) as u8;
        let q = x.fluegel(if links { (-b, -b + w) } else { (b - w, b) }, (0.0, vor + 0.2), g);
        q.hoch = 3.2;
        q.dach = Dachform::Flach;
        q.dachhoch = 0.0;
        q.fassade = if r.chance(0.4) { Fassade::Glas } else { Fassade::Putz };
        q.merkmale = merkmal::TUER;
    }
    if r.chance(0.35) && tief > 26.0 {
        let l = r.range_f32(8.0, 14.0);
        let q = x.seite((b - 0.2, b + l), (vor + 4.0, tief - 6.0), 1, true);
        q.hoch = 4.6;
        q.merkmale = merkmal::TORE | merkmal::RAMPE;
    }
    x
}
