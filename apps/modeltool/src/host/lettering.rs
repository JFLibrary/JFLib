// host/lettering -- (GAME2 lettering) geom.text and geom.text_size: a line of text as a solid from the outlines of a
// real font, for the signs of game 2's town (apps/game2/content/stadt/schild.jfs sets the rules of each kind of sign).
//
//   geom.text(text, font, cap, depth, options)   {m, w, cap, xh, asc, desc, ink, glyphs, bevel}
//   geom.text_size(text, font, cap, tracking)    the same measures without the solid
//   geom.region(contours, depth, options)        any region of contours (holes, even-odd or non-zero) as such a solid:
//                                                the border line of an enamel plate, a cut-out ornament
//
// The fonts come from where they are in the repository, built into the program (no copies, no new files):
// DejaVu Serif Bold (lib/doc_view/assets, Bitstream Vera licence with the DejaVu changes in the public domain) and
// Inter SemiBold (styles/netlab/assets, SIL Open Font License 1.1).  Both allow embedding in a program and the use of
// their outlines for drawings and models; their licence texts lie beside the files.
//
// The line: shaped by lib/text_shape (HarfRust: kerning from GPOS or kern, ligatures, marks), every glyph's outline
// from lib/text (ttf.rs prep: TrueType contours, composites) flattened in font units to a tolerance
// (text::outline::Outline::polygons), placed at its pen position plus the tracking, scaled uniformly so that the
// font's cap height is `cap` metres (never squeezed in one direction), the baseline on y = 0, the line's start (the
// first glyph's origin) at x = 0.  All contours of the line make one region (non-zero, as TrueType fills; glyphs that
// touch become one shape), cut into triangles and extruded by geom::fill::Fill from z = 0 (the back, on the board) to
// z = depth, the front edge chamfered by `bevel` where that fits (else half of it, a quarter, none: the bevel taken is
// returned).  Integer font units in, positions only through + - * /, the same bits on every target; the flattened
// outlines are kept per font, glyph and tolerance for the run.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::fill::Fill;
use geom::region::FillRule;
use geom::Mesh;
use script::{Cx, Fail, Value};
use text::outline::Outline;
use text::ttf::TtFont;

use super::{ModelHost, arg, map_of, num, num_or, number_of, points2, shown, throw};

/// the fonts geom.text knows: the name a script gives, the font file built in from where it lies in the repository
pub const FONTS: &[(&str, &[u8])] = &[
    ("DejaVu Serif Bold", include_bytes!("../../../../lib/doc_view/assets/DejaVuSerif-Bold.ttf")),
    ("Inter SemiBold", include_bytes!("../../../../styles/netlab/assets/Inter-SemiBold.ttf")),
];

/// the tolerance without options.tolerance: this share of the cap height (0.4 mm at a cap height of 0.16 m)
pub const TOLERANCE_SHARE: f64 = 0.0025;
/// the normals of the walls smooth across edges flatter than this (the facets of a curve), corners stay hard
pub const SMOOTH_DEG: f64 = 35.0;

/// a font ready to set lines: its outlines and shaper, the measures that scale it, the flattened glyphs
struct Face {
    tt: Box<TtFont>,
    shaper: text_shape::Engine,
    upem: f64,
    cap: f64,
    xh: f64,
    asc: f64,
    desc: f64,
    /// (glyph, tolerance's bits) -> its contours in font units
    polys: BTreeMap<(u32, u64), Vec<Vec<[f64; 2]>>>,
}

/// the fonts of a run, opened when first used
#[derive(Default)]
pub struct Fonts {
    faces: Vec<Option<Face>>,
    ol: Outline,
}

/// a line set: each glyph with its origin in font units, the advance width (font units), the characters
struct Line {
    glyphs: Vec<(u32, f64, f64)>,
    width: f64,
}

