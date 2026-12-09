// gamecad -- GameCAD (docs/GAMECAD.md): a small CAD to draw and plan game 2's town in 2D before the house grammar builds
// it in 3D.  Stages GC1 (the core: the plan, its file, its checks, the export as a JFScript module and as pictures),
// GC2 (the editor, in JFDiagrammer's look) and GC3 (the derived geometry: street areas, blocks, parcels, bridges from
// lib/geom).
//
//   gamecad [PLAN.citymap]                  the editor (src/app.rs): draw, check, save, export
//   gamecad --check [--quick]               every test group without a window (tests/check.uis); exit code 1 on a failure
//   gamecad --test NAME[,NAME]              groups: model file fuzz checks export script draw derive draft draft2 town
//   gamecad --pruefen PLAN [--out DIR]      the plan's checks: DIR/pruefung.txt, DIR/pruefbogen_N.png (the place ringed
//                                           red, the two things involved orange and blue), DIR/befunde.png; exit 3 on a
//                                           finding
//   gamecad --png PLAN OUT.png [--view world|town|market|all|X0,Y0,X1,Y1] [--size WxH]   a picture
//   gamecad --export PLAN OUT.jfs           the plan as a JFScript module (citymap.jfs) for game 2's town modules
//   gamecad --resave IN OUT                 read and write again: the file in its one form
//   gamecad --derive IN OUT                 (GC3) the derived blocks, parcels and bridges made again (derive.rs)
//
// The parts: the plan (model.rs), its file (format.rs), plane geometry (geo.rs), the checks (checks.rs), the export
// (export.rs), the derivation (derive.rs), the drawing on render2d (draw.rs), the names (labels.rs), the inspection
// sheets (sheet.rs), the editor (app.rs, view.rs, tools.rs, panel.rs; its window shell.rs, ribbon.rs, backstage.rs,
// icons.rs) and the tests (t_*.rs).
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

mod app;
mod backstage;
mod checks;
mod derive;
mod draw;
mod export;
mod format;
mod geo;
mod icons;
mod labels;
mod model;
mod panel;
mod ribbon;
mod shell;
mod sheet;
mod t_core;
mod t_draft;
mod t_town;
mod tools;
mod town;
mod view;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// the app's own version: version= of apps/gamecad/PACKAGE (the library's is ui::VERSION)
pub const APP_VERSION: &str = rt::app_version!();

/// the first draft of the town (apps/gamecad/plans/entwurf_1.citymap), built in for the tests
pub const DRAFT: &[u8] = include_bytes!("../plans/entwurf_1.citymap");
/// the second draft (apps/gamecad/plans/entwurf_2.citymap): the grown old town, its blocks and parcels by GC3
pub const DRAFT2: &[u8] = include_bytes!("../plans/entwurf_2.citymap");

pub fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

/// a test group's counts and its output
pub struct Ctx {
    pub group: &'static str,
    pub quick: bool,
    pub checks: u64,
    pub failed: u64,
}

impl Ctx {
    pub fn ok(&mut self, cond: bool, what: &str) -> bool {
        self.checks += 1;
        if !cond {
            self.failed += 1;
            out(&format!("FAIL {}: {}\n", self.group, what));
        }
        cond
    }

    pub fn note(&self, s: &str) {
        out(&format!("  {}: {}\n", self.group, s));
    }
}

pub const GROUPS: &[&str] = &["model", "file", "fuzz", "checks", "export", "script", "draw", "derive", "draft", "draft2", "town"];

fn run_groups(names: &[&str], quick: bool) -> i32 {
    let (mut checks, mut failed) = (0u64, 0u64);
    for &name in names {
        let Some(&group) = GROUPS.iter().find(|g| **g == name) else {
            out(&format!("gamecad: unknown group {} (groups: {})\n", name, GROUPS.join(" ")));
            return 2;
        };
        let mut c = Ctx { group, quick, checks: 0, failed: 0 };
        let t0 = plat::time_us();
        match group {
            "model" => t_core::model(&mut c),
            "file" => t_core::file(&mut c),
            "fuzz" => t_core::fuzz(&mut c),
            "checks" => t_core::checks(&mut c),
            "export" => t_core::export(&mut c),
            "script" => t_core::script(&mut c),
            "draw" => t_core::draw(&mut c),
            "derive" => t_draft::derive(&mut c),
            "draft2" => t_draft::draft2(&mut c),
            "town" => t_town::town(&mut c),
            _ => t_draft::draft(&mut c),
        }
        let ms = (plat::time_us() - t0) / 1000;
        out(&format!("{:<8} {:>7} checks, {} failed ({} ms)\n", group, c.checks, c.failed, ms));
        checks += c.checks;
        failed += c.failed;
    }
    out(&format!("gamecad: {} von {} Prüfungen bestanden\n", checks - failed, checks));
    if failed == 0 { 0 } else { 1 }
}

/// a plan from a file, or the reason
pub fn load(path: &str) -> Result<model::Plan, String> {
    let Some(b) = plat::read_file(path) else {
        return Err(format!("{path}: die Datei lässt sich nicht lesen"));
    };
    format::read(&b).map_err(|e| format!("{path}: {}", e.text()))
}

