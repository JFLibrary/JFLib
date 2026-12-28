// modeltool -- the feedback loop for modelling in JFScript (docs/GEOM.md, GAME.md stage G7g): a script describes a
// model, lib/geom builds the meshes, modeltool checks them, draws them from fixed cameras and writes a report
//
//   modeltool FILE.jfs [--out DIR] [--param NAME=VALUE ...] [--size PX] [--no-grid] [--no-images] [--force]
//        run the script, check the model, write DIR/report.json, DIR/model.glb, DIR/front.png, side.png, top.png,
//        iso.png and DIR/sheet.png (the four in one); DIR defaults to FILE without .jfs plus ".out".  An unchanged
//        script with the same parameters and modules is not built again (the report's key; --force builds anyway).
//        Exit code 0: built and every check passed; 1: the script failed; 3: built, but a check failed; 2: usage.
//        --gemeinsam: the glTF's materials take their normals and their roughness from a few pictures all models share (gemeinsam.rs)
//        --no-tex: without DIR/tex/, the generated textures as single PNGs
//   modeltool --report FILE.jfs [--param ...]    only the report, to stdout (no files, no pictures)
//   modeltool FILE.jfs --werkstoffe [--gemeinsam]   the materials with the generator's keys of their textures, to stdout
//   modeltool --api                              the script's functions with their parameters
//   modeltool --check [--quick] | --test NAME    lib/geom against independent references, the examples' reports
//                                                (tests/*.uis); groups: prims ops normals checks poly gltf script examples
//   modeltool --checksum                         FNV-1a over the bits of every example's meshes and a fixed set of
//                                                operations: the same on every target
//   modeltool --checksum-parts                   the style sample's checksum line step by step (the hash after each
//                                                part): finds the step that differs between two targets
//   modeltool --examples DIR [--size PX]         the built-in examples with pictures into DIR/NAME/
//   modeltool --stilprobe DIR [--views V,..] [--light morgen,abend] [--res WxH] [--tex N] [--no-alt] [--bench] [--skip-without-gpu]
//                                                (GAME2 wave 2) the built-in style sample in game 2's picture: through
//                                                its .glb into render3d, the figure skinned on the GPU, every part of
//                                                render3d's look on, morning and evening; NAME_alt.png the old path
//                                                (sample_look.rs); --bench the GPU's time per frame
//   modeltool FILE.jfs --pruefen [--regeln R.jfs] (GAME2 quality round) the fit check in the build (fit.rs, fitrun.rs):
//                                                floating, penetrating, hidden pieces, free ends, empty openings; the
//                                                list pruefung.txt and the inspection sheet pruefbogen_N.png; exit 3 on
//                                                a finding (also --report; --stilprobe DIR --pruefen: the style sample)
//   modeltool --modelle LIST.txt [--nur PREFIX,..] [--out DIR] --pruefen   (GAME2 terrain wave) every model of a list, one per
//                                                line: NAME SCRIPT [PARAM=VALUE ...], the script beside the list
//                                                (apps/game2/content/modelle.txt); reports and sheets in DIR/NAME; exit 3 on
//                                                a finding in any
//   modeltool FILE.jfs --bewegung [--posen P,..] [--regeln R.jfs]  (GAME2 quality round 2) the motion check of the
//                                                skinned figures (motion.rs, motionrun.rs): test poses, drift, weights,
//                                                joints, stretch, the surface crossing itself, the fit in each pose; the
//                                                list bewegung.txt and the sheet bewegungsbogen_N.png; exit 3 on a
//                                                finding (also --report; --stilprobe DIR --bewegung: the style sample)
//   modeltool --watch FILE.jfs [--param ...]     the observation mode: a window with the model, built again when
//                                                the script or a module is saved (watch.rs, watch_ui.rs)
//   modeltool --szene FILE.jfs --out DIR [--views V,..] [--light morgen,abend] [--res WxH] [--tex N] [--eye X,Y,Z
//             --target X,Y,Z [--fov] [--name]] [--schatten M] [--alt] [--bench]   (GAME2 wave 3b) a scene script in game 2's
//                                                picture, as --stilprobe draws the style sample (szene.rs); the script's
//                                                cameras or a view of one's own; --bench the GPU's time per frame
//   modeltool --bench FILE.jfs [--runs N] [--param ...]   JFScript's speed target (G6, S5): the run split into
//                                                compiling, VM, host functions, checks; small loops (bench.rs)
//   modeltool FILE.jfs --waende [--out DIR] [--param ...] [--waende-bereich X0,Z0,X1,Z1] [--waende-regeln R.txt]
//                                                (game 2 after wave 4, S16) the build's checks, the fit check, then the
//                                                bare walls seen from public space (walls.rs); DIR/waende.txt; exit 3 on
//                                                a finding
//   modeltool --version | --help
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

