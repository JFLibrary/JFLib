// tools -- what the pointer does in the view: pan (middle or right button) and zoom (the wheel) in every tool; the
// select tool picks (Shift: adds or takes away), selects by a box (a window to the right, a crossing to the left),
// drags the grips of the selection and moves selected items; the drawing tools set the points of a centre line or an
// area (a double click or Enter ends it, Backspace takes the last point back, Esc cancels), the point tool places a
// point, the bridge tool lays a bridge where a way crosses water, the measure tool measures.  Points snap to what
// render2d finds under the pointer (end, middle, intersection, perpendicular to the last point) or to the grid.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use render2d::{Grip, Region, SelectMode, SnapKind, SnapOptions};
use ui::i18n::{t, tf};
use ui::*;

use crate::app::*;
use crate::checks;
use crate::draw::Layers;
use crate::geo::{self, P};
use crate::model::*;
use crate::view::Marks;

/// the object snap's aperture and a pick's tolerance (px); how near a grip must be (px)
const APERTURE: f64 = 10.0;
const PICK_PX: f64 = 4.0;
const GRIP_HIT: f64 = 7.0;

fn plan_layer(l: &Layers, id: render2d::LayerId) -> bool {
    !(id == l.world || id == l.grid10 || id == l.grid100 || id == l.labels || id == l.furniture)
}

/// what the snaps look at: the plan without the street area (its kerbs; the ways snap at their centre lines)
fn snap_layer(l: &Layers, id: render2d::LayerId) -> bool {
    plan_layer(l, id) && id != l.pavements
}

/// x to a multiple of step
fn round_to(x: f64, step: f64) -> f64 {
    geom::math::floor(x / step + 0.5) * step
}

impl Editor {
    /// the grid's step for the zoom: what the eye can still place
    pub fn grid_step(&self) -> f64 {
        let s = self.view.borrow().cam.scale;
        if s < 0.15 { 0.5 } else if s < 0.4 { 1.0 } else if s < 1.5 { 5.0 } else if s < 6.0 { 10.0 } else { 50.0 }
    }

    /// a point snapped: to an object (not of item `skip`), else to the grid; the snap's kind (None: the grid's)
    pub fn snap_at(&mut self, p: P, base: Option<P>, skip: u32) -> (P, Option<Option<SnapKind>>) {
        let mut kinds = 0;
        for (k, b) in SNAP_BITS.iter().enumerate() {
            if self.snaps[k] != 0 {
                kinds |= b;
            }
        }
        if base.is_none() {
            kinds &= !render2d::SNAP_PER;
        }
        if kinds != 0 {
            let v = self.view.borrow();
            let mut d = v.d.borrow_mut();
            let _ = d.s.set_camera(&v.cam);
            let l = d.l;
            let mut opt = SnapOptions::new(APERTURE, kinds);
            if let Some(b) = base {
                opt = opt.with_base(b);
            }
            let list = d.s.snaps_filtered(p, &opt, &|x| snap_layer(&l, x));
            for s in list {
                let own = d.owner(s.target.entity);
                let other = s.other.as_ref().map_or(0, |o| d.owner(o.entity));
                if skip != 0 && (own == skip || other == skip) {
                    continue;
                }
                return ([q(s.point[0]), q(s.point[1])], Some(Some(s.kind)));
            }
        }
        if self.snaps[4] != 0 {
            let st = self.grid_step();
            return ([q(round_to(p[0], st)), q(round_to(p[1], st))], Some(None));
        }
        ([q(p[0]), q(p[1])], None)
    }

    /// the items under a point of the view, topmost first
    fn pick(&mut self, q_px: P) -> Vec<u32> {
        let v = self.view.borrow();
        let p = v.to_drawing(q_px);
        let mut d = v.d.borrow_mut();
        let _ = d.s.set_camera(&v.cam);
        let l = d.l;
        let hits = d.s.pick_filtered(p, PICK_PX, &|x| plan_layer(&l, x));
        let mut out: Vec<u32> = Vec::new();
        for h in hits {
            let o = d.owner(h.target.entity);
            if o != 0 && !out.contains(&o) {
                out.push(o);
            }
        }
        out
    }

