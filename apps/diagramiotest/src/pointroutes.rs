// pointroutes -- (JD28 follow-up, CN-01, CN-05) connectors at connection points in a drawing built as
// JFDiagrammer builds it: two pages per routing style with six pairs of boxes each, the second with both ends
// glued to whole shapes that have a connection point in the middle of each side; the ways written and
// read back; named and numbered points alike
//
//   check(h)          group "pointroutes": every way leaves and reaches its shapes from outside (no
//                     piece but the first and the last touches them); the same ways at numbered points
//                     as at named ones; written and read back unchanged, also after a move; the ends at whole
//                     shapes stand on a connection point
//   write(dir)        --write-point-routes DIR: jd28-wege-an-punkten.vsdx and, for the Visio
//                     counter-check, jd28-wege-an-punkten-erwartet.txt: the ways before and after every B
//                     moved 0.3 in to the right and 0.2 in up ("page|pair|way|way|ConFixedCode")
//
// What the ways must be in detail is in route_points.rs, route_walk.rs and their tests (measured in
// Visio 16).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, Target};
use diagram_core::ops::{self, Basic};
use diagram_core::{CellAddr, DocKind, Document, EditError, Owner, RowKey, SecKey, ShapeRef, SheetRef, Text, Transaction, Value};
use diagram_io::vsdx::{self, Measure, WriteOptions};

use crate::H;

// i18n: none (the file is for the user's look in Visio)
const STYLES: [(i64, &str); 5] = [(1, "Rechtwinklig"), (3, "Organigramm oben-unten"), (4, "Organigramm links-rechts"), (5, "Flussdiagramm oben-unten"), (17, "Einfach oben-unten")];

/// a pair: its name, where B lies from A, A's point (X, Y of Width, Height, DirX), B's one (None: the
/// whole shape)
struct Pair {
    name: &'static str,
    to: [f64; 2],
    from: [f64; 3],
    end: Option<[f64; 2]>,
}

const PAIRS: [Pair; 6] = [
    Pair { name: "Seite", to: [2.0, -1.4], from: [1.0, 0.5, 0.0], end: Some([0.0, 0.5]) },
    Pair { name: "Herum", to: [0.2, -1.6], from: [1.0, 0.5, 0.0], end: Some([0.0, 0.5]) },
    Pair { name: "Ecke", to: [1.9, -1.5], from: [1.0, 1.0, 0.0], end: Some([0.5, 1.0]) },
    Pair { name: "Innen", to: [2.0, -1.3], from: [0.5, 0.1, 0.0], end: Some([0.5, 0.0]) },
    Pair { name: "Ganz", to: [1.9, -1.4], from: [1.0, 0.25, 0.0], end: None },
    Pair { name: "Richtung", to: [2.0, -1.5], from: [0.5, 0.5, -1.0], end: Some([0.0, 0.5]) },
];

// the second page of a style: where B lies from A, both with the points of MIDS, glued as whole shapes
const WHOLE: [(&str, [f64; 2]); 6] = [("Über Eck", [2.0, -1.4]), ("Versetzt", [0.3, -1.5]), ("Daneben", [2.0, -0.2]), ("Darunter", [0.0, -1.5]), ("Wenig gemeinsam", [2.0, -0.45]), ("Knapp", [1.9, -0.75])];
const MIDS: [(&str, [f64; 2]); 4] = [("Top", [0.5, 1.0]), ("Left", [0.0, 0.5]), ("Right", [1.0, 0.5]), ("Bottom", [0.5, 0.0])];

struct Built {
    doc: Document,
    // per page (a style's two one after the other), per pair: A, B, the connector
    pairs: Vec<[[ShapeRef; 3]; 6]>,
}

// a Connection row at a part of the shape's size
fn point(tx: &mut Transaction, s: ShapeRef, name: Option<&str>, at: [f64; 2], dir_x: f64) -> Result<(), EditError> {
    let sk = SecKey::one(tx.intern("Connection"));
    let key = match name {
        Some(n) => RowKey::Named(tx.intern(n)),
        None => RowKey::Index(glue::connection_points(tx.doc(), s).len() as u32),
    };
    let rk = tx.add_row(SheetRef::Shape(s), sk, Some(key), None)?;
    for (n, f) in [("X", format!("Width*{}", at[0])), ("Y", format!("Height*{}", at[1]))] {
        let c = tx.intern(n);
        tx.set_formula(SheetRef::Shape(s), &CellAddr::row(sk, rk, c), &f)?;
    }
    for (n, v) in [("DirX", dir_x), ("DirY", 0.0), ("Type", 0.0), ("AutoGen", 0.0)] {
        let c = tx.intern(n);
        tx.set_constant(SheetRef::Shape(s), &CellAddr::row(sk, rk, c), Value::Num(v), None)?;
    }
    Ok(())
}

