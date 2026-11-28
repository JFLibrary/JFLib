// effects -- what a change did when it last ran (committed, undone or redone): the cells it
// wrote, the shapes it added and removed, the shapes whose text it set.  For listeners of the
// model that come after the fact -- an app's event monitor, scripts' events (JFDiagrammer's
// cell_changed, shape_added, shape_deleted) -- without a hook in every edit.
//
//   change.effects(&doc) -> Effects   read against the document as it is right after that run
//
// A change holds the steps that take its last run back (Change's own rule), so what it did is
// the opposite of what it holds: a held ShapeRemove means the run added that shape, a held
// ShapeInsert that it removed those shapes (their data comes along: ID and name), a held CellSet
// that it replaced a cell.  Cells the formula engine recalculated are left out: a cell whose
// formula (an expression, or inherited) stayed the same and only got another result was not
// written by the edit.  Positions are those of the document after the run; a step whose place is
// gone by now is skipped (the summary is for listeners, not for undo).

use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::{Cell, Formula};
use crate::document::{Document, Owner, ShapeRef, SheetRef};
use crate::edit::{Change, Op, Scope};
use crate::sheet::{CellAddr, Row, SecKey, Section};

/// what a change did (see the module comment)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    /// cells whose formula or constant it set, added or removed: sheet, address (in the order of
    /// the edits, each once)
    pub cells: Vec<(SheetRef, CellAddr)>,
    /// the shapes it added (they exist now); a group's members come with the group
    pub added: Vec<ShapeRef>,
    /// the shapes it removed: owner, ID, shown name (as Shape::name gives it); members of a
    /// removed group too
    pub removed: Vec<(Owner, u32, String)>,
    /// shapes whose text it set
    pub texts: Vec<ShapeRef>,
}

// the section and row of a scope in the document as it is now
fn section_of(doc: &Document, sheet: SheetRef, s: u32) -> Option<&Section> {
    doc.sheet(sheet)?.sections.get(s as usize)
}

fn addr_in(doc: &Document, sheet: SheetRef, scope: Scope, cell: &Cell) -> Option<CellAddr> {
    Some(match scope {
        Scope::Top => CellAddr::single(cell.name),
        Scope::Section(s) => {
            let sec = section_of(doc, sheet, s)?;
            CellAddr::section(SecKey { name: sec.name, index: sec.index }, cell.name)
        }
        Scope::Row(s, r) => {
            let sec = section_of(doc, sheet, s)?;
            let row = sec.rows.get(r as usize)?;
            CellAddr::row(SecKey { name: sec.name, index: sec.index }, row.key, cell.name)
        }
    })
}

// the cell at a scope's position now
fn cell_now(doc: &Document, sheet: SheetRef, scope: Scope, pos: u32) -> Option<&Cell> {
    let sh = doc.sheet(sheet)?;
    let cells = match scope {
        Scope::Top => &sh.cells,
        Scope::Section(s) => &sh.sections.get(s as usize)?.cells,
        Scope::Row(s, r) => &sh.sections.get(s as usize)?.rows.get(r as usize)?.cells,
    };
    cells.get(pos as usize)
}

// a recalculated result: the same formula (an expression or inherited) and unit, only the value
fn recalculated(before: &Cell, now: &Cell) -> bool {
    before.formula == now.formula && before.unit == now.unit && matches!(now.formula, Formula::Expr(_) | Formula::Inherited)
}

// a cell that only holds a result (an inherited formula's): no cell of the edit's
fn result_only(c: &Cell) -> bool {
    c.formula == Formula::Inherited
}

impl Effects {
    fn cell(&mut self, sheet: SheetRef, addr: CellAddr) {
        if !self.cells.iter().any(|(s, a)| *s == sheet && *a == addr) {
            self.cells.push((sheet, addr));
        }
    }

    fn row(&mut self, sheet: SheetRef, sk: SecKey, row: &Row) {
        for c in row.cells.iter().filter(|c| !result_only(c)) {
            self.cell(sheet, CellAddr::row(sk, row.key, c.name));
        }
    }

