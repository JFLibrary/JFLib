// script_check -- (S6) the script object model without a window (SCRIPTS.md, "Checks")
//
//   JFDiagrammer --check-scripts       every check below, one line each; exit code 1 when one
//                                      fails (tests/script_model.uis runs it)
//   JFDiagrammer --bench-scripts [N]   the G6 measurement of JFScript's RICHTUNG.md: a script
//                                      goes over N shapes (10 000) and sets one property on
//                                      each, in several kinds, with where the time goes
//
// A Bed is what the app will have in wave 2, run by hand: a drawing with its formula engine,
// the ScriptModel, the built-in stencil "Standard-Shapes" as the open stencil, one VM with the
// global doc; each run is one invocation with its own undo step (ScriptModel::begin and
// take_change), after it the events its edits raised are fired (each listener an invocation of
// its own through Vm::emit, at most EVENT_DEPTH rounds of events raised by listeners), and the
// listeners' edits join the step.  The checks: the description, the storage, reading and writing
// cells through the engine, shapes, connecting and gluing, dropping masters, the selection, every
// event, undo of a script's changes, named arguments and forms, errors and locks.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::ops::{self, Basic};
use diagram_core::{Change, DocKind, Document, Owner};
use diagram_io::app_parts::{self, AppPart};
use diagram_io::vsdx::{self, Limits, Measure};
use script::{Status, Value, Vm};

use crate::script_api;
use crate::script_host::{describe, EvArg, ScriptHost, ScriptModel, StencilRef};
use crate::script_store::{self, DocScript};

/// how many rounds of events raised by listeners are fired after a run
pub(crate) const EVENT_DEPTH: u32 = 8;

fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

/// the built-in stencil "Standard-Shapes", metric
fn basic_shapes() -> Document {
    let b = crate::stencils::BUILTIN.iter().find(|b| b.file == "standard");
    b.and_then(|b| vsdx::read(b.metric, &Limits::VSDX).ok()).map(|l| l.doc).unwrap_or_else(|| Document::new(DocKind::Stencil))
}

/// a new metric drawing with the pages "Seite-1" and "Seite-2"
fn drawing() -> Document {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let first: Vec<_> = doc.pages().collect();
    for p in first {
        let n = doc.intern("Seite-1");
        if let Some(pg) = doc.page_mut(p) {
            pg.header.name = Some(n);
        }
    }
    let mut tx = doc.transaction("Seite");
    let _ = tx.add_page("Seite-2", "Page-2", false, None);
    let _ = tx.commit();
    doc
}

/// a drawing, its engine, the model, a stencil and a VM (see the module comment)
struct Bed {
    doc: Document,
    eng: Engine,
    model: ScriptModel,
    stencil: Document,
    api: script::Api,
    vm: Option<Vm>,
    /// the undo steps of the runs, oldest first; the steps undone, to redo
    steps: Vec<Change>,
    undone: Vec<Change>,
    /// the events fired (describe) and the listeners' errors
    log: Vec<String>,
    errors: Vec<String>,
    /// what the scripts printed
    out: String,
    key: u32,
}

impl Bed {
    fn new(doc: Document, stencil: Document) -> Bed {
        let model = ScriptModel::new(&doc, "Zeichnung1", None);
        Bed {
            doc,
            eng: Engine::new(),
            model,
            stencil,
            api: script_api::api(),
            vm: None,
            steps: Vec::new(),
            undone: Vec::new(),
            log: Vec::new(),
            errors: Vec::new(),
            out: String::new(),
            key: 0,
        }
    }

    /// the program: compiled with the description, its VM gets doc, the main code runs
    fn load(&mut self, src: &str) -> Result<(), String> {
        let c = script::compile_api("main.jfs", src, &self.api).map_err(|d| d.iter().map(|x| format!("{}:{}: {}", x.line, x.col, x.msg)).collect::<Vec<_>>().join("; "))?;
        let limits = script::Limits { fuel: 500_000_000, heap: 256 << 20, ..script::Limits::default() };
        let mut vm = Vm::new(&c.program, limits);
        let d = vm.new_object("document", 0).map_err(|e| e.to_string())?;
        vm.set_global("doc", d);
        self.vm = Some(vm);
        self.run("main.jfs")
    }

    /// a further script in the program's VM (as a console line): globals and listeners stay
    fn exec(&mut self, src: &str) -> Result<(), String> {
        let n = self.key + 1;
        let name = format!("zeile{n}.jfs");
        let vm = self.vm.as_mut().ok_or("keine VM")?;
        vm.add_script(&name, src).map_err(|d| d.iter().map(|x| format!("{}:{}: {}", x.line, x.col, x.msg)).collect::<Vec<_>>().join("; "))?;
        self.run(&name)
    }

