// game2 -- Spiel 2 (working name), wave 4a (docs/GAME2.md): a small town in the summer of 1912 in the third person.  The
// great-uncle's workshop at the market, a coachman's pocket watch to repair, the creditor, the uncle's old car.  Windows,
// Linux and macOS (S7: the desktop first).
//
//   game2                          the window: start menu, the game, pause (save, load, quit) (src/app.rs)
//   game2 --welt DIR               the baked world from DIR (default: game2-welt beside the program;
//                                  python apps/game2/tools/welt.py bakes it; (S31) the window takes game2-stadt there
//                                  first, the whole town, when welt.py --stadt baked it: src/welt.rs)
//   game2 --beobachten             (before wave 5, S33) the world on the disk is watched: when welt.py baked it anew, the cells
//                                  that changed take the place of the old ones in the running game (src/frisch.rs)
//   game2 --welt WELT --tausch-bilder DIR   (S33) the same offscreen: a picture, a wait for a new bake of WELT, the picture after it
//   game2 --ohne-leben             (wave 5) the whole town without its traffic, tram and people; --stumm: without sound
//   game2 --bankbilder DIR [--nur taschenuhr,laden]   (wave 5) the workshop's bench offscreen: every device closed, opened, running
//   game2 --klang DIR              (wave 5) every sound, the lasting sources and seven scenes as WAV files with liste.txt:
//                                  nothing is played (src/klang/dateien.rs)
//   game2 --leute-bilder DIR       (wave 5) the town's people offscreen: every kind, their walks, the market, a street, a lane
//                                  (--nur NAME, --messen: what they cost) (src/leute_bilder.rs)
//   game2 --hoehenbau OUT ..       (the terrain wave) the ground's grids from the approved points and the plan (tools/gelaende.py calls it)
//   game2 --wegebau OUT ..         (wave 5) the people's ways from the plan and the baked town (tools/wege.py calls it)
//   game2 --modell-fertig NAME,..   (Munster) vehicles' models made ready to be read fast (tools/munster.py; (L2) fertig.cell,
//                                  a fertig.bin of a bake from before made into one; --fertig-bin: a fertig.bin as before)
//   game2 --munster-bilder DIR [--nur NAME,..], --munster-schlacht [--sekunden S]   (Munster) the training area (src/t_munster.rs)
//   game2 --landstrich [SEED]      the training area with the region of 100 x 60 km round it and its second airfield (crate landstrich)
//   game2 --bodenkarte DIR --landstrich [SEED] --ort NAME:X,Z --je METRES[,..]   pieces of the region's ground from above, without a GPU (bild_land/karte)
//   game2 --landkarte DIR --landstrich [SEED] [--ort X,Z,WIDTH] [--breite PIXELS]   the region (or a piece of it) as a map, what is in it in numbers
//   game2 --landstrich-bilder DIR --landstrich [SEED] [--nur NAME,..]   that region in pictures (src/t_landstrich.rs)
//   game2 --landstrich-bilder DIR --landstrich [SEED] --flug [ART]   from one airfield to the other, what a frame costs on the way
//   game2 --munster-bilder DIR --nur soldat[_WAFFE] [--uniform ru_mg]   (military wave 2) the soldier with each weapon (src/t_soldat_bilder.rs)
//   game2 --visiere FILE [--nur NAME,..]   (military round 3) every seat's view and every weapon against its sight as a table (src/t_visiere.rs)
//   game2 --munster-bilder DIR --nur schiessbahn[_NN_NAME] [--zeit daemmerung]   (military round 3) the infantry's range (src/t_schiessbahn_bilder.rs)
//   game2 --autos-bilder DIR [--zivil DIR] [--nur bogen,film,wracks,stufen] [--art NAME,..]   (the region) the cars that were left behind (src/t_autobilder.rs)
//   game2 --arme-bilder DIR [--nur g95,fernglas] [--uniform us_mg] [--uniformen] [--messen]   (2026-12-29) the player's own hands on his weapons (src/t_arme_bilder.rs)
//   game2 --rauch-bilder DIR [--nur NAME,..]   (engine wave 1) smoke, dust and fire over time, twelve moments a sheet (src/t_rauch.rs)
//   game2 --schornsteine FILE       (engine wave 1) where the chimneys' tops are in the baked town (src/stadtrauch.rs)
//   game2 --abend                  the evening light instead of the morning's
//   game2 --klasse hoch|mittel|niedrig|software   (engine wave 1) drawn as on a GPU of that class
//   game2 --zeit morgen|mittag|abend|daemmerung, --wetter klar|dunstig|nebel   (engine wave 1) the training area's time of day and weather
//                                  (its pause menu changes them; also with --munster-bilder) (src/luft.rs)
//   game2 --belichtung X           (engine wave 1) this exposure instead of the light's own (src/luft.rs, Licht::stufe)
//   game2 --lade-bremse N          (2026-12-22) a slow machine, played: only every Nth picture looks for new cells (offscreen, for tests)
//   game2 --check [--quick]        every test group without a window; exit code 1 on a failure.  --teil NAME: the groups of one part
//                                  (TEILE; tests/check.uis, check_*.uis: the suite runs them side by side)
//   game2 --test NAME[,NAME]       groups: daten gang spiel kamera speichern welt menu bild grenzen tausch
//                                  (wave 5) verkehr passanten reparatur klang leben (--ganz: longer), boden auto takt
//                                  (Munster) panzer flug jet munster anhaenger, (military wave 1) militaer, (military round 3) schiessbahn, (wave 5, part 2) fahrten, spectator
//   game2 --sums                   the checksums of the scripted play: "game2 sums nachbau=.. values=.." (the replica
//                                  of the market) and, with the baked world, "game2 sums welt=.."; the same on every target
//   game2 --bilder DIR             pictures of the scripted play offscreen (third person on the market, the workshop
//                                  inside, the car; morning and evening) (src/bilder.rs)
//   game2 --fahrten-bilder DIR [--nur NAME,..]   (wave 5, part 2) the errands, the taxi, the tram shift (src/bilder_fahrten.rs)
//   game2 --verkehr-bilder DIR [--nur NAME,..]   (wave 5) pictures of the tram and the traffic offscreen (src/bilder_verkehr.rs)
//   game2 --bench                  the frame's time offscreen at 1920 x 1080 (src/messung.rs): the quarter loading as in the
//                                  window (with and without the textures' budget), three views, the scripted play; CPU and
//                                  the GPU's passes per frame, the slowest frames
//   game2 --ao-voll                (with --bilder, --bench) the ambient occlusion at full resolution as until S19
//   game2 --bench --bench-teil stadt  (before wave 5) walking, driving and flying along the tram line through the town
//   game2 --ruhe DIR [--ruhe-teil orte,ursachen,streifen,bewegt,zeit]   (2026-12-15) how calm the picture is while one walks,
//                                  against a reference of many samples a pixel (src/ruhe.rs)
//   game2 --bewegung DIR [--nur NAME,..] [--rate 55,82.5]   (2026-12-23) the picture while the view turns, while one walks, drives and
//                                  fires on the training area: how sharp and how calm, against a reference (src/bewegung.rs)
//   game2 --mitschnitt DIR --stumm [--bilder-je N]   (2026-12-23) the game in its real window, played by itself on the training area: the
//                                  pictures as the window gets them, how many a second, what they cost (src/mitschnitt.rs)
//   game2 --takt-fenster [FILE]     (2026-12-16) the pacing of the pictures measured in a real window of its own, no game (the
//                                  suite's, tests/takt.uis: src/taktfenster.rs)
//   game2 --kanten zeitlich|fxaa|aus, --anisotropie N   (2026-12-16) the anti-aliasing and the textures' filter in place of the GPU's own
//   game2 --ansichten DIR [--gegen DIR2]   (foundation round) the town from sixteen places, compared with other pictures of them
//                                  (src/ansichten.rs)
//   game2 --behalten               (S31) the CPU's copies of the cells' meshes and textures stay (as until S31)
//   game2 --nah R                  (S35) full detail up to R metres instead of 80
//   game2 --rate N                 (S35) N pictures a second in the window at most instead of 80 (takt.rs; 0: as many as the display shows)
//   game2 --schritt [--nur fuss,leopard,gefecht], --schritt --summe [--nur gefecht,zuschauer,platz]   what a tick of the training area costs, part by part; a
//                                  fight's checksum second by second (src/schritt.rs)
//   game2 --speicher [--ohne-gpu]  (S35) what the game holds in memory and on the GPU, loaded at the market (src/ledger.rs)
//   game2 --ecken [--munster WORLD] [--nur NAME,..]   (L3, B8) what 16 bytes a vertex do to the vehicles' models: errors, seams, gaps, bytes
//                                  (src/fuhrpark/ecken.rs); --ecken32 in any run: their vertices in 32 bytes as before, to compare
//   game2 --munster-bilder DIR --nur zeichnen, --bench --bench-teil stadt --bench-detail   (L1) what a frame spends pass by pass; with
//                                  --nur soldat_NAME --bench-detail beside a soldier with that weapon and at his eye
//                                  (--waffen-voll: the weapons after J4FF's models without their levels of detail, to compare pictures)
//                                  (src/im_bild.rs); with --bench-kaskaden-wechsel A,B,C,D the cascades' rhythm against every frame
//   game2 --fahrwerk NAME|alle     (military wave 3) how a wheeled vehicle ("jeep") drives, in numbers: bends, slalom, braking, obstacles, slopes,
//                                  the heath under random keys, as Markdown (src/t_fahrwerk.rs); --masse FILE: with these data (a
//                                  NAME_masse.jfs) instead of those built in
//   game2 --mip-strom              (L1; L2, R2) Munster's vehicle textures only as large as they are seen (fuhrpark.rs MipStrom); off by
//                                  default (docs/ENGINE_LEISTUNG.md "Umsetzung L2: Speicher")
//   game2 --kaskaden-takt A,B,C,D   (L1, a prototype) cascade k drawn every k-th number's frame (render3d's set_cascade_every)
//   game2 --dreiecke-mal N         (L1, a stress test) the near pieces' meshes with 4^N times their triangles
//
// The parts: game2_core (crates/game2_core: places, gait, story, the state and its tick, saves, the scripted play), the
// baked world on disk (welt.rs), the scene (szene.rs: render3d in a ui.gpu_view or offscreen), the window (app.rs), the
// pictures and the measurement (bilder.rs), the tests (t_*.rs).
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

