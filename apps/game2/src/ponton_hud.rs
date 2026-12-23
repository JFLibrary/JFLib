// ponton_hud -- (Munster, water) what the player of a link of a floating bridge reads and sees (ecken.rs draws it): the line above the bottom, the
// row he belongs to in the corner, the gap to the next link in the picture
//
//   hinweis   the hint at the bottom: what the keys do now, what is missing
//   ecke      the corner on the right: the row from above, what stands on it, how far its road is over the water
//   marke     from the two ends of one's own link to the ones they would couple to, with the metres between
//   reihe     what the corner shows, also for the tests

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::brueckenbau::Schritt;
use game2_core::panzer::{Panzer, Platz};
use game2_core::schwimmbruecke::{Lage, NAH};
use game2_core::spiel::Spiel;
use physics::Vec3;

use crate::hud::{komma, Blick, Griff, Hud, Schrift, GELB, GRUEN, HELL, LEISE, OL, ROT};
use crate::texte::{fuell, t};

const DUNKEL: u32 = 0x7000_0000;
/// a link with less water under the edge of its road (m) is loaded hard, with less than the second it goes under
const KNAPP: [f64; 2] = [0.45, 0.20];

/// the player's vehicle, if it is a link or a boat and no wreck
fn meiner(s: &Spiel) -> Option<&Panzer> {
    s.panzer().filter(|p| p.ponton.is_some() && !p.zerstoert() && p.platz != Platz::Richtschuetze)
}

/// what the crew does that drives his link
fn tut(p: Schritt) -> Option<&'static str> {
    Some(match p {
        Schritt::Nichts | Schritt::Liegt => return None,
        Schritt::Land(_) => "Die Besatzung fährt zur Rampe",
        Schritt::Hinein => "Die Besatzung fährt ins Wasser",
        Schritt::Hin | Schritt::Warten => "Die Besatzung wartet auf das Glied davor",
        Schritt::Platz => "Die Besatzung legt das Glied an",
        Schritt::Weg | Schritt::Hinaus => "Die Besatzung fährt zurück zur Rampe",
        Schritt::Heim(_) => "Die Besatzung fährt zum Abstellplatz",
    })
}

/// a crew of the ribbon bridges at work: what it does, how one takes over
fn faehrt_selbst(s: &Spiel) -> Option<Vec<Griff>> {
    let g = s.gefecht.as_ref()?;
    let ab = g.faehrt_faehre(g.mein)?;
    Some(alloc::vec![Griff::wort(t(if ab { "Die Besatzung baut die Fähre ab" } else { "Die Besatzung baut die Fähre" })), Griff::neu("W A S D", "LS", "selbst fahren")])
}

/// the order the crews of the ribbon bridges wait for
fn faehre(s: &Spiel) -> Option<Griff> {
    let g = s.gefecht.as_ref()?;
    match g.schwimm.faehren.first() {
        None => Some(Griff::neu("1", "", "Fähre bauen lassen")),
        Some(f) if f.fertig => Some(Griff::neu("2", "", "Fähre abbauen lassen")),
        Some(_) => None,
    }
}

