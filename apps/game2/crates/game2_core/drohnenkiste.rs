// drohnenkiste -- (Munster) a small drone in its box: one box is one whole drone with all that belongs to it.  The soldier lifts it with both
// hands, carries it, puts it down anywhere (a box of the same kind on another stands in its hollows), loads it onto a lorry or a pickup, sets
// the drone up on the ground and packs it again.
//
//   ARTEN      the eight kinds, in the order of content/geraet/drohnenkiste_masse.jfs; their boxes are loads like the others (ladung.rs SORTEN
//              from ERSTE on: they fall, stack, are lashed in a plane's hold)
//   Drohnen    what the player carries, the outline of a place before it is set up, the places that are set up, the shelf and what it has left
//   Platz      one that is set up: the stand with its drone, the open box beside it
//   Ladeflaeche  a vehicle's bed or hold for boxes: they go into the next free room there, lashed at once
//   (they fly: drohnenflug.rs; the box of one that did not come back is empty and is changed for a full one at the shelf)
//   impl Spiel  kisten_einrichten, kisten_tick (before the figure walks: its keys), kisten_folgen (after the physics' step)
//
// The hands are full: no weapon, no running, no jumping, no lying down.  The left button shows the outline of the place before the soldier, the
// wheel turns it, the button again sets it up where the ground is firm, level and free; E puts the box down or loads it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::interact::Usable;
use game::{Entity, Pose};
use physics::math::{clamp, sincos, sqrt};
use physics::{BodyId, Filter, Iso, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::daten::{Daten, Wert};
use crate::gefecht::Gefecht;
use crate::haltung::Haltung;
use crate::ladung::{Halt, SORTEN};
use crate::spiel::{Eingabe, Modus, Spiel, DT};
use crate::welt::{EBENE_LEUTE, EBENE_WELT};

/// where the shelf stands, its front to the yard (munster.rs `kistenregal`)
pub const REGAL: [f64; 2] = [-86.5, 707.0];
/// the first of these boxes among ladung.rs' kinds
pub const ERSTE: usize = 9;
/// so many more of each kind come out of the shelf once its own is away
pub const VORRAT: u32 = 3;
/// setting one up and packing it takes so long (s)
pub const AUFBAU: f64 = 2.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drohnenart {
    /// its name in drohnenkiste_masse.jfs, the drone's own script
    pub art: &'static str,
    pub name: &'static str,
    /// the hint at its box
    pub heben: &'static str,
    /// what stands there once it is set up (munster.rs' and masse.jfs' name; the model munster_BAU)
    pub bau: &'static str,
    /// the middle of a handle: how far to the side, how high over the bottom
    pub griff: [f64; 2],
}

const fn art(art: &'static str, name: &'static str, heben: &'static str, bau: &'static str, griff: [f64; 2]) -> Drohnenart {
    Drohnenart { art, name, heben, bau, griff }
}

pub const ARTEN: [Drohnenart; 8] = [
    art("mavic_3", "Mavic 3", "Mavic 3 aufheben", "drohne_mavic", [0.2395, 0.090]),
    art("fpv_drohne", "FPV-Drohne", "FPV-Drohne aufheben", "drohne_fpv", [0.2645, 0.125]),
    art("desert_hawk_iii", "Desert Hawk III", "Desert Hawk III aufheben", "drohne_desert_hawk", [0.4645, 0.160]),
    art("leleka_100", "Leleka-100", "Leleka-100 aufheben", "drohne_leleka", [0.5395, 0.170]),
    art("rq_20_puma", "RQ-20 Puma", "RQ-20 Puma aufheben", "drohne_puma", [0.5895, 0.185]),
    art("lancet_3", "Lancet-3", "Lancet-3 aufheben", "drohne_lancet", [0.6395, 0.200]),
    art("orlan_10", "Orlan-10", "Orlan-10 aufheben", "drohne", [0.6395, 0.235]),
    art("spy_ranger_330", "Spy'Ranger 330", "Spy'Ranger 330 aufheben", "drohne_spy_ranger", [0.6395, 0.215]),
];

/// which drone is in a load of this kind
pub fn drohne_in(sorte: usize) -> Option<usize> {
    sorte.checked_sub(ERSTE).filter(|&a| a < ARTEN.len())
}

/// the shelf's places in its own frame: which drone, the middle of the box' bottom, its yaw (content/munster/kistenregal_masse.jfs)
pub fn regalplaetze() -> Result<Vec<(usize, Vec3, f64)>, String> {
    let d = Daten::lesen(include_str!("../../content/munster/kistenregal_masse.jfs")).map_err(|e| format!("kistenregal_masse.jfs: {e}"))?;
    let l = d.get("PLAETZE").and_then(|v| v.liste()).ok_or("kistenregal_masse.jfs: PLAETZE fehlt")?;
    l.iter().map(|p| {
        let art = p.get("art").and_then(Wert::text).and_then(|n| ARTEN.iter().position(|a| a.art == n)).ok_or("kistenregal_masse.jfs: art")?;
        let ort = p.get("ort").and_then(|v| v.zahlen::<3>()).ok_or("kistenregal_masse.jfs: ort")?;
        Ok((art, Vec3::new(ort[0], ort[1], ort[2]), p.get("gier").and_then(Wert::zahl).unwrap_or(0.0).to_radians()))
    }).collect()
}

/// a bed or a hold that takes boxes (LADEFLAECHE of a vehicle's data, its frame): the floor, from the tail to the front, half its width, how high
/// boxes may stand on it, the joints of its tail gate (two for a pair of doors)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladeflaeche {
    pub boden: f64,
    pub von: f64,
    pub bis: f64,
    pub halb: f64,
    pub hoch: f64,
    pub tore: [Option<usize>; 2],
}

