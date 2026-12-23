//! The kinds of lines a plan knows: streets by their rank, and what is no street (edges, shores, tracks, walls).

use crate::typen::{Belag, Gassenart};

#[derive(Clone, Copy, Debug)]
pub struct Weg {
    pub art: Gassenart,
    /// half the carriageway, a pavement, what stays open beyond it (verge)
    pub halb: f32,
    pub gehweg: f32,
    pub saum: f32,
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

pub const HAUPT: u16 = 0;
pub const ALLEE: u16 = 1;
pub const RING: u16 = 2;
pub const GESCHAEFT: u16 = 3;
pub const SAMMEL: u16 = 4;
pub const MARKT: u16 = 5;
pub const GRUENDER: u16 = 6;
pub const GEWERBE: u16 = 7;
pub const WOHN: u16 = 8;
pub const GASSE: u16 = 9;
pub const ENGE: u16 = 10;
pub const STICH: u16 = 11;
pub const DORF: u16 = 12;
pub const DORFGASSE: u16 = 13;
pub const UFERSTR: u16 = 14;
pub const VILLA: u16 = 15;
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
    let w = |art, halb, gehweg, saum, belag, markiert, baum, laterne| Weg { art, halb, gehweg, saum, belag, markiert, baum, laterne };
    match typ {
        HAUPT => w(G::Hauptstrasse, 4.6, 2.2, 0.0, Asphalt, true, 0.0, 34.0),
        ALLEE => w(G::Allee, 5.4, 4.4, 0.0, Asphalt, true, 11.0, 32.0),
        RING => w(G::Allee, 6.6, 4.6, 0.6, Asphalt, true, 13.0, 34.0),
        GESCHAEFT => w(G::Hauptstrasse, 3.9, 2.6, 0.0, Pflaster, false, 0.0, 26.0),
        SAMMEL => w(G::Strasse, 3.7, 2.0, 0.3, Asphalt, false, 0.0, 38.0),
        MARKT => w(G::Strasse, 3.2, 2.4, 0.0, Kopfstein, false, 0.0, 26.0),
        GRUENDER => w(G::Strasse, 4.3, 2.9, 0.0, Pflaster, false, 0.0, 32.0),
        GEWERBE => w(G::Strasse, 3.9, 1.5, 1.2, Asphalt, false, 0.0, 48.0),
        WOHN => w(G::Strasse, 2.8, 1.5, 0.0, Asphalt, false, 0.0, 44.0),
        GASSE => w(G::Gasse, 2.6, 1.0, 0.0, Kopfstein, false, 0.0, 34.0),
        ENGE => w(G::Gasse, 2.3, 0.5, 0.0, Kopfstein, false, 0.0, 42.0),
        STICH => w(G::Gasse, 2.4, 0.7, 0.3, Pflaster, false, 0.0, 44.0),
        DORF => w(G::Hauptstrasse, 3.2, 1.3, 1.4, Asphalt, false, 0.0, 52.0),
        DORFGASSE => w(G::Gasse, 2.2, 0.0, 1.3, Asphalt, false, 0.0, 70.0),
        UFERSTR => w(G::Strasse, 3.1, 2.4, 0.0, Pflaster, false, 14.0, 30.0),
        VILLA => w(G::Allee, 3.4, 2.6, 0.0, Asphalt, false, 13.0, 42.0),
        FUSS => w(G::Fussweg, 1.3, 0.0, 0.8, Kies, false, 0.0, 0.0),
        FELDWEG => w(G::Zufahrt, 1.6, 0.0, 0.6, Kies, false, 0.0, 0.0),
        _ => w(G::Fussweg, 0.0, 0.0, 0.0, Erde, false, 0.0, 0.0),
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
        HAUPT | ALLEE | RING | GESCHAEFT => 2.0,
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
        HAUPT | GESCHAEFT | MARKT => 0,
        ALLEE | RING | DORF => 1,
        SAMMEL | GRUENDER | UFERSTR | GEWERBE | VILLA => 2,
        WOHN | GASSE | DORFGASSE => 3,
        ENGE | STICH => 4,
        _ => 9,
    }
}
