// render -- a page as a display list (JD4, milestone "viewer"): what is drawn where, in which
// order, with which look; the drawing itself is someone else's (diagram_view on render2d and
// gfx, later the exports of diagram_io)
//
//   render::build(&doc, page, &mut measure, &Options) -> Drawing
//   render::rebuild(&doc, &mut drawing, &mut measure, &Options, &shapes) -> bool
//                                   (JD7, rebuild.rs) the items of some top-level shapes made
//                                   anew in their place; false: shapes came, went or changed
//                                   their order (build anew)
//   render::affected(&doc, &drawing, &Options, &shapes) -> tops   (JD21) the top-level shapes
//                                   rebuild makes anew for these shapes
//   Drawing { width, height, scale, items, fonts, notes }   in paper inches, y up, the origin at
//                                   the page's bottom left corner; items in painter's order
//   drawing.query(rect, &mut out)   the items whose boxes touch a rectangle (a grid over the
//                                   page: culling and hit tests without looking at every item)
//   drawing.range_of(top) / tops()  the items of a top-level shape: they lie together
//   Item { shape, top, bbox, role, kind }   role: Shape | Arrow | Shadow | Text; kind: Fill { path, paint } | Stroke { path, stroke } |
//                                   Text(TextItem) | Image(ImageItem) | Soft(SoftItem) (JD22: a
//                                   shadow as one coverage: blurred or transparent)
//   Shadow, PageShadow              (JD22, shadow.rs) a shadow's kind, offset, scale, oblique
//                                   angle and blur, the page's default
//   Paint::Solid | Hatch | Gradient, Stroke { color, width, dash, cap, join }
//   Measure / Face / ApproxMeasure  (text.rs) what the text layout asks of fonts
//   measure_text(&mut measure, &face, size, text, max_width)   (text.rs) a text's size as the
//                                   layout wraps it (the formula engine's TEXTWIDTH, JD7)
//   ThemeInfo                       (theme.rs) colours and fonts of a theme part
//   style::{dash, fill_pattern, arrow, PALETTE}   the tables behind lines and fills
//
// Everything comes from the cached values (decision: the viewer shows what the file cached,
// the formula engine of JD6 is not needed).  Per page: its background page first (and theirs),
// then its shapes in z-order; a group draws its children and its own geometry and text behind
// them (DisplayMode 1) or in front (2, the default; 0 hides the group's own geometry and text;
// Visio 16 then also drops the members of a group with a shadow and ShapeShdwShow 1 or 2: not
// taken over).  Per shape: the shadow (ShdwPattern above 0; JD22: simple or oblique, scaled, offset, blurred --
// shadow.rs says what casts it; a blurred one is a Soft item, the drawing side blurs it), the
// fill of all sub-paths of the Geometry sections without NoFill (even-odd, open ones closed), a
// Foreign shape's picture, the lines of the sections without NoLine, the text.  Line ends belong
// to a section with NoFill: the beginning to its first sub-path, the end to its last one, open or
// closed; a section without NoFill has none, whatever FillPattern says (Visio 16, 2026-12-03).  Not
// drawn: deleted subshapes (Del, ID 4294967295, no Type), guides, sections with NoShow,
// shapes whose layers are all hidden.
//
// A layer's colour (Color not 255) shows its members as Visio 16 draws them (checked in its PNG
// and SVG, 2026-12-02): lines, line ends and text in the layer's colour; the fill in the
// opposite colour -- white, black only on a layer that is exactly white -- also for a gradient
// (FillGradientEnabled) and a transparent or 100 % transparent fill; a fill pattern (hatches and
// the old gradients) in the layer's colour on the opposite one; a text background in the
// opposite colour; FillPattern 0 stays empty.  Own transparencies do not count, the layer's
// ColorTrans applies to all of it.  Shadows, pictures and effects keep their own colours.  A
// shape on several layers shows a layer colour only when all of them have the same one
// (a layer without a colour counts as another).
//
// (JD21) Line jumps are rows of the connectors' Geometry (crate::jumps writes them when
// connectors are laid): drawn as the rest of the geometry.
//
// Values Visio caches as "Themed" (the Theme style and a few shapes) are resolved against the
// page's theme: the theme part whose schemeEnum the page's ThemeIndex names (colours by
// ColorSchemeIndex, fonts by FontSchemeIndex), the QuickStyle colour indices of the shape, the
// variation of VariationColorIndex; the rest falls back to plain values (solid, 0.75 pt,
// no gradient, no shadow).  On a page with a drawing scale, geometry is in drawing units and
// line weights, text sizes and margins are in page units: the display list is in paper
// inches (geometry times PageScale / DrawingScale).

mod index;
mod rebuild;
mod shadow;
pub mod style;
mod text;
mod theme;
mod themed;

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

use crate::cell::Value;
use crate::document::{Document, Owner, PageRef, ShapeRef, SheetRef};
use crate::geometry::{round_corners, Path, Seg, Sub, Xform};
use crate::names;
use crate::shape::{ForeignPayload, ShapeKind};
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::strings::Sym;

pub use index::Grid;
pub use rebuild::{affected, rebuild};
pub use shadow::{PageShadow, Shadow};
pub use text::{measure_text, tab_stops, ApproxMeasure, Face, Measure, TextItem, TextRun, MAX_TABS};
pub use theme::{no_theme_color, ThemeInfo};
pub(crate) use theme::unescape;

/// what build draws
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// draw the page's background pages under it
    pub background: bool,
    /// draw shapes on hidden layers too
    pub hidden_layers: bool,
    /// (JD8 rest) the page as printed and exported: shapes on layers that do not print (Layer
    /// row Print 0, LY-02) and shapes with NonPrinting set are left out
    pub print: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { background: true, hidden_layers: false, print: false }
    }
}

/// a page as items to draw
#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub page: Option<PageRef>,
    /// the page's size in paper inches
    pub width: f64,
    pub height: f64,
    /// paper inches per drawing inch (PageScale / DrawingScale)
    pub scale: f64,
    /// the page's colour (0xRRGGBB)
    pub color: u32,
    pub items: Vec<Item>,
    /// the font families the texts ask for
    pub fonts: BTreeSet<String>,
    /// what was left out or drawn only roughly, with counts
    pub notes: Vec<(Note, u32)>,
    grid: Grid,
    /// the top-level shapes in painter's order (background pages' first) with their items
    pub(crate) tops: Vec<Top>,
    /// the document's themes, parsed once (rebuild uses them again)
    themes: Vec<Option<ThemeInfo>>,
}

/// a top-level shape of a drawing: where its items start, what it noted
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Top {
    pub shape: ShapeRef,
    pub start: u32,
    pub notes: Vec<(Note, u32)>,
}

impl Drawing {
    /// the items whose boxes touch `rect` (x0, y0, x1, y1, paper inches), ascending
    pub fn query(&self, rect: [f64; 4], out: &mut Vec<u32>) {
        self.grid.query(rect, out);
    }

    /// the box of all items (None: nothing to draw)
    pub fn bounds(&self) -> Option<[f64; 4]> {
        self.items.iter().map(|i| i.bbox).reduce(union)
    }

    /// the items of a top-level shape (they lie together in painter's order; empty when it
    /// draws nothing); None: not a top-level shape of this drawing
    pub fn range_of(&self, top: ShapeRef) -> Option<Range<usize>> {
        let k = self.tops.iter().position(|t| t.shape == top)?;
        Some(self.top_range(k))
    }

    /// the top-level shapes in painter's order (those of the background pages first) with
    /// their items
    pub fn tops(&self) -> impl Iterator<Item = (ShapeRef, Range<usize>)> + '_ {
        (0..self.tops.len()).map(|k| (self.tops[k].shape, self.top_range(k)))
    }

    pub(crate) fn top_range(&self, k: usize) -> Range<usize> {
        let s = self.tops[k].start as usize;
        let e = self.tops.get(k + 1).map_or(self.items.len(), |t| t.start as usize);
        s..e.max(s)
    }

    /// the index in `tops` of the top-level shape item `i` belongs to
    pub(crate) fn top_of_item(&self, i: usize) -> Option<usize> {
        let k = self.tops.partition_point(|t| t.start as usize <= i);
        k.checked_sub(1)
    }
}

/// the notes of the top-level shapes added up, in the order they first came
fn merge_notes(tops: &[Top]) -> Vec<(Note, u32)> {
    let mut out: Vec<(Note, u32)> = Vec::new();
    for t in tops {
        for &(n, c) in &t.notes {
            match out.iter_mut().find(|(k, _)| *k == n) {
                Some((_, x)) => *x += c,
                None => out.push((n, c)),
            }
        }
    }
    out
}

/// the font families of the items' texts
fn fonts_of(items: &[Item]) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for it in items {
        if let ItemKind::Text(t) = &it.kind {
            for r in &t.runs {
                if !set.contains(&r.family) {
                    set.insert(r.family.clone());
                }
            }
        }
    }
    set
}

