// script_host -- (S6) JFDiagrammer's object model for JFScript: a script::Host over the drawing
// (diagram_core's Document with its formula engine), described by script_api.rs (SCRIPTS.md)
//
//   ScriptModel                  what lasts between script calls for one open drawing: its name
//                                and file, the page the canvas shows, the selection, the events
//                                waiting for the scripts, the change the scripts made since the
//                                app last took it (one undo step), which events any script listens to
//   ScriptHost { doc, eng, model, stencils }   impl script::Host for one run: the document and
//                                its engine borrowed from the app (Opened::doc, EditState::eng),
//                                the stencils of the Shapes panel to drop masters from
//   model.begin(label, key) / take_change()   one undo step per script invocation: every edit
//                                of a call is a transaction of its own (a refused one changes
//                                nothing), merged with merge key `key` into one Change the app
//                                records in its history (edit_doc::Step)
//   model.take_events() -> Vec<Emit>   the events in the order they happened, each with its
//                                object (ty, id), its name and its arguments, for the app to hand to
//                                the scripts (Ide::emit in wave 2; script_check.rs fires them itself)
//   model.set_selection / set_active / saved / cell_changed / shape_added / shape_deleted
//                                the events of the app's own changes (and of the scripts')
//   shape_oid / shape_at, page ids  the objects' ids: a page is its page ID, a shape its page's ID
//                                << 32 | its shape ID, a master its stencil's key << 32 | its master
//                                ID (key 0: the drawing's own), a stencil its key, the document 0;
//                                a cell is a value type: [its owner, its name]
//
// The rules (SCRIPTS.md has them for script writers):
// * Units: lengths are millimetres, angles degrees counter-clockwise; x and y are where the pin
//   is on the page (y up from the page's bottom left, as in the ShapeSheet; with a drawing scale
//   these are drawing units).  A cell's value is in the unit the cell shows (DL and DP: the page's
//   drawing unit), its internal value in inches, radians or days.
// * Every write goes through the engine as the app's own edits do: Engine::user_set (GUARD
//   refuses, SETATREF redirects) and recalculation; moves, sizes and turns through ops like the
//   gestures, connectors follow (edit_canvas::follow).  The protection cells refuse what a gesture
//   would not do (LockMoveX, LockWidth, LockRotate, LockTextEdit, LockDelete) with a message.
// * A write that is refused changes nothing and throws a catchable error with the property's
//   name ("shape.x: das Shape ist gesperrt (LockMoveX)").  The edits before it stay.
// * Events: what a script changes is queued (only the events some script listens to:
//   ScriptModel::wants) and fired after the call, never inside it, so a listener that changes a
//   cell cannot recurse into itself; a shape's cell_changed fires on the shape, its page and the
//   document, the others on the page and the document or the document alone.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use diagram_core::formula::{self, CellPart, Engine, Input};
use diagram_core::geometry::Xform;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts, StencilTexts};
use diagram_core::ops::{self, Basic, Locks};
use diagram_core::{
    structure, CellAddr, Change, Dimension, Document, EditError, Formula, Implicit, MasterRef, Origin, Owner, PageRef, RowKey,
    SecKey, ShapeRef, SheetRef, Text, Transaction, Unit, Value as Cv,
};
use script::{Cx, Fail, Host, Object, Value, Vm};
use ui::i18n::{t, tf};

/// millimetres per inch (the model's internal length)
pub(crate) const MM: f64 = 25.4;

/// the events (bits of ScriptModel::wants)
pub(crate) const EV_SELECTION: u8 = 1;
pub(crate) const EV_CELL: u8 = 2;
pub(crate) const EV_ADDED: u8 = 4;
pub(crate) const EV_DELETED: u8 = 8;
pub(crate) const EV_PAGE: u8 = 16;
pub(crate) const EV_SAVED: u8 = 32;
/// every event by name
pub(crate) const EVENTS: [(&str, u8); 6] = [
    ("selection_changed", EV_SELECTION),
    ("cell_changed", EV_CELL),
    ("shape_added", EV_ADDED),
    ("shape_deleted", EV_DELETED),
    ("page_changed", EV_PAGE),
    ("saved", EV_SAVED),
];
/// the most events waiting at once; more are counted (ScriptModel::dropped_events) and lost
pub(crate) const MAX_EVENTS: usize = 100_000;

/// an argument of an event, made in each VM that has listeners (ide::Arg's kinds)
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EvArg {
    Nil,
    Int(i64),
    Str(String),
    /// a host object: its type and id
    Object(&'static str, u64),
}

/// one event for the listeners of one object
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Emit {
    /// the object: its type and id (see the module comment)
    pub ty: &'static str,
    pub id: u64,
    pub event: &'static str,
    pub args: Vec<EvArg>,
}

/// where a run's time goes (script_check.rs's G6 measurement; off: nothing is timed)
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Profile {
    pub on: bool,
    /// microseconds in the host's hooks (call, get, set, method) and how many there were
    pub hook_us: u64,
    pub hooks: u64,
    /// microseconds in the transactions of edits (ops, glue, the engine) and how many
    pub edit_us: u64,
    pub edits: u64,
    /// microseconds in the formula engine of cell writes (Engine::user_set)
    pub engine_us: u64,
}

/// a stencil the scripts may drop masters from (an open stencil of the Shapes panel)
pub(crate) struct StencilRef<'a> {
    /// its key in the panel (stencils::Stencils), never 0
    pub key: u32,
    /// its name in the UI language
    pub name: String,
    pub doc: &'a Document,
}

/// what lasts between script calls for one open drawing (see the module comment)
pub(crate) struct ScriptModel {
    /// the drawing's name and file
    pub name: String,
    pub path: Option<String>,
    /// the page the canvas shows
    pub active: Option<PageRef>,
    /// the selected shapes (on the active page), in the order they were selected
    pub selection: Vec<ShapeRef>,
    /// the events some script listens to (EV_* bits): only these are queued
    pub wants: u8,
    events: Vec<Emit>,
    /// events lost because MAX_EVENTS waited already
    pub dropped_events: u64,
    /// (wave 2) the object ids of deleted shapes, whether a script listens or not: the app takes
    /// their listeners out of every VM (take_gone)
    gone: Vec<u64>,
    change: Option<Change>,
    label: String,
    key: u32,
    /// the language of new shapes' names (an index into instance::LANGS)
    pub lang: usize,
    /// where the time goes (off by default)
    pub profile: Profile,
}

/// a page's id as scripts see it: its page ID
pub(crate) fn page_id(doc: &Document, p: PageRef) -> Option<u32> {
    doc.page(p).map(|x| x.header.id)
}

/// a shape's object id: its page's ID << 32 | its shape ID (None: not on a page, or gone)
pub(crate) fn shape_oid(doc: &Document, s: ShapeRef) -> Option<u64> {
    let Owner::Page(p) = s.owner else { return None };
    Some(((page_id(doc, p)? as u64) << 32) | doc.shape(s)?.id() as u64)
}

/// the shape of an object id
pub(crate) fn shape_at(doc: &Document, oid: u64) -> Option<ShapeRef> {
    let p = doc.page_by_id((oid >> 32) as u32)?;
    let s = doc.shape_by_id(Owner::Page(p), oid as u32)?;
    doc.shape(s).filter(|x| !x.is_deleted()).map(|_| s)
}

fn page_of(s: ShapeRef) -> Option<PageRef> {
    match s.owner {
        Owner::Page(p) => Some(p),
        Owner::Master(_) => None,
    }
}

impl ScriptModel {
    /// the model of a drawing named `name` (its file `path`): the first foreground page shown,
    /// nothing selected
    pub(crate) fn new(doc: &Document, name: &str, path: Option<&str>) -> ScriptModel {
        ScriptModel {
            name: String::from(name),
            path: path.map(String::from),
            active: doc.foreground_pages().next().or_else(|| doc.pages().next()),
            selection: Vec::new(),
            wants: 0,
            events: Vec::new(),
            dropped_events: 0,
            gone: Vec::new(),
            change: None,
            label: String::from(t("Skript")),
            key: 1,
            lang: 0,
            profile: Profile::default(),
        }
    }

    /// a script invocation begins: its edits become one undo step with this label; changes of
    /// several calls with the same non-zero `key` merge (the history merges steps of one key too)
    pub(crate) fn begin(&mut self, label: &str, key: u32) {
        self.label = String::from(label);
        self.key = key.max(1);
    }

    /// the scripts' edits since the last take: one undo step (None: nothing changed)
    pub(crate) fn take_change(&mut self) -> Option<Change> {
        self.change.take()
    }

    /// the events waiting, oldest first
    pub(crate) fn take_events(&mut self) -> Vec<Emit> {
        core::mem::take(&mut self.events)
    }

    /// (wave 2) the object ids of the shapes deleted since the last take (their listeners go)
    pub(crate) fn take_gone(&mut self) -> Vec<u64> {
        core::mem::take(&mut self.gone)
    }

    // a committed edit joins the change of the invocation (the change held is applied and
    // whole, so the merge cannot refuse; a new key without take_change joins the old step)
    fn absorb(&mut self, c: Change) {
        match &mut self.change {
            Some(acc) => {
                let c = c.merging(acc.merge_key());
                let merged = acc.merge(&c);
                debug_assert!(merged);
            }
            None => self.change = Some(c.merging(self.key)),
        }
    }

    /// which events the scripts of a VM listen to (Vm::has_listeners): the bits of `wants` for
    /// that VM; with several VMs the app ORs them
    pub(crate) fn wanted_by(vm: &Vm) -> u8 {
        EVENTS.iter().filter(|(n, _)| vm.has_listeners(n)).fold(0, |m, (_, b)| m | b)
    }

    /// after undo, redo or the app's own edits: the active page and the selection hold only
    /// what is there
    pub(crate) fn fixup(&mut self, doc: &Document) {
        if self.active.is_none_or(|p| doc.page(p).is_none()) {
            self.active = doc.foreground_pages().next().or_else(|| doc.pages().next());
        }
        let active = self.active;
        let before = self.selection.len();
        self.selection.retain(|&s| page_of(s) == active && doc.shape(s).is_some_and(|x| !x.is_deleted()));
        if self.selection.len() != before {
            self.selection_event(doc);
        }
    }

