// hud_mini -- (Munster) the small pictures of the display: a vehicle from above with what of it is hurt, a weapon or a load from the side
//
// They are drawn from the models themselves (fertig.cell, the same file the picture has), so a new kind has its picture without a list to put
// it on.  A model is read once more, on a thread, when its picture is wanted for the first time; what stays of it are a few small pictures of
// brightness, none of its triangles.
//
//   Quelle      which model, how its groups are put together
//   Modellbild  its hull, turret and rotors from above, all of it from the side, each in some sizes
//   Bilder      the ones wanted so far; oben() puts hull, turret and damage together as they stand now, seite() is one picture

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{An, Antrieb, Bauart, ACHSEN};
use game2_core::flug::{heckrotor_iso, rotor_iso};
use game2_core::handwaffen::Handwaffe;
use game2_core::panzer::{gelenk_iso, kettenweg, rohr_iso, turm_iso};
use gfx::{Surface, FMT_PARGB};
use physics::math::{sincos, sqrt};
use physics::{Iso, Quat, Vec3};
use rt::sync::SpinLock;

use crate::fuhrpark::{Fertig, Lader};
use crate::welt::Welt;

/// which model a picture is made of
#[derive(Clone)]
pub enum Quelle {
    Fahrzeug(Arc<Bauart>),
    Waffe(Handwaffe),
    /// a pallet, a box: as the file has it
    Ding(&'static str),
}

impl Quelle {
    fn name(&self) -> String {
        match self {
            Quelle::Fahrzeug(b) => String::from(b.art.datei()),
            Quelle::Waffe(w) => alloc::format!("munster_waffe_{}", w.datei),
            Quelle::Ding(n) => String::from(*n),
        }
    }
}

/// the picture's pixels a metre at most, its size at most (px)
const FEIN: f64 = 300.0;
const HOCH: f64 = 440.0;
/// a pixel is made of so many squared
const FACH: usize = 3;

struct Dreieck {
    p: [[f64; 3]; 3],
    n: [f64; 3],
    grund: f64,
}

/// a model seen along an axis: brightness and cover per pixel
#[derive(Clone, Debug, PartialEq)]
pub struct Ansicht {
    pub w: usize,
    pub h: usize,
    /// pixels a metre, the metres of its left and top edge
    pub s: f64,
    pub links: f64,
    pub oben: f64,
    pub px: Vec<[u8; 2]>,
}

impl Ansicht {
    /// brightness and cover (0 .. 1) at a place (m), brightness already times the cover
    fn probe(&self, u: f64, v: f64) -> [f64; 2] {
        let (x, y) = ((u - self.links) * self.s - 0.5, (v - self.oben) * self.s - 0.5);
        if x < -1.0 || y < -1.0 || x > self.w as f64 || y > self.h as f64 {
            return [0.0; 2];
        }
        let (x0, y0) = ((x + 1.0) as i64 - 1, (y + 1.0) as i64 - 1);
        let (a, b) = (x - x0 as f64, y - y0 as f64);
        let q = |i: i64, k: i64| -> [f64; 2] {
            if i < 0 || k < 0 || i >= self.w as i64 || k >= self.h as i64 {
                return [0.0; 2];
            }
            self.px.get(k as usize * self.w + i as usize).map_or([0.0; 2], |p| [f64::from(p[0]) / 255.0, f64::from(p[1]) / 255.0])
        };
        let mut o = [0.0; 2];
        for (p, g) in [(q(x0, y0), (1.0 - a) * (1.0 - b)), (q(x0 + 1, y0), a * (1.0 - b)), (q(x0, y0 + 1), (1.0 - a) * b), (q(x0 + 1, y0 + 1), a * b)] {
            o[0] += p[0] * p[1] * g;
            o[1] += p[1] * g;
        }
        o
    }

