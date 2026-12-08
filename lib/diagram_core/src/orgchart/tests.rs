// tests of orgchart (cargo test -p jflib-diagram-core --lib orgchart)
//
//   1. the tree from the lines: superiors, order, roots, dotted and additional lines, a ring
//   2. the arrangements: rows, columns, both sides, assistants beside the trunk, no overlaps
//   3. on a page: relayout keeps the root, glues and routes the lines; a card dropped on a card;
//      a new superior; the order; hidden subordinates; undo
//   4. data: read and its problems, the guessed mapping, the kinds
//   5. the assistant (AS-01): headers in five languages, pages split at a level, photos found by
//      name, the cards built from masters, linked to a recordset and refreshed, a chart over two
//      pages with its links
//   6. the markers' teams, Positionstyp ändern, photos, sizes
//   7. charts of Visio's own: its cards by their cells, their places kept, the commands that are
//      not for them, our masters beside its own
//
// Every document is built here; the real cards come from the stencil (diagramiotest
// stencils/orgchart).

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::data::{self, Mapping, Part, Person, Problem};
use super::*;
use crate::cell::Cell;
use crate::data::DataValue;
use crate::document::DocKind;
use crate::shape::ShapeKind;
use crate::sheet::{Row, Section};
use crate::{Change, Master, MasterHeader, Page, PageHeader, ShapeData};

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

// a card's sheet: 2 x 0.8 in around `at`, with its four connection points (bottom, right, top,
// left)
fn card_data(doc: &mut Document, at: [f64; 2]) -> ShapeData {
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
    d
}

impl Fx {
    // a card of `kind` around `at`, 2 x 0.8 in, with its four connection points (bottom, right,
    // top, left)
    fn card(&mut self, kind: Kind, at: [f64; 2]) -> ShapeRef {
        let d = card_data(&mut self.doc, at);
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

// ---- 5. the assistant

#[test]
fn headers_of_five_languages() {
    // the sample table's headers of the assistant in each language
    for h in [
        ["Name", "Titel", "Vorgesetzter", "Abteilung", "Telefon", "E-Mail"],
        ["Name", "Title", "Reports To", "Department", "Telephone", "Email"],
        ["Nombre", "Cargo", "Superior", "Departamento", "Teléfono", "Correo electrónico"],
        ["Nome", "Qualifica", "Responsabile", "Reparto", "Telefono", "E-mail"],
        ["Nom", "Fonction", "Supérieur", "Service", "Téléphone", "Courriel"],
    ] {
        let m = Mapping::guess(&cols(&h));
        assert_eq!((m.name, m.first_name, m.superior), (0, None, Some(2)), "{h:?}");
        assert_eq!(m.fields, [Some(1), Some(3), Some(4), Some(5)], "{h:?}");
        assert!(m.extra.is_empty(), "{h:?}");
    }
    // the assistant's field names (its page Felder zuordnen) in each language as headers
    for h in [
        ["ID", "Name", "Vorname", "Vorgesetzter", "Titel", "Abteilung", "Telefon", "E-Mail", "Positionstyp", "Foto"],
        ["ID", "Name", "First Name", "Reports To", "Title", "Department", "Telephone", "Email", "Position Type", "Photo"],
        ["ID", "Nombre", "Nombre de pila", "Superior", "Cargo", "Departamento", "Teléfono", "Correo electrónico", "Tipo de puesto", "Foto"],
        ["ID", "Nome", "Nome proprio", "Responsabile", "Qualifica", "Reparto", "Telefono", "E-mail", "Tipo di posizione", "Foto"],
        ["ID", "Nom", "Prénom", "Supérieur", "Fonction", "Service", "Téléphone", "Courriel", "Type de poste", "Photo"],
    ] {
        let m = Mapping::guess(&cols(&h));
        assert_eq!((m.id, m.name, m.first_name, m.superior, m.kind, m.photo), (Some(0), 1, Some(2), Some(3), Some(8), Some(9)), "{h:?}");
        assert_eq!(m.fields, [Some(4), Some(5), Some(6), Some(7)], "{h:?}");
    }
    // a column of last names makes "Nome", "Nombre" the first name
    let m = Mapping::guess(&cols(&["Nome", "Cognome", "Responsabile"]));
    assert_eq!((m.name, m.first_name, m.superior), (1, Some(0), Some(2)));
    let m = Mapping::guess(&cols(&["Apellido", "Nombre de pila", "Jefe"]));
    assert_eq!((m.name, m.first_name, m.superior), (0, Some(1), Some(2)));
    // kinds in other languages, accents or not
    let c = cols(&["Name", "Art"]);
    let got = data::read(&c, &rows(&[&["A", "Führung"], &["B", "fuhrung"], &["C", "Asistente"]]), &Mapping::guess(&c));
    assert_eq!(got.persons.iter().map(|p| p.kind).collect::<Vec<_>>(), vec![Some(Kind::Executive), Some(Kind::Executive), Some(Kind::Assistant)]);
}

// A (B (D (F), E), C (G)), H -- by name
fn tree8() -> Vec<Person> {
    let c = cols(&["Name", "Manager"]);
    let r = rows(&[&["A", ""], &["B", "A"], &["C", "A"], &["D", "B"], &["E", "B"], &["F", "D"], &["G", "C"], &["H", ""]]);
    let got = data::read(&c, &r, &Mapping::guess(&c));
    assert!(got.ok(), "{:?}", got.problems);
    got.persons
}

#[test]
fn pages_split_at_a_level() {
    let p = tree8();
    // one page
    let one = data::split(&p, 0);
    assert_eq!(one, vec![Part { head: None, persons: (0..8).collect(), continued: vec![] }]);
    // below the first level: B and C continue, D on B's page again
    let parts = data::split(&p, 1);
    assert_eq!(
        parts,
        vec![
            Part { head: None, persons: vec![0, 1, 2, 7], continued: vec![(1, 1), (2, 2)] },
            Part { head: Some(1), persons: vec![1, 3, 4], continued: vec![(3, 3)] },
            Part { head: Some(2), persons: vec![2, 6], continued: vec![] },
            Part { head: Some(3), persons: vec![3, 5], continued: vec![] },
        ]
    );
    // two levels: only D continues
    let parts = data::split(&p, 2);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].persons, vec![0, 1, 2, 3, 4, 6, 7]);
    assert_eq!(parts[0].continued, vec![(3, 1)]);
    assert_eq!(parts[1], Part { head: Some(3), persons: vec![3, 5], continued: vec![] });
    // the persons of a page: the head at the top, the kinds of the whole table
    let parts = data::split(&p, 1);
    let first = data::part_persons(&p, &parts[0]);
    assert_eq!(first.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["A", "B", "C", "H"]);
    assert_eq!(first.iter().map(|x| x.superior).collect::<Vec<_>>(), [None, Some(0), Some(0), None]);
    assert_eq!(first[1].kind, Some(Kind::Manager), "B keeps its kind without its subordinates");
    assert_eq!(first[3].kind, Some(Kind::Position));
    let b = data::part_persons(&p, &parts[1]);
    assert_eq!(b.iter().map(|x| (x.name.as_str(), x.superior)).collect::<Vec<_>>(), [("B", None), ("D", Some(0)), ("E", Some(0))]);
    assert_eq!(b[0].kind, Some(Kind::Manager));
}

