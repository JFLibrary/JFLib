//! What stands in a place: cities, towns, villages, hamlets, single houses in the wild.
//!
//! A town is planned in the order in which towns grow: its old centre with the market, the roads that lead to it from where the region's
//! roads come in, rings and quays; the faces between them are cut into quarters and these into blocks, street by street (teilen); a block is
//! divided into plots along its streets (parzellen), each quarter builds on them in its own way (viertel); works, stations, churches,
//! schools, parks, the barracks take blocks of their own (anlagen).
//!
//!   geo         plane geometry
//!   linien      the plane graph of streets and other lines, its faces
//!   ordnen      lines made into a street net: no two side by side, square junctions, no loose ends
//!   bogen       streets bend widely enough for a long lorry
//!   bahnstreifen the railway's strip kept free: streets cross it squarely, at gates
//!   suche       ways over the ground before there are streets
//!   teilen      a face cut into blocks
//!   strassen    the kinds of lines
//!   charakter   what makes this place different from all others
//!   gesicht     what a town's kind makes of its colours, storeys, blocks, rings, edge
//!   plan        a town's main lines by its kind
//!   stadt       a town from its lines to its last lamp
//!   dorf        villages and hamlets
//!   einzel      single sites
//!   parzellen   plots along streets
//!   hof         farms, estates
//!   hofraum     what lies between the houses: yards, gardens
//!   haus        buildings of several wings
//!   reihe       houses of a closed row, wall to wall
//!   viertel     how each quarter is built up
//!   anlagen     what takes a block or more of its own
//!   technik     the sizes of what stands in works, baths, yards
//!   betrieb     what a business does with its yard
//!   parken      car parks
//!   zufahrt     a drive to every row of bays, every gate, every paved yard
//!   versorgung  sewage works, switchyard, baths
//!   werke       works, port, railway, barracks
//!   stuetzpunkt a side's lesser base: runway, halls, quarters, ramp
//!   strassenbild trees, lamps, cars along streets; walls, bridges
//!   uferzone    quays, promenades, meadows along the water
//!   bau         what is taken, what may still stand where
//!   pruefen     what must hold for every place
//!   kahl        where paved ground, gravel, water has nothing on it

pub mod anlagen;
pub mod bahnstreifen;
pub mod bau;
pub mod baustelle;
pub mod betrieb;
pub mod boden;
pub mod bogen;
pub mod charakter;
pub mod dorf;
pub mod einzel;
pub mod geo;
pub mod gesicht;
pub mod haus;
pub mod hof;
pub mod hofraum;
pub mod kahl;
pub mod linien;
pub mod ordnen;
pub mod parken;
pub mod parzellen;
pub mod plan;
pub mod plaetze_pruefen;
pub mod pruefen;
pub mod reihe;
pub mod stadt;
pub mod strassen;
pub mod stuetzpunkt;
pub mod strassenbild;
pub mod suche;
pub mod technik;
pub mod teilen;
pub mod uferzone;
pub mod versorgung;
pub mod vorplatz;
pub mod viertel;
pub mod werke;
pub mod orte_pruefen;
pub mod zufahrt;
pub mod zweck;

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
    /// which way each of them comes in (units; missing: towards the middle)
    pub einwaerts: &'a [P],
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
    /// a base: the ways its own frame runs (Ort::lager_hin)
    pub lager: Option<(P, P)>,
    /// (a town) so much farther out it is built than its kind would be: how both sides of the land come to as many houses (orte::planen)
    pub weite: f32,
    /// (a town) the how manyth of its kind in the land it is
    pub nte: u8,
    /// hills of spoil that lie there already
    pub halden: &'a [crate::halden::Halde],
}

/// all that stands in a place: the same for the same order, whatever else happens
pub fn planen(a: &Auftrag) -> Bestand {
    match a.art {
        OrtArt::Platz => Bestand::default(),
        OrtArt::Stuetzpunkt => stuetzpunkt::planen(a),
        OrtArt::Grossstadt | OrtArt::Stadt => stadt::planen(a),
        OrtArt::Dorf | OrtArt::Weiler => dorf::planen(a),
        OrtArt::Einzel => einzel::planen(a),
    }
}