/// how many groups casting the shadow of all they draw may lie in each other and still cast their
/// members' shadows too: each doubles what is drawn (a file may nest hundreds)
const MAX_WHOLE: u32 = 4;

/// what the viewer does not draw (yet), or draws only roughly
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Note {
    /// a picture in a format the drawing side does not decode (EMF, WMF, OLE): a placeholder
    Metafile,
    /// a Foreign shape without picture data
    NoPicture,
    /// a double or triple line (CompoundType): drawn single
    CompoundLine,
    /// a line gradient: drawn in the first stop's colour
    LineGradient,
    /// 3D, bevel, glow, reflection, soft edges, sketch: left out
    Effects,
    /// a line pattern of a master (LinePattern above 23): drawn solid
    CustomLinePattern,
    /// a guide: not drawn
    Guide,
    /// (JD22) an inner shadow (the page's ShdwType 3) was drawn as a simple one; it is drawn as
    /// an inner shadow now (`SoftItem::inner`) and no longer noted
    #[deprecated(since = "0.3.0", note = "inner shadows are drawn (SoftItem::inner); never noted")]
    SimpleShadow,
}

/// one thing to draw
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// the shape it belongs to
    pub shape: ShapeRef,
    /// that shape's top-level group (or itself): what a click selects
    pub top: ShapeRef,
    /// its box (paper inches), lines with half their width
    pub bbox: [f64; 4],
    /// what it is part of
    pub role: Role,
    pub kind: ItemKind,
}

/// what an item draws of its shape
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// the geometry, its fill and its lines, or the picture
    Shape,
    /// a line end
    Arrow,
    Shadow,
    /// the text, its background, its underlines
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemKind {
    /// closed sub-paths filled even-odd
    Fill { path: Path, paint: Paint },
    Stroke { path: Path, stroke: Stroke },
    Text(Box<TextItem>),
    Image(Box<ImageItem>),
    /// (JD22) a shadow drawn as one coverage in one colour: blurred, or transparent
    Soft(Box<SoftItem>),
}

/// (JD22) a shadow as one coverage: what the parts cover together, one over the other, blurred
/// (Shadow::blur) and drawn in `color`; the item's box reaches three sigma() past the parts
#[derive(Clone, Debug, PartialEq)]
pub struct SoftItem {
    /// what casts it in painter's order, in the shadow's colour; only the alphas count (a member's
    /// shadow within its group's is a Soft part)
    pub parts: Vec<ItemKind>,
    /// 0xAARRGGBB
    pub color: u32,
    /// the blur's size (paper inches); 0: a hard edge (a transparent shadow of several parts, or
    /// a picture's, whose alpha only the drawing side knows)
    pub blur: f64,
    /// an inner shadow, its offset (paper inches): what the parts cover where the parts, moved
    /// against the offset, do not (that blurred); it lies over the shape
    pub inner: Option<[f64; 2]>,
}

impl SoftItem {
    /// the standard deviation of its Gaussian blur (paper inches): a third of the blur's size
    pub fn sigma(&self) -> f64 {
        if self.blur.is_finite() { self.blur.max(0.0) / 3.0 } else { 0.0 }
    }
}

/// how an area is filled
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// 0xAARRGGBB
    Solid(u32),
    /// parallel lines in a colour (the background is an item of its own before it): angle
    /// (radians, counter-clockwise) and spacing (inches) per family
    Hatch { color: u32, lines: Vec<(f64, f64)> },
    Gradient(Box<Gradient>),
    /// parallel lines and what lies between them, each in its colour (a hatch with a transparent
    /// colour: the lines do not lie on the ground): the families as in Hatch
    Pattern { fore: u32, back: u32, lines: Vec<(f64, f64)> },
}

/// a gradient: linear from `from` (position 0) to `to` (1), or radial around `from` with the
/// radius |to - from|; stops ascending
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub radial: bool,
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// (position 0..1, 0xAARRGGBB)
    pub stops: Vec<(f64, u32)>,
}

impl Gradient {
    /// the colour at position t (0 .. 1), straight alpha
    pub fn at(&self, t: f64) -> u32 {
        let s = &self.stops;
        let Some(first) = s.first() else { return 0 };
        if t <= first.0 {
            return first.1;
        }
        for w in s.windows(2) {
            if t <= w[1].0 {
                let d = w[1].0 - w[0].0;
                let k = if d > 0.0 { (t - w[0].0) / d } else { 1.0 };
                return mix(w[0].1, w[1].1, k);
            }
        }
        s.last().map_or(0, |l| l.1)
    }
}

/// how a line ends and turns
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cap {
    Round,
    Butt,
    Square,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Join {
    Round,
    Miter,
    Bevel,
}

/// a line's look
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// 0xAARRGGBB
    pub color: u32,
    /// inches; 0: a hairline (one pixel)
    pub width: f64,
    /// lengths on and off in inches (empty: solid)
    pub dash: Vec<f64>,
    pub cap: Cap,
    pub join: Join,
}

/// a picture: its pixels' rectangle (0..1 by 0..1 of the picture, y up) mapped to the page,
/// clipped to the shape's box
#[derive(Clone, Debug, PartialEq)]
pub struct ImageItem {
    pub xform: Xform,
    /// the shape's box on the page (the picture is cut there)
    pub clip: [[f64; 2]; 4],
    pub source: ImageSource,
    /// what ForeignData says it is (CompressionType, ForeignType), lower case: "png", "jpeg",
    /// "emf", "wmf", "bmp", "gif", "tiff" ... ("" unknown); the drawing side looks at the bytes
    pub format: String,
    /// (JD52, RK-02) the picture cells: Brightness, Contrast, Gamma, Transparency
    pub adjust: Adjust,
}

/// (JD52, RK-02) a picture's corrections, as its shape's cells hold them (Visio's Image
/// Properties): Brightness and Contrast 0 to 1 (0.5: as it is), Gamma (1: as it is),
/// Transparency 0 to 1.  How they act (Office's picture corrections; Visio 16 reads the cells but
/// its PNG and SVG exports leave all but Transparency out, so its own look is not measured):
/// each channel x (0 to 1) becomes ((x - 0.5) * k + 0.5 + (Brightness - 0.5)) ^ (1 / Gamma),
/// with k = 1 / (1 - c) for c = Contrast - 0.5 above 0 and 1 + 2c below it (0.5 halves the
/// contrast, 1 doubles it); the alpha times 1 - Transparency.  Blur, Sharpen and Denoise are
/// kept, not drawn
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Adjust {
    pub brightness: f64,
    pub contrast: f64,
    pub gamma: f64,
    pub transparency: f64,
}

impl Default for Adjust {
    fn default() -> Adjust {
        Adjust { brightness: 0.5, contrast: 0.5, gamma: 1.0, transparency: 0.0 }
    }
}

impl Adjust {
    /// the cells change nothing
    pub fn is_identity(&self) -> bool {
        *self == Adjust::default()
    }

    /// a key for caches (the four values' bits)
    pub fn key(&self) -> [u64; 4] {
        [self.brightness, self.contrast, self.gamma, self.transparency].map(f64::to_bits)
    }

    /// the 256 values a channel takes (0 to 255 -> 0 to 255)
    pub fn table(&self) -> [u8; 256] {
        let c = (self.contrast.clamp(0.0, 1.0)) - 0.5;
        let k = if c > 0.0 { 1.0 / (1.0 - c).max(1e-3) } else { 1.0 + 2.0 * c };
        let b = self.brightness.clamp(0.0, 1.0) - 0.5;
        let g = if self.gamma.is_finite() && self.gamma > 1e-3 { self.gamma } else { 1.0 };
        let mut t = [0u8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let x = i as f64 / 255.0;
            let mut y = ((x - 0.5) * k + 0.5 + b).clamp(0.0, 1.0);
            if g != 1.0 && y > 0.0 {
                y = crate::formula::math::pow(y, 1.0 / g);
            }
            *v = crate::formula::math::round(y.clamp(0.0, 1.0) * 255.0) as u8;
        }
        t
    }

    /// the alpha factor (1 - Transparency)
    pub fn alpha(&self) -> f64 {
        (1.0 - self.transparency).clamp(0.0, 1.0)
    }

