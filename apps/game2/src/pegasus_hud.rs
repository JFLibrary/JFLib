// pegasus_hud -- (Munster) what the player sees of the Pegasus and of the E-3A over the picture, and of what they found
//
//   karte      the finds, the directions and the autopilot's way on the player's map (spielerkarte.rs), in its style: the other side's colour, the
//              kind's sign once it is known, a question mark before, how sure it is, how long ago; only what the crew put on the map
//   pult       at a desk: what to do next in one line, the names to choose from
//   lampen     the autopilot in the pilot's glass
//   hilfe      the keys of a seat
//   im_blick   in every vehicle: a small mark where a find is, its name, how far; ticks on the compass
//   ziele      on the howitzer's map: the finds on the ground with the digit that lays the gun on them
//   flieger    (while an E-3A's radar looks) one's own aircraft in the air on the map

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::aufklaerung::{Aufklaerung, Fund, Kenntnis, NENNEN_AB};
use game2_core::bauart::Art;
use game2_core::panzer::{Panzer, Platz};
use game2_core::pegasus::{Form, Kabine};
use game2_core::spiel::{Modus, Spiel};
use physics::math::{atan2, sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::{text, text_w};
use crate::flug_hud::{wort, GRUEN, WARM};
use crate::panzer_hud::Stift;
use crate::schirme::{alter, rund, sicher};
use crate::spielerkarte::{farben, hell_schrift, kreis, linie, zeichen_in, Spielerkarte};
use crate::texte::{fuell, t};

/// so many finds have a digit on the howitzer's map
pub const ZIFFERN: usize = 9;

/// what was found, when the player's side has it
fn funde(s: &Spiel) -> Option<&Aufklaerung> {
    s.gefecht.as_ref().map(|g| &g.aufklaerung)
}

/// the player sits in the Pegasus, in the E-3A
pub fn drin(s: &Spiel) -> Option<(&Panzer, &Kabine)> {
    let p = s.panzer().filter(|p| s.modus == Modus::ImPanzer && !p.zerstoert())?;
    p.pegasus().map(|k| (p, k.1))
}

/// a colour as strong as a find is fresh
fn blass(farbe: u32, f: &Fund) -> u32 {
    let k = 1.0 - 0.65 * f.alter / game2_core::aufklaerung::VERGISST;
    ((f64::from(farbe >> 24) * k) as u32) << 24 | farbe & 0x00FF_FFFF
}

/// a text's field (left, top, right, bottom) lies on none of the others
fn frei(andere: &[[f64; 4]], f: &[f64; 4], luft: f64) -> bool {
    andere.iter().all(|n| f[0] > n[2] + luft || f[2] < n[0] - luft || f[1] > n[3] || f[3] < n[1])
}

// ---- the map

/// the finds on the map, under one's own side -> where they are drawn
pub fn karte(ui: &mut Ui, k: &Spielerkarte, s: &Spiel, e: f64) -> Vec<(u32, [f64; 2])> {
    let Some(a) = funde(s) else { return Vec::new() };
    let (rahmen, fuellung) = farben(1 - s.gefecht.as_ref().map_or(0, |g| g.seite).min(1));
    // ---- the autopilot's way, the directions: only for who is in it
    if let Some((_, k9)) = drin(s) {
        let b = &k9.bahn;
        let l: Vec<[f64; 2]> = b.linie(96).into_iter().map(|p| k.punkt(p)).collect();
        for i in (0..l.len()).step_by(2) {
            linie(ui, l[i], l[(i + 1) % l.len()], 2.2 * e, if b.an { 0xD01F_6FB0 } else { 0x7050_6070 });
        }
        let m = k.punkt(b.mitte);
        kreis(ui, m, 4.0 * e, 1.6 * e, 0xD01F_6FB0);
        for p in &a.peilungen {
            let (sn, cs) = sincos(p.winkel);
            let hell = (150.0 * (1.0 - p.seit / 9.0)) as u32;
            linie(ui, k.punkt(p.von), k.punkt([p.von[0] + sn * 5200.0, p.von[1] - cs * 5200.0]), 1.4 * e, hell << 24 | 0x0030_78B8);
        }
    }
    // ---- the finds: the ellipse, the sign in its middle, what is known (where two texts would lie on one another only the first: nearer all)
    let mut da = Vec::new();
    let mut texte: Vec<[f64; 4]> = Vec::new();
    flieger(ui, k, s, e);
    for f in a.gemeldet() {
        // (what flies: where it will be in fifteen seconds)
        if let Some(x) = &f.spur {
            linie(ui, k.punkt(f.ort), k.punkt([f.ort[0] + 15.0 * x.v[0], f.ort[1] + 15.0 * x.v[1]]), 2.4 * e, blass(rahmen, f));
        }
        let l: Vec<[f64; 2]> = rund(f, 44).into_iter().map(|p| k.punkt(p)).collect();
        for i in 0..l.len() {
            linie(ui, l[i], l[(i + 1) % l.len()], 3.6 * e, blass(0x50F4_F2EA, f));
            linie(ui, l[i], l[(i + 1) % l.len()], 1.7 * e, blass(rahmen, f));
        }
        let p = k.punkt(f.ort);
        // (a diamond as the signs have it for the other side)
        let r = 11.0 * e;
        ui.draw_color(blass(fuellung, f));
        for i in 0..(2.0 * r) as i32 {
            let y = f64::from(i) - r;
            let b = r - y.abs();
            ui.draw_rect((p[0] - b) as i32, (p[1] + y) as i32, (2.0 * b) as i32, 1);
        }
        let ecken = [[p[0], p[1] - r], [p[0] + r, p[1]], [p[0], p[1] + r], [p[0] - r, p[1]]];
        for i in 0..4 {
            linie(ui, ecken[i], ecken[(i + 1) % 4], 1.8 * e, blass(rahmen, f));
        }
        match f.kenntnis() {
            Kenntnis::Art(a) => zeichen_in(ui, p, 14.0 * e, 9.0 * e, a, e),
            _ => {
                let px = (13.0 * e) as i32;
                ui.draw_color(0xFF10_141A);
                ui.draw_text(p[0] as i32 - (3.6 * e) as i32, p[1] as i32 + (4.6 * e) as i32, "?", (px as u32) << 16 | FONT_BOLD);
            }
        }
        let dunkel = blass(0xFF3A_1512, f);
        let zeilen = [format!("{}  {}", f.nr, t(f.kenntnis().name())), f.spur.as_ref().map_or_else(|| format!("{} %  ·  {}", sicher(f.wissen), alter(f.alter)), |x| format!("{}  ·  {}", crate::schirme::hoch(x.hoehe), crate::schirme::kmh(x.kurs().1)))];
        let x = p[0] + r + 4.0 * e;
        let b = text_w(&zeilen[0], (12.0 * e) as i32).max(text_w(&zeilen[1], (11.0 * e) as i32));
        let feld = [x, p[1] - 12.0 * e, x + f64::from(b), p[1] + 15.0 * e];
        if frei(&texte, &feld, 3.0 * e) {
            hell_schrift(ui, x, p[1] - 1.0 * e, &zeilen[0], (12.0 * e) as i32, true, dunkel, 0);
            hell_schrift(ui, x, p[1] + 12.0 * e, &zeilen[1], (11.0 * e) as i32, false, dunkel, 0);
            texte.push(feld);
        }
        da.push((f.nr, f.ort));
    }
    da
}

/// (an E-3A looks) one's own aircraft in the air that the map does not show as a vehicle's sign already: where each goes, how high it is
fn flieger(ui: &mut Ui, k: &Spielerkarte, s: &Spiel, e: f64) {
    let ich = s.gefecht.as_ref().map(|g| g.mein);
    for f in crate::schirme::eigene_flieger(s, ich) {
        let p = k.punkt(f.ort);
        linie(ui, p, k.punkt([f.ort[0] + 15.0 * f.v[0], f.ort[1] + 15.0 * f.v[1]]), 2.4 * e, 0xD01F_6FB0);
        hell_schrift(ui, p[0] + 14.0 * e, p[1] - 9.0 * e, &crate::schirme::hoch(f.hoehe), (11.0 * e) as i32, false, 0xFF1A_3A58, 0);
    }
}

// ---- the seats

/// the names of the seats' plates
pub const PLAETZE: [&str; 3] = ["Pilot", "Pult", "Von außen"];

/// the keys of a seat of it
pub fn hilfe(s: &Spiel, p: &Panzer, platz: Platz) -> Option<String> {
    let (_, k) = p.pegasus()?;
    let mut z = t(match platz {
        Platz::Richtschuetze if game2_core::awacs::gehoer(p.bau.art).radar => "W S: Fund wählen  ·  linke Maustaste halten: abhören  ·  1 2 3: benennen  ·  B: auf die Karte  ·  T: Funk, Radar, Luftziele  ·  A D: Himmelsviertel  ·  V: Kreis, Rennbahn  ·  F2: nächstes Pult",
        Platz::Richtschuetze => "W S: Fund wählen  ·  linke Maustaste halten: abhören  ·  1 2 3: benennen  ·  B: auf die Karte  ·  T: Funk, Radar  ·  A D: Himmelsviertel  ·  V: Kreis, Rennbahn  ·  F2: nächstes Pult",
        _ if p.kreist() => "Autopilot  ·  W S: Höhe  ·  A D: Radius  ·  Maus: umsehen  ·  V: selbst fliegen  ·  F2: ans Pult  ·  M: Kreis auf die Karte setzen",
        _ => "Maus: wohin es fliegt  ·  W S: Schub  ·  A D: rollen  ·  Leertaste: bremsen  ·  T: Fahrwerk, am Boden Tür und Treppe  ·  V: Autopilot  ·  B: Anflughilfe  ·  E: aufstehen",
    });
    if platz != Platz::Richtschuetze && p.nebel > 0 && !k.bahn.an && s.gefecht.as_ref().is_some_and(|g| g.an) {
        z = format!("{z}  ·  {}", fuell(&t("X: Täuschkörper ({})"), &[format!("{}", p.nebel)]));
    }
    Some(z)
}

/// on foot at its door: the key that lets the stairs down or shuts them
pub fn tuer(s: &Spiel) -> Option<String> {
    let g = s.gefecht.as_ref().filter(|_| s.modus == Modus::ZuFuss)?;
    let k = g.an_der_tuer(&s.sim, s.figur.position)?;
    Some(t(if g.panzer[k].offen { "T: Tür und Treppe schließen" } else { "T: Tür und Treppe öffnen" }))
}

/// (a script's run only, not translated) where the player sits in it, what its autopilot does
pub fn skript(s: &Spiel) -> Vec<String> {
    let Some((p, k)) = drin(s) else { return Vec::new() };
    let sitz = match (p.platz, p.am_pult()) {
        (_, Some(n)) => format!("Pult {}", n + 1),
        (Platz::Fahrer, _) => String::from("Pilot"),
        _ => String::from("von außen"),
    };
    let bahn = if !k.bahn.an { "aus" } else if !p.kreist() { "wartet" } else if k.bahn.form == Form::Kreis { "Kreis" } else { "Rennbahn" };
    alloc::vec![format!("{}: {sitz}", if p.bau.art == Art::E3A { "E-3A" } else { "Pegasus" }), format!("Autopilot: {bahn}")]
}

/// the first line of the plate at the bottom left
pub fn stand(p: &Panzer, tempo: &str) -> Option<String> {
    let (z, k) = p.pegasus()?;
    let n = p.am_pult()?;
    let name = if z.pulte.get(n).is_some_and(|q| q.leitung) { t("Platz der Leitung") } else { fuell(&t("Pult {}"), &[format!("{}", n + 1)]) };
    let _ = k;
    Some(format!("{name}  ·  {tempo}"))
}

/// the lamps in the pilot's glass
pub fn lampen(p: &Panzer, v: &mut Vec<(String, u32)>) {
    let Some((_, k)) = p.pegasus().filter(|k| k.1.bahn.an) else { return };
    let b = &k.bahn;
    if !p.kreist() {
        v.push((t("Autopilot wartet"), WARM));
        return;
    }
    v.push((t(if b.form == Form::Kreis { "Autopilot: Kreis" } else { "Autopilot: Rennbahn" }), GRUEN));
    v.push((fuell(&t("Radius {} m"), &[format!("{}", (b.radius / 10.0 + 0.5) as i64 * 10)]), GRUEN));
    v.push((fuell(&t("Höhe {} m"), &[format!("{}", (b.hoehe / 10.0 + 0.5) as i64 * 10)]), GRUEN));
}

/// what helps now: at a desk, in the pilot's seat (None: nothing to say)
fn rat(a: &Aufklaerung, p: &Panzer, pult: bool) -> Option<(String, u32)> {
    if !a.an {
        return pult.then(|| (t("Am Boden hören die Antennen nichts: erst starten, dann übernimmt der Autopilot (V)."), WARM));
    }
    let Some(f) = a.wahl() else {
        if a.radar {
            return Some((t("Das Radar sieht, was fliegt; wer am Boden funkt, wird angepeilt."), GRUEN));
        }
        return Some((t("Die Antennen suchen. Ein Kreis um das Gelände bringt Peilungen aus vielen Richtungen."), GRUEN));
    };
    if !pult {
        let n = a.gemeldet().count();
        return (p.kreist() && n > 0).then(|| (fuell(&t("{} Funde auf der Karte (M). Schneller geht es selbst am Pult: F2."), &[format!("{n}")]), GRUEN));
    }
    let fund = |s: &str| fuell(&t(s), &[format!("{}", f.nr)]);
    if f.erkannt() {
        return Some((fund("Fund {} ist erkannt und steht auf der Karte. W S: der nächste."), GRUEN));
    }
    if f.wissen >= NENNEN_AB {
        let n = f.namen();
        let namen: Vec<String> = n.iter().enumerate().filter(|(i, _)| f.falsch >> i & 1 == 0).map(|(i, a)| format!("{} {}", i + 1, t(a.name()))).collect();
        return Some((format!("{}   {}", fund("Fund {}: Welcher Name passt zum Klangbild rechts?"), namen.join("   ")), WARM));
    }
    if f.aufnahme < 0.3 && f.spur.is_some() {
        return Some((fund("Fund {} ist auf dem Radar: alle zehn Sekunden ein neues Echo."), GRUEN));
    }
    if f.aufnahme < 0.3 && f.alter > 3.0 {
        return Some((fund("Fund {} schweigt gerade. W S: einen anderen wählen."), WARM));
    }
    Some((fund(if a.hoert { "Fund {} wird abgehört …" } else { "Fund {}: linke Maustaste halten, um ihn abzuhören." }), WARM))
}

/// over the picture in the Pegasus
pub fn zeichnen(ui: &mut Ui, w: i32, h: i32, s: &Spiel, p: &Panzer, e: f64) {
    let Some(a) = funde(s) else { return };
    let pult = p.am_pult().is_some();
    if let Some((z, farbe)) = rat(a, p, pult) {
        let px = (15.0 * e) as i32;
        let b = text_w(&z, px);
        let (x, y) = ((w - b) / 2, h - (132.0 * e) as i32);
        if pult {
            ui.draw_color(0x9014_161C);
            ui.draw_rrect(x - (12.0 * e) as i32, y - (19.0 * e) as i32, b + (24.0 * e) as i32, (28.0 * e) as i32, (6.0 * e) as i32);
        }
        text(ui, x, y, &z, px, true, farbe);
    }
}

// ---- the other vehicles

/// the finds in the picture of a vehicle: at most the six nearest; `punkt`: a place in the window
pub fn im_blick(z: &mut Stift, w: i32, h: i32, s: &Spiel, p: &Panzer, sicht: &game::View, punkt: &dyn Fn(Vec3) -> Option<[f64; 2]>) {
    let Some(a) = funde(s).filter(|_| p.seite == s.gefecht.as_ref().map_or(0, |g| g.seite)) else { return };
    let e = z.e;
    let hier = p.lage(&s.sim).pos;
    let weit = |f: &Fund| sqrt((f.ort[0] - hier.x) * (f.ort[0] - hier.x) + (f.ort[1] - hier.z) * (f.ort[1] - hier.z));
    let mut l: Vec<&Fund> = a.gemeldet().filter(|f| f.genau() && f.alter < 120.0).collect();
    l.sort_by(|a, b| weit(a).total_cmp(&weit(b)));
    // (names that would lie on one another: the nearer one's stays, the other keeps its mark)
    let mut namen: Vec<[f64; 4]> = Vec::new();
    for f in l.into_iter().take(6) {
        let d = weit(f);
        let boden = s.karte.as_ref().map_or(hier.y, |k| k.gelaende.hoehe(f.ort[0], f.ort[1]));
        let farbe = blass(0xD0FF_8A6A, f);
        // (on the compass)
        if p.platz != Platz::Kommandant || p.jet().is_some() {
            let grad = 180.0 / core::f64::consts::PI;
            let kurs = atan2(f.ort[0] - sicht.eye.x, sicht.eye.z - f.ort[1]);
            let um = game::camera::wrap_angle(kurs - atan2(sicht.forward.x, -sicht.forward.z)) * grad;
            if um.abs() < 34.0 {
                let (x, y) = (0.5 * f64::from(w) + um * 5.0 * e, f64::from(h) - 14.0 * e);
                z.linie([x, y], [x - 4.0 * e, y + 7.0 * e], 1.8, farbe);
                z.linie([x, y], [x + 4.0 * e, y + 7.0 * e], 1.8, farbe);
            }
        }
        let Some(q) = punkt(Vec3::new(f.ort[0], f.spur.as_ref().map_or(boden + 5.0, |x| x.hoehe), f.ort[1])).filter(|q| q[0] > 20.0 && q[1] > 20.0 && q[0] < f64::from(w) - 20.0 && q[1] < f64::from(h) - 60.0 * e) else { continue };
        let r = 5.0 * e;
        for (breit, c) in [(3.4, 0x7000_0000u32), (1.5, farbe)] {
            for (x, y) in [(-1.0, 0.0), (1.0, 0.0)] {
                z.linie([q[0] + x * r, q[1]], [q[0], q[1] - r], breit, c);
                z.linie([q[0] + x * r, q[1] + y], [q[0], q[1] + r], breit, c);
            }
        }
        let zeile = format!("{}  ·  {}", t(f.kenntnis().name()), if d < 950.0 { format!("{} m", (d / 10.0 + 0.5) as i64 * 10) } else { fuell(&t("{} km"), &[format!("{:.1}", d / 1000.0).replace('.', if ui::i18n::language_code() == "de" { "," } else { "." })]) });
        let (x, y) = (q[0], q[1] - r - 6.0 * e);
        let feld = [x, y - 11.0 * e, x + f64::from(text_w(&zeile, (11.0 * e) as i32)), y + 3.0 * e];
        if frei(&namen, &feld, 4.0 * e) {
            wort(z, x, y, &zeile, 11.0, farbe, false);
            namen.push(feld);
        }
    }
}

/// the howitzer's map: the finds, each with its digit
pub fn ziele(z: &mut Stift, w: i32, h: i32, s: &Spiel, hoehe: f64, punkt: &dyn Fn(Vec3) -> Option<[f64; 2]>) {
    let Some(a) = funde(s) else { return };
    let e = z.e;
    let drin = |q: &[f64; 2]| q[0] > -300.0 && q[1] > -300.0 && q[0] < f64::from(w) + 300.0 && q[1] < f64::from(h) + 300.0;
    let mut n = 0;
    let mut texte: Vec<[f64; 4]> = Vec::new();
    for (i, f) in a.am_boden().enumerate() {
        n += 1;
        let farbe = blass(0xF0FF_8A6A, f);
        let l: Vec<Option<[f64; 2]>> = rund(f, 32).into_iter().map(|p| punkt(Vec3::new(p[0], hoehe, p[1])).filter(drin)).collect();
        for k in 0..l.len() {
            if let (Some(a), Some(b)) = (l[k], l[(k + 1) % l.len()]) {
                z.linie(a, b, 3.4, 0x7000_0000);
                z.linie(a, b, 1.6, farbe);
            }
        }
        if let Some(q) = punkt(Vec3::new(f.ort[0], hoehe, f.ort[1])).filter(drin) {
            let ziffer = if i < ZIFFERN { format!("[{}]  ", i + 1) } else { String::new() };
            let zeilen = [format!("{ziffer}{}", t(f.kenntnis().name())), format!("{} %  ·  {}", sicher(f.wissen), alter(f.alter))];
            let halb = |k: usize, px: f64| 0.5 * f64::from(text_w(&zeilen[k], (px * e) as i32));
            // (the digit always; the second line where it finds room)
            wort(z, q[0], q[1] - 12.0 * e, &zeilen[0], 14.0, farbe, true);
            texte.push([q[0] - halb(0, 14.0), q[1] - 26.0 * e, q[0] + halb(0, 14.0), q[1] - 8.0 * e]);
            let feld = [q[0] - halb(1, 11.0), q[1] + 9.0 * e, q[0] + halb(1, 11.0), q[1] + 23.0 * e];
            if frei(&texte, &feld, 3.0 * e) {
                wort(z, q[0], q[1] + 20.0 * e, &zeilen[1], 11.0, farbe, true);
                texte.push(feld);
            }
        }
    }
    if n > 0 {
        let hilfe = fuell(&t("1 bis {}: auf einen Fund der Aufklärer richten"), &[format!("{}", n.min(ZIFFERN))]);
        wort(z, 0.5 * f64::from(w), 0.5 * f64::from(h) + 100.0 * e, &hilfe, 13.0, 0xE0FF_8A6A, true);
    }
}
