// abschlepp_hud -- (Munster) what the driver of the recovery lorry has to know (game2_core/abschleppen.rs); ecken.rs and tasten.rs draw it
//
//   mitte     in the picture: the axle the fork is to go under in a frame, on the ground the lane the arm goes back in
//   ecke      bottom right: how the arm stands; behind it the other vehicle from above with how far, how much to which side, how askew; on the
//             fork how heavy that is of what it carries; the winch's pull
//   hinweis   the one hint at the bottom: the next step, or why it does not go
//   zeilen    bottom left: the arm is folded up or not, the beacons
//   tasten    its keys on the sheet

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::abschleppen::{Anfahrt, Hubarm, Nein, Phase, DANEBEN, SCHRAEG, SEIL_KRAFT};
use game2_core::bauart::Bauart;
use game2_core::gefecht::Gefecht;
use game2_core::panzer::{Panzer, Platz};
use game2_core::spiel::{Modus, Spiel};
use physics::{Quat, Vec3};

use crate::hud::{blass, komma, Blick, Griff, Hud, Schrift, GELB, GRUEN, HELL, LEISE, OL, ROT};
use crate::texte::{fuell, t};

fn tonnen(kg: f64) -> String {
    komma(kg / 1000.0, if kg < 9_950.0 { 2 } else { 1 })
}

fn wort(s: &str, w: &[String]) -> Griff {
    Griff::wort(fuell(&t(s), w))
}

/// the player at the wheel of a recovery lorry, its crane folded up
fn wagen(s: &Spiel) -> Option<(&Gefecht, &Panzer, &Hubarm)> {
    let g = s.gefecht.as_ref().filter(|_| s.modus == Modus::ImPanzer)?;
    let p = g.mein().filter(|p| !p.zerstoert() && p.platz != Platz::Richtschuetze && !p.kran_haelt())?;
    p.hubarm.as_ref().map(|h| (g, p, &**h))
}

/// the pad's button for T: from the observer's seat it is the glasses'
fn knopf(s: &Spiel) -> &'static str {
    if crate::app::pad_glas(s) { "" } else { "LS_drücken" }
}

/// its winch's rope hangs on something
fn am_seil(g: &Gefecht) -> Option<usize> {
    g.seil.filter(|x| x.0 == g.mein).map(|x| x.1)
}

fn passt(a: &Anfahrt) -> u32 {
    if a.grund.is_some() { ROT } else if a.passt { GRUEN } else { GELB }
}

/// why it is not lifted, with both figures where it is too heavy
fn nein(n: Nein) -> Griff {
    match n {
        Nein::Schwer(hat, darf) => wort("Zu schwer für den Hubarm: {} t auf der Vorderachse, höchstens {} t.", &[komma(hat / 1000.0, 1), komma(darf / 1000.0, 0)]),
        n => Griff::wort(t(n.text())),
    }
}

pub fn mitte(h: &mut Hud, s: &Spiel, b: &Blick) {
    let Some((g, p, arm)) = wagen(s).filter(|w| matches!(w.2.phase, Phase::Aus | Phase::Greift)) else { return };
    let (Some(hb), Some(a)) = (&p.bau.hubarm, g.anfahrt(&s.sim, g.mein)) else { return };
    let farbe = passt(&a);
    // ---- the lane the fork goes back in, on the ground, as far as the axle
    let l = p.lage(&s.sim);
    let hinten = l.inverse_transform_point(a.achse);
    let boden = |x: f64, z: f64| l.transform_point(Vec3::new(x, 0.05, z));
    let von = hb.bolzen.z - hb.lang;
    let bis = hinten.z.min(von - 0.3);
    let mut v = Vec::new();
    for x in [DANEBEN, -DANEBEN] {
        let n = 8;
        for i in 0..n {
            let z = |k: f64| von + (bis - von) * k / f64::from(n);
            if let (Some(a), Some(c)) = (b.punkt(boden(x, z(f64::from(i)))), b.punkt(boden(x, z(f64::from(i) + 0.6)))) {
                v.push((a, c));
            }
        }
    }
    h.striche(&v, 4.6, 0x9014_170F);
    h.striche(&v, 2.4, farbe);
    if arm.phase == Phase::Aus {
        if let Some(q) = b.punkt(a.achse).filter(|q| b.drin(q)) {
            h.kasten(q, 15.0, 0.45, 2.4, farbe);
        }
    }
}

/// the arm's state in a word, how it reads
fn lage(h: &Hubarm) -> (&'static str, u32) {
    match h.phase {
        Phase::Ein if h.liegt => ("eingeklappt", LEISE),
        Phase::Ein => ("klappt ein", GELB),
        Phase::Aus if h.liegt => ("unten", HELL),
        Phase::Aus => ("klappt aus", GELB),
        Phase::Greift => ("fährt unter die Achse", GELB),
        Phase::Hebt => ("hebt an", GELB),
        Phase::Traegt => ("gesichert", GRUEN),
        Phase::Senkt => ("setzt ab", GELB),
    }
}

