// pert -- (JD40) PERT charts (SH-265, VL-82 in part): a network plan of task nodes with a duration
// and the early and late dates and floats as shape data (Netzplantechnik, DIN 69900: FAZ, FEZ, SAZ,
// SEZ, GP, FP), linked by connectors
//
//   is_node / nodes(doc, owner) / edges(doc, owner)   the nodes of a page (User.JFD_PNode 1 task,
//                                 2 start, 3 end; 4 a summary frame) and the connectors glued from
//                                 one node to another
//   schedule(durations, edges) -> Vec<Times>   the forward and backward pass (early start 0 at
//                                 the nodes without predecessors, the project's end at those
//                                 without successors); None for a circle
//   relink(tx, eng, owner)        the formulas of every node written from the links: ES = MAX of
//                                 the predecessors' EF, LF = MIN of the successors' LS (the
//                                 project's end at the last nodes), FF = MIN of the successors' ES
//                                 - EF; EF, LS and TF are the masters' formulas.  A summary frame
//                                 takes MIN ES and MAX EF of the nodes in it.  Visio recalculates
//                                 the network itself when a duration changes there.
//
// Angenommen (own cells: Visio's PERT shapes only hold text): the cell names Prop.ES ... and
// JFD_PNode, finish-to-start links without lag, time units counted from 0.

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::{Document, Owner, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::Engine;
use crate::glue::{self, Target};
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::structure::user_num;
use crate::cell::Value;

/// the kind of a node: 1 a task, 2 the start, 3 the end, 4 a summary frame (User.JFD_PNode)
pub const NODE: &str = "JFD_PNode";

/// whether `s` is a node of the network (a task, the start or the end)
pub fn is_node(doc: &Document, s: ShapeRef) -> bool {
    user_num(doc, s, NODE).is_some_and(|k| (1.0..=3.0).contains(&k))
}

/// whether `s` is a summary frame
pub fn is_summary(doc: &Document, s: ShapeRef) -> bool {
    user_num(doc, s, NODE) == Some(4.0)
}

/// the nodes of a page (top-level shapes and those in groups and containers)
pub fn nodes(doc: &Document, owner: Owner) -> Vec<ShapeRef> {
    doc.all_shapes(owner).filter(|&s| is_node(doc, s)).collect()
}

fn target_shape(t: Target) -> Option<ShapeRef> {
    match t {
        Target::Point { shape, .. } => Some(shape),
        Target::Shape(s) => Some(s),
        Target::None => None,
    }
}

/// the links of a page: (connector, from node, to node) for every 1-D shape glued from a node to
/// another
pub fn edges(doc: &Document, owner: Owner) -> Vec<(ShapeRef, ShapeRef, ShapeRef)> {
    doc.all_shapes(owner)
        .filter(|&s| glue::is_one_d(doc, s))
        .filter_map(|c| {
            let [b, e] = glue::glued(doc, c);
            let (f, t) = (target_shape(b)?, target_shape(e)?);
            (f != t && is_node(doc, f) && is_node(doc, t)).then_some((c, f, t))
        })
        .collect()
}

/// a node's times
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Times {
    /// early start (FAZ)
    pub es: f64,
    /// early finish (FEZ)
    pub ef: f64,
    /// late start (SAZ)
    pub ls: f64,
    /// late finish (SEZ)
    pub lf: f64,
    /// total float (GP)
    pub tf: f64,
    /// free float (FP)
    pub ff: f64,
}

// the nodes in an order where every predecessor comes first; None on a circle
fn topo(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>> {
    let mut indeg = alloc::vec![0usize; n];
    for &(_, t) in edges {
        indeg[t] += 1;
    }
    let mut ready: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    ready.reverse();
    let mut out = Vec::with_capacity(n);
    while let Some(i) = ready.pop() {
        out.push(i);
        let mut next: Vec<usize> = edges.iter().filter(|e| e.0 == i).map(|e| e.1).collect();
        next.sort_unstable();
        for t in next.into_iter().rev() {
            indeg[t] -= 1;
            if indeg[t] == 0 {
                ready.push(t);
            }
        }
    }
    (out.len() == n).then_some(out)
}

/// the forward and backward pass over nodes with these durations and links (from, to) -> the
/// times in the nodes' order; None when the links make a circle
pub fn schedule(durations: &[f64], edges: &[(usize, usize)]) -> Option<Vec<Times>> {
    let n = durations.len();
    let edges: Vec<(usize, usize)> = edges.iter().copied().filter(|&(a, b)| a < n && b < n && a != b).collect();
    let order = topo(n, &edges)?;
    let mut es = alloc::vec![0.0f64; n];
    for &i in &order {
        es[i] = edges.iter().filter(|e| e.1 == i).map(|e| es[e.0] + durations[e.0]).fold(0.0, f64::max);
    }
    let ef: Vec<f64> = (0..n).map(|i| es[i] + durations[i]).collect();
    let end = (0..n).filter(|&i| !edges.iter().any(|e| e.0 == i)).map(|i| ef[i]).fold(0.0, f64::max);
    let mut lf = alloc::vec![end; n];
    for &i in order.iter().rev() {
        lf[i] = edges.iter().filter(|e| e.0 == i).map(|e| lf[e.1] - durations[e.1]).fold(end, f64::min);
    }
    Some(
        (0..n)
            .map(|i| {
                let ls = lf[i] - durations[i];
                let next_es = edges.iter().filter(|e| e.0 == i).map(|e| es[e.1]).fold(end, f64::min);
                Times { es: es[i], ef: ef[i], ls, lf: lf[i], tf: ls - es[i], ff: next_es - ef[i] }
            })
            .collect(),
    )
}

fn set_prop(tx: &mut Transaction, s: ShapeRef, name: &str, f: &str) -> Result<(), EditError> {
    let a = tx.named("Property", name, "Value");
    if has_formula(tx, s, &a, f) {
        return Ok(());
    }
    tx.force_formula(SheetRef::Shape(s), &a, f)
}

// whether the cell's own formula is `f` already (relink writes only what changed: an edit after
// which nothing moved stays without new formulas)
fn has_formula(tx: &Transaction, s: ShapeRef, a: &CellAddr, f: &str) -> bool {
    match tx.doc().resolve(SheetRef::Shape(s), a).formula() {
        crate::Formula::Expr(x) => tx.doc().str(x) == f,
        _ => false,
    }
}

fn set_prop_num(tx: &mut Transaction, s: ShapeRef, name: &str, v: f64) -> Result<(), EditError> {
    let a = tx.named("Property", name, "Value");
    let own = tx.doc().sheet(SheetRef::Shape(s)).is_some_and(|sh| matches!(sh.find(&a), crate::sheet::Local::Cell(c) if c.formula == crate::Formula::Absent));
    if own && tx.doc().resolve(SheetRef::Shape(s), &a).num() == Some(v) {
        return Ok(());
    }
    tx.force_constant(SheetRef::Shape(s), &a, Value::Num(v), None)
}

fn id_of(doc: &Document, s: ShapeRef) -> Result<u32, EditError> {
    doc.shape(s).map(|x| x.id()).ok_or(EditError::NoShape)
}

/// a node's duration
pub fn duration(doc: &Document, s: ShapeRef) -> f64 {
    let st = doc.strings();
    let (Some(p), Some(n), Some(v)) = (st.get("Property"), st.get("Duration"), st.get("Value")) else { return 0.0 };
    doc.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(p), RowKey::Named(n), v)).num().unwrap_or(0.0)
}

