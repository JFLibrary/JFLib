// stadt -- (GAME2 wave 3b, 4c) game 2's town built into the program (apps/game2/content/stadt): the market quarter of the
// plan (GameCAD's export citymap.jfs, wave 4c), the scripts of one house, of a row and of a special building alone, their
// modules, and the style sample's modules they import (from the
// folder beside, ../stilprobe, which stadt/importe.txt shares), so the checks (group stadt) and the third checksum line
// run them on every target, the browser included.  The names are the files' paths in the repository: the scripts import
// as they do from the files (run.rs: import_allowed, SHARED_FILE).

use alloc::string::String;

macro_rules! st {
    ($f:literal) => {
        (concat!("apps/game2/content/stadt/", $f), include_str!(concat!("../../game2/content/stadt/", $f)))
    };
}

macro_rules! sp {
    ($f:literal) => {
        (concat!("apps/game2/content/stilprobe/", $f), include_str!(concat!("../../game2/content/stilprobe/", $f)))
    };
}

/// the market quarter (the scene)
pub const SCENE: (&str, &str) = st!("markt.jfs");
/// one house of the grammar from parameters
pub const HAUS: (&str, &str) = st!("haus_einzeln.jfs");
/// a row of houses wall to wall
pub const REIHE: (&str, &str) = st!("reihe.jfs");
/// (GAME2 lettering) every kind of sign (schild.jfs) at a wall, with texts that show the rules
pub const SCHILDER: (&str, &str) = st!("schilder.jfs");
/// (GAME2 wave 4c) one special building of the plan alone (--param art=town_hall, church, ...)
pub const EINZEL: (&str, &str) = st!("einzelstueck.jfs");
/// (game 2 after wave 4, S16) the rules of the check for bare walls (walls.rs)
pub const WAENDE: (&str, &str) = st!("waende.txt");
/// (game 2 before wave 5, S29) the three forms of wall anchors on fire walls (splint, S, X), one tall house each
pub const MAUERANKER: (&str, &str) = st!("maueranker.jfs");

/// the modules they import, the declaration of the shared folder among them
pub const MODULES: &[(&str, &str)] = &[
    st!("importe.txt"),
    st!("zufall.jfs"),
    st!("schild.jfs"),
    st!("farben.jfs"),
    st!("dach.jfs"),
    st!("fassade.jfs"),
    st!("haus.jfs"),
    st!("strassen.jfs"),
    st!("moebel.jfs"),
    st!("bahn.jfs"),
    st!("citymap.jfs"),
    st!("stadtplan.jfs"),
    st!("boden.jfs"),
    st!("stadt_bau.jfs"),
    // (game 2 before wave 5, S33) the two halves of building the town: what the plan says, what is built; the places without the plan
    st!("stadt_planen.jfs"),
    st!("stadt_auftrag.jfs"),
    st!("bezug.jfs"),
    st!("einzel_plan.jfs"),
    st!("einzel.jfs"),
    st!("rathaus.jfs"),
    st!("kirche.jfs"),
    st!("bahnhof.jfs"),
    st!("bruecke.jfs"),
    st!("innen.jfs"),
    st!("muehle.jfs"),
    // (game 2 after wave 4, S16) the yards behind the houses and the hamlet Erlenried; the rules of the wall check
    st!("hof.jfs"),
    st!("weiler.jfs"),
    st!("waende.txt"),
    // (the terrain wave) the ground under the town: its heights, a house on a slope, the river's banks; the castle's places
    st!("gelaende.jfs"),
    st!("gelaende_daten.jfs"),
    st!("hang.jfs"),
    st!("ufer.jfs"),
    st!("schloss_masse.jfs"),
    ("apps/game2/content/spiel/schloss_orte.jfs", include_str!("../../game2/content/spiel/schloss_orte.jfs")),
    sp!("material.jfs"),
    sp!("haus_teile.jfs"),
    sp!("eckhaus_bau.jfs"),
    sp!("giebelhaus_bau.jfs"),
    sp!("ladenhaus_bau.jfs"),
    sp!("laterne_bau.jfs"),
];

/// import() for the built-in town (its trees from the built-in plants, wave 4b: stadt/importe.txt shares ../pflanzen)
pub fn loader(path: &str) -> Result<String, String> {
    match MODULES.iter().find(|m| m.0 == path) {
        Some(m) => Ok(String::from(m.1)),
        None => crate::pflanzen::loader(path),
    }
}
