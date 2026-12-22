// hud -- (Munster) the tools of the display on the training area, "four corners" (ecken.rs says what stands where; docs/GAME2.md, "Die Anzeige")
//
//   Masz      the measure: everything is told in units, 1080 of them are the window's height; a small window keeps a readable size and gets
//             less room, never smaller letters
//   Hud       draws in units: texts by their true width, dark plates with a cut corner, keys, the mouse and a pad as signs, lines with a
//             dark edge for what lies over the picture
//   Griff     what a key does: the key, the pad's button for it, the word
//   Lager     what was painted once (corners, signs, arrows), kept until it is not used any more
//
// Every text is drawn at its own size, which no widget has: what stands there is told the scripts and the screen readers by a record beside it
// (Ui::sem_rect), so `expect text:"..."` finds it.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use gfx::{Surface, FMT_PARGB};
use physics::math::{sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::texte::t;

pub const HELL: u32 = 0xFFF4_F1E7;
pub const LEISE: u32 = 0xFFBF_BDAC;
pub const GELB: u32 = 0xFFFF_B03A;
pub const ROT: u32 = 0xFFFF_5C3C;
pub const GRUEN: u32 = 0xFFA9_CF78;
pub const BLAU: u32 = 0xFF86_B8FF;
pub const DUNKEL: u32 = 0xFF14_170F;
const PLATTE: u32 = 0x0012_150E;
const RAND: u32 = 0x008A_927A;
const TASTE: u32 = 0xFFEF_EBDC;
const TASTE_UNTEN: u32 = 0xFF8E_8B7C;

/// the smallest letters (units)
pub const KLEINSTE: f64 = 14.0;
/// the cut of a plate's corner
pub const FASE: f64 = 16.0;

/// a plate's corners that are cut
pub const OL: u8 = 1;
pub const OR: u8 = 2;
pub const UR: u8 = 4;
pub const UL: u8 = 8;

/// a colour as strong as this
pub fn blass(farbe: u32, k: f64) -> u32 {
    let a = (f64::from(farbe >> 24) * k.clamp(0.0, 1.0) + 0.5) as u32;
    a << 24 | farbe & 0x00FF_FFFF
}

/// the window's measure
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Masz {
    /// pixels a unit
    pub s: f64,
    /// the window in units
    pub w: f64,
    pub h: f64,
    /// a window with less room: narrower plates
    pub klein: bool,
}

impl Masz {
    /// `dp`: the system's own scale (1 at 96 dpi)
    pub fn neu(w: i32, h: i32, dp: f64) -> Masz {
        let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
        // (with the window's height; not smaller than one can read; not so large that the corners meet)
        let s = (h / 1080.0).max(0.82 * dp).min(w / 1240.0).max(0.4);
        Masz { s, w: w / s, h: h / s, klein: w / s < 1700.0 }
    }

    /// the plates' way from the window's edge
    pub fn rand(&self) -> f64 {
        if self.klein { 18.0 } else { 24.0 }
    }
}

/// the picture's projection into the window, in units
pub struct Blick<'a> {
    pub sicht: &'a game::View,
    /// units of a tangent of 1
    pub k: f64,
    pub w: f64,
    pub h: f64,
}

impl Blick<'_> {
    pub fn neu<'a>(sicht: &'a game::View, fov: f64, m: &Masz) -> Blick<'a> {
        let (sn, cs) = sincos(0.5 * fov);
        Blick { sicht, k: 0.5 * m.h * cs / sn, w: m.w, h: m.h }
    }

    pub fn mitte(&self) -> [f64; 2] {
        [0.5 * self.w, 0.5 * self.h]
    }

    pub fn punkt(&self, q: Vec3) -> Option<[f64; 2]> {
        let d = q - self.sicht.eye;
        let z = d.dot(self.sicht.forward);
        (z > 0.5).then(|| [0.5 * self.w + d.dot(self.sicht.right()) * self.k / z, 0.5 * self.h - d.dot(self.sicht.up) * self.k / z])
    }

    pub fn richtung(&self, d: Vec3) -> Option<[f64; 2]> {
        self.punkt(self.sicht.eye + d * 4000.0)
    }

    pub fn drin(&self, q: &[f64; 2]) -> bool {
        q[0] > 0.0 && q[0] < self.w && q[1] > 0.0 && q[1] < self.h
    }

    /// in the picture and not where the hint stands at the bottom
    pub fn frei(&self, q: &[f64; 2]) -> bool {
        self.drin(q) && (q[1] < self.h - 100.0 || (q[0] - 0.5 * self.w).abs() > 0.5 * self.w - 400.0)
    }
}

/// a warning for the plate over the middle
#[derive(Clone, Debug, PartialEq)]
pub struct Warnung {
    pub text: String,
    /// it is dangerous (red), else it is only to be known (amber)
    pub schlimm: bool,
}

/// a number with the language's decimal sign
pub fn komma(v: f64, stellen: usize) -> String {
    let s = format!("{v:.stellen$}");
    if ui::i18n::language_code() == "de" { s.replace('.', ",") } else { s }
}

