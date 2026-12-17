// flug_hud -- (Munster) what a helicopter's pilot and gunner have before their eyes (panzer_hud.rs draws the plates around it)
//
//   the pilot     in his helmet's glass: the horizon with its ladder, speed on the left, height on the right, where the nose points, where
//                 the gun and the rockets go, how it drifts over the ground
//   the gunner    the sight in the nose: a bracket in each corner, a cross with a gap, the distance, how the sight stands to the hull
//   outside       the cross in the middle, the gun's and the rockets' marks, speed and height
//   for all       the box around the target of a guided missile, closing in until it is held; what it is in danger of

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::beschuss::{strahl, Ziel};
use game2_core::flug::DECKE;
use game2_core::panzer::{self, Panzer, Platz, Stand, FANG, VORN};
use game2_core::spiel::Spiel;
use game2_core::waffen::Flug;
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::{text, text_w};
use crate::panzer_hud::{kompass, Stift};
use crate::texte::t;

pub const GRUEN: u32 = 0xE08C_F0A0;
pub const MATT: u32 = 0x808C_F0A0;
pub const WARM: u32 = 0xF0FF_B347;
pub const ROT: u32 = 0xF0FF_5A3C;

/// a short text in the glass
pub fn wort(z: &mut Stift, x: f64, y: f64, s: &str, gross: f64, farbe: u32, mitte: bool) {
    let px = (gross * z.e) as i32;
    let b = text_w(s, px);
    let x = if mitte { x as i32 - b / 2 } else { x as i32 };
    // (a dark edge: it is read before the sky too)
    text(z.ui, x + 1, y as i32 + 1, s, px, true, 0xA000_0000);
    text(z.ui, x, y as i32, s, px, true, farbe);
}