mod ansichten;
mod app;
mod belichtung;
mod bewegung;
mod mitschnitt;
mod bild_bank;
mod bild_belag;
mod bild_fahrten;
mod bild_leute;
mod bild_munster;
mod bild_tal;
mod bild_krater;
mod bild_kaserne;
mod bild_drohnen;
mod drohnen_hud;
mod bild_ladung;
mod bild_raeumen;
mod bild_flugplatz;
mod bild_fallschirm;
mod bild_jet;
mod bild_land;
mod bild_weite;
mod bild_wasser;
mod jet_hud;
mod kapitel_bilder;
mod kapitel_text;
mod bild_zug;
mod zwischen;
mod bild_panzer;
mod bild_arme;
mod bild_handwaffe;
mod bild_fernglas;
mod fernglas_hud;
mod feuerkarte;
mod handwaffe_hud;
mod bild_schiessbahn;
mod bild_tieflader;
mod bild_sanitaet;
mod sanitaet_hud;
mod sanplatz;
mod schiessbahn_hud;
mod bild_autowolken;
mod bild_rauch;
mod bild_verkehr;
mod bilder;
mod bilder_fahrten;
mod bilder_verkehr;
mod ecken;
mod frisch;
mod im_bild;
mod flug_hud;
mod fahrten_hud;
mod fuhrpark;
mod geschuetz_hud;
mod hud;
mod hud_mini;
mod klang;
mod kraut;
mod ledger;
mod leute_bilder;
mod luft;
mod mannschaft;
mod mast_hud;
mod messung;
mod militaer;
mod panzer_hud;
mod ruhe;
mod ruhe_fenster;
mod ruhe_maus;
mod schloss_bilder;
mod schritt;
mod stoppuhr;
mod schloss_zeigen;
mod schwertransport;
mod slt_hud;
mod pegasus_hud;
mod schirme;
mod spielerkarte;
mod spuren;
mod stadtrauch;
mod stadtplan;
mod szene;
mod tasten;
mod abwurf_hud;
mod raeum_hud;
mod wasser_hud;
mod raeumplatz;
mod kran_hud;
mod bild_container;
mod container_hud;
mod containerplatz;
mod t_container;
mod t_containerplatz;
mod t_container_kran;
mod abschlepp_hud;
mod kranplatz;
mod schwimmplatz;
mod bergeplatz;
mod t_raeumen;
mod t_abwurf;
mod t_abwurf_bilder;
mod t_raeumen_bilder;
mod t_schwimmen_bilder;
mod t_fluss_bilder;
mod t_anhaenger;
mod t_tieflader;
mod t_abschleppen;
mod t_abschleppen_bilder;
mod t_tieflader_bilder;
mod t_schwimmen;
mod t_tieflader_hof;
mod t_sanitaet;
mod t_sanitaet_bilder;
mod t_c5;
mod t_drohnen_bilder;
mod t_drohnenkisten;
mod t_drohnenflug;
mod t_ladung;
mod t_kran;
mod t_lasten;
mod t_versorgung;
mod takt;
mod taktfenster;
mod t_arme;
mod t_arme_bilder;
mod t_autobilder;
mod t_autoland;
mod t_fahrbilder;
mod t_fahrzeugbilder;
mod t_land_autos;
mod t_land_fahren;
mod t_autos;
mod t_gefahren;
mod t_auto;
mod t_boden;
mod t_schloss;
mod t_daten;
mod t_fahrten;
mod t_schicht;
mod t_tag;
mod t_gelaende;
mod t_umschau;
mod t_rundgang;
mod t_grenzen;
mod t_hud;
mod t_kamera;
mod t_kapitel;
mod t_kapitel_stadt;
mod t_klang;
mod t_leben;
mod t_menu;
mod t_militaer;
mod t_feld_bilder;
mod t_flug;
mod t_jet;
mod t_jet_bilder;
/// (L3, B1) a vehicle's surfaces, to compare two bakes
mod t_muster_bilder;
// ((L3, B8) the same vehicles from very near and in slow drives: their vertices in 16 bytes against 32)
mod t_ecken_bilder;
/// (Munster) the reconnaissance plane: its flight, its cabin, its desks
mod t_aufklaerung;
mod t_awacs;
mod t_awacs_bilder;
mod t_pegasus;
mod t_pflanzen_bilder;
mod t_pegasus_bilder;
mod t_krater;
mod t_gefecht;
mod t_handwaffen;
mod landkarte;
mod land_hud;
mod land_lager;
mod bild_fahnen;
mod t_baeume;
mod t_baumfilm;
mod t_laden;
mod t_landstrich;
mod t_dingbild;
mod t_hausbild;
mod t_innen;
mod t_malen;
mod t_stadtrundgang;
mod t_spectator;
mod t_strassen;
mod t_wege_bilder;
mod t_land_boden;
mod t_land_haus;
mod t_land_wand;
mod t_land_schliff;
mod t_land_waende;
mod t_land_rand;
mod t_aufbau;
mod t_betreten;
mod t_hallen;
mod t_gehen;
mod t_grundriss;
mod t_schutt;
mod t_hausfahrt;
mod t_reste;
mod t_schweben;
mod t_splitter;
mod t_truemmer;
mod t_zerstoerung;
mod t_feuerauftrag;
mod t_gefecht_bilder;
mod t_munster;
mod t_querung;
mod t_kaserne;
mod t_schiessbahn;
mod t_schiessbahn_bilder;
mod t_nebel;
mod t_fluss;
mod t_faltbruecke;
mod t_schwimmbruecke;
mod t_faltbruecke_bilder;
mod t_schwimmbruecke_bilder;
mod ponton_hud;
mod ponton_spuren;
mod t_panzer;
mod t_fahrwerk;
mod t_fernglas;
mod t_mast;
mod t_mast_bilder;
mod t_passanten;
mod t_rauch;
mod t_reparatur;
mod t_spiel;
mod t_spuren;
mod t_takt;
mod t_tal;
mod t_tausch;
mod t_verkehr;
mod t_visiere;
mod visier;
mod t_soldat;
mod t_soldat_bilder;
mod t_waffen;
mod t_wald_bilder;
mod t_himmel_bilder;
mod t_werfer;
mod texte;
mod tiefe;
mod hoehenbau;
mod wegebau;
mod welt;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// the app's own version: version= of apps/game2/PACKAGE
pub const APP_VERSION: &str = rt::app_version!();

