// orgchart -- (JD28) organization charts (Organigramm: DA-11, RK-04, the core of the
// organization chart assistant AS-01): the cards of persons and positions, the reporting lines
// between them as a tree, the arrangement of each superior's subordinates, a card dropped on a
// card, the data of the persons (data.rs: a table in, cards out, cards back to a table)
//
//   Visio's own charts             its cards (User.Solsh and ShapeType, visio_kind) and connectors
//                                  count as cards and lines: the tree, the arrangements, the order,
//                                  dropping, sizes and the table work on them.  What writes cells
//                                  only our cards have (is_own_card: card form, photo, typed text,
//                                  hidden subordinates) or replaces them (set_kind) leaves them
//                                  alone.  Their trees (visio_tree) may run from left to right and
//                                  hold layouts ours does not know: only relayout, set_arrangement
//                                  and set_spacing lay them out, everything else leaves the other
//                                  cards where they are
//   Kind / kind(doc, s)            what a card is (User.JFD_OrgKind: Executive, Manager, Position,
//                                  Assistant, Consultant, Vacancy, Staff); is_card
//   LineKind / line_kind(doc, c)   a reporting line (User.JFD_OrgLine Solid, Dotted, Additional; a
//                                  connector between two cards without the cell is Solid)
//   chart(doc, owner) -> Chart     the tree: each card's superior (the card the Begin of its
//                                  reporting line is glued to), the subordinates in their order,
//                                  the roots left to right, the other lines
//   Arrange / arrangement(doc, s)  how a superior's subordinates stand (User.JFD_OrgLayout)
//   Opts::from_page(doc, page)     the spacing (User.JFD_OrgSpacing of the page, a factor)
//   plan(doc, owner, roots, &opts) -> moves   the cards of the roots' trees laid out (each root
//                                  stays; pure: nothing changes)
//   relayout(tx, eng, owner, roots, &opts)    Neu layouten: the moves, the lines glued and routed
//                                  as the arrangements want them
//   subordinate(tx, eng, owner, child, superior, line)   a reporting line from superior to child
//                                  (child's old one goes), the superior's tree laid out
//   superior_at(doc, owner, p, skip) / dropped(tx, eng, owner, shape, line)   Ablegen auf
//                                  Vorgesetzte: a card dropped on a card reports to it
//   set_arrangement, move_in_order, set_spacing, collapse / expand, set_style, resize,
//   show_photo, text_edited, fit_to_page, set_photo / remove_photo   the commands of the Organigramm tab
//                                  (RK-04); a photo is a picture subshape in the card's photo slot
//   set_kind(tx, eng, cards, m, lang)   Positionstyp ändern: the cards replaced by another master,
//                                  the tree, the card's cells and its photo kept
//   Expand / expand_of(doc, s), add_team(...)   the markers "Drei Positionen" and "Mehrere
//                                  Shapes" (User.JFD_OrgExpand): a dropped marker becomes a team
//                                  of new cards under a card or a new manager
//
// Coordinates are the page's (drawing units, inches, y up).  Nothing runs on its own: opening a
// file lays out nothing (PLAN.md, "Fallen").
//
// Visio's own organization charts (the Org Chart add-in) -- belegt (Microsoft Visio 2016 Step by
// Step, chapter 5): a position dropped on another becomes its subordinate and the chart is laid
// out; Org Chart > Layout: Horizontal, Vertical, Side by side for the page or, through Arrange
// Subordinates, for one superior; Re-Layout restores the spacing; Best Fit to Page; Spacing + / -
// (every shape of the page, vertically); Move Left/Up, Right/Down (a shape without subordinates
// alone, a superior with all of them); Show / Hide Subordinates; Change Position Type; ten
// styles; pictures; Import, Export, Compare, Synchronize.
//
// Angenommen (own cells and rules; the Visio counter-check of JD28 compares): the cells are
// JFDiagrammer's (JFD_...), the shape data rows Name, Title, Department, Telephone, Email; a
// reporting line runs from the superior (Begin) to the subordinate (End); the first line in z
// order counts, a further solid line into the same card is an additional one; a line that would
// close a cycle is none.  The arrangements here are six (Arrange): horizontal centred, left or
// right aligned, vertical to the right, to the left or on both sides; assistants stand beside
// the trunk between a superior and its other subordinates, alternately right and left.
// Horizontal lines are routed in the organization chart style (ShapeRouteStyle 3) glued to the
// whole shapes; vertical ones and assistants' leave the superior's bottom point and enter the
// subordinate's side point, right angles (1).  Hidden subordinates go onto a layer of their own
// (NameUniv "JFD Org hidden", not visible, not printed), their former layers in
// User.JFD_OrgLayers.

pub mod data;
#[cfg(test)]
mod tests;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::Value;
use crate::document::{Document, MasterRef, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::{math, Engine};
use crate::glue::{self, End, Target};
use crate::layout;
use crate::ops;
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::structure::{user_num, user_text};
use crate::units::Unit;
use crate::{instance, names, Text, TextItem};

/// the kind of a card (User.JFD_OrgKind)
pub const KIND: &str = "JFD_OrgKind";
/// Visio's organization chart cards as its add-on marks them (found in Visio 16's own drawings):
/// User.Solsh holds this class and User.ShapeType the kind (VISIO_KINDS).  The subshapes of a
/// card repeat ShapeType without Solsh, the team frame and the titles have another Solsh
pub const VISIO_CARD: &str = "{0BF98B35-200C-41D5-8A23-20EF77CBC94A}";
/// Visio's reporting lines: User.ShapeClass (its "Dotted-line report" has none)
pub const VISIO_LINE: &str = "{D84F7AF5-C993-11d1-B2E7-006008BD347E}";
/// User.ShapeType 0, 1 ... of Visio's cards
pub const VISIO_KINDS: [Kind; 7] = [Kind::Executive, Kind::Manager, Kind::Position, Kind::Consultant, Kind::Vacancy, Kind::Assistant, Kind::Staff];
/// the card style (User.JFD_OrgStyle): 1 an edge on the left, 2 a band at the top
pub const STYLE: &str = "JFD_OrgStyle";
/// (JD49) the style a card is drawn in (User.JFD_OrgDesign: "Coin", "Stone" ...; none: the cards
/// of SH-049, design ""): Organigramm › Shapes swaps a card's master for the one of the same kind
/// in another style (set_design)
pub const DESIGN: &str = "JFD_OrgDesign";
/// the photo frame of a card (User.JFD_ShowPhoto)
pub const PHOTO: &str = "JFD_ShowPhoto";
/// whether a card holds a photo (set_photo, remove_photo): the stencil's placeholder silhouette
/// hides behind it (a picture of another aspect would leave it showing above and below)
pub const HAS_PHOTO: &str = "JFD_OrgHasPhoto";
/// how a superior's subordinates stand (User.JFD_OrgLayout, Arrange::code)
pub const LAYOUT: &str = "JFD_OrgLayout";
/// the kind of a line (User.JFD_OrgLine)
pub const LINE: &str = "JFD_OrgLine";
/// the page's spacing factor (User.JFD_OrgSpacing)
pub const SPACING: &str = "JFD_OrgSpacing";
/// a superior whose subordinates are hidden (User.JFD_OrgCollapsed)
pub const COLLAPSED: &str = "JFD_OrgCollapsed";
/// the layers a hidden card or line was on (User.JFD_OrgLayers)
pub const LAYERS: &str = "JFD_OrgLayers";
/// the universal name of the layer of hidden subordinates
pub const HIDDEN_LAYER: &str = "JFD Org hidden";
/// the NameU of the reporting line master
pub const LINE_MASTER: &str = "Reporting line";

/// the shape data rows of a card, in this order
pub const FIELDS: [&str; 5] = ["Name", "Title", "Department", "Telephone", "Email"];

const MM: f64 = 1.0 / 25.4;
const EPS: f64 = 1e-9;

/// what a card stands for
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// the top of an organization
    Executive,
    /// a position with subordinates
    Manager,
    /// a position
    Position,
    /// an assistant: beside the trunk
    Assistant,
    /// an advisory or staff position
    Consultant,
    /// a position nobody fills
    Vacancy,
    /// several people in one card
    Staff,
}

impl Kind {
    /// every kind
    pub const ALL: [Kind; 7] = [Kind::Executive, Kind::Manager, Kind::Position, Kind::Assistant, Kind::Consultant, Kind::Vacancy, Kind::Staff];

    /// the value of User.JFD_OrgKind and the NameU of the card's master
    pub fn name_u(self) -> &'static str {
        match self {
            Kind::Executive => "Executive",
            Kind::Manager => "Manager",
            Kind::Position => "Position",
            Kind::Assistant => "Assistant",
            Kind::Consultant => "Consultant",
            Kind::Vacancy => "Vacancy",
            Kind::Staff => "Staff",
        }
    }

    /// the kind of a name (case does not matter)
    pub fn from_name(s: &str) -> Option<Kind> {
        let s = s.trim();
        Kind::ALL.into_iter().find(|k| k.name_u().eq_ignore_ascii_case(s))
    }
}

/// what a line between two cards says
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum LineKind {
    /// the reporting line: the tree
    Solid,
    /// a dotted line: reporting on matters of the work, outside the tree
    Dotted,
    /// a second direct superior, outside the tree
    Additional,
}

/// the kind of a card, ours or Visio's, None for other shapes
pub fn kind(doc: &Document, s: ShapeRef) -> Option<Kind> {
    if doc.shape(s).is_none_or(|x| x.is_deleted()) {
        return None;
    }
    match user_text(doc, s, KIND) {
        Some(k) => Kind::from_name(&k),
        None => visio_kind(doc, s),
    }
}

/// the kind of a card of Visio's own stencils (VISIO_CARD), None for other shapes and our cards
pub fn visio_kind(doc: &Document, s: ShapeRef) -> Option<Kind> {
    if doc.shape(s).is_none_or(|x| x.is_deleted()) || user_text(doc, s, KIND).is_some() {
        return None;
    }
    if !user_text(doc, s, "Solsh")?.trim().eq_ignore_ascii_case(VISIO_CARD) {
        return None;
    }
    let t = user_num(doc, s, "ShapeType")?;
    (t >= 0.0 && t == math::round(t)).then(|| VISIO_KINDS.get(t as usize).copied()).flatten()
}

