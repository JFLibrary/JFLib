//! (Wave 5, part 2) The town's people and the tram the player drives (schicht.rs): a part of passanten.rs of its own.
//!
//! The timetable's tram takes people in at its side, wherever it is near them.  With the player at the controls they are looked at:
//! they get in through the two gates of the open side, one after the other, only while those stand open; they get off the same way at
//! another stop, all of them at the end of the line.  Where the car goes next somebody waits: people who are at home far from the
//! player's eyes come to the stop.  They are the town's own 450, nobody is made up.
//!
//! Without a shift (`Passanten::tore` None) nothing here does anything.

use alloc::vec::Vec;

use physics::Vec3;

use super::{bruch, takte, wuerfel, zwischen, Art, Haltung, Passant, Passanten, Tun, TUER_TAKTE};
use crate::wege::Zielart;

/// one person after the other through a gate (ticks)
const NACHEINANDER: u64 = 62;
/// up the two steps, through the gate and in (or out), and from where: so far beside the car's side nobody is in its way
const STEIGEN: u64 = 80;
pub const VOR_DEM_TOR: f64 = 0.85;
/// a stop belongs to the car that stands within this distance of the place where somebody waits (m)
const NAH: f64 = 15.0;

/// the player's tram for the people: made anew each tick (schicht.rs)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tore {
    /// before the two gates of the side that opens, on the ground
    pub tor: [Vec3; 2],
    /// from there into the car
    pub hinein: Vec3,
    /// the gates stand open; may people get in, must they get off
    pub offen: bool,
    pub herein: bool,
    pub alle_heraus: bool,
    /// nobody else goes through them before these ticks
    pub frei_ab: [u64; 2],
}

impl Tore {
    fn bei(&self, p: Vec3) -> usize {
        usize::from((self.tor[1] - p).length_sq() < (self.tor[0] - p).length_sq())
    }

    /// the stop's place p lies at this car's open side
    fn gilt(&self, p: Vec3) -> bool {
        let t = self.tor[self.bei(p)];
        (p - t).length_sq() < NAH * NAH && (p - t).dot(self.hinein) < 0.3
    }
}

impl Passanten {
    /// (instead of the timetable's: bahn_da) does the player's car stand there with its gates open
    pub(super) fn tor_da(&self, t: &Tore, ziel: u16) -> bool {
        let z = &self.netz.ziele[ziel as usize];
        t.offen && z.art == Zielart::Haltestelle && t.gilt(z.ort)
    }

    /// the gate for a stop's place
    pub(super) fn tor_bei(&self, t: &Tore, ziel: u16) -> Vec3 {
        t.tor[t.bei(self.netz.ziele[ziel as usize].ort)]
    }

    /// the ground between a stop's place and the gate of the car that stands there: the point of it next to p, how wide it is
    pub(super) fn vor_dem_wagen(&self, ziel: u16, p: Vec3) -> Option<(Vec3, f64)> {
        let t = self.tore.as_ref()?;
        let z = &self.netz.ziele[ziel as usize];
        if z.art != Zielart::Haltestelle || !t.gilt(z.ort) {
            return None;
        }
        let d = t.tor[t.bei(z.ort)] - z.ort;
        let q = d.x * d.x + d.z * d.z;
        let k = if q > 1e-9 { (((p.x - z.ort.x) * d.x + (p.z - z.ort.z) * d.z) / q).clamp(0.0, 1.0) } else { 0.0 };
        Some((Vec3::new(z.ort.x + d.x * k, z.ort.y, z.ort.z + d.z * k), 0.6))
    }

    /// how long somebody is in a door (the tram's gate takes longer than a house's door)
    pub(super) fn tuer_takte(&self, m: &Passant) -> u64 {
        if self.tore.is_some() && self.netz.ziele[m.ziel as usize].art == Zielart::Haltestelle { STEIGEN } else { TUER_TAKTE }
    }

    /// somebody wants to go through the gate now: true, and nobody else for a moment
    pub(super) fn durchs_tor(&mut self, ziel: u16, takt: u64) -> bool {
        let p = self.netz.ziele[ziel as usize].ort;
        let Some(t) = &mut self.tore else { return true };
        let k = t.bei(p);
        if takt < t.frei_ab[k] {
            return false;
        }
        t.frei_ab[k] = takt + NACHEINANDER;
        true
    }

    /// is somebody on the way from a stop to the car
    pub fn steigt_ein(&self) -> bool {
        self.leute.iter().any(|m| matches!(m.tun, Tun::Ein) || matches!(m.tun, Tun::Hinein { .. }) && self.netz.ziele[m.ziel as usize].art == Zielart::Haltestelle)
    }

    /// who sits in the tram: the person's number, how it looks
    pub fn im_wagen(&self) -> impl Iterator<Item = (u16, Art, u32)> + '_ {
        self.leute.iter().enumerate().filter(|(_, m)| m.faehrt && matches!(m.tun, Tun::Drin { .. })).map(|(i, m)| (i as u16, m.wer.art, m.wer.aussehen))
    }

    /// up to `n` people at a stop on the side towards `seite` (a direction from the rails): who waits there counts, the others come
    /// from home, where nobody sees them go
    pub fn warten_lassen(&mut self, halt: &str, gleis: Vec3, seite: Vec3, n: usize, zufall: &mut u64) {
        let plaetze: Vec<u16> = self.nach_art[Zielart::Haltestelle.nummer() as usize].iter().copied().filter(|&z| {
            let x = &self.netz.ziele[z as usize];
            self.netz.name(x) == halt && (x.ort - gleis).dot(seite) > 0.0
        }).collect();
        let mut frei: Vec<u16> = plaetze.iter().copied().filter(|&z| self.frei_bei(z).is_some()).collect();
        let da = plaetze.len() - frei.len();
        for _ in da..n.min(plaetze.len()) {
            if frei.is_empty() {
                return;
            }
            let ziel = frei.swap_remove(wuerfel(zufall) as usize % frei.len());
            // (whoever is in a house and far from here; from a number on that the dice say)
            let ab = wuerfel(zufall) as usize % self.leute.len().max(1);
            let nn = self.leute.len();
            let Some(i) = (0..nn).map(|k| (ab + k) % nn).find(|&i| {
                let m = &self.leute[i];
                !m.nah && !m.faehrt && matches!(m.tun, Tun::Drin { .. }) && self.netz.ziele[m.ziel as usize].art.tuer() && !matches!(m.wer.art, Art::Junge | Art::Maedchen)
            }) else { return };
            let Some(platz) = self.frei_bei(ziel) else { return };
            self.belegt[ziel as usize] |= 1 << platz;
            let z = self.netz.ziele[ziel as usize];
            let takt = self.takt;
            let m: &mut Passant = &mut self.leute[i];
            (m.ziel, m.platz, m.her, m.fest, m.wartet) = (ziel, platz, m.ziel, 0, 0);
            (m.ort, m.gier, m.s, m.v) = (z.ort, z.gier, z.s, [0.0; 2]);
            m.route.clear();
            (m.k, m.punkt) = (0, 0);
            m.seit = takt;
            m.tun = Tun::Steht { haltung: Haltung::Wartet, bis: takt + takte(zwischen(&mut m.zufall, 260.0, 340.0)) };
            let _ = bruch(&mut m.zufall);
        }
    }
}