#[test]
fn photos_by_file_or_by_name() {
    let files: Vec<String> = ["Anna Berger.JPG", "lea.png", "notes.txt", "jonas weber.gif", "Notes.TXT"].iter().map(|s| s.to_string()).collect();
    let person = |name: &str, photo: &str| Person { name: name.into(), photo: photo.into(), ..Person::default() };
    assert_eq!(data::photo_for(&person("Anna Berger", ""), &files), Some(0));
    assert_eq!(data::photo_for(&person("Lea Schmidt", "lea"), &files), Some(1));
    assert_eq!(data::photo_for(&person("Lea Schmidt", "C:\\Fotos\\LEA.PNG"), &files), Some(1));
    // a photo named that is not there: the person's name
    assert_eq!(data::photo_for(&person("Jonas Weber", "weg.jpg"), &files), Some(3));
    assert_eq!(data::photo_for(&person("Nobody", ""), &files), None);
    // only pictures by name
    assert_eq!(data::photo_for(&person("Notes", ""), &files), None);
}

#[test]
fn the_rows_a_table_links_to() {
    let c = cols(&["ID", "Vorname", "Nachname", "Vorgesetzter", "Titel", "Raum", "Title", "Foto"]);
    let m = Mapping::guess(&c);
    assert_eq!((m.id, m.first_name, m.name, m.superior, m.photo), (Some(0), Some(1), 2, Some(3), Some(7)));
    assert_eq!(m.extra, vec![5, 6]);
    let got: Vec<(usize, String)> = data::linked_rows(&c, &m);
    let want: Vec<(usize, String)> = [(0, "ID"), (1, "Vorname"), (2, "Nachname"), (3, "Vorgesetzter"), (4, "Title"), (5, "Raum"), (6, "Title1")].iter().map(|(c, n)| (*c, n.to_string())).collect();
    assert_eq!(got, want, "a further column named like a field gets a number; the photo stays out");
    let c = cols(&["Name", "Manager", "Dept"]);
    let got = data::linked_rows(&c, &Mapping::guess(&c));
    assert_eq!(got, vec![(0, "Name".to_string()), (1, "Manager".to_string()), (2, "Dept".to_string())]);
}

// the card masters Executive, Manager, Position (Fx's cards), no line master
fn masters(f: &mut Fx) -> data::Masters {
    for (i, k) in [Kind::Executive, Kind::Manager, Kind::Position].into_iter().enumerate() {
        let d = card_data(&mut f.doc, [W * 0.5, H * 0.5]);
        let nu = f.doc.intern(k.name_u());
        let mut m = Master::new(MasterHeader { id: i as u32 + 1, name: Some(nu), name_u: Some(nu), ..MasterHeader::default() });
        m.shapes.insert(None, 5, d).unwrap();
        f.doc.insert_master(m).unwrap();
    }
    data::Masters::of(&f.doc)
}

fn values(r: &[Vec<String>]) -> Vec<Vec<DataValue>> {
    r.iter().map(|r| r.iter().map(|s| DataValue::Text(s.clone())).collect()).collect()
}

