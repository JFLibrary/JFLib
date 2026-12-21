// handwaffe_hud -- (Munster, military wave 2) what the player on foot has before his eyes with his weapons, in the vehicles' style
// (panzer_hud.rs: dark plates, the chosen one light, green and orange bars)
//
//   leiste     the inventory bar at the bottom: 1 the main weapon, 2 the second, 3 the empty hands, each with its rounds (in the weapon /
//              carried) and its way to fire; the one in the hands light, its bar as far as it is drawn, orange while it is reloaded
//   absehen    from the hip a cross whose gap is the spread now; through a red dot sight the dot; through a magnifying sight its round
//              picture over the whole window with its reticle (the world behind it is seen through the sight's narrower view)
//   hilfe      the keys, over the bar
//
//   Absehen    the scope's picture, made once and again when the window's size changes

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::schuetze::{patrone, Fach, Schuetze};
use game2_core::spiel::Spiel;
use gfx::Surface;
use physics::math::{sincos, sqrt};
use ui::*;

use crate::bild_handwaffe::Stand;
use crate::panzer_hud::{malen, stufe};
use crate::texte::t;

#[derive(Default)]
pub struct Absehen {
    bild: Option<(i32, i32, Rc<Surface>)>,
    ver: u32,
}

/// the scope's clear circle as a share of the window's height
const KREIS: f64 = 0.45;

/// the round picture of a scope: clear in the middle, darker towards its rim, black around it
fn fernrohr(w: i32, h: i32) -> Rc<Surface> {
    let (cx, cy, r) = (0.5 * w as f64, 0.5 * h as f64, KREIS * h as f64);
    malen(w, h, |x, y| {
        let d = sqrt((x - cx) * (x - cx) + (y - cy) * (y - cy)) / r;
        if d < 0.78 {
            return ([0.0; 3], 0.0);
        }
        let a = (0.55 * stufe(0.78, 1.0, d) * stufe(0.78, 1.0, d)).max(stufe(0.985, 1.01, d));
        // (the tube's rim catches a little light)
        let rand = 0.03 * (1.0 - stufe(1.0, 1.08, d)) * stufe(0.99, 1.0, d);
        ([rand, rand * 0.98, rand * 0.9], a)
    })
}

/// a slot's line: the weapon's name, its rounds, its way to fire
fn fach_text(sch: &Schuetze, f: &Fach) -> (String, String, String) {
    let w = &sch.waffen[f.waffe];
    let art = match w.feuer.get(f.art).map(String::as_str) {
        Some("einzel") => t("Einzelfeuer"),
        Some("dauer") => t("Dauerfeuer"),
        _ => t("gesichert"),
    };
    (w.name.clone(), format!("{} / {}", f.geladen(), f.vorrat), art)
}