    /// the grip of the selection near a point of the view: (item, point)
    fn grip_at(&self, q_px: P) -> Option<(u32, usize)> {
        if self.sel.len() > 50 {
            return None;
        }
        let v = self.view.borrow();
        for &id in self.sel.iter().rev() {
            let Some(it) = self.plan.get(id) else { continue };
            for (k, p) in it.pts.iter().enumerate() {
                let s = v.to_screen(*p);
                if (s[0] - q_px[0]).abs() <= GRIP_HIT && (s[1] - q_px[1]).abs() <= GRIP_HIT {
                    return Some((id, k));
                }
            }
        }
        None
    }

    /// the view: its input, the tools, the overlay's marks
    pub fn canvas(&mut self, ui: &mut Ui) {
        ui.next_size(-1, -1);
        let ver = self.ver;
        let inp = ui.gpu_view(VIEW_ID, &self.view, self.ver).clone();
        {
            let mut v = self.view.borrow_mut();
            let size = (inp.rect[2].max(0) as u32, inp.rect[3].max(0) as u32);
            if v.size != size {
                v.size = size;
                self.ver += 1;
            }
            if !self.fitted && size.0 > 0 && size.1 > 0 {
                match self.first_cam.take() {
                    Some(c) => v.cam = c,
                    None => {
                        let b = if self.plan.items.is_empty() { self.plan.world } else { self.plan.bounds() };
                        v.fit(b);
                    }
                }
                self.fitted = true;
                self.ver += 1;
            }
        }
        let at_px = [inp.x as f64 + 0.5, inp.y as f64 + 0.5];
        let over = inp.ev & EV_HOVER != 0 || inp.btn != 0;
        // pan with the middle or the right button
        let pan = inp.btn & ((1 << BTN_MIDDLE) | (1 << BTN_RIGHT)) != 0;
        if pan {
            if let Drag::Pan(x, y) = self.drag {
                if (inp.x, inp.y) != (x, y) {
                    self.view.borrow_mut().pan((inp.x - x) as f64, (inp.y - y) as f64);
                    self.ver += 1;
                }
            }
            if matches!(self.drag, Drag::None | Drag::Pan(..)) {
                self.drag = Drag::Pan(inp.x, inp.y);
            }
        } else if matches!(self.drag, Drag::Pan(..)) {
            self.drag = Drag::None;
        }
        if inp.wheel_y != 0 {
            self.view.borrow_mut().wheel(at_px[0], at_px[1], inp.wheel_y);
            self.ver += 1;
        }
        // where the pointer is, snapped for the drawing tools and grips
        if over {
            let p = self.view.borrow().to_drawing(at_px);
            let drawing = self.tool != T_SELECT && self.tool != T_BRIDGE;
            let base = if self.tool == T_MEASURE { self.measure.last().copied() } else { self.draft.last().copied() };
            let (sp, kind) = match &self.drag {
                Drag::Grip(id, k) => {
                    let (id, k) = (*id, *k);
                    let nb = self.plan.get(id).and_then(|it| if k > 0 { it.pts.get(k - 1).copied() } else { it.pts.get(1).copied() });
                    self.snap_at(p, nb, id)
                }
                _ if drawing => self.snap_at(p, base, 0),
                _ => ([q(p[0]), q(p[1])], None),
            };
            if self.pointer != Some(at_px) || self.at != sp {
                self.ver += 1;
            }
            self.at = sp;
            self.snapped = kind;
            self.pointer = Some(at_px);
        } else if self.pointer.is_some() {
            self.pointer = None;
            self.snapped = None;
            self.ver += 1;
        }
        if !pan {
            self.left(&inp, at_px);
        }
        self.update_marks();
        if self.ver != ver {
            ui.repass();
        }
    }

    /// the left button
    fn left(&mut self, inp: &UiInput, at_px: P) {
        let pressed = inp.pressed & (1 << BTN_LEFT) != 0;
        let held = inp.btn & (1 << BTN_LEFT) != 0;
        let released = inp.released & (1 << BTN_LEFT) != 0;
        let shift = inp.mods & MOD_SHIFT != 0;
        let click = released && (inp.x - inp.press_x).abs() <= 3 && (inp.y - inp.press_y).abs() <= 3;
        // (lib/ui says a double click at its second press; the click counts at its release)
        if pressed {
            self.press_double = inp.ev & EV_DOUBLE != 0;
        }
        let double = self.press_double;
        match self.tool {
            T_SELECT => self.select_tool(pressed, held, released, shift, at_px),
            T_POINT if click => self.place_point(),
            T_BRIDGE if click => {
                let p = self.view.borrow().to_drawing(at_px);
                self.bridge_at(p);
            }
            T_MEASURE if click => {
                if self.measure_done {
                    self.measure.clear();
                    self.measure_done = false;
                }
                if double && self.measure.len() >= 2 {
                    self.measure_done = true;
                } else if self.measure.last() != Some(&self.at) {
                    self.measure.push(self.at);
                }
                self.measure_status();
                self.ver += 1;
            }
            T_STREET | T_LANE | T_PATH | T_RIVER | T_LINE | T_AREA if click => {
                if double && self.draft.len() >= 2 {
                    self.finish();
                } else if self.draft.last() != Some(&self.at) {
                    self.draft.push(self.at);
                    self.status = tf("{} Punkte", &[&format!("{}", self.draft.len())]);
                }
                self.ver += 1;
            }
            _ => {}
        }
    }

