// appear -- the appearance streams of form fields (ISO 32000-1, 12.5.5, 12.7.3.3): what the
// writer gives the fields it makes, what pdf::edit gives a field it fills in and what drawing
// shows for a field without one (NeedAppearances), laid out as Poppler and Acrobat do.
//
//   Frame        the widget: its size, /MK /R (turned 90, 180, 270), /MK /BG and /BC, /BS (or
//                /Border): width and style S solid, D dashed, B beveled, I inset, U underline
//   Da           what /DA says: the font's resource name, its size (0: automatic), the colour
//   Face         the font of the text: a font of the document (each character's code, the code's
//                length in bytes, as a composite font's CMap has it, and its width) or embedded
//                TrueType / OpenType fonts (FontData, the first and fallbacks, shaped with bidi;
//                two-byte glyph ids for Identity-H)
//   text_field   a text field or a combo box's choice: quadding (Q), multiline with word wrap,
//                comb (MaxLen cells), password (shown as *), automatic size
//   list_box     the options from /TI down, the chosen ones on Acrobat's highlight
//   check        a check box's or radio button's state: the mark /MK /CA names in ZapfDingbats
//                (check, dot, cross, diamond, square, star; default a check mark, a dot) drawn
//                as a path, so no viewer needs the font; the frame alone for Off
//
// A push button's caption is a centred text field.
// Each gives an Ap: the form's /BBox, its /Matrix for a turned widget and the content stream.
// The text sits in /Tx BMC .. EMC, clipped to the inside of the border (2 pt from its edge, as
// Poppler).  Automatic sizes: a single line fills the height (less the border) and shrinks to
// fit the width; multiline text takes the largest of 20 .. 1 pt whose lines fit (an indent of the
// value stays, the spaces where a line is broken go); a list 12 pt or less.  What is shown is
// bounded: 32 Ki characters, the lines that fit in the box, 256 options of a list.  A name in
// /DA has its #xx escapes resolved.

use crate::font::FontData;
use crate::obj::{self, num};
use alloc::string::String;
use alloc::vec::Vec;

/// the most characters an appearance shows
const MAX_SHOWN: usize = 32 * 1024;
/// the most options a list box shows (from /TI down)
pub(crate) const MAX_LIST_ROWS: usize = 256;

/// a colour of /MK or /DA: none, grey, RGB or CMYK
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Color(pub Vec<f64>);

impl Color {
    pub fn gray(g: f64) -> Color {
        Color(alloc::vec![g])
    }

    pub fn is_none(&self) -> bool {
        !matches!(self.0.len(), 1 | 3 | 4)
    }

    /// `g` / `rg` / `k` (upper case to stroke); false for none
    pub fn op(&self, o: &mut Vec<u8>, stroke: bool) -> bool {
        let ops: &[u8] = match (self.0.len(), stroke) {
            (1, false) => b"g",
            (1, true) => b"G",
            (3, false) => b"rg",
            (3, true) => b"RG",
            (4, false) => b"k",
            (4, true) => b"K",
            _ => return false,
        };
        for v in &self.0 {
            num(o, v.clamp(0.0, 1.0));
            o.push(b' ');
        }
        o.extend_from_slice(ops);
        o.push(b'\n');
        true
    }

    /// the colour darker by half (a beveled border's shadow)
    fn half(&self) -> Color {
        match self.0.len() {
            4 => Color(self.0.iter().map(|v| v + (1.0 - v) * 0.5).collect()),
            _ => Color(self.0.iter().map(|v| v * 0.5).collect()),
        }
    }
}

/// what /DA says
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Da {
    pub font: Vec<u8>,
    /// 0: automatic
    pub size: f64,
    pub color: Color,
}

impl Default for Da {
    fn default() -> Da {
        Da { font: b"Helv".to_vec(), size: 0.0, color: Color::gray(0.0) }
    }
}

