// abwurf_hud -- (Munster) what a transport's pilot needs to drop his loads: the rows beside the picture (panzer_hud.rs draws them), the mark on
// the ground where a load released now comes down (jet_hud.rs), the same on the player's map (spielerkarte.rs)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::fallschirm::{hoechstens, Phase, Vorschau, Wer, SICHER, TIEF};
use game2_core::ladung::SORTEN;
use game2_core::panzer::Panzer;
use game2_core::spiel::Spiel;
use physics::math::sqrt;
use physics::Vec3;
use ui::*;

use crate::flug_hud::{wort, GRUEN, ROT, WARM};
use crate::panzer_hud::Stift;
use crate::texte::{fuell, t};

const DUNKEL: u32 = 0x7000_0000;

/// at most so many of what is in the hold
const ZEILEN: usize = 4;

/// a plane in the air with a hold: the ramp, the speed and the height with what is allowed, what is still in it, the next one first
/// -> name, value, how full its bar is, lit
pub fn zeilen(s: &Spiel, p: &Panzer) -> Vec<(String, String, f64, bool)> {
    let (Some(auf), Some(j), Some(f), Some(g)) = (p.heck_offen(), p.jet(), p.flug.as_ref().filter(|f| f.luft), s.gefecht.as_ref()) else { return Vec::new() };
    let darf = hoechstens(j);
    let kmh = |v: f64| format!("{}", (v * 3.6 + 0.5) as i64);
    let ab = if j.heck { SICHER } else { TIEF };
    let mut v = alloc::vec![
        (
            format!("V  {}", t("Rampe")),
            t(match (j.heck, auf) {
                (true, a) if a >= 0.999 => "waagerecht",
                (true, _) => "öffnet …",
                (false, a) if a > 0.0 => "schließt …",
                _ => "zu",
            }),
            auf,
            j.heck,
        ),
        (t("Tempo"), fuell(&t("{} km/h, bis {}"), &[kmh(j.tempo), kmh(darf)]), if j.tempo <= darf { 1.0 } else { darf / j.tempo - 0.02 }, false),
        (t("Über Grund"), fuell(&t("{} m, ab {}"), &[format!("{:.0}", f.ueber.clamp(0.0, 9999.0)), format!("{ab:.0}")]), (f.ueber / ab).min(1.0), false),
    ];
    let drin = g.ladeliste(p.nr);
    for (i, l) in drin.iter().take(ZEILEN).enumerate() {
        let name = match l.wer {
            Wer::Fahrzeug(k) => t(g.panzer[k].bau.art.name()),
            // (what stands on it is only counted)
            Wer::Stueck(n) => {
                let name = t(SORTEN[g.ladung.stuecke[n as usize].sorte].name);
                match g.ladung.darauf_nr(n as usize) {
                    0 => name,
                    k => format!("{name} +{k}"),
                }
            }
        };
        v.push((if i == 0 { fuell(&t("Als Nächstes: {}"), &[name]) } else { name }, format!("{:.0} kg", l.ladung.masse), if i == 0 && auf >= 0.999 { 1.0 } else { 0.0 }, false));
    }
    if drin.len() > ZEILEN {
        v.push((fuell(&t("und {} weitere"), &[format!("{}", drin.len() - ZEILEN)]), String::new(), 0.0, false));
    }
    if drin.is_empty() {
        v.push((t("Laderaum leer"), String::new(), 0.0, false));
    }
    v
}

fn farbe(v: &Vorschau) -> u32 {
    if !v.drin {
        ROT
    } else if v.sicher() {
        GRUEN
    } else {
        WARM
    }
}

