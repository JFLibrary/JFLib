// tests of named connection points (cargo test -p jflib-diagram-core --lib named)
//
//   1. a shape with the rows Top, Left, Right, Bottom: numbers, glue with names in formulas and
//      Connect entries (as Visio 16 writes them), following, another point, let go, undo
//   2. an instance: inherited rows, one with a Del mark, rows of its own; a Connect entry read by its
//      name, not by ToPart
//   3. mixed: named rows of an instance in place of its master's numbered ones (also when it is
//      detached and resized); rows of both kinds in one sheet
//   4. the connection point tool, anchors, control points; a row taken out
//   5. Shape ändern: the point of the same name
//
// Every document is built here; nothing is read from files.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::formula::Engine;
use crate::glue::{self, connection_points, connection_rows, glued, End, Target};
use crate::pointglue::{self, Anchor};
use crate::{
    names, Cell, CellAddr, Connect, DocKind, Document, EditError, Formula, Master, MasterHeader, Owner, Page, PageHeader, PageRef, Row,
    RowKey, SecKey, Section, ShapeData, ShapeKind, ShapeRef, Sheet, SheetRef, Transaction, Unit, Value,
};

const FOUR: [(&str, f64, f64); 4] = [("Top", 0.5, 1.0), ("Left", 0.0, 0.5), ("Right", 1.0, 0.5), ("Bottom", 0.5, 0.0)];

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + b.abs())
}

macro_rules! assert_pt {
    ($a:expr, $b:expr) => {{
        let (a, b): ([f64; 2], [f64; 2]) = ($a, $b);
        assert!(close(a[0], b[0]) && close(a[1], b[1]), "{} = {:?}, not {:?}", stringify!($a), a, b);
    }};
}

struct Fx {
    doc: Document,
    page: PageRef,
    owner: Owner,
    eng: Engine,
}

fn fx() -> Fx {
    let mut doc = Document::new(DocKind::Drawing);
    let page = doc.insert_page(Page::new(PageHeader { id: 0, ..PageHeader::default() })).unwrap();
    Fx { doc, page, owner: Owner::Page(page), eng: Engine::new() }
}

fn cnum(doc: &mut Document, name: &str, v: f64) -> Cell {
    Cell::constant(doc.intern(name), Value::Num(v), None)
}

fn cf(doc: &mut Document, name: &str, f: &str, v: f64) -> Cell {
    let (n, f) = (doc.intern(name), doc.intern(f));
    Cell { name: n, value: Value::Num(v), formula: Formula::Expr(f), unit: None, error: None, stale: false }
}

fn point(doc: &mut Document, key: RowKey, fx: f64, fy: f64) -> Row {
    let mut r = Row::new(key);
    r.cells = vec![cf(doc, "X", &alloc::format!("Width*{fx}"), 2.0 * fx), cf(doc, "Y", &alloc::format!("Height*{fy}"), fy), cnum(doc, "Type", 0.0)];
    r
}

fn named(doc: &mut Document, list: &[(&str, f64, f64)]) -> Section {
    let mut con = Section::new(SecKey::one(names::CONNECTION));
    for (n, fx, fy) in list {
        let key = RowKey::Named(doc.intern(n));
        let r = point(doc, key, *fx, *fy);
        con.rows.push(r);
    }
    con
}

// a 2 x 1 box: transform and Geometry cells
fn boxed(doc: &mut Document, at: [f64; 2]) -> ShapeData {
    let mut d = ShapeData::new(ShapeKind::Shape);
    d.sheet.cells = vec![
        cnum(doc, "PinX", at[0]),
        cnum(doc, "PinY", at[1]),
        cnum(doc, "Width", 2.0),
        cnum(doc, "Height", 1.0),
        cf(doc, "LocPinX", "Width*0.5", 1.0),
        cf(doc, "LocPinY", "Height*0.5", 0.5),
        cnum(doc, "Angle", 0.0),
    ];
    let mut geo = Section::new(SecKey::one(names::GEOMETRY));
    geo.ix_written = true;
    for (i, (x, y)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)].into_iter().enumerate() {
        let mut r = Row::new(RowKey::Index(i as u32 + 1));
        r.kind = Some(if i == 0 { names::MOVE_TO } else { names::LINE_TO });
        r.cells = vec![cf(doc, "X", &alloc::format!("Width*{x}"), 2.0 * x), cf(doc, "Y", &alloc::format!("Height*{y}"), y)];
        geo.rows.push(r);
    }
    d.sheet.sections.push(geo);
    d
}