/// /DA: the last Tf (its name and size) and the last g, rg or k
pub(crate) fn parse_da(b: &[u8]) -> Da {
    let mut da = Da { font: Vec::new(), size: 0.0, color: Color::gray(0.0) };
    let mut nums: Vec<f64> = Vec::new();
    let mut name: Option<Vec<u8>> = None;
    let b = &b[..b.len().min(4096)];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'%' {
            // a comment, to the end of the line
            while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                i += 1;
            }
        } else if c == b'/' {
            // a name, its #xx escapes resolved (7.3.5): /F#31 is /F1
            i += 1;
            let mut n = Vec::new();
            while i < b.len() && !b[i].is_ascii_whitespace() && !b"/[]()<>{}%".contains(&b[i]) {
                let hex = |c: u8| (c as char).to_digit(16);
                match (b[i], b.get(i + 1).and_then(|&c| hex(c)), b.get(i + 2).and_then(|&c| hex(c))) {
                    (b'#', Some(h), Some(l)) => {
                        n.push((h * 16 + l) as u8);
                        i += 3;
                    }
                    (c, _, _) => {
                        n.push(c);
                        i += 1;
                    }
                }
            }
            name = Some(n);
        } else if c == b'-' || c == b'+' || c == b'.' || c.is_ascii_digit() {
            let s = i;
            i += 1;
            while i < b.len() && (b[i] == b'.' || b[i].is_ascii_digit()) {
                i += 1;
            }
            if let Some(v) = core::str::from_utf8(&b[s..i]).ok().and_then(|t| t.parse::<f64>().ok()).filter(|v| v.is_finite()) {
                nums.push(v);
                if nums.len() > 8 {
                    nums.remove(0);
                }
            }
        } else if c.is_ascii_alphabetic() || c == b'\'' || c == b'"' || c == b'*' {
            let s = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == b'*') {
                i += 1;
            }
            let take = |nums: &[f64], k: usize| -> Option<Vec<f64>> { (nums.len() >= k).then(|| nums[nums.len() - k..].to_vec()) };
            match &b[s..i] {
                b"Tf" => {
                    if let (Some(n), Some(&sz)) = (name.take(), nums.last()) {
                        da.font = n;
                        da.size = if sz > 0.0 && sz < 10_000.0 { sz } else { 0.0 };
                    }
                }
                b"g" => da.color = Color(take(&nums, 1).unwrap_or_default()),
                b"rg" => da.color = Color(take(&nums, 3).unwrap_or_default()),
                b"k" => da.color = Color(take(&nums, 4).unwrap_or_default()),
                _ => {}
            }
            nums.clear();
        } else {
            i += 1;
        }
    }
    if da.color.is_none() {
        da.color = Color::gray(0.0);
    }
    da
}

/// the widget's box
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    /// the size of /Rect
    pub w: f64,
    pub h: f64,
    /// /MK /R: 0, 90, 180, 270
    pub rotate: u16,
    pub bg: Color,
    pub bc: Color,
    /// the border's width and style (S, D, B, I, U) and dash
    pub width: f64,
    pub style: u8,
    pub dash: Vec<f64>,
}

impl Frame {
    pub fn new(w: f64, h: f64) -> Frame {
        Frame { w, h, rotate: 0, bg: Color::default(), bc: Color::default(), width: 1.0, style: b'S', dash: Vec::new() }
    }

    /// the size of the turned box the content is drawn in
    fn size(&self) -> (f64, f64) {
        let (w, h) = (finite(self.w).abs(), finite(self.h).abs());
        if self.rotate % 180 == 90 { (h, w) } else { (w, h) }
    }

    /// the width the border takes (none without a colour)
    fn border(&self) -> f64 {
        if self.bc.is_none() { 0.0 } else { finite(self.width).clamp(0.0, 1000.0) }
    }

    /// what the text keeps from the edge: the border (twice for beveled and inset ones)
    fn inset(&self) -> f64 {
        let b = self.border();
        if matches!(self.style, b'B' | b'I') { 2.0 * b } else { b }
    }

