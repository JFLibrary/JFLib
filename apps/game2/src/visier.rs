// visier -- (Munster, military round 3) what lies between the eye and the picture at a vehicle's seat, and the marks one aims by
//
//   Rahmen       which frame a seat has: the driver's slit, his periscopes, a weapon station's screen (the telescope's round tube is
//                panzer_hud.rs's; over iron sights and out of a cab one looks without any)
//   abstand      a frame's windows as numbers: how far a place of the picture is from their edge (the measurement asks the same: t_visiere.rs)
//   Visier       the frames as pictures, made once and again when the window or the view changes
//   mitte        the marks: a weapon station's cross and distance, nothing over iron sights, a cross where one's own shot would end early
//
// What is built into the hull stays where it is while the driver turns his head: the window moves over the picture the other way, and at its
// side the next periscope comes in.  Places are tangents of the view's angles then (u to the right, v down, 0 straight ahead in the hull).

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Bauart;
use game2_core::beschuss::strahl;
use game2_core::panzer::{self, Panzer, Platz};
use game2_core::sicht::{Fahrersicht, Zielart};
use game2_core::spiel::Spiel;
use gfx::Surface;
use physics::math::{clamp, sincos, sqrt};
use ui::*;

use crate::app::{text, text_w};
use crate::panzer_hud::{malen, stufe};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rahmen {
    Schlitz,
    Winkelspiegel,
    Weit,
    Schirm,
}

/// the frame of a seat (None: the telescope's tube, or nothing at all: `offen`)
pub fn rahmen(b: &Bauart, platz: Platz, kzf: bool) -> Option<Rahmen> {
    match platz {
        Platz::Fahrer if kzf => None,
        Platz::Fahrer => match b.fahrersicht() {
            Fahrersicht::Schlitz => Some(Rahmen::Schlitz),
            Fahrersicht::Winkelspiegel => Some(Rahmen::Winkelspiegel),
            Fahrersicht::Weit => Some(Rahmen::Weit),
            _ => None,
        },
        Platz::Richtschuetze => (b.zielart() == Zielart::Station).then_some(Rahmen::Schirm),
        Platz::Kommandant | Platz::Beobachter => None,
    }
}

/// one looks with one's own eyes: no frame and no tube
pub fn offen(b: &Bauart, platz: Platz, kzf: bool) -> bool {
    match platz {
        Platz::Fahrer => !kzf && !b.fahrersicht().im_stahl(),
        Platz::Richtschuetze => matches!(b.zielart(), Zielart::Kimme | Zielart::Luft),
        Platz::Kommandant | Platz::Beobachter => true,
    }
}

/// a window: its middle, half its width and height, how round its corners are, how much higher it is at its outer edge
struct Fenster {
    u: f64,
    hu: f64,
    hv: f64,
    rund: f64,
    schraeg: f64,
}

const SCHLITZ: [Fenster; 1] = [Fenster { u: 0.0, hu: 0.285, hv: 0.078, rund: 0.022, schraeg: 0.0 }];
const WINKELSPIEGEL: [Fenster; 3] = [Fenster { u: 0.0, hu: 0.235, hv: 0.092, rund: 0.012, schraeg: 0.0 }, Fenster { u: -0.50, hu: 0.155, hv: 0.080, rund: 0.012, schraeg: -0.12 }, Fenster { u: 0.50, hu: 0.155, hv: 0.080, rund: 0.012, schraeg: 0.12 }];
const WEIT: [Fenster; 3] = [Fenster { u: 0.0, hu: 0.315, hv: 0.140, rund: 0.016, schraeg: 0.0 }, Fenster { u: -0.68, hu: 0.270, hv: 0.130, rund: 0.016, schraeg: -0.10 }, Fenster { u: 0.68, hu: 0.270, hv: 0.130, rund: 0.016, schraeg: 0.10 }];
/// a station's screen, in halves of the picture's height
const SCHIRM: Fenster = Fenster { u: 0.0, hu: 1.36, hv: 0.90, rund: 0.05, schraeg: 0.0 };

/// how far (u, v) is from a rounded box's edge, inside it below 0
fn kasten(u: f64, v: f64, hu: f64, hv: f64, rund: f64) -> f64 {
    let (a, b) = (u.abs() - hu + rund, v.abs() - hv + rund);
    let (x, y) = (a.max(0.0), b.max(0.0));
    sqrt(x * x + y * y) + a.max(b).min(0.0) - rund
}

