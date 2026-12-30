// zerstoerung/schutt -- what comes loose of a building: pieces in the air, rubble on the ground; craters
//
//   Fallstueck   a piece of a sheet on its way down: which tiles, where it was, how it goes; no body of the physics
//   loesen       tiles that are gone become pieces: those a burst took fly from it, a front falls outwards or inwards, the rest straight down
//   landen       a piece comes to a floor (much of it breaks that) or to the ground: rubble, dust
//   abladen      so much rubble (m³) about a place; rutschen: it slides until no slope is steeper than STEIL
//   krater       a burst on the ground digs: in earth, asphalt, concrete
//
// Rubble and craters are one layer (auflage.rs): over the ground outside, over the floor inside a building.  What falls takes 1.35 times its room.

use alloc::vec::Vec;

use landstrich::aufbau::{Fuell, Rolle};
use physics::math::sqrt;
use physics::{Iso, Quat, Vec3};

use super::auflage::{Schuttart, Zelle};
use super::treffer::haus_an;
use super::werk::{liegt, stoff, wand, Werk, WEG};
use super::{hash, HausNr, Zerstoerung};
use crate::flugplatz::Land;
use crate::land_boden::fest;
use crate::munster::{krater_mass, krater_profil};
use crate::spiel::TAKTE;

/// loose rubble takes so much more room than the wall it was
pub const LOCKER: f32 = 1.35;
/// a piece has at most so many tiles a side
const BLOCK: usize = 8;
/// pieces a picture shows, pieces in the air at all; what is more lies at once
pub const STUECKE: usize = 200;
const LUFT: usize = 2_500;
/// so many of them come down in a tick
const LANDEN: usize = 70;
/// a slope of rubble (cm for a metre), over this height (cm) it comes out of a building's windows
const STEIL: i32 = 65;
const BRUESTUNG: i32 = 105;
/// earth stands no higher than that over the four metres about it (cm)
const SPITZE: i32 = 45;
/// what breaks a floor: m³ for each m² of it times the metres it fell
const BRICHT_HOLZ: f32 = 0.5;
const BRICHT_BETON: f32 = 1.1;
/// craters kept for the picture's edges, for what they threw out: more than weeks of fire on a town dig (20 000 rounds: 12 000).  One that is forgotten would leave a
/// hole with nothing round it: of more than that the smallest of the oldest go
pub const KRATER: usize = 24_000;
const ALTE: usize = 2_000;
/// dust the picture may have missed
const STAUB: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fallstueck {
    pub nr: u32,
    pub haus: HausNr,
    /// its sheet, its first tile there, which of the 8 x 8 from it (bit 8 * row + column)
    pub tafel: u16,
    pub i: u16,
    pub j: u16,
    pub maske: u64,
    /// its middle when it came loose, how fast it went then
    pub ort: Vec3,
    pub v: Vec3,
    /// what it turns about, how fast (rad/s)
    pub achse: Vec3,
    pub dreh: f32,
    /// ticks: when it came loose, when it comes down
    pub ab: u64,
    pub auf: u64,
    /// solid m³, m², of what
    pub menge: f32,
    pub flaeche: f32,
    pub art: Schuttart,
    /// the floor it comes down on (a sheet); none: the ground
    pub(super) decke: u16,
    pub(super) faellt: f32,
}

const KEINE: u16 = u16::MAX;

impl Fallstueck {
    /// where it is, how it is turned against how it stood, at a tick (parts of one too)
    pub fn lage(&self, takt: f64) -> Iso {
        let t = (takt - self.ab as f64).max(0.0) / TAKTE as f64;
        Iso::new(self.ort + self.v * t - Vec3::new(0.0, 0.5 * 9.81 * t * t, 0.0), Quat::from_axis_angle(self.achse, self.dreh as f64 * t))
    }
}

/// rubble that came down, for pictures and ears
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staub {
    /// 1 the first of them all
    pub nr: u32,
    pub ort: Vec3,
    /// m³
    pub menge: f32,
    pub art: Schuttart,
    /// how fast it came down (m/s)
    pub tempo: f32,
}

