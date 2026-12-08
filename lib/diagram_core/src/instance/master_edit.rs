// master_edit -- (JD50) editing a master as a whole (RK-10, MS-02): its contents as a page to edit
// with every page tool, the edited contents back into the master, its instances brought in line
//
//   master_document(&doc, m) -> Option<(Document, PageRef)>   a copy of the document whose only
//                                     page holds a copy of the master page's sheet, the master's
//                                     shapes (the same IDs, so formulas such as Sheet.5!Width still
//                                     fit) and its glue; named like the master, in the theme of the
//                                     document's first foreground page
//   page_into_master(&mut doc, page, m) -> bool       untracked, the reverse: the page's sheet,
//                                     shapes and glue become master m's contents; the page goes
//   replace_master(&mut tx, target, &src, m)          tracked: master m of document src as the
//                                     new contents of `target` (it keeps its slot, ID and place;
//                                     styles matched by NameU, missing ones and the masters its
//                                     shapes are instances of copied, as import_master does),
//                                     then sync_instances; one undo step with the caller's
//   instances_of(&doc, m) -> Vec<ShapeRef>           the top-level shapes of every page and
//                                     master that are instances of m
//   sync_instances(&mut tx, m) -> Vec<ShapeRef>      after m's structure changed: every instance
//                                     gets a subshape for each new subshape of the master (under
//                                     its counterpart of the master's parent) and loses those whose
//                                     master shape is gone; its kind follows the master shape's
//                                     (a master that became a group) -> the instances
//
// How the app uses it (JFDiagrammer master_edit.rs): a copy of the document with the master as
// its page (master_document) is edited like a drawing; closing turns the page back into the master
// in the copy (page_into_master) and replaces the original's master from the copy
// (replace_master) inside one transaction, with the formula engine's recalc of the instances'
// sheets.  What an instance sets itself stays (MS-10): only the cells it inherits change.

use alloc::vec::Vec;

use crate::document::{Document, MasterRef, Owner, PageRef, ShapeRef};
use crate::edit::{EditError, Transaction};
use crate::page::{Page, PageHeader};
use crate::shape::{ShapeData, ShapeKind};

/// a copy of `doc` whose only page is master `m`'s contents (see the head of this file) -> the
/// copy and that page
pub fn master_document(doc: &Document, m: MasterRef) -> Option<(Document, PageRef)> {
    let master = doc.master(m)?.clone();
    // the theme the drawing's pages show, so THEMEVAL draws the master as on the page
    let theme = doc.foreground_pages().next().and_then(|p| doc.page(p)).and_then(|p| p.theme);
    let mut work = doc.clone();
    let slots: Vec<u32> = work.pages().map(|p| p.0).collect();
    for s in slots {
        work.pages.take(s);
    }
    let id = doc.pages().filter_map(|p| doc.page(p).map(|x| x.header.id)).max().map_or(0, |x| x + 1);
    let header = PageHeader {
        id,
        name: master.header.name.or(master.header.name_u),
        name_u: master.header.name_u.or(master.header.name),
        sheet_styles: master.header.sheet_styles,
        ..PageHeader::default()
    };
    let page = Page { header, sheet: master.sheet, shapes: master.shapes, connects: master.connects, theme, ..Page::default() };
    let p = work.insert_page(page).ok()?;
    work.settings.top_page = Some(id);
    Some((work, p))
}

/// the page's sheet, shapes and glue as the contents of master `m` (untracked); the page is
/// removed -> whether both were there
pub fn page_into_master(doc: &mut Document, page: PageRef, m: MasterRef) -> bool {
    if doc.master(m).is_none() {
        return false;
    }
    let Some((_, pg)) = doc.pages.take(page.0) else { return false };
    let pg = *pg;
    let Some(master) = doc.master_mut(m) else { return false };
    master.sheet = pg.sheet;
    master.shapes = pg.shapes;
    master.connects = pg.connects;
    true
}