/// from above, the lorry's front up: its tail with the arm, the other one's front where it stands
fn skizze(h: &mut Hud, [x, y, breit, hoch]: [f64; 4], p: &Panzer, ziel: Option<(&Anfahrt, &Bauart)>) {
    let Some(hb) = &p.bau.hubarm else { return };
    h.rechteck(x, y, breit, hoch, 0x3400_0000);
    let mal = hoch / 5.6;
    let ort = |q: Vec3| [x + 0.5 * breit - q.x * mal, y + 14.0 + (hb.heck - q.z) * mal];
    let drin = |q: [f64; 2]| [q[0].clamp(x + 2.0, x + breit - 2.0), q[1].clamp(y + 2.0, y + hoch - 2.0)];
    let halb = p.bau.halb.x;
    let r = ort(Vec3::new(halb, 0.0, hb.heck));
    h.rechteck(r[0], y + 4.0, 2.0 * halb * mal, 10.0, LEISE);
    // ---- the fork as it stands
    let gabel = hb.gabel([hb.schlitten, hb.arm, hb.schuss].map(|k| p.gelenke[k]));
    let g = ort(Vec3::new(0.0, 0.0, gabel.z.min(hb.bolzen.z)));
    h.linie(ort(Vec3::new(0.0, 0.0, hb.heck)), g, 4.0, HELL);
    h.linie([g[0] - 0.42 * mal, g[1]], [g[0] + 0.42 * mal, g[1]], 5.0, HELL);
    // ---- the other's front, its axle
    let Some((a, b)) = ziel else { return };
    let farbe = passt(a);
    let l = p.bau.hubarm.as_ref().map_or(Vec3::ZERO, |hb| Vec3::new(a.seite, 0.0, hb.bolzen.z - a.weit));
    let dreh = Quat::from_axis_angle(Vec3::Y, a.winkel);
    let q = |x: f64, z: f64| drin(ort(l + dreh.rotate(Vec3::new(x, 0.0, z))));
    let (vorn, w) = (b.mitte.z + b.halb.z - b.achsen[0], b.halb.x);
    let punkte = [q(w, -4.0), q(w, vorn), q(-w, vorn), q(-w, -4.0)];
    let v: Vec<_> = punkte.windows(2).map(|k| (k[0], k[1])).collect();
    h.striche(&v, 2.4, farbe);
    let s = b.spur_je[0];
    h.linie(q(s, 0.0), q(-s, 0.0), 3.0, blass(farbe, 0.8));
    for x in [s, -s] {
        let (o, u) = (q(x, b.rolle_r), q(x, -b.rolle_r));
        h.linie(o, u, 5.0, blass(farbe, 0.8));
    }
}

/// the panel's head: what it is about, how that stands
fn kopf(h: &mut Hud, x: f64, y: f64, b: f64, name: &str, wie: &str, farbe: u32) {
    let lb = h.text(x + b - 22.0, y + 32.0, wie, Schrift::neu(16.0, farbe).rechts());
    h.text_in(x + 22.0, y + 32.0, name, b - 60.0 - lb, Schrift::neu(19.0, HELL).fett());
    h.leiste(x + 14.0, y + 44.0, b - 34.0);
}

fn reihen(h: &mut Hud, x: f64, y: f64, b: f64, zeilen: &[(String, String, u32)]) {
    for (i, (was, wert, farbe)) in zeilen.iter().enumerate() {
        let zy = y + 25.0 * i as f64;
        let zb = h.text(x + b - 22.0, zy, wert, Schrift::neu(18.0, *farbe).fett().rechts());
        h.text_in(x + 22.0, zy, was, b - 60.0 - zb, Schrift::neu(16.0, LEISE));
    }
}

/// a weight or a pull large, how much of what it may be that is
fn anteil(h: &mut Hud, x: f64, y: f64, b: f64, gross: &str, klein: &str, teil: f64) {
    let farbe = if teil > 0.98 { ROT } else if teil > 0.80 { GELB } else { GRUEN };
    let f = Schrift::neu(40.0, HELL).fett();
    let prozent = format!("{} %", (teil * 100.0 + 0.5) as i64);
    h.stumm(x + 22.0, y + 36.0, gross, f);
    h.stumm(x + b - 22.0, y + 36.0, &prozent, Schrift { farbe, ..f }.rechts());
    h.stumm(x + 22.0, y + 58.0, klein, Schrift::neu(16.0, LEISE));
    h.balken(x + 22.0, y + 68.0, b - 46.0, 7.0, teil.min(1.0), farbe);
    let feld = [h.px(x + 22.0), h.px(y), h.px(b - 46.0), h.px(76.0)];
    h.sage(feld, &format!("{gross}, {klein}, {prozent}"));
}