    fn bbox_matrix(&self) -> ([f64; 4], Option<[f64; 6]>) {
        let (w, h) = self.size();
        let m = match self.rotate % 360 {
            90 => Some([0.0, 1.0, -1.0, 0.0, h, 0.0]),
            180 => Some([-1.0, 0.0, 0.0, -1.0, w, h]),
            270 => Some([0.0, -1.0, 1.0, 0.0, 0.0, w]),
            _ => None,
        };
        ([0.0, 0.0, w, h], m)
    }

    /// background and border into `o`; `round` for a radio button's circle
    fn draw(&self, o: &mut Vec<u8>, round: bool) {
        let (w, h) = self.size();
        if !self.bg.is_none() {
            self.bg.op(o, false);
            if round {
                circle(o, w / 2.0, h / 2.0, w.min(h) / 2.0);
                o.extend_from_slice(b"f\n");
            } else {
                rect(o, 0.0, 0.0, w, h, b"re f\n");
            }
        }
        let b = self.border();
        if b <= 0.0 {
            return;
        }
        if round {
            self.bc.op(o, true);
            num(o, b);
            o.extend_from_slice(b" w\n");
            circle(o, w / 2.0, h / 2.0, (w.min(h) - b) / 2.0);
            o.extend_from_slice(b"s\n");
            return;
        }
        match self.style {
            b'U' => {
                self.bc.op(o, true);
                num(o, b);
                o.extend_from_slice(b" w\n0 ");
                num(o, b / 2.0);
                o.extend_from_slice(b" m ");
                num(o, w);
                o.push(b' ');
                num(o, b / 2.0);
                o.extend_from_slice(b" l S\n");
            }
            _ => {
                if matches!(self.style, b'B' | b'I') {
                    // the inner bevel: light on the top and left, dark on the bottom and right
                    let (light, dark) = if self.style == b'B' {
                        (Color::gray(1.0), if self.bg.is_none() { Color::gray(0.5) } else { self.bg.half() })
                    } else {
                        (Color::gray(0.5), Color::gray(0.75))
                    };
                    light.op(o, false);
                    poly(o, &[(b, b), (b, h - b), (w - b, h - b), (w - 2.0 * b, h - 2.0 * b), (2.0 * b, h - 2.0 * b), (2.0 * b, 2.0 * b)]);
                    dark.op(o, false);
                    poly(o, &[(w - b, h - b), (w - b, b), (b, b), (2.0 * b, 2.0 * b), (w - 2.0 * b, 2.0 * b), (w - 2.0 * b, h - 2.0 * b)]);
                }
                self.bc.op(o, true);
                num(o, b);
                o.extend_from_slice(b" w\n");
                if self.style == b'D' {
                    o.push(b'[');
                    let dash: Vec<f64> = if self.dash.is_empty() { alloc::vec![3.0] } else { self.dash.iter().take(16).map(|d| finite(*d).abs()).collect() };
                    for (i, d) in dash.iter().enumerate() {
                        if i > 0 {
                            o.push(b' ');
                        }
                        num(o, *d);
                    }
                    o.extend_from_slice(b"] 0 d\n");
                }
                rect(o, b / 2.0, b / 2.0, w - b, h - b, b"re S\n");
            }
        }
    }
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v.clamp(-1.0e6, 1.0e6) } else { 0.0 }
}

fn rect(o: &mut Vec<u8>, x: f64, y: f64, w: f64, h: f64, op: &[u8]) {
    obj::operands(o, &[x, y, w.max(0.0), h.max(0.0)]);
    o.push(b' ');
    o.extend_from_slice(op);
}

fn poly(o: &mut Vec<u8>, pts: &[(f64, f64)]) {
    for (i, &(x, y)) in pts.iter().enumerate() {
        num(o, x);
        o.push(b' ');
        num(o, y);
        o.extend_from_slice(if i == 0 { b" m\n" } else { b" l\n" });
    }
    o.extend_from_slice(b"f\n");
}

