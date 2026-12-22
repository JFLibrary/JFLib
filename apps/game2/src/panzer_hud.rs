// panzer_hud -- (Munster) what a tank's crew sees in the middle of the picture (ecken.rs draws the corners around it)
//
//   the gunner    the round sight in its dark tube, the graticule (the middle triangle's tip is where the shell goes, the small ones 4 mils
//                 apart, the dashes below for 4, 8, 12, 16 and 20 hundred metres; where the tank reckons that itself a cross with its mils
//                 and the distance beside it)
//   the driver    the visor's slit, where the bow machine gun points; or that gun's own small telescope; a periscope where there is no visor
//   the howitzer  its map: a cross where the shell goes, the circle of its blast, how far, how long it flies, whether the gun is laid
//   laden         what the driver reads at a ramp, with a load, with the forklift
//
//   Optik         the frames as pictures of the window's size, made once and again when it changes

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::beschuss::strahl;
use game2_core::ladung::Gabelstand;
use game2_core::panzer::{self, Panzer, Platz, Stand};
use game2_core::spiel::Spiel;
use gfx::{Surface, FMT_PARGB};
use physics::math::{clamp, sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::hud::{Blick, Griff, Hud, Schrift, BLAU, GELB, GRUEN, HELL, LEISE, OL, ROT, UR};
use crate::texte::{fuell, t};

type Rahmenbild = Option<(i32, i32, Rc<Surface>)>;

#[derive(Default)]
pub struct Optik {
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
    pub fn rahmen(&mut self, ui: &mut Ui, w: i32, h: i32, p: &Panzer, platz: Platz) {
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

impl Hud<'_> {
    /// a fine dark line with a faint light edge: seen on houses and in the shade
    fn feder(&mut self, a: [f64; 2], b: [f64; 2]) {
        for (breit, farbe) in [(3.2, 0x38F0_ECD8u32), (1.6, 0xF00C_0C0C)] {
            self.linie(a, b, breit, farbe);
        }
    }

    /// an open triangle, its tip at `s`, `b` wide and `h` high below it
    fn dreieck(&mut self, s: [f64; 2], b: f64, h: f64) {
        let (l, r) = ([s[0] - 0.5 * b, s[1] + h], [s[0] + 0.5 * b, s[1] + h]);
        self.feder(s, l);
        self.feder(l, r);
        self.feder(r, s);
    }
}

/// what the crew of a vehicle on the ground sees in the middle
pub fn mitte(h: &mut Hud, s: &Spiel, p: &Panzer, st: &Stand, platz: Platz, b: &Blick) {
    let [cx, cy] = b.mitte();
    if let Some(o) = p.feuerleit.filter(|_| platz == Platz::Richtschuetze) {
        feuerleitkarte(h, s, p, o, b);
        return;
    }
    match platz {
        Platz::Richtschuetze => {
            let r = RADIUS * b.h;
            let zoom = format!("{}×", crate::hud::komma(p.bau.w.zoom[p.stufe], 1).trim_end_matches(",0").trim_end_matches(".0"));
            if p.bau.w.rechner {
                rechner(h, s, p, b, &zoom);
            } else {
                strichbild(h, p, st, b);
                h.text(cx + 0.66 * r, cy + 0.66 * r, &zoom, Schrift::neu(20.0, HELL).fett().rechts().rand());
            }
            // (a cracked lens)
            if !p.optik_ganz() {
                let mut a = 0.4;
                for i in 0..9 {
                    let (sn, cs) = sincos(a);
                    let l = r * (0.55 + 0.11 * (i % 4) as f64);
                    let mitte = [cx + 0.16 * r, cy - 0.12 * r];
                    let knick = [mitte[0] + cs * 0.4 * l + sn * 8.0, mitte[1] + sn * 0.4 * l - cs * 8.0];
                    h.linie(mitte, knick, 1.6, 0xB0F0_F4F8);
                    h.linie(knick, [mitte[0] + cs * l, mitte[1] + sn * l], 1.1, 0x90F0_F4F8);
                    a += 0.55 + 0.13 * (i % 3) as f64;
                }
            }
            // ---- what a guided missile has before it
            let ziele = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
            crate::flug_hud::ziel_kasten(h, p, &ziele, b);
        }
        Platz::Fahrer if p.kzf => {
            // (its telescope: a triangle whose tip is where it fires, a line to each side)
            h.dreieck([cx, cy], 15.0, 15.0);
            for v in [-1.0, 1.0] {
                h.feder([cx + v * 26.0, cy + 15.0], [cx + v * 78.0, cy + 15.0]);
            }
        }
        Platz::Fahrer => {
            // (where the bow machine gun points: a ring with four ticks, grey while the ball is at its stop)
            let ziele = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
            let (ziel, drin) = p.bug_ziel(&s.sim, &ziele);
            let (von, r) = panzer::bug_rohr(&p.bau, &st.lage, st.bug);
            if p.bau.bug_mg.is_none() {
                return;
            }
            h.punkt([cx, cy], 1.8, HELL);
            if let Some(q) = b.punkt(von + r * (ziel - von).length()) {
                let farbe = if drin { GELB } else { LEISE };
                h.ring(q, 11.0, 2.0, farbe);
                h.striche(&[(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].map(|(x, y): (f64, f64)| ([q[0] + x * 14.0, q[1] + y * 14.0], [q[0] + x * 20.0, q[1] + y * 20.0])), 2.0, farbe);
            }
        }
        // (from outside nothing is aimed at in a tank: the middle stays free)
        Platz::Kommandant | Platz::Beobachter => {}
    }
}

/// the sight of a tank that reckons by itself: a dot where the shell goes, beside and under it its mils, the distance and the magnification
fn rechner(h: &mut Hud, s: &Spiel, p: &Panzer, b: &Blick, zoom: &str) {
    let [cx, cy] = b.mitte();
    let strich = b.k * STRICH;
    // (as many mils from line to line as keep them apart)
    let je = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0].into_iter().find(|n| n * strich >= 34.0).unwrap_or(100.0) * strich;
    let mut v = Vec::new();
    for q in [-1.0, 1.0] {
        v.push(([cx + q * 12.0, cy], [cx + q * 4.4 * je, cy]));
        for i in 1..=4 {
            let (x, l) = (cx + q * f64::from(i) * je, if i % 2 == 0 { 9.0 } else { 5.0 });
            v.push(([x, cy - l], [x, cy + l]));
        }
    }
    v.push(([cx, cy + 12.0], [cx, cy + 3.4 * je]));
    for i in 1..=3 {
        let (y, l) = (cy + f64::from(i) * je, if i % 2 == 0 { 9.0 } else { 5.0 });
        v.push(([cx - l, y], [cx + l, y]));
    }
    h.striche(&v, 2.0, HELL);
    h.punkt([cx, cy], 2.6, GELB);
    let ziele = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
    let zahl = strahl(&s.sim, &ziele, Some(p.nr), b.sicht.eye, b.sicht.forward, panzer::WEIT).map_or(String::from("– – –"), |x| format!("{} m", (x.t / 5.0 + 0.5) as i64 * 5));
    let x = cx + 1.0 * je.max(40.0) + 14.0;
    h.text(x, cy + 0.9 * je.max(40.0) + 12.0, &zahl, Schrift::neu(28.0, HELL).fett().rand());
    h.text(x, cy + 0.9 * je.max(40.0) + 34.0, zoom, Schrift::neu(17.0, HELL).rand());
}

/// the graticule in the glass (its mils are true; at the lowest magnification it stays as large as one can read)
fn strichbild(h: &mut Hud, p: &Panzer, st: &Stand, b: &Blick) {
    let [cx, cy] = b.mitte();
    let m = (b.k * STRICH).max(3.0);
    h.dreieck([cx, cy], 4.0 * m, 4.0 * m);
    for i in 1..=3 {
        for v in [-1.0, 1.0] {
            h.dreieck([cx + v * (4.0 * i as f64 + 1.0) * m, cy + 2.0 * m], 2.0 * m, 2.0 * m);
        }
    }
    // ---- the drop of the shell: dashes for the distances (from 2.5 times on, below they would lie on each other)
    let stufen = p.bau.w.zoom;
    if st.zoom > 0.5 * (stufen[0] + stufen[1]) {
        for (i, weit) in [400.0, 800.0, 1200.0, 1600.0, 2000.0].into_iter().enumerate() {
            let y = cy + b.k * panzer::fall(p.waffe().v0, weit);
            let lang = if i % 2 == 1 { 5.0 } else { 3.0 };
            for v in [-1.0, 1.0] {
                h.feder([cx + v * 16.0 * m, y], [cx + v * (16.0 + lang) * m, y]);
            }
            if i % 2 == 1 {
                h.text(cx - 22.5 * m, y + 5.0, &format!("{}", weit as i64 / 100), Schrift::neu(15.0, HELL).fett().rechts().rand());
            }
        }
    }
}

/// the howitzer's map: a cross where the shell goes, the circle of its blast, whom the others report, the shells on their way
fn feuerleitkarte(h: &mut Hud, s: &Spiel, p: &Panzer, ziel: Vec3, b: &Blick) {
    let [cx, cy] = b.mitte();
    let l = p.lage(&s.sim);
    let (soll, _, zeit) = p.bogen(&l, ziel);
    let gerichtet = game::camera::wrap_angle(soll[0] - p.turm).abs() < 0.006 && (soll[1] - p.rohr).abs() < 0.006;
    let farbe = if gerichtet { GRUEN } else { GELB };
    crate::geschuetz_hud::schwenkbereich(h, p, &l, ziel.y, b);
    let je = b.punkt(ziel + Vec3::new(p.waffe().spreng, 0.0, 0.0)).map_or(30.0, |q| (q[0] - cx).abs());
    if let Some(g) = &s.gefecht {
        // whom one knows about: one's own a square, the others a diamond, oneself an arrow
        for q in &g.panzer {
            let l = q.lage(&s.sim);
            let Some(o) = b.punkt(l.pos).filter(|o| b.drin(o)) else { continue };
            if q.nr == p.nr {
                let v = l.rot.rotate(panzer::VORN);
                h.pfeil(o, 12.0, physics::math::atan2(v.x, -v.z), GELB);
            } else if q.seite == p.seite {
                h.quadrat(o, 6.0, if q.zerstoert() { 0xFF7A_7A74 } else { BLAU });
            } else {
                h.raute(o, 10.0, if q.zerstoert() { 0xFF7A_7A74 } else { ROT });
            }
        }
        crate::pegasus_hud::ziele(h, s, ziel.y, b);
        for x in g.geschosse.iter().filter(|x| x.von == p.nr) {
            if let Some(o) = b.punkt(Vec3::new(x.ort.x, ziel.y, x.ort.z)) {
                h.punkt(o, 5.0, GELB);
            }
        }
    }
    h.kreuz([cx, cy], 8.0, 40.0);
    h.ring([cx, cy], je, 2.4, farbe);
    // ---- how far, how long it flies, whether it is laid
    let weit = game2_core::gefecht::weite(ziel, l.pos);
    let dreht = p.zug.as_ref().is_some_and(|z| z.hebt);
    let was = t(if dreht { "Die Mannschaft dreht das Geschütz …" } else if gerichtet { "gerichtet" } else { "richtet ..." });
    let (a, c) = (format!("{} m", (weit / 10.0 + 0.5) as i64 * 10), format!("{} s", (zeit + 0.5) as i64));
    let gross = Schrift::neu(25.0, HELL).fett();
    let klein = Schrift::neu(15.0, LEISE);
    let (na, nc) = (t("Entfernung"), t("Flugzeit"));
    let wf = Schrift::neu(17.0, farbe).fett();
    let ba = h.breit(&a, gross).max(h.breit(&na, klein));
    let bc = h.breit(&c, gross).max(h.breit(&nc, klein));
    let bw = h.breit(&was, wf);
    let (rand, luft) = (22.0, 26.0);
    let ganz = 2.0 * rand + ba + bc + bw + 2.0 * luft;
    let (x, y) = (cx - 0.5 * ganz, (cy + je + 26.0).clamp(cy + 78.0, b.h - 330.0));
    h.platte(x, y, ganz, 66.0, OL | UR, 0.8);
    for (x, zahl, name) in [(x + rand, &a, &na), (x + rand + ba + luft, &c, &nc)] {
        h.stumm(x, y + 33.0, zahl, gross);
        h.stumm(x, y + 54.0, name, klein);
    }
    let feld = [h.px(x), h.px(y), h.px(ba + bc + rand + luft), h.px(66.0)];
    h.sage(feld, &fuell(&t("{} m  ·  Flugzeit {} s"), &[format!("{}", (weit / 10.0 + 0.5) as i64 * 10), format!("{}", (zeit + 0.5) as i64)]));
    if gerichtet {
        h.haken(x + ganz - rand - 0.5 * bw - 13.0, y + 12.0, farbe);
    }
    h.text(x + ganz - rand - bw, y + if gerichtet { 54.0 } else { 40.0 }, &was, wf);
}

/// a joint's name as one reads it (the models' names have no umlauts and small letters)
pub fn gelenkname(n: &str) -> String {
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

/// At the tail, in a vehicle on the ramp, or in the pilot's seat.
pub fn laden(s: &Spiel) -> Option<Vec<Griff>> {
    let g = s.gefecht.as_ref()?;
    if s.modus == game2_core::spiel::Modus::ZuFuss {
        let k = g.am_heck(&s.sim, s.figur.position)?;
        return (!g.panzer[k].offen).then(|| alloc::vec![Griff::neu("T", "LS_drücken", "Laderampe öffnen")]);
    }
    let p = g.mein()?;
    if let Some(stand) = g.gabelstand(&s.sim) {
        return Some(gabel(p, stand));
    }
    if let Some(i) = g.ladewechsel(&s.sim) {
        return Some(alloc::vec![if p.jet().is_some() {
            Griff::mit("V", "Y", fuell(&t("{} zum Ausladen übernehmen"), &[t(g.panzer[i].bau.art.name())]))
        } else {
            Griff::neu("V", "Y", "Fahrzeug sichern und ins Cockpit wechseln")
        }]);
    }
    // (before an open ramp it cannot go up: why not)
    if let Some((k, grund)) = g.zu_gross(&s.sim) {
        use game2_core::fracht::Grund;
        let name = t(g.panzer[k].bau.art.name());
        let (tonnen, meter) = (|v: f64| crate::hud::komma(v / 1000.0, 1), |v: f64| crate::hud::komma(v, 2));
        return Some(alloc::vec![Griff::wort(match grund {
            Grund::Schwer(hat, darf) => fuell(&t("Zu schwer für die {}: {} t, höchstens {} t."), &[name, tonnen(hat), tonnen(darf)]),
            Grund::Voll(hat, frei) => fuell(&t("Kein Platz mehr in der {}: noch {} t frei, dieses Fahrzeug wiegt {} t."), &[name, tonnen(frei), tonnen(hat)]),
            Grund::Breit(hat, darf) => fuell(&t("Zu breit für die {}: {} m, höchstens {} m."), &[name, meter(hat), meter(darf)]),
            Grund::Hoch(hat, darf) => fuell(&t("Zu hoch für die {}: {} m, höchstens {} m."), &[name, meter(hat), meter(darf)]),
            Grund::Lang(hat, darf) => fuell(&t("Zu lang für die {}: {} m, höchstens {} m."), &[name, meter(hat), meter(darf)]),
        })]);
    }
    if g.im_laderaum(&s.sim) {
        return Some(alloc::vec![Griff::neu("", "", "Gerade auf den Ladeboden fahren und anhalten.")]);
    }
    if p.zuladung > 0.0 && p.jet().is_some_and(|j| j.boden) {
        return Some(alloc::vec![Griff::wort(fuell(&t("Gesichert: {} kg"), &[format!("{:.0}", p.zuladung)])), Griff::neu("T", "LS_drücken", "Rampe")]);
    }
    let k = g.mein;
    if let Some(satz) = g.ladung_belegt(&s.sim, k) {
        return Some(alloc::vec![Griff::wort(t(satz))]);
    }
    let drin = g.ladung_im_raum(&s.sim, k);
    if drin > 0.0 {
        return Some(alloc::vec![Griff::wort(fuell(&t("Im Laderaum: {} kg"), &[format!("{drin:.0}")])), Griff::neu("T", "LS_drücken", "schließen und sichern")]);
    }
    p.ladebereit(&s.sim).then(|| alloc::vec![Griff::wort(t("Rampe offen")), Griff::neu("Bild_ab", "", "nächstes Fahrzeug")])
}

/// The forklift's driver: what is ahead and how the forks have to go, whether they are far enough in, what is on them.
fn gabel(p: &Panzer, stand: Gabelstand) -> Vec<Griff> {
    let cm = |v: f64| format!("{}", (v.abs() * 100.0 + 0.5) as i64);
    let wort = |s: &str, w: &[String]| Griff::wort(fuell(&t(s), w));
    match stand {
        Gabelstand::Traegt(kg) => {
            let mut v = alloc::vec![wort("Auf der Gabel: {} kg", &[format!("{kg:.0}")])];
            if p.arbeitet {
                v.extend([Griff::neu("1 S", "", "absetzen"), Griff::neu("B", "", "fahren")]);
            } else {
                v.push(Griff::neu("B", "", "absetzen"));
            }
            v
        }
        Gabelstand::ZuSchwer(kg) => alloc::vec![wort("Zu schwer für die Gabel: {} kg", &[format!("{kg:.0}")])],
        Gabelstand::Drin { fehlt, .. } if fehlt > 0.01 => alloc::vec![wort("Noch {} cm einfahren", &[cm(fehlt)])],
        Gabelstand::Drin { .. } => alloc::vec![Griff::neu(if p.arbeitet { "1 W" } else { "B" }, "", "anheben")],
        Gabelstand::Vor { sorte, weit, hoch, seite, gerade } => {
            let so = &game2_core::ladung::SORTEN[sorte];
            let mut v = alloc::vec![Griff::wort(format!("{}, {:.0} kg", t(so.name), so.masse))];
            if !gerade {
                v.push(wort("gerade davor fahren", &[]));
                return v;
            }
            if hoch.abs() > 0.012 {
                v.push(wort(if hoch > 0.0 { "Gabel {} cm höher" } else { "Gabel {} cm tiefer" }, &[cm(hoch)]));
            }
            if seite.abs() > 0.012 {
                v.push(wort(if seite > 0.0 { "{} cm nach links" } else { "{} cm nach rechts" }, &[cm(seite)]));
            }
            if weit > 0.0 {
                v.push(wort("noch {} m", &[crate::hud::komma(weit, 1)]));
            }
            v
        }
    }
}
