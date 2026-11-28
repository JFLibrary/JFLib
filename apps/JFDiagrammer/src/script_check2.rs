// script_check2 -- (S6 wave 2) the app's glue to jfscript-ide without a window, part of
// --check-scripts (script_check.rs), and --write-script-files DIR for visio_check
//
//   ide_checks(h)            a real ide::Ide (the runner, its sets, its frames of rights) ticked by
//                            hand through script_events::Glue::tick_doc, as the app's timer does:
//                            a run as one undo step (also split over ticks by the frame's fuel),
//                            a handler of selection_changed on the canvas' selection, the rounds of
//                            events (a listener that changes its own cell stops after 8 rounds;
//                            a timer that keeps changing a cell is no chain), the listeners of a
//                            deleted shape gone in every set, the app's gestures as events
//                            (Change::effects, cell names), undo as events
//   write_files(dir)         s6-skripte.vsdx (two scripts, three shapes) and s6-skripte.vsdm (the
//                            same with a VBA placeholder next to the scripts), each read back

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::ops::{self, Basic};
use diagram_core::{CellAddr, Change, DocKind, Document, Owner, RowKey, SecKey, ShapeRef};
use diagram_io::vsdx::{self, Format, Limits, Measure, WriteOptions};
use ide::{Arg, Budget, Config, Ide, Script};

use crate::script_check::H;
use crate::script_events::{self, Glue};
use crate::script_host::{ScriptModel, StencilRef, EV_ADDED, EV_CELL, EV_DELETED};
use crate::script_store::{self, DocScript};

/// a drawing, its engine and model, a real Ide and the glue between them (see the module comment)
struct IdeBed {
    ide: Ide,
    doc: Document,
    eng: Engine,
    model: ScriptModel,
    glue: Glue,
    stencil: Document,
    /// the undo steps (as ui::History merges them: the newest takes one of the same key)
    steps: Vec<Change>,
    now: u64,
    dropped: usize,
}

fn new_drawing() -> Document {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let first: Vec<_> = doc.pages().collect();
    for p in first {
        let n = doc.intern("Seite-1");
        if let Some(pg) = doc.page_mut(p) {
            pg.header.name = Some(n);
        }
    }
    doc
}

impl IdeBed {
    fn new(stencil: &Document) -> IdeBed {
        // nothing of the real folders: the trust store, the bindings and the user's scripts in memory
        ide::trust::set_config_dir("mem://jfd-check-ide");
        let cfg = Config { id: crate::script_ui::ID_IDE, timer: 1, budget: Budget::default(), manifest: None, user_dir: String::from("mem://jfd-check-scripts") };
        let mut ide = Ide::new(crate::script_api::api(), cfg, Script::new("main.jfs", ""));
        ide.runner.set_global("doc", Arg::Object("document", 0));
        let doc = new_drawing();
        let model = ScriptModel::new(&doc, "Zeichnung1", None);
        IdeBed { ide, doc, eng: Engine::new(), model, glue: Glue::default(), stencil: stencil.clone(), steps: Vec::new(), now: 0, dropped: 0 }
    }

    /// one tick, as the app's timer runs it
    fn tick(&mut self) -> usize {
        let IdeBed { ide, doc, eng, model, glue, stencil, steps, now, dropped } = self;
        let st = [StencilRef { key: 1, name: String::from("Standard-Shapes"), doc: &*stencil }];
        let at = *now;
        *now += 16;
        let out = glue.tick_doc(ide, doc, eng, model, &st, "Skript", &mut |ide, host| {
            ide.tick(at, host);
        });
        *dropped += out.dropped;
        if let Some(c) = out.change {
            let merged = steps.last_mut().is_some_and(|last| c.merge_key() != 0 && last.merge(&c));
            if !merged {
                steps.push(c);
            }
        }
        out.queued
    }

    /// ticks until nothing is left to run (at most `max`) -> the ticks
    fn settle(&mut self, max: usize) -> usize {
        for k in 0..max {
            if !self.ide.runner.has_work() && self.glue.rounds.mine == 0 {
                return k;
            }
            self.tick();
        }
        max
    }