pub fn ecke(h: &mut Hud, s: &Spiel) -> bool {
    let Some((g, p, arm)) = wagen(s) else { return false };
    let m = h.m;
    let b = if m.klein { 330.0 } else { 372.0 };
    let seil = am_seil(g).and_then(|k| Some((&g.panzer[k], g.seil_enden(&s.sim)?)));
    if arm.phase == Phase::Ein && arm.liegt && seil.is_none() {
        return false;
    }
    let ziel = if matches!(arm.phase, Phase::Aus | Phase::Greift) { g.anfahrt(&s.sim, g.mein) } else { None };
    let hoch = if seil.is_some() || arm.beladen() { 218.0 } else if arm.phase == Phase::Ein { 60.0 } else { 268.0 };
    let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
    h.platte(x, y, b, hoch, OL, 0.8);
    let (wie, farbe) = lage(arm);
    // ---- the winch
    if let Some((q, (von, nach))) = seil {
        let laeuft = arm.zieht;
        h.rechteck(x + b - 5.0, y, 5.0, hoch, if laeuft { GELB } else { LEISE });
        kopf(h, x, y, b, &t("Winde"), &t(if laeuft { "zieht" } else { "hält" }), if laeuft { GELB } else { LEISE });
        anteil(h, x, y + 50.0, b, &format!("{} kN", (arm.zug / 1000.0 + 0.5) as i64), &fuell(&t("höchstens {}"), &[format!("{} kN", (SEIL_KRAFT / 1000.0) as i64)]), arm.zug / SEIL_KRAFT);
        let zeilen = [(t("Seil"), format!("{} m", komma((nach - von).length(), 1)), HELL), (t(q.bau.art.name()), format!("{} t", tonnen(q.gewicht())), HELL)];
        reihen(h, x, y + 162.0, b, &zeilen);
        return true;
    }
    h.rechteck(x + b - 5.0, y, 5.0, hoch, if let Some(a) = &ziel { passt(a) } else { farbe });
    kopf(h, x, y, b, &t("Hubarm"), &t(wie), farbe);
    // ---- what lies on it
    if let (true, Some(q), Some(hb)) = (arm.beladen(), arm.an.and_then(|k| g.panzer.get(k)), &p.bau.hubarm) {
        anteil(h, x, y + 50.0, b, &format!("{} t", tonnen(arm.kg)), &fuell(&t("höchstens {}"), &[format!("{} t", komma(hb.traegt / 1000.0, 0))]), arm.kg / hb.traegt);
        let grad = arm.winkel.to_degrees();
        let zeilen = [
            (t(q.bau.art.name()), format!("{} t", tonnen(arm.ganz)), HELL),
            (t("Räder über dem Boden"), format!("{} cm", (arm.gehoben.max(0.0) * 100.0 + 0.5) as i64), HELL),
            (t("Knick"), format!("{}°", (grad.abs() + 0.5) as i64), if grad.abs() > 48.0 { ROT } else if grad.abs() > 38.0 { GELB } else { HELL }),
        ];
        reihen(h, x, y + 152.0, b, &zeilen);
        return true;
    }
    if arm.phase == Phase::Ein {
        return true;
    }
    // ---- the way to the axle
    let bau = ziel.as_ref().map(|a| g.panzer[a.wer].bau.clone());
    skizze(h, [x + 22.0, y + 54.0, b - 48.0, 126.0], p, ziel.as_ref().zip(bau.as_deref()));
    let Some(a) = ziel else {
        reihen(h, x, y + 204.0, b, &[(t("hinter dem Hubarm"), t("nichts"), LEISE)]);
        return true;
    };
    // (one the arm does not lift: what it is, not the way to it; the hint says why)
    if a.grund.is_some() {
        reihen(h, x, y + 204.0, b, &[(t(g.panzer[a.wer].bau.art.name()), t("nicht zu heben"), ROT)]);
        return true;
    }
    let gut = |ja: bool| if ja { GRUEN } else { GELB };
    let cm = (a.seite.abs() * 100.0 + 0.5) as i64;
    let zeilen = [
        (t("Abstand"), if a.rest > 0.0 { fuell(&t("{} m zurück"), &[komma(a.rest, 1)]) } else if a.rest < 0.0 { fuell(&t("{} m vor"), &[komma(-a.rest, 1)]) } else { t("passt") }, gut(a.rest == 0.0)),
        (t("Mitte"), if a.seite.abs() < 0.05 { t("passt") } else { fuell(&t(if a.seite > 0.0 { "Heck {} cm nach links" } else { "Heck {} cm nach rechts" }), &[format!("{cm}")]) }, gut(a.seite.abs() < DANEBEN)),
        (t("Winkel"), format!("{}°", (a.winkel.to_degrees().abs() + 0.5) as i64), gut(a.winkel.abs() < SCHRAEG)),
    ];
    reihen(h, x, y + 204.0, b, &zeilen);
    true
}

pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    let (g, p, arm) = wagen(s)?;
    let steht = p.tempo(&s.sim).abs() < 0.3;
    let v = |w: &str| Griff::neu("V", "Y", w);
    let klappen = |w: &str| Griff::neu("T", knopf(s), w);
    if am_seil(g).is_some() {
        return Some(alloc::vec![v(if arm.zieht { "Winde anhalten" } else { "Winde an" }), klappen("Seil aushängen")]);
    }
    match arm.phase {
        Phase::Ein => {
            // (offered only where it is of use: something stands close behind)
            if !steht || !arm.liegt {
                return None;
            }
            let hier = g.anfahrt(&s.sim, g.mein);
            let mut l = Vec::new();
            if hier.is_some_and(|a| a.grund.is_none()) {
                l.push(klappen("Hubarm ausklappen"));
            }
            if g.winde_reicht(&s.sim, g.mein).is_some_and(|(k, _)| !g.panzer[k].faehrt() || g.panzer[k].zerstoert()) || hier.is_some_and(|a| a.grund.is_some()) {
                l.push(v("Seil der Winde einhängen"));
            }
            (!l.is_empty()).then_some(l)
        }
        Phase::Aus => {
            if !arm.liegt {
                return None;
            }
            let Some(a) = g.anfahrt(&s.sim, g.mein) else { return Some(alloc::vec![wort("Rückwärts an eine Vorderachse heranfahren", &[]), klappen("Hubarm einklappen")]) };
            if let Some(n) = a.grund {
                return Some(alloc::vec![nein(n)]);
            }
            if a.passt {
                return Some(alloc::vec![if steht { v("anheben") } else { wort("Halt, hier passt es.", &[]) }]);
            }
            let mut l = Vec::new();
            if a.rest > 0.0 {
                l.push(wort("noch {} m zurück", &[komma(a.rest, 1)]));
            } else if a.rest < 0.0 {
                l.push(wort("{} m vor", &[komma(-a.rest, 1)]));
            }
            if a.seite.abs() > 0.6 * DANEBEN {
                l.push(wort(if a.seite > 0.0 { "Heck {} cm nach links" } else { "Heck {} cm nach rechts" }, &[format!("{}", (a.seite.abs() * 100.0 + 0.5) as i64)]));
            }
            if a.winkel.abs() > 0.7 * SCHRAEG {
                l.push(wort("noch {}° schräg", &[format!("{}", (a.winkel.to_degrees().abs() + 0.5) as i64)]));
            }
            Some(l)
        }
        Phase::Greift | Phase::Hebt => Some(alloc::vec![v("abbrechen")]),
        Phase::Traegt => steht.then(|| alloc::vec![v("absetzen")]),
        Phase::Senkt => Some(alloc::vec![v("wieder anheben")]),
    }
}

/// in the state's corner
pub fn zeilen(s: &Spiel, p: &Panzer) -> Vec<(String, u32)> {
    let mut v = Vec::new();
    let Some(h) = &p.hubarm else { return v };
    let (wie, farbe) = lage(h);
    v.push((format!("{}: {}", t("Hubarm"), t(wie)), farbe));
    if let Some(q) = s.gefecht.as_ref().and_then(|g| h.an.filter(|_| h.beladen()).and_then(|k| g.panzer.get(k))) {
        v.push((fuell(&t("schleppt: {}"), &[t(q.bau.art.name())]), HELL));
    }
    if p.leuchtet {
        v.push((t("Rundumleuchten an"), GELB));
    }
    v
}

/// its keys: the first two are on the short sheet too
pub fn tasten(s: &Spiel) -> Vec<Griff> {
    let Some((g, _, arm)) = wagen(s) else { return Vec::new() };
    let seil = am_seil(g).is_some();
    let mut v = Vec::new();
    v.push(Griff::neu("T", knopf(s), if seil { "Seil aushängen" } else if arm.phase == Phase::Ein { "Hubarm ausklappen" } else { "Hubarm einklappen" }));
    v.push(Griff::neu("V", "Y", if seil { "Winde an, aus" } else if arm.phase == Phase::Ein { "Seil der Winde einhängen" } else { "anheben, absetzen" }));
    v.push(Griff::neu("X", "RS_drücken", "Rundumleuchten"));
    v
}
