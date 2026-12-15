// klang -- (wave 5) the town's sound: what happens in the game (its events, the sounds that happen once: Spiel::laute), what
// sounds as long as it is there (Spiel::dauerlaute) and the place itself (the market, the church, the birds), over lib/game's
// spatial audio
//
//   Klang    bild(..) once a frame with what the ticks since the last frame brought.  stumm: nothing is started, no device is
//            opened (every script's run, every test, offscreen pictures)
//
// (the seam only: wave 5's agent fills it in)

use alloc::vec::Vec;

use game::View;
use game2_core::spiel::{Ereignis, Spiel};
use game2_core::umfeld::Laut;

/// what the ticks since the last frame brought
#[derive(Clone, Debug, Default)]
pub struct Gehoert {
    pub ereignisse: Vec<Ereignis>,
    pub laute: Vec<Laut>,
}

impl Gehoert {
    /// after a tick
    pub fn nimm(&mut self, s: &Spiel) {
        self.ereignisse.extend_from_slice(&s.ereignisse);
        self.laute.extend_from_slice(&s.laute);
    }
}

pub struct Klang {
    pub stumm: bool,
}

impl Klang {
    pub fn neu(stumm: bool) -> Klang {
        Klang { stumm }
    }

    /// a frame: `spiel` None in the start menu, `laeuft` false while the game stands (the pause)
    pub fn bild(&mut self, _spiel: Option<&Spiel>, _laeuft: bool, _ohr: &View, _dt: f64, neu: &mut Gehoert) {
        neu.ereignisse.clear();
        neu.laute.clear();
    }
}
