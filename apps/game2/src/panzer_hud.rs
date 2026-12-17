// panzer_hud -- (experiment) what the player in the Tiger has before his eyes (app.rs draws it over the picture)
//
//   the gunner    the round sight in its dark tube, the graticule (the middle triangle's tip is where the shell goes, the small ones 4 mils
//                 apart, the dashes below for 4, 8, 12, 16 and 20 hundred metres), where the turret is on its way to, the hull under the
//                 turret as a dial, the compass
//   the driver    the visor's slit, where the bow machine gun points
//   the commander nothing but the crew
//   for all       the crew with their keys, the weapons with their rounds, the speed, the keys of the seat
//
//   Optik         the two frames as pictures of the window's size, made once and again when it changes

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::panzer::{self, Platz, Stand, ZOOM};
use game2_core::spiel::Spiel;
use gfx::{Surface, FMT_PARGB};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::{text, text_w};
use crate::texte::{fuell, t};

type Rahmenbild = Option<(i32, i32, Rc<Surface>)>;

#[derive(Default)]
pub struct Optik {
    rund: Rahmenbild,
    schlitz: Rahmenbild,
    ver: u32,
}

/// the sight's radius as a share of the window's height
const RADIUS: f64 = 0.44;
/// one mil (a 6400th of a turn)
const STRICH: f64 = core::f64::consts::TAU / 6400.0;