    fn measure_status(&mut self) {
        let m = &self.measure;
        if m.len() < 2 {
            self.status = String::from(t("Messen: den nächsten Punkt klicken"));
            return;
        }
        let last = geo::dist(m[m.len() - 2], m[m.len() - 1]);
        let total = geo::length(m, false);
        self.status = tf("Strecke {} m, gesamt {} m", &[&fmt_m(last), &fmt_m(total)]);
    }

    fn select_tool(&mut self, pressed: bool, held: bool, released: bool, shift: bool, at_px: P) {
        if pressed {
            if let Some((id, k)) = self.grip_at(at_px) {
                self.before = Some(self.plan.clone());
                self.drag = Drag::Grip(id, k);
                return;
            }
            let hit = self.pick(at_px).first().copied().unwrap_or(0);
            self.drag = Drag::Press(at_px, hit);
            return;
        }
        match self.drag.clone() {
            Drag::Press(p0, id) if held => {
                if (at_px[0] - p0[0]).abs() > 3.0 || (at_px[1] - p0[1]).abs() > 3.0 {
                    if id == 0 {
                        self.drag = Drag::Boxing(p0);
                    } else {
                        if !self.sel.contains(&id) {
                            let mut s = if shift { self.sel.clone() } else { Vec::new() };
                            s.push(id);
                            self.select(s);
                        }
                        self.before = Some(self.plan.clone());
                        let start = self.view.borrow().to_drawing(p0);
                        self.drag = Drag::Move(start);
                    }
                    self.ver += 1;
                }
            }
            Drag::Grip(id, k) if held => {
                let at = self.at;
                if let Some(it) = self.plan.get_mut(id) {
                    if it.pts.get(k) != Some(&at) {
                        it.pts[k] = at;
                        self.changed_live(id);
                    }
                }
            }
            Drag::Move(start) if held => {
                let now = self.view.borrow().to_drawing(at_px);
                let mut dx = now[0] - start[0];
                let mut dy = now[1] - start[1];
                if self.snaps[4] != 0 {
                    let st = self.grid_step();
                    dx = round_to(dx, st);
                    dy = round_to(dy, st);
                }
                let Some(before) = self.before.clone() else { return };
                let ids = self.sel.clone();
                let mut moved = false;
                for &id in &ids {
                    let (Some(b), Some(it)) = (before.get(id), self.plan.get_mut(id)) else { continue };
                    let pts: Vec<P> = b.pts.iter().map(|p| [q(p[0] + dx), q(p[1] + dy)]).collect();
                    if it.pts != pts {
                        it.pts = pts;
                        moved = true;
                    }
                }
                if moved {
                    {
                        let v = self.view.borrow_mut();
                        let mut d = v.d.borrow_mut();
                        for &id in &ids {
                            let _ = d.sync_fast(&self.plan, id);
                        }
                    }
                    self.highlight();
                    self.ver += 1;
                }
            }
            Drag::Press(_, id) if released => {
                let mut s = if shift { self.sel.clone() } else { Vec::new() };
                if id != 0 {
                    if shift && s.contains(&id) {
                        s.retain(|x| *x != id);
                    } else if !s.contains(&id) {
                        s.push(id);
                    }
                }
                self.select(s);
                self.status = match self.sel.len() {
                    0 => String::new(),
                    1 => self.plan.get(self.sel[0]).map(checks::label).unwrap_or_default(),
                    n => tf("{} Objekte gewählt", &[&format!("{n}")]),
                };
                self.drag = Drag::None;
            }
            Drag::Boxing(p0) if released => {
                self.select_box(p0, at_px, shift);
                self.drag = Drag::None;
            }
            Drag::Grip(..) | Drag::Move(..) if released => {
                if let Some(b) = self.before.take() {
                    if b != self.plan {
                        // moved: a derived parcel or bridge is locked; the street area anew
                        let moved: Vec<u32> = match &self.drag {
                            Drag::Grip(id, _) => alloc::vec![*id],
                            _ => self.sel.clone(),
                        };
                        self.lock(&moved);
                        {
                            let v = self.view.borrow_mut();
                            let mut d = v.d.borrow_mut();
                            for &id in &moved {
                                let _ = d.sync(&self.plan, id);
                            }
                        }
                        self.highlight();
                        self.undo.push(b);
                        if self.undo.len() > 200 {
                            self.undo.remove(0);
                        }
                        self.redo.clear();
                        self.dirty = true;
                        self.stale = true;
                        self.status = String::from(t("Verschoben"));
                    }
                }
                self.drag = Drag::None;
                self.ver += 1;
            }
            Drag::Press(..) | Drag::Boxing(_) | Drag::Grip(..) | Drag::Move(..) if !held => self.drag = Drag::None,
            _ => {}
        }
    }

