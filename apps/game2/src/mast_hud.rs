// mast_hud -- (Munster) the display of a scout car's observation head (game2_core's mast.rs)
//
//   mitte    the observer's screen: a cross with the distance and the magnification, the day's or the thermal picture, on the left how far the
//            mast is out, over the vehicles made out their names (the screen's housing is visier.rs's)
//   stand    the row in the vehicle's corner while the mast is out, at every seat
//   rat      the hint at the bottom for who wants to drive with the mast out

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::fernglas::rund;
use game2_core::mast::STUFEN;
use game2_core::panzer::Panzer;
use game2_core::spiel::Spiel;
use physics::Vec3;

use crate::hud::{blass, komma, Blick, Griff, Hud, Schrift, GELB, ROT};
use crate::texte::{fuell, t};
use crate::visier::SCHIRMGRUEN;

pub fn mitte(h: &mut Hud, s: &Spiel, p: &Panzer, b: &Blick) {
    let Some(m) = &p.mast else { return };
    let [cx, cy] = b.mitte();
    // ---- the head is shot away: a dark screen
    if !p.kopf_ganz() {
        h.rechteck(0.5 * b.w - 0.67 * b.h, 0.05 * b.h, 1.34 * b.h, 0.90 * b.h, 0xF207_0A08);
        h.text(cx, cy, &t("Kein Bild: Der Kopf ist zerstört."), Schrift::neu(28.0, ROT).fett().mitte());
        return;
    }
    // ---- a cross open in the middle, a corner on each side of what is measured
    let mut v = Vec::new();
    for q in [-1.0, 1.0] {
        v.push(([cx + q * 22.0, cy], [cx + q * 120.0, cy]));
        v.push(([cx, cy + q * 22.0], [cx, cy + q * 78.0]));
        for k in [60.0, 120.0] {
            v.push(([cx + q * k, cy - 6.0], [cx + q * k, cy + 6.0]));
        }
        for r in [-1.0, 1.0] {
            let (x, y) = (cx + q * 200.0, cy + r * 130.0);
            v.push(([x, y], [x - q * 34.0, y]));
            v.push(([x, y], [x, y - r * 34.0]));
        }
    }
    h.striche(&v, 1.8, SCHIRMGRUEN);
    h.punkt([cx, cy], 2.2, SCHIRMGRUEN);
    let zahl = m.weite.map_or(String::from("– – –"), |x| format!("{} m", rund(x)));
    h.text(cx + 82.0, cy + 66.0, &zahl, Schrift::neu(28.0, SCHIRMGRUEN).fett().rand());
    h.text(cx + 82.0, cy + 90.0, &format!("{}×  ·  {}", STUFEN[m.stufe] as i64, t(if m.waerme { "Wärmebild" } else { "Tagbild" })), Schrift::neu(17.0, SCHIRMGRUEN).rand());
    // ---- how far the mast is out, beside the screen's left edge
    let (x, y0, y1) = (cx - 0.56 * b.h, cy + 0.24 * b.h, cy - 0.10 * b.h);
    let da = p.mast_aus();
    let oben = y0 + (y1 - y0) * da;
    h.striche(&[([x, y0], [x, y1]), ([x - 8.0, y0], [x + 8.0, y0]), ([x - 8.0, y1], [x + 8.0, y1])], 1.6, blass(SCHIRMGRUEN, 0.6));
    if da > 0.01 {
        h.linie([x, y0], [x, oben], 5.0, SCHIRMGRUEN);
    }
    h.striche(&[([x - 9.0, oben], [x + 9.0, oben])], 3.0, SCHIRMGRUEN);
    let hoch = p.bau.mast.map_or(0.0, |k| p.gelenke[k.hub]) + p.bau.gelenke.iter().zip(&p.gelenke).filter(|(g, _)| p.bau.mast.is_some_and(|k| g.wie == Some(k.hub))).map(|(_, w)| *w).sum::<f64>();
    h.text(x, y0 + 26.0, &fuell(&t("Mast {} m"), &[komma(hoch, 1)]), Schrift::neu(16.0, SCHIRMGRUEN).mitte().rand());
    // ---- the vehicles made out: an angle over each, its name
    let Some(g) = &s.gefecht else { return };
    for q in m.erkannt().filter_map(|i| g.panzer.get(i)) {
        let l = q.lage(&s.sim);
        let turm = q.als_ziel(&s.sim).turm_mitte();
        let o = Vec3::new(turm.x, turm.y.max(l.pos.y + 2.0 * q.bau.halb.y) + 1.0, turm.z);
        let Some([x, y]) = b.punkt(o).filter(|o| b.drin(o)) else { continue };
        let y = y - 10.0;
        h.striche(&[([x - 9.0, y - 9.0], [x, y]), ([x + 9.0, y - 9.0], [x, y])], 2.6, GELB);
        h.text(x, y - 18.0, &t(q.bau.art.name()), Schrift::neu(17.0, GELB).fett().mitte().rand());
    }
}

/// how it is with the mast (its words, how far it is out); None: it is in, or there is none
pub fn stand(p: &Panzer) -> Option<(String, f64)> {
    let da = p.mast_aus();
    if !p.mast_haelt() {
        return None;
    }
    let m = p.mast.as_ref()?;
    Some((t(if da > 0.99 { "Mast draußen" } else if m.gewollt { "Mast fährt aus" } else { "Mast fährt ein" }), da))
}

/// who drives with the mast out is told why it goes no faster
pub fn rat(p: &Panzer) -> Option<Vec<Griff>> {
    let m = p.mast.as_ref()?;
    (m.gewollt && p.fahrt.abs() > 0.6 && !m.selbst).then(|| alloc::vec![Griff::wort(t("Mit dem Mast draußen nur im Schritt.")), Griff::neu("B", "kreuz-h", "Mast einfahren")])
}
