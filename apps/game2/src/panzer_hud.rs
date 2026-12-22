// panzer_hud -- (Munster) what the player in a tank has before his eyes (app.rs draws it over the picture)
//
//   the gunner    the round sight in its dark tube, the graticule (the middle triangle's tip is where the shell goes, the small ones 4 mils
//                 apart, the dashes below for 4, 8, 12, 16 and 20 hundred metres; where the tank reckons that itself a cross and the
//                 distance), the hull under the turret as a dial, the compass
//   the driver    the visor's slit, where the bow machine gun points; or that gun's own small telescope; a periscope where there is no visor
//   the commander nothing but the crew
//   for all       the crew with their keys, the weapons with their rounds, the speed, the keys of the seat, the tank from above with what
//                 of it is hurt, what the crew mends, what the last hit did
//
//   Optik         the frames as pictures of the window's size, made once and again when it changes

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Art, Bauart, Gruppe, Teil};
use game2_core::beschuss::{strahl, Ausgang};
use game2_core::ladung::Gabelstand;
use game2_core::panzer::{self, Ende, Flick, Panzer, Platz, Stand};
use game2_core::spiel::{Spiel, DT};
use gfx::{Surface, FMT_PARGB};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::{text, text_w};
use crate::texte::{fuell, t};

type Rahmenbild = Option<(i32, i32, Rc<Surface>)>;

#[derive(Default)]
pub struct Optik {
    /// (visier.rs) the frames built into a hull, a weapon station's screen
    visier: crate::visier::Visier,
    rund: Rahmenbild,
    schlitz: Rahmenbild,
    spiegel: Rahmenbild,
    ver: u32,
}

/// the sight's radius as a share of the window's height
const RADIUS: f64 = 0.44;
/// one mil (a 6400th of a turn)
const STRICH: f64 = core::f64::consts::TAU / 6400.0;

pub(crate) fn stufe(a: f64, b: f64, x: f64) -> f64 {
    let u = clamp((x - a) / (b - a), 0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// 1 at `m`, 0 beyond `breit` from it
fn buckel(x: f64, m: f64, breit: f64) -> f64 {
    1.0 - stufe(0.0, breit, (x - m).abs())
}

/// a picture of w x h from a colour (0 .. 1) and an opacity per pixel
pub(crate) fn malen(w: i32, h: i32, f: impl Fn(f64, f64) -> ([f64; 3], f64)) -> Rc<Surface> {
    let mut s = Surface::new(w, h, FMT_PARGB);
    let stride = s.stride as usize;
    let mut z = 0x9E37_79B9u32;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (c, a) = f(x as f64 + 0.5, y as f64 + 0.5);
            if a <= 0.0 {
                continue;
            }
            // (a little noise against bands in the dark)
            z ^= z << 13;
            z ^= z >> 17;
            z ^= z << 5;
            let r = (z >> 24) as f64 / 255.0 - 0.5;
            let b = |v: f64| (clamp(v * a * 255.0 + r * 1.6 * a, 0.0, a * 255.0) + 0.5) as u8;
            let p = y * stride + 4 * x;
            if let Some(q) = s.px.get_mut(p..p + 4) {
                q.copy_from_slice(&[b(c[2]), b(c[1]), b(c[0]), (a * 255.0 + 0.5) as u8]);
            }
        }
    }
    Rc::new(s)
}

/// the sight: clear in the middle, darker towards its edge, around it the inside of the tube with a sheen from the side
fn rund(w: i32, h: i32) -> Rc<Surface> {
    let (cx, cy, r) = (0.5 * w as f64, 0.5 * h as f64, RADIUS * h as f64);
    let (ls, lc) = sincos(0.65);
    malen(w, h, |x, y| {
        let (dx, dy) = ((x - cx) / r, (y - cy) / r);
        let d = sqrt(dx * dx + dy * dy);
        if d < 0.70 {
            return ([0.0; 3], 0.0);
        }
        let innen = stufe(0.70, 1.0, d);
        let a = (0.80 * innen * innen).max(stufe(0.975, 1.012, d));
        if d < 0.975 {
            return ([0.0; 3], a);
        }
        let seite = (dx * lc + dy * ls) / d;
        let schein = 0.16 * buckel(d, 1.095, 0.060) * (0.16 + 0.84 * stufe(-0.2, 1.0, seite)) + 0.035 * buckel(d, 1.36, 0.030) * (0.4 + 0.6 * stufe(-0.6, 1.0, -seite));
        let grund = 0.034 * (1.0 - 0.55 * stufe(1.0, 1.9, d)) * stufe(0.99, 1.06, d);
        ([grund * 0.92 + schein, grund + schein * 0.97, grund * 1.22 + schein * 0.84], a)
    })
}

/// the visor: a narrow slit in thick steel, its glass block behind it
fn schlitz(w: i32, h: i32) -> Rc<Surface> {
    let fh = h as f64;
    fenster(w, h, (0.5 * fh).min(0.40 * w as f64), 0.135 * fh, 0.040 * fh)
}

/// a periscope: higher, its corners nearly square
fn spiegel(w: i32, h: i32) -> Rc<Surface> {
    let fh = h as f64;
    fenster(w, h, (0.56 * fh).min(0.42 * w as f64), 0.175 * fh, 0.018 * fh)
}

fn fenster(w: i32, h: i32, hx: f64, hy: f64, rad: f64) -> Rc<Surface> {
    let (fw, fh) = (w as f64, h as f64);
    let (cx, cy) = (0.5 * fw, 0.5 * fh);
    malen(w, h, |x, y| {
        let (px, py) = (x - cx, y - cy);
        let (qx, qy) = (px.abs() - hx + rad, py.abs() - hy + rad);
        let (mx, my) = (qx.max(0.0), qy.max(0.0));
        let d = (sqrt(mx * mx + my * my) + qx.max(qy).min(0.0) - rad) / fh;
        if d < -0.045 {
            return ([0.0; 3], 0.0);
        }
        let innen = stufe(-0.045, 0.0, d);
        let a = (0.72 * innen * innen).max(stufe(-0.004, 0.004, d));
        if d < -0.004 {
            return ([0.0; 3], a);
        }
        // (the sill catches the light from above, the edge over it lies in the dark)
        let unten = stufe(-0.3, 1.0, py / hy);
        let kante = buckel(d, 0.022, 0.024) * (0.035 + 0.17 * unten);
        let grund = 0.050 * (1.0 - 0.55 * stufe(0.02, 0.22, d)) * stufe(0.0, 0.012, d);
        ([grund + kante, grund * 1.02 + kante * 0.98, grund * 0.95 + kante * 0.82], a)
    })
}

impl Optik {
    /// the frame of a seat over the whole window
    fn rahmen(&mut self, ui: &mut Ui, w: i32, h: i32, p: &Panzer, platz: Platz) {
        if self.visier.zeichnen(ui, w, h, p, platz) {
            return;
        }
        let (fach, bau): (&mut Rahmenbild, fn(i32, i32) -> Rc<Surface>) = match platz {
            Platz::Richtschuetze => (&mut self.rund, rund),
            Platz::Fahrer if p.kzf => (&mut self.rund, rund),
            // (who leads a gun stands in the open)
            Platz::Fahrer if p.zug.is_some() => return,
            Platz::Fahrer if p.bau.art == Art::Tiger => (&mut self.schlitz, schlitz),
            Platz::Fahrer => (&mut self.spiegel, spiegel),
            Platz::Kommandant | Platz::Beobachter => return,
        };
        if !fach.as_ref().is_some_and(|f| (f.0, f.1) == (w, h)) {
            self.ver += 1;
            *fach = Some((w, h, bau(w, h)));
        }
        if let Some(f) = fach {
            ui.draw_image(&f.2, self.ver, 0, 0, w, h);
        }
    }
}