    /// half as large
    fn halb(&self) -> Ansicht {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let (mut hell, mut deckt) = (0u32, 0u32);
                for (i, k) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if 2 * x + i < self.w && 2 * y + k < self.h {
                        let p = self.px[(2 * y + k) * self.w + 2 * x + i];
                        hell += u32::from(p[0]) * u32::from(p[1]);
                        deckt += u32::from(p[1]);
                    }
                }
                px.push([hell.checked_div(deckt).unwrap_or(0) as u8, (deckt / 4) as u8]);
            }
        }
        Ansicht { w, h, s: 0.5 * self.s, links: self.links, oben: self.oben, px }
    }
}

type Stufen = Vec<Ansicht>;

/// the size a picture is taken from: the smallest that is not coarser than what is wanted
fn stufe(l: &Stufen, s: f64) -> Option<&Ansicht> {
    l.iter().rev().find(|a| a.s >= 0.9 * s).or(l.first())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Modellbild {
    pub wanne: Stufen,
    pub turm: Stufen,
    pub rotor: Stufen,
    pub seite: Stufen,
    /// what the hull (and the turret as it is built) covers from above: left, front, right, back (m; -x is right, +z the front)
    pub feld: [f64; 4],
}

/// a model's parts by where they belong in the picture
#[derive(Default)]
struct Haufen {
    wanne: Vec<Dreieck>,
    turm: Vec<Dreieck>,
    rotor: Vec<Dreieck>,
}

fn grundton(stoff: &str) -> f64 {
    let hat = |l: &[&str]| l.iter().any(|w| stoff.contains(w));
    if hat(&["glas", "optik", "bild", "linse"]) {
        0.22
    } else if hat(&["gummi", "kette", "dunkel", "russ", "schwarz", "scheibe", "reifen"]) {
        0.42
    } else if hat(&["stahl", "blank"]) || stoff.starts_with("vorlage_") && stoff.ends_with("_b") {
        0.60
    } else {
        0.78
    }
}

fn dazu(z: &mut Vec<Dreieck>, f: &Fertig, gruppe: Option<&str>, i: &Iso) {
    f.je_dreieck(gruppe, &mut |stoff, p, n| {
        let v = |a: [f32; 3]| Vec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]));
        z.push(Dreieck { p: p.map(|a| i.transform_point(v(a)).to_array()), n: i.rot.rotate(v(n)).to_array(), grund: grundton(stoff) });
    });
}

/// a joint hangs on the turret
fn am_turm(b: &Bauart, an: An) -> bool {
    match an {
        An::Wanne => false,
        An::Turm | An::Rohr => true,
        An::Gelenk(k) => b.gelenke.get(k).is_some_and(|g| am_turm(b, g.an)),
    }
}