/// in a lorry that carries a bay of a ribbon bridge: off with it, up with it, what is missing
fn am_laster(s: &Spiel) -> Option<Vec<Griff>> {
    let p = s.panzer().filter(|p| p.bau.ladegestell.is_some() && !p.zerstoert() && p.platz != Platz::Richtschuetze)?;
    let g = s.gefecht.as_ref()?;
    if let Some(v) = faehrt_selbst(s) {
        return Some(v);
    }
    if let Some(x) = g.schwimm.gleiten.iter().find(|x| x.laster == g.mein) {
        return Some(alloc::vec![Griff::wort(t(if x.faltet() { "Das Glied faltet sich, dann zieht die Winde es herauf …" } else if x.auf { "Die Winde zieht das Glied herauf …" } else { "Das Glied gleitet ins Wasser …" }))]);
    }
    if g.traegt_glied(g.mein).is_some() {
        if g.wurf_bereit(&s.sim, g.mein) {
            return Some(alloc::vec![Griff::neu("B", "", "Glied abladen")]);
        }
        let selbst = Griff::wort(t(if p.wasser.tiefe > 0.0 { "Rückwärts weiter ins Wasser" } else { "selbst: rückwärts die Rampe hinunter" }));
        return (p.fahrt.abs() < 0.3).then(|| faehre(s).into_iter().chain([selbst]).collect());
    }
    match g.holbar(&s.sim, g.mein) {
        Some((_, _, w, _)) if w > game2_core::faltbruecke::GERADE => Some(alloc::vec![Griff::wort(t("Gerade mit dem Heck davor stellen."))]),
        Some((_, d, ..)) if d > game2_core::faltbruecke::NAH => Some(alloc::vec![Griff::wort(fuell(&t("Mit dem Heck noch {} m heran"), &[komma((d - game2_core::faltbruecke::NAH).max(0.1), 1)]))]),
        Some(_) => Some(alloc::vec![Griff::neu("B", "", "Glied aufladen")]),
        None if p.fahrt.abs() < 0.3 => faehre(s).filter(|_| g.schwimm.faehren.iter().any(|f| f.fertig)).map(|x| alloc::vec![x]),
        None => None,
    }
}

/// what the keys do now, what is missing
pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    if let Some(v) = am_laster(s) {
        return Some(v);
    }
    let p = meiner(s)?;
    let g = s.gefecht.as_ref()?;
    let boot = p.bau.ponton.as_ref().is_some_and(|a| a.boot);
    if boot {
        if let Some(v) = faehrt_selbst(s) {
            return Some(v);
        }
        if !p.ponton.as_ref()?.schwimmt {
            return None;
        }
    }
    let q = p.ponton.as_ref()?;
    if let Some(z) = tut(q.schritt) {
        return Some(alloc::vec![Griff::wort(t(z)), Griff::neu("W A S D", "LS", "selbst fahren")]);
    }
    if !q.schwimmt {
        // (on its place, standing: the crews can go)
        let steht = p.fahrt.abs() < 0.3 && p.wasser.tiefe <= 0.0;
        return (steht && g.schwimm.plan.is_none()).then(|| alloc::vec![Griff::neu("1", "", "Brücke bauen lassen"), Griff::wort(t("selbst: über die Rampe ins Wasser"))]);
    }
    // (a boat has nothing to unfold)
    if !q.offen && !boot {
        return Some(if q.aus { alloc::vec![Griff::wort(t("Die Schwimmkörper klappen aus …"))] } else { alloc::vec![Griff::neu("B", "", "Schwimmkörper ausklappen")] });
    }
    if !q.aus && !boot {
        return Some(alloc::vec![Griff::wort(t("Die Schwimmkörper klappen ein …"))]);
    }
    let mut v = Vec::new();
    // (a boat: the row of the link it holds)
    let haelt = if boot { g.geschoben(g.mein) } else { Some(g.mein) };
    match g.kandidat(&s.sim, g.mein).map(|k| k.2) {
        Some(Lage::Bereit) => v.push(Griff::neu("V", "Y", if haelt.is_none() { "Glied fassen" } else { "koppeln" })),
        Some(Lage::Weit(w)) => v.push(Griff::wort(fuell(&t("Zum Koppeln noch {} m heran"), &[komma((w - NAH).max(0.1), 1)]))),
        Some(Lage::Schraeg(w)) => v.push(Griff::wort(fuell(&t("Zum Koppeln gerade legen: {} Grad schief"), &[format!("{w:.0}")]))),
        Some(Lage::Verkehrt) => v.push(Griff::wort(t("Der Bug muss in dieselbe Richtung zeigen."))),
        None => {}
    }
    let Some(haelt) = haelt else {
        if v.is_empty() {
            v.extend(faehre(s));
        }
        return (!v.is_empty()).then_some(v);
    };
    let reihe = g.reihe(haelt);
    let glied = |k: usize| g.panzer[k].ponton.as_ref();
    if reihe.iter().any(|x| glied(x.0).is_some_and(|q| q.rampen.iter().any(|r| r.soll && !r.angehoben))) {
        v.push(Griff::neu("T", "LS_drücken", "Rampen heben"));
    } else {
        let (a, b) = (reihe[0], reihe[reihe.len() - 1]);
        if [a, (b.0, 1 - b.1)].iter().any(|&(k, e)| g.rampe_reicht(&s.sim, k, e)) {
            v.push(Griff::neu("T", "LS_drücken", "Rampen ans Ufer legen"));
        }
    }
    (!v.is_empty()).then_some(v)
}