pub fn zeichnen(ui: &mut Ui, w: i32, h: i32, s: &Spiel, p: &Panzer, st: &Stand, platz: Platz, sicht: &game::View, k: f64, e: f64) {
    let Some(f) = p.flug.as_ref() else { return };
    let (cx, cy) = (0.5 * w as f64, 0.5 * h as f64);
    let punkt = |q: Vec3| -> Option<[f64; 2]> {
        let d = q - sicht.eye;
        let z = d.dot(sicht.forward);
        (z > 0.5).then(|| [cx + d.dot(sicht.right()) * k / z, cy - d.dot(sicht.up) * k / z])
    };
    let im_bild = |q: &[f64; 2]| q[0] > 0.0 && q[0] < w as f64 && q[1] > 0.0 && q[1] < h as f64;
    let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let tempo = sqrt(v.x * v.x + v.z * v.z);
    let ziele: Vec<Ziel> = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
    let mut z = Stift { ui, e };
    // ---- the glass
    let vorn = st.lage.rot.rotate(VORN);
    if platz == Platz::Fahrer {
        // the horizon and its ladder, five degrees apart, ahead of where he looks
        let flach = Vec3::new(sicht.forward.x, 0.0, sicht.forward.z).normalize_or_zero();
        let quer = flach.cross(Vec3::Y);
        for i in -4..=4 {
            let (sn, cs) = sincos(i as f64 * 5.0 * panzer::GRAD);
            let m = sicht.eye + (flach * cs + Vec3::new(0.0, sn, 0.0)) * 1000.0;
            let (innen, aussen) = if i == 0 { (70.0, 330.0) } else { (70.0, 130.0) };
            for v in [-1.0, 1.0] {
                if let (Some(a), Some(b)) = (punkt(m + quer * (v * innen)), punkt(m + quer * (v * aussen))) {
                    if im_bild(&a) || im_bild(&b) {
                        z.linie(a, b, if i == 0 { 1.8 } else { 1.2 }, if i == 0 { GRUEN } else { MATT });
                    }
                }
            }
            if i != 0 {
                if let Some(q) = punkt(m + quer * 142.0).filter(im_bild) {
                    wort(&mut z, q[0], q[1] + 4.0 * e, &format!("{}", i * 5), 11.0, MATT, false);
                }
            }
        }
        // where the nose points
        if let Some(q) = punkt(sicht.eye + vorn * 1000.0).filter(im_bild) {
            z.linie([q[0] - 26.0 * e, q[1]], [q[0] - 9.0 * e, q[1]], 2.0, GRUEN);
            z.linie([q[0] + 9.0 * e, q[1]], [q[0] + 26.0 * e, q[1]], 2.0, GRUEN);
            z.linie([q[0], q[1] - 9.0 * e], [q[0], q[1] - 17.0 * e], 2.0, GRUEN);
        }
    }
    if platz == Platz::Richtschuetze {
        // the corners of the sight's picture
        let (bx, by) = (0.40 * w as f64, 0.38 * h as f64);
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let q = [cx + sx * bx, cy + sy * by];
            z.linie(q, [q[0] - sx * 46.0 * e, q[1]], 2.0, GRUEN);
            z.linie(q, [q[0], q[1] - sy * 46.0 * e], 2.0, GRUEN);
        }
        for (breit, farbe) in [(4.0, 0x9000_0000u32), (1.6, GRUEN)] {
            for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                z.linie([cx + x * 12.0 * e, cy + y * 12.0 * e], [cx + x * 64.0 * e, cy + y * 64.0 * e], breit, farbe);
            }
        }
        z.kreis([cx, cy], 1.8 * e, 0.0, WARM);
        let weit = strahl(&s.sim, &ziele, Some(p.nr), sicht.eye, sicht.forward, panzer::WEIT).map(|x| x.t);
        let zahl = weit.map_or(String::from("- - -"), |t| format!("{} m", (t / 5.0 + 0.5) as i64 * 5));
        wort(&mut z, cx, cy + by - 10.0 * e, &zahl, 15.0, GRUEN, true);
        let zoom = format!("{}×", p.bau.w.zoom[p.stufe]).replace('.', if ui::i18n::language_code() == "de" { "," } else { "." });
        wort(&mut z, cx + bx - 44.0 * e, cy + by - 10.0 * e, &zoom, 15.0, GRUEN, false);
        // the sight and the gun in the hull: a small plan of where both point
        let (px, py, r) = (cx - bx + 62.0 * e, cy - by + 62.0 * e, 44.0 * e);
        z.kreis([px, py], r, 1.2, MATT);
        z.linie([px - 6.0 * e, py + 10.0 * e], [px, py - 12.0 * e], 1.6, MATT);
        z.linie([px + 6.0 * e, py + 10.0 * e], [px, py - 12.0 * e], 1.6, MATT);
        for (w, l, breit, farbe) in [(p.turm, 0.72, 5.0, if f.folgt { MATT } else { ROT }), (f.visier[0], 1.0, 1.8, GRUEN)] {
            let (a, b) = sincos(w);
            z.linie([px, py], [px - a * r * l, py - b * r * l], breit, farbe);
        }
    } else {
        // the middle: what his eye aims at
        for (breit, farbe) in [(4.0, 0x8000_0000u32), (1.6, GRUEN)] {
            for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
                z.linie([cx + x * 7.0 * e, cy + y * 7.0 * e], [cx + x * 17.0 * e, cy + y * 17.0 * e], breit, farbe);
            }
        }
    }
    // ---- where the gun would hit now (grey while it cannot follow), where the rockets go
    let wf = p.waffe();
    if wf.flug == Flug::Geschoss {
        let (m, r) = p.bohrung(&s.sim);
        let t = strahl(&s.sim, &ziele, Some(p.nr), m, r, panzer::WEIT).map_or(panzer::WEIT, |x| x.t);
        if let Some(q) = punkt(m + r * t).filter(im_bild) {
            let farbe = if f.folgt { WARM } else { ROT };
            for (breit, f) in [(3.6, 0x7000_0000u32), (1.7, farbe)] {
                z.kreis(q, 11.0 * e, breit, f);
            }
        }
    } else if wf.flug == Flug::Rakete {
        let d = p.raketen_richtung(&st.lage, sicht.forward);
        if let Some(q) = punkt(st.lage.pos + Vec3::new(0.0, 1.0, 0.0) + d * 700.0).filter(im_bild) {
            for (breit, f) in [(3.6, 0x7000_0000u32), (1.7, WARM)] {
                z.linie([q[0] - 13.0 * e, q[1] - 13.0 * e], [q[0] + 13.0 * e, q[1] - 13.0 * e], breit, f);
                z.linie([q[0] - 13.0 * e, q[1] + 13.0 * e], [q[0] + 13.0 * e, q[1] + 13.0 * e], breit, f);
                z.linie([q[0], q[1] - 13.0 * e], [q[0], q[1] + 13.0 * e], breit, f);
            }
        }
    }
    ziel_kasten(&mut z, p, &ziele, &punkt, &im_bild);
    // ---- speed and height beside the middle
    let seite = if platz == Platz::Kommandant { 0.20 } else { 0.27 } * h as f64;
    let kmh = (tempo * 3.6 + 0.5) as i64;
    let hoch = f.ueber.max(0.0);
    let knapp = f.luft && hoch < 12.0 && v.y < -4.0;
    for (x, gross, klein, farbe) in [
        (cx - seite, format!("{kmh}"), String::from("km/h"), GRUEN),
        (cx + seite, format!("{}", (hoch + 0.5) as i64), String::from("m"), if knapp { ROT } else { GRUEN }),
    ] {
        wort(&mut z, x, cy + 8.0 * e, &gross, 24.0, farbe, true);
        wort(&mut z, x, cy + 24.0 * e, &klein, 11.0, MATT, true);
    }
    // (climbing, sinking: a bar beside the height)
    let x = cx + seite + 44.0 * e;
    let halb = 46.0 * e;
    z.linie([x, cy - halb], [x, cy + halb], 1.2, MATT);
    z.linie([x - 4.0 * e, cy], [x + 4.0 * e, cy], 1.2, MATT);
    let y = cy - clamp(v.y / 13.0, -1.0, 1.0) * halb;
    z.linie([x, cy], [x, y], 4.0, if knapp { ROT } else { GRUEN });
    // (how it drifts over the ground, seen from above: the nose is up)
    if platz != Platz::Richtschuetze && tempo > 0.6 && tempo < 22.0 {
        let a = atan2(vorn.x, vorn.z);
        let (sn, cs) = sincos(a);
        let (vor, links) = (v.x * sn + v.z * cs, v.x * cs - v.z * sn);
        let m = 2.4 * e;
        z.linie([cx, cy], [cx - links * m, cy - vor * m], 1.6, GRUEN);
        z.kreis([cx - links * m, cy - vor * m], 3.0 * e, 1.4, GRUEN);
    }
    // ---- what the pilot has to know
    let warnung = if f.streift {
        Some("Rotor berührt etwas!")
    } else if f.luft && !p.traegt() {
        Some("Kein Antrieb! Kurz über dem Boden hochziehen.")
    } else if f.luft && p.bau.luft.as_ref().is_some_and(|l| l.heckrotor.is_some()) && p.teil(|t| t == game2_core::bauart::Teil::Heckrotor) <= 0.0 {
        Some("Heckrotor ausgefallen! Schnell fliegen oder landen.")
    } else if knapp {
        Some("Sinkt zu schnell!")
    } else if f.ueber > DECKE - 5.0 {
        Some("Höher geht es nicht.")
    } else if !f.luft && p.schaden.struktur > 0.0 && f.dreht < 0.93 && f.dreht > 0.02 {
        Some("Der Rotor läuft hoch.")
    } else if !f.luft && f.dreht >= 0.93 {
        Some("Leertaste: abheben")
    } else {
        None
    };
    if let Some(x) = warnung {
        let schlimm = f.luft && !matches!(x, "Höher geht es nicht.");
        wort(&mut z, cx, cy - 0.20 * h as f64, &t(x), 18.0, if schlimm { ROT } else { WARM }, true);
    }
    kompass(ui, w, h, e, sicht);
}