/// a vehicle put together as it stands: its turret ahead, everything that moves where it rests (as bild_panzer.rs does it in the world)
fn fahrzeug(b: &Bauart, f: &Fertig) -> Haufen {
    let mut h = Haufen::default();
    let l = Iso::IDENTITY;
    let turm = turm_iso(b, &l, 0.0);
    let rohr = turm.mul(&rohr_iso(b, 0.0));
    for g in ["wanne", "rumpf"] {
        dazu(&mut h.wanne, f, Some(g), &l);
    }
    dazu(&mut h.turm, f, Some("turm"), &turm);
    dazu(&mut h.turm, f, Some("rohr"), &rohr);
    dazu(&mut h.turm, f, Some("lauf"), &rohr);
    let (angel, gier, _) = b.luke;
    let deckel = turm.mul(&Iso::new(angel, Quat::from_axis_angle(Vec3::Y, gier)));
    dazu(if b.luke_fest { &mut h.wanne } else { &mut h.turm }, f, Some("luke"), &deckel);
    for (k, g) in b.gelenke.iter().enumerate() {
        let i = gelenk_iso(b, &l, 0.0, 0.0, &[], k);
        dazu(if am_turm(b, g.an) { &mut h.turm } else { &mut h.wanne }, f, Some(&alloc::format!("gelenk {}", g.name)), &i);
    }
    let an = |p: &Vec3| game2_core::panzer::an_iso(b, &l, 0.0, 0.0, &[], b.raketen_an).mul(&Iso::at(*p));
    for p in &b.raketen {
        dazu(if am_turm(b, b.raketen_an) { &mut h.turm } else { &mut h.wanne }, f, Some("rakete"), &an(p));
    }
    let wende = Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI));
    for k in 0..2 {
        let seite = if k == 0 { 1.0 } else { -1.0 };
        let an = |x: f64, y: f64, z: f64| {
            let i = Iso::at(Vec3::new(seite * x, y, z));
            if k == 0 { i } else { i.mul(&wende) }
        };
        for i in 0..b.raeder.min(b.achsen.len()) {
            let r = if b.rad[i] == 1 { b.luft.as_ref().map_or(b.rolle_r, |f| f.rolle_r_b) } else { b.rolle_r };
            let x = if b.antrieb == Antrieb::Kette { b.spur } else { b.spur_je[i] };
            if k == 1 && b.antrieb == Antrieb::Luft && x == 0.0 {
                continue;
            }
            dazu(&mut h.wanne, f, Some(if b.rad[i] == 0 { "laufrad a" } else { "laufrad b" }), &an(x, b.rolle_y - b.rolle_r + r, b.achsen[i]));
        }
        if b.antrieb == Antrieb::Kette {
            dazu(&mut h.wanne, f, Some("treibrad"), &an(b.spur, b.trieb[1], b.trieb[0]));
            dazu(&mut h.wanne, f, Some("leitrad"), &an(b.spur, b.leit[1], b.leit[0]));
            for p in &b.stuetz {
                dazu(&mut h.wanne, f, Some("stuetzrolle"), &an(b.spur, p[1], p[0]));
            }
            let mut glieder = Vec::new();
            kettenweg(b, &[0.0; ACHSEN]).glieder(0.0, 0.0, &mut glieder);
            for p in &glieder {
                dazu(&mut h.wanne, f, Some("kette"), &Iso::new(Vec3::new(seite * b.spur, p[1], p[0]), Quat::from_axis_angle(Vec3::X, -p[2])));
            }
        }
    }
    if let Some(luft) = &b.luft {
        if let Some(j) = &luft.jet {
            for x in &j.lasten {
                dazu(&mut h.wanne, f, Some(&x.gruppe), &Iso::at(x.ort));
            }
        } else {
            for (k, g) in ["rotor 1", "rotor 2"].into_iter().enumerate() {
                if k == 0 || luft.rotor_2.is_some() {
                    dazu(&mut h.rotor, f, Some(g), &rotor_iso(b, k, 0.4));
                }
            }
            if let Some(i) = heckrotor_iso(b, 0.3) {
                dazu(&mut h.wanne, f, Some("heckrotor"), &i);
            }
        }
    }
    h
}

