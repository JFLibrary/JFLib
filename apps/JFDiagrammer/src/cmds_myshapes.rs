// cmds_myshapes -- (JD8 rest) Zu meinen Shapes hinzufügen from the shape's context menu (SL-07,
// ZF-12): the selected shapes become a master of the favourites (the tiles' own menu adds a
// stencil's master, stencils.rs)
//
//   add(app, ui)          the selection as one master at the end of Favoriten, saved; the
//                         panel shows the favourites
//   available(app)        shapes are selected
//
// How: a master needs the drawing's styles, theme and masters its shapes use; instance::
// import_master carries all that from one document into another.  So the shapes first become a
// master of a copy of the drawing (ops::copy / paste into the new master, several shapes grouped,
// moved so that their box starts at the master page's origin, the master page as large as the
// box), and that master is imported into the favourites.  The drawing itself does not change.
// The master's name is the shape's name (its text when it has no name of its own), else Shape.
// (JD50) The master is finished as the stencil tool writes its masters (master_edit's
// master_from_shapes: Visio's attributes, new GUIDs, the rendered icon).

use alloc::string::String;

use diagram_core::formula::Engine;
use diagram_core::{instance, ops, CellAddr, Document, EditError, MasterRef, Owner, ShapeRef, SheetRef, Unit, Value};
use ui::i18n::t;
use ui::*;

use crate::{edit_canvas, stencils, Diagrammer};

/// shapes are selected
pub(crate) fn available(app: &Diagrammer) -> bool {
    app.opened.is_some() && !app.se.sel.is_empty()
}

// the master's name: the shape's own name without ".ID", else its text's first line
pub(crate) fn name_for(doc: &Document, s: ShapeRef) -> (String, String) {
    let sh = doc.shape(s);
    let strip = |n: &str| -> String {
        match n.rsplit_once('.') {
            Some((stem, id)) if !stem.is_empty() && id.chars().all(|c| c.is_ascii_digit()) => String::from(stem),
            _ => String::from(n),
        }
    };
    let name = sh.and_then(|x| x.header().name).map(|n| strip(doc.str(n)));
    let name_u = sh.and_then(|x| x.header().name_u).map(|n| strip(doc.str(n)));
    let text = sh.and_then(|x| x.text()).map(|t| t.chars()).map(|c| String::from(c.lines().next().unwrap_or("").trim()));
    let generic = |n: &str| n.starts_with("Sheet") || n.is_empty();
    let shown = match (&name, &text) {
        (Some(n), _) if !generic(n) => n.clone(),
        (_, Some(tx)) if !tx.is_empty() => tx.chars().take(40).collect(),
        _ => String::from(t("Shape")),
    };
    // (JD50) a shape with a text and no name of its own: the text is the universal name too (as Visio
    // names a master made from it), else Shape
    let univ = match (name_u, &text) {
        (Some(n), _) if !generic(&n) => n,
        (_, Some(tx)) if !tx.is_empty() => tx.chars().take(40).collect(),
        _ => String::from("Shape"),
    };
    (shown, univ)
}

// the shapes as a master of `tmp` (a copy of the drawing) -> the master
pub(crate) fn make_master(tmp: &mut Document, src: &Document, shapes: &[ShapeRef], name: &str, name_u: &str) -> Result<MasterRef, EditError> {
    let mut eng = Engine::new();
    let mut tx = tmp.transaction("master");
    let m = tx.add_master(name, name_u)?;
    let clip = ops::copy(src, shapes);
    let mut made = ops::paste(&mut tx, &mut eng, Owner::Master(m), &clip, [0.0, 0.0])?;
    if made.len() > 1 {
        made = alloc::vec![ops::group(&mut tx, &mut eng, Owner::Master(m), &made)?];
    }
    let b = ops::bounds(tx.doc(), &made).ok_or(EditError::NoShape)?;
    ops::move_shapes(&mut tx, &mut eng, &made, [-b[0], -b[1]])?;
    let sheet = SheetRef::Master(m);
    // (JD50) in the unit the drawing's page shows (mm in a metric drawing): the master window edits
    // the master page in it
    let unit = src
        .pages()
        .next()
        .and_then(|p| src.sym("PageWidth").and_then(|k| src.sheet(SheetRef::Page(p)).and_then(|s| s.cell(k))))
        .and_then(|c| c.unit)
        .unwrap_or(Unit::Inches);
    for (cell, v) in [("PageWidth", b[2] - b[0]), ("PageHeight", b[3] - b[1])] {
        let a: CellAddr = tx.single(cell);
        tx.set_constant(sheet, &a, Value::Num(v.max(0.01)), Some(unit))?;
    }
    tx.commit();
    Ok(m)
}

/// Zu meinen Shapes hinzufügen
pub(crate) fn add(app: &mut Diagrammer, ui: &mut Ui) {
    let shapes = edit_canvas::selected(app);
    let Some(o) = app.opened.as_ref() else { return };
    // (JD50) a finished master as the stencil tool writes them: attributes, GUIDs, icon
    let Some((tmp, m)) = crate::master_edit::master_from_shapes(&o.doc, &shapes) else { return };
    let fav = stencils::favorites(app, ui);
    let Some(l) = app.stencils.loaded.iter_mut().find(|l| l.key == fav) else { return };
    let mut tx = l.doc.transaction(t("Zu meinen Shapes hinzufügen"));
    let ok = instance::import_master(&mut tx, &tmp, m).is_ok();
    if ok {
        tx.commit();
        l.rebuild_entries();
        l.dirty = true;
    } else {
        return;
    }
    stencils::save(app, ui, fav);
    app.stencils.show(fav);
    app.panes.show(crate::panes::P_SHAPES);
    ui.repass();
}