/// how a text is written
#[derive(Clone, Copy, Debug)]
pub struct Schrift {
    pub g: f64,
    pub fett: bool,
    pub farbe: u32,
    /// where x is: 0 its beginning, 1 its middle, 2 its end
    pub anker: u8,
    /// a dark edge: it lies over the picture
    pub rand: bool,
}

impl Schrift {
    pub fn neu(g: f64, farbe: u32) -> Schrift {
        Schrift { g, fett: false, farbe, anker: 0, rand: false }
    }

    pub fn fett(self) -> Schrift {
        Schrift { fett: true, ..self }
    }

    pub fn mitte(self) -> Schrift {
        Schrift { anker: 1, ..self }
    }

    pub fn rechts(self) -> Schrift {
        Schrift { anker: 2, ..self }
    }

    pub fn rand(self) -> Schrift {
        Schrift { rand: true, ..self }
    }
}

/// what a key does.  `tasten`: keys side by side ("W A S D"), "maus", "maus-l", "maus-r", "maus-rad"; `pad`: the pad's buttons the same way
/// ("A", "RB", "kreuz-h", "" none)
#[derive(Clone, Debug, PartialEq)]
pub struct Griff {
    pub tasten: &'static str,
    pub pad: &'static str,
    pub wort: String,
}

impl Griff {
    /// `wort`: the German key of the word
    pub fn neu(tasten: &'static str, pad: &'static str, wort: &str) -> Griff {
        Griff { tasten, pad, wort: t(wort) }
    }

    /// a word that is there already in the player's language
    pub fn mit(tasten: &'static str, pad: &'static str, wort: String) -> Griff {
        Griff { tasten, pad, wort }
    }

    /// a line without a key
    pub fn wort(wort: String) -> Griff {
        Griff { tasten: "", pad: "", wort }
    }

    fn zeichen(&self, pad: bool) -> &'static str {
        if pad && !self.pad.is_empty() { self.pad } else { self.tasten }
    }
}

/// a key's name in a sentence
fn tastenname(k: &str) -> String {
    match k {
        "maus" => t("Maus"),
        "maus-l" => t("linke Maustaste"),
        "maus-r" => t("rechte Maustaste"),
        "maus-rad" => t("Mausrad"),
        "kreuz-h" => t("Steuerkreuz links, rechts"),
        "kreuz-v" => t("Steuerkreuz auf, ab"),
        "kreuz-u" => t("Steuerkreuz ab"),
        k => String::from(beschriftung(k)),
    }
}

/// what stands on a key (a "Leertaste" or "Bild_ab" is one key: its own name, translated)
fn beschriftung(k: &str) -> String {
    if k.len() <= 2 { String::from(k) } else { t(&k.replace('_', " ")) }
}

/// keys and words as one reads them: "E: aussteigen  ·  M: Karte"
pub fn satz(griffe: &[Griff], pad: bool) -> String {
    let mut z = String::new();
    for g in griffe {
        if !z.is_empty() {
            z.push_str("  ·  ");
        }
        let k: Vec<String> = g.zeichen(pad).split(' ').filter(|k| !k.is_empty()).map(tastenname).collect();
        if !k.is_empty() {
            z.push_str(&k.join(" "));
            z.push_str(": ");
        }
        z.push_str(&g.wort);
    }
    z
}

// ---- what is painted once

/// a form of a sign, in units from the sign's top left
#[derive(Clone, Debug)]
pub enum Form {
    Flaeche(Vec<[f64; 2]>),
    /// a line through these points, so wide; shut or not
    Strich(Vec<[f64; 2]>, f64, bool),
    Kreis([f64; 2], f64),
}