/// triangles seen along an axis; `achse`: a point -> right, down, towards the eye
fn sehen(teile: &[&[Dreieck]], achse: fn([f64; 3]) -> [f64; 3]) -> Stufen {
    let alle = || teile.iter().flat_map(|t| t.iter());
    let mut r = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for d in alle() {
        for p in d.p.map(achse) {
            r = [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])];
        }
    }
    if r[0] >= r[2] || r[1] >= r[3] {
        return Vec::new();
    }
    let (b, h) = (r[2] - r[0], r[3] - r[1]);
    let s = (HOCH / b.max(h)).min(FEIN);
    let luft = 1.5 / s;
    let (links, oben) = (r[0] - luft, r[1] - luft);
    let (w, hh) = (((b + 2.0 * luft) * s) as usize + 1, ((h + 2.0 * luft) * s) as usize + 1);
    let (gw, gh, gs) = (w * FACH, hh * FACH, s * FACH as f64);
    let mut tief = alloc::vec![f32::MIN; gw * gh];
    let mut hell = alloc::vec![0.0f32; gw * gh];
    for d in alle() {
        let p = d.p.map(achse).map(|q| [(q[0] - links) * gs, (q[1] - oben) * gs, q[2]]);
        let ar = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if ar.abs() < 1e-6 {
            continue;
        }
        let n = achse(d.n);
        // (the light from the top left, from before)
        let licht = d.grund * (0.42 + 0.62 * (0.80 * n[2] - 0.42 * n[0] - 0.42 * n[1]).max(0.0));
        let grenze = |k: usize, bis: usize| {
            let (a, c) = (p[0][k].min(p[1][k]).min(p[2][k]), p[0][k].max(p[1][k]).max(p[2][k]));
            (a.max(0.0) as usize, ((c + 1.0).max(0.0) as usize).min(bis - 1))
        };
        let ((x0, x1), (y0, y1)) = (grenze(0, gw), grenze(1, gh));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w1 = ((px - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (py - p[0][1])) / ar;
                let w2 = ((p[1][0] - p[0][0]) * (py - p[0][1]) - (px - p[0][0]) * (p[1][1] - p[0][1])) / ar;
                let w0 = 1.0 - w1 - w2;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let z = (w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2]) as f32;
                let i = y * gw + x;
                if z > tief[i] {
                    tief[i] = z;
                    hell[i] = licht as f32;
                }
            }
        }
    }
    // (where something stands higher beside it a dark line and a soft shade)
    let weit = |m: f64| ((gs * m + 0.5) as i64).max(1);
    let (nah, fern) = (weit(0.022).min(5), weit(0.10).min(14));
    let hoehe = |x: i64, y: i64| if x >= 0 && y >= 0 && x < gw as i64 && y < gh as i64 { tief[y as usize * gw + x as usize] } else { f32::MIN };
    let schatten = |x: usize, y: usize| -> f32 {
        let hier = tief[y * gw + x];
        let mut f = 1.0f32;
        for (dx, dy) in [(10, 0), (-10, 0), (0, 10), (0, -10), (7, 7), (-7, 7), (7, -7), (-7, -7)] {
            if hoehe(x as i64 + dx * nah / 10, y as i64 + dy * nah / 10) - hier > 0.06 {
                f = f.min(0.45);
            }
            if hoehe(x as i64 + dx * fern / 10, y as i64 + dy * fern / 10) - hier > 0.08 {
                f *= 0.93;
            }
        }
        f
    };
    let mut px = Vec::with_capacity(w * hh);
    for y in 0..hh {
        for x in 0..w {
            let (mut summe, mut n) = (0.0f32, 0u32);
            for k in 0..FACH {
                for i in 0..FACH {
                    let (gx, gy) = (x * FACH + i, y * FACH + k);
                    if tief[gy * gw + gx] > f32::MIN {
                        summe += hell[gy * gw + gx] * schatten(gx, gy);
                        n += 1;
                    }
                }
            }
            let v = if n > 0 { summe / n as f32 } else { 0.0 };
            px.push([(v * 300.0).min(255.0) as u8, (n * 255 / (FACH * FACH) as u32) as u8]);
        }
    }
    let mut stufen = alloc::vec![Ansicht { w, h: hh, s, links, oben, px }];
    for _ in 0..3 {
        if let Some(a) = stufen.last().map(Ansicht::halb) {
            stufen.push(a);
        }
    }
    stufen
}

fn von_oben(p: [f64; 3]) -> [f64; 3] {
    [-p[0], -p[2], p[1]]
}

/// the front to the right, the right side towards the eye
fn von_der_seite(p: [f64; 3]) -> [f64; 3] {
    [p[2], -p[1], -p[0]]
}

fn machen(q: &Quelle, f: &Fertig) -> Modellbild {
    let h = match q {
        Quelle::Fahrzeug(b) => fahrzeug(b, f),
        Quelle::Waffe(w) => {
            let mut h = Haufen::default();
            dazu(&mut h.wanne, f, Some("waffe"), &Iso::IDENTITY);
            for (g, (i, da)) in w.gelenke.iter().zip(crate::bild_handwaffe::gruppen(w, &[])) {
                if da {
                    dazu(&mut h.wanne, f, Some(&g.name), &i);
                }
            }
            h
        }
        Quelle::Ding(_) => {
            let mut h = Haufen::default();
            dazu(&mut h.wanne, f, None, &Iso::IDENTITY);
            h
        }
    };
    let (wanne, turm) = (sehen(&[&h.wanne], von_oben), sehen(&[&h.turm], von_oben));
    let mut feld = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for a in [wanne.first(), turm.first()].into_iter().flatten() {
        feld = [feld[0].min(a.links), feld[1].min(a.oben), feld[2].max(a.links + a.w as f64 / a.s), feld[3].max(a.oben + a.h as f64 / a.s)];
    }
    // (a weapon points along its own axis as a vehicle does; what of a helicopter's rotor is before it hides nothing)
    let seite = match q {
        Quelle::Waffe(_) => sehen(&[&h.wanne], |p| [-p[2], -p[1], p[0]]),
        _ => sehen(&[&h.wanne, &h.turm, &h.rotor], von_der_seite),
    };
    Modellbild { rotor: sehen(&[&h.rotor], von_oben), wanne, turm, seite, feld }
}

