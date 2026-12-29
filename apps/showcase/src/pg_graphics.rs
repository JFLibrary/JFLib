// pg_graphics -- a canvas to draw on, animation, image effects, SVG and the image viewer

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::art::{self, Physics};
use crate::kit::{field, row, sin, Kit};
use gfx::{Surface, FMT_ARGB, FMT_PARGB};
use ui::*;

const INKS: [u32; 8] = [0xFF12_131A, 0xFFE0_323C, 0xFFFF_7F27, 0xFFF2_B400, 0xFF22_B14C, 0xFF00_A2E8, 0xFF3F_48CC, 0xFFA3_49A4];
const PAPER: u32 = 0xFFFF_FFFF;
const CURVES: [(u32, &str); 6] = [(EASE_LINEAR, "Linear"), (EASE_IN, "Ease in"), (EASE_OUT, "Ease out"), (EASE_IN_OUT, "Ease in and out"), (EASE_OUT_CUBIC, "Ease out, cubic"), (EASE_OUT_BACK, "Overshoot")];
/// the effects shown as tiles: name in crate fx, name here
const EFFECTS: [(&str, &str); 15] = [
    ("", "Original"),
    ("oil_painting", "Oil painting"),
    ("ink_sketch", "Ink sketch"),
    ("pencil_sketch", "Pencil sketch"),
    ("gaussian_blur", "Blur"),
    ("zoom_blur", "Zoom blur"),
    ("bokeh_blur", "Bokeh"),
    ("crystalize", "Crystals"),
    ("pixelate", "Pixels"),
    ("twist", "Twist"),
    ("bulge", "Bulge"),
    ("tile_reflection", "Glass tiles"),
    ("glow", "Glow"),
    ("sepia", "Sepia"),
    ("edge_detect", "Edges"),
];
const PIC: (i32, i32) = (640, 400);
const THUMB: (i32, i32) = (112, 70);

const ART: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 200" width="640" height="400">
  <title>A town by the river</title>
  <defs>
    <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#00a2e8"/><stop offset="1" stop-color="#d8f2ff"/></linearGradient>
    <linearGradient id="water" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3f48cc"/><stop offset="1" stop-color="#1b1f66"/></linearGradient>
    <radialGradient id="sun"><stop offset="0" stop-color="#fff7d6"/><stop offset="1" stop-color="#ffc83d"/></radialGradient>
    <g id="tree"><rect x="-2" y="0" width="4" height="12" fill="#6b4a2b"/><circle cy="-6" r="10" fill="#22b14c"/><circle cx="-4" cy="-9" r="5" fill="#4ccf72"/></g>
  </defs>
  <rect width="320" height="200" fill="url(#sky)"/>
  <circle cx="256" cy="42" r="20" fill="url(#sun)"/>
  <g fill="#fff" opacity=".85"><ellipse cx="70" cy="38" rx="26" ry="9"/><ellipse cx="88" cy="32" rx="18" ry="10"/><ellipse cx="190" cy="26" rx="22" ry="7"/></g>
  <path d="M0 120 Q60 84 120 116 T240 108 T320 116 V160 H0 Z" fill="#7fd694"/>
  <g stroke="#12131a" stroke-width="1.2" stroke-linejoin="round">
    <path d="M92 142 V104 L108 90 L124 104 V142 Z" fill="#ff7f27"/>
    <path d="M124 142 V96 H150 V142 Z" fill="#fff3e0"/>
    <path d="M150 142 V110 L164 98 L178 110 V142 Z" fill="#e0323c"/>
    <path d="M178 142 V84 L188 66 L198 84 V142 Z" fill="#f4e9d2"/>
    <path d="M198 142 V112 H226 V142 Z" fill="#a349a4"/>
  </g>
  <g fill="#12131a" opacity=".75"><rect x="104" y="112" width="8" height="10"/><rect x="130" y="104" width="6" height="9"/><rect x="140" y="104" width="6" height="9"/><rect x="130" y="120" width="6" height="9"/><rect x="140" y="120" width="6" height="9"/><rect x="160" y="118" width="8" height="10"/><circle cx="188" cy="92" r="4"/><rect x="204" y="120" width="6" height="8"/><rect x="215" y="120" width="6" height="8"/></g>
  <use href="#tree" transform="translate(70 130)"/><use href="#tree" transform="translate(246 128) scale(1.3)"/><use href="#tree" transform="translate(42 126) scale(.8)"/><use href="#tree" transform="translate(276 132) scale(.9)"/>
  <rect y="142" width="320" height="58" fill="url(#water)"/>
  <g stroke="#fff" stroke-opacity=".45" stroke-width="1.4" stroke-linecap="round" stroke-dasharray="14 9"><path d="M16 158 H300"/><path d="M40 172 H280"/><path d="M8 187 H310"/></g>
  <g transform="translate(120 166)"><path d="M-24 0 H26 L18 11 H-16 Z" fill="#fff"/><path d="M0 -2 V-34 L20 -2 Z" fill="#ff7f27"/><path d="M-3 -2 V-26 L-16 -2 Z" fill="#ffc83d"/></g>