/// master `m` of `src` as the new contents of master `target` of tx's document, its instances
/// brought in line (see the head of this file) -> the instances
pub fn replace_master(tx: &mut Transaction, target: MasterRef, src: &Document, m: MasterRef) -> Result<Vec<ShapeRef>, EditError> {
    tx.atomic(|tx| {
        super::copy_into(tx, src, m, target)?;
        sync_instances(tx, target)
    })
}

/// the top-level shapes of every page and master of `doc` that are instances of `m`
pub fn instances_of(doc: &Document, m: MasterRef) -> Vec<ShapeRef> {
    let Some(id) = doc.master(m).map(|x| x.header.id) else { return Vec::new() };
    let mut owners: Vec<Owner> = doc.pages().map(Owner::Page).collect();
    owners.extend(doc.masters().filter(|&x| x != m).map(Owner::Master));
    let mut out = Vec::new();
    for o in owners {
        for s in doc.all_shapes(o) {
            if doc.shape(s).is_some_and(|x| x.header().master == Some(id)) {
                out.push(s);
            }
        }
    }
    out
}

/// every instance of `m` in line with its structure (see the head of this file) -> the instances
pub fn sync_instances(tx: &mut Transaction, m: MasterRef) -> Result<Vec<ShapeRef>, EditError> {
    let insts = instances_of(tx.doc(), m);
    // the master's tree: (master shape ID, kind, the parent's ID; None for the master shape)
    let plan: Vec<(u32, ShapeKind, Option<u32>)> = {
        let doc = tx.doc();
        let master = doc.master(m).ok_or(EditError::NoMaster)?;
        let Some(root) = master.master_shape() else { return Ok(insts) };
        let mut plan = Vec::new();
        let mut stack = alloc::vec![(root, None::<u32>)];
        while let Some((slot, parent)) = stack.pop() {
            let (Some(d), Some(id)) = (master.shapes.get(slot), master.shapes.id(slot)) else { continue };
            plan.push((id, d.header.kind, parent));
            stack.extend(master.shapes.children(slot).iter().rev().map(|&c| (c, Some(id))));
        }
        plan
    };
    let Some(&(root_id, root_kind, _)) = plan.first() else { return Ok(insts) };
    for &inst in &insts {
        // the instance's shapes by the master shape they stand for (the instance itself: the root)
        let (map, kind, stray) = {
            let doc = tx.doc();
            let mut map: Vec<(u32, ShapeRef)> = alloc::vec![(root_id, inst)];
            let mut stray: Vec<ShapeRef> = Vec::new();
            let mut stack: Vec<ShapeRef> = doc.shape(inst).map(|s| s.children().collect()).unwrap_or_default();
            while let Some(s) = stack.pop() {
                let Some(sh) = doc.shape(s) else { continue };
                if let Some(msid) = sh.header().master_shape {
                    if plan.iter().any(|p| p.0 == msid) {
                        map.push((msid, s));
                        stack.extend(sh.children());
                    } else if sh.header().master.is_none() {
                        // its master shape is gone: so does it (a nested instance stays)
                        stray.push(s);
                    }
                }
            }
            (map, doc.shape(inst).map(|s| s.header().kind), stray)
        };
        if kind.is_some_and(|k| k != root_kind) && matches!(root_kind, ShapeKind::Group | ShapeKind::Shape) {
            if let Some(mut h) = tx.doc().shape(inst).map(|s| s.header().clone()) {
                h.kind = root_kind;
                tx.set_shape_header(inst, h)?;
            }
        }
        if !stray.is_empty() {
            tx.delete_shapes(&stray)?;
        }
        let mut map = map;
        for &(id, k, parent) in plan.iter().skip(1) {
            if map.iter().any(|e| e.0 == id) {
                continue;
            }
            let Some(&(_, p)) = parent.and_then(|pid| map.iter().find(|e| e.0 == pid)) else { continue };
            let mut data = ShapeData::new(k);
            data.header.master_shape = Some(id);
            let s = tx.add_shape_with(inst.owner, Some(p), data)?;
            map.push((id, s));
        }
    }
    Ok(insts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::Value;
    use crate::document::{DocKind, SheetRef};
    use crate::units::Unit;

    fn num(doc: &Document, s: ShapeRef, cell: &str) -> f64 {
        let k = doc.sym(cell).unwrap();
        doc.resolve(SheetRef::Shape(s), &crate::sheet::CellAddr::single(k)).num().unwrap_or(f64::NAN)
    }

    // a drawing with a group master (two members) and two instances of it on its page
    fn drawing() -> (Document, MasterRef, PageRef, [ShapeRef; 2]) {
        let mut doc = Document::new(DocKind::Drawing);
        let mut tx = doc.transaction("set up");
        let page = tx.add_page("Seite-1", "Page-1", false, None).unwrap();
        let m = tx.add_master("Kasse", "Till").unwrap();
        let g = tx.add_shape(Owner::Master(m), None, ShapeKind::Group).unwrap();
        for (c, v) in [("Width", 1.0), ("Height", 0.5)] {
            let a = tx.single(c);
            tx.set_constant(SheetRef::Shape(g), &a, Value::Num(v), Some(Unit::Inches)).unwrap();
        }
        for _ in 0..2 {
            tx.add_shape(Owner::Master(m), Some(g), ShapeKind::Shape).unwrap();
        }
        let a = tx.add_instance(Owner::Page(page), m, 1.0, 1.0).unwrap();
        let b = tx.add_instance(Owner::Page(page), m, 3.0, 1.0).unwrap();
        tx.commit();
        (doc, m, page, [a, b])
    }

    #[test]
    fn a_master_edited_as_a_page_comes_back_with_its_instances() {
        let (mut doc, m, _, insts) = drawing();
        assert_eq!(instances_of(&doc, m), insts.to_vec());
        // edit a copy: the master as a page, a new member, one member gone, a new width
        let (mut work, p) = master_document(&doc, m).unwrap();
        assert_eq!(work.pages().count(), 1, "the master is the copy's only page");
        assert_eq!(work.page(p).map(|x| x.shapes.len()), Some(3));
        let top: Vec<ShapeRef> = work.top_shapes(Owner::Page(p)).collect();
        assert_eq!(top.len(), 1);
        let members: Vec<ShapeRef> = work.shape(top[0]).unwrap().children().collect();
        let mut tx = work.transaction("edit");
        tx.delete_shape(members[1]).unwrap();
        tx.add_shape(Owner::Page(p), Some(top[0]), ShapeKind::Shape).unwrap();
        let a = tx.single("Width");
        tx.set_constant(SheetRef::Shape(top[0]), &a, Value::Num(2.0), Some(Unit::Inches)).unwrap();
        tx.commit();
        assert!(page_into_master(&mut work, p, m));
        assert!(work.page(p).is_none());
        // into the drawing as one step
        let mut tx = doc.transaction("Master bearbeiten");
        let got = replace_master(&mut tx, m, &work, m).unwrap();
        let mut change = tx.commit().unwrap();
        assert_eq!(got.len(), 2);
        for &i in &insts {
            assert_eq!(num(&doc, i, "Width"), 2.0, "the instance inherits the new width");
            let kids: Vec<ShapeRef> = doc.shape(i).unwrap().children().collect();
            assert_eq!(kids.len(), 2, "one member gone, one new");
            for k in kids {
                assert!(doc.master_shape_of(k).is_some(), "each member has its master shape");
            }
        }
        // undo brings the old master and members back
        assert!(change.undo(&mut doc));
        for &i in &insts {
            assert_eq!(num(&doc, i, "Width"), 1.0);
            assert_eq!(doc.shape(i).unwrap().children().count(), 2);
        }
        assert_eq!(doc.master(m).unwrap().shapes.len(), 3);
    }
}