impl Fx {
    fn insert(&mut self, id: u32, d: ShapeData) -> ShapeRef {
        let slot = self.doc.page_mut(self.page).unwrap().shapes.insert(None, id, d).unwrap();
        ShapeRef { owner: self.owner, slot }
    }

    // a box with the four named points
    fn four(&mut self, id: u32, at: [f64; 2]) -> ShapeRef {
        let mut d = boxed(&mut self.doc, at);
        let con = named(&mut self.doc, &FOUR);
        d.sheet.sections.push(con);
        self.insert(id, d)
    }

    // a master with this Connection section, and an instance of it with a section of its own
    fn master(&mut self, id: u32, con: Section) {
        let mut d = boxed(&mut self.doc, [1.0, 0.5]);
        d.sheet.sections.push(con);
        let mut m = Master::new(MasterHeader { id, ..MasterHeader::default() });
        m.shapes.insert(None, 5, d).unwrap();
        self.doc.insert_master(m).unwrap();
    }

    fn instance(&mut self, id: u32, master: u32, at: [f64; 2], con: Option<Section>) -> ShapeRef {
        let mut d = ShapeData::new(ShapeKind::Shape);
        d.header.master = Some(master);
        d.sheet.cells = vec![cnum(&mut self.doc, "PinX", at[0]), cnum(&mut self.doc, "PinY", at[1])];
        d.sheet.sections.extend(con);
        self.insert(id, d)
    }

    fn edit<R>(&mut self, f: impl FnOnce(&mut Transaction, &mut Engine) -> Result<R, EditError>) -> R {
        let before = dump(&self.doc, self.owner);
        let mut tx = self.doc.transaction("test");
        let r = f(&mut tx, &mut self.eng).expect("edit");
        // every edit undoes and redoes as a whole
        if let Some(mut c) = tx.commit() {
            let after = dump(&self.doc, self.owner);
            assert!(c.undo(&mut self.doc));
            assert!(dump(&self.doc, self.owner) == before, "undo");
            assert!(c.redo(&mut self.doc));
            assert!(dump(&self.doc, self.owner) == after, "redo");
        }
        r
    }

    fn connector(&mut self, begin: ([f64; 2], Target), end: ([f64; 2], Target)) -> ShapeRef {
        let owner = self.owner;
        self.edit(|tx, eng| glue::new_connector(tx, eng, owner, begin, end))
    }

    // a single cell changed as a gesture does it; what is glued to the shape is updated
    fn set(&mut self, s: ShapeRef, cell: &str, v: f64) {
        let owner = self.owner;
        self.edit(|tx, eng| {
            let a = tx.single(cell);
            tx.set_length(SheetRef::Shape(s), &a, v, Unit::Inches)?;
            eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)])?;
            let deps = glue::dependents(tx.doc(), owner, &[s]);
            glue::update(tx, eng, &deps)
        });
    }

    fn formula(&self, s: ShapeRef, a: &CellAddr) -> String {
        match self.doc.resolve(SheetRef::Shape(s), a).formula() {
            Formula::Expr(f) => String::from(self.doc.str(f)),
            _ => String::new(),
        }
    }

    fn cell(&self, s: ShapeRef, cell: &str) -> String {
        self.formula(s, &CellAddr::single(self.doc.sym(cell).expect(cell)))
    }

    fn end(&self, s: ShapeRef, e: usize) -> [f64; 2] {
        let (b, z) = glue::ends(&self.doc, s).unwrap();
        [b, z][e]
    }

    // the Connect entries: from sheet and cell, to sheet and cell, ToPart
    fn connects(&self) -> Vec<(u32, String, u32, String, i32)> {
        let s = |x: Option<crate::Sym>| String::from(x.map_or("", |x| self.doc.str(x)));
        let list = &self.doc.page(self.page).unwrap().connects;
        list.iter().map(|c| (c.from_sheet, s(c.from_cell), c.to_sheet, s(c.to_cell), c.to_part.unwrap_or(-1))).collect()
    }

    fn id(&self, s: ShapeRef) -> u32 {
        self.doc.shape(s).unwrap().id()
    }

    // the points as (number, key as formulas write it)
    fn rows(&self, s: ShapeRef) -> Vec<(u32, String)> {
        connection_rows(&self.doc, s).into_iter().map(|(n, k)| (n, glue::point_cells(&self.doc, k)[0].clone())).collect()
    }

    fn at(&self, s: ShapeRef, row: u32) -> [f64; 2] {
        connection_points(&self.doc, s).into_iter().find(|p| p.row == row).unwrap().at
    }
}