    /// the user's script anew (Ausführen) and run to its end
    fn run_user(&mut self, src: &str) -> usize {
        self.ide.editor.set_text(src);
        self.ide.run_user();
        self.settle(400)
    }

    /// the app's own events (after a gesture, a canvas click)
    fn app(&mut self) -> usize {
        let IdeBed { ide, model, glue, .. } = self;
        glue.app_events(ide, model)
    }

    /// a gesture of the app: one transaction, its events as edit_doc::edit reports them
    fn gesture(&mut self, f: impl FnOnce(&mut diagram_core::Transaction, &mut Engine)) -> Option<Change> {
        let mut tx = self.doc.transaction("Geste");
        f(&mut tx, &mut self.eng);
        let c = tx.commit()?;
        script_events::app_change(&mut self.model, &self.doc, &c);
        Some(c)
    }

    fn console(&self) -> String {
        self.ide.console.text()
    }

    fn page(&self) -> Owner {
        Owner::Page(self.model.active.expect("a page"))
    }

    fn shapes(&self) -> usize {
        self.doc.top_shapes(self.page()).count()
    }

    fn shape(&self, name: &str) -> Option<ShapeRef> {
        self.doc.top_shapes(self.page()).find(|&s| self.doc.shape(s).is_some_and(|x| x.name() == name))
    }

    /// a shape's PinX in mm
    fn pin_x(&self, s: ShapeRef) -> f64 {
        let c = self.doc.sym("PinX").map(CellAddr::single);
        c.and_then(|c| self.doc.resolve(diagram_core::SheetRef::Shape(s), &c).num()).unwrap_or(0.0) * 25.4
    }

    fn undo_last(&mut self) -> bool {
        let Some(mut c) = self.steps.pop() else { return false };
        let ok = c.undo(&mut self.doc);
        self.eng.refresh(&self.doc, &c.sheets());
        self.model.fixup(&self.doc);
        ok
    }
}