impl Fenster {
    fn abstand(&self, u: f64, v: f64) -> f64 {
        let x = u - self.u;
        // (what stands askew before the eye is higher where it is nearer)
        kasten(x, v / (1.0 + self.schraeg * clamp(x / self.hu, -1.5, 1.5)), self.hu, self.hv, self.rund)
    }
}

fn naechstes(fenster: &[Fenster], u: f64, v: f64) -> f64 {
    fenster.iter().map(|f| f.abstand(u, v)).fold(f64::INFINITY, f64::min)
}

/// the windows of a frame built into the hull
fn fenster(r: Rahmen) -> &'static [Fenster] {
    match r {
        Rahmen::Schlitz => &SCHLITZ,
        Rahmen::Winkelspiegel => &WINKELSPIEGEL,
        _ => &WEIT,
    }
}

/// how far a place of the picture (x to the right, y down from its middle, in halves of its height) is from the nearest window's edge, inside
/// it below 0.  `kopf`: the driver's head (left, up), `feld` the vertical field of view
pub fn abstand(r: Rahmen, x: f64, y: f64, kopf: [f64; 2], feld: f64) -> f64 {
    if r == Rahmen::Schirm {
        return SCHIRM.abstand(x, y);
    }
    let (s, c) = sincos(0.5 * feld);
    let t = s / c;
    let [du, dv] = versatz(kopf);
    naechstes(fenster(r), x * t - du, y * t - dv) / t
}

/// where straight ahead in the hull lies in the picture (tangents: right, down)
fn versatz(kopf: [f64; 2]) -> [f64; 2] {
    let tan = |w: f64| { let (s, c) = sincos(w); s / c };
    [tan(kopf[0]), tan(kopf[1])]
}

/// how far the frame's picture reaches from straight ahead (tangents)
fn reicht(b: &Bauart, breit: f64, t: f64) -> [f64; 2] {
    let (seite, [tief, hoch]) = b.fahrersicht().kopf();
    let [u, v] = versatz([seite, hoch.max(-tief)]);
    [breit * t + u + 0.01, t + v + 0.01]
}

struct Bild {
    art: Rahmen,
    groesse: [i32; 2],
    ver: u32,
    bild: Rc<Surface>,
}

#[derive(Default)]
pub struct Visier {
    bilder: Vec<Bild>,
    ver: u32,
}

/// the inside of a hull around its windows
fn stahl(r: Rahmen, w: i32, h: i32, je: f64) -> Rc<Surface> {
    let f = fenster(r);
    // (the head pad over the middle one, the housing round each, its screws)
    let polster = if r == Rahmen::Schlitz { None } else { Some((f[0].hv + 0.085, f[0].hu * 0.92, 0.034)) };
    let rand = if r == Rahmen::Schlitz { 0.050 } else { 0.034 };
    // (an edge is as soft as one of the picture's points: no steps along a leaning one)
    let weich = je.max(0.0016);
    malen(w, h, |x, y| {
        let (u, v) = ((x - 0.5 * w as f64) * je, (y - 0.5 * h as f64) * je);
        let d = naechstes(f, u, v);
        if d < -0.016 {
            // (the glass: a breath of green, a little darker towards its edge)
            let tief = stufe(-0.10, -0.016, d);
            return ([0.05, 0.085, 0.07], 0.05 + 0.07 * tief);
        }
        let innen = stufe(-0.016, 0.0, d);
        let kante = stufe(-weich, weich, d);
        let a = (0.12 + 0.70 * innen * innen).max(kante);
        let glas = [0.012, 0.018, 0.016];
        if kante <= 0.0 {
            return (glas, a);
        }
        let g = f.iter().min_by(|a, b| a.abstand(u, v).total_cmp(&b.abstand(u, v))).unwrap_or(&f[0]);
        let (x0, unten) = ((u - g.u) / g.hu, v / g.hv);
        // the light that comes in lies on the sill and the cheeks; the lintel is dark
        let mut hell = 0.070 * { let x = d.max(0.0) / 0.16; 1.0 / (1.0 + x + 0.5 * x * x) };
        if d < rand {
            let nah = 1.0 - stufe(0.0, rand * 0.42, d);
            hell += nah * (0.035 + 0.210 * stufe(0.2, 1.0, unten) + 0.080 * stufe(0.7, 1.0, x0.abs()));
        }
        // the housing's outer edge
        hell += 0.110 * (1.0 - stufe(0.0, 0.0035, (d - rand).abs())) * (0.35 + 0.65 * stufe(-1.5, 1.5, -unten));
        let mut farbe = [0.86, 0.95, 0.82];
        // screws at the housing's corners
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (px, py) = (u - g.u - sx * (g.hu + 0.55 * rand), v - sy * (g.hv + 0.55 * rand));
            let q = sqrt(px * px + py * py);
            let k = 1.0 - stufe(0.0085 - weich, 0.0085 + 0.5 * weich, q);
            if k > 0.0 {
                let schraube = 0.065 + 0.110 * stufe(-0.008, 0.008, -(px + py) * 0.7) + 0.02 * stufe(0.0050, 0.0085, q);
                hell += (schraube - hell) * k;
            }
        }
        // the head pad: dark leather, round, a seam along it
        if let Some((oben, halb, dick)) = polster {
            let q = kasten(u, v + oben, halb, dick, dick);
            if q < 0.0 {
                let hoch = clamp((v + oben) / dick, -1.0, 1.0);
                hell = 0.050 + 0.095 * stufe(-0.2, 1.0, hoch) * (1.0 - stufe(-0.010, 0.0, q)) - 0.025 * (1.0 - stufe(0.0, 0.05, (hoch - 0.25).abs()));
                farbe = [1.0, 0.86, 0.70];
            } else if q < 0.02 {
                hell *= 0.55 + 0.45 * stufe(0.0, 0.02, q);
            }
        }
        let hell = hell.max(0.010);
        (core::array::from_fn(|i| glas[i] + (farbe[i] * hell - glas[i]) * kante), a)
    })
}

