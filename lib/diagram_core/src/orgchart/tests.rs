// tests of orgchart (cargo test -p jflib-diagram-core --lib orgchart)
//
//   1. the tree from the lines: superiors, order, roots, dotted and additional lines, a ring
//   2. the arrangements: rows, columns, both sides, assistants beside the trunk, no overlaps
//   3. on a page: relayout keeps the root, glues and routes the lines; a card dropped on a card;
//      a new superior; the order; hidden subordinates; undo
//   4. data: read and its problems, the guessed mapping, the kinds
//
// Every document is built here; the real cards come from the stencil (diagramiotest
// stencils/orgchart).

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::data::{self, Mapping, Problem};
use super::*;
use crate::cell::Cell;
use crate::document::DocKind;
use crate::shape::ShapeKind;
use crate::sheet::{Row, Section};
use crate::{Change, Page, PageHeader, ShapeData};

struct Fx {
    doc: Document,
    page: PageRef,
    owner: Owner,
    eng: Engine,
    next: u32,
}

fn fx() -> Fx {
    let mut doc = Document::new(DocKind::Drawing);
    let page = doc.insert_page(Page::new(PageHeader { id: 0, ..PageHeader::default() })).unwrap();
    Fx { doc, page, owner: Owner::Page(page), eng: Engine::new(), next: 1 }
}

const W: f64 = 2.0;
const H: f64 = 0.8;

impl Fx {
    // a card of `kind` around `at`, 2 x 0.8 in, with its four connection points (bottom, right,
    // top, left)
    fn card(&mut self, kind: Kind, at: [f64; 2]) -> ShapeRef {
        let doc = &mut self.doc;
        let mut d = ShapeData::new(ShapeKind::Shape);
        let num = |doc: &mut Document, n: &str, v: f64| Cell::constant(doc.intern(n), Value::Num(v), None);
        d.sheet.cells = vec![num(doc, "PinX", at[0]), num(doc, "PinY", at[1]), num(doc, "Width", W), num(doc, "Height", H), num(doc, "LocPinX", W * 0.5), num(doc, "LocPinY", H * 0.5)];
        let mut geo = Section::new(SecKey::one(names::GEOMETRY));
        geo.ix_written = true;
        for (i, p) in [[0.0, 0.0], [W, 0.0], [W, H], [0.0, H], [0.0, 0.0]].iter().enumerate() {
            let mut r = Row::new(RowKey::Index(i as u32 + 1));
            r.kind = Some(if i == 0 { names::MOVE_TO } else { names::LINE_TO });
            r.cells = vec![Cell::constant(names::X, Value::Num(p[0]), None), Cell::constant(names::Y, Value::Num(p[1]), None)];
            geo.rows.push(r);
        }
        d.sheet.sections.push(geo);
        let mut con = Section::new(SecKey::one(doc.intern("Connection")));
        con.ix_written = true;
        for (i, p) in [[W * 0.5, 0.0], [W, H * 0.5], [W * 0.5, H], [0.0, H * 0.5]].iter().enumerate() {
            let mut r = Row::new(RowKey::Index(i as u32));
            r.cells = vec![Cell::constant(names::X, Value::Num(p[0]), None), Cell::constant(names::Y, Value::Num(p[1]), None)];
            con.rows.push(r);
        }
        d.sheet.sections.push(con);
        let id = self.doc.all_shapes(self.owner).filter_map(|s| self.doc.shape(s).map(|x| x.id())).max().unwrap_or(0).max(self.next) + 1;
        self.next = id;
        let slot = self.doc.page_mut(self.page).unwrap().shapes.insert(None, id, d).unwrap();
        let s = ShapeRef { owner: self.owner, slot };
        self.edit(|tx, _| {
            let v = tx.intern(kind.name_u());
            tx.set_user(SheetRef::Shape(s), KIND, Value::Text(v), Some(Unit::Str))
        });
        s
    }

