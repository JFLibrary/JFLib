//! The kinds of lines a plan knows: streets by their rank, and what is no street (edges, shores, tracks, walls).

use crate::typen::{Belag, Gassenart};

/// a kind of street across: from its middle outwards
#[derive(Clone, Copy, Debug)]
pub struct Weg {
    pub art: Gassenart,
    /// half the carriageway with its strips for parked cars, a pavement (with its strip of green), what stays open beyond it (verge)
    pub halb: f32,
    pub gehweg: f32,
    pub saum: f32,
    /// a strip of green at the kerb, half of one in the middle, strips for parked cars at the right, the left kerb
    pub gruen: f32,
    pub mitte: f32,
    pub parken: [f32; 2],
    pub belag: Belag,
    pub markiert: bool,
    /// a tree every so many metres on both sides (0: none)
    pub baum: f32,
    /// a lamp every so many metres
    pub laterne: f32,
}

impl Weg {
    /// from its middle to where plots begin
    pub fn flucht(&self) -> f32 {
        self.halb + self.gehweg + self.saum
    }
}

/// a city's great roads: two lanes each way, green between them
pub const MAGISTRALE: u16 = 0;
pub const HAUPT: u16 = 1;
pub const ALLEE: u16 = 2;
pub const RING: u16 = 3;
pub const GESCHAEFT: u16 = 4;
pub const SAMMEL: u16 = 5;
pub const MARKT: u16 = 6;
pub const GRUENDER: u16 = 7;
pub const GEWERBE: u16 = 8;
pub const WOHN: u16 = 9;
pub const GASSE: u16 = 10;
pub const ENGE: u16 = 11;
pub const STICH: u16 = 12;
pub const DORF: u16 = 13;
pub const DORFGASSE: u16 = 14;
pub const UFERSTR: u16 = 15;
pub const VILLA: u16 = 16;
/// from here on nothing fronts on a line
pub const KEINE: u16 = 32;
pub const FUSS: u16 = 32;
pub const FELDWEG: u16 = 33;
/// from here on they are no ways at all
pub const KEIN_WEG: u16 = 40;
pub const RAND: u16 = 40;
pub const UFER: u16 = 41;
pub const GLEIS: u16 = 42;
pub const MAUER: u16 = 43;
pub const GRENZE: u16 = 44;

pub fn weg(typ: u16) -> Weg {
    use Belag::*;
    use Gassenart as G;
    let w = |art, halb, gehweg, saum, belag, baum, laterne| Weg { art, halb, gehweg, saum, gruen: 0.0, mitte: 0.0, parken: [0.0; 2], belag, markiert: false, baum, laterne };
    match typ {
        MAGISTRALE => Weg { gruen: 1.7, mitte: 1.2, markiert: true, ..w(G::Hauptstrasse, 8.0, 4.4, 0.0, Asphalt, 14.0, 34.0) },
        HAUPT => Weg { markiert: true, ..w(G::Hauptstrasse, 5.2, 3.0, 0.0, Asphalt, 0.0, 34.0) },
        ALLEE => Weg { gruen: 1.8, parken: [2.1; 2], markiert: true, ..w(G::Allee, 5.4, 4.8, 0.0, Asphalt, 11.0, 32.0) },
        RING => Weg { gruen: 1.8, mitte: 1.5, markiert: true, ..w(G::Allee, 8.2, 4.8, 0.6, Asphalt, 13.0, 34.0) },
        GESCHAEFT => w(G::Hauptstrasse, 4.0, 3.2, 0.0, Pflaster, 0.0, 26.0),
        SAMMEL => Weg { parken: [2.1; 2], ..w(G::Strasse, 5.2, 2.5, 0.3, Asphalt, 0.0, 38.0) },
        MARKT => w(G::Strasse, 3.5, 2.6, 0.0, Kopfstein, 0.0, 26.0),
        GRUENDER => Weg { parken: [2.1; 2], ..w(G::Strasse, 5.1, 3.2, 0.0, Pflaster, 0.0, 32.0) },
        GEWERBE => w(G::Strasse, 4.3, 2.0, 1.2, Asphalt, 0.0, 48.0),
        WOHN => Weg { parken: [2.0, 0.0], ..w(G::Strasse, 4.0, 2.0, 0.0, Asphalt, 0.0, 44.0) },
        GASSE => w(G::Gasse, 2.9, 1.4, 0.0, Kopfstein, 0.0, 34.0),
        ENGE => w(G::Gasse, 2.6, 0.9, 0.0, Kopfstein, 0.0, 42.0),
        STICH => w(G::Gasse, 3.0, 1.3, 0.3, Pflaster, 0.0, 44.0),
        DORF => w(G::Hauptstrasse, 4.2, 1.8, 1.2, Asphalt, 0.0, 52.0),
        DORFGASSE => w(G::Gasse, 2.8, 0.0, 1.4, Asphalt, 0.0, 70.0),
        UFERSTR => w(G::Strasse, 4.0, 2.6, 0.0, Pflaster, 14.0, 30.0),
        VILLA => w(G::Allee, 4.0, 3.0, 0.0, Asphalt, 13.0, 42.0),
        FUSS => w(G::Fussweg, 1.5, 0.0, 0.8, Kies, 0.0, 0.0),
        FELDWEG => w(G::Zufahrt, 1.8, 0.0, 0.6, Kies, 0.0, 0.0),
        _ => w(G::Fussweg, 0.0, 0.0, 0.0, Erde, 0.0, 0.0),
    }
}

/// from a line to where a block begins beside it
pub fn flucht(typ: u16) -> f32 {
    match typ {
        UFER => 1.0,
        GLEIS => 1.5,
        MAUER => 2.5,
        RAND | GRENZE => 0.0,
        t => weg(t).flucht(),
    }
}

/// how strongly the streets beside it follow it
pub fn gewicht(typ: u16) -> f32 {
    match typ {
        MAGISTRALE | HAUPT | ALLEE | RING | GESCHAEFT => 2.0,
        MARKT => 1.6,
        UFER | UFERSTR | GLEIS => 1.5,
        RAND => 0.25,
        FUSS | FELDWEG => 0.6,
        _ => 1.0,
    }
}

/// how gladly a front looks onto it (the first in turn at a corner)
pub fn rang(typ: u16) -> u8 {
    match typ {
        MAGISTRALE | HAUPT | GESCHAEFT | MARKT => 0,
        ALLEE | RING | DORF => 1,
        SAMMEL | GRUENDER | UFERSTR | GEWERBE | VILLA => 2,
        WOHN | GASSE | DORFGASSE => 3,
        ENGE | STICH => 4,
        _ => 9,
    }
}

/// the old centres' lanes: junctions may lie closer to each other than elsewhere
pub fn eng(typ: u16) -> bool {
    matches!(typ, GASSE | ENGE | MARKT | GESCHAEFT)
}

/// so far from the water a junction of such a street must be: its corners are round before a bridge begins
pub fn ufernah(typ: u16) -> f32 {
    if typ < KEINE { weg(typ).halb + weg(typ).gehweg + 8.0 } else { 0.0 }
}