type Dump = (Vec<(u32, Sheet)>, Vec<Connect>);

fn dump(doc: &Document, owner: Owner) -> Dump {
    let Owner::Page(p) = owner else { return (Vec::new(), Vec::new()) };
    let shapes = doc.all_shapes(owner).map(|s| doc.shape(s).unwrap()).map(|s| (s.id(), s.sheet().clone())).collect();
    (shapes, doc.page(p).unwrap().connects.clone())
}

fn list(rows: &[(u32, &str)]) -> Vec<(u32, String)> {
    rows.iter().map(|(n, t)| (*n, String::from(*t))).collect()
}

fn to(shape: ShapeRef, row: u32) -> Target {
    Target::Point { shape, row }
}

// ---- 1. a shape with named points

#[test]
fn named_points_glue_as_visio_writes_them() {
    let mut f = fx();
    let a = f.four(1, [2.0, 8.5]);
    let b = f.four(2, [6.0, 8.5]);
    assert_eq!(f.rows(a), list(&[(0, "Connections.Top.X"), (1, "Connections.Left.X"), (2, "Connections.Right.X"), (3, "Connections.Bottom.X")]));
    assert_pt!(f.at(a, 2), [3.0, 8.5]);
    // Begin on Right of one, End on Left of the other
    let c = f.connector(([3.0, 8.5], to(a, 2)), ([5.0, 8.5], to(b, 1)));
    for cell in ["BeginX", "BeginY"] {
        assert_eq!(f.cell(c, cell), "PAR(PNT(Sheet.1!Connections.Right.X,Sheet.1!Connections.Right.Y))");
    }
    for cell in ["EndX", "EndY"] {
        assert_eq!(f.cell(c, cell), "PAR(PNT(Sheet.2!Connections.Left.X,Sheet.2!Connections.Left.Y))");
    }
    assert_eq!(f.cell(c, "BegTrigger"), "_XFTRIGGER(Sheet.1!EventXFMod)");
    let id = f.id(c);
    let right = (id, String::from("BeginX"), 1, String::from("Connections.Right.X"), 102);
    let left = (id, String::from("EndX"), 2, String::from("Connections.Left.X"), 101);
    assert_eq!(f.connects(), vec![right, left.clone()]);
    assert_eq!(glued(&f.doc, c), [to(a, 2), to(b, 1)]);
    // it follows a move and a resize
    f.set(a, "PinY", 9.5);
    assert_pt!(f.end(c, 0), [3.0, 9.5]);
    f.set(a, "Width", 3.0);
    assert_pt!(f.end(c, 0), [3.5, 9.5]);
    assert_pt!(f.end(c, 1), [5.0, 8.5]);
    // another point of the same shape
    let top = f.at(a, 0);
    f.edit(|tx, eng| glue::glue(tx, eng, c, End::Begin, top, to(a, 0)));
    assert_eq!(f.cell(c, "BeginX"), "PAR(PNT(Sheet.1!Connections.Top.X,Sheet.1!Connections.Top.Y))");
    assert_eq!(f.connects(), vec![left.clone(), (id, String::from("BeginX"), 1, String::from("Connections.Top.X"), 100)]);
    assert_pt!(f.end(c, 0), [2.0, 10.0]);
    // let go: constants, one entry left
    f.edit(|tx, eng| glue::glue(tx, eng, c, End::Begin, [4.0, 4.0], Target::None));
    assert_eq!(f.cell(c, "BeginX"), "");
    assert_eq!(f.connects(), vec![left]);
    // the other shape goes: the end stays where it is
    let owner = f.owner;
    f.edit(|tx, eng| {
        glue::detach(tx, eng, owner, &[b])?;
        tx.delete_shapes(&[b])
    });
    assert_eq!((f.cell(c, "EndX"), f.connects().len()), (String::new(), 0));
    assert_pt!(f.end(c, 1), [5.0, 8.5]);
    let mut tx = f.doc.transaction("no such point");
    assert_eq!(glue::glue(&mut tx, &mut f.eng, c, End::End, [0.0, 0.0], to(a, 4)), Err(EditError::NoRow));
}