fn zur_strecke(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let l = d[0] * d[0] + d[1] * d[1];
    let u = if l > 0.0 { ((q[0] * d[0] + q[1] * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    let r = [q[0] - u * d[0], q[1] - u * d[1]];
    sqrt(r[0] * r[0] + r[1] * r[1])
}

impl Form {
    /// how far a point is outside of it (inside: negative)
    fn weit(&self, p: [f64; 2]) -> f64 {
        let kreis = |m: &[f64; 2]| sqrt((p[0] - m[0]) * (p[0] - m[0]) + (p[1] - m[1]) * (p[1] - m[1]));
        match self {
            Form::Kreis(m, r) => kreis(m) - r,
            Form::Strich(l, b, zu) => {
                let mut d = l.windows(2).map(|w| zur_strecke(p, w[0], w[1])).fold(f64::MAX, f64::min);
                if let (true, Some(a), Some(e)) = (*zu, l.first(), l.last()) {
                    d = d.min(zur_strecke(p, *e, *a));
                }
                d - 0.5 * b
            }
            Form::Flaeche(l) => {
                let (mut d, mut drin) = (f64::MAX, false);
                for (i, a) in l.iter().enumerate() {
                    let b = l[(i + 1) % l.len()];
                    d = d.min(zur_strecke(p, *a, b));
                    if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                        drin = !drin;
                    }
                }
                if drin { -d } else { d }
            }
        }
    }
}

/// forms over one another as a picture of w x h units
fn malen(w: f64, h: f64, s: f64, formen: &[(Form, u32)]) -> Rc<Surface> {
    let (pw, ph) = (((w * s) as i32 + 1).max(1), ((h * s) as i32 + 1).max(1));
    let mut o = Surface::new(pw, ph, FMT_PARGB);
    let stride = o.stride as usize;
    for y in 0..ph as usize {
        for x in 0..pw as usize {
            let p = [(x as f64 + 0.5) / s, (y as f64 + 0.5) / s];
            let mut c = [0.0f64; 4];
            for (f, farbe) in formen {
                let deckt = (0.5 - f.weit(p) * s).clamp(0.0, 1.0) * f64::from(farbe >> 24) / 255.0;
                if deckt <= 0.0 {
                    continue;
                }
                for (k, v) in [farbe & 255, farbe >> 8 & 255, farbe >> 16 & 255, 255].into_iter().enumerate() {
                    c[k] = f64::from(v) * deckt + c[k] * (1.0 - deckt);
                }
            }
            if let Some(q) = o.px.get_mut(y * stride + 4 * x..y * stride + 4 * x + 4) {
                q.copy_from_slice(&c.map(|v| (v + 0.5) as u8));
            }
        }
    }
    Rc::new(o)
}

struct Gemalt {
    name: String,
    bild: Rc<Surface>,
    ver: u32,
    benutzt: u64,
}

/// what was painted, by its name (with its size in it)
#[derive(Default)]
pub struct Lager {
    da: Vec<Gemalt>,
    uhr: u64,
    ver: u32,
    /// (the group "hud") what a picture has: its plates and its texts, in their order
    pub misst: bool,
    pub gemessen: Vec<Gemessen>,
}

/// a plate or a text of a picture: left, top, width, height (units)
#[derive(Clone, Debug)]
pub enum Gemessen {
    Platte([f64; 4]),
    Schrift([f64; 4], String),
    /// a text that was cut off
    Gekuerzt(String),
}

impl Lager {
    /// once a frame: what nobody has used for a while goes
    pub fn neues_bild(&mut self) {
        self.gemessen.clear();
        self.uhr += 1;
        if self.uhr % 256 == 0 {
            let uhr = self.uhr;
            self.da.retain(|g| uhr - g.benutzt < 1200);
        }
    }

    fn hol(&mut self, name: &str, machen: impl FnOnce() -> Rc<Surface>) -> (Rc<Surface>, u32) {
        if let Some(g) = self.da.iter_mut().find(|g| g.name == name) {
            g.benutzt = self.uhr;
            return (g.bild.clone(), g.ver);
        }
        self.ver += 1;
        let bild = machen();
        self.da.push(Gemalt { name: String::from(name), bild: bild.clone(), ver: self.ver, benutzt: self.uhr });
        (bild, self.ver)
    }
}

// ---- drawing

pub struct Hud<'a> {
    pub ui: &'a mut Ui,
    pub m: Masz,
    pub lager: &'a mut Lager,
    /// the player has a pad in his hands: its buttons stand where the keys would
    pub pad: bool,
}

fn fx(v: f64) -> i32 {
    (v * 256.0) as i32
}

impl Hud<'_> {
    pub fn px(&self, v: f64) -> i32 {
        let p = v * self.m.s;
        (if p < 0.0 { p - 0.5 } else { p + 0.5 }) as i32
    }

    fn schriftgrad(&self, f: &Schrift) -> i32 {
        self.px(f.g).max(6)
    }

    /// how wide a text is (units)
    pub fn breit(&mut self, s: &str, f: Schrift) -> f64 {
        let px = self.schriftgrad(&f);
        self.ui.text.set_font(if f.fett { FONT_BOLD } else { FONT_REG }, px << 8);
        f64::from(self.ui.text.width(s)) / self.m.s
    }

    /// a text without a record for the scripts (its field, in pixels, comes back): part of something that tells its own
    pub fn stumm(&mut self, x: f64, y: f64, s: &str, f: Schrift) -> [i32; 4] {
        let px = self.schriftgrad(&f);
        let b = self.breit(s, f);
        let x = x - b * 0.5 * f64::from(f.anker);
        if self.lager.misst {
            self.lager.gemessen.push(Gemessen::Schrift([x, y - 0.72 * f.g, b, 0.74 * f.g], String::from(s)));
        }
        let (x0, y0) = (self.px(x), self.px(y));
        let font = (px as u32) << 16 | if f.fett { FONT_BOLD } else { FONT_REG };
        if f.rand {
            let r = ((1.1 * self.m.s) as i32).max(1);
            self.ui.draw_color(blass(0x900B_0D08, f64::from(f.farbe >> 24) / 255.0));
            for (dx, dy) in [(-r, 0), (r, 0), (0, -r), (0, r), (-r, -r), (r, r), (r, -r), (-r, r)] {
                self.ui.draw_text(x0 + dx, y0 + dy, s, font);
            }
        }
        self.ui.draw_color(f.farbe);
        self.ui.draw_text(x0, y0, s, font);
        [x0, y0 - px, self.px(b).max(1), px + px / 3]
    }

    /// what stands in a field, for the scripts and the screen readers
    pub fn sage(&mut self, feld: [i32; 4], s: &str) {
        self.ui.sem_rect(K_TEXT, 0, feld, Some(s), 0);
    }

    /// a text at (x, its base line y) -> how wide it is
    pub fn text(&mut self, x: f64, y: f64, s: &str, f: Schrift) -> f64 {
        let r = self.stumm(x, y, s, f);
        self.sage(r, s);
        f64::from(r[2]) / self.m.s
    }

    /// a text that has only so much room: smaller, not below what one can read
    pub fn text_in(&mut self, x: f64, y: f64, s: &str, platz: f64, f: Schrift) -> f64 {
        let g = self.passend(s, platz, f);
        if self.breit(s, g) > platz + 0.5 {
            // (it does not even fit then: cut, and the whole of it told)
            if self.lager.misst {
                self.lager.gemessen.push(Gemessen::Gekuerzt(String::from(s)));
            }
            let mut kurz = String::from(s);
            while kurz.pop().is_some() && self.breit(&format!("{}…", kurz.trim_end()), g) > platz {}
            let r = self.stumm(x, y, &format!("{}…", kurz.trim_end()), g);
            self.sage(r, s);
            return f64::from(r[2]) / self.m.s;
        }
        self.text(x, y, s, g)
    }

    /// the writing with which a text finds room
    pub fn passend(&mut self, s: &str, platz: f64, f: Schrift) -> Schrift {
        let mut f = f;
        while f.g > KLEINSTE && self.breit(s, f) > platz {
            f.g = (f.g - 0.5).max(KLEINSTE);
        }
        f
    }

    /// a text broken into lines that are at most so wide
    pub fn umbruch(&mut self, s: &str, platz: f64, f: Schrift) -> Vec<String> {
        let mut zeilen: Vec<String> = Vec::new();
        let mut z = String::new();
        for w in s.split(' ') {
            let neu = if z.is_empty() { String::from(w) } else { format!("{z} {w}") };
            if !z.is_empty() && self.breit(&neu, f) > platz {
                // (a dot between two things goes with the break)
                if z.ends_with('·') {
                    z.truncate(z.trim_end_matches(['·', ' ']).len());
                }
                zeilen.push(core::mem::replace(&mut z, String::from(if w == "·" { "" } else { w })));
            } else {
                z = neu;
            }
        }
        if !z.is_empty() {
            zeilen.push(z);
        }
        zeilen
    }

    pub fn rechteck(&mut self, x: f64, y: f64, b: f64, h: f64, farbe: u32) {
        let (x0, y0, x1, y1) = (self.px(x), self.px(y), self.px(x + b), self.px(y + h));
        if x1 > x0 && y1 > y0 {
            self.ui.draw_color(farbe);
            self.ui.draw_rect(x0, y0, x1 - x0, y1 - y0);
        }
    }

    /// a line as wide as one pixel at least
    pub fn leiste(&mut self, x: f64, y: f64, b: f64) {
        let h = (1.5 * self.m.s).max(1.0) / self.m.s;
        self.rechteck(x, y, b, h, 0x5A00_0000 | RAND);
    }

    /// a filled bar in its groove
    pub fn balken(&mut self, x: f64, y: f64, b: f64, h: f64, anteil: f64, farbe: u32) {
        self.rechteck(x, y, b, h, 0x9900_0000);
        self.rechteck(x, y, b * anteil.clamp(0.0, 1.0), h, farbe);
    }

    /// a dark plate, its corners `ecken` cut, so strong
    pub fn platte(&mut self, x: f64, y: f64, b: f64, h: f64, ecken: u8, deckt: f64) {
        if self.lager.misst {
            self.lager.gemessen.push(Gemessen::Platte([x, y, b, h]));
        }
        let (x0, y0, x1, y1) = (self.px(x), self.px(y), self.px(x + b), self.px(y + h));
        let (b, h) = (x1 - x0, y1 - y0);
        let c = self.px(FASE).min(b / 2).min(h / 2).max(0);
        let d = ((1.5 * self.m.s) as i32).max(1);
        let fuell = ((deckt * 255.0 + 0.5) as u32) << 24 | PLATTE;
        // (the edge weaker where the plate is)
        let rand = ((0.55 * 255.0 * (deckt / 0.8).min(1.0)) as u32) << 24 | RAND;
        let ecke = |e: u8| if ecken & e != 0 { c } else { 0 };
        self.ui.draw_color(fuell);
        for (oben, l, r) in [(true, OL, OR), (false, UL, UR)] {
            let (l, r) = (ecke(l), ecke(r));
            if c > 0 {
                self.ui.draw_rect(x0 + l, if oben { y0 } else { y1 - c }, b - l - r, c);
            }
        }
        if h > 2 * c {
            self.ui.draw_rect(x0, y0 + c, b, h - 2 * c);
        }
        for (e, ex, ey) in [(OL, x0, y0), (OR, x1 - c, y0), (UR, x1 - c, y1 - c), (UL, x0, y1 - c)] {
            if ecken & e == 0 || c == 0 {
                continue;
            }
            let (bild, ver) = self.lager.hol(&format!("ecke {e} {c} {d} {fuell:x}"), || ecke_malen(c, d, e, fuell, rand));
            self.ui.draw_image(&bild, ver, ex, ey, c, c);
        }
        self.ui.draw_color(rand);
        self.ui.draw_rect(x0 + ecke(OL), y0, b - ecke(OL) - ecke(OR), d);
        self.ui.draw_rect(x0 + ecke(UL), y1 - d, b - ecke(UL) - ecke(UR), d);
        self.ui.draw_rect(x0, y0 + ecke(OL).max(d), d, h - ecke(OL).max(d) - ecke(UL).max(d));
        self.ui.draw_rect(x1 - d, y0 + ecke(OR).max(d), d, h - ecke(OR).max(d) - ecke(UR).max(d));
    }

    /// a sign made of forms, w x h units, its top left at (x, y); `name` says which it is
    pub fn zeichen(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str, formen: impl FnOnce() -> Vec<(Form, u32)>) {
        let s = self.m.s;
        let (bild, ver) = self.lager.hol(&format!("{name} {w:.1} {h:.1} {s:.3}"), || malen(w, h, s, &formen()));
        let (x, y) = (self.px(x), self.px(y));
        self.ui.draw_image(&bild, ver, x, y, bild.w, bild.h);
    }

    // ---- over the picture

    pub fn linie(&mut self, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
        let s = self.m.s;
        self.ui.draw_color(farbe);
        self.ui.draw_line(fx(a[0] * s), fx(a[1] * s), fx(b[0] * s), fx(b[1] * s), fx(breit * s));
    }

    pub fn kreis(&mut self, m: [f64; 2], r: f64, dick: f64, farbe: u32) {
        let s = self.m.s;
        self.ui.draw_color(farbe);
        self.ui.draw_circle(fx(m[0] * s), fx(m[1] * s), fx(r * s), fx(dick * s));
    }

    /// lines with a dark edge: seen before the sky and in the forest
    pub fn striche(&mut self, l: &[([f64; 2], [f64; 2])], breit: f64, farbe: u32) {
        let k = f64::from(farbe >> 24) / 255.0;
        for (a, b) in l {
            self.linie(*a, *b, breit + 3.0, blass(0xA80B_0D08, k));
        }
        for (a, b) in l {
            self.linie(*a, *b, breit, farbe);
        }
    }

    pub fn strich(&mut self, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
        self.striche(&[(a, b)], breit, farbe);
    }

    pub fn ring(&mut self, m: [f64; 2], r: f64, breit: f64, farbe: u32) {
        self.kreis(m, r, breit + 3.0, blass(0xA80B_0D08, f64::from(farbe >> 24) / 255.0));
        self.kreis(m, r, breit, farbe);
    }

    pub fn punkt(&mut self, m: [f64; 2], r: f64, farbe: u32) {
        self.kreis(m, r + 1.2, 0.0, 0xD014_170F);
        self.kreis(m, r, 0.0, farbe);
    }

    /// the four corners of a box, each side open in its middle by `offen` (0 .. 1)
    pub fn kasten(&mut self, m: [f64; 2], r: f64, offen: f64, breit: f64, farbe: u32) {
        let l = r * (1.0 - offen);
        let mut v = Vec::with_capacity(8);
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let c = [m[0] + sx * r, m[1] + sy * r];
            v.push((c, [c[0] - sx * l, c[1]]));
            v.push((c, [c[0], c[1] - sy * l]));
        }
        self.striche(&v, breit, farbe);
    }

    /// the hand's cross: four lines with a gap, a small dot in the middle
    pub fn kreuz(&mut self, m: [f64; 2], innen: f64, aussen: f64) {
        let v: Vec<_> = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].map(|(x, y): (f64, f64)| ([m[0] + x * innen, m[1] + y * innen], [m[0] + x * aussen, m[1] + y * aussen])).to_vec();
        self.striche(&v, 2.4, HELL);
        self.punkt(m, 2.4, GELB);
    }

    /// what a mark in the picture means, on a small plate
    pub fn schild(&mut self, x: f64, y: f64, s: &str, farbe: u32) {
        let f = Schrift::neu(16.0, farbe).fett().mitte();
        let b = self.breit(s, f) + 16.0;
        self.rechteck(x - 0.5 * b, y, b, 24.0, 0xE017_1A12);
        self.text(x, y + 17.5, s, f);
    }

    // ---- signs

    /// a warning's triangle, h high
    pub fn warnzeichen(&mut self, x: f64, y: f64, h: f64, farbe: u32) {
        self.zeichen(x, y, h * 1.2, h * 1.08, &format!("warn {farbe:x}"), || {
            let (b, m) = (h * 1.16, h * 0.58);
            alloc::vec![
                (Form::Flaeche(alloc::vec![[h * 0.06, h], [m, h * 0.05], [b - h * 0.06, h]]), farbe),
                (Form::Strich(alloc::vec![[h * 0.06, h], [m, h * 0.05], [b - h * 0.06, h]], h * 0.10, true), farbe),
                (Form::Strich(alloc::vec![[m, h * 0.38], [m, h * 0.66]], h * 0.11, false), DUNKEL),
                (Form::Kreis([m, h * 0.84], h * 0.065), DUNKEL),
            ]
        });
    }

    /// the other side: a diamond, `r` from its middle to a corner
    pub fn raute(&mut self, m: [f64; 2], r: f64, farbe: u32) {
        let k = r + 1.0;
        self.zeichen(m[0] - k, m[1] - k, 2.0 * k, 2.0 * k, &format!("raute {farbe:x}"), || {
            let l = |r: f64| alloc::vec![[k, k - r], [k + r, k], [k, k + r], [k - r, k]];
            alloc::vec![(Form::Flaeche(l(r + 0.8)), DUNKEL), (Form::Flaeche(l(r - 0.8)), farbe)]
        });
    }

    /// one's own side: a square
    pub fn quadrat(&mut self, m: [f64; 2], r: f64, farbe: u32) {
        self.rechteck(m[0] - r - 1.0, m[1] - r - 1.0, 2.0 * r + 2.0, 2.0 * r + 2.0, blass(DUNKEL, f64::from(farbe >> 24) / 255.0));
        self.rechteck(m[0] - r, m[1] - r, 2.0 * r, 2.0 * r, farbe);
    }

    /// an arrow that shows a direction (radians, clockwise, 0 up)
    pub fn pfeil(&mut self, m: [f64; 2], r: f64, winkel: f64, farbe: u32) {
        // (as many pictures as one tells apart)
        let n = 90.0;
        let k = (winkel / core::f64::consts::TAU * n + if winkel < 0.0 { -0.5 } else { 0.5 }) as i64;
        let k = k.rem_euclid(n as i64);
        let q = 1.6 * r;
        self.zeichen(m[0] - q, m[1] - q, 2.0 * q, 2.0 * q, &format!("pfeil {k} {farbe:x}"), || {
            let (s, c) = sincos(k as f64 / n * core::f64::consts::TAU);
            let p = |x: f64, y: f64| [q + r * (x * c - y * s), q + r * (x * s + y * c)];
            let l = alloc::vec![p(0.0, -1.25), p(0.92, 1.0), p(0.0, 0.45), p(-0.92, 1.0)];
            alloc::vec![(Form::Strich(l.clone(), 0.42 * r, true), DUNKEL), (Form::Flaeche(l), farbe)]
        });
    }

    /// a pin whose tip is at (x, y)
    pub fn nadel(&mut self, x: f64, y: f64, farbe: u32) {
        self.zeichen(x - 13.0, y - 32.0, 26.0, 34.0, &format!("nadel {farbe:x}"), || {
            let l = alloc::vec![[4.2, 17.0], [13.0, 32.0], [21.8, 17.0]];
            alloc::vec![
                (Form::Kreis([13.0, 12.5], 11.8), DUNKEL),
                (Form::Strich(l.clone(), 2.6, true), DUNKEL),
                (Form::Kreis([13.0, 12.5], 10.0), farbe),
                (Form::Flaeche(l), farbe),
                (Form::Kreis([13.0, 12.5], 3.6), DUNKEL),
            ]
        });
    }

    /// done, right: a tick
    pub fn haken(&mut self, x: f64, y: f64, farbe: u32) {
        self.zeichen(x, y, 26.0, 20.0, &format!("haken {farbe:x}"), || alloc::vec![(Form::Strich(alloc::vec![[3.0, 10.0], [10.0, 17.0], [23.0, 3.0]], 3.6, false), farbe)]);
    }

    // ---- keys

    fn ist_maus(k: &str) -> bool {
        k.starts_with("maus")
    }

    /// how wide a key is at this height
    pub fn taste_breit(&mut self, k: &str, h: f64) -> f64 {
        if Hud::ist_maus(k) {
            return h * 0.74;
        }
        if k == "…" {
            return 0.7 * h;
        }
        if k.starts_with("kreuz") || self.pad && matches!(k, "A" | "B" | "X" | "Y") {
            return h;
        }
        let s = beschriftung(k);
        (self.breit(&s, Schrift::neu(h * 0.62, DUNKEL).fett()) + h * 0.56).max(h)
    }

    /// a key, the mouse or a pad's button beside a line of writing whose base line is y -> how wide it is.  `pad`: it is one of the pad's
    fn taste(&mut self, x: f64, y: f64, k: &str, h: f64, pad: bool) -> f64 {
        let (mitte, oben) = (y - 0.27 * h, y - 0.77 * h);
        let b = self.taste_breit(k, h);
        if Hud::ist_maus(k) {
            let art = String::from(k);
            self.zeichen(x, oben, b + 1.0, h + 1.0, k, move || {
                let r = 0.5 * b;
                let mut l = alloc::vec![(Form::Strich(alloc::vec![[r, r], [r, h - r]], b, false), TASTE)];
                let knopf = |von: f64, bis: f64| {
                    let mut p = Vec::new();
                    for i in 0..=8 {
                        let (s, c) = sincos(core::f64::consts::PI * (von + (bis - von) * f64::from(i) / 8.0));
                        p.push([r - r * c, r - r * s]);
                    }
                    p
                };
                if art == "maus-l" || art == "maus-r" {
                    let (a, c) = if art == "maus-l" { (0.0, 0.5) } else { (0.5, 1.0) };
                    let mut p = knopf(a, c);
                    p.extend(if a == 0.0 { [[r, 0.46 * h], [0.0, 0.46 * h]] } else { [[b, 0.46 * h], [r, 0.46 * h]] });
                    l.push((Form::Flaeche(p), 0xFFD9_822B));
                }
                if art == "maus-rad" {
                    l.push((Form::Strich(alloc::vec![[r, 0.18 * h], [r, 0.40 * h]], 0.24 * b, false), 0xFFD9_822B));
                } else if art != "maus" {
                    l.push((Form::Strich(alloc::vec![[r, 0.0], [r, 0.46 * h]], 1.4, false), DUNKEL));
                }
                if art == "maus" {
                    // (the mouse moved: small arrows on it)
                    l.push((Form::Strich(alloc::vec![[0.30 * b, 0.42 * h], [0.70 * b, 0.42 * h]], 1.6, false), DUNKEL));
                    l.push((Form::Strich(alloc::vec![[r, 0.28 * h], [r, 0.56 * h]], 1.6, false), DUNKEL));
                } else {
                    l.push((Form::Strich(alloc::vec![[0.06 * b, 0.46 * h], [0.94 * b, 0.46 * h]], 1.4, false), DUNKEL));
                }
                l
            });
            return b;
        }
        if let Some(wohin) = k.strip_prefix("kreuz-") {
            let v = wohin != "h";
            let nur_ab = wohin == "u";
            self.zeichen(x, oben, h + 1.0, h + 1.0, k, move || {
                let (m, d) = (0.5 * h, 0.30 * h);
                let arm = |a: [f64; 2], b: [f64; 2]| Form::Strich(alloc::vec![a, b], d, false);
                let mut l = alloc::vec![(arm([0.16 * h, m], [0.84 * h, m]), LEISE), (arm([m, 0.16 * h], [m, 0.84 * h]), LEISE)];
                for (an, a, b) in [(v && !nur_ab, [m, 0.16 * h], [m, 0.30 * h]), (v, [m, 0.70 * h], [m, 0.84 * h]), (!v, [0.16 * h, m], [0.30 * h, m]), (!v, [0.70 * h, m], [0.84 * h, m])] {
                    if an {
                        l.push((arm(a, b), GELB));
                    }
                }
                l
            });
            return b;
        }
        if pad {
            let farbe = match k {
                "A" => Some(0xFF7C_C152),
                "B" => Some(0xFFE9_604A),
                "X" => Some(0xFF5B_9BE8),
                "Y" => Some(0xFFEB_BE3C),
                _ => None,
            };
            if let Some(f) = farbe {
                self.kreis([x + 0.5 * h, mitte], 0.5 * h, 0.0, f);
                self.kreis([x + 0.5 * h, mitte], 0.5 * h - 2.4, 0.0, DUNKEL);
                self.stumm(x + 0.5 * h, mitte + 0.23 * h, k, Schrift::neu(h * 0.64, f).fett().mitte());
                return b;
            }
            let s = beschriftung(k);
            let r = self.px(0.36 * h);
            let feld = [self.px(x), self.px(oben), self.px(b), self.px(h)];
            self.ui.draw_color(HELL);
            self.ui.draw_rrect(feld[0], feld[1], feld[2], feld[3], r);
            let d = self.px(1.8).max(1);
            self.ui.draw_color(DUNKEL);
            self.ui.draw_rrect(feld[0] + d, feld[1] + d, feld[2] - 2 * d, feld[3] - 2 * d, (r - d).max(1));
            self.stumm(x + 0.5 * b, mitte + 0.20 * h, &s, Schrift::neu(h * 0.56, HELL).fett().mitte());
            return b;
        }
        let s = beschriftung(k);
        let r = self.px(4.0).max(2);
        let feld = [self.px(x), self.px(oben), self.px(b), self.px(h)];
        self.ui.draw_color(TASTE_UNTEN);
        self.ui.draw_rrect(feld[0], feld[1], feld[2], feld[3], r);
        self.ui.draw_color(TASTE);
        self.ui.draw_rrect(feld[0], feld[1], feld[2], feld[3] - self.px(3.0).max(2), r);
        self.stumm(x + 0.5 * b, mitte + 0.17 * h, &s, Schrift::neu(h * 0.62, DUNKEL).fett().mitte());
        b
    }

    /// the keys of a grip side by side, without its word -> how wide
    pub fn tasten(&mut self, x: f64, y: f64, g: &Griff, h: f64) -> f64 {
        let pad = self.pad && !g.pad.is_empty();
        self.tasten_von(x, y, if pad { g.pad } else { g.tasten }, h, pad)
    }

    /// keys side by side: those of the keyboard or (`pad`) the pad's
    pub fn tasten_von(&mut self, x: f64, y: f64, tasten: &str, h: f64, pad: bool) -> f64 {
        let vorher = core::mem::replace(&mut self.pad, pad);
        let mut b = 0.0;
        for k in tasten.split(' ').filter(|k| !k.is_empty()) {
            if b > 0.0 {
                b += 4.0;
            }
            b += if k == "…" {
                self.stumm(x + b, y, k, Schrift::neu(0.62 * h, HELL));
                0.7 * h
            } else {
                self.taste(x + b, y, k, h, pad)
            };
        }
        self.pad = vorher;
        b
    }

    pub fn tasten_breite(&mut self, g: &Griff, h: f64) -> f64 {
        let pad = self.pad && !g.pad.is_empty();
        let vorher = core::mem::replace(&mut self.pad, pad);
        let mut b = 0.0;
        for k in g.zeichen(pad).split(' ').filter(|k| !k.is_empty()) {
            b += self.taste_breit(k, h) + if b > 0.0 { 4.0 } else { 0.0 };
        }
        self.pad = vorher;
        b
    }

    /// how wide a line of keys and words is
    pub fn griffe_breit(&mut self, griffe: &[Griff], f: Schrift) -> f64 {
        let h = 1.42 * f.g;
        let mut b = 0.0;
        for (i, g) in griffe.iter().enumerate() {
            if i > 0 {
                b += 1.25 * f.g;
            }
            let k = self.tasten_breite(g, h);
            b += k + if k > 0.0 && !g.wort.is_empty() { 0.42 * f.g } else { 0.0 } + self.breit(&g.wort, f);
        }
        b
    }

    /// a line of keys and words, its base line at y -> how wide.  `name`: what the scripts read (None: as one would say it)
    pub fn griffe(&mut self, x: f64, y: f64, griffe: &[Griff], f: Schrift, name: Option<&str>) -> f64 {
        let feld = self.griffe_stumm(x, y, griffe, f);
        match name {
            Some(n) => self.sage(feld, n),
            None => {
                let s = satz(griffe, self.pad);
                self.sage(feld, &s);
            }
        }
        f64::from(feld[2]) / self.m.s
    }

    /// the same without a record -> its rectangle (px)
    pub fn griffe_stumm(&mut self, x: f64, y: f64, griffe: &[Griff], f: Schrift) -> [i32; 4] {
        let h = 1.42 * f.g;
        let ganz = self.griffe_breit(griffe, f);
        let x0 = x - 0.5 * ganz * f64::from(f.anker);
        let links = Schrift { anker: 0, ..f };
        let mut b = 0.0;
        for (i, g) in griffe.iter().enumerate() {
            if i > 0 {
                b += 1.25 * f.g;
            }
            let k = self.tasten(x0 + b, y, g, h);
            b += k + if k > 0.0 && !g.wort.is_empty() { 0.42 * f.g } else { 0.0 };
            self.stumm(x0 + b, y, &g.wort, links);
            b += self.breit(&g.wort, links);
        }
        [self.px(x0), self.px(y - h), self.px(ganz), self.px(1.3 * h)]
    }
}

