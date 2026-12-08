// motionrun -- (GAME2 quality round 2) the motion check (motion.rs) from the command line: `modeltool FILE.jfs
// --bewegung` checks a model's skinned figures as part of its build (the findings in the console, in report.json under
// "motion", the list bewegung.txt and the inspection sheet bewegungsbogen_N.png in its folder; exit code 3 with a
// finding), `modeltool --stilprobe DIR --bewegung` the figure of the built-in style sample.  `--posen A,B` runs only
// these poses (`*` wildcards), `--regeln FILE.jfs` adds the rules of a script that only states model.motion_allow,
// model.joint_range, model.expect_motion (and the fit check's model.allow: they hold for the poses' penetrations).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::host::Model;
use crate::json::J;
use crate::motion::{self, Outcome, Rules};
use crate::motionreport as rep;
use crate::run;
// (the browser's build draws nothing and has no --stilprobe: the report's writer and the console are the others')
#[cfg(not(target_arch = "wasm32"))]
use crate::{json, out};

/// the value after `name` on the command line
fn value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// the poses of --posen (comma separated)
pub fn filter(args: &[String]) -> Vec<String> {
    value(args, "--posen").map(|v| v.split(',').filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// the motion rules of --regeln FILE (none without it); Err: the message, the script's problems
pub fn extra_rules(args: &[String]) -> Result<Rules, String> {
    let Some(file) = value(args, "--regeln") else { return Ok(Rules::default()) };
    let file = file.replace('\\', "/");
    let Some(src) = plat::read_file(&file).and_then(|b| String::from_utf8(b).ok()) else {
        return Err(format!("modeltool: kann die Regeln {} nicht lesen\n", file));
    };
    let dir = run::script_dir(&file);
    let mut loader = |p: &str| run::file_loader(&dir, p);
    run::run_rules_all(&file, &src, &mut loader).map(|r| r.1)
}

/// the check over the model's figures with the model's rules and the extra ones (fit and motion)
pub fn check(model: &Model, fit_extra: &crate::fit::Rules, extra: &Rules, filter: &[String]) -> Outcome {
    let rules = model.motion.with(extra);
    let fit_rules = crate::fitrun::rules_of(model, fit_extra);
    motion::check(model, &rules, &fit_rules, filter)
}

/// the report's JSON with the check: "motion" before "output", its findings added to "findings", "ok" false with one
pub fn into_report(r: J, model: &Model, o: &Outcome) -> J {
    let J::Obj(mut fields) = r else { return r };
    for (k, v) in fields.iter_mut() {
        match (k.as_str(), v) {
            ("ok", J::Bool(b)) => *b = *b && o.findings.is_empty(),
            ("findings", J::Arr(list)) => list.extend(o.findings.iter().map(|f| J::Str(format!("Bewegung: {}", rep::line(model, o, f))))),
            _ => {}
        }
    }
    let at = fields.iter().position(|(k, _)| k == "output").unwrap_or(fields.len());
    fields.insert(at, (String::from("motion"), rep::json(model, o)));
    J::Obj(fields)
}

/// the console's lines: the summary and the first `shown` groups (each by its worst)
pub fn console(model: &Model, o: &Outcome, shown: usize) -> String {
    let gs = rep::groups(o);
    let mut s = format!("  {}; {} Gruppen\n", rep::summary(o), gs.len());
    for (g, grp) in gs.iter().enumerate().take(shown) {
        let (lo, hi) = rep::range_of(o, grp);
        let k = o.findings[grp.shown].kind;
        let many = if grp.members.len() > 1 { format!(" ({} mal, {} bis {})", grp.members.len(), rep::amount(k, lo), rep::amount(k, hi)) } else { String::new() };
        s.push_str(&format!("  {:>4}{}  {}\n", g + 1, many, rep::line(model, o, &o.findings[grp.shown])));
    }
    if gs.len() > shown {
        s.push_str(&format!("  ... und {} weitere Gruppen (bewegung.txt, report.json)\n", gs.len() - shown));
    }
    s
}

/// bewegung.txt and the inspection sheet into `dir` (ending in "/"); the sheet's file names, or why there is none
#[cfg(not(target_arch = "wasm32"))]
pub fn write(dir: &str, model: &Model, o: &Outcome) -> Result<Vec<String>, String> {
    let _ = plat::write_file(&format!("{dir}bewegung.txt"), rep::text(model, o).as_bytes());
    crate::motionsheet::write(dir, model, o)
}

#[cfg(target_arch = "wasm32")]
pub fn write(dir: &str, model: &Model, o: &Outcome) -> Result<Vec<String>, String> {
    let _ = plat::write_file(&format!("{dir}bewegung.txt"), rep::text(model, o).as_bytes());
    Err(String::from("im Browser zeichnet modeltool nicht"))
}

/// the timing of a check for the console
pub fn timing(o: &Outcome) -> String {
    let ph: Vec<String> = ["Körper", "Posen", "Verrutschen", "Querschnitte", "Kanten", "Selbst", "Passung", "Ruhe"].iter().zip(o.phase_us).map(|(n, us)| format!("{} {} ms", n, us / 1000)).collect();
    format!("{} ms: {}", o.us / 1000, ph.join(", "))
}

/// `modeltool --stilprobe DIR --bewegung [--posen ..] [--regeln FILE] [--no-images]`: the built-in style sample's
/// figure checked
#[cfg(not(target_arch = "wasm32"))]
pub fn stilprobe(dir: &str, args: &[String]) -> i32 {
    let dir = format!("{}/", dir.trim_end_matches(['/', '\\']));
    if !plat::mkdir(dir.trim_end_matches('/')) {
        out(&format!("modeltool: kann den Ordner {} nicht anlegen\n", dir));
        return 2;
    }
    let (fit_extra, extra) = match (crate::fitrun::extra_rules(args), extra_rules(args)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            out(&e);
            return 2;
        }
    };
    let Some(&(name, src)) = crate::stilprobe::ASSETS.iter().find(|a| a.0 == "strassenecke.jfs") else { return 2 };
    let mut loader = crate::stilprobe::loader;
    let r = run::run_script(name, src, &[], &mut loader);
    if !r.ok() {
        for p in &r.problems {
            out(&run::format_problem(p, &[(String::from(name), String::from(src))]));
        }
        return 1;
    }
    let o = check(&r.model, &fit_extra, &extra, &filter(args));
    out(&format!("{}: Bewegungsprüfung ({})\n", name, timing(&o)));
    out(&console(&r.model, &o, 60));
    let report = J::obj(alloc::vec![("script", J::str(name)), ("motion", rep::json(&r.model, &o)), ("timing", J::obj(alloc::vec![("motion_ms", J::Num(o.us as f64 / 1000.0))]).compact())]);
    let _ = plat::write_file(&format!("{dir}report.json"), json::write(&report).as_bytes());
    if args.iter().any(|a| a == "--no-images") {
        let _ = plat::write_file(&format!("{dir}bewegung.txt"), rep::text(&r.model, &o).as_bytes());
    } else {
        match write(&dir, &r.model, &o) {
            Ok(files) => out(&format!("  Prüfbogen: {}{}\n", dir, files.join(&format!(", {}", dir)))),
            Err(e) => out(&format!("  kein Prüfbogen: {}\n", e)),
        }
    }
    out(&format!("  Liste: {}bewegung.txt; Bericht: {}report.json\n", dir, dir));
    if o.findings.is_empty() { 0 } else { 3 }
}