    fn section(&mut self, sheet: SheetRef, sec: &Section) {
        let sk = SecKey { name: sec.name, index: sec.index };
        for c in sec.cells.iter().filter(|c| !result_only(c)) {
            self.cell(sheet, CellAddr::section(sk, c.name));
        }
        for r in &sec.rows {
            self.row(sheet, sk, r);
        }
    }

    fn removed_node(&mut self, doc: &Document, owner: Owner, id: u32, header: &crate::shape::ShapeHeader) {
        let name = match header.name.or(header.name_u) {
            Some(n) => String::from(doc.str(n)),
            None => {
                let master = header.master.and_then(|mid| doc.master_by_id(mid)).and_then(|m| doc.master(m)).and_then(|m| m.header.name.or(m.header.name_u));
                match master {
                    Some(n) => alloc::format!("{}.{id}", doc.str(n)),
                    None => alloc::format!("Sheet.{id}"),
                }
            }
        };
        self.removed.push((owner, id, name));
    }
}

impl Change {
    /// what the change did when it last ran (see the module comment)
    pub fn effects(&self, doc: &Document) -> Effects {
        let mut e = Effects::default();
        for op in self.ops() {
            match op {
                // held: the cell before the run
                Op::CellSet { sheet, scope, pos, cell } => {
                    let Some(now) = cell_now(doc, *sheet, *scope, *pos) else { continue };
                    if recalculated(cell, now) {
                        continue;
                    }
                    if let Some(a) = addr_in(doc, *sheet, *scope, now) {
                        e.cell(*sheet, a);
                    }
                }
                // held: take out the cell the run inserted
                Op::CellRemove { sheet, scope, pos } => {
                    let Some(now) = cell_now(doc, *sheet, *scope, *pos) else { continue };
                    if result_only(now) {
                        continue;
                    }
                    if let Some(a) = addr_in(doc, *sheet, *scope, now) {
                        e.cell(*sheet, a);
                    }
                }
                // held: put back the cell the run removed (the cell inherits again)
                Op::CellInsert { sheet, scope, cell, .. } => {
                    if result_only(cell) {
                        continue;
                    }
                    if let Some(a) = addr_in(doc, *sheet, *scope, cell) {
                        e.cell(*sheet, a);
                    }
                }
                // held: take out the row the run inserted
                Op::RowRemove { sheet, sec, pos } => {
                    let Some(s) = section_of(doc, *sheet, *sec) else { continue };
                    let sk = SecKey { name: s.name, index: s.index };
                    if let Some(row) = s.rows.get(*pos as usize) {
                        e.row(*sheet, sk, row);
                    }
                }
                // held: put back the row the run removed
                Op::RowInsert { sheet, sec, row, .. } => {
                    let Some(s) = section_of(doc, *sheet, *sec) else { continue };
                    e.row(*sheet, SecKey { name: s.name, index: s.index }, row);
                }
                Op::SecRemove { sheet, pos } => {
                    if let Some(s) = section_of(doc, *sheet, *pos) {
                        e.section(*sheet, s);
                    }
                }
                Op::SecInsert { sheet, sec, .. } => e.section(*sheet, sec),
                // held: remove the shape the run inserted (it exists now)
                Op::ShapeRemove { owner, slot } => {
                    let r = ShapeRef { owner: *owner, slot: *slot };
                    if doc.shape(r).is_some() && !e.added.contains(&r) {
                        e.added.push(r);
                    }
                }
                // held: insert again the shapes the run removed (their data)
                Op::ShapeInsert { owner, nodes, .. } => {
                    for (_, node) in nodes {
                        e.removed_node(doc, *owner, node.id, &node.data.header);
                    }
                }
                Op::ShapeText { shape, .. } => {
                    if !e.texts.contains(shape) {
                        e.texts.push(*shape);
                    }
                }
                _ => {}
            }
        }
        e
    }
}
