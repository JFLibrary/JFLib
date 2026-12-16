// cellkind -- what a cell holds (a length, an angle, a number, a colour, anything) and how a text
// that lands in it is stored
//
//   kind(Some("Scratch"), "X") -> Kind::Length      sections as the file names them, None: single cells
//   store(doc, addr, "1pt", now) -> (Stored, unit)  what V and U hold for a formula's text in this cell
//   heal(section, name, &mut cell, strings)         the readers: a V='1pt' an older version wrote
//
// Measured in Visio 16 (16.0.14334, 2026-12-03) on every cell of a shape, a page and a document: the
// formula "1pt" gives 0.01388 U='PT' in a length cell, 0.01388 without a unit in an angle or plain number
// cell, 0 in a whole-number cell (cut off), 1 in a truth cell; "50%" 0.5 and 1 in the last; a text that is
// no number leaves V and sets E='#VALUE!' (a colour cell: colour 0).  User, Prop, Field and Scratch.A-D
// values keep the text (U='STR').  Cells not listed -- texts (Comment, Prompt, Label, Address ...),
// events, fonts, languages, NURBS and POLYLINE data, unknown names -- keep the text as before.

use alloc::string::String;

use super::color::Color;
use super::textnum::text_number;
use super::val::Stored;
use crate::cell::{Cell, CellError, Formula, Value};
use crate::document::Document;
use crate::sheet::CellAddr;
use crate::strings::Strings;
use crate::units::{Dimension, Unit};

/// what a cell holds
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// a length (PinX, LineWeight, Char.Size)
    Length,
    /// an angle (Angle, TxtAngle)
    Angle,
    /// a plain number (DropOnPageScale, the geometry rows)
    Number,
    /// a number from 0 to 1 (the transparencies)
    Fraction,
    /// a whole number (LinePattern, the locks)
    Whole,
    /// a truth value (FlipX, NoShow)
    Truth,
    /// a colour (FillForegnd)
    Color,
    /// anything, also a text (User.Value, Prop.Value, Scratch.A)
    Any,
    /// a text or something else the engine leaves as it is
    Other,
}