    /// run the pending invocation to its end, fire its events, keep its undo step
    fn run(&mut self, label: &str) -> Result<(), String> {
        self.key += 1;
        self.model.begin(&format!("Skript {label}"), self.key);
        let r = {
            let Bed { doc, eng, model, stencil, vm, out, .. } = self;
            let vm = vm.as_mut().ok_or("keine VM")?;
            let st = [StencilRef { key: 1, name: String::from("Standard-Shapes"), doc: &*stencil }];
            let mut host = ScriptHost { doc, eng, model, stencils: &st };
            let r = loop {
                match vm.run(&mut host, 50_000_000) {
                    Status::Done(_) => break Ok(()),
                    Status::Yielded | Status::Paused(_) => continue,
                    Status::Error(e) => break Err(e.to_string()),
                }
            };
            out.push_str(&vm.take_output());
            r
        };
        self.fire();
        if let Some(c) = self.model.take_change() {
            self.steps.push(c);
            self.undone.clear();
        }
        r
    }

    /// the events waiting: each to the listeners of its object, rounds of events raised by
    /// listeners up to EVENT_DEPTH
    fn fire(&mut self) {
        if let Some(vm) = &self.vm {
            self.model.wants = ScriptModel::wanted_by(vm);
        }
        for depth in 0..=EVENT_DEPTH {
            let evs = self.model.take_events();
            if evs.is_empty() {
                return;
            }
            if depth == EVENT_DEPTH {
                self.log.push(format!("{} Ereignisse nicht ausgelöst: zu tief geschachtelt", evs.len()));
                return;
            }
            for e in evs {
                self.log.push(describe(&e));
                let Bed { doc, eng, model, stencil, vm, out, errors, .. } = &mut *self;
                let Some(vm) = vm.as_mut() else { return };
                let Some(target) = vm.find_object(e.ty, e.id) else { continue };
                if vm.listeners(target, e.event).is_empty() {
                    continue;
                }
                let mut args = Vec::with_capacity(e.args.len());
                for a in &e.args {
                    args.push(match a {
                        EvArg::Nil => Value::Nil,
                        EvArg::Int(i) => Value::Int(*i),
                        EvArg::Str(s) => vm.new_str(s).unwrap_or(Value::Nil),
                        EvArg::Object(ty, id) => vm.new_object(ty, *id).unwrap_or(Value::Nil),
                    });
                }
                let st = [StencilRef { key: 1, name: String::from("Standard-Shapes"), doc: &*stencil }];
                let mut host = ScriptHost { doc, eng, model, stencils: &st };
                match vm.emit(&mut host, target, e.event, &args) {
                    Ok(hs) => errors.extend(hs.into_iter().filter_map(|h| h.error.map(|x| x.to_string()))),
                    Err(x) => errors.push(x.to_string()),
                }
                out.push_str(&vm.take_output());
                model.wants = ScriptModel::wanted_by(vm);
            }
        }
    }

    /// what the scripts printed since the last call
    fn take_out(&mut self) -> String {
        core::mem::take(&mut self.out)
    }

    /// the last step taken back (as edit_doc::undo: then the engine's dependencies again)
    fn undo(&mut self) -> bool {
        let Some(mut c) = self.steps.pop() else { return false };
        let ok = c.undo(&mut self.doc);
        self.eng.refresh(&self.doc, &c.sheets());
        self.model.fixup(&self.doc);
        self.undone.push(c);
        ok
    }

    fn redo(&mut self) -> bool {
        let Some(mut c) = self.undone.pop() else { return false };
        let ok = c.redo(&mut self.doc);
        self.eng.refresh(&self.doc, &c.sheets());
        self.model.fixup(&self.doc);
        self.steps.push(c);
        ok
    }

    /// the shapes of the active page
    fn shapes(&self) -> usize {
        self.model.active.map_or(0, |p| self.doc.top_shapes(Owner::Page(p)).count())
    }
}

pub(crate) struct H {
    ok: u32,
    failed: u32,
}

impl H {
    pub(crate) fn check(&mut self, name: &str, cond: bool, what: &str) {
        if cond {
            self.ok += 1;
            out(&format!("ok   scripts/{name}: {what}\n"));
        } else {
            self.failed += 1;
            out(&format!("FAIL scripts/{name}: {what}\n"));
        }
    }

    /// a script's run and the lines it printed against `want` (a line of want "~x": the line
    /// contains x)
    fn script(&mut self, name: &str, bed: &mut Bed, r: Result<(), String>, want: &[&str]) {
        let got = bed.take_out();
        let lines: Vec<&str> = got.lines().collect();
        let fits = lines.len() == want.len()
            && lines.iter().zip(want).all(|(l, w)| match w.strip_prefix('~') {
                Some(part) => l.contains(part),
                None => l == w,
            });
        let what = match &r {
            Ok(()) => got.trim_end().replace('\n', " | "),
            Err(e) => format!("{e} (printed: {})", got.trim_end().replace('\n', " | ")),
        };
        self.check(name, r.is_ok() && fits, &what);
    }
}

