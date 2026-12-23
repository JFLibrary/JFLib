// container_hud -- (Munster) what the driver of a hook lorry and of a container lifter has to know (game2_core hakenlader.rs, containerheber.rs)
//
//   mitte     in the picture: the outline on the ground where it will stand (green: it can, red: it cannot), the marks at what could be taken
//   ecke      bottom right: from above how one stands to it, how far, how much to the side, how askew; at work the step; carrying how heavy
//   hinweis   the one hint at the bottom: the next step
//   tasten    the keys of both

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::container::{gier, Aufsatz, BREIT, BUEGEL_ORT, LANG};
use game2_core::containerheber::{Heberstand, Worauf};
use game2_core::gefecht::Gefecht;
use game2_core::hakenlader::Hakenstand;
use game2_core::panzer::Panzer;
use game2_core::spiel::{Modus, Spiel};
use physics::{Iso, Vec3};

use crate::hud::{blass, komma, Blick, Griff, Hud, Schrift, GELB, GRUEN, HELL, LEISE, OL, ROT};
use crate::texte::{fuell, t};

/// what either of them says of itself, in one form
pub struct Lage {
    /// the lifter
    heber: bool,
    n: Option<usize>,
    /// all of it (kg)
    masse: f64,
    /// pallets on it that are not tied down
    lose: bool,
    was: Was,
}