#[test]
fn named_points_have_directions_and_kinds() {
    let mut f = fx();
    let mut d = boxed(&mut f.doc, [2.0, 2.0]);
    let mut con = named(&mut f.doc, &FOUR[2..3]);
    let more = [cnum(&mut f.doc, "DirX", -1.0), cnum(&mut f.doc, "DirY", 0.0)];
    con.rows[0].cells.extend(more);
    con.rows[0].cells[2].value = Value::Num(2.0);
    d.sheet.sections.push(con);
    let s = f.insert(1, d);
    let p = connection_points(&f.doc, s)[0];
    assert_eq!((p.row, p.dir, p.kind), (0, Some([-1.0, 0.0]), 2));
}

// ---- 2. inherited, deleted, own rows

// what Visio writes for an instance whose "Left" was deleted and whose "Top" was moved
fn without_left(f: &mut Fx) -> Section {
    let mut own = Section::new(SecKey::one(names::CONNECTION));
    let mut top = Row::new(RowKey::Named(f.doc.intern("Top")));
    top.cells = vec![cf(&mut f.doc, "X", "Width*0.4", 0.8)];
    let mut left = Row::new(RowKey::Named(f.doc.intern("Left")));
    left.del = true;
    own.rows = vec![top, left];
    own
}

#[test]
fn named_points_inherited_deleted_and_own() {
    let mut f = fx();
    let con = named(&mut f.doc, &FOUR);
    f.master(2, con);
    let plain = f.instance(1, 2, [2.0, 8.0], None);
    let extra = named(&mut f.doc, &[("Extra", 0.25, 1.0)]);
    let more = f.instance(2, 2, [6.0, 8.0], Some(extra));
    let own = without_left(&mut f);
    let less = f.instance(3, 2, [2.0, 4.0], Some(own));
    assert_eq!(f.rows(plain).len(), 4);
    // the master's rows first, then the instance's own
    assert_eq!(f.rows(more)[4], (4, String::from("Connections.Extra.X")));
    // a deleted row does not count
    assert_eq!(f.rows(less), list(&[(0, "Connections.Top.X"), (1, "Connections.Right.X"), (2, "Connections.Bottom.X")]));
    assert_pt!(f.at(less, 0), [1.8, 4.5]);
    assert_pt!(f.at(less, 1), [3.0, 4.0]);
    let c = f.connector(([5.5, 8.5], to(more, 4)), ([3.0, 4.0], to(less, 1)));
    let id = f.id(c);
    assert_eq!(
        f.connects(),
        vec![(id, String::from("BeginX"), 2, String::from("Connections.Extra.X"), 104), (id, String::from("EndX"), 3, String::from("Connections.Right.X"), 101)]
    );
    f.set(less, "PinX", 3.0);
    assert_pt!(f.end(c, 1), [4.0, 4.0]);
    f.set(more, "PinX", 7.0);
    assert_pt!(f.end(c, 0), [6.5, 8.5]);
}

#[test]
fn named_points_are_read_by_their_name() {
    let mut f = fx();
    let a = f.four(1, [2.0, 8.5]);
    let c = f.connector(([3.0, 8.5], to(a, 2)), ([8.0, 2.0], Target::None));
    let with = |f: &mut Fx, cell: &str, part: Option<i32>| {
        let cell = f.doc.intern(cell);
        let k = &mut f.doc.page_mut(f.page).unwrap().connects[0];
        (k.to_cell, k.to_part) = (Some(cell), part);
        glued(&f.doc, c)[0]
    };
    // another ToPart, none, a cell without .X, a name the shape does not have
    assert_eq!(with(&mut f, "Connections.Right.X", Some(103)), to(a, 2));
    assert_eq!(with(&mut f, "Connections.Bottom.X", None), to(a, 3));
    assert_eq!(with(&mut f, "Connections.Left", Some(100)), to(a, 1));
    assert_eq!(with(&mut f, "Connections.West.X", Some(101)), Target::None);
    // numbered entries as before, by their place in a named section (Visio reads them so)
    assert_eq!(with(&mut f, "Connections.X2", Some(101)), to(a, 1));
    assert_eq!(with(&mut f, "Connections.X4", None), to(a, 3));
    assert_eq!(with(&mut f, "Connections.Y4", Some(103)), to(a, 3));
    // a row may be called X1
    let k = f.doc.intern("X1");
    f.edit(|tx, _| tx.add_row(SheetRef::Shape(a), SecKey::one(names::CONNECTION), Some(RowKey::Named(k)), None).map(|_| ()));
    assert_eq!(with(&mut f, "Connections.X1.X", Some(104)), to(a, 4));
}