    fn push(&mut self, bit: u8, ty: &'static str, id: u64, event: &'static str, args: &[EvArg]) {
        if self.wants & bit == 0 {
            return;
        }
        if self.events.len() >= MAX_EVENTS {
            self.dropped_events += 1;
            return;
        }
        self.events.push(Emit { ty, id, event, args: args.to_vec() });
    }

    fn selection_event(&mut self, doc: &Document) {
        let Some(pid) = self.active.and_then(|p| page_id(doc, p)) else { return };
        self.push(EV_SELECTION, "document", 0, "selection_changed", &[EvArg::Object("page", pid as u64)]);
    }

    /// the selection becomes `sel` (shapes of the active page; others are left out) -> whether
    /// it changed (then selection_changed)
    pub(crate) fn set_selection(&mut self, doc: &Document, sel: &[ShapeRef]) -> bool {
        let active = self.active;
        let mut new: Vec<ShapeRef> = Vec::with_capacity(sel.len());
        for &s in sel {
            if page_of(s) == active && doc.shape(s).is_some_and(|x| !x.is_deleted()) && !new.contains(&s) {
                new.push(s);
            }
        }
        if new == self.selection {
            return false;
        }
        self.selection = new;
        self.selection_event(doc);
        true
    }

    /// the canvas shows page `p` -> whether that changed (then page_changed, and the selection,
    /// which belongs to a page, is emptied)
    pub(crate) fn set_active(&mut self, doc: &Document, p: PageRef) -> bool {
        if self.active == Some(p) || doc.page(p).is_none() {
            return false;
        }
        let prev = self.active.and_then(|q| page_id(doc, q));
        self.active = Some(p);
        if !self.selection.is_empty() {
            self.selection.clear();
            self.selection_event(doc);
        }
        let pid = page_id(doc, p).unwrap_or(0) as u64;
        let prev = prev.map_or(EvArg::Nil, |q| EvArg::Object("page", q as u64));
        self.push(EV_PAGE, "document", 0, "page_changed", &[EvArg::Object("page", pid), prev]);
        true
    }

    /// the drawing was saved to `path`
    pub(crate) fn saved(&mut self, path: &str) {
        self.path = Some(String::from(path));
        self.push(EV_SAVED, "document", 0, "saved", &[EvArg::Str(String::from(path))]);
    }

    /// cell `cell` of a sheet changed: on the shape, its page and the document; on the page and
    /// the document; on the document
    pub(crate) fn cell_changed(&mut self, doc: &Document, sheet: SheetRef, cell: &str) {
        if self.wants & EV_CELL == 0 {
            return;
        }
        let name = EvArg::Str(String::from(cell));
        match sheet {
            SheetRef::Shape(s) => {
                let (Some(oid), Some(pid)) = (shape_oid(doc, s), page_of(s).and_then(|p| page_id(doc, p))) else { return };
                let args = [EvArg::Object("shape", oid), name];
                self.push(EV_CELL, "shape", oid, "cell_changed", &args);
                self.push(EV_CELL, "page", pid as u64, "cell_changed", &args);
                self.push(EV_CELL, "document", 0, "cell_changed", &args);
            }
            SheetRef::Page(p) => {
                let Some(pid) = page_id(doc, p) else { return };
                let args = [EvArg::Object("page", pid as u64), name];
                self.push(EV_CELL, "page", pid as u64, "cell_changed", &args);
                self.push(EV_CELL, "document", 0, "cell_changed", &args);
            }
            SheetRef::Document => self.push(EV_CELL, "document", 0, "cell_changed", &[EvArg::Object("document", 0), name]),
            _ => {}
        }
    }

    /// a shape came onto a page: on the page and the document
    pub(crate) fn shape_added(&mut self, doc: &Document, s: ShapeRef) {
        let (Some(oid), Some(pid)) = (shape_oid(doc, s), page_of(s).and_then(|p| page_id(doc, p))) else { return };
        let args = [EvArg::Object("shape", oid)];
        self.push(EV_ADDED, "page", pid as u64, "shape_added", &args);
        self.push(EV_ADDED, "document", 0, "shape_added", &args);
    }

    /// a shape (ID `id`, name `name`) of page `pid` was deleted: on the page and the document,
    /// with its ID, its name and the page
    pub(crate) fn shape_deleted(&mut self, pid: u32, id: u32, name: &str) {
        if self.gone.len() < MAX_EVENTS {
            self.gone.push(((pid as u64) << 32) | id as u64);
        }
        let args = [EvArg::Int(id as i64), EvArg::Str(String::from(name)), EvArg::Object("page", pid as u64)];
        self.push(EV_DELETED, "page", pid as u64, "shape_deleted", &args);
        self.push(EV_DELETED, "document", 0, "shape_deleted", &args);
    }
}

// ---------------------------------------------------------------- the host

/// the host of one run (see the module comment)
pub(crate) struct ScriptHost<'a> {
    pub doc: &'a mut Document,
    pub eng: &'a mut Engine,
    pub model: &'a mut ScriptModel,
    pub stencils: &'a [StencilRef<'a>],
}

/// a number of the script (int or float, not NaN)
fn num(v: Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(script::num::from_i64(i)),
        Value::Float(f) if !f.is_nan() => Some(f),
        _ => None,
    }
}

/// "what: msg" as a catchable error
fn fail(cx: &mut Cx, what: &str, msg: &str) -> Fail {
    cx.error(&format!("{what}: {msg}"))
}

fn read_only(cx: &mut Cx, what: &str) -> Fail {
    cx.error(&tf("{} ist nur lesbar", &[what]))
}

/// a refused edit as a script's error
fn edit_fail(cx: &mut Cx, what: &str, e: EditError) -> Fail {
    let msg = match e {
        EditError::Guarded => String::from(t("die Formel ist mit GUARD geschützt")),
        EditError::NoRow | EditError::NoSection => String::from(t("die Zeile gibt es nicht")),
        EditError::NoShape => String::from(t("das Shape gibt es nicht mehr")),
        EditError::NoPage => String::from(t("die Seite gibt es nicht mehr")),
        other => tf("die Zeichnung lehnt die Änderung ab ({})", &[&format!("{other:?}")]),
    };
    fail(cx, what, &msg)
}

/// the cells a move, a size or a turn changes: connectors follow a shape whose cells these are
const GEOMETRY_CELLS: [&str; 13] = ["PinX", "PinY", "Width", "Height", "Angle", "LocPinX", "LocPinY", "FlipX", "FlipY", "BeginX", "BeginY", "EndX", "EndY"];

/// the single cells of Visio's ShapeSheet a script may write although the shape and everything it
/// inherits from lack them (a written cell must be one of these or exist on the way up)
const SINGLE_CELLS: &[&str] = &[
    // shape transform, 1-D endpoints, text transform
    "PinX", "PinY", "Width", "Height", "LocPinX", "LocPinY", "Angle", "FlipX", "FlipY", "ResizeMode", "BeginX", "BeginY", "EndX", "EndY",
    "TxtPinX", "TxtPinY", "TxtWidth", "TxtHeight", "TxtLocPinX", "TxtLocPinY", "TxtAngle",
    // protection
    "LockWidth", "LockHeight", "LockAspect", "LockMoveX", "LockMoveY", "LockRotate", "LockBegin", "LockEnd", "LockDelete", "LockSelect",
    "LockFormat", "LockTextEdit", "LockVtxEdit", "LockCrop", "LockGroup", "LockCalcWH", "LockFromGroupFormat", "LockCustProp",
    "LockReplace", "LockThemeColors", "LockThemeEffects", "LockThemeConnectors", "LockThemeFonts", "LockThemeIndex", "LockVariation",
    // miscellaneous, events, glue
    "NoObjHandles", "NonPrinting", "NoCtlHandles", "NoAlignBox", "UpdateAlignBox", "HideText", "DynFeedback", "GlueType",
    "WalkPreference", "BegTrigger", "EndTrigger", "ObjType", "Comment", "IsDropSource", "NoLiveDynamics", "LangID", "Calendar",
    "DropOnPageScale", "LocalizeMerge", "NoProofing", "EventDblClick", "EventXFMod", "EventDrop", "EventMultiDrop", "TheData",
    "TheText", "LayerMember",
    // line, fill, shadow, text block
    "LineWeight", "LineColor", "LinePattern", "Rounding", "EndArrowSize", "BeginArrow", "EndArrow", "LineCap", "BeginArrowSize",
    "LineColorTrans", "CompoundType", "LineGradientDir", "LineGradientAngle", "LineGradientEnabled", "FillForegnd", "FillBkgnd",
    "FillPattern", "ShdwForegnd", "ShdwBkgnd", "ShdwPattern", "FillForegndTrans", "FillBkgndTrans", "ShdwForegndTrans",
    "ShdwBkgndTrans", "ShapeShdwType", "ShapeShdwOffsetX", "ShapeShdwOffsetY", "ShapeShdwObliqueAngle", "ShapeShdwScaleFactor",
    "ShapeShdwBlur", "ShapeShdwShow", "FillGradientDir", "FillGradientAngle", "FillGradientEnabled", "RotateGradientWithShape",
    "UseGroupGradient", "LeftMargin", "RightMargin", "TopMargin", "BottomMargin", "VerticalAlign", "TextBkgnd", "TextBkgndTrans",
    "TextDirection", "DefaultTabStop",
    // shape layout, groups, alignment, change shape behaviour
    "ShapePermeableX", "ShapePermeableY", "ShapePermeablePlace", "ShapeFixedCode", "ShapePlowCode", "ShapeRouteStyle", "ShapeSplit",
    "ShapeSplittable", "ConFixedCode", "ConLineJumpCode", "ConLineJumpStyle", "ConLineJumpDirX", "ConLineJumpDirY", "ConLineRouteExt",
    "DisplayLevel", "Relationships", "SelectMode", "DisplayMode", "IsDropTarget", "IsSnapTarget", "IsTextEditTarget",
    "DontMoveChildren", "AlignLeft", "AlignCenter", "AlignRight", "AlignTop", "AlignMiddle", "AlignBottom", "ReplaceLockShapeData",
    "ReplaceLockText", "ReplaceLockFormat", "ReplaceCopyCells",
    // pictures
    "Gamma", "Contrast", "Brightness", "Sharpen", "Blur", "Denoise", "Transparency", "ImgOffsetX", "ImgOffsetY", "ImgWidth",
    "ImgHeight", "ClippingPath",
    // themes, quick styles, effects
    "ColorSchemeIndex", "EffectSchemeIndex", "ConnectorSchemeIndex", "FontSchemeIndex", "ThemeIndex", "VariationColorIndex",
    "VariationStyleIndex", "EmbellishmentIndex", "QuickStyleLineColor", "QuickStyleFillColor", "QuickStyleShadowColor",
    "QuickStyleFontColor", "QuickStyleLineMatrix", "QuickStyleFillMatrix", "QuickStyleEffectsMatrix", "QuickStyleFontMatrix",
    "QuickStyleType", "QuickStyleVariation", "SoftEdgesSize", "GlowColor", "GlowColorTrans", "GlowSize", "ReflectionTrans",
    "ReflectionSize", "ReflectionDist", "ReflectionBlur", "SketchSeed", "SketchEnabled", "SketchAmount", "SketchLineWeight",
    "SketchLineChange", "SketchFillChange", "BevelTopType", "BevelTopWidth", "BevelTopHeight", "BevelBottomType",
    "BevelBottomWidth", "BevelBottomHeight", "BevelDepthColor", "BevelDepthSize", "BevelContourColor", "BevelContourSize",
    "BevelMaterialType", "BevelLightingType", "BevelLightingAngle", "RotationXAngle", "RotationYAngle", "RotationZAngle",
    "RotationType", "Perspective", "DistanceFromGround", "KeepTextFlat",
    // page, page layout, print, ruler and grid
    "PageWidth", "PageHeight", "ShdwOffsetX", "ShdwOffsetY", "PageScale", "DrawingScale", "DrawingSizeType", "DrawingScaleType",
    "InhibitSnap", "PageLockReplace", "PageLockDuplicate", "UIVisibility", "ShdwType", "ShdwObliqueAngle", "ShdwScaleFactor",
    "DrawingResizeType", "PageShapeSplit", "PageLeftMargin", "PageRightMargin", "PageTopMargin", "PageBottomMargin", "ScaleX",
    "ScaleY", "PagesX", "PagesY", "CenterX", "CenterY", "OnPage", "PrintGrid", "PrintPageOrientation", "PaperKind", "PaperSource",
    "ResizePage", "EnableGrid", "DynamicsOff", "CtrlAsInput", "PlaceStyle", "RouteStyle", "PlaceDepth", "PlowCode", "LineJumpCode",
    "LineJumpStyle", "PageLineJumpDirX", "PageLineJumpDirY", "LineToNodeX", "LineToNodeY", "BlockSizeX", "BlockSizeY",
    "AvenueSizeX", "AvenueSizeY", "LineToLineX", "LineToLineY", "LineJumpFactorX", "LineJumpFactorY", "LineAdjustFrom",
    "LineAdjustTo", "PlaceFlip", "LineRouteExt", "XRulerOrigin", "YRulerOrigin", "XRulerDensity", "YRulerDensity", "XGridOrigin",
    "YGridOrigin", "XGridDensity", "YGridDensity", "XGridSpacing", "YGridSpacing",
    // document
    "PreviewQuality", "PreviewScope", "OutputFormat", "LockPreview", "AddMarkup", "ViewMarkup", "DocLockReplace", "NoCoauth",
    "DocLockDuplicate", "DocLangID",
];