/// a point of the window in 1/256 px
fn fx(v: f64) -> i32 {
    (v * 256.0) as i32
}

pub struct Stift<'a> {
    pub ui: &'a mut Ui,
    /// a pixel of a window of 96 dpi
    pub e: f64,
}

impl Stift<'_> {
    /// a fine dark line with a faint light edge: seen on houses and in the shade
    fn strich(&mut self, a: [f64; 2], b: [f64; 2]) {
        for (breit, farbe) in [(3.2, 0x38F0_ECD8u32), (1.5, 0xF00C_0C0C)] {
            self.linie(a, b, breit, farbe);
        }
    }

    pub fn linie(&mut self, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
        self.ui.draw_color(farbe);
        self.ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(breit * self.e));
    }

    pub fn kreis(&mut self, m: [f64; 2], r: f64, dick: f64, farbe: u32) {
        self.ui.draw_color(farbe);
        self.ui.draw_circle(fx(m[0]), fx(m[1]), fx(r), fx(dick * self.e));
    }

    /// an open triangle, its tip at `s`, `b` wide and `h` high below it
    fn dreieck(&mut self, s: [f64; 2], b: f64, h: f64) {
        let (l, r) = ([s[0] - 0.5 * b, s[1] + h], [s[0] + 0.5 * b, s[1] + h]);
        self.strich(s, l);
        self.strich(l, r);
        self.strich(r, s);
    }
}

/// everything over the picture while the player is in a tank
pub fn zeichnen(ui: &mut Ui, optik: &mut Optik, w: i32, h: i32, s: &Spiel, st: &Stand, sicht: &game::View, fov: f64) {
    let (Some(p), Some(platz)) = (s.panzer(), s.platz()) else { return };
    let b = &p.bau;
    let karte = p.feuerleit.filter(|_| platz == Platz::Richtschuetze && !p.zerstoert());
    if !p.zerstoert() && p.flug.is_none() && karte.is_none() {
        optik.rahmen(ui, w, h, p, platz);
    }
    let e = ui.dp(100) as f64 / 100.0;
    let (cx, cy) = (0.5 * w as f64, 0.5 * h as f64);
    // px of a tangent of 1
    let (sn, cs) = sincos(0.5 * fov);
    let k = cy * cs / sn;
    let punkt = |q: Vec3| -> Option<[f64; 2]> {
        let d = q - sicht.eye;
        let z = d.dot(sicht.forward);
        (z > 0.5).then(|| [cx + d.dot(sicht.right()) * k / z, cy - d.dot(sicht.up) * k / z])
    };
    if p.flug.is_some() {
        if !p.zerstoert() {
            crate::pegasus_hud::im_blick(&mut Stift { ui, e }, w, h, s, p, sicht, &punkt);
            if p.am_pult().is_some() {
                crate::pegasus_hud::zeichnen(ui, w, h, s, p, e);
            } else if p.jet().is_some() {
                crate::jet_hud::zeichnen(ui, w, h, s, p, st, platz, sicht, k, e);
            } else {
                crate::flug_hud::zeichnen(ui, w, h, s, p, st, platz, sicht, k, e);
            }
            tafel(ui, w, h, s, p, platz);
        }
        zustand(ui, w, h, s, p, st);
        return;
    }
    if let Some(o) = karte {
        feuerleitkarte(ui, w, h, e, s, p, o, &punkt);
        tafel(ui, w, h, s, p, platz);
        zustand(ui, w, h, s, p, st);
        return;
    }
    if !p.zerstoert() {
        crate::pegasus_hud::im_blick(&mut Stift { ui, e }, w, h, s, p, sicht, &punkt);
    }
    match platz {
        Platz::Richtschuetze => {
            let r = RADIUS * h as f64;
            // (visier.rs) over iron sights one's own eye is all, a weapon station's screen has its marks
            let eigen = crate::visier::mitte(ui, w, h, s, p, st, sicht);
            let mut z = Stift { ui, e };
            // ---- the graticule (its mils are true; at the lowest magnification it stays as large as one can read)
            let m = (k * STRICH).max(3.0 * e);
            let stufen = b.w.zoom;
            if eigen {
            } else if b.w.rechner {
                // (a cross with a gap, a dot where the shell goes: the tank lifts the gun by itself)
                for (breit, farbe) in [(4.0, 0xA010_1010u32), (1.8, 0xF0FF_B347)] {
                    for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
                        z.linie([cx + x * 14.0 * e, cy + y * 14.0 * e], [cx + x * 74.0 * e, cy + y * 74.0 * e], breit, farbe);
                        z.linie([cx + x * 74.0 * e - y * 7.0 * e, cy + y * 74.0 * e - x * 7.0 * e], [cx + x * 74.0 * e + y * 7.0 * e, cy + y * 74.0 * e + x * 7.0 * e], breit, farbe);
                    }
                }
                z.kreis([cx, cy], 2.2 * e, 0.0, 0xF0FF_5A3C);
                let ziele = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
                let weit = strahl(&s.sim, &ziele, Some(p.nr), sicht.eye, sicht.forward, panzer::WEIT).map(|x| x.t);
                let zahl = weit.map_or(String::from("- - -"), |t| format!("{} m", (t / 5.0 + 0.5) as i64 * 5));
                let px = (15.0 * e) as i32;
                text(z.ui, cx as i32 - text_w(&zahl, px) / 2, (cy + 0.52 * r) as i32, &zahl, px, true, 0xF0FF_B347);
            } else {
                z.dreieck([cx, cy], 4.0 * m, 4.0 * m);
                for i in 1..=3 {
                    for v in [-1.0, 1.0] {
                        z.dreieck([cx + v * (4.0 * i as f64 + 1.0) * m, cy + 2.0 * m], 2.0 * m, 2.0 * m);
                    }
                }
                // ---- the drop of the shell: dashes for the distances (below 2.5 times every other one, they would lie on each other)
                let klein = st.zoom < 0.5 * (stufen[0] + stufen[1]);
                {
                    for (i, weit) in [400.0, 800.0, 1200.0, 1600.0, 2000.0].into_iter().enumerate().filter(|(i, _)| !klein || i % 2 == 1) {
                        let y = cy + k * panzer::fall(p.waffe().v0, weit);
                        let lang = if i % 2 == 1 { 5.0 } else { 3.0 };
                        for v in [-1.0, 1.0] {
                            z.strich([cx + v * 16.0 * m, y], [cx + v * (16.0 + lang) * m, y]);
                        }
                        if i % 2 == 1 {
                            let px = (11.0 * e) as i32;
                            let zahl = format!("{}", weit as i64 / 100);
                            let x = (cx - (22.5 * m) - text_w(&zahl, px) as f64) as i32;
                            text(z.ui, x, (y + 0.36 * px as f64) as i32, &zahl, px, true, 0xF0E8_E4D0);
                        }
                    }
                }
            }
            // (a cracked lens)
            if !p.optik_ganz() {
                let mut a = 0.4;
                for i in 0..9 {
                    let (sn, cs) = sincos(a);
                    let l = r * (0.55 + 0.11 * (i % 4) as f64);
                    let mitte = [cx + 0.16 * r, cy - 0.12 * r];
                    let knick = [mitte[0] + cs * 0.4 * l + sn * 8.0 * e, mitte[1] + sn * 0.4 * l - cs * 8.0 * e];
                    z.linie(mitte, knick, 1.6, 0xB0F0_F4F8);
                    z.linie(knick, [mitte[0] + cs * l, mitte[1] + sn * l], 1.1, 0x90F0_F4F8);
                    a += 0.55 + 0.13 * (i % 3) as f64;
                }
            }
            // ---- the hull under the turret: the dial at the bottom of the sight
            if !eigen {
            let (zx, zy, zr) = (cx, cy + 0.79 * r, 0.115 * r);
            for i in 0..24 {
                let (a, b) = sincos(i as f64 * core::f64::consts::TAU / 24.0);
                let kurz = if i % 6 == 0 { 0.80 } else { 0.90 };
                z.linie([zx + a * zr * kurz, zy - b * zr * kurz], [zx + a * zr, zy - b * zr], 1.2, 0x90F0_F0F0);
            }
            // (up: where the gun points; the hull's front is the turret's turn to the other side)
            let (a, b) = sincos(st.turm);
            let vorn = |v: f64, q: f64| [zx + (a * v + b * q) * zr, zy - (b * v - a * q) * zr];
            z.linie(vorn(-0.50, 0.0), vorn(0.46, 0.0), 0.46 * zr / e, 0xB8C8_C8C4);
            z.linie(vorn(0.40, -0.16), vorn(0.40, 0.16), 2.0, 0xE020_2020);
            z.kreis([zx, zy], 0.17 * zr, 0.0, 0xFFF4_F4F0);
            z.linie([zx, zy], [zx, zy - 0.74 * zr], 2.6, 0xFFF4_F4F0);
            }
            // ---- what a guided missile has before it
            let ziele = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
            crate::flug_hud::ziel_kasten(&mut z, p, &ziele, &punkt, &|q| q[0] > 0.0 && q[0] < w as f64 && q[1] > 0.0 && q[1] < h as f64);
            if !eigen {
                let zoom = format!("{}×", p.bau.w.zoom[p.stufe]).replace('.', if ui::i18n::language_code() == "de" { "," } else { "." });
                let px = ui.dp(15);
                text(ui, (cx + 0.70 * r) as i32, (cy + 0.70 * r) as i32, &zoom, px, true, 0xE0F0_ECE0);
            }
            kompass(ui, w, h, e, sicht);
        }
        Platz::Fahrer => {
            let mut z = Stift { ui, e };
            if p.kzf {
                // (its telescope: a triangle whose tip is where it fires, a line to each side)
                z.dreieck([cx, cy], 15.0 * e, 15.0 * e);
                for v in [-1.0, 1.0] {
                    z.strich([cx + v * 26.0 * e, cy + 15.0 * e], [cx + v * 78.0 * e, cy + 15.0 * e]);
                }
                kompass(ui, w, h, e, sicht);
                tafel(ui, w, h, s, p, platz);
                zustand(ui, w, h, s, p, st);
                return;
            }
            // (where the eye looks: a dot; where the machine gun points: a ring with four ticks, grey while the ball is at its stop)
            z.kreis([cx, cy], 1.6 * e, 0.0, 0xC0F0_F0F0);
            let ziele = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
            let (ziel, drin) = p.bug_ziel(&s.sim, &ziele);
            let (von, r) = panzer::bug_rohr(b, &st.lage, st.bug);
            if let Some(q) = punkt(von + r * (ziel - von).length()).filter(|_| b.bug_mg.is_some()) {
                let farbe = if drin { 0xF0FF_B347 } else { 0xA0B0_B0B0 };
                for (breit, f) in [(3.6, 0x7000_0000u32), (1.8, farbe)] {
                    z.kreis(q, 10.0 * e, breit, f);
                    for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                        z.linie([q[0] + x * 13.0 * e, q[1] + y * 13.0 * e], [q[0] + x * 18.0 * e, q[1] + y * 18.0 * e], breit, f);
                    }
                }
            }
            kompass(ui, w, h, e, sicht);
        }
        Platz::Kommandant => {}
        Platz::Beobachter => kompass(ui, w, h, e, sicht),
    }
    if !p.zerstoert() {
        tafel(ui, w, h, s, p, platz);
    }
    zustand(ui, w, h, s, p, st);
}