/// a circle as four Bézier curves
fn circle(o: &mut Vec<u8>, cx: f64, cy: f64, r: f64) {
    let r = r.max(0.0);
    let k = 0.552_284_75 * r;
    let mut p = |pts: &[f64], op: &[u8]| {
        for (i, v) in pts.iter().enumerate() {
            if i > 0 {
                o.push(b' ');
            }
            num(o, *v);
        }
        o.push(b' ');
        o.extend_from_slice(op);
        o.push(b'\n');
    };
    p(&[cx + r, cy], b"m");
    p(&[cx + r, cy + k, cx + k, cy + r, cx, cy + r], b"c");
    p(&[cx - k, cy + r, cx - r, cy + k, cx - r, cy], b"c");
    p(&[cx - r, cy - k, cx - k, cy - r, cx, cy - r], b"c");
    p(&[cx + k, cy - r, cx + r, cy - k, cx + r, cy], b"c");
}

/// the font of a field's text
pub(crate) enum Face<'a> {
    /// a font of the document under its resource name: each character's code, the code's length
    /// in bytes (1 for a simple font; 1 to 4 for a composite one, as its CMap has it) and width
    /// (in em)
    Simple { name: &'a [u8], map: &'a dyn Fn(char) -> Option<(u32, u8, f64)> },
    /// embedded fonts under their resource names (one each), shaped with fonts[pick[0]] first and
    /// the others of `pick` for what it lacks; the glyphs drawn are marked for the subset and
    /// ToUnicode
    Shaped { names: &'a [Vec<u8>], fonts: &'a mut [FontData], pick: &'a [usize] },
}

/// one glyph placed: font index, code (a glyph id of an embedded font) and its length in bytes,
/// x, y and the advance the font's widths give it (in units of the size)
struct Placed {
    font: usize,
    code: u32,
    len: u8,
    x: f64,
    y: f64,
    adv: f64,
}