/// the cell part of a name a script gives (None: no cell name)
fn cell_part(name: &str) -> Option<CellPart> {
    if name.is_empty() || name.len() > 256 || name.chars().any(|c| c.is_whitespace() || c == '!') {
        return None;
    }
    match formula::cell_part(name, None)? {
        CellPart::None | CellPart::Unknown(_) => None,
        p => Some(p),
    }
}

/// the address of a cell part in a document (None: a name the document does not know, so no
/// cell has it)
fn bind(doc: &Document, part: &CellPart) -> Option<CellAddr> {
    Some(match part {
        CellPart::None | CellPart::Unknown(_) => return None,
        CellPart::Single(c) => CellAddr::single(doc.sym(c)?),
        CellPart::Section { section, index, cell } => CellAddr::section(SecKey { name: doc.sym(section)?, index: *index }, doc.sym(cell)?),
        CellPart::Indexed { section, index, row, cell } => {
            CellAddr::row(SecKey { name: doc.sym(section)?, index: *index }, RowKey::Index(*row), doc.sym(cell)?)
        }
        CellPart::Named { section, row, cell } => CellAddr::row(SecKey::one(doc.sym(section)?), RowKey::Named(doc.sym(row)?), doc.sym(cell)?),
    })
}

/// the address of a cell part for a write (its names into the document's strings)
fn bind_tx(tx: &mut Transaction, part: &CellPart) -> Option<CellAddr> {
    Some(match part {
        CellPart::None | CellPart::Unknown(_) => return None,
        CellPart::Single(c) => CellAddr::single(tx.intern(c)),
        CellPart::Section { section, index, cell } => CellAddr::section(SecKey { name: tx.intern(section), index: *index }, tx.intern(cell)),
        CellPart::Indexed { section, index, row, cell } => {
            CellAddr::row(SecKey { name: tx.intern(section), index: *index }, RowKey::Index(*row), tx.intern(cell))
        }
        CellPart::Named { section, row, cell } => CellAddr::row(SecKey::one(tx.intern(section)), RowKey::Named(tx.intern(row)), tx.intern(cell)),
    })
}

/// what DL, DP, DT, DA and DE stand for in a sheet: the page's drawing unit (the unit of its
/// DrawingScale), its paper unit (PageScale), points, degrees, days; inches without a page
fn implicit(doc: &Document, sheet: SheetRef) -> Implicit {
    let page = match sheet {
        SheetRef::Page(p) => Some(p),
        SheetRef::Shape(s) => page_of(s),
        _ => None,
    };
    let unit = |p: PageRef, cell: &str| {
        doc.sym(cell)
            .and_then(|c| doc.resolve(SheetRef::Page(p), &CellAddr::single(c)).unit())
            .filter(|u| u.dimension() == Dimension::Length && u.factor().is_some() && !matches!(u, Unit::DrawingLength | Unit::PageLength | Unit::TextLength))
    };
    let drawing = page.and_then(|p| unit(p, "DrawingScale")).unwrap_or(Unit::Inches);
    let paper = page.and_then(|p| unit(p, "PageScale")).unwrap_or(drawing);
    Implicit { drawing, page: paper, ..Implicit::default() }
}

/// the unit a cell shows its value in, explicit (None: none, or one without a factor)
fn shown_unit(doc: &Document, sheet: SheetRef, unit: Option<Unit>) -> Option<Unit> {
    let u = implicit(doc, sheet).resolve(unit?);
    u.factor().is_some().then_some(u)
}

/// a unit a script names ("mm", "deg", "in" ...; Visio's codes, any case)
fn unit_named(s: &str) -> Option<Unit> {
    let up = s.trim().to_ascii_uppercase();
    let code = match up.as_str() {
        "INCH" | "INCHES" | "\"" => "IN",
        "DEGREE" | "DEGREES" | "°" => "DEG",
        "RADIAN" | "RADIANS" => "RAD",
        "POINT" | "POINTS" => "PT",
        "%" => "PCT",
        c => c,
    };
    Unit::parse(code).filter(|u| u.factor().is_some())
}

/// a value of the script as a stored text ("TRUE", a quoted string) -> the formula for it
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// what a script writes into a cell
enum Put {
    /// a formula
    Formula(String),
    /// a number in the unit the cell shows
    Shown(f64),
    /// a number in internal units (the cell keeps the unit it shows)
    Internal(f64),
    /// a number in a unit the script names
    In(f64, Unit),
}

/// the unit a cell's value is shown in: its own; without one, by its name: an angle in degrees
/// (as the app's gestures write it), the lengths of the transform, the 1-D ends, the text
/// transform and the X and Y of Geometry, Connection and Control rows in the drawing unit (DL)
fn unit_of(doc: &Document, addr: &CellAddr, unit: Option<Unit>) -> Option<Unit> {
    if unit.is_some() {
        return unit;
    }
    match doc.str(addr.cell) {
        "Angle" | "TxtAngle" => Some(Unit::Degrees),
        "PinX" | "PinY" | "Width" | "Height" | "LocPinX" | "LocPinY" | "BeginX" | "BeginY" | "EndX" | "EndY" | "TxtPinX" | "TxtPinY"
        | "TxtWidth" | "TxtHeight" | "TxtLocPinX" | "TxtLocPinY" => Some(Unit::DrawingLength),
        "X" | "Y" if addr.section.is_some_and(|s| matches!(doc.str(s.name), "Geometry" | "Connection" | "Control")) => Some(Unit::DrawingLength),
        _ => None,
    }
}

/// the unit a write keeps in the cell: its own; an angle without one gets degrees (as the app's
/// gestures write it), other cells stay without
fn unit_kept(doc: &Document, addr: &CellAddr, unit: Option<Unit>) -> Option<Unit> {
    unit.or_else(|| matches!(doc.str(addr.cell), "Angle" | "TxtAngle").then_some(Unit::Degrees))
}

impl<'a> ScriptHost<'a> {
    /// run `f` as a transaction of its own: committed, it joins the invocation's change; refused,
    /// it changes nothing (the engine is reset when steps had to be taken back, as edit_doc does)
    fn edit<T>(&mut self, f: impl FnOnce(&mut Transaction, &mut Engine) -> Result<T, EditError>) -> Result<T, EditError> {
        let t0 = if self.model.profile.on { plat::time_us() } else { 0 };
        let mut tx = self.doc.transaction(&self.model.label);
        let r = match f(&mut tx, self.eng) {
            Ok(v) => {
                if let Some(c) = tx.commit() {
                    self.model.absorb(c);
                }
                Ok(v)
            }
            Err(e) => {
                let touched = !tx.sheets().is_empty();
                tx.rollback();
                if touched {
                    self.eng.reset();
                }
                Err(e)
            }
        };
        if self.model.profile.on {
            self.model.profile.edit_us += plat::time_us().saturating_sub(t0);
            self.model.profile.edits += 1;
        }
        r
    }