pub fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

/// the value of an option (`--name VALUE`)
pub fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = plat::args();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).cloned()
}

pub fn flag(name: &str) -> bool {
    plat::args().iter().any(|a| a == name)
}

/// (pictures of the land, `--leicht`) only a few kinds of vehicle are loaded: a third of the GPU's memory, half the time
pub fn leicht(a: game2_core::bauart::Art) -> bool {
    !flag("--leicht") || matches!(a.datei(), "leopard" | "brueckenleger_leguan" | "jeep")
}

/// the counters of a test group and its first failures
pub struct Ctx {
    pub group: &'static str,
    pub checks: u64,
    pub failed: u64,
    pub skipped: bool,
    pub quick: bool,
    /// a part of --check has only these of the group's pieces ("A,B"), or all but these ("-A,B")
    pub stuecke: Option<String>,
    shown: u32,
}

impl Ctx {
    pub fn new(group: &'static str, quick: bool) -> Ctx {
        Ctx { group, checks: 0, failed: 0, skipped: false, quick, stuecke: None, shown: 0 }
    }

    /// count a check; print the message of the first 12 failures of the group
    pub fn check(&mut self, ok: bool, msg: impl FnOnce() -> String) -> bool {
        self.checks += 1;
        if !ok {
            self.failed += 1;
            if self.shown < 12 {
                self.shown += 1;
                out(&format!("FAIL {}: {}\n", self.group, msg()));
            }
        }
        ok
    }

