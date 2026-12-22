// abwurf_hud -- (Munster) what a transport's pilot needs to drop his loads: the rows of the corner on the right (ecken.rs draws them), the mark on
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

use crate::hud::{Blick, Hud, GELB, GRUEN, ROT};
use crate::hud_mini::Quelle;
use crate::texte::{fuell, t};

/// at most so many of what is in the hold
pub const ZEILEN: usize = 4;

/// something tied down in the hold, as the display names it
pub struct Last {
    pub name: String,
    pub kg: f64,
    pub bild: Quelle,
}

/// what is in the hold, the next one to go first
pub fn lasten(s: &Spiel, p: &Panzer) -> Vec<Last> {
    let Some(g) = s.gefecht.as_ref() else { return Vec::new() };
    let einer = |l: game2_core::fallschirm::Verzurrt| match l.wer {
        Wer::Fahrzeug(k) => Last { name: t(g.panzer[k].bau.art.name()), kg: l.ladung.masse, bild: Quelle::Fahrzeug(g.panzer[k].bau.clone()) },
        // (what stands on it is only counted)
        Wer::Stueck(n) => {
            let sorte = &SORTEN[g.ladung.stuecke[n as usize].sorte];
            let name = match g.ladung.darauf_nr(n as usize) {
                0 => t(sorte.name),
                k => format!("{} +{k}", t(sorte.name)),
            };
            Last { name, kg: l.ladung.masse, bild: Quelle::Ding(sorte.datei) }
        }
    };
    g.ladeliste(p.nr).into_iter().map(einer).collect()
}

/// how fast and how high it may be to drop now: at most so many km/h, at least so many metres; which of the two it breaks
pub fn grenzen(p: &Panzer) -> Option<(i64, i64, [bool; 2])> {
    let (j, f) = (p.jet().filter(|_| p.laderaum().is_some())?, p.flug.as_ref().filter(|f| f.luft)?);
    let (darf, ab) = (hoechstens(j), if j.heck { SICHER } else { TIEF });
    Some(((darf * 3.6 + 0.5) as i64, (ab + 0.5) as i64, [j.tempo > darf, f.ueber < ab]))
}

/// a plane in the air with a hold: the ramp, the speed and the height with what is allowed, what is still in it, the next one first
/// -> name, value, how full its bar is, lit
pub fn zeilen(s: &Spiel, p: &Panzer) -> Vec<(String, String, f64, bool)> {
    let (Some(auf), Some(j), Some(f), Some((_, ab, _))) = (p.heck_offen(), p.jet(), p.flug.as_ref().filter(|f| f.luft), grenzen(p)) else { return Vec::new() };
    if s.gefecht.is_none() {
        return Vec::new();
    }
    let darf = hoechstens(j);
    let kmh = |v: f64| format!("{}", (v * 3.6 + 0.5) as i64);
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
        (t("Über Grund"), fuell(&t("{} m, ab {}"), &[format!("{:.0}", f.ueber.clamp(0.0, 9999.0)), format!("{ab}")]), (f.ueber / ab as f64).min(1.0), false),
    ];
    let drin = lasten(s, p);
    for (i, l) in drin.iter().take(ZEILEN).enumerate() {
        v.push((if i == 0 { fuell(&t("Als Nächstes: {}"), &[l.name.clone()]) } else { l.name.clone() }, format!("{:.0} kg", l.kg), if i == 0 && auf >= 0.999 { 1.0 } else { 0.0 }, false));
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
        GELB
    }
}

/// the mark on the ground: a ring as wide as the canopies come down, seen as it lies there, with a pole; where it is not in the picture an arrow
/// over its lower edge
pub fn marke(h: &mut Hud, b: &Blick, s: &Spiel, p: &Panzer) {
    let Some(v) = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau) else { return };
    let f = farbe(&v);
    let d = v.ort - p.lage(&s.sim).pos;
    let weit = sqrt(d.x * d.x + d.z * d.z);
    let text = if !v.drin { t("außerhalb") } else if v.sicher() { format!("{:.0} m", weit) } else { t("zu tief") };
    if let Some(q) = b.punkt(v.ort).filter(|q| b.frei(q)) {
        let mut l = Vec::new();
        for r in [8.0, 15.0] {
            let mut vor = None;
            for k in 0..=24 {
                let (sn, cs) = physics::math::sincos(k as f64 * core::f64::consts::TAU / 24.0);
                let hier = b.punkt(v.ort + Vec3::new(cs * r, 0.4, sn * r));
                if let (Some(a), Some(b)) = (vor, hier) {
                    l.push((a, b));
                }
                vor = hier;
            }
        }
        let o = b.punkt(v.ort + Vec3::new(0.0, 18.0, 0.0));
        l.extend(o.map(|o| (q, o)));
        h.striche(&l, 2.0, f);
        if let Some(o) = o {
            h.schild(o[0], o[1] - 28.0, &text, f);
        }
        return;
    }
    // (under the picture, mostly: he flies towards it and has it below him)
    let unten = b.h - 150.0;
    let x = b.punkt(v.ort).map_or(0.5 * b.w, |q| q[0].clamp(0.40 * b.w, 0.60 * b.w));
    h.striche(&[([x, unten - 26.0], [x, unten]), ([x - 8.0, unten - 10.0], [x, unten]), ([x + 8.0, unten - 10.0], [x, unten])], 2.4, f);
    h.schild(x, unten - 58.0, &fuell(&t("Abwurfstelle: {}"), &[text]), f);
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