impl Fonts {
    /// the face of font `k` (FONTS), opened now if it is not yet; Err: why it does not open
    fn face(&mut self, k: usize) -> Result<&mut Face, String> {
        while self.faces.len() < FONTS.len() {
            self.faces.push(None);
        }
        if self.faces[k].is_none() {
            let (name, data) = FONTS[k];
            let tt = TtFont::open(data.to_vec(), 0, &mut self.ol, 0x6d6f_6400 + k as u64).map_err(|e| format!("die Schrift {} öffnet sich nicht ({})", name, e))?;
            let shaper = text_shape::Engine::new(data, 0).ok_or_else(|| format!("die Schrift {} lässt sich nicht setzen", name))?;
            let fm = tt.fm;
            if fm.caph <= 0 || tt.upem == 0 {
                return Err(format!("die Schrift {} nennt keine Versalhöhe", name));
            }
            self.faces[k] = Some(Face {
                upem: tt.upem as f64,
                cap: fm.caph as f64,
                xh: fm.xh as f64,
                asc: fm.asc as f64,
                desc: fm.desc as f64,
                tt,
                shaper,
                polys: BTreeMap::new(),
            });
        }
        Ok(self.faces[k].as_mut().unwrap())
    }

    /// the contours of glyph `g` of font `k` in font units, flattened to `tol` font units
    fn glyph(&mut self, k: usize, g: u32, tol: f64) -> Vec<Vec<[f64; 2]>> {
        let key = (g, tol.to_bits());
        if let Some(Some(f)) = self.faces.get(k) {
            if let Some(p) = f.polys.get(&key) {
                return p.clone();
            }
        }
        let Some(Some(f)) = self.faces.get_mut(k) else { return Vec::new() };
        let polys = if f.tt.prep(g, &mut self.ol) { self.ol.polygons(tol) } else { Vec::new() };
        f.polys.insert(key, polys.clone());
        polys
    }
}

/// the line `text` in face `f`: shaped, with the tracking (font units) after every glyph that advances but the last;
/// Err names a character the font does not have
fn set_line(f: &Face, text: &str, track: f64) -> Result<Line, String> {
    if let Some(c) = text.chars().find(|c| c.is_control()) {
        return Err(format!("ein Steuerzeichen U+{:04X} im Text (eine Zeile je Aufruf)", c as u32));
    }
    let glyphs = f.shaper.shape(text).ok_or_else(|| String::from("der Text lässt sich nicht setzen (zu lang?)"))?;
    let mut out = Vec::with_capacity(glyphs.len());
    let mut pen = 0.0f64;
    let last_adv = glyphs.iter().rposition(|g| g.advance != 0);
    for (i, g) in glyphs.iter().enumerate() {
        if g.id == 0 {
            let ch = text.get(g.cluster..g.end).unwrap_or("?");
            return Err(format!("das Zeichen \"{}\" gibt es in dieser Schrift nicht", ch));
        }
        out.push((g.id, pen + g.x as f64, g.y as f64));
        pen += g.advance as f64;
        if g.advance != 0 && Some(i) != last_adv {
            pen += track;
        }
    }
    Ok(Line { glyphs: out, width: pen })
}