/// a cut corner of c x c pixels: what is left of the plate, along the cut its edge
fn ecke_malen(c: i32, d: i32, e: u8, fuell: u32, rand: u32) -> Rc<Surface> {
    let mut o = Surface::new(c, c, FMT_PARGB);
    let stride = o.stride as usize;
    let n = c as usize;
    for y in 0..n {
        for x in 0..n {
            // (as the corner at the top left)
            let (u, v) = (if e == OR || e == UR { n - 1 - x } else { x }, if e == UL || e == UR { n - 1 - y } else { y });
            let innen = (u as f64 + v as f64 + 1.0 - f64::from(c)) * core::f64::consts::FRAC_1_SQRT_2;
            let deckt = (innen + 0.5).clamp(0.0, 1.0);
            let strich = deckt * (f64::from(d) - innen + 0.5).clamp(0.0, 1.0);
            let (fa, ra) = (f64::from(fuell >> 24) / 255.0 * deckt, f64::from(rand >> 24) / 255.0 * strich);
            let q: [u8; 4] = core::array::from_fn(|k| {
                let von = |f: u32| if k == 3 { 255.0 } else { f64::from(f >> (8 * k) & 255) };
                (von(rand) * ra + von(fuell) * fa * (1.0 - ra) + 0.5) as u8
            });
            if let Some(p) = o.px.get_mut(y * stride + 4 * x..y * stride + 4 * x + 4) {
                p.copy_from_slice(&q);
            }
        }
    }
    Rc::new(o)
}