// (GAME2 before wave 5, S33) the same bevel or Boolean operation again: a copy
mod again;
mod bench;
#[cfg(not(target_arch = "wasm32"))]
mod beauty;
#[cfg(not(target_arch = "wasm32"))]
mod bild;
// (GAME2 wave 3a) a scene cut into the cells of a streamed world (--zellen OUT), a baked world drawn and measured
#[cfg(not(target_arch = "wasm32"))]
mod cellbake;
#[cfg(not(target_arch = "wasm32"))]
mod cellshow;
mod checksum;
mod examples;
mod export;
#[cfg(not(target_arch = "wasm32"))]
mod export_rich;
// (GAME2 quality round) how the pieces of a model fit together (--pruefen, model.expect_fit)
mod farbe;
mod fit;
mod fitgeom;
mod fitrun;
#[cfg(not(target_arch = "wasm32"))]
mod fitsheet;
// (GAME2 wave 4b) a scene's parts merged by material and place, with levels of detail (--szene)
#[cfg(not(target_arch = "wasm32"))]
mod gruppen;
// (GAME2 before wave 5, S33) the stages of a bake and the files between them (README, "Der Vorrat"): a run of a script, its
// textures, the bake of a cell, the world put together
#[cfg(not(target_arch = "wasm32"))]
mod geo;
#[cfg(not(target_arch = "wasm32"))]
mod geodatei;
#[cfg(not(target_arch = "wasm32"))]
mod geotex;
#[cfg(not(target_arch = "wasm32"))]
mod texkern;
#[cfg(not(target_arch = "wasm32"))]
mod texquelle;
#[cfg(not(target_arch = "wasm32"))]
mod weltbau;
#[cfg(not(target_arch = "wasm32"))]
mod zellstufe;
// (GAME2 foundation round, S35) the far stand-in of a block of the town and its collision, both from its shell, with rays
#[cfg(not(target_arch = "wasm32"))]
mod fern;
#[cfg(not(target_arch = "wasm32"))]
mod glbbilder;
mod vorlage;
// (Munster) a seamless tile out of a picture painted for one garment (--kachel)
#[cfg(not(target_arch = "wasm32"))]
mod kachel;
// (L2 platte) every texture of a baked world's models once, cut to what the game takes, packed with Zstandard
#[cfg(not(target_arch = "wasm32"))]
mod teilen;
// (L1 performance research) what lies on disk and how it is read, the prototypes of a compact mesh and texture format
#[cfg(not(target_arch = "wasm32"))]
mod platte;
#[cfg(not(target_arch = "wasm32"))]
mod platte_codec;
#[cfg(not(target_arch = "wasm32"))]
mod platte_tex;
#[cfg(not(target_arch = "wasm32"))]
mod grund;
#[cfg(not(target_arch = "wasm32"))]
mod huelle;
#[cfg(not(target_arch = "wasm32"))]
mod kollision;
#[cfg(not(target_arch = "wasm32"))]
mod strahl;
#[cfg(not(target_arch = "wasm32"))]
mod verborgen;
mod host;
mod json;
#[cfg(not(target_arch = "wasm32"))]
mod kennung;
// (GAME2 quality round 2) the motion check of skinned figures (--bewegung, model.expect_motion)
mod motion;
mod motiongeom;
mod motionmeasure;
mod motionreport;
mod motionrun;
#[cfg(not(target_arch = "wasm32"))]
mod motionsheet;
// (GAME2 wave 4b) the plants in an avenue and a park (--park)
#[cfg(not(target_arch = "wasm32"))]
mod park;
mod refs;
#[cfg(not(target_arch = "wasm32"))]
mod render;
mod run;
// (GAME2 wave 2) the style sample in game 2's picture (--stilprobe)
#[cfg(not(target_arch = "wasm32"))]
mod sample_look;
// (GAME2 wave 3b) any scene script in game 2's picture (--szene)
#[cfg(not(target_arch = "wasm32"))]
mod szene;
mod selftest;
mod selftest_csg;
mod selftest_fit;
mod selftest_motion;
// (GAME2 wave 3b) the town built in (stadt.rs) and its checks (group stadt)
mod selftest_stadt;
mod stadt;
// (GAME2 wave 4b) the plants built in (pflanzen.rs) and their checks (group pflanzen)
mod pflanzen;
mod selftest_pflanzen;
// (follow-up of wave 4b) the levels of detail of grouped scenes and cells (group stufen)
#[cfg(not(target_arch = "wasm32"))]
mod selftest_stufen;
// (GAME2 lettering) text from font outlines and the sign kinds (group schrift)
mod selftest_schrift;
mod selftest_pflaster;
#[cfg(not(target_arch = "wasm32"))]
mod selftest_ferne;
#[cfg(not(target_arch = "wasm32"))]
mod selftest_vorrat;
#[cfg(not(target_arch = "wasm32"))]
mod selftest_gemeinsam;
#[cfg(not(target_arch = "wasm32"))]
mod selftest_vorlage;
mod selftest_subdiv;
mod skinning;
mod stilprobe;
// (GAME2 before wave 5, S33) the levels of one mesh, without a renderer
#[cfg(not(target_arch = "wasm32"))]
mod stufenkern;
// (GAME2 before wave 5, S32) the levels of a baked world measured both ways (--zellen WELT --stufen-messen)
#[cfg(not(target_arch = "wasm32"))]
mod stufenmass;
// work on every core
#[cfg(not(target_arch = "wasm32"))]
mod kerne;
// (GAME2 before wave 5, S32) what stands around a mesh of a cell: surfaces in one plane, levels that change who is in front
#[cfg(not(target_arch = "wasm32"))]
mod umgebung;
// (L3, B1) vehicles share the relief and the roughness of their surfaces (--gemeinsam)
#[cfg(not(target_arch = "wasm32"))]
mod gemeinsam;
// (L3, B1) the pattern of scorched parts lies where their borders show least (--gemeinsam)
#[cfg(not(target_arch = "wasm32"))]
mod naht;
mod texgen;
// (GAME2 wave 4b) the plants' texture kinds: bark, leaves, foliage, grass
mod texgen_pflanzen;
/// (GAME2 wave 5) ground paved along its ways, and the stones for it
mod pflaster;
mod texgen_pflaster;
// (Munster) the heath of the second map: its ground, its plants, its concrete
mod texgen_munster;
// (GAME2 wave 5 part 2) the masonry of castle Hohenkalm
mod texgen_schloss;
// (game 2 after wave 4, S16) bare walls seen from public space (--waende)
mod walls;
// (GAME2 wave 4b) several ways to draw a scene measured in turns (--szene --bench --vergleich)
#[cfg(not(target_arch = "wasm32"))]
mod vergleich;
// the observation mode (no files and no window in the browser)
#[cfg(not(target_arch = "wasm32"))]
mod watch;
#[cfg(not(target_arch = "wasm32"))]
mod watch_ui;
// (GAME2 before wave 5, S33) the bake of a scene into cells, without scripts, renderer and encoder
#[cfg(not(target_arch = "wasm32"))]
mod zellkern;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use json::J;