impl Ladeflaeche {
    /// [floor, from, to, half the width], or the same by name with its height and its gate
    pub fn lesen(w: &Wert, gelenk: impl Fn(&str) -> Option<usize>) -> Result<Ladeflaeche, String> {
        if let Some([boden, von, bis, halb]) = w.zahlen::<4>() {
            return Ok(Ladeflaeche { boden, von, bis, halb, hoch: 1.2, tore: [None; 2] });
        }
        let z = |n: &str| w.get(n).and_then(Wert::zahl).ok_or_else(|| format!("LADEFLAECHE: {n} fehlt"));
        // ("hecktuer r" has a second wing: "hecktuer l")
        let tore = match w.get("tor").and_then(Wert::text) {
            Some(n) => {
                let zweiter = n.strip_suffix(" r").map(|a| format!("{a} l")).or_else(|| n.strip_suffix(" l").map(|a| format!("{a} r")));
                [Some(gelenk(n).ok_or_else(|| format!("LADEFLAECHE: kein Gelenk „{n}“"))?), zweiter.and_then(|n| gelenk(&n))]
            }
            None => [None; 2],
        };
        Ok(Ladeflaeche { boden: z("boden")?, von: z("von")?, bis: z("bis")?, halb: z("halb")?, hoch: z("hoch")?, tore })
    }

    /// the next free room for a box half as large as `h` among those that lie there (their middles and halves, in the vehicle's frame): its
    /// middle, whether it lies along the vehicle.  As far to the front as it goes, across before along, on the floor before on another
    pub fn frei(&self, h: Vec3, da: &[(Vec3, Vec3)]) -> Option<(Vec3, bool)> {
        const LUFT: f64 = 0.012;
        const RASTER: f64 = 0.05;
        let mut hoehen: Vec<f64> = core::iter::once(self.boden).chain(da.iter().map(|(m, q)| m.y + q.y)).collect();
        hoehen.sort_by(f64::total_cmp);
        hoehen.dedup_by(|a, b| (*a - *b).abs() < 0.004);
        for y in hoehen {
            if y + 2.0 * h.y > self.boden + self.hoch.max(2.0 * h.y) {
                break;
            }
            let mut best: Option<(f64, Vec3, bool)> = None;
            for laengs in [false, true] {
                let q = if laengs { Vec3::new(h.z, h.y, h.x) } else { h };
                let (rand_x, rand_z) = (self.halb - q.x, 0.5 * (self.bis - self.von) - q.z);
                if rand_x < 0.0 || rand_z < 0.0 {
                    continue;
                }
                let (nx, nz) = ((2.0 * rand_x / RASTER) as usize, (2.0 * rand_z / RASTER) as usize);
                for k in 0..=nz {
                    let z = self.bis - q.z - k as f64 * RASTER;
                    // (nothing farther to the back is better than what there is)
                    if best.is_some_and(|b| b.0 >= z + q.z) {
                        break;
                    }
                    let x = (0..=nx).map(|i| -rand_x + i as f64 * RASTER).find(|&x| {
                        let m = Vec3::new(x, y + h.y, z);
                        let frei = da.iter().all(|(o, p)| {
                            (m.x - o.x).abs() >= q.x + p.x + LUFT || (m.z - o.z).abs() >= q.z + p.z + LUFT || (m.y - o.y).abs() >= q.y + p.y - 0.004
                        });
                        // (on others only where they carry nearly all of it)
                        let traegt = || da.iter().filter(|(o, p)| (o.y + p.y - y).abs() < 0.004).map(|(o, p)| {
                            let a = |m: f64, h: f64, o: f64, p: f64| ((m + h).min(o + p) - (m - h).max(o - p)).max(0.0);
                            a(m.x, q.x, o.x, p.x) * a(m.z, q.z, o.z, p.z)
                        }).sum::<f64>() > 0.86 * 4.0 * q.x * q.z;
                        frei && (y <= self.boden + 0.004 || traegt())
                    });
                    if let Some(x) = x {
                        best = Some((z + q.z, Vec3::new(x, y + h.y, z), laengs));
                        break;
                    }
                }
            }
            if let Some((_, m, laengs)) = best {
                return Some((m, laengs));
            }
        }
        None
    }
}

/// the place before it is set up: the stand's frame, the corners of what it covers on the ground, why it does not go there
#[derive(Clone, Debug, PartialEq)]
pub struct Vorschau {
    pub lage: Iso,
    pub ecken: [Vec3; 4],
    pub warum: Option<&'static str>,
}

/// a drone that is set up
#[derive(Debug)]
pub struct Platz {
    pub art: usize,
    /// its box among the loads (ladung.rs `stuecke`)
    pub kiste: usize,
    /// the stand's frame: on the ground, the drone's nose along z; the open box: the middle of its bottom
    pub lage: Iso,
    pub offen: Iso,
    koerper: Vec<BodyId>,
    ding: Entity,
}

/// what the hands do for a while
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arbeit {
    Aufstellen,
    Einpacken(usize),
    /// a drone (its number) onto its stand again: one that came down beside it, a new one on the airfield
    Auflegen(u32),
}

#[derive(Debug)]
struct Regalplatz {
    art: usize,
    ort: Vec3,
    gier: f64,
    vorrat: u32,
    ding: Entity,
}

#[derive(Debug, Default)]
pub struct Drohnen {
    /// the box in the player's hands (a number in ladung.rs `stuecke`)
    pub traegt: Option<usize>,
    /// the weapon that comes back into the hands afterwards
    zurueck: Option<u8>,
    /// the outline is shown; how far the wheel turned it
    zeigt: bool,
    pub dreh: f64,
    pub vorschau: Option<Vorschau>,
    /// setting up or packing: what, how long still (s)
    pub arbeit: Option<(Arbeit, f64)>,
    pub plaetze: Vec<Platz>,
    kisten: Vec<(usize, Entity)>,
    regal: Vec<Regalplatz>,
    /// where his arms hold each kind (soldat.rs)
    halten: Vec<crate::soldat::Kistenort>,
    /// the tails of the vehicles that take boxes
    hecks: Vec<(usize, Entity)>,
    /// (drohnenflug.rs) what the drones' own data say; every drone with its stand; whose hand control the player holds; the last number given
    pub modelle: Vec<crate::drohnenflug::Modell>,
    pub geraete: Vec<crate::drohnenflug::Geraet>,
    pub steuert: Option<u32>,
    pub(crate) nummer: u32,
    /// (drohnenflug.rs) the TB2's bombs that were dropped and are still falling, their number
    pub bomben: Vec<crate::drohnenflug::Bombe>,
    pub bombennr: u32,
    /// the boxes whose drone did not come back
    pub leer: Vec<usize>,
}