/// the howitzer's map: a cross where the shell goes, the circle of its blast, whom the others report, the shells on their way
#[allow(clippy::too_many_arguments)]
fn feuerleitkarte(ui: &mut Ui, w: i32, h: i32, e: f64, s: &Spiel, p: &Panzer, ziel: Vec3, punkt: &dyn Fn(Vec3) -> Option<[f64; 2]>) {
    let (cx, cy) = (0.5 * w as f64, 0.5 * h as f64);
    let l = p.lage(&s.sim);
    let (soll, _, zeit) = p.bogen(&l, ziel);
    let gerichtet = game::camera::wrap_angle(soll[0] - p.turm).abs() < 0.006 && (soll[1] - p.rohr).abs() < 0.006;
    let farbe = if gerichtet { 0xF0FF_B347 } else { 0xE0C8_C8C8 };
    let mut z = Stift { ui, e };
    crate::geschuetz_hud::schwenkbereich(&mut z, p, &l, ziel.y, punkt);
    let je = punkt(ziel + Vec3::new(p.waffe().spreng, 0.0, 0.0)).map_or(20.0, |q| (q[0] - cx).abs());
    for (breit, f) in [(4.0, 0x9000_0000u32), (1.8, farbe)] {
        for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            z.linie([cx + x * 8.0 * e, cy + y * 8.0 * e], [cx + x * 46.0 * e, cy + y * 46.0 * e], breit, f);
        }
        z.kreis([cx, cy], je, breit, f);
    }
    if let Some(g) = &s.gefecht {
        // whom one knows about: red the others, blue one's own, a triangle oneself
        for q in &g.panzer {
            let Some(o) = punkt(q.lage(&s.sim).pos).filter(|o| o[0] > 0.0 && o[1] > 0.0 && o[0] < w as f64 && o[1] < h as f64) else { continue };
            let f = if q.zerstoert() { 0xB060_6060 } else if q.nr == p.nr { 0xFFFF_FFFF } else if q.seite == p.seite { 0xF060_A0FF } else { 0xF0FF_5A3C };
            for (breit, f) in [(4.4, 0x9000_0000u32), (2.2, f)] {
                let r = 8.0 * e;
                z.linie([o[0] - r, o[1] - r], [o[0] + r, o[1] - r], breit, f);
                z.linie([o[0] + r, o[1] - r], [o[0], o[1] + r], breit, f);
                z.linie([o[0], o[1] + r], [o[0] - r, o[1] - r], breit, f);
            }
        }
        crate::pegasus_hud::ziele(&mut z, w, h, s, ziel.y, punkt);
        for x in g.geschosse.iter().filter(|x| x.von == p.nr) {
            if let Some(o) = punkt(Vec3::new(x.ort.x, ziel.y, x.ort.z)) {
                z.kreis(o, 4.0 * e, 0.0, 0xF0FF_D060);
            }
        }
    }
    let weit = game2_core::gefecht::weite(ziel, l.pos);
    let zeile = fuell(&t("{} m  ·  Flugzeit {} s"), &[format!("{}", (weit / 10.0 + 0.5) as i64 * 10), format!("{}", (zeit + 0.5) as i64)]);
    let px = (16.0 * e) as i32;
    text(z.ui, cx as i32 - text_w(&zeile, px) / 2, (cy + 78.0 * e) as i32, &zeile, px, true, farbe);
    let dreht = p.zug.as_ref().is_some_and(|z| z.hebt);
    let was = t(if dreht { "Die Mannschaft dreht das Geschütz …" } else if gerichtet { "gerichtet" } else { "richtet ..." });
    text(z.ui, cx as i32 - text_w(&was, px) / 2, (cy - 62.0 * e) as i32, &was, px, true, farbe);
}

