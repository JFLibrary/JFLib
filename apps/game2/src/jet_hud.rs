// jet_hud -- (Munster) what a jet's pilot sees in the middle of the picture, in the cockpit and outside (speed, height and throttle stand in the
// corner beside the plane: ecken.rs)
//
//   flying        the mark he leads with the mouse, where the nose points, where he is going, the horizon
//   weapons       the box round what is held and how far it is; for the gun where a target in the air has to be met; for a bomb without a target
//                 the line down to where it would fall
//   landing       where the airfield is; with the help on (B) gates along the glide path to the touch down point, how far beside it one is
//   warnings      the ground comes near, too slow, the gear, an engine, fire, the edge of the air

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Teil;
use game2_core::beschuss::Ziel;
use game2_core::flugplatz::{self, BAHN_B};
use game2_core::jet::Jet;
use game2_core::panzer::{Panzer, Platz, Stand, VORN};
use game2_core::spiel::Spiel;
use physics::math::clamp;
use physics::Vec3;

use crate::flug_hud::{horizont, nase, ziel_kasten};
use crate::hud::{komma, Blick, Griff, Hud, Warnung, GELB, GRUEN, HELL, LEISE, ROT};
use crate::texte::{fuell, t};

/// a number of tens of metres and the like
pub fn rund(v: f64, auf: f64) -> i64 {
    let n = v / auf;
    (if n < 0.0 { n - 0.5 } else { n + 0.5 }) as i64 * auf as i64
}

pub fn mitte(h: &mut Hud, s: &Spiel, p: &Panzer, st: &Stand, platz: Platz, b: &Blick) {
    let Some(j) = p.jet() else { return };
    let innen = platz != Platz::Kommandant;
    let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let ziele: Vec<Ziel> = s.gefecht.as_ref().map_or(Vec::new(), |g| g.ziele(&s.sim));
    let vorn = st.lage.rot.rotate(VORN);
    // ---- the horizon, the nose, the way it goes, over them the mark he leads
    if !j.boden {
        horizont(h, b);
        nase(h, b, vorn);
        if v.length() > 25.0 {
            if let Some(q) = b.richtung(v.normalize_or_zero()).filter(|q| b.drin(q)) {
                h.ring(q, 6.5, 1.8, LEISE);
                h.striche(&[([q[0] - 6.5, q[1]], [q[0] - 17.0, q[1]]), ([q[0] + 6.5, q[1]], [q[0] + 17.0, q[1]]), ([q[0], q[1] - 6.5], [q[0], q[1] - 13.0])], 1.8, LEISE);
            }
        }
    }
    if let Some(q) = b.richtung(j.ziel).filter(|q| b.drin(q)) {
        h.ring(q, 15.0, 2.0, HELL);
        h.punkt(q, 2.0, GELB);
    }
    if !p.waffen.is_empty() && !j.boden {
        waffe(h, b, s, p, &ziele, v);
    }
    if !j.boden && p.laderaum().is_some() {
        crate::abwurf_hud::marke(h, b, s, p);
    }
    if j.anflug || !j.boden && s.karte.is_some() {
        let ziel = p.fang.and_then(|(i, _)| ziele.get(i)).and_then(|z| b.punkt(z.wanne_mitte()));
        anflug(h, b, st.lage.pos, vorn, j, innen, ziel);
    }
}

/// what the weapon chosen needs to be seen
fn waffe(h: &mut Hud, b: &Blick, s: &Spiel, p: &Panzer, ziele: &[Ziel], v: Vec3) {
    let w = p.waffe();
    if w.rohrwaffe() {
        // ---- the gun: the cross at its bore; for what flies before it, where that has to be met
        let (m, r) = p.bohrung(&s.sim);
        let nah = ziele.iter().enumerate().filter(|(i, q)| *i != p.nr && q.luft && !q.wrack).map(|(_, q)| q).filter(|q| {
            let d = q.wanne_mitte() - m;
            d.length() < 1800.0 && d.dot(r) > 0.90 * d.length()
        });
        if let Some(q) = nah.min_by(|a, c| (a.wanne_mitte() - m).length().total_cmp(&(c.wanne_mitte() - m).length())) {
            let o = q.wanne_mitte();
            let mut treff = o;
            for _ in 0..4 {
                let zeit = (treff - m).length() / (w.v0 + v.dot(r)).max(200.0);
                // (its own speed goes with the shells: what counts is how the other moves against it)
                treff = o + q.tempo * zeit + Vec3::new(0.0, 4.9 * zeit * zeit, 0.0) - (v - r * v.dot(r)) * zeit;
            }
            if let Some(x) = b.punkt(treff).filter(|x| b.drin(x)) {
                let weit = (o - m).length();
                let farbe = if weit < 1000.0 { ROT } else { GELB };
                if let Some(q) = b.punkt(o).filter(|q| b.drin(q)) {
                    h.strich(q, x, 1.4, farbe);
                }
                h.ring(x, 10.0, 2.4, farbe);
                h.schild(x[0], x[1] + 16.0, &format!("{} m", rund(weit, 10.0)), farbe);
            }
        } else if let Some(o) = game2_core::beschuss::strahl(&s.sim, ziele, Some(p.nr), m, r, 1500.0) {
            // (or where it meets the ground)
            if let Some(x) = b.punkt(o.ort).filter(|x| b.drin(x)) {
                h.ring(x, 10.0, 2.0, GELB);
            }
        }
        return;
    }
    ziel_kasten(h, p, ziele, b);
    if w.gleitet && p.fang.is_none() {
        // ---- a bomb without a target: down to where it would fall
        if let Some(x) = p.bombe_faellt(&s.sim).and_then(|(ort, _)| b.punkt(ort)) {
            let von = b.richtung(v.normalize_or_zero()).unwrap_or(b.mitte());
            let y = [x[0], x[1].min(b.h - 130.0)];
            h.strich(von, y, 1.4, LEISE);
            if b.drin(&x) {
                h.ring(x, 13.0, 2.2, GELB);
                h.punkt(x, 2.4, GELB);
            } else {
                h.strich([y[0] - 10.0, y[1]], [y[0] + 10.0, y[1]], 2.4, GELB);
            }
        }
    }
}

