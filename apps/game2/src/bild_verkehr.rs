// bild_verkehr -- (wave 5) the traffic and the tram in the scene (szene.rs)
//
//   Stand    what a tick shows of them: taken from the game after each tick (von), between two ticks for a frame (zwischen)
//   Teile    their meshes, materials and instances on the GPU; setzen puts them where a Stand says, once a frame
//
// (the seam only: wave 5's agent fills it in)

use alloc::string::String;

use game2_core::spiel::Spiel;
use render3d::{Renderer, Scene};

use crate::welt::Welt;

#[derive(Clone, Debug, Default)]
pub struct Stand {}

impl Stand {
    pub fn von(_s: &Spiel) -> Stand {
        Stand {}
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(_a: &Stand, b: &Stand, _k: f64) -> Stand {
        b.clone()
    }
}

pub struct Teile {}

impl Teile {
    /// the vehicles of the traffic and the tram (the baked world only: the replica draws none)
    pub fn neu(_r: &mut Renderer, _s: &mut Scene, _welt: &Welt) -> Result<Teile, String> {
        Ok(Teile {})
    }

    /// `takt`: the game's time in ticks, between two ticks a fraction (what moves by itself follows it: wheels, gaits)
    pub fn setzen(&mut self, _r: &mut Renderer, _s: &mut Scene, _st: &Stand, _takt: f64) -> gpu::Result<()> {
        Ok(())
    }
}