    /// an item changed during a drag: drawn again (a way as its band, the street area waits for the drop), no undo
    /// step yet
    fn changed_live(&mut self, id: u32) {
        {
            let v = self.view.borrow_mut();
            let mut d = v.d.borrow_mut();
            let _ = d.sync_fast(&self.plan, id);
        }
        self.highlight();
        self.ver += 1;
    }

    fn select_box(&mut self, a: P, b: P, add: bool) {
        let ids = {
            let v = self.view.borrow();
            let corners = [v.to_drawing(a), v.to_drawing([b[0], a[1]]), v.to_drawing(b), v.to_drawing([a[0], b[1]])];
            let mode = if render2d::box_is_window(a, b) { SelectMode::Window } else { SelectMode::Crossing };
            let mut d = v.d.borrow_mut();
            let _ = d.s.set_camera(&v.cam);
            let l = d.l;
            let got = d.s.select_filtered(Region::Polygon(&corners), mode, &|x| plan_layer(&l, x));
            let mut out: Vec<u32> = Vec::new();
            for e in got {
                let o = d.owner(e);
                if o != 0 && !out.contains(&o) {
                    out.push(o);
                }
            }
            out
        };
        let mut s = if add { self.sel.clone() } else { Vec::new() };
        for id in ids {
            if !s.contains(&id) {
                s.push(id);
            }
        }
        s.sort_unstable();
        self.select(s);
        self.status = tf("{} Objekte gewählt", &[&format!("{}", self.sel.len())]);
    }

    /// the line or area being drawn becomes an item
    pub fn finish(&mut self) {
        if self.tool == T_MEASURE {
            self.measure_done = true;
            self.ver += 1;
            return;
        }
        let pts = core::mem::take(&mut self.draft);
        let (kind, sub) = match self.tool {
            T_STREET => (Kind::Street, 1),
            T_LANE => (Kind::Lane, 0),
            T_PATH => (Kind::Path, 0),
            T_RIVER => (Kind::River, 0),
            T_LINE => LINE_KINDS[(self.line_kind.max(0) as usize).min(LINE_KINDS.len() - 1)],
            T_AREA => AREA_KINDS[(self.area_kind.max(0) as usize).min(AREA_KINDS.len() - 1)],
            _ => return,
        };
        let need = if kind.form() == Form::Area { 3 } else { 2 };
        if pts.len() < need {
            self.status = tf("Zu wenige Punkte: eine {} braucht mindestens {}", &[t(kind.info().label), &format!("{need}")]);
            self.ver += 1;
            return;
        }
        let mut it = Item::new(kind, sub);
        it.pts = pts;
        match kind {
            Kind::River => it.widths = alloc::vec![20.0; it.pts.len()],
            Kind::Wall => it.width = if sub == 0 { 6.0 } else { 2.0 },
            _ => {}
        }
        self.push_undo();
        let id = self.plan.add(it);
        self.changed(&[id]);
        self.select(alloc::vec![id]);
        let it = self.plan.get(id);
        self.status = match it {
            Some(it) if it.form() == Form::Area => tf("{} gezeichnet ({} m²)", &[&checks::label(it), &fmt_m(geo::area(&it.pts))]),
            Some(it) => tf("{} gezeichnet ({} m)", &[&checks::label(it), &fmt_m(geo::length(&it.pts, false))]),
            None => String::new(),
        };
    }