/// whether a shape is a card of ours: it has the card forms, the photo slot and the text fields
/// the commands for them write (Visio's cards keep their own, which its add-on looks after)
pub fn is_own_card(doc: &Document, s: ShapeRef) -> bool {
    is_card(doc, s) && user_text(doc, s, KIND).is_some()
}

// the shape of a master
fn master_shape(doc: &Document, m: MasterRef) -> Option<ShapeRef> {
    doc.master(m)?.master_shape().map(|slot| ShapeRef { owner: Owner::Master(m), slot })
}

/// whether a shape is a card of an organization chart (ours or Visio's)
pub fn is_card(doc: &Document, s: ShapeRef) -> bool {
    kind(doc, s).is_some()
}

/// (JD49) the style of a card of ours (User.JFD_OrgDesign, trimmed; "" without it: SH-049's cards)
pub fn design(doc: &Document, s: ShapeRef) -> String {
    user_text(doc, s, DESIGN).map(|t| String::from(t.trim())).unwrap_or_default()
}

/// (JD49) the style of a master's cards (design of its shape; "" without one)
pub fn master_design(doc: &Document, m: MasterRef) -> String {
    master_shape(doc, m).map(|s| design(doc, s)).unwrap_or_default()
}

/// (JD49) whether two style names are the same style (case does not matter; "" and "Cards" are
/// both SH-049's)
pub fn same_design(a: &str, b: &str) -> bool {
    fn norm(s: &str) -> &str {
        let s = s.trim();
        if s.eq_ignore_ascii_case("Cards") { "" } else { s }
    }
    norm(a).eq_ignore_ascii_case(norm(b))
}

/// the kind of a line between two cards: User.JFD_OrgLine, an instance of Visio's "Dotted-line
/// report" Dotted, another connector Solid; None for a shape that is no 1-D shape
pub fn line_kind(doc: &Document, c: ShapeRef) -> Option<LineKind> {
    if !glue::is_one_d(doc, c) {
        return None;
    }
    match user_text(doc, c, LINE).as_deref().map(str::trim) {
        Some(t) if t.eq_ignore_ascii_case("Dotted") => Some(LineKind::Dotted),
        Some(t) if t.eq_ignore_ascii_case("Additional") => Some(LineKind::Additional),
        Some(_) => Some(LineKind::Solid),
        None => {
            let m = doc.shape(c).and_then(|x| x.header().master).and_then(|id| doc.master_by_id(id));
            let dotted = m.is_some_and(|m| instance::MasterTexts::of(doc, m).name_u == "Dotted-line report");
            Some(if dotted { LineKind::Dotted } else { LineKind::Solid })
        }
    }
}

// the shape an end is glued to
fn target_shape(t: Target) -> Option<ShapeRef> {
    match t {
        Target::Shape(s) | Target::Point { shape: s, .. } => Some(s),
        Target::None => None,
    }
}

// ---------------------------------------------------------------- the tree

/// a line outside the tree
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Other {
    /// the line
    pub line: ShapeRef,
    /// where it begins (the superior)
    pub from: ShapeRef,
    /// where it ends
    pub to: ShapeRef,
    /// what it says
    pub kind: LineKind,
}

/// the organization chart of a page
#[derive(Clone, Debug, Default)]
pub struct Chart {
    /// every card (top-level shapes with a kind), in z order
    pub cards: Vec<ShapeRef>,
    /// card -> its superior
    pub superior: BTreeMap<ShapeRef, ShapeRef>,
    /// card -> its reporting line
    pub line: BTreeMap<ShapeRef, ShapeRef>,
    /// superior -> its subordinates in their order (along the arrangement)
    pub subordinates: BTreeMap<ShapeRef, Vec<ShapeRef>>,
    /// the cards without a superior, left to right
    pub roots: Vec<ShapeRef>,
    /// dotted and additional lines, and solid ones the tree has no room for
    pub others: Vec<Other>,
}

impl Chart {
    /// the subordinates of a card (none: empty)
    pub fn subs(&self, s: ShapeRef) -> &[ShapeRef] {
        self.subordinates.get(&s).map_or(&[], Vec::as_slice)
    }

    /// a card and every card below it, depth first in order
    pub fn subtree(&self, s: ShapeRef) -> Vec<ShapeRef> {
        let mut out = Vec::new();
        let mut stack = alloc::vec![s];
        while let Some(c) = stack.pop() {
            out.push(c);
            stack.extend(self.subs(c).iter().rev().copied());
        }
        out
    }

    /// the root above a card
    pub fn root_of(&self, mut s: ShapeRef) -> ShapeRef {
        let mut n = 0;
        while let Some(&p) = self.superior.get(&s) {
            s = p;
            n += 1;
            if n > self.cards.len() {
                break;
            }
        }
        s
    }

    /// how many superiors a card has above it (a root: 0)
    pub fn depth(&self, mut s: ShapeRef) -> usize {
        let mut n = 0;
        while let Some(&p) = self.superior.get(&s) {
            s = p;
            n += 1;
            if n > self.cards.len() {
                break;
            }
        }
        n
    }

    // whether `a` lies in the subtree of `b`
    fn below(&self, mut a: ShapeRef, b: ShapeRef) -> bool {
        let mut n = 0;
        loop {
            if a == b {
                return true;
            }
            match self.superior.get(&a) {
                Some(&p) if n <= self.cards.len() => {
                    a = p;
                    n += 1;
                }
                _ => return false,
            }
        }
    }
}

/// the organization chart of `owner`
pub fn chart(doc: &Document, owner: Owner) -> Chart {
    let mut c = Chart::default();
    let tops: Vec<ShapeRef> = doc.top_shapes(owner).collect();
    let cards: BTreeSet<ShapeRef> = tops.iter().copied().filter(|&s| is_card(doc, s)).collect();
    c.cards = tops.iter().copied().filter(|s| cards.contains(s)).collect();
    for &l in &tops {
        let Some(k) = line_kind(doc, l) else { continue };
        let g = glued(doc, l);
        let (Some(from), Some(to)) = (target_shape(g[0]), target_shape(g[1])) else { continue };
        if from == to || !cards.contains(&from) || !cards.contains(&to) {
            continue;
        }
        if k == LineKind::Solid && !c.superior.contains_key(&to) && !c.below(from, to) {
            c.superior.insert(to, from);
            c.line.insert(to, l);
        } else {
            let kind = if k == LineKind::Solid { LineKind::Additional } else { k };
            c.others.push(Other { line: l, from, to, kind });
        }
    }
    for &s in &c.cards {
        if let Some(&p) = c.superior.get(&s) {
            c.subordinates.entry(p).or_default().push(s);
        }
    }
    let centre = |s: ShapeRef| ops::frame(doc, s).centre();
    let keys: Vec<ShapeRef> = c.subordinates.keys().copied().collect();
    for p in keys {
        let arr = arrangement(doc, p);
        if let Some(v) = c.subordinates.get_mut(&p) {
            sort_by_place(v, arr, &centre);
        }
    }
    c.roots = c.cards.iter().copied().filter(|s| !c.superior.contains_key(s)).collect();
    sort_by_place(&mut c.roots, Arrange::Centred, &centre);
    c
}

fn glued(doc: &Document, l: ShapeRef) -> [Target; 2] {
    glue::glued(doc, l)
}

// shapes in the order of an arrangement on the page: left to right in a row, top to bottom in a
// column, on both sides top to bottom and right before left (the order the layout puts them
// in); the slot breaks ties
fn sort_by_place(v: &mut [ShapeRef], arr: Arrange, centre: &dyn Fn(ShapeRef) -> [f64; 2]) {
    v.sort_by(|&a, &b| {
        let (pa, pb) = (centre(a), centre(b));
        let key = |p: [f64; 2]| match arr {
            Arrange::Centred | Arrange::Left | Arrange::Right => [p[0], -p[1]],
            Arrange::BothSides => [-p[1], -p[0]],
            _ => [-p[1], p[0]],
        };
        let (ka, kb) = (key(pa), key(pb));
        let near = |x: f64, y: f64| (x - y).abs() <= 1e-6;
        let o = if near(ka[0], kb[0]) { ka[1].partial_cmp(&kb[1]) } else { ka[0].partial_cmp(&kb[0]) };
        o.unwrap_or(core::cmp::Ordering::Equal).then(a.slot.cmp(&b.slot))
    });
}

// ---------------------------------------------------------------- arrangements

/// how the subordinates of a superior stand (Organigramm > Layout)
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Arrange {
    /// in a row below, the superior over its middle
    #[default]
    Centred,
    /// in a row below, starting under the superior's left edge
    Left,
    /// in a row below, ending under the superior's right edge
    Right,
    /// one below the other, right of a line down from the superior
    VerticalRight,
    /// one below the other, left of the line
    VerticalLeft,
    /// one below the other on both sides of the line, alternately right and left
    BothSides,
}

impl Arrange {
    /// every arrangement, in the order of the gallery
    pub const ALL: [Arrange; 6] = [Arrange::Centred, Arrange::Left, Arrange::Right, Arrange::VerticalRight, Arrange::VerticalLeft, Arrange::BothSides];

    /// the number in User.JFD_OrgLayout
    pub fn code(self) -> i64 {
        match self {
            Arrange::Centred => 1,
            Arrange::Left => 2,
            Arrange::Right => 3,
            Arrange::VerticalRight => 4,
            Arrange::VerticalLeft => 5,
            Arrange::BothSides => 6,
        }
    }

    /// the arrangement of a number (0 and unknown ones: None)
    pub fn from_code(c: i64) -> Option<Arrange> {
        Arrange::ALL.into_iter().find(|a| a.code() == c)
    }

    /// whether the subordinates stand side by side
    pub fn horizontal(self) -> bool {
        matches!(self, Arrange::Centred | Arrange::Left | Arrange::Right)
    }
}

/// the arrangement of a superior's subordinates (its User.JFD_OrgLayout, else the page's, else
/// Centred)
pub fn arrangement(doc: &Document, s: ShapeRef) -> Arrange {
    if let Some(a) = user_num(doc, s, LAYOUT).and_then(|v| Arrange::from_code(v as i64)) {
        return a;
    }
    if let Owner::Page(p) = s.owner {
        if let Some(a) = page_num(doc, p, LAYOUT).and_then(|v| Arrange::from_code(v as i64)) {
            return a;
        }
    }
    Arrange::Centred
}