/// a node's times as its shape data hold them
pub fn times(doc: &Document, s: ShapeRef) -> Option<Times> {
    let st = doc.strings();
    let (p, v) = (st.get("Property")?, st.get("Value")?);
    let get = |name: &str| -> Option<f64> { doc.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(p), RowKey::Named(st.get(name)?), v)).num() };
    Some(Times { es: get("ES")?, ef: get("EF")?, ls: get("LS")?, lf: get("LF")?, tf: get("TF")?, ff: get("FF")? })
}

/// the formulas of the network on `owner` written from its links (see the module comment) and
/// recalculated in the order of the network; a circle is refused (EditError::Invalid), nothing written
pub fn relink(tx: &mut Transaction, eng: &mut Engine, owner: Owner) -> Result<(), EditError> {
    let doc = tx.doc();
    let ns = nodes(doc, owner);
    let es_list = edges(doc, owner);
    let ix = |s: ShapeRef| ns.iter().position(|&x| x == s);
    let pairs: Vec<(usize, usize)> = es_list.iter().filter_map(|&(_, f, t)| Some((ix(f)?, ix(t)?))).collect();
    let order = topo(ns.len(), &pairs).ok_or(EditError::Invalid)?;
    let ids: Vec<u32> = ns.iter().map(|&s| id_of(doc, s)).collect::<Result<_, _>>()?;
    let last: Vec<usize> = (0..ns.len()).filter(|&i| !pairs.iter().any(|p| p.0 == i)).collect();
    let end = if last.is_empty() { String::from("0") } else { format!("MAX({})", last.iter().map(|&i| format!("Sheet.{}!Prop.EF", ids[i])).collect::<Vec<_>>().join(",")) };
    for (i, &s) in ns.iter().enumerate() {
        let preds: Vec<u32> = pairs.iter().filter(|p| p.1 == i).map(|p| ids[p.0]).collect();
        let succs: Vec<u32> = pairs.iter().filter(|p| p.0 == i).map(|p| ids[p.1]).collect();
        let list = |v: &[u32], cell: &str| v.iter().map(|id| format!("Sheet.{id}!Prop.{cell}")).collect::<Vec<_>>().join(",");
        if preds.is_empty() {
            set_prop_num(tx, s, "ES", 0.0)?;
        } else {
            set_prop(tx, s, "ES", &format!("GUARD(MAX({}))", list(&preds, "EF")))?;
        }
        if succs.is_empty() {
            set_prop(tx, s, "LF", &format!("GUARD({end})"))?;
            set_prop(tx, s, "FF", &format!("GUARD({end}-Prop.EF)"))?;
        } else {
            set_prop(tx, s, "LF", &format!("GUARD(MIN({}))", list(&succs, "LS")))?;
            set_prop(tx, s, "FF", &format!("GUARD(MIN({})-Prop.EF)", list(&succs, "ES")))?;
        }
    }
    // the summary frames: their nodes' earliest start and latest early finish
    let frames: Vec<ShapeRef> = tx.doc().all_shapes(owner).filter(|&s| is_summary(tx.doc(), s)).collect();
    for f in &frames {
        let members: Vec<u32> = crate::structure::members(tx.doc(), *f).into_iter().filter(|&m| is_node(tx.doc(), m)).filter_map(|m| tx.doc().shape(m).map(|x| x.id())).collect();
        if members.is_empty() {
            continue;
        }
        let l = |cell: &str| members.iter().map(|id| format!("Sheet.{id}!Prop.{cell}")).collect::<Vec<_>>().join(",");
        set_prop(tx, *f, "ES", &format!("GUARD(MIN({}))", l("ES")))?;
        set_prop(tx, *f, "EF", &format!("GUARD(MAX({}))", l("EF")))?;
    }
    // forward, backward, then once more both ways
    let fwd: Vec<SheetRef> = order.iter().map(|&i| SheetRef::Shape(ns[i])).collect();
    let mut bwd = fwd.clone();
    bwd.reverse();
    for _ in 0..2 {
        eng.recalc(tx, &fwd)?;
        eng.recalc(tx, &bwd)?;
    }
    let fs: Vec<SheetRef> = frames.iter().map(|&f| SheetRef::Shape(f)).collect();
    if !fs.is_empty() {
        eng.recalc(tx, &fs)?;
    }
    Ok(())
}

/// whether linking `from` to `to` would close a circle
pub fn would_circle(doc: &Document, owner: Owner, from: ShapeRef, to: ShapeRef) -> bool {
    if from == to {
        return true;
    }
    let es = edges(doc, owner);
    let mut seen = alloc::vec![to];
    let mut i = 0;
    while i < seen.len() {
        let c = seen[i];
        if c == from {
            return true;
        }
        for &(_, f, t) in &es {
            if f == c && !seen.contains(&t) {
                seen.push(t);
            }
        }
        i += 1;
    }
    false
}
