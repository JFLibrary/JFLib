// pg_data -- the data grid, trees and lists, charts, live metrics, the diagram editor, timeline
// and hex view.  Every number, name and packet is made up here, from fixed seeds.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::art::{BLUE, GREEN, ORANGE};
use crate::kit::{row, Kit, Rng};
use datetime::Civil;
use gfx::dash::{DASH_DASH, DASH_SOLID, LCAP_ARROW_FILLED, LCAP_FLAT};
use ui::*;

const ORDERS: usize = 50_000;
const FIRST: [&str; 16] = ["Ada", "Bruno", "Clara", "Dimitri", "Elif", "Farid", "Greta", "Hugo", "Ines", "Jonas", "Kaya", "Liam", "Mira", "Nora", "Omar", "Pia"];
const LAST: [&str; 16] = ["Almeida", "Berg", "Costa", "Dubois", "Eriksen", "Fischer", "Greco", "Horváth", "Ito", "Jansen", "Kowalski", "Lind", "Moreau", "Novak", "Okafor", "Petrov"];
const GOODS: [(&str, u32); 8] = [("Desk lamp", 3900), ("Notebook, A5", 450), ("Coffee grinder", 6400), ("Backpack", 8900), ("Wool blanket", 5200), ("Fountain pen", 2700), ("Bicycle bell", 1200), ("Tea pot", 3400)];
const STATES: [(&str, u32); 5] = [("Delivered", BADGE_OK), ("On its way", BADGE_INFO), ("Delayed", BADGE_WARN), ("Returned", BADGE_CRIT), ("New", BADGE_NEUTRAL)];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const SPANS: [f64; 3] = [30.0, 60.0, 120.0];

#[derive(Clone, Copy)]
struct Order {
    first: u8,
    last: u8,
    good: u8,
    state: u8,
    pieces: u8,
    /// days since 2026-01-01
    day: u16,
}

impl Order {
    fn cents(&self) -> u32 {
        GOODS[self.good as usize].1 * self.pieces as u32
    }

    fn name(&self) -> String {
        format!("{} {}", FIRST[self.first as usize], LAST[self.last as usize])
    }

    fn date(&self) -> Civil {
        let mut d = self.day as i32 + 1;
        let mut m = 1u8;
        while d > datetime::days_in_month(2026, m) as i32 {
            d -= datetime::days_in_month(2026, m) as i32;
            m += 1;
        }
        Civil::new(2026, m, d as u8, 0, 0, 0)
    }
}

pub struct S {
    // grid
    orders: Vec<Order>,
    shown: Vec<u64>,
    grid: GridState,
    find: String,
    state: i32,
    // trees and lists
    tree: TreeState,
    checks: [u8; 9],
    tasks: Vec<&'static str>,
    task: i32,
    // charts
    stacked: i32,
    bar: i32,
    // live
    lab: Lab,
    // diagram
    flow: Flow,
    // timeline and hex
    tl: TimelineState,
    events: [Vec<(f64, u32)>; 3],
    hex: HexState,
    frame: Vec<u8>,
    layer: Option<u64>,
}

impl Default for S {
    fn default() -> S {
        let mut tree = TreeState::default();
        tree.expanded.extend([1, 2]);
        let mut grid = GridState::default();
        grid.striped = true;
        S {
            orders: Vec::new(),
            shown: Vec::new(),
            grid,
            find: String::new(),
            state: 0,
            tree,
            checks: [2, 2, 1, 0, 1, 0, 0, 1, 1],
            tasks: alloc::vec!["Water the plants", "Call the plumber", "Book the train", "Return the books", "Bake a cake"],
            task: 0,
            stacked: 1,
            bar: -1,
            lab: Lab::new(),
            flow: Flow::new(),
            tl: TimelineState::default(),
            events: [events(11, 1400, 9, 0, 40), events(23, 260, 5, 0, 90), events(47, 90, 12, 0, 0)],
            hex: HexState::default(),
            frame: echo_frame(),
            layer: None,
        }
    }
}

impl S {
    // ------------------------------------------------------------------ data grid

    fn load(&mut self) {
        let mut r = Rng(20_261_224);
        self.orders = (0..ORDERS)
            .map(|_| {
                let s = r.unit();
                Order {
                    first: r.below(16) as u8,
                    last: r.below(16) as u8,
                    good: r.below(8) as u8,
                    state: if s < 0.62 { 0 } else if s < 0.8 { 1 } else if s < 0.87 { 2 } else if s < 0.92 { 3 } else { 4 },
                    pieces: 1 + r.below(5) as u8,
                    day: r.below(365) as u16,
                }
            })
            .collect();
        self.filter();
    }

    fn filter(&mut self) {
        let q = self.find.trim().to_lowercase();
        let want = self.state as u8;
        self.shown = (0..self.orders.len() as u64)
            .filter(|&k| {
                let o = &self.orders[k as usize];
                (want == 0 || o.state == want - 1) && (q.is_empty() || o.name().to_lowercase().contains(&q) || GOODS[o.good as usize].0.to_lowercase().contains(&q))
            })
            .collect();
        self.grid.retain(&self.shown);
        self.sort();
    }