/// the compass at the bottom: the direction of the view (0 north, -Z in the town)
pub fn kompass(ui: &mut Ui, w: i32, h: i32, e: f64, sicht: &game::View) {
    let grad = 180.0 / core::f64::consts::PI;
    let kurs = atan2(sicht.forward.x, -sicht.forward.z) * grad;
    let (cx, y) = (0.5 * w as f64, h as f64 - 22.0 * e);
    let je = 5.0 * e;
    let halb = 34.0;
    let mut z = Stift { ui, e };
    let von = ((kurs - halb) / 5.0) as i32 - 1;
    for i in von..von + 2 * halb as i32 / 5 + 3 {
        let g = 5.0 * i as f64;
        let d = g - kurs;
        if d.abs() > halb {
            continue;
        }
        let stark = i.rem_euclid(3) == 0;
        let hell = ((1.0 - d.abs() / halb) * 200.0) as u32 + 40;
        let x = cx + d * je;
        z.linie([x, y], [x, y + if stark { 6.0 } else { 4.0 } * e], 1.2, hell << 24 | 0x00E8_E8E8);
        if stark {
            let n = (g as i32).rem_euclid(360);
            let name = match n {
                0 => String::from("N"),
                90 => String::from(if ui::i18n::language_code() == "de" { "O" } else { "E" }),
                180 => String::from("S"),
                270 => String::from("W"),
                _ => format!("{n}"),
            };
            let gross = n % 90 == 0;
            let px = (if gross { 15.0 } else { 11.0 } * e) as i32;
            let b = text_w(&name, px);
            text(z.ui, x as i32 - b / 2, (y - 7.0 * e) as i32, &name, px, gross, hell << 24 | 0x00F0_F0F0);
        }
    }
    z.linie([cx, y - 1.0 * e], [cx, y + 10.0 * e], 2.0, 0xFFFF_B347);
}

/// a row of the plate at the bottom right: its name and, at its right end, a value
pub(crate) fn zeile(ui: &mut Ui, r: [i32; 4], name: &str, wert: &str, hell: bool) {
    let [x, y, b, h] = r;
    ui.draw_color(if hell { 0xB0C8_C4B8 } else { 0x9014_161C });
    ui.draw_rrect(x, y, b, h, ui.dp(4));
    let rand = ui.dp(10);
    let oben = (h - ui.dp(20)) / 2;
    let wb = text_w(wert, ui.dp(15)) + ui.dp(6);
    ui.next_rect_px(x + rand, y + oben, b - 2 * rand - wb, ui.dp(20));
    ui.text(if hell { TS_BODY_STRONG } else { TS_BODY }, name);
    if !wert.is_empty() {
        ui.next_rect_px(x + b - rand - wb, y + oben, wb, ui.dp(20));
        ui.text(TS_BODY_STRONG | TX_RIGHT, wert);
    }
}

/// a joint's name as one reads it (the models' names have no umlauts and small letters)
fn gelenkname(n: &str) -> String {
    let text = match n {
        "schild" => "Schild",
        "drehkranz" => "Drehkranz",
        "ausleger" => "Ausleger",
        "stiel" => "Stiel",
        "teleskop" => "Teleskop",
        "loeffel" => "Löffel",
        "haken" => "Haken",
        "heben" => "Gabel heben",
        "neigen" => "Mast neigen",
        "zinken links" => "Zinkenabstand",
        "seitenschub" => "Seitenschub",
        _ => return String::from(n),
    };
    t(text)
}

/// how high the plate with the keys is
fn tafel_hoch(p: &Panzer) -> i32 {
    let viele = p.flug.is_some() || p.bau.w.waffen.len() > 1 || !p.bau.nebel.is_empty() || p.bau.gelenke.len() > 2;
    match (p.platz == Platz::Kommandant, viele) {
        (true, false) => 52,
        (true, true) => 68,
        (false, false) => 84,
        (false, true) => 116,
    }
}

