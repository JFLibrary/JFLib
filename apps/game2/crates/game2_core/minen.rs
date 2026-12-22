// minen -- (Munster, military round 3) practice mines: they lie on the clearing lane only (raeumbahn.rs), some open, some half in the ground
//
//   Mine       one of them: where, how it lies, whether it is still there
//   Raeumen    (raeumschnur.rs) lays them anew, takes away those a line clears, moves those a blade pushes
//   Gefecht    a vehicle's track or wheel on one: it goes off, the track tears or the tyre is flat, by the rules there are for that
//
// A mine is a point with a radius, no body: 192 of them cost nothing where nobody drives.  Who walks sets none off.

use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::sqrt;
use physics::{Simulation, Vec3};

use crate::bauart::Antrieb;
use crate::gefecht::{Gefecht, Was};
use crate::munster::Karte;
use crate::raeumschnur::Raeumen;
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::waffen::{Munition, Waffe, GRANATE_40};

/// a mine's radius (its model's: content/geraet/pioniergeraet.jfs)
pub const MINE_R: f64 = 0.158;
/// what one does: a crater, a track or a tyre, a little to the vehicle
pub const UEBUNGSMINE: Waffe = Waffe { name: "Übungsmine", munition: Munition::Spreng, kaliber: 100.0, durchschlag: 10.0, wirkung: 0.45, spreng: 2.2, ladung: 1.0, scharf: 0.0, ..GRANATE_40 };
/// a blade carries a mine this far before its edge (m); to the side it goes so fast for the blade's own speed
const VOR_DEM_SCHILD: f64 = 0.45;
const ZUR_SEITE: f64 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mine {
    /// the ground under its middle
    pub ort: Vec3,
    pub gier: f64,
    /// how deep it is in the ground (m), how far it leans (radians: a blade has moved it)
    pub tief: f64,
    pub neigt: f64,
    /// 0 it lies there
    pub weg: bool,
    /// its height is to be taken from the ground as it is now
    pub(crate) sucht: bool,
}

impl Mine {
    pub fn neu(x: f64, z: f64, gier: f64, tief: f64) -> Mine {
        Mine { ort: Vec3::new(x, 0.0, z), gier, tief, neigt: 0.0, weg: false, sucht: true }
    }
}

impl Raeumen {
    pub fn neu(minen: Vec<Mine>) -> Raeumen {
        let minen = Arc::new(minen);
        let mut r = Raeumen::default();
        r.anfang = minen;
        r.legen();
        r
    }

    /// every mine at its place again, no line anywhere
    pub fn legen(&mut self) {
        self.minen = self.anfang.clone();
        self.leinen.clear();
        self.stand += 1;
        self.ausgeloest = 0;
        self.feld = self.minen.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |f, m| [f[0].min(m.ort.x), f[1].min(m.ort.z), f[2].max(m.ort.x), f[3].max(m.ort.z)]);
    }

    /// how many lie in a box [x0, z0, x1, z1] (m)
    pub fn zahl(&self, [x0, z0, x1, z1]: [f64; 4]) -> usize {
        self.minen.iter().filter(|m| !m.weg && m.ort.x > x0 && m.ort.x < x1 && m.ort.z > z0 && m.ort.z < z1).count()
    }

    /// something may be near a mine there
    fn nah(&self, p: Vec3, r: f64) -> bool {
        p.x > self.feld[0] - r && p.x < self.feld[2] + r && p.z > self.feld[1] - r && p.z < self.feld[3] + r
    }

    /// what lies in a rectangle round a place (so far along `hin`, so far across) is gone -> how many
    pub(crate) fn wegraeumen(&mut self, ort: Vec3, hin: Vec3, lang: f64, quer: f64) -> u32 {
        if !self.nah(ort, lang + quer) {
            return 0;
        }
        let mut n = 0;
        for k in 0..self.minen.len() {
            let m = &self.minen[k];
            let d = m.ort - ort;
            if m.weg || (d.x * hin.x + d.z * hin.z).abs() > lang || (d.x * hin.z - d.z * hin.x).abs() > quer {
                continue;
            }
            Arc::make_mut(&mut self.minen)[k].weg = true;
            n += 1;
        }
        self.stand += u32::from(n > 0);
        n
    }

    /// a blade in the ground: its edge's middle, the way across it, half its width, the way it goes, how fast (m/s) -> how many it has before it
    pub(crate) fn schieben(&mut self, kante: Vec3, quer: [f64; 2], halb: f64, hin: [f64; 2], tempo: f64) -> u32 {
        if !self.nah(kante, halb + 1.0) {
            return 0;
        }
        let aus = halb + 0.40;
        let mut n = 0;
        for k in 0..self.minen.len() {
            let m = &self.minen[k];
            let (x, z) = (m.ort.x - kante.x, m.ort.z - kante.z);
            let (a, b) = (x * quer[0] + z * quer[1], x * hin[0] + z * hin[1]);
            if m.weg || a.abs() >= aus || !(-0.9..VOR_DEM_SCHILD).contains(&b) {
                continue;
            }
            // (along the blade outwards, before it as fast as it goes)
            let a = a + if a < 0.0 { -1.0 } else { 1.0 } * ZUR_SEITE * tempo * DT;
            let m = &mut Arc::make_mut(&mut self.minen)[k];
            m.ort.x = kante.x + quer[0] * a + hin[0] * VOR_DEM_SCHILD;
            m.ort.z = kante.z + quer[1] * a + hin[1] * VOR_DEM_SCHILD;
            (m.tief, m.sucht) = (0.0, true);
            m.neigt = 0.12 + 0.30 * crate::munster::wurf(k as i64, 7, 0x6D69);
            m.gier += tempo * DT;
            let o = m.ort;
            self.feld = [self.feld[0].min(o.x), self.feld[1].min(o.z), self.feld[2].max(o.x), self.feld[3].max(o.z)];
            n += 1;
        }
        self.stand += u32::from(n > 0);
        n
    }

    /// those that were laid or moved, onto the ground as it is now
    pub(crate) fn aufsetzen(&mut self, k: &Karte) {
        if !self.minen.iter().any(|m| m.sucht) {
            return;
        }
        for m in Arc::make_mut(&mut self.minen).iter_mut().filter(|m| m.sucht) {
            m.ort.y = k.hoehe(m.ort.x, m.ort.z);
            m.sucht = false;
        }
        self.stand += 1;
    }

    /// the ground changed round a place: what lies there lies on it again
    pub(crate) fn boden_neu(&mut self, ort: Vec3, r: f64) {
        if !self.nah(ort, r) {
            return;
        }
        for k in 0..self.minen.len() {
            let d = self.minen[k].ort - ort;
            if !self.minen[k].weg && d.x * d.x + d.z * d.z < r * r {
                Arc::make_mut(&mut self.minen)[k].sucht = true;
            }
        }
    }
}

