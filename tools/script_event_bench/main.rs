// script_event_bench -- the third speed target of JFScript (G6 of its docs/RICHTUNG.md, stage S5): "an event
// handler (selection changed) in under 5 ms, so the interface does not stutter".  A minimal host: a document
// (a host object, the global `doc`) with SHAPES shapes (host objects with id, x and name), its selection (a list
// of shapes, made new at every read, as an app's object model would give it) and the event selection_changed.
// The script's handler runs through Vm::emit, as an app runs it: each call an invocation of its own with fuel
// and limits.  Three handlers of growing weight, each with a selection of 1, 10, 1000 and 10 000 shapes (half
// the drawing: "select all" on a big page); per case --rounds events (at most 2 000 000 selected shapes in all,
// so 200 for 10 000) after a tenth as many to warm up, each timed alone: the mean, the 99th percentile and the
// largest (that one includes the collector's runs and whatever else the machine did).
//
//   script_event_bench [--rounds N]
//
// The last lines are machine-readable ("event KEY SELECTED MEAN_US P99_US MAX_US FUEL COLLECTIONS") for
// tools/script_bench.py.  It belongs in JFScript's repository (scripttest --bench); docs/S5_MEASUREMENTS.md.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use script::{Cx, Fail, Host, Limits, Object, Status, Value, Vm};

/// the shapes of the document
const SHAPES: u64 = 20_000;

/// the handlers: (key, what it does, the script that registers it)
const HANDLERS: &[(&str, &str, &str)] = &[
    ("empty", "leerer Handler", "doc.on(\"selection_changed\", fn(d) { })\n"),
    (
        "count",
        "über die Auswahl zählen (wie die Messung von S6)",
        "let hits = 0\ndoc.on(\"selection_changed\", fn(d) { for s in doc.selection { hits += 1 } })\n",
    ),
    (
        "status",
        "Statuszeile: x jedes Shapes lesen, einen Text bauen",
        "let status = \"\"\n\
         doc.on(\"selection_changed\", fn(d) {\n\
           let sel = doc.selection\n\
           let sx = 0.0\n\
           for s in sel { sx += s.x }\n\
           status = \"${len(sel)} Shapes, Mitte x = ${sx / len(sel)}, das erste: ${sel[0].name}\"\n\
         })\n",
    ),
];

/// how many shapes are selected
const SELECTED: &[u64] = &[1, 10, 1000, 10_000];

/// the document's model
struct Doc {
    sel: Vec<u64>,
    xs: Vec<f64>,
}

impl Host for Doc {
    fn call(&mut self, _: &mut Cx, _: &str, _: &[Value]) -> Result<Value, Fail> {
        Err(Fail::Unknown)
    }

    fn get(&mut self, cx: &mut Cx, obj: Object, name: &str) -> Result<Value, Fail> {
        match (obj.ty, name) {
            ("doc", "selection") => {
                let mut items = Vec::with_capacity(self.sel.len());
                for &id in &self.sel {
                    items.push(cx.new_object("shape", id)?);
                }
                cx.new_list(items)
            }
            ("doc", "count") => Ok(Value::Int(self.xs.len() as i64)),
            ("shape", "id") => Ok(Value::Int(obj.id as i64)),
            ("shape", "x") => Ok(Value::Float(self.xs.get(obj.id as usize).copied().unwrap_or(0.0))),
            ("shape", "name") => cx.new_str(&format!("Rechteck.{}", obj.id)),
            _ => Err(Fail::Unknown),
        }
    }

    fn listen(&mut self, _: &mut Cx, obj: Object, event: &str, _: bool) -> Result<(), Fail> {
        if obj.ty == "doc" && event == "selection_changed" { Ok(()) } else { Err(Fail::Unknown) }
    }
}

fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

/// one case: (mean µs, 99th percentile µs, largest µs, fuel of one handler, the collector's runs) or the error
fn case(src: &str, selected: u64, rounds: usize) -> Result<(f64, u64, u64, u64, u32), String> {
    let prog = script::compile_with("handler.jfs", src, &["doc"]).map_err(|d| format!("{:?}", d))?;
    let mut vm = Vm::new(&prog, Limits::default());
    let mut host = Doc { sel: Vec::new(), xs: (0..SHAPES).map(|i| (i % 100) as f64 * 0.5).collect() };
    let doc = vm.new_object("doc", 0).map_err(|e| e.msg)?;
    vm.set_global("doc", doc);
    loop {
        match vm.run(&mut host, u64::MAX) {
            Status::Done(_) => break,
            Status::Error(e) => return Err(e.msg),
            Status::Yielded | Status::Paused(_) => {}
        }
    }
    let warm = rounds / 10;
    let mut times = Vec::with_capacity(rounds);
    let mut fuel = 0;
    for r in 0..warm + rounds {
        // another selection each time, as a user clicks around
        let start = (r as u64 * 7919) % (SHAPES - selected);
        host.sel = (start..start + selected).collect();
        let t0 = plat::time_us();
        let handled = vm.emit(&mut host, doc, "selection_changed", &[doc]).map_err(|e| e.msg)?;
        let us = plat::time_us().saturating_sub(t0);
        if let Some(e) = handled.first().and_then(|h| h.error.as_ref()) {
            return Err(e.msg.clone());
        }
        if r >= warm {
            times.push(us);
            fuel = handled.first().map_or(0, |h| h.fuel);
        }
    }
    let mean = times.iter().sum::<u64>() as f64 / times.len().max(1) as f64;
    times.sort_unstable();
    let p99 = times.get(times.len() * 99 / 100).copied().unwrap_or(0);
    let max = times.last().copied().unwrap_or(0);
    Ok((mean, p99, max, fuel, vm.collections()))
}

fn run() -> i32 {
    let rounds = plat::arg_value("--rounds").and_then(|v| v.parse::<usize>().ok()).unwrap_or(2000).max(10);
    out(&format!(
        "script_event_bench: ein Dokument mit {} Shapes, Ereignis selection_changed über Vm::emit; {} Ereignisse je Fall (bei 10 000 markierten 200) nach einem Zehntel davon zum Aufwärmen; µs je Ereignis (Ziel G6: unter 5000 µs)\n",
        SHAPES, rounds
    ));
    let mut lines = Vec::new();
    let mut failed = false;
    for (key, what, src) in HANDLERS {
        for &k in SELECTED {
            let n = rounds.min((2_000_000 / k as usize).max(100));
            match case(src, k, n) {
                Ok((mean, p99, max, fuel, gc)) => {
                    out(&format!("  {:<52} {:>5} markiert: Mittel {:>9.2} µs, 99 % {:>6} µs, höchstens {:>6} µs; Brennstoff {:>6}, {} Sammlungen\n", what, k, mean, p99, max, fuel, gc));
                    lines.push(format!("event {} {} {:.3} {} {} {} {}\n", key, k, mean, p99, max, fuel, gc));
                }
                Err(e) => {
                    out(&format!("  FEHLER {} ({} markiert): {}\n", what, k, e));
                    failed = true;
                }
            }
        }
    }
    for l in &lines {
        out(l);
    }
    if failed { 1 } else { 0 }
}

rt::main!(run());
