// bild_land/wald -- the woods, and every tree that stands outside of a place
//
//   waldung    the single trees about the eye, square by square: near by whole models, farther off their pictures (landstrich's baeume.rs says
//              where each stands, ../baeume/ what it looks like)
//   dach       beyond them, and between their crowns: the roof of crowns, stand by stand
//   kleines    what lies on the ground: stumps, logs, stacks of timber, boulders; bales and fences on the fields
//   strom      squares worked out on the pool's threads

pub mod dach;
pub mod kleines;
pub mod strom;
pub mod waldung;

use alloc::vec;
use alloc::vec::Vec;

use super::{Stoff, Stoffbild};
use crate::bild_weite as weite;

const M: u8 = 3;
/// what the roof over the airfields' own woods is made of
pub const DACH: Stoff = Stoff(M, 0);

pub fn stoffe() -> Vec<Stoffbild> {
    vec![Stoffbild::bild(weite::N, weite::textur(0))]
}
