// zerstoerung/raffer -- weeks of fire on a town worked out at once, no picture and no body of the physics with it
//
//   Einschlag   a shell or a bomb that comes down: where, out of which direction, what is in it
//   raffen      all of them, on many hands -> the damage, where each of them went off
//
// The land is cut into squares.  What falls in one is worked out by itself, one after the other, each until nothing moves any more and what burns has
// burnt out: weeks lie between two of them.  Then the squares are laid together: of a building that two of them hit every tile is as bad as the worse of the
// two says, rubble adds up, and what lost its hold by that comes down.  The squares are the same whoever works at them: so is the result.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::noise::floor_i;
use physics::math::sqrt;
use physics::Vec3;

use super::auflage::Zelle;
use super::treffer::FERNE;
use super::{Flugende, HausNr, Klasse, Schaden, Schuss, Zerstoerung};
use crate::flugplatz::Land;
use crate::land_boden::{fest, strahl_mit};

/// a square's side (m)
const FELD: f32 = 128.0;
/// how steeply a shell comes down (sine, cosine of 55 degrees), how far before the ground one looks at it (m)
const STEIL: [f64; 2] = [0.8192, 0.5736];
const VORHER: f64 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Einschlag {
    pub ort: [f64; 2],
    /// where it comes from
    pub von: [f64; 2],
    /// kg TNT; its bore (mm); it bursts so far behind the first wall or roof (m)
    pub ladung: f64,
    pub kaliber: f64,
    pub verzug: f64,
    pub nr: u32,
}

impl Einschlag {
    fn richtung(&self) -> Vec3 {
        let (x, z) = (self.ort[0] - self.von[0], self.ort[1] - self.von[1]);
        let l = sqrt(x * x + z * z).max(1e-6);
        Vec3::new(x / l * STEIL[1], -STEIL[0], z / l * STEIL[1])
    }
}

impl Zerstoerung {
    /// one of them: the end of its way, through what is left of the roofs, its burst -> where that was
    pub fn einschlagen(&mut self, l: Land, e: &Einschlag) -> Vec3 {
        let d = e.richtung();
        let boden = Vec3::new(e.ort[0], fest(l, e.ort[0], e.ort[1]), e.ort[1]);
        let mut o = boden - d * VORHER;
        let mut ort = boden;
        let reste = self.reste();
        // (through a hole, out again and on into the next house)
        for _ in 0..4 {
            let Some((t, n)) = strahl_mit(l, Some(&reste), o, d, VORHER + 60.0) else { break };
            ort = o + d * t + n * 0.15;
            let s = Schuss { kaliber: e.kaliber, durchschlag: 60.0, scharf: true, verzug: e.verzug };
            match self.weg(l, o, d, t, &s) {
                Some(Flugende::Halt { t, normal }) => {
                    ort = o + d * t + normal * 0.15;
                    break;
                }
                Some(Flugende::Durch { t, .. }) => o = o + d * t.max(0.1),
                None => break,
            }
        }
        drop(reste);
        self.treffer(l, ort, d, e.ladung, 0.0, e.nr);
        ort
    }

    /// what is worked at is put back, nothing is kept ready
    fn aufraeumen(&mut self) {
        for h in self.arbeit.keys().copied().collect::<Vec<_>>() {
            self.zurueck(h);
        }
        self.arbeit.clear();
        (self.fuers_bild, self.staub) = (Default::default(), Vec::new());
        // (the picture's list begins again: all of them are new to it)
        self.frisch = self.haeuser.keys().copied().collect();
    }

    /// the damage of another square on top of this one's; `grenze`: the buildings both of them hit
    fn dazulegen(&mut self, b: Zerstoerung, grenze: &mut Vec<HausNr>) {
        for (nr, s) in b.haeuser {
            match self.haeuser.get_mut(&nr) {
                None => {
                    self.haeuser.insert(nr, s);
                }
                Some(a) => {
                    if !a.stand.is_empty() && !s.stand.is_empty() {
                        grenze.push(nr);
                    }
                    schlimmer(a, s);
                }
            }
        }
        for (nr, bits) in b.mauern {
            let a = self.mauern.entry(nr).or_insert(0);
            *a = (0..64).fold(0, |m, k| m | (*a >> (2 * k) & 3).max(bits >> (2 * k) & 3) << (2 * k));
        }
        let s = super::auflage::SEITE as i32;
        for ((i, k), (_, tafel)) in &b.auflage.kacheln {
            if !self.auflage.kacheln.contains_key(&(*i, *k)) {
                self.auflage.tafel_setzen((*i, *k), tafel.clone());
                continue;
            }
            for (n, z) in tafel.iter().enumerate().filter(|z| *z.1 != Zelle::default()) {
                let (x, y) = (i * s + n as i32 % s, k * s + n as i32 / s);
                let a = self.auflage.zelle(x, y);
                self.auflage.setzen(x, y, Zelle { hoch: a.hoch.saturating_add(z.hoch), schutt: a.schutt.saturating_add(z.schutt), art: if z.schutt >= a.schutt { z.art } else { a.art } });
            }
        }
        self.kraters.extend(b.kraters);
        self.gefallen += b.gefallen;
        self.rest += b.rest;
        for (n, kg) in b.bruecken {
            *self.bruecken.entry(n).or_insert(0.0) += kg;
        }
    }
}