    fn edit<T>(&mut self, f: impl FnOnce(&mut Transaction, &mut Engine) -> Result<T, EditError>) -> (T, Option<Change>) {
        let mut tx = self.doc.transaction("test");
        let r = f(&mut tx, &mut self.eng).expect("edit");
        (r, tx.commit())
    }

    // a reporting line from superior `a` to `b`
    fn line(&mut self, a: ShapeRef, b: ShapeRef) -> ShapeRef {
        let owner = self.owner;
        self.edit(|tx, eng| add_line(tx, eng, owner, a, b, LineKind::Solid, LineFrom::Plain)).0
    }

    fn mid(&self, s: ShapeRef) -> [f64; 2] {
        ops::frame(&self.doc, s).centre()
    }

    fn bounds(&self, s: ShapeRef) -> [f64; 4] {
        ops::bounds(&self.doc, &[s]).unwrap()
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6
}

// no two cards overlap (with `gap` between them on one axis at least)
fn assert_apart(f: &Fx, cards: &[ShapeRef], gap: f64) {
    for i in 0..cards.len() {
        for j in i + 1..cards.len() {
            let (a, b) = (f.bounds(cards[i]), f.bounds(cards[j]));
            let dx = (b[0] - a[2]).max(a[0] - b[2]);
            let dy = (b[1] - a[3]).max(a[1] - b[3]);
            assert!(dx >= gap - 1e-6 || dy >= gap - 1e-6, "cards {i} {a:?} and {j} {b:?} closer than {gap}");
        }
    }
}

// an executive, three managers, two positions under the first manager
fn small(f: &mut Fx) -> Vec<ShapeRef> {
    let e = f.card(Kind::Executive, [5.0, 8.0]);
    let m: Vec<ShapeRef> = [1.0, 9.0, 5.0].iter().map(|&x| f.card(Kind::Manager, [x, 6.0])).collect();
    let p1 = f.card(Kind::Position, [0.5, 3.0]);
    let p2 = f.card(Kind::Position, [3.0, 3.5]);
    for &x in &m {
        f.line(e, x);
    }
    f.line(m[0], p1);
    f.line(m[0], p2);
    vec![e, m[0], m[1], m[2], p1, p2]
}

// ---- 1. the tree

#[test]
fn the_tree_follows_the_lines() {
    let mut f = fx();
    let s = small(&mut f);
    let ch = chart(&f.doc, f.owner);
    assert_eq!(ch.cards.len(), 6);
    assert_eq!(ch.roots, vec![s[0]]);
    // the managers left to right whatever order the lines came in
    assert_eq!(ch.subs(s[0]), &[s[1], s[3], s[2]]);
    assert_eq!(ch.subs(s[1]), &[s[4], s[5]]);
    assert_eq!(ch.superior.get(&s[5]), Some(&s[1]));
    assert_eq!(ch.depth(s[5]), 2);
    assert_eq!(ch.root_of(s[5]), s[0]);
    assert_eq!(ch.subtree(s[1]), vec![s[1], s[4], s[5]]);
}

#[test]
fn dotted_additional_and_rings_stay_out_of_the_tree() {
    let mut f = fx();
    let s = small(&mut f);
    let owner = f.owner;
    // a dotted line from a manager to a position under another
    f.edit(|tx, eng| add_line(tx, eng, owner, s[2], s[4], LineKind::Dotted, LineFrom::Plain));
    // a second solid line into a position: an additional one
    f.line(s[3], s[5]);
    // a line from a position to the executive would close a ring
    f.line(s[4], s[0]);
    let ch = chart(&f.doc, f.owner);
    assert_eq!(ch.superior.get(&s[4]), Some(&s[1]));
    assert_eq!(ch.superior.get(&s[5]), Some(&s[1]));
    assert_eq!(ch.roots, vec![s[0]]);
    let kinds: Vec<LineKind> = ch.others.iter().map(|o| o.kind).collect();
    assert_eq!(kinds, vec![LineKind::Dotted, LineKind::Additional, LineKind::Additional]);
}

// ---- 2. the arrangements

#[test]
fn rows_and_columns() {
    for arr in Arrange::ALL {
        let mut f = fx();
        let s = small(&mut f);
        let owner = f.owner;
        f.edit(|tx, eng| set_arrangement(tx, eng, owner, &[s[0], s[1]], arr));
        let root = f.mid(s[0]);
        assert!(close(root[0], 5.0) && close(root[1], 8.0), "{arr:?}: the root stays: {root:?}");
        assert_apart(&f, &s, 0.1);
        let opts = Opts::from_page(&f.doc, f.page);
        let tops: Vec<f64> = [s[1], s[3], s[2]].iter().map(|&m| f.bounds(m)[3]).collect();
        match arr {
            Arrange::Centred | Arrange::Left | Arrange::Right => {
                // the managers in a row below, their tops on one line, the gap kept
                assert!(tops.iter().all(|t| close(*t, tops[0])), "{arr:?}: {tops:?}");
                assert!(close(f.bounds(s[0])[1] - tops[0], opts.gap_y), "{arr:?}");
                let xs: Vec<f64> = [s[1], s[3], s[2]].iter().map(|&m| f.mid(m)[0]).collect();
                assert!(xs[0] < xs[1] && xs[1] < xs[2], "{arr:?}: the order kept {xs:?}");
                let e = f.bounds(s[0]);
                match arr {
                    Arrange::Centred => assert!(close((xs[0] + xs[2]) * 0.5, root[0])),
                    Arrange::Left => assert!(close(f.bounds(s[1])[0], e[0])),
                    _ => assert!(close(f.bounds(s[2])[2], e[2])),
                }
            }
            _ => {
                // one below the other: the managers' tops go down
                let mut ys: Vec<f64> = tops.clone();
                ys.sort_by(|a, b| b.partial_cmp(a).unwrap());
                assert!(ys.windows(2).all(|w| w[0] >= w[1]));
                for &m in &[s[1], s[3], s[2]] {
                    let b = f.bounds(m);
                    let right = b[0] >= root[0] + opts.indent - 1e-6;
                    let left = b[2] <= root[0] - opts.indent + 1e-6;
                    match arr {
                        Arrange::VerticalRight => assert!(right, "{arr:?} {b:?}"),
                        Arrange::VerticalLeft => assert!(left, "{arr:?} {b:?}"),
                        _ => assert!(right || left, "{arr:?} {b:?}"),
                    }
                }
            }
        }
    }
}

#[test]
fn assistants_stand_beside_the_trunk() {
    let mut f = fx();
    let e = f.card(Kind::Executive, [5.0, 8.0]);
    let a1 = f.card(Kind::Assistant, [9.0, 7.0]);
    let a2 = f.card(Kind::Assistant, [1.0, 7.0]);
    let m: Vec<ShapeRef> = [2.0, 8.0].iter().map(|&x| f.card(Kind::Manager, [x, 5.0])).collect();
    for &c in [a1, a2].iter().chain(&m) {
        f.line(e, c);
    }
    let owner = f.owner;
    let opts = Opts::from_page(&f.doc, f.page);
    f.edit(|tx, eng| relayout(tx, eng, owner, &[], &opts));
    let root = f.mid(e);
    // one right, one left of the trunk, on one line, above the managers
    let (b1, b2) = (f.bounds(a1), f.bounds(a2));
    assert!(b1[0] >= root[0] + opts.indent - 1e-6 || b2[0] >= root[0] + opts.indent - 1e-6);
    assert!(close(b1[3], b2[3]));
    for &x in &m {
        assert!(f.bounds(x)[3] < b1[1] - opts.gap_y + 1e-6);
    }
    let mut all = vec![e, a1, a2];
    all.extend(&m);
    assert_apart(&f, &all, 0.1);
    // their lines leave the executive's bottom point and enter their side points
    let ch = chart(&f.doc, f.owner);
    let g = glue::glued(&f.doc, ch.line[&a1]);
    assert_eq!(g[0], Target::Point { shape: e, row: 0 });
    assert!(matches!(g[1], Target::Point { shape, row: 1 | 3 } if shape == a1));
    // the managers' lines are glued to the whole shapes, organization chart style
    let g = glue::glued(&f.doc, ch.line[&m[0]]);
    assert_eq!(g, [Target::Shape(e), Target::Shape(m[0])]);
}

#[test]
fn deep_trees_do_not_overlap() {
    let mut f = fx();
    let e = f.card(Kind::Executive, [10.0, 20.0]);
    let mut all = vec![e];
    let mut level = vec![e];
    for depth in 0..3 {
        let mut next = Vec::new();
        for (i, &p) in level.iter().enumerate() {
            for k in 0..3 {
                let c = f.card(if depth == 2 { Kind::Position } else { Kind::Manager }, [i as f64 * 3.0 + k as f64, 15.0 - depth as f64 * 3.0]);
                f.line(p, c);
                next.push(c);
            }
        }
        all.extend(&next);
        level = next;
    }
    let owner = f.owner;
    // the middle managers stand their subordinates in columns
    let mids: Vec<ShapeRef> = chart(&f.doc, owner).subs(e).to_vec();
    f.edit(|tx, eng| set_arrangement(tx, eng, owner, &mids[1..2], Arrange::BothSides));
    f.edit(|tx, eng| set_arrangement(tx, eng, owner, &mids[2..3], Arrange::VerticalRight));
    assert_apart(&f, &all, 0.1);
    // the same drawing laid out again moves nothing
    let opts = Opts::from_page(&f.doc, f.page);
    assert!(plan(&f.doc, owner, &[], &opts).is_empty());
}

// ---- 3. on a page

#[test]
fn a_card_dropped_on_a_card_reports_to_it() {
    let mut f = fx();
    let s = small(&mut f);
    let owner = f.owner;
    // a new position dropped on the second manager
    let at = f.mid(s[3]);
    let n = f.card(Kind::Position, at);
    let (sup, change) = f.edit(|tx, eng| dropped(tx, eng, owner, n, LineFrom::Plain));
    assert_eq!(sup, Some(s[3]));
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.superior.get(&n), Some(&s[3]));
    assert!(f.bounds(n)[3] < f.bounds(s[3])[1], "below its superior");
    assert_apart(&f, &ch.cards, 0.1);
    // one undo step takes it all back
    let mut doc = f.doc.clone();
    assert!(change.unwrap().undo(&mut doc));
    assert!(chart(&doc, owner).superior.get(&n).is_none());
    // dropped beside every card: nothing
    let m = f.card(Kind::Position, [30.0, 30.0]);
    assert_eq!(f.edit(|tx, eng| dropped(tx, eng, owner, m, LineFrom::Plain)).0, None);
    // a superior dropped on its own subordinate: nothing either
    let at = f.mid(s[4]);
    let (moved, _) = f.edit(|tx, eng| {
        ops::move_shapes(tx, eng, &[s[1]], [at[0] - ops::frame(tx.doc(), s[1]).centre()[0], at[1] - ops::frame(tx.doc(), s[1]).centre()[1]])?;
        dropped(tx, eng, owner, s[1], LineFrom::Plain)
    });
    assert_eq!(moved, None);
}