/// see the module comment
pub(crate) fn ide_checks(h: &mut H, stencil: &Document) {
    // a run: two shapes added, one moved -- one undo step, taken back whole
    let mut b = IdeBed::new(stencil);
    let ticks = b.run_user("let p = doc.active_page\nlet a = p.add_rect(30, 30, 20, 10)\nlet c = p.add_rect(80, 30, 20, 10)\nc.x = 120\nprint(\"zwei\", len(p.shapes))\n");
    let printed = b.console().contains("zwei 2");
    let (n, steps) = (b.shapes(), b.steps.len());
    let undone = b.undo_last() && b.shapes() == 0;
    h.check("ide/run", printed && n == 2 && steps == 1 && undone, &format!("{ticks} ticks, {n} shapes, {steps} steps, undone {undone}"));

    // a run split over several ticks by the frame's fuel is still one step
    let mut b = IdeBed::new(stencil);
    let budget = b.ide.runner.budget();
    b.ide.runner.set_budget(Budget { frame_fuel: 2_000, ..budget });
    let ticks = b.run_user("let p = doc.active_page\nfor i in 0..300 { p.add_rect(10 + i % 20 * 8, 10 + i / 20 * 8, 5, 5) }\n");
    let (n, steps) = (b.shapes(), b.steps.len());
    let undone = b.undo_last() && b.shapes() == 0;
    h.check("ide/split", ticks > 2 && n == 300 && steps == 1 && undone, &format!("{ticks} ticks, {n} shapes, {steps} steps, undone {undone}"));

    // a handler of selection_changed reacts to the canvas' selection (the app's event)
    let mut b = IdeBed::new(stencil);
    b.run_user("let a = doc.active_page.add_rect(30, 30, 20, 10)\na.name = \"Kasten\"\ndoc.on(\"selection_changed\", fn(page) { for s in doc.selection { s.text = \"markiert\" } })\n");
    let a = b.shape("Kasten");
    let before = b.steps.len();
    if let Some(a) = a {
        b.model.set_selection(&b.doc, &[a]);
    }
    let queued = b.app();
    b.settle(20);
    let text = a.and_then(|a| b.doc.shape(a)).and_then(|s| s.text().map(|t| t.chars())).unwrap_or_default();
    h.check("ide/selection", queued == 1 && text == "markiert" && b.steps.len() == before + 1, &format!("{queued} listener queued, text {text:?}, {} steps; {}", b.steps.len(), b.console().replace('\n', " | ")));

    // rounds: a listener that moves its own shape stops after 8 rounds, with a note
    let mut b = IdeBed::new(stencil);
    b.run_user("let s = doc.active_page.add_rect(50, 50, 20, 20)\ns.name = \"Schleife\"\ns.on(\"cell_changed\", fn(o, c) { if c == \"PinX\" { s.x = s.x + 1 } })\n");
    let s = b.shape("Schleife");
    let x0 = s.map_or(0.0, |s| b.pin_x(s));
    if let Some(s) = s {
        b.gesture(|tx, eng| {
            let _ = ops::move_shapes(tx, eng, &[s], [10.0 / 25.4, 0.0]);
        });
    }
    b.app();
    let ticks = b.settle(60);
    let moved = s.map_or(0.0, |s| b.pin_x(s)) - x0 - 10.0;
    let note = b.console().contains("Ereignisse verworfen");
    h.check("ide/rounds", (moved - 8.0).abs() < 1e-6 && note && b.dropped > 0 && ticks < 60, &format!("{moved:.3} mm by the listener ({ticks} ticks), note {note}, {} dropped", b.dropped));

    // a timer that keeps changing a cell with a listener on it is no chain: nothing dropped
    let mut b = IdeBed::new(stencil);
    b.run_user("let t = doc.active_page.add_rect(20, 80, 10, 10)\nlet n = 0\nt.on(\"cell_changed\", fn(o, c) { n = n + 1 })\ntimer.every(10, fn() { t.x = t.x + 1 })\n");
    for _ in 0..30 {
        b.tick();
    }
    let _ = b.ide.runner.console_line(b.ide.user, "n > 20");
    b.settle(5);
    let many = b.console().contains("= true");
    b.ide.stop_user();
    h.check("ide/timer", many && b.dropped == 0 && !b.console().contains("Ereignisse verworfen"), &format!("listener ran > 20 times: {many}, {} dropped", b.dropped));

    // a deleted shape: its listeners go in every set (the user's and a drawing's)
    let mut b = IdeBed::new(stencil);
    b.run_user("let z = doc.active_page.add_rect(40, 40, 10, 10)\nz.name = \"Ziel\"\nz.on(\"cell_changed\", fn(o, c) { print(\"user\") })\n");
    let set = b.ide.open_document(7, "Zeichnung1.vsdx", alloc::vec![Script::new("start.jfs", "let z = doc.active_page.shape(\"Ziel\")\nz.on(\"cell_changed\", fn(o, c) { print(\"doc\") })\n")]);
    b.ide.runner.enable(set, true);
    b.settle(20);
    let z = b.shape("Ziel");
    let oid = z.and_then(|z| crate::script_host::shape_oid(&b.doc, z)).unwrap_or(0);
    let listening = |b: &IdeBed| b.ide.runner.sets().iter().filter_map(|s| s.vm()).filter(|vm| vm.find_object("shape", oid).is_some_and(|o| !vm.listeners(o, "cell_changed").is_empty())).count();
    let before = listening(&b);
    if let Some(z) = z {
        b.gesture(|tx, _| {
            let _ = tx.delete_shapes(&[z]);
        });
    }
    b.app();
    let after = listening(&b);
    h.check("ide/deleted", before == 2 && after == 0, &format!("listening sets before {before}, after {after}"));

    // another drawing: the user's listeners of the last one's shapes go (the same ids would wake
    // them), those of the document stay
    let mut b = IdeBed::new(stencil);
    b.run_user("let k = doc.active_page.add_rect(40, 40, 10, 10)\nk.on(\"cell_changed\", fn(o, c) { print(\"alt\") })\ndoc.on(\"selection_changed\", fn(p) { print(\"neu\") })\n");
    let oid = b.shape("Sheet.1").or_else(|| b.doc.top_shapes(b.page()).next()).and_then(|s| crate::script_host::shape_oid(&b.doc, s)).unwrap_or(0);
    let mut other = new_drawing();
    let mut eng = Engine::new();
    let first = other.pages().next();
    if let Some(p) = first {
        let mut tx = other.transaction("Shape");
        let _ = ops::new_shape(&mut tx, &mut eng, Owner::Page(p), Basic::Rectangle, [1.0, 1.0], [2.0, 2.0]);
        let _ = tx.commit();
    }
    let same = other.pages().next().and_then(|p| other.top_shapes(Owner::Page(p)).next()).and_then(|s| crate::script_host::shape_oid(&other, s)) == Some(oid);
    crate::script_ui::stale_listeners(&mut b.ide, &other);
    let vm = b.ide.runner.vm(b.ide.user);
    let shape_gone = vm.is_some_and(|vm| vm.find_object("shape", oid).is_none_or(|o| vm.listeners(o, "cell_changed").is_empty()));
    let doc_kept = vm.is_some_and(|vm| vm.find_object("document", 0).is_some_and(|o| !vm.listeners(o, "selection_changed").is_empty()));
    h.check("ide/stale", same && shape_gone && doc_kept, &format!("same ids {same}, shape's listener gone {shape_gone}, document's kept {doc_kept}"));

    // the app's gestures as events: what Change::effects says, cells by their formula names
    let mut b = IdeBed::new(stencil);
    b.model.wants = EV_CELL | EV_ADDED | EV_DELETED;
    let p = b.page();
    let mut added = None;
    let c = b.gesture(|tx, eng| {
        let s = ops::new_shape(tx, eng, p, Basic::Rectangle, [1.0, 1.0], [2.0, 1.5]).ok();
        if let Some(s) = s {
            let _ = tx.set_user(diagram_core::SheetRef::Shape(s), "Kosten", diagram_core::Value::Num(3.0), None);
            let _ = ops::move_shapes(tx, eng, &[s], [0.5, 0.0]);
        }
        added = s;
    });
    let evs: Vec<String> = b.model.take_events().iter().map(crate::script_host::describe).collect();
    let has = |want: &str| evs.iter().any(|e| e.starts_with(want));
    let ok = has("shape_added shape(") && has("cell_changed shape(") && evs.iter().any(|e| e.ends_with("PinX")) && evs.iter().any(|e| e.ends_with("User.Kosten"));
    h.check("ide/gesture", ok, &format!("{} events: {}", evs.len(), evs.iter().take(6).cloned().collect::<Vec<_>>().join(" | ")));
    // undone: the shape deleted, with its id and name
    let mut c = c;
    let undone = c.as_mut().is_some_and(|c| c.undo(&mut b.doc));
    if let Some(c) = &c {
        script_events::app_change(&mut b.model, &b.doc, c);
    }
    let evs: Vec<String> = b.model.take_events().iter().map(crate::script_host::describe).collect();
    h.check("ide/undo", undone && added.is_some() && evs.iter().any(|e| e.starts_with("shape_deleted ")), &evs.join(" | "));

    // the names of cells as formulas write them
    let doc = &mut b.doc;
    let (geo, conn, user, prop, ch, x, x_cap, size, value, label) =
        (doc.intern("Geometry"), doc.intern("Connection"), doc.intern("User"), doc.intern("Property"), doc.intern("Character"), doc.intern("X"), doc.intern("Kosten"), doc.intern("Size"), doc.intern("Value"), doc.intern("Label"));
    let names: Vec<String> = [
        CellAddr::single(doc.intern("PinX")),
        CellAddr::row(SecKey { name: geo, index: 0 }, RowKey::Index(2), x),
        CellAddr::section(SecKey { name: geo, index: 1 }, doc.intern("NoFill")),
        CellAddr::row(SecKey::one(conn), RowKey::Index(0), x),
        CellAddr::row(SecKey::one(user), RowKey::Named(x_cap), value),
        CellAddr::row(SecKey::one(prop), RowKey::Named(x_cap), label),
        CellAddr::row(SecKey::one(ch), RowKey::Index(1), size),
    ]
    .iter()
    .map(|a| script_events::cell_name(doc, a))
    .collect();
    let want = ["PinX", "Geometry1.X2", "Geometry2.NoFill", "Connections.X1", "User.Kosten", "Prop.Kosten.Label", "Char.Size[2]"];
    h.check("ide/cell_names", names == want, &names.join(", "));

    order_checks(h);
}