/// the file name of a path
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn cli_png(args: &[String], plan: &str, outp: &str) -> i32 {
    let p = match load(plan) {
        Ok(p) => p,
        Err(e) => {
            out(&format!("{e}\n"));
            return 1;
        }
    };
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let (w, h) = value("--size").and_then(|s| {
        let (a, b) = s.split_once('x')?;
        Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))
    }).unwrap_or((1600, 1200));
    let view = value("--view").unwrap_or_else(|| String::from("all"));
    let Some((b, title)) = sheet::view_box(&p, &view) else {
        out(&format!("gamecad: unknown view {view} (world town market all X0,Y0,X1,Y1)\n"));
        return 2;
    };
    let cam = draw::fit(b, (w, h), 0.02);
    let title = format!("{} – {}", p.name, title);
    match draw::picture(&p, &cam, w, h, &title).ok().and_then(|img| draw::png(&img, w, h)) {
        Some(bytes) if plat::write_file(outp, &bytes) => {
            out(&format!("{outp}: {w} x {h}, {:.3} m/px\n", cam.scale));
            0
        }
        _ => {
            out(&format!("{outp}: not written\n"));
            1
        }
    }
}

fn run() -> i32 {
    let args: Vec<String> = plat::args().into_iter().skip(1).collect();
    let quick = args.iter().any(|a| a == "--quick");
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let value2 = |name: &str| args.iter().position(|a| a == name).and_then(|i| Some((args.get(i + 1)?.clone(), args.get(i + 2)?.clone())));
    if args.iter().any(|a| a == "--version" || a == "-V") {
        out(&format!("gamecad {} (JFLib {})\n", APP_VERSION, plat::VERSION));
        return 0;
    }
    if let Some(name) = value("--test") {
        let names: Vec<&str> = name.split(',').collect();
        return run_groups(&names, quick);
    }
    if args.iter().any(|a| a == "--check") {
        return run_groups(GROUPS, quick);
    }
    if args.iter().any(|a| a == "--pruefen") {
        let Some(plan) = value("--pruefen") else {
            out("Aufruf: gamecad --pruefen PLAN.citymap [--out ORDNER]\n");
            return 2;
        };
        let dir = value("--out").unwrap_or_else(|| String::from(plan.trim_end_matches(".citymap")) + ".pruefung");
        return sheet::cli(&plan, &dir);
    }
    if args.iter().any(|a| a == "--png") {
        let Some((plan, outp)) = value2("--png") else {
            out("Aufruf: gamecad --png PLAN.citymap BILD.png [--view world|town|market|all|X0,Y0,X1,Y1] [--size BxH]\n");
            return 2;
        };
        return cli_png(&args, &plan, &outp);
    }
    if args.iter().any(|a| a == "--export") {
        let Some((plan, outp)) = value2("--export") else {
            out("Aufruf: gamecad --export PLAN.citymap citymap.jfs\n");
            return 2;
        };
        let p = match load(&plan) {
            Ok(p) => p,
            Err(e) => {
                out(&format!("{e}\n"));
                return 1;
            }
        };
        let rep = checks::check(&p);
        let text = export::jfs(&p, &rep, file_name(&plan));
        if !plat::write_file(&outp, text.as_bytes()) {
            out(&format!("{outp}: not written\n"));
            return 1;
        }
        out(&format!("{outp}: {} bytes, {} findings in the plan\n", text.len(), rep.findings.len()));
        return 0;
    }
    if args.iter().any(|a| a == "--derive") {
        let Some((inp, outp)) = value2("--derive") else {
            out("Aufruf: gamecad --derive EIN.citymap AUS.citymap\n");
            return 2;
        };
        let p = match load(&inp) {
            Ok(p) => p,
            Err(e) => {
                out(&format!("{e}\n"));
                return 1;
            }
        };
        let Some((d, info)) = derive::derive(&p) else {
            out("gamecad: lib/geom could not derive the plan\n");
            return 1;
        };
        let text = format::write(&d);
        if !plat::write_file(&outp, text.as_bytes()) {
            out(&format!("{outp}: not written\n"));
            return 1;
        }
        let rep = checks::check(&d);
        out(&format!("{outp}: {} blocks, {} parcels, {} bridges derived ({} spanned by hand, {} land-locked parcels left out); {} findings\n", info.blocks,
                     info.parcels, info.bridges, info.kept, info.dropped, rep.findings.len()));
        for n in info.notes.iter().take(20) {
            out(&format!("  {n}\n"));
        }
        return 0;
    }
    if args.iter().any(|a| a == "--resave") {
        let Some((inp, outp)) = value2("--resave") else {
            out("Aufruf: gamecad --resave EIN.citymap AUS.citymap\n");
            return 2;
        };
        return match load(&inp) {
            Ok(p) => {
                let text = format::write(&p);
                if plat::write_file(&outp, text.as_bytes()) {
                    out(&format!("{outp}: {} objects, {} bytes\n", p.items.len(), text.len()));
                    0
                } else {
                    1
                }
            }
            Err(e) => {
                out(&format!("{e}\n"));
                1
            }
        };
    }
    app::launch()
}

ui::main!({
    ui::i18n::set_catalog(ui::i18n::Catalog::from_tsv(include_str!("locales/ui.tsv")).with_library_languages());
    run()
});
