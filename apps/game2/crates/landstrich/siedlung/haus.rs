//! Buildings of one or more wings.  A house is drawn in the frame of its front: u along it (from the left to the right as the street's edge
//! runs), d behind it.

use super::charakter::Charakter;
use super::geo::*;
use crate::kirchenbau::Baustil;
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

    /// (a church) all its wings say how it was built
    fn gestempelt(&mut self, stil: Baustil) {
        self.k.farbe = stil.in_farbe(self.k.farbe);
        for t in &mut self.t {
            t.farbe = stil.in_farbe(t.farbe);
        }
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
    let (f, fa) = c.wand(0, r).unwrap_or_else(|| (c.alte_wand(r), farbe(r)));
    let dach = if r.chance(c.weise.krueppel) { Dachform::Krueppelwalm } else if r.chance(0.07) { Dachform::Walm } else if r.chance(0.07) { Dachform::Mansarde } else { Dachform::Sattel };
    let dach = if c.gleich() || matches!(c.typ, Ortstyp::Metropole | Ortstyp::Wiederaufbau) { blockdach(c, r) } else { dach };
    let steil = if c.g.is_some() { match c.typ { Ortstyp::Bergstadt => 0.72, _ => c.weise.steil[0].max(0.95) } } else { c.weise.steil[0] };
    Kleid { fassade: f, farbe: fa, dach, dachfarbe: c.dachfarbe(r), hoch: r.range_f32(2.6, 3.1), steil: steil * r.range_f32(0.92, 1.1), merkmale: merkmal::SCHORNSTEIN }
}

/// the roof a town's closed blocks have
pub fn blockdach(c: &Charakter, r: &mut Rng) -> Dachform {
    match &c.g {
        Some(g) => super::charakter::waehle(r, g.farben.form),
        None => eins(r, &[Dachform::Sattel, Dachform::Sattel, Dachform::Mansarde, Dachform::Mansarde, Dachform::Flach]),
    }
}

pub fn gruenderzeit(c: &Charakter, r: &mut Rng) -> Kleid {
    let (f, fa) = c.wand(1, r).unwrap_or_else(|| (if c.weise.alt[2] > 0.3 && r.chance(0.55) { Fassade::Backstein } else { eins(r, &[Fassade::Putz, Fassade::Putz, Fassade::Putz, Fassade::Klinker, Fassade::Sandstein]) }, farbe(r)));
    let (hoch, steil) = if c.gleich() { c.mass } else { (r.range_f32(3.3, 3.8), r.range_f32(0.6, 0.85)) };
    Kleid { fassade: f, farbe: fa, dach: blockdach(c, r), dachfarbe: c.dachfarbe(r), hoch, steil, merkmale: merkmal::SCHORNSTEIN }
}

/// jahrzehnt: 2 the twenties, 5 the fifties, 7, 9 and later
pub fn siedlung(c: &Charakter, r: &mut Rng, jahrzehnt: u8) -> Kleid {
    let nord = c.weise.alt[2] > 0.3;
    let (f, fa) = c.wand(2, r).unwrap_or_else(|| (match jahrzehnt {
        2 => if nord || r.chance(0.2) { Fassade::Klinker } else { Fassade::Putz },
        5 => if nord && r.chance(0.6) { Fassade::Klinker } else { Fassade::Putz },
        7 => if r.chance(if nord { 0.7 } else { 0.25 }) { Fassade::Klinker } else { Fassade::Putz },
        _ => eins(r, &[Fassade::Putz, Fassade::Putz, Fassade::Putz, Fassade::Klinker, Fassade::Holz]),
    }, farbe(r)));
    Kleid { fassade: f, farbe: fa, dach: Dachform::Sattel, dachfarbe: c.dachfarbe(r), hoch: 2.75, steil: c.weise.steil[1] * r.range_f32(0.88, 1.12), merkmale: merkmal::SCHORNSTEIN }
}

pub fn halle(r: &mut Rng) -> Kleid {
    Kleid { fassade: eins(r, &[Fassade::Blech, Fassade::Blech, Fassade::Blech, Fassade::Beton, Fassade::Klinker]), farbe: farbe(r), dach: Dachform::Flach, dachfarbe: 8 + (farbe(r) & 7), hoch: r.range_f32(5.0, 8.0), steil: 0.22, merkmale: merkmal::TORE }
}

// ---- the old town

