// draw -- the plan as a render2d scene: the look of a town plan.  Ways are bands of their width in metres (render2d
// draws widths in drawing units) over their edges: all edges first, then all pavements, then all carriageways, so
// crossings come out clean without the derived street areas of GC3.  A river is the outline of its widths (a fill)
// with its centre line; areas are fills with an outline; points are small symbols in metres; names are text in
// metres.  The scene lives without a device (Scene::new_cpu): the editor hangs it on the view's device, the PNG export
// and the inspection sheets draw it through the CPU path (Scene::draw_cpu), the same bytes on every target.
//
// (GC3) The ways are drawn as lib/geom's street area (derive.rs: the pieces of the edges and the junctions with their
// rounded corners, kerbs along the street sides, a street's carriageway over its pavements), so crossings and the
// mouths onto squares join cleanly; where lib/geom refuses the plan, and for a way being dragged, as bands of their
// widths along the centre lines (the look of GC2).
//
// Every entity belongs to an item (owner, by the entity's slot); `sync` draws one item again after an edit, `build`
// the whole plan.  Kinds can be hidden (the editor's layers): their entities are not made.  The names are placed
// together after the shapes (labels.rs: by priority, clear of each other, of the points' symbols and of other ways),
// again after every change.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::plan;
use gpu::Result;
use render2d::{Camera, Cap, EntityId, HAlign, HatchLine, Join, Layer, LayerId, Scene, Shape, Style, StyleId, Text, TextStyle, TextStyleId, Unit, VAlign};

use crate::geo::*;
use crate::labels::{self, Obstacle, Place, Req};
use crate::model::*;

/// the font of names and of the pictures' captions
pub const FONT: &[u8] = include_bytes!("../../../styles/netlab/assets/Inter-Regular.ttf");

/// the paper outside the world, the land inside it
pub const OUTSIDE: u32 = 0xFFD5_D2CA;
pub const LAND: u32 = 0xFFF3_F0E6;

/// the scene's layers, lowest first
#[derive(Clone, Copy)]
pub struct Layers {
    pub world: LayerId,
    pub grid10: LayerId,
    pub grid100: LayerId,
    pub green: LayerId,
    pub water: LayerId,
    pub squares: LayerId,
    pub blocks: LayerId,
    pub lots: LayerId,
    pub specials: LayerId,
    pub edges: LayerId,
    pub pavements: LayerId,
    pub ways: LayerId,
    pub rails: LayerId,
    pub bridges: LayerId,
    pub walls: LayerId,
    pub tram: LayerId,
    pub points: LayerId,
    pub labels: LayerId,
    pub furniture: LayerId,
}

/// the drawing of a plan
pub struct Drawing {
    pub s: Scene,
    pub l: Layers,
    /// the item each entity draws (by slot; 0: none: the world, the grid, the furniture)
    owner: Vec<u32>,
    /// each item's entities
    ents: BTreeMap<u32, Vec<EntityId>>,
    styles: BTreeMap<u32, StyleId>,
    wstyles: BTreeMap<(u32, u32), StyleId>,
    text: TextStyleId,
    /// the text style as the scene has it (to measure names without a scene's entity)
    tstyle: TextStyle,
    /// the names each item asks for, the names' entities as placed, the boxes of names measured so far
    reqs: BTreeMap<u32, Vec<Req>>,
    label_ents: Vec<EntityId>,
    measured: BTreeMap<(String, u64), Option<[f64; 4]>>,
    /// (GC3) the street area is drawn (else the ways' bands), its entities
    street_mode: bool,
    street_ents: Vec<EntityId>,
    /// the street pieces of each way (picked and highlighted with it)
    street_of: BTreeMap<u32, Vec<EntityId>>,
    /// ways drawn as bands for the moment (dragged), drawn again from the street area by the next sync
    banded: Vec<u32>,
    /// (tests) the names as placed last and what they kept clear of
    pub placed: Vec<labels::Placed>,
    pub obs: Vec<Obstacle>,
    /// kinds not drawn (the editor's layers)
    pub hidden: Vec<Kind>,
    /// colours mixed towards white (the inspection sheet), 0 to 255
    pub dim: u32,
    world: Vec<EntityId>,
    furniture: Vec<EntityId>,
}

fn st(color: u32, width: f32, unit: Unit) -> Style {
    let mut s = Style::new(color);
    s.width = width;
    s.unit = unit;
    s.cap = Cap::Round;
    s.join = Join::Round;
    s
}

/// a colour mixed towards white by k of 255
fn whiter(c: u32, k: u32) -> u32 {
    let ch = |s: u32| {
        let v = (c >> s) & 255;
        (v + (255 - v) * k / 255) << s
    };
    (c & 0xFF00_0000) | ch(16) | ch(8) | ch(0)
}

/// the fill colour of an area or point by kind and sort
pub fn fill_color(k: Kind, sub: u8) -> u32 {
    match k {
        Kind::Green => [0xFFBC_D99E, 0xFFD3_E6B4, 0xFFB9_CDA8, 0xFFDA_EABE, 0xFFED_E3B4, 0xFF94_B983, 0xFFE4_D9C4][sub.min(6) as usize],
        Kind::Water | Kind::River => 0xFF9E_C8E8,
        Kind::Square => if sub == 1 { 0xFFEA_DCC2 } else { 0xFFE7_E0D2 },
        Kind::Block => 0x18806040,
        Kind::Parcel => [0xFFE9_CDAA, 0xFFF1_B98E, 0xFFCC_BBA0, 0xFFE8_9F7E, 0xFFE2_DAC6][sub.min(4) as usize],
        Kind::Special => 0xFFD6_9C96,
        _ => 0xFF80_8080,
    }
}

fn circle_pts(c: P, r: f64, n: usize) -> Vec<P> {
    (0..n).map(|k| {
        let (s, co) = render2d::math::sincos(k as f64 * core::f64::consts::TAU / n as f64);
        [c[0] + r * co, c[1] + r * s]
    }).collect()
}

