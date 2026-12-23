// sanitaet_hud -- (Munster) what the player reads at an ambulance (game2_core/sanitaet.rs); ecken.rs and tasten.rs draw it
//
//   hinweis   on foot beside it: the key for its doors and its stretcher, or why the stretcher stays in
//   zeilen    bottom left: the blue lights, the doors, the stretcher
//   tasten    its keys on the sheet

use alloc::string::String;
use alloc::vec::Vec;

use game2_core::panzer::Panzer;
use game2_core::spiel::{Modus, Spiel};

use crate::hud::{Griff, GELB, HELL};
use crate::texte::t;

/// one hint at the bottom
pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    let g = s.gefecht.as_ref().filter(|_| s.modus == Modus::ZuFuss)?;
    let p = &g.panzer[g.am_sanitaetswagen(&s.sim, s.figur.position)?];
    let mut v = alloc::vec![Griff::neu("T", crate::slt_hud::stick(s), if p.offen { "Türen und Trage schließen" } else { "Türen und Trage öffnen" })];
    if p.offen && p.trage_wartet && p.trage_drin() {
        v.push(Griff::wort(t("Für die Trage ist hinten kein Platz.")));
    }
    Some(v)
}

/// in the state's corner, under what is hurt
pub fn zeilen(p: &Panzer) -> Vec<(String, u32)> {
    let mut v = Vec::new();
    if p.bau.sanitaet.is_none() || p.zerstoert() {
        return v;
    }
    if p.leuchtet {
        v.push((t("Blaulicht an"), HELL));
    }
    if !p.trage_drin() {
        v.push((t(if p.trage_draussen() { "Trage draußen" } else { "Die Trage fährt" }), GELB));
    } else if p.offen {
        v.push((t("Türen offen"), GELB));
    }
    v
}

/// its keys for the sheet
pub fn tasten(s: &Spiel, p: &Panzer) -> Vec<Griff> {
    if p.bau.sanitaet.is_none() {
        return Vec::new();
    }
    alloc::vec![Griff::neu("T", crate::slt_hud::stick(s), "Türen und Trage"), Griff::neu("X", "RS_drücken", "Blaulicht")]
}