type Fach = Arc<SpinLock<Option<Option<Modellbild>>>>;

/// what of a vehicle is hurt, as it is marked: damaged amber and hatched, gone red and crossed
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub am_turm: bool,
    /// a ring about the turret instead of a box
    pub ring: bool,
    /// the box from above (m): x and z from, to
    pub von: [f64; 2],
    pub bis: [f64; 2],
    pub aus: bool,
}

/// how a vehicle stands in its small picture
#[derive(Clone, Debug, PartialEq)]
pub struct Lage {
    /// the field (px), a unit in pixels
    pub w: i32,
    pub h: i32,
    pub s: f64,
    /// the picture turned about the turret so that the gun points up (the gunner's), else the front is up
    pub richtet: bool,
    /// the turret in the hull, in degrees to the left
    pub turm: i32,
    pub zonen: Vec<Zone>,
    /// where one sits (m, in the hull's frame or the turret's), oneself first
    pub sitz: Option<([f64; 2], bool)>,
}

/// a picture put together, and of what
struct Zusammen {
    name: String,
    lage: Lage,
    /// a point of the hull (m: -x, -z) in the field (px): place of its origin, pixels a metre, the turn (radians)
    ort: Einpassung,
    bild: Rc<Surface>,
    ver: u32,
    uhr: u64,
}

/// where the hull's points are in the field
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Einpassung {
    pub ort: [f64; 2],
    pub m: f64,
    pub dreh: f64,
}

impl Einpassung {
    /// a place of the hull (x to the left, z ahead) in the field (px)
    pub fn punkt(&self, x: f64, z: f64) -> [f64; 2] {
        let (s, c) = sincos(self.dreh);
        let (u, v) = (-x * self.m, -z * self.m);
        [self.ort[0] + u * c - v * s, self.ort[1] + u * s + v * c]
    }
}

#[derive(Default)]
pub struct Bilder {
    faecher: Vec<(String, Fach, Option<Modellbild>)>,
    seiten: Vec<(String, u32, i32, Option<Rc<Surface>>)>,
    zusammen: Option<Zusammen>,
    ver: u32,
    uhr: u64,
}

impl Bilder {
    pub fn neues_bild(&mut self) {
        self.uhr += 1;
    }

    /// a model's pictures: None until they are made (`warten`: a script's run, which has every picture at once), or when the world lacks it
    pub fn hol(&mut self, welt: &Welt, q: &Quelle, warten: bool) -> Option<&Modellbild> {
        let name = q.name();
        let k = match self.faecher.iter().position(|f| f.0 == name) {
            Some(k) => k,
            None => {
                let fach: Fach = Arc::new(SpinLock::new(None));
                if welt.hat_munster(&name) {
                    let (f, q, pfad) = (fach.clone(), q.clone(), welt.munster_ordner(&name));
                    let arbeit = move || {
                        let bild = lesen(&q, &pfad).map(|x| machen(&q, &x));
                        *f.lock() = Some(bild);
                    };
                    if plat::thread_spawn(2 << 20, Box::new(arbeit.clone())).is_none() {
                        arbeit();
                    }
                } else {
                    *fach.lock() = Some(None);
                }
                self.faecher.push((name, fach, None));
                self.faecher.len() - 1
            }
        };
        let f = self.faecher.get_mut(k)?;
        if f.2.is_none() {
            loop {
                let fertig = f.1.lock().as_mut().map(Option::take);
                match fertig {
                    Some(b) => {
                        f.2 = b;
                        break;
                    }
                    None if warten => plat::sleep_ms(1),
                    None => break,
                }
            }
        }
        f.2.as_ref()
    }

