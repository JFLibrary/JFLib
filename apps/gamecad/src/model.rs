// model -- the document of GameCAD (docs/GAMECAD.md, "Was man zeichnet"): a plan of game 2's town and its
// landscape in metres.  x points east, y north; the world is a square (3072 m by default, centred on the origin).
// Game 2 maps a plan point (x, y) to its ground (x, z) with z = -y (its z points south: the test landscape's valley
// falls towards +z, and a yaw of 0 looks along -z, to the north); heights come later (GC5).
//
// Every object is an Item: a kind (street, lane, parcel, ...), a sort within the kind (the class of a street, the
// use of a parcel, ...), a name, its points and the properties its kind has.  Ids are given once and never again
// (Plan::next), so references (a bridge's way and water, a tram stop's line) and the export's ids stay stable.  The
// items stay sorted by (kind, id): the file and the export list them in that order.  Coordinates and widths are
// kept to the centimetre (q): the same plan is the same bytes.
//
// GC3 (derived geometry, lib/geom) is not here: blocks and parcels are areas the user draws; `derived` marks those
// GC3 will make (it may replace them, never the hand-drawn ones).  GC5 (terrain) will add kinds of its own (height
// points, contour lines) and the file's version 2.

use alloc::string::String;
use alloc::vec::Vec;

/// the kinds of objects, in the order of the file and the export
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Street,
    Lane,
    Path,
    Tram,
    Railway,
    River,
    Water,
    Square,
    Block,
    Parcel,
    Special,
    Green,
    Wall,
    Point,
    Bridge,
}

pub const KINDS: [Kind; 15] = [Kind::Street, Kind::Lane, Kind::Path, Kind::Tram, Kind::Railway, Kind::River, Kind::Water, Kind::Square, Kind::Block,
                               Kind::Parcel, Kind::Special, Kind::Green, Kind::Wall, Kind::Point, Kind::Bridge];

/// the form of a kind: a centre line, an area (a closed ring) or a single point
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Line,
    Area,
    Spot,
}

/// a sort within a kind: its token in the file and the export, its German label (the UI translates it)
#[derive(Clone, Copy, Debug)]
pub struct Sub {
    pub token: &'static str,
    pub label: &'static str,
}

const fn s(token: &'static str, label: &'static str) -> Sub {
    Sub { token, label }
}

// i18n: label
pub const STREET_CLASS: [Sub; 3] = [s("main", "Hauptstraße"), s("side", "Nebenstraße"), s("country", "Landstraße")];
// i18n: label
pub const PATH_KIND: [Sub; 5] = [s("footpath", "Fußweg"), s("park", "Parkweg"), s("field", "Feldweg"), s("bank", "Uferweg"), s("forest", "Waldweg")];
// i18n: label
pub const RIVER_KIND: [Sub; 2] = [s("river", "Fluss"), s("brook", "Bach")];
// i18n: label
pub const WATER_KIND: [Sub; 4] = [s("lake", "See"), s("pond", "Teich"), s("harbour", "Hafenbecken"), s("millrace", "Mühlgraben")];
// i18n: label
pub const SQUARE_KIND: [Sub; 5] = [s("square", "Platz"), s("market", "Markt"), s("church", "Kirchplatz"), s("station", "Bahnhofsplatz"), s("court", "Hof")];
// i18n: label
pub const PARCEL_USE: [Sub; 5] = [s("residential", "Wohnen"), s("shop", "Laden"), s("workshop", "Werkstatt"), s("inn", "Gasthaus"), s("yard", "Hof")];
// i18n: label
pub const SPECIAL_KIND: [Sub; 11] = [s("church", "Kirche"), s("town_hall", "Rathaus"), s("station", "Bahnhof"), s("castle", "Schloss"),
                                     s("clock_workshop", "Werkstatt des Onkels"), s("school", "Schule"), s("post", "Post"), s("mill", "Mühle"),
                                     s("estate", "Gut"), s("chapel", "Kapelle"), s("other", "Sonderbau")];
// i18n: label
pub const GREEN_KIND: [Sub; 7] = [s("park", "Park"), s("garden", "Garten"), s("cemetery", "Friedhof"), s("meadow", "Wiese"), s("field", "Acker"),
                                  s("forest", "Wald"), s("farmyard", "Hof")];
// i18n: label
pub const WALL_KIND: [Sub; 5] = [s("town_wall", "Stadtmauer"), s("park_wall", "Parkmauer"), s("yard_wall", "Hofmauer"), s("fence", "Zaun"), s("hedge", "Hecke")];
// i18n: label
pub const POINT_KIND: [Sub; 10] = [s("fountain", "Brunnen"), s("monument", "Denkmal"), s("tree", "Baum"), s("lamp", "Gaslaterne"), s("lamp_electric", "Elektrische Laterne"),
                                   s("bench", "Bank"), s("column", "Litfaßsäule"), s("gate", "Tor"), s("stop", "Haltestelle"), s("start", "Startpunkt")];