    /// a straight (not premultiplied) ARGB pixel corrected; `t` = table()
    pub fn pixel(&self, t: &[u8; 256], px: u32) -> u32 {
        let a = crate::formula::math::round((px >> 24) as f64 * self.alpha()) as u32;
        let (r, g, b) = (t[((px >> 16) & 255) as usize] as u32, t[((px >> 8) & 255) as usize] as u32, t[(px & 255) as usize] as u32);
        a << 24 | r << 16 | g << 8 | b
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImageSource {
    /// a part of the package: Document::parts, by name
    Part(Sym),
    /// base64 as the file wrote it
    Inline(Box<str>),
}

/// the display list of a page
pub fn build(doc: &Document, page: PageRef, measure: &mut dyn Measure, opts: &Options) -> Drawing {
    let mut b = Builder::new(doc, measure, *opts);
    b.drawing.page = Some(page);
    let (w, h, scale) = page_frame(doc, page);
    b.drawing.width = w;
    b.drawing.height = h;
    b.drawing.scale = scale;
    b.drawing.color = 0xFFFFFF;
    // background pages first, the farthest one first
    for &p in chain_of(doc, page, opts).iter().rev() {
        b.page(p);
    }
    let mut d = core::mem::take(&mut b.drawing);
    d.items = core::mem::take(&mut b.items);
    d.fonts = core::mem::take(&mut b.fonts);
    d.tops = core::mem::take(&mut b.tops);
    d.notes = merge_notes(&d.tops);
    d.themes = core::mem::take(&mut b.themes);
    let bounds = d.bounds().map_or([0.0, 0.0, d.width, d.height], |bb| union(bb, [0.0, 0.0, d.width, d.height]));
    d.grid = Grid::build(&d.items, bounds);
    d
}

/// the page and its background pages (with opts.background), the page first
fn chain_of(doc: &Document, page: PageRef, opts: &Options) -> Vec<PageRef> {
    let mut chain = alloc::vec![page];
    if opts.background {
        let mut cur = page;
        while let Some(bg) = doc.background_of(cur) {
            if chain.contains(&bg) || chain.len() > 64 {
                break;
            }
            chain.push(bg);
            cur = bg;
        }
    }
    chain
}

/// a page's width and height in paper inches and its scale (paper inches per drawing inch)
fn page_frame(doc: &Document, page: PageRef) -> (f64, f64, f64) {
    let ps = SheetRef::Page(page);
    let num = |c: Sym| doc.resolve(ps, &CellAddr::single(c)).num().filter(|v| v.is_finite());
    let scale = page_scale(doc, ps);
    (num(names::PAGE_WIDTH).unwrap_or(8.5) * scale, num(names::PAGE_HEIGHT).unwrap_or(11.0) * scale, scale)
}

fn page_scale(doc: &Document, ps: SheetRef) -> f64 {
    let num = |c: Sym| doc.resolve(ps, &CellAddr::single(c)).num().filter(|v| v.is_finite());
    let page = num(names::PAGE_SCALE).filter(|v| *v > 0.0 && v.is_finite());
    let drawing = num(names::DRAWING_SCALE).filter(|v| *v > 0.0 && v.is_finite());
    match (page, drawing) {
        (Some(p), Some(d)) if (p / d).is_finite() && p / d > 1e-9 => p / d,
        _ => 1.0,
    }
}

struct Layer {
    visible: bool,
    print: bool,
    color: Option<LayerColor>,
}

/// what a layer's colour makes of its shapes (see the file header), 0xAARRGGBB with the
/// layer's transparency
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
struct LayerColor {
    /// lines, text, the foreground of a fill pattern
    ink: u32,
    /// fills and text backgrounds: white, on a white layer black
    paper: u32,
}

impl LayerColor {
    fn new(rgb: u32, trans: f64) -> LayerColor {
        let rgb = rgb & 0xFF_FFFF;
        LayerColor { ink: with_alpha(rgb, trans), paper: with_alpha(if rgb == 0xFF_FFFF { 0 } else { 0xFF_FFFF }, trans) }
    }
}

pub(crate) struct Builder<'d, 'm> {
    doc: &'d Document,
    measure: &'m mut dyn Measure,
    opts: Options,
    drawing: Drawing,
    items: Vec<Item>,
    fonts: BTreeSet<String>,
    /// themes parsed once (index of doc.themes)
    themes: Vec<Option<ThemeInfo>>,
    /// the page's theme and variation
    theme: Option<ThemeInfo>,
    variation: usize,
    layers: Vec<(u32, Layer)>,
    /// paper inches per drawing inch of the page being built
    scale: f64,
    /// the top-level shape being built
    top: ShapeRef,
    /// (JD22) the page's default shadow
    shadow: PageShadow,
    /// groups that cast the shadow of all they draw, one within the other, among what was drawn
    /// last (see MAX_WHOLE)
    whole: u32,
    /// the top-level shapes built, and what the one being built noted
    tops: Vec<Top>,
    notes: Vec<(Note, u32)>,
    /// "Themed" values worked out by the formula engine
    themed: themed::Themed,
}

impl<'d, 'm> Builder<'d, 'm> {
    fn new(doc: &'d Document, measure: &'m mut dyn Measure, opts: Options) -> Builder<'d, 'm> {
        let themes = doc.themes.iter().map(|t| ThemeInfo::parse(&t.data)).collect();
        Builder::with_themes(doc, measure, opts, themes)
    }

    fn with_themes(doc: &'d Document, measure: &'m mut dyn Measure, opts: Options, themes: Vec<Option<ThemeInfo>>) -> Builder<'d, 'm> {
        Builder {
            doc,
            measure,
            opts,
            drawing: Drawing::default(),
            items: Vec::new(),
            fonts: BTreeSet::new(),
            themes,
            theme: None,
            variation: 0,
            layers: Vec::new(),
            scale: 1.0,
            top: ShapeRef { owner: Owner::Page(PageRef(0)), slot: 0 },
            shadow: PageShadow::default(),
            whole: 0,
            tops: Vec::new(),
            notes: Vec::new(),
            themed: themed::Themed::default(),
        }
    }

    fn note(&mut self, n: Note) {
        match self.notes.iter_mut().find(|(k, _)| *k == n) {
            Some((_, c)) => *c += 1,
            None => self.notes.push((n, 1)),
        }
    }

    // ---- cells

    fn sym(&self, name: &str) -> Option<Sym> {
        self.doc.sym(name)
    }

    fn num_sym(&self, sheet: SheetRef, c: Sym) -> Option<f64> {
        self.num_at(sheet, &CellAddr::single(c))
    }

    /// a number; a "Themed" value is worked out by the engine
    fn num_at(&self, sheet: SheetRef, a: &CellAddr) -> Option<f64> {
        match self.doc.resolve(sheet, a).value() {
            Value::Num(x) => Some(x).filter(|v| v.is_finite()),
            Value::Text(s) if themed::is_themed(self.doc.str(s)) => self.themed.num(self.doc, sheet, a),
            _ => None,
        }
    }

    fn num(&self, sheet: SheetRef, name: &str) -> Option<f64> {
        self.num_sym(sheet, self.sym(name)?)
    }

    fn val(&self, sheet: SheetRef, name: &str) -> Value {
        match self.sym(name) {
            Some(c) => self.doc.resolve(sheet, &CellAddr::single(c)).value(),
            None => Value::Absent,
        }
    }

    fn row_val(&self, sheet: SheetRef, sec: SecKey, key: RowKey, name: &str) -> Value {
        match self.sym(name) {
            Some(c) => self.doc.resolve(sheet, &CellAddr::row(sec, key, c)).value(),
            None => Value::Absent,
        }
    }

    fn row_num(&self, sheet: SheetRef, sec: SecKey, key: RowKey, name: &str) -> Option<f64> {
        self.num_at(sheet, &CellAddr::row(sec, key, self.sym(name)?))
    }

    fn text_cell(&self, sheet: SheetRef, sec: SecKey, key: RowKey, name: &str) -> Option<String> {
        match self.row_val(sheet, sec, key, name) {
            Value::Text(s) => Some(String::from(self.doc.str(s))),
            _ => None,
        }
    }

    /// whether a single cell's value is "Themed"
    fn themed(&self, sheet: SheetRef, name: &str) -> bool {
        matches!(self.val(sheet, name), Value::Text(s) if themed::is_themed(self.doc.str(s)))
    }

    /// the engine's value of a "Themed" cell (single, or of a row)
    fn themed_value(&self, sheet: SheetRef, row: Option<(SecKey, RowKey)>, name: &str) -> Option<themed::Tv> {
        let c = self.sym(name)?;
        let a = match row {
            Some((sec, key)) => CellAddr::row(sec, key, c),
            None => CellAddr::single(c),
        };
        self.themed.get(self.doc, sheet, &a)
    }

    /// a colour index: the document's Colors table, else Visio's 24 colours
    fn palette(&self, i: u32) -> u32 {
        let doc = self.doc;
        doc.colors.iter().find(|c| c.ix == i).and_then(|c| parse_color(doc.str(c.rgb))).unwrap_or_else(|| style::PALETTE.get(i as usize).copied().unwrap_or(0))
    }

    /// a colour cell (single, or of a row): "#RRGGBB", an index, "Themed" (the QuickStyle
    /// colour `quick` names, else `quick_default`), else `fallback`; 0xRRGGBB
    fn color_cell(&self, sheet: SheetRef, row: Option<(SecKey, RowKey)>, name: &str, quick_default: u32, fallback: u32) -> u32 {
        let v = match row {
            Some((sec, key)) => self.row_val(sheet, sec, key, name),
            None => self.val(sheet, name),
        };
        match v {
            Value::Num(n) if n >= 0.0 => self.palette(n as u32),
            Value::Text(s) => {
                let t = self.doc.str(s);
                if t.eq_ignore_ascii_case("Themed") {
                    match self.themed_value(sheet, row, name) {
                        Some(themed::Tv::Rgb(c)) => return c,
                        Some(themed::Tv::Index(i)) => return self.palette(i),
                        _ => {}
                    }
                    let q = match name {
                        "LineColor" => "QuickStyleLineColor",
                        "FillForegnd" | "FillBkgnd" => "QuickStyleFillColor",
                        "ShdwForegnd" => "QuickStyleShadowColor",
                        _ => "QuickStyleFontColor",
                    };
                    self.theme_color(sheet, q, quick_default)
                } else {
                    parse_color(t).unwrap_or(fallback)
                }
            }
            _ => fallback,
        }
    }

    fn theme_color(&self, sheet: SheetRef, quick: &str, default: u32) -> u32 {
        let idx = self.num(sheet, quick).map_or(default, |v| v as u32);
        let var = self.num(sheet, "VariationColorIndex").filter(|v| *v < 4.0).map_or(self.variation, |v| v as usize);
        match &self.theme {
            Some(t) => t.quick_color(idx, var).unwrap_or_else(|| t.color(4)),
            None => no_theme_color(idx),
        }
    }

    // ---- pages and shapes

    fn page(&mut self, page: PageRef) {
        self.context(page);
        let m = Xform::scale(self.scale, self.scale);
        let tops: Vec<ShapeRef> = self.doc.top_shapes(Owner::Page(page)).collect();
        for r in tops {
            self.top_shape(r, &m);
        }
    }

    /// a top-level shape with everything below it (m: the page's drawing -> paper inches)
    fn top_shape(&mut self, r: ShapeRef, m: &Xform) {
        self.top = r;
        let start = self.items.len() as u32;
        self.shape(r, m, 0);
        let notes = core::mem::take(&mut self.notes);
        self.tops.push(Top { shape: r, start, notes });
    }

    /// what the shapes of a page draw with: its scale, theme, variation, shadow offset, layers
    fn context(&mut self, page: PageRef) {
        let doc = self.doc;
        let ps = SheetRef::Page(page);
        self.scale = page_scale(doc, ps);
        // the theme: by relationship, else the schemeEnum of ThemeIndex (colours of
        // ColorSchemeIndex, fonts of FontSchemeIndex)
        self.theme = self.page_theme(page);
        self.variation = self.num(ps, "VariationColorIndex").filter(|v| (0.0..4.0).contains(v)).map_or(0, |v| v as usize);
        // (JD22) the page's default shadow (Page Properties; VSDX names ShdwType,
        // ShdwObliqueAngle and ShdwScaleFactor without Visio's "Page" prefix)
        let d = PageShadow::default();
        self.shadow = PageShadow {
            offset: [self.num(ps, "ShdwOffsetX").unwrap_or(d.offset[0]), self.num(ps, "ShdwOffsetY").unwrap_or(d.offset[1])],
            kind: self.num(ps, "ShdwType").map_or(1, |v| v as u32),
            scale: self.num(ps, "ShdwScaleFactor").unwrap_or(1.0),
            angle: self.num(ps, "ShdwObliqueAngle").unwrap_or(0.0),
        };
        self.layers = doc
            .layers(page)
            .into_iter()
            .filter_map(|l| {
                let RowKey::Index(ix) = l.key() else { return None };
                let visible = l.num("Visible").is_none_or(|v| v != 0.0);
                let print = l.num("Print").is_none_or(|v| v != 0.0);
                let color = match l.get("Color").value() {
                    Value::Num(n) if n >= 0.0 && n != 255.0 => Some(self.palette(n as u32)),
                    Value::Text(s) => parse_color(doc.str(s)),
                    _ => None,
                }
                .map(|c| LayerColor::new(c, l.num("ColorTrans").unwrap_or(0.0)));
                Some((ix, Layer { visible, print, color }))
            })
            .collect();
    }

    fn page_theme(&self, page: PageRef) -> Option<ThemeInfo> {
        let doc = self.doc;
        if let Some(t) = doc.page(page).and_then(|p| p.theme).and_then(|i| self.themes.get(i as usize).cloned().flatten()) {
            return Some(t);
        }
        let ps = SheetRef::Page(page);
        let idx = self.num(ps, "ThemeIndex").map(|v| v as u32)?;
        let find = |id: u32, slot: usize| {
            self.themes.iter().flatten().find(|t| t.scheme_ids[slot] == Some(id)).or_else(|| self.themes.iter().flatten().find(|t| t.has_scheme(id)))
        };
        let mut t = find(idx, 3)?.clone();
        if let Some(c) = self.num(ps, "ColorSchemeIndex").and_then(|v| find(v as u32, 0)) {
            t.colors = c.colors;
            t.variations = c.variations.clone();
            t.background = c.background.or(t.background);
        }
        if let Some(f) = self.num(ps, "FontSchemeIndex").and_then(|v| find(v as u32, 1)) {
            t.major_font = f.major_font.clone();
            t.minor_font = f.minor_font.clone();
        }
        Some(t)
    }

    /// whether a shape is shown by its layers, and the colour its layers give it; printing
    /// (Options::print), shapes with NonPrinting and shapes only on layers that do not print
    /// are left out (a shape on several layers prints when one of them prints, as it shows
    /// when one of them is visible)
    fn layer_state(&self, r: ShapeRef) -> (bool, Option<LayerColor>) {
        if self.opts.print && self.num(SheetRef::Shape(r), "NonPrinting").is_some_and(|v| v != 0.0) {
            return (false, None);
        }
        let members = self.doc.layer_members(r);
        if members.is_empty() || self.layers.is_empty() {
            return (true, None);
        }
        let mut visible = false;
        let mut printed = false;
        let mut known = false;
        // the one colour of all its layers (None inside: no colour, or different ones)
        let mut color: Option<Option<LayerColor>> = None;
        for m in members {
            match self.layers.iter().find(|(ix, _)| *ix == m) {
                Some((_, l)) => {
                    known = true;
                    visible |= l.visible;
                    printed |= l.print;
                    color = Some(match color {
                        None => l.color,
                        Some(c) => c.filter(|c| l.color.is_some_and(|o| o.ink & 0xFF_FFFF == c.ink & 0xFF_FFFF)),
                    });
                }
                None => {
                    visible = true;
                    printed = true;
                }
            }
        }
        let color = color.flatten();
        if self.opts.print && known && !printed {
            return (false, color);
        }
        (visible || !known || self.opts.hidden_layers, color)
    }

    fn shape(&mut self, r: ShapeRef, parent: &Xform, depth: u32) {
        let doc = self.doc;
        let Some(s) = doc.shape(r) else { return };
        let header = s.header();
        if header.del || depth > 256 {
            return;
        }
        match header.kind {
            ShapeKind::Unspecified => return,
            ShapeKind::Guide => {
                self.note(Note::Guide);
                return;
            }
            _ => {}
        }
        let sheet = SheetRef::Shape(r);
        let m = doc.local_xform(sheet).then(parent);
        let (visible, layer_color) = self.layer_state(r);
        let children: Vec<ShapeRef> = s.children().collect();
        if header.kind == ShapeKind::Group || !children.is_empty() {
            let mode = self.num(sheet, "DisplayMode").unwrap_or(2.0) as u32;
            let at = self.items.len();
            let casts = self.casts(sheet, depth > 0);
            let alone = casts == Some(false);
            let before = core::mem::take(&mut self.whole);
            if visible && mode == 1 {
                self.own(r, &m, layer_color, alone);
            }
            for c in children {
                self.shape(c, &m, depth + 1);
            }
            if visible && mode > 1 {
                self.own(r, &m, layer_color, alone);
            }
            if visible && casts == Some(true) {
                self.shadow_of(r, sheet, &m, at, self.items.len());
                self.whole += 1;
            }
            self.whole = self.whole.max(before);
        } else if visible {
            let casts = self.casts(sheet, depth > 0).is_some();
            self.own(r, &m, layer_color, casts);
        }
    }

    /// a shape's own drawing: shadow (when it `casts` one), fill, picture, lines, line ends, text
    fn own(&mut self, r: ShapeRef, m: &Xform, layer_color: Option<LayerColor>, casts: bool) {
        let doc = self.doc;
        let sheet = SheetRef::Shape(r);
        let w = self.num_sym(sheet, names::WIDTH).unwrap_or(0.0);
        let h = self.num_sym(sheet, names::HEIGHT).unwrap_or(0.0);
        let at = self.items.len();
        let Outline { fill, line, ends } = self.outlines(sheet, w, h);
        let fill = fill.map(m);
        let line = line.map(m);
        if self.effects(sheet) {
            self.note(Note::Effects);
        }
        if !fill.is_empty() {
            self.fill(r, sheet, &fill, m, w, h, layer_color);
        }
        if doc.shape(r).is_some_and(|s| s.header().kind == ShapeKind::Foreign) {
            self.picture(r, sheet, m, w, h);
        }
        if !line.is_empty() {
            self.lines(r, sheet, line, &ends, layer_color);
        }
        let drawn = self.items.len();
        self.text(r, m, w, h, layer_color);
        if casts {
            // (shadow.rs) the text casts only where the shape has a geometry without a fill pattern
            let text = self.num(sheet, "FillPattern") == Some(0.0) && !doc.geometry_paths(sheet, w, h).is_empty();
            let end = if text { self.items.len() } else { drawn };
            self.shadow_of(r, sheet, m, at, end);
        }
    }

    /// a shape's geometry in its local coordinates, sections with NoShow left out, Rounding applied
    fn outlines(&self, sheet: SheetRef, w: f64, h: f64) -> Outline {
        let sections = self.doc.geometry_paths(sheet, w, h);
        let mut o = Outline::default();
        for g in sections.iter().filter(|g| !g.no_show) {
            if !g.no_fill {
                // (two points span no area)
                o.fill.subs.extend(g.path.subs.iter().filter(|s| s.segs.len() > 1 || matches!(s.segs[..], [Seg::Cubic(..)])).cloned());
            }
            if !g.no_line {
                let n = o.line.subs.len();
                o.line.subs.extend(g.path.subs.iter().filter(|s| !s.segs.is_empty()).cloned());
                if g.no_fill && o.line.subs.len() > n {
                    o.ends.push((n, o.line.subs.len() - 1));
                }
            }
        }
        let rounding = self.num_sym(sheet, names::ROUNDING).unwrap_or(0.0);
        if rounding > 0.0 {
            o.fill = round_corners(&o.fill, rounding);
            o.line = round_corners(&o.line, rounding);
        }
        for s in o.fill.subs.iter_mut().filter(|s| !s.closed) {
            s.segs.push(Seg::Line(s.start));
            s.closed = true;
        }
        o
    }

    fn effects(&self, sheet: SheetRef) -> bool {
        ["BevelTopType", "GlowSize", "ReflectionSize", "SoftEdgesSize", "SketchEnabled"].iter().any(|c| self.num(sheet, c).is_some_and(|v| v > 0.0))
    }

    /// whether a shape (a member of a group?) casts a shadow, and as a group (Some(true)) that
    /// of all it draws: ShdwPattern, ShapeShdwShow (shadow.rs)
    fn casts(&self, sheet: SheetRef, member: bool) -> Option<bool> {
        if self.num(sheet, "ShdwPattern").unwrap_or(0.0) <= 0.0 {
            return None;
        }
        let show = self.num(sheet, "ShapeShdwShow").unwrap_or(0.0);
        (!member || show != 1.0).then_some(show >= 1.0)
    }

    /// (JD22) where the shadow of a shape that casts one lies, as its cells say (shadow.rs);
    /// None: nowhere
    fn shadow_spec(&self, sheet: SheetRef) -> Option<Shadow> {
        let own = self.num(sheet, "ShapeShdwType").unwrap_or(0.0) as u32;
        let page = self.shadow;
        let s = if own == 0 {
            Shadow { kind: if (1..=3).contains(&page.kind) { page.kind } else { 1 }, offset: page.offset, scale: page.scale, angle: page.angle, blur: 0.0 }
        } else {
            Shadow {
                kind: if own > 3 { 1 } else { own },
                offset: [self.num(sheet, "ShapeShdwOffsetX").unwrap_or(0.0), self.num(sheet, "ShapeShdwOffsetY").unwrap_or(0.0)],
                scale: self.num(sheet, "ShapeShdwScaleFactor").unwrap_or(1.0),
                angle: self.num(sheet, "ShapeShdwObliqueAngle").unwrap_or(0.0),
                blur: self.num(sheet, "ShapeShdwBlur").filter(|v| *v > 0.0).unwrap_or(0.0),
            }
        };
        // a magnification of 0 (what a design without a shadow gives) or below: no shadow
        (s.scale > 0.0).then_some(s)
    }

    /// the shadow of the items from `at` to `end` (what the shape drew), put before them
    /// (m: local -> paper)
    fn shadow_of(&mut self, r: ShapeRef, sheet: SheetRef, m: &Xform, at: usize, end: usize) {
        if at >= end {
            return;
        }
        let Some(spec) = self.shadow_spec(sheet) else { return };
        let color = self.color_cell(sheet, None, "ShdwForegnd", 0, 0x000000);
        let color = with_alpha(color, self.num(sheet, "ShdwForegndTrans").unwrap_or(0.0));
        if color >> 24 == 0 {
            return;
        }
        // the shape's pin on the paper, the box of what casts the shadow
        let w = self.num_sym(sheet, names::WIDTH).unwrap_or(0.0);
        let h = self.num_sym(sheet, names::HEIGHT).unwrap_or(0.0);
        let pin = m.apply([self.num(sheet, "LocPinX").unwrap_or(w * 0.5), self.num(sheet, "LocPinY").unwrap_or(h * 0.5)]);
        if spec.kind == 3 {
            // (shadow.rs) inside the shape, over all of it
            let parts = shadow::cast(&self.items[at..end], color & 0xFF_FFFF, &Xform::translate(0.0, 0.0), true);
            let Some(bbox) = parts.iter().map(|p| p.1).reduce(union) else { return };
            let kind = ItemKind::Soft(Box::new(SoftItem { parts: parts.into_iter().map(|p| p.0).collect(), color, blur: spec.blur, inner: Some(spec.offset) }));
            let top = self.top;
            self.items.push(Item { shape: r, top, bbox, role: Role::Shadow, kind });
            return;
        }
        let Some(hull) = shadow::extent(&self.items[at..end], self.num_sym(sheet, names::BOTTOM_MARGIN).unwrap_or(0.0)) else { return };
        let deep = self.whole >= MAX_WHOLE;
        let mut parts = shadow::cast(&self.items[at..end], color & 0xFF_FFFF, &spec.place(pin, hull), !deep);
        let Some(bb) = parts.iter().map(|p| p.1).reduce(union) else { return };
        let a = color >> 24;
        let top = self.top;
        // one coverage: a blur, a transparent shadow (the parts' overlaps do not darken it), a
        // picture (its alpha casts)
        let one = spec.blur > 0.0 || (a < 255 && parts.len() > 1) || parts.iter().any(|p| matches!(p.0, ItemKind::Image(_)));
        if one {
            let g = spec.reach();
            let bbox = [bb[0] - g, bb[1] - g, bb[2] + g, bb[3] + g];
            let kind = ItemKind::Soft(Box::new(SoftItem { parts: parts.into_iter().map(|p| p.0).collect(), color, blur: spec.blur, inner: None }));
            self.items.insert(at, Item { shape: r, top, bbox, role: Role::Shadow, kind });
            return;
        }
        for p in parts.iter_mut() {
            shadow::fade(&mut p.0, a);
        }
        self.items.splice(at..at, parts.into_iter().map(|(kind, bbox)| Item { shape: r, top, bbox, role: Role::Shadow, kind }));
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(&mut self, r: ShapeRef, sheet: SheetRef, fill: &Path, m: &Xform, w: f64, h: f64, layer_color: Option<LayerColor>) {
        let pattern = self.num(sheet, "FillPattern").unwrap_or(1.0) as u32;
        let gradient = self.num(sheet, "FillGradientEnabled").is_some_and(|v| v != 0.0) && pattern != 0;
        let (fg, bg) = match layer_color {
            // (see the file header) a plain fill or a gradient: the opposite colour; a pattern:
            // the layer's colour on it
            Some(c) if gradient || matches!(style::fill_pattern(pattern), style::FillKind::Solid) => {
                if c.paper >> 24 != 0 {
                    self.push_fill(r, Role::Shape, fill.clone(), Paint::Solid(c.paper));
                }
                return;
            }
            Some(c) => (c.ink, c.paper),
            None => {
                let fg = self.color_cell(sheet, None, "FillForegnd", 100, 0xFFFFFF);
                let bg = self.color_cell(sheet, None, "FillBkgnd", 100, 0xFFFFFF);
                (with_alpha(fg, self.num(sheet, "FillForegndTrans").unwrap_or(0.0)), with_alpha(bg, self.num(sheet, "FillBkgndTrans").unwrap_or(0.0)))
            }
        };
        // the shape's box on the paper, for gradients
        let local_box = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        if gradient {
            if let Some(g) = self.gradient(sheet, m, &local_box, fill) {
                self.push_fill(r, Role::Shape, fill.clone(), Paint::Gradient(Box::new(g)));
                return;
            }
        }
        match style::fill_pattern(pattern) {
            style::FillKind::None => {}
            style::FillKind::Solid => {
                if fg >> 24 != 0 {
                    self.push_fill(r, Role::Shape, fill.clone(), Paint::Solid(fg));
                }
            }
            style::FillKind::Tint(k) => {
                let c = blend(bg, fg, k);
                if c >> 24 != 0 {
                    self.push_fill(r, Role::Shape, fill.clone(), Paint::Solid(c));
                }
            }
            style::FillKind::Hatch(fams) => {
                let lines = fams.iter().map(|&(deg, sp)| (deg * core::f64::consts::PI / 180.0, sp)).collect();
                if bg >> 24 != 0 && fg >> 24 != 255 {
                    self.push_fill(r, Role::Shape, fill.clone(), Paint::Pattern { fore: fg, back: bg, lines });
                    return;
                }
                if bg >> 24 != 0 {
                    self.push_fill(r, Role::Shape, fill.clone(), Paint::Solid(bg));
                }
                self.push_fill(r, Role::Shape, fill.clone(), Paint::Hatch { color: fg, lines });
            }
            style::FillKind::Legacy(l) => {
                let bb = bbox_of(&local_box.map(|p| m.apply(p)));
                let g = match l {
                    style::Legacy::Linear(deg, mirrored) => {
                        let (s, c) = crate::geometry::sincos(deg * core::f64::consts::PI / 180.0);
                        let (from, to) = axis_through(bb, [c, s]);
                        let stops = if mirrored { alloc::vec![(0.0, bg), (0.5, fg), (1.0, bg)] } else { alloc::vec![(0.0, fg), (1.0, bg)] };
                        Gradient { radial: false, from, to, stops }
                    }
                    style::Legacy::Radial(fx, fy) => {
                        let c = [bb[0] + (bb[2] - bb[0]) * fx, bb[1] + (bb[3] - bb[1]) * fy];
                        let r = [[bb[0], bb[1]], [bb[2], bb[1]], [bb[2], bb[3]], [bb[0], bb[3]]].iter().map(|p| dist(*p, c)).fold(0.0, f64::max);
                        Gradient { radial: true, from: c, to: [c[0] + r, c[1]], stops: alloc::vec![(0.0, fg), (1.0, bg)] }
                    }
                };
                self.push_fill(r, Role::Shape, fill.clone(), Paint::Gradient(Box::new(g)));
            }
        }
    }

    /// the FillGradient section's stops along FillGradientDir / FillGradientAngle
    fn gradient(&self, sheet: SheetRef, m: &Xform, local_box: &[[f64; 2]; 4], fill: &Path) -> Option<Gradient> {
        let sec = SecKey::one(self.sym("FillGradient")?);
        let mut stops = Vec::new();
        for row in self.doc.rows(sheet, sec) {
            let pos = self.row_num(sheet, sec, row.key, "GradientStopPosition").unwrap_or(0.0).clamp(0.0, 1.0);
            let c = self.color_cell(sheet, Some((sec, row.key)), "GradientStopColor", 100, 0xFFFFFF);
            let trans = self.row_num(sheet, sec, row.key, "GradientStopColorTrans").unwrap_or(0.0);
            stops.push((pos, with_alpha(c, trans)));
        }
        if stops.is_empty() {
            return None;
        }
        stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
        let dir = self.num(sheet, "FillGradientDir").unwrap_or(0.0) as u32;
        let angle = self.num(sheet, "FillGradientAngle").unwrap_or(core::f64::consts::FRAC_PI_2);
        let rotate = self.num(sheet, "RotateGradientWithShape").is_none_or(|v| v != 0.0);
        // the box the gradient spans: the shape's, turned with it or upright on the page
        let pts = local_box.map(|p| m.apply(p));
        let bb = if rotate { bbox_of(&pts) } else { fill.hull().unwrap_or(bbox_of(&pts)) };
        if dir == 0 {
            // DrawingML: the angle turns clockwise from left -> right on the screen (y down)
            let (s, c) = crate::geometry::sincos(angle);
            let mut d = [c, -s];
            if rotate {
                d = m.apply_vec(d);
                let l = dist(d, [0.0, 0.0]);
                if l > 0.0 {
                    d = [d[0] / l, d[1] / l];
                }
            }
            let (from, to) = axis_through(bbox_of(&pts), d);
            Some(Gradient { radial: false, from, to, stops })
        } else {
            // radial (and the rectangular and path kinds, drawn radial) from the centre or a corner
            let f = match dir {
                2 => [0.0, 1.0],
                3 => [1.0, 1.0],
                4 => [0.0, 0.0],
                5 => [1.0, 0.0],
                _ => [0.5, 0.5],
            };
            let c = [bb[0] + (bb[2] - bb[0]) * f[0], bb[1] + (bb[3] - bb[1]) * f[1]];
            let r = pts.iter().map(|p| dist(*p, c)).fold(0.0, f64::max);
            Some(Gradient { radial: true, from: c, to: [c[0] + r, c[1]], stops })
        }
    }

    /// a Foreign shape's picture in its box (ImgOffsetX/Y, ImgWidth/Height), cut at the shape's box
    fn picture(&mut self, r: ShapeRef, sheet: SheetRef, m: &Xform, w: f64, h: f64) {
        let doc = self.doc;
        // the picture data: the shape's own, else its master shape's
        let mut cur = Some(r);
        let mut fd = None;
        let mut depth = 0;
        while let (Some(c), true) = (cur, depth < 64) {
            if let Some(f) = doc.tree(c.owner).and_then(|t| t.get(c.slot)).and_then(|d| d.foreign.as_deref()) {
                fd = Some(f);
                break;
            }
            cur = doc.master_shape_of(c);
            depth += 1;
        }
        let Some(fd) = fd else {
            self.note(Note::NoPicture);
            return;
        };
        let source = match &fd.payload {
            ForeignPayload::Part(p) => ImageSource::Part(*p),
            ForeignPayload::Inline(b) => ImageSource::Inline(b.clone()),
            ForeignPayload::None => {
                self.note(Note::NoPicture);
                return;
            }
        };
        let attr = |name: &str| fd.attrs.iter().find(|(k, _)| doc.str(*k) == name).map(|(_, v)| doc.str(*v).to_ascii_lowercase());
        let format = match (attr("CompressionType"), attr("ForeignType")) {
            (Some(c), _) if !c.is_empty() && c != "none" => c,
            (_, Some(t)) if t == "enhmetafile" => String::from("emf"),
            (_, Some(t)) if t == "metafile" => String::from("wmf"),
            (_, Some(t)) if t == "bitmap" => String::from("bmp"),
            _ => String::new(),
        };
        if matches!(format.as_str(), "emf" | "wmf") || attr("ForeignType").is_some_and(|t| t == "object") {
            self.note(Note::Metafile);
        }
        let ox = self.num(sheet, "ImgOffsetX").unwrap_or(0.0);
        let oy = self.num(sheet, "ImgOffsetY").unwrap_or(0.0);
        let iw = self.num(sheet, "ImgWidth").filter(|v| *v > 0.0).unwrap_or(w);
        let ih = self.num(sheet, "ImgHeight").filter(|v| *v > 0.0).unwrap_or(h);
        let xform = Xform::scale(iw, ih).then(&Xform::translate(ox, oy)).then(m);
        // (JD52, RK-02) the picture cells
        let d = Adjust::default();
        let adjust = Adjust {
            brightness: self.num(sheet, "Brightness").unwrap_or(d.brightness),
            contrast: self.num(sheet, "Contrast").unwrap_or(d.contrast),
            gamma: self.num(sheet, "Gamma").unwrap_or(d.gamma),
            transparency: self.num(sheet, "Transparency").unwrap_or(d.transparency),
        };
        let clip = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|p| m.apply(p));
        let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].map(|p| xform.apply(p));
        let bb = intersect(bbox_of(&corners), bbox_of(&clip));
        self.items.push(Item { shape: r, top: self.top, bbox: bb, role: Role::Shape, kind: ItemKind::Image(Box::new(ImageItem { xform, clip, source, format, adjust })) });
    }

    /// LinePattern, LineWeight, LineColor (+Trans), LineCap; None: no line
    fn line_style(&mut self, sheet: SheetRef, layer_color: Option<LayerColor>) -> Option<Stroke> {
        let pattern = self.num(sheet, "LinePattern").unwrap_or(1.0) as u32;
        if pattern == 0 {
            return None;
        }
        let weight = match self.num_sym(sheet, names::LINE_WEIGHT) {
            Some(w) => w.max(0.0),
            None if self.themed(sheet, "LineWeight") => {
                let k = self.num(sheet, "QuickStyleLineMatrix").map_or(1, |v| v as usize).max(1);
                self.theme.as_ref().and_then(|t| t.line_widths.get(k - 1).copied()).unwrap_or(0.75 / 72.0)
            }
            None => 0.75 / 72.0,
        };
        let color = match layer_color {
            Some(c) => c.ink,
            None => with_alpha(self.color_cell(sheet, None, "LineColor", 100, 0x000000), self.num(sheet, "LineColorTrans").unwrap_or(0.0)),
        };
        let cap = match self.num(sheet, "LineCap").unwrap_or(0.0) as u32 {
            1 => Cap::Butt,
            2 => Cap::Square,
            _ => Cap::Round,
        };
        let join = if cap == Cap::Round { Join::Round } else { Join::Miter };
        let dash = match style::dash(pattern) {
            Some(d) => {
                let unit = weight.max(1.0 / 72.0);
                d.iter().map(|v| v * unit).collect()
            }
            None => {
                // (JD38) a pattern master that USE() names is drawn (custom_pattern)
                if pattern > 23 && self.custom_pattern(sheet).is_none() {
                    self.note(Note::CustomLinePattern);
                }
                Vec::new()
            }
        };
        if self.num(sheet, "CompoundType").is_some_and(|v| v > 0.0) {
            self.note(Note::CompoundLine);
        }
        if self.num(sheet, "LineGradientEnabled").is_some_and(|v| v != 0.0) {
            self.note(Note::LineGradient);
        }
        Some(Stroke { color, width: weight, dash, cap, join })
    }

    /// the line with its ends: `at` the sub-paths that begin and end (Outline::ends)
    fn lines(&mut self, r: ShapeRef, sheet: SheetRef, mut line: Path, at: &[(usize, usize)], layer_color: Option<LayerColor>) {
        let Some(st) = self.line_style(sheet, layer_color) else { return };
        let mut ends: Vec<(style::Arrow, [f64; 2], [f64; 2])> = Vec::new();
        for (k, cell) in ["BeginArrow", "EndArrow"].into_iter().enumerate() {
            if at.is_empty() {
                break;
            }
            // (JD29) a line end from a master (USE("Composite"): UML's filled diamond)
            let a = self.custom_end(sheet, cell).or_else(|| {
                let n = self.num(sheet, cell).unwrap_or(0.0) as u32;
                let size = self.num(sheet, ["BeginArrowSize", "EndArrowSize"][k]).unwrap_or(2.0).clamp(0.0, 6.0) as u32;
                if n > 0 { style::arrow(n, size, st.width) } else { None }
            });
            let Some(a) = a else { continue };
            for &(first, last) in at {
                let i = if k == 0 { first } else { last };
                let Some(sub) = line.subs.get(i) else { continue };
                let sub = if k == 0 { sub.reversed() } else { sub.clone() };
                let Some((tip, dir, mut trimmed)) = end_of(&sub, a.setback) else { continue };
                if a.setback > 0.0 {
                    trimmed.closed = false;
                    line.subs[i] = if k == 0 { trimmed.reversed() } else { trimmed };
                }
                ends.push((a.clone(), tip, dir));
            }
        }
        match self.custom_pattern(sheet) {
            // (JD38) the line drawn by a pattern master (ISA signal lines)
            Some(p) => {
                if p.3 {
                    self.push_stroke(r, Role::Shape, line.clone(), st.clone());
                }
                self.tiles(r, &line, &(p.0, p.1, p.2), &st)
            }
            None => self.push_stroke(r, Role::Shape, line, st.clone()),
        }
        for (a, tip, dir) in ends {
            let at = Xform { a: dir[0], b: dir[1], c: -dir[1], d: dir[0], e: tip[0], f: tip[1] };
            if !a.fill.is_empty() {
                self.push_fill(r, Role::Arrow, a.fill.map(&at), Paint::Solid(st.color));
            }
            if !a.stroke.is_empty() {
                let s = Stroke { dash: Vec::new(), join: Join::Miter, ..st.clone() };
                self.push_stroke(r, Role::Arrow, a.stroke.map(&at), s);
            }
        }
    }

    /// (JD38) a line pattern drawn by a master: LinePattern naming it with USE("name") (Visio keeps
    /// the formula and writes the pattern's index as the value; the master's PatternFlags say a
    /// line pattern).  The master's geometry is one tile: x from 0 to its Width along the line, y
    /// across it with its LocPinY on the line -> (fill, lines, the tile's length, whether the line
    /// itself is drawn under the tiles) with the line on y = 0.  Measured in Visio 16: PatternFlags
    /// 81 (0x51) lays the tiles at the master's size, 113 (0x71, Visio's own PID patterns) also
    /// draws the line itself, without 0x40 (49) the tiles are squeezed onto the line
    fn custom_pattern(&self, sheet: SheetRef) -> Option<(Path, Path, f64, bool)> {
        let sym = self.sym("LinePattern")?;
        let r = self.doc.resolve(sheet, &CellAddr::single(sym));
        let name = match r.formula() {
            crate::cell::Formula::Expr(f) if self.doc.str(f).trim_start().get(..4).is_some_and(|h| h.eq_ignore_ascii_case("USE(")) => crate::structure::master_name(self.doc.str(f)),
            _ => return None,
        };
        let m = self.doc.master_by_name_u(&name)?;
        let master = self.doc.master(m)?;
        let flags = self.doc.sym("PatternFlags").and_then(|k| crate::page::attr(&master.header.attrs, k)).and_then(|v| self.doc.str(v).trim().parse::<u32>().ok()).unwrap_or(0);
        let slot = master.master_shape()?;
        let ms = SheetRef::Shape(ShapeRef { owner: crate::document::Owner::Master(m), slot });
        let w = self.num_sym(ms, names::WIDTH).filter(|v| *v > 1e-6)?;
        let h = self.num_sym(ms, names::HEIGHT).unwrap_or(0.0);
        let ly = self.num(ms, "LocPinY").unwrap_or(h * 0.5);
        let Outline { fill, line, .. } = self.outlines(ms, w, h);
        let at = Xform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: -ly };
        Some((fill.map(&at), line.map(&at), w, flags & 0x30 == 0x30))
    }