fn rect(tx: &mut Transaction, eng: &mut Engine, owner: Owner, at: [f64; 2], text: &str) -> Result<ShapeRef, EditError> {
    let s = ops::new_shape(tx, eng, owner, Basic::Rectangle, [at[0] - 0.5, at[1] - 0.3], [at[0] + 0.5, at[1] + 0.3])?;
    ops::set_text(tx, eng, s, Text::plain(text))?;
    Ok(s)
}

fn build_in(doc: &mut Document, named: bool) -> Result<Vec<[[ShapeRef; 3]; 6]>, EditError> {
    let first = doc.pages().next().ok_or(EditError::NoPage)?;
    let mut eng = Engine::new();
    let mut all = Vec::new();
    for (k, (code, name)) in STYLES.iter().flat_map(|s| [s, s]).enumerate() {
        let whole = k % 2 == 1;
        let name = if whole { format!("{name}, ganze Shapes") } else { String::from(*name) };
        let mut tx = doc.transaction("Seite");
        let page = if k == 0 {
            tx.rename_page(first, &name, &name)?;
            first
        } else {
            tx.add_page_like(first, &name, &name, false, None)?
        };
        let owner = Owner::Page(page);
        let c = tx.single("RouteStyle");
        tx.set_constant(SheetRef::Page(page), &c, Value::Num(*code as f64), None)?;
        let mut pairs = Vec::new();
        for (i, p) in PAIRS.iter().enumerate() {
            let at = [1.5 + 3.8 * (i % 3) as f64, 7.0 - 3.5 * (i / 3) as f64];
            let (text, to) = if whole { WHOLE[i] } else { (p.name, p.to) };
            let end = [at[0] + to[0], at[1] + to[1]];
            let a = rect(&mut tx, &mut eng, owner, at, text)?;
            let b = rect(&mut tx, &mut eng, owner, end, "B")?;
            if whole {
                for s in [a, b] {
                    for (n, q) in MIDS {
                        point(&mut tx, s, named.then_some(n), q, 0.0)?;
                    }
                }
                eng.recalc(&mut tx, &[SheetRef::Shape(a), SheetRef::Shape(b)])?;
                pairs.push([a, b, glue::new_connector(&mut tx, &mut eng, owner, (at, Target::Shape(a)), (end, Target::Shape(b)))?]);
                continue;
            }
            point(&mut tx, a, named.then_some("Raus"), [p.from[0], p.from[1]], p.from[2])?;
            if let Some(q) = p.end {
                point(&mut tx, b, named.then_some("Rein"), q, 0.0)?;
            }
            eng.recalc(&mut tx, &[SheetRef::Shape(a), SheetRef::Shape(b)])?;
            let stand = |s: ShapeRef| match glue::connection_points(tx.doc(), s).first() {
                Some(q) => (q.at, Target::Point { shape: s, row: q.row }),
                None => (end, Target::Shape(s)),
            };
            let (ea, eb) = (stand(a), stand(b));
            pairs.push([a, b, glue::new_connector(&mut tx, &mut eng, owner, ea, eb)?]);
        }
        let _ = tx.commit();
        all.push(pairs.try_into().map_err(|_| EditError::Invalid)?);
    }
    Ok(all)
}

fn build(named: bool) -> Result<Built, String> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pairs = build_in(&mut doc, named).map_err(|e| format!("{e:?}"))?;
    Ok(Built { doc, pairs })
}

// every B 0.3 in to the right and 0.2 in up, the connectors follow
fn moved(b: &mut Built) -> Result<(), EditError> {
    let pages: Vec<_> = b.doc.pages().collect();
    let mut eng = Engine::new();
    for (page, pairs) in pages.into_iter().zip(&b.pairs) {
        let mut tx = b.doc.transaction("Verschieben");
        for p in pairs {
            ops::move_shapes(&mut tx, &mut eng, &[p[1]], [0.3, 0.2])?;
            let deps = glue::dependents(tx.doc(), Owner::Page(page), &[p[1]]);
            glue::update(&mut tx, &mut eng, &deps)?;
        }
        let _ = tx.commit();
    }
    Ok(())
}

// the way and the ConFixedCode of every connector
fn ways(b: &Built) -> Vec<(Vec<[f64; 2]>, i64)> {
    let code = |c: ShapeRef| b.doc.sym("ConFixedCode").and_then(|n| b.doc.resolve(SheetRef::Shape(c), &CellAddr::single(n)).num()).map_or(0, |v| v as i64);
    b.pairs.iter().flatten().map(|p| (glue::path(&b.doc, p[2]), code(p[2]))).collect()
}

fn same(a: &[(Vec<[f64; 2]>, i64)], b: &[(Vec<[f64; 2]>, i64)]) -> bool {
    let near = |p: &[f64; 2], q: &[f64; 2]| (p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6;
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.1 == y.1 && x.0.len() == y.0.len() && x.0.iter().zip(&y.0).all(|(p, q)| near(p, q)))
}

