// pflanzen -- (GAME2 wave 4b) game 2's plants built into the program (apps/game2/content/pflanzen): the model files of the
// trees, the bush, hedge and grass, the script of one plant by kind and seed (pflanze.jfs) and their modules, so the checks
// (group pflanzen) run them on every target, the browser included.  The names are the files' paths in the repository: the
// scripts import as they do from the files.

use alloc::string::String;

macro_rules! pf {
    ($f:literal) => {
        (concat!("apps/game2/content/pflanzen/", $f), include_str!(concat!("../../game2/content/pflanzen/", $f)))
    };
}

/// the model files: a tree of each kind, the bush with a hedge and grass
pub const MODELLE: &[(&str, &str)] = &[pf!("linde.jfs"), pf!("kastanie.jfs"), pf!("platane.jfs"), pf!("apfel.jfs"), pf!("birne.jfs"), pf!("busch_modell.jfs")];
/// one plant by kind and seed (park.rs builds its variants with it)
pub const PFLANZE: (&str, &str) = pf!("pflanze.jfs");

/// the modules they import
pub const MODULES: &[(&str, &str)] = &[pf!("zufall.jfs"), pf!("arten.jfs"), pf!("baum.jfs"), pf!("busch.jfs"), pf!("pflanzen.jfs")];

/// import() for the built-in plants
pub fn loader(path: &str) -> Result<String, String> {
    MODULES.iter().find(|m| m.0 == path).map(|m| String::from(m.1)).ok_or_else(|| String::from("die Datei gibt es nicht"))
}