    /// a note in the output (measured values)
    pub fn note(&self, s: &str) {
        out(&format!("  {}: {}\n", self.group, s));
    }

    /// the group cannot run here (no baked world, no GPU)
    pub fn skip(&mut self, why: &str) {
        self.skipped = true;
        out(&format!("SKIP {}: {}\n", self.group, why));
    }
}

/// the options of a run with the window (the others are handled before it)
const FENSTER: &[&str] = &["--mitschnitt", "--stadt", "--bilder-je", "--ort", "--landstrich", "--welt", "--abend", "--beobachten", "--ohne-leben", "--kapitel", "--stumm", "--ao-voll", "--behalten", "--nah", "--zeit", "--wetter", "--klasse", "--rate", "--zeiten", "--kanten", "--anisotropie", "--leute", "--autos",
    // the UI library's own (lib/ui)
    "--size", "--scale", "--text-scale", "--theme", "--theme-file", "--contrast", "--accent", "--anim", "--lang", "--ltr", "--rtl", "--shot", "--auto-close", "--inspect", "--dump",
    "--log-events", "--threads", "--simd", "--agent", "--agent-json", "--agent-mcp", "--register", "--register-replace", "--unregister"];

pub const ALL: &[&str] = &["daten", "gang", "spiel", "kamera", "speichern", "welt", "menu", "bild", "grenzen", "tausch", "verkehr", "passanten", "reparatur", "klang", "boden", "tal", "auto", "takt", "leben", "gelaende", "rundgang", "panzer", "fahrwerk", "fernglas", "flug", "jet", "munster", "schiessbahn", "kapitel", "fahrten", "schloss", "pegasus", "kabine", "aufklaerung", "awacs", "luftlage", "anhaenger", "tieflader", "schwimmen", "militaer", "waffen", "handwaffen", "arme", "soldat", "werfer", "abwurf", "lasten", "c5", "ladung", "drohnenkisten", "drohnenflug", "versorgung", "kran", "container", "abschleppen", "nebel", "raeumen", "kaserne", "visiere", "hud", "mast", "fluss", "schwimmbruecke", "sanitaet", "baeume", "spuren", "landstrich", "autos", "gefahren", "spectator"];
/// the parts of --check that the suite runs side by side (tests/check*.uis: each with its script's text); every group is in one of them (t_daten.rs), or in
/// several: a long one with some of its pieces in each ("GROUP:A,B") and with all but these in the last one ("GROUP:-A,B"), so that none is left out
pub const TEILE: &[(&str, &str, &[&str])] = &[
    ("stadt", include_str!("../tests/check.uis"), &["daten", "gang", "spiel", "kamera", "speichern", "welt", "menu", "bild", "grenzen", "tausch", "verkehr", "passanten", "reparatur", "klang", "boden", "auto", "takt", "leben", "schloss"]),
    ("wege", include_str!("../tests/check_wege.uis"), &["kapitel", "fahrten"]),
    ("gelaende", include_str!("../tests/check_gelaende.uis"), &["tal", "gelaende", "rundgang"]),
    ("platz", include_str!("../tests/check_platz.uis"), &["munster", "kaserne"]),
    ("land", include_str!("../tests/check_land.uis"), &["landstrich:-strasse,damm,auffahrt,feuerauftrag,zerstoerung,schutt,splitter,wagenschutt,truemmerbild,innenbild,schweben,reste,abwurf,betreten,einsteigen,wagenstrasse,wagenacker,wagensteil,wagenwasser,wagenhalle,kachel", "autos"]),
    ("landweg", include_str!("../tests/check_landweg.uis"), &["landstrich:strasse,damm,auffahrt"]),
    ("landkampf", include_str!("../tests/check_landkampf.uis"), &["landstrich:feuerauftrag,zerstoerung,schutt,splitter,wagenschutt,truemmerbild,innenbild,schweben,reste,abwurf"]),
    ("landrad", include_str!("../tests/check_landrad.uis"), &["landstrich:betreten,einsteigen,wagenstrasse,wagenacker,wagensteil,wagenwasser,wagenhalle,kachel"]),
    ("landflug", include_str!("../tests/check_landflug.uis"), &["baeume", "spuren", "spectator", "gefahren"]),
    ("raeumen", include_str!("../tests/check_raeumen.uis"), &["raeumen", "nebel", "schiessbahn"]),
    ("heer", include_str!("../tests/check_heer.uis"), &["panzer", "fahrwerk", "fernglas", "anhaenger", "tieflader", "militaer", "waffen", "handwaffen", "arme", "soldat", "werfer", "visiere", "hud", "mast", "sanitaet"]),
    ("luft", include_str!("../tests/check_luft.uis"), &["flug", "pegasus", "c5", "ladung", "versorgung", "kran", "abschleppen", "drohnenkisten", "drohnenflug"]),
    ("jet", include_str!("../tests/check_jet.uis"), &["jet"]),
    ("abwurf", include_str!("../tests/check_abwurf.uis"), &["abwurf", "lasten", "container"]),
    ("radar", include_str!("../tests/check_radar.uis"), &["kabine", "aufklaerung", "awacs", "luftlage", "fluss", "schwimmen"]),
    ("bruecken", include_str!("../tests/check_bruecken.uis"), &["schwimmbruecke"]),
];