fn page_num(doc: &Document, page: PageRef, name: &str) -> Option<f64> {
    doc.user_cells(SheetRef::Page(page)).into_iter().find(|r| r.name().is_some_and(|n| n.eq_ignore_ascii_case(name)))?.num("Value")
}

/// the distances of a layout (drawing units)
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Opts {
    /// between a superior and the row below it
    pub gap_y: f64,
    /// between cards side by side
    pub gap_x: f64,
    /// between cards one below the other
    pub gap_stack: f64,
    /// from the trunk to the cards beside it
    pub indent: f64,
}

impl Opts {
    /// the distances on paper (mm) at spacing factor `f`, in the drawing units of scale `k`
    /// (paper per drawing unit, pagesetup::scale)
    pub fn new(f: f64, k: f64) -> Opts {
        let f = if f.is_finite() && f > 0.0 { f } else { 1.0 };
        let d = MM / if k > EPS { k } else { 1.0 };
        Opts { gap_y: 10.0 * f * d, gap_x: 6.0 * f * d, gap_stack: 4.0 * f * d, indent: 6.0 * d }
    }

    /// the page's: its User.JFD_OrgSpacing and its scale
    pub fn from_page(doc: &Document, page: PageRef) -> Opts {
        Opts::new(page_num(doc, page, SPACING).unwrap_or(1.0), crate::pagesetup::scale(doc, page))
    }
}

/// the spacing factor of a page (User.JFD_OrgSpacing; 1 without it)
pub fn spacing(doc: &Document, page: PageRef) -> f64 {
    page_num(doc, page, SPACING).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0)
}

// a subtree laid out around its root's middle (0, 0): each card's middle, the extent
#[derive(Clone, Debug)]
struct Sub {
    at: Vec<(ShapeRef, [f64; 2])>,
    bx: [f64; 4],
}

impl Sub {
    fn shifted(mut self, d: [f64; 2]) -> Sub {
        for (_, p) in &mut self.at {
            p[0] += d[0];
            p[1] += d[1];
        }
        self.bx = [self.bx[0] + d[0], self.bx[1] + d[1], self.bx[2] + d[0], self.bx[3] + d[1]];
        self
    }

    fn join(&mut self, o: Sub) {
        self.bx = [self.bx[0].min(o.bx[0]), self.bx[1].min(o.bx[1]), self.bx[2].max(o.bx[2]), self.bx[3].max(o.bx[3])];
        self.at.extend(o.at);
    }
}

// what plan reads of the document
struct Ctx<'a> {
    chart: &'a Chart,
    size: BTreeMap<ShapeRef, [f64; 2]>,
    arrange: BTreeMap<ShapeRef, Arrange>,
    hidden: BTreeSet<ShapeRef>,
    opts: Opts,
}

impl Ctx<'_> {
    fn size(&self, s: ShapeRef) -> [f64; 2] {
        self.size.get(&s).copied().unwrap_or([1.0, 0.5])
    }

    // the subordinates that take part (not under a collapsed superior)
    fn visible(&self, s: ShapeRef) -> Vec<ShapeRef> {
        if self.hidden.contains(&s) {
            return Vec::new();
        }
        self.chart.subs(s).to_vec()
    }

    fn assistant(&self, s: ShapeRef, doc: &Document) -> bool {
        kind(doc, s) == Some(Kind::Assistant) && self.chart.subs(s).is_empty()
    }

    fn lay(&self, doc: &Document, s: ShapeRef, depth: usize) -> Sub {
        let [w, h] = self.size(s);
        let mut out = Sub { at: alloc::vec![(s, [0.0, 0.0])], bx: [-w * 0.5, -h * 0.5, w * 0.5, h * 0.5] };
        if depth > self.chart.cards.len() {
            return out;
        }
        let subs = self.visible(s);
        if subs.is_empty() {
            return out;
        }
        let o = self.opts;
        let (assist, rest): (Vec<ShapeRef>, Vec<ShapeRef>) = subs.into_iter().partition(|&c| self.assistant(c, doc));
        let mut top = -h * 0.5 - o.gap_y;
        // assistants: in rows of two beside the trunk, right then left
        let mut row_bottom = top;
        for (i, &a) in assist.iter().enumerate() {
            if i % 2 == 0 && i > 0 {
                top = row_bottom - o.gap_stack;
            }
            let sub = self.lay(doc, a, depth + 1);
            let [_, ha] = self.size(a);
            let dx = if i % 2 == 0 { o.indent - sub.bx[0] } else { -o.indent - sub.bx[2] };
            let sub = sub.shifted([dx, top - ha * 0.5]);
            row_bottom = if i % 2 == 0 { sub.bx[1] } else { row_bottom.min(sub.bx[1]) };
            out.join(sub);
        }
        if !assist.is_empty() {
            top = row_bottom - o.gap_y;
        }
        if rest.is_empty() {
            return out;
        }
        let arr = self.arrange.get(&s).copied().unwrap_or_default();
        let subs: Vec<Sub> = rest.iter().map(|&c| self.lay(doc, c, depth + 1)).collect();
        match arr {
            Arrange::Centred | Arrange::Left | Arrange::Right => {
                // side by side, the cards' tops on one line
                let mut row: Vec<Sub> = Vec::new();
                let mut x = 0.0;
                for (sub, &c) in subs.into_iter().zip(&rest) {
                    let [_, hc] = self.size(c);
                    let dx = x - sub.bx[0];
                    let sub = sub.shifted([dx, top - hc * 0.5]);
                    x = sub.bx[2] + o.gap_x;
                    row.push(sub);
                }
                let first = row.first().map(|r| (r.at[0].1, self.size(r.at[0].0))).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
                let last = row.last().map(|r| (r.at[0].1, self.size(r.at[0].0))).unwrap_or(first);
                let shift = match arr {
                    Arrange::Left => -w * 0.5 - (first.0[0] - first.1[0] * 0.5),
                    Arrange::Right => w * 0.5 - (last.0[0] + last.1[0] * 0.5),
                    _ => -(first.0[0] + last.0[0]) * 0.5,
                };
                for sub in row {
                    out.join(sub.shifted([shift, 0.0]));
                }
            }
            Arrange::VerticalRight | Arrange::VerticalLeft | Arrange::BothSides => {
                let mut tops = [top, top];
                for (i, (sub, &c)) in subs.into_iter().zip(&rest).enumerate() {
                    let right = match arr {
                        Arrange::VerticalRight => true,
                        Arrange::VerticalLeft => false,
                        _ => i % 2 == 0,
                    };
                    let col = usize::from(!right);
                    // both sides: a pair starts on one line
                    if arr == Arrange::BothSides && right && i > 0 {
                        let t = tops[0].min(tops[1]);
                        tops = [t, t];
                    }
                    let [_, hc] = self.size(c);
                    let dx = if right { o.indent - sub.bx[0] } else { -o.indent - sub.bx[2] };
                    let sub = sub.shifted([dx, tops[col] - hc * 0.5]);
                    tops[col] = sub.bx[1] - o.gap_stack;
                    out.join(sub);
                }
            }
        }
        out
    }
}

fn hidden_set(doc: &Document, chart: &Chart) -> BTreeSet<ShapeRef> {
    chart.cards.iter().copied().filter(|&s| user_num(doc, s, COLLAPSED).is_some_and(|v| v != 0.0)).collect()
}

fn ctx<'a>(doc: &Document, chart: &'a Chart, opts: Opts) -> Ctx<'a> {
    let mut size = BTreeMap::new();
    let mut arrange = BTreeMap::new();
    for &s in &chart.cards {
        let f = ops::frame(doc, s);
        size.insert(s, [f.w.abs(), f.h.abs()]);
        arrange.insert(s, arrangement(doc, s));
    }
    Ctx { chart, size, arrange, hidden: hidden_set(doc, chart), opts }
}

/// the moves of a layout of the trees under `roots` (empty: every tree of `owner`, side by
/// side from the first root): each card by how far its middle goes; every root stays (with
/// several trees of the page, the first stays and the others follow it to the right)
pub fn plan(doc: &Document, owner: Owner, roots: &[ShapeRef], opts: &Opts) -> Vec<(ShapeRef, [f64; 2])> {
    let chart = chart(doc, owner);
    let cx = ctx(doc, &chart, *opts);
    let mut moves = Vec::new();
    let mut add = |sub: &Sub, anchor: [f64; 2]| {
        for &(s, p) in &sub.at {
            let now = ops::frame(doc, s).centre();
            let d = [anchor[0] + p[0] - now[0], anchor[1] + p[1] - now[1]];
            if d[0].abs() > EPS || d[1].abs() > EPS {
                moves.push((s, d));
            }
        }
    };
    if roots.is_empty() {
        // the whole page: the trees in a row, their roots' tops on the first one's line
        let mut x: Option<f64> = None;
        let mut first_top = 0.0;
        for &r in &chart.roots {
            let sub = cx.lay(doc, r, 0);
            let now = ops::frame(doc, r).centre();
            let [_, h] = cx.size(r);
            let anchor = match x {
                None => {
                    first_top = now[1] + h * 0.5;
                    now
                }
                Some(x0) => [x0 - sub.bx[0], first_top - h * 0.5],
            };
            x = Some(anchor[0] + sub.bx[2] + opts.gap_x * 3.0);
            add(&sub, anchor);
        }
    } else {
        let mut done = BTreeSet::new();
        for &r in roots {
            if !chart.cards.contains(&r) || !done.insert(r) {
                continue;
            }
            let sub = cx.lay(doc, r, 0);
            add(&sub, ops::frame(doc, r).centre());
        }
    }
    moves
}