/// a weapon station's screen in its housing
fn schirm(w: i32, h: i32) -> Rc<Surface> {
    let m = 0.5 * h as f64;
    malen(w, h, |x, y| {
        let (u, v) = ((x - 0.5 * w as f64) / m, (y - m) / m);
        let d = SCHIRM.abstand(u, v);
        if d < -0.004 {
            // (the lines of the screen, its corners a little darker)
            let zeile = if (y as i64).rem_euclid(3) == 0 { 0.055 } else { 0.0 };
            return ([0.02, 0.035, 0.03], zeile + 0.20 * stufe(0.9, 1.7, sqrt(u * u + v * v)));
        }
        let kante = (1.0 - stufe(0.0, 0.030, d)) * (0.035 + 0.075 * stufe(-1.0, 1.0, v));
        let mulde = 0.030 * (1.0 - stufe(0.0, 0.012, (d - 0.045).abs()));
        // (the keys along both sides, as such screens have them)
        let taste = [-0.60, -0.36, -0.12, 0.12, 0.36, 0.60].iter().map(|t| kasten(u.abs() - 1.475, v - t, 0.042, 0.050, 0.014)).fold(f64::INFINITY, f64::min);
        let knopf = if taste < 0.0 { 0.040 + 0.035 * stufe(-0.02, 0.0, taste) } else { 0.0 };
        let hell = 0.034 * (1.0 - 0.5 * stufe(0.0, 0.5, d)) + kante + mulde + knopf;
        ([hell * 0.96, hell, hell * 0.98], stufe(-0.004, 0.002, d))
    })
}

impl Visier {
    /// the frame of a seat over the whole window.  false: it has none of these, a telescope's tube is wanted
    pub fn zeichnen(&mut self, ui: &mut Ui, w: i32, h: i32, p: &Panzer, platz: Platz) -> bool {
        let Some(art) = rahmen(&p.bau, platz, p.kzf) else { return offen(&p.bau, platz, p.kzf) };
        if art == Rahmen::Schirm {
            let (bild, ver) = self.bild(art, [w, h], || schirm(w, h));
            ui.draw_image(&bild, ver, 0, 0, w, h);
            return true;
        }
        // (half as fine as the window: the frame is a hand's breadth before the eye)
        // (what is built into the hull has a field of view of its own)
        let (s, c) = sincos(0.5 * p.bau.fahrersicht().feld(0.0));
        let t = s / c;
        let je = t / (0.5 * h as f64);
        let [u, v] = reicht(&p.bau, w as f64 / h as f64, t);
        let (bw, bh) = ((u / je) as i32, (v / je) as i32);
        let (bild, ver) = self.bild(art, [bw, bh], || stahl(art, bw, bh, 2.0 * je));
        let [du, dv] = versatz(p.kopf);
        ui.draw_image(&bild, ver, w / 2 + (du / je) as i32 - bw, h / 2 + (dv / je) as i32 - bh, 2 * bw, 2 * bh);
        true
    }