    fn sort(&mut self) {
        let Some((col, down)) = self.grid.sort else {
            self.shown.sort_unstable();
            return;
        };
        let o = &self.orders;
        self.shown.sort_by(|&a, &b| {
            let (x, y) = (&o[a as usize], &o[b as usize]);
            let c = match col {
                1 => (LAST[x.last as usize], x.first).cmp(&(LAST[y.last as usize], y.first)),
                2 => GOODS[x.good as usize].0.cmp(GOODS[y.good as usize].0),
                3 => x.state.cmp(&y.state),
                4 => x.day.cmp(&y.day),
                5 => x.cents().cmp(&y.cents()),
                _ => a.cmp(&b),
            };
            if down { c.reverse() } else { c }
        });
    }

    pub fn grid(&mut self, ui: &mut Ui, kit: &mut Kit) {
        if self.orders.is_empty() {
            self.load();
        }
        row(ui, 8, |ui| {
            ui.next_size(220, 0);
            let mut again = ui.textbox_icon(ui.id("find"), IC_SEARCH, Some("Customer or product"), &mut self.find, 64) & EV_ACT != 0;
            let names: Vec<&str> = core::iter::once("All states").chain(STATES.iter().map(|s| s.0)).collect();
            ui.next_size(140, 0);
            again |= ui.combobox(ui.id("state"), &mut self.state, &names) & EV_ACT != 0;
            if again {
                self.filter();
            }
            kit.code_button(ui, "grid.orders");
        });
        kit.code(ui, "grid.orders");
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CARD | BOX_CLIP, 0);
        let wide = kit.width >= 720;
        // <grid.orders>
        let cols = [
            GridCol::new("Order", 84).flags(GC_RIGHT),
            GridCol::new("Customer", 160).flags(if wide { GC_FILL } else { 0 }),
            GridCol::new("Product", 150),
            GridCol::new("State", 120),
            GridCol::new("Date", 110),
            GridCol::new("Total", 100).flags(GC_RIGHT),
            GridCol::new("", 18).flags(GC_NOSORT), // room for the scroll bar
        ];
        // all 50,000 keys go in, the rows to build come out: only those in view
        let (first, end) = ui.grid_begin(ui.id("orders"), &mut self.grid, &cols, &self.shown);
        for i in first..end {
            let key = self.shown[i as usize];
            let o = &self.orders[key as usize];
            let (state, kind) = STATES[o.state as usize];
            ui.grid_row(&mut self.grid, i);
            ui.grid_text_ts(&self.grid, 0, TS_BODY | TX_SECONDARY, &format!("{}", 100_000 + key));
            ui.grid_text(&self.grid, 1, &o.name());
            ui.grid_text(&self.grid, 2, GOODS[o.good as usize].0);
            ui.grid_cell(&self.grid, 3);
            ui.badge(kind, state);
            ui.grid_text_ts(&self.grid, 4, TS_BODY | TX_SECONDARY, &i18n::fmt_date(&o.date(), i18n::DATE_SHORT));
            ui.grid_text(&self.grid, 5, &i18n::fmt_currency(o.cents() as f64 / 100.0, "EUR"));
        }
        let ev = ui.grid_end(&mut self.grid);
        if ev.sort_changed {
            self.sort(); // by self.grid.sort: the column and the direction
        }
        // </grid.orders>
        ui.box_end();
        let sum: u64 = self.grid.sel.iter().map(|&k| self.orders[k as usize].cents() as u64).sum();
        row(ui, 16, |ui| {
            ui.text(TS_CAPTION | TX_SECONDARY, &format!("{} of {} orders", i18n::fmt_int(self.shown.len() as i64), i18n::fmt_int(ORDERS as i64)));
            if !self.grid.sel.is_empty() {
                ui.text(TS_CAPTION, &format!("{} selected, {}", self.grid.sel.len(), i18n::fmt_currency(sum as f64 / 100.0, "EUR")));
            } else {
                ui.text(TS_CAPTION | TX_SECONDARY, "Ctrl and Shift select several rows, a click on a header sorts.");
            }
        });
    }

    // ------------------------------------------------------------------ trees and lists

    pub fn trees(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "trees.files", "Tree with check boxes", "Parents show whether all, some or none of their children are chosen.", |ui| {
            // key, depth, has children, icon, name, size
            const NODES: [(u64, u16, bool, u32, &str, &str); 9] = [
                (1, 0, true, IC_FOLDER, "Pictures", "8.4 GB"),
                (2, 1, true, IC_FOLDER, "Summer", "3.1 GB"),
                (3, 2, false, IC_IMAGE, "beach.jxl", "4.2 MB"),
                (4, 2, false, IC_IMAGE, "lighthouse.avif", "1.8 MB"),
                (5, 2, false, IC_IMAGE, "ferry.png", "9.6 MB"),
                (6, 1, true, IC_FOLDER, "Winter", "5.3 GB"),
                (7, 2, false, IC_IMAGE, "first-snow.webp", "2.2 MB"),
                (8, 0, true, IC_FOLDER, "Documents", "640 MB"),
                (9, 1, false, IC_DOCUMENT, "travel-plan.docx", "2.1 MB"),
            ];
            // <trees.files>
            let mut rows = Vec::new();
            let mut closed = u16::MAX; // the depth of a closed node: what lies deeper is left out
            for (i, (key, depth, kids, icon, label, size)) in NODES.into_iter().enumerate() {
                if depth > closed {
                    continue;
                }
                closed = if kids && !self.tree.expanded.contains(&key) { depth } else { u16::MAX };
                rows.push(TreeRow { key, depth, has_children: kids, check: Some(self.checks[i]), icon, label, detail: Some(size) });
            }
            ui.next_size(-1, 280);
            let ev = ui.tree(ui.id("files"), &mut self.tree, &rows, 0);
            if let Some((key, on)) = ev.check {
                self.check(key as usize - 1, on);
            }
            // </trees.files>
        });

        kit.example(ui, "trees.order", "A list to put in order", "Drag a row up or down, or move it with Alt and the arrow keys.", |ui| {
            // <trees.order>
            ui.next_size(-1, 190);
            let n = self.tasks.len() as i32;
            let (first, end) = ui.list_begin(ui.id("tasks"), &mut self.task, n, LF_REORDER);
            for i in first..end {
                ui.list_item(i, self.tasks[i as usize]);
            }
            let ev = ui.list_end_full(&mut self.task);
            if let Some((from, to)) = ev.drop {
                let t = self.tasks.remove(from as usize);
                let to = if to > from { to - 1 } else { to };
                self.tasks.insert((to as usize).min(self.tasks.len()), t);
            }
            // </trees.order>
        });
    }

    // the check of node i (0-based): its children follow, its parents sum up
    fn check(&mut self, i: usize, on: u8) {
        const PARENT: [usize; 9] = [9, 0, 1, 1, 1, 0, 5, 9, 7];
        self.checks[i] = on;
        for k in i + 1..9 {
            if PARENT[k] < 9 && PARENT[k] >= i && (PARENT[k] == i || self.under(PARENT[k], i, &PARENT)) {
                self.checks[k] = on;
            }
        }
        for p in (0..9).rev() {
            let kids: Vec<u8> = (0..9).filter(|&k| PARENT[k] == p).map(|k| self.checks[k]).collect();
            if let Some(&f) = kids.first() {
                self.checks[p] = if kids.iter().all(|&c| c == f) { f } else { 2 };
            }
        }
    }

    fn under(&self, mut k: usize, top: usize, parent: &[usize; 9]) -> bool {
        while k < 9 {
            if k == top {
                return true;
            }
            k = parent[k];
        }
        false
    }

    // ------------------------------------------------------------------ charts

    pub fn charts(&mut self, ui: &mut Ui, kit: &mut Kit) {
        let cols = if kit.width >= 860 { 4 } else { 2 };
        kit.example(ui, "charts.kpi", "Key figures", "A number, how it moved, and the last ten weeks as a sparkline.", |ui| {
            // <charts.kpi>
            let figures: [(&str, &str, &str, u32, [f32; 10]); 4] = [
                ("Visitors", "48,210", "+12 % this week", T_OK, [31., 33., 32., 36., 35., 39., 41., 40., 43., 48.]),
                ("Orders", "1,386", "+4 % this week", T_OK, [110., 118., 121., 119., 126., 124., 131., 129., 133., 139.]),
                ("Returns", "57", "+9 this week", T_WARN, [40., 38., 41., 39., 44., 42., 45., 47., 48., 57.]),
                ("Response time", "84 ms", "−11 ms this week", T_OK, [120., 118., 121., 112., 108., 104., 99., 97., 95., 84.]),
            ];
            ui.gridbox_begin(0, &[-1; 4][..cols], 0, 12);
            for (name, value, change, token, trend) in &figures {
                ui.box_begin(0, BOX_V | BOX_LAYER | pad(12), 2);
                ui.text(TS_CAPTION | TX_SECONDARY | TX_ELLIPSIS, name);
                ui.text(TS_TITLE | TX_ELLIPSIS, value);
                ui.text(TS_CAPTION | TX_SECONDARY | TX_ELLIPSIS, change);
                ui.next_size(-1, 36);
                ui.sparkline(ui.id(name), trend, ui.color(*token));
                ui.box_end();
            }
            ui.gridbox_end();
            // </charts.kpi>
        });

        kit.example(ui, "charts.bars", "Bar chart", "Stacked or side by side, with the values under the pointer.", |ui| {
            // <charts.bars>
            let shop: [f32; 12] = [42., 38., 51., 49., 57., 61., 55., 58., 66., 71., 84., 97.];
            let market: [f32; 12] = [18., 21., 19., 26., 24., 31., 35., 33., 29., 34., 41., 52.];
            let phone: [f32; 12] = [9., 8., 11., 7., 9., 6., 8., 7., 6., 5., 7., 6.];
            let series = [
                BarSeries { label: "Web shop", values: &shop, color: BLUE }, // 0 takes the style's palette
                BarSeries { label: "Marketplace", values: &market, color: ORANGE },
                BarSeries { label: "Phone", values: &phone, color: GREEN },
            ];
            row(ui, 16, |ui| {
                ui.segmented(ui.id("mode"), &mut self.stacked, &["Side by side", "Stacked"]);
                let at = self.bar.clamp(0, 11) as usize;
                let text = if self.bar < 0 { String::from("Point at a month") } else { format!("{}: {} thousand €", MONTHS[at], shop[at] + market[at] + phone[at]) };
                ui.text(TS_BODY | TX_SECONDARY, &text);
            });
            ui.next_size(-1, 240);
            self.bar = ui.bar_chart(ui.id("sales"), &MONTHS, &series, self.stacked != 0);
            ui.legend(&series.map(|s| (s.label, s.color)));
            // </charts.bars>
        });

        kit.example(ui, "charts.donut", "Donut", "Shares of a whole, with a legend.", |ui| {
            // <charts.donut>
            let slices = [
                DonutSlice { label: "Photos", value: 41.0, color: BLUE },
                DonutSlice { label: "Music", value: 22.0, color: ORANGE },
                DonutSlice { label: "Documents", value: 9.0, color: GREEN },
                DonutSlice { label: "Free", value: 28.0, color: 0xFF8A_90A2 },
            ];
            row(ui, 32, |ui| {
                ui.next_size(190, 190);
                ui.donut(ui.id("disk"), &slices, "72 %", "in use");
                ui.box_begin(0, BOX_V, 8);
                for (s, size) in slices.iter().zip(["410 GB", "220 GB", "90 GB", "280 GB"]) {
                    ui.box_begin(0, BOX_H | BOX_XCENTER, 12);
                    ui.next_size(110, 0);
                    ui.legend(&[(s.label, s.color)]);
                    ui.text(TS_BODY, size);
                    ui.box_end();
                }
                ui.box_end();
            });
            // </charts.donut>
        });
    }

    // ------------------------------------------------------------------ live metrics

    pub fn tick(&mut self, ms: u32) {
        if self.lab.run != 0 {
            self.lab.due += ms;
            while self.lab.due >= 250 {
                self.lab.due -= 250;
                self.lab.sample();
            }
        }
    }

    pub fn live(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "live.latency", "Latency of a service", "Four samples a second. Left and Right walk along a line when the chart has the focus.", |ui| {
            // <live.latency>
            let lab = &mut self.lab;
            row(ui, 12, |ui| {
                ui.switch(ui.id("run"), "Running", &mut lab.run);
                ui.segmented(ui.id("span"), &mut lab.span, &["30 s", "1 min", "2 min"]);
                ui.next_icon(IC_WARNING);
                if ui.button(ui.id("fault"), "Cause a fault") & EV_ACT != 0 {
                    lab.fault();
                }
            });
            let marks: Vec<LcMarker> = lab.faults.iter().map(|f| LcMarker::range(f.0, f.1, "Fault").color(ui.color(T_WARN))).collect();
            let series = [
                LcSeries::new("median", &lab.p50).unit(LcUnit::Secs),
                LcSeries::new("95 %", &lab.p95).pal(2).unit(LcUnit::Secs),
                LcSeries::new("99 %", &lab.p99).pal(4).unit(LcUnit::Secs),
            ];
            let limit = [LcThreshold::new(0.25, "Limit 250 ms")];
            let chart = LineChart::new(&series).name("Latency").follow(SPANS[lab.span as usize]).y_range(0.0, f64::NAN).markers(&marks).thresholds(&limit);
            ui.next_size(-1, 260);
            ui.line_chart(ui.id("latency"), &chart);
            // </live.latency>
        });

        kit.example(ui, "live.area", "Requests and errors", "Filled lines in requests per second.", |ui| {
            // <live.area>
            let lab = &self.lab;
            let series = [
                LcSeries::new("Requests", &lab.rps).area().unit(LcUnit::Num("req/s")),
                LcSeries::new("Errors", &lab.errs).pal(4).unit(LcUnit::Num("req/s")),
            ];
            ui.next_size(-1, 200);
            ui.line_chart(ui.id("requests"), &LineChart::new(&series).name("Requests").follow(SPANS[lab.span as usize]).y_range(0.0, f64::NAN));
            // </live.area>
        });

        self.lab.signal();
        kit.example(ui, "live.many", "100,000 points", "One band per pixel column: the lowest and the highest value. It draws as fast as 500 points.", |ui| {
            // <live.many>
            let series = [LcSeries::new("Signal", &self.lab.raw).pal(2)];
            ui.next_size(-1, 200);
            ui.line_chart(ui.id("signal"), &LineChart::new(&series).name("Signal").x_range(0.0, 100.0));
            // </live.many>
        });
    }

    // ------------------------------------------------------------------ diagram

    pub fn diagram(&mut self, ui: &mut Ui, kit: &mut Kit) {
        let f = &mut self.flow;
        row(ui, 8, |ui| {
            ui.segmented(ui.id("tool"), &mut f.tool, &["Select", "Pan", "Connect", "Place"]);
            ui.segmented(ui.id("route"), &mut f.route, &["Straight", "Curved", "Angled"]);
            ui.next_flags(if f.st.sel.is_empty() { ST_DISABLED } else { 0 });
            if ui.icon_button(ui.id("delete"), IC_DELETE, "Delete the selection") & EV_ACT != 0 {
                f.delete();
            }
            if ui.icon_button(ui.id("fit"), IC_FIT_PAGE, "Show everything") & EV_ACT != 0 {
                f.st.request_fit();
            }
            kit.code_button(ui, "diagram.canvas");
        });
        kit.code(ui, "diagram.canvas");
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CARD | BOX_CLIP, 0);
        // <diagram.canvas>
        ui.next_size(-1, -1);
        let id = ui.id("canvas");
        let sc = f.scene.clone(); // Rc<RefCell<Scene>>: the painter reads it at render time
        let sc = sc.borrow();
        let model = DModel { nodes: &sc.dn, ports: &sc.dp, edges: &sc.de, wps: &sc.dw, ver: sc.ver };
        let evs = ui.diagram(id, &mut f.st, &model, f.tool as u32, Some(f.painter.clone()), 0);
        // the icons of the nodes, over the canvas
        let [x, y, w, h] = f.st.vp.rect;
        ui.clip_push(x, y, w, h);
        for n in &sc.nodes {
            let r = f.st.vp.rect_to_screen([n.at[0] + 17.5, n.at[1] + 17.5, 17.0, 17.0]);
            ui.draw_color(ui.color(n.token) | 0xFF00_0000);
            ui.draw_icon(n.icon, r[0] as i32, r[1] as i32, (r[2] * 256.0) as i32);
        }
        ui.clip_pop();
        ui.diagram_minimap(id + 1, &mut f.st, &model);
        ui.diagram_sems(id, &mut f.st, &model, &|key| sc.label(key));
        drop(sc);
        for ev in evs {
            f.handle(ev); // DEv::Move, Connect, Waypoint, Delete, Click ...: the app's model changes
        }
        // </diagram.canvas>
        ui.box_end();
        let n = f.st.sel.len();
        let sc = f.scene.borrow();
        ui.text(TS_CAPTION | TX_SECONDARY | TX_ELLIPSIS, &format!("{} nodes, {} edges, {n} selected, {:.0} %. Drag from a dot at a node's edge to connect it.", sc.nodes.len(), sc.edges.len(), f.st.vp.zoom * 100.0));
    }

    // ------------------------------------------------------------------ timeline and hex view

    pub fn bytes(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "bytes.timeline", "Timeline", "Twelve seconds of network traffic. The wheel zooms with Ctrl, Shift and a drag select a range.", |ui| {
            // <bytes.timeline>
            row(ui, 16, |ui| {
                if ui.button(ui.id("fit"), "Whole span") & EV_ACT != 0 {
                    self.tl.fit();
                }
                ui.text(TS_BODY, &format!("Position {:.3} s", self.tl.t));
                if let Some((a, b)) = self.tl.sel {
                    ui.text(TS_BODY | TX_SECONDARY, &format!("Range {a:.3} to {b:.3} s"));
                }
            });
            let tracks = [
                TlTrack { label: "TCP", ticks: &self.events[0] },
                TlTrack { label: "DNS", ticks: &self.events[1] },
                TlTrack { label: "ICMP", ticks: &self.events[2] },
            ];
            ui.next_size(-1, 0);
            ui.timeline(ui.id("traffic"), &mut self.tl, (0.0, 12.0), &tracks);
            // </bytes.timeline>
        });

        kit.example(ui, "bytes.hex", "Hex view", "A ping request with its three layers marked. Click a byte to see which layer it belongs to.", |ui| {
            // <bytes.hex>
            const NAMES: [&str; 3] = ["Ethernet", "IPv4", "ICMP"];
            let marks = [
                HexMark { start: 0, len: 14, color: 0xFFC9_792B, key: 0 },
                HexMark { start: 14, len: 20, color: 0xFF3E_6E9E, key: 1 },
                HexMark { start: 34, len: 64, color: 0xFF3D_8C84, key: 2 },
            ];
            row(ui, 16, |ui| {
                ui.legend(&[(NAMES[0], marks[0].color), (NAMES[1], marks[1].color), (NAMES[2], marks[2].color)]);
                let layer = self.layer.map_or("none", |k| NAMES[k as usize]);
                ui.text(TS_BODY | TX_SECONDARY, &format!("Layer: {layer}"));
            });
            ui.next_size(-1, 150);
            let ev = ui.hex_view(ui.id("packet"), &mut self.hex, &self.frame, &marks);
            if ev.clicked_key.is_some() {
                self.layer = ev.clicked_key;
            }
            // </bytes.hex>
        });
    }
}

