// fernglas_hud -- (Munster, military wave 3) what one sees through the field glasses (game2_core's fernglas.rs): two soft circles that run into one
// another, a fine graticule in thousandths, small and red below the middle how far it is to what lies under the cross and the magnification, and
// the names of the vehicles made out
//
//   zeichnen   over the world's picture, under everything else of the display; the short dark moment while they come to the eyes
//   Bild       the two circles' picture, made once and again when the window's size changes

use alloc::format;
use alloc::rc::Rc;

use game::View;
use game2_core::fernglas::{rund, AM_AUGE, STUFEN};
use game2_core::spiel::Spiel;
use gfx::Surface;
use physics::math::{clamp, sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::text;
use crate::bild_fernglas::Stand;
use crate::panzer_hud::{malen, stufe};
use crate::texte::t;

#[derive(Default)]
pub struct Bild {
    bild: Option<(i32, i32, Rc<Surface>)>,
    ver: u32,
}

/// a circle's radius and how far its middle is beside the window's, as shares of the window's height
const KREIS: f64 = 0.485;
const NEBEN: f64 = 0.27;

/// two circles, clear inside, soft at the rim, black round them; where they meet the notch is rounded off
fn doppelkreis(w: i32, h: i32) -> Rc<Surface> {
    let (cx, cy, r) = (0.5 * w as f64, 0.5 * h as f64, KREIS * h as f64);
    // (a narrow window: the circles nearer together, so that both are in it)
    let neben = (NEBEN * h as f64).min((0.5 * w as f64 - 0.98 * r).max(0.0));
    malen(w, h, |x, y| {
        let d = |m: f64| sqrt((x - m) * (x - m) + (y - cy) * (y - cy)) / r;
        let (a, b) = (d(cx - neben), d(cx + neben));
        // (the smaller of the two, eased where they are alike)
        let k = 0.10;
        let e = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
        let d = b + (a - b) * e - k * e * (1.0 - e);
        let rand = stufe(0.80, 1.0, d);
        let a = (0.42 * rand * rand).max(stufe(0.955, 1.005, d));
        ([0.0; 3], a)
    })
}

/// what the keys do while they are in his hands (None: they are not)
pub fn hilfe(s: &Spiel) -> Option<alloc::string::String> {
    let zu_fuss = s.modus == game2_core::spiel::Modus::ZuFuss;
    s.glas.gewollt.then(|| t(if zu_fuss { "Fernglas: Mausrad: 8- oder 15-fach  ·  F3: von außen, F1: hindurch  ·  kniend, liegend: ruhiger  ·  N: weg" } else { "Fernglas: Mausrad: 8- oder 15-fach  ·  W A S D: fahren  ·  N: weg" }))
}

/// how wide a bold line really is (app.rs `text_w` estimates it)
fn breite(ui: &mut Ui, s: &str, px: i32) -> i32 {
    ui.text.set_font(FONT_BOLD, px << 8);
    ui.text.width(s)
}

/// where a place is on the screen (px; None: behind)
fn punkt(v: &View, px: f64, w: i32, h: i32, p: Vec3) -> Option<[f64; 2]> {
    let d = p - v.eye;
    let z = d.dot(v.forward);
    (z > 1.0).then(|| [0.5 * w as f64 + px * d.dot(v.right()) / z, 0.5 * h as f64 - px * d.dot(v.up) / z])
}

/// `v`, `fov`: the picture's view and its height's field
#[allow(clippy::too_many_arguments)]
pub fn zeichnen(ui: &mut Ui, o: &mut Bild, w: i32, h: i32, s: &Spiel, st: &Stand, v: &View, fov: f64) {
    if !st.da || st.aussen {
        return;
    }
    // ---- the glasses before the eyes: dark for a moment, the picture comes out of it
    let vor = if st.auf < AM_AUGE { stufe(AM_AUGE - 0.22, AM_AUGE, st.auf) } else { 1.0 - stufe(AM_AUGE, AM_AUGE + 0.14, st.auf) };
    if vor > 0.0 {
        ui.draw_color(((235.0 * vor) as u32) << 24);
        ui.draw_rect(0, 0, w, h);
    }
    if !st.am_auge() {
        return;
    }
    if !o.bild.as_ref().is_some_and(|b| (b.0, b.1) == (w, h)) {
        o.ver += 1;
        o.bild = Some((w, h, doppelkreis(w, h)));
    }
    if let Some(b) = &o.bild {
        ui.draw_image(&b.2, o.ver, 0, 0, w, h);
    }
    let (cx, cy) = (w / 2, h / 2);
    let px = {
        let (sn, cs) = sincos(0.5 * fov);
        0.5 * h as f64 * cs / sn
    };
    // ---- the graticule: a fine cross open in the middle, a mark every ten thousandths (at the larger magnification every five), the fifth
    // longer; each line dark with a light edge, so it is seen before a wood and before the sky
    let strich = |ui: &mut Ui, x: i32, y: i32, b: i32, l: i32| {
        ui.draw_color(0x30F4_F4EA);
        ui.draw_rect(x + 1, y + 1, b, l);
        ui.draw_color(0xA010_120E);
        ui.draw_rect(x, y, b, l);
    };
    let fein = ui.dp(1).max(1);
    let je = if st.stufe == 0 { 10.0 } else { 5.0 };
    let mil = px * 0.001 * je;
    let offen = (0.35 * mil).max(4.0) as i32;
    let weit = (4.0 * mil) as i32;
    strich(ui, cx - weit, cy, weit - offen, fein);
    strich(ui, cx + offen, cy, weit - offen, fein);
    strich(ui, cx, cy + offen, fein, (2.0 * mil) as i32 - offen);
    strich(ui, cx, cy - (2.0 * mil) as i32, fein, (2.0 * mil) as i32 - offen);
    for k in 1..=4 {
        let x = (k as f64 * mil) as i32;
        let l = ui.dp(if k % 2 == 0 { 9 } else { 5 });
        for m in [-x, x] {
            strich(ui, cx + m, cy - l, fein, l);
        }
        if k <= 2 {
            for m in [-x, x] {
                strich(ui, cx - l / 2, cy + m, l, fein);
            }
        }
    }
    // ---- the distance and the magnification, as the glasses show them in their picture
    let weite = s.glas.weite.map_or(alloc::string::String::from("– – –"), |x| format!("{} m", rund(x)));
    let zeile = format!("{weite}   ·   {}×", STUFEN[st.stufe] as i64);
    let gross = (0.020 * h as f64).max(13.0) as i32;
    // (above the message's and the keys' lines; `y`: the text's base line)
    let y = cy + (0.285 * h as f64) as i32;
    let b = breite(ui, &zeile, gross);
    ui.draw_color(0x5808_0A08);
    ui.draw_rrect(cx - b / 2 - gross, y - gross * 5 / 4, b + 2 * gross, gross * 9 / 5, gross / 2);
    text(ui, cx - b / 2, y, &zeile, gross, true, 0xFFFF_7A5C);
    // ---- the vehicles made out: an angle over each, its name
    if let Some(g) = &s.gefecht {
        for p in s.glas.erkannt().filter_map(|i| g.panzer.get(i)) {
            let l = p.lage(&s.sim);
            let turm = p.als_ziel(&s.sim).turm_mitte();
            let oben = Vec3::new(turm.x, turm.y.max(l.pos.y + 2.0 * p.bau.halb.y) + 1.3, turm.z);
            let Some(q) = punkt(v, px, w, h, oben) else { continue };
            let (x, y, r) = (q[0] as i32, q[1] as i32 - ui.dp(8), ui.dp(5));
            for k in 0..r {
                ui.draw_color(0xD0F2_C14A);
                ui.draw_rect(x - (r - k), y + k - r, 2 * (r - k), 1);
            }
            let name = t(p.bau.art.name());
            let gross = (0.016 * h as f64).max(12.0) as i32;
            let b = breite(ui, &name, gross);
            text(ui, x - b / 2, y - r - gross / 2, &name, gross, true, 0xF0F6_E3B0);
        }
    }
}