#[test]
fn a_chart_built_linked_and_refreshed() {
    let mut f = fx();
    let ms = masters(&mut f);
    assert_eq!(ms.cards.len(), 3);
    let c = cols(&["ID", "Vorname", "Nachname", "Chef", "Titel", "Raum"]);
    let text = rows(&[&["1", "Anna", "Berger", "", "CEO", "1.01"], &["2", "Jonas", "Weber", "1", "Vertrieb", "2.01"], &["", "", "", "", "", ""], &["3", "Lea", "Schmidt", "2", "Innendienst", "2.02"]]);
    let m = Mapping::guess(&c);
    let got = data::read(&c, &text, &m);
    assert!(got.ok(), "{:?}", got.problems);
    let page = f.page;
    let (cards, _) = f.edit(|tx, eng| {
        let cards = data::build(tx, eng, page, &got.persons, &ms, [1.0, 10.0])?;
        let rs = data::recordset("Personen", &c, &values(&text), &m, &got.persons);
        let id = crate::data::add_recordset(tx, None, rs)?;
        let pairs: Vec<(ShapeRef, usize)> = cards.iter().copied().zip(0..).collect();
        data::link_cards(tx, eng, id, &pairs, &c, &m)?;
        Ok(cards)
    });
    assert_eq!(cards.len(), 3);
    assert_eq!(kind(&f.doc, cards[0]), Some(Kind::Executive));
    assert_eq!(kind(&f.doc, cards[1]), Some(Kind::Manager));
    assert_eq!(field(&f.doc, cards[1], "Name"), "Jonas Weber");
    assert_eq!(field(&f.doc, cards[1], "Title"), "Vertrieb");
    assert_eq!(field(&f.doc, cards[2], "Raum"), "2.02");
    assert_eq!(field(&f.doc, cards[2], "Vorname"), "Lea");
    let rs = &f.doc.data.recordsets[0];
    assert_eq!(rs.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["ID", "Vorname", "Nachname", "Chef", "Title", "Raum"]);
    assert_eq!(rs.key.len(), 1, "the identifier is the key");
    assert_eq!(rs.rows.len(), 3, "a row per person, the empty row left out");
    assert_eq!(f.doc.data_link(cards[2], rs.id), Some(3));
    let ch = chart(&f.doc, f.owner);
    assert_eq!(ch.roots, vec![cards[0]]);
    assert_eq!(ch.superior.get(&cards[2]), Some(&cards[1]));
    // a refresh: Jonas is Joachim and leads sales now, Lea moved to another room
    let new = values(&rows(&[&["1", "Anna", "Berger", "", "CEO", "1.01"], &["2", "Joachim", "Weber", "1", "Vertriebsleitung", "2.01"], &["3", "Lea", "Schmidt", "2", "Innendienst", "3.10"]]));
    let (res, _) = f.edit(|tx, eng| {
        let r = crate::data::refresh(tx, 1, &c, new, "2026-12-01T10:00:00")?;
        eng.recalc_cells(tx, &r.written)?;
        Ok(r)
    });
    assert_eq!((res.changed, res.added, res.removed), (2, 0, 0));
    assert!(res.conflicts.is_empty(), "{:?}", res.conflicts);
    assert_eq!(field(&f.doc, cards[1], "Name"), "Joachim Weber", "the name follows its first name");
    assert_eq!(field(&f.doc, cards[1], "Title"), "Vertriebsleitung");
    assert_eq!(field(&f.doc, cards[2], "Raum"), "3.10");
}

#[test]
fn many_subordinates_keep_the_table_order() {
    let mut f = fx();
    let ms = masters(&mut f);
    let c = cols(&["Name", "Manager"]);
    let names: Vec<String> = (0..25).map(|i| alloc::format!("P{i}")).collect();
    let r: Vec<Vec<String>> = names.iter().enumerate().map(|(i, n)| vec![n.clone(), if i == 0 { String::new() } else { "P0".into() }]).collect();
    let got = data::read(&c, &r, &Mapping::guess(&c));
    let page = f.page;
    let (cards, _) = f.edit(|tx, eng| data::build(tx, eng, page, &got.persons, &ms, [1.0, 10.0]));
    let ch = chart(&f.doc, f.owner);
    assert_eq!(ch.subs(cards[0]), &cards[1..]);
    assert_apart(&f, &cards, 0.0);
}

#[test]
fn a_chart_over_two_pages() {
    let mut f = fx();
    let ms = masters(&mut f);
    let page2 = f.doc.insert_page(Page::new(PageHeader { id: 1, ..PageHeader::default() })).unwrap();
    let p = tree8();
    let parts = data::split(&p, 2);
    let page1 = f.page;
    let (cards, _) = f.edit(|tx, eng| {
        let mut out = Vec::new();
        for (part, page) in parts.iter().zip([page1, page2]) {
            let sub = data::part_persons(&p, part);
            out.push(data::build(tx, eng, page, &sub, &ms, [1.0, 10.0])?);
        }
        // D (person 3) continues on the second page
        let d = out[0][parts[0].persons.iter().position(|&i| i == 3).unwrap()];
        let copy = out[1][0];
        data::continued(tx, d, copy, "Organigramm", "D", "Weiter auf „D“", "Zurück")?;
        Ok((d, copy, out))
    });
    let (d, copy, out) = cards;
    assert_eq!(out[0].len(), 7);
    assert_eq!(out[1].len(), 2);
    assert_eq!(kind(&f.doc, d), Some(Kind::Manager));
    assert_eq!(field(&f.doc, copy, "Name"), "D");
    let links = f.doc.hyperlinks(SheetRef::Shape(d));
    assert_eq!(links.len(), 1);
    assert_eq!((links[0].name(), links[0].text("SubAddress"), links[0].text("Description")), (Some("Row_1"), Some("D"), Some("Weiter auf „D“")));
    let back = f.doc.hyperlinks(SheetRef::Shape(copy));
    let name = f.doc.shape(d).unwrap().name();
    assert_eq!(back[0].text("SubAddress"), Some(alloc::format!("Organigramm/{name}").as_str()));
    assert_eq!(crate::structure::user_num(&f.doc, copy, data::COPY_OF), Some(f64::from(f.doc.shape(d).unwrap().id())));
    // F under the copy on its page
    let ch = chart(&f.doc, Owner::Page(page2));
    assert_eq!(ch.roots, vec![copy]);
    assert_eq!(ch.subs(copy), &[out[1][1]]);
}