#[test]
fn a_new_superior_and_the_order() {
    let mut f = fx();
    let s = small(&mut f);
    let owner = f.owner;
    // the second position moves to the third manager: its old line goes
    let lines_before = f.doc.top_shapes(owner).filter(|&x| glue::is_one_d(&f.doc, x)).count();
    f.edit(|tx, eng| subordinate(tx, eng, owner, s[5], s[2], LineFrom::Plain, true));
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.superior.get(&s[5]), Some(&s[2]));
    assert_eq!(f.doc.top_shapes(owner).filter(|&x| glue::is_one_d(&f.doc, x)).count(), lines_before);
    // a superior under its own subordinate is refused
    let mut tx = f.doc.transaction("ring");
    assert_eq!(subordinate(&mut tx, &mut f.eng, owner, s[0], s[4], LineFrom::Plain, false), Err(EditError::Invalid));
    drop(tx);
    // the managers' order: the first goes right
    f.edit(|tx, eng| move_in_order(tx, eng, owner, s[1], 1));
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.subs(s[0]), &[s[3], s[1], s[2]]);
    assert_apart(&f, &ch.cards, 0.1);
    // the first cannot go further left
    assert!(!f.edit(|tx, eng| move_in_order(tx, eng, owner, s[3], -1)).0);
}