impl Drohnen {
    /// how many of a kind the shelf still gives out
    pub fn vorrat(&self, art: usize) -> u32 {
        self.regal.iter().filter(|r| r.art == art).map(|r| r.vorrat).sum()
    }

    pub fn aufgestellt(&self, kiste: usize) -> Option<&Platz> {
        self.plaetze.iter().find(|p| p.kiste == kiste)
    }
}

/// what a stand covers: the boxes of its collision and the open box beside it, on its right: that one's middle
fn umfang(art: usize, kaesten: &[[f64; 6]]) -> ([f64; 4], Vec3) {
    let mut u = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut unten = f64::INFINITY;
    for k in kaesten {
        u = [u[0].min(k[0]), u[1].min(k[2]), u[2].max(k[3]), u[3].max(k[5])];
        // (a wing is over it: only what is lower than the open lid is in the box' way)
        if k[1] < 0.85 {
            unten = unten.min(k[0]);
        }
    }
    let h = SORTEN[ERSTE + art].halb;
    // (along the stand, its latches to the outside)
    let offen = Vec3::new(unten - 0.35 - h.z, 0.0, 0.0);
    ([u[0].min(offen.x - h.z), u[1].min(-h.x), u[2], u[3].max(h.x)], offen)
}

/// the open box turned: its latches away from the stand
fn quer() -> Quat {
    Quat::from_axis_angle(Vec3::Y, -core::f64::consts::FRAC_PI_2)
}

impl Gefecht {
    /// what lies lashed on vehicle `k`, in its frame: which, its middle, half of what it covers
    fn auf_der_ladeflaeche(&self, k: usize) -> Vec<(usize, Vec3, Vec3)> {
        self.ladung.stuecke.iter().enumerate().filter_map(|(n, s)| match s.halt {
            Halt::Anhaenger { k: w, rel, .. } if w == k => {
                let h = s.halb();
                let laengs = rel.rot.rotate(Vec3::X).x.abs() < 0.5;
                Some((n, rel.pos, if laengs { Vec3::new(h.z, h.y, h.x) } else { h }))
            }
            _ => None,
        }).collect()
    }

    /// (before the physics' step) what is lashed on beds and in holds: its weight; a part of the vehicle while a plane carries that; loose once
    /// the vehicle is a wreck
    pub(crate) fn ladeflaechen(&mut self, sim: &mut Simulation) {
        for k in 0..self.panzer.len() {
            if self.panzer[k].bau.ladeflaeche.is_none() || self.panzer[k].bau.bett().is_some() {
                continue;
            }
            let l = self.panzer[k].lage(sim);
            let fracht = self.panzer[k].fracht.is_some() || self.schirme.haelt(self.panzer[k].koerper);
            let aus = self.panzer[k].zerstoert();
            let mut schwer = 0.0;
            for n in 0..self.ladung.stuecke.len() {
                let s = self.ladung.stuecke[n];
                let Halt::Anhaenger { k: w, rel, gelenk } = s.halt else { continue };
                if w != k {
                    continue;
                }
                schwer += SORTEN[s.sorte].masse;
                if aus && !fracht {
                    self.ladung.frei(sim, n);
                } else if fracht && gelenk.is_some() {
                    self.ladung.frei(sim, n);
                    self.ladung.mit(sim, n, Halt::Anhaenger { k, rel, gelenk: None });
                } else if !fracht && gelenk.is_none() {
                    sim.set_iso(s.koerper, l.mul(&rel));
                    self.ladung.frei(sim, n);
                    self.anbinden(sim, k, n, rel);
                }
            }
            if self.panzer[k].beladen != schwer {
                self.panzer[k].beladen = schwer;
                self.panzer[k].ruhig = 0;
            }
        }
    }