impl Face<'_> {
    /// `s` laid out at size 1: the glyphs and the advance
    fn layout(&mut self, s: &str) -> (Vec<Placed>, f64) {
        match self {
            Face::Simple { map, .. } => {
                let mut out = Vec::new();
                let mut x = 0.0;
                for ch in s.chars() {
                    if let Some((code, len, w)) = map(ch) {
                        out.push(Placed { font: 0, code, len: len.clamp(1, 4), x, y: 0.0, adv: w });
                        x += w;
                    }
                }
                (out, x)
            }
            Face::Shaped { fonts, pick, .. } => {
                let glyphs = shape(fonts, pick, s);
                let mut out = Vec::with_capacity(glyphs.len());
                let mut pen = 0.0;
                for g in &glyphs {
                    let Some(&fi) = pick.get(g.font) else { continue };
                    let Some(f) = fonts.get_mut(fi) else { continue };
                    let upem = f.upem.max(1) as f64;
                    if g.id < f.glyphs as u32 {
                        out.push(Placed { font: fi, code: g.id, len: 2, x: pen + g.x as f64 / upem, y: g.y as f64 / upem, adv: f.advance(g.id as u16) as f64 / upem });
                        let cl = (g.cluster.min(s.len()), g.end.min(s.len()));
                        let unicode = (g.id != 0 && cl.0 < cl.1 && s.is_char_boundary(cl.0) && s.is_char_boundary(cl.1)).then(|| String::from(&s[cl.0..cl.1]));
                        f.mark(g.id as u16, unicode);
                    }
                    pen += g.advance as f64 / upem;
                }
                (out, pen)
            }
        }
    }

    /// the advance of `s` at size 1 (without marking glyphs)
    fn width(&self, s: &str) -> f64 {
        match self {
            Face::Simple { map, .. } => s.chars().filter_map(|c| map(c)).map(|m| m.2).sum(),
            Face::Shaped { fonts, pick, .. } => {
                let glyphs = shape(fonts, pick, s);
                glyphs.iter().map(|g| g.advance as f64 / pick.get(g.font).and_then(|&i| fonts.get(i)).map_or(1000.0, |f| f.upem.max(1) as f64)).sum()
            }
        }
    }

    fn name(&self, font: usize) -> &[u8] {
        match self {
            Face::Simple { name, .. } => name,
            Face::Shaped { names, .. } => names.get(font).map_or(b"F0", |n| n.as_slice()),
        }
    }

    /// `BT .. ET` showing `s` with its pen at (x, y)
    fn show(&mut self, o: &mut Vec<u8>, s: &str, size: f64, x: f64, y: f64, color: &Color) {
        let (glyphs, _) = self.layout(s);
        if glyphs.is_empty() {
            return;
        }
        o.extend_from_slice(b"BT\n");
        color.op(o, false);
        let mut font = usize::MAX;
        let (mut cx, mut cy) = (0.0, 0.0);
        let mut run: Vec<u8> = Vec::new();
        let flush = |o: &mut Vec<u8>, run: &mut Vec<u8>| {
            if !run.is_empty() {
                obj::hex(o, run);
                o.extend_from_slice(b" Tj\n");
                run.clear();
            }
        };
        let mut next_x = f64::NAN;
        for g in &glyphs {
            if g.font != font {
                flush(o, &mut run);
                obj::name(o, self.name(g.font));
                o.push(b' ');
                num(o, size);
                o.extend_from_slice(b" Tf\n");
                font = g.font;
                next_x = f64::NAN;
            }
            let (gx, gy) = (x + g.x * size, y + g.y * size);
            if next_x.is_nan() || (gx - next_x).abs() > 1e-3 || (gy - cy).abs() > 1e-6 {
                flush(o, &mut run);
                num(o, gx - cx);
                o.push(b' ');
                num(o, gy - cy);
                o.extend_from_slice(b" Td\n");
                cx = gx;
                cy = gy;
            }
            run.extend_from_slice(&g.code.to_be_bytes()[4 - g.len as usize..]);
            next_x = gx + g.adv * size;
        }
        flush(o, &mut run);
        o.extend_from_slice(b"ET\n");
    }
}

/// `s` shaped with fonts[pick[0]], the others of pick as fallbacks (Glyph::font indexes pick)
fn shape(fonts: &[FontData], pick: &[usize], s: &str) -> Vec<text_shape::Glyph> {
    let Some(first) = pick.first().and_then(|&i| fonts.get(i)) else { return Vec::new() };
    let rest: Vec<&text_shape::Engine> = pick[1..].iter().filter_map(|&i| fonts.get(i)).map(|f| &f.engine).collect();
    first.engine.shape_with_fallback(s, &rest).unwrap_or_default()
}

/// the characters of `s` the fonts lack (a glyph 0 for one that is not a control or a mark of
/// direction)
pub(crate) fn missing(fonts: &[FontData], pick: &[usize], s: &str) -> bool {
    let s: String = s.chars().take(MAX_SHOWN).filter(|c| !c.is_control() && !matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFE00..=0xFE0F)).collect();
    shape(fonts, pick, &s).iter().any(|g| g.id == 0)
}

/// what a widget's appearance stream is
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ap {
    pub bbox: [f64; 4],
    pub matrix: Option<[f64; 6]>,
    pub content: Vec<u8>,
}

/// a text field's value and how it is shown
pub(crate) struct Text<'a> {
    pub value: &'a str,
    /// Q: 0 left, 1 centred, 2 right
    pub q: u8,
    pub multiline: bool,
    pub password: bool,
    /// a comb of MaxLen cells
    pub comb: Option<u32>,
}