#[test]
fn hidden_subordinates() {
    let mut f = fx();
    let s = small(&mut f);
    let owner = f.owner;
    f.edit(|tx, eng| collapse(tx, eng, owner, s[1], true));
    let layer = f.doc.layer_by_name(f.page, HIDDEN_LAYER).expect("the layer");
    assert!(collapsed(&f.doc, s[1]));
    for &c in &s[4..] {
        assert_eq!(f.doc.layer_members(c), vec![layer]);
    }
    assert!(!f.doc.layer_members(s[1]).contains(&layer));
    // the layout skips them: the manager's tree is as narrow as the card
    let opts = Opts::from_page(&f.doc, f.page);
    f.edit(|tx, eng| relayout(tx, eng, owner, &[], &opts));
    assert_apart(&f, &s[..4], 0.1);
    f.edit(|tx, eng| collapse(tx, eng, owner, s[1], false));
    for &c in &s[4..] {
        assert!(f.doc.layer_members(c).is_empty());
    }
    assert!(!collapsed(&f.doc, s[1]));
}

#[test]
fn spacing_grows_the_gaps() {
    let mut f = fx();
    let s = small(&mut f);
    let owner = f.owner;
    let page = f.page;
    let opts = Opts::from_page(&f.doc, page);
    f.edit(|tx, eng| relayout(tx, eng, owner, &[], &opts));
    let gap = f.bounds(s[0])[1] - f.bounds(s[1])[3];
    let (k, _) = f.edit(|tx, eng| set_spacing(tx, eng, page, 0.5));
    assert!(close(k, 1.5));
    let gap2 = f.bounds(s[0])[1] - f.bounds(s[1])[3];
    assert!(close(gap2, gap * 1.5), "{gap} -> {gap2}");
    assert!(close(spacing(&f.doc, page), 1.5));
}