</svg>"##;

pub struct S {
    // paint
    board: Rc<Board>,
    ver: u32,
    ink: usize,
    size: i32,
    mirror: i32,
    undo: Vec<Surface>,
    last: Option<(i32, i32)>,
    /// the canvas's size (px)
    shown: (i32, i32),
    // animation
    phys: Rc<Physics>,
    phys_ver: u32,
    pointer: Option<(f64, f64)>,
    go: bool,
    hue: usize,
    // effects
    pic: Option<Rc<Surface>>,
    thumbs: Vec<Rc<Surface>>,
    fx: usize,
    params: fx::Params,
    out: Option<Rc<Surface>>,
    out_ver: u32,
    // vector
    art: Option<Rc<Svg>>,
    view: ImageViewState,
}

impl Default for S {
    fn default() -> S {
        S {
            board: Rc::new(Board { img: RefCell::new(Surface::default()) }),
            ver: 0,
            ink: 5,
            size: 8,
            mirror: 0,
            undo: Vec::new(),
            last: None,
            shown: (0, 0),
            phys: Physics::new(26),
            phys_ver: 0,
            pointer: None,
            go: false,
            hue: 0,
            pic: None,
            thumbs: Vec::new(),
            fx: 1,
            params: fx::Params::default(),
            out: None,
            out_ver: 0,
            art: None,
            view: ImageViewState::default(),
        }
    }
}

/// what the canvas shows: the picture at its top left corner
struct Board {
    img: RefCell<Surface>,
}

impl Draw for Board {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        g.dc.blit(g.sf, &self.img.borrow(), r[0], r[1]);
    }
}

// to the nearest pixel
fn nearest(v: f64) -> i32 {
    (v + if v < 0.0 { -0.5 } else { 0.5 }) as i32
}

// a round-capped line into a surface
fn stroke(sf: &mut Surface, a: (i32, i32), b: (i32, i32), width: i32, argb: u32) {
    let mut dc = gfx::Dc::new(sf.w, sf.h);
    dc.set_color(argb);
    let (mut path, mut ras) = (gfx::path::Path::default(), gfx::raster::Raster::default());
    let mut sh = gfx::shapes::Shapes { dc: &mut dc, sf, path: &mut path, ras: &mut ras };
    if a == b {
        sh.fill_circle_fx(a.0 << 8, a.1 << 8, width << 7);
    } else {
        sh.line_fx(a.0 << 8, a.1 << 8, b.0 << 8, b.1 << 8, width << 8);
    }
}

fn copy(s: &Surface) -> Surface {
    Surface { px: s.px.clone(), w: s.w, h: s.h, stride: s.stride, fmt: s.fmt, flags: s.flags, opac: s.opac, blend: s.blend }
}

impl S {
    // ------------------------------------------------------------------ canvas

