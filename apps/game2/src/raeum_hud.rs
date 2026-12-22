// raeum_hud -- (Munster, military round 3) what the player of an engineers' tank with clearing lines reads and sees (app.rs draws it): the line
// above the bottom, the lane on the ground where the next line would lie, the one that lies there with the seconds until it goes off
//
//   hinweis   the line: what the key does now, how many lines are left, what it waits for
//   marke     the lane over the ground, as wide as it clears; `karte` the same on the player's map

use alloc::format;
use alloc::string::String;

use game2_core::panzer::{Panzer, Platz};
use game2_core::raeumschnur::{vorschau, Leine, Phase, GASSE};
use game2_core::spiel::Spiel;
use physics::math::sincos;
use physics::Vec3;
use ui::*;

use crate::flug_hud::{wort, GRUEN, ROT, WARM};
use crate::panzer_hud::Stift;
use crate::texte::{fuell, t};

const DUNKEL: u32 = 0x7000_0000;

/// the player's vehicle, if it carries lines and he sits where he works them (not at a gun's sight)
fn meiner(s: &Spiel) -> Option<&Panzer> {
    s.panzer().filter(|p| p.raeumt() && !p.zerstoert() && p.platz != Platz::Richtschuetze)
}

/// his line that is in the air, lies or goes off
fn seine<'a>(s: &'a Spiel, p: &Panzer) -> Option<&'a Leine> {
    s.gefecht.as_ref()?.raeumen.leinen.iter().find(|l| l.von == p.nr)
}

pub fn hinweis(s: &Spiel) -> Option<String> {
    let p = meiner(s)?;
    if let Some(l) = seine(s, p) {
        return Some(match l.phase {
            Phase::Flug => t("Die Räumschnur fliegt über das Feld …"),
            Phase::Liegt(rest) => fuell(&t("Räumschnur zündet in {} s"), &[format!("{}", rest as i64 + 1)]),
            Phase::Zuendung(_) => t("Räumschnur zündet"),
        });
    }
    let (da, alle) = (p.raeumt.da(&p.bau), p.bau.schnur.len());
    let zahl = [format!("{da}"), format!("{alle}")];
    if p.arbeitet {
        return Some(t("W: Pflug senken  ·  S: Pflug heben  ·  B: wieder fahren"));
    }
    if p.raeumt.an.is_some() {
        return Some(if p.raeumt.haelt && da > 0 { fuell(&t("V halten: Der Werfer richtet sich auf, {} %"), &[format!("{:.0}", 100.0 * p.schnur_bereit())]) } else { t("Der Werfer klappt ein …") });
    }
    Some(if da == 0 {
        t("Keine Räumschnur mehr. Neben einem Versorgungs-Lkw halten: Er bringt neue.")
    } else if p.fahrt.abs() >= 0.3 {
        fuell(&t("Räumschnur {} von {}: anhalten, dann V halten  ·  B: Pflug"), &zahl)
    } else {
        fuell(&t("V halten: Räumschnur ({} von {})  ·  B: Pflug"), &zahl)
    })
}