// ---- 4. data

fn cols(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn rows(v: &[&[&str]]) -> Vec<Vec<String>> {
    v.iter().map(|r| cols(r)).collect()
}

#[test]
fn a_table_read() {
    let c = cols(&["Unique_ID", "Name", "Title", "Reports_To", "Department", "Telephone"]);
    let r = rows(&[
        &["1", "Anna Berger", "CEO", "", "Board", "100"],
        &["2", "Jonas Weber", "Sales", "1", "Sales", "200"],
        &["3", "Lea Schmidt", "Inside sales", "2", "Sales", ""],
        &["", "", "", "", "", ""],
        &["4", "Paul Krüger", "Assistant", "1", "", ""],
    ]);
    let m = Mapping::guess(&c);
    assert_eq!((m.id, m.name, m.superior), (Some(0), 1, Some(3)));
    assert_eq!(m.fields, [Some(2), Some(4), Some(5), None]);
    let got = data::read(&c, &r, &m);
    assert!(got.ok(), "{:?}", got.problems);
    assert_eq!(got.persons.len(), 4);
    assert_eq!(got.persons[2].superior, Some(1));
    assert_eq!(got.persons[3].row, 5);
    assert_eq!(data::kind_for(&got.persons, 0), Kind::Executive);
    assert_eq!(data::kind_for(&got.persons, 1), Kind::Manager);
    assert_eq!(data::kind_for(&got.persons, 2), Kind::Position);
}

#[test]
fn the_problems_of_a_table() {
    let c = cols(&["Name", "Manager"]);
    // superiors by name: an unknown one, a duplicate, a ring, a row without a name
    let r = rows(&[&["A", ""], &["B", "A"], &["C", "Nobody"], &["B", "A"], &["D", "E"], &["E", "D"], &["", "A"]]);
    let m = Mapping::guess(&c);
    let got = data::read(&c, &r, &m);
    assert!(!got.ok());
    let p = &got.problems;
    assert!(p.contains(&Problem::NoName { row: 7 }), "{p:?}");
    assert!(p.contains(&Problem::DuplicateId { id: "B".into(), rows: vec![2, 4] }), "{p:?}");
    assert!(p.contains(&Problem::UnknownSuperior { row: 3, superior: "Nobody".into() }), "{p:?}");
    assert!(p.iter().any(|x| matches!(x, Problem::Cycle { names } if names.len() == 2)), "{p:?}");
    // several roots are a warning only
    let r = rows(&[&["A", ""], &["B", ""], &["C", "A"]]);
    let got = data::read(&c, &r, &m);
    assert!(got.ok());
    assert_eq!(got.problems, vec![Problem::ManyRoots { names: vec!["A".into(), "B".into()] }]);
    // nothing at all
    let got = data::read(&c, &[], &m);
    assert_eq!(got.problems, vec![Problem::Empty]);
}

#[test]
fn first_names_kinds_and_extra_columns() {
    let c = cols(&["Vorname", "Nachname", "Vorgesetzter", "Art", "Raum"]);
    let r = rows(&[&["Anna", "Berger", "", "Führung", "1.01"], &["Paul", "Krüger", "Anna Berger", "Assistenz", "1.02"]]);
    let m = Mapping::guess(&c);
    assert_eq!((m.first_name, m.name, m.superior, m.kind), (Some(0), 1, Some(2), Some(3)));
    assert_eq!(m.extra, vec![4]);
    let got = data::read(&c, &r, &m);
    assert!(got.ok(), "{:?}", got.problems);
    assert_eq!(got.persons[0].name, "Anna Berger");
    assert_eq!(got.persons[1].superior, Some(0));
    assert_eq!(got.persons[1].kind, Some(Kind::Assistant));
    assert_eq!(got.persons[1].extra, vec![("Raum".into(), "1.02".into())]);
    assert_eq!(data::row_name("Raum-Nr."), "RaumNr");
}

#[test]
fn a_page_as_a_table() {
    let mut f = fx();
    let s = small(&mut f);
    let owner = f.owner;
    f.edit(|tx, eng| {
        for (&c, n) in s.iter().zip(["Anna", "Jonas", "Sara", "Tom", "Lea", "Mehmet"]) {
            set_field(tx, eng, c, "Name", n)?;
        }
        Ok(())
    });
    let (h, rows) = data::table(&f.doc, owner);
    assert_eq!(h.len(), data::HEADERS.len());
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[0][1], "Anna");
    assert_eq!(rows[1][1], "Jonas");
    assert_eq!(rows[1][6], rows[0][0], "Reports to: the executive's ID");
    assert_eq!(rows[0][7], "Executive");
    // read back: the same tree
    let m = Mapping::guess(&h);
    let got = data::read(&h, &rows, &m);
    assert!(got.ok(), "{:?}", got.problems);
    assert_eq!(got.persons[2].superior, Some(1));
    assert_eq!(got.persons[1].superior, Some(0));
}