/// which track or which wheel of a vehicle is on a mine at a place of its frame: a track's side, a wheel's number (left and right by turns)
pub fn steht_auf(b: &crate::bauart::Bauart, q: Vec3) -> Option<usize> {
    if q.y.abs() > 0.45 {
        return None;
    }
    let breit = 0.5 * b.breite + 0.6 * MINE_R;
    if b.antrieb == Antrieb::Kette {
        let (v, h) = (b.achsen.first().copied()?, b.achsen.last().copied()?);
        (0..2).find(|&s| (q.x - if s == 0 { b.spur } else { -b.spur }).abs() < breit && q.z < v.max(h) + 0.3 && q.z > v.min(h) - 0.3)
    } else {
        let lang = 0.18 + MINE_R;
        (0..b.achsen.len().min(b.spur_je.len())).flat_map(|a| [(2 * a, a, 1.0), (2 * a + 1, a, -1.0)]).find(|&(_, a, s)| (q.z - b.achsen[a]).abs() < lang && (q.x - s * b.spur_je[a]).abs() < breit).map(|x| x.0)
    }
}

impl Gefecht {
    /// who drives onto a mine
    pub(crate) fn minen_tick(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        for i in 0..self.panzer.len() {
            let p = &self.panzer[i];
            if p.zerstoert() || p.fracht.is_some() || p.flug.as_ref().is_some_and(|f| f.luft) {
                continue;
            }
            let l = p.lage(sim);
            let r = p.bau.halb.x + p.bau.halb.z;
            if !self.raeumen.nah(l.pos, r) {
                continue;
            }
            let auf = self.raeumen.minen.iter().enumerate().filter(|(_, m)| !m.weg && (m.ort.x - l.pos.x).abs() < r && (m.ort.z - l.pos.z).abs() < r).find_map(|(k, m)| steht_auf(&p.bau, l.inverse_transform_point(m.ort)).map(|s| (k, s)));
            let Some((k, s)) = auf else { continue };
            let ort = self.raeumen.minen[k].ort;
            Arc::make_mut(&mut self.raeumen.minen)[k].weg = true;
            self.raeumen.stand += 1;
            self.raeumen.ausgeloest += 1;
            let an = self.an;
            self.sprengen(sim, ort + Vec3::new(0.0, 0.05, 0.0), &UEBUNGSMINE, i, None, 0x4D00_0000 + k as u32, laute);
            self.an = an;
            let p = &mut self.panzer[i];
            let kette = p.bau.antrieb == Antrieb::Kette;
            if kette {
                if p.schaden.kette[s] == 0.0 {
                    p.schaden.kette[s] = DT;
                    self.melden(Was::KetteRiss(s as u8), ort, Vec3::Y, Vec3::Y, Some(i));
                    laute.push(Laut { art: LautArt::KetteRiss, ort });
                }
            } else {
                p.schaden.reifen |= 1 << s;
            }
            if i == self.mein {
                self.ansage = Some(if kette { "Eine Übungsmine: Die Kette ist gerissen." } else { "Eine Übungsmine: Ein Reifen ist platt." });
            }
        }
    }
}

/// a mine's distance from a line over the ground (the tests' and the map's)
pub fn abstand(m: &Mine, von: Vec3, bis: Vec3) -> f64 {
    let (dx, dz) = (bis.x - von.x, bis.z - von.z);
    let t = (((m.ort.x - von.x) * dx + (m.ort.z - von.z) * dz) / (dx * dx + dz * dz).max(1e-9)).clamp(0.0, 1.0);
    let (x, z) = (m.ort.x - von.x - dx * t, m.ort.z - von.z - dz * t);
    sqrt(x * x + z * z)
}
