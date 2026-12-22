// pegasus_hud -- (Munster) what the player sees of the Pegasus and of the E-3A over the picture, and of what they found
//
//   karte      the finds, the directions and the autopilot's way on the player's map (spielerkarte.rs), in its style: the other side's colour, the
//              kind's sign once it is known, a question mark before, how sure it is, how long ago; only what the crew put on the map
//   rat        at a desk: what to do next in one line, the names to choose from
//   autopilot  what the autopilot does, for the corner beside the plane
//   im_blick   in every vehicle: a small mark where a find is, its name, how far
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
use physics::math::{sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::text_w;
use crate::hud::{komma, Blick, Griff, Hud, Schrift, ROT};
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

/// on foot at its door: the key that lets the stairs down or shuts them
pub fn tuer(s: &Spiel) -> Option<Griff> {
    let g = s.gefecht.as_ref().filter(|_| s.modus == Modus::ZuFuss)?;
    let k = g.an_der_tuer(&s.sim, s.figur.position)?;
    Some(Griff::neu("T", "LS_drücken", if g.panzer[k].offen { "Tür und Treppe schließen" } else { "Tür und Treppe öffnen" }))
}

/// (a script's run only, not translated) where the player sits in it, whether its autopilot is off or waits (what it flies the display says)
pub fn skript(s: &Spiel) -> Vec<String> {
    let Some((p, k)) = drin(s) else { return Vec::new() };
    let sitz = match (p.platz, p.am_pult()) {
        (_, Some(n)) => format!("Pult {}", n + 1),
        (Platz::Fahrer, _) => String::from("Pilot"),
        _ => String::from("von außen"),
    };
    let mut v = alloc::vec![format!("{}: {sitz}", if p.bau.art == Art::E3A { "E-3A" } else { "Pegasus" })];
    if !k.bahn.an || !p.kreist() {
        v.push(String::from(if k.bahn.an { "Autopilot: wartet" } else { "Autopilot: aus" }));
    }
    v
}

/// which desk he sits at
pub fn pult(p: &Panzer) -> Option<String> {
    let (z, _) = p.pegasus()?;
    let n = p.am_pult()?;
    Some(if z.pulte.get(n).is_some_and(|q| q.leitung) { t("Platz der Leitung") } else { fuell(&t("Pult {}"), &[format!("{}", n + 1)]) })
}

/// what the autopilot does (empty: it is off); whether it only waits for the height
pub fn autopilot(p: &Panzer) -> (Vec<String>, bool) {
    let Some((_, k)) = p.pegasus().filter(|k| k.1.bahn.an) else { return (Vec::new(), false) };
    let b = &k.bahn;
    if !p.kreist() {
        return (alloc::vec![t("Autopilot wartet")], true);
    }
    let zehner = |v: f64| format!("{}", (v / 10.0 + 0.5) as i64 * 10);
    (alloc::vec![t(if b.form == Form::Kreis { "Autopilot: Kreis" } else { "Autopilot: Rennbahn" }), fuell(&t("Radius {} m"), &[zehner(b.radius)]), fuell(&t("Höhe {} m"), &[zehner(b.hoehe)])], false)
}

/// what helps now: at a desk, in the pilot's seat (None: nothing to say)
pub fn rat(s: &Spiel, p: &Panzer) -> Option<Vec<Griff>> {
    p.pegasus()?;
    let (a, pult) = (funde(s)?, p.am_pult().is_some());
    let sag = |z: String| Some(alloc::vec![Griff::wort(z)]);
    if !a.an {
        return if pult { sag(t("Am Boden hören die Antennen nichts: erst starten, dann übernimmt der Autopilot (V).")) } else { None };
    }
    let Some(f) = a.wahl() else {
        if a.radar {
            return sag(t("Das Radar sieht, was fliegt; wer am Boden funkt, wird angepeilt."));
        }
        return sag(t("Die Antennen suchen. Ein Kreis um das Gelände bringt Peilungen aus vielen Richtungen."));
    };
    if !pult {
        let n = a.gemeldet().count();
        return if p.kreist() && n > 0 { sag(fuell(&t("{} Funde auf der Karte (M). Schneller geht es selbst am Pult: F2."), &[format!("{n}")])) } else { None };
    }
    let fund = |s: &str| fuell(&t(s), &[format!("{}", f.nr)]);
    if f.erkannt() {
        return Some(alloc::vec![Griff::wort(fund("Fund {} ist erkannt und steht auf der Karte.")), Griff::neu("W S", "", "der nächste")]);
    }
    if f.wissen >= NENNEN_AB {
        let n = f.namen();
        const ZIFFER: [&str; 5] = ["1", "2", "3", "4", "5"];
        let mut v = alloc::vec![Griff::wort(fund("Fund {}: Welcher Name passt zum Klangbild rechts?"))];
        v.extend(n.iter().enumerate().filter(|(i, _)| f.falsch >> i & 1 == 0).map(|(i, a)| Griff::mit(ZIFFER.get(i).copied().unwrap_or(""), "", t(a.name()))));
        return Some(v);
    }
    if f.aufnahme < 0.3 && f.spur.is_some() {
        return sag(fund("Fund {} ist auf dem Radar: alle zehn Sekunden ein neues Echo."));
    }
    if f.aufnahme < 0.3 && f.alter > 3.0 {
        return Some(alloc::vec![Griff::wort(fund("Fund {} schweigt gerade.")), Griff::neu("W S", "", "einen anderen wählen")]);
    }
    if a.hoert { sag(fund("Fund {} wird abgehört …")) } else { Some(alloc::vec![Griff::mit("maus-l", "RB", fund("halten: Fund {} abhören"))]) }
}

// ---- the other vehicles

/// the finds in the picture of a vehicle: at most the six nearest
pub fn im_blick(h: &mut Hud, s: &Spiel, p: &Panzer, b: &Blick) {
    let Some(a) = funde(s).filter(|_| p.seite == s.gefecht.as_ref().map_or(0, |g| g.seite)) else { return };
    let hier = p.lage(&s.sim).pos;
    let weit = |f: &Fund| sqrt((f.ort[0] - hier.x) * (f.ort[0] - hier.x) + (f.ort[1] - hier.z) * (f.ort[1] - hier.z));
    let mut l: Vec<&Fund> = a.gemeldet().filter(|f| f.genau() && f.alter < 120.0).collect();
    l.sort_by(|a, b| weit(a).total_cmp(&weit(b)));
    // (names that would lie on one another: the nearer one's stays, the other keeps its mark)
    let mut namen: Vec<[f64; 4]> = Vec::new();
    for f in l.into_iter().take(6) {
        let d = weit(f);
        let boden = s.karte.as_ref().map_or(hier.y, |k| k.gelaende.hoehe(f.ort[0], f.ort[1]));
        let Some(q) = b.punkt(Vec3::new(f.ort[0], f.spur.as_ref().map_or(boden + 5.0, |x| x.hoehe), f.ort[1])).filter(|q| q[0] > 20.0 && q[1] > 20.0 && q[0] < b.w - 20.0 && q[1] < b.h - 60.0) else { continue };
        h.raute(q, 9.0, blass(ROT, f));
        let zeile = format!("{}  ·  {}", t(f.kenntnis().name()), if d < 950.0 { format!("{} m", (d / 10.0 + 0.5) as i64 * 10) } else { fuell(&t("{} km"), &[komma(d / 1000.0, 1)]) });
        let schrift = Schrift::neu(16.0, blass(crate::hud::HELL, f)).fett().mitte().rand();
        let halb = 0.5 * h.breit(&zeile, schrift);
        let feld = [q[0] - halb, q[1] - 34.0, q[0] + halb, q[1] - 14.0];
        if frei(&namen, &feld, 5.0) {
            h.text(q[0], q[1] - 17.0, &zeile, schrift);
            namen.push(feld);
        }
    }
}

/// the howitzer's map: the finds, each with its digit
pub fn ziele(h: &mut Hud, s: &Spiel, hoehe: f64, b: &Blick) {
    let Some(a) = funde(s) else { return };
    let drin = |q: &[f64; 2]| q[0] > -300.0 && q[1] > -300.0 && q[0] < b.w + 300.0 && q[1] < b.h + 300.0;
    let mut texte: Vec<[f64; 4]> = Vec::new();
    for (i, f) in a.am_boden().enumerate() {
        let farbe = blass(ROT, f);
        let l: Vec<Option<[f64; 2]>> = rund(f, 32).into_iter().map(|p| b.punkt(Vec3::new(p[0], hoehe, p[1])).filter(drin)).collect();
        let striche: Vec<_> = (0..l.len()).filter_map(|k| l[k].zip(l[(k + 1) % l.len()])).collect();
        h.striche(&striche, 1.8, farbe);
        if let Some(q) = b.punkt(Vec3::new(f.ort[0], hoehe, f.ort[1])).filter(drin) {
            let ziffer = if i < ZIFFERN { format!("[{}]  ", i + 1) } else { String::new() };
            let oben = format!("{ziffer}{}", t(f.kenntnis().name()));
            let unten = format!("{} %  ·  {}", sicher(f.wissen), alter(f.alter));
            // (the digit always; the second line where it finds room)
            let (so, su) = (Schrift::neu(18.0, crate::hud::HELL).fett().mitte().rand(), Schrift::neu(15.0, crate::hud::HELL).mitte().rand());
            let (ho, hu) = (0.5 * h.breit(&oben, so), 0.5 * h.breit(&unten, su));
            h.text(q[0], q[1] - 14.0, &oben, so);
            texte.push([q[0] - ho, q[1] - 32.0, q[0] + ho, q[1] - 10.0]);
            let feld = [q[0] - hu, q[1] + 10.0, q[0] + hu, q[1] + 30.0];
            if frei(&texte, &feld, 4.0) {
                h.text(q[0], q[1] + 25.0, &unten, su);
                texte.push(feld);
            }
        }
    }
}

/// where they are, for the small map
pub fn orte(s: &Spiel) -> Vec<[f64; 2]> {
    funde(s).map_or(Vec::new(), |a| a.gemeldet().filter(|f| f.genau() && f.alter < 120.0).map(|f| f.ort).collect())
}

/// how many of the finds the howitzer's gunner can lay on with a digit
pub fn ziffern(s: &Spiel) -> usize {
    funde(s).map_or(0, |a| a.am_boden().count().min(ZIFFERN))
}