// ---- 6. markers, teams, kinds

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
    assert_eq!(user_num(&f.doc, m, HAS_PHOTO), Some(1.0), "the placeholder hides behind the photo");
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
    assert_eq!(user_num(&f.doc, n, HAS_PHOTO), Some(1.0));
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
    // Bild löschen: no photo, the placeholder back with the frame hidden
    let (had, _) = f.edit(|tx, eng| remove_photo(tx, eng, n));
    assert!(had);
    assert!(photos(&f.doc, n).is_empty());
    assert_eq!(user_num(&f.doc, n, HAS_PHOTO), Some(0.0));
    assert_eq!(user_num(&f.doc, n, PHOTO), Some(0.0));
}

#[test]
fn cards_grow_and_shrink_about_their_middles() {
    let mut f = fx();
    let e = f.card(Kind::Executive, [5.0, 8.0]);
    let a = f.card(Kind::Position, [3.0, 6.0]);
    let b = f.card(Kind::Position, [7.0, 6.0]);
    f.line(e, a);
    f.line(e, b);
    let page = f.page;
    let (mid, w0) = (f.mid(e), f.bounds(e)[2] - f.bounds(e)[0]);
    // Breite vergrößern on every card: wider about the middle, the tree apart again
    let (changed, change) = f.edit(|tx, eng| resize(tx, eng, page, &[e, a, b], 0.5, 0.0));
    assert!(changed);
    let be = f.bounds(e);
    assert!(close(be[2] - be[0], w0 + 0.5) && close(be[3] - be[1], H));
    assert!(close(f.mid(e)[0], mid[0]) && close(f.mid(e)[1], mid[1]), "the root keeps its middle");
    let ch = chart(&f.doc, f.owner);
    assert_apart(&f, &ch.cards, 0.1);
    // one undo step takes it back
    let mut doc = f.doc.clone();
    assert!(change.unwrap().undo(&mut doc));
    let bu = ops::bounds(&doc, &[e]).unwrap();
    assert!(close(bu[2] - bu[0], w0));
    // Höhe verkleinern far below the smallest side: MIN_SIDE
    f.edit(|tx, eng| resize(tx, eng, page, &[a], 0.0, -5.0));
    let ba = f.bounds(a);
    assert!(close(ba[3] - ba[1], MIN_SIDE), "{ba:?}");
    // nothing left to shrink: no change
    let (again, _) = f.edit(|tx, eng| resize(tx, eng, page, &[a], 0.0, -1.0));
    assert!(!again);
    // a line is no card
    let line = f_line(&f.doc, f.owner);
    let (none, _) = f.edit(|tx, eng| resize(tx, eng, page, &[line], 1.0, 1.0));
    assert!(!none);
}

// (with JD20 and JD22) what a user puts on a card besides its data stays when its kind changes:
// comments, the bound row, alternative text, QuickInfo, its place in the reading order; a copied
// card has its comments
#[test]
fn a_card_keeps_its_comments_links_and_alt_text() {
    let mut f = fx();
    let mgr = card_master(&mut f, Kind::Manager);
    let pos = card_master(&mut f, Kind::Position);
    let (owner, page) = (f.owner, f.page);
    let (m, _) = f.edit(|tx, eng| place_card(tx, eng, page, mgr, [5.0, 6.0], 0));
    let who = crate::comments::Who { name: "Anna".into(), initials: "A".into() };
    let id = |f: &Fx, s: ShapeRef| f.doc.shape(s).unwrap().id();
    let im = id(&f, m);
    let (rs, _) = f.edit(|tx, _| {
        crate::comments::add(tx, 0, Some(im), &who, "Bitte prüfen", "2026-12-03T08:00:00")?;
        crate::a11y::set_alt_text(tx, SheetRef::Shape(m), "Karte", "Leitung Vertrieb")?;
        crate::a11y::set_comment(tx, m, "Tipp")?;
        crate::navorder::set_value(tx, m, 3500.0)?;
        let rows = vec![vec![DataValue::Text("1".into()), DataValue::Text("Anna".into())]];
        let set = crate::data::Recordset::from_table("T", &["Key".into(), "Name".into()], rows, &["Key".into()]);
        let rs = crate::data::add_recordset(tx, None, set)?;
        crate::data::link(tx, m, rs, 1)?;
        Ok(rs)
    });
    // a copy of the card has the comment too
    let clip = ops::copy(&f.doc, &[m]);
    let (copies, _) = f.edit(|tx, eng| ops::paste(tx, eng, owner, &clip, [3.0, 0.0]));
    let ic = id(&f, copies[0]);
    assert!(is_own_card(&f.doc, copies[0]));
    assert_eq!(f.doc.comments.thread(0, Some(ic)).len(), 1);
    let (new, change) = f.edit(|tx, eng| set_kind(tx, eng, &[m], pos, 0));
    let n = new[0];
    assert_eq!(kind(&f.doc, n), Some(Kind::Position));
    assert_eq!(f.doc.comments.thread(0, Some(id(&f, n))).iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["Bitte prüfen"]);
    assert_eq!(f.doc.data_link(n, rs), Some(1));
    let alt = crate::a11y::alt_text(&f.doc, SheetRef::Shape(n));
    assert_eq!((alt.title.as_str(), alt.description.as_str()), ("Karte", "Leitung Vertrieb"));
    assert_eq!(crate::a11y::comment(&f.doc, n), "Tipp");
    assert_eq!(crate::navorder::value(&f.doc, n), Some(3500.0));
    // one undo step
    let mut doc = f.doc.clone();
    assert!(change.unwrap().undo(&mut doc));
    assert_eq!((doc.comments.thread(0, Some(im)).len(), doc.data_link(m, rs)), (1, Some(1)));
}

