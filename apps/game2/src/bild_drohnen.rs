// bild_drohnen -- (Munster) the small drones that are set up (game2_core drohnenkiste.rs): each stand with its drone, the open box beside it, drawn
// as the loads are (bild_ladung.rs); and the outline of a place before it is set up

use alloc::vec::Vec;

use game2_core::drohnenkiste::{Arbeit, ARTEN, AUFBAU};
use game2_core::spiel::Spiel;
use physics::Vec3;

use crate::bild_ladung::Lage;
use crate::hud::{Blick, Hud, Schrift, GRUEN, HELL, ROT};
use crate::texte::t;

/// the models in the order of `stand`'s numbers: the stands, then the open boxes (their names without munster_)
pub fn modelle() -> Vec<alloc::string::String> {
    ARTEN.iter().map(|a| a.bau.into()).chain(ARTEN.iter().map(|a| alloc::format!("drohnenkiste_{}_offen", a.art))).collect()
}

pub fn stand(s: &Spiel) -> Vec<Lage> {
    s.drohnen.plaetze.iter().flat_map(|p| [(p.art as u8, Some(p.lage), false), ((ARTEN.len() + p.art) as u8, Some(p.offen), false)]).collect()
}

/// the outline on the ground: green where the drone can be set up, red where not and why; while it is done, how far that is
pub fn umriss(h: &mut Hud, s: &Spiel, b: &Blick) {
    let [mx, my] = b.mitte();
    if let Some((was, rest)) = s.drohnen.arbeit {
        let (weit, breit) = (1.0 - (rest / AUFBAU).clamp(0.0, 1.0), 220.0);
        let y = my + 0.26 * b.h;
        h.linie([mx - 0.5 * breit, y], [mx + 0.5 * breit, y], 7.0, 0x9010_1410);
        h.linie([mx - 0.5 * breit, y], [mx + (weit - 0.5) * breit, y], 5.0, GRUEN);
        h.text(mx, y - 30.0, &t(if was == Arbeit::Aufstellen { "Drohne aufstellen" } else { "Drohne einpacken" }), Schrift::neu(15.0, HELL).mitte().rand());
    }
    let Some(v) = &s.drohnen.vorschau else { return };
    let farbe = if v.warum.is_some() { ROT } else { GRUEN };
    // (in short pieces: a corner behind the eye takes only its piece away)
    let mut strich = |a: Vec3, c: Vec3, dick: f64| {
        const N: usize = 8;
        let p: Vec<_> = (0..=N).map(|k| b.punkt(a.lerp(c, k as f64 / N as f64))).collect();
        for w in p.windows(2) {
            if let [Some(a), Some(c)] = w {
                h.linie(*a, *c, dick, farbe);
            }
        }
    };
    let e = v.ecken;
    for k in 0..4 {
        strich(e[k], e[(k + 1) % 4], 3.0);
    }
    // ---- an arrow: where the drone's nose will be
    let vorn = (e[2] + e[3]) * 0.5;
    let hinten = (e[0] + e[1]) * 0.5;
    let (d, q) = (vorn - hinten, (e[1] - e[0]).normalize_or_zero());
    let spitze = hinten + d * 0.86;
    strich(hinten + d * 0.30, spitze, 3.0);
    for z in [-1.0, 1.0] {
        strich(spitze, spitze - d.normalize_or_zero() * 0.28 + q * (0.20 * z), 3.0);
    }
    if let Some(w) = v.warum {
        h.text(mx, my + 0.26 * b.h, &t(w), Schrift::neu(15.0, HELL).mitte().rand());
    }
}
