// handwaffe_hud -- (Munster, military wave 2) what the player on foot has before his eyes with his weapons, in the vehicles' style
// (panzer_hud.rs: dark plates, the chosen one light, green and orange bars)
//
//   leiste     the inventory bar at the bottom: 1 the main weapon, 2 the second, 3 the empty hands, each with its rounds (in the weapon /
//              carried) and its way to fire; the one in the hands light, its bar as far as it is drawn, orange while it is reloaded
//   absehen    from the hip a cross whose gap is the spread now; through a red dot sight the dot; through a magnifying sight its round
//              picture over the whole window with its reticle (the world behind it is seen through the sight's narrower view)
//   granaten   beside the bar the hand grenades he has left (wurf.rs), each with its key
//   hilfe      the keys, over the bar
//   (military wave 2, the launchers) the Panzerfaust's range marks in its reticle, the leaf sight's setting at the HK69A1, the Stinger's
//              seeker: its cone, a mark on what it holds, a bar until it is locked; what the player's shot did (panzer_hud's hit report)
//
//   Absehen    the scope's picture, made once and again when the window's size changes

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game::View;
use game2_core::schuetze::{patrone, Fach, Schuetze};
use game2_core::spiel::{Spiel, DT};
use game2_core::werfer::{geschoss, hebung};
use gfx::Surface;
use physics::math::{sincos, sqrt};
use ui::*;

use crate::app::text;
use crate::bild_handwaffe::Stand;
use crate::panzer_hud::{malen, stufe};
use crate::texte::{fuell, t};

/// the Stinger's seeker sees so far about the middle (rad, as waffen.rs STINGER.kegel)
const SUCHER: f64 = 2.5 * core::f64::consts::PI / 180.0;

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