// ------------------------------------------------------------------ made-up measurements

/// a simulated service, sampled four times a second
struct Lab {
    k: u64,
    due: u32,
    run: i32,
    span: i32,
    p50: SeriesBuf,
    p95: SeriesBuf,
    p99: SeriesBuf,
    rps: SeriesBuf,
    errs: SeriesBuf,
    raw: SeriesBuf,
    faults: Vec<(f64, f64)>,
    rng: Rng,
}

impl Lab {
    fn new() -> Lab {
        let buf = || SeriesBuf::new(1200);
        let mut l = Lab { k: 0, due: 0, run: 1, span: 1, p50: buf(), p95: buf(), p99: buf(), rps: buf(), errs: buf(), raw: SeriesBuf::new(100_000), faults: Vec::new(), rng: Rng(99) };
        l.faults.push((96.0, 104.0));
        for _ in 0..480 {
            l.sample();
        }
        l
    }

    fn now(&self) -> f64 {
        self.k as f64 / 4.0
    }

    fn fault(&mut self) {
        let t = self.now();
        self.faults.push((t, t + 8.0));
        if self.faults.len() > 8 {
            self.faults.remove(0);
        }
    }

    fn sample(&mut self) {
        let t = self.now();
        self.k += 1;
        let bad = self.faults.iter().any(|f| t >= f.0 && t < f.1);
        let slow = deg_sincos(t * 4.0).0;
        let mut n = || self.rng.unit();
        let mut p50 = 0.034 + 0.006 * slow + 0.006 * n();
        let mut p95 = p50 * 2.1 + 0.02 * n();
        let mut p99 = p95 * 1.35 + 0.04 * n();
        let mut rps = 1180.0 + 160.0 * slow + 90.0 * n();
        let mut errs = 3.0 + 4.0 * n();
        if bad {
            p50 += 0.05;
            p95 += 0.12 + 0.05 * n();
            p99 += 0.2 + 0.12 * n();
            rps *= 0.72;
            errs += 120.0 + 60.0 * n();
        }
        self.p50.push(t, p50);
        self.p95.push(t, p95);
        self.p99.push(t, p99);
        self.rps.push(t, rps);
        self.errs.push(t, errs);
    }