// ---- 3. mixed

#[test]
fn named_points_in_place_of_a_masters_numbered_ones() {
    let mut f = fx();
    let mut con = Section::new(SecKey::one(names::CONNECTION));
    con.rows = vec![point(&mut f.doc, RowKey::Index(0), 0.0, 0.5), point(&mut f.doc, RowKey::Index(1), 1.0, 0.5)];
    f.master(3, con);
    // as Visio writes an instance that got the named point "Extra"
    let own = named(&mut f.doc, &[("Row_1", 0.0, 0.5), ("Row_2", 1.0, 0.5), ("Extra", 0.5, 1.0)]);
    let s = f.instance(4, 3, [2.0, 4.0], Some(own));
    let want = list(&[(0, "Connections.Row_1.X"), (1, "Connections.Row_2.X"), (2, "Connections.Extra.X")]);
    assert_eq!(f.rows(s), want);
    let c = f.connector(([3.0, 4.0], to(s, 1)), ([2.0, 4.5], to(s, 2)));
    assert_eq!(f.cell(c, "BeginX"), "PAR(PNT(Sheet.4!Connections.Row_2.X,Sheet.4!Connections.Row_2.Y))");
    assert_eq!(f.connects().iter().map(|k| k.4).collect::<Vec<_>>(), vec![101, 102]);
    // a new size computes no cell of the master's rows here: still three rows of its own
    f.set(s, "Width", 4.0);
    assert_eq!(f.rows(s), want);
    assert_pt!(f.end(c, 0), [4.0, 4.0]);
    let count = |f: &Fx| f.doc.sheet(SheetRef::Shape(s)).unwrap().section(SecKey::one(names::CONNECTION)).unwrap().rows.len();
    assert_eq!(count(&f), 3);
    // and detached from its master it keeps just them
    f.edit(|tx, _| crate::instance::detach(tx, s));
    assert_eq!((f.rows(s), count(&f)), (want, 3));
    // one named row alone: the master's are gone (Visio reads such a file so)
    let own = named(&mut f.doc, &[("Extra", 0.5, 1.0)]);
    let one = f.instance(15, 3, [2.0, 1.0], Some(own));
    assert_eq!(f.rows(one), list(&[(0, "Connections.Extra.X")]));
    let two = f.instance(16, 3, [6.0, 1.0], None);
    assert_eq!(f.rows(two), list(&[(0, "Connections.X1"), (1, "Connections.X2")]));
}

#[test]
fn rows_of_both_kinds_count_by_place() {
    let mut f = fx();
    let mut d = boxed(&mut f.doc, [2.0, 2.0]);
    let mut con = Section::new(SecKey::one(names::CONNECTION));
    con.rows = vec![point(&mut f.doc, RowKey::Index(0), 0.0, 0.5), point(&mut f.doc, RowKey::Index(1), 1.0, 0.5)];
    let third = named(&mut f.doc, &[("Third", 0.5, 1.0)]).rows;
    con.rows.extend(third);
    d.sheet.sections.push(con);
    let s = f.insert(1, d);
    assert_eq!(f.rows(s), list(&[(0, "Connections.X1"), (1, "Connections.X2"), (2, "Connections.Third.X")]));
    let c = f.connector(([3.0, 2.0], to(s, 1)), ([2.0, 2.5], to(s, 2)));
    assert_eq!(glued(&f.doc, c), [to(s, 1), to(s, 2)]);
    f.set(s, "PinX", 3.0);
    assert_pt!(f.end(c, 0), [4.0, 2.0]);
    assert_pt!(f.end(c, 1), [3.0, 2.5]);
    // a numbered row goes: the next one moves up, the named one stays behind them
    f.edit(|tx, eng| pointglue::delete_point(tx, eng, s, 0));
    assert_eq!(f.rows(s), list(&[(0, "Connections.X1"), (1, "Connections.Third.X")]));
    assert_eq!(glued(&f.doc, c), [to(s, 0), to(s, 1)]);
    assert_pt!(f.end(c, 1), [3.0, 2.5]);
}

