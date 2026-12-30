// betreten -- (the region) buildings one goes into: whose rooms are there just now, the leaves of their doors
//
//   Gast        who could go into one: somebody on foot, a vehicle (land_spiel.rs says each tick who is where)
//   Betreten    the hollow buildings: their rooms are bodies (land_boden/hohl.rs) from when somebody comes near until some seconds after he left
//   Blatt       a door's or a gate's leaf.  Shut it is a body; as soon as it moves it is none, so it never pushes anybody and never stands in the way.  A
//               door swings, a gate goes up (the picture: bild_land/haeuser/tueren.rs)
//   kann        has a building rooms at all
//
// Everything counts ticks.  Nothing of this is kept with a game: whoever stands in a building makes it hollow again.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use landstrich::aufbau::raeume::{zweck, Zweck};
use landstrich::typen::{merkmal, Hausart};
use physics::math::sqrt;
use physics::{BodyId, Filter, Iso, RigidBody, Shape, Simulation, Vec3};

use crate::flugplatz::Land;
use crate::spiel::{DT, REICHWEITE, TAKTE, TUER_ZEIT};
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_BRUEST, EBENE_LEUTE, EBENE_TUER, EBENE_WELT};
use crate::zerstoerung::werk::{bricht, Werk};
use crate::zerstoerung::HausNr;

/// somebody on foot so near to its walls makes a building hollow (m); a vehicle that gets to its gates in so long (s)
pub const NAH: f64 = 9.0;
pub const VORAUS: f64 = 1.5;
/// a vehicle faster than this goes into none (m/s); at this pace and nearer than that before its nose a gate goes up for it
pub const SCHNELL: f64 = 14.0;
const SCHRITT: [f64; 2] = [5.0, 8.0];
/// so near he is as good as in it: all of it at once
pub const GLEICH: f64 = 0.8;
/// it stays so for so long afterwards (ticks); who is near is asked every so many ticks
pub const BLEIBT: u64 = 6 * TAKTE as u64;
pub const FRAGT: u64 = 6;
/// so many at a time
const VIELE: usize = 40;
/// how far a door, a gate opens (rad: the picture lifts a gate by its share of a quarter turn), how much longer a gate takes
const AUF: [f32; 2] = [1.53, core::f32::consts::FRAC_PI_2];
const TORZEIT: f32 = 2.4;
/// a leaf's thickness (m)
const DICK: f64 = 0.06;
/// one looks at a door: the cosine between the view and the way to it
const BLICK: f64 = 0.85;

/// who could go into a building: where, how fast, half his breadth and his length
#[derive(Clone, Copy, Debug)]
pub struct Gast {
    pub ort: Vec3,
    pub v: Vec3,
    pub halb: [f64; 2],
    pub zu_fuss: bool,
}

#[derive(Clone, Debug)]
pub struct Blatt {
    /// which one (landstrich::aufbau::Aufbau::tueren), the first leaf of its door
    pub nr: u16,
    pub gruppe: u16,
    pub tor: bool,
    /// its tiles
    pub kacheln: Vec<u32>,
    /// where it is when it is shut, half its size
    pub lage: Iso,
    pub halb: Vec3,
    pub offen: bool,
    pub winkel: f32,
    pub kaputt: bool,
    pub koerper: Option<BodyId>,
}

#[derive(Clone, Debug)]
pub struct Hohl {
    pub bis: u64,
    /// somebody on foot was near until then
    pub fuss: u64,
    pub blaetter: Vec<Blatt>,
    /// what stands in its rooms (the rules take it apart without that: Werk::leer)
    pub moebel: Vec<landstrich::aufbau::Moebel>,
    /// its rooms are bodies
    pub fertig: bool,
    /// zerstoerung::Schaden::lauf its bodies were made for
    pub lauf: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Betreten {
    pub(crate) hohl: BTreeMap<HausNr, Hohl>,
    /// (each tick anew) who is where
    pub gaeste: Vec<Gast>,
    /// ask in the next tick, whichever it is
    pub eilt: bool,
    pub(crate) voll: BTreeSet<HausNr>,
    /// doors that began to move (land_spiel.rs takes them)
    pub(crate) laute: Vec<Laut>,
}

impl Betreten {
    pub fn ist(&self, nr: HausNr) -> bool {
        self.hohl.contains_key(&nr)
    }

