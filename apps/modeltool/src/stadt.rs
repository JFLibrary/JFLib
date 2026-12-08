// stadt -- (GAME2 wave 3b) the first quarter of game 2's town built into the program (apps/game2/content/stadt): its
// scene, the scripts of one house and of a row, their modules, and the style sample's modules they import (from the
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
    st!("plan_markt.jfs"),
    sp!("material.jfs"),
    sp!("haus_teile.jfs"),
    sp!("eckhaus_bau.jfs"),
    sp!("giebelhaus_bau.jfs"),
    sp!("ladenhaus_bau.jfs"),
    sp!("laterne_bau.jfs"),
];

/// import() for the built-in town
pub fn loader(path: &str) -> Result<String, String> {
    MODULES.iter().find(|m| m.0 == path).map(|m| String::from(m.1)).ok_or_else(|| String::from("die Datei gibt es nicht"))
}
