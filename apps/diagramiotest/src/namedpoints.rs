// namedpoints -- (JD28 follow-up) connection points with names (Connection rows with N: Top, Left,
// Right, Bottom, Float, as Visio's organization chart cards have them) glued, edited, written and read
// back
//
//   check(h)          group "namedpoints": the drawing of `build` and the edited one of `edited`
//                     written as .vsdx and read back: the same Connect entries (ToCell with the name,
//                     ToPart with the place), Connection rows and glue formulas; after reading the
//                     targets moved: the ends and the control point follow
//   write(dir)        --write-named-points DIR: named_points.vsdx (JFDiagrammer's glue_named.uis uses
//                     it as its fixture) and named_points-edited.vsdx, for the Visio counter-check
//
// Everything is built here; nothing comes from Visio.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::ops::{self, Basic};
use diagram_core::pointglue::{self, Anchor};
use diagram_core::{instance, CellAddr, DocKind, Document, EditError, MasterRef, Owner, RowKey, SecKey, ShapeRef, SheetRef, Text, Transaction, Value};
use diagram_io::vsdx::{self, Measure, WriteOptions};

use crate::pointglue::{close, connects, rows};
use crate::H;

/// a page with
/// * `own`: a rectangle with five named rows of its own (Float lies where Top is, by formula)
/// * `cards`: three instances of the master "Karte" (four named rows): as it is, without "Left", with
///   two rows more (Row_5 by the connection point tool, Row_6 at a vertex)
/// * `plain`: a rectangle with two numbered rows
/// * `bus`: a bar whose control point is glued to the bottom of the second card
struct Built {
    doc: Document,
    own: ShapeRef,
    cards: [ShapeRef; 3],
    plain: ShapeRef,
    bus: ShapeRef,
    // own Right -> card 0 Left; card 0 Bottom -> card 1 Top; card 0 Right -> card 2 Row_5; own
    // Bottom -> plain's top point; card 2 Row_6 -> free
    conns: [ShapeRef; 5],
}

const FOUR: [(&str, &str, &str); 4] = [("Top", "Width*0.5", "Height*1"), ("Left", "Width*0", "Height*0.5"), ("Right", "Width*1", "Height*0.5"), ("Bottom", "Width*0.5", "Height*0")];

// a Connection row with Visio's cells
fn point(tx: &mut Transaction, sheet: SheetRef, key: RowKey, x: &str, y: &str) -> Result<(), EditError> {
    let sk = SecKey::one(tx.intern("Connection"));
    let rk = tx.add_row(sheet, sk, Some(key), None)?;
    for (n, f) in [("X", x), ("Y", y)] {
        let c = tx.intern(n);
        tx.set_formula(sheet, &CellAddr::row(sk, rk, c), f)?;
    }
    for n in ["DirX", "DirY", "Type", "AutoGen"] {
        let c = tx.intern(n);
        tx.set_constant(sheet, &CellAddr::row(sk, rk, c), Value::Num(0.0), None)?;
    }
    Ok(())
}

fn four(tx: &mut Transaction, sheet: SheetRef) -> Result<(), EditError> {
    for (n, x, y) in FOUR {
        let k = RowKey::Named(tx.intern(n));
        point(tx, sheet, k, x, y)?;
    }
    Ok(())
}

// the number of the point with this name
fn number(doc: &Document, s: ShapeRef, name: &str) -> Result<u32, EditError> {
    let key = doc.sym(name).map(RowKey::Named);
    glue::connection_rows(doc, s).into_iter().find(|r| Some(r.1) == key).map(|r| r.0).ok_or(EditError::NoRow)
}

// the place and the target of a point
fn at(doc: &Document, s: ShapeRef, name: &str) -> Result<([f64; 2], Target), EditError> {
    let row = number(doc, s, name)?;
    Ok((pointglue::point_at(doc, s, row).ok_or(EditError::NoRow)?, Target::Point { shape: s, row }))
}

fn card_master(tx: &mut Transaction, eng: &mut Engine) -> Result<MasterRef, EditError> {
    let m = tx.add_master("Karte", "Card")?;
    let s = ops::new_shape(tx, eng, Owner::Master(m), Basic::Rectangle, [0.0, 0.0], [1.4, 0.8])?;
    four(tx, SheetRef::Shape(s))?;
    eng.recalc(tx, &[SheetRef::Shape(s), SheetRef::Master(m)])?;
    Ok(m)
}