const LENGTH: &[&str] = &[
    "PinX", "PinY", "Width", "Height", "LocPinX", "LocPinY", "BeginX", "BeginY", "EndX", "EndY", "TxtPinX", "TxtPinY",
    "TxtWidth", "TxtHeight", "TxtLocPinX", "TxtLocPinY", "LineWeight", "Rounding", "ShapeShdwOffsetX",
    "ShapeShdwOffsetY", "ShapeShdwBlur", "PageWidth", "PageHeight", "ShdwOffsetX", "ShdwOffsetY", "PageScale",
    "DrawingScale", "XRulerOrigin", "YRulerOrigin", "XGridSpacing", "YGridSpacing", "XGridOrigin", "YGridOrigin",
    "ReflectionDist", "ReflectionBlur", "GlowSize", "SoftEdgesSize", "BevelTopWidth", "BevelTopHeight",
    "BevelBottomWidth", "BevelBottomHeight", "BevelDepthSize", "BevelContourSize", "DistanceFromGround", "LeftMargin",
    "RightMargin", "TopMargin", "BottomMargin", "DefaultTabStop", "LineToNodeX", "LineToNodeY", "LineToLineX",
    "LineToLineY", "BlockSizeX", "BlockSizeY", "AvenueSizeX", "AvenueSizeY", "PageLeftMargin", "PageRightMargin",
    "PageTopMargin", "PageBottomMargin", "SketchLineWeight", "ImgOffsetX", "ImgOffsetY", "ImgWidth", "ImgHeight",
];
const ANGLE: &[&str] = &[
    "Angle", "TxtAngle", "ShapeShdwObliqueAngle", "ShdwObliqueAngle", "BevelLightingAngle", "RotationXAngle",
    "RotationYAngle", "RotationZAngle", "Perspective", "LineGradientAngle", "FillGradientAngle", "PageRotationAngle",
];
const NUMBER: &[&str] = &[
    "ShapeShdwScaleFactor", "ShdwScaleFactor", "DropOnPageScale", "Gamma", "ScaleX", "ScaleY", "LineJumpFactorX",
    "LineJumpFactorY",
];
const FRACTION: &[&str] = &[
    "LineColorTrans", "FillForegndTrans", "FillBkgndTrans", "ShdwForegndTrans", "TextBkgndTrans", "ReflectionTrans",
    "ReflectionSize", "GlowColorTrans", "SketchLineChange", "SketchFillChange", "Contrast", "Brightness", "Sharpen",
    "Blur", "Denoise", "Transparency",
];
const WHOLE: &[&str] = &[
    "ResizeMode", "BeginArrow", "EndArrow", "BeginArrowSize", "EndArrowSize", "LineCap", "LinePattern", "CompoundType",
    "FillPattern", "ShdwPattern", "ShapeShdwType", "ShapeShdwShow", "DrawingSizeType", "DrawingScaleType",
    "UIVisibility", "ShdwType", "DrawingResizeType", "VerticalAlign", "TextDirection", "LockWidth", "LockHeight",
    "LockMoveX", "LockMoveY", "LockAspect", "LockDelete", "LockBegin", "LockEnd", "LockRotate", "LockCrop",
    "LockVtxEdit", "LockTextEdit", "LockFormat", "LockGroup", "LockCalcWH", "LockSelect", "LockCustProp",
    "LockFromGroupFormat", "LockThemeColors", "LockThemeEffects", "LockThemeConnectors", "LockThemeFonts",
    "LockThemeIndex", "LockReplace", "LockVariation", "DynFeedback", "GlueType", "WalkPreference", "ObjType",
    "Calendar", "SelectMode", "DisplayMode", "DisplayLevel", "ShapeFixedCode", "ShapePlowCode", "ShapeRouteStyle",
    "ShapePlaceStyle", "ShapePlaceFlip", "ShapeSplit", "ShapeSplittable", "ConFixedCode", "ConLineJumpCode",
    "ConLineJumpStyle", "ConLineJumpDirX", "ConLineJumpDirY", "ConLineRouteExt", "PlaceStyle", "RouteStyle",
    "PlaceDepth", "PlowCode", "PlaceFlip", "LineJumpCode", "LineJumpStyle", "PageLineJumpDirX", "PageLineJumpDirY",
    "LineAdjustFrom", "LineAdjustTo", "LineRouteExt", "PageShapeSplit", "PagesX", "PagesY", "PrintPageOrientation",
    "PaperKind", "PaperSource", "XRulerDensity", "YRulerDensity", "XGridDensity", "YGridDensity", "LineGradientDir",
    "FillGradientDir", "QuickStyleLineColor", "QuickStyleFillColor", "QuickStyleShadowColor", "QuickStyleFontColor",
    "QuickStyleLineMatrix", "QuickStyleFillMatrix", "QuickStyleEffectsMatrix", "QuickStyleFontMatrix",
    "QuickStyleType", "QuickStyleVariation", "SketchSeed", "SketchAmount", "BevelTopType", "BevelBottomType",
    "BevelMaterialType", "BevelLightingType", "RotationType", "ReplaceLockShapeData", "ReplaceLockText",
    "ReplaceLockFormat", "ColorSchemeIndex", "EffectSchemeIndex", "ConnectorSchemeIndex", "FontSchemeIndex",
    "ThemeIndex", "VariationColorIndex", "VariationStyleIndex", "EmbellishmentIndex", "OutputFormat",
    "PreviewQuality", "PreviewScope",
];
const TRUTH: &[&str] = &[
    "FlipX", "FlipY", "HideForApply", "InhibitSnap", "NoObjHandles", "NonPrinting", "NoCtlHandles", "NoAlignBox",
    "UpdateAlignBox", "HideText", "IsDropSource", "IsDropTarget", "IsSnapTarget", "IsTextEditTarget",
    "NoLiveDynamics", "LocalizeMerge", "NoProofing", "DontMoveChildren", "ShapePermeableX", "ShapePermeableY",
    "ShapePermeablePlace", "ResizePage", "EnableGrid", "DynamicsOff", "CtrlAsInput", "AvoidPageBreaks", "CenterX",
    "CenterY", "OnPage", "PrintGrid", "LineGradientEnabled", "FillGradientEnabled", "RotateGradientWithShape",
    "UseGroupGradient", "SketchEnabled", "KeepTextFlat", "EnableLineProps", "EnableFillProps", "EnableTextProps",
    "PageLockReplace", "PageLockDuplicate", "ReplaceCopyCells", "LockPreview", "AddMarkup", "ViewMarkup",
    "DocLockReplace", "NoCoauth", "DocLockDuplicatePage",
];
const COLOR: &[&str] = &[
    "LineColor", "FillForegnd", "FillBkgnd", "ShdwForegnd", "TextBkgnd", "GlowColor", "BevelDepthColor",
    "BevelContourColor",
];

