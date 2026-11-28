// script_events -- (S6 wave 2) the events between the app and the scripts' sets of jfscript-ide
// (SCRIPTS.md, "Ereignisse in der App")
//
//   app_change(model, doc, &c)  a gesture or command of the app (edit_doc::edit) as the
//                               scripts' events: the cells it wrote (cell_changed with the cell's
//                               name as a formula names it), the shapes it added and deleted,
//                               text (TheText); diagram_core's Change::effects says what it did
//   after_history(o, undo)      the same for the step undo or redo just ran, then
//                               ScriptModel::fixup
//   cell_name(doc, addr)        "PinX", "Geometry1.X2", "Connections.X1", "User.Name",
//                               "Prop.Cost.Label", "Char.Size[2]" (diagram_core's formula names)
//   emit(ide, events) -> n      each Emit to every listener of every set that is on (Ide::emit)
//   forget(ide, gone)           the listeners of deleted shapes out of every set's VM (the VM of
//                               the script that deleted one has dropped them already)
//   wants(ide) -> bits          the events any set listens to (ScriptModel::wants)
//   Rounds                      the depth of events that listeners raise (below)
//
// Rounds.  The runner of jfscript-ide queues a listener as an invocation of its own and has no
// limit for the events its listeners raise: a listener that changes the cell it listens to would
// run tick after tick.  So the app counts: events of the app's own gestures, of a script's main
// code, a console line, a timer or a button are round 1; events raised in a tick that ran only
// listeners this glue queued (nothing else queued or running, no timer due) are one round more
// than those listeners.  Round EVENT_DEPTH + 1 is not passed on: the console says so, and the
// chain ends (script_check.rs's rule, 8).  A tick that ran something else as well starts again at
// round 1, so a timer that keeps changing a cell is no chain; a listener loop next to a timer of
// the same set is not caught either, but it runs one listener per tick (the frame's fuel budget)
// and Stopp ends it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{CellAddr, Change, Document, Owner, RowKey, SheetRef};
use ide::{Arg, Cause, Ide, Runner};

use crate::edit_doc::Step;
use crate::script_host::{page_id, EvArg, Emit, ScriptModel, EV_ADDED, EV_CELL, EV_DELETED};
use crate::viewer::Opened;

/// how many rounds of events raised by listeners are passed on (script_check.rs)
pub(crate) const EVENT_DEPTH: u32 = crate::script_check::EVENT_DEPTH;

