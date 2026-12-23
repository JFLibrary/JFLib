// wasser_hud -- (Munster, water) what the player of a vehicle that swims reads (ecken.rs draws it): whether it is ready for the water, how much of
// it stands in the hull, what the key does at the bank
//
//   zeilen    the rows in the vehicle's corner
//   hinweis   the hint at the bottom: before the water, in it, and once it is ready

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::panzer::{Panzer, Platz};
use game2_core::spiel::{Modus, Spiel};
use physics::math::sincos;
use physics::Vec3;

use crate::hud::{Griff, GELB, GRUEN, HELL, LEISE, ROT};
use crate::texte::{fuell, t};

/// a row: its text, its colour, a bar (0 .. 1), shorter words where the corner is narrow
pub type Zeile = (String, u32, Option<f64>, Option<String>);

/// so far from the bank the hint comes (m)
const NAH: f64 = 22.0;

/// ready or not, how full it is (only of a vehicle that swims)
pub fn zeilen(p: &Panzer) -> Vec<Zeile> {
    let mut v = Vec::new();
    if !p.bau.wasser.schwimmt() {
        return v;
    }
    let (s, w) = (&p.schwimmen, &p.wasser);
    let tief = w.tiefe > p.bau.wasser.watet - 0.1;
    v.push(if s.fertig() {
        (t("schwimmbereit"), GRUEN, None, None)
    } else if s.bereit {
        (t("wird schwimmbereit"), GELB, Some(s.stand), None)
    } else {
        (t("nicht schwimmbereit"), if tief { ROT } else { LEISE }, None, None)
    });
    let voll = w.rumpf.voll;
    if voll > 0.004 || tief {
        let zahl = [format!("{}", (voll * 100.0 + 0.5) as i64)];
        v.push((fuell(&t("Wasser im Rumpf {} %"), &zahl), if voll > 0.12 { ROT } else if voll > 0.03 { GELB } else { HELL }, Some(voll.min(1.0)), Some(fuell(&t("Wasser {} %"), &zahl))));
    }
    if !s.loecher.is_empty() {
        v.push((fuell(&t("{} Lecks im Rumpf"), &[format!("{}", s.loecher.len())]), GELB, None, None));
    }
    v
}

/// deeper water than it wades through, near the way it goes
fn vor_wasser(s: &Spiel, p: &Panzer) -> bool {
    let Some(k) = s.karte.as_ref() else { return false };
    let l = p.lage(&s.sim);
    let grenze = p.bau.wasser.watet - 0.2;
    (0..5).any(|i| {
        let (sn, cs) = sincos(0.35 * (i as f64 - 2.0));
        [0.5, 1.0].iter().any(|t| {
            let q = l.transform_point(Vec3::new(sn, 0.0, cs) * (p.bau.halb.z + t * NAH));
            k.gelaende.wasser(q.x, q.z) > grenze
        })
    })
}

/// what the key does now
pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    let p = s.panzer().filter(|p| s.modus == Modus::ImPanzer && p.bau.wasser.schwimmt() && !p.zerstoert() && p.platz != Platz::Richtschuetze)?;
    let w = &p.schwimmen;
    let tief = p.wasser.tiefe > p.bau.wasser.watet;
    if !w.bereit {
        return (tief || vor_wasser(s, p)).then(|| alloc::vec![Griff::neu("Z", "Y", "schwimmbereit machen")]);
    }
    if !w.fertig() {
        return Some(alloc::vec![Griff::wort(t(if tief { "Wird schwimmbereit …" } else { "Wird schwimmbereit: noch nicht ins Wasser fahren." }))]);
    }
    // (out of it again: the vane hides the road)
    (p.wasser.tiefe <= 0.0 && !vor_wasser(s, p)).then(|| alloc::vec![Griff::neu("Z", "Y", "wieder fahrbereit machen")])
}
