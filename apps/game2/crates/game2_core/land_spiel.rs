// land_spiel -- (the region) what the game asks its solid ground for in each tick (land_boden.rs): who is where, how fast, how low
//
//   land_tick     before anybody moves: the tiles round the player, the vehicles, their loads, what falls, what flies low; for an aircraft over
//                 land without a body how high that is (Panzer::unten)
//   gaeste        ... and who could go into a building: the player on foot, whatever drives
//   haustuer      E at a building's door
//   schutt_faellt   what came down of buildings in this tick: a blow for what it meets, noise; vehicles whose ground moved wake
//   umkehren      the region has no wall one runs into: some km behind the barracks, some hundred metres before the northern and the southern edge whatever
//                 drives gets slower the farther out it goes, until it stands; the player is told to turn round
//
// What stands on the ground keeps the tiles under it, however far away the player is: nothing that was left behind falls through the land.  An
// aircraft needs them only near the ground and only as slow as one lands: faster it flies over the land by its heights, crowns and roofs
// in them, and breaks up on those as over the training area's surroundings.

use alloc::vec::Vec;

use physics::math::sqrt;
use physics::{Simulation, Vec3};

use crate::betreten::Gast;
use crate::gefecht::Gefecht;
use crate::ladung::Halt;
use crate::land_boden::{auf_karte, fest, Bedarf, LandBoden};
use crate::spiel::{Hinweis, Modus, Spiel};
use crate::umfeld::{Laut, LautArt};

/// an aircraft lower than this over the ground needs it solid, slower than this (m, m/s)
const TIEF: f64 = 70.0;
const LANGSAM: f64 = 135.0;
/// what falls: from this height on
const FAELLT: f64 = 130.0;

/// so far before the region's edge (m) what drives begins to slow down, so far before it it stands: in the west and the east (4 km behind the barracks'
/// fence), in the north and the south
const HALT: [[f64; 2]; 2] = [[2650.0, 1900.0], [950.0, 250.0]];

/// how far out beyond where one should turn back (0 .. 1), which way that is (x, z)
pub fn draussen(p: Vec3) -> (f64, [f64; 2]) {
    let (x0, x1, z0, z1) = (landstrich::X0 as f64, landstrich::X1 as f64, landstrich::Z0 as f64, landstrich::Z1 as f64);
    let k = |innen: f64, h: [f64; 2]| ((h[0] - innen) / (h[0] - h[1])).clamp(0.0, 1.0);
    [(k(p.x - x0, HALT[0]), [-1.0, 0.0]), (k(x1 - p.x, HALT[0]), [1.0, 0.0]), (k(p.z - z0, HALT[1]), [0.0, -1.0]), (k(z1 - p.z, HALT[1]), [0.0, 1.0])].into_iter().fold((0.0, [0.0; 2]), |a, b| if b.0 > a.0 { b } else { a })
}

/// rubble that came down, ground that moved: `b` says where
pub(crate) fn schutt_faellt(sim: &mut Simulation, b: &mut LandBoden, g: &mut Gefecht, autos: &mut crate::autos::Autos, laute: &mut Vec<Laut>) {
    let mut laut: Option<(f64, Vec3)> = None;
    for s in b.gelandet() {
        if s.menge > 0.12 && b.verschuettet(sim, s.ort) {
            // (so small a blow sets none on fire)
            autos.beschuss(sim, Some(&mut *b), s.ort, Vec3::new(0.0, -1.0, 0.0), 0.0, 0.2, laute);
        }
        let wucht = (1_600.0 * s.menge * s.tempo) as f64;
        if laut.is_none_or(|l| wucht > l.0) {
            laut = Some((wucht, s.ort));
        }
        for p in g.panzer.iter_mut().filter(|p| p.fracht.is_none()) {
            let l = p.lage(sim);
            let q = l.inverse_transform_point(s.ort) - p.bau.mitte;
            if q.x.abs() < p.bau.halb.x + 0.4 && q.z.abs() < p.bau.halb.z + 0.4 && q.y.abs() < p.bau.halb.y + 3.0 {
                // (it presses it onto its springs; no more than that)
                sim.wake(p.koerper);
                sim.apply_impulse(p.koerper, Vec3::new(0.0, -wucht.min(0.6 * p.bau.w.masse), 0.0), Vec3::new(s.ort.x, l.pos.y, s.ort.z));
                p.ruhig = 0;
            }
        }
    }
    // (one noise a tick, the loudest: a house has hundreds of pieces)
    if let Some((_, ort)) = laut.filter(|l| l.0 > 1_500.0) {
        laute.push(Laut { art: LautArt::Aufschlag, ort });
    }
    let orte = b.geweckt();
    if orte.is_empty() {
        return;
    }
    for p in g.panzer.iter_mut().filter(|p| p.ruhig > 0) {
        let m = p.lage(sim).pos;
        let weit = p.bau.halb.z.max(p.bau.halb.x);
        if orte.iter().any(|(o, r)| { let (x, z, r) = (o.x - m.x, o.z - m.z, r + weit); x * x + z * z < r * r }) {
            p.ruhig = 0;
            sim.wake(p.koerper);
        }
    }
}