fn build_in(doc: &mut Document) -> Result<(ShapeRef, [ShapeRef; 3], ShapeRef, ShapeRef, [ShapeRef; 5]), EditError> {
    let page = doc.pages().next().ok_or(EditError::NoPage)?;
    let owner = Owner::Page(page);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Benannte Verbindungspunkte");
    let m = card_master(&mut tx, &mut eng)?;
    let own = ops::new_shape(&mut tx, &mut eng, owner, Basic::Rectangle, [0.6, 7.0], [2.0, 7.8])?;
    four(&mut tx, SheetRef::Shape(own))?;
    let k = RowKey::Named(tx.intern("Float"));
    point(&mut tx, SheetRef::Shape(own), k, "Connections.Top.X", "Connections.Top.Y")?;
    let plain = ops::new_shape(&mut tx, &mut eng, owner, Basic::Rectangle, [0.6, 5.0], [2.0, 5.8])?;
    point(&mut tx, SheetRef::Shape(plain), RowKey::Index(0), "Width*0.5", "Height*1")?;
    point(&mut tx, SheetRef::Shape(plain), RowKey::Index(1), "Width*1", "Height*0.5")?;
    eng.recalc(&mut tx, &[SheetRef::Shape(own), SheetRef::Shape(plain)])?;
    let mut cards = [own; 3];
    for (c, (x, y)) in cards.iter_mut().zip([(4.1, 7.4), (4.1, 5.4), (6.9, 5.4)]) {
        *c = instance::place(&mut tx, page, m, x, y, 0)?;
    }
    for (s, t) in [(own, "Eigene"), (plain, "Nummern"), (cards[0], "Karte"), (cards[1], "Ohne Left"), (cards[2], "Mehr")] {
        ops::set_text(&mut tx, &mut eng, s, Text::plain(t))?;
    }
    let left = number(tx.doc(), cards[1], "Left")?;
    pointglue::delete_point(&mut tx, &mut eng, cards[1], left)?;
    let r5 = pointglue::add_point(&mut tx, &mut eng, cards[2], [6.55, 5.8])?;
    let r6 = pointglue::anchor_point(&mut tx, &mut eng, cards[2], Anchor::Vertex { section: 0, row: 2 })?;
    if (r5, r6) != (4, 5) {
        return Err(EditError::Invalid);
    }
    let pairs = [((own, "Right"), (cards[0], "Left")), ((cards[0], "Bottom"), (cards[1], "Top")), ((cards[0], "Right"), (cards[2], "Row_5"))];
    let mut conns = [own; 5];
    for (c, (a, b)) in conns.iter_mut().zip(pairs) {
        let (a, b) = (at(tx.doc(), a.0, a.1)?, at(tx.doc(), b.0, b.1)?);
        *c = glue::new_connector(&mut tx, &mut eng, owner, a, b)?;
    }
    let (a, b) = (at(tx.doc(), own, "Bottom")?, ([1.3, 5.8], Target::Point { shape: plain, row: 0 }));
    conns[3] = glue::new_connector(&mut tx, &mut eng, owner, a, b)?;
    let a = at(tx.doc(), cards[2], "Row_6")?;
    conns[4] = glue::new_line(&mut tx, &mut eng, owner, a, ([7.8, 4.0], Target::None))?;
    let bus = ops::new_shape(&mut tx, &mut eng, owner, Basic::Rectangle, [0.6, 3.0], [7.6, 3.15])?;
    let row = crate::pointglue::add_control(&mut tx, &mut eng, bus)?;
    let (p, t) = at(tx.doc(), cards[1], "Bottom")?;
    pointglue::glue_control(&mut tx, &mut eng, bus, row, p, t)?;
    let _ = tx.commit();
    Ok((own, cards, plain, bus, conns))
}

fn build() -> Result<Built, String> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let (own, cards, plain, bus, conns) = build_in(&mut doc).map_err(|e| format!("{e:?}"))?;
    Ok(Built { doc, own, cards, plain, bus, conns })
}

// the edits of the counter-check: Top of `own` goes (Float keeps its place), its Right end onto
// Float; a card wider; the first card moved; the second card's Top goes (the end glued there is let go)
fn edited(b: &mut Built) -> Result<(), EditError> {
    let page = b.doc.pages().next().ok_or(EditError::NoPage)?;
    let mut eng = Engine::new();
    let mut tx = b.doc.transaction("Ändern");
    let top = number(tx.doc(), b.own, "Top")?;
    pointglue::delete_point(&mut tx, &mut eng, b.own, top)?;
    let (p, t) = at(tx.doc(), b.own, "Float")?;
    glue::glue(&mut tx, &mut eng, b.conns[0], End::Begin, p, t)?;
    let top = number(tx.doc(), b.cards[1], "Top")?;
    pointglue::delete_point(&mut tx, &mut eng, b.cards[1], top)?;
    let mut f = ops::frame(tx.doc(), b.cards[2]);
    f.w *= 1.25;
    ops::set_frame(&mut tx, &mut eng, b.cards[2], &f)?;
    ops::move_shapes(&mut tx, &mut eng, &[b.cards[0]], [0.2, 0.6])?;
    let deps = glue::dependents(tx.doc(), Owner::Page(page), &[b.cards[0], b.cards[1], b.cards[2]]);
    glue::update(&mut tx, &mut eng, &deps)?;
    let _ = tx.commit();
    Ok(())
}

fn has(list: &[String], what: &[&str]) -> bool {
    what.iter().all(|w| list.iter().any(|c| c.ends_with(w)))
}