pub const APP_VERSION: &str = rt::app_version!();

pub fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

fn err(s: &str) {
    plat::write_stderr(s.as_bytes());
}

/// what a build writes besides the report
pub struct Options {
    pub size: u32,
    pub no_grid: bool,
    pub no_images: bool,
    pub force: bool,
    /// (GAME2 wave 2c) --beauty: the pictures for people (beauty.rs); --cameras: only the script's cameras; --tex N:
    /// texels a side of the generated textures (written to DIR/tex/)
    pub beauty: bool,
    pub cameras_only: bool,
    pub tex: usize,
    /// (GAME2 quality round) --pruefen: the fit check (fit.rs) with the rules of the script and of --regeln
    pub fit: bool,
    pub rules: fit::Rules,
    /// (GAME2 quality round 2) --bewegung: the motion check (motion.rs) with the rules of the script and of --regeln,
    /// the poses of --posen
    pub motion: bool,
    pub motion_rules: motion::Rules,
    pub poses: Vec<String>,
    /// (L3, B1) --gemeinsam: the glTF's materials share their relief and their roughness (gemeinsam.rs)
    pub gemeinsam: bool,
    /// (L3, B14) --no-tex: no DIR/tex/ (a bake takes the pictures out of the glTF)
    pub no_tex: bool,
}

fn usage() -> i32 {
    out("Aufruf: modeltool DATEI.jfs [--out ORDNER] [--param NAME=WERT ...] [--size PX] [--no-grid] [--no-images] [--force]\n");
    out("        modeltool --report DATEI.jfs [--param ...] | --api | --check [--quick] | --test NAME | --checksum | --checksum-parts\n");
    out("        modeltool --examples ORDNER [--size PX] | --watch DATEI.jfs [--param ...] | --version | --help\n");
    out("        modeltool --bench DATEI.jfs [--runs N] [--param ...]   (die Messung nach G6 von JFScript)\n");
    out("        modeltool --stilprobe ORDNER [--views markt,ecke,erker,figur,auto] [--light morgen,abend] [--res BxH] [--tex N] [--no-alt] [--bench]\n");
    out("        modeltool DATEI.jfs --pruefen [--regeln REGELN.jfs] | --stilprobe ORDNER --pruefen [--regeln REGELN.jfs] [--no-images]   (die Passung)\n");
    out("        modeltool --modelle LISTE.txt [--nur ANFANG,..] [--out ORDNER] --pruefen   (jedes Modell einer Liste: NAME SKRIPT [NAME=WERT ...])\n");
    out("        modeltool DATEI.jfs --bewegung [--posen P,..] [--regeln REGELN.jfs] | --stilprobe ORDNER --bewegung [--posen P,..] [--no-images]   (die Bewegung)\n");
    out("        modeltool --szene DATEI.jfs --out ORDNER [--views A,B] [--light morgen,abend] [--res BxH] [--tex N] [--eye X,Y,Z --target X,Y,Z [--fov G]] [--bench]   (eine Szene im Bild von Spiel 2)\n");
    out("Schreibt ORDNER/report.json, model.glb, front.png, side.png, top.png, iso.png und sheet.png (vorn | rechts über oben | schräg).\n");
    out("Exit-Code 0: gebaut und alle Prüfungen bestanden; 1: Fehler im Skript; 3: gebaut, aber eine Prüfung fehlgeschlagen; 2: Aufruf.\n");
    0
}

/// (GAME2 terrain wave) builds and checks every model of a list (a line: NAME SCRIPT [PARAM=VALUE ...], the script beside the
/// list) whose name starts with one of `nur` (comma separated) -> the worst exit code; no model at all is a fault too
fn modelle(liste: &str, nur: Option<&str>, dir: &str, o: &Options) -> i32 {
    let liste = liste.replace('\\', "/");
    let Some(text) = plat::read_file(&liste).and_then(|b| String::from_utf8(b).ok()) else {
        err(&format!("modeltool: kann {liste} nicht lesen\n"));
        return 2;
    };
    let ordner = run::script_dir(&liste);
    let (mut worst, mut n, mut rot) = (0, 0usize, Vec::new());
    for z in text.lines().map(str::trim).filter(|z| !z.is_empty() && !z.starts_with('#')) {
        let mut w = z.split_whitespace();
        let (Some(name), Some(skript)) = (w.next(), w.next()) else {
            err(&format!("modeltool: {liste}: NAME SKRIPT erwartet: {z}\n"));
            return 2;
        };
        if nur.is_some_and(|f| !f.split(',').any(|f| name.starts_with(f))) {
            continue;
        }
        let params: Vec<(String, String)> = w.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let file = format!("{ordner}{skript}");
        let Some(src) = plat::read_file(&file).and_then(|b| String::from_utf8(b).ok()) else {
            err(&format!("modeltool: {name}: kann {file} nicht lesen\n"));
            return 2;
        };
        let von = run::script_dir(&file);
        let code = build(&file, &src, &format!("{}/{name}/", dir.trim_end_matches(['/', '\\'])), &params, o, &mut |p: &str| run::file_loader(&von, p));
        worst = worst.max(code);
        n += 1;
        if code != 0 {
            rot.push(name.to_string());
        }
    }
    if n == 0 {
        err(&format!("modeltool: kein Modell in {liste}\n"));
        return 2;
    }
    out(&format!("modeltool: {n} Modelle, {} mit Fehlern{}{}\n", rot.len(), if rot.is_empty() { "" } else { ": " }, rot.join(", ")));
    worst
}