impl Drawing {
    pub fn new() -> Result<Drawing> {
        let mut s = Scene::new_cpu();
        let mut order = 0;
        let mut layer = |s: &mut Scene| {
            order += 1;
            s.add_layer(&Layer::new(order))
        };
        let l = Layers {
            world: layer(&mut s)?,
            grid10: layer(&mut s)?,
            grid100: layer(&mut s)?,
            green: layer(&mut s)?,
            water: layer(&mut s)?,
            squares: layer(&mut s)?,
            blocks: layer(&mut s)?,
            lots: layer(&mut s)?,
            specials: layer(&mut s)?,
            edges: layer(&mut s)?,
            pavements: layer(&mut s)?,
            ways: layer(&mut s)?,
            rails: layer(&mut s)?,
            bridges: layer(&mut s)?,
            walls: layer(&mut s)?,
            tram: layer(&mut s)?,
            points: layer(&mut s)?,
            labels: layer(&mut s)?,
            furniture: layer(&mut s)?,
        };
        let font = s.add_font(FONT, 0)?;
        let tstyle = TextStyle::new(font);
        let text = s.add_text_style(&tstyle)?;
        Ok(Drawing { s, l, owner: Vec::new(), ents: BTreeMap::new(), styles: BTreeMap::new(), wstyles: BTreeMap::new(), text, tstyle, reqs: BTreeMap::new(),
                     label_ents: Vec::new(), measured: BTreeMap::new(), placed: Vec::new(), obs: Vec::new(), street_mode: false, street_ents: Vec::new(), street_of: BTreeMap::new(), banded: Vec::new(), hidden: Vec::new(), dim: 0, world: Vec::new(), furniture: Vec::new() })
    }

    /// a style, made once per key
    fn style(&mut self, key: u32, make: impl Fn() -> Style) -> Result<StyleId> {
        if let Some(&id) = self.styles.get(&key) {
            return Ok(id);
        }
        let mut s = make();
        if self.dim > 0 {
            s.color = whiter(s.color, self.dim);
        }
        let id = self.s.add_style(&s)?;
        self.styles.insert(key, id);
        Ok(id)
    }

    /// the item an entity draws (0: none)
    pub fn owner(&self, e: EntityId) -> u32 {
        self.owner.get(e.slot as usize).copied().unwrap_or(0)
    }

    /// an item's entities
    pub fn entities(&self, id: u32) -> Vec<EntityId> {
        let mut v = self.ents.get(&id).cloned().unwrap_or_default();
        if let Some(s) = self.street_of.get(&id) {
            v.extend_from_slice(s);
        }
        v
    }


    fn put(&mut self, id: u32, layer: LayerId, style: StyleId, shape: &Shape) -> Result<()> {
        let e = self.s.insert(layer, style, shape)?;
        let slot = e.slot as usize;
        if self.owner.len() <= slot {
            self.owner.resize(slot + 1, 0);
        }
        self.owner[slot] = id;
        self.ents.entry(id).or_default().push(e);
        Ok(())
    }

    /// the world: its land and frame, the grid of 10 m and 100 m
    pub fn world(&mut self, w: [f64; 4], grid: bool) -> Result<()> {
        for e in core::mem::take(&mut self.world) {
            let _ = self.s.remove(e);
        }
        let land = self.style(0xF000_0001, || Style::new(LAND))?;
        let frame = self.style(0xF000_0002, || st(0xFF60_5A50, 2.0, Unit::Px))?;
        let ring = [[w[0], w[1]], [w[2], w[1]], [w[2], w[3]], [w[0], w[3]]];
        let fill = [Shape::Polyline { points: &ring, closed: true }];
        let e = self.s.insert(self.l.world, land, &Shape::Fill { rings: &[&fill] })?;
        self.world.push(e);
        let e = self.s.insert(self.l.world, frame, &Shape::Polyline { points: &ring, closed: true })?;
        self.world.push(e);
        if grid {
            let fine = self.style(0xF000_0003, || Style::new(0xFFE4_DFD3))?;
            let coarse = self.style(0xF000_0004, || Style::new(0xFFCF_C8B8))?;
            let mut x = (w[0] / 10.0) as i64 * 10;
            while (x as f64) <= w[2] {
                let (layer, sty) = if x % 100 == 0 { (self.l.grid100, coarse) } else { (self.l.grid10, fine) };
                let e = self.s.insert(layer, sty, &Shape::Line { a: [x as f64, w[1]], b: [x as f64, w[3]] })?;
                self.world.push(e);
                x += 10;
            }
            let mut y = (w[1] / 10.0) as i64 * 10;
            while (y as f64) <= w[3] {
                let (layer, sty) = if y % 100 == 0 { (self.l.grid100, coarse) } else { (self.l.grid10, fine) };
                let e = self.s.insert(layer, sty, &Shape::Line { a: [w[0], y as f64], b: [w[2], y as f64] })?;
                self.world.push(e);
                y += 10;
            }
        }
        Ok(())
    }

    /// the grid as fine as the zoom allows: 10 m lines at least 12 px apart, 100 m lines at least 8 px; names only
    /// from 3 m per pixel in (further out they are short bars), and only while they are on (Ansicht › Namen)
    pub fn grid_for(&mut self, cam: &Camera, on: bool, names: bool) -> Result<()> {
        let mut n = self.s.layer(self.l.labels)?;
        let show = names && cam.scale <= 3.0;
        if n.visible != show {
            n.visible = show;
            self.s.set_layer(self.l.labels, &n)?;
        }
        let mut a = self.s.layer(self.l.grid10)?;
        a.visible = on && 10.0 / cam.scale >= 12.0;
        self.s.set_layer(self.l.grid10, &a)?;
        let mut b = self.s.layer(self.l.grid100)?;
        b.visible = on && 100.0 / cam.scale >= 8.0;
        self.s.set_layer(self.l.grid100, &b)
    }