/// what a crater is in
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Belag {
    #[default]
    Erde,
    /// asphalt, setts, slabs
    Decke,
    /// runways, yards of concrete
    Beton,
    /// a bridge's deck: a broken place in it, no hole in the ground
    Bruecke,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Krater {
    pub nr: u32,
    /// on the ground, its radius, its depth (m)
    pub ort: Vec3,
    pub r: f32,
    pub tief: f32,
    pub belag: Belag,
}

/// a block of tiles while they are put together
#[derive(Clone, Copy)]
struct Teil {
    tafel: u16,
    i: u16,
    j: u16,
    maske: u64,
    menge: f32,
    flaeche: f32,
    mitte: [f32; 3],
}

fn bloecke(w: &Werk, weg: &[u32]) -> Vec<Teil> {
    let mut v: Vec<Teil> = Vec::new();
    let mut n = 0;
    let mut erster = 0;
    for &q in weg {
        while n + 1 < w.a.tafeln.len() && w.a.tafeln[n + 1].erste <= q {
            n += 1;
            erster = v.len();
        }
        let t = &w.a.tafeln[n];
        if t.erste > q {
            // (not sorted: from the beginning)
            n = w.a.tafel_von(q as usize);
            erster = v.len();
        }
        let t = &w.a.tafeln[n];
        if w.a.fuell[q as usize] != Fuell::Stoff {
            continue;
        }
        let (i, j) = ((q - t.erste) as usize % t.nu(), (q - t.erste) as usize / t.nu());
        // (no two sheets break along the same lines)
        let s = hash(w.nr.1, n as u32, 0x5712);
        let (a, b) = ((s % BLOCK as u32) as usize, (s / 64 % BLOCK as u32) as usize);
        let (i0, j0) = (((i + a) / BLOCK * BLOCK).saturating_sub(a), ((j + b) / BLOCK * BLOCK).saturating_sub(b));
        let k = match v[erster..].iter().position(|x| x.i as usize == i0 && x.j as usize == j0) {
            Some(k) => erster + k,
            None => {
                v.push(Teil { tafel: n as u16, i: i0 as u16, j: j0 as u16, maske: 0, menge: 0.0, flaeche: 0.0, mitte: [0.0; 3] });
                v.len() - 1
            }
        };
        let m = w.a.mitte(t, i, j);
        let p = t.ort(m[0], m[1], 0.5 * (t.dick[0] + t.dick[1]));
        let f = w.a.flaeche(t, i, j);
        let x = &mut v[k];
        x.maske |= 1 << (8 * (j - j0) + (i - i0));
        x.menge += w.volumen(t, i, j);
        x.flaeche += f;
        for k in 0..3 {
            x.mitte[k] += p[k] * f;
        }
    }
    for x in &mut v {
        x.mitte = x.mitte.map(|m| m / x.flaeche.max(1e-6));
    }
    v
}

/// the first floor that stands under a place of a building, from a height down: its sheet, its height
fn decke_unter(w: &Werk, p: [f32; 3]) -> Option<(u16, f32)> {
    let mut best: Option<(u16, f32)> = None;
    for (n, t) in w.a.tafeln.iter().enumerate().filter(|(_, t)| t.rolle == Rolle::Decke || t.rolle == Rolle::Dach && t.v[1].abs() < 0.05) {
        let y = t.o[1];
        if y > p[1] - 0.3 || best.is_some_and(|b| b.1 >= y) {
            continue;
        }
        let [a, b, _] = t.darin(p);
        if w.a.kachel(t, a, b).is_some_and(|(i, j)| w.steht(t.nr(i, j))) {
            best = Some((n as u16, y));
        }
    }
    best
}

impl Zerstoerung {
    /// tiles of a building that are gone (sorted by number): pieces on their way down.  `von`: the burst that took them, its charge
    pub(super) fn loesen(&mut self, l: Land, haus: HausNr, weg: &[u32], von: Option<(Vec3, f32)>, takt: u64) {
        let Some(w) = self.arbeit.get(&haus) else { return };
        let teile = bloecke(w, weg);
        let mut neu: Vec<Fallstueck> = Vec::with_capacity(teile.len());
        for x in teile {
            let t = &w.a.tafeln[x.tafel as usize];
            self.nr = self.nr.wrapping_add(1);
            let h = hash(self.nr, haus.1, x.tafel as u32);
            let (a, b, c) = ((h & 1023) as f64 / 1023.0, (h >> 10 & 1023) as f64 / 1023.0, (h >> 20 & 1023) as f64 / 1023.0);
            let ort = w.hinaus(x.mitte);
            let mut v = match von {
                Some((o, kg)) => {
                    let d = ort - o;
                    let weit = d.length().max(0.6);
                    // (outwards rather than through the house)
                    let stark = (5.0 * crate::munster::kubikwurzel(kg as f64) / weit).clamp(0.4, 7.0) * (0.6 + 0.7 * a);
                    Vec3::new(d.x / weit * stark, (d.y / weit * stark).clamp(-2.0, 2.5) + 0.8 * b, d.z / weit * stark)
                }
                None if t.rolle == Rolle::Aussen => {
                    // (a front tips over: the higher up, the farther; two of three outwards)
                    let n = t.aussen();
                    let hin = if a < 0.62 { 1.0 } else { -1.0 } * (0.15 + 0.045 * x.mitte[1].max(0.0) as f64) * (0.4 + b);
                    Vec3::new(n[0] as f64 * hin + 0.3 * (c - 0.5), 0.0, n[2] as f64 * hin + 0.3 * (a - 0.5))
                }
                None => Vec3::new(0.5 * (a - 0.5), 0.0, 0.5 * (b - 0.5)),
            };
            if !v.is_finite() {
                v = Vec3::ZERO;
            }
            let quer = if liegt(t.rolle) { Vec3::new(b - 0.5, 0.0, c - 0.5) } else { Vec3::new(t.u[0] as f64, t.u[1] as f64, t.u[2] as f64) };
            let achse = if quer.length() > 1e-3 { quer.normalize_or_zero() } else { Vec3::X };
            neu.push(Fallstueck { nr: self.nr, haus, tafel: x.tafel, i: x.i, j: x.j, maske: x.maske, ort, v, achse, dreh: ((a - 0.35) * 2.6) as f32, ab: takt, auf: 0, menge: x.menge, flaeche: x.flaeche, art: stoff(t.bauart).art, decke: KEINE, faellt: 0.0 });
        }
        for s in neu {
            self.los(l, s);
        }
    }

    /// a piece on its way: when, on what it comes down
    fn los(&mut self, l: Land, mut s: Fallstueck) {
        // (how long until it is so far below: v t - g t² / 2)
        let zeit = |tief: f64, v: f64| (v + sqrt(v * v + 2.0 * 9.81 * tief.max(0.0))) / 9.81;
        let mut ziel = None;
        if let Some(w) = self.arbeit.get(&s.haus) {
            let p = w.hinein(s.ort);
            // (where it will be: near enough straight below)
            if let Some((n, y)) = decke_unter(w, p) {
                let t = zeit((p[1] - y) as f64, s.v.y);
                let q = w.hinein(s.ort + s.v * t);
                if w.trakte.iter().any(|t| wand(t, q[0], q[2]) > 0.0) && let Some((n2, _)) = decke_unter(w, [q[0], p[1], q[2]]).filter(|d| d.0 == n) {
                    ziel = Some((n2, t, p[1] - y));
                }
            }
        }
        let (decke, t, tief) = ziel.unwrap_or_else(|| {
            let boden = self.boden(l, s.ort.x, s.ort.z);
            let t = zeit(s.ort.y - boden, s.v.y);
            // (once more where it really comes down)
            let mut e = s.ort + s.v * t;
            // (a neighbour that stands takes nothing in: down along its wall)
            if haus_an(l, e.x, e.z, 0.0).is_some_and(|h| h != s.haus && self.haeuser.get(&h).is_none_or(|h| h.klasse < super::Klasse::DachWeg)) {
                (s.v.x, s.v.z) = (0.0, 0.0);
                e = s.ort;
            }
            let boden = self.boden(l, e.x, e.z);
            (KEINE, zeit(s.ort.y - boden, s.v.y), (s.ort.y - boden) as f32)
        });
        (s.decke, s.faellt) = (decke, tief.max(0.0));
        s.auf = s.ab + (t * TAKTE as f64) as u64 + 1;
        if self.stuecke.len() < STUECKE && s.flaeche > 0.15 {
            self.stuecke.push(s);
        } else if self.stille.len() < LUFT {
            self.stille.push(s);
        } else {
            let e = s.ort + s.v * t;
            self.abladen(e.x, e.z, s.menge * LOCKER, 1.2, s.art);
            self.gefallen += s.menge as f64;
        }
    }

    /// the ground with what lies on it: a building's floor inside of it
    pub fn boden(&self, l: Land, x: f64, z: f64) -> f64 {
        grund(l, x, z) + self.auflage.an(x, z)
    }

    /// what comes down in this tick
    pub(super) fn landen(&mut self, l: Land) {
        let takt = self.takt;
        let mut da: Vec<Fallstueck> = Vec::new();
        for liste in [&mut self.stuecke, &mut self.stille] {
            liste.retain(|s| {
                let jetzt = s.auf <= takt && da.len() < LANDEN;
                if jetzt {
                    da.push(*s);
                }
                !jetzt
            });
        }
        for s in da {
            self.landet(l, s);
        }
    }

    fn landet(&mut self, l: Land, mut s: Fallstueck) {
        let t = (s.auf - s.ab) as f64 / TAKTE as f64;
        let ort = s.ort + s.v * t - Vec3::new(0.0, 0.5 * 9.81 * t * t, 0.0);
        let tempo = (9.81 * t - s.v.y) as f32;
        self.verlauf.gelandet += 1;
        if s.decke != KEINE {
            let w = self.werk(l, s.haus);
            let d = w.a.tafeln[s.decke as usize];
            let p = w.hinein(ort);
            let [a, b, _] = d.darin(p);
            if let Some((i, j)) = w.a.kachel(&d, a, b) && w.steht(d.nr(i, j)) {
                // ---- it lies there: with what lies there already it may be too much
                let feld = d.nr(i / 4 * 4, j / 4 * 4) as u32;
                let last = w.last.entry(feld).or_insert(0.0);
                let wucht = (s.menge + 0.5 * *last) / s.flaeche.clamp(1.0, 6.0) * s.faellt.clamp(1.0, 6.0);
                *last += s.menge;
                let halt = if stoff(d.bauart).brennt { BRICHT_HOLZ } else { BRICHT_BETON };
                if wucht > halt {
                    let r = 0.45 * sqrt(s.flaeche as f64) as f32 + 0.3;
                    let mut weg = Vec::new();
                    for j in 0..d.nv() {
                        for i in 0..d.nu() {
                            let m = w.a.mitte(&d, i, j);
                            let q = d.nr(i, j);
                            if (m[0] - a).abs() < r && (m[1] - b).abs() < r && w.steht(q) {
                                w.stand[q] = WEG;
                                weg.push(q as u32);
                            }
                        }
                    }
                    w.neu = true;
                    let takt = self.takt;
                    self.loesen(l, s.haus, &weg, None, takt);
                    self.pruefen(s.haus, takt + 6);
                    // (it goes on through the hole)
                    (s.ort, s.v, s.ab) = (ort - Vec3::new(0.0, 0.4, 0.0), Vec3::new(0.2 * s.v.x, -0.35 * tempo as f64, 0.2 * s.v.z), takt);
                    return self.los(l, s);
                }
            } else {
                // (the floor is gone by now)
                (s.ort, s.v, s.ab) = (ort, Vec3::new(s.v.x, -(tempo as f64), s.v.z), self.takt);
                return self.los(l, s);
            }
        }
        self.gefallen += s.menge as f64;
        self.abladen(ort.x, ort.z, s.menge * LOCKER, (0.8 + 0.35 * sqrt(s.flaeche as f64) as f32).min(2.2), s.art);
        if s.menge > 0.04 {
            self.staub_nr += 1;
            if self.staub.len() >= STAUB {
                self.staub.remove(0);
            }
            self.staub.push(Staub { nr: self.staub_nr, ort, menge: s.menge, art: s.art, tempo });
        }
    }

    /// so much rubble (m³) about a place
    pub fn abladen(&mut self, x: f64, z: f64, menge: f32, r: f32, art: Schuttart) {
        let r = r as f64;
        let (x0, x1, z0, z1) = (ab(x - r), ab(x + r) + 1, ab(z - r), ab(z + r) + 1);
        let mut v: Vec<(i32, i32, f64)> = Vec::new();
        for k in z0..=z1 {
            for i in x0..=x1 {
                let q = ((i as f64 - x) * (i as f64 - x) + (k as f64 - z) * (k as f64 - z)) / (r * r);
                if q < 1.0 {
                    v.push((i, k, 1.0 - 0.8 * q));
                }
            }
        }
        if v.is_empty() {
            v.push((ab(x + 0.5), ab(z + 0.5), 1.0));
        }
        let summe: f64 = v.iter().map(|q| q.2).sum();
        for (i, k, g) in v {
            // (whole centimetres; what is left over goes with the next)
            self.rest += menge as f64 * 100.0 * g / summe;
            let cm = self.rest as i32;
            if cm != 0 {
                self.rest -= cm as f64;
                self.heben(i, k, cm, art);
            }
        }
    }

    /// rubble onto a place, or off it (cm)
    pub(super) fn heben(&mut self, i: i32, k: i32, cm: i32, art: Schuttart) {
        let z = self.auflage.zelle(i, k);
        let hoch = (z.hoch as i32 + cm).clamp(-3000, 3000);
        let dm = (hoch.div_euclid(10) - (z.hoch as i32).div_euclid(10)) + z.schutt as i32;
        // (what lies on top is what one sees)
        let art = if cm > 0 && (z.schutt == 0 || 3 * cm > z.hoch as i32) { art } else { z.art };
        self.auflage.setzen(i, k, Zelle { hoch: hoch as i16, schutt: dm.clamp(0, 255) as u8, art });
        if hoch > STEIL {
            self.rutscht.insert((k, i));
        }
    }

    /// a place got lower: what stands beside it and is too steep now comes after (a tank that dug itself into a heap stood before a wall of rubble for ever)
    pub(super) fn nachgeben(&mut self, i: i32, k: i32) {
        let hier = self.auflage.zelle(i, k).hoch as i32;
        for (a, b) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            let y = self.auflage.zelle(i + a, k + b);
            if y.schutt > 0 && y.hoch as i32 - hier > STEIL + 2 {
                self.rutscht.insert((k + b, i + a));
            }
        }
    }

    /// rubble slides: at most so many places
    pub(super) fn rutschen(&mut self, l: Land, felder: usize) {
        for _ in 0..felder {
            let Some((k, i)) = self.rutscht.pop_first() else { return };
            self.verlauf.felder += 1;
            let mut z = self.auflage.zelle(i, k);
            if z.schutt == 0 {
                continue;
            }
            let mut drin = None;
            let dreh = hash(i as u32, k as u32, 3) as usize;
            let vorher = z.hoch;
            for n in 0..4 {
                let (a, b) = [(1, 0), (0, 1), (-1, 0), (0, -1)][(n + dreh) % 4];
                let (a, b) = (i + a, k + b);
                let y = self.auflage.zelle(a, b);
                let u = z.hoch as i32 - y.hoch as i32;
                if u <= STEIL + 2 || self.haelt[1].contains(&(b, a)) {
                    continue;
                }
                // (through a wall only over the windows' sills)
                if (z.hoch as i32) < BRUESTUNG {
                    let hier = *drin.get_or_insert_with(|| haus_an(l, i as f64, k as f64, 0.0));
                    if hier != haus_an(l, a as f64, b as f64, 0.0) {
                        continue;
                    }
                }
                let cm = ((u - STEIL) / 3).max(1).min(10 * z.schutt as i32);
                self.heben(i, k, -cm, z.art);
                self.heben(a, b, cm, z.art);
                z = self.auflage.zelle(i, k);
            }
            if z.hoch < vorher {
                self.nachgeben(i, k);
            }
        }
    }

    /// no more craters than that are kept
    pub(super) fn kraters_kuerzen(&mut self, hoechstens: usize) {
        while self.kraters.len() > hoechstens {
            let n = self.kraters.iter().take(ALTE).enumerate().min_by(|a, b| a.1.r.total_cmp(&b.1.r).then(a.0.cmp(&b.0))).map_or(0, |k| k.0);
            self.kraters.remove(n);
        }
    }

    /// a burst on a bridge's deck, so high over it, no farther from its middle line than so much
    pub(crate) fn brueckenmal(&mut self, ort: Vec3, hoch: f64, breit: f64, ladung: f64, nr: u32) {
        let r = 0.42 * krater_mass(ladung).0 * (1.0 - 0.5 * hoch.max(0.0)).max(0.0);
        let r = r.min(2.4).min(breit);
        if r > 0.35 {
            self.kraters_kuerzen(KRATER - 1);
            self.kraters.push(Krater { nr, ort, r: r as f32, tief: 0.0, belag: Belag::Bruecke });
        }
    }

    /// a burst on the ground (`hoch` m over it) digs: its earth lies round it
    pub fn krater(&mut self, l: Land, ort: Vec3, ladung: f64, belag: Belag, hoch: f64, nr: u32) {
        let (r, t) = krater_mass(ladung);
        let (r, t) = match belag {
            Belag::Erde => (r, t),
            Belag::Decke => (0.85 * r, 0.8 * t),
            Belag::Beton => (0.75 * r, 0.6 * t),
            Belag::Bruecke => return,
        };
        let nah = (1.0 - (hoch - 0.3) / r).clamp(0.0, 1.0);
        if nah <= 0.0 {
            return;
        }
        // (a smaller one would fall between the places of a metre)
        let (r, t) = ((r * sqrt(nah)).max(1.5), t * nah);
        let wall = match belag {
            Belag::Erde => 0.30,
            _ => 0.16,
        };
        for k in ab(ort.z - 1.8 * r)..=ab(ort.z + 1.8 * r) + 1 {
            for i in ab(ort.x - 1.8 * r)..=ab(ort.x + 1.8 * r) + 1 {
                let (dx, dz) = (i as f64 - ort.x, k as f64 - ort.z);
                // (none is a circle)
                let zacke = 0.86 + 0.28 * landstrich::aufbau::rauschen(i as f32, k as f32, 2.6, nr) as f64;
                let q = sqrt(dx * dx + dz * dz) / (r * zacke);
                if q >= 1.7 || haus_an(l, i as f64, k as f64, 0.2).is_some() {
                    continue;
                }
                let z = self.auflage.zelle(i, k);
                let alt = z.hoch as f64 * 0.01;
                if q < 1.0 {
                    let p = t * krater_profil(r, q);
                    let neu = if alt >= 0.0 { alt - p } else { alt.min(-p) - 0.30 * p * (1.0 + alt / 3.5).max(0.0) }.max(-4.0);
                    // (what lay there is thrown out)
                    let schutt = if neu <= 0.0 { 0 } else { z.schutt.min((neu * 10.0) as u8) };
                    self.auflage.setzen(i, k, Zelle { hoch: (100.0 * neu) as i16, schutt, art: if schutt == 0 { Schuttart::Erde } else { z.art } });
                } else {
                    let f = (1.7 - q) / 0.7;
                    let dazu = wall * t * f * f;
                    if dazu >= 0.01 && alt < 1.5 {
                        self.auflage.setzen(i, k, Zelle { hoch: z.hoch + (100.0 * dazu) as i16, ..z });
                    }
                }
            }
        }
        // ---- the wall a metre thick that two holes leave between them does not stand
        let mut faellt: Vec<(i32, i32, i16)> = Vec::new();
        for k in ab(ort.z - 1.2 * r) - 1..=ab(ort.z + 1.2 * r) + 2 {
            for i in ab(ort.x - 1.2 * r) - 1..=ab(ort.x + 1.2 * r) + 2 {
                let z = self.auflage.zelle(i, k);
                let mitte = [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().map(|q| self.auflage.zelle(i + q.0, k + q.1).hoch as i32).sum::<i32>() / 4;
                if z.schutt == 0 && z.hoch as i32 > mitte + SPITZE && haus_an(l, i as f64, k as f64, 0.2).is_none() {
                    faellt.push((i, k, (mitte + SPITZE) as i16));
                }
            }
        }
        for (i, k, hoch) in faellt {
            let z = self.auflage.zelle(i, k);
            self.auflage.setzen(i, k, Zelle { hoch, ..z });
        }
        self.kraters_kuerzen(KRATER - 1);
        self.kraters.push(Krater { nr, ort: Vec3::new(ort.x, fest(l, ort.x, ort.z), ort.z), r: r as f32, tief: t as f32, belag });
    }
}

/// what the layer lies on: the ground wheels roll at, inside a building its floor
pub fn grund(l: Land, x: f64, z: f64) -> f64 {
    match haus_an(l, x, z, 0.0) {
        Some(h) => super::werk::hausgrund(l, h)[1],
        None => fest(l, x, z),
    }
}

fn ab(v: f64) -> i32 {
    let i = v as i32;
    if (i as f64) > v { i - 1 } else { i }
}