    /// (JD38) the tiles of a line pattern along `line`: on every straight piece of the way (curves
    /// cut into 16) as many whole tiles as fit best, stretched along the line to fill the piece, so
    /// a mark never hangs over a corner; lines and fills in the line's colour and weight
    fn tiles(&mut self, r: ShapeRef, line: &Path, p: &(Path, Path, f64), st: &Stroke) {
        let (fill, stroke, w) = p;
        let mut f_out = Path::default();
        let mut s_out = Path::default();
        for sub in &line.subs {
            let mut pts: Vec<[f64; 2]> = Vec::new();
            sub.flatten(16, &mut pts);
            for seg in pts.windows(2) {
                let (a, b) = (seg[0], seg[1]);
                let len = dist(a, b);
                if !(len > 1e-9) {
                    continue;
                }
                let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
                let n = ((len / w + 0.5) as usize).max(1);
                let step = len / n as f64;
                let k = step / w;
                for i in 0..n {
                    let o = [a[0] + u[0] * step * i as f64, a[1] + u[1] * step * i as f64];
                    let at = Xform { a: u[0] * k, b: u[1] * k, c: -u[1], d: u[0], e: o[0], f: o[1] };
                    f_out.subs.extend(fill.map(&at).subs);
                    s_out.subs.extend(stroke.map(&at).subs);
                }
            }
        }
        if !f_out.is_empty() {
            self.push_fill(r, Role::Shape, f_out, Paint::Solid(st.color));
        }
        if !s_out.is_empty() {
            self.push_stroke(r, Role::Shape, s_out, Stroke { dash: Vec::new(), ..st.clone() });
        }
    }