/// a house in a closed row: `vorn` deep, a wing into the yard behind as far as `tief`, a workshop
#[allow(clippy::too_many_arguments)]
pub fn altstadthaus(c: &Charakter, r: &mut Rng, breit: f32, vorn: f32, tief: f32, o: P, h: P, geschosse: u8, laden: bool) -> Riss {
    let k = alt(c, r);
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let giebel = breit < 12.5 && breit < vorn + 2.5 && r.chance(match c.typ { Ortstyp::Marktstrasse | Ortstyp::Hafenstadt => 0.95, _ if c.gleich() => 0.0, _ => c.weise.giebel });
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
pub fn mietshaus(c: &Charakter, r: &mut Rng, breit: f32, vorn: f32, tief: f32, o: P, h: P, geschosse: u8, laden: bool, ecke: [bool; 2]) -> Riss {
    let k = gruenderzeit(c, r);
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let an_ecke = ecke[0] || ecke[1];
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

/// how wide a gateway through a house is, how high (m): a tank fits
pub const DURCHFAHRT: [f32; 2] = [5.4, 4.3];

/// a house whose upper floors go on over the way into the yard (at its right end or its left): the first wing stands beside the gateway, the second over it
#[allow(clippy::too_many_arguments)]
pub fn torhaus(c: &Charakter, r: &mut Rng, breit: f32, vorn: f32, o: P, h: P, geschosse: u8, laden: bool, rechts: bool, alte: bool) -> Riss {
    let mut k = if alte { alt(c, r) } else { gruenderzeit(c, r) };
    k.dach = if k.dach == Dachform::Flach { Dachform::Flach } else { Dachform::Sattel };
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let mut g = geschosse.max(2);
    while g as f32 * k.hoch < DURCHFAHRT[1] + 2.4 {
        g += 1;
    }
    let (haus, tor) = if rechts { ((-b, b - DURCHFAHRT[0]), (b - DURCHFAHRT[0], b)) } else { ((-b + DURCHFAHRT[0], b), (-b, -b + DURCHFAHRT[0])) };
    let t = x.mit(haus, (0.0, vorn), g, true);
    t.merkmale |= merkmal::TUER | if laden { merkmal::LADEN } else { 0 } | if k.dach != Dachform::Flach && r.chance(0.5) { merkmal::GAUBEN } else { 0 };
    let traufe = t.traufe();
    let oben = (((traufe - DURCHFAHRT[1]) / k.hoch + 0.5) as u8).max(1);
    let t = x.mit(tor, (0.0, vorn), oben, true);
    t.ab = DURCHFAHRT[1];
    t.hoch = (traufe - DURCHFAHRT[1]) / oben as f32;
    t.merkmale = k.merkmale & !merkmal::SCHORNSTEIN;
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
    let flach = platte || r.chance(if c.g.is_some_and(|g| g.farben.form[0].0 == Dachform::Flach) { 1.0 } else if c.g.is_some() { 0.12 } else { 0.45 });
    let (fassade, fa) = match (platte, c.wand(if platte { 1 } else { 2 }, r)) {
        (true, Some((f @ (Fassade::Platte | Fassade::Beton), k))) | (false, Some((f, k))) => (f, k),
        (true, _) => (Fassade::Platte, farbe(r)),
        _ => (if nord && r.chance(0.5) { Fassade::Klinker } else { Fassade::Putz }, farbe(r)),
    };
    let k = Kleid {
        fassade,
        farbe: fa,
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

// ---- the quarters only some towns have

/// a warehouse of a closed row: its gable to the quay, a loading door in every storey
pub fn speicher(c: &Charakter, r: &mut Rng, breit: f32, tief: f32, o: P, h: P, geschosse: u8) -> Riss {
    let k = Kleid { fassade: Fassade::Backstein, farbe: eins(r, &[0, 2, 3, 8]), dach: Dachform::Sattel, dachfarbe: c.dachfarbe(r), hoch: 3.3, steil: 0.85, merkmale: merkmal::TORE };
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let t = x.mit((-b, b), (0.0, tief), geschosse, breit > 1.15 * tief);
    if breit < 1.15 * tief && r.chance(0.35) {
        t.merkmale |= merkmal::ZIERGIEBEL;
    }
    x
}

/// offices in a closed block: flat, all as high as their neighbours
#[allow(clippy::too_many_arguments)]
pub fn buerohaus(c: &Charakter, r: &mut Rng, breit: f32, vorn: f32, tief: f32, o: P, h: P, geschosse: u8, laden: bool) -> Riss {
    let (fassade, fa) = c.wand(0, r).unwrap_or((Fassade::Beton, 0));
    let k = Kleid { fassade, farbe: fa, dach: Dachform::Flach, dachfarbe: c.dachfarbe(r), hoch: 3.5, steil: 0.0, merkmale: 0 };
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let t = vorn;
    x.fluegel((-b, b), (0.0, t), geschosse).merkmale |= merkmal::TUER | if laden { merkmal::LADEN } else { 0 };
    if tief > 29.0 && r.chance(0.5) {
        let q = x.seite(if r.chance(0.5) { (-b, -b + 13.0f32.min(breit)) } else { (b - 13.0f32.min(breit), b) }, (t - 0.2, tief), geschosse.saturating_sub(2).max(2), true);
        q.merkmale = 0;
    }
    x
}

/// a tower on a broad base of two storeys, of glass or stone; `geschosse` over the base
pub fn turmhaus(r: &mut Rng, breit: f32, tief: f32, o: P, h: P, geschosse: u8) -> Riss {
    let k = Kleid { fassade: eins(r, &[Fassade::Glas, Fassade::Glas, Fassade::Glas, Fassade::Beton]), farbe: farbe(r), dach: Dachform::Flach, dachfarbe: 12, hoch: 3.6, steil: 0.0, merkmale: 0 };
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    let q = x.fluegel((-b, b), (0.0, tief), 2);
    q.hoch = 4.6;
    q.merkmale = merkmal::LADEN | merkmal::TUER;
    let sockel = 9.2;
    let (w, d) = ((breit - 10.0).clamp(19.0, 36.0), (tief - 10.0).clamp(18.0, 30.0));
    let (u, v) = (r.range_f32(-1.0, 1.0) * (b - 0.5 * w - 3.0).max(0.0), 0.5 * tief);
    let hoch = geschosse as f32 * 3.6;
    let auf = |x: &mut Riss, u: (f32, f32), d: (f32, f32), ab: f32, g: u8| { let t = x.fluegel(u, d, g); t.ab = ab; t.merkmale = 0; };
    match r.next_u64() >> 17 & 3 {
        // one shaft
        0 | 1 => auf(&mut x, (u - 0.5 * w, u + 0.5 * w), (v - 0.5 * d, v + 0.5 * d), sockel, geschosse),
        // two slices, one higher
        2 => {
            auf(&mut x, (u - 0.5 * w, u + 0.18 * w), (v - 0.5 * d, v + 0.05 * d), sockel, geschosse);
            auf(&mut x, (u - 0.18 * w, u + 0.5 * w), (v - 0.05 * d, v + 0.5 * d), sockel, geschosse - geschosse / 5);
        }
        // it steps back
        _ => {
            let unten = geschosse * 3 / 5;
            auf(&mut x, (u - 0.5 * w, u + 0.5 * w), (v - 0.5 * d, v + 0.5 * d), sockel, unten);
            auf(&mut x, (u - 0.34 * w, u + 0.34 * w), (v - 0.36 * d, v + 0.36 * d), sockel + unten as f32 * 3.6, geschosse - unten);
        }
    }
    let q = x.aufsatz((u - 3.5, u + 3.5), (v - 3.5, v + 3.5), sockel + hoch - 0.1, 3.4, Dachform::Flach, 0.0);
    q.merkmale = merkmal::FENSTERLOS;
    x
}

/// a great hotel: a long white front with its middle and its ends drawn forward, balconies, a mansard
pub fn hotel(c: &Charakter, r: &mut Rng, breit: f32, o: P, h: P, geschosse: u8) -> Riss {
    let mut k = gruenderzeit(c, r);
    k.dach = Dachform::Mansarde;
    k.hoch = 3.6;
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * breit;
    x.fluegel((-b, b), (1.6, 15.6), geschosse).merkmale |= merkmal::BALKONE | merkmal::GAUBEN;
    let w = (0.15 * breit).clamp(5.0, 9.0);
    let q = x.mit((-w, w), (0.0, 15.9), geschosse, false);
    q.merkmale = merkmal::TUER | merkmal::BALKONE;
    q.dach = Dachform::Walm;
    q.dachhoch = 0.85 * w;
    let kuppel = r.chance(0.45);
    for s in [-1.0f32, 1.0] {
        if kuppel {
            let q = x.turm(s * (b - 3.4), 3.6, 6.8, geschosse as f32 * 3.6 + 2.4, Dachform::Kuppel, 4.4, false);
            q.merkmale = merkmal::BALKONE;
        } else {
            let q = x.mit((s * (b - 4.0) - 4.0, s * (b - 4.0) + 4.0), (0.4, 15.8), geschosse, false);
            q.merkmale = merkmal::BALKONE;
        }
    }
    // (the dining room, glazed, to the garden)
    let q = x.fluegel((-0.3 * breit, 0.3 * breit), (15.5, 21.0), 1);
    q.dach = Dachform::Flach;
    q.dachhoch = 0.0;
    q.fassade = Fassade::Glas;
    q.merkmale = 0;
    x
}

/// a college: four wings round a lawn, a gate tower in the front, a chapel or hall higher than the rest
pub fn kolleg(c: &Charakter, r: &mut Rng, breit: f32, tief: f32, o: P, h: P, geschosse: u8) -> Riss {
    let (fassade, fa) = c.wand(0, r).unwrap_or((Fassade::Sandstein, 0));
    let k = Kleid { fassade: if fassade == Fassade::Putz { Fassade::Sandstein } else { fassade }, farbe: fa, dach: Dachform::Sattel, dachfarbe: c.dachfarbe(r), hoch: 3.6, steil: 0.9, merkmale: merkmal::SCHORNSTEIN };
    let mut x = Riss::neu(o, h, k);
    let (b, w) = (0.5 * breit, 9.0);
    x.fluegel((-b, b), (0.0, w), geschosse).merkmale |= merkmal::TUER;
    x.seite((-b, -b + w), (w - 0.2, tief - w + 0.2), geschosse, true).merkmale |= merkmal::ARKADE;
    x.seite((b - w, b), (w - 0.2, tief - w + 0.2), geschosse, false).merkmale |= merkmal::ARKADE;
    let q = x.fluegel((-b, b), (tief - w - 1.5, tief), 1);
    q.hoch = geschosse as f32 * 3.6 + 1.4;
    q.dachhoch *= 1.25;
    let t = x.turm(0.0, 0.5 * w - 0.4, 8.0, geschosse as f32 * 3.6 + r.range_f32(6.0, 11.0), if r.chance(0.5) { Dachform::Flach } else { Dachform::Zelt }, 7.0, false);
    t.merkmale = merkmal::TUER | merkmal::UHR;
    if t.dach == Dachform::Flach {
        t.dachhoch = 0.0;
    }
    x
}

/// some small houses under one long roof, every door on the pavement: two to a wing
pub fn arbeiterzeile(c: &Charakter, r: &mut Rng, o: P, h: P, zahl: usize, je: f32, tief: f32, geschosse: u8) -> Riss {
    let mut k = gruenderzeit(c, r);
    k.dach = Dachform::Sattel;
    k.hoch = 2.9;
    k.steil = 0.82;
    let mut x = Riss::neu(o, h, k);
    let b = 0.5 * zahl as f32 * je;
    let mut u = -b;
    while u < b - 0.5 * je {
        let bis = if b - u < 2.6 * je { b } else { u + 2.0 * je };
        x.mit((u, bis), (0.0, tief), geschosse, true).merkmale |= merkmal::TUER;
        u = bis;
    }
    // (the wash houses behind)
    if r.chance(0.6) {
        x.fluegel((-b + 1.0, b - 1.0), (tief - 0.2, tief + 2.6), 1).merkmale = 0;
        let n = x.t.len() - 1;
        (x.t[n].hoch, x.t[n].dach, x.t[n].dachhoch) = (2.3, Dachform::Pult, 0.7);
    }
    x
}

// ---- churches: `ost` where the choir points; o the middle of the west front, hin westwards.  Each has a style (kirchenbau.rs): what its walls have
// follows from its wings and that alone

/// a choir as it ends: a box and five sides of eight about its end's middle, a square and a round apse, or round all of it.  `ab` where it begins, `halb`
/// half its breadth
fn chor(x: &mut Riss, stil: Baustil, ab: f32, halb: f32, tief: f32, hoch: f32) {
    let steil = x.k.steil;
    let rund = |x: &mut Riss, d: f32, r: f32, hoch: f32, dach: Dachform, spitz: f32| {
        let q = x.turm(0.0, d, 2.0 * r, hoch, dach, spitz, true);
        (q.geschosse, q.hoch) = (1, hoch);
    };
    match stil {
        Baustil::Barock => rund(x, ab - 0.2, halb, hoch, Dachform::Zelt, 0.62 * halb),
        Baustil::Romanisch => {
            let q = x.mit((-halb, halb), (ab - 0.3, ab + 0.8 * tief), 1, false);
            q.hoch = hoch;
            rund(x, ab + 0.8 * tief - 0.1, 0.78 * halb, 0.80 * hoch, Dachform::Zelt, 0.50 * halb);
        }
        _ => {
            let q = x.mit((-halb, halb), (ab - 0.3, ab + tief), 1, false);
            q.hoch = hoch;
            // (its roof goes on as the box's ridge ends)
            rund(x, ab + tief, halb, hoch, Dachform::Zelt, halb * steil);
        }
    }
}

pub fn kirche(c: &Charakter, r: &mut Rng, o: P, westen: P, gross: f32, art: u8) -> Riss {
    use Baustil as B;
    let stein = if c.nord() { Fassade::Backstein } else { eins(r, &[Fassade::Bruchstein, Fassade::Sandstein, Fassade::Putz]) };
    let k = Kleid { fassade: stein, farbe: farbe(r), dach: Dachform::Sattel, dachfarbe: c.dachfarbe(r), hoch: 9.0 * gross, steil: r.range_f32(1.1, 1.5), merkmale: 0 };
    // (numbers of its own: whoever goes on with `r` finds it as before)
    let mut e = Rng::new(((k.farbe as u64) << 40) ^ ((k.dachfarbe as u64) << 32) ^ k.steil.to_bits() as u64);
    let mut x = Riss::neu(o, westen, k);
    let g = gross;
    let w = e.next_f32();
    let stil = match (art, stein) {
        (3, _) => B::Barock,
        (0..=2, Fassade::Backstein) => if w < 0.55 { B::Backsteingotisch } else if w < 0.86 || art > 0 { B::Neugotisch } else { B::Barock },
        (0, Fassade::Bruchstein) => if w < 0.62 { B::Romanisch } else { B::Gotisch },
        (0, Fassade::Sandstein) => if w < 0.42 { B::Gotisch } else if w < 0.72 { B::Neugotisch } else { B::Romanisch },
        (0, _) => if w < 0.78 { B::Barock } else { B::Romanisch },
        (1, _) => if w < 0.66 { B::Gotisch } else { B::Neugotisch },
        (2, Fassade::Sandstein) => if w < 0.5 { B::Gotisch } else if w < 0.75 { B::Neugotisch } else { B::Romanisch },
        (2, _) => B::Romanisch,
        _ => B::Nachkrieg,
    };
    match (stil, art) {
        (B::Barock, _) => { x.k.fassade = Fassade::Putz; x.k.steil = 0.62 * k.steil + 0.12; }
        // (a town built its church of dressed stone)
        (B::Gotisch | B::Neugotisch | B::Romanisch, 1 | 2) if stein != Fassade::Backstein => x.k.fassade = Fassade::Sandstein,
        _ => {}
    }
    match art {
        // a village church: tower, nave, a lower choir
        0 => {
            let (b, l) = (r.range_f32(8.5, 11.0) * g, r.range_f32(15.0, 21.0) * g);
            let tb = r.range_f32(5.6, 7.0) * g;
            let th = r.range_f32(15.0, 22.0) * g;
            let zwiebel = c.weise.alt[0] > 0.6 && r.chance(0.5);
            let sp = if zwiebel { 1.0 } else { r.range_f32(0.9, 2.3) };
            let stil = if zwiebel { B::Barock } else { stil };
            if stil == B::Barock {
                x.k.fassade = Fassade::Putz;
                x.k.steil = 0.62 * k.steil + 0.12;
            }
            let q = x.mit((-0.5 * b, 0.5 * b), (tb - 0.6, tb + l), 1, false);
            q.hoch = match stil { B::Romanisch => 6.2, B::Barock => 7.6, _ => 7.2 } * g;
            q.merkmale = merkmal::TUER;
            let first = q.first();
            chor(&mut x, stil, tb + l, match stil { B::Barock => 0.42, B::Romanisch => 0.34, _ => 0.36 } * b, 5.0 * g, match stil { B::Barock => 7.0, B::Romanisch => 5.2, _ => 6.4 } * g);
            // (its eaves over the nave's ridge)
            let th = th.max(first + 1.2 * g);
            let sattel = matches!(stil, B::Romanisch | B::Backsteingotisch) && e.chance(0.34);
            let (dach, spitz) = match stil {
                B::Barock => (Dachform::Kuppel, tb * e.range_f32(1.5, 1.9)),
                _ if sattel => (Dachform::Sattel, tb * if stil == B::Romanisch { 0.62 } else { 0.95 }),
                B::Romanisch => (Dachform::Zelt, tb * (0.55 + 0.3 * sp)),
                _ => (Dachform::Zelt, tb * (1.35 + 0.55 * sp)),
            };
            let q = x.turm(0.0, 0.5 * tb, tb, th, dach, spitz, false);
            q.merkmale = merkmal::UHR | merkmal::KREUZ | merkmal::TUER;
            x.gestempelt(stil);
            return x;
        }
        // a hall church: wide, one great roof
        1 => {
            let (b, l) = (r.range_f32(19.0, 25.0) * g, r.range_f32(34.0, 46.0) * g);
            let tb = r.range_f32(9.0, 11.0) * g;
            let q = x.mit((-0.5 * b, 0.5 * b), (tb - 1.0, tb + l), 1, false);
            q.hoch = 11.5 * g;
            q.dachhoch = 0.62 * b;
            q.merkmale = merkmal::TUER;
            chor(&mut x, stil, tb + l, 0.24 * b, 7.0 * g, 10.0 * g);
            // (the vestry in the corner of nave and choir)
            let q = x.seite((0.24 * b - 0.2, 0.24 * b + 4.2 * g), (tb + l - 0.2, tb + l + 6.0 * g), 1, true);
            (q.hoch, q.dach, q.dachhoch, q.merkmale) = (3.5, Dachform::Pult, 1.5 * g, 0);
            let th = r.range_f32(34.0, 46.0) * g;
            let sp = r.range_f32(14.0, 26.0) * g;
            let q = x.turm(0.0, 0.5 * tb, tb, th, Dachform::Zelt, sp.max(1.5 * tb), false);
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
            chor(&mut x, stil, l, 0.42 * m, 5.5 * g, 13.5 * g);
            let (h, sp) = (r.range_f32(28.0, 42.0) * g, r.range_f32(8.0, 24.0) * g);
            let sp = if stil == B::Romanisch { sp.min(1.2 * tb) } else { sp.max(1.7 * tb) };
            for v in [-1.0f32, 1.0] {
                let q = x.turm(v * (0.5 * m + 0.42 * tb), 0.5 * tb, tb, h, Dachform::Zelt, sp, false);
                q.merkmale = merkmal::KREUZ | merkmal::TUER | if v > 0.0 { merkmal::UHR } else { 0 };
            }
            let vierung = r.chance(0.4);
            let first = 16.0 * g + 0.5 * m * k.steil;
            if vierung && stil == B::Romanisch {
                let q = x.turm(0.0, 0.66 * l + 0.5 * m, 0.8 * m, first + 5.0 * g, Dachform::Zelt, 6.0 * g, true);
                q.merkmale = merkmal::RUND;
            } else {
                // (a slender one that rides on the ridge)
                let h = 1.5 * g;
                let q = x.aufsatz((-h, h), (0.66 * l + 0.5 * m - h, 0.66 * l + 0.5 * m + h), first - 1.6 * g, 5.0 * g, Dachform::Zelt, 9.0 * g);
                q.merkmale = merkmal::KREUZ;
            }
        }
        // baroque: a broad house, onion towers
        3 => {
            let (b, l) = (r.range_f32(16.0, 21.0) * g, r.range_f32(26.0, 36.0) * g);
            let q = x.mit((-0.5 * b, 0.5 * b), (0.0, l), 1, false);
            q.hoch = 12.0 * g;
            q.dach = Dachform::Walm;
            q.dachhoch = 0.42 * b;
            q.merkmale = merkmal::TUER | merkmal::ZIERGIEBEL;
            let q = x.turm(0.0, l + 0.10 * b, 0.7 * b, 10.8 * g, Dachform::Kuppel, 4.6 * g, true);
            (q.geschosse, q.hoch) = (1, 10.8 * g);
            let zwei = r.chance(0.5);
            let h = r.range_f32(24.0, 34.0) * g;
            for v in if zwei { &[-1.0f32, 1.0][..] } else { &[0.0][..] } {
                let q = x.turm(v * (0.5 * b - 2.4 * g), if zwei { 3.0 } else { 2.2 } * g, 6.4 * g, h, Dachform::Kuppel, 11.5 * g, false);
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
    x.gestempelt(stil);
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
