// formula -- the formula engine: parser, evaluation, functions, recalculation (JD6, FX-01..15)
//
//   formula::parse("Width*0.5") -> Parsed            the universal syntax (parse.rs)
//   Engine::new() / with_metrics(..)                 one per document (engine.rs)
//   eng.calculate(&doc) -> Results                   every formula; results.write(&mut tx)
//   eng.recalc(&mut tx, &sheets) / recalc_cells      after edits, results into the transaction
//   eng.refresh(&doc, &sheets)                       after undo/redo
//   eng.user_set(&mut tx, sheet, addr, Input)        a user's change (GUARD, SETATREF)
//   eng.run_action(&mut tx, sheet, addr) -> Effects  actions and events (SETF, DOCMD ...)
//   eng.evaluate / evaluate_text                     one cell or a formula text, stored inputs
//   eng.guarded / theme_guarded / locks              GUARD, THEMEGUARD and the Lock cells
//   Val, Stored, Outcome, Keep, Effect, TextMetrics
//   text_number("1pt") -> 1/72 inch, points          a text where a number is needed (textnum.rs)
//   store_result(&doc, addr, &val, unit)             what V and U hold for a result in a cell:
//                                                    "1pt" is a number in LineWeight, a text in
//                                                    User.X (cellkind.rs); heal: for the readers
//   the structure functions (FX-12: CONTAINERSHEETREF, LISTORDER ...) read the Relationships
//   cells of structure::rel (sfuncs.rs)
//
// The engine follows the file's own rules (decision V1): a cell's formula runs in the context
// of the sheet that has the cell -- also when the formula is inherited from a master shape or a
// style -- and its result is stored next to the formula (Transaction::set_result; an inherited
// formula gets an F="Inh" cell when its result differs from the inherited value).  Opening a
// file computes nothing.  A formula the engine cannot compute keeps its stored value and is
// reported, never turned into an error.
//
// Not here: the routing behind _WALKGLUE and the glue triggers (JD7), font metrics (the app
// passes a TextMetrics), applying themes (JD11).
//
// A text a formula makes is at most MAX_TEXT bytes (&, SUBSTITUTE, REPLACE, REPT, LOWER, UPPER),
// checked before it is built; past it the result is #VALUE! (cells that double a text from cell
// to cell, or SUBSTITUTE of a long text into a long text, asked for terabytes).

mod cellkind;
mod color;
mod engine;

/// the bytes of a text a formula may make (see the head of this file)
pub(crate) const MAX_TEXT: usize = 1 << 20;
mod eval;
mod funcs;
mod geom;
mod keymap;
pub mod math;
mod parse;
mod sfuncs;
mod textnum;
mod theme;
mod val;
mod xml;

pub use cellkind::heal;
pub use color::{hsl_to_rgb, rgb_to_hsl, Color};
pub use engine::{
    all_sheets, formula_cells, sheet_formula_cells, store_result, Effect, Engine, Estimate, Input, NodeKey, Outcome, Recalc, Results, LOCKS,
    TextMetrics,
};
// the cells of a sheet with their addresses (edit.rs: formulas that name another shape's rows)
pub(crate) use engine::walk_cells;
pub use eval::Keep;
// (JD21) a cell part's address (replace.rs: ReplaceCopyCells)
pub(crate) use eval::bind;
pub use parse::{cell_part, parse, unit_code, BinOp, CellPart, CellRef, Func, ParseError, ParseErrorKind, Parsed, SheetName};
pub use textnum::text_number;
pub use theme::Theme;
// (JD22 designs) custom colour schemes (design::parts)
pub use theme::{same_guid, use_argument, CUSTOM, MASTER_ROWS};
// (JD28 follow-up) the line ends of the style "Connector" (glue::opts_for)
pub(crate) use theme::{connector_line, parse_parts};
pub use val::{close, Axis, Stored, Target, Val};
pub(crate) use val::fmt_num;
pub use xml::{Elem, Tree};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;
#[cfg(test)]
mod theme_tests;