// written and read back: the same entries, rows and glue formulas; then the cards and `own` moved
fn round(h: &mut H, name: &str, b: &Built) {
    let before = connects(&b.doc);
    let back = match vsdx::write(&b.doc, &WriteOptions::DEFAULT).map(|bytes| vsdx::read(&bytes, &vsdx::Limits::VSDX)) {
        Ok(Ok(l)) => l.doc,
        Ok(Err(e)) => return h.check(&format!("{name}: read back"), false, format!("{e}")),
        Err(e) => return h.check(&format!("{name}: write"), false, format!("{e}")),
    };
    let after = connects(&back);
    h.check(&format!("{name}: the same Connect entries"), after == before, format!("{} entries", after.len()));
    let Some(page) = back.pages().next() else { return };
    let owner = Owner::Page(page);
    let again = |s: ShapeRef| b.doc.shape(s).and_then(|x| back.shape_by_id(owner, x.id())).unwrap_or(s);
    let all: Vec<ShapeRef> = [b.own, b.plain, b.bus].into_iter().chain(b.cards).collect();
    let bad: Vec<String> = all.iter().filter(|&&s| rows(&b.doc, s) != rows(&back, again(s))).map(|&s| format!("{}/ {}", rows(&b.doc, s), rows(&back, again(s)))).collect();
    h.check(&format!("{name}: the Connection rows unchanged"), bad.is_empty(), bad.concat());
    let same = b.conns.iter().all(|&c| {
        let (x, y) = (glue::glued(&b.doc, c), glue::glued(&back, again(c)));
        let id = |doc: &Document, t: Target| match t {
            Target::Point { shape, row } => (doc.shape(shape).map(|s| s.id()), Some(row)),
            Target::Shape(shape) => (doc.shape(shape).map(|s| s.id()), None),
            Target::None => (None, None),
        };
        (0..2).all(|i| id(&b.doc, x[i]) == id(&back, y[i]))
    });
    h.check(&format!("{name}: glued to the same points"), same, String::new());
    let (cards, conns, bus, own) = (b.cards.map(again), b.conns.map(again), again(b.bus), again(b.own));
    let mut back = back;
    let mut eng = Engine::new();
    let mut tx = back.transaction("Verschieben");
    let moved = [own, cards[0], cards[1], cards[2]];
    let r = ops::move_shapes(&mut tx, &mut eng, &moved, [0.25, -0.5]).and_then(|_| {
        let deps = glue::dependents(tx.doc(), owner, &moved);
        glue::update(&mut tx, &mut eng, &deps)
    });
    let _ = tx.commit();
    // every glued end lies on its point
    let mut off = Vec::new();
    for &c in &conns {
        let (Some((p, q)), g) = (glue::ends(&back, c), glue::glued(&back, c)) else { continue };
        for (e, t) in [(p, g[0]), (q, g[1])] {
            if let Target::Point { shape, row } = t {
                if !pointglue::point_at(&back, shape, row).is_some_and(|w| close(w, e)) {
                    off.push(format!("{c:?} {e:?}"));
                }
            }
        }
    }
    let ctl = ops::controls(&back, bus).first().map_or([f64::NAN; 2], |c| c.at);
    let want = at(&back, cards[1], "Bottom").map_or([0.0; 2], |p| p.0);
    h.check(&format!("{name}: after reading everything follows"), r.is_ok() && off.is_empty() && close(ctl, want), format!("{off:?} {ctl:?} {want:?}"));
}

pub(crate) fn check(h: &mut H) {
    let mut b = match build() {
        Ok(b) => b,
        Err(e) => return h.check("namedpoints: build the drawing", false, e),
    };
    let c = connects(&b.doc);
    let want = ["Connections.Right.X 102", "Connections.Left.X 101", "Connections.Bottom.X 103", "Connections.Top.X 100", "Connections.Row_5.X 104", "Connections.X1 100", "Connections.Row_6.X 105", "Connections.Bottom.X 102"];
    h.check("namedpoints: ToCell names the row, ToPart its place (a deleted row does not count)", c.len() == 10 && has(&c, &want), format!("{c:?}"));
    round(h, "namedpoints: drawing", &b);
    if let Err(e) = edited(&mut b) {
        return h.check("namedpoints: edit the drawing", false, format!("{e:?}"));
    }
    let c = connects(&b.doc);
    // own: Left, Right, Bottom, Float now; card 1: Right, Bottom
    let want = ["Connections.Float.X 103", "Connections.Bottom.X 102", "Connections.Bottom.X 101"];
    h.check("namedpoints: after the edits", c.len() == 9 && has(&c, &want), format!("{c:?}"));
    round(h, "namedpoints: edited", &b);
}

/// --write-named-points DIR: named_points.vsdx and named_points-edited.vsdx
pub(crate) fn write(dir: &str) -> i32 {
    let mut b = match build() {
        Ok(b) => b,
        Err(e) => {
            crate::out(&format!("build: {e}\n"));
            return 1;
        }
    };
    let ok = crate::stencil_business::save(&b.doc, &format!("{dir}/named_points.vsdx"));
    if let Err(e) = edited(&mut b) {
        crate::out(&format!("edit: {e:?}\n"));
        return 1;
    }
    i32::from(!(crate::stencil_business::save(&b.doc, &format!("{dir}/named_points-edited.vsdx")) && ok))
}