// ---- 7. Visio's own charts

// a card as Visio's add-on marks it: User.Solsh and User.ShapeType, none of our cells; shape data
// Name and Title
fn visio_card(f: &mut Fx, shape_type: f64, name: &str, at: [f64; 2]) -> ShapeRef {
    let s = f.card(Kind::Position, at);
    f.edit(|tx, _| {
        let sh = SheetRef::Shape(s);
        let (user, kind) = (SecKey::one(tx.intern("User")), RowKey::Named(tx.intern(KIND)));
        tx.delete_row(sh, user, kind)?;
        let (c, n, t) = (tx.intern(VISIO_CARD), tx.intern(name), tx.intern("Titel"));
        tx.set_user(sh, "Solsh", Value::Text(c), Some(Unit::Str))?;
        tx.set_user(sh, "ShapeType", Value::Num(shape_type), None)?;
        tx.set_shape_data(sh, "Name", "Name", Value::Text(n))?;
        tx.set_shape_data(sh, "Title", "Titel", Value::Text(t))
    });
    s
}

#[test]
fn visio_cards_by_their_cells() {
    let mut f = fx();
    for (i, k) in VISIO_KINDS.into_iter().enumerate() {
        let s = visio_card(&mut f, i as f64, "A", [i as f64 * 3.0, 0.0]);
        assert_eq!((kind(&f.doc, s), visio_kind(&f.doc, s)), (Some(k), Some(k)));
        assert!(is_card(&f.doc, s) && !is_own_card(&f.doc, s));
    }
    // no card: another number, another class (the team frame), ShapeType alone (a subshape)
    for (t, solsh) in [(7.0, VISIO_CARD), (-1.0, VISIO_CARD), (0.5, VISIO_CARD), (1.0, "2"), (1.0, "")] {
        let s = visio_card(&mut f, t, "A", [0.0, 5.0]);
        f.edit(|tx, _| {
            let v = tx.intern(solsh);
            tx.set_user(SheetRef::Shape(s), "Solsh", Value::Text(v), Some(Unit::Str))
        });
        assert_eq!(kind(&f.doc, s), None, "{t} {solsh}");
    }
    // ours stays ours
    let own = f.card(Kind::Staff, [0.0, 9.0]);
    assert!(is_own_card(&f.doc, own) && visio_kind(&f.doc, own).is_none());
}

// a chart as Visio's sample draws it, from left to right: the executive, two managers right of it
// (one above, one below), two positions right of the first
fn sideways(f: &mut Fx) -> Vec<ShapeRef> {
    let v = vec![
        visio_card(f, 0.0, "E", [2.0, 10.0]),
        visio_card(f, 1.0, "M1", [6.0, 12.0]),
        visio_card(f, 1.0, "M2", [6.0, 8.0]),
        visio_card(f, 2.0, "P1", [10.0, 13.0]),
        visio_card(f, 2.0, "P2", [10.0, 11.0]),
    ];
    for (a, b) in [(0, 1), (0, 2), (1, 3), (1, 4)] {
        f.line(v[a], v[b]);
    }
    v
}