fn shown(s: &str, password: bool) -> String {
    let s: String = s.chars().take(MAX_SHOWN).collect();
    if password { s.chars().map(|c| if c == '\n' || c == '\r' { c } else { '*' }).collect() } else { s }
}

/// a text field, or the choice of a combo box
pub(crate) fn text_field(f: &Frame, da: &Da, face: &mut Face, t: &Text) -> Ap {
    let (bbox, matrix) = f.bbox_matrix();
    let (w, h) = (bbox[2], bbox[3]);
    let mut o = Vec::new();
    f.draw(&mut o, false);
    let b = f.inset();
    let value = shown(t.value, t.password);
    o.extend_from_slice(b"/Tx BMC\nq\n");
    rect(&mut o, b, b, w - 2.0 * b, h - 2.0 * b, b"re W n\n");
    let wmax = w - 2.0 * b - 4.0;
    if let Some(cells) = t.comb.filter(|&c| c > 0 && !t.multiline) {
        // MaxLen cells across the inside, a character centred in each
        let cell = (w - 2.0 * b) / cells as f64;
        let chars: Vec<char> = value.chars().filter(|c| *c != '\n' && *c != '\r').take(cells as usize).collect();
        let mut size = da.size;
        if size <= 0.0 {
            size = h - 2.0 * b;
            for ch in &chars {
                let cw = face.width(ch.encode_utf8(&mut [0; 4]));
                if cw * size > cell && cw > 0.0 {
                    size = cell / cw;
                }
            }
        }
        let y = 0.5 * h - 0.4 * size;
        for (i, ch) in chars.iter().enumerate() {
            let s = String::from(&*ch.encode_utf8(&mut [0; 4]));
            let cw = face.width(&s) * size;
            face.show(&mut o, &s, size, b + i as f64 * cell + (cell - cw) / 2.0, y, &da.color);
        }
    } else if t.multiline {
        let (size, lines) = if da.size > 0.0 {
            (da.size, wrap(face, &value, da.size, wmax, h))
        } else {
            // the largest size whose lines fit: the last line's baseline at least a third of the
            // size above the bottom
            let mut pick = (1.0, Vec::new());
            for s in (1..=20).rev() {
                let size = s as f64;
                let lines = wrap(face, &value, size, wmax, f64::INFINITY);
                if h - 3.0 - lines.len() as f64 * size >= 0.33 * size || s == 1 {
                    pick = (size, lines);
                    break;
                }
            }
            pick
        };
        let mut y = h - 3.0;
        for line in &lines {
            y -= size;
            if y < -size {
                break;
            }
            let lw = face.width(line) * size;
            let x = place(t.q, b, w, lw);
            face.show(&mut o, line, size, x, y, &da.color);
        }
    } else {
        let line: String = value.chars().filter(|c| *c != '\n' && *c != '\r').collect();
        let tw = face.width(&line);
        let mut size = da.size;
        if size <= 0.0 {
            size = (h - 2.0 * b).max(0.0);
            if tw > 0.0 && tw * size > wmax {
                size = (wmax / tw).max(0.0);
            }
        }
        let y = 0.5 * h - 0.4 * size;
        let x = place(t.q, b, w, tw * size);
        face.show(&mut o, &line, size, x, y, &da.color);
    }
    o.extend_from_slice(b"Q\nEMC\n");
    Ap { bbox, matrix, content: o }
}

/// where a line of width lw starts for quadding q
fn place(q: u8, b: f64, w: f64, lw: f64) -> f64 {
    match q {
        1 => (w - lw) / 2.0,
        2 => w - b - 2.0 - lw,
        _ => b + 2.0,
    }
}