/// a cell's name as formulas and scripts name it (see the module comment)
pub(crate) fn cell_name(doc: &Document, a: &CellAddr) -> String {
    let cell = doc.str(a.cell);
    let Some(sk) = a.section else { return String::from(cell) };
    let sec = doc.str(sk.name);
    // the prefix a formula uses and how it numbers rows
    enum Kind {
        Geometry,
        Numbered(&'static str),
        Bracket(&'static str),
        Named(&'static str, &'static str),
    }
    let kind = match sec {
        "Geometry" => Kind::Geometry,
        "Connection" => Kind::Numbered("Connections"),
        "Scratch" => Kind::Numbered("Scratch"),
        "Character" => Kind::Bracket("Char"),
        "Paragraph" => Kind::Bracket("Para"),
        "Tabs" => Kind::Bracket("Tabs"),
        "Field" => Kind::Bracket("Fields"),
        "FillGradient" => Kind::Bracket("FillGradient"),
        "LineGradient" => Kind::Bracket("LineGradient"),
        "Layer" => Kind::Bracket("Layers"),
        "Control" => Kind::Named("Controls", "X"),
        "User" => Kind::Named("User", "Value"),
        "Property" => Kind::Named("Prop", "Value"),
        "Actions" => Kind::Named("Actions", "Menu"),
        "Hyperlink" => Kind::Named("Hyperlink", "Description"),
        "ActionTag" => Kind::Named("SmartTags", "X"),
        other => return format!("{other}.{cell}"),
    };
    let named = |row: &str, default: &str| if cell == default { String::from(row) } else { format!("{row}.{cell}") };
    match (kind, a.row) {
        (Kind::Geometry, None) => format!("Geometry{}.{cell}", sk.index + 1),
        (Kind::Geometry, Some(RowKey::Index(ix))) => format!("Geometry{}.{cell}{ix}", sk.index + 1),
        (Kind::Geometry, Some(RowKey::Named(r))) => format!("Geometry{}.{}.{cell}", sk.index + 1, doc.str(r)),
        (Kind::Numbered(p), Some(RowKey::Index(ix))) => format!("{p}.{cell}{}", ix + 1),
        (Kind::Numbered(p), Some(RowKey::Named(r))) => format!("{p}.{}", named(doc.str(r), "X")),
        (Kind::Bracket(p), Some(RowKey::Index(0))) => format!("{p}.{cell}"),
        (Kind::Bracket(p), Some(RowKey::Index(ix))) => format!("{p}.{cell}[{}]", ix + 1),
        (Kind::Named(p, default), Some(RowKey::Named(r))) => format!("{p}.{}", named(doc.str(r), default)),
        (Kind::Named(p, _), Some(RowKey::Index(ix))) => format!("{p}.{cell}{}", ix + 1),
        (Kind::Numbered(p) | Kind::Bracket(p) | Kind::Named(p, _), _) => format!("{p}.{cell}"),
    }
}

// what a change did as the model's events (only those a script listens to are kept)
fn report(m: &mut ScriptModel, doc: &Document, c: &Change) {
    if m.wants & (EV_CELL | EV_ADDED | EV_DELETED) == 0 {
        return;
    }
    let e = c.effects(doc);
    for &s in &e.added {
        m.shape_added(doc, s);
    }
    if m.wants & EV_CELL != 0 {
        for (sheet, addr) in &e.cells {
            let name = cell_name(doc, addr);
            m.cell_changed(doc, *sheet, &name);
        }
        for &s in &e.texts {
            m.cell_changed(doc, SheetRef::Shape(s), "TheText");
        }
    }
    for (owner, id, name) in &e.removed {
        let Owner::Page(p) = *owner else { continue };
        if let Some(pid) = page_id(doc, p) {
            m.shape_deleted(pid, *id, name);
        }
    }
}

/// a gesture or command of the app, recorded as one undo step (see the module comment)
pub(crate) fn app_change(m: &mut ScriptModel, doc: &Document, c: &Change) {
    report(m, doc, c);
}

/// after undo (true) or redo: the step's effects as events, then the selection and page fixed
pub(crate) fn after_history(o: &mut Opened, undo: bool) {
    let h = &o.ed.history;
    let v = if undo { h.redo_value() } else { h.undo_value() };
    if let Some(step) = v.and_then(|v| v.downcast_ref::<Step>()) {
        let c = step.0.clone();
        report(&mut o.script.model, &o.doc, &c);
    }
    o.script.model.fixup(&o.doc);
}

fn arg(a: &EvArg) -> Arg {
    match a {
        EvArg::Nil => Arg::Nil,
        EvArg::Int(i) => Arg::Int(*i),
        EvArg::Str(s) => Arg::Str(s.clone()),
        EvArg::Object(ty, id) => Arg::Object(ty, *id),
    }
}

/// each event to the listeners of every set that is on -> the invocations queued
pub(crate) fn emit(ide: &mut Ide, events: &[Emit]) -> usize {
    let mut n = 0;
    for e in events {
        let args: Vec<Arg> = e.args.iter().map(arg).collect();
        n += ide.emit(e.ty, e.id, e.event, &args);
    }
    n
}

/// the listeners of the deleted shapes (object ids) out of every VM
pub(crate) fn forget(ide: &mut Ide, gone: &[u64]) {
    if gone.is_empty() {
        return;
    }
    let sets: Vec<u64> = ide.runner.sets().iter().map(|s| s.id()).collect();
    for set in sets {
        let Some(vm) = ide.runner.vm_mut(set) else { continue };
        for &oid in gone {
            if let Some(obj) = vm.find_object("shape", oid) {
                vm.remove_listeners(obj);
            }
        }
    }
}

/// the events any set's scripts listen to (ScriptModel::wanted_by over every VM)
pub(crate) fn wants(ide: &Ide) -> u8 {
    ide.runner.sets().iter().filter_map(|s| s.vm()).fold(0, |m, vm| m | ScriptModel::wanted_by(vm))
}

/// the rounds of events raised by listeners (see the module comment)
#[derive(Default)]
pub(crate) struct Rounds {
    /// the round of the listeners this glue queued last (0: none)
    pub round: u32,
    /// invocations of the sets that are on believed to be those listeners
    pub mine: usize,
    /// before the tick: whether it can run only our listeners
    pure: bool,
    due: Option<u64>,
}

// the invocations queued in the sets that are on, and whether one of them runs something that
// is no listener
fn queues(r: &Runner) -> (usize, bool) {
    let on = r.sets().iter().filter(|s| s.enabled());
    let mut q = 0;
    let mut foreign = false;
    for s in on {
        q += s.queued();
        if s.running().is_some_and(|c| !matches!(c, Cause::Event(_))) && s.vm().is_some() {
            foreign = true;
        }
    }
    (q, foreign)
}

impl Rounds {
    /// before a tick
    pub(crate) fn before(&mut self, r: &Runner) {
        let (q, foreign) = queues(r);
        self.pure = self.mine > 0 && q == self.mine && !foreign;
        self.due = r.next_due();
    }

    /// after the tick, with the events it raised -> the round to pass them on as (None: too
    /// deep, drop them); `self.mine` follows what is still queued
    pub(crate) fn after(&mut self, r: &Runner, raised: bool) -> Option<u32> {
        // a timer due at the tick's time ran (or a sleep woke): not only our listeners
        let timer = self.due.is_some_and(|d| d <= r.now());
        let pure = self.pure && !timer;
        let (q, _) = queues(r);
        self.mine = if pure { q } else { 0 };
        if !pure {
            // what runs next is no chain of ours any more
            self.round = 0;
        }
        if !raised {
            if q == 0 && !r.has_work() {
                self.round = 0;
            }
            return Some(0);
        }
        let round = self.round + 1;
        if round > EVENT_DEPTH {
            self.round = 0;
            return None;
        }
        Some(round)
    }

    /// `n` listeners were queued for events of `round`
    pub(crate) fn queued(&mut self, round: u32, n: usize) {
        if n > 0 {
            self.mine += n;
            self.round = self.round.max(round);
        }
    }

    /// the app's own events (a gesture, a command): round 1
    pub(crate) fn app(&mut self, n: usize) {
        if n > 0 {
            self.mine += n;
            self.round = self.round.max(1);
        }
    }
}

/// merge keys of the undo steps of the scripts' runs (KEY_RUN | n)
const KEY_RUN: u32 = 0x5300_0000;
static RUNS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// what lasts between ticks: the run's merge key, whether a run is open, the rounds
#[derive(Default)]
pub(crate) struct Glue {
    /// the merge key of the run: its ticks' changes are one undo step
    pub key: u32,
    run_open: bool,
    pub rounds: Rounds,
}

/// what a tick did (tick_doc)
#[derive(Default)]
pub(crate) struct TickOut {
    /// the scripts' changes, one undo step (merge key Glue::key)
    pub change: Option<Change>,
    /// listeners queued for the events the tick raised (the app arms its timer)
    pub queued: usize,
    /// events not passed on: too deep (the console says so)
    pub dropped: usize,
}

impl Glue {
    /// the app's own events (a gesture, a command, the canvas): to the listeners, round 1 ->
    /// the listeners queued
    pub(crate) fn app_events(&mut self, ide: &mut Ide, m: &mut ScriptModel) -> usize {
        forget(ide, &m.take_gone());
        let evs = m.take_events();
        let n = if evs.is_empty() { 0 } else { emit(ide, &evs) };
        self.rounds.app(n);
        m.wants = wants(ide);
        n
    }

    /// one tick of the runner with the drawing as the host: `run` makes the runner tick
    /// (Ide::command in the app, Ide::tick in the checks); then the events the scripts raised go
    /// to the listeners (rounds above), the listeners of deleted shapes out of every VM
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_doc(
        &mut self,
        ide: &mut Ide,
        doc: &mut Document,
        eng: &mut diagram_core::formula::Engine,
        model: &mut ScriptModel,
        stencils: &[crate::script_host::StencilRef],
        label: &str,
        run: &mut dyn FnMut(&mut Ide, &mut dyn script::Host),
    ) -> TickOut {
        self.rounds.before(&ide.runner);
        // a run: from a tick with work until the runner has none
        if !self.run_open {
            self.key = KEY_RUN | (RUNS.fetch_add(1, core::sync::atomic::Ordering::Relaxed) & 0xF_FFFF);
            self.run_open = true;
        }
        model.begin(label, self.key);
        {
            let mut host = crate::script_host::ScriptHost { doc: &mut *doc, eng, model: &mut *model, stencils };
            run(ide, &mut host);
        }
        let mut out = TickOut { change: model.take_change(), ..TickOut::default() };
        let evs = model.take_events();
        forget(ide, &model.take_gone());
        match self.rounds.after(&ide.runner, !evs.is_empty()) {
            Some(0) => {}
            Some(round) => {
                out.queued = emit(ide, &evs);
                self.rounds.queued(round, out.queued);
            }
            None => {
                out.dropped = evs.len();
                ide.console.note(&ui::i18n::tf(
                    "{} Ereignisse verworfen: Ereignis-Handler lösen einander mehr als {} Runden lang aus",
                    &[&format!("{}", evs.len()), &format!("{EVENT_DEPTH}")],
                ));
            }
        }
        self.end_if_idle(ide);
        model.wants = wants(ide);
        out
    }

    /// a tick without a drawing (`run` with a host that refuses everything)
    pub(crate) fn tick_bare(&mut self, ide: &mut Ide, run: &mut dyn FnMut(&mut Ide)) {
        self.rounds.before(&ide.runner);
        run(ide);
        let _ = self.rounds.after(&ide.runner, false);
        self.end_if_idle(ide);
    }

    fn end_if_idle(&mut self, ide: &Ide) {
        if !ide.runner.has_work() && self.rounds.mine == 0 {
            self.run_open = false;
        }
    }

    /// another drawing: nothing of the last one's runs and rounds
    pub(crate) fn reset(&mut self) {
        self.run_open = false;
        self.rounds = Rounds::default();
    }
}