/// of two damages of one building the worse, tile by tile
fn schlimmer(a: &mut Schaden, b: Schaden) {
    if a.stand.is_empty() {
        (a.stand, a.hoch) = (b.stand.clone(), b.hoch);
    } else if a.stand.len() == b.stand.len() {
        let v: Vec<u8> = a.stand.iter().zip(b.stand.iter()).map(|(p, q)| (0..4).fold(0u8, |m, k| m | (p >> (2 * k) & 3).max(q >> (2 * k) & 3) << (2 * k))).collect();
        a.stand = Arc::from(v);
        a.hoch = core::array::from_fn(|k| a.hoch[k].min(b.hoch[k]));
    }
    a.klasse = a.klasse.max(b.klasse);
    for f in b.fern {
        if a.fern.len() < FERNE {
            a.fern.push(f);
        }
    }
}

/// what one hand does with a square's hits
fn feld(l: Land, v: &[Einschlag]) -> (Zerstoerung, Vec<(u32, Vec3)>) {
    let mut z = Zerstoerung::default();
    let mut orte = Vec::with_capacity(v.len());
    for e in v {
        orte.push((e.nr, z.einschlagen(l, e)));
        z.abwarten(l, 4000);
    }
    z.aufraeumen();
    (z, orte)
}

/// all of them, in their order -> the damage, where each went off (in the same order)
pub fn raffen(l: Land, werk: &landstrich::Werk, alle: &[Einschlag]) -> (Zerstoerung, Vec<Vec3>) {
    let mut felder: BTreeMap<(i32, i32), Vec<Einschlag>> = BTreeMap::new();
    for e in alle {
        felder.entry((floor_i(e.ort[0] as f32 / FELD), floor_i(e.ort[1] as f32 / FELD))).or_default().push(*e);
    }
    // (the longest first: no hand is left alone with it at the end)
    let mut felder: Vec<Vec<Einschlag>> = felder.into_values().collect();
    felder.sort_by_key(|f| (core::cmp::Reverse(f.len()), f[0].nr));
    let teile = werk.alle(felder.len(), &|n| feld(l, &felder[n]));
    let mut z = Zerstoerung::default();
    let mut grenze = Vec::new();
    let mut orte: Vec<(u32, Vec3)> = Vec::with_capacity(alle.len());
    for (t, o) in teile {
        z.dazulegen(t, &mut grenze);
        orte.extend(o);
    }
    orte.sort_by_key(|o| o.0);
    // ---- what the picture keeps of craters
    z.kraters.sort_by_key(|k| k.nr);
    z.kraters_kuerzen(super::schutt::KRATER);
    // (a number of its own for how much fell: a picture that still has another battle in mind must not take a building for that one's)
    z.lauf = 8 * alle.len() as u32;
    z.zusammen(l, grenze);
    (z, orte.into_iter().map(|o| o.1).collect())
}

impl Zerstoerung {
    /// every building is new to whoever draws it or makes its bodies; what two of those that were laid together hit is asked once more whether it stands
    fn zusammen(&mut self, l: Land, mut grenze: Vec<HausNr>) {
        for (nr, s) in &mut self.haeuser {
            self.lauf += 1;
            // (long out and cold)
            (s.lauf, s.brand) = (self.lauf, None);
            if s.klasse >= Klasse::DachWeg {
                Arc::make_mut(&mut self.reste).hoch.insert(*nr, s.hoch);
            }
            if s.klasse > Klasse::Heil {
                self.geformt.insert(*nr);
            }
        }
        self.mauern_lauf = self.lauf;
        grenze.sort_unstable();
        grenze.dedup();
        for nr in grenze {
            self.pruefen(nr, 1);
        }
        self.abwarten(l, 60_000);
        self.aufraeumen();
        self.sammeln();
    }

    /// what was damaged before all of this was (zerstoerung/vorher.rs) is there too
    pub fn nach(&mut self, l: Land, vorher: Zerstoerung) {
        let mut grenze = Vec::new();
        self.dazulegen(vorher, &mut grenze);
        self.zusammen(l, grenze);
    }
}