/// the lines of a multiline text at `size`, wrapped at spaces to `wmax` (a word wider than that
/// at its characters), as many as a box of height `h` shows and one more.  The value's own
/// spaces stay (an indented line keeps its indent); those where a line was broken go
fn wrap(face: &Face, s: &str, size: f64, wmax: f64, h: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let most = if h.is_finite() { ((h / size.max(0.1)) as usize).saturating_add(2) } else { usize::MAX };
    for para in s.split("\r\n").flat_map(|p| p.split(['\r', '\n'])) {
        let mut line = String::new();
        let mut lw = 0.0;
        // the line began where a line was broken: its first spaces are the break
        let mut broken = false;
        let mut rest = para;
        while !rest.is_empty() {
            if lines.len() >= most {
                return lines;
            }
            let spaces = rest.starts_with(' ');
            let n = rest.find(|c: char| (c == ' ') != spaces).unwrap_or(rest.len());
            let (tok, after) = rest.split_at(n);
            rest = after;
            let tw = face.width(tok) * size;
            if spaces {
                if !(broken && line.is_empty()) {
                    line.push_str(tok);
                    lw += tw;
                }
                continue;
            }
            if lw + tw <= wmax {
                line.push_str(tok);
                lw += tw;
                continue;
            }
            if !line.trim_start_matches(' ').is_empty() {
                lines.push(String::from(line.trim_end_matches(' ')));
                line.clear();
                lw = 0.0;
                broken = true;
                if tw <= wmax {
                    line.push_str(tok);
                    lw = tw;
                    continue;
                }
            }
            // a word wider than the line: at its characters
            for ch in tok.chars() {
                let cw = face.width(ch.encode_utf8(&mut [0; 4])) * size;
                if lw + cw > wmax && !line.trim_start_matches(' ').is_empty() {
                    lines.push(core::mem::take(&mut line));
                    lw = 0.0;
                    broken = true;
                    if lines.len() >= most {
                        return lines;
                    }
                }
                line.push(ch);
                lw += cw;
            }
        }
        lines.push(line);
    }
    lines
}

/// a list box: its options from `top` down, the chosen ones highlighted
pub(crate) fn list_box(f: &Frame, da: &Da, face: &mut Face, options: &[String], chosen: &[usize], top: usize) -> Ap {
    let (bbox, matrix) = f.bbox_matrix();
    let (w, h) = (bbox[2], bbox[3]);
    let mut o = Vec::new();
    f.draw(&mut o, false);
    let b = f.inset();
    o.extend_from_slice(b"/Tx BMC\nq\n");
    rect(&mut o, b, b, w - 2.0 * b, h - 2.0 * b, b"re W n\n");
    let wmax = w - 2.0 * b - 4.0;
    let size = if da.size > 0.0 {
        da.size
    } else {
        let widest = options.iter().skip(top).take(MAX_LIST_ROWS).map(|s| face.width(s)).fold(0.0, f64::max);
        if widest > 0.0 { (wmax / widest).min(12.0).max(1.0) } else { 12.0 }
    };
    let step = 1.1 * size;
    let mut y = h - b - 1.0;
    for (i, opt) in options.iter().enumerate().skip(top).take(MAX_LIST_ROWS) {
        if y < b - step {
            break;
        }
        if chosen.contains(&i) {
            Color(alloc::vec![0.6, 0.75, 0.86]).op(&mut o, false);
            rect(&mut o, b, y - step, w - 2.0 * b, step, b"re f\n");
        }
        let line = shown(opt, false);
        face.show(&mut o, &line, size, b + 2.0, y - step + 0.25 * size, &da.color);
        y -= step;
    }
    o.extend_from_slice(b"Q\nEMC\n");
    Ap { bbox, matrix, content: o }
}

