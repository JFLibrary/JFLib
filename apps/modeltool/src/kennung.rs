// kennung -- (GAME2 before wave 5, S33) modeltool --stufen-kennung: the marks of the stages of a bake (build.rs: a hash over every
// source a stage's results can depend on), a line each: "skript HEX", "textur HEX", "zelle HEX", "fern HEX", "koll HEX", "bilder HEX",
// "glb HEX".  The bake's cache keys
// what a stage made with its mark, so a program built anew with the same sources behind a stage takes the stage's results over

use alloc::format;

/// (stage, its mark, the modules of this program behind it, the crates)
pub const STUFEN: [(&str, &str, &str, &str); 7] = [
    ("skript", env!("MODELTOOL_STUFE_SKRIPT"), env!("MODELTOOL_MODULE_SKRIPT"), env!("MODELTOOL_CRATES_SKRIPT")),
    ("textur", env!("MODELTOOL_STUFE_TEXTUR"), env!("MODELTOOL_MODULE_TEXTUR"), env!("MODELTOOL_CRATES_TEXTUR")),
    ("zelle", env!("MODELTOOL_STUFE_ZELLE"), env!("MODELTOOL_MODULE_ZELLE"), env!("MODELTOOL_CRATES_ZELLE")),
    ("fern", env!("MODELTOOL_STUFE_FERN"), env!("MODELTOOL_MODULE_FERN"), env!("MODELTOOL_CRATES_FERN")),
    ("koll", env!("MODELTOOL_STUFE_KOLL"), env!("MODELTOOL_MODULE_KOLL"), env!("MODELTOOL_CRATES_KOLL")),
    ("bilder", env!("MODELTOOL_STUFE_BILDER"), env!("MODELTOOL_MODULE_BILDER"), env!("MODELTOOL_CRATES_BILDER")),
    ("glb", env!("MODELTOOL_STUFE_GLB"), env!("MODELTOOL_MODULE_GLB"), env!("MODELTOOL_CRATES_GLB")),
];

/// modeltool --stufen-kennung [--mit-quellen]: the marks, with the modules and crates behind them
pub fn command(all: bool) -> i32 {
    for (n, h, m, c) in STUFEN {
        crate::out(&format!("{n} {h}\n"));
        if all {
            crate::out(&format!("  Module: {m}\n  Crates: {c}\n"));
        }
    }
    0
}