#[test]
fn a_chart_of_visio_keeps_its_places() {
    let mut f = fx();
    let v = sideways(&mut f);
    let (owner, page) = (f.owner, f.page);
    let at = |f: &Fx| v.iter().map(|&s| f.mid(s)).collect::<Vec<_>>();
    let before = at(&f);
    let ch = chart(&f.doc, owner);
    assert_eq!((ch.roots.clone(), ch.subs(v[0]).len(), ch.subs(v[1]).len()), (vec![v[0]], 2, 2));
    assert!(v.iter().all(|&c| visio_tree(&f.doc, &ch, c)));
    let same = |a: &[[f64; 2]], b: &[[f64; 2]], skip: &[usize]| a.iter().zip(b).enumerate().all(|(i, (p, q))| skip.contains(&i) || (close(p[0], q[0]) && close(p[1], q[1])));
    // a card of ours dropped on M1: below P2 in their column, on M2: right of it (its tree grows
    // to the right), the others stay
    let m1 = f.mid(v[1]);
    let a = f.card(Kind::Position, m1);
    let (sup, _) = f.edit(|tx, eng| dropped(tx, eng, owner, a, LineFrom::Plain));
    assert_eq!(sup, Some(v[1]));
    let p = f.mid(a);
    assert!(close(p[0], 10.0) && p[1] < 11.0 - H, "{p:?}");
    let m2 = f.mid(v[2]);
    let b = f.card(Kind::Position, m2);
    f.edit(|tx, eng| dropped(tx, eng, owner, b, LineFrom::Plain));
    let p = f.mid(b);
    assert!(p[0] > 6.0 + W && close(p[1], 8.0), "{p:?}");
    assert!(same(&before, &at(&f), &[]), "the others stay");
    let ch = chart(&f.doc, owner);
    assert_eq!((ch.superior.get(&a), ch.superior.get(&b)), (Some(&v[1]), Some(&v[2])));
    assert_apart(&f, &ch.cards, 0.1);
    // its line from the superior's right side to its left side, as the tree grows
    let g = glue::glued(&f.doc, ch.line[&a]);
    assert_eq!(g, [Target::Point { shape: v[1], row: 1 }, Target::Point { shape: a, row: 3 }]);
    // a card in the way: the next one goes past it, its own subordinate's line follows
    let wall = f.card(Kind::Position, [10.0, 9.0]);
    let boss = visio_card(&mut f, 1.0, "B", m1);
    let under = visio_card(&mut f, 2.0, "U", [20.0, 20.0]);
    let line = f.line(boss, under);
    f.edit(|tx, eng| dropped(tx, eng, owner, boss, LineFrom::Plain));
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.superior.get(&boss), Some(&v[1]));
    assert_apart(&f, &ch.cards, 0.1);
    assert!(f.bounds(boss)[3] < f.bounds(wall)[1], "below the card in the way");
    let (b, l) = (f.bounds(boss), ops::bounds(&f.doc, &[line]).unwrap());
    assert!(l[0] <= b[2] + 1e-6 && l[1] <= b[3] + 1e-6, "its own line starts at it: {b:?} {l:?}");
    assert!(close(f.mid(under)[0], 20.0) && close(f.mid(under)[1], 20.0));
    f.edit(|tx, _| tx.delete_shapes(&[wall]));
    // a wider card, two that change places: nothing else moves
    f.edit(|tx, eng| resize(tx, eng, page, &[v[1]], 0.5, 0.0));
    assert!(same(&before, &at(&f), &[]), "about its middle");
    let (moved, _) = f.edit(|tx, eng| move_in_order(tx, eng, owner, v[3], 1));
    assert!(moved);
    assert!(same(&before, &at(&f), &[3, 4]));
    assert!(close(f.mid(v[3])[1], 11.0) && close(f.mid(v[4])[1], 13.0));
    // asked for, it is laid out like any other
    f.edit(|tx, eng| {
        let o = Opts::from_page(tx.doc(), page);
        relayout(tx, eng, owner, &[], &o)
    });
    let ch = chart(&f.doc, owner);
    assert!(ch.superior.iter().all(|(&c, &p)| f.bounds(c)[3] < f.bounds(p)[1]), "below their superiors");
    assert_apart(&f, &ch.cards, 0.1);
}

#[test]
fn a_team_in_a_chart_of_visio() {
    let mut f = fx();
    let v = sideways(&mut f);
    let (owner, page) = (f.owner, f.page);
    let mgr = card_master(&mut f, Kind::Manager);
    let pos = card_master(&mut f, Kind::Position);
    let before: Vec<_> = v.iter().map(|&s| f.mid(s)).collect();
    let at = f.mid(v[2]);
    // Drei Positionen on M2: a manager beside it with its team; Mehrere Shapes on M1: two more
    let (team, _) = f.edit(|tx, eng| add_team(tx, eng, page, at, Some(v[2]), Some(mgr), pos, 3, LineFrom::Plain, 0));
    let (more, _) = f.edit(|tx, eng| add_team(tx, eng, page, at, Some(v[1]), None, pos, 2, LineFrom::Plain, 0));
    let ch = chart(&f.doc, owner);
    assert_eq!(ch.superior.get(&team[0]), Some(&v[2]));
    assert_eq!(ch.subs(team[0]).len(), 3);
    assert_eq!(ch.subs(v[1]).len(), 4);
    assert!(more.iter().all(|&m| close(f.mid(m)[0], 10.0)), "in their column");
    assert_apart(&f, &ch.cards, 0.1);
    assert!(v.iter().zip(&before).all(|(&s, p)| close(f.mid(s)[0], p[0]) && close(f.mid(s)[1], p[1])));
}

#[test]
fn commands_of_our_cards_leave_visios_alone() {
    let mut f = fx();
    let v = sideways(&mut f);
    let owner = f.owner;
    let pos = card_master(&mut f, Kind::Position);
    let clean = |f: &Fx, s: ShapeRef| [STYLE, PHOTO, HAS_PHOTO, COLLAPSED].iter().all(|n| user_num(&f.doc, s, n).is_none());
    f.edit(|tx, eng| set_style(tx, eng, &v, 2));
    f.edit(|tx, eng| show_photo(tx, eng, &v, true));
    let (new, _) = f.edit(|tx, eng| set_kind(tx, eng, &[v[1]], pos, 0));
    assert!(new.is_empty());
    let (typed, _) = f.edit(|tx, eng| text_edited(tx, eng, v[1]));
    assert!(!typed);
    {
        let mut tx = f.doc.transaction("refused");
        assert_eq!(set_photo(&mut tx, &mut f.eng, v[1], &png(4, 4)), Err(EditError::Invalid));
        assert_eq!(collapse(&mut tx, &mut f.eng, owner, v[1], true), Err(EditError::Invalid));
    }
    assert!(v.iter().all(|&s| clean(&f, s)));
    // the table takes them
    let (h, rows) = data::table(&f.doc, owner);
    let col = |n: &str| h.iter().position(|x| x == n).unwrap();
    assert_eq!(rows.len(), 5);
    assert_eq!((rows[1][col("Name")].as_str(), rows[1][col("Kind")].as_str()), ("M1", "Manager"));
    assert_eq!(rows[1][col("Reports to")], rows[0][col("ID")]);
}

