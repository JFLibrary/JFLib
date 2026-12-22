// kran_hud -- (Munster) what a crane's operator has to know (game2_core::kran::Kranstand)
//
//   mitte     in the picture: the ring on the ground under the hook or the load, a line down to it, the marks at the load that could be slung
//   ecke      bottom right: how heavy, how far out, how much of what the crane may lift there; the boom, the hook over the ground
//   hinweis   the one hint at the bottom: the next step
//   tasten    the keys of its seats

use alloc::format;
use alloc::vec::Vec;

use game2_core::kran::Kranstand;
use game2_core::panzer::{Panzer, Platz};
use game2_core::spiel::{Modus, Spiel};
use physics::math::sincos;
use physics::Vec3;

use crate::hud::{blass, komma, Blick, Griff, Hud, Schrift, GELB, GRUEN, HELL, LEISE, OL, ROT};
use crate::texte::{fuell, t};

/// the player's crane, where he does not only drive it
pub fn stand(s: &Spiel) -> Option<Kranstand> {
    let g = s.gefecht.as_ref().filter(|_| s.modus == Modus::ImPanzer)?;
    let p = g.mein().filter(|p| p.bau.kran.is_some() && !p.zerstoert())?;
    (p.platz != Platz::Fahrer || p.kran_haelt()).then(|| g.kranstand(&s.sim, g.mein)).flatten()
}

fn farbe(anteil: f64) -> u32 {
    if anteil > 0.98 { ROT } else if anteil > 0.80 { GELB } else { GRUEN }
}

pub fn mitte(h: &mut Hud, s: &Spiel, p: &Panzer, b: &Blick) {
    let Some(k) = stand(s).filter(|k| k.hoch >= 1.0 && p.platz != Platz::Fahrer) else { return };
    // ---- the place under it: a ring on the ground with a cross, the plumb line down to it
    let f = if k.last.is_some() { farbe(k.anteil) } else { HELL };
    let kreis = |r: f64, n: usize| -> Vec<Option<[f64; 2]>> {
        (0..=n).map(|i| {
            let (sn, cs) = sincos(core::f64::consts::TAU * i as f64 / n as f64);
            b.punkt(k.lot + Vec3::new(r * cs, 0.04, r * sn))
        }).collect()
    };
    let mut v = Vec::new();
    for w in kreis(0.45, 28).windows(2) {
        if let [Some(a), Some(c)] = w {
            v.push((*a, *c));
        }
    }
    for d in [Vec3::X, Vec3::Z] {
        if let (Some(a), Some(c)) = (b.punkt(k.lot - d * 0.7), b.punkt(k.lot + d * 0.7)) {
            v.push((a, c));
        }
    }
    h.striche(&v, 4.6, 0x9014_170F);
    h.striche(&v, 2.4, f);
    if k.ueber > 0.35 {
        // (in dashes: where the hook is one sees, where it would come down one does not)
        let n = 10;
        let mut l = Vec::new();
        for i in 0..n {
            let q = |x: f64| b.punkt(k.lot + (k.haken - k.lot) * (x / f64::from(n)));
            if let (Some(a), Some(c)) = (q(f64::from(i)), q(f64::from(i) + 0.55)) {
                l.push((a, c));
            }
        }
        h.striche(&l, 1.6, blass(f, 0.75));
        if let Some(q) = b.punkt(k.lot).filter(|q| b.frei(q)) {
            h.text(q[0] + 22.0, q[1] + 6.0, &format!("{} m", komma(k.ueber, 1)), Schrift::neu(17.0, HELL).fett().rand());
        }
    }
    // ---- what could be slung: four marks about it
    if let Some(g) = k.greift.filter(|g| g.neben < 5.0) {
        if let Some(q) = b.punkt(g.mitte).filter(|q| b.drin(q)) {
            h.kasten(q, 15.0, 0.45, 2.4, if g.passt { GRUEN } else { GELB });
        }
    }
}