// ---- 5. markers, teams, kinds

// a card master of `kind`: a group 2 x 0.8 in holding a rectangle, four connection points, the
// kind, the card style, shape data Name and Title (the stencil's cards in small)
fn card_master(f: &mut Fx, kind: Kind) -> MasterRef {
    let mut tx = f.doc.transaction("master");
    let m = tx.add_master(kind.name_u(), kind.name_u()).unwrap();
    let mut eng = Engine::new();
    let owner = Owner::Master(m);
    let r = ops::new_shape(&mut tx, &mut eng, owner, ops::Basic::Rectangle, [0.0, 0.0], [W, H]).unwrap();
    let g = ops::group(&mut tx, &mut eng, owner, &[r]).unwrap();
    let sh = SheetRef::Shape(g);
    let sk = tx.add_section(sh, "Connection").unwrap();
    for (i, (x, y)) in [(W * 0.5, 0.0), (W, H * 0.5), (W * 0.5, H), (0.0, H * 0.5)].into_iter().enumerate() {
        let rk = tx.add_row(sh, sk, Some(RowKey::Index(i as u32)), None).unwrap();
        let (cx, cy) = (tx.intern("X"), tx.intern("Y"));
        tx.set_constant(sh, &CellAddr::row(sk, rk, cx), Value::Num(x), Some(Unit::Inches)).unwrap();
        tx.set_constant(sh, &CellAddr::row(sk, rk, cy), Value::Num(y), Some(Unit::Inches)).unwrap();
    }
    let v = tx.intern(kind.name_u());
    tx.set_user(sh, KIND, Value::Text(v), Some(Unit::Str)).unwrap();
    tx.set_user(sh, STYLE, Value::Num(1.0), None).unwrap();
    for name in ["Name", "Title"] {
        let e = tx.intern("");
        tx.set_shape_data(sh, name, name, Value::Text(e)).unwrap();
    }
    eng.recalc(&mut tx, &[sh]).unwrap();
    tx.commit();
    m
}