// ------------------------------------------------------------------ the order of a drawing's scripts

fn script(name: &str, text: &str) -> DocScript {
    DocScript { name: String::from(name), text: String::from(text) }
}

/// a drawing whose package holds these scripts in exactly this order (app_parts directly, as
/// another program -- Visio -- writes them)
fn package_in_order(list: &[DocScript]) -> Document {
    let mut doc = new_drawing();
    let parts: Vec<String> = list.iter().map(|s| script_store::part_name(&s.name)).collect();
    let app: Vec<diagram_io::app_parts::AppPart> =
        list.iter().zip(&parts).map(|(s, p)| diagram_io::app_parts::AppPart { name: p, content_type: script_store::CONTENT_TYPE, data: s.text.as_bytes() }).collect();
    let mut tx = doc.transaction("Skripte");
    let _ = diagram_io::app_parts::set_of_type(&mut tx, script_store::REL_TYPE, &app);
    let _ = tx.commit();
    // through a file, as it would come
    let bytes = vsdx::write(&doc, &WriteOptions::DEFAULT).unwrap_or_default();
    vsdx::read(&bytes, &Limits::VSDX).map(|l| l.doc).unwrap_or(doc)
}

fn names(list: &[DocScript]) -> Vec<&str> {
    list.iter().map(|s| s.name.as_str()).collect()
}