// the connection point of `s` nearest to the point (fx, fy) of its box (fractions), within a
// tenth of the box
fn point_near(doc: &Document, s: ShapeRef, f: [f64; 2]) -> Option<u32> {
    let fr = ops::frame(doc, s);
    let want = fr.at([fr.w * f[0], fr.h * f[1]]);
    let tol = (fr.w.abs() + fr.h.abs()) * 0.1;
    glue::connection_points(doc, s)
        .into_iter()
        .map(|p| (p.row, math::sqrt((p.at[0] - want[0]) * (p.at[0] - want[0]) + (p.at[1] - want[1]) * (p.at[1] - want[1]))))
        .filter(|&(_, d)| d <= tol)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(core::cmp::Ordering::Equal))
        .map(|(r, _)| r)
}

// how the line into `child` should be glued and routed: (begin, end, ShapeRouteStyle)
fn line_plan(doc: &Document, superior: ShapeRef, child: ShapeRef, assistant: bool, arr: Arrange) -> (Target, Target, f64) {
    if arr.horizontal() && !assistant {
        return (Target::Shape(superior), Target::Shape(child), 3.0);
    }
    let right = ops::frame(doc, child).centre()[0] >= ops::frame(doc, superior).centre()[0];
    let begin = point_near(doc, superior, [0.5, 0.0]).map_or(Target::Shape(superior), |row| Target::Point { shape: superior, row });
    let side = if right { [0.0, 0.5] } else { [1.0, 0.5] };
    let end = point_near(doc, child, side).map_or(Target::Shape(child), |row| Target::Point { shape: child, row });
    (begin, end, 1.0)
}

fn target_at(doc: &Document, t: Target) -> [f64; 2] {
    match t {
        Target::Point { shape, row } => glue::connection_points(doc, shape).into_iter().find(|p| p.row == row).map_or_else(|| ops::frame(doc, shape).centre(), |p| p.at),
        Target::Shape(s) => ops::frame(doc, s).centre(),
        Target::None => [0.0, 0.0],
    }
}

/// the reporting lines into `cards` glued and routed as their superiors' arrangements want
/// them (a line routed in a style of its own keeps it unless the arrangement changes the glue)
pub fn reconnect(tx: &mut Transaction, eng: &mut Engine, owner: Owner, cards: &[ShapeRef]) -> Result<Vec<ShapeRef>, EditError> {
    let chart = chart(tx.doc(), owner);
    let mut lines = Vec::new();
    let route = tx.single("ShapeRouteStyle");
    for &c in cards {
        let (Some(&p), Some(&l)) = (chart.superior.get(&c), chart.line.get(&c)) else { continue };
        let assistant = kind(tx.doc(), c) == Some(Kind::Assistant) && chart.subs(c).is_empty();
        let (b, e, r) = line_plan(tx.doc(), p, c, assistant, arrangement(tx.doc(), p));
        let now = glue::glued(tx.doc(), l);
        if now[0] != b {
            let at = target_at(tx.doc(), b);
            glue::glue(tx, eng, l, End::Begin, at, b)?;
        }
        if now[1] != e {
            let at = target_at(tx.doc(), e);
            glue::glue(tx, eng, l, End::End, at, e)?;
        }
        let have = tx.doc().resolve(SheetRef::Shape(l), &route).value();
        if !matches!(have, Value::Num(v) if (v - r).abs() < EPS) {
            tx.set_constant(SheetRef::Shape(l), &route, Value::Num(r), None)?;
        }
        lines.push(l);
    }
    if !lines.is_empty() {
        glue::reset(tx, eng, &lines)?;
    }
    Ok(lines)
}

/// Neu layouten: the trees under `roots` (empty: the page) laid out by `opts`, their lines
/// glued and routed -> the cards moved
pub fn relayout(tx: &mut Transaction, eng: &mut Engine, owner: Owner, roots: &[ShapeRef], opts: &Opts) -> Result<Vec<ShapeRef>, EditError> {
    let moves = plan(tx.doc(), owner, roots, opts);
    let moved = layout::move_nodes(tx, eng, owner, &moves)?;
    let all: Vec<ShapeRef> = {
        let ch = chart(tx.doc(), owner);
        if roots.is_empty() {
            ch.cards.clone()
        } else {
            roots.iter().flat_map(|&r| ch.subtree(r)).collect()
        }
    };
    reconnect(tx, eng, owner, &all)?;
    if !moved.is_empty() {
        layout::reroute(tx, eng, owner, &moved, layout::Routing::Follow, false)?;
    }
    Ok(moved)
}

// ---------------------------------------------------------------- building the tree

/// where a new reporting line comes from: a master of the document, or one of another document
/// (a stencil) taken into it; None: a plain dynamic connector
#[derive(Copy, Clone)]
pub enum LineFrom<'a> {
    /// a plain dynamic connector (glue::new_connector) with User.JFD_OrgLine
    Plain,
    /// a master of the drawing itself
    Local(MasterRef),
    /// a master of a stencil, taken into the drawing (instance::import_master)
    Stencil(&'a Document, MasterRef),
}

/// whether master `m` is a reporting line of ours: NameU "Reporting line", or (JD49, the styles'
/// "Reporting line Coin" ...) a 1-D master whose shape says User.JFD_OrgLine "Solid"
pub fn is_line_master(doc: &Document, m: MasterRef) -> bool {
    instance::MasterTexts::of(doc, m).name_u == LINE_MASTER || master_shape(doc, m).is_some_and(|s| user_text(doc, s, LINE).is_some_and(|t| t.trim().eq_ignore_ascii_case("Solid")))
}

/// the reporting line master of a stencil or drawing (NameU "Reporting line", else a master of
/// ours with User.JFD_OrgLine "Solid", else Visio's connector of its organization charts,
/// VISIO_LINE)
pub fn line_master(doc: &Document) -> Option<MasterRef> {
    let visio = |&m: &MasterRef| master_shape(doc, m).and_then(|s| user_text(doc, s, "ShapeClass")).is_some_and(|t| t.trim().eq_ignore_ascii_case(VISIO_LINE));
    doc.masters()
        .find(|&m| instance::MasterTexts::of(doc, m).name_u == LINE_MASTER)
        .or_else(|| doc.masters().find(|&m| is_line_master(doc, m)))
        .or_else(|| doc.masters().find(visio))
}