/// a strip over the ground from one end to the other as wide as the lane: its two long sides in dashes, its ends, a bar every ten metres;
/// `punkt`: a place's in the window
pub fn marke(z: &mut Stift, punkt: &dyn Fn(Vec3) -> Option<[f64; 2]>, s: &Spiel) {
    let Some(p) = meiner(s) else { return };
    let (enden, farbe, text) = match seine(s, p) {
        Some(l) => {
            let Phase::Liegt(rest) = l.phase else { return };
            let mut i = Leine::ladung();
            let (Some(a), Some(b)) = (i.next(), i.last()) else { return };
            ([l.punkte[a], l.punkte[b]], ROT, format!("{} s", rest as i64 + 1))
        }
        // (only while he stands: driving it would swing about before him)
        None if p.fahrt.abs() < 0.3 && !p.arbeitet => {
            let Some(e) = vorschau(p, &s.sim) else { return };
            (e, if p.raeumt.an.is_some() { WARM } else { GRUEN }, t("Räumschnur"))
        }
        None => return,
    };
    let Some(k) = s.karte.as_ref() else { return };
    let (a, d) = (enden[0], enden[1] - enden[0]);
    let lang = physics::math::sqrt(d.x * d.x + d.z * d.z).max(1.0);
    let (hin, quer) = ([d.x / lang, d.z / lang], [-d.z / lang, d.x / lang]);
    let ort = |weit: f64, seite: f64| {
        let (x, z) = (a.x + hin[0] * weit + quer[0] * seite, a.z + hin[1] * weit + quer[1] * seite);
        Vec3::new(x, k.hoehe(x, z) + 0.12, z)
    };
    let mut strich = |a: Vec3, b: Vec3, breit: f64| {
        if let (Some(a), Some(b)) = (punkt(a), punkt(b)) {
            z.linie(a, b, breit + 2.0, DUNKEL);
            z.linie(a, b, breit, farbe);
        }
    };
    let n = (lang / 2.0) as usize;
    let je = lang / n as f64;
    for seite in [-GASSE, GASSE] {
        for i in 0..n {
            // (two metres and one, in pieces as short as the ground's own: they lie on it)
            if i % 3 != 2 {
                strich(ort(i as f64 * je, seite), ort((i + 1) as f64 * je, seite), 1.7);
            }
        }
    }
    let mut weit = 0.0;
    while weit <= lang + 0.1 {
        let ende = weit < 0.1 || weit > lang - 5.0;
        for (u, v) in if ende { [(-GASSE, 0.0), (0.0, GASSE)] } else { [(-GASSE, -GASSE + 0.6), (GASSE - 0.6, GASSE)] } {
            strich(ort(weit.min(lang), u), ort(weit.min(lang), v), 1.7);
        }
        weit += lang / ((lang / 10.0) as usize).max(1) as f64;
    }
    if let Some(q) = punkt(ort(lang, 0.0) + Vec3::new(0.0, 1.6, 0.0)) {
        wort(z, q[0], q[1], &text, 14.0, farbe, true);
    }
}

/// over the picture from the eye of the camera
pub fn zeichnen(ui: &mut Ui, w: i32, h: i32, s: &Spiel, sicht: &game::View, fov: f64) {
    if meiner(s).is_none() {
        return;
    }
    let e = ui.dp(100) as f64 / 100.0;
    let (sn, cs) = sincos(0.5 * fov);
    let (cx, cy) = (0.5 * w as f64, 0.5 * h as f64);
    let k = cy * cs / sn;
    let punkt = |q: Vec3| -> Option<[f64; 2]> {
        let d = q - sicht.eye;
        let z = d.dot(sicht.forward);
        (z > 0.5).then(|| [cx + d.dot(sicht.right()) * k / z, cy - d.dot(sicht.up) * k / z])
    };
    marke(&mut Stift { ui, e }, &punkt, s);
}

/// on the player's map: the two fields with their mines, dashed like the range's danger area, the ways out of them; where the next line would lie.
/// `punkt`: a place's on the map
pub fn karte(ui: &mut Ui, punkt: &dyn Fn([f64; 2]) -> [f64; 2], s: &Spiel, e: f64) {
    use game2_core::raeumbahn::{feld, HALB, PFLUG, SCHNUR, SPUREN, START, X, ZIEL};
    let fx = |v: f64| (v * 256.0) as i32;
    let mut linie = |a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32| {
        let (a, b) = (punkt(a), punkt(b));
        ui.draw_color(farbe);
        ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(breit * e));
    };
    let rot = 0xD0B8_3A28;
    for f in [PFLUG, SCHNUR] {
        let [x0, z0, x1, z1] = feld(f);
        for (a, b) in [([x0, z0], [x1, z0]), ([x1, z0], [x1, z1]), ([x1, z1], [x0, z1]), ([x0, z1], [x0, z0])] {
            for i in 0..5 {
                let q = |u: f64| [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
                linie(q(i as f64 / 5.0 + 0.03), q(i as f64 / 5.0 + 0.14), 1.6, rot);
            }
        }
    }
    let dunkel = 0xC04A_4438;
    for z in [START, ZIEL] {
        linie([X - HALB, z], [X + HALB, z], 2.0, dunkel);
    }
    for x in SPUREN {
        linie([x, START], [x, PFLUG[0]], 1.0, dunkel);
    }
    if let Some([a, b]) = meiner(s).filter(|p| p.fahrt.abs() < 0.3).and_then(|p| vorschau(p, &s.sim)) {
        linie([a.x, a.z], [b.x, b.z], 3.0, 0xE01E_7A34);
    }
}