/// `--teil NAME` of one group alone: only that one of its pieces.  With --check it names a part of all the groups (TEILE), and every group
/// in it runs whole: read as the group's own piece it matched none of them, and five groups checked nothing in the suite
pub fn nur_teil() -> Option<String> {
    arg("--teil").filter(|_| !flag("--check"))
}

fn run_groups(names: &[&str], quick: bool) -> i32 {
    let (mut checks, mut failed) = (0u64, 0u64);
    for &name in names {
        let (name, stuecke) = name.split_once(':').map_or((name, None), |(n, s)| (n, Some(String::from(s))));
        let Some(&group) = ALL.iter().find(|g| **g == name) else {
            out(&format!("game2: unknown group {} (groups: {})\n", name, ALL.join(" ")));
            return 2;
        };
        let mut c = Ctx::new(group, quick);
        c.stuecke = stuecke;
        let t0 = plat::time_us();
        match group {
            "daten" => {
                t_daten::run(&mut c);
                ledger::pruefen(&mut c);
                fuhrpark::ecken::pruefen(&mut c);
            }
            "gang" => t_daten::gang(&mut c),
            "spiel" => t_spiel::spiel(&mut c),
            "kamera" => t_kamera::run(&mut c),
            "speichern" => t_spiel::speichern(&mut c),
            "welt" => t_spiel::welt(&mut c),
            "menu" => t_menu::run(&mut c),
            // ((before wave 5, S31) the figure and the car across the cells' borders)
            "grenzen" => t_grenzen::run(&mut c),
            // (terrain wave) the town's hills and what moves on them
            "gelaende" => t_gelaende::run(&mut c),
            "rundgang" => t_stadtrundgang::run(&mut c),
            // ((before wave 5, S33) a freshly baked cell in the running game)
            "tausch" => t_tausch::run(&mut c),
            // (wave 5)
            "verkehr" => t_verkehr::run(&mut c),
            "passanten" => t_passanten::run(&mut c),
            "reparatur" => t_reparatur::run(&mut c),
            "klang" => t_klang::run(&mut c),
            "boden" => t_boden::run(&mut c),
            // (the terrain wave) the valley round the town
            "tal" => t_tal::run(&mut c),
            "auto" => t_auto::run(&mut c),
            // (2026-12-16) even motion on displays of 60 to 165 Hz
            "takt" => t_takt::run(&mut c),
            "leben" => t_leben::run(&mut c),
            // (Munster)
            "panzer" => t_panzer::run(&mut c),
            "fahrwerk" => t_fahrwerk::run(&mut c),
            "fernglas" => t_fernglas::run(&mut c),
            "mast" => t_mast::run(&mut c),
            "flug" => t_flug::run(&mut c),
            "jet" => t_jet::run(&mut c),
            "munster" => t_munster::run(&mut c),
            "landstrich" => t_landstrich::run(&mut c),
            // (the region) the cars that were left behind
            "autos" => t_autos::run(&mut c),
            "gefahren" => t_gefahren::run(&mut c),
            // the pause menu's free camera, the player fetched to it
            "spectator" => t_spectator::run(&mut c),
            // (the region's trees by themselves)
            "baeume" => t_baeume::run(&mut c),
            "spuren" => t_spuren::run(&mut c),
            // (military round 3) the back of the barracks
            "kaserne" => t_kaserne::run(&mut c),
            "pegasus" => t_pegasus::run(&mut c),
            "kabine" => t_pegasus::run_kabine(&mut c),
            "aufklaerung" => t_aufklaerung::run(&mut c),
            "awacs" => t_awacs::run(&mut c),
            "luftlage" => t_awacs::run_luftlage(&mut c),
            "anhaenger" => t_anhaenger::run(&mut c),
            "schwimmen" => t_schwimmen::run(&mut c),
            "tieflader" => {
                t_tieflader::run(&mut c);
                t_tieflader_hof::run(&mut c);
            }
            "abschleppen" => t_abschleppen::run(&mut c),
            "sanitaet" => t_sanitaet::run(&mut c),
            // (military wave 1) the home screen's choice, the places, the player's map
            "militaer" => t_militaer::run(&mut c),
            "schiessbahn" => t_schiessbahn::run(&mut c),
            "raeumen" => t_raeumen::run(&mut c),
            // (military wave 1) the player's weapons
            "waffen" => t_waffen::run(&mut c),
            // (wave 5, the story) the six chapters
            "kapitel" => {
                t_kapitel::run(&mut c);
                t_kapitel_stadt::run(&mut c);
            }
            // (wave 5, part 2) errands, taxi rides
            "fahrten" => t_fahrten::run(&mut c),
            // (wave 5 part 2) castle Hohenkalm
            "schloss" => t_schloss::run(&mut c),
            // (military wave 2) carrying, aiming, firing and reloading them on foot
            "handwaffen" => t_handwaffen::run(&mut c),
            // (2026-12-29) the player's own hands on them
            "arme" => t_arme::run(&mut c),
            "soldat" => t_soldat::run(&mut c),
            // (military wave 2) the launchers fire
            "werfer" => t_werfer::run(&mut c),
            // (the transport planes) loads dropped by parachute
            "abwurf" => t_abwurf::run(&mut c),
            "lasten" => t_lasten::run(&mut c),
            // (Munster) the largest transport: rolling, flying, loading
            "c5" => t_c5::run(&mut c),
            "ladung" => t_ladung::run(&mut c),
            "kran" => t_kran::run(&mut c),
            "container" => {
                t_container::run(&mut c);
                t_containerplatz::run(&mut c);
                t_container_kran::run(&mut c);
            }
            "drohnenkisten" => t_drohnenkisten::run(&mut c),
            "drohnenflug" => t_drohnenflug::run(&mut c),
            "versorgung" => t_versorgung::run(&mut c),
            // (Munster) the display: its measure, its keys, what the corners say
            "hud" => t_hud::run(&mut c),
            // (military round 3) every seat's view, every weapon against its sight
            "visiere" => t_visiere::run(&mut c),
            // (2026-12-22) the smoke hides as it looks
            "nebel" => t_nebel::run(&mut c),
            "fluss" => t_fluss::run(&mut c),
            "schwimmbruecke" => t_schwimmbruecke::run(&mut c),
            _ => bilder::test(&mut c),
        }
        // (a group that checks nothing and does not say why is no success)
        if c.checks == 0 && !c.skipped {
            c.check(false, || format!("die Gruppe hat nichts geprüft{}", nur_teil().map(|n| format!(" (kein Teil {n})")).unwrap_or_default()));
        }
        let ms = (plat::time_us() - t0) / 1000;
        // (a group that checked nothing has not passed)
        if c.checks == 0 && !c.skipped {
            c.check(false, || String::from("nichts geprüft"));
        }
        out(&format!("{:<10} {:>8} checks, {} failed{} ({} ms)\n", group, c.checks, c.failed, if c.skipped { ", skipped" } else { "" }, ms));
        checks += c.checks;
        failed += c.failed;
    }
    out(&format!("game2: {} von {} Prüfungen bestanden\n", checks - failed, checks));
    if failed == 0 { 0 } else { 1 }
}