    /// a hook, timed while the profile is on
    fn timed<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        if !self.model.profile.on {
            return f(self);
        }
        let t0 = plat::time_us();
        let r = f(self);
        self.model.profile.hook_us += plat::time_us().saturating_sub(t0);
        self.model.profile.hooks += 1;
        r
    }

    // ---- objects

    fn shape_obj(&self, cx: &mut Cx, s: ShapeRef) -> Result<Value, Fail> {
        match shape_oid(self.doc, s) {
            Some(id) => cx.new_object("shape", id),
            None => Ok(Value::Nil),
        }
    }

    fn page_obj(&self, cx: &mut Cx, p: PageRef) -> Result<Value, Fail> {
        match page_id(self.doc, p) {
            Some(id) => cx.new_object("page", id as u64),
            None => Ok(Value::Nil),
        }
    }

    fn shape_list(&self, cx: &mut Cx, list: &[ShapeRef]) -> Result<Value, Fail> {
        let mut items = Vec::with_capacity(list.len());
        for &s in list {
            if let Some(id) = shape_oid(self.doc, s) {
                items.push(cx.new_object("shape", id)?);
            }
        }
        cx.charge(items.len() as u64);
        cx.new_list(items)
    }

    /// the shape of a host object (Err: gone or no shape)
    fn shape_of(&self, cx: &mut Cx, obj: Object, what: &str) -> Result<ShapeRef, Fail> {
        match shape_at(self.doc, obj.id) {
            Some(s) => Ok(s),
            None => Err(fail(cx, what, t("das Shape gibt es nicht mehr"))),
        }
    }

    fn page_of_obj(&self, cx: &mut Cx, obj: Object, what: &str) -> Result<PageRef, Fail> {
        match self.doc.page_by_id(obj.id as u32) {
            Some(p) => Ok(p),
            None => Err(fail(cx, what, t("die Seite gibt es nicht mehr"))),
        }
    }

    /// a shape given as an argument (None: no shape object, or gone)
    fn shape_arg(&self, cx: &Cx, v: Value) -> Option<ShapeRef> {
        cx.object(v).filter(|o| o.ty == "shape").and_then(|o| shape_at(self.doc, o.id))
    }

    /// the sheet of a cell's owner (a shape, page or document object)
    fn owner_sheet(&self, cx: &Cx, owner: Value) -> Option<SheetRef> {
        let o = cx.object(owner)?;
        match o.ty {
            "shape" => shape_at(self.doc, o.id).map(SheetRef::Shape),
            "page" => self.doc.page_by_id(o.id as u32).map(SheetRef::Page),
            "document" => Some(SheetRef::Document),
            _ => None,
        }
    }

    /// the document of a stencil key (0: the drawing)
    fn stencil_doc(&self, key: u32) -> Option<&'a Document> {
        let st: &'a [StencilRef<'a>] = self.stencils;
        st.iter().find(|s| s.key == key).map(|s| s.doc)
    }

    /// a master by name in a document: NameU, Name or a name in one of the five languages (ASCII
    /// case ignored)
    fn master_named(doc: &Document, name: &str) -> Option<MasterRef> {
        let same = |a: &str| !a.is_empty() && a.eq_ignore_ascii_case(name);
        doc.masters().find(|&m| {
            let Some(ms) = doc.master(m) else { return false };
            if [ms.header.name_u, ms.header.name].iter().flatten().any(|s| same(doc.str(*s))) {
                return true;
            }
            let tx = MasterTexts::of(doc, m);
            same(&tx.name_u) || tx.names.iter().any(|n| same(n))
        })
    }

    /// the master a script names: an object of type master, or a name (the drawing's masters
    /// first, then the open stencils) -> (its stencil's key, 0 for the drawing; the master)
    fn master_arg(&self, cx: &Cx, v: Value) -> Option<(u32, MasterRef)> {
        if let Some(o) = cx.object(v).filter(|o| o.ty == "master") {
            let key = (o.id >> 32) as u32;
            let doc: &Document = if key == 0 { self.doc } else { self.stencil_doc(key)? };
            return doc.master_by_id(o.id as u32).map(|m| (key, m));
        }
        let name = cx.str(v)?;
        if let Some(m) = Self::master_named(self.doc, name) {
            return Some((0, m));
        }
        self.stencils.iter().find_map(|s| Self::master_named(s.doc, name).map(|m| (s.key, m)))
    }

    fn master_obj(&self, cx: &mut Cx, key: u32, doc: &Document, m: MasterRef) -> Result<Value, Fail> {
        let id = doc.master(m).map_or(0, |x| x.header.id);
        cx.new_object("master", ((key as u64) << 32) | id as u64)
    }

    fn masters_of(&self, cx: &mut Cx, key: u32, doc: &Document) -> Result<Value, Fail> {
        let ms: Vec<MasterRef> = doc.masters().collect();
        let mut items = Vec::with_capacity(ms.len());
        for m in ms {
            items.push(self.master_obj(cx, key, doc, m)?);
        }
        cx.new_list(items)
    }

    // ---- reading

    /// where a shape's pin is on the page (inches)
    fn pin_on_page(doc: &Document, s: ShapeRef) -> [f64; 2] {
        let sheet = SheetRef::Shape(s);
        let n = |c: &str| doc.sym(c).and_then(|c| doc.resolve(sheet, &CellAddr::single(c)).num()).unwrap_or(0.0);
        let pin = [n("PinX"), n("PinY")];
        match doc.shape(s).and_then(|x| x.parent()) {
            Some(p) => doc.page_xform(p).apply(pin),
            None => pin,
        }
    }

    fn cell_num(doc: &Document, sheet: SheetRef, cell: &str) -> Option<f64> {
        doc.sym(cell).and_then(|c| doc.resolve(sheet, &CellAddr::single(c)).num())
    }

    /// a cell's property (see script_api.rs)
    fn cell_get(&self, cx: &mut Cx, obj: Object, name: &str) -> Result<Value, Fail> {
        let what = format!("cell.{name}");
        let (owner, cname) = match cx.data(obj.value) {
            Some(d) if d.len() == 2 => (d[0], cx.str(d[1]).map(String::from).unwrap_or_default()),
            _ => return Err(Fail::Unknown),
        };
        if name == "name" {
            return cx.new_str(&cname);
        }
        if !matches!(name, "formula" | "value" | "unit" | "internal" | "origin" | "error") {
            return Err(Fail::Unknown);
        }
        let Some(sheet) = self.owner_sheet(cx, owner) else { return Err(fail(cx, &what, t("das Shape gibt es nicht mehr"))) };
        let doc: &Document = self.doc;
        let addr = cell_part(&cname).and_then(|p| bind(doc, &p));
        let Some(addr) = addr else {
            // a name the document does not know: no such cell anywhere
            return Ok(match name {
                "unit" => cx.new_str("")?,
                "origin" => cx.new_str("default")?,
                _ => Value::Nil,
            });
        };
        let r = doc.resolve(sheet, &addr);
        let unit = unit_of(doc, &addr, r.unit());
        match name {
            "formula" => match r.formula() {
                Formula::Expr(f) => cx.new_str(doc.str(f)),
                _ => Ok(Value::Nil),
            },
            "value" => match r.value() {
                Cv::Num(x) => Ok(Value::Float(shown_unit(doc, sheet, unit).map_or(x, |u| u.from_internal(x)))),
                Cv::Text(s) => cx.new_str(doc.str(s)),
                Cv::Absent => Ok(Value::Nil),
            },
            "unit" => {
                let code = match shown_unit(doc, sheet, unit) {
                    Some(u) => u.code().unwrap_or(""),
                    None => unit.and_then(|u| u.code()).unwrap_or(""),
                };
                cx.new_str(code)
            }
            "internal" => Ok(r.value().num().map_or(Value::Nil, Value::Float)),
            "origin" => cx.new_str(match r.origin {
                Origin::Local => "local",
                Origin::Master => "master",
                Origin::Style => "style",
                Origin::Default => "default",
                Origin::Deleted => "deleted",
            }),
            _ => match r.cached.and_then(|c| c.error) {
                Some(e) => cx.new_str(doc.str(e)),
                None => Ok(Value::Nil),
            },
        }
    }

    // ---- writing

    /// write cell `cname` of `sheet` (see Put) through the engine; a User or Prop row the shape
    /// lacks is made; connectors follow a shape whose geometry cells change
    fn write_cell(&mut self, cx: &mut Cx, what: &str, sheet: SheetRef, cname: &str, put: Put) -> Result<(), Fail> {
        let Some(part) = cell_part(cname) else { return Err(fail(cx, what, &tf("kein Zellname: {}", &[cname]))) };
        if let Put::Formula(f) = &put {
            if let Err(e) = formula::parse(f) {
                return Err(fail(cx, what, &tf("die Formel lässt sich nicht lesen: {}", &[&format!("{:?}", e.kind)])));
            }
        }
        // a single cell must be one of Visio's or exist on the way up (a typing error would make
        // a cell of its own)
        if let CellPart::Single(c) = &part {
            let known = SINGLE_CELLS.contains(&&**c)
                || bind(self.doc, &part).is_some_and(|a| self.doc.resolve(sheet, &a).origin != Origin::Default);
            if !known {
                return Err(fail(cx, what, &tf("unbekannte Zelle {}", &[cname])));
            }
        }
        let geometry = matches!(&part, CellPart::Single(c) if GEOMETRY_CELLS.contains(&&**c));
        let profile = self.model.profile.on;
        let mut engine_us = 0u64;
        let r = self.edit(|tx, eng| {
            let addr = bind_tx(tx, &part).ok_or(EditError::Invalid)?;
            // a User or Prop row the sheet lacks: made (as Visio's ShapeSheet adds a row)
            if let (CellPart::Named { section, row, .. }, Some(sk), Some(rk)) = (&part, addr.section, addr.row) {
                if !tx.doc().has_row(sheet, sk, rk) {
                    match *section {
                        "User" => tx.set_user(sheet, row, Cv::Num(0.0), None)?,
                        "Property" => {
                            let empty = tx.intern("");
                            tx.set_shape_data(sheet, row, row, Cv::Text(empty))?
                        }
                        _ => return Err(EditError::NoRow),
                    }
                }
            }
            let input = match &put {
                Put::Formula(f) => Input::Formula(f),
                Put::Shown(x) => {
                    let doc = tx.doc();
                    let stored = doc.resolve(sheet, &addr).unit();
                    let internal = shown_unit(doc, sheet, unit_of(doc, &addr, stored)).map_or(*x, |u| u.to_internal(*x));
                    Input::Value(Cv::Num(internal), unit_kept(doc, &addr, stored))
                }
                Put::Internal(x) => {
                    let doc = tx.doc();
                    Input::Value(Cv::Num(*x), unit_kept(doc, &addr, doc.resolve(sheet, &addr).unit()))
                }
                Put::In(x, u) => Input::Length(*x, *u),
            };
            let t0 = if profile { plat::time_us() } else { 0 };
            eng.user_set(tx, sheet, &addr, input)?;
            if profile {
                engine_us += plat::time_us().saturating_sub(t0);
            }
            if geometry {
                if let SheetRef::Shape(s) = sheet {
                    crate::edit_canvas::follow(tx, eng, s.owner, &[s])?;
                }
            }
            Ok(())
        });
        self.model.profile.engine_us += engine_us;
        match r {
            Ok(()) => {
                self.model.cell_changed(self.doc, sheet, cname);
                Ok(())
            }
            Err(e) => Err(edit_fail(cx, what, e)),
        }
    }

    /// a cell's property set
    fn cell_set(&mut self, cx: &mut Cx, obj: Object, name: &str, v: Value) -> Result<(), Fail> {
        let what = format!("cell.{name}");
        let (owner, cname) = match cx.data(obj.value) {
            Some(d) if d.len() == 2 => (d[0], cx.str(d[1]).map(String::from).unwrap_or_default()),
            _ => return Err(Fail::Unknown),
        };
        let put = match name {
            "formula" => match cx.str(v) {
                Some(f) => Put::Formula(String::from(f)),
                None => return Err(fail(cx, &what, t("erwartet einen Text"))),
            },
            "value" => match v {
                Value::Bool(b) => Put::Formula(String::from(if b { "TRUE" } else { "FALSE" })),
                _ => match (num(v), cx.str(v)) {
                    (Some(x), _) => Put::Shown(x),
                    (None, Some(s)) => Put::Formula(quoted(s)),
                    _ => return Err(fail(cx, &what, t("erwartet eine Zahl oder einen Text"))),
                },
            },
            "name" | "unit" | "internal" | "origin" | "error" => return Err(read_only(cx, &what)),
            _ => return Err(Fail::Unknown),
        };
        let Some(sheet) = self.owner_sheet(cx, owner) else { return Err(fail(cx, &what, t("das Shape gibt es nicht mehr"))) };
        self.write_cell(cx, &what, sheet, &cname, put)
    }

    /// move a shape's pin on the page to `to` (inches), as the move gesture does
    fn move_to(&mut self, cx: &mut Cx, what: &str, s: ShapeRef, to: [f64; 2]) -> Result<(), Fail> {
        let at = Self::pin_on_page(self.doc, s);
        let d = [to[0] - at[0], to[1] - at[1]];
        if d[0] == 0.0 && d[1] == 0.0 {
            return Ok(());
        }
        let locks = ops::locks(self.eng, self.doc, s);
        for (moved, bit, cell) in [(d[0] != 0.0, Locks::MOVE_X, "LockMoveX"), (d[1] != 0.0, Locks::MOVE_Y, "LockMoveY")] {
            if moved && locks.has(bit) {
                return Err(fail(cx, what, &tf("das Shape ist gesperrt ({})", &[cell])));
            }
        }
        let r = self.edit(|tx, eng| {
            ops::move_shapes(tx, eng, &[s], d)?;
            crate::edit_canvas::follow(tx, eng, s.owner, &[s])
        });
        match r {
            Ok(()) => {
                for (moved, cell) in [(d[0] != 0.0, "PinX"), (d[1] != 0.0, "PinY")] {
                    if moved {
                        self.model.cell_changed(self.doc, SheetRef::Shape(s), cell);
                    }
                }
                Ok(())
            }
            Err(e) => Err(edit_fail(cx, what, e)),
        }
    }

    /// a shape's property set
    fn shape_set(&mut self, cx: &mut Cx, obj: Object, name: &str, v: Value) -> Result<(), Fail> {
        let what = format!("shape.{name}");
        match name {
            "x" | "y" | "width" | "height" | "angle" => {
                let Some(x) = num(v) else { return Err(fail(cx, &what, t("erwartet eine Zahl"))) };
                let s = self.shape_of(cx, obj, &what)?;
                match name {
                    "x" | "y" => {
                        let at = Self::pin_on_page(self.doc, s);
                        let to = if name == "x" { [x / MM, at[1]] } else { [at[0], x / MM] };
                        self.move_to(cx, &what, s, to)
                    }
                    "width" | "height" => {
                        let (bit, lock, cell) = if name == "width" { (Locks::WIDTH, "LockWidth", "Width") } else { (Locks::HEIGHT, "LockHeight", "Height") };
                        if ops::locks(self.eng, self.doc, s).has(bit) {
                            return Err(fail(cx, &what, &tf("das Shape ist gesperrt ({})", &[lock])));
                        }
                        self.write_cell(cx, &what, SheetRef::Shape(s), cell, Put::Internal(x / MM))
                    }
                    _ => {
                        if ops::locks(self.eng, self.doc, s).has(Locks::ROTATE) {
                            return Err(fail(cx, &what, &tf("das Shape ist gesperrt ({})", &["LockRotate"])));
                        }
                        let now = Self::cell_num(self.doc, SheetRef::Shape(s), "Angle").unwrap_or(0.0);
                        let delta = x.to_radians() - now;
                        if delta == 0.0 {
                            return Ok(());
                        }
                        let centre = Self::pin_on_page(self.doc, s);
                        let r = self.edit(|tx, eng| {
                            ops::rotate_shapes(tx, eng, &[s], centre, delta)?;
                            crate::edit_canvas::follow(tx, eng, s.owner, &[s])
                        });
                        match r {
                            Ok(()) => {
                                self.model.cell_changed(self.doc, SheetRef::Shape(s), "Angle");
                                Ok(())
                            }
                            Err(e) => Err(edit_fail(cx, &what, e)),
                        }
                    }
                }
            }
            "text" => {
                let Some(text) = cx.str(v).map(String::from) else { return Err(fail(cx, &what, t("erwartet einen Text"))) };
                let s = self.shape_of(cx, obj, &what)?;
                if ops::locks(self.eng, self.doc, s).has(Locks::TEXT_EDIT) {
                    return Err(fail(cx, &what, &tf("das Shape ist gesperrt ({})", &["LockTextEdit"])));
                }
                cx.charge(text.len() as u64 / 64);
                match self.edit(|tx, eng| ops::set_text(tx, eng, s, Text::plain(&text))) {
                    Ok(()) => {
                        self.model.cell_changed(self.doc, SheetRef::Shape(s), "TheText");
                        Ok(())
                    }
                    Err(e) => Err(edit_fail(cx, &what, e)),
                }
            }
            "name" => {
                let Some(text) = cx.str(v).map(String::from) else { return Err(fail(cx, &what, t("erwartet einen Text"))) };
                if text.trim().is_empty() {
                    return Err(fail(cx, &what, t("ein Name darf nicht leer sein")));
                }
                let s = self.shape_of(cx, obj, &what)?;
                let name_u = self.doc.shape(s).and_then(|x| x.header().name_u).map(|n| String::from(self.doc.str(n)));
                match self.edit(|tx, _| tx.set_shape_names(s, Some(&text), name_u.as_deref())) {
                    Ok(()) => Ok(()),
                    Err(e) => Err(edit_fail(cx, &what, e)),
                }
            }
            "id" | "name_u" | "page" | "parent" | "shapes" | "master" | "one_d" | "begin_shape" | "end_shape" | "connectors" => Err(read_only(cx, &what)),
            _ => Err(Fail::Unknown),
        }
    }

    /// the shapes of a script value: a shape, a list of shapes or nil (Err: something else)
    fn shapes_arg(&self, cx: &Cx, v: Value) -> Option<Vec<ShapeRef>> {
        if v == Value::Nil {
            return Some(Vec::new());
        }
        if let Some(s) = self.shape_arg(cx, v) {
            return Some(alloc::vec![s]);
        }
        let list = cx.list(v)?;
        list.iter().map(|x| self.shape_arg(cx, *x)).collect()
    }

    /// delete a shape as the app's Löschen does (structures::delete_healing without healing):
    /// members and callouts go along, glue to it becomes constants, containers settle
    fn delete(&mut self, cx: &mut Cx, what: &str, s: ShapeRef) -> Result<(), Fail> {
        let owner = s.owner;
        let all = structure::carried(self.doc, &[s]);
        let mut keep = Vec::with_capacity(all.len());
        for x in all {
            if !ops::locks(self.eng, self.doc, x).has(Locks::DELETE) {
                keep.push(x);
            }
        }
        if !keep.contains(&s) {
            return Err(fail(cx, what, &tf("das Shape ist gesperrt ({})", &["LockDelete"])));
        }
        // what the events and the listeners need before the shapes are gone
        let gone: Vec<(u64, u32, u32, String)> = keep
            .iter()
            .filter_map(|&x| {
                let sh = self.doc.shape(x)?;
                let pid = page_of(x).and_then(|p| page_id(self.doc, p))?;
                Some((shape_oid(self.doc, x)?, pid, sh.id(), sh.name()))
            })
            .collect();
        let list = keep.clone();
        let r = self.edit(|tx, eng| {
            let around: Vec<ShapeRef> = {
                let doc = tx.doc();
                let mut v: Vec<ShapeRef> = list.iter().flat_map(|&x| structure::containers_of(doc, x)).filter(|c| !list.contains(c)).collect();
                v.sort();
                v.dedup();
                v
            };
            let moved = structure::forget(tx, eng, &list)?;
            glue::detach(tx, eng, owner, &list)?;
            tx.delete_shapes(&list)?;
            let around: Vec<ShapeRef> = around.into_iter().filter(|&c| tx.doc().shape(c).is_some()).collect();
            let mut more = structure::settle(tx, eng, owner, &around, false)?;
            more.extend(moved.into_iter().filter(|&x| tx.doc().shape(x).is_some()));
            if !more.is_empty() {
                crate::edit_canvas::follow(tx, eng, owner, &more)?;
            }
            crate::legend::refresh(tx, eng, owner)
        });
        if let Err(e) = r {
            return Err(edit_fail(cx, what, e));
        }
        for (oid, pid, id, name) in gone {
            // the listeners of a deleted shape go with it (in this VM; the app tells the others)
            if let Ok(o) = cx.new_object("shape", oid) {
                cx.remove_listeners(o);
            }
            self.model.shape_deleted(pid, id, &name);
        }
        self.model.fixup(self.doc);
        Ok(())
    }

    /// a new basic shape around (x, y) mm on page `p`
    fn add_basic(&mut self, cx: &mut Cx, what: &str, p: PageRef, kind: Basic, c: [f64; 2], size: [f64; 2], text: Option<&str>) -> Result<Value, Fail> {
        let (w, h) = (size[0] / MM, size[1] / MM);
        let (x, y) = (c[0] / MM, c[1] / MM);
        if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() && x.is_finite() && y.is_finite()) {
            return Err(fail(cx, what, t("Breite und Höhe müssen größer als 0 sein")));
        }
        let text = text.map(String::from);
        let r = self.edit(|tx, eng| {
            let s = ops::new_shape(tx, eng, Owner::Page(p), kind, [x - w * 0.5, y - h * 0.5], [x + w * 0.5, y + h * 0.5])?;
            if let Some(t) = &text {
                ops::set_text(tx, eng, s, Text::plain(t))?;
            }
            Ok(s)
        });
        match r {
            Ok(s) => {
                self.model.shape_added(self.doc, s);
                self.shape_obj(cx, s)
            }
            Err(e) => Err(edit_fail(cx, what, e)),
        }
    }

    /// an instance of master (key, m) at (x, y) inches on page `p`, as a drop from the Shapes
    /// panel does (the master taken into the drawing, Name in the UI language, recalculated,
    /// connectors follow; containers, splitting and the drop's other automatics are the
    /// gesture's and not done here)
    fn drop_master(&mut self, cx: &mut Cx, what: &str, p: PageRef, key: u32, m: MasterRef, x: f64, y: f64) -> Result<Value, Fail> {
        let src: Option<&'a Document> = if key == 0 { None } else { self.stencil_doc(key) };
        if key != 0 && src.is_none() {
            return Err(fail(cx, what, t("die Schablone ist nicht mehr geöffnet")));
        }
        let lang = self.model.lang;
        let r = self.edit(|tx, eng| {
            let lm = match src {
                Some(src) => instance::import_master(tx, src, m)?,
                None => m,
            };
            let shape = instance::place(tx, p, lm, x, y, lang)?;
            let mut sheets = Vec::new();
            collect(tx.doc(), shape, &mut sheets);
            eng.recalc(tx, &sheets)?;
            crate::edit_canvas::follow(tx, eng, Owner::Page(p), &[shape])?;
            Ok(shape)
        });
        match r {
            Ok(s) => {
                self.model.shape_added(self.doc, s);
                self.shape_obj(cx, s)
            }
            Err(e) => Err(edit_fail(cx, what, e)),
        }
    }

    /// connect shape `a` to `b` as Shapes verbinden does: a dynamic connector glued to both, or
    /// an instance of a 1-D master
    fn connect(&mut self, cx: &mut Cx, what: &str, a: ShapeRef, b: ShapeRef, master: Option<(u32, MasterRef)>) -> Result<Value, Fail> {
        if a == b {
            return Err(fail(cx, what, t("ein Shape lässt sich nicht mit sich selbst verbinden")));
        }
        let (Some(p), true) = (page_of(a), a.owner == b.owner) else { return Err(fail(cx, what, t("beide Shapes müssen auf derselben Seite liegen"))) };
        let src: Option<(Option<&'a Document>, MasterRef)> = match master {
            Some((0, m)) => Some((None, m)),
            Some((key, m)) => match self.stencil_doc(key) {
                Some(d) => Some((Some(d), m)),
                None => return Err(fail(cx, what, t("die Schablone ist nicht mehr geöffnet"))),
            },
            None => None,
        };
        let lang = self.model.lang;
        let r = self.edit(|tx, eng| {
            let (pa, pb) = {
                let doc = tx.doc();
                (ops::frame(doc, a).centre(), ops::frame(doc, b).centre())
            };
            let c = match src {
                Some((sd, m)) => {
                    let lm = match sd {
                        Some(d) => instance::import_master(tx, d, m)?,
                        None => m,
                    };
                    let c = instance::place(tx, p, lm, (pa[0] + pb[0]) * 0.5, (pa[1] + pb[1]) * 0.5, lang)?;
                    eng.recalc(tx, &[SheetRef::Shape(c)])?;
                    if !glue::is_one_d(tx.doc(), c) {
                        return Err(EditError::Invalid);
                    }
                    glue::glue(tx, eng, c, End::Begin, pa, Target::Shape(a))?;
                    glue::glue(tx, eng, c, End::End, pb, Target::Shape(b))?;
                    c
                }
                None => glue::new_connector(tx, eng, Owner::Page(p), (pa, Target::Shape(a)), (pb, Target::Shape(b)))?,
            };
            glue::update(tx, eng, &[c])?;
            Ok(c)
        });
        match r {
            Ok(c) => {
                self.model.shape_added(self.doc, c);
                self.shape_obj(cx, c)
            }
            Err(e) => Err(edit_fail(cx, what, e)),
        }
    }

    /// glue an end of 1-D shape `s` to `to` (None: free it), at connection point `point` (from 1)
    /// or to the whole shape
    fn glue_end(&mut self, cx: &mut Cx, what: &str, s: ShapeRef, end: End, to: Option<ShapeRef>, point: Option<u32>) -> Result<(), Fail> {
        let Some((b, e)) = glue::ends(self.doc, s) else { return Err(fail(cx, what, t("nur ein 1-D-Shape hat Enden"))) };
        let par = match self.doc.shape(s).and_then(|x| x.parent()) {
            Some(p) => self.doc.page_xform(p),
            None => Xform::IDENTITY,
        };
        let here = par.apply(if end == End::Begin { b } else { e });
        let (target, at) = match (to, point) {
            (None, _) => (Target::None, here),
            (Some(t2), None) => {
                if t2.owner != s.owner || t2 == s {
                    return Err(fail(cx, what, t("beide Shapes müssen auf derselben Seite liegen")));
                }
                (Target::Shape(t2), ops::frame(self.doc, t2).centre())
            }
            (Some(t2), Some(k)) => {
                if t2.owner != s.owner || t2 == s {
                    return Err(fail(cx, what, t("beide Shapes müssen auf derselben Seite liegen")));
                }
                let pts = glue::connection_points(self.doc, t2);
                match pts.iter().find(|c| k >= 1 && c.row == k - 1) {
                    Some(c) => (Target::Point { shape: t2, row: c.row }, c.at),
                    None => return Err(fail(cx, what, &tf("das Shape hat keinen Verbindungspunkt {}", &[&format!("{k}")]))),
                }
            }
        };
        let (cell_x, cell_y) = if end == End::Begin { ("BeginX", "BeginY") } else { ("EndX", "EndY") };
        match self.edit(|tx, eng| glue::glue(tx, eng, s, end, at, target)) {
            Ok(()) => {
                self.model.cell_changed(self.doc, SheetRef::Shape(s), cell_x);
                self.model.cell_changed(self.doc, SheetRef::Shape(s), cell_y);
                Ok(())
            }
            Err(e) => Err(edit_fail(cx, what, e)),
        }
    }
}