// i18n: label
pub const BRIDGE_KIND: [Sub; 3] = [s("stone", "Stein"), s("wood", "Holz"), s("iron", "Eisen")];
// i18n: label
pub const SURFACES: [Sub; 5] = [s("none", "ohne"), s("cobble", "Kopfstein"), s("paving", "Pflaster"), s("gravel", "Schotter"), s("earth", "Erde")];
// i18n: label
pub const ROOFS: [Sub; 5] = [s("gable", "Satteldach"), s("hip", "Walmdach"), s("half_hip", "Krüppelwalmdach"), s("mansard", "Mansarddach"), s("flat", "Flachdach")];
// i18n: label
pub const BUILDS: [Sub; 4] = [s("timber", "Fachwerk"), s("plaster", "Putz"), s("brick", "Backstein"), s("sandstone", "Sandstein")];

/// the indexes of the sorts the checks and the drawing ask for
pub const POINT_STOP: u8 = 8;
pub const POINT_START: u8 = 9;
pub const POINT_TREE: u8 = 2;
pub const STREET_MAIN: u8 = 0;

/// what a kind is: its token, its German label, its form, its sorts and the key of the sort in the file
pub struct KindInfo {
    pub token: &'static str,
    pub label: &'static str,
    pub plural: &'static str,
    pub form: Form,
    pub subs: &'static [Sub],
    pub sub_key: &'static str,
}

// i18n: label plural
const INFO: [KindInfo; 15] = [
    KindInfo { token: "street", label: "Straße", plural: "Straßen", form: Form::Line, subs: &STREET_CLASS, sub_key: "class" },
    KindInfo { token: "lane", label: "Gasse", plural: "Gassen", form: Form::Line, subs: &[], sub_key: "" },
    KindInfo { token: "path", label: "Weg", plural: "Wege", form: Form::Line, subs: &PATH_KIND, sub_key: "kind" },
    KindInfo { token: "tram", label: "Straßenbahn", plural: "Straßenbahnlinien", form: Form::Line, subs: &[], sub_key: "" },
    KindInfo { token: "railway", label: "Eisenbahn", plural: "Eisenbahnen", form: Form::Line, subs: &[], sub_key: "" },
    KindInfo { token: "river", label: "Fluss", plural: "Flüsse und Bäche", form: Form::Line, subs: &RIVER_KIND, sub_key: "kind" },
    KindInfo { token: "water", label: "Wasserfläche", plural: "Wasserflächen", form: Form::Area, subs: &WATER_KIND, sub_key: "kind" },
    KindInfo { token: "square", label: "Platz", plural: "Plätze", form: Form::Area, subs: &SQUARE_KIND, sub_key: "kind" },
    KindInfo { token: "block", label: "Baublock", plural: "Baublöcke", form: Form::Area, subs: &[], sub_key: "" },
    KindInfo { token: "parcel", label: "Parzelle", plural: "Parzellen", form: Form::Area, subs: &PARCEL_USE, sub_key: "use" },
    KindInfo { token: "special", label: "Sonderbau", plural: "Sonderbauten", form: Form::Area, subs: &SPECIAL_KIND, sub_key: "kind" },
    KindInfo { token: "green", label: "Grün und Land", plural: "Grün und Land", form: Form::Area, subs: &GREEN_KIND, sub_key: "kind" },
    KindInfo { token: "wall", label: "Mauer, Zaun", plural: "Mauern und Zäune", form: Form::Line, subs: &WALL_KIND, sub_key: "kind" },
    KindInfo { token: "point", label: "Punkt", plural: "Punkte", form: Form::Spot, subs: &POINT_KIND, sub_key: "kind" },
    KindInfo { token: "bridge", label: "Brücke", plural: "Brücken", form: Form::Line, subs: &BRIDGE_KIND, sub_key: "kind" },
];

impl Kind {
    pub fn info(self) -> &'static KindInfo {
        &INFO[self as usize]
    }

    pub fn form(self) -> Form {
        self.info().form
    }

    pub fn of_token(t: &str) -> Option<Kind> {
        KINDS.iter().copied().find(|k| k.info().token == t)
    }

    /// a way of the walking and driving network (the connected net, the dead ends)
    pub fn is_way(self) -> bool {
        matches!(self, Kind::Street | Kind::Lane | Kind::Path)
    }

    /// a band of a width along a centre line (ways, rails, rivers)
    pub fn is_band(self) -> bool {
        matches!(self, Kind::Street | Kind::Lane | Kind::Path | Kind::Railway | Kind::River)
    }
}