/// a link in the corner's row
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glied {
    pub mein: bool,
    /// ramps hang at its end on the left, on the right (on the ground: true)
    pub rampe: [Option<bool>; 2],
    pub last: f64,
    pub frei: f64,
}

/// the row he belongs to from one end to the other, as it lies before him: with the river's far bank on the right
pub fn reihe(s: &Spiel) -> Option<Vec<Glied>> {
    let p = meiner(s)?;
    if !p.ponton.as_ref()?.offen {
        return None;
    }
    let g = s.gefecht.as_ref()?;
    // (a boat: the link it holds is his)
    let mein = if p.bau.ponton.as_ref()?.boot { g.geschoben(g.mein)? } else { g.mein };
    let r = g.reihe(mein);
    let mut v: Vec<Glied> = r
        .iter()
        .filter_map(|&(k, links)| {
            let q = g.panzer[k].ponton.as_ref()?;
            let an = |e: usize| (q.rampen[e].soll && q.rampen[e].ausgelegt()).then(|| q.rampen[e].liegt());
            Some(Glied { mein: k == mein, rampe: [an(links), an(1 - links)], last: q.last, frei: q.frei })
        })
        .collect();
    // (west on the left, north on the left)
    let ort = |k: usize| g.panzer[k].lage(&s.sim).pos;
    let (a, b) = (ort(r[0].0), ort(r[r.len() - 1].0));
    if a.x + a.z > b.x + b.z {
        v.reverse();
        for x in &mut v {
            x.rampe.swap(0, 1);
        }
    }
    Some(v)
}

/// how it stands with a road so far over the water
fn farbe(frei: f64) -> u32 {
    if frei < KNAPP[1] {
        ROT
    } else if frei < KNAPP[0] {
        GELB
    } else {
        GRUEN
    }
}

/// the corner on the right, where others have their weapons -> whether there is something to show
pub fn ecke(h: &mut Hud, s: &Spiel) -> bool {
    let Some(v) = reihe(s) else { return false };
    let Some(ich) = v.iter().position(|x| x.mein) else { return false };
    let m = h.m;
    let (b, hoch) = (if m.klein { 300.0 } else { 336.0 }, 148.0);
    let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
    h.platte(x, y, b, hoch, OL, 0.8);
    let last: f64 = v.iter().map(|q| q.last).sum();
    let tief = v.iter().map(|q| q.frei).fold(f64::INFINITY, f64::min);
    let farb = farbe(tief);
    h.rechteck(x + b - 5.0, y, 5.0, hoch, farb);
    // ---- what it is
    let titel = match v.len() {
        1 => t("Ein Glied"),
        n => fuell(&t("Glied {} von {}"), &[format!("{}", ich + 1), format!("{n}")]),
    };
    let f = Schrift::neu(19.0, HELL).fett();
    h.stumm(x + 22.0, y + 32.0, &titel, f);
    let tonnen = format!("{} t", komma(last / 1000.0, 1));
    h.stumm(x + b - 22.0, y + 32.0, &tonnen, Schrift::neu(19.0, if last > 300.0 { HELL } else { LEISE }).rechts());
    // ---- the row from above, its links as wide as there is room for
    let platz = b - 44.0;
    let n = v.len() as f64;
    let rampe = 16.0;
    let je = ((platz - 2.0 * rampe) / n).min(46.0);
    let mut u = x + 22.0 + 0.5 * (platz - je * n);
    for q in &v {
        for (seite, r) in q.rampe.iter().enumerate() {
            if let Some(liegt) = r {
                let a = if seite == 0 { u - rampe } else { u + je };
                h.rechteck(a, y + 60.0, rampe - 2.0, 16.0, if *liegt { HELL } else { LEISE });
            }
        }
        h.rechteck(u + 1.0, y + 48.0, je - 2.0, 40.0, 0xB0_10_14_18);
        // (what stands on it fills it, its edge says how deep it lies)
        let voll = (q.last / 55_000.0).clamp(0.0, 1.0) * 36.0;
        h.rechteck(u + 3.0, y + 86.0 - voll, je - 6.0, voll, farbe(q.frei) & 0x00FF_FFFF | 0x9000_0000);
        let rand = if q.mein { HELL } else { farbe(q.frei) };
        let dick = if q.mein { 2.5 } else { 1.5 };
        for (a, c) in [([0.0, 0.0], [1.0, 0.0]), ([1.0, 0.0], [1.0, 1.0]), ([1.0, 1.0], [0.0, 1.0]), ([0.0, 1.0], [0.0, 0.0])] {
            let e = |z: [f64; 2]| [u + 2.0 + z[0] * (je - 4.0), y + 49.0 + z[1] * 38.0];
            h.linie(e(a), e(c), dick, rand);
        }
        u += je;
    }
    // ---- the deepest road
    let wort = if tief <= 0.0 { t("Wasser läuft über das Deck!") } else { fuell(&t("Fahrbahn {} m über dem Wasser"), &[komma(tief, 2)]) };
    let nf = h.passend(&wort, platz, Schrift::neu(18.0, if farb == GRUEN { LEISE } else { farb }));
    h.stumm(x + 22.0, y + 122.0, &wort, nf);
    let feld = [h.px(x), h.px(y), h.px(b), h.px(hoch)];
    h.sage(feld, &format!("{titel}  ·  {tonnen}  ·  {wort}"));
    true
}