// a shape and its subshapes as sheets
fn collect(doc: &Document, s: ShapeRef, out: &mut Vec<SheetRef>) {
    out.push(SheetRef::Shape(s));
    if let Some(sh) = doc.shape(s) {
        for c in sh.children() {
            collect(doc, c, out);
        }
    }
}

/// the first shape of a page (all levels, groups before their subshapes) whose Name or NameU is
/// `name` (ASCII case ignored)
fn shape_named(doc: &Document, p: PageRef, name: &str) -> Option<ShapeRef> {
    doc.all_shapes(Owner::Page(p)).find(|&s| {
        doc.shape(s).is_some_and(|x| {
            !x.is_deleted() && (x.name().eq_ignore_ascii_case(name) || x.name_u().eq_ignore_ascii_case(name))
        })
    })
}

// the hooks' bodies (impl Host below times them while the profile is on)
impl ScriptHost<'_> {
    fn call_inner(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        match name {
            "stencils" => {
                let st: &[StencilRef] = self.stencils;
                let mut items = Vec::with_capacity(st.len());
                for s in st {
                    items.push(cx.new_object("stencil", s.key as u64)?);
                }
                cx.new_list(items)
            }
            "stencil" => {
                let Some(n) = args.first().and_then(|v| cx.str(*v)).map(String::from) else { return Err(fail(cx, "stencil", t("erwartet einen Text"))) };
                let found = self.stencils.iter().find(|s| {
                    s.name.eq_ignore_ascii_case(&n) || StencilTexts::of(s.doc).names.iter().any(|x| !x.is_empty() && x.eq_ignore_ascii_case(&n))
                });
                match found {
                    Some(s) => cx.new_object("stencil", s.key as u64),
                    None => Ok(Value::Nil),
                }
            }
            _ => Err(Fail::Unknown),
        }
    }

    fn get_inner(&mut self, cx: &mut Cx, obj: Object, name: &str) -> Result<Value, Fail> {
        match obj.ty {
            "document" => match name {
                "name" => {
                    let n = self.model.name.clone();
                    cx.new_str(&n)
                }
                "path" => match self.model.path.clone() {
                    Some(p) => cx.new_str(&p),
                    None => Ok(Value::Nil),
                },
                "pages" => {
                    let pages: Vec<PageRef> = self.doc.pages().collect();
                    let mut items = Vec::with_capacity(pages.len());
                    for p in pages {
                        items.push(self.page_obj(cx, p)?);
                    }
                    cx.new_list(items)
                }
                "active_page" => match self.model.active {
                    Some(p) => self.page_obj(cx, p),
                    None => Ok(Value::Nil),
                },
                "selection" => {
                    self.model.fixup(self.doc);
                    let sel = self.model.selection.clone();
                    self.shape_list(cx, &sel)
                }
                "masters" => {
                    let doc: &Document = self.doc;
                    let ms: Vec<MasterRef> = doc.masters().collect();
                    let mut items = Vec::with_capacity(ms.len());
                    for m in ms {
                        let id = doc.master(m).map_or(0, |x| x.header.id);
                        items.push(cx.new_object("master", id as u64)?);
                    }
                    cx.new_list(items)
                }
                _ => Err(Fail::Unknown),
            },
            "page" => {
                if !matches!(name, "id" | "name" | "name_u" | "background" | "shapes") {
                    return Err(Fail::Unknown);
                }
                let what = format!("page.{name}");
                let p = self.page_of_obj(cx, obj, &what)?;
                let doc: &Document = self.doc;
                let Some(pg) = doc.page(p) else { return Ok(Value::Nil) };
                match name {
                    "id" => Ok(Value::Int(pg.header.id as i64)),
                    "name" => {
                        let n = pg.header.name.or(pg.header.name_u).map(|s| String::from(doc.str(s))).unwrap_or_default();
                        cx.new_str(&n)
                    }
                    "name_u" => {
                        let n = pg.header.name_u.or(pg.header.name).map(|s| String::from(doc.str(s))).unwrap_or_default();
                        cx.new_str(&n)
                    }
                    "background" => Ok(Value::Bool(pg.header.background)),
                    _ => {
                        let tops: Vec<ShapeRef> = doc.top_shapes(Owner::Page(p)).filter(|&s| doc.shape(s).is_some_and(|x| !x.is_deleted())).collect();
                        self.shape_list(cx, &tops)
                    }
                }
            }
            "shape" => {
                const PROPS: [&str; 17] = [
                    "id", "name", "name_u", "text", "page", "parent", "shapes", "master", "one_d", "x", "y", "width", "height", "angle",
                    "begin_shape", "end_shape", "connectors",
                ];
                if !PROPS.contains(&name) {
                    return Err(Fail::Unknown);
                }
                let what = format!("shape.{name}");
                let s = self.shape_of(cx, obj, &what)?;
                let doc: &Document = self.doc;
                let sheet = SheetRef::Shape(s);
                let Some(sh) = doc.shape(s) else { return Ok(Value::Nil) };
                match name {
                    "id" => Ok(Value::Int(sh.id() as i64)),
                    "name" => {
                        let n = sh.name();
                        cx.new_str(&n)
                    }
                    "name_u" => {
                        let n = sh.name_u();
                        cx.new_str(&n)
                    }
                    "text" => {
                        let t = sh.text().map(|t| t.chars()).unwrap_or_default();
                        cx.new_str(&t)
                    }
                    "page" => match page_of(s) {
                        Some(p) => self.page_obj(cx, p),
                        None => Ok(Value::Nil),
                    },
                    "parent" => match sh.parent() {
                        Some(p) => self.shape_obj(cx, p),
                        None => Ok(Value::Nil),
                    },
                    "shapes" => {
                        let kids: Vec<ShapeRef> = sh.children().filter(|&c| doc.shape(c).is_some_and(|x| !x.is_deleted())).collect();
                        self.shape_list(cx, &kids)
                    }
                    "master" => match sh.header().master.and_then(|id| doc.master_by_id(id)) {
                        Some(m) => self.master_obj(cx, 0, doc, m),
                        None => Ok(Value::Nil),
                    },
                    "one_d" => Ok(Value::Bool(glue::is_one_d(doc, s))),
                    "x" => Ok(Value::Float(Self::pin_on_page(doc, s)[0] * MM)),
                    "y" => Ok(Value::Float(Self::pin_on_page(doc, s)[1] * MM)),
                    "width" => Ok(Value::Float(Self::cell_num(doc, sheet, "Width").unwrap_or(0.0) * MM)),
                    "height" => Ok(Value::Float(Self::cell_num(doc, sheet, "Height").unwrap_or(0.0) * MM)),
                    "angle" => Ok(Value::Float(Self::cell_num(doc, sheet, "Angle").unwrap_or(0.0).to_degrees())),
                    "begin_shape" | "end_shape" => {
                        let ends = glue::glued(doc, s);
                        let tgt = if name == "begin_shape" { ends[0] } else { ends[1] };
                        match tgt {
                            Target::Shape(x) | Target::Point { shape: x, .. } if glue::is_one_d(doc, s) => self.shape_obj(cx, x),
                            _ => Ok(Value::Nil),
                        }
                    }
                    _ => {
                        let mut list: Vec<ShapeRef> = Vec::new();
                        for c in glue::dependents(doc, s.owner, &[s]) {
                            if c != s && glue::glued(doc, c).iter().any(|t| matches!(t, Target::Shape(x) | Target::Point { shape: x, .. } if *x == s)) && !list.contains(&c) {
                                list.push(c);
                            }
                        }
                        self.shape_list(cx, &list)
                    }
                }
            }
            "cell" => self.cell_get(cx, obj, name),
            "master" => {
                if !matches!(name, "name" | "name_u" | "stencil") {
                    return Err(Fail::Unknown);
                }
                let key = (obj.id >> 32) as u32;
                let doc: &Document = if key == 0 { self.doc } else {
                    match self.stencil_doc(key) {
                        Some(d) => d,
                        None => return Err(fail(cx, &format!("master.{name}"), t("die Schablone ist nicht mehr geöffnet"))),
                    }
                };
                let Some(m) = doc.master_by_id(obj.id as u32) else { return Err(fail(cx, &format!("master.{name}"), t("das Master-Shape gibt es nicht mehr"))) };
                match name {
                    "stencil" => {
                        if key == 0 {
                            Ok(Value::Nil)
                        } else {
                            cx.new_object("stencil", key as u64)
                        }
                    }
                    _ => {
                        let texts = MasterTexts::of(doc, m);
                        let n = if name == "name" { String::from(texts.name(self.model.lang)) } else if texts.name_u.is_empty() { String::from(texts.name(self.model.lang)) } else { texts.name_u.clone() };
                        cx.new_str(&n)
                    }
                }
            }
            "stencil" => {
                if !matches!(name, "name" | "masters") {
                    return Err(Fail::Unknown);
                }
                let key = obj.id as u32;
                let Some(st) = self.stencils.iter().find(|s| s.key == key) else { return Err(fail(cx, &format!("stencil.{name}"), t("die Schablone ist nicht mehr geöffnet"))) };
                if name == "name" {
                    let n = st.name.clone();
                    cx.new_str(&n)
                } else {
                    let d = st.doc;
                    self.masters_of(cx, key, d)
                }
            }
            _ => Err(Fail::Unknown),
        }
    }

    fn set_inner(&mut self, cx: &mut Cx, obj: Object, name: &str, v: Value) -> Result<(), Fail> {
        match obj.ty {
            "document" => match name {
                "active_page" => {
                    let p = cx.object(v).filter(|o| o.ty == "page").and_then(|o| self.doc.page_by_id(o.id as u32));
                    let Some(p) = p else { return Err(fail(cx, "document.active_page", t("erwartet eine Seite dieser Zeichnung"))) };
                    self.model.set_active(self.doc, p);
                    Ok(())
                }
                "selection" => {
                    let Some(list) = self.shapes_arg(cx, v) else { return Err(fail(cx, "document.selection", t("erwartet ein Shape oder eine Liste von Shapes"))) };
                    let active = self.model.active;
                    if list.iter().any(|&s| page_of(s) != active) {
                        return Err(fail(cx, "document.selection", t("nur Shapes der aktiven Seite lassen sich markieren")));
                    }
                    self.model.set_selection(self.doc, &list);
                    Ok(())
                }
                "name" | "path" | "pages" | "masters" => Err(read_only(cx, &format!("document.{name}"))),
                _ => Err(Fail::Unknown),
            },
            "page" => match name {
                "name" => {
                    let Some(text) = cx.str(v).map(String::from) else { return Err(fail(cx, "page.name", t("erwartet einen Text"))) };
                    if text.trim().is_empty() {
                        return Err(fail(cx, "page.name", t("ein Name darf nicht leer sein")));
                    }
                    let p = self.page_of_obj(cx, obj, "page.name")?;
                    let name_u = self.doc.page(p).and_then(|x| x.header.name_u).map(|n| String::from(self.doc.str(n))).unwrap_or_else(|| text.clone());
                    match self.edit(|tx, _| tx.rename_page(p, &text, &name_u)) {
                        Ok(()) => Ok(()),
                        Err(e) => Err(edit_fail(cx, "page.name", e)),
                    }
                }
                "id" | "name_u" | "background" | "shapes" => Err(read_only(cx, &format!("page.{name}"))),
                _ => Err(Fail::Unknown),
            },
            "shape" => self.shape_set(cx, obj, name, v),
            "cell" => self.cell_set(cx, obj, name, v),
            "master" | "stencil" => match name {
                "name" | "name_u" | "stencil" | "masters" => Err(read_only(cx, &format!("{}.{name}", obj.ty))),
                _ => Err(Fail::Unknown),
            },
            _ => Err(Fail::Unknown),
        }
    }

    fn method_inner(&mut self, cx: &mut Cx, obj: Object, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let a = |i: usize| args.get(i).copied().unwrap_or(Value::Nil);
        let what = format!("{}.{name}", obj.ty);
        match (obj.ty, name) {
            ("document" | "page" | "shape", "cell") => {
                let Some(n) = cx.str(a(0)).map(String::from) else { return Err(fail(cx, &what, t("erwartet einen Text"))) };
                if cell_part(&n).is_none() {
                    return Err(fail(cx, &what, &tf("kein Zellname: {}", &[&n])));
                }
                match obj.ty {
                    "shape" => {
                        self.shape_of(cx, obj, &what)?;
                    }
                    "page" => {
                        self.page_of_obj(cx, obj, &what)?;
                    }
                    _ => {}
                }
                let s = cx.new_str(&n)?;
                cx.new_value("cell", &[obj.value, s])
            }
            ("document", "page") => {
                let Some(n) = cx.str(a(0)).map(String::from) else { return Err(fail(cx, &what, t("erwartet einen Text"))) };
                let doc: &Document = self.doc;
                let found = doc.pages().find(|&p| {
                    doc.page(p).is_some_and(|pg| [pg.header.name, pg.header.name_u].iter().flatten().any(|s| doc.str(*s).eq_ignore_ascii_case(&n)))
                });
                match found {
                    Some(p) => self.page_obj(cx, p),
                    None => Ok(Value::Nil),
                }
            }
            ("page", "shape") => {
                let p = self.page_of_obj(cx, obj, &what)?;
                let named = cx.str(a(0)).map(String::from);
                let found = match (a(0), named) {
                    (Value::Int(id), _) => u32::try_from(id).ok().and_then(|id| self.doc.shape_by_id(Owner::Page(p), id)).filter(|&s| self.doc.shape(s).is_some_and(|x| !x.is_deleted())),
                    (_, Some(n)) => shape_named(self.doc, p, &n),
                    _ => return Err(fail(cx, &what, t("erwartet eine ID oder einen Namen"))),
                };
                match found {
                    Some(s) => self.shape_obj(cx, s),
                    None => Ok(Value::Nil),
                }
            }
            ("page", "add_rect" | "add_ellipse") => {
                let p = self.page_of_obj(cx, obj, &what)?;
                let (Some(x), Some(y), Some(w), Some(h)) = (num(a(0)), num(a(1)), num(a(2)), num(a(3))) else {
                    return Err(fail(cx, &what, t("x, y, width und height sind Zahlen")));
                };
                let kind = if name == "add_rect" { Basic::Rectangle } else { Basic::Ellipse };
                self.add_basic(cx, &what, p, kind, [x, y], [w, h], None)
            }
            ("page", "add_text") => {
                let p = self.page_of_obj(cx, obj, &what)?;
                let (Some(x), Some(y)) = (num(a(0)), num(a(1))) else { return Err(fail(cx, &what, t("x und y sind Zahlen"))) };
                let Some(text) = cx.str(a(2)).map(String::from) else { return Err(fail(cx, &what, t("erwartet einen Text"))) };
                let w = if a(3) == Value::Nil { Some(40.0) } else { num(a(3)) };
                let Some(w) = w else { return Err(fail(cx, &what, t("erwartet eine Zahl"))) };
                self.add_basic(cx, &what, p, Basic::TextBox, [x, y], [w, 0.25 * MM], Some(&text))
            }
            ("page", "add_line") => {
                let p = self.page_of_obj(cx, obj, &what)?;
                let (Some(x1), Some(y1), Some(x2), Some(y2)) = (num(a(0)), num(a(1)), num(a(2)), num(a(3))) else {
                    return Err(fail(cx, &what, t("x1, y1, x2 und y2 sind Zahlen")));
                };
                let (b, e) = ([x1 / MM, y1 / MM], [x2 / MM, y2 / MM]);
                match self.edit(|tx, eng| glue::new_line(tx, eng, Owner::Page(p), (b, Target::None), (e, Target::None))) {
                    Ok(s) => {
                        self.model.shape_added(self.doc, s);
                        self.shape_obj(cx, s)
                    }
                    Err(e) => Err(edit_fail(cx, &what, e)),
                }
            }
            ("page", "drop") => {
                let p = self.page_of_obj(cx, obj, &what)?;
                let Some((key, m)) = self.master_arg(cx, a(0)) else {
                    let n = cx.str(a(0)).map(String::from).unwrap_or_else(|| cx.display(a(0)));
                    return Err(fail(cx, &what, &tf("kein Master-Shape dieses Namens: {}", &[&n])));
                };
                let (Some(x), Some(y)) = (num(a(1)), num(a(2))) else { return Err(fail(cx, &what, t("x und y sind Zahlen"))) };
                self.drop_master(cx, &what, p, key, m, x / MM, y / MM)
            }
            ("shape", "delete") => {
                let s = self.shape_of(cx, obj, &what)?;
                self.delete(cx, &what, s)?;
                Ok(Value::Nil)
            }
            ("shape", "connect") => {
                let s = self.shape_of(cx, obj, &what)?;
                let Some(to) = self.shape_arg(cx, a(0)) else { return Err(fail(cx, &what, t("erwartet ein Shape dieser Zeichnung"))) };
                let master = if a(1) == Value::Nil {
                    None
                } else {
                    match self.master_arg(cx, a(1)) {
                        Some(m) => Some(m),
                        None => return Err(fail(cx, &what, t("erwartet ein Master-Shape"))),
                    }
                };
                self.connect(cx, &what, s, to, master)
            }
            ("shape", "glue") => {
                let s = self.shape_of(cx, obj, &what)?;
                let end = match cx.str(a(0)) {
                    Some("begin") => End::Begin,
                    Some("end") => End::End,
                    _ => return Err(fail(cx, &what, t("erwartet \"begin\" oder \"end\""))),
                };
                let to = if a(1) == Value::Nil {
                    None
                } else {
                    match self.shape_arg(cx, a(1)) {
                        Some(t2) => Some(t2),
                        None => return Err(fail(cx, &what, t("erwartet ein Shape dieser Zeichnung"))),
                    }
                };
                let point = match a(2) {
                    Value::Nil => None,
                    Value::Int(k) if k >= 1 && k <= u32::MAX as i64 => Some(k as u32),
                    _ => return Err(fail(cx, &what, t("point ist eine ganze Zahl ab 1"))),
                };
                self.glue_end(cx, &what, s, end, to, point)?;
                Ok(Value::Nil)
            }
            ("cell", "set") => {
                let (owner, cname) = match cx.data(obj.value) {
                    Some(d) if d.len() == 2 => (d[0], cx.str(d[1]).map(String::from).unwrap_or_default()),
                    _ => return Err(Fail::Unknown),
                };
                let Some(x) = num(a(0)) else { return Err(fail(cx, &what, t("erwartet eine Zahl"))) };
                let Some(u) = cx.str(a(1)).map(String::from) else { return Err(fail(cx, &what, t("erwartet eine Einheit"))) };
                let Some(unit) = unit_named(&u) else { return Err(fail(cx, &what, &tf("unbekannte Einheit {}", &[&u]))) };
                let Some(sheet) = self.owner_sheet(cx, owner) else { return Err(fail(cx, &what, t("das Shape gibt es nicht mehr"))) };
                self.write_cell(cx, &what, sheet, &cname, Put::In(x, unit))?;
                Ok(Value::Nil)
            }
            ("cell", "inherit") => {
                let (owner, cname) = match cx.data(obj.value) {
                    Some(d) if d.len() == 2 => (d[0], cx.str(d[1]).map(String::from).unwrap_or_default()),
                    _ => return Err(Fail::Unknown),
                };
                let Some(sheet) = self.owner_sheet(cx, owner) else { return Err(fail(cx, &what, t("das Shape gibt es nicht mehr"))) };
                let Some(part) = cell_part(&cname) else { return Err(fail(cx, &what, &tf("kein Zellname: {}", &[&cname]))) };
                let r = self.edit(|tx, eng| {
                    let addr = bind_tx(tx, &part).ok_or(EditError::Invalid)?;
                    tx.inherit_cell(sheet, &addr)?;
                    eng.recalc_cells(tx, &[(sheet, addr)])?;
                    Ok(())
                });
                match r {
                    Ok(()) => {
                        self.model.cell_changed(self.doc, sheet, &cname);
                        Ok(Value::Nil)
                    }
                    Err(e) => Err(edit_fail(cx, &what, e)),
                }
            }
            ("stencil", "master") => {
                let key = obj.id as u32;
                let Some(d) = self.stencil_doc(key) else { return Err(fail(cx, &what, t("die Schablone ist nicht mehr geöffnet"))) };
                let Some(n) = cx.str(a(0)).map(String::from) else { return Err(fail(cx, &what, t("erwartet einen Text"))) };
                match Self::master_named(d, &n) {
                    Some(m) => self.master_obj(cx, key, d, m),
                    None => Ok(Value::Nil),
                }
            }
            _ => Err(Fail::Unknown),
        }
    }

    fn listen_inner(&mut self, obj: Object, event: &str, on: bool) -> Result<(), Fail> {
        let allowed: &[&str] = match obj.ty {
            "document" => &["selection_changed", "cell_changed", "shape_added", "shape_deleted", "page_changed", "saved"],
            "page" => &["cell_changed", "shape_added", "shape_deleted"],
            "shape" => &["cell_changed"],
            _ => &[],
        };
        if !allowed.contains(&event) {
            return Err(Fail::Unknown);
        }
        if on {
            if let Some((_, bit)) = EVENTS.iter().find(|(n, _)| *n == event) {
                self.model.wants |= bit;
            }
        }
        Ok(())
    }

    fn to_str_inner(&self, obj: Object) -> Option<String> {
        let doc: &Document = self.doc;
        Some(match obj.ty {
            "document" => format!("document(\"{}\")", self.model.name),
            "page" => match doc.page_by_id(obj.id as u32).and_then(|p| doc.page(p)) {
                Some(pg) => format!("page({}, \"{}\")", pg.header.id, pg.header.name.or(pg.header.name_u).map(|s| doc.str(s)).unwrap_or("")),
                None => format!("page({}, {})", obj.id, t("gelöscht")),
            },
            "shape" => match shape_at(doc, obj.id).and_then(|s| doc.shape(s)) {
                Some(sh) => format!("shape({}, \"{}\")", sh.id(), sh.name()),
                None => format!("shape({}, {})", obj.id as u32, t("gelöscht")),
            },
            "master" => {
                let key = (obj.id >> 32) as u32;
                let d: &Document = if key == 0 { doc } else { self.stencils.iter().find(|s| s.key == key)?.doc };
                let m = d.master_by_id(obj.id as u32)?;
                format!("master(\"{}\")", MasterTexts::of(d, m).name(self.model.lang))
            }
            "stencil" => format!("stencil(\"{}\")", self.stencils.iter().find(|s| s.key == obj.id as u32)?.name),
            _ => return None,
        })
    }
}