// the assistant beside Visio's masters of the same names: ours by their cell; a master of no kind
// but the right name counts, Visio's does not
#[test]
fn our_masters_beside_visios() {
    let mut f = fx();
    let theirs = card_master(&mut f, Kind::Manager);
    f.edit(|tx, _| {
        let slot = tx.doc().master(theirs).unwrap().master_shape().unwrap();
        let sh = SheetRef::Shape(ShapeRef { owner: Owner::Master(theirs), slot });
        let (user, kind) = (SecKey::one(tx.intern("User")), RowKey::Named(tx.intern(KIND)));
        tx.delete_row(sh, user, kind)?;
        let c = tx.intern(VISIO_CARD);
        tx.set_user(sh, "Solsh", Value::Text(c), Some(Unit::Str))?;
        tx.set_user(sh, "ShapeType", Value::Num(1.0), None)
    });
    assert!(data::Masters::of(&f.doc).cards.is_empty());
    let ours = card_master(&mut f, Kind::Manager);
    assert_eq!(data::Masters::of(&f.doc).cards.get(&Kind::Manager), Some(&ours));
}

// the first line of the page
fn f_line(doc: &Document, owner: Owner) -> ShapeRef {
    doc.top_shapes(owner).find(|&s| glue::is_one_d(doc, s)).unwrap()
}

// ---- 8. (JD49) the styles of Organigramm › Shapes

// card_master in style `design` (User.JFD_OrgDesign, NameU "<kind> <design>"), its photo slot
// (PL, PB, PS, Pad) and whether a new card shows the photo's place
fn style_master(f: &mut Fx, kind: Kind, design: &str, show: bool) -> MasterRef {
    let m = card_master(f, kind);
    f.edit(|tx, _| {
        // (JD49) as the stencils name them ("Manager Coin JFD"): the style is User.JFD_OrgDesign, not the NameU
        let nu = alloc::format!("{} {design} JFD", kind.name_u());
        tx.rename_master(m, &nu, &nu)?;
        let slot = tx.doc().master(m).unwrap().master_shape().unwrap();
        let sh = SheetRef::Shape(ShapeRef { owner: Owner::Master(m), slot });
        let d = tx.intern(design);
        tx.set_user(sh, DESIGN, Value::Text(d), Some(Unit::Str))?;
        for (n, v) in [("Pad", 0.08), ("PL", 0.1), ("PB", 0.3), ("PS", 0.4)] {
            tx.set_user(sh, n, Value::Num(v), None)?;
        }
        tx.set_user(sh, PHOTO, Value::Num(if show { 1.0 } else { 0.0 }), Some(Unit::Bool))?;
        tx.set_user(sh, HAS_PHOTO, Value::Num(0.0), Some(Unit::Bool))
    });
    m
}

#[test]
fn style_names() {
    assert!(same_design("", "Cards"));
    assert!(same_design(" coin ", "Coin"));
    assert!(!same_design("Coin", ""));
    let mut f = fx();
    let a = f.card(Kind::Position, [1.0, 1.0]);
    assert_eq!(design(&f.doc, a), "", "SH-049's cards have none");
}

// the masters of a drawing by style; a style's reporting line found by its cell
#[test]
fn masters_by_style() {
    let mut f = fx();
    let k = card_master(&mut f, Kind::Manager);
    let c = style_master(&mut f, Kind::Manager, "Coin", true);
    let s = style_master(&mut f, Kind::Position, "Stone", false);
    assert_eq!(data::Masters::of(&f.doc).cards.get(&Kind::Manager), Some(&k), "the first of each kind");
    assert_eq!(data::Masters::of_design(&f.doc, "").cards.get(&Kind::Manager), Some(&k));
    assert_eq!(data::Masters::of_design(&f.doc, "Cards").cards.get(&Kind::Manager), Some(&k));
    let coin = data::Masters::of_design(&f.doc, "coin");
    assert_eq!((coin.cards.get(&Kind::Manager), coin.cards.len()), (Some(&c), 1));
    assert_eq!(data::Masters::of_design(&f.doc, "Stone").cards.get(&Kind::Position), Some(&s));
    assert_eq!(master_design(&f.doc, c), "Coin");
    // a line master of a style: no NameU "Reporting line", User.JFD_OrgLine "Solid"
    assert_eq!(line_master(&f.doc), None);
    let l = card_master(&mut f, Kind::Position);
    f.edit(|tx, _| {
        tx.rename_master(l, "Reporting line Coin", "Reporting line Coin")?;
        let slot = tx.doc().master(l).unwrap().master_shape().unwrap();
        let sh = SheetRef::Shape(ShapeRef { owner: Owner::Master(l), slot });
        let (user, kind) = (SecKey::one(tx.intern("User")), RowKey::Named(tx.intern(KIND)));
        tx.delete_row(sh, user, kind)?;
        let v = tx.intern("Solid");
        tx.set_user(sh, LINE, Value::Text(v), Some(Unit::Str))
    });
    assert!(is_line_master(&f.doc, l));
    assert_eq!(line_master(&f.doc), Some(l));
    assert_eq!(data::Masters::of(&f.doc).line, Some(l));
    assert!(!data::Masters::of(&f.doc).cards.values().any(|&m| m == l), "the line is no card");
}