    /// the whole plan anew; an item render2d refuses (an area without area, say) is left out and named in the result,
    /// the others are drawn
    pub fn build(&mut self, p: &Plan) -> Result<()> {
        let ids: Vec<u32> = self.ents.keys().copied().collect();
        for id in ids {
            self.unsync(id);
        }
        self.banded.clear();
        self.reqs.clear();
        let streets = self.streets(p);
        let mut first = streets;
        for it in &p.items {
            if let Err(e) = self.item(it) {
                self.unsync(it.id);
                if first.is_ok() {
                    first = Err(e);
                }
            }
        }
        let names = self.place_labels(p);
        if first.is_ok() { names } else { first }
    }

    fn unsync(&mut self, id: u32) {
        self.reqs.remove(&id);
        if let Some(es) = self.ents.remove(&id) {
            for e in es {
                if let Some(o) = self.owner.get_mut(e.slot as usize) {
                    *o = 0;
                }
                let _ = self.s.remove(e);
            }
        }
    }

    /// one item anew (after an edit; gone from the plan: removed)
    pub fn sync(&mut self, p: &Plan, id: u32) -> Result<()> {
        // a way or a square (or a thing that is gone: it may have been one) changes the street area of its neighbours
        let streety = p.get(id).is_none_or(|i| i.kind.is_way() || i.kind == Kind::Square);
        if streety || !self.banded.is_empty() {
            let mode = self.street_mode;
            let _ = self.streets(p);
            if self.street_mode != mode {
                return self.build(p);
            }
            for w in core::mem::take(&mut self.banded) {
                self.unsync(w);
                if let Some(it) = p.get(w) {
                    let _ = self.item(it);
                }
            }
        }
        self.unsync(id);
        let r = match p.get(id) {
            Some(it) => {
                let r = self.item(it);
                if r.is_err() {
                    self.unsync(id);
                }
                r
            }
            None => Ok(()),
        };
        let names = self.place_labels(p);
        if r.is_ok() { names } else { r }
    }

    /// one item anew while it is dragged: a way as its bands, the street area as it was (no new street area per frame)
    pub fn sync_fast(&mut self, p: &Plan, id: u32) -> Result<()> {
        let way = p.get(id).is_some_and(|i| i.kind.is_way());
        if !way {
            return self.sync(p, id);
        }
        self.unsync(id);
        if !self.banded.contains(&id) {
            self.banded.push(id);
        }
        let mode = core::mem::replace(&mut self.street_mode, false);
        let r = match p.get(id) {
            Some(it) => self.item(it),
            None => Ok(()),
        };
        self.street_mode = mode;
        r
    }

    /// (GC3) the street area anew: the pieces of lib/geom's street area, filled by the kind of their way (junctions a
    /// shade darker), kerbs along their street sides; false: lib/geom refused the plan (the ways are drawn as bands)
    fn streets(&mut self, p: &Plan) -> Result<()> {
        for e in core::mem::take(&mut self.street_ents) {
            if let Some(o) = self.owner.get_mut(e.slot as usize) {
                *o = 0;
            }
            let _ = self.s.remove(e);
        }
        self.street_of.clear();
        let Some(g) = crate::derive::geometry(p) else {
            self.street_mode = false;
            return Ok(());
        };
        self.street_mode = true;
        let kerb = self.style(0xF200_0001, || {
            let mut s = st(0xFF8C_8274, 1.0, Unit::Px);
            s.cap = Cap::Butt;
            s
        })?;
        for pc in &g.streets.pieces {
            // (a square's edge is a line of the network: the square draws itself)
            if let plan::Owner::Edge(e) = pc.owner {
                if g.net.edges.get(e as usize).is_some_and(|ed| g.line_square[ed.line as usize]) {
                    continue;
                }
            }
            let id = g.piece_item(pc.owner);
            let Some(it) = p.get(id) else { continue };
            if self.hidden.contains(&it.kind) {
                continue;
            }
            let junction = matches!(pc.owner, plan::Owner::Node(_));
            let base = match it.kind {
                Kind::Street if it.sidewalk > 0.0 => 0xFFDD_D6C9,
                Kind::Street if it.surface == 3 => 0xFFF6_ECD3,
                Kind::Street => 0xFFFB_F9F4,
                Kind::Lane => 0xFFF4_EFE4,
                _ => 0xFFE9_DCBE,
            };
            let color = if junction { darker(base) } else { base };
            let sty = self.style(0xF300_0000 | (color & 0x00FF_FFFF), || Style::new(color))?;
            let rings: Vec<Vec<Shape>> = pc.contours.iter().map(|c| vec![Shape::Polyline { points: c, closed: true }]).collect();
            let refs: Vec<&[Shape]> = rings.iter().map(|r| r.as_slice()).collect();
            if let Ok(e) = self.s.insert(self.l.pavements, sty, &Shape::Fill { rings: &refs }) {
                self.street_ents.push(e);
                // (a click on the street area picks its way)
                let slot = e.slot as usize;
                if self.owner.len() <= slot {
                    self.owner.resize(slot + 1, 0);
                }
                self.owner[slot] = id;
                self.street_of.entry(id).or_default().push(e);
            }
            // kerbs: the runs of a contour along street sides, ends and corners (not the seams between pieces)
            for (c, fac) in pc.contours.iter().zip(&pc.facing) {
                let n = c.len();
                if n < 2 || fac.len() != n {
                    continue;
                }
                let Some(start) = (0..n).find(|&i| !fac[i].is_front()) else {
                    if let Ok(e) = self.s.insert(self.l.pavements, kerb, &Shape::Polyline { points: c, closed: true }) {
                        self.street_ents.push(e);
                    }
                    continue;
                };
                let mut run: Vec<P> = Vec::new();
                for k in 1..=n {
                    let i = (start + k) % n;
                    if fac[i].is_front() {
                        if run.is_empty() {
                            run.push(c[i]);
                        }
                        run.push(c[(i + 1) % n]);
                    } else {
                        if run.len() >= 2 {
                            if let Ok(e) = self.s.insert(self.l.pavements, kerb, &Shape::Polyline { points: &run, closed: false }) {
                                self.street_ents.push(e);
                            }
                        }
                        run.clear();
                    }
                }
            }
        }
        Ok(())
    }