    pub fn paint(&mut self, ui: &mut Ui, kit: &mut Kit) {
        row(ui, 6, |ui| {
            for (i, c) in INKS.iter().enumerate() {
                if ui.swatch(ui.id_n(i as u32), *c, self.ink == i) & EV_ACT != 0 {
                    self.ink = i;
                }
            }
            ui.spacer(6);
            field(ui, 130, &format!("Brush: {} px", self.size), |ui| {
                ui.slider(ui.id("size"), &mut self.size, &Range::new(1, 60, 1, 0));
            });
            field(ui, 0, "Mirror", |ui| {
                ui.segmented(ui.id("mirror"), &mut self.mirror, &["Off", "2", "6", "12"]);
            });
            ui.next_flags(if self.undo.is_empty() { ST_DISABLED } else { 0 });
            if ui.icon_button(ui.id("undo"), IC_UNDO, "Undo") & EV_ACT != 0 {
                if let Some(s) = self.undo.pop() {
                    *self.board.img.borrow_mut() = s;
                    self.ver += 1;
                }
            }
            if ui.button(ui.id("clear"), "Clear") & EV_ACT != 0 {
                self.remember();
                let (w, h) = (self.board.img.borrow().w, self.board.img.borrow().h);
                *self.board.img.borrow_mut() = art::blank(w, h, PAPER);
                self.ver += 1;
            }
            kit.code_button(ui, "paint.canvas");
        });
        kit.code(ui, "paint.canvas");
        // <paint.canvas>
        ui.next_size(-1, -1);
        let picture: DrawRef = self.board.clone(); // its Draw::draw blits the surface
        let inp = ui.canvas(ui.id("board"), Some(picture), 0, self.ver).clone();
        self.fit_board(inp.rect[2], inp.rect[3]); // as large as the canvas
        if inp.pressed & (1 << BTN_LEFT) != 0 {
            self.remember(); // one undo step per stroke
            self.last = Some((inp.press_x, inp.press_y));
        }
        if inp.btn & (1 << BTN_LEFT) != 0 {
            let mut drawn = false;
            for (i, p) in inp.pts.iter().enumerate() {
                let (from, to) = (self.last.unwrap_or((p[0], p[1])), (p[0], p[1]));
                if from == to {
                    continue; // the end of the last piece comes again as the start of the next
                }
                // a pen's pressure gives the width, a mouse draws at full width
                let force = inp.ppress.get(i).copied().filter(|&f| f > 0).unwrap_or(UI_PRESSURE_ONE);
                let width = (ui.dp(self.size) as i64 * force as i64 / UI_PRESSURE_ONE as i64).max(1) as i32;
                self.line(from, to, width);
                self.last = Some(to);
                drawn = true;
            }
            if inp.pressed != 0 && !drawn {
                let at = (inp.press_x, inp.press_y);
                self.line(at, at, ui.dp(self.size)); // a click leaves a dot
                drawn = true;
            }
            if drawn {
                self.ver += 1;
                ui.repass(); // show the new pixels in this frame
            }
        }
        // </paint.canvas>
    }

    // the picture grows with the canvas and never shrinks
    fn fit_board(&mut self, w: i32, h: i32) {
        self.shown = (w, h);
        let (ow, oh) = (self.board.img.borrow().w, self.board.img.borrow().h);
        if w <= ow && h <= oh || w <= 0 || h <= 0 {
            return;
        }
        let mut sf = art::blank(w.max(ow), h.max(oh), PAPER);
        if ow == 0 {
            hello(&mut sf, w, h);
        } else {
            let dc = gfx::Dc::new(sf.w, sf.h);
            dc.blit(&mut sf, &self.board.img.borrow(), 0, 0);
        }
        *self.board.img.borrow_mut() = sf;
        self.ver += 1;
    }

    fn remember(&mut self) {
        if self.undo.len() >= 12 {
            self.undo.remove(0);
        }
        self.undo.push(copy(&self.board.img.borrow()));
    }