/// the bar, the sight's marks and the keys (`ansicht`, `fov`: the picture's view and its height's field) -> how high the bar is from the
/// window's bottom (the window's hints go above it)
#[allow(clippy::too_many_arguments)]
pub fn zeichnen(ui: &mut Ui, o: &mut Absehen, w: i32, h: i32, s: &Spiel, st: &Stand, ansicht: &View, fov: f64) -> i32 {
    let Some(sch) = s.schuetze.as_ref() else { return 0 };
    let waffe = st.waffe.and_then(|k| sch.waffen.get(k));
    let visier = waffe.and_then(|x| x.visiere.get(st.visier));
    // ---- the sight
    let (cx, cy) = (w / 2, h / 2);
    // (pixels on the screen for a tangent of the view)
    let px = {
        let (sn, cs) = sincos(0.5 * fov);
        0.5 * h as f64 * cs / sn
    };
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
            // ((military wave 2) a launcher's range marks under the middle, by its round's own way: the mark of the distance on the target)
            let marken: Vec<(f64, f64)> = waffe.and_then(geschoss).map_or(Vec::new(), |g| v.marken.iter().filter_map(|&m| hebung(&g.waffe, waffe.map_or(1.0, |x| x.v0), m).map(|a| (m, a))).collect());
            for &(m, a) in &marken {
                let (sn, cs) = sincos(a);
                let y = cy + (px * sn / cs) as i32;
                // (they lie close: every second one long and numbered in hundreds of metres)
                let lang = (m as i64) % 200 == 0;
                let l = ui.dp(if lang { 22 } else { 11 });
                ui.draw_rect(cx - l, y, 2 * l, fein.max(ui.dp(2)));
                if lang {
                    text(ui, cx + l + ui.dp(4), y - ui.dp(7), &format!("{}", (m / 100.0) as i64), ui.dp(13), true, 0xF010_1010);
                }
            }
            // (marks a mil apart on the thin cross)
            let mil = (px * 0.001) as i32;
            if mil >= ui.dp(4) && marken.is_empty() {
                for k in 1..=(innen / mil).min(10) {
                    let l = if k % 5 == 0 { ui.dp(6) } else { ui.dp(3) };
                    ui.draw_rect(cx + k * mil, cy - l, fein, 2 * l);
                    ui.draw_rect(cx - k * mil, cy - l, fein, 2 * l);
                    ui.draw_rect(cx - l, cy + k * mil, 2 * l, fein);
                }
            }
        }
        // ((military wave 2) the Stinger: the seeker's cone, a mark on what it holds, a bar until it is locked)
        (Some(x), Some(_)) if st.ich && st.zielen > 0.85 && x.aufschalten > 0.0 && sch.fach().is_some_and(|f| f.magazin > 0) => {
            let r = (px * SUCHER) as i32;
            ui.draw_color(0xD0E8_E4D8);
            ui.draw_circle(cx * 256, cy * 256, r * 256, ui.dp(1).max(1) * 256);
            let fang = sch.fang.zip(s.gefecht.as_ref()).and_then(|(f, g)| g.panzer.get(f.ziel).map(|p| (f, p.als_ziel(&s.sim).wanne_mitte())));
            // (what it does, in a line under the sight's frame)
            let zeile = t(match fang {
                Some((f, _)) if f.fest(x) => "Aufgeschaltet",
                Some(_) => "Suchkopf erfasst …",
                None => "Suchkopf: kein Ziel",
            });
            crate::app::App2::block(ui, cx, cy + ui.dp(96), 1, &[zeile], fang.is_some());
            if let Some((f, p)) = fang {
                let fest = f.fest(x);
                let farbe = if fest { 0xFF8F_E060 } else { 0xFFFF_B347 };
                // (where it is in the picture: a diamond about it)
                let d = p - ansicht.eye;
                let z = d.dot(ansicht.forward);
                if z > 1.0 {
                    let (qx, qy) = ((cx as f64 + d.dot(ansicht.right()) * px / z) as i32, (cy as f64 - d.dot(ansicht.up) * px / z) as i32);
                    let a = ui.dp(12);
                    let dicke = if fest { ui.dp(3) } else { ui.dp(2) } * 256;
                    ui.draw_color(farbe);
                    for (x0, y0, x1, y1) in [(qx - a, qy, qx, qy - a), (qx, qy - a, qx + a, qy), (qx + a, qy, qx, qy + a), (qx, qy + a, qx - a, qy)] {
                        ui.draw_line(x0 * 256, y0 * 256, x1 * 256, y1 * 256, dicke);
                    }
                }
                // (how far it is locked: a bar under the cone)
                let (b, hb, unten) = (ui.dp(120), ui.dp(5), cy + r + ui.dp(12));
                ui.draw_color(0x9014_161C);
                ui.draw_rect(cx - b / 2, unten, b, hb);
                ui.draw_color(farbe);
                ui.draw_rect(cx - b / 2, unten, (b as f64 * (f.seit / x.aufschalten).min(1.0)) as i32, hb);
            }
        }
        // ((military wave 2) the HK69A1: its leaf sight's setting beside the weapon)
        (Some(_), Some(v)) if st.ich && st.zielen > 0.85 && v.vergroesserung <= 1.0 && !v.marken.is_empty() => {
            crate::app::App2::block(ui, cx + ui.dp(110), cy + ui.dp(30), 0, &[fuell(&t("Klappvisier {} m"), &[format!("{}", sch.entfernung as i64)])], true);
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
        let leer = fach.is_some_and(|f| f.geladen() == 0) && fach.is_some_and(|f| patrone(&sch.waffen[f.waffe]).is_some() || geschoss(&sch.waffen[f.waffe]).is_some());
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
    // ---- the hand grenades right of the bar: the key, how many are left (light while one is thrown)
    let gb = ui.dp(96);
    if x0 + ganz + 2 * spalt + ui.dp(12) + gb < w {
        for (k, n) in sch.granaten.iter().enumerate() {
            let (x, hoch) = (x0 + ganz + ui.dp(12) + spalt, (fh - ui.dp(4)) / 2);
            let y = y0 + k as i32 * (hoch + ui.dp(4));
            let wirft = sch.wurf.is_some_and(|z| z.0 as usize == k);
            ui.draw_color(if wirft { 0xB0C8_C4B8 } else { 0x9014_161C });
            ui.draw_rrect(x, y, gb, hoch, ui.dp(4));
            ui.draw_color(if *n > 0 { 0xFFFF_B347 } else { 0x60FF_B347 });
            ui.draw_rrect(x + ui.dp(3), y + ui.dp(2), ui.dp(18), hoch - ui.dp(4), ui.dp(3));
            ui.next_rect_px(x + ui.dp(3), y + ui.dp(2), ui.dp(18), hoch - ui.dp(4));
            ui.text(TS_CAPTION | TX_CENTER, &format!("{}", k + 4));
            ui.next_rect_px(x + ui.dp(26), y + ui.dp(2), gb - ui.dp(30), hoch - ui.dp(4));
            ui.text(TS_CAPTION, &fuell(&t(["Splitter {}", "Nebel {}"][k.min(1)]), &[format!("{n}")]));
        }
    }
    // ---- the keys
    let mut hilfe: Vec<String> = Vec::new();
    let klapp = sch.klappvisier().is_some();
    match waffe {
        Some(x) if x.aufschalten > 0.0 => hilfe.push(t("Rechte Maustaste: zielen und aufschalten  ·  linke: Feuer  ·  R: neues Rohr  ·  B: Feuerart")),
        Some(x) if x.rueckstrahl.is_some() => hilfe.push(t("Linke Maustaste: Feuer  ·  rechte: zielen, die Striche nach der Entfernung  ·  R: neues Rohr  ·  B: Feuerart")),
        Some(_) if klapp && st.zielen <= 0.5 => hilfe.push(t("Linke Maustaste: Feuer  ·  rechte: zielen  ·  Mausrad am Auge: Entfernung  ·  R: nachladen  ·  B: Feuerart")),
        Some(_) => hilfe.push(t("Linke Maustaste: Feuer  ·  rechte: zielen  ·  R: nachladen  ·  B: Feuerart")),
        None => hilfe.push(t("Bild ab: gleich in ein Fahrzeug, noch einmal: in das nächste.  Oder zu Fuß hingehen und mit E einsteigen.")),
    }
    let sichten = waffe.map_or(0, |x| x.visiere.len());
    hilfe.push(if st.zielen > 0.5 && klapp {
        t("Mausrad: Entfernung  ·  M: Karte")
    } else if st.zielen > 0.5 && sichten > 1 {
        t("Mausrad: anderes Visier  ·  M: Karte")
    } else {
        t("1 2 3, Mausrad: Waffe  ·  4 5: Granate werfen  ·  F1 F3: Sicht  ·  M: Karte")
    });
    // (one line; two where the window is narrow)
    // ((military wave 3) the field glasses: fernglas_hud.rs)
    match crate::fernglas_hud::hilfe(s) {
        Some(x) => hilfe = alloc::vec![x],
        None => hilfe.push(t("N: Fernglas")),
    }
    let zeile = hilfe.join("  ·  ");
    let zeilen = if crate::app::text_w(&zeile, ui.dp(15)) + ui.dp(40) > w { hilfe } else { alloc::vec![zeile] };
    let oben = y0 - ui.dp(12) - ui.dp(14) - ui.dp(22) * zeilen.len() as i32;
    crate::app::App2::block(ui, w / 2, oben, 1, &zeilen, false);
    // ---- ((military wave 2) what his grenade, rocket or missile did, as in a vehicle)
    if let Some(g) = s.gefecht.as_ref().filter(|g| g.meldung.as_ref().is_some_and(|m| m.zu_fuss)) {
        crate::panzer_hud::treffer(ui, w, g, DT);
    }
    h - oben
}