    /// a name an item asks for (placed with the others by place_labels)
    fn req(&mut self, owner: u32, prio: u8, text: &str, height: f64, color: u32, place: Place) {
        if text.is_empty() {
            return;
        }
        self.reqs.entry(owner).or_default().push(Req { owner, prio, text: String::from(text), height, color, place });
    }

    /// a name's box around its anchor (centred, unturned), measured once per text and height
    fn measure(&mut self, text: &str, h: f64) -> Option<[f64; 4]> {
        let key = (String::from(text), h.to_bits());
        if let Some(b) = self.measured.get(&key) {
            return *b;
        }
        let mut t = Text::new(text, TextStyleId(0), [0.0, 0.0]);
        t.height = Some(h);
        t.halign = HAlign::Center;
        t.valign = VAlign::Middle;
        let styles = [self.tstyle];
        let b = render2d::layout_text(self.s.fonts(), &styles, &t).ok().map(|l| l.bounds());
        self.measured.insert(key, b);
        b
    }

    /// what names keep clear of: the symbols of the points, the bands of ways, rails, rivers and the tram (of the kinds
    /// shown)
    fn obstacles(&self, p: &Plan) -> Vec<Obstacle> {
        let mut o = Vec::new();
        for it in &p.items {
            if self.hidden.contains(&it.kind) {
                continue;
            }
            let band = |o: &mut Vec<Obstacle>, hw: f64, tram: bool| {
                for w in it.pts.windows(2) {
                    o.push(Obstacle::Band(w[0], w[1], hw, it.id, tram));
                }
            };
            match it.kind {
                Kind::Point => {
                    const R: [f64; 10] = [3.2, 1.8, 3.3, 1.1, 1.1, 1.0, 0.8, 2.6, 2.3, 6.1];
                    o.push(Obstacle::Disc(it.pts[0], R[(it.sub as usize).min(9)], it.id));
                }
                Kind::Street | Kind::Lane | Kind::Path | Kind::Railway => band(&mut o, 0.5 * it.band_width(), false),
                Kind::River => {
                    let w = it.widths.iter().copied().fold(0.0, f64::max);
                    band(&mut o, 0.5 * w, false)
                }
                Kind::Tram => band(&mut o, 1.2, true),
                Kind::Parcel | Kind::Special | Kind::Square | Kind::Water => o.push(Obstacle::Area(it.pts.clone(), it.id)),
                _ => {}
            }
        }
        o
    }

    /// every name anew: placed by labels::place, drawn as text in metres on the names' layer
    fn place_labels(&mut self, p: &Plan) -> Result<()> {
        for e in core::mem::take(&mut self.label_ents) {
            let _ = self.s.remove(e);
        }
        let reqs: Vec<Req> = self.reqs.values().flatten().cloned().collect();
        let obs = self.obstacles(p);
        let placed = labels::place(&reqs, &obs, &mut |t, h| self.measure(t, h));
        self.placed = placed.clone();
        self.obs = obs;
        for pl in placed {
            let key = 0xE000_0000 | (pl.color & 0x00FF_FFFF);
            let color = pl.color;
            let sty = self.style(key, || Style::new(color))?;
            let mut t = Text::new(&pl.text, self.text, pl.at);
            t.height = Some(pl.height);
            t.rotation = pl.rotation;
            t.halign = HAlign::Center;
            t.valign = VAlign::Middle;
            let e = self.s.insert(self.l.labels, sty, &Shape::Text(t))?;
            self.label_ents.push(e);
        }
        Ok(())
    }

