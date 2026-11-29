// bench -- `modeltool --bench FILE.jfs [--runs N] [--param NAME=VALUE ...]`: the measurement of JFScript's speed
// target for modeltool (G6 in JFScript's docs/RICHTUNG.md, stage S5: "the script part of a model with 1000 parts
// in under 1 s, the geometry is computed by Rust"; docs/S5_MEASUREMENTS.md, the model examples/siedlung.jfs).
//
// The script runs N times (after one run to warm up), without files or pictures.  Each run is split into
// compiling (script::compile_api with the host's description), the VM (the run without the time in host
// functions: interpreting, the VM's side of every host call, the operators and properties of a vec, the
// collector, compiling the modules), the host functions (geom.*, profile.*, the methods of a mesh, model.add:
// the geometry in Rust and the host's side of a call), finishing the parts (UV, the cache key) and the checks of
// the model (run::analyse).  Medians with the smallest and largest value.  One more run counts the host functions
// by name; it is not among the N, because counting costs time in the VM's share.  Then small loops measure what
// the VM and a host call cost per round.  The last line is the same as JSON ("bench {...}") for
// tools/script_bench.py.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::json::J;
use crate::{out, run};

/// median, smallest, largest
fn stats(v: &[u64]) -> (u64, u64, u64) {
    let mut s = v.to_vec();
    s.sort_unstable();
    if s.is_empty() {
        return (0, 0, 0);
    }
    let n = s.len();
    let med = if n % 2 == 1 { s[n / 2] } else { (s[n / 2 - 1] + s[n / 2]) / 2 };
    (med, s[0], s[n - 1])
}

fn ms(us: u64) -> f64 {
    us as f64 / 1000.0
}

/// "12.3 (11.9 – 13.0)"
fn line(what: &str, v: &[u64]) -> String {
    let (m, lo, hi) = stats(v);
    format!("  {:<46} {:>9.2} ms  ({:.2} – {:.2})\n", what, ms(m), ms(lo), ms(hi))
}

/// the small loops: (key, label, setup, body, rounds); each body runs `rounds` times in `for k in 0..rounds`
const MICRO: &[(&str, &str, &str, &str, u64)] = &[
    ("empty", "leere Schleife: s = k", "let s = 0", "s = k", 200_000),
    ("field", "Feld einer Map lesen: s = p.mat", "let s = 0\nlet p = {m: 1, mat: 2, name: 3}", "s = p.mat", 200_000),
    ("call", "Skriptfunktion: s = f(k)", "let s = 0\nfn f(x) { return x }", "s = f(k)", 200_000),
    ("map", "Map bauen: s = {m: k, mat: \"putz\", name: \"t\"}", "let s = 0", "s = {m: k, mat: \"putz\", name: \"t\"}", 100_000),
    ("text", "Text mit Zahlen: s = \"haus ${k} ${x}\"", "let s = 0\nlet x = 2.75", "s = \"haus ${k} ${x}\"", 100_000),
    ("host", "Host-Funktion: s = vec(1, 2, 3)", "let s = 0", "s = vec(1, 2, 3)", 100_000),
    ("prop", "Eigenschaft eines vec: s = a.x", "let s = 0\nlet a = vec(1, 2, 3)", "s = a.x", 100_000),
    ("op", "Operator eines vec: a = a + d", "let a = vec(1, 2, 3)\nlet d = vec(0.001, 0, 0)", "a = a + d", 100_000),
    ("method", "Methode eines Mesh (12 Dreiecke): s = b.move(0.1, 0, 0)", "let s = 0\nlet b = geom.box(1, 1, 1)", "s = b.move(0.1, 0, 0)", 50_000),
    ("add", "model.add(b, \"grau\", \"t\") (12 Dreiecke)", "let b = geom.box(1, 1, 1)", "model.add(b, \"grau\", \"t\")", 10_000),
];

/// one small loop: (ns per round of the loop, of them ns in host functions)
fn micro(setup: &str, body: &str, rounds: u64) -> (f64, f64) {
    let src = format!("{}\nfor k in 0..{} {{ {} }}\nmodel.add(geom.box(1, 1, 1))\n", setup, rounds, body);
    let mut none = |_: &str| -> Result<String, String> { Err(String::from("keine Module")) };
    let r = run::run_script_with("micro.jfs", &src, &[], &mut none, false);
    if !r.ok() {
        out(&format!("  FEHLER in der Schleife \"{}\": {}\n", body, r.problems.first().map_or("", |p| p.message.as_str())));
        return (0.0, 0.0);
    }
    // the loop: the run without compiling and finishing (the setup and the one box at the end are in it, < 1 %)
    let loop_us = (r.script_us + r.host_us).saturating_sub(r.compile_us + r.finish_us);
    (loop_us as f64 * 1000.0 / rounds as f64, r.host_us as f64 * 1000.0 / rounds as f64)
}