// ---- 4. the tool, anchors, control points

#[test]
fn the_tool_names_new_points_row_n() {
    let mut f = fx();
    let s = f.four(1, [2.0, 2.0]);
    assert_eq!(f.edit(|tx, eng| pointglue::add_point(tx, eng, s, [1.5, 2.5])), 4);
    let key = |f: &Fx, n: &str| RowKey::Named(f.doc.sym(n).unwrap());
    let x = CellAddr::row(SecKey::one(names::CONNECTION), key(&f, "Row_5"), names::X);
    assert_eq!(f.formula(s, &x), "Width*0.25");
    assert_pt!(f.at(s, 4), [1.5, 2.5]);
    // moved, its kind
    f.edit(|tx, eng| pointglue::move_point(tx, eng, s, 4, [2.5, 2.5]));
    assert_eq!(f.formula(s, &x), "Width*0.75");
    f.edit(|tx, eng| pointglue::set_point_kind(tx, eng, s, 4, 1));
    assert_eq!(pointglue::point_kind(&f.doc, s, 4), Some(1));
    // an anchor: made once, then used again
    let vertex = Anchor::Vertex { section: 0, row: 2 };
    assert_eq!(f.edit(|tx, eng| pointglue::anchor_point(tx, eng, s, vertex)), 5);
    assert_eq!(f.edit(|tx, eng| pointglue::anchor_point(tx, eng, s, vertex)), 5);
    assert_eq!(f.rows(s)[4..], list(&[(4, "Connections.Row_5.X"), (5, "Connections.Row_6.X")]));
    // a name in use is passed over, also one with a Del mark
    let con = named(&mut f.doc, &[("Top", 0.5, 1.0), ("Row_2", 0.5, 0.0), ("Row_4", 0.0, 0.0)]);
    f.master(2, con);
    let i = f.instance(2, 2, [6.0, 2.0], None);
    f.edit(|tx, eng| pointglue::delete_point(tx, eng, i, 2));
    let own = f.doc.sheet(SheetRef::Shape(i)).unwrap().section(SecKey::one(names::CONNECTION)).unwrap();
    assert!(own.rows.iter().all(|r| r.del) && own.rows.len() == 1);
    assert_eq!(f.edit(|tx, eng| pointglue::add_point(tx, eng, i, [6.0, 2.0])), 2);
    assert_eq!(f.edit(|tx, eng| pointglue::add_point(tx, eng, i, [6.5, 2.0])), 3);
    assert_eq!(f.rows(i), list(&[(0, "Connections.Top.X"), (1, "Connections.Row_2.X"), (2, "Connections.Row_3.X"), (3, "Connections.Row_5.X")]));
}