/// the mark on the ground: a ring as wide as the canopies come down, seen as it lies there, with a pole; where it is not in the picture an arrow
/// at its edge.  `punkt`: a place's in the window
pub fn marke(z: &mut Stift, punkt: &dyn Fn(Vec3) -> Option<[f64; 2]>, gross: [f64; 2], s: &Spiel, p: &Panzer) {
    let Some(v) = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau) else { return };
    let e = z.e;
    let f = farbe(&v);
    let d = v.ort - p.lage(&s.sim).pos;
    let weit = sqrt(d.x * d.x + d.z * d.z);
    let text = if !v.drin { t("außerhalb") } else if v.sicher() { format!("{:.0} m", weit) } else { t("zu tief") };
    let drin = |q: &[f64; 2]| q[0] > 0.0 && q[0] < gross[0] && q[1] > 0.0 && q[1] < gross[1];
    let strich = |z: &mut Stift, a: [f64; 2], b: [f64; 2], breit: f64| {
        z.linie(a, b, breit + 2.2, DUNKEL);
        z.linie(a, b, breit, f);
    };
    if let Some(q) = punkt(v.ort).filter(drin) {
        for r in [8.0, 15.0] {
            let mut vor = None;
            for k in 0..=24 {
                let (sn, cs) = physics::math::sincos(k as f64 * core::f64::consts::TAU / 24.0);
                let hier = punkt(v.ort + Vec3::new(cs * r, 0.4, sn * r));
                if let (Some(a), Some(b)) = (vor, hier) {
                    strich(z, a, b, 1.8);
                }
                vor = hier;
            }
        }
        if let Some(o) = punkt(v.ort + Vec3::new(0.0, 18.0, 0.0)) {
            strich(z, q, o, 1.6);
            wort(z, o[0], o[1] - 6.0 * e, &text, 14.0, f, true);
        }
        return;
    }
    // (under the picture, mostly: he flies towards it and has it below him)
    let unten = gross[1] - 118.0 * e;
    let x = punkt(v.ort).map_or(0.5 * gross[0], |q| q[0].clamp(0.40 * gross[0], 0.60 * gross[0]));
    strich(z, [x, unten - 26.0 * e], [x, unten], 2.4);
    strich(z, [x - 8.0 * e, unten - 10.0 * e], [x, unten], 2.4);
    strich(z, [x + 8.0 * e, unten - 10.0 * e], [x, unten], 2.4);
    wort(z, x, unten - 34.0 * e, &fuell(&t("Abwurfstelle: {}"), &[text]), 14.0, f, true);
}

/// on the map: a ring with a cross where the next one would come down (beyond the view an arrow at its edge), a small canopy for each that is in
/// the air.  `punkt`: a place's on the map, `f`: the view
pub fn karte(ui: &mut Ui, punkt: &dyn Fn([f64; 2]) -> [f64; 2], f: [i32; 4], s: &Spiel, e: f64) {
    let Some(g) = s.gefecht.as_ref() else { return };
    let fx = |v: f64| (v * 256.0) as i32;
    let mut linie = |a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32| {
        ui.draw_color(farbe);
        ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(breit * e));
    };
    for a in g.schirme.abwuerfe.iter().filter(|a| a.phase == Phase::Faellt) {
        let [x, y] = punkt([a.lage.pos.x, a.lage.pos.z]);
        let q = |i: i32| {
            let (sn, cs) = physics::math::sincos(i as f64 * core::f64::consts::PI / 6.0);
            [x - 9.0 * e * cs, y - 12.0 * e - 8.0 * e * sn]
        };
        for (breit, farbe) in [(4.0, 0xC0F4_F2E4), (1.8, 0xFF20_3A5C)] {
            for i in 0..6 {
                linie(q(i), q(i + 1), breit, farbe);
            }
            for i in [0, 2, 4, 6] {
                linie(q(i), [x, y], 0.6 * breit, farbe);
            }
            linie(q(0), q(6), breit, farbe);
        }
    }
    if let Some(v) = g.schirme.vorschau {
        let [x, y] = punkt([v.ort.x, v.ort.z]);
        let farbig = if v.drin && v.sicher() { 0xFF1E_7A34 } else { 0xFFC2_3A1E };
        // (inside the view, a little off its edge)
        let innen = |v: f64, a: i32, b: i32| v.clamp(a as f64 + 22.0 * e, (a + b) as f64 - 22.0 * e);
        let (rx, ry) = (innen(x, f[0], f[2]), innen(y, f[1], f[3]));
        let (dx, dy) = (x - rx, y - ry);
        let fern = sqrt(dx * dx + dy * dy);
        if fern > 1.0 {
            let (dx, dy) = (dx / fern * e, dy / fern * e);
            for (breit, farbe) in [(6.0, 0xD0F4_F2E4), (3.0, farbig)] {
                let q = |l: f64, q: f64| [rx + dx * l - dy * q, ry + dy * l + dx * q];
                linie(q(-16.0, 0.0), q(12.0, 0.0), breit, farbe);
                linie(q(2.0, 8.0), q(12.0, 0.0), breit, farbe);
                linie(q(2.0, -8.0), q(12.0, 0.0), breit, farbe);
            }
            return;
        }
        for (breit, farbe) in [(5.0, 0xD0F4_F2E4), (2.4, farbig)] {
            for i in 0..20 {
                let q = |i: i32| {
                    let (sn, cs) = physics::math::sincos(i as f64 * core::f64::consts::TAU / 20.0);
                    [x + 9.0 * e * cs, y + 9.0 * e * sn]
                };
                linie(q(i), q(i + 1), breit, farbe);
            }
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                linie([x + dx * 4.0 * e, y + dy * 4.0 * e], [x + dx * 14.0 * e, y + dy * 14.0 * e], breit, farbe);
            }
        }
    }
}