pub fn ecke(h: &mut Hud, s: &Spiel) -> bool {
    let Some(k) = stand(s) else { return false };
    let m = h.m;
    let (b, hoch) = (if m.klein { 330.0 } else { 372.0 }, 218.0);
    let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
    h.platte(x, y, b, hoch, OL, 0.8);
    let f = farbe(k.anteil);
    h.rechteck(x + b - 5.0, y, 5.0, hoch, if k.hoch < 1.0 { LEISE } else { f });
    let name = k.last.map_or_else(|| t("Kran"), |l| t(l.0));
    let lage = if k.packt { "packt ein" } else if k.hoch >= 1.0 { "steht fest" } else if k.stuetzt { "stützt sich ab" } else if k.hoch > 0.0 { "senkt sich" } else { "nicht abgestützt" };
    let lb = h.text(x + b - 22.0, y + 32.0, &t(lage), Schrift::neu(16.0, if k.hoch >= 1.0 { GRUEN } else { GELB }).rechts());
    h.text_in(x + 22.0, y + 32.0, &name, b - 60.0 - lb, Schrift::neu(19.0, HELL).fett());
    h.leiste(x + 14.0, y + 44.0, b - 34.0);
    // ---- the load against what it may be
    let tonnen = |kg: f64| format!("{} t", komma(kg / 1000.0, if kg < 9_950.0 { 2 } else { 1 }));
    let prozent = format!("{} %", (k.anteil * 100.0 + 0.5) as i64);
    let gross = Schrift::neu(40.0, HELL).fett();
    h.stumm(x + 22.0, y + 86.0, &tonnen(k.gewicht), gross);
    h.stumm(x + b - 22.0, y + 86.0, &prozent, Schrift { farbe: if k.gewicht > 0.0 { f } else { LEISE }, ..gross }.rechts());
    let darf = fuell(&t("höchstens {}"), &[tonnen(k.traegt)]);
    h.stumm(x + 22.0, y + 108.0, &darf, Schrift::neu(16.0, LEISE));
    let aus = t("ausgelastet");
    h.stumm(x + b - 22.0, y + 108.0, &aus, Schrift::neu(16.0, LEISE).rechts());
    h.balken(x + 22.0, y + 118.0, b - 46.0, 7.0, k.anteil.min(1.0), f);
    let feld = [h.px(x + 22.0), h.px(y + 50.0), h.px(b - 46.0), h.px(76.0)];
    h.sage(feld, &format!("{}, {darf}, {prozent} {aus}", tonnen(k.gewicht)));
    // ---- how it stands
    let grad = (k.winkel.to_degrees() + 0.5) as i64;
    let zeilen = [
        (t("Ausladung"), format!("{} m", komma(k.weit, 1))),
        (t("Ausleger"), format!("{} m, {grad}°", komma(k.lang, 1))),
        (t(if k.last.is_some() { "Last über Grund" } else { "Haken über Grund" }), format!("{} m", komma(k.ueber, 1))),
    ];
    for (i, (was, wert)) in zeilen.iter().enumerate() {
        let zy = y + 152.0 + 25.0 * i as f64;
        let zb = h.text(x + b - 22.0, zy, wert, Schrift::neu(18.0, HELL).fett().rechts());
        h.text_in(x + 22.0, zy, was, b - 60.0 - zb, Schrift::neu(16.0, LEISE));
    }
    true
}

pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    let p = s.panzer().filter(|p| s.modus == Modus::ImPanzer && p.bau.kran.is_some())?;
    let k = stand(s)?;
    let wort = |x: &str| Griff::wort(t(x));
    if p.platz == Platz::Fahrer {
        return Some(alloc::vec![wort(if k.last.is_some() { "Am Haken hängt eine Last." } else { "Der Kran ist abgestützt." }), Griff::neu("F2", "X", "zum Kran"), Griff::neu("B", "RS_drücken", "einpacken")]);
    }
    if k.packt || k.hoch < 1.0 && (k.stuetzt || k.hoch > 0.0) {
        return None;
    }
    if k.hoch == 0.0 {
        return (p.platz == Platz::Richtschuetze || p.kran_haelt()).then(|| alloc::vec![Griff::neu("B", "RS_drücken", "Stützen ausfahren")]);
    }
    if let Some((_, frei)) = k.last {
        return Some(if frei && k.ueber > 0.05 {
            alloc::vec![Griff::neu("A D", "LS_quer", "drehen"), Griff::neu("W S", "LS_hoch", "Ausleger"), Griff::neu("Umschalt", "LB", "absetzen")]
        } else if frei {
            alloc::vec![Griff::neu("Umschalt", "LB", "absetzen"), Griff::neu("V", "Y", "lösen")]
        } else {
            alloc::vec![Griff::neu("Leertaste", "B", "anheben"), Griff::neu("V", "Y", "lösen")]
        });
    }
    let g = k.greift?;
    let mut v = alloc::vec![Griff::wort(format!("{}, {} t", t(g.name), komma(g.masse / 1000.0, if g.masse < 9_950.0 { 2 } else { 1 })))];
    if g.passt {
        v.push(Griff::neu("V", "Y", "anschlagen"));
    } else if g.neben > 0.7 {
        v.push(Griff::wort(fuell(&t("Haken noch {} m daneben"), &[komma(g.neben, 1)])));
    } else if g.darueber > 0.0 {
        v.push(Griff::neu("Umschalt", "LB", "Haken senken"));
    } else {
        return None;
    }
    Some(v)
}

/// the first keys of a seat at the crane, all of them
pub fn tasten(p: &Panzer) -> (&'static str, Vec<Griff>, Vec<Griff>) {
    let steht = p.kran.as_ref().is_some_and(|k| k.bereit());
    let stuetzen = |w: &str| Griff::neu("B", "RS_drücken", w);
    if !steht {
        let v = alloc::vec![stuetzen("Stützen ausfahren")];
        return (" faehrt", v.clone(), v);
    }
    let mut kurz = alloc::vec![Griff::neu("A D", "LS_quer", "drehen"), Griff::neu("W S", "LS_hoch", "Ausleger heben, senken"), Griff::neu("maus-l maus-r", "RT LT", "aus-, einfahren"), Griff::neu("Leertaste Umschalt", "B LB", "Haken hoch, tief")];
    kurz.push(Griff::neu("V", "Y", if p.kran.as_ref().is_some_and(|k| k.last.is_some()) { "Last lösen" } else { "Last anschlagen" }));
    let mut alle = kurz.clone();
    alle.extend([Griff::neu("1 2", "kreuz-h", "Last drehen"), stuetzen("einpacken"), Griff::wort(t("Nah am Kran hebt er viel, weit draußen wenig."))]);
    (" kran", kurz, alle)
}