#[test]
fn a_named_row_taken_out() {
    let mut f = fx();
    let a = f.four(1, [2.0, 8.0]);
    // Float: where Top is, as Visio's organization chart cards have it
    f.edit(|tx, eng| {
        let sk = SecKey::one(names::CONNECTION);
        let n = tx.intern("Float");
        tx.add_row(SheetRef::Shape(a), sk, Some(RowKey::Named(n)), None)?;
        let (x, y) = (CellAddr::row(sk, RowKey::Named(n), names::X), CellAddr::row(sk, RowKey::Named(n), names::Y));
        tx.set_formula(SheetRef::Shape(a), &x, "Connections.Top.X+0*Connections.Right.X")?;
        tx.set_formula(SheetRef::Shape(a), &y, "Sheet.1!Connections.Top.Y")?;
        eng.recalc(tx, &[SheetRef::Shape(a)])
    });
    assert_pt!(f.at(a, 4), [2.0, 8.5]);
    // a control point glued to Right, an end to Bottom, one to Top
    let mut d = boxed(&mut f.doc, [6.0, 4.0]);
    let mut ctl = Section::new(SecKey::one(names::CONTROL));
    let mut r = Row::new(RowKey::Named(f.doc.intern("Row_1")));
    r.cells = vec![cnum(&mut f.doc, "X", 0.0), cnum(&mut f.doc, "Y", 0.0), cnum(&mut f.doc, "CanGlue", 1.0)];
    let handle = r.key;
    ctl.rows.push(r);
    d.sheet.sections.push(ctl);
    let bus = f.insert(2, d);
    f.edit(|tx, eng| pointglue::glue_control(tx, eng, bus, handle, [3.0, 8.0], to(a, 2)));
    let hx = CellAddr::row(SecKey::one(names::CONTROL), handle, names::X);
    assert_eq!(f.formula(bus, &hx), "LOC(PNT(Sheet.1!Connections.Right.X,Sheet.1!Connections.Right.Y))");
    let low = f.connector(([2.0, 7.5], to(a, 3)), ([2.0, 5.0], Target::None));
    let top = f.connector(([2.0, 8.5], to(a, 0)), ([2.0, 10.0], Target::None));
    let ids = (f.id(low), f.id(top));
    let part = |f: &Fx, from: u32| f.connects().into_iter().find(|c| c.0 == from).map(|c| (c.3, c.4));
    assert_eq!(part(&f, 2), Some((String::from("Connections.Right.X"), 102)));
    // Top goes: its end is let go where it is, the others keep their names and move up one
    f.edit(|tx, eng| pointglue::delete_point(tx, eng, a, 0));
    assert_eq!(f.rows(a), list(&[(0, "Connections.Left.X"), (1, "Connections.Right.X"), (2, "Connections.Bottom.X"), (3, "Connections.Float.X")]));
    assert_eq!((f.cell(top, "BeginX"), part(&f, ids.1)), (String::new(), None));
    assert_pt!(f.end(top, 0), [2.0, 8.5]);
    assert_eq!(part(&f, 2), Some((String::from("Connections.Right.X"), 101)));
    assert_eq!(part(&f, ids.0), Some((String::from("Connections.Bottom.X"), 102)));
    assert_eq!(f.cell(low, "BeginX"), "PAR(PNT(Sheet.1!Connections.Bottom.X,Sheet.1!Connections.Bottom.Y))");
    assert_eq!(pointglue::glued_controls(&f.doc, bus), vec![(handle, to(a, 1))]);
    // what named it has its value
    let float = RowKey::Named(f.doc.sym("Float").unwrap());
    let fx = |c| CellAddr::row(SecKey::one(names::CONNECTION), float, c);
    assert_eq!((f.formula(a, &fx(names::X)), f.formula(a, &fx(names::Y))), (String::from("1+0*Connections.Right.X"), String::from("1")));
    assert_pt!(f.at(a, 3), [2.0, 8.5]);
    // and all still follow
    f.set(a, "PinX", 3.0);
    assert_pt!(f.end(low, 0), [3.0, 7.5]);
    assert_pt!(f.at(a, 1), [4.0, 8.0]);
}

// ---- 5. Shape ändern

#[test]
fn a_replaced_shape_keeps_glue_by_name() {
    let mut f = fx();
    // the new master has the names in another order and no Bottom
    let con = named(&mut f.doc, &[("Right", 1.0, 0.5), ("Top", 0.5, 1.0), ("Left", 0.0, 0.5)]);
    f.master(2, con);
    let a = f.four(1, [2.0, 8.0]);
    let c = f.connector(([3.0, 8.0], to(a, 2)), ([6.0, 8.0], Target::None));
    let low = f.connector(([2.0, 7.5], to(a, 3)), ([2.0, 5.0], Target::None));
    let m = f.doc.master_by_id(2).unwrap();
    let new = f.edit(|tx, eng| crate::replace::replace(tx, eng, &[a], m, 0))[0];
    assert_eq!(glued(&f.doc, c)[0], to(new, 0));
    assert!(f.cell(c, "BeginX").ends_with("!Connections.Right.Y))"));
    // no point of that name or number: the whole shape
    assert_eq!(glued(&f.doc, low)[0], Target::Shape(new));
}