    /// (JD29) a line end drawn by a master: BeginArrow / EndArrow naming it with USE("name")
    /// (Visio keeps the formula and writes the pattern's index as the value, 254 and below).
    /// Visio draws the master's geometry unscaled (its Composite has PatternFlags 1026: a line
    /// end, no scaling), its LocPin on the end of the line and its x axis pointing out of the
    /// line, in the line's colour; the line keeps its length (JD29 Visio check).
    fn custom_end(&self, sheet: SheetRef, cell: &str) -> Option<style::Arrow> {
        let sym = self.sym(cell)?;
        let r = self.doc.resolve(sheet, &CellAddr::single(sym));
        let name = match (r.formula(), r.value()) {
            (crate::cell::Formula::Expr(f), _) if self.doc.str(f).trim_start().get(..4).is_some_and(|h| h.eq_ignore_ascii_case("USE(")) => crate::structure::master_name(self.doc.str(f)),
            _ => return None,
        };
        let m = self.doc.master_by_name_u(&name)?;
        let slot = self.doc.master(m)?.master_shape()?;
        let ms = SheetRef::Shape(ShapeRef { owner: crate::document::Owner::Master(m), slot });
        let w = self.num_sym(ms, names::WIDTH).unwrap_or(0.0);
        let h = self.num_sym(ms, names::HEIGHT).unwrap_or(0.0);
        let lx = self.num(ms, "LocPinX").unwrap_or(w * 0.5);
        let ly = self.num(ms, "LocPinY").unwrap_or(h * 0.5);
        let Outline { fill, line, .. } = self.outlines(ms, w, h);
        // the end's space: the tip at the origin, the line coming from -x
        let at = Xform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: -lx, f: -ly };
        Some(style::Arrow { fill: fill.map(&at), stroke: line.map(&at), setback: 0.0 })
    }

    pub(super) fn push_fill(&mut self, r: ShapeRef, role: Role, path: Path, paint: Paint) {
        let Some(bb) = path.hull() else { return };
        self.items.push(Item { shape: r, top: self.top, bbox: bb, role, kind: ItemKind::Fill { path, paint } });
    }

    pub(super) fn push_stroke(&mut self, r: ShapeRef, role: Role, path: Path, stroke: Stroke) {
        let Some(bb) = path.hull() else { return };
        let g = stroke.width.max(1.0 / 96.0) * if stroke.join == Join::Miter { 2.0 } else { 0.5 } + 1.0 / 96.0;
        let bb = [bb[0] - g, bb[1] - g, bb[2] + g, bb[3] + g];
        self.items.push(Item { shape: r, top: self.top, bbox: bb, role, kind: ItemKind::Stroke { path, stroke } });
    }
}