/// the hash jfscript-ide trusts a drawing's scripts by (ScriptSet::hash: names and texts in order)
fn hash(list: &[DocScript]) -> [u8; 32] {
    let s: Vec<Script> = list.iter().map(|x| Script::new(&x.name, &x.text)).collect();
    ide::runner::scripts_hash(&s)
}

/// the order of SCRIPTS.md ("Reihenfolge"): main.jfs, then by name in lower case, then by the name;
/// never the package's
fn order_checks(h: &mut H) {
    let forward = [script("main.jfs", "print(1)\n"), script("alpha.jfs", "fn a() {}\n"), script("Werkzeuge für alle.jfs", "fn w() {}\n"), script("zeta.jfs", "fn z() {}\n")];
    let mut reversed = forward.clone();
    reversed.reverse();
    let a = script_store::read(&package_in_order(&forward)).scripts;
    let rdoc = package_in_order(&reversed);
    // (the package really holds them the other way round)
    let raw: Vec<String> = diagram_io::app_parts::of_type(&rdoc, script_store::REL_TYPE).iter().filter_map(|(_, p)| script_store::file_name(rdoc.str(p.name))).collect();
    let b = script_store::read(&rdoc).scripts;
    let want = ["main.jfs", "alpha.jfs", "Werkzeuge für alle.jfs", "zeta.jfs"];
    let raw_ok = raw.iter().map(|s| s.as_str()).collect::<Vec<_>>() == names(&reversed);
    h.check("order/package", raw_ok && names(&a) == want && names(&b) == want && hash(&a) == hash(&b), &format!("{:?} | package {raw:?} reads as {:?}, hashes equal {}", names(&a), names(&b), hash(&a) == hash(&b)));

    // main.jfs is the program even where a name sorts before it; without it the first by name;
    // names equal in lower case by the name itself
    let mut l = [script("Anfang.jfs", ""), script("MAIN.jfs", ""), script("ä.jfs", ""), script("Ä.jfs", ""), script("b.jfs", "")].to_vec();
    script_store::order(&mut l);
    let mut m = [script("b.jfs", ""), script("A.jfs", ""), script("c.jfs", "")].to_vec();
    script_store::order(&mut m);
    h.check("order/program", names(&l) == ["MAIN.jfs", "Anfang.jfs", "b.jfs", "Ä.jfs", "ä.jfs"] && names(&m) == ["A.jfs", "b.jfs", "c.jfs"], &format!("{:?} | {:?}", names(&l), names(&m)));

    // JFDiagrammer writes them in that order, whatever order it is handed
    let mut doc = new_drawing();
    let mut tx = doc.transaction("Skripte");
    let w = script_store::write(&mut tx, &reversed);
    let _ = tx.commit();
    let written: Vec<Option<String>> = diagram_io::app_parts::of_type(&doc, script_store::REL_TYPE).iter().map(|(_, p)| script_store::file_name(doc.str(p.name))).collect();
    let in_order = written.iter().map(|n| n.as_deref().unwrap_or("?")).collect::<Vec<_>>() == want;
    h.check("order/write", w == Ok(true) && in_order, &format!("{written:?}"));
}