impl Spiel {
    /// who could go into a building in this tick
    fn gaeste(&self, v: &mut Vec<Gast>) {
        v.clear();
        if self.modus == Modus::ZuFuss && self.schirm.is_none() {
            v.push(Gast { ort: self.figur.position, v: self.figur.velocity, halb: [0.28, 0.28], zu_fuss: true });
        }
        for p in self.gefecht.iter().flat_map(|g| &g.panzer).filter(|p| p.flug.is_none() && p.fracht.is_none()) {
            let l = p.lage(&self.sim);
            v.push(Gast { ort: l.pos, v: self.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0), halb: [p.bau.halb.x, p.bau.halb.z], zu_fuss: false });
        }
    }

    /// (on foot) a building's door before him; `benutzen`: he opens or shuts it
    pub(crate) fn haustuer(&mut self, benutzen: bool) -> Option<Hinweis> {
        let kopf = self.figur.position + Vec3::new(0.0, self.kopf(), 0.0);
        let blick = self.ansicht().forward;
        let b = self.karte.as_mut()?.land_boden.as_mut()?;
        let (text, anker) = b.haustuer(&self.sim, kopf, blick, benutzen)?;
        self.laute.append(&mut b.betreten.laute);
        Some(Hinweis { text: text.into(), anker })
    }

    /// (each tick) who drives out of the region: no faster than what is left of the way
    pub(crate) fn umkehren(&mut self) {
        if self.karte.as_ref().is_none_or(|k| k.gelaende.land.is_none()) {
            return;
        }
        let mein = self.gefecht.as_ref().map(|g| g.mein);
        let mut sagen = false;
        let mut neu: Vec<(physics::BodyId, Vec3, Vec3)> = Vec::new();
        for (n, p) in self.gefecht.iter().flat_map(|g| g.panzer.iter()).enumerate() {
            if p.flug.is_some() || p.fracht.is_some() || p.ruht {
                continue;
            }
            let (t, hin) = draussen(p.lage(&self.sim).pos);
            let Some((v, w)) = (t > 0.0).then(|| self.sim.velocity(p.koerper)).flatten() else { continue };
            let aus = v.x * hin[0] + v.z * hin[1];
            let darf = 24.0 * (1.0 - t) * (1.0 - t);
            if aus > darf {
                let weg = aus - darf;
                neu.push((p.koerper, v - Vec3::new(hin[0] * weg, 0.0, hin[1] * weg), w));
            }
            sagen |= Some(n) == mein && self.modus == Modus::ImPanzer && aus > 0.2 && self.takt % 600 == 0;
        }
        for (k, v, w) in neu {
            self.sim.set_velocity(k, v, w);
        }
        if sagen {
            self.melde("Hier endet der Landstrich: umkehren.", Vec::new());
        }
    }

    pub(crate) fn land_tick(&mut self) {
        let Some(k) = self.karte.as_mut() else { return };
        let Some(mut b) = k.land_boden.take() else { return };
        let land = b.land;
        if let Some(g) = self.gefecht.as_mut() {
            g.reste = None;
        }
        let mut v: Vec<Bedarf> = Vec::new();
        // (`halb`: half its length; `fliegt`: it can do without below it as long as it is high)
        let mut dazu = |ort: Vec3, tempo: Vec3, halb: f64, fliegt: bool| {
            if auf_karte(ort.x - halb - 80.0, ort.z - halb - 80.0) && auf_karte(ort.x + halb + 80.0, ort.z + halb + 80.0) && sqrt(tempo.x * tempo.x + tempo.z * tempo.z) < 30.0 {
                return;
            }
            let hoch = if fliegt { ort.y - b.hoehe(ort.x, ort.z).max(fest(land, ort.x, ort.z)) } else { 0.0 };
            if fliegt && hoch > FAELLT {
                return;
            }
            let flach = Vec3::new(tempo.x, 0.0, tempo.z);
            let weg = flach * if fliegt { 3.0 } else { 2.0 };
            // (the corner of the way it takes in the next ticks must be there)
            let eng = if hoch < 22.0 { halb + 2.0 + 0.12 * flach.length() } else { -1.0 };
            v.push(Bedarf { ort, weg, weit: halb + if fliegt { 12.0 } else { 20.0 }, eng });
        };
        // ---- the player
        if self.modus == Modus::ZuFuss {
            dazu(self.figur.position, self.figur.velocity, 6.0, false);
        }
        if let Some(s) = &self.schirm {
            dazu(s.ort, s.v, 5.0, true);
        }
        for g in &self.drohnen.geraete {
            dazu(g.ort, g.v, 6.0, true);
        }
        if let Some(g) = self.gefecht.as_ref() {
            for p in &g.panzer {
                // (one in a hold goes with its plane; on its way out of one it falls)
                if p.fracht.is_some_and(|f| g.panzer.get(f.0).is_some_and(|q| q.flug.is_some())) {
                    continue;
                }
                let l = p.lage(&self.sim);
                let tempo = self.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
                let halb = p.bau.halb.z.max(p.bau.halb.x);
                match p.flug.as_ref() {
                    Some(f) => {
                        let schnell = tempo.length();
                        // (down on its wheels, or broken: whatever its speed)
                        let unten = p.zerstoert() || p.schaden.struktur <= 0.0 || f.jet.as_ref().is_some_and(|j| j.boden) || !f.luft;
                        let hoch = l.pos.y - b.hoehe(l.pos.x, l.pos.z).max(fest(land, l.pos.x, l.pos.z));
                        if unten || hoch < TIEF && schnell < LANGSAM {
                            let span = f.jet.as_ref().map_or(0.0, |_| p.bau.luft.as_ref().and_then(|b| b.jet.as_ref()).map_or(6.0, |j| j.spitze.x.abs()));
                            dazu(l.pos, tempo, halb.max(span), !unten || hoch > 25.0);
                        }
                    }
                    None => dazu(l.pos, tempo, halb, g.schirme.haelt(p.koerper)),
                }
                if let Some(i) = p.schaden.ende.and_then(|e| e.turm_ab).and_then(|k| self.sim.iso(k)) {
                    dazu(i.pos, Vec3::ZERO, 3.0, true);
                }
            }
            for s in g.ladung.stuecke.iter().filter(|s| matches!(s.halt, Halt::Frei | Halt::Schirm | Halt::Aufgebaut | Halt::Gabel { .. } | Halt::Kran { .. })) {
                if let (Some(i), Some((v, _))) = (self.sim.iso(s.koerper), self.sim.velocity(s.koerper)) {
                    dazu(i.pos, v, 2.0, true);
                }
            }
            for w in g.wuerfe.iter().flatten() {
                dazu(w.ort, w.v, 2.0, true);
            }
            // (a bridge layer: the ground its bridge comes down on is far before it, on the next tile perhaps; while it lays or takes one it is there)
            for p in g.panzer.iter().filter(|p| p.fracht.is_none() && !p.zerstoert()) {
                let Some((_, profil, _)) = p.bau.bruecke.as_ref() else { continue };
                let ort = p.lage(&self.sim).pos;
                let weit = 2.0 * p.bau.halb.z + (profil[0][0] - profil[profil.len() - 1][0]).abs() + 6.0;
                if !(auf_karte(ort.x - weit, ort.z - weit) && auf_karte(ort.x + weit, ort.z + weit)) {
                    v.push(Bedarf { ort, weg: Vec3::ZERO, weit, eng: if p.legen == crate::panzer::Legen::Nichts { -1.0 } else { weit } });
                }
            }
        }
        self.gaeste(&mut b.betreten.gaeste);
        b.tick(&mut self.sim, &v);
        self.laute.append(&mut b.betreten.laute);
        // ---- who is over land without a body
        if let Some(g) = self.gefecht.as_mut() {
            for p in g.panzer.iter_mut().filter(|p| p.flug.is_some()) {
                let o = p.lage(&self.sim).pos;
                p.unten = (!b.da(o.x, o.z, 0.8 * p.bau.halb.z)).then(|| b.hindernis(o.x, o.z));
                p.mulde = if auf_karte(o.x, o.z) { 0.0 } else { fest(b.land, o.x, o.z) - b.hoehe(o.x, o.z) };
            }
        }
        if let Some(g) = self.gefecht.as_mut() {
            g.reste = Some(b.zerstoerung.reste());
        }
        if let Some(k) = self.karte.as_mut() {
            k.land_boden = Some(b);
        }
    }
}