    /// the 100,000 points, made when their chart shows for the first time
    fn signal(&mut self) {
        if !self.raw.is_empty() {
            return;
        }
        let mut r = Rng(5);
        for j in 0..100_000u32 {
            let t = j as f64 / 1000.0;
            let spike = if j % 7300 < 5 { 26.0 } else { 0.0 };
            self.raw.push(t, 50.0 + 18.0 * deg_sincos(t * 25.0).0 + 9.0 * deg_sincos(t * 173.0).0 + 7.0 * (r.unit() - 0.5) + spike);
        }
    }
}

// `n` events in bursts over 12 s, sorted; per mille `rare` of them in red
fn events(seed: u32, n: usize, bursts: usize, main: u32, rare: u32) -> Vec<(f64, u32)> {
    let mut r = Rng(seed);
    let at: Vec<f64> = (0..bursts).map(|_| r.unit() * 12.0).collect();
    let mut v: Vec<(f64, u32)> = (0..n)
        .map(|_| {
            let t = if r.unit() < 0.2 { r.unit() * 12.0 } else { at[r.below(bursts)] + (r.unit() + r.unit() - 1.0) * 0.5 };
            (t.clamp(0.0, 12.0), if r.unit() * 1000.0 < rare as f64 { 0xFFD1_3438 } else { main })
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

// an ICMP echo request from 192.0.2.10 to 192.0.2.1 with its checksums (98 bytes)
fn echo_frame() -> Vec<u8> {
    fn sum(b: &[u8]) -> [u8; 2] {
        let mut s: u32 = b.chunks(2).map(|p| (p[0] as u32) << 8 | p.get(1).copied().unwrap_or(0) as u32).sum();
        while s > 0xFFFF {
            s = (s & 0xFFFF) + (s >> 16);
        }
        (!(s as u16)).to_be_bytes()
    }
    let mut f: Vec<u8> = alloc::vec![0x02, 0x00, 0x00, 0x12, 0x34, 0x56, 0x02, 0x00, 0x00, 0xAB, 0xCD, 0xEF, 0x08, 0x00];
    f.extend([0x45, 0x00, 0x00, 0x54, 0x1C, 0x46, 0x40, 0x00, 0x40, 0x01, 0x00, 0x00, 192, 0, 2, 10, 192, 0, 2, 1]);
    let c = sum(&f[14..34]);
    f[24..26].copy_from_slice(&c);
    f.extend([0x08, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x07, 0x6A, 0x33, 0x1B, 0x40, 0x00, 0x00, 0x00, 0x00]);
    f.extend(0x10u8..0x40);
    let c = sum(&f[34..]);
    f[36..38].copy_from_slice(&c);
    f
}

// ------------------------------------------------------------------ the diagram's model

const NW: f32 = 148.0;
const NH: f32 = 52.0;
const EDGE0: u64 = 100_000;

struct Node {
    key: u64,
    label: String,
    note: &'static str,
    at: [f32; 2],
    icon: u32,
    token: u32,
}

struct Edge {
    key: u64,
    a: u64,
    b: u64,
    route: u8,
    wps: Vec<[f32; 2]>,
    dashed: bool,
}

/// the nodes and edges, and the flat arrays ui.diagram reads
#[derive(Default)]
struct Scene {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    dn: Vec<DNode>,
    dp: Vec<DPort>,
    de: Vec<DEdge>,
    dw: Vec<[f32; 2]>,
    index: BTreeMap<u64, usize>,
    ver: u32,
    next: u64,
}

// a port's key: its node's and the side (1 left, 2 right, 3 top, 4 bottom)
fn port(node: u64, side: u64) -> u64 {
    node * 10 + side
}

fn node_of(key: u64) -> u64 {
    if (1000..EDGE0).contains(&key) { key / 10 } else { key }
}

impl Scene {
    fn add(&mut self, label: &str, note: &'static str, at: [f32; 2], icon: u32, token: u32) -> u64 {
        self.next += 1;
        let key = 100 + self.next;
        self.nodes.push(Node { key, label: String::from(label), note, at, icon, token });
        key
    }

    fn connect(&mut self, a: u64, b: u64, route: u8, dashed: bool) {
        self.next += 1;
        self.edges.push(Edge { key: EDGE0 + self.next, a, b, route, wps: Vec::new(), dashed });
    }

    fn label(&self, key: u64) -> String {
        match self.index.get(&node_of(key)) {
            Some(&i) => self.nodes[i].label.clone(),
            None => String::from("Connection"),
        }
    }

    fn rebuild(&mut self) {
        let used: Vec<u64> = self.edges.iter().flat_map(|e| [e.a, e.b]).collect();
        self.dn.clear();
        self.dp.clear();
        self.de.clear();
        self.dw.clear();
        self.index.clear();
        for (i, n) in self.nodes.iter().enumerate() {
            self.index.insert(n.key, i);
            let p0 = self.dp.len() as u32;
            for (side, at) in [(1, [0.0, NH / 2.0]), (2, [NW, NH / 2.0]), (3, [NW / 2.0, 0.0]), (4, [NW / 2.0, NH])] {
                let key = port(n.key, side);
                self.dp.push(DPort { key, at, flags: if used.contains(&key) { DPT_USED } else { 0 } });
            }
            self.dn.push(DNode { key: n.key, rect: [n.at[0], n.at[1], NW, NH], ports: p0..self.dp.len() as u32, flags: 0 });
        }
        for e in &self.edges {
            let w0 = self.dw.len() as u32;
            self.dw.extend_from_slice(&e.wps);
            self.de.push(DEdge { key: e.key, a: e.a, b: e.b, route: e.route, wps: w0..self.dw.len() as u32 });
        }
        self.ver = self.ver.wrapping_add(1);
    }
}

struct Flow {
    scene: Rc<RefCell<Scene>>,
    painter: Rc<dyn DgPaint>,
    st: DiagramState,
    tool: i32,
    route: i32,
}

impl Flow {
    fn new() -> Flow {
        let mut s = Scene::default();
        let x = |c: i32| 40.0 + c as f32 * 208.0;
        let y = |r: i32| 40.0 + r as f32 * 104.0;
        let shop = s.add("Web shop", "takes orders", [x(0), y(1)], IC_GLOBE, T_ACCENT);
        let app = s.add("Phone app", "takes orders", [x(0), y(2)], IC_PERSON, T_ACCENT);
        let gate = s.add("Gateway", "checks who asks", [x(1), y(1) + 48.0], IC_LOCK, T_INFO);
        let orders = s.add("Orders", "one per basket", [x(2), y(0)], IC_BULLETED_LIST, T_OK);
        let pay = s.add("Payments", "asks the bank", [x(2), y(2)], IC_ACCEPT, T_OK);
        let queue = s.add("Queue", "keeps the order", [x(3), y(1)], IC_LAYERS, T_WARN);
        let ship = s.add("Shipping", "prints labels", [x(4), y(0)], IC_SHARE, T_OK);
        let mail = s.add("Mail", "tells customers", [x(4), y(2)], IC_MAIL, T_OK);
        let logs = s.add("Archive", "keeps ten years", [x(2), y(3) + 24.0], IC_FOLDER, T_INFO);
        s.connect(port(shop, 2), port(gate, 1), DR_BEZIER, false);
        s.connect(port(app, 2), port(gate, 1), DR_BEZIER, false);
        s.connect(port(gate, 2), port(orders, 1), DR_BEZIER, false);
        s.connect(port(gate, 2), port(pay, 1), DR_BEZIER, false);
        s.connect(port(orders, 4), port(pay, 3), DR_STRAIGHT, true);
        s.connect(port(orders, 2), port(queue, 3), DR_ORTHO, false);
        s.connect(port(pay, 2), port(queue, 4), DR_ORTHO, false);
        s.connect(port(queue, 2), port(ship, 1), DR_BEZIER, false);
        s.connect(port(queue, 2), port(mail, 1), DR_BEZIER, false);
        s.connect(port(gate, 4), port(logs, 1), DR_ORTHO, true);
        s.rebuild();
        let scene = Rc::new(RefCell::new(s));
        let painter: Rc<dyn DgPaint> = Rc::new(Painter { scene: scene.clone() });
        let mut st = DiagramState::new();
        st.name = String::from("Order flow");
        st.request_fit();
        Flow { scene, painter, st, tool: 0, route: 1 }
    }

    fn delete(&mut self) {
        let sel = core::mem::take(&mut self.st.sel);
        let mut s = self.scene.borrow_mut();
        s.nodes.retain(|n| !sel.contains(&n.key));
        s.edges.retain(|e| !sel.contains(&e.key) && !sel.contains(&node_of(e.a)) && !sel.contains(&node_of(e.b)));
        s.rebuild();
    }

    fn handle(&mut self, ev: DEv) {
        if ev == DEv::Delete {
            return self.delete();
        }
        let mut s = self.scene.borrow_mut();
        match ev {
            DEv::Move { keys, d, .. } => {
                for n in s.nodes.iter_mut().filter(|n| keys.contains(&n.key)) {
                    n.at = [n.at[0] + d[0], n.at[1] + d[1]];
                }
            }
            DEv::Connect { from, to, .. } => s.connect(from, to, self.route.clamp(0, 2) as u8, false),
            DEv::Waypoint { edge, idx, at, insert, .. } => {
                let Some(e) = s.edges.iter_mut().find(|e| e.key == edge) else { return };
                let i = (idx as usize).min(e.wps.len());
                if insert {
                    e.wps.insert(i, at);
                } else if let Some(w) = e.wps.get_mut(i) {
                    *w = at;
                }
            }
            DEv::WaypointDelete { edge, idx } => {
                let Some(e) = s.edges.iter_mut().find(|e| e.key == edge) else { return };
                if (idx as usize) < e.wps.len() {
                    e.wps.remove(idx as usize);
                }
            }
            DEv::Click { at } if self.tool == DG_PLACE as i32 => {
                let n = s.nodes.len() + 1;
                s.add(&format!("Step {n}"), "a new node", [at[0] - NW / 2.0, at[1] - NH / 2.0], IC_SHAPES, T_ACCENT);
            }
            _ => return,
        }
        s.rebuild();
    }
}

struct Painter {
    scene: Rc<RefCell<Scene>>,
}

impl DgPaint for Painter {
    fn paint(&self, g: &mut Gfx, f: &DgFrame) {
        let Ok(sc) = self.scene.try_borrow() else { return };
        let s = f.vp.scale() as f32;
        let hair = ((f.vp.dpi + 24) / 96).max(1);
        for (i, rt) in f.geo.routes.iter().enumerate() {
            if f.route_visible(rt, 2.0) {
                let dash = if sc.edges.get(i).is_some_and(|e| e.dashed) { DASH_DASH } else { DASH_SOLID };
                dg_stroke_edge(g, &f.vp, &rt.pts, 1.8, f.color(T_TEXT2), LCAP_FLAT, LCAP_ARROW_FILLED, dash);
            }
        }
        let card = f.color(T_CARD);
        let fill = color_mix(f.bg, card | 0xFF00_0000, ((card >> 24) * 256 / 255) as i32);
        for n in sc.nodes.iter().filter(|n| f.visible([n.at[0], n.at[1], NW, NH])) {
            let r = f.vp.rect_to_screen([n.at[0], n.at[1], NW, NH]);
            let (x, y) = ((r[0] + 0.5) as i32, (r[1] + 0.5) as i32);
            let (w, h) = (((r[0] + r[2] + 0.5) as i32 - x).max(2), ((r[1] + r[3] + 0.5) as i32 - y).max(2));
            let rad = (8.0 * s) as i32;
            let color = f.color(n.token) | 0xFF00_0000;
            let mut sh = g.shapes();
            sh.dc.set_color(fill);
            sh.fill_rrect(x, y, w, h, rad);
            sh.dc.set_color(color_mix(fill, color, 150));
            sh.stroke_rrect(x, y, w, h, rad, hair);
            // the tinted square of the icon (S::diagram draws that: the active style knows how)
            let q = (34.0 * s) as i32;
            let o = (h - q) / 2;
            sh.dc.set_color(color_mix(fill, color, 46));
            sh.fill_rrect(x + o, y + o, q, q, (6.0 * s) as i32);
            let tx = x + o + q + (10.0 * s) as i32;
            for (ts, text, tok, line) in [(TS_BODY_STRONG, n.label.as_str(), T_TEXT, 0.42), (TS_CAPTION, n.note, T_TEXT2, 0.76)] {
                let (font, size) = f.font(ts);
                if size >= 6 << 8 {
                    g.text.set_font(font, size);
                    g.dc.set_color(f.color(tok));
                    g.text.draw(g.dc, g.sf, tx, y + (h as f32 * line) as i32, text.as_bytes());
                }
            }
        }
    }
}