/// --bench FILE.jfs -> exit code (0: the script ran; 1: it failed)
pub fn run(file: &str, src: &str, params: &[(String, String)], runs: usize, loader: &mut dyn FnMut(&str) -> Result<String, String>) -> i32 {
    let runs = runs.max(1);
    // a run to warm up (and to see that it works)
    let first = run::run_script_with(file, src, params, loader, false);
    if !first.ok() {
        for p in &first.problems {
            out(&run::format_problem(p, &[(String::from(file), String::from(src))]));
        }
        return 1;
    }
    let (mut total, mut compile, mut vm, mut host, mut finish, mut check, mut script) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut last = first;
    let mut analysis = None;
    for _ in 0..runs {
        let t0 = plat::time_us();
        let r = run::run_script_with(file, src, params, loader, false);
        total.push(plat::time_us().saturating_sub(t0));
        let a = run::analyse(&r.model);
        compile.push(r.compile_us);
        finish.push(r.finish_us);
        host.push(r.host_us);
        vm.push(r.script_us.saturating_sub(r.compile_us + r.finish_us));
        script.push(r.script_us.saturating_sub(r.finish_us));
        check.push(a.check_us);
        last = r;
        analysis = Some(a);
    }
    let Some(a) = analysis else { return 1 };
    let tris: u64 = last.model.parts.iter().map(|p| p.mesh.triangle_count() as u64).sum();
    out(&format!(
        "modeltool --bench {}: {} Läufe nach einem zum Aufwärmen; Median (kleinster – größter)\n  Modell: {} Teile, {} Dreiecke, {} Meshes gemacht (höchstens {} zugleich), Brennstoff {}, {} Sammlungen, {}\n",
        file,
        runs,
        last.model.parts.len(),
        tris,
        last.meshes,
        last.meshes_peak,
        last.fuel,
        last.collections,
        if a.ok() { "alle Prüfungen bestanden" } else { "PRÜFUNG FEHLGESCHLAGEN" }
    ));
    let mut s = String::new();
    s.push_str(&line("übersetzen (compile_api mit der Beschreibung)", &compile));
    s.push_str(&line("VM (der Lauf ohne die Host-Funktionen)", &vm));
    s.push_str(&line("Host-Funktionen (Geometrie, model.add)", &host));
    s.push_str(&line("Teile fertig machen (UV, Schlüssel)", &finish));
    s.push_str(&line("= run_script", &total));
    s.push_str(&line("Prüfungen des Modells (analyse)", &check));
    s.push_str(&line("Skript-Teil nach G6 (übersetzen + VM)", &script));
    out(&s);
    let (script_ms, _, _) = stats(&script);
    out(&format!("  Ziel G6: Skript-Teil unter 1000 ms -> {}\n", if script_ms < 1_000_000 { "eingehalten" } else { "VERFEHLT" }));

    // the host functions by name (one more run that counts)
    let pr = run::run_script_with(file, src, params, loader, true);
    let prof = pr.prof.unwrap_or_default();
    let mut calls = prof.calls.clone();
    calls.sort_by(|x, y| y.3.cmp(&x.3).then(y.2.cmp(&x.2)));
    let n_calls: u64 = calls.iter().map(|c| c.2).sum();
    out(&format!(
        "Host-Funktionen nach Namen (ein Lauf mit Zählung): {} Aufrufe, {:.2} ms; dazu {} Operatoren und {} Eigenschaften eines vec oder Mesh und {} freigegebene Meshes ({:.2} ms), beides im Anteil der VM\n",
        n_calls,
        ms(pr.host_us),
        prof.ops,
        prof.gets,
        prof.drops,
        ms(prof.drop_us)
    ));
    let mut by_name = Vec::new();
    for (ty, name, n, us) in &calls {
        let shown = if ty.is_empty() { name.clone() } else { format!("{}.{}()", ty, name) };
        out(&format!("  {:<28} {:>7} Aufrufe {:>9.2} ms {:>8.2} µs/Aufruf\n", shown, n, ms(*us), *us as f64 / (*n).max(1) as f64));
        by_name.push(J::obj(alloc::vec![("name", J::Str(shown)), ("calls", J::Int(*n as i64)), ("ms", J::Num(ms(*us)))]));
    }

    // the small loops
    out(&format!("Was eine Runde kostet (Schleifen, Median aus {} Läufen): ns je Runde, davon in Host-Funktionen; abzüglich der leeren Schleife\n", runs));
    let mut micro_j = Vec::new();
    let mut empty = 0.0;
    for (key, label, setup, body, rounds) in MICRO {
        let mut per = Vec::new();
        let mut hostp = Vec::new();
        for _ in 0..runs {
            let (p, h) = micro(setup, body, *rounds);
            per.push((p * 1000.0) as u64);
            hostp.push((h * 1000.0) as u64);
        }
        let p = stats(&per).0 as f64 / 1000.0;
        let h = stats(&hostp).0 as f64 / 1000.0;
        if *key == "empty" {
            empty = p;
        }
        let extra = if *key == "empty" { String::new() } else { format!(" -> {:.0} ns mehr: VM {:.0}, Host {:.0}", p - empty, p - empty - h, h) };
        out(&format!("  {:<56} {:>8.0} ns{}\n", label, p, extra));
        micro_j.push((*key, J::obj(alloc::vec![("ns", J::Num(p)), ("host_ns", J::Num(h))])));
    }

    let st = |v: &[u64]| J::Num(ms(stats(v).0));
    let j = J::obj(alloc::vec![
        ("file", J::str(file)),
        ("runs", J::Int(runs as i64)),
        ("parts", J::Int(last.model.parts.len() as i64)),
        ("triangles", J::Int(tris as i64)),
        ("meshes", J::Int(last.meshes as i64)),
        ("fuel", J::Int(last.fuel as i64)),
        ("collections", J::Int(last.collections as i64)),
        ("ok", J::Bool(a.ok())),
        ("compile_ms", st(&compile)),
        ("vm_ms", st(&vm)),
        ("host_ms", st(&host)),
        ("finish_ms", st(&finish)),
        ("run_ms", st(&total)),
        ("check_ms", st(&check)),
        ("script_ms", st(&script)),
        ("host_calls", J::Int(n_calls as i64)),
        ("ops", J::Int(prof.ops as i64)),
        ("gets", J::Int(prof.gets as i64)),
        ("drops", J::Int(prof.drops as i64)),
        ("drop_ms", J::Num(ms(prof.drop_us))),
        ("by_name", J::Arr(by_name)),
        ("micro", J::obj(micro_j)),
    ]);
    out(&format!("bench {}\n", crate::json::write(&j.compact()).trim()));
    0
}