/// a check box's or radio button's appearance: on, the mark that /MK /CA names in
/// ZapfDingbats (4 check, l dot, 8 cross, u diamond, n square, H star; else a check), drawn as
/// a path in the colour of /DA (no font a viewer may lack); off, the frame alone
pub(crate) fn check(f: &Frame, da: &Da, ca: u8, on: bool, round: bool) -> Ap {
    let (bbox, matrix) = f.bbox_matrix();
    let (w, h) = (bbox[2], bbox[3]);
    let mut o = Vec::new();
    f.draw(&mut o, round);
    if on {
        let b = f.inset();
        let s = ((w.min(h) - 2.0 * b) * 0.8).max(0.0);
        let (x0, y0) = ((w - s) / 2.0, (h - s) / 2.0);
        let p = |u: f64, v: f64| (x0 + u * s, y0 + v * s);
        o.extend_from_slice(b"q\n");
        da.color.op(&mut o, false);
        da.color.op(&mut o, true);
        let line = |o: &mut Vec<u8>, pts: &[(f64, f64)], close: &[u8]| {
            for (i, &(u, v)) in pts.iter().enumerate() {
                let (x, y) = p(u, v);
                num(o, x);
                o.push(b' ');
                num(o, y);
                o.extend_from_slice(if i == 0 { b" m\n" } else { b" l\n" });
            }
            o.extend_from_slice(close);
        };
        match ca {
            b'l' => {
                let (cx, cy) = p(0.5, 0.5);
                circle(&mut o, cx, cy, s * 0.3);
                o.extend_from_slice(b"f\n");
            }
            b'8' => {
                num(&mut o, s * 0.12);
                o.extend_from_slice(b" w 1 J\n");
                line(&mut o, &[(0.15, 0.15), (0.85, 0.85)], b"S\n");
                line(&mut o, &[(0.15, 0.85), (0.85, 0.15)], b"S\n");
            }
            b'u' => line(&mut o, &[(0.5, 0.1), (0.9, 0.5), (0.5, 0.9), (0.1, 0.5)], b"f\n"),
            b'n' => line(&mut o, &[(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)], b"f\n"),
            b'H' => {
                let mut pts = Vec::new();
                for k in 0..10 {
                    let a = core::f64::consts::PI / 2.0 + k as f64 * core::f64::consts::PI / 5.0;
                    let r = if k % 2 == 0 { 0.48 } else { 0.19 };
                    pts.push((0.5 + r * libm_cos(a), 0.5 + r * libm_sin(a)));
                }
                line(&mut o, &pts, b"f\n");
            }
            _ => {
                num(&mut o, s * 0.13);
                o.extend_from_slice(b" w 1 J 1 j\n");
                line(&mut o, &[(0.12, 0.52), (0.4, 0.2), (0.88, 0.85)], b"S\n");
            }
        }
        o.extend_from_slice(b"Q\n");
    }
    Ap { bbox, matrix, content: o }
}

/// cosine and sine without the standard library (a star's ten points)
fn libm_cos(a: f64) -> f64 {
    libm_sin(a + core::f64::consts::PI / 2.0)
}

fn libm_sin(a: f64) -> f64 {
    // reduced to -pi .. pi, then a Taylor series of nine terms
    let tau = 2.0 * core::f64::consts::PI;
    let mut x = a - tau * ((a / tau) as i64) as f64;
    if x > core::f64::consts::PI {
        x -= tau;
    } else if x < -core::f64::consts::PI {
        x += tau;
    }
    let (mut term, mut sum) = (x, x);
    for n in 1..10 {
        term *= -x * x / ((2 * n) as f64 * (2 * n + 1) as f64);
        sum += term;
    }
    sum
}

/// a simple font's code and width for a character: WinAnsiEncoding and Helvetica's widths
pub(crate) fn helvetica(ch: char) -> Option<(u32, u8, f64)> {
    let u = ch as u32;
    if u > 0xFFFF {
        return None;
    }
    let code = crate::read::tables::WINANSI.iter().position(|&c| c as u32 == u && c != 0)?;
    let t = &crate::read::tables::WIDTHS_HELVETICA;
    let w = match t.binary_search_by_key(&(u as u16), |e| e.0) {
        Ok(i) => t[i].1 as f64 / 1000.0,
        Err(_) => 0.556,
    };
    (code >= 32).then_some((code as u32, 1, w))
}