/// from the ends of his link to the ones they would couple to: green, V couples; yellow, something is missing
pub fn marke(h: &mut Hud, s: &Spiel, blick: &Blick) {
    let Some(p) = meiner(s) else { return };
    let Some(g) = s.gefecht.as_ref() else { return };
    if p.ponton.as_ref().is_none_or(|q| q.schritt.an()) {
        return;
    }
    let Some((a, b, lage)) = g.kandidat(&s.sim, g.mein) else { return };
    // (the two corners of each end's road)
    let ecken = |(k, e): (usize, usize)| -> Option<[Vec3; 2]> {
        let p = &g.panzer[k];
        let a = p.bau.ponton.as_ref()?;
        let l = p.lage(&s.sim);
        let m = a.bahn(e, a.weit(e));
        let r = a.raus(e);
        // (at a link's side, at a boat's bow: as wide as the boat)
        let quer = Vec3::new(r.z, 0.0, -r.x) * if e > 1 || a.boot { 1.2 } else { a.halb };
        Some([l.transform_point(m + quer), l.transform_point(m - quer)])
    };
    let (Some(u), Some(v)) = (ecken(a), ecken(b)) else { return };
    let farbe = if lage == Lage::Bereit { GRUEN } else { GELB };
    let mut strich = |a: Vec3, b: Vec3| {
        if let (Some(a), Some(b)) = (blick.punkt(a), blick.punkt(b)) {
            h.linie(a, b, 4.0, DUNKEL);
            h.linie(a, b, 2.0, farbe);
        }
    };
    // (they look at each other: the one's left is the other's right)
    strich(u[0], v[1]);
    strich(u[1], v[0]);
    strich(u[0], u[1]);
    strich(v[0], v[1]);
    let wort = match lage {
        Lage::Weit(w) => format!("{} m", komma(w, 1)),
        Lage::Schraeg(w) => format!("{w:.0}°"),
        Lage::Bereit => String::from("V"),
        Lage::Verkehrt => return,
    };
    let mitte = (u[0] + u[1] + v[0] + v[1]) * 0.25 + Vec3::new(0.0, 0.9, 0.0);
    if let Some(q) = blick.punkt(mitte) {
        h.stumm(q[0], q[1], &wort, Schrift::neu(20.0, farbe).fett().mitte().rand());
    }
}