/// --check-scripts (see the module comment) -> exit code
pub(crate) fn check() -> i32 {
    let mut h = H { ok: 0, failed: 0 };
    let t0 = plat::time_us();
    let stencil = basic_shapes();
    h.check("stencil", stencil.masters().count() > 10, &format!("{} masters in Standard-Shapes", stencil.masters().count()));

    // the description
    let api = script_api::api();
    let v = api.validate();
    h.check("api/validate", v.is_empty(), &format!("{v:?}"));
    let types = script_api::TYPES.iter().all(|t| api.get_type(t).is_some());
    let md = api.markdown();
    h.check("api/catalogue", types && api.names().contains(&"doc") && md.contains("add_rect") && api.catalogue().len() > 6, &format!("{} bytes of reference", md.len()));
    let w = script::compile_api("w.jfs", "let p = doc.active_page\np.add_rekt(1, 2, 3, 4)\np.add_rect(1, 2)\n", &api).map(|c| c.warnings.iter().map(|d| d.msg.clone()).collect::<Vec<_>>());
    let wtext = format!("{w:?}");
    h.check("api/warnings", w.as_ref().is_ok_and(|w| w.len() == 2) && wtext.contains("add_rect"), &wtext);

    store(&mut h);

    // reading: the drawing, a shape's place and size, cells with unit, formula and origin
    let mut bed = Bed::new(drawing(), stencil.clone());
    let r = bed.load(
        "let p = doc.active_page\n\
         let r = p.add_rect(50, 40, 30, 20)\n\
         r.name = \"Kasten\"\n\
         print(doc.name, len(doc.pages), p.name, len(p.shapes), doc.path)\n\
         print(\"{:.3} {:.3} {:.3} {:.3} {:.1}\".format(r.x, r.y, r.width, r.height, r.angle))\n\
         let w = r.cell(\"Width\")\n\
         print(w.name, w.unit, \"{:.3}\".format(w.value), \"{:.6}\".format(w.internal), w.origin, w.formula)\n\
         print(r.cell(\"LocPinX\").formula, r.cell(\"Width\") == r.cell(\"Width\"), type(w), r.page == p, r.parent)\n",
    );
    h.script("read", &mut bed, r, &["Zeichnung1 2 Seite-1 1 nil", "50.000 40.000 30.000 20.000 0.0", "~Width", "~Width*0.5 true cell true nil"]);

    // writing cells through the engine: a formula, a value in the cell's unit, a value in a unit,
    // new User and Prop rows, GUARD, a cell that does not exist, a formula that does not parse
    let r = bed.exec(
        "let r = doc.active_page.shape(\"Kasten\")\n\
         r.cell(\"Width\").formula = \"60 mm\"\n\
         print(\"{:.3} {:.3}\".format(r.width, r.cell(\"LocPinX\").value))\n\
         r.cell(\"Height\").set(3, \"cm\")\n\
         print(\"{:.3} {}\".format(r.height, r.cell(\"Height\").unit))\n\
         r.cell(\"Height\").value = 4\n\
         print(\"{:.3}\".format(r.height))\n\
         r.cell(\"User.Kosten\").formula = \"12.5\"\n\
         r.cell(\"Prop.Team\").value = \"Team A\"\n\
         print(r.cell(\"User.Kosten\").value, r.cell(\"Prop.Team\").value, r.cell(\"User.Kosten\").origin)\n\
         r.cell(\"User.G\").formula = \"GUARD(5)\"\n\
         try { r.cell(\"User.G\").value = 7 } catch e { print(e) }\n\
         try { r.cell(\"Widht\").value = 3 } catch e { print(e) }\n\
         try { r.cell(\"Width\").formula = \"(((\" } catch e { print(e) }\n\
         try { r.cell(\"Width\").value = [1] } catch e { print(e) }\n\
         print(r.cell(\"Nirgends\").value, r.cell(\"Nirgends\").origin)\n",
    );
    h.script("cells", &mut bed, r, &["60.000 30.000", "30.000 CM", "40.000", "12.5 Team A local", "~GUARD", "~unbekannte Zelle Widht", "~lässt sich nicht lesen", "~erwartet eine Zahl", "nil default"]);

    // shapes: add, place, size, turn, text, find, delete; errors of a deleted shape and a
    // read-only property
    let r = bed.exec(
        "let p = doc.active_page\n\
         let e = p.add_ellipse(x: 120, y: 60, width: 20, height: 20)\n\
         let tb = p.add_text(30, 100, \"Hallo\")\n\
         let ln = p.add_line(10, 10, 60, 10)\n\
         print(len(p.shapes), e.one_d, ln.one_d, tb.text, \"{:.1}\".format(tb.width))\n\
         e.x = 130\n\
         e.y += 5\n\
         e.angle = 30\n\
         e.width = 24\n\
         e.text = \"Ellipse\"\n\
         e.name = \"Ellipse\"\n\
         print(\"{:.3} {:.3} {:.1} {:.1} {}\".format(e.x, e.y, e.angle, e.width, e.text))\n\
         ln.x = 45\n\
         print(\"{:.1} {:.1}\".format(ln.cell(\"BeginX\").value, ln.cell(\"EndX\").value))\n\
         print(p.shape(e.id) == e, p.shape(e.name) == e, p.shape(99999))\n\
         tb.delete()\n\
         print(len(p.shapes))\n\
         try { print(tb.text) } catch err { print(err) }\n\
         try { e.id = 3 } catch err { print(err) }\n\
         try { e.x = \"links\" } catch err { print(err) }\n",
    );
    h.script("shapes", &mut bed, r, &["4 false true Hallo 40.0", "130.000 65.000 30.0 24.0 Ellipse", "20.0 70.0", "true true nil", "3", "~gibt es nicht mehr", "~ist nur lesbar", "~erwartet eine Zahl"]);

    // undo: the last run was one step; taken back and done again
    let before = bed.steps.len();
    let n = bed.shapes();
    let undone = bed.undo() && bed.shapes() == 1;
    let redone = bed.redo() && bed.shapes() == n;
    h.check("undo/step", before >= 3 && undone && redone, &format!("{before} steps, {n} shapes; undo {undone}, redo {redone}"));
    let r = bed.exec("let e = doc.active_page.shape(\"Ellipse\")\nprint(\"{:.0} {}\".format(e.x, e.text))\n");
    h.script("undo/redo", &mut bed, r, &["130 Ellipse"]);
    // a run that fails half-way keeps what it did before the error, as one step
    let steps = bed.steps.len();
    let r = bed.exec("let e = doc.active_page.shape(\"Ellipse\")\ne.x = 100\ne.cell(\"Widht\").value = 1\n");
    let err = r.as_ref().err().cloned().unwrap_or_default();
    let r2 = bed.exec("print(\"{:.0}\".format(doc.active_page.shape(\"Ellipse\").x))\n");
    let kept = bed.take_out();
    h.check("undo/error", err.contains("Widht") && r2.is_ok() && kept.trim() == "100" && bed.steps.len() == steps + 1, &format!("{err}; x {}", kept.trim()));
    let undone = bed.undo();
    let r = bed.exec("print(\"{:.0}\".format(doc.active_page.shape(\"Ellipse\").x))\n");
    h.script("undo/error-undone", &mut bed, r.and_then(|_| if undone { Ok(()) } else { Err(String::from("undo refused")) }), &["130"]);

    // connecting and gluing, connectors that follow
    let r = bed.exec(
        "let p = doc.active_page\n\
         let a = p.add_rect(20, 150, 20, 10)\n\
         let b = p.add_rect(120, 150, 20, 10)\n\
         let c = a.connect(b)\n\
         print(c.one_d, c.begin_shape == a, c.end_shape == b, len(a.connectors), a.connectors[0] == c, len(b.connectors))\n\
         let x0 = c.x\n\
         a.y = 120\n\
         print(c.x != x0 || c.y != 150)\n\
         c.glue(\"end\", nil)\n\
         print(c.end_shape)\n\
         let r = p.drop(\"Rechteck\", 200, 150)\n\
         c.glue(\"end\", r, 2)\n\
         print(c.end_shape == r, \"{:.0}\".format(c.cell(\"EndX\").value))\n\
         try { c.glue(\"end\", r, 9) } catch e { print(e) }\n\
         try { a.glue(\"begin\", b) } catch e { print(e) }\n\
         try { a.connect(a) } catch e { print(e) }\n\
         let k = a.connect(to: r)\n\
         print(k.begin_shape == a, k.end_shape == r)\n",
    );
    h.script("connect", &mut bed, r, &["true true true 1 true 1", "true", "nil", "true 220", "~Verbindungspunkt 9", "~1-D-Shape", "~mit sich selbst", "true true"]);

    // dropping masters: by object and by name (named arguments, the second form), the master
    // taken into the drawing once, an instance's cell back to its master's
    let r = bed.exec(
        "let st = stencils()\n\
         print(len(st), st[0].name, len(st[0].masters) > 10, stencil(\"Formes de base\") == st[0], stencil(\"x\"))\n\
         let m = st[0].master(\"Rectangle\")\n\
         print(m.name, m.name_u, m.stencil == st[0])\n\
         let p = doc.active_page\n\
         let s1 = p.drop(m, 50, 200)\n\
         let s2 = p.drop(name: \"Ellipse\", x: 90, y: 200)\n\
         print(s1.master.name_u, s2.master.name_u, \"{:.1} {:.1} {:.1}\".format(s1.width, s1.x, s1.y), s1.master.stencil)\n\
         s1.cell(\"Width\").value = 55\n\
         print(\"{:.1}\".format(s1.width), s1.cell(\"Width\").origin)\n\
         s1.cell(\"Width\").inherit()\n\
         print(\"{:.1}\".format(s1.width), s1.cell(\"Width\").origin)\n\
         try { p.drop(\"Gibtsnicht\", 1, 1) } catch e { print(e) }\n",
    );
    h.script("drop", &mut bed, r, &["1 Standard-Shapes true true nil", "Rechteck Rectangle true", "Rectangle Ellipse 40.0 50.0 200.0 nil", "55.0 local", "~40.0", "~Gibtsnicht"]);
    let masters = bed.doc.masters().count();
    let r = bed.exec("let p = doc.active_page\np.drop(\"Rectangle\", 10, 10)\nprint(len(doc.masters))\n");
    h.script("drop/once", &mut bed, r, &[&format!("{masters}")]);

    // the selection and its event
    let r = bed.exec(
        "let p = doc.active_page\n\
         let a = p.shape(\"Kasten\")\n\
         let b = p.shape(\"Ellipse\")\n\
         let seen = []\n\
         doc.on(\"selection_changed\", fn(page) { seen.push(len(doc.selection)) })\n\
         doc.selection = [a, b]\n\
         print(len(doc.selection), doc.selection[0] == a)\n\
         doc.selection = [a, b]\n\
         doc.selection = a\n\
         let other = doc.pages[1].add_rect(10, 10, 10, 10)\n\
         try { doc.selection = [other] } catch e { print(e) }\n",
    );
    h.script("selection", &mut bed, r, &["2 true", "~aktiven Seite"]);
    let r = bed.exec("print(seen)\n");
    h.script("selection/event", &mut bed, r, &["[1, 1]"]);
    // a deleted shape leaves the selection
    let r = bed.exec("doc.active_page.shape(\"Kasten\").delete()\nprint(len(doc.selection))\n");
    h.script("selection/deleted", &mut bed, r, &["0"]);

    events(&mut h, &stencil);
    locks(&mut h, &stencil);
    // (wave 2) the app's glue to jfscript-ide (script_check2.rs)
    crate::script_check2::ide_checks(&mut h, &stencil);
    let (us, ok) = g6(1000, &stencil, false);
    h.check("g6/1000", ok, &format!("1000 shapes, LineWeight of each: {} ms (debug builds are slower; --bench-scripts for the measurement)", us / 1000));

    out(&format!("script checks: {} ok, {} failed ({} ms)\n", h.ok, h.failed, plat::time_us().wrapping_sub(t0) / 1000));
    if h.failed == 0 { 0 } else { 1 }
}