    fn place_point(&mut self) {
        let sub = (self.point_kind.max(0) as usize).min(POINT_KIND.len() - 1) as u8;
        let at = self.at;
        // one start point: placing it again moves it
        if sub == POINT_START {
            let found = self.plan.of(Kind::Point).find(|i| i.sub == POINT_START).map(|i| i.id);
            if let Some(id) = found {
                self.edit(&[id], |p| {
                    if let Some(i) = p.get_mut(id) {
                        i.pts = alloc::vec![at];
                    }
                });
                self.select(alloc::vec![id]);
                self.status = String::from(t("Startpunkt versetzt"));
                return;
            }
        }
        let mut it = Item::new(Kind::Point, sub);
        it.pts = alloc::vec![at];
        // (S17) a marker is found by its name: a new one gets the first free "markierung_N" (renamed in the pane)
        if sub == POINT_MARKER {
            let taken: Vec<&str> = self.plan.of(Kind::Point).filter(|i| i.sub == POINT_MARKER).map(|i| i.name.as_str()).collect();
            let mut k = 1;
            while taken.contains(&format!("markierung_{k}").as_str()) {
                k += 1;
            }
            it.name = format!("markierung_{k}");
        }
        self.push_undo();
        let id = self.plan.add(it);
        self.changed(&[id]);
        self.select(alloc::vec![id]);
        self.status = tf("{} gesetzt", &[&self.plan.get(id).map(checks::label).unwrap_or_default()]);
    }

    /// a bridge where the way under the pointer crosses water: along its centre line from 3 m before the water to 3 m
    /// after it, as wide as the way
    pub fn bridge_at(&mut self, p: P) {
        let ways: Vec<&Item> = self.plan.items.iter().filter(|i| i.kind.is_way() || i.kind == Kind::Railway).collect();
        let mut best: Option<(f64, &Item)> = None;
        for w in ways {
            let d = geo::closest_on_line(p, &w.pts, false).0 - 0.5 * w.band_width();
            if d < 8.0 * self.view.borrow().cam.scale.max(0.5) && best.is_none_or(|b| d < b.0) {
                best = Some((d, w));
            }
        }
        let Some((_, way)) = best else {
            self.status = String::from(t("Hier ist kein Weg"));
            self.ver += 1;
            return;
        };
        let along = geo::closest_on_line(p, &way.pts, false).3;
        let total = geo::length(&way.pts, false);
        let waters: Vec<(u32, Vec<P>)> = self.plan.items.iter().filter_map(|w| match w.kind {
            Kind::River => Some((w.id, geo::band_outline(&w.pts, &w.widths))),
            Kind::Water => Some((w.id, w.pts.clone())),
            _ => None,
        }).collect();
        // walk the centre line in steps of 0.25 m from the place both ways while it is in the water
        let wet = |s: f64| -> Option<u32> {
            let q = geo::at_length(&way.pts, s);
            waters.iter().find(|(_, r)| geo::inside(q, r)).map(|w| w.0)
        };
        let mut start = None;
        for k in 0..800 {
            for sign in [1.0, -1.0] {
                let s = along + sign * k as f64 * 0.25;
                if (0.0..=total).contains(&s) && start.is_none() {
                    if let Some(w) = wet(s) {
                        start = Some((s, w));
                    }
                }
            }
            if start.is_some() {
                break;
            }
        }
        let Some((s, water)) = start else {
            self.status = String::from(t("Hier kreuzt der Weg kein Wasser"));
            self.ver += 1;
            return;
        };
        let (mut a, mut b) = (s, s);
        while a - 0.25 >= 0.0 && wet(a - 0.25).is_some() {
            a -= 0.25;
        }
        while b + 0.25 <= total && wet(b + 0.25).is_some() {
            b += 0.25;
        }
        let pa = geo::at_length(&way.pts, (a - 3.0).max(0.0));
        let pb = geo::at_length(&way.pts, (b + 3.0).min(total));
        let mut br = Item::new(Kind::Bridge, if way.kind == Kind::Railway { 2 } else { 0 });
        br.pts = alloc::vec![pa, pb];
        br.width = way.band_width();
        br.way = way.id;
        br.water = water;
        self.push_undo();
        let id = self.plan.add(br);
        self.changed(&[id]);
        self.select(alloc::vec![id]);
        self.status = tf("{} gelegt ({} m lang)", &[&self.plan.get(id).map(checks::label).unwrap_or_default(), &fmt_m(geo::dist(pa, pb))]);
    }