    fn item(&mut self, it: &Item) -> Result<()> {
        if self.hidden.contains(&it.kind) {
            return Ok(());
        }
        let id = it.id;
        let key = ((it.kind as u32) << 16) | ((it.sub as u32) << 8);
        let l = self.l;
        match it.kind {
            Kind::Street | Kind::Lane | Kind::Path if self.street_mode => {
                // (GC3) the street area draws the way; over it a street's carriageway and the centre line (what the
                // snaps find)
                if it.kind == Kind::Street && it.sidewalk > 0.0 {
                    let top_c = if it.surface == 3 { 0xFFF6_ECD3 } else { 0xFFFB_F9F4 };
                    let top = self.width_style(top_c, it.width as f32)?;
                    let top = self.butt(top)?;
                    self.put(id, l.ways, top, &Shape::Polyline { points: &it.pts, closed: false })?;
                }
                let axis = self.style(0xF200_0002, || {
                    let mut s = st(0x50806A50, 0.0, Unit::Px);
                    s.cap = Cap::Butt;
                    s
                })?;
                self.put(id, l.ways, axis, &Shape::Polyline { points: &it.pts, closed: false })?;
                let h = match it.kind {
                    Kind::Street => (0.45 * it.width).clamp(2.5, 6.0),
                    Kind::Lane => (0.55 * it.width).clamp(1.5, 3.0),
                    _ => (0.6 * it.width).clamp(1.2, 2.5),
                };
                self.req(id, 2, &it.name, h, 0xFF40_3A30, Place::Along(it.pts.clone()));
            }
            Kind::Street | Kind::Lane | Kind::Path => {
                let full = it.band_width() as f32;
                let (edge_c, top_c) = match it.kind {
                    Kind::Street => (0xFF8C_8274, if it.surface == 3 { 0xFFF6_ECD3 } else { 0xFFFB_F9F4 }),
                    Kind::Lane => (0xFF8C_8274, 0xFFF4_EFE4),
                    _ => (0xFFB8_A47E, 0xFFE9_DCBE),
                };
                let edge = self.width_style(edge_c, full + 0.6)?;
                self.put(id, l.edges, edge, &Shape::Polyline { points: &it.pts, closed: false })?;
                if it.kind == Kind::Street && it.sidewalk > 0.0 {
                    let pave = self.width_style(0xFFDD_D6C9, full)?;
                    self.put(id, l.pavements, pave, &Shape::Polyline { points: &it.pts, closed: false })?;
                }
                let top = self.width_style(top_c, it.width as f32)?;
                self.put(id, l.ways, top, &Shape::Polyline { points: &it.pts, closed: false })?;
                let h = match it.kind {
                    Kind::Street => (0.45 * it.width).clamp(2.5, 6.0),
                    Kind::Lane => (0.55 * it.width).clamp(1.5, 3.0),
                    _ => (0.6 * it.width).clamp(1.2, 2.5),
                };
                self.req(id, 2, &it.name, h, 0xFF40_3A30, Place::Along(it.pts.clone()));
            }
            Kind::Tram => {
                let line = self.style(key | 1, || st(0xFFB0_2828, 2.0, Unit::Px).dashed(&[6.0, 3.0], Unit::Px, 0.0))?;
                self.put(id, l.tram, line, &Shape::Polyline { points: &it.pts, closed: false })?;
            }
            Kind::Railway => {
                let bed = self.width_style(0xFFC9_C4BA, it.width as f32)?;
                self.put(id, l.rails, bed, &Shape::Polyline { points: &it.pts, closed: false })?;
                let black = self.style(key | 2, || st(0xFF30_3030, 2.5, Unit::Px))?;
                self.put(id, l.rails, black, &Shape::Polyline { points: &it.pts, closed: false })?;
                let white = self.style(key | 3, || {
                    let mut s = st(0xFFFF_FFFF, 1.5, Unit::Px).dashed(&[8.0, 8.0], Unit::Drawing, 0.0);
                    s.cap = Cap::Butt;
                    s
                })?;
                self.put(id, l.rails, white, &Shape::Polyline { points: &it.pts, closed: false })?;
                self.req(id, 2, &it.name, 4.0, 0xFF30_3030, Place::Along(it.pts.clone()));
            }
            Kind::River => {
                let ring = band_outline(&it.pts, &it.widths);
                let fill = self.style(key | 1, || Style::new(fill_color(Kind::River, 0)))?;
                let shapes = [Shape::Polyline { points: &ring, closed: true }];
                self.put(id, l.water, fill, &Shape::Fill { rings: &[&shapes] })?;
                let bank = self.style(key | 2, || st(0xFF5E_8FBF, 1.0, Unit::Px))?;
                self.put(id, l.water, bank, &Shape::Polyline { points: &ring, closed: true })?;
                let flow = self.style(key | 3, || st(0xFF6E_A0CC, 1.0, Unit::Px).dashed(&[10.0, 6.0], Unit::Px, 0.0))?;
                self.put(id, l.water, flow, &Shape::Polyline { points: &it.pts, closed: false })?;
                let h = (0.3 * it.width_at(0)).clamp(4.0, 14.0);
                self.req(id, 2, &it.name, h, 0xFF2E_5E90, Place::Along(it.pts.clone()));
            }
            Kind::Water | Kind::Square | Kind::Block | Kind::Parcel | Kind::Special | Kind::Green => self.area(it)?,
            Kind::Wall => {
                let (c, w, unit) = match it.sub {
                    0 => (0xFF5C_5046, 1.6, Unit::Drawing),
                    1 | 2 => (0xFF6E_6258, 0.6, Unit::Drawing),
                    3 => (0xFF6E_6258, 1.5, Unit::Px),
                    _ => (0xFF4E_7E3E, 1.2, Unit::Drawing),
                };
                let sty = self.style(key | 1, || {
                    let mut s = st(c, w, unit);
                    if it.sub == 3 {
                        s = s.dashed(&[5.0, 3.0], Unit::Px, 0.0);
                    }
                    s.cap = Cap::Butt;
                    s.join = Join::Miter;
                    s
                })?;
                self.put(id, l.walls, sty, &Shape::Polyline { points: &it.pts, closed: it.closed })?;
            }
            Kind::Point => self.point(it)?,
            Kind::Bridge => {
                let (a, b) = (it.pts[0], it.pts[1]);
                let deck_c = [0xFFD4_CFC6, 0xFFBE_9A6E, 0xFF94_A2AE][it.sub.min(2) as usize];
                let edge = self.width_style(0xFF4A_4642, it.width as f32 + 1.4)?;
                let deck = self.width_style(deck_c, it.width as f32)?;
                let pts = [a, b];
                // butt ends: a bridge ends where its banks are
                let edge = self.butt(edge)?;
                let deck = self.butt(deck)?;
                self.put(id, l.bridges, edge, &Shape::Polyline { points: &pts, closed: false })?;
                self.put(id, l.bridges, deck, &Shape::Polyline { points: &pts, closed: false })?;
            }
        }
        Ok(())
    }

    /// a round-capped band of a colour and width in metres (one style per colour and centimetre of width)
    fn width_style(&mut self, color: u32, w: f32) -> Result<StyleId> {
        let key = (color, (w * 100.0 + 0.5) as u32);
        if let Some(&id) = self.wstyles.get(&key) {
            return Ok(id);
        }
        let c = if self.dim > 0 { whiter(color, self.dim) } else { color };
        let id = self.s.add_style(&st(c, w, Unit::Drawing))?;
        self.wstyles.insert(key, id);
        Ok(id)
    }