/// the airfield: a pin over it; with the help the gates of the glide path and how far beside it one is
fn anflug(h: &mut Hud, b: &Blick, ort: Vec3, vorn: Vec3, j: &Jet, innen: bool, ziel: Option<[f64; 2]>) {
    let a = flugplatz::anflug(ort, vorn);
    let [weit, rechts, hoch] = a.ablage(ort);
    let platz = Vec3::new(flugplatz::BAHN_X, flugplatz::PLATZ_Y, 0.5 * (flugplatz::BAHN_Z[0] + flugplatz::BAHN_Z[1]));
    if !j.anflug {
        let km = (platz - ort).length() / 1000.0;
        if km > 1.5 {
            // (what one aims at goes first)
            let weg = |q: &[f64; 2]| ziel.is_none_or(|z| (z[0] - q[0]).abs() > 130.0 || (z[1] - q[1]).abs() > 90.0);
            if let Some(q) = b.punkt(platz + Vec3::new(0.0, 60.0, 0.0)).filter(|q| b.frei(q) && weg(q)) {
                h.nadel(q[0], q[1], HELL);
                h.schild(q[0], q[1] + 4.0, &fuell(&t("Flugplatz {} km"), &[komma(km, 1)]), HELL);
            }
        }
        return;
    }
    // ---- gates every 400 m, 60 m wide far out, as wide as the runway at its end
    let quer = a.hin.cross(Vec3::Y);
    let mut d = 400.0 * ((weit / 400.0) as i64 as f64).min(14.0);
    let nah = d;
    while d >= 400.0 {
        let m = a.gleitweg(d);
        let (br, ho) = (BAHN_B + 16.0 * (d / 5600.0), 9.0 + 14.0 * (d / 5600.0));
        let ecken = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| b.punkt(m + quer * (x * br) + Vec3::new(0.0, y * ho, 0.0)));
        if let [Some(p0), Some(p1), Some(p2), Some(p3)] = ecken {
            if [p0, p1, p2, p3].iter().any(|q| b.drin(q)) {
                h.striche(&[(p0, p1), (p1, p2), (p2, p3), (p3, p0)], if d == nah { 2.4 } else { 1.4 }, if d == nah { GRUEN } else { LEISE });
            }
        }
        d -= 400.0;
    }
    if let Some(q) = b.punkt(a.schwelle + a.hin * flugplatz::AUFSETZEN).filter(|q| b.drin(q) && weit > 250.0) {
        // (the place to touch down)
        h.kreuz(q, 5.0, 14.0);
    }
    // ---- beside the line, over the path: two needles under the middle
    let ([mx, my], r) = (b.mitte(), 34.0);
    let my = my + if innen { 0.21 } else { 0.25 } * b.h;
    h.ring([mx, my], r, 1.6, LEISE);
    let n = [clamp(-rechts / (0.065 * weit.max(500.0)), -1.0, 1.0), clamp(-hoch / (0.030 * weit.max(500.0)), -1.0, 1.0)];
    let farbe = if n[0].abs() < 0.3 && n[1].abs() < 0.4 { GRUEN } else { GELB };
    h.striche(&[([mx + n[0] * r * 0.9, my - r * 0.75], [mx + n[0] * r * 0.9, my + r * 0.75]), ([mx - r * 0.75, my - n[1] * r * 0.9], [mx + r * 0.75, my - n[1] * r * 0.9])], 2.4, farbe);
    h.schild(mx, my + r + 8.0, &fuell(&t("Bahn {}  ·  {} km"), &[String::from(a.nummer), komma(weit.max(0.0) / 1000.0, 1)]), farbe);
}