/// the sources the problems point into: the script and its modules
fn sources_of(run: &run::Run, src: &str) -> Vec<(String, String)> {
    let mut v = alloc::vec![(run.file.clone(), String::from(src))];
    v.extend(run.imports.iter().cloned());
    v
}

/// the console summary of a built model
fn summary(r: &run::Run, a: &run::Analysis, out_dir: Option<&str>, grid: Option<f64>, render_error: Option<&str>) -> String {
    let w = &a.whole;
    let s = w.size();
    let mut t = format!(
        "{}: {} - {} Teile, {} Materialien, {} Dreiecke, {} Ecken; {} x {} x {} m (B x H x T); Fläche {} m², Volumen {} m³\n",
        r.file,
        if a.ok() { "ok" } else { "PRÜFUNG FEHLGESCHLAGEN" },
        r.model.parts.len(),
        r.model.materials.len(),
        w.triangles,
        w.vertices,
        geom::fnum(round3(s.x)),
        geom::fnum(round3(s.y)),
        geom::fnum(round3(s.z)),
        geom::fnum(round3(w.area)),
        geom::fnum(round3(w.volume)),
    );
    let fnd = run::findings(&r.model, a);
    if fnd.is_empty() {
        let mut ok = String::from("  geprüft: geschlossen, Normalen außen, keine entarteten Dreiecke");
        if let Some(b) = r.model.budget {
            ok.push_str(&format!(", Budget {} eingehalten", b));
        }
        if !r.model.expects.is_empty() {
            ok.push_str(", Maße wie erwartet");
        }
        t.push_str(&ok);
        t.push('\n');
    } else {
        for f in &fnd {
            t.push_str(&format!("  FEHLER: {}\n", f));
        }
    }
    if !r.output.is_empty() {
        t.push_str("  Ausgabe des Skripts:\n");
        for l in r.output.lines() {
            t.push_str(&format!("    {}\n", l));
        }
    }
    if let Some(d) = out_dir {
        if let Some(e) = render_error {
            t.push_str(&format!("  keine Bilder: {}\n", e));
        } else if let Some(g) = grid {
            t.push_str(&format!("  Bilder (Gitter {} m): {}sheet.png (vorn | rechts / oben | schräg), front.png, side.png, top.png, iso.png\n", geom::fnum(g), d));
        }
        t.push_str(&format!("  Bericht: {}report.json; glTF: {}model.glb\n", d, d));
    }
    t
}

fn round3(v: f64) -> f64 {
    geom::math::floor(v * 1000.0 + 0.5) / 1000.0
}

/// the timing of a run as the report's last line
fn timing(r: &run::Run, a: Option<&run::Analysis>, render_us: u64, export_us: u64, total_us: u64) -> J {
    let ms = |us: u64| J::Num(us as f64 / 1000.0);
    J::obj(alloc::vec![
        ("script_ms", ms(r.script_us)),
        ("geometry_ms", ms(r.host_us)),
        ("checks_ms", ms(a.map_or(0, |a| a.check_us))),
        ("render_ms", ms(render_us)),
        ("export_ms", ms(export_us)),
        ("total_ms", ms(total_us)),
        ("fuel", J::Int(r.fuel as i64)),
        // (the meshes the script made, and the most it held at once: the others were freed during the run)
        ("meshes", J::Int(r.meshes as i64)),
        ("meshes_peak", J::Int(r.meshes_peak as i64)),
        // (GAME2 before wave 5) the triangles of all meshes made, intermediate ones included (the limit of a run)
        ("arena_triangles", J::Int(r.arena as i64)),
    ])
}

/// whether DIR's report is of this key with these options and every file is there: (ok, its findings, its warnings
/// as console lines)
fn cached(dir: &str, src: &str, params: &[(String, String)], o: &Options) -> Option<(bool, Vec<String>, Vec<String>)> {
    let text = plat::read_file(&format!("{dir}report.json"))?;
    let big = usize::MAX / 2;
    let limits = agent_core::json::Limits { bytes: big, depth: 32, values: big, string_bytes: big, members: big };
    let v = agent_core::json::parse_with_limits(&text, limits).ok()?;
    let key = v.get("key")?.as_str()?;
    if v.get("gemeinsam").is_some() != o.gemeinsam {
        return None;
    }
    // the modules as they are now
    let mut imports = Vec::new();
    for i in v.get("imports")?.as_array()? {
        let p = i.get("path")?.as_str()?;
        let s = String::from_utf8(plat::read_file(p)?).ok()?;
        imports.push((String::from(p), s));
    }
    if run::cache_key(src, params, &imports) != key {
        return None;
    }
    let views = v.get("views")?;
    let size = views.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
    let grid = views.get("grid_on").and_then(|s| s.as_bool()).unwrap_or(false);
    let images = views.get("images").and_then(|s| s.as_bool()).unwrap_or(false);
    if (images, size as u32, grid) != (!o.no_images, if o.no_images { 0 } else { o.size }, !o.no_grid && !o.no_images) {
        return None;
    }
    let mut names = alloc::vec!["model.glb"];
    if images {
        names.extend_from_slice(&["sheet.png", "front.png", "side.png", "top.png", "iso.png"]);
    }
    if names.iter().any(|n| plat::file_exists(&format!("{dir}{n}")) != 1) {
        return None;
    }
    let findings = v.get("findings")?.as_array()?.iter().filter_map(|f| f.as_str().map(String::from)).collect();
    let mut warnings = Vec::new();
    let list = v.get("warnings").and_then(|w| w.as_array()).unwrap_or(&[]);
    for w in list.iter().take(run::WARNINGS_SHOWN) {
        let n = |k: &str| w.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
        let s = |k: &str| w.get(k).and_then(|x| x.as_str()).unwrap_or("");
        warnings.push(format!("{}:{}:{}: Warnung: {}\n", s("file"), n("line"), n("col"), s("message")));
    }
    let more = list.len().saturating_sub(run::WARNINGS_SHOWN) as u64 + v.get("warnings_dropped").and_then(|x| x.as_u64()).unwrap_or(0);
    if more > 0 {
        warnings.push(format!("  ... und {} weitere Warnungen (im Bericht)\n", more));
    }
    Some((v.get("ok")?.as_bool()?, findings, warnings))
}