fn run() -> i32 {
    let quick = flag("--quick");
    if flag("--version") || flag("-V") {
        out(&format!("game2 {} (JFLib {})\n", APP_VERSION, plat::VERSION));
        return 0;
    }
    if flag("--sums") {
        return t_spiel::sums();
    }
    if let Some(dir) = arg("--bilder") {
        return bilder::run(&dir);
    }
    // (wave 5) the tram and the traffic
    if let Some(dir) = arg("--verkehr-bilder") {
        return bilder_verkehr::run(&dir);
    }
    if let Some(n) = arg("--modell-fertig") {
        return match bild_panzer::fertig_machen(&n) {
            Ok(()) => 0,
            Err(e) => {
                out(&format!("game2 --modell-fertig: {e}\n"));
                1
            }
        };
    }
    if let Some(dir) = arg("--malen") {
        return t_malen::lauf(&dir);
    }
    if let Some(dir) = arg("--dingbild") {
        return t_dingbild::lauf(&dir);
    }
    if let Some(dir) = arg("--hausbild").or_else(|| arg("--ruinen")) {
        return t_hausbild::lauf(&dir);
    }
    if let Some(dir) = arg("--bodenkarte") {
        return bild_land::karte::probe::lauf(&dir);
    }
    if let Some(dir) = arg("--landkarte") {
        return t_landstrich::karte(&dir);
    }
    if let Some(dir) = arg("--landstrich-bilder") {
        return t_landstrich::bilder(&dir);
    }
    if let Some(dir) = arg("--munster-bilder") {
        return t_munster::bilder(&dir);
    }
    if let Some(datei) = arg("--visiere") {
        return t_visiere::tabelle(&datei);
    }
    if let Some(datei) = arg("--schussfeld") {
        return t_visiere::schussfelder(&datei);
    }
    if let Some(datei) = arg("--schornsteine") {
        return stadtrauch::suchen(&datei);
    }
    if let Some(dir) = arg("--arme-bilder") {
        return t_arme_bilder::run(&dir);
    }
    if let Some(dir) = arg("--autos-bilder") {
        return t_autobilder::run(&dir);
    }
    if let Some(dir) = arg("--rauch-bilder") {
        return t_rauch::run(&dir);
    }
    if flag("--schritt") {
        return schritt::run();
    }
    if flag("--munster-schlacht") {
        return t_munster::schlacht();
    }
    // ((military wave 3) how the wheeled vehicles drive, in numbers)
    if let Some(name) = arg("--fahrwerk") {
        return t_fahrwerk::messen(&name);
    }
    // (wave 5, part 2) the errands, the taxi, the tram shift
    if let Some(dir) = arg("--fahrten-bilder") {
        return bilder_fahrten::run(&dir);
    }
    // (wave 5) pictures of the town's people, their measurement
    if let Some(dir) = arg("--leute-bilder") {
        return leute_bilder::run(&dir);
    }
    // (the terrain wave) the ground's grids from the points and the plan (tools/gelaende.py)
    if let Some(datei) = arg("--hoehenbau") {
        return hoehenbau::run(&datei);
    }
    // (wave 5) the people's ways from the plan and the baked town (tools/wege.py)
    if let Some(datei) = arg("--wegebau") {
        return wegebau::run(&datei);
    }
    // ((before wave 5, S33) a picture, a real bake, the picture after the swap)
    if let Some(dir) = arg("--tausch-bilder") {
        return t_tausch::bilder(&dir);
    }
    // ((2026-12-15) how calm the picture is while one walks)
    if let Some(dir) = arg("--bewegung") {
        return bewegung::run(&dir);
    }
    if let Some(dir) = arg("--ruhe") {
        return ruhe::run(&dir);
    }
    if let Some(datei) = arg("--kapitel-text") {
        return kapitel_text::run(&datei);
    }
    if let Some(dir) = arg("--kapitel-bilder") {
        return kapitel_bilder::run(&dir);
    }
    if let Some(dir) = arg("--ansichten") {
        return ansichten::run(&dir);
    }
    // (wave 5 part 2) castle Hohenkalm from fixed places
    if let Some(dir) = arg("--schloss-bilder") {
        return schloss_bilder::run(&dir);
    }
    if flag("--speicher") {
        return ledger::run();
    }
    // ((L3, B8) the vertices in 16 bytes, without the graphics card)
    if flag("--ecken") {
        return fuhrpark::ecken::run();
    }
    // ((2026-12-16) the pacing of the pictures in a real window of its own: tests/takt.uis)
    if flag("--takt-fenster") {
        return taktfenster::run();
    }
    if let Some(dir) = arg("--bankbilder") {
        return bilder::bank(&dir);
    }
    if let Some(dir) = arg("--klang") {
        return klang::dateien::schreiben(&dir);
    }
    if flag("--bench") {
        return messung::bench();
    }
    if let Some(name) = arg("--test") {
        let names: Vec<&str> = name.split(',').collect();
        return run_groups(&names, quick);
    }
    if flag("--check") {
        let Some(teil) = arg("--teil") else { return run_groups(ALL, quick) };
        let Some(t) = TEILE.iter().find(|t| t.0 == teil) else {
            out(&format!("game2: unknown part {teil} (parts: {})\n", TEILE.iter().map(|t| t.0).collect::<Vec<_>>().join(" ")));
            return 2;
        };
        return run_groups(t.2, quick);
    }
    // (a misspelt option opens no window: what is left here starts the game, with its sound)
    if let Some(x) = plat::args().iter().skip(1).filter(|_| !flag("--script")).find(|a| a.starts_with("--") && !FENSTER.contains(&a.as_str())) {
        out(&format!("game2: unknown option {x}\n"));
        return 2;
    }
    // (what the memory did, and why a picture failed: szene.rs platz_melden; %LOCALAPPDATA%\game2\Logs\game2.log)
    if !flag("--script") {
        plat::log_file(Some("logs://game2.log"), 1 << 20, 2);
    }
    app::launch()
}

ui::main!({
    ui::i18n::set_catalog(ui::i18n::Catalog::from_tsv(texte::UI_TSV).with_library_languages());
    run()
});