/// open ends a way may have (a marked dead end): its first point, its last point
pub const OPEN_START: u8 = 1;
pub const OPEN_END: u8 = 2;

/// the most of things a plan may hold (a file beyond them is refused, not read into memory)
pub const MAX_ITEMS: usize = 200_000;
pub const MAX_POINTS: usize = 100_000;
/// coordinates and widths: at most this far from the origin (m)
pub const MAX_COORD: f64 = 1.0e6;
pub const MAX_WIDTH: f64 = 1000.0;
pub const MAX_FLOORS: u8 = 12;
pub const MAX_NAME: usize = 200;

/// one object of the plan
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u32,
    pub kind: Kind,
    /// the sort within the kind (an index into its subs; 0 for kinds without)
    pub sub: u8,
    pub name: String,
    /// the centre line, the ring (not repeating its first point) or the single point
    pub pts: Vec<[f64; 2]>,
    /// a river's width at each point (else empty)
    pub widths: Vec<f64>,
    /// ways, rails and bridges: the width (a street's carriageway); walls: their height
    pub width: f64,
    /// a street's pavement on each side
    pub sidewalk: f64,
    /// an index into SURFACES (ways, squares)
    pub surface: u8,
    /// a way's marked dead ends (OPEN_START, OPEN_END)
    pub open: u8,
    /// a railway's tracks
    pub tracks: u8,
    /// a parcel's floors, from and to
    pub floors: [u8; 2],
    /// a parcel's construction in percent: timber frame, plaster, brick, sandstone (all 0: not said)
    pub build: [u8; 4],
    /// an index into ROOFS (parcels)
    pub roof: u8,
    /// a parcel's front: the edge from point i to point i + 1 that faces its street (None: the check finds it)
    pub front: Option<u32>,
    /// a block or parcel made by GC3 from the streets (it may make it again), not drawn by hand
    pub derived: bool,
    /// a point's direction: degrees clockwise from north (game 2's yaw is minus this)
    pub angle: f64,
    /// a tram stop's line (an id; 0: the nearest line)
    pub line: u32,
    /// a bridge's way and water (ids; 0: found from the geometry)
    pub way: u32,
    pub water: u32,
    /// a wall that closes on itself
    pub closed: bool,
}

impl Item {
    /// a new item of a kind and sort with the kind's defaults
    pub fn new(kind: Kind, sub: u8) -> Item {
        let mut it = Item { id: 0, kind, sub, name: String::new(), pts: Vec::new(), widths: Vec::new(), width: 0.0, sidewalk: 0.0, surface: 0, open: 0,
                            tracks: 0, floors: [0, 0], build: [0; 4], roof: 0, front: None, derived: false, angle: 0.0, line: 0, way: 0, water: 0,
                            closed: false };
        match kind {
            Kind::Street => {
                it.width = if sub == STREET_MAIN { 8.0 } else { 6.0 };
                it.sidewalk = if sub == 2 { 0.0 } else { 2.0 };
                it.surface = if sub == 2 { 3 } else { 1 };
            }
            Kind::Lane => {
                it.width = 3.5;
                it.surface = 1;
            }
            Kind::Path => {
                it.width = 2.5;
                it.surface = 3;
            }
            Kind::Railway => {
                it.tracks = 1;
                it.width = 6.0;
            }
            Kind::Square => it.surface = 1,
            Kind::Parcel => {
                it.floors = [2, 3];
                it.build = [60, 40, 0, 0];
            }
            Kind::Wall => it.width = 2.5,
            Kind::Bridge => it.width = 8.0,
            _ => {}
        }
        it
    }

    pub fn form(&self) -> Form {
        self.kind.form()
    }