/// build one script into `dir` (ending in "/"): report, glTF, pictures
fn build(file: &str, src: &str, dir: &str, params: &[(String, String)], o: &Options, loader: &mut dyn FnMut(&str) -> Result<String, String>) -> i32 {
    let t0 = plat::time_us();
    let r = run::run_script(file, src, params, loader);
    if !plat::mkdir(dir.trim_end_matches('/')) {
        err(&format!("modeltool: kann den Ordner {} nicht anlegen\n", dir));
        return 2;
    }
    // the warnings first (they came before an error and before the summary)
    let sources = sources_of(&r, src);
    for w in run::format_warnings(&r, &sources) {
        out(&w);
    }
    if !r.ok() {
        for p in &r.problems {
            out(&run::format_problem(p, &sources));
        }
        let rep = run::report(&r, None, None, Some(timing(&r, None, 0, 0, plat::time_us().saturating_sub(t0))));
        let _ = plat::write_file(&format!("{dir}report.json"), json::write(&rep).as_bytes());
        out(&format!("  Bericht: {}report.json\n", dir));
        return 1;
    }
    let a = run::analyse(&r.model);
    // (GAME2 quality round) the fit check, asked for on the command line or by the script (model.expect_fit)
    let fit = (o.fit || r.model.fit.expect.is_some()).then(|| fitrun::check(&r.model, &o.rules));
    // (GAME2 quality round 2) the motion check, asked for on the command line or by the script (model.expect_motion)
    let motion = (o.motion || r.model.motion.expect.is_some()).then(|| motionrun::check(&r.model, &o.rules, &o.motion_rules, &o.poses));
    let te = plat::time_us();
    let mut cache = texgen::TexCache::new();
    let glb = glb_of(&r.model, &mut cache, o.tex, o.gemeinsam);
    let export_us = plat::time_us().saturating_sub(te);
    match &glb {
        Ok(b) => {
            if !plat::write_file(&format!("{dir}model.glb"), b) {
                err(&format!("modeltool: kann {}model.glb nicht schreiben\n", dir));
            }
        }
        Err(e) => err(&format!("modeltool: {}\n", e)),
    }
    let tr = plat::time_us();
    let (pics, render_error) = if o.no_images { (None, None) } else { pictures(&r.model, o, &mut cache) };
    let render_us = plat::time_us().saturating_sub(tr);
    let mut files: Vec<(&str, J)> = alloc::vec![("report", J::str("report.json")), ("glb", J::str("model.glb"))];
    let mut views: Vec<(&str, J)> = alloc::vec![("images", J::Bool(pics.is_some())), ("size", J::Int(if o.no_images { 0 } else { o.size as i64 })), ("grid_on", J::Bool(!o.no_grid && !o.no_images))];
    let mut grid = None;
    if let Some((list, sheet, g, adapter)) = &pics {
        let _ = plat::write_file(&format!("{dir}sheet.png"), sheet);
        files.push(("sheet", J::str("sheet.png")));
        for (n, png) in list {
            let _ = plat::write_file(&format!("{dir}{n}.png"), png);
            files.push((n, J::Str(format!("{n}.png"))));
        }
        views.push(("grid", J::Num(*g)));
        views.push(("sheet", J::str("front | side over top | iso")));
        views.push(("cameras", J::str("front: from +Z; side: from +X; top: from +Y, front at the bottom; the three at one scale; iso: from front right above")));
        views.push(("adapter", J::str(adapter)));
        grid = Some(*g);
    }
    if let Some(e) = &render_error {
        views.push(("error", J::str(e)));
    }
    let outputs = run::Outputs { files: J::obj(files), views: J::obj(views) };
    let mut tj = timing(&r, Some(&a), render_us, export_us, plat::time_us().saturating_sub(t0));
    if let (Some(f), J::Compact(b)) = (&fit, &mut tj) {
        if let J::Obj(fields) = b.as_mut() {
            fields.push((String::from("fit_ms"), J::Num(f.us as f64 / 1000.0)));
        }
    }
    if let (Some(m), J::Compact(b)) = (&motion, &mut tj) {
        if let J::Obj(fields) = b.as_mut() {
            fields.push((String::from("motion_ms"), J::Num(m.us as f64 / 1000.0)));
        }
    }
    let mut rep = run::report(&r, Some(&a), Some(&outputs), Some(tj));
    if let Some(f) = &fit {
        rep = fitrun::into_report(rep, &r.model, f);
    }
    if let Some(m) = &motion {
        rep = motionrun::into_report(rep, &r.model, m);
    }
    if let (true, J::Obj(f)) = (o.gemeinsam, &mut rep) {
        f.push((String::from("gemeinsam"), J::Bool(true)));
    }
    if !plat::write_file(&format!("{dir}report.json"), json::write(&rep).as_bytes()) {
        err(&format!("modeltool: kann {}report.json nicht schreiben\n", dir));
        return 2;
    }
    out(&summary(&r, &a, Some(dir), grid, render_error.as_deref()));
    if let Some(f) = &fit {
        out(&fitrun::console(&r.model, f, 40));
        if o.fit {
            match fitrun::write(dir, &r.model, f) {
                Ok(files) => out(&format!("  Prüfbogen: {}; Liste: {}pruefung.txt\n", files.iter().map(|n| format!("{dir}{n}")).collect::<Vec<_>>().join(", "), dir)),
                Err(e) => out(&format!("  kein Prüfbogen: {}; Liste: {}pruefung.txt\n", e, dir)),
            }
        }
    }
    if let Some(m) = &motion {
        out(&format!("  Bewegungsprüfung ({})\n", motionrun::timing(m)));
        out(&motionrun::console(&r.model, m, 40));
        if o.motion {
            match motionrun::write(dir, &r.model, m) {
                Ok(files) => out(&format!("  Prüfbogen: {}; Liste: {}bewegung.txt\n", files.iter().map(|n| format!("{dir}{n}")).collect::<Vec<_>>().join(", "), dir)),
                Err(e) => out(&format!("  kein Prüfbogen: {}; Liste: {}bewegung.txt\n", e, dir)),
            }
        }
    }
    extras(&r.model, dir, o, &mut cache);
    if a.ok() && fit.as_ref().is_none_or(|f| f.findings.is_empty()) && motion.as_ref().is_none_or(|m| m.findings.is_empty()) { 0 } else { 3 }
}

