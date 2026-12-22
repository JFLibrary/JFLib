// fallschirm -- (Munster) loads out of a transport plane in the air: the ramp level, one after another over its edge, under parachutes to the ground
//
//   Ladung        what falls: a body, its mass, its half size.  Nothing here asks whether that is a vehicle or a pallet
//   Verzurrt      a load that stands tied down in a hold: whose it is (Wer), where in the plane's frame
//   Abwurf        one on its way: over the ramp, falling, hanging, on the ground
//   Fallschirme   all of them (Gefecht::schirme)
//
// Three places ask the owner of a load, all at the end of this file: `verzurrt` (what stands in a plane's hold), `losbinden` (it is no longer the
// hold's), `aufgesetzt` (it came down this hard).  Whoever brings another kind of load adds an arm of `Wer` to each of the three, and leaves the
// body alone while `Fallschirme::haelt` says so: no forces, no set_iso, no set_velocity.  After the landing it is given back with its layers, its
// weight and no speed.
use alloc::vec::Vec;

use physics::{BodyId, Iso, Simulation, Vec3};

use crate::gefecht::Gefecht;
use crate::panzer::Panzer;

/// what falls (m, kg)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladung {
    pub koerper: BodyId,
    pub masse: f64,
    /// half its size (across, up, along), the body's origin in the middle
    pub halb: Vec3,
    /// how high the body's origin is over what the load stands on (a vehicle: over its wheels' foot; a box: halb.y)
    pub hoch: f64,
    /// it stands on a drop platform (what has wheels or tracks); a pallet is its own
    pub plattform: bool,
    /// the layers and the mask the body has on the ground
    pub ebenen: (u32, u32),
}

/// whose a load is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wer {
    /// Gefecht::panzer
    Fahrzeug(usize),
    /// a piece of loose cargo, by its number
    Stueck(u32),
}

/// a load tied down in a hold
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verzurrt {
    pub wer: Wer,
    pub ladung: Ladung,
    /// the body in the plane's model frame
    pub rel: Iso,
}

/// one on its way
#[derive(Clone, Debug, PartialEq)]
pub struct Abwurf {
    pub nr: u32,
    pub wer: Wer,
    pub ladung: Ladung,
    /// it is on the ground: its body is its owner's again
    pub unten: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Fallschirme {
    pub abwuerfe: Vec<Abwurf>,
}

impl Fallschirme {
    /// a body that is on its way: nobody else moves it
    pub fn haelt(&self, koerper: BodyId) -> bool {
        self.abwuerfe.iter().any(|a| !a.unten && a.ladung.koerper == koerper)
    }
}

impl Panzer {
    /// it as a load
    fn als_ladung(&self) -> Ladung {
        let b = &self.bau;
        Ladung { koerper: self.koerper, masse: b.w.masse, halb: b.halb, hoch: b.mitte.y, plattform: true, ebenen: (crate::welt::EBENE_PANZER, crate::fracht::maske(b)) }
    }
}

// ---- the owners of the loads

impl Gefecht {
    /// what stands tied down in the hold of plane `k`
    pub fn verzurrt(&self, k: usize) -> Vec<Verzurrt> {
        self.panzer.iter().filter_map(|p| {
            let (_, rel) = p.fracht.filter(|f| f.0 == k)?;
            Some(Verzurrt { wer: Wer::Fahrzeug(p.nr), ladung: p.als_ladung(), rel })
        }).collect()
    }

    /// it is no longer the hold's (its weight the plane loses as it leaves, not here)
    pub fn losbinden(&mut self, wer: Wer) {
        match wer {
            Wer::Fahrzeug(i) => self.panzer[i].fracht = None,
            // (the loose cargo: nobody has any yet)
            Wer::Stueck(_) => {}
        }
    }

    /// it is down, `tempo` m/s fast as its platform met the ground (6 to 8 under open canopies)
    pub fn aufgesetzt(&mut self, _sim: &mut Simulation, wer: Wer, tempo: f64) {
        match wer {
            Wer::Fahrzeug(i) => self.panzer[i].hart_gelandet(tempo),
            Wer::Stueck(_) => {}
        }
    }
}
