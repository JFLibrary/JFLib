// verkehr -- (wave 5) the traffic on the roads: cars, carriages and carts on the plan's lanes
//
// (the seam only: wave 5's agent fills it in; leben.rs says what a part does)

use alloc::string::String;
use alloc::vec::Vec;

use game::save::{Reader, SaveError, Writer};
use game::story::Story;

use crate::ablauf::Summe;
use crate::leben::{Hand, Teil};
use crate::orte::Orte;
use crate::umfeld::{Dauerlaut, Hindernis, Umfeld};

#[derive(Clone, Debug, Default)]
pub struct Verkehr {}

impl Teil for Verkehr {
    const PREFIX: &'static str = "verkehr:";
    const TAG: [u8; 4] = *b"VERK";
    const VERSION: u16 = 1;
    type Stand = ();

    fn neu(_orte: &Orte, _h: &mut Hand<'_>) -> Verkehr {
        Verkehr {}
    }
    fn tick(&mut self, _u: &Umfeld<'_>, _h: &mut Hand<'_>) {}
    fn hindernisse(&self, _out: &mut Vec<Hindernis>) {}
    fn dauerlaute(&self, _out: &mut Vec<Dauerlaut>) {}
    fn benutzen(&mut self, _aktion: &str, _story: &mut Story) -> Option<String> {
        None
    }
    fn schreiben(&self, _w: &mut Writer) {}
    fn lesen(_r: &mut Reader<'_>, _version: u16) -> Result<(), SaveError> {
        Ok(())
    }
    fn uebernehmen(&mut self, _st: (), _h: &mut Hand<'_>) {}
    fn summe(&self, _s: &mut Summe) {}
}