/// a shape's geometry: the area (closed sub-paths of the sections without NoFill), the line (the
/// sections without NoLine) and the sub-paths of `line` that carry the line ends, (beginning, end)
/// for each section with NoFill
#[derive(Default)]
struct Outline {
    fill: Path,
    line: Path,
    ends: Vec<(usize, usize)>,
}

/// the end of a sub-path for a line end: the tip, the direction it points to, and the sub-path
/// shortened by `setback`
fn end_of(sub: &Sub, setback: f64) -> Option<([f64; 2], [f64; 2], Sub)> {
    let last = *sub.segs.last()?;
    let prev = if sub.segs.len() >= 2 { sub.segs[sub.segs.len() - 2].end() } else { sub.start };
    let tip = last.end();
    let from = match last {
        Seg::Line(_) => prev,
        Seg::Cubic(a, b, p) => {
            if dist(b, p) > 1e-9 {
                b
            } else if dist(a, p) > 1e-9 {
                a
            } else {
                prev
            }
        }
    };
    let d = [tip[0] - from[0], tip[1] - from[1]];
    let l = dist(d, [0.0, 0.0]);
    if !(l > 0.0) {
        return None;
    }
    let dir = [d[0] / l, d[1] / l];
    let mut out = sub.clone();
    if setback > 0.0 {
        trim_end(&mut out, setback);
    }
    Some((tip, dir, out))
}