    fn bild(&mut self, art: Rahmen, groesse: [i32; 2], neu: impl FnOnce() -> Rc<Surface>) -> (Rc<Surface>, u32) {
        if let Some(b) = self.bilder.iter().find(|b| b.art == art && b.groesse == groesse) {
            return (b.bild.clone(), b.ver);
        }
        self.bilder.retain(|b| b.art != art);
        self.ver += 1;
        self.bilder.push(Bild { art, groesse, ver: self.ver, bild: neu() });
        self.bilder.last().map_or_else(|| unreachable!(), |b| (b.bild.clone(), b.ver))
    }
}

/// a pen in the window's pixels
struct Feder<'a> {
    ui: &'a mut Ui,
    e: f64,
}

impl Feder<'_> {
    fn linie(&mut self, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
        let fx = |v: f64| (v * 256.0) as i32;
        self.ui.draw_color(farbe);
        self.ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(breit * self.e));
    }

    fn punkt(&mut self, m: [f64; 2], r: f64, farbe: u32) {
        let fx = |v: f64| (v * 256.0) as i32;
        self.ui.draw_color(farbe);
        self.ui.draw_circle(fx(m[0]), fx(m[1]), fx(r * self.e), 0);
    }
}

/// the marks of the gunner's seat -> whether they are drawn (else the telescope's graticule is wanted, panzer_hud.rs)
pub fn mitte(ui: &mut Ui, w: i32, h: i32, s: &Spiel, p: &Panzer, st: &panzer::Stand, sicht: &game::View) -> bool {
    let e = ui.dp(100) as f64 / 100.0;
    let (cx, cy) = (0.5 * w as f64, 0.5 * h as f64);
    let art = p.bau.zielart();
    let mut z = Feder { ui, e };
    match art {
        Zielart::Kimme => {}
        Zielart::Station => {
            let hell = 0xF0D2_F5D2u32;
            for (breit, farbe) in [(3.6, 0x8008_1008u32), (1.6, hell)] {
                for v in [-1.0, 1.0] {
                    z.linie([cx + v * 16.0 * e, cy], [cx + v * 96.0 * e, cy], breit, farbe);
                    z.linie([cx + v * 96.0 * e, cy - 7.0 * e], [cx + v * 96.0 * e, cy + 7.0 * e], breit, farbe);
                    z.linie([cx + v * 56.0 * e, cy - 4.0 * e], [cx + v * 56.0 * e, cy + 4.0 * e], breit, farbe);
                }
                z.linie([cx, cy + 16.0 * e], [cx, cy + 74.0 * e], breit, farbe);
                z.linie([cx - 4.0 * e, cy + 45.0 * e], [cx + 4.0 * e, cy + 45.0 * e], breit, farbe);
            }
            z.punkt([cx, cy], 2.0, hell);
            // ---- where the station points against the hull: its outline, the hand over it (clear of the corners, they hold the displays)
            let (zx, zy, zr) = (cx - 0.72 * cy, cy + 0.68 * cy, 0.10 * cy);
            let (a, b) = sincos(st.turm);
            let q = |v: f64, l: f64| [zx + (a * v + b * l) * zr, zy - (b * v - a * l) * zr];
            for (u, n) in [([1.0, 0.0], [0.55, -0.5]), ([0.55, -0.5], [-0.95, -0.5]), ([-0.95, -0.5], [-0.95, 0.5]), ([-0.95, 0.5], [0.55, 0.5]), ([0.55, 0.5], [1.0, 0.0])] {
                z.linie(q(u[0], u[1]), q(n[0], n[1]), 1.6, 0xB0D2_F5D2);
            }
            z.linie([zx, zy], [zx, zy - 1.35 * zr], 2.2, hell);
            let ziele = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
            let zahl = strahl(&s.sim, &ziele, Some(p.nr), sicht.eye, sicht.forward, panzer::WEIT).map_or(String::from("- - -"), |x| format!("{} m", (x.t / 5.0 + 0.5) as i64 * 5));
            let px = (17.0 * e) as i32;
            let zoom = format!("{}×", p.bau.w.zoom[p.stufe]).replace('.', if ui::i18n::language_code() == "de" { "," } else { "." });
            let zeile = format!("{zahl}    {zoom}");
            text(z.ui, cx as i32 - text_w(&zeile, px) / 2, (cy + 0.72 * cy) as i32, &zeile, px, true, hell);
        }
        _ => return false,
    }
    true
}