    /// the vehicle whose tail is within reach of someone who stands there: on wheels or tracks, at rest, whole
    fn heck_bei(&self, sim: &Simulation, wo: Vec3) -> Option<usize> {
        self.panzer.iter().enumerate().filter_map(|(k, p)| {
            let f = p.bau.ladeflaeche.filter(|_| !p.zerstoert() && p.fracht.is_none() && p.tempo(sim).abs() < 0.4)?;
            let q = p.lage(sim).inverse_transform_point(wo);
            // (behind it, or beside the last metre of it)
            let seite = (q.x.abs() - f.halb).max(0.0);
            let (hinten, vor) = ((f.von - q.z).max(0.0), (q.z - f.von - 1.0).max(0.0));
            let d = sqrt(seite * seite + hinten * hinten + vor * vor);
            (d < 1.7 && q.y.abs() < 1.6).then_some((k, d))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }

    /// load `n` into the next free room of vehicle `k`; false: there is none
    pub fn einladen(&mut self, sim: &mut Simulation, k: usize, n: usize) -> bool {
        let Some(f) = self.panzer[k].bau.ladeflaeche else { return false };
        let da: Vec<_> = self.auf_der_ladeflaeche(k).into_iter().map(|(_, m, h)| (m, h)).collect();
        let Some((m, laengs)) = f.frei(self.ladung.stuecke[n].halb(), &da) else { return false };
        let rel = Iso::new(m, Quat::from_axis_angle(Vec3::Y, if laengs { core::f64::consts::FRAC_PI_2 } else { core::f64::consts::PI }));
        let l = self.panzer[k].lage(sim);
        self.ladung.frei(sim, n);
        let id = self.ladung.stuecke[n].koerper;
        sim.set_iso(id, l.mul(&rel));
        sim.set_velocity(id, Vec3::ZERO, Vec3::ZERO);
        self.anbinden(sim, k, n, rel);
        matches!(self.ladung.stuecke[n].halt, Halt::Anhaenger { .. })
    }
}

impl Spiel {
    /// the shelf with its boxes, the things to use (after the other loads: their numbers stay)
    pub fn kisten_einrichten(&mut self) -> Result<(), String> {
        let Some(regal) = self.karte.as_ref().and_then(|k| k.gelaende.bauten.iter().find(|b| b.art == "kistenregal").map(|b| (b.ort, b.gier))) else { return Ok(()) };
        if self.gefecht.is_none() {
            self.gefecht_anlegen();
        }
        self.drohnen.halten = crate::soldat::SoldatDaten::eingebaut()?.kisten;
        let l = Iso::new(regal.0, Quat::from_axis_angle(Vec3::Y, regal.1));
        for (a, ort, gier) in regalplaetze()? {
            let (wo, gier) = (l.transform_point(ort), regal.1 + gier);
            let h = SORTEN[ERSTE + a].halb;
            let ding = self.dinge.spawn_with((Pose::at(wo), Usable { enabled: false, ..Usable::boxed(Vec3::Y * h.y, h, "Eine neue Kiste holen", &format!("kistennachschub:{a}")).with_reach(2.6) }));
            self.drohnen.regal.push(Regalplatz { art: a, ort: wo, gier, vorrat: VORRAT, ding });
            if let Some(g) = self.gefecht.as_mut() {
                g.ladung.dazu(&mut self.sim, ERSTE + a, wo + Vec3::Y * 0.002, gier);
            }
        }
        self.kisten_folgen();
        Ok(())
    }

    /// the hands hold a box
    pub fn traegt(&self) -> bool {
        self.drohnen.traegt.is_some()
    }

    /// the kind of the drone in the box he carries
    pub fn getragene(&self) -> Option<&'static Drohnenart> {
        let n = self.drohnen.traegt?;
        Some(&ARTEN[drohne_in(self.gefecht.as_ref()?.ladung.stuecke.get(n)?.sorte)?])
    }

    /// where the box is in his hands: its box' middle
    fn in_den_haenden(&self, n: usize) -> Option<Iso> {
        let s = self.gefecht.as_ref()?.ladung.stuecke.get(n)?;
        let a = drohne_in(s.sorte)?;
        let (sn, cs) = sincos(self.gier);
        // (where his arms hold it: content/militaer/kistenhaltung.jfs)
        let [hoch, vor] = crate::soldat::kistenort(self.drohnen.halten.get(a)?, &self.haltung);
        let ort = self.figur.position + Vec3::new(-sn, 0.0, -cs) * vor + Vec3::Y * (hoch + s.halb().y);
        Some(Iso::new(ort, Quat::from_axis_angle(Vec3::Y, self.gier + core::f64::consts::PI)))
    }

    /// box `n` into the hands
    pub fn kiste_nehmen(&mut self, n: usize) -> bool {
        if self.traegt() || self.modus != Modus::ZuFuss || self.drohnen.arbeit.is_some() {
            return false;
        }
        if self.haltung.haltung == Haltung::Liegen || self.haltung.legt_sich() {
            self.melde("Erst aufstehen.", Vec::new());
            return false;
        }
        let Some(g) = self.gefecht.as_mut() else { return false };
        if g.ladung.stuecke.get(n).is_none_or(|s| drohne_in(s.sorte).is_none() || !matches!(s.halt, Halt::Frei | Halt::Anhaenger { .. } | Halt::Aufgebaut)) {
            return false;
        }
        g.ladung.frei(&mut self.sim, n);
        g.ladung.mit(&mut self.sim, n, Halt::Hand);
        self.haende_leeren();
        (self.drohnen.traegt, self.drohnen.zeigt, self.drohnen.dreh, self.drohnen.vorschau) = (Some(n), false, 0.0, None);
        self.kisten_folgen();
        true
    }

    /// (after what else his hands hold: schuetze.rs, fernglas.rs) the figure holds the box
    pub(crate) fn kiste_zeigen(&mut self) {
        let art = self.getragene().and_then(|a| ARTEN.iter().position(|b| b.art == a.art));
        if let Some(a) = art {
            (self.soldat_waffe, self.soldat_zielt) = (Some(crate::soldat::KISTE + a), false);
        } else if self.soldat_waffe.is_some_and(|w| w >= crate::soldat::KISTE) {
            (self.soldat_waffe, self.soldat_zielt) = (None, false);
        }
    }

    /// both hands are wanted: the weapon goes to its sling, the glasses down
    pub(crate) fn haende_leeren(&mut self) {
        if let Some(s) = self.schuetze.as_mut() {
            self.drohnen.zurueck = s.hand.or(s.soll);
            (s.soll, s.hand, s.laden, s.zielen, s.gezogen) = (None, None, None, 0.0, 0.0);
        }
        self.glas.gewollt = false;
    }

    /// the hands are free again: the weapon comes back
    pub(crate) fn haende_frei(&mut self) {
        let d = &mut self.drohnen;
        (d.traegt, d.zeigt, d.vorschau, d.arbeit) = (None, false, None, None);
        let zurueck = d.zurueck.take();
        if let (Some(s), Some(k)) = (self.schuetze.as_mut(), zurueck) {
            s.soll = Some(k);
        }
    }

    /// where the box he carries would stand if he put it down now: the middle of its bottom, its yaw
    fn abstellplatz(&self, n: usize) -> Option<(Vec3, f64)> {
        let g = self.gefecht.as_ref()?;
        let s = g.ladung.stuecke.get(n)?;
        let h = s.halb();
        let (sn, cs) = sincos(self.gier);
        let (vorn, seite) = (Vec3::new(-sn, 0.0, -cs), Vec3::new(cs, 0.0, -sn));
        let fuss = self.figur.position;
        let f = Filter::mask(crate::panzer::IM_WEG & !EBENE_LEUTE).excluding(s.koerper);
        for weiter in [0.0, 0.15, 0.30, 0.45] {
            let mut ort = fuss + vorn * (0.44 + h.z + weiter);
            let mut gier = self.gier + core::f64::consts::PI;
            // ---- onto what is highest under its corners and its middle
            let ecke = |a: f64, b: f64| ort + seite * (a * (h.x - 0.03)) + vorn * (b * (h.z - 0.03)) + Vec3::Y * 1.45;
            let tief = [(0.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].iter()
                .filter_map(|&(a, b)| self.sim.world().ray_cast(ecke(a, b), -Vec3::Y, 2.6, &f)).filter(|(_, h)| h.t > 0.0)
                .max_by(|a, b| a.1.point.y.total_cmp(&b.1.point.y));
            let Some((auf, treffer)) = tief else { continue };
            ort.y = treffer.point.y;
            // ---- on another of its kind it goes into the hollows
            if let Some(u) = g.ladung.stuecke.iter().find(|u| u.koerper == auf && u.sorte == s.sorte && u.halt == Halt::Frei) {
                if let Some(o) = self.sim.iso(u.koerper).filter(|o| o.rot.rotate(Vec3::Y).y > 0.995) {
                    let (dx, dz) = (o.pos.x - ort.x, o.pos.z - ort.z);
                    if dx * dx + dz * dz < 0.55 * 0.55 {
                        let z = o.rot.rotate(Vec3::Z);
                        ort = Vec3::new(o.pos.x, o.pos.y + u.halb().y, o.pos.z);
                        gier = physics::math::atan2(z.x, z.z);
                    }
                }
            }
            if ort.y - fuss.y > 1.35 {
                continue;
            }
            let mut im = Vec::new();
            let klein = Shape::cuboid(h - Vec3::new(0.01, 0.02, 0.01));
            self.sim.world().overlap(&klein, &Iso::new(ort + Vec3::Y * (h.y + 0.025), Quat::from_axis_angle(Vec3::Y, gier)), &f, &mut im);
            if im.is_empty() {
                return Some((ort, gier));
            }
        }
        None
    }

    /// the box out of the hands onto the ground, onto another, onto whatever is before him; `muss`: wherever it is now
    pub fn kiste_abstellen(&mut self, muss: bool) -> bool {
        let Some(n) = self.drohnen.traegt else { return false };
        let wo = self.abstellplatz(n);
        if wo.is_none() && !muss {
            self.melde("Hier ist kein Platz für die Kiste.", Vec::new());
            return false;
        }
        let hand = self.in_den_haenden(n);
        if let Some(g) = self.gefecht.as_mut() {
            let (id, h) = (g.ladung.stuecke[n].koerper, g.ladung.stuecke[n].halb());
            g.ladung.frei(&mut self.sim, n);
            self.sim.set_gravity_scale(id, 1.0);
            let ziel = wo.map(|(o, gier)| Iso::new(o + Vec3::Y * (h.y + 0.003), Quat::from_axis_angle(Vec3::Y, gier))).or(hand);
            if let Some(i) = ziel {
                self.sim.set_iso(id, i);
                self.sim.set_velocity(id, Vec3::ZERO, Vec3::ZERO);
            }
        }
        self.haende_frei();
        self.kisten_folgen();
        true
    }

    /// the place the drone in his hands would get now, before him where he looks
    fn vorschauen(&self, n: usize) -> Option<Vorschau> {
        let art = drohne_in(self.gefecht.as_ref()?.ladung.stuecke.get(n)?.sorte)?;
        let k = self.karte.as_ref()?;
        let kaesten = k.masse.von(ARTEN[art].bau);
        let (u, offen) = umfang(art, kaesten);
        let gier = self.kamera.yaw + core::f64::consts::PI + self.drohnen.dreh;
        let rot = Quat::from_axis_angle(Vec3::Y, gier);
        let (sn, cs) = sincos(self.kamera.yaw);
        let vorn = Vec3::new(-sn, 0.0, -cs);
        let ecken = [[u[0], u[1]], [u[2], u[1]], [u[2], u[3]], [u[0], u[3]]].map(|[x, z]| rot.rotate(Vec3::new(x, 0.0, z)));
        // (its near edge a step before him)
        let nah = ecken.iter().map(|e| e.dot(vorn)).fold(f64::INFINITY, f64::min);
        let ort = self.figur.position + vorn * (0.75 - nah) - rot.rotate(Vec3::new(0.5 * (u[0] + u[2]), 0.0, 0.0)) * 0.0;
        // ---- the ground under what stands on it: a plane through it, how far it is off that
        let mut punkte: Vec<Vec3> = Vec::new();
        let h = SORTEN[ERSTE + art].halb;
        let fuesse = kaesten.iter().filter(|b| b[1] < 0.1).map(|b| [b[0], b[2], b[3], b[5]]).chain([[offen.x - h.z, -h.x, offen.x + h.z, h.x]]);
        let f = Filter::mask(EBENE_WELT);
        let mut fehlt = false;
        for [x0, z0, x1, z1] in fuesse {
            for (x, z) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1), (0.5 * (x0 + x1), 0.5 * (z0 + z1))] {
                let p = ort + rot.rotate(Vec3::new(x, 0.0, z)) + Vec3::Y * 1.3;
                match self.sim.world().ray_cast(p, -Vec3::Y, 2.6, &f) {
                    Some((_, t)) if t.t > 0.0 => punkte.push(t.point),
                    _ => fehlt = true,
                }
            }
        }
        let zahl = punkte.len().max(1) as f64;
        let m = punkte.iter().fold(Vec3::ZERO, |a, p| a + *p) * (1.0 / zahl);
        let (mut xx, mut xz, mut zz, mut xy, mut zy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for p in &punkte {
            let d = *p - m;
            (xx, xz, zz, xy, zy) = (xx + d.x * d.x, xz + d.x * d.z, zz + d.z * d.z, xy + d.x * d.y, zy + d.z * d.y);
        }
        let det = xx * zz - xz * xz;
        let (a, b) = if det.abs() > 1e-9 { ((xy * zz - zy * xz) / det, (zy * xx - xy * xz) / det) } else { (0.0, 0.0) };
        let eben = |x: f64, z: f64| m.y + a * (x - m.x) + b * (z - m.z);
        let schief = punkte.iter().map(|p| (p.y - eben(p.x, p.z)).abs()).fold(0.0, f64::max);
        let steil = sqrt(a * a + b * b);
        let hoch = Vec3::new(-a, 1.0, -b).normalize_or_zero();
        let lage = Iso::new(Vec3::new(ort.x, if fehlt { self.figur.position.y } else { eben(ort.x, ort.z) }, ort.z), Quat::from_rotation_arc(Vec3::Y, hoch).mul(rot));
        // ---- is it free there (a hand over the ground, which is no obstacle)
        let mut f = Filter::mask(crate::panzer::IM_WEG);
        if let Some(boden) = k.boden {
            f = f.excluding(boden);
        }
        let im_weg = |lage: &Iso| {
            let mut im = Vec::new();
            let raum = kaesten.iter().copied().chain([[offen.x - h.z, 0.0, -h.x, offen.x + h.z, 2.0 * h.y, h.x]]);
            for [x0, y0, z0, x1, y1, z1] in raum {
                let y0 = y0.max(0.10).min(y1 - 0.02);
                let halb = Vec3::new(0.5 * (x1 - x0), 0.5 * (y1 - y0), 0.5 * (z1 - z0));
                let wo = lage.mul(&Iso::at(Vec3::new(0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1))));
                self.sim.world().overlap(&Shape::cuboid(halb), &wo, &f, &mut im);
            }
            !im.is_empty()
        };
        // (a shelf before him tilts the plane through the points, and the boxes tilted with it may miss it: then upright, where he stands)
        let voll = im_weg(&lage) || steil > 0.13 && im_weg(&Iso::new(Vec3::new(ort.x, self.figur.position.y, ort.z), rot));
        let nass = punkte.iter().any(|p| k.wasser(p.x, p.z) > 0.03);
        let warum = if fehlt {
            Some("Hier ist kein ebener Boden.")
        } else if nass {
            Some("Nicht im Wasser.")
        } else if voll {
            // (before the slope: what stands there tilts the plane through the points as well)
            Some("Hier ist kein Platz.")
        } else if steil > 0.13 {
            Some("Hier ist es zu steil.")
        } else if schief > 0.07 {
            Some("Hier ist kein ebener Boden.")
        } else {
            None
        };
        let ecken = [[u[0], u[1]], [u[2], u[1]], [u[2], u[3]], [u[0], u[3]]].map(|[x, z]| lage.transform_point(Vec3::new(x, 0.03, z)));
        Some(Vorschau { lage, ecken, warum })
    }