/// the crew, the weapons, the speed, the keys of the seat
fn tafel(ui: &mut Ui, w: i32, h: i32, s: &Spiel, p: &Panzer, platz: Platz) {
    let rand = ui.dp(16);
    let (b, hoch) = (ui.dp(250), ui.dp(28));
    let x = w - rand - b;
    let mut y = h - rand - (3 + i32::from(p.hat_platz(Platz::Beobachter))) * (hoch + ui.dp(3));
    let jet = p.jet().is_some();
    let pegasus = p.pegasus().is_some();
    let namen = if pegasus { crate::pegasus_hud::PLAETZE } else if p.flug.is_some() { ["Pilot", "Waffenoffizier", "Von außen"] } else if p.zug.is_some() { ["Geschützführer", "Richtschütze", "Von außen"] } else { ["Fahrer", "Richtschütze", "Kommandant"] };
    let beobachter = p.hat_platz(Platz::Beobachter).then_some("Beobachter");
    for (i, (q, name)) in Platz::ALLE.into_iter().zip(namen.into_iter().chain(beobachter)).enumerate() {
        // (a jet has one seat; where the second one's plate would be, its flares)
        if jet && q == Platz::Richtschuetze && !pegasus {
            zeile(ui, [x, y + i as i32 * (hoch + ui.dp(3)), b, hoch], &format!("X  {}", t("Täuschkörper")), &format!("{}", p.nebel), false);
            continue;
        }
        if p.bau.gabel.is_some() && q == Platz::Richtschuetze || p.bau.lastanhaenger() && q != Platz::Kommandant {
            continue;
        }
        zeile(ui, [x, y + i as i32 * (hoch + ui.dp(3)), b, hoch], &format!("F{}  {}", i + 1, t(name)), "", q == platz);
    }
    // the weapons of the seat
    let mut waffen: Vec<(String, String, f64, bool)> = Vec::new();
    let fliegt = p.flug.is_some();
    let sek = |x: f64| format!("{}", (x + 0.99) as i64);
    if platz == Platz::Richtschuetze || fliegt {
        let g = p.geladen();
        let stand = if !p.bereit() { t("nicht in Stellung") } else if !p.kanone_ganz() && p.waffe().rohrwaffe() { t("zerstört") } else if p.granaten() == 0 { t("leer") } else if g >= 1.0 { t("bereit") } else { fuell(&t("lädt, {} s"), &[sek((1.0 - g) * p.ladezeit())]) };
        // (a belt: what is in it, what is left; the one chosen is lit, the others wait with their key)
        for (k, (s, w)) in p.waffen.iter().zip(p.bau.w.waffen).enumerate() {
            let zahl = if jet { format!("{}", s.alle()) } else if w.magazin > 1 { format!("{} / {}", s.drin, s.vorrat) } else { format!("{}", s.alle()) };
            let taste = if p.waffen.len() > 1 { format!("{}  ", k + 1) } else { String::new() };
            let mein = k == p.wahl;
            // (that it is ready its green bar says too)
            waffen.push((if mein && (g < 1.0 || stand != t("bereit") || p.waffen.len() == 1) { format!("{taste}{}  ·  {stand}", t(w.name)) } else { format!("{taste}{}", t(w.name)) }, zahl, if mein { g } else { s.geladen(w, 1.0) }, mein && p.waffen.len() > 1));
        }
    }
    if (platz == Platz::Richtschuetze || platz == Platz::Fahrer && p.bau.bug_mg.is_some()) && p.bau.w.mg_vorrat > 0 {
        let (m, name) = if platz == Platz::Fahrer { (&p.mg[1], "Bug-MG") } else { (&p.mg[0], "Turm-MG") };
        let stand = if m.laedt > 0.0 { fuell(&t("neuer Gurt, {} s"), &[sek(m.laedt)]) } else if m.gurt == 0 { t("leer") } else { t("bereit") };
        waffen.push((format!("{}  ·  {stand}", t(name)), format!("{} / {}", m.gurt, m.vorrat), if m.laedt > 0.0 { 1.0 - m.laedt / panzer::GURTZEIT } else { 1.0 }, false));
    }
    // (at the arm: its joints with where they stand)
    if p.arbeitet {
        waffen.clear();
        for (n, k) in p.arme().into_iter().enumerate() {
            let x = &p.bau.gelenke[k];
            let v = p.gelenke[k];
            let wert = if x.art == game2_core::bauart::Bewegung::Schub { format!("{:.1} m", v).replace('.', if ui::i18n::language_code() == "de" { "," } else { "." }) } else { format!("{}°", (v * 180.0 / core::f64::consts::PI + if v < 0.0 { -0.5 } else { 0.5 }) as i64) };
            let spanne = (x.bis - x.von).abs().max(1e-6);
            waffen.push((format!("{}  {}", n + 1, gelenkname(&x.name)), wert, ((v - x.von.min(x.bis)) / spanne).clamp(0.0, 1.0), n == p.griff));
        }
    }
    // (a transport in the air: its ramp, what is still in it)
    let eigene = waffen.len();
    waffen.extend(crate::abwurf_hud::zeilen(s, p));
    y -= ui.dp(12);
    for (n, (name, wert, g, hell)) in waffen.iter().enumerate().rev() {
        y -= hoch + ui.dp(5);
        // (what a load is called is long: "Als Nächstes: Palette mit Kanistern +3")
        let mehr = if n >= eigene { ui.dp(66) } else { 0 };
        let (x, b) = (x - mehr, b + mehr);
        zeile(ui, [x, y, b, hoch], name, wert, *hell);
        // (how far the loading is)
        ui.draw_color(if *g >= 1.0 { 0xFF8F_A860 } else { 0xFFE0_7A3C });
        ui.draw_rect(x, y + hoch, (b as f64 * g) as i32, ui.dp(2));
    }
    // the speed, what the keys do
    let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let kmh = (if jet { v.length() } else if fliegt { sqrt(v.x * v.x + v.z * v.z) } else { p.tempo(&s.sim).abs() } * 3.6 + 0.5) as i64;
    let auf = p.bau.gelenke.iter().any(|g| g.nutzen == game2_core::bauart::Nutzen::Auf);
    let tasten = match platz {
        _ if jet && p.waffen.is_empty() => "Maus: wohin es fliegt  ·  W S: Schub  ·  A D: rollen  ·  Leertaste: bremsen  ·  rechte Maustaste: umsehen  ·  T: Fahrwerk, am Boden Rampe und Türen  ·  B: Anflughilfe  ·  E: aussteigen",
        _ if jet && p.jet().is_some_and(|j| j.schweben) => "Maus: wohin die Nase zeigt  ·  W S: vor, zurück  ·  A D: seitwärts  ·  Leertaste: steigen  ·  Umschalt: sinken  ·  T: Fahrwerk, Haube  ·  V: weiterfliegen  ·  E: aussteigen",
        _ if jet && p.jet().is_some_and(|j| j.w.schwebt) => "Maus: wohin es fliegt  ·  W S: Schub  ·  A D: rollen  ·  Leertaste: bremsen  ·  linke Maustaste: Feuer  ·  rechte: umsehen  ·  T: Fahrwerk, Haube  ·  B: Anflughilfe  ·  V: schweben  ·  E: aussteigen",
        _ if jet => "Maus: wohin es fliegt  ·  W S: Schub  ·  A D: rollen  ·  Leertaste: bremsen  ·  linke Maustaste: Feuer  ·  rechte: umsehen  ·  T: Fahrwerk, Haube  ·  B: Anflughilfe  ·  V: Bremsschirm  ·  E: aussteigen",
        Platz::Richtschuetze if fliegt => "W A S D: Visier  ·  linke Maustaste: Feuer  ·  Mausrad: Zoom  ·  Leertaste, Umschalt: steigen, sinken",
        _ if fliegt => "W S: vor, zurück  ·  A D: drehen  ·  Leertaste: steigen  ·  Umschalt: sinken  ·  Maus: zielen  ·  linke Maustaste: Feuer  ·  E: aussteigen",
        Platz::Fahrer if p.bau.bug_mg.is_none() => "W A S D: fahren  ·  Maus: umsehen  ·  E: aussteigen",
        Platz::Fahrer => "Maus: umsehen und zielen  ·  rechte Maustaste: Bug-MG  ·  Mausrad: durch das Zielfernrohr des MGs  ·  E: aussteigen",
        Platz::Richtschuetze if p.feuerleit.is_some() => "W A S D: Ziel verschieben  ·  linke Maustaste: Feuer  ·  Mausrad: Zoom  ·  B: Karte schließen",
        Platz::Richtschuetze => "W A S D: Kanone richten  ·  linke Maustaste: Kanone  ·  rechte Maustaste: Turm-MG  ·  Mausrad: Zoom",
        Platz::Kommandant => "Maus: umsehen  ·  Mausrad: Abstand  ·  W A S D: fahren  ·  E: aussteigen",
        Platz::Beobachter => "W A S D: fahren  ·  Maus: umsehen  ·  E: aussteigen",
    };
    let mut hilfe = t(tasten);
    let aussen_sitz = platz == Platz::Kommandant;
    if p.waffen.len() > 1 && (fliegt || platz == Platz::Richtschuetze) {
        hilfe = format!("{hilfe}  ·  {}", fuell(&t("1 bis {}: Waffe"), &[format!("{}", p.waffen.len())]));
    }
    if aussen_sitz && s.gefecht.as_ref().is_some_and(|g| g.panzer.len() > 1) {
        hilfe = format!("{hilfe}  ·  {}", t("Bild auf, Bild ab: anderes Fahrzeug"));
    }
    if fliegt && !jet && s.gefecht.as_ref().is_some_and(|g| g.an) {
        hilfe = format!("{hilfe}  ·  {}", t("unter 20 m: erst aus der Nähe zu entdecken"));
    }
    if p.bau.gabel.is_some() {
        hilfe = if p.arbeitet { t("W S: das gewählte Gelenk  ·  A D: Gabel zur Seite  ·  1: heben  ·  2: neigen  ·  3: Zinken  ·  B: wieder fahren") } else { format!("{hilfe}  ·  {}", t("B: Gabel heben, neigen, verschieben")) };
    } else if !p.arme().is_empty() && aussen_sitz {
        hilfe = if p.arbeitet { t("W S: das gewählte Gelenk  ·  A D: drehen  ·  1 bis 9: Gelenk wählen  ·  B: wieder fahren") } else { format!("{hilfe}  ·  {}", t("B: am Arm arbeiten")) };
    }
    if (p.bau.seil.is_some() || p.bau.haken.is_some()) && aussen_sitz {
        hilfe = format!("{hilfe}  ·  {}", t("V: anhängen, abhängen"));
    }
    if p.bau.bruecke.is_some() && aussen_sitz {
        hilfe = format!("{hilfe}  ·  {}", t("V: Brücke ablegen, aufnehmen"));
    }
    if !p.bau.nebel.is_empty() && p.nebel > 0 && !jet {
        hilfe = format!("{hilfe}  ·  {}", fuell(&t("X: Nebel ({})"), &[format!("{}", p.nebel)]));
    }
    if p.bau.w.haubitze && p.feuerleit.is_none() {
        hilfe = format!("{hilfe}  ·  {}", t("B: Feuerleitkarte"));
    }
    // ((military wave 1) the player's map on the training area)
    if s.karte.is_some() && aussen_sitz {
        hilfe = format!("{hilfe}  ·  {}", t("M: Karte"));
    }
    if auf && platz != Platz::Richtschuetze && !jet {
        hilfe = format!("{hilfe}  ·  {}", t("T: Türen und Luken"));
    }
    if p.laderaum().is_some() && p.flug.as_ref().is_some_and(|f| f.luft) {
        hilfe = t("V: Rampe  ·  linke Maustaste: die hinterste Last abwerfen, gehalten eine nach der anderen  ·  Maus: wohin es fliegt  ·  W S: Schub  ·  A D: rollen  ·  Leertaste: bremsen  ·  T: Fahrwerk  ·  M: Karte");
    }
    let hilfe = crate::geschuetz_hud::hilfe(p).or_else(|| crate::pegasus_hud::hilfe(s, p, platz)).unwrap_or(hilfe);
    let mut zeilen = [fuell(&t("{} km/h"), &[format!("{kmh}")]), hilfe];
    if let Some(stand) = crate::geschuetz_hud::stand(p) {
        zeilen[0] = if kmh > 0 { format!("{stand}  ·  {}", zeilen[0]) } else { stand };
    }
    if let Some(stand) = crate::pegasus_hud::stand(p, &zeilen[0]) {
        zeilen[0] = stand;
    }
    let aussen = platz == Platz::Kommandant;
    let breit = ui.dp(if aussen { 560 } else { 300 }).min(w - 3 * rand - b);
    let hb = ui.dp(tafel_hoch(p));
    ui.draw_color(0x9014_161C);
    ui.draw_rrect(rand, h - rand - hb, breit, hb, ui.dp(6));
    ui.next_rect_px(rand + ui.dp(10), h - rand - hb + ui.dp(6), breit - ui.dp(20), ui.dp(20));
    ui.text(TS_BODY_STRONG, &zeilen[0]);
    ui.next_rect_px(rand + ui.dp(10), h - rand - hb + ui.dp(27), breit - ui.dp(20), hb - ui.dp(30));
    ui.text(TS_CAPTION | TX_WRAP, &zeilen[1]);
}