    /// a vehicle from above as it stands -> the picture, its version, where the hull's points are in it
    pub fn oben(&mut self, welt: &Welt, b: &Arc<Bauart>, lage: Lage, warten: bool) -> Option<(Rc<Surface>, u32, Einpassung)> {
        let name = String::from(b.art.datei());
        let uhr = self.uhr;
        if let Some(z) = &self.zusammen {
            // (while a turret turns every second picture is enough)
            let reicht = z.lage == lage || !warten && uhr < z.uhr + 2 && (z.lage.w, z.lage.h, z.lage.richtet) == (lage.w, lage.h, lage.richtet);
            if z.name == name && reicht {
                return Some((z.bild.clone(), z.ver, z.ort));
            }
        }
        let bild = self.hol(welt, &Quelle::Fahrzeug(b.clone()), warten)?;
        let ort = einpassen(b, bild, &lage);
        let bild = zusammensetzen(b, bild, &lage, &ort);
        self.ver += 1;
        let ver = self.ver;
        self.zusammen = Some(Zusammen { name, lage, ort, bild: bild.clone(), ver, uhr });
        Some((bild, ver, ort))
    }

    /// something from the side, at most w x h px
    pub fn seite(&mut self, welt: &Welt, q: &Quelle, w: i32, h: i32, warten: bool) -> Option<(Rc<Surface>, u32)> {
        let name = q.name();
        let masz = w << 12 | h;
        if let Some(s) = self.seiten.iter().find(|s| s.0 == name && s.2 == masz) {
            return s.3.clone().map(|b| (b, s.1));
        }
        let stufen = self.hol(welt, q, warten)?.seite.clone();
        let gross = stufen.first()?;
        let s = (f64::from(w) / (gross.w as f64 / gross.s)).min(f64::from(h) / (gross.h as f64 / gross.s));
        let a = stufe(&stufen, s)?;
        let (pw, ph) = (((gross.w as f64 / gross.s * s) as i32).max(1), ((gross.h as f64 / gross.s * s) as i32).max(1));
        let bild = flaeche(pw, ph, &|x, y| {
            let p = a.probe(a.links + x / s, a.oben + y / s);
            farbe(p)
        });
        self.ver += 1;
        if self.seiten.len() > 40 {
            self.seiten.remove(0);
        }
        self.seiten.push((name, self.ver, masz, Some(bild.clone())));
        Some((bild, self.ver))
    }
}

fn lesen(q: &Quelle, pfad: &str) -> Option<Fertig> {
    let gruppen: crate::fuhrpark::Gruppierung = match q {
        Quelle::Fahrzeug(b) => crate::bild_panzer::gruppierung(b),
        Quelle::Waffe(w) => {
            let mut namen: Vec<String> = w.gelenke.iter().map(|g| g.name.clone()).collect();
            namen.push(String::from("waffe"));
            Arc::new(move |n: &str| n.split_once(' ').map(|x| x.0).filter(|x| namen.iter().any(|m| m == x)).map(String::from))
        }
        Quelle::Ding(_) => Arc::new(|_: &str| Some(String::from("ding"))),
    };
    Lader::neu(alloc::vec![(String::from(pfad), Some(gruppen))]).naechstes().ok().flatten()
}

/// brightness and cover as the pictures' cream (premultiplied)
fn farbe(p: [f64; 2]) -> [f64; 4] {
    [p[0] * 0.92, p[0] * 0.99, p[0], p[1]]
}