// a PNG's header (all probe_picture reads)
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    b.extend(13u32.to_be_bytes());
    b.extend(b"IHDR");
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b.extend(0u32.to_be_bytes());
    b.extend(b"IEND");
    b
}

#[test]
fn markers_say_what_they_become() {
    let mut f = fx();
    let a = f.card(Kind::Position, [1.0, 1.0]);
    assert_eq!(expand_of(&f.doc, a), None);
    for (v, want) in [("Three", Some(Expand::Three)), (" multiple ", Some(Expand::Multiple)), ("Four", None)] {
        f.edit(|tx, _| {
            let s = tx.intern(v);
            tx.set_user(SheetRef::Shape(a), EXPAND, Value::Text(s), Some(Unit::Str))
        });
        assert_eq!(expand_of(&f.doc, a), want, "{v}");
    }
}

#[test]
fn a_team_under_a_card_or_a_new_manager() {
    let mut f = fx();
    let e = f.card(Kind::Executive, [5.0, 8.0]);
    let mgr = card_master(&mut f, Kind::Manager);
    let pos = card_master(&mut f, Kind::Position);
    let (owner, page) = (f.owner, f.page);
    let at = f.mid(e);
    // Drei Positionen dropped on the executive: a manager under it, three positions under that
    let (made, change) = f.edit(|tx, eng| add_team(tx, eng, page, at, Some(e), Some(mgr), pos, 3, LineFrom::Plain, 0));
    assert_eq!(made.len(), 4);
    assert_eq!(kind(&f.doc, made[0]), Some(Kind::Manager));
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.superior.get(&made[0]), Some(&e));
    assert_eq!(ch.subs(made[0]), &made[1..]);
    for &p in &made[1..] {
        assert_eq!(kind(&f.doc, p), Some(Kind::Position));
        assert!(f.bounds(p)[3] < f.bounds(made[0])[1], "below the manager");
    }
    assert!(f.bounds(made[0])[3] < f.bounds(e)[1], "the manager below the executive");
    assert!(close(f.mid(e)[0], at[0]) && close(f.mid(e)[1], at[1]), "the root stays");
    assert_apart(&f, &ch.cards, 0.1);
    // one undo step takes it all back
    let mut doc = f.doc.clone();
    assert!(change.unwrap().undo(&mut doc));
    assert_eq!(chart(&doc, owner).cards, vec![e]);
    // Mehrere Shapes on the manager: two more after the three
    let m0 = made[0];
    let (more, _) = f.edit(|tx, eng| add_team(tx, eng, page, at, Some(m0), None, pos, 2, LineFrom::Plain, 0));
    assert_eq!(more.len(), 2);
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.subs(m0).len(), 5);
    assert_eq!(&ch.subs(m0)[3..], &more[..]);
    assert_apart(&f, &ch.cards, 0.1);
    // no card under the point: a new manager of its own with the cards
    let (alone, _) = f.edit(|tx, eng| add_team(tx, eng, page, [30.0, 30.0], None, Some(mgr), pos, 2, LineFrom::Plain, 0));
    assert_eq!(alone.len(), 3);
    let ch = chart(&f.doc, owner);
    assert!(ch.roots.contains(&alone[0]));
    assert_eq!(ch.subs(alone[0]), &alone[1..]);
    // neither a manager nor a card: refused
    let mut tx = f.doc.transaction("nothing");
    assert_eq!(add_team(&mut tx, &mut f.eng, page, at, None, None, pos, 2, LineFrom::Plain, 0), Err(EditError::Invalid));
}