/// the storage of a drawing's scripts (script_store.rs)
fn store(h: &mut H) {
    // (wave 2: _XX, not OPC's %XX, which Visio refuses for anything but a space; %XX still reads)
    let names = [
        ("Grüße und mehr.jfs", "/jflib/scripts/Gr_C3_BC_C3_9Fe_20und_20mehr.jfs"),
        ("main.jfs", "/jflib/scripts/main.jfs"),
        ("a+b (2).jfs", "/jflib/scripts/a_2Bb_20_282_29.jfs"),
        ("my_12.jfs", "/jflib/scripts/my_5F12.jfs"),
        ("ende.", "/jflib/scripts/ende_2E"),
    ];
    let mut bad: Vec<&str> = names.iter().filter(|(f, p)| script_store::part_name(f) != *p || script_store::file_name(p).as_deref() != Some(*f)).map(|x| x.0).collect();
    let others = [("/jflib/scripts/Gr%C3%BC%C3%9Fe.jfs", "Grüße.jfs"), ("/jflib/scripts/a_b.jfs", "a_b.jfs"), ("/jflib/scripts/x_c3_bc.jfs", "xü.jfs")];
    bad.extend(others.iter().filter(|(p, f)| script_store::file_name(p).as_deref() != Some(*f)).map(|x| x.0));
    let rules = !script_store::name_ok("a/b.jfs") && !script_store::name_ok("..") && !script_store::name_ok(" a.jfs") && !script_store::name_ok(&"x".repeat(129)) && script_store::name_ok("x.jfs");
    h.check("store/names", bad.is_empty() && rules && script_store::file_name("/jflib/other/a.jfs").is_none() && script_store::file_name("/jflib/scripts/%ZZ").is_none(), &format!("wrong: {bad:?}, rules {rules}"));

    let scripts = [
        DocScript { name: String::from("main.jfs"), text: String::from("print(len(doc.pages))\n") },
        DocScript { name: String::from("Hilfe für alle.jfs"), text: String::from("fn hilfe() { return \"ä\" }\n") },
    ];
    let mut doc = drawing();
    let mut tx = doc.transaction("Skripte");
    let w1 = script_store::write(&mut tx, &scripts);
    let _ = tx.commit();
    let b1 = vsdx::write(&doc, &vsdx::WriteOptions::DEFAULT).unwrap_or_default();
    let read = vsdx::read(&b1, &Limits::VSDX).map(|l| (script_store::read(&l.doc), vsdx::write(&l.doc, &vsdx::WriteOptions::DEFAULT).unwrap_or_default()));
    let (st, b2) = read.unwrap_or_default();
    h.check("store/roundtrip", w1 == Ok(true) && st.scripts == scripts && st.problems.is_empty() && b2 == b1, &format!("{} scripts, {} problems, {} and {} bytes", st.scripts.len(), st.problems.len(), b1.len(), b2.len()));
    let mut tx = doc.transaction("Skripte");
    let w2 = script_store::write(&mut tx, &scripts);
    let none = tx.commit().is_none();
    let twice = [scripts[0].clone(), DocScript { name: String::from("MAIN.jfs"), text: String::new() }];
    let mut tx = doc.transaction("Skripte");
    let w3 = script_store::write(&mut tx, &twice);
    let w4 = script_store::write(&mut tx, &[DocScript { name: String::from("a/b"), text: String::new() }]);
    let _ = tx.commit();
    h.check("store/write", w2 == Ok(false) && none && matches!(w3, Err(script_store::Problem::Twice(_))) && matches!(w4, Err(script_store::Problem::Name(_))), &format!("{w2:?} {w3:?} {w4:?}"));

    // parts of the scripts' type that are no script: left out with a problem, kept in the file
    let mut doc = drawing();
    let mut tx = doc.transaction("Skripte");
    let bom = [0xEF_u8, 0xBB, 0xBF, b'p', b'r', b'i', b'n', b't', b'(', b'1', b')'];
    let parts = [
        AppPart { name: "/jflib/scripts/bom.jfs", content_type: script_store::CONTENT_TYPE, data: &bom },
        AppPart { name: "/jflib/scripts/kaputt.jfs", content_type: script_store::CONTENT_TYPE, data: &[0xFF, 0xFE, 0x00] },
        AppPart { name: "/jflib/anderswo/x.jfs", content_type: script_store::CONTENT_TYPE, data: b"print(2)" },
    ];
    let r = app_parts::set_of_type(&mut tx, script_store::REL_TYPE, &parts);
    let _ = tx.commit();
    let b = vsdx::write(&doc, &vsdx::WriteOptions::DEFAULT).unwrap_or_default();
    let st = vsdx::read(&b, &Limits::VSDX).map(|l| (script_store::read(&l.doc), app_parts::of_type(&l.doc, script_store::REL_TYPE).len())).unwrap_or_default();
    let probs: Vec<String> = st.0.problems.iter().map(script_store::problem_text).collect();
    h.check("store/problems",
        r == Ok(true) && st.0.scripts.len() == 1 && st.0.scripts[0].text == "print(1)" && st.0.problems.len() == 2 && st.1 == 3,
        &format!("{:?}, {probs:?}, {} parts kept", st.0.scripts.iter().map(|s| &s.name).collect::<Vec<_>>(), st.1));
}