/// the kind of a cell: a cell of a row or section (the section's name) or a single one
pub(crate) fn kind(section: Option<&str>, cell: &str) -> Kind {
    let Some(sec) = section else {
        const LISTS: [(&[&str], Kind); 7] = [
            (LENGTH, Kind::Length), (ANGLE, Kind::Angle), (COLOR, Kind::Color), (FRACTION, Kind::Fraction),
            (NUMBER, Kind::Number), (TRUTH, Kind::Truth), (WHOLE, Kind::Whole),
        ];
        return LISTS.iter().find(|(l, _)| l.contains(&cell)).map_or(Kind::Other, |&(_, k)| k);
    };
    match (sec, cell) {
        // (JD31) a text field's format picture from a formula (INDEX(User.P,"0;0.0;0.00")): marked as a
        // string like a Value cell, else "0.00" comes back from the file as the number 0
        (_, "Value") | ("Scratch", "A" | "B" | "C" | "D") | ("Field", "Format") => Kind::Any,
        // the lengths of a row carry their unit; which geometry cells do depends on the row's type
        ("Geometry", "X" | "Y" | "A" | "B" | "C" | "D") => Kind::Number,
        ("Geometry", "NoFill" | "NoLine" | "NoShow" | "NoSnap" | "NoQuickDrag") => Kind::Truth,
        ("Scratch" | "Connection" | "Control" | "ActionTag", "X" | "Y")
        | ("Control", "XDyn" | "YDyn")
        | ("Connection", "DirX" | "DirY")
        | ("Character", "Size")
        | ("Paragraph", "IndFirst" | "IndLeft" | "IndRight" | "SpLine" | "SpBefore" | "SpAfter" | "TextPosAfterBullet" | "BulletFontSize") => Kind::Length,
        ("Character", "FontScale" | "Letterspace") => Kind::Number,
        ("Character", "Color") | ("Layer", "Color") | ("Reviewer", "Color") | ("LineGradient" | "FillGradient", "GradientStopColor") => Kind::Color,
        ("Character" | "Layer", "ColorTrans") | ("LineGradient" | "FillGradient", "GradientStopColorTrans" | "GradientStopPosition") => Kind::Fraction,
        ("Character", "Style" | "Case" | "Pos")
        | ("Paragraph", "HorzAlign" | "Bullet" | "Flags")
        | ("Property", "Type" | "Calendar")
        | ("Actions", "Checked" | "Disabled")
        | ("Control", "XCon" | "YCon")
        | ("ActionTag", "XJustify" | "YJustify" | "DisplayMode")
        | ("Connection", "Type")
        | ("Layer", "Status" | "Visible" | "Print" | "Active" | "Lock" | "Snap" | "Glue")
        | ("Field", "Type" | "UICat" | "UICod" | "UIFmt" | "Calendar" | "ObjectKind")
        | ("Reviewer", "ReviewerID" | "CurrentIndex") => Kind::Whole,
        ("Character", "DblUnderline" | "Overline" | "Strikethru" | "DoubleStrikethrough")
        | ("Property", "Invisible" | "Verify" | "DataLinked")
        | ("Actions", "ReadOnly" | "Invisible" | "BeginGroup" | "FlyoutChild")
        | ("Control", "CanGlue")
        | ("ActionTag", "Disabled")
        | ("Connection", "AutoGen")
        | ("Hyperlink", "NewWindow" | "Default" | "Invisible") => Kind::Truth,
        _ => Kind::Other,
    }
}

