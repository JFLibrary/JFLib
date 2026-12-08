// stilprobe -- (GAME2 wave 2c) the style sample of game 2 built into the program (apps/game2/content/stilprobe): the
// asset scripts and their modules, so the checks (group stilprobe) and the checksum run them on every target, the
// browser included.  The scripts are the content; modeltool only runs them.

use alloc::string::String;

macro_rules! sp {
    ($f:literal) => {
        ($f, include_str!(concat!("../../game2/content/stilprobe/", $f)))
    };
}

/// the asset scripts (each a model of its own; strassenecke.jfs is the whole scene)
pub const ASSETS: &[(&str, &str)] = &[
    sp!("giebelhaus.jfs"),
    sp!("eckhaus.jfs"),
    sp!("ladenhaus.jfs"),
    sp!("strasse.jfs"),
    sp!("laterne.jfs"),
    sp!("auto.jfs"),
    sp!("figur.jfs"),
    sp!("strassenecke.jfs"),
];

/// the modules they import
pub const MODULES: &[(&str, &str)] = &[
    sp!("material.jfs"),
    sp!("haus_teile.jfs"),
    sp!("giebelhaus_bau.jfs"),
    sp!("eckhaus_bau.jfs"),
    sp!("ladenhaus_bau.jfs"),
    sp!("strasse_bau.jfs"),
    sp!("laterne_bau.jfs"),
    sp!("auto_bau.jfs"),
    sp!("figur_bau.jfs"),
];

/// import() for the built-in style sample
pub fn loader(path: &str) -> Result<String, String> {
    MODULES.iter().find(|m| m.0 == path).map(|m| String::from(m.1)).ok_or_else(|| String::from("die Datei gibt es nicht"))
}