// ------------------------------------------------------------------ visio_check's files

/// the two scripts of the test drawings (UTF-8 with umlauts: the bytes must survive)
fn test_scripts() -> [DocScript; 2] {
    [
        DocScript { name: String::from("main.jfs"), text: String::from("// Grüße aus JFDiagrammer: das Programm der Zeichnung\nprint(\"Zeichnungsskript:\", doc.name, len(doc.pages))\n") },
        DocScript { name: String::from("Werkzeuge für alle.jfs"), text: String::from("fn markieren() {\n    doc.selection = doc.active_page.shapes\n}\n") },
    ]
}

/// --write-script-files DIR (see the module comment) -> exit code
pub(crate) fn write_files(dir: &str) -> i32 {
    let mut doc = new_drawing();
    let mut eng = Engine::new();
    let Some(p) = doc.pages().next() else { return 1 };
    let mut tx = doc.transaction("Shapes");
    for (k, t) in ["Eins", "Zwei", "Drei"].iter().enumerate() {
        let x = 1.0 + k as f64 * 1.5;
        if let Ok(s) = ops::new_shape(&mut tx, &mut eng, Owner::Page(p), Basic::Rectangle, [x, 2.0], [x + 1.0, 2.6]) {
            let _ = ops::set_text(&mut tx, &mut eng, s, diagram_core::Text::plain(t));
        }
    }
    let _ = tx.commit();
    let scripts = test_scripts();
    let mut tx = doc.transaction("Skripte");
    let written = script_store::write(&mut tx, &scripts);
    let _ = tx.commit();
    plat::mkdir(dir);
    let mut ok = written == Ok(true);
    let put = |name: &str, doc: &Document, format: Format| -> bool {
        let path = format!("{}/{name}", dir.trim_end_matches(['/', '\\']));
        let bytes = vsdx::write(doc, &WriteOptions { format: Some(format), ..WriteOptions::DEFAULT });
        let back = bytes.as_ref().ok().and_then(|b| vsdx::read(b, &Limits::VSDX).ok());
        let same = back.as_ref().is_some_and(|l| script_store::read(&l.doc).scripts == scripts && (!format.macros || (l.doc.macros && l.doc.parts.iter().any(|p| l.doc.str(p.name) == "/visio/vbaProject.bin"))));
        let saved = bytes.as_ref().is_ok_and(|b| plat::write_file(&path, b));
        plat::write_stdout(format!("{path}: {} ({})\n", if saved && same { "geschrieben" } else { "FEHLER" }, if same { "Skripte gelesen" } else { "Skripte fehlen" }).as_bytes());
        saved && same
    };
    ok &= put("s6-skripte.vsdx", &doc, Format { kind: DocKind::Drawing, macros: false });
    // the same with a VBA placeholder next to the scripts (diagramiotest's: 64 bytes 0xCC)
    let mut tx = doc.transaction("VBA");
    let vba = tx.add_part("/visio/vbaProject.bin", "application/vnd.ms-office.vbaProject", "http://schemas.microsoft.com/office/2006/relationships/vbaProject", alloc::vec![0xCC; 64]);
    let _ = tx.commit();
    doc.macros = true;
    ok &= vba.is_ok();
    ok &= put("s6-skripte.vsdm", &doc, Format { kind: DocKind::Drawing, macros: true });
    if ok { 0 } else { 1 }
}