/// every event: added, cell changed (shape, page, document), deleted, page changed, saved,
/// selection; a listener that changes what it listens to stops after EVENT_DEPTH rounds
fn events(h: &mut H, stencil: &Document) {
    let mut bed = Bed::new(drawing(), stencil.clone());
    let r = bed.load(
        "let log = []\n\
         doc.on(\"shape_added\", fn(s) { log.push(\"added \" + s.name) })\n\
         doc.on(\"shape_deleted\", fn(id, name, page) { log.push(\"deleted \" + name + \" \" + page.name) })\n\
         doc.on(\"cell_changed\", fn(owner, cell) { log.push(\"doc \" + cell) })\n\
         doc.on(\"page_changed\", fn(page, prev) { log.push(\"page \" + page.name + \" \" + prev.name) })\n\
         doc.on(\"saved\", fn(path) { log.push(\"saved \" + path) })\n\
         doc.active_page.on(\"shape_added\", fn(s) { log.push(\"page added\") })\n\
         let r = doc.active_page.add_rect(10, 10, 10, 10)\n\
         r.name = \"Ev\"\n\
         r.on(\"cell_changed\", fn(s, cell) { log.push(\"shape \" + cell + \" \" + s.name) })\n\
         r.x = 20\n\
         print(len(log))\n",
    );
    h.script("events/queued", &mut bed, r, &["0"]);
    let r = bed.exec("print(log.join(\"|\"))\nlog = []\n");
    h.script("events/added-cell", &mut bed, r, &["page added|added Ev|shape PinX Ev|doc PinX"]);
    let r = bed.exec("doc.active_page.shape(\"Ev\").delete()\ndoc.active_page = doc.pages[1]\nprint(doc.active_page.name)\n");
    bed.model.saved("C:/Zeichnungen/probe.vsdx");
    bed.fire();
    h.script("events/deleted-page", &mut bed, r, &["Seite-2"]);
    let r = bed.exec("print(log.join(\"|\"))\n");
    h.script("events/log", &mut bed, r, &["deleted Ev Seite-1|page Seite-2 Seite-1|saved C:/Zeichnungen/probe.vsdx"]);
    h.check("events/errors", bed.errors.is_empty(), &format!("{:?}", bed.errors));

    // the app's own changes reach the scripts the same way (wave 2 forwards them)
    let r = bed.exec("let p2 = doc.active_page\nlet q = p2.add_rect(5, 5, 5, 5)\nq.name = \"App\"\n").and_then(|_| bed.exec("log = []\n"));
    let q = bed.model.active.and_then(|p| bed.doc.top_shapes(Owner::Page(p)).next());
    if let Some(q) = q {
        bed.model.cell_changed(&bed.doc, diagram_core::SheetRef::Shape(q), "FillForegnd");
        let p1 = bed.doc.pages().next();
        if let Some(p1) = p1 {
            bed.model.set_active(&bed.doc, p1);
        }
        bed.fire();
    }
    let r2 = bed.exec("print(log.join(\"|\"))\n");
    h.script("events/from-app", &mut bed, r.and(r2), &["doc FillForegnd|page Seite-1 Seite-2"]);

    // one undo step for a run and the listeners its edits woke
    let mut bed = Bed::new(drawing(), stencil.clone());
    let r = bed.load(
        "let n = 0\n\
         doc.on(\"cell_changed\", fn(owner, cell) { if cell == \"User.Zaehler\" { n += 1\n owner.cell(\"User.Zaehler\").value = n } })\n\
         let s = doc.active_page.add_rect(30, 30, 10, 10)\n\
         s.cell(\"User.Zaehler\").value = 0\n",
    );
    let deep = bed.log.iter().any(|l| l.contains("zu tief"));
    let r2 = bed.exec("print(n, doc.active_page.shapes[0].cell(\"User.Zaehler\").value)\n");
    let got = bed.take_out();
    h.check("events/depth", r.is_ok() && r2.is_ok() && deep && got.trim() == "8 8.0" && bed.steps.len() == 1, &format!("{} ({} steps)", got.trim(), bed.steps.len()));
    let undone = bed.undo() && bed.shapes() == 0;
    h.check("events/one-step", undone, &format!("undo {undone}, {} shapes", bed.shapes()));
}