enum Was {
    Leer,
    /// so much further (the lorry back, the lifter ahead; below 0 the other way), so far to the left, turned so far (radians)
    Vor { weit: f64, seite: f64, winkel: f64, geht: bool, grund: Option<&'static str> },
    Geht { was: &'static str, anteil: f64, auf: bool, haelt: bool, grund: Option<&'static str>, stelle: Iso },
    Traegt { stelle: Iso, grund: Option<&'static str>, worauf: Worauf },
}

/// the player's, where he drives one
pub fn stand(s: &Spiel) -> Option<Lage> {
    let g = s.gefecht.as_ref().filter(|_| s.modus == Modus::ImPanzer)?;
    let p = g.mein().filter(|p| !p.zerstoert())?;
    let masse = |n: usize| g.als_was(&s.sim, n).masse;
    if p.bau.hakenarm.is_some() {
        return Some(match g.hakenstand(&s.sim)? {
            Hakenstand::Leer => Lage { heber: false, n: None, masse: 0.0, lose: false, was: Was::Leer },
            Hakenstand::Vor { n, fehlt, geht, lose } => {
                // (while it is too far away or stands askew: how far the bar is behind the hook's reach)
                Lage { heber: false, n: Some(n), masse: masse(n), lose, was: Was::Vor { weit: fehlt.weit, seite: fehlt.seite, winkel: fehlt.winkel, geht, grund: fehlt.grund } }
            }
            Hakenstand::Geht { n, was, anteil, auf, haelt, grund, stelle } => Lage { heber: false, n: Some(n), masse: masse(n), lose: g.lose(&s.sim, n), was: Was::Geht { was, anteil, auf, haelt, grund, stelle } },
            Hakenstand::Beladen { n, masse, stelle, lose } => Lage { heber: false, n: Some(n), masse, lose, was: Was::Traegt { stelle: stelle.lage, grund: stelle.grund, worauf: Worauf::Boden } },
        });
    }
    p.bau.greifer.as_ref()?;
    Some(match g.heberstand(&s.sim)? {
        Heberstand::Leer => Lage { heber: true, n: None, masse: 0.0, lose: false, was: Was::Leer },
        Heberstand::Vor { n, fehlt, geht, lose, stelle } => {
            let q = p.lage(&s.sim).inv_mul(&stelle);
            // (either way round is the same to it: the nearest quarter)
            let w = gier(q.rot);
            let w = [-2.0, -1.0, 0.0, 1.0, 2.0].map(|k| w - k * core::f64::consts::FRAC_PI_2).into_iter().min_by(|a: &f64, b| a.abs().total_cmp(&b.abs())).unwrap_or(w);
            Lage { heber: true, n: Some(n), masse: masse(n), lose, was: Was::Vor { weit: fehlt.weit, seite: fehlt.seite, winkel: w, geht, grund: fehlt.grund } }
        }
        Heberstand::Geht { n, was, anteil, auf, haelt, grund, stelle } => Lage { heber: true, n: Some(n), masse: masse(n), lose: g.lose(&s.sim, n), was: Was::Geht { was, anteil, auf, haelt, grund, stelle } },
        Heberstand::Traegt { n, masse, stelle, worauf, lose } => Lage { heber: true, n: Some(n), masse, lose, was: Was::Traegt { stelle: stelle.lage, grund: stelle.grund, worauf } },
    })
}

/// what it stands on, its front with the hook bar marked
fn umriss(b: &Blick, l: &Iso) -> Vec<([f64; 2], [f64; 2])> {
    let q = |x: f64, z: f64| b.punkt(l.transform_point(Vec3::new(x, 0.06, z)));
    let mut v = Vec::new();
    let mut zug = |p: &[(f64, f64)]| {
        for w in p.windows(2) {
            // (in pieces: a side that goes out of the picture is seen as far as it is in it)
            for i in 0..6 {
                let m = |k: f64| q(w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k);
                if let (Some(a), Some(c)) = (m(f64::from(i) / 6.0), m(f64::from(i + 1) / 6.0)) {
                    v.push((a, c));
                }
            }
        }
    };
    zug(&[(-BREIT, -LANG), (BREIT, -LANG), (BREIT, LANG), (-BREIT, LANG), (-BREIT, -LANG)]);
    zug(&[(-0.45, LANG - 0.9), (0.0, LANG - 0.25), (0.45, LANG - 0.9)]);
    v
}

/// the four marks at a container's upper corners, a rack's sides
fn ecken(a: &Aufsatz) -> [Vec3; 4] {
    let y = if a.art().tueren { a.art().hoch } else { a.art().boden };
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| a.lage.transform_point(Vec3::new(x * (BREIT - 0.09), y, z * (LANG - 0.09))))
}

pub fn mitte(h: &mut Hud, s: &Spiel, b: &Blick) {
    let (Some(l), Some(g)) = (stand(s), s.gefecht.as_ref()) else { return };
    let Some(a) = l.n.map(|n| &g.aufsaetze.alle[n]) else { return };
    match &l.was {
        Was::Leer => {}
        Was::Vor { geht, .. } => {
            let f = if *geht { GRUEN } else { GELB };
            if l.heber {
                for q in ecken(a).into_iter().filter_map(|q| b.punkt(q)).filter(|q| b.drin(q)) {
                    h.kasten(q, 11.0, 0.45, 2.4, f);
                }
                return;
            }
            // ---- the lorry: its hook's bar, and on the ground the line it has to come back along
            if let Some(q) = b.punkt(a.lage.transform_point(BUEGEL_ORT)).filter(|q| b.drin(q)) {
                h.kasten(q, 15.0, 0.45, 2.4, f);
            }
            let mut v = Vec::new();
            for x in [-0.55, 0.55] {
                for i in 0..8 {
                    let q = |k: f64| b.punkt(a.lage.transform_point(Vec3::new(x, 0.06, LANG + 0.3 + k)));
                    if let (Some(p), Some(c)) = (q(f64::from(i)), q(f64::from(i) + 0.55)) {
                        v.push((p, c));
                    }
                }
            }
            h.striche(&v, 2.0, blass(f, 0.8));
        }
        Was::Geht { stelle, grund, .. } => h.striche(&umriss(b, stelle), 2.0, blass(if grund.is_some() { GELB } else { HELL }, 0.7)),
        Was::Traegt { stelle, grund, worauf } => {
            if *grund == Some("Erst anhalten.") {
                return;
            }
            let f = if grund.is_none() { GRUEN } else { ROT };
            h.striche(&umriss(b, stelle), 3.0, f);
            if let Some(q) = b.punkt(stelle.pos).filter(|q| b.frei(q)) {
                let wo = match worauf {
                    _ if grund.is_some() => return,
                    Worauf::Boden => return,
                    Worauf::Wagen(_) => "auf den Wagen",
                    Worauf::Stapel(_) => "obenauf",
                };
                h.schild(q[0], q[1] + 16.0, &t(wo), f);
            }
        }
    }
}

fn tonnen(kg: f64) -> String {
    format!("{} t", komma(kg / 1000.0, 1))
}

fn zentimeter(m: f64) -> String {
    if m.abs() < 0.995 { format!("{:.0} cm", m.abs() * 100.0) } else { format!("{} m", komma(m.abs(), 1)) }
}

/// how one stands to it, seen from above: the vehicle's end above, what it is to take under it (the lifter: the other way round it is ahead, above)
fn von_oben(h: &mut Hud, x: f64, y: f64, b: f64, hoch: f64, q: &Iso, heck: f64, heber: bool, f: u32) {
    h.rechteck(x, y, b, hoch, 0x700B_0D08);
    let m = [x + 0.5 * b, if heber { y + hoch - 14.0 } else { y + 14.0 }];
    // (12 m from the vehicle's end are the whole field; what is further stands at its edge)
    let k = (hoch - 28.0) / 9.5;
    // (ahead is up in both: the lifter's front looks at it, the lorry's tail)
    let hin = |v: Vec3| [m[0] - v.x * k, m[1] - (v.z - heck) * k];
    let drin = |p: [f64; 2]| [p[0].clamp(x + 4.0, x + b - 4.0), p[1].clamp(y + 4.0, y + hoch - 4.0)];
    // ---- the vehicle's end with its middle line
    let w = |a: [f64; 2], c: [f64; 2]| (drin(a), drin(c));
    let halb = 1.25 * k;
    h.striche(&[w([m[0] - halb, m[1]], [m[0] + halb, m[1]]), w([m[0] - halb, m[1]], [m[0] - halb, m[1] + if heber { 10.0 } else { -10.0 }]), w([m[0] + halb, m[1]], [m[0] + halb, m[1] + if heber { 10.0 } else { -10.0 }])], 2.4, HELL);
    let mut v = Vec::new();
    for i in 0..9 {
        let z = if heber { -1.0 } else { 1.0 } * k * f64::from(i);
        v.push(w([m[0], m[1] + z], [m[0], m[1] + z * 1.0 + if heber { -0.5 } else { 0.5 } * k]));
    }
    h.striche(&v, 1.2, blass(LEISE, 0.8));
    // ---- the load, its front with the bar
    let e = |a: f64, c: f64| drin(hin(q.transform_point(Vec3::new(a, 0.0, c))));
    let r = [e(-BREIT, -LANG), e(BREIT, -LANG), e(BREIT, LANG), e(-BREIT, LANG)];
    let mut v: Vec<_> = (0..4).map(|i| (r[i], r[(i + 1) % 4])).collect();
    v.push((e(-0.3, LANG - 0.7), e(0.0, LANG - 0.15)));
    v.push((e(0.3, LANG - 0.7), e(0.0, LANG - 0.15)));
    h.striche(&v, 2.2, f);
}

pub fn ecke(h: &mut Hud, s: &Spiel) -> bool {
    let (Some(l), Some(g)) = (stand(s), s.gefecht.as_ref()) else { return false };
    let Some(p) = g.mein() else { return false };
    let m = h.m;
    let b = if m.klein { 330.0 } else { 372.0 };
    let vor = matches!(l.was, Was::Vor { .. });
    let hoch = if vor { 236.0 } else { 128.0 };
    let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
    let traegt = p.bau.hakenarm.as_ref().map(|k| k.traegt).or(p.bau.greifer.as_ref().map(|k| k.traegt)).unwrap_or(1.0);
    let f = match &l.was {
        Was::Leer => LEISE,
        Was::Vor { geht, .. } => if *geht { GRUEN } else { GELB },
        Was::Geht { grund, haelt, .. } => if grund.is_some() || *haelt { GELB } else { GRUEN },
        Was::Traegt { grund, .. } => match grund {
            None => GRUEN,
            Some("Erst anhalten.") => LEISE,
            Some(_) => ROT,
        },
    };
    h.platte(x, y, b, hoch, OL, 0.8);
    h.rechteck(x + b - 5.0, y, 5.0, hoch, f);
    // ---- what it is, how heavy with everything on it
    let (name, kg) = match l.n {
        Some(n) => {
            let a = &g.aufsaetze.alle[n];
            let i = a.was_drin();
            (if i.masse > 0.0 { format!("{}, {}", t(a.art().name), t(i.name)) } else { t(a.art().name) }, tonnen(l.masse))
        }
        None => (t(if l.heber { "Greifrahmen" } else { "Hakenarm" }), t("leer")),
    };
    let kb = h.text(x + b - 22.0, y + 32.0, &kg, Schrift::neu(19.0, if l.masse > traegt { ROT } else if l.n.is_some() { HELL } else { LEISE }).fett().rechts());
    h.text_in(x + 22.0, y + 32.0, &name, b - 56.0 - kb, Schrift::neu(19.0, HELL).fett());
    h.balken(x + 22.0, y + 44.0, b - 46.0, 7.0, (l.masse / traegt).min(1.0), if l.masse > traegt { ROT } else { GRUEN });
    h.leiste(x + 14.0, y + 62.0, b - 34.0);
    match &l.was {
        Was::Leer => {
            let w = t(if l.heber { "Vor dem Rahmen steht nichts." } else { "Hinter dem Wagen steht nichts." });
            h.text_in(x + 22.0, y + 92.0, &w, b - 46.0, Schrift::neu(17.0, LEISE));
            h.text_in(x + 22.0, y + 114.0, &fuell(&t("hebt bis {}"), &[tonnen(traegt)]), b - 46.0, Schrift::neu(16.0, LEISE));
        }
        Was::Vor { weit, seite, winkel, geht, grund } => {
            let Some(a) = l.n.map(|n| &g.aufsaetze.alle[n]) else { return true };
            let q = p.lage(&s.sim).inv_mul(&a.lage);
            let ende = p.bau.greifer.as_ref().map(|k| k.vorn).or(p.bau.hakenarm.as_ref().map(|k| k.walze[1])).unwrap_or(0.0);
            von_oben(h, x + 22.0, y + 72.0, 118.0, hoch - 88.0, &q, ende, l.heber, f);
            let (zx, zb) = (x + 156.0, b - 156.0 - 22.0);
            // (the way the driver has to go, and as far as the bar is: from the vehicle's end to its nearest edge)
            let halb = |w: f64| LANG * physics::math::cos(w).abs() + BREIT * physics::math::sin(w).abs();
            let ab = if l.heber { q.pos.z - halb(gier(q.rot)) - ende } else { ende - q.transform_point(BUEGEL_ORT).z };
            let zeilen = [
                (t("Abstand"), if *weit > 0.005 { fuell(&t("noch {}"), &[zentimeter(*weit)]) } else if *weit < -0.005 { fuell(&t("{} zu nah"), &[zentimeter(*weit)]) } else { zentimeter(ab.max(0.0)) }, *weit == 0.0),
                (t("Seite"), if seite.abs() < 0.03 { t("genau") } else { fuell(&t(if *seite > 0.0 { "{} links" } else { "{} rechts" }), &[zentimeter(*seite)]) }, seite.abs() <= if l.heber { 0.60 } else { game2_core::hakenlader::SEITE }),
                (t("Winkel"), format!("{:.0}°", winkel.to_degrees().abs()), l.heber || winkel.abs() <= game2_core::hakenlader::WINKEL),
            ];
            for (i, (was, wert, gut)) in zeilen.iter().enumerate() {
                let zy = y + 92.0 + 27.0 * i as f64;
                let wb = h.text(x + b - 22.0, zy, wert, Schrift::neu(18.0, if *gut { GRUEN } else { GELB }).fett().rechts());
                h.text_in(zx, zy, was, zb - 10.0 - wb, Schrift::neu(16.0, LEISE));
            }
            let (text, farbe) = match grund {
                Some(w) => (t(w), GELB),
                None if l.lose => (t("Nicht verzurrt!"), GELB),
                None if *geht => (t(if l.heber { "Der Rahmen passt." } else { "Der Haken passt." }), GRUEN),
                None => (t(if l.heber { "Näher heran." } else if *weit < 0.0 { "Ein Stück vor." } else if *weit > 0.0 { "Rückwärts heran." } else { "Gerade davor stellen." }), LEISE),
            };
            for (i, z) in h.umbruch(&text, zb, Schrift::neu(16.0, farbe)).into_iter().take(3).enumerate() {
                h.text(zx, y + 176.0 + 20.0 * i as f64, &z, Schrift::neu(16.0, farbe));
            }
        }
        Was::Geht { was, anteil, haelt, grund, .. } => {
            let w = if *haelt { t("angehalten") } else { t(grund.unwrap_or(was)) };
            h.text_in(x + 22.0, y + 90.0, &w, b - 46.0, Schrift::neu(18.0, f).fett());
            h.balken(x + 22.0, y + 104.0, b - 46.0, 8.0, *anteil, f);
        }
        Was::Traegt { grund, worauf, .. } => {
            let w = match (grund, worauf) {
                (Some("Erst anhalten."), _) => t(if l.lose { "Nicht verzurrt!" } else { "verriegelt" }),
                (Some(w), _) => t(w),
                (None, Worauf::Boden) => t("Hier kann er stehen."),
                (None, Worauf::Wagen(_)) => t("Er passt auf den Wagen."),
                (None, Worauf::Stapel(_)) => t("Er passt obenauf."),
            };
            for (i, z) in h.umbruch(&w, b - 46.0, Schrift::neu(17.0, f)).into_iter().take(2).enumerate() {
                h.text(x + 22.0, y + 90.0 + 22.0 * i as f64, &z, Schrift::neu(17.0, f).fett());
            }
        }
    }
    true
}

fn hand(g: &Gefecht) -> bool {
    g.heber(g.mein).is_some_and(|h| h.hand)
}

const V: (&str, &str) = ("V", "Y");
const B: (&str, &str) = ("B", "RS_drücken");

fn griff(k: (&'static str, &'static str), w: &str) -> Griff {
    Griff::neu(k.0, k.1, w)
}

pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    let l = stand(s)?;
    let g = s.gefecht.as_ref()?;
    if hand(g) {
        return Some(alloc::vec![Griff::neu("W S", "RT LT", if g.heber(g.mein).is_some_and(|h| h.hebel == 1) { "aus, ein" } else { "heben, senken" }), Griff::neu("1 2", "kreuz-h", "Hebel"), Griff::neu("A D", "LS", "drehen"), griff(V, if l.n.is_some() && g.am_rahmen(g.mein).is_some() { "absetzen" } else { "greifen" }), griff(B, "wieder fahren")]);
    }
    match &l.was {
        Was::Leer | Was::Vor { geht: false, .. } => None,
        Was::Vor { .. } => {
            let mut v = Vec::new();
            if l.lose {
                v.push(Griff::wort(t("Die Paletten sind nicht verzurrt.")));
                if !l.heber {
                    v.push(griff(B, "verzurren"));
                }
            }
            v.push(griff(V, "aufnehmen"));
            Some(v)
        }
        Was::Geht { auf, haelt, .. } => Some(alloc::vec![griff(V, if *haelt { "weiter" } else { "anhalten" }), griff(B, if *auf { "wieder absetzen" } else { "wieder aufnehmen" })]),
        Was::Traegt { grund, worauf, .. } => match grund {
            Some(_) => None,
            None => {
                let mut v = alloc::vec![griff(V, match worauf {
                    Worauf::Boden => "absetzen",
                    Worauf::Wagen(_) => "auf den Wagen setzen",
                    Worauf::Stapel(_) => "obenauf setzen",
                })];
                if l.heber {
                    if *worauf != Worauf::Boden {
                        v.push(Griff::neu("1", "kreuz-h", "auf den Boden"));
                    }
                    v.push(griff(B, "von Hand"));
                }
                Some(v)
            }
        },
    }
}