    pub fn zahl(&self) -> usize {
        self.hohl.len()
    }

    pub(crate) fn alle(&self) -> Vec<HausNr> {
        self.hohl.keys().copied().collect()
    }

    /// somebody is near
    pub(crate) fn hier(&mut self, nr: HausNr, t: u64) {
        if let Some(h) = self.hohl.get_mut(&nr) {
            h.bis = t + BLEIBT;
        }
    }

    /// (checks) a hollow one's leaves
    pub fn blaetter(&self, nr: HausNr) -> &[Blatt] {
        self.hohl.get(&nr).map_or(&[], |h| &h.blaetter)
    }

    /// one nobody was near for a while
    pub(crate) fn verlassen(&self, t: u64) -> Option<HausNr> {
        self.hohl.iter().filter(|h| h.1.bis < t).min_by_key(|h| (h.1.bis, *h.0)).map(|h| *h.0)
    }

    /// it has no rooms
    pub(crate) fn merke_voll(&mut self, nr: HausNr) {
        if self.voll.len() > 4_000 {
            self.voll.clear();
        }
        self.voll.insert(nr);
    }

    pub(crate) fn voll(&self, nr: HausNr) -> bool {
        self.voll.contains(&nr)
    }

    pub(crate) fn platz(&self) -> bool {
        self.hohl.len() < VIELE
    }
}

/// a building of a kind that has rooms: no ruin, no shell, nothing that is solid through and through, no stand, no car park
pub fn kann(land: Land, nr: HausNr) -> bool {
    let b = &land.0.orte[nr.0 as usize].bestand;
    let (art, teile) = { let h = &b.haeuser[nr.1 as usize]; (h.art, b.teile(h)) };
    art != Hausart::Ruine && !teile.iter().any(|t| landstrich::rohbau::Stand::von(art, t).is_some()) && bricht(land, nr) && !matches!(zweck(art), Zweck::Voll) && !matches!(art, Hausart::Kran | Hausart::Stadion | Hausart::Parkhaus | Hausart::Bahnsteigdach)
}

/// one a vehicle gets into
pub fn hat_tor(land: Land, nr: HausNr) -> bool {
    let b = &land.0.orte[nr.0 as usize].bestand;
    b.teile(&b.haeuser[nr.1 as usize]).iter().any(|t| t.hat(merkmal::TORE))
}

impl Blatt {
    /// a building's leaves, all shut
    pub fn alle(w: &Werk) -> Vec<Blatt> {
        let mut v: Vec<Blatt> = Vec::with_capacity(w.a.tueren.len());
        let mut letzte: Option<(u16, u16, u16)> = None;
        for (n, t) in w.a.tueren.iter().enumerate() {
            let s = &w.a.tafeln[t.tafel as usize];
            let (lx, ly) = (w.a.linien_x(s), w.a.linien_y(s));
            let (x, y) = ([lx[t.i.0 as usize], lx[t.i.1 as usize]], [ly[t.j.0 as usize], ly[t.j.1 as usize]]);
            // (two beside each other are one door)
            let gruppe = match letzte { Some((g, tafel, bis)) if tafel == t.tafel && bis == t.i.0 && t.am_ende => g, _ => n as u16 };
            letzte = Some((gruppe, t.tafel, t.i.1));
            let v3 = |p: [f32; 3]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
            let (u, auf) = (v3(s.u), v3(s.v));
            let mitte = s.ort(0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]), 0.5 * (s.dick[0] + s.dick[1]));
            v.push(Blatt {
                nr: n as u16,
                gruppe,
                tor: t.tor,
                kacheln: (t.j.0..t.j.1).flat_map(|j| (t.i.0..t.i.1).map(move |i| s.nr(i as usize, j as usize) as u32)).collect(),
                lage: Iso::new(w.hinaus(mitte), crate::land_boden::drehung([u, auf, u.cross(auf)])),
                halb: Vec3::new(0.5 * (x[1] - x[0]) as f64, 0.5 * (y[1] - y[0]) as f64, 0.5 * DICK),
                offen: false,
                winkel: 0.0,
                kaputt: false,
                koerper: None,
            });
        }
        v
    }

    /// it is to move now: what one hears of it
    pub(crate) fn laut(&self) -> Laut {
        Laut { art: LautArt::Haustuer { auf: self.offen, tor: self.tor }, ort: self.lage.pos }
    }

    fn soll(&self) -> f32 {
        if self.offen { AUF[usize::from(self.tor)] } else { 0.0 }
    }

    pub fn ruht(&self) -> bool {
        self.winkel == self.soll()
    }

    /// a tick towards where it is to be
    pub(crate) fn schwingen(&mut self) {
        let soll = self.soll();
        let je = AUF[usize::from(self.tor)] * DT as f32 / if self.tor { TORZEIT } else { TUER_ZEIT as f32 };
        self.winkel = if self.winkel < soll { (self.winkel + je).min(soll) } else { (self.winkel - je).max(soll) };
    }

    /// its body there or gone
    pub(crate) fn stellen(&mut self, sim: &mut Simulation) {
        let zu = self.winkel <= 0.0 && !self.kaputt;
        match self.koerper {
            None if zu => self.koerper = sim.add(RigidBody::fixed(Shape::cuboid(self.halb), self.lage).with_layers(EBENE_WELT | EBENE_TUER, u32::MAX)).ok(),
            Some(k) if !zu => {
                sim.remove(k);
                self.koerper = None;
            }
            _ => {}
        }
    }

    /// is somebody, a vehicle, a load where it shuts
    pub(crate) fn steht_jemand(&self, sim: &Simulation, gaeste: &[Gast]) -> bool {
        let fuss = gaeste.iter().filter(|g| g.zu_fuss).any(|g| {
            let p = self.lage.inverse_transform_point(g.ort + Vec3::new(0.0, 0.9, 0.0));
            p.x.abs() < self.halb.x + 0.3 && p.y.abs() < self.halb.y + 0.9 && p.z.abs() < self.halb.z + 0.32
        });
        let mut v = Vec::new();
        fuss || {
            sim.world().overlap(&Shape::cuboid(self.halb + Vec3::new(-0.02, -0.05, 0.05)), &self.lage, &Filter::mask(!(EBENE_WELT | EBENE_TUER | EBENE_BRUEST | EBENE_LEUTE)), &mut v);
            !v.is_empty()
        }
    }

    /// does a vehicle come to it slowly
    pub(crate) fn kommt(&self, g: &Gast) -> bool {
        let tempo = sqrt(g.v.x * g.v.x + g.v.z * g.v.z);
        if !(0.3..SCHRITT[0]).contains(&tempo) {
            return false;
        }
        let (p, v) = (self.lage.inverse_transform_point(g.ort), self.lage.rot.conjugate().rotate(g.v));
        // (where its middle goes through the gate's plane)
        if p.z * v.z >= 0.0 || p.z.abs() - g.halb[1] > SCHRITT[1] {
            return false;
        }
        (p.x - v.x * p.z / v.z).abs() < self.halb.x + 1.0
    }

    /// does somebody look at it from near by: less is better, and where
    pub fn im_blick(&self, kopf: Vec3, blick: Vec3) -> Option<(f64, Vec3)> {
        if self.kaputt {
            return None;
        }
        let (p, d) = (self.lage.inverse_transform_point(kopf), self.lage.rot.conjugate().rotate(blick));
        let nah = Vec3::new(p.x.clamp(-self.halb.x, self.halb.x), p.y.clamp(-self.halb.y, self.halb.y), 0.0);
        let weit = (p - nah).length();
        if weit > REICHWEITE {
            return None;
        }
        // (where he looks through its plane, or its nearest place)
        let z = if d.z * p.z < -1e-6 { let k = -p.z / d.z; Vec3::new((p.x + d.x * k).clamp(-self.halb.x, self.halb.x), (p.y + d.y * k).clamp(-self.halb.y, self.halb.y), 0.0) } else { nah } - p;
        let l = z.length();
        let c = if l < 0.3 { 1.0 } else { z.dot(d) / l };
        (c > BLICK).then(|| (1.0 - c + 0.02 * weit, self.lage.transform_point(p + z)))
    }
}
