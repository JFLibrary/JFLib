// handwaffe_hud -- (Munster, military wave 2) what the player on foot sees in the middle with his weapons (the weapon itself, its rounds and the
// others stand in the corner on the right: ecken.rs)
//
//   mitte      from the hip a cross whose gap is the spread now; through a red dot sight the dot; through a magnifying sight its round
//              picture over the whole window with its reticle (the world behind it is seen through the sight's narrower view)
//   (the launchers) the Panzerfaust's range marks in its reticle, the leaf sight's setting at the HK69A1, the Stinger's seeker: its cone, a
//              mark on what it holds, a bar until it is locked
//
//   Absehen    the scope's picture, made once and again when the window's size changes

use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;

use game2_core::spiel::Spiel;
use game2_core::werfer::{geschoss, hebung};
use gfx::Surface;
use physics::math::{sincos, sqrt};

use crate::bild_handwaffe::Stand;
use crate::hud::{Blick, Hud, Schrift, GELB, GRUEN, HELL, ROT};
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

/// the sight's marks (`b`: the picture's view and its height's field)
pub fn mitte(h: &mut Hud, o: &mut Absehen, s: &Spiel, st: &Stand, b: &Blick) {
    let Some(sch) = s.schuetze.as_ref() else { return };
    let Some(x) = st.waffe.and_then(|k| sch.waffen.get(k)) else { return };
    let Some(v) = x.visiere.get(st.visier) else { return };
    let [cx, cy] = b.mitte();
    let am_auge = st.ich && st.zielen > 0.85;
    if st.ich && st.zielen > crate::bild_handwaffe::OKULAR && v.vergroesserung > 1.0 {
        let (w, hoch) = (h.px(b.w), h.px(b.h));
        if !o.bild.as_ref().is_some_and(|b| (b.0, b.1) == (w, hoch)) {
            o.ver += 1;
            o.bild = Some((w, hoch, fernrohr(w, hoch)));
        }
        if let Some(b) = &o.bild {
            h.ui.draw_image(&b.2, o.ver, 0, 0, w, hoch);
        }
        // (the reticle: a thin cross, thick posts from the rim, a point in the middle)
        const TINTE: u32 = 0xF010_1010;
        let r = KREIS * b.h;
        let innen = 0.4 * r;
        h.linie([cx - r, cy], [cx + r, cy], 1.4, TINTE);
        h.linie([cx, cy - r], [cx, cy + r], 1.4, TINTE);
        for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
            h.linie([cx + x * innen, cy + y * innen], [cx + x * r, cy + y * r], 5.0, TINTE);
        }
        // ((military wave 2) a launcher's range marks under the middle, by its round's own way: the mark of the distance on the target)
        let marken: Vec<(f64, f64)> = geschoss(x).map_or(Vec::new(), |g| v.marken.iter().filter_map(|&m| hebung(&g.waffe, x.v0, m).map(|a| (m, a))).collect());
        for &(m, a) in &marken {
            let (sn, cs) = sincos(a);
            let y = cy + b.k * sn / cs;
            // (they lie close: every second one long and numbered in hundreds of metres)
            let lang = (m as i64) % 200 == 0;
            let l = if lang { 22.0 } else { 11.0 };
            h.linie([cx - l, y], [cx + l, y], 2.0, TINTE);
            if lang {
                h.text(cx + l + 6.0, y + 5.0, &format!("{}", (m / 100.0) as i64), Schrift::neu(16.0, TINTE).fett());
            }
        }
        // (marks a mil apart on the thin cross)
        let mil = b.k * 0.001;
        if mil >= 4.0 && marken.is_empty() {
            for k in 1..=((innen / mil) as i32).min(10) {
                let (d, l) = (f64::from(k) * mil, if k % 5 == 0 { 6.0 } else { 3.0 });
                h.linie([cx + d, cy - l], [cx + d, cy + l], 1.4, TINTE);
                h.linie([cx - d, cy - l], [cx - d, cy + l], 1.4, TINTE);
                h.linie([cx - l, cy + d], [cx + l, cy + d], 1.4, TINTE);
            }
        }
    } else if am_auge && x.aufschalten > 0.0 && sch.fach().is_some_and(|f| f.magazin > 0) {
        // ---- ((military wave 2) the Stinger: the seeker's cone, a mark on what it holds, a bar until it is locked)
        let r = b.k * SUCHER;
        h.ring([cx, cy], r, 1.6, HELL);
        let fang = sch.fang.zip(s.gefecht.as_ref()).and_then(|(f, g)| g.panzer.get(f.ziel).map(|p| (f, p.als_ziel(&s.sim).wanne_mitte())));
        let (zeile, farbe) = match fang {
            Some((f, _)) if f.fest(x) => ("Aufgeschaltet", GRUEN),
            Some(_) => ("Suchkopf erfasst …", GELB),
            None => ("Suchkopf: kein Ziel", HELL),
        };
        h.schild(cx, cy + r + 26.0, &t(zeile), farbe);
        if let Some((f, p)) = fang {
            if let Some(q) = b.punkt(p) {
                h.kasten(q, 14.0, if f.fest(x) { 0.0 } else { 0.5 }, 2.4, farbe);
            }
            h.balken(cx - 60.0, cy + r + 14.0, 120.0, 6.0, f.seit / x.aufschalten, farbe);
        }
    } else if am_auge && v.vergroesserung <= 1.0 && !v.marken.is_empty() {
        // ((military wave 2) the HK69A1: its leaf sight's setting beside the weapon)
        h.schild(cx + 170.0, cy + 30.0, &fuell(&t("Klappvisier {} m"), &[format!("{}", sch.entfernung as i64)]), HELL);
    } else if am_auge && v.name == "Rotpunkt" {
        // (a dot of 2 MOA with its glow)
        h.kreis([cx, cy], 6.0, 0.0, 0x50FF_2A10);
        h.kreis([cx, cy], 2.4, 0.0, ROT);
    } else if st.zielen < 0.5 && st.gezogen > 0.9 {
        // (the gap: the cone the next shot goes in, on the screen)
        let spalt = b.k * sch.streuung(s.ruhe(), s.tempo()) + 3.0;
        h.kreuz([cx, cy], spalt, spalt + 11.0);
    }
}