/// the kind of the cell at `addr`
pub(crate) fn kind_at(doc: &Document, addr: &CellAddr) -> Kind {
    kind(addr.section.map(|s| doc.str(s.name)), doc.str(addr.cell))
}

// the number a text gives in a cell of this kind, with its unit; None: the kind keeps texts (also
// "Themed", and a colour written as #rrggbb)
fn number(kind: Kind, text: &str, now: Option<Unit>) -> Option<Result<(f64, Option<Unit>), CellError>> {
    if matches!(kind, Kind::Any | Kind::Other) || text == "Themed" {
        return None;
    }
    if kind == Kind::Color && Color::parse(text).is_some() {
        return None;
    }
    let Some((x, u)) = text_number(text) else {
        return Some(if kind == Kind::Color { Ok((0.0, None)) } else { Err(CellError::Value) });
    };
    let now = now.filter(|u| !matches!(u.dimension(), Dimension::Typed | Dimension::Unknown));
    Some(match kind {
        Kind::Length => Ok((x, u.filter(|u| matches!(u.dimension(), Dimension::Length | Dimension::Duration)))),
        Kind::Angle => Ok((x, u.filter(|u| u.dimension() == Dimension::Angle))),
        Kind::Fraction if !(0.0..=1.0).contains(&x) => Err(CellError::Value),
        Kind::Whole | Kind::Color => Ok((super::math::trunc(x), None)),
        Kind::Truth => Ok((if x == 0.0 { 0.0 } else { 1.0 }, now)),
        _ => Ok((x, now)),
    })
}

/// what V and U hold for a formula's text in the cell at `addr`, which shows `now` so far
pub(crate) fn store(doc: &Document, addr: &CellAddr, text: &str, now: Option<Unit>) -> (Stored, Option<Unit>) {
    let k = kind_at(doc, addr);
    match number(k, text, now) {
        Some(Ok((x, u))) => (Stored::Num(x), u),
        Some(Err(e)) => (Stored::Error(e), now),
        // (JD19) a string marks its cell: Visio reads an unmarked V as a number
        None if k == Kind::Any && !matches!(now, Some(Unit::Str | Unit::Guid | Unit::Other(_))) => (Stored::Text(String::from(text)), Some(Unit::Str)),
        // (JD33) so does the format picture of a text field: Visio 16 shows what V holds until it
        // computes the cell again, and an unmarked "{{d.M.yyyy}}" there is the number 0 (the date
        // showed as 46023; Visio's own files write U='STR'), measured 2026-12-03
        None if is_field_format(doc, addr) && now.is_none() => (Stored::Text(String::from(text)), Some(Unit::Str)),
        None => (Stored::Text(String::from(text)), now),
    }
}

/// (for the readers) a formula's result a version before 2026-12 stored as its text -- LineWeight
/// V='1pt' U='PT', which Visio 16 reads as 1 inch -- becomes the number it stands for.  Only cells that
/// hold numbers, only results of formulas and only texts that are numbers; everything else stays as the
/// file has it.
pub fn heal(section: Option<&str>, name: &str, cell: &mut Cell, strings: &Strings) {
    let Value::Text(t) = cell.value else { return };
    // most texts of a file ("Themed", "#4472c4") cannot be numbers
    let first = strings.str(t).trim_start_matches(' ').bytes().next();
    if !first.is_some_and(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b',' | b'(')) {
        return;
    }
    if !matches!(cell.formula, Formula::Inherited | Formula::Expr(_)) || cell.error.is_some() {
        return;
    }
    let k = kind(section, name);
    if k == Kind::Color {
        return;
    }
    if let Some(Ok((x, u))) = number(k, strings.str(t), cell.unit) {
        cell.value = Value::Num(x);
        cell.unit = u.or(cell.unit.filter(|u| !matches!(u.dimension(), Dimension::Typed)));
    }
}

// (JD33) the Format cell of a text field (Field section)
fn is_field_format(doc: &Document, addr: &CellAddr) -> bool {
    addr.section.is_some_and(|s| doc.str(s.name) == "Field") && doc.str(addr.cell) == "Format"
}