    /// the German label of its sort (or of its kind for kinds without sorts)
    pub fn sub_label(&self) -> &'static str {
        let i = self.kind.info();
        match i.subs.get(self.sub as usize) {
            Some(s) => s.label,
            None => i.label,
        }
    }

    pub fn sub_token(&self) -> &'static str {
        self.kind.info().subs.get(self.sub as usize).map_or("", |s| s.token)
    }

    /// the whole width of a band (a street with its pavements), 0 for kinds without
    pub fn band_width(&self) -> f64 {
        match self.kind {
            Kind::Street => self.width + 2.0 * self.sidewalk,
            Kind::Lane | Kind::Path | Kind::Railway | Kind::Bridge => self.width,
            _ => 0.0,
        }
    }

    /// a river's width at point i
    pub fn width_at(&self, i: usize) -> f64 {
        self.widths.get(i).copied().unwrap_or(self.width)
    }

    /// the box of its points [x0, y0, x1, y1]
    pub fn bounds(&self) -> [f64; 4] {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in &self.pts {
            b[0] = b[0].min(p[0]);
            b[1] = b[1].min(p[1]);
            b[2] = b[2].max(p[0]);
            b[3] = b[3].max(p[1]);
        }
        b
    }

    /// the box grown by its band's half width (a river's widest)
    pub fn reach(&self) -> [f64; 4] {
        let mut h = 0.5 * self.band_width();
        for w in &self.widths {
            h = h.max(0.5 * w);
        }
        let b = self.bounds();
        [b[0] - h, b[1] - h, b[2] + h, b[3] + h]
    }

    /// the values its kind does not have back to nothing (a file says only what a kind has: a plan in memory equals
    /// the plan read back from its file)
    pub fn normalize(&mut self) {
        let k = self.kind;
        if self.sub as usize >= k.info().subs.len() {
            self.sub = 0;
        }
        if k != Kind::River {
            self.widths.clear();
        }
        if !matches!(k, Kind::Street | Kind::Lane | Kind::Path | Kind::Railway | Kind::Bridge | Kind::Wall) {
            self.width = 0.0;
        }
        if k != Kind::Street {
            self.sidewalk = 0.0;
        }
        if !matches!(k, Kind::Street | Kind::Lane | Kind::Path | Kind::Square) || self.surface as usize >= SURFACES.len() {
            self.surface = 0;
        }
        if !k.is_way() {
            self.open = 0;
        }
        if k != Kind::Railway {
            self.tracks = 0;
        }
        if k != Kind::Parcel {
            self.floors = [0, 0];
            self.build = [0; 4];
            self.roof = 0;
            self.front = None;
        }
        if self.roof as usize >= ROOFS.len() {
            self.roof = 0;
        }
        if !matches!(k, Kind::Block | Kind::Parcel | Kind::Special) {
            self.derived = false;
        }
        if k != Kind::Point {
            self.angle = 0.0;
            self.line = 0;
        }
        if k != Kind::Bridge {
            self.way = 0;
            self.water = 0;
        }
        if k != Kind::Wall {
            self.closed = false;
        }
    }

    /// every value to the centimetre
    pub fn quantize(&mut self) {
        for p in &mut self.pts {
            p[0] = q(p[0]);
            p[1] = q(p[1]);
        }
        for w in &mut self.widths {
            *w = q(*w);
        }
        self.width = q(self.width);
        self.sidewalk = q(self.sidewalk);
        self.angle = q(self.angle);
    }
}

/// the plan: a name, the world's square, the next id to give, the items sorted by (kind, id)
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub name: String,
    pub world: [f64; 4],
    pub next: u32,
    pub items: Vec<Item>,
}

/// the world: 24 cells of 128 m each way (game 2, S8: about 3 x 3 km), centred on the origin
pub const WORLD: [f64; 4] = [-1536.0, -1536.0, 1536.0, 1536.0];

impl Default for Plan {
    fn default() -> Plan {
        Plan::new()
    }
}

impl Plan {
    pub fn new() -> Plan {
        Plan { name: String::new(), world: WORLD, next: 1, items: Vec::new() }
    }

    /// the place of an id
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    pub fn get(&self, id: u32) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// add an item with a new id (quantized), keeping the order -> its id
    pub fn add(&mut self, mut it: Item) -> u32 {
        it.id = self.next;
        self.next += 1;
        it.normalize();
        it.quantize();
        let at = self.items.partition_point(|x| (x.kind, x.id) < (it.kind, it.id));
        let id = it.id;
        self.items.insert(at, it);
        id
    }

    /// put an item back with its own id (undo, the reader), keeping the order
    pub fn put(&mut self, it: Item) {
        if let Some(i) = self.index_of(it.id) {
            self.items.remove(i);
        }
        if it.id >= self.next {
            self.next = it.id + 1;
        }
        let at = self.items.partition_point(|x| (x.kind, x.id) < (it.kind, it.id));
        self.items.insert(at, it);
    }

    pub fn remove(&mut self, id: u32) -> Option<Item> {
        let i = self.index_of(id)?;
        Some(self.items.remove(i))
    }

    /// the items of one kind
    pub fn of(&self, k: Kind) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(move |i| i.kind == k)
    }

    pub fn count(&self, k: Kind) -> usize {
        self.of(k).count()
    }

    /// the box of everything (the world's when empty)
    pub fn bounds(&self) -> [f64; 4] {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for it in &self.items {
            let r = it.reach();
            b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])];
        }
        if b[0] > b[2] { self.world } else { b }
    }
}

/// a value to the centimetre (half away from zero)
pub fn q(x: f64) -> f64 {
    cents(x) as f64 / 100.0
}

/// a value in whole centimetres (half away from zero)
pub fn cents(x: f64) -> i64 {
    let y = x * 100.0;
    if !y.is_finite() {
        return 0;
    }
    if y >= 0.0 { (y + 0.5) as i64 } else { -((-y + 0.5) as i64) }
}