// Organigramm › Shapes: every card in another style of its kind -- tree, data, places, the photo,
// the arrangement stay; the photo's place of a card without a photo is the new style's; one undo
// step; a card in that style already is left alone
#[test]
fn a_style_swaps_the_masters_and_keeps_the_rest() {
    let mut f = fx();
    let mgr = card_master(&mut f, Kind::Manager);
    let pos = card_master(&mut f, Kind::Position);
    let coin: BTreeMap<Kind, MasterRef> = [Kind::Executive, Kind::Manager, Kind::Position].into_iter().map(|k| (k, style_master(&mut f, k, "Coin", true))).collect();
    let (owner, page) = (f.owner, f.page);
    let e = f.card(Kind::Executive, [5.0, 8.0]);
    let (m, _) = f.edit(|tx, eng| place_card(tx, eng, page, mgr, [5.0, 6.0], 0));
    let (p, _) = f.edit(|tx, eng| place_card(tx, eng, page, pos, [5.0, 4.0], 0));
    f.line(e, m);
    f.line(m, p);
    f.edit(|tx, eng| {
        set_field(tx, eng, m, "Name", "Anna Berger")?;
        set_field(tx, eng, p, "Name", "Lea Kraus")?;
        set_arrangement(tx, eng, owner, &[m], Arrange::VerticalRight)?;
        set_photo(tx, eng, m, &png(40, 30)).map(|_| ())
    });
    let before: Vec<[f64; 2]> = [e, m, p].iter().map(|&s| f.mid(s)).collect();
    let line = f_line(&f.doc, owner);
    let (new, change) = f.edit(|tx, eng| set_design(tx, eng, &[e, m, p, line], &coin, "Coin", 0));
    assert_eq!(new.len(), 3, "the line is no card");
    // one undo step takes the switch back
    let mut doc = f.doc.clone();
    assert!(change.unwrap().undo(&mut doc));
    assert_eq!((kind(&doc, m), design(&doc, m)), (Some(Kind::Manager), String::new()));
    assert_eq!(photos(&doc, m).len(), 1);
    assert_eq!(chart(&doc, owner).superior.get(&p), Some(&m));
    let ch = chart(&f.doc, owner);
    let [ne, nm, np] = [new[0], new[1], new[2]];
    for (&n, k) in new.iter().zip([Kind::Executive, Kind::Manager, Kind::Position]) {
        assert_eq!(kind(&f.doc, n), Some(k));
        assert_eq!(design(&f.doc, n), "Coin");
    }
    for (&n, b) in new.iter().zip(&before) {
        let a = f.mid(n);
        assert!(close(a[0], b[0]) && close(a[1], b[1]), "the places stay: {a:?} {b:?}");
    }
    assert_eq!(field(&f.doc, nm, "Name"), "Anna Berger");
    assert_eq!(field(&f.doc, np, "Name"), "Lea Kraus");
    assert_eq!(ch.superior.get(&nm), Some(&ne));
    assert_eq!(ch.subs(nm), &[np]);
    assert_eq!(arrangement(&f.doc, nm), Arrange::VerticalRight);
    // the photo comes along, in the new style's slot (PB: its bottom)
    let pics = photos(&f.doc, nm);
    assert_eq!(pics.len(), 1);
    assert_eq!(user_num(&f.doc, nm, HAS_PHOTO), Some(1.0));
    assert_eq!(user_num(&f.doc, nm, PHOTO), Some(1.0));
    let mut tx = f.doc.transaction("recalc");
    let mut sheets = Vec::new();
    push_tree(tx.doc(), nm, &mut sheets);
    f.eng.recalc(&mut tx, &sheets).unwrap();
    tx.commit();
    let fr = ops::frame(&f.doc, nm);
    let want = fr.at([0.1 + 0.2, 0.3 + 0.2]);
    let got = f.mid(pics[0]);
    assert!(close(got[0], want[0]) && close(got[1], want[1]), "the photo in the slot: {got:?} {want:?}");
    // no photo: the style's own photo place (Coin shows it)
    assert_eq!(user_num(&f.doc, np, PHOTO), Some(1.0));
    // already in the style: nothing to do
    let (again, _) = f.edit(|tx, eng| set_design(tx, eng, &new, &coin, "coin", 0));
    assert!(again.is_empty());
    // and back to SH-049's cards: their masters, the photo place as SH-049's master has it
    let cards: BTreeMap<Kind, MasterRef> = [(Kind::Manager, mgr), (Kind::Position, pos)].into_iter().collect();
    let (back, _) = f.edit(|tx, eng| set_design(tx, eng, &new, &cards, "", 0));
    assert_eq!(back.len(), 3);
    assert_eq!(kind(&f.doc, back[0]), Some(Kind::Executive), "a kind the style has no master for keeps its kind");
    assert_eq!(design(&f.doc, back[1]), "");
    assert_eq!(photos(&f.doc, back[1]).len(), 1);
    assert_ne!(user_num(&f.doc, back[2], PHOTO), Some(1.0), "the style's photo place does not come along");
}