impl Host for ScriptHost<'_> {
    fn call(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        self.timed(|h| h.call_inner(cx, name, args))
    }

    fn get(&mut self, cx: &mut Cx, obj: Object, name: &str) -> Result<Value, Fail> {
        self.timed(|h| h.get_inner(cx, obj, name))
    }

    fn set(&mut self, cx: &mut Cx, obj: Object, name: &str, value: Value) -> Result<(), Fail> {
        self.timed(|h| h.set_inner(cx, obj, name, value))
    }

    fn method(&mut self, cx: &mut Cx, obj: Object, name: &str, args: &[Value]) -> Result<Value, Fail> {
        self.timed(|h| h.method_inner(cx, obj, name, args))
    }

    fn listen(&mut self, _cx: &mut Cx, obj: Object, event: &str, on: bool) -> Result<(), Fail> {
        self.listen_inner(obj, event, on)
    }

    fn to_str(&self, _vm: &Vm, obj: Object) -> Option<String> {
        self.to_str_inner(obj)
    }
}

/// the text of an event for a log (RX-10's monitor): "cell_changed shape(3) PinX"
pub(crate) fn describe(e: &Emit) -> String {
    let mut s = String::from(e.event);
    for a in &e.args {
        s.push(' ');
        match a {
            EvArg::Nil => s.push_str("nil"),
            EvArg::Int(i) => s.push_str(&i.to_string()),
            EvArg::Str(t) => s.push_str(t),
            EvArg::Object(ty, id) => s.push_str(&format!("{ty}({id})")),
        }
    }
    s
}