impl ModelHost<'_> {
    /// geom.region(contours, depth, options): the region of the contours as a solid from z = 0 to depth
    pub(super) fn region_fn(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let items: Option<Vec<Value>> = cx.list(arg(args, 0)).map(|l| l.to_vec());
        let Some(items) = items.filter(|l| !l.is_empty()) else {
            let s = shown(cx, arg(args, 0));
            return Err(throw(cx, name, &format!("contours muss eine Liste von Umrissen [[[x, y], ...], ...] sein, nicht {}", s)));
        };
        let mut contours = Vec::with_capacity(items.len());
        for (k, it) in items.iter().enumerate() {
            let c = points2(cx, name, *it, &format!("contours[{}]", k))?;
            if c.len() < 3 {
                return Err(throw(cx, name, &format!("contours[{}] braucht mindestens 3 Punkte", k)));
            }
            contours.push(c);
        }
        let depth = num(cx, name, args, 1, "depth")?;
        if !(depth > 0.0 && depth <= 100.0) {
            return Err(throw(cx, name, "depth (die Tiefe) zwischen 0 und 100 Metern (ohne 0)"));
        }
        let opts = arg(args, 2);
        if !matches!(opts, Value::Nil | Value::Map(_)) {
            let s = shown(cx, opts);
            return Err(throw(cx, name, &format!("options muss eine Map {{bevel, smooth, rule}} sein, nicht {}", s)));
        }
        let get = |cx: &Cx, key: &str| -> Value { if matches!(opts, Value::Map(_)) { cx.map_get_str(opts, key).unwrap_or(Value::Nil) } else { Value::Nil } };
        let num_opt = |cx: &mut Cx, key: &str, d: f64| -> Result<f64, Fail> {
            match get(cx, key) {
                Value::Nil => Ok(d),
                v => match number_of(v) {
                    Some(x) if x.is_finite() => Ok(x),
                    _ => {
                        let s = shown(cx, v);
                        Err(throw(cx, name, &format!("options.{} muss eine Zahl sein, nicht {}", key, s)))
                    }
                },
            }
        };
        let bevel = num_opt(cx, "bevel", 0.0)?;
        let smooth = num_opt(cx, "smooth", SMOOTH_DEG)?;
        if !(bevel >= 0.0 && bevel < depth) {
            return Err(throw(cx, name, "bevel (die Fase) zwischen 0 und der Tiefe"));
        }
        if !(0.0..=180.0).contains(&smooth) {
            return Err(throw(cx, name, "smooth zwischen 0 und 180 Grad"));
        }
        let rule = match get(cx, "rule") {
            Value::Nil => FillRule::EvenOdd,
            v => match cx.str(v) {
                Some("evenodd") => FillRule::EvenOdd,
                Some("nonzero") => FillRule::NonZero,
                _ => {
                    let s = shown(cx, v);
                    return Err(throw(cx, name, &format!("options.rule muss \"evenodd\" oder \"nonzero\" sein, nicht {}", s)));
                }
            },
        };
        cx.spend(1 + contours.iter().map(|c| c.len() as u64).sum::<u64>() / 16)?;
        let fill = match Fill::new(&contours, rule) {
            Ok(f) => f,
            Err(e) => return Err(throw(cx, name, e.message())),
        };
        match fill.extrude(depth, bevel, smooth) {
            Ok(m) => self.handle(cx, name, m),
            Err(e) => Err(throw(cx, name, e.message())),
        }
    }

    /// geom.text and geom.text_size
    pub(super) fn text_fn(&mut self, cx: &mut Cx, name: &str, f: &str, args: &[Value]) -> Result<Value, Fail> {
        let solid = f == "text";
        let Some(text) = cx.str(arg(args, 0)).map(String::from) else {
            let s = shown(cx, arg(args, 0));
            return Err(throw(cx, name, &format!("text muss ein Text sein, nicht {}", s)));
        };
        let font = cx.str(arg(args, 1)).map(String::from).unwrap_or_default();
        let Some(k) = FONTS.iter().position(|(n, _)| *n == font) else {
            let names: Vec<&str> = FONTS.iter().map(|f| f.0).collect();
            let s = shown(cx, arg(args, 1));
            return Err(throw(cx, name, &format!("font muss eine dieser Schriften sein: \"{}\" (nicht {})", names.join("\", \""), s)));
        };
        let cap = num(cx, name, args, 2, "cap")?;
        if !(cap > 0.0 && cap <= 10.0) {
            return Err(throw(cx, name, "cap (die Versalhöhe) zwischen 0 und 10 Metern (ohne 0)"));
        }
        // the options: tracking (1/1000 em), tolerance (metres), bevel (metres), smooth (degrees)
        let (depth, opts) = if solid {
            let d = num(cx, name, args, 3, "depth")?;
            if !(d > 0.0 && d <= 1.0) {
                return Err(throw(cx, name, "depth (die Tiefe) zwischen 0 und 1 Meter (ohne 0)"));
            }
            (d, arg(args, 4))
        } else {
            (0.0, Value::Nil)
        };
        if !matches!(opts, Value::Nil | Value::Map(_)) {
            let s = shown(cx, opts);
            return Err(throw(cx, name, &format!("options muss eine Map {{tracking, tolerance, bevel, smooth}} sein, nicht {}", s)));
        }
        let opt = |cx: &mut Cx, key: &str, d: f64| -> Result<f64, Fail> {
            match if matches!(opts, Value::Map(_)) { cx.map_get_str(opts, key) } else { None } {
                None | Some(Value::Nil) => Ok(d),
                Some(v) => match number_of(v) {
                    Some(x) if x.is_finite() => Ok(x),
                    _ => {
                        let s = shown(cx, v);
                        Err(throw(cx, name, &format!("options.{} muss eine Zahl sein, nicht {}", key, s)))
                    }
                },
            }
        };
        let tracking = if solid { opt(cx, "tracking", 0.0)? } else { num_or(cx, name, args, 3, 0.0, "tracking")? };
        let tolerance = opt(cx, "tolerance", cap * TOLERANCE_SHARE)?;
        let bevel = opt(cx, "bevel", 0.0)?;
        let smooth = opt(cx, "smooth", SMOOTH_DEG)?;
        if !(-300.0..=2000.0).contains(&tracking) {
            return Err(throw(cx, name, "tracking zwischen -300 und 2000 Tausendstel des Gevierts"));
        }
        if !(tolerance >= cap * 0.0001 && tolerance <= cap * 0.1) {
            return Err(throw(cx, name, "tolerance zwischen einem Zehntausendstel und einem Zehntel der Versalhöhe"));
        }
        if solid && !(bevel >= 0.0 && bevel < depth) {
            return Err(throw(cx, name, "bevel (die Fase) zwischen 0 und der Tiefe"));
        }
        if !(0.0..=180.0).contains(&smooth) {
            return Err(throw(cx, name, "smooth zwischen 0 und 180 Grad"));
        }
        cx.spend(1 + text.len() as u64)?;
        // the face, the line, the contours in metres
        let face = match self.fonts.face(k) {
            Ok(f) => f,
            Err(e) => return Err(throw(cx, name, &e)),
        };
        let s = cap / face.cap;
        let (upem, xh, asc, desc) = (face.upem, face.xh, face.asc, face.desc);
        let line = match set_line(face, &text, tracking * upem / 1000.0) {
            Ok(l) => l,
            Err(e) => return Err(throw(cx, name, &e)),
        };
        let tol_units = tolerance / s;
        let mut contours: Vec<Vec<[f64; 2]>> = Vec::new();
        let mut ink = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for &(g, gx, gy) in &line.glyphs {
            for c in self.fonts.glyph(k, g, tol_units) {
                let mut m = Vec::with_capacity(c.len());
                for p in c {
                    let q = [(gx + p[0]) * s, (gy + p[1]) * s];
                    ink = [geom::math::min(ink[0], q[0]), geom::math::min(ink[1], q[1]), geom::math::max(ink[2], q[0]), geom::math::max(ink[3], q[1])];
                    m.push(q);
                }
                contours.push(m);
            }
        }
        if contours.is_empty() {
            ink = [0.0; 4];
        }
        cx.spend(1 + contours.iter().map(|c| c.len() as u64).sum::<u64>() / 16)?;
        let ink_v = map_of(cx, &[("x0", Value::Float(ink[0])), ("y0", Value::Float(ink[1])), ("x1", Value::Float(ink[2])), ("y1", Value::Float(ink[3]))])?;
        let mut fields: Vec<(&str, Value)> = alloc::vec![
            ("w", Value::Float(line.width * s)),
            ("cap", Value::Float(cap)),
            ("xh", Value::Float(xh * s)),
            ("asc", Value::Float(asc * s)),
            ("desc", Value::Float(desc * s)),
            ("ink", ink_v),
            ("glyphs", Value::Int(line.glyphs.len() as i64)),
        ];
        if solid {
            let (mesh, taken) = match lettering_solid(&contours, depth, bevel, smooth) {
                Ok(r) => r,
                Err(e) => return Err(throw(cx, name, &format!("\"{}\": {}", text, e))),
            };
            let m = self.handle(cx, name, mesh)?;
            fields.insert(0, ("m", m));
            fields.push(("bevel", Value::Float(taken)));
        }
        map_of(cx, &fields)
    }
}

/// the solid of a line's contours (metres): one region, extruded; the bevel halved until it fits (none at last).
/// (mesh, the bevel taken)
fn lettering_solid(contours: &[Vec<[f64; 2]>], depth: f64, bevel: f64, smooth: f64) -> Result<(Mesh, f64), String> {
    if contours.is_empty() {
        return Ok((Mesh::default(), 0.0));
    }
    let fill = Fill::new(contours, FillRule::NonZero).map_err(|e| String::from(e.message()))?;
    let mut b = bevel;
    for _ in 0..3 {
        if !(b > 0.0) {
            break;
        }
        if let Ok(m) = fill.extrude(depth, b, smooth) {
            return Ok((m, b));
        }
        b *= 0.5;
    }
    fill.extrude(depth, 0.0, smooth).map(|m| (m, 0.0)).map_err(|e| String::from(e.message()))
}