#[test]
fn the_kind_changes_and_the_rest_stays() {
    let mut f = fx();
    let e = f.card(Kind::Executive, [5.0, 8.0]);
    let mgr = card_master(&mut f, Kind::Manager);
    let pos = card_master(&mut f, Kind::Position);
    let (owner, page) = (f.owner, f.page);
    let (m, _) = f.edit(|tx, eng| place_card(tx, eng, page, mgr, [5.0, 6.0], 0));
    let (p, _) = f.edit(|tx, eng| place_card(tx, eng, page, pos, [5.0, 4.0], 0));
    f.line(e, m);
    f.line(m, p);
    f.edit(|tx, eng| {
        set_field(tx, eng, m, "Name", "Anna Berger")?;
        set_style(tx, eng, &[m], 2)?;
        set_arrangement(tx, eng, owner, &[m], Arrange::VerticalRight)?;
        set_photo(tx, eng, m, &png(40, 30)).map(|_| ())
    });
    assert_eq!(photos(&f.doc, m).len(), 1);
    let line = f_line(&f.doc, owner);
    let (new, change) = f.edit(|tx, eng| set_kind(tx, eng, &[m, line], pos, 0));
    assert_eq!(new.len(), 1, "the line is no card");
    let n = new[0];
    assert_ne!(n, m);
    assert_eq!(kind(&f.doc, n), Some(Kind::Position));
    assert_eq!(field(&f.doc, n, "Name"), "Anna Berger");
    assert_eq!(user_num(&f.doc, n, STYLE), Some(2.0));
    assert_eq!(arrangement(&f.doc, n), Arrange::VerticalRight);
    assert_eq!(user_num(&f.doc, n, PHOTO), Some(1.0));
    assert_eq!(photos(&f.doc, n).len(), 1);
    // the tree stays
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.superior.get(&n), Some(&e));
    assert_eq!(ch.subs(n), &[p]);
    // one undo step
    let mut doc = f.doc.clone();
    assert!(change.unwrap().undo(&mut doc));
    assert_eq!(kind(&doc, m), Some(Kind::Manager));
    assert_eq!(photos(&doc, m).len(), 1);
    assert_eq!(chart(&doc, owner).superior.get(&p), Some(&m));
}

// the first line of the page
fn f_line(doc: &Document, owner: Owner) -> ShapeRef {
    doc.top_shapes(owner).find(|&s| glue::is_one_d(doc, s)).unwrap()
}