    /// the drone in his hands stands there now, its box open beside it
    pub fn drohne_aufstellen(&mut self, lage: Iso) -> bool {
        let Some(n) = self.drohnen.traegt else { return false };
        let (Some(g), Some(k)) = (self.gefecht.as_mut(), self.karte.as_ref()) else { return false };
        let Some(art) = g.ladung.stuecke.get(n).and_then(|s| drohne_in(s.sorte)) else { return false };
        let kaesten = k.masse.von(ARTEN[art].bau);
        let (_, wo) = umfang(art, kaesten);
        let offen = lage.mul(&Iso::new(wo, quer()));
        let h = SORTEN[ERSTE + art].halb;
        let mut koerper = Vec::new();
        for &[x0, y0, z0, x1, y1, z1] in kaesten {
            let m = lage.mul(&Iso::at(Vec3::new(0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1))));
            let b = RigidBody::fixed(Shape::cuboid(Vec3::new(0.5 * (x1 - x0), 0.5 * (y1 - y0), 0.5 * (z1 - z0))), m).with_layers(EBENE_WELT, u32::MAX);
            koerper.extend(self.sim.add(b));
        }
        let kiste = offen.mul(&Iso::at(Vec3::Y * (0.7 * h.y)));
        koerper.extend(self.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(h.x, 0.7 * h.y, h.z)), kiste).with_layers(EBENE_WELT, u32::MAX)));
        g.ladung.mit(&mut self.sim, n, Halt::Aufgebaut);
        self.sim.set_iso(g.ladung.stuecke[n].koerper, offen.mul(&Iso::at(Vec3::Y * h.y)));
        let ding = self.dinge.spawn_with((Pose::at(offen.pos), Usable::boxed(Vec3::Y * 0.35, Vec3::new(h.x.max(h.z), 0.40, h.x.max(h.z)), "Drohne einpacken", &format!("kistenplatz:{n}")).with_reach(2.4)));
        self.drohnen.plaetze.push(Platz { art, kiste: n, lage, offen, koerper, ding });
        self.drohne_dazu(art, crate::drohnenflug::Platzart::Kiste(n), lage);
        self.haende_frei();
        self.kisten_folgen();
        true
    }

    /// the place of box `n` is gone: its bodies, its thing to use
    fn platz_weg(&mut self, n: usize) -> bool {
        let Some(i) = self.drohnen.plaetze.iter().position(|p| p.kiste == n) else { return false };
        if !self.drohne_weg(crate::drohnenflug::Platzart::Kiste(n)) {
            self.melde("Die Drohne ist noch in der Luft.", Vec::new());
            return false;
        }
        let p = self.drohnen.plaetze.swap_remove(i);
        for id in p.koerper {
            self.sim.remove(id);
        }
        self.dinge.despawn(p.ding);
        true
    }

    /// a press of "use": at a box, at the shelf, at an open box, at a tail
    pub(crate) fn kisten_benutzen(&mut self, aktion: &str) {
        let mut wort = aktion.split(':');
        let (was, n) = (wort.next().unwrap_or(""), wort.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(usize::MAX));
        match was {
            "kiste" => {
                self.kiste_nehmen(n);
            }
            "kistennachschub" => self.nachschub(n),
            "kistenplatz" if !self.traegt() && self.drohnen.arbeit.is_none() && self.drohnen.aufgestellt(n).is_some() => {
                if self.haltung.haltung == Haltung::Liegen {
                    return self.melde("Erst aufstehen.", Vec::new());
                }
                self.drohnen.arbeit = Some((Arbeit::Einpacken(n), AUFBAU));
            }
            // (shut: open it first; open and empty: shut it)
            "kistenheck" if self.gefecht.as_ref().is_some_and(|g| g.panzer.get(n).is_some_and(|p| p.tor() < 0.95)) => self.klappe_auf(n),
            "kistenheck" => {
                // (the last one that went in)
                let letzte = self.gefecht.as_ref().and_then(|g| {
                    g.auf_der_ladeflaeche(n).into_iter().filter(|x| drohne_in(g.ladung.stuecke[x.0].sorte).is_some())
                        .min_by(|a, b| (a.1.z - 0.6 * a.1.y).total_cmp(&(b.1.z - 0.6 * b.1.y))).map(|x| x.0)
                });
                if let Some(m) = letzte {
                    self.kiste_nehmen(m);
                } else if let Some(p) = self.gefecht.as_mut().and_then(|g| g.panzer.get_mut(n)) {
                    (p.klappe, p.offen) = (false, false);
                }
            }
            _ => {}
        }
    }

    /// the tail gate of vehicle `k` opens
    fn klappe_auf(&mut self, k: usize) {
        if let Some(p) = self.gefecht.as_mut().and_then(|g| g.panzer.get_mut(k)).filter(|p| !p.klappe && !p.offen) {
            p.klappe = true;
        }
    }

    /// another box of this kind out of the shelf, at once in his hands
    fn nachschub(&mut self, art: usize) {
        let Some(r) = self.drohnen.regal.iter_mut().find(|r| r.art == art) else { return };
        if r.vorrat == 0 || self.drohnen.traegt.is_some() {
            return;
        }
        r.vorrat -= 1;
        let (ort, gier) = (r.ort, r.gier);
        let n = self.gefecht.as_mut().map(|g| {
            g.ladung.dazu(&mut self.sim, ERSTE + art, ort + Vec3::Y * 0.002, gier);
            g.ladung.stuecke.len() - 1
        });
        if let Some(n) = n {
            self.kiste_nehmen(n);
        }
    }

    /// (before the figure walks) what the hands do with a box -> the keys that are left for the rest
    pub(crate) fn kisten_tick(&mut self, e: &Eingabe) -> Eingabe {
        let mut a = *e;
        if self.drohnen.traegt.is_none() && self.drohnen.arbeit.is_none() {
            return a;
        }
        let zu_fuss = self.modus == Modus::ZuFuss && self.schirm.is_none();
        // (put back with all the others, or lost)
        if let Some(n) = self.drohnen.traegt {
            if self.gefecht.as_ref().and_then(|g| g.ladung.stuecke.get(n)).is_none_or(|s| s.halt != Halt::Hand) {
                self.haende_frei();
                return a;
            }
            if !zu_fuss {
                self.kiste_abstellen(true);
                return a;
            }
        } else if !zu_fuss {
            self.drohnen.arbeit = None;
            return a;
        }
        // ---- at work on a place: he stands there; a step ends it
        if let Some((was, rest)) = self.drohnen.arbeit {
            if e.vor != 0.0 || e.seite != 0.0 || e.springen {
                self.drohnen.arbeit = None;
            } else {
                let rest = rest - DT;
                self.drohnen.arbeit = Some((was, rest));
                if rest <= 0.0 {
                    self.drohnen.arbeit = None;
                    match was {
                        Arbeit::Aufstellen => {
                            if let Some(v) = self.drohnen.vorschau.take().filter(|v| v.warum.is_none()) {
                                self.drohne_aufstellen(v.lage);
                            }
                        }
                        Arbeit::Auflegen(nr) => self.drohne_aufgelegt(nr),
                        Arbeit::Einpacken(n) => {
                            if self.platz_weg(n) {
                                self.kiste_nehmen(n);
                            }
                        }
                    }
                }
                return Eingabe { blick_x: e.blick_x, blick_y: e.blick_y, umsehen: e.umsehen, ..Eingabe::default() };
            }
        }
        let Some(n) = self.drohnen.traegt else { return a };
        let leer = self.drohnen.leer.contains(&n);
        if leer && e.feuer {
            self.melde("Die Kiste ist leer. Im Regal tauschen Sie sie gegen eine volle.", Vec::new());
        }
        let e = &Eingabe { feuer: e.feuer && !leer, ..*e };
        // ---- the outline: shown, turned, set up, away
        let umriss = self.drohnen.zeigt;
        if umriss {
            self.drohnen.dreh = game::camera::wrap_angle(self.drohnen.dreh + clamp(e.zoom, -3.0, 3.0) * core::f64::consts::PI / 24.0);
            self.gier = self.kamera.yaw;
        }
        if e.feuer && !umriss {
            self.drohnen.zeigt = true;
        } else if umriss && (e.mg || e.benutzen) {
            self.drohnen.zeigt = false;
        }
        self.drohnen.vorschau = if self.drohnen.zeigt { self.vorschauen(n) } else { None };
        if umriss && e.feuer && self.drohnen.zeigt {
            match self.drohnen.vorschau.as_ref().map(|v| v.warum) {
                Some(None) => self.drohnen.arbeit = Some((Arbeit::Aufstellen, AUFBAU)),
                Some(Some(w)) => self.melde(w, Vec::new()),
                None => {}
            }
        } else if e.benutzen && !umriss && leer && self.am_regal() {
            // ---- an empty one for a full one
            self.drohnen.leer.retain(|&k| k != n);
            self.melde("Getauscht: In der Kiste liegt wieder eine Drohne.", Vec::new());
        } else if e.benutzen && !umriss {
            // ---- into a vehicle whose tail he stands at, or down
            let k = self.gefecht.as_ref().and_then(|g| g.heck_bei(&self.sim, self.figur.position));
            match k {
                Some(k) if self.gefecht.as_ref().is_some_and(|g| g.panzer[k].tor() < 0.95) => self.klappe_auf(k),
                Some(k) => {
                    if self.gefecht.as_mut().is_some_and(|g| g.einladen(&mut self.sim, k, n)) {
                        self.haende_frei();
                    } else {
                        self.melde("Dort ist kein Platz mehr.", Vec::new());
                    }
                }
                None => {
                    self.kiste_abstellen(false);
                }
            }
        }
        // ---- what full hands do not do
        (a.benutzen, a.feuer, a.halten, a.mg, a.nachladen, a.arbeit, a.fernglas) = (false, false, false, false, false, false, false);
        (a.laufen, a.springen, a.hinlegen, a.waffe, a.platz, a.zoom) = (false, false, false, None, None, 0.0);
        // (R puts all back only with free hands: here it would be a slip)
        a.zuruecksetzen = false;
        a
    }

    /// he stands before the shelf
    fn am_regal(&self) -> bool {
        self.drohnen.regal.iter().any(|r| {
            let d = r.ort - self.figur.position;
            d.x * d.x + d.z * d.z < 2.2 * 2.2
        })
    }

    /// (the hint) what E does with the box in his hands
    pub(crate) fn kisten_hinweis(&self) -> Option<(&'static str, Vec3)> {
        let n = self.drohnen.traegt?;
        if self.drohnen.arbeit.is_some() {
            return None;
        }
        let ort = self.in_den_haenden(n)?.pos;
        let g = self.gefecht.as_ref()?;
        Some((if self.drohnen.zeigt {
            "Umriss weg"
        } else if self.drohnen.leer.contains(&n) && self.am_regal() {
            "Leere Kiste gegen eine volle tauschen"
        } else if let Some(k) = g.heck_bei(&self.sim, self.figur.position) {
            if g.panzer[k].tor() < 0.95 { "Klappe öffnen" } else { "Kiste einladen" }
        } else {
            "Kiste abstellen"
        }, ort))
    }

    /// (after the physics' step) the box goes with the hands, the things to use with the boxes and the vehicles
    pub(crate) fn kisten_folgen(&mut self) {
        if self.drohnen.regal.is_empty() {
            return;
        }
        if let Some((n, i)) = self.drohnen.traegt.and_then(|n| Some((n, self.in_den_haenden(n)?))) {
            if let Some(s) = self.gefecht.as_ref().and_then(|g| g.ladung.stuecke.get(n)).filter(|s| s.halt == Halt::Hand) {
                self.sim.set_iso(s.koerper, i);
                self.sim.set_velocity(s.koerper, Vec3::ZERO, Vec3::ZERO);
            }
        }
        // ---- places whose box was put back
        let weg: Vec<usize> = self.drohnen.plaetze.iter().map(|p| p.kiste).filter(|&n| {
            self.gefecht.as_ref().and_then(|g| g.ladung.stuecke.get(n)).is_none_or(|s| s.halt != Halt::Aufgebaut)
        }).collect();
        for n in weg {
            // (put back with all the others while it flew: it is in its box)
            if let Some(g) = self.drohnen.geraete.iter_mut().find(|g| g.platz == crate::drohnenflug::Platzart::Kiste(n)) {
                g.zustand = crate::drohnenflug::Zustand::Weg;
            }
            self.platz_weg(n);
        }
        let Some(g) = self.gefecht.as_ref() else { return };
        let frei = self.modus == Modus::ZuFuss && self.drohnen.traegt.is_none();
        // ---- the boxes
        for (n, s) in g.ladung.stuecke.iter().enumerate() {
            let Some(art) = drohne_in(s.sorte) else { continue };
            let e = match self.drohnen.kisten.iter().find(|x| x.0 == n) {
                Some(x) => x.1,
                None => {
                    let e = self.dinge.spawn_with((Pose::at(Vec3::ZERO), Usable::boxed(Vec3::ZERO, s.halb(), ARTEN[art].heben, &format!("kiste:{n}")).with_reach(2.6).with_priority(1)));
                    self.drohnen.kisten.push((n, e));
                    e
                }
            };
            let da = frei && s.halt == Halt::Frei;
            if let Some(mut u) = self.dinge.get_mut::<Usable>(e) {
                if u.enabled != da {
                    u.enabled = da;
                }
                if u.body != Some(s.koerper) {
                    u.body = Some(s.koerper);
                }
            }
            if let (Some(i), true) = (self.sim.iso(s.koerper), da) {
                stellen(&mut self.dinge, e, &i);
            }
        }
        // ---- the shelf's empty places
        for r in &self.drohnen.regal {
            let da = frei && r.vorrat > 0 && !g.ladung.stuecke.iter().any(|s| {
                s.halt == Halt::Frei && self.sim.iso(s.koerper).is_some_and(|i| (i.pos - r.ort - Vec3::Y * 0.2).length() < 0.55)
            });
            if let Some(mut u) = self.dinge.get_mut::<Usable>(r.ding) {
                if u.enabled != da {
                    u.enabled = da;
                }
            }
        }
        // ---- the tails
        for (k, p) in g.panzer.iter().enumerate() {
            let Some(f) = p.bau.ladeflaeche else { continue };
            let e = match self.drohnen.hecks.iter().find(|x| x.0 == k) {
                Some(x) => x.1,
                None => {
                    let e = self.dinge.spawn_with((Pose::at(Vec3::ZERO), Usable::boxed(Vec3::ZERO, Vec3::new(f.halb, 0.35, 0.40), "Kiste ausladen", &format!("kistenheck:{k}")).with_reach(2.8).with_priority(1)));
                    self.drohnen.hecks.push((k, e));
                    e
                }
            };
            let hat = g.ladung.stuecke.iter().any(|s| drohne_in(s.sorte).is_some() && matches!(s.halt, Halt::Anhaenger { k: w, .. } if w == k));
            let (klappt, auf) = (f.tore[0].is_some(), p.tor() >= 0.95);
            let da = frei && (hat || klappt) && !p.zerstoert() && p.tempo(&self.sim).abs() < 0.4;
            let text = if klappt && !auf { "Klappe öffnen" } else if hat { "Kiste ausladen" } else { "Klappe schließen" };
            if let Some(mut u) = self.dinge.get_mut::<Usable>(e) {
                if u.enabled != da {
                    u.enabled = da;
                }
                if da && u.prompt != text {
                    u.prompt = String::from(text);
                }
                if u.body != Some(p.koerper) {
                    u.body = Some(p.koerper);
                }
            }
            if da {
                stellen(&mut self.dinge, e, &p.lage(&self.sim).mul(&Iso::at(Vec3::new(0.0, f.boden + 0.25, f.von + 0.10))));
            }
        }
    }
}

/// a thing to use stands there now
fn stellen(dinge: &mut game::World, e: Entity, i: &Iso) {
    if let Some(mut p) = dinge.get_mut::<Pose>(e) {
        if p.now.pos != i.pos || p.now.rot != i.rot {
            p.now = game::Transform::new(i.pos, i.rot);
            p.prev = p.now;
        }
    }
}