/// the protection cells refuse what the gestures would not do
fn locks(h: &mut H, stencil: &Document) {
    let mut bed = Bed::new(drawing(), stencil.clone());
    let r = bed.load(
        "let r = doc.active_page.add_rect(50, 50, 20, 20)\n\
         r.cell(\"LockMoveX\").value = 1\n\
         try { r.x = 70 } catch e { print(e) }\n\
         r.y = 70\n\
         print(\"{:.0} {:.0}\".format(r.x, r.y))\n\
         r.cell(\"LockWidth\").value = 1\n\
         try { r.width = 5 } catch e { print(e) }\n\
         r.cell(\"LockDelete\").value = 1\n\
         try { r.delete() } catch e { print(e) }\n\
         r.cell(\"LockTextEdit\").value = 1\n\
         try { r.text = \"x\" } catch e { print(e) }\n\
         print(len(doc.active_page.shapes))\n",
    );
    h.script("locks", &mut bed, r, &["~LockMoveX", "50 70", "~LockWidth", "~LockDelete", "~LockTextEdit", "1"]);
}

/// a drawing with `n` rectangles on its first page, as a file would bring them: one made by
/// the rectangle tool, the others copies of it in a grid (no engine runs; the first write
/// computes the drawing once)
fn many(n: usize) -> Document {
    let mut doc = drawing();
    let Some(p) = doc.pages().next() else { return doc };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Viele");
    let first = ops::new_shape(&mut tx, &mut eng, Owner::Page(p), Basic::Rectangle, [0.0, 0.0], [0.3, 0.2]);
    let data = first.ok().and_then(|s| tx.doc().shape(s).map(|x| x.data().clone()));
    if let Some(data) = data {
        let (px, py) = (tx.intern("PinX"), tx.intern("PinY"));
        let cols = 100;
        for i in 1..n {
            let Ok(s) = tx.add_shape_with(Owner::Page(p), None, data.clone()) else { break };
            let (x, y) = ((i % cols) as f64 * 0.5 + 0.15, (i / cols) as f64 * 0.5 + 0.1);
            let sheet = diagram_core::SheetRef::Shape(s);
            let _ = tx.set_constant(sheet, &diagram_core::CellAddr::single(px), diagram_core::Value::Num(x), Some(diagram_core::Unit::Millimeters));
            let _ = tx.set_constant(sheet, &diagram_core::CellAddr::single(py), diagram_core::Value::Num(y), Some(diagram_core::Unit::Millimeters));
        }
    }
    let _ = tx.commit();
    doc
}