    /// the same style with butt caps and miter joins
    fn butt(&mut self, id: StyleId) -> Result<StyleId> {
        let key = 0x4000_0000 ^ id.0;
        if let Some(&b) = self.styles.get(&key) {
            return Ok(b);
        }
        let Some(mut s) = self.s.style(id) else { return Ok(id) };
        s.cap = Cap::Butt;
        s.join = Join::Miter;
        let b = self.s.add_style(&s)?;
        self.styles.insert(key, b);
        Ok(b)
    }

    fn area(&mut self, it: &Item) -> Result<()> {
        let id = it.id;
        let key = ((it.kind as u32) << 16) | ((it.sub as u32) << 8);
        let l = self.l;
        let layer = match it.kind {
            Kind::Green => l.green,
            Kind::Water => l.water,
            Kind::Square => l.squares,
            Kind::Block => l.blocks,
            Kind::Special => l.specials,
            _ => l.lots,
        };
        let shapes = [Shape::Polyline { points: &it.pts, closed: true }];
        let fill = self.style(key | 1, || Style::new(fill_color(it.kind, it.sub)))?;
        self.put(id, layer, fill, &Shape::Fill { rings: &[&shapes] })?;
        // hatches: fields in rows, forests and specials crossed
        let hatch = match (it.kind, it.sub) {
            (Kind::Green, 4) => Some((0xFFC8_B47A, [HatchLine::new(0.0, 6.0), HatchLine::new(0.0, 6.0)], 1u32)),
            (Kind::Green, 5) => Some((0xFF6E_9660, [HatchLine::new(0.785, 9.0), HatchLine::new(-0.785, 9.0)], 2)),
            (Kind::Green, 2) => Some((0xFF8C_A080, [HatchLine::new(0.0, 7.0), HatchLine::new(1.5708, 7.0)], 2)),
            (Kind::Special, _) => Some((0xFF9C_4040, [HatchLine::new(0.785, 2.5), HatchLine::new(0.785, 2.5)], 1)),
            _ => None,
        };
        if let Some((c, lines, n)) = hatch {
            let h = self.style(key | 2, || Style::new(c).hatched(&lines[..n as usize], 1.0))?;
            self.put(id, layer, h, &Shape::Fill { rings: &[&shapes] })?;
        }
        let (oc, ow, dashed) = match it.kind {
            Kind::Green => (0xFF8E_A878, 1.0, false),
            Kind::Water => (0xFF5E_8FBF, 1.0, false),
            Kind::Square => (0xFFA8_9C86, 1.0, false),
            Kind::Block => (if it.derived { 0xFF70_8CB0 } else { 0xFF8A_7A64 }, 1.5, true),
            Kind::Special => (0xFF6E_2424, 2.0, false),
            _ => (0xFF6B_5A48, 1.0, false),
        };
        let out = self.style(key | 3 | if it.derived { 0x80 } else { 0 }, || {
            let mut s = st(oc, ow, Unit::Px);
            s.cap = Cap::Butt;
            s.join = Join::Miter;
            if dashed {
                s = s.dashed(if it.derived { &[2.0, 4.0] } else { &[8.0, 4.0] }, Unit::Px, 0.0);
            }
            s
        })?;
        self.put(id, layer, out, &Shape::Polyline { points: &it.pts, closed: true })?;
        // names: squares, specials, greens, waters; size after the area
        // (greens and waters only when large: a small one's name would lie over what it surrounds)
        let big = area(&it.pts) >= 15_000.0;
        let named = matches!(it.kind, Kind::Square | Kind::Special) || matches!(it.kind, Kind::Green | Kind::Water) && big || it.kind == Kind::Parcel && it.sub != 0;
        if named && !it.name.is_empty() {
            let a = area(&it.pts);
            let h = match it.kind {
                Kind::Parcel => 1.6,
                Kind::Green | Kind::Water => (sqrt(a) / 14.0).clamp(3.0, 18.0),
                _ => (sqrt(a) / 9.0).clamp(2.0, 6.0),
            };
            let c = match it.kind {
                Kind::Special => 0xFF5A_1818,
                Kind::Water => 0xFF2E_5E90,
                Kind::Green => 0xFF3E_5A30,
                _ => 0xFF40_3A30,
            };
            let prio = match it.kind {
                Kind::Square | Kind::Special => 1,
                Kind::Parcel => 3,
                _ => 4,
            };
            self.req(id, prio, &it.name, h, c, Place::Area(it.pts.clone()));
        }
        Ok(())
    }