/// shorten a sub-path's end by `len` (along its last pieces)
fn trim_end(sub: &mut Sub, mut len: f64) {
    while len > 0.0 && !sub.segs.is_empty() {
        let n = sub.segs.len();
        let prev = if n >= 2 { sub.segs[n - 2].end() } else { sub.start };
        match sub.segs[n - 1] {
            Seg::Line(p) => {
                let l = dist(prev, p);
                if l > len {
                    let k = (l - len) / l;
                    sub.segs[n - 1] = Seg::Line([prev[0] + (p[0] - prev[0]) * k, prev[1] + (p[1] - prev[1]) * k]);
                    return;
                }
                if n == 1 {
                    // keep a stub so the line stays where it was
                    sub.segs[0] = Seg::Line(crate::geometry::lerp(prev, p, 0.001));
                    return;
                }
                len -= l;
                sub.segs.pop();
            }
            Seg::Cubic(a, b, p) => {
                // the parameter where the length from the end reaches len (sampled)
                let mut pts = [[0.0; 2]; 33];
                for (i, q) in pts.iter_mut().enumerate() {
                    *q = crate::geometry::cubic_at(prev, a, b, p, i as f64 / 32.0);
                }
                let mut acc = 0.0;
                let mut t = 0.0;
                for i in (0..32).rev() {
                    let d = dist(pts[i], pts[i + 1]);
                    if acc + d >= len {
                        t = (i as f64 + (1.0 - (len - acc) / d.max(1e-12))) / 32.0;
                        break;
                    }
                    acc += d;
                }
                if t <= 0.0 && n > 1 {
                    len -= acc;
                    sub.segs.pop();
                    continue;
                }
                // de Casteljau: the part from 0 to t
                let t = t.max(0.001);
                let ab = crate::geometry::lerp(prev, a, t);
                let bc = crate::geometry::lerp(a, b, t);
                let cd = crate::geometry::lerp(b, p, t);
                let abc = crate::geometry::lerp(ab, bc, t);
                let bcd = crate::geometry::lerp(bc, cd, t);
                let e = crate::geometry::lerp(abc, bcd, t);
                sub.segs[n - 1] = Seg::Cubic(ab, abc, e);
                return;
            }
        }
    }
}