/// a new line of `kind` from `from` to `to` (glued to the whole shapes) -> the line
pub fn add_line(tx: &mut Transaction, eng: &mut Engine, owner: Owner, from: ShapeRef, to: ShapeRef, kind: LineKind, src: LineFrom<'_>) -> Result<ShapeRef, EditError> {
    let (a, b) = (ops::frame(tx.doc(), from).centre(), ops::frame(tx.doc(), to).centre());
    let local = match src {
        LineFrom::Plain => None,
        LineFrom::Local(m) => Some(m),
        LineFrom::Stencil(d, m) => Some(instance::import_master(tx, d, m)?),
    };
    let l = match (local, owner) {
        (Some(m), Owner::Page(page)) => {
            let l = instance::place(tx, page, m, (a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, 0)?;
            eng.recalc(tx, &[SheetRef::Shape(l)])?;
            glue::glue(tx, eng, l, End::Begin, a, Target::Shape(from))?;
            glue::glue(tx, eng, l, End::End, b, Target::Shape(to))?;
            l
        }
        _ => glue::new_connector(tx, eng, owner, (a, Target::Shape(from)), (b, Target::Shape(to)))?,
    };
    let want = match kind {
        LineKind::Solid => "Solid",
        LineKind::Dotted => "Dotted",
        LineKind::Additional => "Additional",
    };
    if user_text(tx.doc(), l, LINE).as_deref() != Some(want) {
        let v = tx.intern(want);
        tx.set_user(SheetRef::Shape(l), LINE, Value::Text(v), Some(Unit::Str))?;
    }
    if kind == LineKind::Dotted && local.is_none() {
        let a = tx.single("LinePattern");
        tx.set_constant(SheetRef::Shape(l), &a, Value::Num(3.0), None)?;
    }
    glue::update(tx, eng, &[l])?;
    Ok(l)
}

/// `child` reports to `superior`: its reporting line (if any) goes, a new one comes, the
/// superior's tree is laid out (`relayout`) -> the new line.  Refused (Invalid) when the
/// superior lies below the child or either is no card
pub fn subordinate(tx: &mut Transaction, eng: &mut Engine, owner: Owner, child: ShapeRef, superior: ShapeRef, src: LineFrom<'_>, relayout_after: bool) -> Result<ShapeRef, EditError> {
    let ch = chart(tx.doc(), owner);
    if child == superior || !ch.cards.contains(&child) || !ch.cards.contains(&superior) || ch.below(superior, child) {
        return Err(EditError::Invalid);
    }
    if let Some(&old) = ch.line.get(&child) {
        if ch.superior.get(&child) == Some(&superior) {
            return Ok(old);
        }
        glue::detach(tx, eng, owner, &[old])?;
        tx.delete_shapes(&[old])?;
    }
    let l = add_line(tx, eng, owner, superior, child, LineKind::Solid, src)?;
    if relayout_after {
        if let Owner::Page(p) = owner {
            let opts = Opts::from_page(tx.doc(), p);
            let root = chart(tx.doc(), owner).root_of(superior);
            relayout(tx, eng, owner, &[root], &opts)?;
        }
    }
    Ok(l)
}

/// whether `card` is in a tree of Visio's (its root is one of Visio's cards): its cards stay where
/// they are unless the user asks for a layout
pub fn visio_tree(doc: &Document, ch: &Chart, card: ShapeRef) -> bool {
    visio_kind(doc, ch.root_of(card)).is_some()
}

// whether the subordinates of `s` stand (a first one would stand) to its right: all of them right
// of it and not all of them below; when that leaves it open, as in the level above
fn grows_right(doc: &Document, ch: &Chart, s: ShapeRef) -> bool {
    let bx = |s: ShapeRef| ops::bounds(doc, &[s]).unwrap_or([0.0; 4]);
    let mut at = Some(s);
    // the levels above are at most as many as there are cards (the tree has no ring)
    for _ in 0..=ch.cards.len() {
        let Some(c) = at else { return false };
        let (p, subs) = (bx(c), ch.subs(c));
        if !subs.is_empty() {
            if !subs.iter().all(|&x| bx(x)[0] >= p[2] - 1e-6) {
                return false;
            }
            if subs.iter().any(|&x| bx(x)[3] > p[1] + 1e-6) {
                return true;
            }
        }
        at = ch.superior.get(&c).copied();
    }
    false
}

// where a new subordinate (w x h) of `sup` goes in a tree of Visio's, the middle: after the last
// subordinate and everything below it, in the column or row they stand in; the first one on the
// side the tree grows to (grows_right, else below) -> (the place, further ones go down)
fn beside(doc: &Document, ch: &Chart, sup: ShapeRef, [w, h]: [f64; 2], opts: &Opts) -> ([f64; 2], bool) {
    let bx = |s: ShapeRef| ops::bounds(doc, &[s]).unwrap_or([0.0; 4]);
    let mid = |b: [f64; 4]| [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5];
    let p = bx(sup);
    let subs = ch.subs(sup);
    let Some(&last) = subs.last() else {
        let c = mid(p);
        return if grows_right(doc, ch, sup) { ([p[2] + opts.gap_y + w * 0.5, c[1]], true) } else { ([c[0], p[1] - opts.gap_y - h * 0.5], false) };
    };
    let l = mid(bx(last));
    let column = match subs {
        [_] => grows_right(doc, ch, sup),
        [.., a, _] => (mid(bx(*a))[0] - l[0]).abs() < (mid(bx(*a))[1] - l[1]).abs(),
        [] => false,
    };
    let below: Vec<[f64; 4]> = ch.subtree(sup).into_iter().skip(1).map(bx).collect();
    if column {
        ([l[0], below.iter().fold(f64::INFINITY, |m, b| m.min(b[1])) - opts.gap_x - h * 0.5], true)
    } else {
        ([below.iter().fold(f64::NEG_INFINITY, |m, b| m.max(b[2])) + opts.gap_x + w * 0.5, l[1]], false)
    }
}

// how far `group`, moved by `d`, must go on (down or to the right) so that it lies on no other card
fn past_cards(doc: &Document, ch: &Chart, group: &[ShapeRef], d: [f64; 2], down: bool, gap: f64) -> [f64; 2] {
    let mut out = [0.0; 2];
    let Some(g) = ops::bounds(doc, group) else { return out };
    let others: Vec<[f64; 4]> = ch.cards.iter().filter(|c| !group.contains(c)).filter_map(|&c| ops::bounds(doc, &[c])).collect();
    // each step passes one card for good
    for _ in 0..=others.len() {
        let b = [g[0] + d[0] + out[0], g[1] + d[1] + out[1], g[2] + d[0] + out[0], g[3] + d[1] + out[1]];
        let Some(o) = others.iter().find(|o| o[0] < b[2] - 1e-6 && o[2] > b[0] + 1e-6 && o[1] < b[3] - 1e-6 && o[3] > b[1] + 1e-6) else { break };
        if down {
            out[1] -= b[3] - o[1] + gap;
        } else {
            out[0] += o[2] - b[0] + gap;
        }
    }
    out
}

// `card`, new under `sup` in a tree of Visio's, with the cards of `group` (itself and what moves
// with it) to its place beside the others (`ch`: the chart before it came), past cards in the
// way; its line on the sides a tree growing to the right has (as Visio glues them), the lines of
// the moved cards follow
#[allow(clippy::too_many_arguments)]
fn settle(tx: &mut Transaction, eng: &mut Engine, owner: Owner, ch: &Chart, card: ShapeRef, group: &[ShapeRef], sup: ShapeRef, opts: &Opts) -> Result<(), EditError> {
    let f = ops::frame(tx.doc(), card);
    let at = f.centre();
    let (to, down) = beside(tx.doc(), ch, sup, [f.w.abs(), f.h.abs()], opts);
    let d = [to[0] - at[0], to[1] - at[1]];
    let e = past_cards(tx.doc(), ch, group, d, down, opts.gap_x);
    let moves: Vec<(ShapeRef, [f64; 2])> = group.iter().map(|&s| (s, [d[0] + e[0], d[1] + e[1]])).collect();
    let moved = layout::move_nodes(tx, eng, owner, &moves)?;
    let right = grows_right(tx.doc(), ch, sup);
    if let Some(&l) = chart(tx.doc(), owner).line.get(&card) {
        if right {
            // the points of our cards; Visio's are named rows glue does not know: the whole shape
            for (end, s, p) in [(End::Begin, sup, [1.0, 0.5]), (End::End, card, [0.0, 0.5])] {
                if let Some(row) = point_near(tx.doc(), s, p) {
                    let f = ops::frame(tx.doc(), s);
                    glue::glue(tx, eng, l, end, f.at([f.w * p[0], f.h * p[1]]), Target::Point { shape: s, row })?;
                }
            }
        }
        // ShapeRouteStyle: organization chart, top to bottom or left to right
        let route = tx.single("ShapeRouteStyle");
        tx.set_constant(SheetRef::Shape(l), &route, Value::Num(if right { 4.0 } else { 3.0 }), None)?;
        glue::reset(tx, eng, &[l])?;
    }
    layout::reroute(tx, eng, owner, &moved, layout::Routing::Follow, false)
}

/// the card under page point `p` (topmost; `skip` left out)
pub fn superior_at(doc: &Document, owner: Owner, p: [f64; 2], skip: &[ShapeRef]) -> Option<ShapeRef> {
    let tops: Vec<ShapeRef> = doc.top_shapes(owner).collect();
    tops.into_iter().rev().filter(|s| !skip.contains(s) && is_card(doc, *s)).find(|&s| {
        let f = ops::frame(doc, s);
        let Some(inv) = f.xf.inverse() else { return false };
        let l = inv.apply(p);
        l[0] >= -EPS && l[1] >= -EPS && l[0] <= f.w + EPS && l[1] <= f.h + EPS
    })
}

/// Ablegen auf Vorgesetzte: card `shape`, just dropped with its middle over another card, reports
/// to it (subordinate, laid out; in a tree of Visio's it goes beside the others, which stay) ->
/// the superior; None when it lies over no card or is no card
pub fn dropped(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shape: ShapeRef, src: LineFrom<'_>) -> Result<Option<ShapeRef>, EditError> {
    if !is_card(tx.doc(), shape) {
        return Ok(None);
    }
    let at = ops::frame(tx.doc(), shape).centre();
    let Some(sup) = superior_at(tx.doc(), owner, at, &[shape]) else { return Ok(None) };
    let ch = chart(tx.doc(), owner);
    if ch.below(sup, shape) {
        return Ok(None);
    }
    if let (true, Owner::Page(page)) = (visio_tree(tx.doc(), &ch, sup), owner) {
        if ch.superior.get(&shape) == Some(&sup) {
            return Ok(Some(sup));
        }
        subordinate(tx, eng, owner, shape, sup, src, false)?;
        let opts = Opts::from_page(tx.doc(), page);
        settle(tx, eng, owner, &ch, shape, &[shape], sup, &opts)?;
        return Ok(Some(sup));
    }
    // it goes to the end of the order: right of (below) the last subordinate
    let last = ch.subs(sup).last().copied();
    let to = match last {
        Some(l) => {
            let f = ops::frame(tx.doc(), l);
            let c = f.centre();
            if arrangement(tx.doc(), sup).horizontal() {
                [c[0] + f.w.abs(), c[1]]
            } else {
                [c[0], c[1] - f.h.abs()]
            }
        }
        None => {
            let f = ops::frame(tx.doc(), sup);
            let c = f.centre();
            [c[0], c[1] - f.h.abs() * 2.0]
        }
    };
    ops::move_shapes(tx, eng, &[shape], [to[0] - at[0], to[1] - at[1]])?;
    subordinate(tx, eng, owner, shape, sup, src, true)?;
    Ok(Some(sup))
}

// ---------------------------------------------------------------- the tab's commands

/// Layout for `superiors` (each its subordinates; on a page without cards selected the caller
/// passes the page's superiors): User.JFD_OrgLayout, then the trees laid out
pub fn set_arrangement(tx: &mut Transaction, eng: &mut Engine, owner: Owner, superiors: &[ShapeRef], arr: Arrange) -> Result<Vec<ShapeRef>, EditError> {
    for &s in superiors {
        if is_card(tx.doc(), s) && user_num(tx.doc(), s, LAYOUT) != Some(arr.code() as f64) {
            tx.set_user(SheetRef::Shape(s), LAYOUT, Value::Num(arr.code() as f64), None)?;
        }
    }
    relayout_roots_of(tx, eng, owner, superiors)
}

fn relayout_roots_of(tx: &mut Transaction, eng: &mut Engine, owner: Owner, cards: &[ShapeRef]) -> Result<Vec<ShapeRef>, EditError> {
    let Owner::Page(p) = owner else { return Err(EditError::NoPage) };
    let ch = chart(tx.doc(), owner);
    let mut roots: Vec<ShapeRef> = Vec::new();
    for &c in cards {
        let r = ch.root_of(c);
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    let opts = Opts::from_page(tx.doc(), p);
    relayout(tx, eng, owner, &roots, &opts)
}

/// Nach links/oben verschieben (`dir` -1) or nach rechts/unten (+1): the card changes places with
/// its neighbour among its superior's subordinates (with its own subordinates), the tree is laid
/// out -> whether it moved
pub fn move_in_order(tx: &mut Transaction, eng: &mut Engine, owner: Owner, card: ShapeRef, dir: i32) -> Result<bool, EditError> {
    let ch = chart(tx.doc(), owner);
    let Some(&p) = ch.superior.get(&card) else { return Ok(false) };
    let subs = ch.subs(p).to_vec();
    let Some(i) = subs.iter().position(|&s| s == card) else { return Ok(false) };
    let j = i as i64 + i64::from(dir.signum());
    if j < 0 || j as usize >= subs.len() {
        return Ok(false);
    }
    let other = subs[j as usize];
    // the two swap their middles' places along the order: the whole subtrees move
    let (a, b) = (ops::frame(tx.doc(), card).centre(), ops::frame(tx.doc(), other).centre());
    let mut moves: Vec<(ShapeRef, [f64; 2])> = Vec::new();
    for s in ch.subtree(card) {
        moves.push((s, [b[0] - a[0], b[1] - a[1]]));
    }
    for s in ch.subtree(other) {
        moves.push((s, [a[0] - b[0], a[1] - b[1]]));
    }
    let moved = layout::move_nodes(tx, eng, owner, &moves)?;
    if visio_tree(tx.doc(), &ch, p) {
        layout::reroute(tx, eng, owner, &moved, layout::Routing::Follow, false)?;
    } else {
        relayout_roots_of(tx, eng, owner, &[p])?;
    }
    Ok(true)
}

/// Abstand vergrößern / verkleinern: the page's spacing factor by `step` (0.5 .. 3), every tree
/// laid out -> the new factor
pub fn set_spacing(tx: &mut Transaction, eng: &mut Engine, page: PageRef, step: f64) -> Result<f64, EditError> {
    let f = math::round((spacing(tx.doc(), page) + step) * 4.0) / 4.0;
    let f = f.clamp(0.5, 3.0);
    tx.set_user(SheetRef::Page(page), SPACING, Value::Num(f), None)?;
    eng.recalc(tx, &[SheetRef::Page(page)])?;
    relayout(tx, eng, Owner::Page(page), &[], &Opts::from_page(tx.doc(), page))?;
    Ok(f)
}

/// whether a superior's subordinates are hidden
pub fn collapsed(doc: &Document, s: ShapeRef) -> bool {
    user_num(doc, s, COLLAPSED).is_some_and(|v| v != 0.0)
}

/// Untergeordnete ausblenden (`hide`) / einblenden: the subtrees below `superior` and their
/// lines onto the page's hidden layer (or back onto the layers they had), User.JFD_OrgCollapsed
pub fn collapse(tx: &mut Transaction, eng: &mut Engine, owner: Owner, superior: ShapeRef, hide: bool) -> Result<(), EditError> {
    let Owner::Page(page) = owner else { return Err(EditError::NoPage) };
    // Visio's add-on hides the subordinates of its cards its own way
    if visio_kind(tx.doc(), superior).is_some() {
        return Err(EditError::Invalid);
    }
    let ch = chart(tx.doc(), owner);
    let mut below: Vec<ShapeRef> = ch.subtree(superior).into_iter().skip(1).collect();
    let lines: Vec<ShapeRef> = below.iter().filter_map(|c| ch.line.get(c).copied()).chain(ch.others.iter().filter(|o| below.contains(&o.to) || below.contains(&o.from)).map(|o| o.line)).collect();
    below.extend(lines);
    if hide {
        let layer = match tx.doc().layer_by_name(page, HIDDEN_LAYER) {
            Some(ix) => ix,
            None => {
                let ix = tx.add_layer(page, HIDDEN_LAYER, HIDDEN_LAYER)?;
                let sk = SecKey::one(names::LAYER);
                tx.set_constant(SheetRef::Page(page), &CellAddr::row(sk, RowKey::Index(ix), names::VISIBLE), Value::Num(0.0), None)?;
                tx.set_constant(SheetRef::Page(page), &CellAddr::row(sk, RowKey::Index(ix), names::PRINT), Value::Num(0.0), None)?;
                ix
            }
        };
        for &s in &below {
            let now = tx.doc().layer_members(s);
            if now.contains(&layer) {
                continue;
            }
            let keep: String = now.iter().map(|l| alloc::format!("{l}")).collect::<Vec<_>>().join(";");
            let v = tx.intern(&keep);
            tx.set_user(SheetRef::Shape(s), LAYERS, Value::Text(v), Some(Unit::Str))?;
            tx.set_layers(s, &[layer])?;
        }
    } else if let Some(layer) = tx.doc().layer_by_name(page, HIDDEN_LAYER) {
        for &s in &below {
            if !tx.doc().layer_members(s).contains(&layer) || below_collapsed(tx.doc(), &ch, s, superior) {
                continue;
            }
            let back = user_text(tx.doc(), s, LAYERS).map(|t| crate::views::parse_members(&t)).unwrap_or_default();
            tx.set_layers(s, &back)?;
        }
    }
    tx.set_user(SheetRef::Shape(superior), COLLAPSED, Value::Num(if hide { 1.0 } else { 0.0 }), Some(Unit::Bool))?;
    let mut sheets: Vec<SheetRef> = below.iter().map(|&s| SheetRef::Shape(s)).collect();
    sheets.push(SheetRef::Shape(superior));
    eng.recalc(tx, &sheets)?;
    Ok(())
}

// a card or line under a collapsed superior other than `opened` (it stays hidden)
fn below_collapsed(doc: &Document, ch: &Chart, s: ShapeRef, opened: ShapeRef) -> bool {
    let card = if ch.cards.contains(&s) { Some(s) } else { ch.line.iter().find(|&(_, &l)| l == s).map(|(&c, _)| c) };
    let Some(mut c) = card else { return false };
    // a line hangs on its card: the card's own superiors count, from its superior up
    if !ch.cards.contains(&s) {
        if let Some(&p) = ch.superior.get(&c) {
            if p != opened && collapsed(doc, p) {
                return true;
            }
            c = p;
        }
    }
    let mut n = 0;
    while let Some(&p) = ch.superior.get(&c) {
        if p == opened {
            return false;
        }
        if collapsed(doc, p) {
            return true;
        }
        c = p;
        n += 1;
        if n > ch.cards.len() {
            break;
        }
    }
    false
}

/// Shapes › Form: User.JFD_OrgStyle of `cards` (1 edge on the left, 2 band at the top)
pub fn set_style(tx: &mut Transaction, eng: &mut Engine, cards: &[ShapeRef], style: i64) -> Result<(), EditError> {
    let mut sheets = Vec::new();
    for &c in cards {
        if is_own_card(tx.doc(), c) && user_num(tx.doc(), c, STYLE) != Some(style as f64) {
            tx.set_user(SheetRef::Shape(c), STYLE, Value::Num(style as f64), None)?;
            push_tree(tx.doc(), c, &mut sheets);
        }
    }
    eng.recalc(tx, &sheets)?;
    Ok(())
}

/// the smallest side Höhe / Breite verkleinern leaves a card (inches of paper)
pub const MIN_SIDE: f64 = 0.25;

/// Höhe / Breite vergrößern, verkleinern: the cards among `cards` wider by `dw` and higher by
/// `dh` (drawing units) about their middles, no side below MIN_SIDE of paper; their trees laid
/// out again (the roots stay) -> whether a card changed
pub fn resize(tx: &mut Transaction, eng: &mut Engine, page: PageRef, cards: &[ShapeRef], dw: f64, dh: f64) -> Result<bool, EditError> {
    let k = crate::pagesetup::scale(tx.doc(), page);
    let min = MIN_SIDE / if k > EPS { k } else { 1.0 };
    let mut changed = Vec::new();
    for &c in cards {
        if !is_card(tx.doc(), c) {
            continue;
        }
        let f = ops::frame(tx.doc(), c);
        let (w, h) = ((f.w + dw).max(min.min(f.w)), (f.h + dh).max(min.min(f.h)));
        if (w - f.w).abs() <= 1e-9 && (h - f.h).abs() <= 1e-9 {
            continue;
        }
        let xf = crate::geometry::Xform::translate((f.w - w) * 0.5, (f.h - h) * 0.5).then(&f.xf);
        ops::set_frame(tx, eng, c, &ops::Frame { xf, w, h })?;
        let mut sheets = Vec::new();
        push_tree(tx.doc(), c, &mut sheets);
        eng.recalc(tx, &sheets)?;
        changed.push(c);
    }
    if changed.is_empty() {
        return Ok(false);
    }
    let owner = Owner::Page(page);
    let ch = chart(tx.doc(), owner);
    let mut roots: Vec<ShapeRef> = Vec::new();
    for &c in &changed {
        let r = ch.root_of(c);
        if !roots.contains(&r) && visio_kind(tx.doc(), r).is_none() {
            roots.push(r);
        }
    }
    layout::reroute(tx, eng, owner, &changed, layout::Routing::Follow, false)?;
    if !roots.is_empty() {
        relayout(tx, eng, owner, &roots, &Opts::from_page(tx.doc(), page))?;
    }
    Ok(true)
}

/// Bild ein-/ausblenden: the photo frame of `cards` (User.JFD_ShowPhoto)
pub fn show_photo(tx: &mut Transaction, eng: &mut Engine, cards: &[ShapeRef], on: bool) -> Result<(), EditError> {
    let mut sheets = Vec::new();
    for &c in cards {
        if is_own_card(tx.doc(), c) {
            tx.set_user(SheetRef::Shape(c), PHOTO, Value::Num(if on { 1.0 } else { 0.0 }), Some(Unit::Bool))?;
            push_tree(tx.doc(), c, &mut sheets);
        }
    }
    eng.recalc(tx, &sheets)?;
    Ok(())
}

fn push_tree(doc: &Document, s: ShapeRef, out: &mut Vec<SheetRef>) {
    out.push(SheetRef::Shape(s));
    if let Some(sh) = doc.shape(s) {
        for c in sh.children() {
            push_tree(doc, c, out);
        }
    }
}

/// a card's shape data field (row `name` of FIELDS) as text ("" without it)
pub fn field(doc: &Document, s: ShapeRef, name: &str) -> String {
    let Some(r) = doc.shape_data(SheetRef::Shape(s)).into_iter().find(|r| r.name().is_some_and(|n| n.eq_ignore_ascii_case(name))) else {
        return String::new();
    };
    match r.get("Value").value() {
        Value::Text(t) => String::from(doc.str(t)),
        Value::Num(x) => alloc::format!("{x}"),
        Value::Absent => String::new(),
    }
}

/// a card's shape data field set to text `v` (the row added when the card has none)
pub fn set_field(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, name: &str, v: &str) -> Result<(), EditError> {
    let sk = SecKey::one(names::PROPERTY);
    let rk = RowKey::Named(tx.intern(name));
    let sheet = SheetRef::Shape(s);
    if !tx.doc().has_row(sheet, sk, rk) {
        tx.add_row(sheet, sk, Some(rk), None)?;
        let label = tx.intern(name);
        let lc = tx.intern("Label");
        tx.set_constant(sheet, &CellAddr::row(sk, rk, lc), Value::Text(label), Some(Unit::Str))?;
    }
    let vc = tx.intern("Value");
    let a = CellAddr::row(sk, rk, vc);
    let t = tx.intern(v);
    tx.set_constant(sheet, &a, Value::Text(t), Some(Unit::Str))?;
    eng.recalc_cells(tx, &[(sheet, a)])?;
    Ok(())
}

/// after the text of card `s` was edited: when its fields are gone (typed over), its lines go
/// into the shape data (the first line Name, the rest Title) and the text shows the fields
/// again ("{fld 0}\n{cp 1}{fld 1}" as the stencil's cards) -> whether it did.  A card whose text
/// never had fields (Staff) keeps its text
pub fn text_edited(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) -> Result<bool, EditError> {
    if !is_own_card(tx.doc(), s) {
        return Ok(false);
    }
    let Some(k) = kind(tx.doc(), s) else { return Ok(false) };
    if k == Kind::Staff {
        return Ok(false);
    }
    let fk = SecKey::one(names::FIELD);
    let fields = tx.doc().section_rows(SheetRef::Shape(s), fk).len();
    if fields < 2 {
        return Ok(false);
    }
    let text = tx.doc().shape(s).and_then(|x| x.text().cloned()).unwrap_or_default();
    if text.items.iter().any(|i| matches!(i, TextItem::Field(_))) {
        return Ok(false);
    }
    let plain: String = text.items.iter().filter_map(|i| if let TextItem::Chars(c) = i { Some(&**c) } else { None }).collect();
    let mut lines = plain.split(['\n', '\r', '\u{2028}']).map(str::trim).filter(|l| !l.is_empty());
    let name = lines.next().unwrap_or("");
    let title: Vec<&str> = lines.collect();
    set_field(tx, eng, s, "Name", name)?;
    set_field(tx, eng, s, "Title", &title.join(" "))?;
    let t = crate::field::marked("{fld 0}\n{cp 1}{fld 1}");
    ops::set_text(tx, eng, s, t)?;
    Ok(true)
}

/// the text a card shows (fields included): "Name\nTitle"
pub fn shown(doc: &Document, s: ShapeRef) -> String {
    crate::field::plain(doc, s)
}

/// Optimal an Seite anpassen: the chart of the page moved to the middle of the page, the page
/// grown where it does not hold it (layout::enlarge_page, a margin of 10 mm) -> whether
/// anything moved
pub fn fit_to_page(tx: &mut Transaction, eng: &mut Engine, page: PageRef) -> Result<bool, EditError> {
    let owner = Owner::Page(page);
    let ch = chart(tx.doc(), owner);
    let mut all: Vec<ShapeRef> = ch.cards.clone();
    all.extend(ch.line.values().copied());
    all.extend(ch.others.iter().map(|o| o.line));
    let Some(b) = ops::bounds(tx.doc(), &all) else { return Ok(false) };
    let k = crate::pagesetup::scale(tx.doc(), page);
    let margin = 10.0 * MM / if k > EPS { k } else { 1.0 };
    layout::enlarge_page(tx, eng, page, margin)?;
    let b = ops::bounds(tx.doc(), &all).unwrap_or(b);
    let [w, h] = crate::pagesetup::size(tx.doc(), page);
    let d = [(w - (b[2] - b[0])) * 0.5 - b[0], (h - (b[3] - b[1])) * 0.5 - b[1]];
    if d[0].abs() <= 1e-6 && d[1].abs() <= 1e-6 {
        return Ok(false);
    }
    let moves: Vec<(ShapeRef, [f64; 2])> = ch.cards.iter().map(|&c| (c, d)).collect();
    let moved = layout::move_nodes(tx, eng, owner, &moves)?;
    layout::reroute(tx, eng, owner, &moved, layout::Routing::Follow, false)?;
    Ok(true)
}

/// the picture subshape of a card (User.JFD_OrgPhoto)
pub const PHOTO_MARK: &str = "JFD_OrgPhoto";

/// a photo's width : height (User cell of the picture): its size in the slot, also after it was
/// hidden
pub const PHOTO_ASPECT: &str = "JFD_OrgPhotoAspect";

/// the photos inside a card (its subshapes marked User.JFD_OrgPhoto)
pub fn photos(doc: &Document, card: ShapeRef) -> Vec<ShapeRef> {
    doc.shape(card).map_or_else(Vec::new, |s| s.children().filter(|&c| user_num(doc, c, PHOTO_MARK).is_some_and(|v| v != 0.0)).collect())
}

/// Bild einfügen / ändern: the picture `bytes` (PNG, JPEG, GIF; ops::probe_picture) into the
/// photo slot of `card` -- the square left in the card the stencil's cards draw from their
/// User cells PL, Pad, PS (a card without them: a square of its height at its left) -- as a
/// subshape (groups::add_to_group), its aspect kept, a photo there before replaced, the frame
/// shown -> the picture.  In a card with those cells it follows the slot (the card form, the
/// card's size) and hides with the frame (JFD_ShowPhoto)
pub fn set_photo(tx: &mut Transaction, eng: &mut Engine, card: ShapeRef, bytes: &[u8]) -> Result<ShapeRef, EditError> {
    if visio_kind(tx.doc(), card).is_some() {
        return Err(EditError::Invalid);
    }
    let info = ops::probe_picture(bytes).ok_or(EditError::Invalid)?;
    remove_photo(tx, eng, card)?;
    show_photo(tx, eng, &[card], true)?;
    let f = ops::frame(tx.doc(), card);
    let side = user_num(tx.doc(), card, "PS").unwrap_or(f.h.abs() * 0.8).max(EPS);
    let pad = user_num(tx.doc(), card, "Pad").unwrap_or(f.h.abs() * 0.1);
    let left = user_num(tx.doc(), card, "PL").unwrap_or(pad);
    // (JD49) the slot's bottom: User.PB in the cards of the styles, Pad in SH-049's
    let pad = user_num(tx.doc(), card, "PB").unwrap_or(pad);
    let (pw, ph) = (f64::from(info.w.max(1)), f64::from(info.h.max(1)));
    let k = if pw >= ph { side / pw } else { side / ph };
    let size = [pw * k, ph * k];
    let centre = f.at([left + side * 0.5, pad + side * 0.5]);
    let owner = card.owner;
    let pic = ops::new_picture(tx, eng, owner, bytes, info.format, centre, size)?;
    tx.set_user(SheetRef::Shape(pic), PHOTO_MARK, Value::Num(1.0), Some(Unit::Bool))?;
    tx.set_user(SheetRef::Shape(pic), PHOTO_ASPECT, Value::Num(pw / ph), None)?;
    crate::groups::add_to_group(tx, eng, card, &[pic])?;
    photo_in_slot(tx, card, pic)?;
    tx.set_user(SheetRef::Shape(card), HAS_PHOTO, Value::Num(1.0), Some(Unit::Bool))?;
    let mut sheets = Vec::new();
    push_tree(tx.doc(), card, &mut sheets);
    eng.recalc(tx, &sheets)?;
    Ok(pic)
}

// the photo `pic` of `card` bound to the card's photo slot (User cells PS, PL and PB, else Pad):
// the size from the slot's side and the picture's aspect (0 wide and high while JFD_ShowPhoto is
// off), the pin in the slot's middle; a card without the cells keeps the group's proportional
// formulas.  The caller recalculates
fn photo_in_slot(tx: &mut Transaction, card: ShapeRef, pic: ShapeRef) -> Result<(), EditError> {
    let has = |n: &str| user_num(tx.doc(), card, n).is_some();
    let Some(id) = tx.doc().shape(card).map(|s| s.id()).filter(|_| has("PS") && has("PL") && has("Pad") && has(PHOTO)) else { return Ok(()) };
    let bottom = if has("PB") { "PB" } else { "Pad" };
    let a = user_num(tx.doc(), pic, PHOTO_ASPECT).filter(|a| a.is_finite() && *a > EPS).unwrap_or(1.0);
    let (kw, kh) = if a >= 1.0 { (1.0, 1.0 / a) } else { (a, 1.0) };
    let sheet = SheetRef::Shape(pic);
    let u = |n: &str| alloc::format!("Sheet.{id}!User.{n}");
    for (cell, f) in [
        (names::WIDTH, alloc::format!("IF({},{}*{kw},0)", u(PHOTO), u("PS"))),
        (names::HEIGHT, alloc::format!("IF({},{}*{kh},0)", u(PHOTO), u("PS"))),
        (names::PIN_X, alloc::format!("{}+{}*0.5", u("PL"), u("PS"))),
        (names::PIN_Y, alloc::format!("{}+{}*0.5", u(bottom), u("PS"))),
    ] {
        tx.set_formula(sheet, &CellAddr::single(cell), &f)?;
    }
    Ok(())
}

/// Bild löschen: the photos of `card` deleted, the frame hidden -> whether there were any
pub fn remove_photo(tx: &mut Transaction, eng: &mut Engine, card: ShapeRef) -> Result<bool, EditError> {
    let old = photos(tx.doc(), card);
    if !old.is_empty() {
        tx.delete_shapes(&old)?;
        tx.set_user(SheetRef::Shape(card), HAS_PHOTO, Value::Num(0.0), Some(Unit::Bool))?;
        show_photo(tx, eng, &[card], false)?;
    }
    Ok(!old.is_empty())
}

/// a plain card text as it stands in a master ("{fld 0}\n{cp 1}{fld 1}")
pub fn card_text() -> Text {
    crate::field::marked("{fld 0}\n{cp 1}{fld 1}")
}

// ---------------------------------------------------------------- markers, teams, kinds

/// a master that becomes cards when it is dropped (User.JFD_OrgExpand: "Three", "Multiple")
pub const EXPAND: &str = "JFD_OrgExpand";

/// what a dropped marker becomes
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Expand {
    /// Drei Positionen: a manager with three positions
    Three,
    /// Mehrere Shapes: as many cards of a kind as the user asks for
    Multiple,
}

/// the marker a shape is (User.JFD_OrgExpand), None for other shapes
pub fn expand_of(doc: &Document, s: ShapeRef) -> Option<Expand> {
    if doc.shape(s).is_none_or(|x| x.is_deleted()) {
        return None;
    }
    let v = user_text(doc, s, EXPAND)?;
    let v = v.trim();
    if v.eq_ignore_ascii_case("Three") {
        Some(Expand::Three)
    } else if v.eq_ignore_ascii_case("Multiple") {
        Some(Expand::Multiple)
    } else {
        None
    }
}

// an instance of master `m` around page point `at`, its values computed
fn place_card(tx: &mut Transaction, eng: &mut Engine, page: PageRef, m: MasterRef, at: [f64; 2], lang: usize) -> Result<ShapeRef, EditError> {
    let s = instance::place(tx, page, m, at[0], at[1], lang)?;
    let mut sheets = Vec::new();
    push_tree(tx.doc(), s, &mut sheets);
    eng.recalc(tx, &sheets)?;
    Ok(s)
}

/// Drei Positionen, Mehrere Shapes: `n` new cards of master `member` (a master of the drawing)
/// reporting to a new card of master `head` around page point `at` -- which reports to `over`
/// when given -- or, without `head`, to `over` itself; the new cards go after the leader's
/// subordinates, its tree is laid out -> the new cards, the head first.  Invalid without `head`
/// and `over`
#[allow(clippy::too_many_arguments)]
pub fn add_team(tx: &mut Transaction, eng: &mut Engine, page: PageRef, at: [f64; 2], over: Option<ShapeRef>, head: Option<MasterRef>, member: MasterRef, n: usize, src: LineFrom<'_>, lang: usize) -> Result<Vec<ShapeRef>, EditError> {
    let owner = Owner::Page(page);
    let mut made = Vec::new();
    let leader = match head {
        Some(m) => {
            let h = place_card(tx, eng, page, m, at, lang)?;
            made.push(h);
            if let Some(o) = over {
                subordinate(tx, eng, owner, h, o, src, false)?;
            }
            h
        }
        None => over.filter(|&o| is_card(tx.doc(), o)).ok_or(EditError::Invalid)?,
    };
    // after the last subordinate in the order (right of it, below it), else in a row below
    let lf = ops::frame(tx.doc(), leader);
    let (lw, lh) = (lf.w.abs().max(EPS), lf.h.abs().max(EPS));
    let last = chart(tx.doc(), owner).subs(leader).last().copied();
    let horizontal = arrangement(tx.doc(), leader).horizontal();
    for k in 0..n {
        let p = match last {
            Some(l) => {
                let c = ops::frame(tx.doc(), l).centre();
                let d = (k + 1) as f64;
                if horizontal {
                    [c[0] + lw * 1.25 * d, c[1]]
                } else {
                    [c[0], c[1] - lh * 1.5 * d]
                }
            }
            None => {
                let c = lf.centre();
                [c[0] + (k as f64 - (n as f64 - 1.0) * 0.5) * lw * 1.25, c[1] - lh * 2.0]
            }
        };
        let s = place_card(tx, eng, page, member, p, lang)?;
        subordinate(tx, eng, owner, s, leader, src, false)?;
        made.push(s);
    }
    let opts = Opts::from_page(tx.doc(), page);
    let ch = chart(tx.doc(), owner);
    if visio_tree(tx.doc(), &ch, leader) {
        // a tree of Visio's keeps its places: the new team beside the others, laid out in itself
        // (under its own new head), else the new cards one after the other
        let before = |made: &[ShapeRef]| {
            let mut c = ch.clone();
            c.cards.retain(|s| !made.contains(s));
            for v in c.subordinates.values_mut() {
                v.retain(|s| !made.contains(s));
            }
            c.subordinates.retain(|_, v| !v.is_empty());
            c
        };
        match (head, over) {
            (Some(_), Some(o)) => {
                relayout(tx, eng, owner, &[leader], &opts)?;
                settle(tx, eng, owner, &before(&made), leader, &made, o, &opts)?;
            }
            _ => {
                for (i, &s) in made.iter().enumerate() {
                    let mut c = before(&made[i..]);
                    // the ones put in place already count where they are now, in their order
                    if let Some(v) = c.subordinates.get_mut(&leader) {
                        v.retain(|x| !made.contains(x));
                        v.extend(&made[..i]);
                    } else if i > 0 {
                        c.subordinates.insert(leader, made[..i].to_vec());
                    }
                    settle(tx, eng, owner, &c, s, &[s], leader, &opts)?;
                }
            }
        }
        return Ok(made);
    }
    relayout(tx, eng, owner, &[ch.root_of(leader)], &opts)?;
    Ok(made)
}

// the value of a User cell (inherited or local)
fn user_value(doc: &Document, s: ShapeRef, name: &str) -> Option<Value> {
    let r = doc.user_cells(SheetRef::Shape(s)).into_iter().find(|r| r.name().is_some_and(|n| n.eq_ignore_ascii_case(name)))?;
    Some(r.get("Value").value()).filter(|v| !matches!(v, Value::Absent))
}

/// Positionstyp ändern: `cards` replaced by instances of master `m` of the drawing
/// (replace::replace: place, size, text, shape data, format and glue stay -- so does the tree),
/// keeping what the organization chart keeps on a card and replace leaves behind: the
/// arrangement, the card style, the photo frame and photo, hidden subordinates (User.JFD_OrgLayout,
/// JFD_OrgStyle, JFD_ShowPhoto, JFD_OrgCollapsed, JFD_OrgLayers) and the photos -> the new
/// cards (a card the master cannot replace stays as it is and is left out)
pub fn set_kind(tx: &mut Transaction, eng: &mut Engine, cards: &[ShapeRef], m: MasterRef, lang: usize) -> Result<Vec<ShapeRef>, EditError> {
    replace_cards(tx, eng, cards, &|_| Some(m), lang, false)
}

/// (JD49) Organigramm › Shapes, a style: `cards` replaced by the masters of the drawing `masters`
/// gives for their kinds (a kind it has none for: Position's, else any; the card keeps its kind in
/// User.JFD_OrgKind) -- the same replacement as set_kind, so the tree, the data, the photos and the
/// places stay; the photo frame only on a card that holds a photo (else the new style's own: a
/// style whose mark is the photo's place shows its placeholder) -> the new cards.  Visio's cards and
/// cards already in that style (`design`, same_design) are left out
pub fn set_design(tx: &mut Transaction, eng: &mut Engine, cards: &[ShapeRef], masters: &BTreeMap<Kind, MasterRef>, design: &str, lang: usize) -> Result<Vec<ShapeRef>, EditError> {
    let pick = |k: Kind| masters.get(&k).or_else(|| masters.get(&Kind::Position)).or_else(|| masters.values().next()).copied();
    let todo: Vec<ShapeRef> = cards.iter().copied().filter(|&c| is_own_card(tx.doc(), c) && !same_design(&self::design(tx.doc(), c), design)).collect();
    replace_cards(tx, eng, &todo, &pick, lang, true)
}

// set_kind and set_design: every card of ours among `cards` replaced by the master `pick` gives
// for its kind (None: it stays); `style` (a style's switch): the photo frame stays only on a card
// that holds a photo, and the card keeps its kind when the master is another kind's
fn replace_cards(tx: &mut Transaction, eng: &mut Engine, cards: &[ShapeRef], pick: &dyn Fn(Kind) -> Option<MasterRef>, lang: usize, style: bool) -> Result<Vec<ShapeRef>, EditError> {
    const KEEP: [&str; 6] = [LAYOUT, STYLE, PHOTO, HAS_PHOTO, COLLAPSED, LAYERS];
    let mut out = Vec::new();
    for &c in cards {
        if !is_own_card(tx.doc(), c) {
            continue;
        }
        let Some(k) = kind(tx.doc(), c) else { continue };
        let Some(m) = pick(k) else { continue };
        let has_photo = user_num(tx.doc(), c, HAS_PHOTO).is_some_and(|v| v != 0.0);
        let keep: Vec<(&str, Value)> = KEEP.iter().filter(|&&n| !(style && n == PHOTO && !has_photo)).filter_map(|&n| user_value(tx.doc(), c, n).map(|v| (n, v))).collect();
        // the photos out of the card while it is replaced (replace leaves subshapes behind)
        let pics = photos(tx.doc(), c);
        let pics = if pics.is_empty() { pics } else { crate::groups::remove_from_group(tx, eng, &pics)? };
        // what JD20 and JD22 keep on a shape: alternative text, QuickInfo, reading order (the
        // comments and bound rows come with replace)
        let alt = crate::a11y::alt_text(tx.doc(), SheetRef::Shape(c));
        let (tip, nav) = (crate::a11y::comment(tx.doc(), c), crate::navorder::value(tx.doc(), c));
        let new = crate::replace::replace(tx, eng, &[c], m, lang)?;
        let Some(&n) = new.first() else {
            if !pics.is_empty() {
                crate::groups::add_to_group(tx, eng, c, &pics)?;
                for &p in &pics {
                    photo_in_slot(tx, c, p)?;
                }
                let mut sheets = Vec::new();
                push_tree(tx.doc(), c, &mut sheets);
                eng.recalc(tx, &sheets)?;
            }
            continue;
        };
        if crate::a11y::alt_text(tx.doc(), SheetRef::Shape(n)) != alt {
            crate::a11y::set_alt_text(tx, SheetRef::Shape(n), &alt.title, &alt.description)?;
        }
        if crate::a11y::comment(tx.doc(), n) != tip {
            crate::a11y::set_comment(tx, n, &tip)?;
        }
        if let Some(v) = nav.filter(|v| crate::navorder::value(tx.doc(), n) != Some(*v)) {
            crate::navorder::set_value(tx, n, v)?;
        }
        for (name, v) in keep {
            if user_value(tx.doc(), n, name) != Some(v) {
                let unit = match name {
                    PHOTO | HAS_PHOTO | COLLAPSED => Some(Unit::Bool),
                    LAYERS => Some(Unit::Str),
                    _ => None,
                };
                tx.set_user(SheetRef::Shape(n), name, v, unit)?;
            }
        }
        // a style without a master of the card's kind: the card still says what it is
        if style && kind(tx.doc(), n) != Some(k) {
            let v = tx.intern(k.name_u());
            tx.set_user(SheetRef::Shape(n), KIND, Value::Text(v), Some(Unit::Str))?;
        }
        if !pics.is_empty() {
            crate::groups::add_to_group(tx, eng, n, &pics)?;
            for &p in &pics {
                photo_in_slot(tx, n, p)?;
            }
        }
        let mut sheets = Vec::new();
        push_tree(tx.doc(), n, &mut sheets);
        eng.recalc(tx, &sheets)?;
        out.push(n);
    }
    Ok(out)
}