/// what he has to know now
pub fn warnung(s: &Spiel, p: &Panzer) -> Option<Warnung> {
    let j = p.jet()?;
    let sag = |text: &str, schlimm: bool| Some(Warnung { text: t(text), schlimm });
    let ueber = p.flug.as_ref().map_or(0.0, |f| f.ueber);
    // (two engines or four: how many are out)
    let motoren = || p.bau.module.iter().zip(&p.schaden.teile).filter(|(m, _)| m.teil == Teil::Motor);
    let (alle, aus) = (motoren().count(), motoren().filter(|(_, h)| **h <= 0.0).count());
    let w = &j.w;
    let sinkt = j.steigt < -2.0;
    if !j.boden && j.bis_boden < 3.6 && sinkt && !(j.fahrwerk > 0.5 && j.steigt > -9.0) {
        return sag("Hochziehen!", true);
    }
    if aus > 0 && aus == alle && !j.boden {
        return sag(if j.kabine.is_some() { "Alle Triebwerke aus! Gleiten und landen." } else if alle == 1 { "Triebwerk aus! Gleiten und landen, oder zweimal E." } else { "Beide Triebwerke aus! Gleiten und landen, oder zweimal E." }, true);
    }
    if !j.boden && p.teil(|t| t == Teil::Fluegel) <= 0.0 {
        return sag(if j.kabine.is_some() { "Flügel verloren!" } else { "Flügel verloren! Zweimal E: Schleudersitz." }, true);
    }
    if j.umkehr {
        return sag("Rand des Luftraums: Das Flugzeug dreht um.", false);
    }
    // (on its nozzle it stands in the air as it should)
    if !j.boden && j.senkrecht == 0.0 && j.grenze && j.tempo < w.anflug * 0.92 && ueber > 4.0 {
        return sag("Zu langsam! Schub geben, Nase senken.", true);
    }
    if !j.boden && j.raum.is_some_and(|r| p.lage(&s.sim).pos.y > r.decke - 60.0) {
        return sag("Höher geht es nicht.", false);
    }
    if !j.boden && ueber < 130.0 && j.tempo < 1.2 * w.anflug && sinkt && j.fahrwerk < 0.5 {
        return sag("Fahrwerk! Taste T.", true);
    }
    if aus > 1 {
        return Some(Warnung { text: fuell(&t("{} Triebwerke ausgefallen."), &[format!("{aus}")]), schlimm: false });
    }
    if aus == 1 {
        return sag("Ein Triebwerk ausgefallen.", false);
    }
    None
}

/// what the pilot does next on the ground, or while it hangs on its nozzle (keys and words for the plate at the bottom)
pub fn boden(p: &Panzer) -> Option<Vec<Griff>> {
    let j = p.jet()?;
    if j.senkrecht > 0.0 {
        return Some(match (j.schweben, j.boden) {
            (true, _) if j.senkrecht < 0.95 => alloc::vec![Griff::neu("", "", "Die Düse schwenkt nach unten …")],
            (true, true) => alloc::vec![Griff::neu("Leertaste", "B", "senkrecht steigen"), Griff::neu("V", "Y", "Düse nach hinten")],
            (true, false) => alloc::vec![Griff::neu("", "", "Es schwebt."), Griff::neu("V", "Y", "weiterfliegen")],
            (false, _) => alloc::vec![Griff::neu("", "", "Es nimmt Fahrt auf …")],
        });
    }
    if !j.boden {
        return None;
    }
    if p.flug.as_ref().map_or(0.0, |f| f.dreht) < 0.95 {
        let eins = p.bau.module.iter().filter(|m| m.teil == Teil::Motor).count() == 1;
        return Some(alloc::vec![Griff::neu("", "", if eins { "Das Triebwerk läuft hoch." } else { "Die Triebwerke laufen hoch." })]);
    }
    if j.tempo > j.w.abheben && j.hebel > 0.5 && j.ziel.y < 0.035 {
        return Some(alloc::vec![Griff::neu("maus", "RS", "hoch: abheben")]);
    }
    if j.tempo > 30.0 && j.hebel < 0.2 && j.schirm == 0.0 && j.schirm_da {
        return Some(alloc::vec![Griff::neu("V", "Y", "Bremsschirm"), Griff::neu("Leertaste", "B", "bremsen")]);
    }
    if j.tempo < 3.0 && j.hebel < 0.05 {
        return Some(alloc::vec![Griff::neu("W", "RT", "Schub"), Griff::neu("A D", "LS", "lenken"), Griff::neu("", "", "Die Startbahn liegt im Westen.")]);
    }
    None
}