// the ways that touch a shape with a piece between the first and the last
fn along(b: &Built) -> Vec<String> {
    let mut bad = Vec::new();
    for (n, p) in b.pairs.iter().flatten().enumerate() {
        let w = glue::path(&b.doc, p[2]);
        for s in &p[..2] {
            let Some(x) = ops::bounds(&b.doc, &[*s]) else { continue };
            for q in w.windows(2).skip(1).rev().skip(1) {
                let (l, h) = ([q[0][0].min(q[1][0]), q[0][1].min(q[1][1])], [q[0][0].max(q[1][0]), q[0][1].max(q[1][1])]);
                if (0..2).all(|k| h[k] > x[k] - 1e-6 && l[k] < x[k + 2] + 1e-6) {
                    bad.push(format!("{} {}: {w:.3?}\n", STYLES[n / 12].1, if n % 12 < 6 { PAIRS[n % 6].name } else { WHOLE[n % 6].0 }));
                }
            }
        }
    }
    bad
}

// the ends at whole shapes that do not stand on one of the points (all boxes of those pages have them)
fn beside_points(b: &Built) -> Vec<String> {
    let mut bad = Vec::new();
    for p in b.pairs.iter().skip(1).step_by(2).flatten() {
        let w = glue::path(&b.doc, p[2]);
        for (s, at) in [(p[0], w.first()), (p[1], w.last())] {
            let (Some(x), Some(at)) = (ops::bounds(&b.doc, &[s]), at) else { continue };
            let near = |k: usize, q: f64| (x[k] + (x[k + 2] - x[k]) * q - at[k]).abs() < 1e-6;
            if !MIDS.iter().any(|(_, q)| near(0, q[0]) && near(1, q[1])) {
                bad.push(format!("{at:.3?} of {x:.3?}\n"));
            }
        }
    }
    bad
}

// the same drawing read back
fn again(b: &Built) -> Result<Built, String> {
    let bytes = vsdx::write(&b.doc, &WriteOptions::DEFAULT).map_err(|e| format!("write: {e}"))?;
    let doc = vsdx::read(&bytes, &vsdx::Limits::VSDX).map_err(|e| format!("read: {e}"))?.doc;
    let pages: Vec<_> = doc.pages().collect();
    let find = |k: usize, s: ShapeRef| b.doc.shape(s).and_then(|x| doc.shape_by_id(Owner::Page(*pages.get(k)?), x.id()));
    let mut pairs = Vec::new();
    for (k, page) in b.pairs.iter().enumerate() {
        let mut p = *page;
        for s in p.iter_mut().flatten() {
            *s = find(k, *s).ok_or("a shape is missing")?;
        }
        pairs.push(p);
    }
    Ok(Built { doc, pairs })
}

pub(crate) fn check(h: &mut H) {
    let (mut a, mut b) = match (build(true), build(false)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return h.check("pointroutes: build the drawing", false, e),
    };
    let mut back = match again(&a) {
        Ok(d) => d,
        Err(e) => return h.check("pointroutes: written and read back", false, e),
    };
    for what in ["as laid", "after a move"] {
        let (wa, wb, wc) = (ways(&a), ways(&b), ways(&back));
        h.check(&format!("pointroutes: no way along a shape, {what}"), along(&a).is_empty(), along(&a).concat());
        h.check(&format!("pointroutes: named and numbered points alike, {what}"), wa.len() == 60 && same(&wa, &wb), format!("{} ways", wa.len()));
        h.check(&format!("pointroutes: the same in the file read back, {what}"), same(&wa, &wc), String::new());
        h.check(&format!("pointroutes: whole shapes' ends on their connection points, {what}"), beside_points(&a).is_empty(), beside_points(&a).concat());
        if what == "as laid" {
            for d in [&mut a, &mut b, &mut back] {
                if let Err(e) = moved(d) {
                    return h.check("pointroutes: move", false, format!("{e:?}"));
                }
            }
        }
    }
}

/// --write-point-routes DIR
pub(crate) fn write(dir: &str) -> i32 {
    let mut b = match build(true) {
        Ok(b) => b,
        Err(e) => {
            crate::out(&format!("build: {e}\n"));
            return 1;
        }
    };
    let ok = crate::stencil_business::save(&b.doc, &format!("{dir}/jd28-wege-an-punkten.vsdx"));
    let before = ways(&b);
    if let Err(e) = moved(&mut b) {
        crate::out(&format!("move: {e:?}\n"));
        return 1;
    }
    let line = |w: &[[f64; 2]]| -> String { w.iter().map(|p| format!("{:.4},{:.4} ", p[0], p[1])).collect() };
    let mut text = String::new();
    for (n, (x, y)) in before.iter().zip(&ways(&b)).enumerate() {
        text.push_str(&format!("{}|{}|{}|{}|{}\n", n / 6 + 1, if n % 12 < 6 { PAIRS[n % 6].name } else { WHOLE[n % 6].0 }, line(&x.0).trim_end(), line(&y.0).trim_end(), y.1));
    }
    let path = format!("{dir}/jd28-wege-an-punkten-erwartet.txt");
    if !plat::write_file(&path, text.as_bytes()) {
        crate::out(&format!("cannot write {path}\n"));
        return 1;
    }
    crate::out(&format!("wrote {path}\n"));
    i32::from(!ok)
}