    fn point(&mut self, it: &Item) -> Result<()> {
        let id = it.id;
        let key = ((it.kind as u32) << 16) | ((it.sub as u32) << 8);
        let l = self.l;
        let c = it.pts[0];
        let disc = |me: &mut Drawing, k: u32, r: f64, color: u32| -> Result<()> {
            let ring = circle_pts(c, r, 20);
            let sty = me.style(key | k, || Style::new(color))?;
            let shapes = [Shape::Polyline { points: &ring, closed: true }];
            me.put(id, l.points, sty, &Shape::Fill { rings: &[&shapes] })
        };
        let ring_of = |me: &mut Drawing, k: u32, r: f64, color: u32, w: f32| -> Result<()> {
            let sty = me.style(key | k, || st(color, w, Unit::Px))?;
            me.put(id, l.points, sty, &Shape::Circle { center: c, radius: r })
        };
        match it.sub {
            0 => {
                disc(self, 1, 3.0, 0xFF7E_B4E0)?;
                ring_of(self, 2, 3.0, 0xFF3E_5E80, 1.5)?;
                disc(self, 3, 0.8, 0xFF5E_7EA0)?;
            }
            1 => {
                let sq = [[c[0] - 1.5, c[1] - 1.5], [c[0] + 1.5, c[1] - 1.5], [c[0] + 1.5, c[1] + 1.5], [c[0] - 1.5, c[1] + 1.5]];
                let sty = self.style(key | 1, || Style::new(0xFF5A_5048))?;
                let shapes = [Shape::Polyline { points: &sq, closed: true }];
                self.put(id, l.points, sty, &Shape::Fill { rings: &[&shapes] })?;
            }
            POINT_TREE => {
                disc(self, 1, 3.2, 0xC05E_9A4E)?;
                ring_of(self, 2, 3.2, 0xFF3E_6E34, 1.0)?;
            }
            3 | 4 => {
                disc(self, 1, 0.6, if it.sub == 3 { 0xFF40_3830 } else { 0xFF30_3050 })?;
                ring_of(self, 2, 1.0, if it.sub == 3 { 0xFFE0_A030 } else { 0xFF7090_E0 }, 1.0)?;
            }
            5 => {
                let d = angle_dir(it.angle + 90.0);
                let pts = [sub(c, mul(d, 0.9)), add(c, mul(d, 0.9))];
                let sty = self.style(key | 1, || {
                    let mut s = st(0xFF7A_5A3A, 0.5, Unit::Drawing);
                    s.cap = Cap::Butt;
                    s
                })?;
                self.put(id, l.points, sty, &Shape::Polyline { points: &pts, closed: false })?;
            }
            6 => {
                disc(self, 1, 0.7, 0xFFE0_8030)?;
                ring_of(self, 2, 0.7, 0xFF60_3010, 1.0)?;
            }
            7 => {
                let d = angle_dir(it.angle + 90.0);
                let pts = [sub(c, mul(d, 2.5)), add(c, mul(d, 2.5))];
                let sty = self.style(key | 1, || {
                    let mut s = st(0xFF5C_5046, 1.4, Unit::Drawing);
                    s.cap = Cap::Butt;
                    s
                })?;
                self.put(id, l.points, sty, &Shape::Polyline { points: &pts, closed: false })?;
            }
            POINT_STOP => {
                disc(self, 1, 2.2, 0xFFFF_FFFF)?;
                ring_of(self, 2, 2.2, 0xFFB0_2828, 2.0)?;
                disc(self, 3, 1.0, 0xFFB0_2828)?;
                self.req(id, 3, &it.name, 2.5, 0xFFB0_2828, Place::Around(c, 2.2));
            }
            POINT_MARKER => {
                // (S17) a marker: a violet diamond with a white middle and a tick in its direction, its name beside it
                let d = angle_dir(it.angle);
                let n = [d[1], -d[0]];
                let dia = [add(c, mul(d, 2.2)), add(c, mul(n, 2.2)), sub(c, mul(d, 2.2)), sub(c, mul(n, 2.2))];
                let sty = self.style(key | 1, || Style::new(0xFF7A_3FA8))?;
                let shapes = [Shape::Polyline { points: &dia, closed: true }];
                self.put(id, l.points, sty, &Shape::Fill { rings: &[&shapes] })?;
                disc(self, 2, 0.7, 0xFFFF_FFFF)?;
                let tick = [add(c, mul(d, 2.2)), add(c, mul(d, 4.6))];
                let sty = self.style(key | 3, || {
                    let mut s = st(0xFF7A_3FA8, 0.6, Unit::Drawing);
                    s.cap = Cap::Butt;
                    s
                })?;
                self.put(id, l.points, sty, &Shape::Polyline { points: &tick, closed: false })?;
                self.req(id, 3, &it.name, 2.2, 0xFF5A_2A80, Place::Around(c, 2.4));
            }
            _ => {
                // the start: an arrow in its direction
                let d = angle_dir(it.angle);
                let n = [d[1], -d[0]];
                let tri = [add(c, mul(d, 5.0)), add(sub(c, mul(d, 3.0)), mul(n, 3.0)), sub(sub(c, mul(d, 1.5)), [0.0, 0.0]), sub(sub(c, mul(d, 3.0)), mul(n, 3.0))];
                let sty = self.style(key | 1, || Style::new(0xFFD0_2020))?;
                let shapes = [Shape::Polyline { points: &tri, closed: true }];
                self.put(id, l.points, sty, &Shape::Fill { rings: &[&shapes] })?;
                ring_of(self, 2, 6.0, 0xFFD0_2020, 2.0)?;
            }
        }
        if matches!(it.sub, 0 | 1 | 7) {
            let r = [3.0, 1.6, 0.0, 0.0, 0.0, 0.0, 0.0, 2.5][it.sub as usize];
            self.req(id, 3, &it.name, 2.0, 0xFF40_3A30, Place::Around(c, r));
        }
        Ok(())
    }