    // one piece of a stroke, repeated around the middle when "Mirror" is on
    fn line(&self, a: (i32, i32), b: (i32, i32), width: i32) {
        let mut img = self.board.img.borrow_mut();
        if self.mirror == 0 {
            return stroke(&mut img, a, b, width, INKS[self.ink]);
        }
        // around the middle of what shows (the picture may be larger: it keeps what a wider window had)
        let (cx, cy) = (self.shown.0 as f64 / 2.0, self.shown.1 as f64 / 2.0);
        let n = [1, 1, 3, 6][self.mirror.clamp(0, 3) as usize];
        for k in 0..n {
            let (c, s) = deg_sincos(360.0 / n as f64 * k as f64);
            for flip in [1.0, -1.0] {
                let turn = |p: (i32, i32)| {
                    let (x, y) = ((p.0 as f64 - cx) * flip, p.1 as f64 - cy);
                    (nearest(cx + x * c - y * s), nearest(cy + x * s + y * c))
                };
                stroke(&mut img, turn(a), turn(b), width, INKS[self.ink]);
            }
        }
    }

    // ------------------------------------------------------------------ animation

    pub fn tick(&mut self, ms: u32) {
        self.phys.step(ms, self.pointer);
        self.phys_ver = self.phys_ver.wrapping_add(1);
    }

    pub fn motion(&mut self, ui: &mut Ui, kit: &mut Kit) {
        kit.example(ui, "motion.scene", "A scene, drawn in every frame", "Anti-aliased shapes with gravity. Push them around with the pointer.", |ui| {
            // <motion.scene>
            ui.next_size(-1, 280);
            let scene: DrawRef = self.phys.clone(); // Draw::draw paints squares, circles and stars
            let inp = ui.canvas(ui.id("scene"), Some(scene), 0, self.phys_ver);
            self.pointer = (inp.ev & EV_HOVER != 0).then_some((inp.x as f64, inp.y as f64));
            // a one-shot timer asks for the next frame: ui.timer(TIMER_ANIM, 16)
            // </motion.scene>
        });

        kit.example(ui, "motion.easing", "Easing curves", "Each square makes the same way in the same time.", |ui| {
            // <motion.easing>
            row(ui, 12, |ui| {
                if ui.accent_button(ui.id("run"), if self.go { "Back" } else { "Go" }) & EV_ACT != 0 {
                    self.go = !self.go;
                }
            });
            for (curve, name) in CURVES {
                ui.box_begin(0, BOX_H | BOX_XCENTER, 12);
                ui.next_size(120, 0);
                ui.text(TS_BODY | TX_SECONDARY, name);
                ui.next_size(-1, 26);
                ui.box_begin(0, BOX_V | BOX_LAYER, 0);
                let r = ui.box_rect();
                let at = ui.anim_ex(ui.id(name), if self.go { 256 } else { 0 }, 900, curve) as i32;
                let s = ui.dp(18);
                let pad = ui.dp(4);
                let way = r[2] - s - ui.dp(40); // room for the curve that overshoots
                ui.draw_color(ui.color(T_ACCENT));
                ui.draw_rrect(r[0] + pad + way * at / 256, r[1] + (r[3] - s) / 2, s, s, ui.dp(4));
                ui.box_end();
                ui.box_end();
            }
            // </motion.easing>
        });

        kit.example(ui, "motion.color", "Colour fades", "A colour is a value to animate, too. Click the field.", |ui| {
            // <motion.color>
            row(ui, 12, |ui| {
                ui.next_size(260, 72);
                let ev = ui.canvas(ui.id("field"), None, 0, 0).ev;
                let r = ui.last_rect();
                let c = ui.anim_color(ui.id("fade"), INKS[1 + self.hue % 7], 600, EASE_IN_OUT);
                ui.draw_color(c);
                ui.draw_rrect(r[0], r[1], r[2], r[3], ui.dp(8));
                if ev & EV_ACT != 0 {
                    self.hue += 1;
                }
                if ui.button(ui.id("next"), "Next colour") & EV_ACT != 0 {
                    self.hue += 1;
                }
            });
            // </motion.color>
        });
    }

    // ------------------------------------------------------------------ effects

