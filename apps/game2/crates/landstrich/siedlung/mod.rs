//! What stands in a place: cities, towns, villages, hamlets, single houses in the wild.
//!
//! A town is planned in the order in which towns grow: its old centre with the market, the roads that lead to it from where the region's
//! roads come in, rings and quays; the faces between them are cut into quarters and these into blocks, street by street (teilen); a block is
//! divided into plots along its streets (parzellen), each quarter builds on them in its own way (viertel); works, stations, churches,
//! schools, parks, the barracks take blocks of their own (anlagen).
//!
//!   geo         plane geometry
//!   linien      the plane graph of streets and other lines, its faces
//!   suche       ways over the ground before there are streets
//!   teilen      a face cut into blocks
//!   strassen    the kinds of lines
//!   charakter   what makes this place different from all others
//!   plan        a town's main lines by its kind
//!   stadt       a town from its lines to its last lamp
//!   dorf        villages and hamlets
//!   einzel      single sites
//!   parzellen   plots along streets
//!   hof         farms, estates
//!   haus        buildings of several wings
//!   viertel     how each quarter is built up
//!   anlagen     what takes a block or more of its own
//!   werke       works, port, railway, barracks
//!   strassenbild trees, lamps, cars along streets; walls, quays, bridges
//!   bau         what is taken, what may still stand where
//!   pruefen     what must hold for every place

pub mod anlagen;
pub mod bau;
pub mod boden;
pub mod charakter;
pub mod dorf;
pub mod einzel;
pub mod geo;
pub mod haus;
pub mod hof;
pub mod linien;
pub mod parzellen;
pub mod plan;
pub mod pruefen;
pub mod stadt;
pub mod strassen;
pub mod strassenbild;
pub mod suche;
pub mod teilen;
pub mod viertel;
pub mod werke;

use crate::orte::OrtArt;
use crate::typen::*;
use crate::Zone;
use alloc::vec::Vec;

/// what is to be planned: everything about the place's middle
pub struct Auftrag<'a> {
    pub seed: u64,
    pub art: OrtArt,
    /// None: what suits the ground
    pub typ: Option<Ortstyp>,
    pub radius: f32,
    /// where the region's roads end at its edge
    pub einfahrten: &'a [(P, Klasse)],
    /// the railway's lines through it or past it
    pub bahn: &'a [Vec<P>],
    pub hoehe: &'a dyn Fn(f32, f32) -> f32,
    /// neither water nor steep
    pub frei: &'a dyn Fn(f32, f32) -> bool,
    /// how far the shore is (< 0: in the water)
    pub wasser: &'a dyn Fn(f32, f32) -> f32,
    /// how far the edge of the nearest of the region's own ways is (roads that pass by, the railway): nothing is put on them
    pub wege: &'a dyn Fn(f32, f32) -> f32,
    pub zone: Zone,
    pub einwohner: u32,
    /// the part of the country: its places build alike
    pub gegend: u32,
}

/// all that stands in a place: the same for the same order, whatever else happens
pub fn planen(a: &Auftrag) -> Bestand {
    match a.art {
        OrtArt::Platz => Bestand::default(),
        OrtArt::Grossstadt | OrtArt::Stadt => stadt::planen(a),
        OrtArt::Dorf | OrtArt::Weiler => dorf::planen(a),
        OrtArt::Einzel => einzel::planen(a),
    }
}