fn flaeche(w: i32, h: i32, f: &(dyn Fn(f64, f64) -> [f64; 4] + Sync)) -> Rc<Surface> {
    let mut o = Surface::new(w, h, FMT_PARGB);
    let stride = o.stride as usize;
    let zeilen = h.max(1) as usize;
    // (many rows: on more than one core)
    let je = 24usize;
    let n = zeilen.div_ceil(je);
    let fertig = SpinLock::new(Vec::with_capacity(n));
    let _ = plat::parallel_for(n, &|j, _| {
        let (von, bis) = (j * je, ((j + 1) * je).min(zeilen));
        let mut px = Vec::with_capacity((bis - von) * w as usize * 4);
        for y in von..bis {
            for x in 0..w {
                let c = f(f64::from(x) + 0.5, y as f64 + 0.5);
                px.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            }
        }
        fertig.lock().push((von, px));
    });
    for (von, px) in core::mem::take(&mut *fertig.lock()) {
        for (i, zeile) in px.chunks_exact(w as usize * 4).enumerate() {
            let a = (von + i) * stride;
            if let Some(z) = o.px.get_mut(a..a + zeile.len()) {
                z.copy_from_slice(zeile);
            }
        }
    }
    Rc::new(o)
}

/// how large and where a vehicle is in its field
fn einpassen(b: &Bauart, bild: &Modellbild, l: &Lage) -> Einpassung {
    let (w, h) = (f64::from(l.w), f64::from(l.h));
    let f = bild.feld;
    if l.richtet {
        // (every way the hull can lie finds room beside the turret)
        let wanne = bild.wanne.first().map_or(f, |a| [a.links, a.oben, a.links + a.w as f64 / a.s, a.oben + a.h as f64 / a.s]);
        let (rx, rz) = (-b.turm_x, -b.turm_z);
        let weit = [(wanne[0], wanne[1]), (wanne[2], wanne[1]), (wanne[0], wanne[3]), (wanne[2], wanne[3])].iter().map(|(u, v)| sqrt((u - rx) * (u - rx) + (v - rz) * (v - rz))).fold(1.0, f64::max);
        let m = (0.5 * w / weit).min(0.62 * h / (f[3] - f[1])).max(0.40 * w / weit);
        let dreh = f64::from(l.turm).to_radians();
        // (the turret a little under the middle: the gun needs the room above it)
        let e = Einpassung { ort: [0.0; 2], m, dreh };
        let t = e.punkt(b.turm_x, b.turm_z);
        return Einpassung { ort: [0.5 * w - t[0], 0.60 * h - t[1]], ..e };
    }
    let rotor = bild.rotor.first().map_or(f, |a| [a.links, a.oben, a.links + a.w as f64 / a.s, a.oben + a.h as f64 / a.s]);
    // (the rotor's blades may reach over the edge; the fuselage never)
    let m = 0.94 * (w / (f[2] - f[0])).min(h / (f[3].max(rotor[3].min(f[3] + 1.0)) - f[1].min(rotor[1].max(f[1] - 1.0))));
    let mitte = [0.5 * (f[0] + f[2]), 0.5 * (f[1] + f[3])];
    Einpassung { ort: [0.5 * w - mitte[0] * m, 0.5 * h - mitte[1] * m], m, dreh: 0.0 }
}

const GELB: [f64; 3] = [0.227, 0.690, 1.0];
const ROT: [f64; 3] = [0.235, 0.361, 1.0];
const DUNKEL: [f64; 3] = [0.059, 0.090, 0.078];

fn ueber(c: &mut [f64; 4], f: [f64; 3], a: f64) {
    let a = a.clamp(0.0, 1.0);
    for k in 0..3 {
        c[k] = f[k] * a + c[k] * (1.0 - a);
    }
    c[3] = a + c[3] * (1.0 - a);
}

/// what marks a zone at a point of its own frame (px from its corner), so large
fn zeichnen(c: &mut [f64; 4], z: &Zone, p: [f64; 2], g: [f64; 2], s: f64) {
    let d = p[0].min(p[1]).min(g[0] - p[0]).min(g[1] - p[1]);
    if d < -0.5 {
        return;
    }
    let deckt = (d + 0.5).clamp(0.0, 1.0);
    let f = if z.aus { ROT } else { GELB };
    ueber(c, DUNKEL, 0.62 * deckt);
    if z.aus {
        ueber(c, f, 0.92 * deckt);
        // (crossed)
        let l = sqrt(g[0] * g[0] + g[1] * g[1]).max(1.0);
        let q = ((p[0] * g[1] - p[1] * g[0]) / l).abs().min(((p[0] * g[1] + (p[1] - g[1]) * g[0]) / l).abs());
        ueber(c, DUNKEL, (1.0 * s - q + 0.5) * deckt);
    } else {
        // (hatched)
        let n = (g[0] * 0.3).clamp(5.0 * s, 8.0 * s);
        let r = (p[0] + p[1]) / n;
        let r = (r - (r as i64) as f64) * n;
        ueber(c, f, (0.22 * n - (r - 0.5 * n).abs() + 0.5).clamp(0.0, 1.0) * deckt);
    }
    ueber(c, f, (1.8 * s - d + 0.5).clamp(0.0, 1.0) * deckt);
}