/// the keys of a driver at one of them: the first few, all
pub fn tasten(s: &Spiel, p: &Panzer) -> Option<(&'static str, Vec<Griff>, Vec<Griff>)> {
    let heber = p.bau.greifer.is_some();
    if !heber && p.bau.hakenarm.is_none() {
        return None;
    }
    let g = s.gefecht.as_ref()?;
    if heber && hand(g) {
        let v = alloc::vec![Griff::neu("W S", "RT LT", "gewählter Hebel"), Griff::neu("1", "kreuz-h", "heben, senken"), Griff::neu("2", "kreuz-h", "aus, ein"), Griff::neu("A D", "LS", "Rahmen drehen"), griff(V, "greifen, absetzen"), griff(B, "wieder fahren")];
        return Some((" rahmen", v.clone(), v));
    }
    let v = alloc::vec![griff(V, "aufnehmen, absetzen, anhalten"), griff(B, if heber { "Rahmen von Hand, umkehren" } else { "umkehren; verzurren" })];
    let mut alle = v.clone();
    if heber {
        alle.push(Griff::neu("1 2", "kreuz-h", "Boden oder Wagen, Stapel"));
        alle.push(Griff::wort(t("Quer vor den Container fahren; auf Lkw und Stapel hebt er ebenso.")));
    } else {
        alle.push(Griff::wort(t("Rückwärts vor den Bügel fahren, bis alles grün ist.")));
    }
    Some(("", v, alle))
}
