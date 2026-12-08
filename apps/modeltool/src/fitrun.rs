// fitrun -- (GAME2 quality round) the fit check (fit.rs) from the command line: `modeltool FILE.jfs --pruefen` checks
// a model's parts as part of its build (the findings in the console, in report.json under "fit", the inspection
// sheet pruefbogen.png and the list pruefung.txt in its folder; exit code 3 with a finding), `modeltool --stilprobe
// DIR --pruefen` the built-in style sample of game 2 as its pictures pose it.  `--regeln FILE.jfs` adds the rules
// of a script that only states model.allow, model.exempt and model.expect_fit (the style sample's are in
// tests/stilprobe_regeln.jfs until the content states them itself).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fit::{self, Outcome, Rules};
use crate::host::Model;
use crate::json::J;
use crate::run;
// (the browser's build draws nothing and has no --stilprobe: the report's writer and the console are the others')
#[cfg(not(target_arch = "wasm32"))]
use crate::{json, out};

/// the value after `name` on the command line
fn value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// the rules of --regeln FILE (none without it); Err: the message, the script's problems
pub fn extra_rules(args: &[String]) -> Result<Rules, String> {
    let Some(file) = value(args, "--regeln") else { return Ok(Rules::default()) };
    let file = file.replace('\\', "/");
    let Some(src) = plat::read_file(&file).and_then(|b| String::from_utf8(b).ok()) else {
        return Err(format!("modeltool: kann die Regeln {} nicht lesen\n", file));
    };
    let dir = run::script_dir(&file);
    let mut loader = |p: &str| run::file_loader(&dir, p);
    run::run_rules(&file, &src, &mut loader)
}

/// the model's rules and the extra ones together
pub fn rules_of(model: &Model, extra: &Rules) -> Rules {
    let mut r = model.fit.clone();
    r.allows.extend(extra.allows.iter().cloned());
    r.exempts.extend(extra.exempts.iter().cloned());
    if r.expect.is_none() {
        r.expect = extra.expect.clone();
    }
    r
}

/// the check over the model's parts as its pictures pose them
pub fn check(model: &Model, extra: &Rules) -> Outcome {
    let meshes = crate::skinning::posed_meshes(model);
    fit::check(model, &meshes, &rules_of(model, extra))
}

/// the report's JSON with the check: "fit" before "output", its findings added to "findings", "ok" false with one
pub fn into_report(rep: J, model: &Model, o: &Outcome) -> J {
    let J::Obj(mut fields) = rep else { return rep };
    for (k, v) in fields.iter_mut() {
        match (k.as_str(), v) {
            ("ok", J::Bool(b)) => *b = *b && o.findings.is_empty(),
            ("findings", J::Arr(list)) => list.extend(o.findings.iter().map(|f| J::Str(format!("Passung: {}", fit::line(model, f))))),
            _ => {}
        }
    }
    let at = fields.iter().position(|(k, _)| k == "output").unwrap_or(fields.len());
    fields.insert(at, (String::from("fit"), fit::json(model, o)));
    J::Obj(fields)
}

/// the console's lines of a check: the summary and the first `shown` groups of findings (each by its deepest)
pub fn console(model: &Model, o: &Outcome, shown: usize) -> String {
    let gs = fit::groups(model, o);
    let mut s = format!("  {}; {} Gruppen\n", fit::summary(o), gs.len());
    for (g, grp) in gs.iter().take(shown).enumerate() {
        let (lo, hi) = fit::range_of(o, grp);
        let many = if grp.members.len() > 1 { format!(" ({} mal, {} bis {} mm)", grp.members.len(), fit::mm(lo), fit::mm(hi)) } else { String::new() };
        s.push_str(&format!("  {:>4}{}  {}\n", g + 1, many, fit::line(model, &o.findings[grp.shown])));
    }
    if gs.len() > shown {
        s.push_str(&format!("  ... und {} weitere Gruppen (pruefung.txt, report.json)\n", gs.len() - shown));
    }
    s
}

/// pruefung.txt and the inspection sheet into `dir` (ending in "/"); the sheet's file names, or why there is none
#[cfg(not(target_arch = "wasm32"))]
pub fn write(dir: &str, model: &Model, o: &Outcome) -> Result<Vec<String>, String> {
    let _ = plat::write_file(&format!("{dir}pruefung.txt"), fit::text(model, o).as_bytes());
    crate::fitsheet::write(dir, model, o)
}

#[cfg(target_arch = "wasm32")]
pub fn write(dir: &str, model: &Model, o: &Outcome) -> Result<Vec<String>, String> {
    let _ = plat::write_file(&format!("{dir}pruefung.txt"), fit::text(model, o).as_bytes());
    Err(String::from("im Browser zeichnet modeltool nicht"))
}

/// `modeltool --stilprobe DIR --pruefen [--regeln FILE] [--no-images]`: the built-in style sample checked
#[cfg(not(target_arch = "wasm32"))]
pub fn stilprobe(dir: &str, args: &[String]) -> i32 {
    let dir = format!("{}/", dir.trim_end_matches(['/', '\\']));
    if !plat::mkdir(dir.trim_end_matches('/')) {
        out(&format!("modeltool: kann den Ordner {} nicht anlegen\n", dir));
        return 2;
    }
    let extra = match extra_rules(args) {
        Ok(r) => r,
        Err(e) => {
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
    let o = check(&r.model, &extra);
    let ph: Vec<String> = ["Stücke", "Abstände", "Tiefen", "verdeckt", "schwebt", "Enden", "Öffnungen"].iter().zip(o.phase_us).map(|(n, us)| format!("{} {} ms", n, us / 1000)).collect();
    out(&format!("{}: Prüfung der Passung ({} ms: {})\n", name, o.us / 1000, ph.join(", ")));
    out(&console(&r.model, &o, 60));
    let rep = J::obj(alloc::vec![("script", J::str(name)), ("fit", fit::json(&r.model, &o)), ("timing", J::obj(alloc::vec![("fit_ms", J::Num(o.us as f64 / 1000.0))]).compact())]);
    let _ = plat::write_file(&format!("{dir}report.json"), json::write(&rep).as_bytes());
    if args.iter().any(|a| a == "--no-images") {
        let _ = plat::write_file(&format!("{dir}pruefung.txt"), fit::text(&r.model, &o).as_bytes());
    } else {
        match write(&dir, &r.model, &o) {
            Ok(files) => out(&format!("  Prüfbogen: {}{}\n", dir, files.join(&format!(", {}", dir)))),
            Err(e) => out(&format!("  kein Prüfbogen: {}\n", e)),
        }
    }
    out(&format!("  Liste: {}pruefung.txt; Bericht: {}report.json\n", dir, dir));
    if o.findings.is_empty() { 0 } else { 3 }
}