/// the box around what a guided missile would follow: it closes in while the target is held, then it is full
pub fn ziel_kasten(z: &mut Stift, p: &Panzer, ziele: &[Ziel], punkt: &dyn Fn(Vec3) -> Option<[f64; 2]>, im_bild: &dyn Fn(&[f64; 2]) -> bool) {
    let Some((i, zeit)) = p.fang else { return };
    let Some(x) = ziele.get(i) else { return };
    let e = z.e;
    let Some(q) = punkt(x.wanne_mitte()).filter(|q| im_bild(q)) else { return };
    let u = (zeit / FANG).min(1.0);
    let r = (46.0 - 24.0 * u) * e;
    let farbe = if u >= 1.0 { ROT } else { WARM };
    for (breit, farbe) in [(4.2, 0x8000_0000u32), (2.0, farbe)] {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = [q[0] + sx * r, q[1] + sy * r];
            let l = if u >= 1.0 { r } else { 0.45 * r };
            z.linie(c, [c[0] - sx * l, c[1]], breit, farbe);
            z.linie(c, [c[0], c[1] - sy * l], breit, farbe);
        }
    }
    let name = if u >= 1.0 { t("Ziel erfasst") } else { t("erfasst ...") };
    wort(z, q[0], q[1] + r + 18.0 * e, &name, 13.0, farbe, true);
}