fn zusammensetzen(b: &Bauart, bild: &Modellbild, l: &Lage, e: &Einpassung) -> Rc<Surface> {
    let (ds, dc) = sincos(e.dreh);
    let (ts, tc) = sincos(-f64::from(l.turm).to_radians());
    let (tx, tz) = (-b.turm_x, -b.turm_z);
    let (wanne, turm, rotor) = (stufe(&bild.wanne, e.m), stufe(&bild.turm, e.m), stufe(&bild.rotor, e.m));
    let kasten = |c: &mut [f64; 4], q: [f64; 2], am_turm: bool| {
        for z in l.zonen.iter().filter(|z| z.am_turm == am_turm && !z.ring) {
            // (from above the left is x, the front z: the box's corner at its left and front)
            let ecke = [-z.bis[0], -z.bis[1]];
            let g = [(z.bis[0] - z.von[0]) * e.m, (z.bis[1] - z.von[1]) * e.m];
            zeichnen(c, z, [(q[0] - ecke[0]) * e.m, (q[1] - ecke[1]) * e.m], g, l.s);
        }
    };
    flaeche(l.w, l.h, &|x, y| {
        // back into the hull's frame: u to the right, v to the back (m)
        let (px, py) = ((x - e.ort[0]) / e.m, (y - e.ort[1]) / e.m);
        let q = [px * dc + py * ds, py * dc - px * ds];
        let mut c = [0.0; 4];
        let auf = |c: &mut [f64; 4], a: Option<&Ansicht>, q: [f64; 2], k: f64| {
            if let Some(a) = a {
                let f = farbe(a.probe(q[0], q[1]));
                for i in 0..4 {
                    c[i] = f[i] * k + c[i] * (1.0 - f[3] * k);
                }
            }
        };
        auf(&mut c, wanne, q, 1.0);
        kasten(&mut c, q, false);
        // (into the turret's, which stands turned in it)
        let (u, v) = (q[0] - tx, q[1] - tz);
        let t = [tx + u * tc + v * ts, tz + v * tc - u * ts];
        auf(&mut c, turm, t, 1.0);
        kasten(&mut c, t, true);
        for z in l.zonen.iter().filter(|z| z.ring) {
            let r = sqrt(u * u + v * v) * e.m;
            let soll = z.bis[0] * e.m;
            ueber(&mut c, DUNKEL, 2.6 * l.s - (r - soll).abs() + 0.5);
            // (in pieces: something that turns)
            let w = physics::math::atan2(u, v) / core::f64::consts::TAU * 12.0 + 12.0;
            if z.aus || w - (w as i64) as f64 > 0.33 {
                ueber(&mut c, if z.aus { ROT } else { GELB }, 1.5 * l.s - (r - soll).abs() + 0.5);
            }
        }
        auf(&mut c, rotor, q, 0.55);
        if let Some((o, am_turm)) = l.sitz {
            let p = if am_turm { t } else { q };
            let o = if am_turm { [tx - o[0], tz - o[1]] } else { [-o[0], -o[1]] };
            let r = sqrt((p[0] - o[0]) * (p[0] - o[0]) + (p[1] - o[1]) * (p[1] - o[1])) * e.m;
            ueber(&mut c, DUNKEL, 7.0 * l.s - r + 0.5);
            ueber(&mut c, GELB, 5.0 * l.s - r + 0.5);
        }
        c
    })
}