/// At the tail, in a vehicle on the ramp, or in the pilot's seat.
pub fn laden(s: &Spiel) -> Option<String> {
    let g = s.gefecht.as_ref()?;
    if s.modus == game2_core::spiel::Modus::ZuFuss {
        let k = g.am_heck(&s.sim, s.figur.position)?;
        return (!g.panzer[k].offen).then(|| t("T: Laderampe öffnen"));
    }
    let p = g.mein()?;
    if let Some(stand) = g.gabelstand(&s.sim) {
        return Some(gabel(p, stand));
    }
    if let Some(i) = g.ladewechsel(&s.sim) {
        return Some(if p.jet().is_some() {
            fuell(&t("V: {} zum Ausladen übernehmen"), &[t(g.panzer[i].bau.art.name())])
        } else {
            t("V: Fahrzeug sichern und ins Cockpit wechseln")
        });
    }
    // (before an open ramp it cannot go up: why not)
    if let Some((k, grund)) = g.zu_gross(&s.sim) {
        use game2_core::fracht::Grund;
        let name = t(g.panzer[k].bau.art.name());
        let (tonnen, meter) = (|v: f64| crate::jet_hud::komma(v / 1000.0, 1), |v: f64| crate::jet_hud::komma(v, 2));
        return Some(match grund {
            Grund::Schwer(hat, darf) => fuell(&t("Zu schwer für die {}: {} t, höchstens {} t."), &[name, tonnen(hat), tonnen(darf)]),
            Grund::Voll(hat, frei) => fuell(&t("Kein Platz mehr in der {}: noch {} t frei, dieses Fahrzeug wiegt {} t."), &[name, tonnen(frei), tonnen(hat)]),
            Grund::Breit(hat, darf) => fuell(&t("Zu breit für die {}: {} m, höchstens {} m."), &[name, meter(hat), meter(darf)]),
            Grund::Hoch(hat, darf) => fuell(&t("Zu hoch für die {}: {} m, höchstens {} m."), &[name, meter(hat), meter(darf)]),
            Grund::Lang(hat, darf) => fuell(&t("Zu lang für die {}: {} m, höchstens {} m."), &[name, meter(hat), meter(darf)]),
        });
    }
    if g.im_laderaum(&s.sim) {
        return Some(t("Gerade auf den Ladeboden fahren und anhalten."));
    }
    if p.zuladung > 0.0 && p.jet().is_some_and(|j| j.boden) {
        return Some(fuell(&t("Gesichert: {} kg  ·  T: Rampe"), &[format!("{:.0}", p.zuladung)]));
    }
    let k = g.mein;
    if let Some(satz) = g.ladung_belegt(&s.sim, k) {
        return Some(t(satz));
    }
    let drin = g.ladung_im_raum(&s.sim, k);
    if drin > 0.0 {
        return Some(fuell(&t("Im Laderaum: {} kg  ·  T: schließen und sichern"), &[format!("{drin:.0}")]));
    }
    p.ladebereit(&s.sim).then(|| t("Rampe offen  ·  Bild ab: nächstes Fahrzeug"))
}

/// The forklift's driver: what is ahead and how the forks have to go, whether they are far enough in, what is on them.
fn gabel(p: &Panzer, stand: Gabelstand) -> String {
    let cm = |v: f64| format!("{}", (v.abs() * 100.0 + 0.5) as i64);
    match stand {
        Gabelstand::Traegt(kg) => fuell(&t(if p.arbeitet { "Auf der Gabel: {} kg  ·  1, dann S: absetzen  ·  B: fahren" } else { "Auf der Gabel: {} kg  ·  B: absetzen" }), &[format!("{kg:.0}")]),
        Gabelstand::ZuSchwer(kg) => fuell(&t("Zu schwer für die Gabel: {} kg"), &[format!("{kg:.0}")]),
        Gabelstand::Drin { fehlt, .. } if fehlt > 0.01 => fuell(&t("Noch {} cm einfahren"), &[cm(fehlt)]),
        Gabelstand::Drin { .. } => t(if p.arbeitet { "1, dann W: anheben" } else { "B: anheben" }),
        Gabelstand::Vor { sorte, weit, hoch, seite, gerade } => {
            let so = &game2_core::ladung::SORTEN[sorte];
            let mut z = format!("{}, {:.0} kg", t(so.name), so.masse);
            if !gerade {
                return format!("{z}  ·  {}", t("gerade davor fahren"));
            }
            if hoch.abs() > 0.012 {
                z = format!("{z}  ·  {}", fuell(&t(if hoch > 0.0 { "Gabel {} cm höher" } else { "Gabel {} cm tiefer" }), &[cm(hoch)]));
            }
            if seite.abs() > 0.012 {
                z = format!("{z}  ·  {}", fuell(&t(if seite > 0.0 { "{} cm nach links" } else { "{} cm nach rechts" }), &[cm(seite)]));
            }
            if weit > 0.0 {
                z = format!("{z}  ·  {}", fuell(&t("noch {} m"), &[format!("{weit:.1}").replace('.', if ui::i18n::language_code() == "de" { "," } else { "." })]));
            }
            z
        }
    }
}

/// a part's colour by its health
fn farbe(h: f64) -> u32 {
    if h <= 0.0 {
        0xFFD8_3A2C
    } else if h < 0.4 {
        0xFFE0_7A3C
    } else if h < 0.75 {
        0xFFE2_C04A
    } else {
        0xFF7F_9A58
    }
}