/// the bar, the sight's marks and the keys; -> how high the bar is from the window's bottom (the window's hints go above it)
pub fn zeichnen(ui: &mut Ui, o: &mut Absehen, w: i32, h: i32, s: &Spiel, st: &Stand, fov: f64) -> i32 {
    let Some(sch) = s.schuetze.as_ref() else { return 0 };
    let waffe = st.waffe.and_then(|k| sch.waffen.get(k));
    let visier = waffe.and_then(|x| x.visiere.get(st.visier));
    // ---- the sight
    let (cx, cy) = (w / 2, h / 2);
    match (waffe, visier) {
        (Some(_), Some(v)) if st.ich && st.zielen > crate::bild_handwaffe::OKULAR && v.vergroesserung > 1.0 => {
            if !o.bild.as_ref().is_some_and(|b| (b.0, b.1) == (w, h)) {
                o.ver += 1;
                o.bild = Some((w, h, fernrohr(w, h)));
            }
            if let Some(b) = &o.bild {
                ui.draw_image(&b.2, o.ver, 0, 0, w, h);
            }
            // (the reticle: a thin cross, thick posts from the rim, a point in the middle)
            let r = (KREIS * h as f64) as i32;
            let (fein, dick) = (ui.dp(1).max(1), ui.dp(5));
            ui.draw_color(0xF010_1010);
            ui.draw_rect(cx - r, cy, 2 * r, fein);
            ui.draw_rect(cx, cy - r, fein, 2 * r);
            let innen = r * 2 / 5;
            ui.draw_rect(cx - r, cy - dick / 2, r - innen, dick);
            ui.draw_rect(cx + innen, cy - dick / 2, r - innen, dick);
            ui.draw_rect(cx - dick / 2, cy + innen, dick, r - innen);
            // (marks a mil apart on the thin cross)
            let mil = ((0.5 * h as f64) * 0.001 / {
                let (sn, cs) = sincos(0.5 * fov);
                sn / cs
            }) as i32;
            if mil >= ui.dp(4) {
                for k in 1..=(innen / mil).min(10) {
                    let l = if k % 5 == 0 { ui.dp(6) } else { ui.dp(3) };
                    ui.draw_rect(cx + k * mil, cy - l, fein, 2 * l);
                    ui.draw_rect(cx - k * mil, cy - l, fein, 2 * l);
                    ui.draw_rect(cx - l, cy + k * mil, 2 * l, fein);
                }
            }
        }
        (Some(_), Some(v)) if st.ich && st.zielen > 0.85 && v.name == "Rotpunkt" => {
            // (a dot of 2 MOA with its glow)
            ui.draw_color(0x50FF_2A10);
            ui.draw_circle(cx * 256, cy * 256, ui.dp(6) * 256, 0);
            ui.draw_color(0xFFFF_5030);
            ui.draw_circle(cx * 256, cy * 256, ui.dp(3) * 192, 0);
        }
        (Some(_), _) if st.zielen < 0.5 && st.gezogen > 0.9 => {
            // (the gap: the cone the next shot goes in, on the screen)
            let (sn, cs) = sincos(0.5 * fov);
            let kegel = sch.streuung(s.ruhe(), s.tempo());
            let spalt = ((0.5 * h as f64) * kegel / (sn / cs)) as i32 + ui.dp(3);
            let (l, d) = (ui.dp(9), ui.dp(2).max(2));
            for (farbe, mehr) in [(0x90_000000u32, ui.dp(1)), (0xE0F0_F0E8, 0)] {
                ui.draw_color(farbe);
                ui.draw_rect(cx - spalt - l - mehr, cy - d / 2 - mehr, l + 2 * mehr, d + 2 * mehr);
                ui.draw_rect(cx + spalt - mehr, cy - d / 2 - mehr, l + 2 * mehr, d + 2 * mehr);
                ui.draw_rect(cx - d / 2 - mehr, cy + spalt - mehr, d + 2 * mehr, l + 2 * mehr);
                ui.draw_rect(cx - d / 2 - mehr, cy - spalt - l - mehr, d + 2 * mehr, l + 2 * mehr);
            }
        }
        _ => {}
    }
    // ---- the bar
    let rand = ui.dp(16);
    let spalt = ui.dp(6);
    let fb = ui.dp(210).min((w - 2 * rand - 2 * spalt) / 3);
    let fh = ui.dp(50);
    let ganz = 3 * fb + 2 * spalt;
    let x0 = (w - ganz) / 2;
    let y0 = h - rand - fh;
    ui.draw_color(0x9014_161C);
    ui.draw_rrect(x0 - ui.dp(6), y0 - ui.dp(6), ganz + ui.dp(12), fh + ui.dp(12), ui.dp(6));
    for k in 0..3u8 {
        let x = x0 + k as i32 * (fb + spalt);
        let fach = sch.faecher.get(k as usize).and_then(|f| f.as_ref());
        let hand = sch.hand == Some(k) || k == 2 && sch.hand.is_none();
        let gewollt = sch.soll == Some(k) || k == 2 && sch.soll.is_none();
        ui.draw_color(if gewollt { 0xB0C8_C4B8 } else { 0x9014_161C });
        ui.draw_rrect(x, y0, fb, fh, ui.dp(4));
        // (the key in its box)
        ui.draw_color(if gewollt { 0xFFFF_B347 } else { 0x60FF_B347 });
        ui.draw_rrect(x + ui.dp(6), y0 + ui.dp(6), ui.dp(20), ui.dp(20), ui.dp(3));
        ui.next_rect_px(x + ui.dp(6), y0 + ui.dp(6), ui.dp(20), ui.dp(20));
        ui.text(TS_BODY_STRONG | TX_CENTER, &format!("{}", k + 1));
        let (name, zahl, art) = match fach {
            Some(f) => fach_text(sch, f),
            None if k == 2 => (t("Hände"), String::new(), String::new()),
            None => (t("keine"), String::new(), String::new()),
        };
        let zb = if zahl.is_empty() { 0 } else { crate::app::text_w(&zahl, ui.dp(15)) + ui.dp(8) };
        ui.next_rect_px(x + ui.dp(32), y0 + ui.dp(5), fb - ui.dp(40) - zb, ui.dp(20));
        ui.text(if gewollt { TS_BODY_STRONG } else { TS_BODY }, &name);
        if !zahl.is_empty() {
            ui.next_rect_px(x + fb - ui.dp(8) - zb, y0 + ui.dp(5), zb, ui.dp(20));
            ui.text(TS_BODY_STRONG | TX_RIGHT, &zahl);
        }
        let leer = fach.is_some_and(|f| f.geladen() == 0) && patrone(&sch.waffen[fach.map_or(0, |f| f.waffe)]).is_some();
        let zeile = if hand && sch.laden.is_some() { t("lädt nach …") } else if leer { t("leer") } else { art };
        ui.next_rect_px(x + ui.dp(32), y0 + ui.dp(27), fb - ui.dp(40), ui.dp(18));
        ui.text(TS_CAPTION, &zeile);
        // (how far it is drawn, how far the reload)
        if hand && fach.is_some() {
            let (anteil, farbe) = match st.laden {
                Some(p) => (p, 0xFFE0_7A3C),
                None => (st.gezogen, 0xFF8F_A860),
            };
            ui.draw_color(farbe);
            ui.draw_rect(x, y0 + fh, (fb as f64 * anteil.clamp(0.0, 1.0)) as i32, ui.dp(2));
        }
    }
    // ---- the keys
    let mut hilfe: Vec<String> = Vec::new();
    match waffe {
        Some(x) if patrone(x).is_none() => hilfe.push(t("Granatwerfer, Panzerfaust und Stinger feuern mit der nächsten Welle.")),
        Some(_) => hilfe.push(t("Linke Maustaste: Feuer  ·  rechte: zielen  ·  R: nachladen  ·  B: Feuerart")),
        None => hilfe.push(t("Bild ab: gleich in ein Fahrzeug, noch einmal: in das nächste.  Oder zu Fuß hingehen und mit E einsteigen.")),
    }
    let sichten = waffe.map_or(0, |x| x.visiere.len());
    hilfe.push(if st.zielen > 0.5 && sichten > 1 { t("Mausrad: anderes Visier  ·  M: Karte") } else { t("1 2 3, Mausrad: Waffe  ·  F1 F3: Sicht  ·  M: Karte") });
    // (one line; two where the window is narrow)
    let zeile = hilfe.join("  ·  ");
    let zeilen = if crate::app::text_w(&zeile, ui.dp(15)) + ui.dp(40) > w { hilfe } else { alloc::vec![zeile] };
    let oben = y0 - ui.dp(12) - ui.dp(14) - ui.dp(22) * zeilen.len() as i32;
    crate::app::App2::block(ui, w / 2, oben, 1, &zeilen, false);
    h - oben
}