    /// the scale bar, the north arrow and a title in the corner of a view (px of the view, through the camera): the
    /// bar a round length of about a fifth of the width
    pub fn furniture(&mut self, cam: &Camera, size: (u32, u32), title: &str) -> Result<()> {
        for e in core::mem::take(&mut self.furniture) {
            let _ = self.s.remove(e);
        }
        if size.0 < 40 || size.1 < 40 {
            return Ok(());
        }
        let m = cam.scale;
        let to = |x: f64, y: f64| cam.to_drawing([x, y], size);
        // the bar: 1, 2 or 5 times a power of ten
        let want = 0.2 * size.0 as f64 * m;
        let mut len = 1.0;
        while len * 10.0 <= want {
            len *= 10.0;
        }
        let len = if 5.0 * len <= want { 5.0 * len } else if 2.0 * len <= want { 2.0 * len } else { len };
        let px = len / m;
        let (x0, y0) = (16.0, size.1 as f64 - 18.0);
        let black = self.style(0xF100_0001, || Style::new(0xFF20_2020))?;
        let white = self.style(0xF100_0002, || Style::new(0xFFFF_FFFF))?;
        let panel = self.style(0xF100_0003, || Style::new(0xD0FF_FFFF))?;
        let add_fill = |me: &mut Drawing, sty: StyleId, pts: &[P]| -> Result<()> {
            let shapes = [Shape::Polyline { points: pts, closed: true }];
            let e = me.s.insert(me.l.furniture, sty, &Shape::Fill { rings: &[&shapes] })?;
            me.furniture.push(e);
            Ok(())
        };
        let rect = |a: f64, b: f64, c: f64, d: f64| vec![to(a, b), to(c, b), to(c, d), to(a, d)];
        add_fill(self, panel, &rect(x0 - 8.0, y0 - 34.0, x0 + px + 52.0, y0 + 10.0))?;
        add_fill(self, black, &rect(x0, y0 - 6.0, x0 + px, y0))?;
        add_fill(self, white, &rect(x0 + 0.5 * px, y0 - 5.0, x0 + px - 1.0, y0 - 1.0))?;
        add_fill(self, white, &rect(x0 + 1.0, y0 - 5.0, x0 + 0.25 * px, y0 - 1.0))?;
        // the text: in metres of the drawing, so its height is px times the scale
        let put_text = |me: &mut Drawing, s: &str, at: P, h_px: f64, ha: HAlign| -> Result<()> {
            let mut t = Text::new(s, me.text, at);
            t.height = Some(h_px * m);
            t.halign = ha;
            t.valign = VAlign::Bottom;
            let e = me.s.insert(me.l.furniture, black, &Shape::Text(t))?;
            me.furniture.push(e);
            Ok(())
        };
        let lab = if len >= 1000.0 { alloc::format!("{} km", len / 1000.0) } else { alloc::format!("{} m", len) };
        put_text(self, &lab, to(x0 + px + 6.0, y0), 11.0, HAlign::Left)?;
        put_text(self, "0", to(x0, y0 - 10.0), 9.0, HAlign::Center)?;
        // the north arrow, top right
        let (nx, ny) = (size.0 as f64 - 30.0, 50.0);
        add_fill(self, panel, &rect(nx - 20.0, ny - 38.0, nx + 20.0, ny + 22.0))?;
        add_fill(self, black, &[to(nx, ny - 26.0), to(nx + 9.0, ny + 12.0), to(nx, ny + 4.0)])?;
        add_fill(self, white, &[to(nx, ny - 22.0), to(nx, ny + 4.0), to(nx - 8.0, ny + 10.0)])?;
        let outline = self.style(0xF100_0004, || st(0xFF20_2020, 1.0, Unit::Px))?;
        let e = self.s.insert(self.l.furniture, outline, &Shape::Polyline { points: &[to(nx, ny - 26.0), to(nx + 9.0, ny + 12.0), to(nx, ny + 4.0), to(nx - 9.0, ny + 12.0)], closed: true })?;
        self.furniture.push(e);
        put_text(self, "N", to(nx, ny - 27.0), 11.0, HAlign::Center)?;
        if !title.is_empty() {
            let w = (title.chars().count() as f64 * 8.0 + 24.0).min(size.0 as f64 - 120.0);
            add_fill(self, panel, &rect(8.0, 8.0, 8.0 + w, 34.0))?;
            put_text(self, title, to(18.0, 28.0), 14.0, HAlign::Left)?;
        }
        Ok(())
    }

}

/// a colour a shade darker (the junctions' paving)
fn darker(c: u32) -> u32 {
    let ch = |s: u32| (((c >> s) & 255) * 15 / 16) << s;
    (c & 0xFF00_0000) | ch(16) | ch(8) | ch(0)
}

/// the unit vector of a compass bearing (degrees clockwise from north)
pub fn angle_dir(deg: f64) -> P {
    let (s, c) = geom::math::sin_cos_deg(90.0 - deg);
    [c, s]
}

/// a camera that shows a box in a size with a margin
pub fn fit(b: [f64; 4], size: (u32, u32), margin: f64) -> Camera {
    let (w, h) = ((b[2] - b[0]).max(1e-6), (b[3] - b[1]).max(1e-6));
    let scale = (w / size.0.max(1) as f64).max(h / size.1.max(1) as f64) * (1.0 + 2.0 * margin);
    Camera::new([0.5 * (b[0] + b[2]), 0.5 * (b[1] + b[3])], scale)
}

/// a scene drawn on the CPU into rows of B, G, R, A (w x h) over the outside's colour
pub fn image(s: &mut Scene, cam: &Camera, w: u32, h: u32) -> Vec<u8> {
    let _ = s.set_camera(cam);
    let mut sf = gfx::Surface::new(w as i32, h as i32, gfx::FMT_XRGB);
    let mut dc = gfx::Dc::new(w as i32, h as i32);
    dc.begin(&sf);
    dc.clear(&mut sf, OUTSIDE);
    s.draw_cpu(&mut dc, &mut sf, [0, 0, w as i32, h as i32]);
    dc.end();
    let mut v = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        for p in sf.px[y * sf.stride as usize..][..w as usize * 4].chunks_exact(4) {
            v.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
    v
}

/// a PNG of rows of B, G, R, A
pub fn png(img: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut sf = gfx::Surface::new(w as i32, h as i32, gfx::FMT_XRGB);
    for y in 0..h as usize {
        let row = &mut sf.px[y * sf.stride as usize..][..w as usize * 4];
        row.copy_from_slice(&img[y * w as usize * 4..][..w as usize * 4]);
    }
    img_png::enc::encode_default(&sf)
}

/// the FNV-1a of bytes
pub fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// a plan's picture: the world's land, the plan, the scale bar and north arrow, a title
pub fn picture(p: &Plan, cam: &Camera, w: u32, h: u32, title: &str) -> Result<Vec<u8>> {
    let mut d = Drawing::new()?;
    d.world(p.world, false)?;
    d.build(p)?;
    d.furniture(cam, (w, h), title)?;
    Ok(image(&mut d.s, cam, w, h))
}