/// the tank from above: its tracks, its hull, the parts inside, the turret as it stands, each in the colour of its health
fn umriss(ui: &mut Ui, x0: i32, y0: i32, b: i32, h: i32, p: &Panzer, st: &Stand) {
    let bau: &Bauart = &p.bau;
    let z = &p.schaden;
    let e = ui.dp(100) as f64 / 100.0;
    let (lang, breit) = (2.0 * bau.halb.z, 2.0 * bau.halb.x);
    let m = ((h as f64 - 62.0 * e) / lang).min((b as f64 - 34.0 * e) / breit);
    // (a helicopter with its tail)
    let (m, weg) = bau.luft.as_ref().map_or((m, 0.0), |l| {
        let ganz = bau.mitte.z + bau.halb.z - (l.heck_mitte.z - l.heck_halb.z);
        let m = (h as f64 - 40.0 * e) / ganz;
        (m, (0.5 * ganz - bau.halb.z) * m)
    });
    let (cx, cy) = (x0 as f64 + 0.5 * b as f64, y0 as f64 + 0.5 * h as f64 - weg + if weg > 0.0 { -8.0 } else { 2.0 } * e);
    // (front up; the tank's left is the picture's left)
    let ort = |x: f64, z: f64| [cx - x * m, cy - (z - bau.mitte.z) * m];
    let kasten = |ui: &mut Ui, lo: [f64; 2], hi: [f64; 2], f: u32, r: i32| {
        let (a, c) = (ort(hi[0], hi[1]), ort(lo[0], lo[1]));
        ui.draw_color(f);
        ui.draw_rrect(a[0] as i32, a[1] as i32, ((c[0] - a[0]) as i32).max(2), ((c[1] - a[1]) as i32).max(2), r);
    };
    ui.draw_color(0xC014_161C);
    ui.draw_rrect(x0, y0, b, h, ui.dp(6));
    let (hb, l) = (bau.halb.x, bau.halb.z);
    let blinkt = st.seit as i64 % 2 == 0;
    if bau.antrieb == Antrieb::Rad {
        for k in 0..2 * bau.n() {
            let (a, s) = (k / 2, if k % 2 == 0 { 1.0 } else { -1.0 });
            let x = s * bau.spur_je[a];
            let f = if z.reifen & 1 << k != 0 { 0xFFD8_3A2C } else { 0xFF5A_5F56 };
            kasten(ui, [x - 0.5 * bau.breite, bau.achsen[a] - 0.9 * bau.rolle_r], [x + 0.5 * bau.breite, bau.achsen[a] + 0.9 * bau.rolle_r], f, ui.dp(2));
        }
    }
    if let Some(l) = &bau.luft {
        let (m, h) = (l.heck_mitte, l.heck_halb);
        kasten(ui, [m.x - h.x.min(0.45), m.z - h.z], [m.x + h.x.min(0.45), m.z + h.z], 0xFF30_352E, ui.dp(3));
    }
    for k in 0..if bau.antrieb == Antrieb::Kette { 2 } else { 0 } {
        let x = if k == 0 { bau.spur } else { -bau.spur };
        let f = if z.kette[k] > 0.0 { if blinkt { 0xFFD8_3A2C } else { 0xFFE0_7A3C } } else { 0xFF5A_5F56 };
        kasten(ui, [x - 0.5 * bau.breite, bau.mitte.z - l], [x + 0.5 * bau.breite, bau.mitte.z + l], f, ui.dp(3));
    }
    let innen = if bau.antrieb == Antrieb::Luft { hb } else { (hb - bau.breite).max(0.5 * hb) };
    kasten(ui, [-innen, bau.mitte.z - l], [innen, bau.mitte.z + l], 0xFF30_352E, ui.dp(3));
    let teil = |k: usize| (bau.module[k], z.teile[k]);
    for k in 0..bau.module.len() {
        let (t, hp) = teil(k);
        if t.gruppe == Gruppe::Wanne {
            kasten(ui, [t.lo.x, t.lo.z], [t.hi.x, t.hi.z], farbe(hp), ui.dp(2));
        }
    }
    // the turret turned as it is: a disc, the gun
    let (sn, cs) = sincos(st.turm);
    let dreh = |x: f64, z: f64| ort(bau.turm_x + x * cs + z * sn, bau.turm_z - x * sn + z * cs);
    let r = 0.72 * bau.turm_halb.x * m;
    let kranz = p.teil(|t| t == Teil::Turmkranz);
    let mut stift = Stift { ui, e };
    let o = ort(bau.turm_x, bau.turm_z);
    stift.kreis(o, r, 0.0, 0xF042_483E);
    stift.kreis(o, r, 2.4, farbe(kranz));
    let g = p.teil(|t| t == Teil::Geschuetz);
    // (the barrel not out of the plate)
    let quer = (0.5 * b as f64 - 6.0 * e) / m;
    let lang_rohr = (bau.zapfen[1] + bau.muendung).min(bau.halb.z + 0.9).min(quer / sn.abs().max(0.05));
    stift.linie(dreh(0.0, 0.5 * bau.turm_halb.z), dreh(0.0, lang_rohr), 4.2, farbe(g));
    let seh = p.teil(|t| t == Teil::Optik);
    let auge = if bau.luft.is_some() { ort(bau.optik.x, bau.optik.z) } else { dreh(bau.optik.x, bau.zapfen[1]) };
    stift.kreis(auge, 2.6 * e, 0.0, farbe(seh));
    if let Some(l) = &bau.luft {
        // (the rotors: rings in their health)
        stift.kreis(ort(0.0, l.rotor.z), (l.rotor_r * m).min(0.5 * b as f64 - 5.0 * e), 1.6, farbe(p.teil(|t| t == Teil::Rotor)));
        if let Some(r) = l.heckrotor {
            stift.kreis(ort(r.x, r.z), (l.heckrotor_r * m).max(4.0 * e), 1.8, farbe(p.teil(|t| t == Teil::Heckrotor)));
        }
    }
    for k in 0..bau.module.len() {
        let (t, hp) = teil(k);
        if t.gruppe == Gruppe::Turm && matches!(t.teil, Teil::Munition(_)) {
            let q = dreh(0.5 * (t.lo.x + t.hi.x), 0.5 * (t.lo.z + t.hi.z));
            stift.linie([q[0] - 4.0 * e, q[1]], [q[0] + 4.0 * e, q[1]], 6.0, farbe(hp));
        }
    }
    let name = format!("{}  {} %", p.bau.art.name(), (z.struktur * 100.0 + 0.5) as i64);
    // (a long name smaller, so that it stays on the plate)
    let platz = b - ui.dp(8);
    let px = (ui.dp(8)..=ui.dp(12)).rev().find(|px| text_w(&name, *px) <= platz).unwrap_or(ui.dp(8));
    let tb = text_w(&name, px);
    text(ui, x0 + (b - tb) / 2, y0 + h - ui.dp(9), &name, px, true, farbe(z.struktur.max(0.001)));
}