/// one kind of the G6 measurement: what the script does to each shape, and how many shapes it
/// takes (None: all; Some(k): the first k, for a kind that costs much per shape -- the text: the
/// engine recomputes the shape's whole sheet)
struct Kind {
    what: &'static str,
    body: &'static str,
    sample: Option<usize>,
}

const KINDS: [Kind; 6] = [
    Kind { what: "s.cell(\"LineWeight\").value = 0.5", body: "s.cell(\"LineWeight\").value = 0.5", sample: None },
    Kind { what: "s.x += 1", body: "s.x += 1", sample: None },
    Kind { what: "s.width = 8", body: "s.width = 8", sample: None },
    Kind { what: "s.cell(\"User.N\").value = 1 (neue Zeile)", body: "s.cell(\"User.N\").value = 1", sample: None },
    Kind { what: "s.cell(\"FillForegnd\").formula = \"RGB(255,0,0)\"", body: "s.cell(\"FillForegnd\").formula = \"RGB(255,0,0)\"", sample: None },
    Kind { what: "s.text = \"x\"", body: "s.text = \"x\"", sample: Some(1000) },
];

/// one G6 run over `n` shapes -> (microseconds of the script's loop of the first kind, whether
/// every shape got it); `report`: every kind, with where the time goes
fn g6(n: usize, stencil: &Document, report: bool) -> (u64, bool) {
    let t0 = plat::time_us();
    let doc = many(n);
    let built = plat::time_us() - t0;
    let mut bed = Bed::new(doc, stencil.clone());
    if bed.load("let ss = doc.active_page.shapes\nlet n = 0\n").is_err() {
        return (0, false);
    }
    // the engine computes the whole drawing and builds its graph on the first write (once)
    let t = plat::time_us();
    let _ = bed.exec("ss[0].cell(\"LineWeight\").value = 0.25\n");
    let first = plat::time_us() - t;
    let run = |bed: &mut Bed, src: &str| -> (u64, crate::script_host::Profile, Result<(), String>) {
        bed.model.profile = crate::script_host::Profile { on: report, ..Default::default() };
        let t = plat::time_us();
        let r = bed.exec(src);
        let us = plat::time_us() - t;
        let p = bed.model.profile;
        bed.model.profile.on = false;
        (us, p, r)
    };
    let (main_us, main_p, r) = run(&mut bed, &format!("for s in ss {{ {} }}\n", KINDS[0].body));
    let done = bed.exec("let k = 0\nfor s in ss { if s.cell(\"LineWeight\").value == 0.5 { k += 1 } }\nprint(k, len(ss))\n").is_ok() && bed.take_out().trim() == format!("{n} {n}");
    let ok = r.is_ok() && done;
    if !report {
        return (main_us, ok);
    }
    let line = |what: &str, us: u64, shapes: usize, p: Option<crate::script_host::Profile>| {
        let per = if shapes > 0 { us as f64 / shapes as f64 } else { 0.0 };
        let mut s = format!("  {what:<52} {shapes:>6} Shapes {:>10.1} ms {:>9.2} µs/Shape", us as f64 / 1000.0, per);
        if let Some(p) = p {
            let vm = us.saturating_sub(p.hook_us);
            s.push_str(&format!(
                " | VM+Lauf {:.1} ms, Host {:.1} ms in {} Aufrufen, davon Transaktionen {:.1} ms ({}), darin Formel-Engine (user_set) {:.1} ms",
                vm as f64 / 1000.0,
                p.hook_us as f64 / 1000.0,
                p.hooks,
                p.edit_us as f64 / 1000.0,
                p.edits,
                p.engine_us as f64 / 1000.0
            ));
        }
        s.push('\n');
        out(&s);
    };
    out(&format!("G6: {n} Shapes auf einer Seite (Ziel: unter 500 ms auf der Iris-Xe-Klasse)\n"));
    line("Zeichnung bauen (Kopien in Rust)", built, n, None);
    line("erste Zelle (die Engine rechnet die Zeichnung, baut den Graphen)", first, n, None);
    let (us, p, _) = run(&mut bed, "let i = 0\nfor k in 0..len(ss) { i += k }\n");
    line("nur die VM: leere Schleife", us, n, Some(p));
    let (us, p, _) = run(&mut bed, "let l = doc.active_page.shapes\n");
    line("page.shapes (die Liste der Objekte)", us, n, Some(p));
    let (us, p, _) = run(&mut bed, "for s in ss { n += s.id }\n");
    line("lesen: s.id", us, n, Some(p));
    let (us, p, _) = run(&mut bed, "for s in ss { n += s.x }\n");
    line("lesen: s.x", us, n, Some(p));
    line(KINDS[0].what, main_us, n, Some(main_p));
    for k in &KINDS[1..] {
        let m = k.sample.map_or(n, |s| s.min(n));
        let src = if m == n { format!("for s in ss {{ {} }}\n", k.body) } else { format!("for s in ss.slice(0, {m}) {{ {} }}\n", k.body) };
        let (us, p, r) = run(&mut bed, &src);
        let what = if r.is_ok() { String::from(k.what) } else { format!("{} (Fehler: {})", k.what, r.err().unwrap_or_default()) };
        line(&what, us, m, Some(p));
    }
    // a handler of selection_changed (G6: under 5 ms)
    let _ = bed.exec("let hits = 0\ndoc.on(\"selection_changed\", fn(page) { for s in doc.selection { hits += 1 } })\n");
    let sel: Vec<diagram_core::ShapeRef> = bed.model.active.map(|p| bed.doc.top_shapes(Owner::Page(p)).take(10).collect()).unwrap_or_default();
    let t = plat::time_us();
    bed.model.set_selection(&bed.doc, &sel);
    bed.fire();
    line("ein Handler von selection_changed (10 markiert)", plat::time_us() - t, 10, None);
    // undo of a run (edit_doc::undo does the same: the change back, then Engine::refresh)
    let m = n.min(100);
    let _ = bed.exec(&format!("for s in ss.slice(0, {m}) {{ s.x += 1 }}\n"));
    let t = plat::time_us();
    let undone = bed.undo();
    line(&format!("Rückgängig eines Laufs über {m} Shapes ({})", if undone { "ok" } else { "abgelehnt" }), plat::time_us() - t, m, None);
    (main_us, ok)
}

/// --bench-scripts [N] -> exit code
pub(crate) fn bench(n: usize) -> i32 {
    let stencil = basic_shapes();
    let (_, ok) = g6(n, &stencil, true);
    if ok { 0 } else { 1 }
}