    pub fn delete_selection(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        let gone = self.sel.clone();
        // what referred to them refers to nothing now (a bridge's way, a stop's line)
        let refs: Vec<u32> = self.plan.items.iter().filter(|i| gone.contains(&i.way) || gone.contains(&i.water) || gone.contains(&i.line)).map(|i| i.id).collect();
        self.push_undo();
        for id in &gone {
            self.plan.remove(*id);
        }
        for id in &refs {
            if let Some(i) = self.plan.get_mut(*id) {
                for r in [&mut i.way, &mut i.water, &mut i.line] {
                    if gone.contains(r) {
                        *r = 0;
                    }
                }
            }
        }
        let mut all = gone.clone();
        all.extend(refs);
        self.sel.clear();
        self.changed(&all);
        self.status = tf("{} Objekte gelöscht", &[&format!("{}", gone.len())]);
    }

    pub fn escape(&mut self) {
        if !self.draft.is_empty() {
            self.draft.clear();
            self.status = String::from(t("Abgebrochen"));
        } else if !self.measure.is_empty() {
            self.measure.clear();
            self.measure_done = false;
            self.status = String::new();
        } else if matches!(self.drag, Drag::Grip(..) | Drag::Move(..)) {
            if let Some(b) = self.before.take() {
                self.plan = b;
                self.rebuild();
            }
            self.drag = Drag::None;
        } else {
            self.finding = -1;
            self.select(Vec::new());
            self.status = String::new();
        }
        self.ver += 1;
    }

    /// the overlay of this frame
    fn update_marks(&mut self) {
        let mut m = Marks::default();
        let drawing = matches!(self.tool, T_STREET | T_LANE | T_PATH | T_RIVER | T_LINE | T_AREA);
        if drawing && !self.draft.is_empty() {
            m.draft = self.draft.clone();
            if self.pointer.is_some() {
                m.draft.push(self.at);
            }
            m.draft_closed = self.tool == T_AREA;
        }
        if self.tool == T_MEASURE {
            m.measure = self.measure.clone();
            if !self.measure_done && !m.measure.is_empty() && self.pointer.is_some() {
                m.measure.push(self.at);
            }
        }
        let snapping = self.tool != T_SELECT && self.tool != T_BRIDGE || matches!(self.drag, Drag::Grip(..));
        if snapping && self.pointer.is_some() {
            if let Some(k) = self.snapped {
                m.snap = Some((k, self.at));
            }
        }
        if self.sel.len() <= 50 {
            let v = self.view.borrow();
            for &id in &self.sel {
                let Some(it) = self.plan.get(id) else { continue };
                for (k, p) in it.pts.iter().enumerate() {
                    let state = match (&self.drag, self.pointer) {
                        (Drag::Grip(g, j), _) if *g == id && *j == k => Grip::Hot,
                        (_, Some(q)) => {
                            let s = v.to_screen(*p);
                            if (s[0] - q[0]).abs() <= GRIP_HIT && (s[1] - q[1]).abs() <= GRIP_HIT { Grip::Hover } else { Grip::Cold }
                        }
                        _ => Grip::Cold,
                    };
                    m.grips.push((*p, state));
                }
            }
        }
        if let (Drag::Boxing(a), Some(b)) = (&self.drag, self.pointer) {
            m.boxed = Some((*a, b));
        }
        if self.finding >= 0 {
            if let Some(f) = self.report.as_ref().and_then(|r| r.findings.get(self.finding as usize)) {
                m.ring = Some((f.at, f.r));
            }
        }
        let mut v = self.view.borrow_mut();
        if v.marks != m {
            v.marks = m;
            self.ver += 1;
        }
    }
}

/// a selected item's short description for the panel
pub fn describe(it: &Item) -> String {
    match it.form() {
        Form::Area => tf("{} Ecken, {} m²", &[&format!("{}", it.pts.len()), &fmt_m(geo::area(&it.pts))]),
        Form::Line => tf("{} Punkte, {} m lang", &[&format!("{}", it.pts.len()), &fmt_m(geo::length(&it.pts, false))]),
        Form::Spot => format!("x {} m, y {} m", fmt_m(it.pts[0][0]), fmt_m(it.pts[0][1])),
    }
}