/// (GAME2 wave 2c) the generated textures into DIR/tex/ (MATERIAL_albedo.png, _normal.png, _orm.png) and, with
/// --beauty, the pictures for people
#[cfg(not(target_arch = "wasm32"))]
fn extras(model: &host::Model, dir: &str, o: &Options, cache: &mut texgen::TexCache) {
    if !o.no_tex && model.materials.iter().any(|m| m.texture.is_some()) {
        let tdir = format!("{dir}tex");
        let _ = plat::mkdir(&tdir);
        for m in &model.materials {
            if let Some(t) = &m.texture {
                let maps = texgen::maps(cache, t, o.tex);
                let n = maps.size as u32;
                for (k, px) in [("albedo", &maps.albedo), ("normal", &maps.normal), ("orm", &maps.orm)] {
                    let _ = plat::write_file(&format!("{tdir}/{}_{}.png", m.name, k), &bild::png(px, n, n));
                }
            }
        }
        out(&format!("  Texturen ({} Texel): {}tex/\n", o.tex, dir));
    }
    if o.beauty {
        match beauty::beauty(model, o.size, o.tex, o.cameras_only, cache) {
            Ok(b) => {
                for (n, png) in &b.files {
                    let _ = plat::write_file(&format!("{dir}{n}"), png);
                }
                let names: Vec<&str> = b.files.iter().map(|f| f.0.as_str()).collect();
                out(&format!("  Schaubilder ({}): {}\n", b.adapter, names.join(", ")));
            }
            Err(e) => out(&format!("  keine Schaubilder: {}\n", e)),
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn extras(_: &host::Model, _: &str, _: &Options, _: &mut texgen::TexCache) {}

/// the model's glTF: with textures, skins and the pose (export_rich.rs) when it has any, else lib/gltf's writer
#[cfg(not(target_arch = "wasm32"))]
fn glb_of(model: &host::Model, cache: &mut texgen::TexCache, tex: usize, gemeinsam: bool) -> Result<Vec<u8>, String> {
    if export_rich::needed(model) { export_rich::glb_mit(model, cache, tex, gemeinsam) } else { export::glb(model) }
}

#[cfg(target_arch = "wasm32")]
fn glb_of(model: &host::Model, _: &mut texgen::TexCache, _: usize, _: bool) -> Result<Vec<u8>, String> {
    export::glb(model)
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::type_complexity)]
fn pictures(model: &host::Model, o: &Options, cache: &mut texgen::TexCache) -> (Option<(Vec<(&'static str, Vec<u8>)>, Vec<u8>, f64, String)>, Option<String>) {
    match render::pictures(model, o.size, o.no_grid, cache, o.tex) {
        Ok(p) => (Some((p.views, p.sheet, p.grid, p.adapter)), None),
        Err(e) => (None, Some(e)),
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::type_complexity)]
fn pictures(_: &host::Model, _: &Options, _: &mut texgen::TexCache) -> (Option<(Vec<(&'static str, Vec<u8>)>, Vec<u8>, f64, String)>, Option<String>) {
    (None, Some(String::from("im Browser zeichnet modeltool nicht")))
}

fn run_main() -> i32 {
    let args: Vec<String> = plat::args().into_iter().skip(1).collect();
    let has = |n: &str| args.iter().any(|a| a == n);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if has("--help") || has("-h") {
        return usage();
    }
    if has("--version") || has("-V") {
        out(&format!("modeltool {} (JFLib {})\n", APP_VERSION, plat::VERSION));
        return 0;
    }
    // (GAME2 before wave 5, S33) the marks of the stages of a bake, for its cache
    #[cfg(not(target_arch = "wasm32"))]
    if has("--stufen-kennung") {
        return kennung::command(has("--mit-quellen"));
    }
    if has("--api") {
        out(&host::api_text());
        return 0;
    }
    if has("--checksum-parts") {
        let (sum, _) = checksum::stilprobe_parts(&mut |n, h| out(&format!("{:<28} {:016x}\n", n, h)));
        out(&format!("modeltool stilprobe checksum={:016x}\n", sum));
        return 0;
    }
    if has("--checksum") {
        let (sum, n) = checksum::run();
        out(&format!("modeltool checksum={:016x} results={}\n", sum, n));
        // (GAME2 wave 2c) the style sample, subdivision, skins and textures: a line of its own, the first unchanged
        let (sum, n) = checksum::stilprobe();
        out(&format!("modeltool stilprobe checksum={:016x} results={}\n", sum, n));
        // (GAME2 wave 3b) the market quarter of the town: a line of its own, the first two unchanged
        let (sum, n) = checksum::stadt();
        out(&format!("modeltool stadt checksum={:016x} results={}\n", sum, n));
        // (GAME2 wave 4b) the plants: a line of its own, the first three unchanged
        let (sum, n) = checksum::pflanzen();
        out(&format!("modeltool pflanzen checksum={:016x} results={}\n", sum, n));
        return 0;
    }
    let quick = has("--quick");
    if let Some(name) = value("--test") {
        let names: Vec<&str> = name.split(',').filter(|n| !n.is_empty()).collect();
        return selftest::run(&names, quick);
    }
    if has("--check") || args.is_empty() || args.iter().all(|a| a == "--quick" || a == "--script" || a.ends_with(".uis")) {
        return selftest::run(selftest::ALL, quick);
    }
    // (GAME2 wave 3a) a scene script cut into cells, the test landscape's collision, a baked world drawn (cellbake.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--zellen") {
        return cellbake::run(&dir, &args);
    }
    // (GAME2 before wave 5, S33) the stages of a bake: a script run on its own, the textures, the cells of what it built
    #[cfg(not(target_arch = "wasm32"))]
    if has("--lauf") {
        return geo::command(&args);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if has("--texturen") {
        return geotex::command(&args);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--zellteil") {
        return zellstufe::command(&dir, &args);
    }
    // (GAME2 foundation round, S35) the same block far away, and what one bumps into
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--fernteil") {
        return fern::command(&dir, &args);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--kollteil") {
        return kollision::command(&dir, &args);
    }
    // (L1 performance research) the baked files measured, the prototypes of other formats (platte.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if has("--platte") {
        return platte::command(&args);
    }
    // (S35) a model's pictures as textures for the GPU
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--glb-bilder") {
        return glbbilder::command(&dir, &args);
    }
    // (Munster) a tile of cloth (kachel.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(ziel) = value("--kachel") {
        return kachel::command(&ziel, &args);
    }
    // (Munster) models made elsewhere: their parts and pictures, small (vorlage.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(quelle) = value("--vorlage") {
        return vorlage::command(&quelle, &args);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(quelle) = value("--vorlage-bild") {
        return vorlage::bild_command(&quelle, &args);
    }
    // (L2 platte) the textures of a baked world's models shared (teilen.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--bilder-teilen") {
        return teilen::command(&dir, &args);
    }
    // (game 2 after wave 4, S16) a build with the check for bare walls (walls.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if has("--waende") {
        return walls::run(&args);
    }
    // (GAME2 wave 2) the style sample in game 2's picture
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--stilprobe") {
        // (GAME2 quality round) --pruefen: the style sample's fit instead of its pictures
        if has("--pruefen") {
            return fitrun::stilprobe(&dir, &args);
        }
        // (GAME2 quality round 2) --bewegung: the style sample's figure through the test poses
        if has("--bewegung") {
            return motionrun::stilprobe(&dir, &args);
        }
        return sample_look::run(&dir, &args);
    }
    // (GAME2 wave 3b) a scene script in game 2's picture
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(file) = value("--szene") {
        return szene::run(&file, &args);
    }
    // (GAME2 wave 4b) the plants in an avenue and a park: levels of detail, impostors (park.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = value("--park") {
        return park::run(&dir, &args);
    }
    let size = value("--size").and_then(|v| v.parse::<u32>().ok()).unwrap_or(512).clamp(64, 4096);
    let tex = value("--tex").and_then(|v| v.parse::<usize>().ok()).unwrap_or(512).clamp(16, 2048).next_power_of_two();
    let beauty = has("--beauty") || has("--cameras");
    // (GAME2 quality round) --pruefen [--regeln FILE.jfs]: the fit check (fitrun.rs)
    let fit_on = has("--pruefen");
    let rules = match fitrun::extra_rules(&args) {
        Ok(r) => r,
        Err(e) => {
            err(&e);
            return 2;
        }
    };
    // (GAME2 quality round 2) --bewegung [--posen P,..]: the motion check (motionrun.rs)
    let motion_on = has("--bewegung");
    let motion_rules = match motionrun::extra_rules(&args) {
        Ok(r) => r,
        Err(e) => {
            err(&e);
            return 2;
        }
    };
    let o = Options { size, no_grid: has("--no-grid"), no_images: has("--no-images"), force: has("--force") || beauty || fit_on || motion_on, gemeinsam: has("--gemeinsam"), no_tex: has("--no-tex"), beauty, cameras_only: has("--cameras"), tex, fit: fit_on, rules, motion: motion_on, motion_rules, poses: motionrun::filter(&args) };
    if let Some(dir) = value("--examples") {
        let dir = format!("{}/", dir.trim_end_matches(['/', '\\']));
        let mut worst = 0;
        for ex in examples::ALL {
            let mut loader = examples::loader;
            let code = build(&format!("{}.jfs", ex.name), ex.source, &format!("{dir}{}/", ex.name), &[], &o, &mut loader);
            worst = worst.max(code);
        }
        return worst;
    }
    // (GAME2 terrain wave) the models of a list, each as if it were called alone
    if let Some(liste) = value("--modelle") {
        let nur = value("--nur");
        return modelle(&liste, nur.as_deref(), value("--out").as_deref().unwrap_or("build/modelle"), &o);
    }
    // parameters
    let mut params: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    let mut file = None;
    while i < args.len() {
        let a = &args[i];
        if a == "--param" || a == "-p" {
            let Some(kv) = args.get(i + 1) else {
                err("modeltool: --param braucht NAME=WERT\n");
                return 2;
            };
            let Some((k, v)) = kv.split_once('=') else {
                err(&format!("modeltool: --param {}: NAME=WERT erwartet\n", kv));
                return 2;
            };
            params.retain(|(n, _)| n != k);
            params.push((k.to_string(), v.to_string()));
            i += 2;
            continue;
        }
        if a == "--out" || a == "--size" || a == "--script" || a == "--runs" || a == "--tex" || a == "--regeln" || a == "--posen" || a == "--gelesen" {
            i += 2;
            continue;
        }
        if a == "--watch" || a == "--bench" {
            match args.get(i + 1) {
                Some(f) if file.is_none() => file = Some(f.clone()),
                Some(f) => {
                    err(&format!("modeltool: zwei Skripte ({} und {}); eins je Aufruf\n", file.as_deref().unwrap_or(""), f));
                    return 2;
                }
                None => {
                    err(&format!("modeltool: {} braucht eine Datei\n", a));
                    return 2;
                }
            }
            i += 2;
            continue;
        }
        if a.starts_with("--") {
            if !matches!(a.as_str(), "--no-grid" | "--no-images" | "--force" | "--report" | "--verify-dirty" | "--beauty" | "--cameras" | "--pruefen" | "--bewegung" | "--werkstoffe" | "--gemeinsam" | "--no-tex") {
                err(&format!("modeltool: unbekannte Option {}\n", a));
                return 2;
            }
        } else if file.is_none() {
            file = Some(a.clone());
        } else {
            err(&format!("modeltool: zwei Skripte ({} und {}); eins je Aufruf\n", file.as_deref().unwrap_or(""), a));
            return 2;
        }
        i += 1;
    }
    let Some(file) = file else {
        return usage();
    };
    let file = file.replace('\\', "/");
    if has("--watch") {
        #[cfg(not(target_arch = "wasm32"))]
        return watch_ui::run(&file, &params);
        #[cfg(target_arch = "wasm32")]
        {
            err("modeltool: im Browser gibt es den Beobachtungsmodus nicht\n");
            return 2;
        }
    }
    let Some(bytes) = plat::read_file(&file) else {
        err(&format!("modeltool: kann {} nicht lesen\n", file));
        return 2;
    };
    let Ok(src) = String::from_utf8(bytes) else {
        err(&format!("modeltool: {} ist kein UTF-8\n", file));
        return 2;
    };
    let dir = run::script_dir(&file);
    // ((GAME2 before wave 5, S33) --gelesen DATEI: every file the run read, for the bake's cache)
    let mut read: Vec<(String, String)> = Vec::new();
    let keep = has("--gelesen");
    let mut loader = |p: &str| {
        let t = run::file_loader(&dir, p)?;
        if keep {
            read.push((String::from(p), t.clone()));
        }
        Ok(t)
    };
    if has("--bench") {
        let runs = value("--runs").and_then(|v| v.parse::<usize>().ok()).unwrap_or(5).clamp(1, 1000);
        return bench::run(&file, &src, &params, runs, &mut loader);
    }
    // (L3, B1) the materials with the generator's keys of their textures (gemeinsam.rs)
    #[cfg(not(target_arch = "wasm32"))]
    if has("--werkstoffe") {
        let r = run::run_script(&file, &src, &params, &mut loader);
        if !r.ok() {
            let sources = sources_of(&r, &src);
            for p in &r.problems {
                err(&run::format_problem(p, &sources));
            }
            return 1;
        }
        out(&gemeinsam::liste(&r.model, o.gemeinsam));
        return 0;
    }
    if has("--report") {
        let r = run::run_script(&file, &src, &params, &mut loader);
        let sources = sources_of(&r, &src);
        for w in run::format_warnings(&r, &sources) {
            err(&w);
        }
        if !r.ok() {
            for p in &r.problems {
                err(&run::format_problem(p, &sources));
            }
            out(&json::write(&run::report(&r, None, None, None)));
            return 1;
        }
        let a = run::analyse(&r.model);
        let mut rep = run::report(&r, Some(&a), None, None);
        let mut ok = a.ok();
        if has("--pruefen") || r.model.fit.expect.is_some() {
            let f = fitrun::check(&r.model, &o.rules);
            ok = ok && f.findings.is_empty();
            rep = fitrun::into_report(rep, &r.model, &f);
        }
        if has("--bewegung") || r.model.motion.expect.is_some() {
            let m = motionrun::check(&r.model, &o.rules, &o.motion_rules, &o.poses);
            ok = ok && m.findings.is_empty();
            rep = motionrun::into_report(rep, &r.model, &m);
        }
        out(&json::write(&rep));
        return if ok { 0 } else { 3 };
    }
    let dir = match value("--out") {
        Some(d) => format!("{}/", d.trim_end_matches(['/', '\\'])),
        None => format!("{}.out/", file.strip_suffix(".jfs").unwrap_or(&file)),
    };
    if !o.force {
        if let Some((ok, findings, warnings)) = cached(&dir, &src, &params, &o) {
            for w in &warnings {
                out(w);
            }
            out(&format!("{}: {} - unverändert seit dem letzten Lauf (derselbe Schlüssel), nicht neu gebaut\n", file, if ok { "ok" } else { "PRÜFUNG FEHLGESCHLAGEN" }));
            for f in &findings {
                out(&format!("  FEHLER: {}\n", f));
            }
            out(&format!("  Bericht: {}report.json\n", dir));
            return if ok { 0 } else { 3 };
        }
    }
    let code = build(&file, &src, &dir, &params, &o, &mut loader);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(f) = value("--gelesen").filter(|_| code == 0) {
        if let Err(e) = geodatei::write_whole(&f, geo::gelesen(&file, &src, &read, &[]).as_bytes()) {
            err(&format!("modeltool: {e}\n"));
            return 2;
        }
    }
    code
}

// a window for --watch: ui's start (its languages, the app's identity) everywhere but in the browser
#[cfg(not(target_arch = "wasm32"))]
ui::main!(run_main());
#[cfg(target_arch = "wasm32")]
rt::main!(run_main());