/// what is hurt, what is mended, what the last hit did, how the fight stands
fn zustand(ui: &mut Ui, w: i32, h: i32, s: &Spiel, p: &Panzer, st: &Stand) {
    let Some(g) = &s.gefecht else { return };
    let z = &p.schaden;
    let rand = ui.dp(16);
    if p.zerstoert() {
        // ---- it is over
        let (b, hb) = (ui.dp(520).min(w - 2 * rand), ui.dp(86));
        let (x, y) = ((w - b) / 2, h - rand - hb);
        ui.draw_color(0xB014_161C);
        ui.draw_rrect(x, y, b, hb, ui.dp(6));
        ui.next_rect_px(x + ui.dp(14), y + ui.dp(10), b - ui.dp(28), ui.dp(30));
        let aus = z.ende.is_some_and(|e| e.ende == Ende::Ausgebrannt);
        ui.text(TS_SUBTITLE | TX_CENTER, &fuell(&t(if aus { "{}: ausgebrannt" } else { "{}: außer Gefecht" }), &[String::from(p.bau.art.name())]));
        ui.next_rect_px(x + ui.dp(14), y + ui.dp(48), b - ui.dp(28), ui.dp(24));
        ui.text(TS_BODY | TX_CENTER, &t("E: aussteigen  ·  R: alle Panzer neu aufstellen"));
        treffer(ui, w, g, DT);
        return;
    }
    // ---- the tank from above, over the plate with the speed
    let (b, hb) = (ui.dp(118), ui.dp(178));
    let unten = h - rand - ui.dp(tafel_hoch(p)) - ui.dp(8);
    umriss(ui, rand, unten - hb, b, hb, p, st);
    // ---- what is the matter, beside it
    let mut zeilen: Vec<(String, u32)> = Vec::new();
    if z.brennt > 0.0 {
        zeilen.push((t(if z.loescher > 0 { "Feuer! Die Besatzung löscht." } else { "Feuer! Nichts mehr zum Löschen da." }), 0xFFFF_7A4A));
    }
    let sek = |f: Flick| z.flickt.filter(|x| x.0 == f).map(|x| format!("{}", (x.1 + 0.99) as i64));
    for k in 0..2 {
        if z.kette[k] > 0.0 {
            let name = t(if k == 0 { "Linke Kette gerissen" } else { "Rechte Kette gerissen" });
            zeilen.push((sek(Flick::Kette(k)).map_or(name.clone(), |x| format!("{name}  ·  {}", fuell(&t("wird geflickt, {} s"), &[x]))), 0xFFFF_A060));
        }
    }
    for (k, m) in p.bau.module.iter().enumerate() {
        if z.teile[k] <= 0.0 && !matches!(m.teil, Teil::Munition(_) | Teil::Tank) {
            let name = fuell(&t("{} ausgefallen"), &[t(m.teil.name())]);
            zeilen.push((sek(Flick::Modul(k)).map_or(name.clone(), |x| format!("{name}  ·  {}", fuell(&t("wird geflickt, {} s"), &[x]))), 0xFFFF_A060));
        }
    }
    if z.reifen != 0 {
        zeilen.push((fuell(&t("{} Reifen platt"), &[format!("{}", z.reifen.count_ones())]), 0xFFE2_C04A));
    }
    if z.abgeblasen {
        zeilen.push((t("Bereitschaftsmunition abgebrannt, Nachladen dauert länger"), 0xFFE2_C04A));
    }
    if !zeilen.is_empty() && !p.faehrt() && z.flickt.is_none() && z.brennt == 0.0 && p.tempo(&s.sim).abs() > 0.4 {
        zeilen.push((t("Zum Flicken anhalten."), 0xFFE8_E4D8));
    }
    let px = ui.dp(15);
    let mut y = unten - ui.dp(8) - ui.dp(22) * (zeilen.len() as i32 - 1).max(0);
    for (zeile, f) in &zeilen {
        text(ui, rand + b + ui.dp(14), y, zeile, px, true, *f);
        y += ui.dp(22);
    }
    // ---- the fight
    let oben = if !g.an {
        t("G: Gefecht beginnen")
    } else {
        let seite = p.seite;
        let lebt = |s: u8| g.panzer.iter().filter(|q| q.seite == s && !q.zerstoert()).count();
        fuell(&t("Gefecht: {} gegen {}  ·  R: alle neu aufstellen"), &[format!("{}", lebt(seite)), format!("{}", lebt(1 - seite))])
    };
    let bo = text_w(&oben, ui.dp(15)) + ui.dp(36);
    ui.draw_color(0x9014_161C);
    ui.draw_rrect((w - bo) / 2, ui.dp(10), bo, ui.dp(28), ui.dp(6));
    ui.next_rect_px((w - bo) / 2, ui.dp(14), bo, ui.dp(20));
    ui.text(TS_BODY_STRONG | TX_CENTER, &oben);
    treffer(ui, w, g, DT);
}

/// the count of the firing range: while one is on it, and the last hit for a while
pub fn bahn(ui: &mut Ui, w: i32, s: &Spiel, k: &game2_core::munster::Karte) {
    let o = s.fokus();
    let nah = (o.x - game2_core::munster::BAHN_X).abs() < 190.0 && o.z < game2_core::munster::BAHN_Z + 120.0;
    if !nah && k.treffer == 0 {
        return;
    }
    let zahl = |v: f64| format!("{}", (v + 0.5) as i64);
    let mut zeilen = alloc::vec![t("Schießbahn 7"), fuell(&t("{} Treffer  ·  {} Punkte"), &[format!("{}", k.treffer), format!("{}", k.punkte)])];
    if k.treffer > 0 {
        zeilen.push(fuell(&t("weitester Treffer: {} m"), &[zahl(k.weitester)]));
    }
    if let Some(l) = k.letzter.filter(|l| s.takt.saturating_sub(l.takt) < 180) {
        zeilen.push(fuell(&t("Treffer auf {} m: +{}"), &[zahl(l.weit), format!("{}", l.punkte)]));
    }
    let (m, lh, pad) = (ui.dp(16), ui.dp(22), ui.dp(10));
    let b = zeilen.iter().map(|z| text_w(z, ui.dp(15))).max().unwrap_or(0) + 2 * pad;
    let h = zeilen.len() as i32 * lh + 2 * pad - ui.dp(4);
    ui.draw_color(0xB01A_1E28);
    ui.draw_rrect(w - m - b, m, b, h, ui.dp(8));
    for (i, z) in zeilen.iter().enumerate() {
        ui.next_rect_px(w - m - b + pad, m + pad + i as i32 * lh, b - 2 * pad, lh);
        ui.text(if i == 0 || i == 3 { TS_BODY_STRONG } else { TS_BODY }, z);
    }
}

/// what the last hit did, for five seconds ((military wave 2) on foot too: handwaffe_hud.rs)
pub(crate) fn treffer(ui: &mut Ui, w: i32, g: &game2_core::gefecht::Gefecht, dt: f64) {
    let Some(m) = &g.meldung else { return };
    let alter = g.uhr.saturating_sub(m.takt) as f64 * dt;
    if alter > 5.0 {
        return;
    }
    let hell = ((1.0 - stufe(4.2, 5.0, alter)) * 255.0) as u32;
    let was = match m.ausgang {
        Ausgang::Abgeprallt => "Abgeprallt",
        Ausgang::Gestoppt => "Nicht durchschlagen",
        Ausgang::Kette => "Kette getroffen",
        Ausgang::Durchschlagen => "Durchschlag",
        Ausgang::Gesprengt => "Splitter",
    };
    let mut titel = if m.auf_mich { format!("{}  ·  {}", t("Wir sind getroffen"), t(was)) } else { format!("{}: {}", m.art.name(), t(was)) };
    if let Some(e) = m.ende {
        titel = format!("{titel}  ·  {}", t(if e == Ende::Ausgebrannt { "brennt aus" } else { "außer Gefecht" }));
    }
    let mut teile: Vec<String> = Vec::new();
    if !matches!(m.ausgang, Ausgang::Kette | Ausgang::Gesprengt) {
        teile.push(format!("{} ({} mm, {}°)", m.platte, (m.wirksam.min(9999.0) + 0.5) as i64, (m.winkel + 0.5) as i64));
    }
    if m.kette {
        teile.push(t("Kette gerissen"));
    }
    teile.extend(m.teile.iter().map(|x| t(x.name())));
    let farbe = match (m.auf_mich, m.ausgang) {
        (true, Ausgang::Durchschlagen) => 0x00FF_6A4A,
        (true, _) => 0x00FF_B080,
        (false, Ausgang::Durchschlagen) => 0x00FF_D060,
        _ => 0x00E8_E4D8,
    };
    let (gross, klein) = (ui.dp(20), ui.dp(14));
    let y = ui.dp(74);
    text(ui, (w - text_w(&titel, gross)) / 2, y, &titel, gross, true, hell << 24 | farbe);
    let zeile = teile.join("  ·  ");
    text(ui, (w - text_w(&zeile, klein)) / 2, y + ui.dp(22), &zeile, klein, false, hell << 24 | 0x00F0_ECE0);
}