    pub fn effects(&mut self, ui: &mut Ui, kit: &mut Kit) {
        if self.pic.is_none() {
            fx::use_all();
            let big = art::landscape(PIC.0, PIC.1);
            let small = art::landscape(THUMB.0 * 2, THUMB.1 * 2);
            for (name, _) in EFFECTS {
                let mut p = fx::Params::default();
                self.thumbs.push(Rc::new(apply(&small, name, &mut p, true).unwrap_or_else(|| copy(&small))));
            }
            self.pic = Some(Rc::new(big));
            self.choose(1);
        }
        let wide = kit.width >= 900;
        kit.example(ui, "effects.apply", "Effects and adjustments", "Pick one, then move its sliders. The controls are made from the effect's own description.", |ui| {
            ui.box_begin(0, BOX_H | BOX_WRAP, 8);
            for (i, (_, label)) in EFFECTS.iter().enumerate() {
                ui.next_size(THUMB.0 + 12, 0);
                ui.box_begin(0, BOX_V, 0);
                ui.next_flags(if self.fx == i { ST_CHECKED } else { 0 });
                let pic: DrawRef = Rc::new(Thumb(self.thumbs[i].clone()));
                let card = CardDesc { title: label, one_line: true, picture_h: THUMB.1, draw: Some(pic), draw_ver: 1, ..CardDesc::default() };
                ui.next_size(-1, 0);
                if ui.action_card(ui.id(label), label, &card) & EV_ACT != 0 {
                    self.choose(i);
                }
                ui.box_end();
            }
            ui.box_end();
            ui.box_begin(0, if wide { BOX_H } else { BOX_V }, 20);
            if let Some(out) = &self.out {
                ui.next_size(PIC.0.min(kit_room(ui)), 0);
                ui.box_begin(0, BOX_V, 0);
                let w = ui.px2dip(ui.box_rect()[2]).clamp(1, PIC.0);
                ui.next_size(w, w * PIC.1 / PIC.0);
                ui.image(ui.id("result"), out, self.out_ver);
                ui.box_end();
            }
            ui.next_size(if wide { -1 } else { 0 }, 0);
            ui.box_begin(0, BOX_V, 10);
            // <effects.apply>
            let mut again = false;
            if let Some(desc) = fx::find(EFFECTS[self.fx].0) {
                for p in desc.props {
                    let (slot, label) = (p.slot as usize, nice(p.name)); // "brush_size" -> "Brush size"
                    match p.typ {
                        fx::FP_INT => {
                            let mut v = self.params.i(slot) as i32;
                            ui.prop_slider(ui.id(p.name), &label, &mut v, &Range::new(p.min as i32, p.max as i32, 1, 0), p.def as i32);
                            again |= v as i64 != self.params.i(slot);
                            self.params.set_i(slot, v as i64);
                        }
                        fx::FP_DEC | fx::FP_ANGLE => {
                            let mut v = self.params.f(slot);
                            ui.prop_slider_f(ui.id(p.name), &label, &mut v, &RangeF::new(p.min, p.max, 0.0, 1, 0), Some(p.def));
                            again |= v != self.params.f(slot);
                            self.params.set_f(slot, v);
                        }
                        _ => {} // pads, colours, choices and seeds have their own widgets
                    }
                }
            }
            if again {
                self.render(); // desc.render on the picture with these parameters
            }
            // </effects.apply>
            if self.fx == 0 {
                ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, "The picture as it is, drawn by the gallery itself.");
            } else if fx::find(EFFECTS[self.fx].0).is_some_and(|d| d.props.is_empty()) {
                ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, "This one has nothing to set.");
            }
            ui.box_end();
            ui.box_end();
        });
    }

    fn choose(&mut self, i: usize) {
        self.fx = i;
        if let Some(d) = fx::find(EFFECTS[i].0) {
            fx::defaults(d, &mut self.params);
        }
        self.render();
    }

    fn render(&mut self) {
        let Some(pic) = &self.pic else { return };
        self.out = Some(match apply(pic, EFFECTS[self.fx].0, &mut self.params, false) {
            Some(s) => Rc::new(s),
            None => pic.clone(),
        });
        self.out_ver = self.out_ver.wrapping_add(1);
    }

    // ------------------------------------------------------------------ svg

    pub fn vector(&mut self, ui: &mut Ui, kit: &mut Kit) {
        let doc = match &self.art {
            Some(d) => d.clone(),
            None => {
                let Ok(d) = Svg::parse(ART.as_bytes()) else { return };
                self.art.insert(Rc::new(d)).clone()
            }
        };
        kit.example(ui, "svg.sizes", "One picture, every size", "Drawn from its paths at the size it is shown, so nothing blurs.", |ui| {
            // <svg.sizes>
            // once: let doc = Rc::new(Svg::parse(&svg_bytes)?);
            ui.box_begin(0, BOX_H | BOX_XEND | BOX_WRAP, 16);
            for w in [48, 96, 192, 384] {
                ui.svg(ui.id_n(w as u32), &doc, w, 0); // the height follows
            }
            ui.box_end();
            // </svg.sizes>
        });

        kit.example(ui, "svg.viewer", "Image viewer", "Ctrl and the wheel zoom at the pointer, dragging moves the picture, a double click switches to 100 %.", |ui| {
            // <svg.viewer>
            row(ui, 8, |ui| {
                if ui.button(ui.id("fit"), "Fit") & EV_ACT != 0 {
                    self.view.set_fit();
                }
                if ui.button(ui.id("one"), "100 %") & EV_ACT != 0 {
                    self.view.set_actual();
                }
                if ui.icon_button(ui.id("in"), IC_ZOOM_IN, "Zoom in") & EV_ACT != 0 {
                    self.view.zoom_by(1.5);
                }
                if ui.icon_button(ui.id("out"), IC_ZOOM_OUT, "Zoom out") & EV_ACT != 0 {
                    self.view.zoom_by(1.0 / 1.5);
                }
                ui.text(TS_BODY | TX_SECONDARY, &format!("{} %", self.view.zoom_pct()));
            });
            ui.next_size(-1, 360);
            ui.image_view(ui.id("viewer"), &mut self.view, ViewImage::Svg(&doc), IV_WHEEL_SCROLL);
            // </svg.viewer>
        });
    }
}