fn stufe(a: f64, b: f64, x: f64) -> f64 {
    let u = clamp((x - a) / (b - a), 0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// 1 at `m`, 0 beyond `breit` from it
fn buckel(x: f64, m: f64, breit: f64) -> f64 {
    1.0 - stufe(0.0, breit, (x - m).abs())
}

/// a picture of w x h from a colour (0 .. 1) and an opacity per pixel
fn malen(w: i32, h: i32, f: impl Fn(f64, f64) -> ([f64; 3], f64)) -> Rc<Surface> {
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

/// the visor: a wide slit in thick steel
fn schlitz(w: i32, h: i32) -> Rc<Surface> {
    let (fw, fh) = (w as f64, h as f64);
    let (cx, cy, hx, hy, rad) = (0.5 * fw, 0.47 * fh, 0.455 * fw, 0.285 * fh, 0.075 * fh);
    malen(w, h, |x, y| {
        let (px, py) = (x - cx, y - cy);
        let (qx, qy) = (px.abs() - hx + rad, py.abs() - hy + rad);
        let (mx, my) = (qx.max(0.0), qy.max(0.0));
        let d = (sqrt(mx * mx + my * my) + qx.max(qy).min(0.0) - rad) / fh;
        if d < -0.07 {
            return ([0.0; 3], 0.0);
        }
        let innen = stufe(-0.07, 0.0, d);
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
    fn rahmen(&mut self, ui: &mut Ui, w: i32, h: i32, platz: Platz) {
        let (fach, bau): (&mut Rahmenbild, fn(i32, i32) -> Rc<Surface>) = match platz {
            Platz::Richtschuetze => (&mut self.rund, rund),
            Platz::Fahrer => (&mut self.schlitz, schlitz),
            Platz::Kommandant => return,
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

struct Stift<'a> {
    ui: &'a mut Ui,
    /// a pixel of a window of 96 dpi
    e: f64,
}

impl Stift<'_> {
    /// a fine dark line with a faint light edge: seen on houses and in the shade
    fn strich(&mut self, a: [f64; 2], b: [f64; 2]) {
        for (breit, farbe) in [(3.2, 0x38F0_ECD8u32), (1.5, 0xF00C_0C0C)] {
            self.linie(a, b, breit, farbe);
        }
    }

    fn linie(&mut self, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
        self.ui.draw_color(farbe);
        self.ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(breit * self.e));
    }

    fn kreis(&mut self, m: [f64; 2], r: f64, dick: f64, farbe: u32) {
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

/// everything over the picture while the player is in the Tiger
pub fn zeichnen(ui: &mut Ui, optik: &mut Optik, w: i32, h: i32, s: &Spiel, st: &Stand, sicht: &game::View, fov: f64) {
    let (Some(p), Some(platz)) = (&s.panzer, s.platz()) else { return };
    optik.rahmen(ui, w, h, platz);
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
    match platz {
        Platz::Richtschuetze => {
            let r = RADIUS * h as f64;
            let mut z = Stift { ui, e };
            // ---- the graticule (its mils are true; at the lowest magnification it stays as large as one can read)
            let m = (k * STRICH).max(3.0 * e);
            z.dreieck([cx, cy], 4.0 * m, 4.0 * m);
            for i in 1..=3 {
                for v in [-1.0, 1.0] {
                    z.dreieck([cx + v * (4.0 * i as f64 + 1.0) * m, cy + 2.0 * m], 2.0 * m, 2.0 * m);
                }
            }
            // ---- the drop of the shell: dashes for the distances (from 2.5 times on, below they would lie on each other)
            if st.zoom > 0.5 * (ZOOM[0] + ZOOM[1]) {
                for (i, weit) in [400.0, 800.0, 1200.0, 1600.0, 2000.0].into_iter().enumerate() {
                    let y = cy + k * panzer::fall(weit);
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
            // ---- where the turret is going
            let [links, hoch] = p.wunsch(&s.sim);
            let (dx, dy) = (-links, -hoch);
            let weit = sqrt(dx * dx + dy * dy);
            let reicht = 0.86 * r;
            if weit * k > 7.0 * e {
                let a = 0xE0FF_B347;
                if weit * k < reicht {
                    let q = [cx + dx * k, cy + dy * k];
                    z.kreis(q, 5.0 * e, 3.4, 0x7000_0000);
                    z.kreis(q, 5.0 * e, 1.8, a);
                } else {
                    // (beyond the edge: an arrow there)
                    let (ux, uy) = (dx / weit, dy / weit);
                    let q = [cx + ux * reicht, cy + uy * reicht];
                    for (breit, farbe) in [(4.6, 0x8000_0000u32), (2.4, a)] {
                        for v in [-1.0, 1.0] {
                            z.linie(q, [q[0] - ux * 10.0 * e - uy * v * 8.0 * e, q[1] - uy * 10.0 * e + ux * v * 8.0 * e], breit, farbe);
                        }
                    }
                }
            }
            // ---- the hull under the turret: the dial at the bottom of the sight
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
            if links.abs() > 0.02 {
                let (a, b) = sincos(-links);
                z.linie([zx + a * 0.78 * zr, zy - b * 0.78 * zr], [zx + a * 1.12 * zr, zy - b * 1.12 * zr], 2.4, 0xFFFF_B347);
            }
            let zoom = format!("{}×", ZOOM[p.stufe]).replace('.', if ui::i18n::language_code() == "de" { "," } else { "." });
            let px = ui.dp(15);
            text(ui, (cx + 0.70 * r) as i32, (cy + 0.70 * r) as i32, &zoom, px, true, 0xE0F0_ECE0);
            kompass(ui, w, h, e, sicht);
        }
        Platz::Fahrer => {
            let (ziel, drin) = p.bug_ziel(&s.sim);
            let (von, r) = panzer::bug_rohr(&st.lage, st.bug);
            let mut z = Stift { ui, e };
            // (where the eye looks: a dot; where the machine gun points: a ring with four ticks, grey while the ball is at its stop)
            z.kreis([cx, cy], 1.6 * e, 0.0, 0xC0F0_F0F0);
            if let Some(q) = punkt(von + r * (ziel - von).length()) {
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
    }
    tafel(ui, w, h, s, platz);
}

/// the compass at the bottom: the direction of the view (0 north, -Z in the town)
fn kompass(ui: &mut Ui, w: i32, h: i32, e: f64, sicht: &game::View) {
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
fn zeile(ui: &mut Ui, r: [i32; 4], name: &str, wert: &str, hell: bool) {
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

/// the crew, the weapons, the speed, the keys of the seat
fn tafel(ui: &mut Ui, w: i32, h: i32, s: &Spiel, platz: Platz) {
    let Some(p) = &s.panzer else { return };
    let rand = ui.dp(16);
    let (b, hoch) = (ui.dp(250), ui.dp(28));
    let x = w - rand - b;
    let mut y = h - rand - 3 * (hoch + ui.dp(3));
    for (i, (q, name)) in Platz::ALLE.into_iter().zip(["Fahrer", "Richtschütze", "Kommandant"]).enumerate() {
        zeile(ui, [x, y + i as i32 * (hoch + ui.dp(3)), b, hoch], &format!("F{}  {}", i + 1, t(name)), "", q == platz);
    }
    // the weapons of the seat
    let mut waffen: Vec<(String, String, f64)> = Vec::new();
    let sek = |x: f64| format!("{}", (x + 0.99) as i64);
    if platz == Platz::Richtschuetze {
        let g = p.geladen();
        let stand = if p.granaten == 0 { t("leer") } else if g >= 1.0 { t("bereit") } else { fuell(&t("lädt, {} s"), &[sek((1.0 - g) * panzer::LADEZEIT)]) };
        waffen.push((format!("{}  ·  {stand}", t("8,8-cm-Kanone")), format!("{}", p.granaten), g));
    }
    if platz != Platz::Kommandant {
        let (m, name) = if platz == Platz::Fahrer { (&p.mg[1], "Bug-MG") } else { (&p.mg[0], "Turm-MG") };
        let stand = if m.laedt > 0.0 { fuell(&t("neuer Gurt, {} s"), &[sek(m.laedt)]) } else if m.gurt == 0 { t("leer") } else { t("bereit") };
        waffen.push((format!("{}  ·  {stand}", t(name)), format!("{} / {}", m.gurt, m.vorrat), if m.laedt > 0.0 { 1.0 - m.laedt / panzer::GURTZEIT } else { 1.0 }));
    }
    y -= ui.dp(12);
    for (name, wert, g) in waffen.iter().rev() {
        y -= hoch + ui.dp(5);
        zeile(ui, [x, y, b, hoch], name, wert, false);
        // (how far the loading is)
        ui.draw_color(if *g >= 1.0 { 0xFF8F_A860 } else { 0xFFE0_7A3C });
        ui.draw_rect(x, y + hoch, (b as f64 * g) as i32, ui.dp(2));
    }
    // the speed, what the keys do
    let kmh = (p.tempo(&s.sim).abs() * 3.6 + 0.5) as i64;
    let tasten = match platz {
        Platz::Fahrer => "Maus: umsehen und zielen  ·  rechte Maustaste: Bug-MG  ·  E: aussteigen",
        Platz::Richtschuetze => "linke Maustaste: Kanone  ·  rechte Maustaste: Turm-MG  ·  Mausrad: Zoom",
        Platz::Kommandant => "Maus: umsehen  ·  Mausrad: Abstand  ·  W A S D: fahren  ·  E: aussteigen",
    };
    let zeilen = [fuell(&t("{} km/h"), &[format!("{kmh}")]), t(tasten)];
    let breit = ui.dp(if platz == Platz::Richtschuetze { 260 } else { 560 }).min(w - 3 * rand - b);
    let hb = ui.dp(if platz == Platz::Richtschuetze { 84 } else { 52 });
    ui.draw_color(0x9014_161C);
    ui.draw_rrect(rand, h - rand - hb, breit, hb, ui.dp(6));
    ui.next_rect_px(rand + ui.dp(10), h - rand - hb + ui.dp(6), breit - ui.dp(20), ui.dp(20));
    ui.text(TS_BODY_STRONG, &zeilen[0]);
    ui.next_rect_px(rand + ui.dp(10), h - rand - hb + ui.dp(27), breit - ui.dp(20), hb - ui.dp(30));
    ui.text(TS_CAPTION | TX_WRAP, &zeilen[1]);
}