/// the gradient axis of direction d (unit) across a box: from the box's lowest projection to
/// its highest
fn axis_through(bb: [f64; 4], d: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let c = [(bb[0] + bb[2]) * 0.5, (bb[1] + bb[3]) * 0.5];
    let half = ((bb[2] - bb[0]) * d[0].abs() + (bb[3] - bb[1]) * d[1].abs()) * 0.5;
    ([c[0] - d[0] * half, c[1] - d[1] * half], [c[0] + d[0] * half, c[1] + d[1] * half])
}

/// "#RRGGBB" (also "RGB(r,g,b)") -> 0xRRGGBB
pub fn parse_color(t: &str) -> Option<u32> {
    let t = t.trim();
    if let Some(h) = t.strip_prefix('#') {
        return (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten();
    }
    let inner = t.strip_prefix("RGB(").or_else(|| t.strip_prefix("rgb("))?.strip_suffix(')')?;
    let mut c = 0u32;
    let mut n = 0;
    for p in inner.split(',') {
        let v: f64 = p.trim().parse().ok()?;
        c = c << 8 | (v.clamp(0.0, 255.0) as u32);
        n += 1;
    }
    (n == 3).then_some(c)
}

/// 0xRRGGBB with a transparency 0 .. 1 -> 0xAARRGGBB
pub fn with_alpha(rgb: u32, trans: f64) -> u32 {
    let a = ((1.0 - trans.clamp(0.0, 1.0)) * 255.0 + 0.5) as u32;
    (a.min(255) << 24) | (rgb & 0xFF_FFFF)
}

/// two colours (0xAARRGGBB, straight) side by side: the share k of b, 1 - k of a, each weighed by
/// its alpha
pub fn blend(a: u32, b: u32, k: f64) -> u32 {
    let k = k.clamp(0.0, 1.0);
    if a >> 24 == b >> 24 {
        return mix(a, b, k);
    }
    let (wa, wb) = ((a >> 24) as f64 * (1.0 - k), (b >> 24) as f64 * k);
    let w = wa + wb;
    if w <= 0.0 {
        return 0;
    }
    let ch = |s: u32| ((((a >> s) & 255) as f64 * wa + ((b >> s) & 255) as f64 * wb) / w + 0.5) as u32;
    ((w + 0.5) as u32) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0)
}

fn mix(a: u32, b: u32, k: f64) -> u32 {
    let k = k.clamp(0.0, 1.0);
    let mut out = 0u32;
    for s in [24, 16, 8, 0] {
        let x = ((a >> s) & 255) as f64;
        let y = ((b >> s) & 255) as f64;
        out |= (((x + (y - x) * k) + 0.5) as u32).min(255) << s;
    }
    out
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    crate::geometry::sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]))
}

pub(crate) fn bbox_of(pts: &[[f64; 2]]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in pts {
        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
    b
}

pub(crate) fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

#[cfg(test)]
#[path = "jd22_tests.rs"]
mod jd22_tests;

#[cfg(test)]
#[path = "layer_tests.rs"]
mod layer_tests;

#[cfg(test)]
#[path = "shadow_tests.rs"]
mod shadow_tests;

#[cfg(test)]
#[path = "fill_tests.rs"]
mod fill_tests;

fn intersect(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]).max(a[0].max(b[0])), a[3].min(b[3]).max(a[1].max(b[1]))]
}