// the DIP left in the box for a picture
fn kit_room(ui: &Ui) -> i32 {
    ui.px2dip(ui.box_rect()[2]).max(200)
}

fn nice(name: &str) -> String {
    let s = name.replace('_', " ");
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// effect `name` of crate fx on `src`; `start`: with its defaults
fn apply(src: &Surface, name: &str, params: &mut fx::Params, start: bool) -> Option<Surface> {
    let desc = fx::find(name)?;
    if start {
        fx::defaults(desc, params);
    }
    let input = img_core::meta::surf_convert(src, FMT_ARGB).ok()?;
    let roi = [0, 0, input.w, input.h];
    let args = fx::FxArgs::new(&input, roi, params);
    let aux = match desc.prepare {
        Some(prepare) => prepare(&args).ok()?,
        None => None,
    };
    let args = fx::FxArgs { aux: aux.as_deref(), ..args };
    let mut out = Surface::new(input.w, input.h, FMT_ARGB);
    let mut dst = fx::Dst::of_surface(&mut out, roi);
    if (desc.render)(&args, &mut dst) != 0 {
        return None;
    }
    img_core::meta::convert(&mut out, FMT_PARGB);
    Some(out)
}

/// a tile's picture, scaled to its area
struct Thumb(Rc<Surface>);

impl Draw for Thumb {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        g.dc.blit_scaled(g.sf, &self.0, r[0], r[1], r[2], r[3]);
    }
}

// what an empty canvas starts with: three waves in the logo's colours
fn hello(sf: &mut Surface, w: i32, h: i32) {
    for (k, c) in [INKS[5], INKS[4], INKS[2]].into_iter().enumerate() {
        let mut last = None;
        for i in 0..=90 {
            let u = i as f64 / 90.0;
            let x = w as f64 * (0.2 + 0.6 * u);
            let y = h as f64 * (0.42 + 0.08 * k as f64) + sin(u * 540.0 + k as f64 * 50.0) * h as f64 * 0.1 * (1.0 - u * 0.6);
            let p = (x as i32, y as i32);
            stroke(sf, last.unwrap_or(p), p, 3 + (10.0 * sin(u * 180.0)) as i32, c);
            last = Some(p);
        }
    }
}
