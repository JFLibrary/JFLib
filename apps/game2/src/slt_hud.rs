// slt_hud -- (Munster) what the player reads at the heavy transporter (game2_core/tieflader.rs); ecken.rs and tasten.rs draw it
//
//   hinweis   at the bottom: driving up the ramps how far and how much to which side, or why it does not go; the keys for the ramps, the chains, the winches
//   ecke      bottom right, in the tractor and at the trailer: what stands on it, each with its weight, whether it is tied down, how much it may carry
//   zeilen    bottom left: the whole train's weight, the beacons
//   stand     the trailer's own state, in place of a speed
//   tasten    its keys on the sheet

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::gefecht::Gefecht;
use game2_core::panzer::Panzer;
use game2_core::spiel::{Modus, Spiel};
use game2_core::tieflader::{Bereit, Nein};

use crate::hud::{komma, Griff, Hud, Schrift, GELB, GRUEN, HELL, LEISE, OL, ROT};
use crate::hud_mini::{Bilder, Quelle};
use crate::texte::{fuell, t};
use crate::welt::Welt;

fn tonnen(kg: f64) -> String {
    // (the sum of nothing is minus nought)
    komma(kg / 1000.0 + 0.0, 1)
}

fn wort(s: &str, w: &[String]) -> Griff {
    Griff::wort(fuell(&t(s), w))
}

/// why a vehicle does not go on it, with both figures
fn nein(n: Nein, name: String) -> Griff {
    let meter = |v: f64| komma(v, 2);
    match n {
        Nein::Schwer(hat, darf) => wort("{} ist zu schwer für den Tieflader: {} t, höchstens {} t.", &[name, tonnen(hat), tonnen(darf)]),
        Nein::Voll(hat, darf) => wort("Zusammen zu schwer für den Tieflader: {} t, höchstens {} t.", &[tonnen(hat), tonnen(darf)]),
        Nein::Breit(hat, darf) => wort("{} ist zu breit für den Tieflader: {} m, höchstens {} m.", &[name, meter(hat), meter(darf)]),
        Nein::Lang(hat, darf) => wort("{} ist zu lang für den Tieflader: {} m, höchstens {} m.", &[name, meter(hat), meter(darf)]),
        Nein::Gelenk => wort("Zwei Wagen mit Gelenk lassen sich hier nicht verzurren.", &[]),
        Nein::Fliegt => wort("Luftfahrzeuge gehören nicht auf den Tieflader.", &[]),
    }
}

fn zurren(b: &Bereit) -> Option<Griff> {
    b.zurrt.then(|| Griff::neu("B", "", if b.fest < b.drauf { "verzurren" } else { "losmachen" }))
}

/// the pad's button for T here: none where its stick is for the field glasses
pub(crate) fn stick(s: &Spiel) -> &'static str {
    if crate::app::pad_glas(s) { "" } else { "LS_drücken" }
}

/// (the ramps go up as long as nothing stands on them: the core says why not)
fn rampen(s: &Spiel, b: &Bereit) -> Griff {
    Griff::neu("T", stick(s), if b.liegen { "Rampen hoch" } else { "Rampen herunter" })
}

/// the key for the hook while the rope hangs on something
fn seil(s: &Spiel, g: &Gefecht, pad: bool) -> Option<Griff> {
    let w = g.winde?;
    let oben = g.auf_dem_deck(&s.sim, w.last, w.auf).is_some();
    let unten = g.panzer.get(w.auf).is_some_and(|p| p.rampen_liegen());
    Some(if w.laeuft != 0.0 {
        Griff::neu("V", if pad { "Y" } else { "" }, "Winden anhalten")
    } else if unten {
        Griff::neu("V", if pad { "Y" } else { "" }, if oben { "Winden an" } else { "Winden ziehen lassen" })
    } else {
        Griff::wort(t("Das Seil hängt: erst die Rampen herunterklappen."))
    })
}

/// one hint at the bottom
pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    let g = s.gefecht.as_ref()?;
    let v = match s.modus {
        Modus::ImAuto => return None,
        Modus::ZuFuss => zu_fuss(s, g),
        Modus::ImPanzer => im_fahrzeug(s, g),
    };
    (!v.is_empty()).then_some(v)
}

fn im_fahrzeug(s: &Spiel, g: &Gefecht) -> Vec<Griff> {
    let mut v = Vec::new();
    let i = g.mein;
    let Some(p) = g.mein().filter(|p| !p.zerstoert()) else { return v };
    let k = g.mein_tieflader(&s.sim);
    let b = k.and_then(|k| g.tieflader_stand(&s.sim, k));
    // ---- the train itself
    if p.tief.is_some() || k.is_some() && k == g.auflieger(i) {
        let Some(b) = b else { return v };
        if g.winde.is_some_and(|w| w.auf == b.auf) {
            v.extend(seil(s, g, true).filter(|_| p.tief.is_none()));
            v.push(Griff::neu("T", stick(s), "Seil aushängen"));
        } else if b.liegen {
            v.extend(zurren(&b));
            v.push(rampen(s, &b));
        } else if b.fest < b.drauf {
            v.push(wort("Die Ladung ist nicht verzurrt", &[]));
            v.extend(zurren(&b));
        }
        return v;
    }
    // ---- up the ramps, along the deck
    let steht = p.tempo(&s.sim).abs() < 0.15;
    if let Some((_, rest, seite, grund)) = g.faehrt_auf(&s.sim) {
        if let Some(n) = grund {
            v.push(nein(n, t(p.bau.art.name())));
            return v;
        }
        if seite.abs() > 0.20 {
            v.push(wort(if seite > 0.0 { "{} cm nach links" } else { "{} cm nach rechts" }, &[format!("{}", (seite.abs() * 100.0 + 0.5) as i64)]));
        }
        if rest > 0.4 {
            v.push(wort("noch {} m", &[komma(rest, 1)]));
        } else if !steht {
            v.push(wort("Halt, hier steht es gut.", &[]));
        }
    }
    if let Some(b) = b {
        v.extend(zurren(&b));
    }
    v
}

fn zu_fuss(s: &Spiel, g: &Gefecht) -> Vec<Griff> {
    let mut v = Vec::new();
    let ort = s.figur.position;
    let hier = g.neben_dem_tieflader(&s.sim, ort).and_then(|k| g.tieflader_stand(&s.sim, k));
    if g.winde.is_some() {
        if g.am_seil(&s.sim, ort) {
            v.extend(seil(s, g, false));
        }
        if hier.is_some() {
            v.push(Griff::neu("T", stick(s), "Seil aushängen"));
        }
        return v;
    }
    // (a rope is offered at what does not drive, and wherever the ramps lie)
    let bereit = g.panzer.iter().any(|p| p.rampen_liegen());
    match g.seil_moeglich(&s.sim, ort) {
        Some(Ok(w)) if bereit || !g.panzer[w.last].faehrt() => v.push(Griff::neu("V", "", "Seil der Winden einhängen")),
        Some(Err(w)) if bereit && hier.is_none() => v.push(Griff::wort(t(w))),
        _ => {}
    }
    if let Some(b) = hier {
        v.push(rampen(s, &b));
        // (with a weapon in hand the key is the weapon's)
        if s.schuetze.as_ref().is_none_or(|x| x.waffe().is_none()) {
            v.extend(zurren(&b));
        }
    }
    if !v.is_empty() && v.iter().all(|x| x.tasten != "V") {
        v.extend(crate::geschuetz_hud::kuppeln(s).filter(|x| x.tasten == "V"));
    }
    v
}

/// in the state's corner, under what is hurt: the train's weight, the beacons
pub fn zeilen(s: &Spiel, p: &Panzer) -> Vec<(String, u32)> {
    let mut v = Vec::new();
    if !p.bau.sattel || p.tief.is_some() {
        return v;
    }
    match s.gefecht.as_ref().and_then(|g| g.auflieger(p.nr).map(|k| &g.panzer[k])) {
        Some(a) => v.push((fuell(&t("Zug: {} t"), &[tonnen(p.gewicht() + a.gewicht() + a.beladen)]), HELL)),
        None => v.push((t("ohne Tieflader"), LEISE)),
    }
    if p.leuchtet {
        v.push((t("Rundumleuchten an"), GELB));
    }
    v
}

/// how the trailer stands
pub fn stand(p: &Panzer) -> Option<String> {
    let (_, z) = (p.tief.as_ref()?, p.zug.as_ref()?);
    let wie = t(if p.rampen_liegen() { "Rampen unten" } else if !p.rampen_oben() { "Die Rampen klappen" } else if z.an.is_some() { "aufgesattelt" } else { "abgestellt" });
    Some(if p.beladen > 0.0 { format!("{wie}  ·  {}", fuell(&t("geladen: {} t"), &[tonnen(p.beladen)])) } else { wie })
}

/// its keys for the sheet: in the tractor, at the trailer, in what stands on it
pub fn tasten(s: &Spiel, p: &Panzer) -> Vec<Griff> {
    let Some(g) = s.gefecht.as_ref() else { return Vec::new() };
    let mut v = Vec::new();
    if p.tief.is_some() || g.auflieger(p.nr).is_some() {
        v.push(Griff::neu("T", stick(s), "Rampen"));
    }
    if g.mein_tieflader(&s.sim).is_some() {
        v.push(Griff::neu("B", "", "verzurren, losmachen"));
    }
    if p.hubarm.is_none() && p.bau.gelenke.iter().any(|x| x.nutzen == game2_core::bauart::Nutzen::Leuchte) {
        v.push(Griff::neu("X", "RS_drücken", "Rundumleuchten"));
    }
    v
}

/// so many loads have a row
const ZEILEN: usize = 5;

/// what stands on the low-loader -> false: nobody sits in its tractor or at it
pub fn ecke(h: &mut Hud, bilder: &mut Bilder, welt: Option<&Welt>, s: &Spiel, p: &Panzer, warten: bool) -> bool {
    let Some(g) = s.gefecht.as_ref() else { return false };
    let Some(k) = (if p.tief.is_some() { Some(p.nr) } else { g.auflieger(p.nr) }) else { return false };
    let (Some(b), Some(bett)) = (g.tieflader_stand(&s.sim, k), g.panzer[k].bau.tiefbett.as_ref()) else { return false };
    let m = h.m;
    let last = g.auf_deck(&s.sim, k);
    let zahl = last.len().min(ZEILEN);
    let mehr = last.len() - zahl;
    let breit = if m.klein { 330.0 } else { 372.0 };
    let hoch = 74.0 + 41.0 * zahl.max(1) as f64 + if mehr > 0 { 26.0 } else { 0.0 } + 40.0;
    let (x, y) = (m.w - m.rand() - breit, m.h - m.rand() - hoch);
    h.platte(x, y, breit, hoch, OL, 0.8);
    h.rechteck(x + breit - 5.0, y, 5.0, hoch, GELB);
    // ---- how much of what it may carry
    let zuviel = b.kg > bett.traegt;
    let summe = fuell(&t("{} von {} t"), &[tonnen(b.kg), format!("{:.0}", bett.traegt / 1000.0)]);
    let sb = h.text(x + breit - 22.0, y + 32.0, &summe, Schrift::neu(18.0, if zuviel { ROT } else { HELL }).fett().rechts());
    h.text_in(x + 22.0, y + 32.0, &t(g.panzer[k].bau.art.name()), breit - 56.0 - sb, Schrift::neu(18.0, HELL).fett());
    h.balken(x + 22.0, y + 44.0, breit - 44.0, 7.0, (b.kg / bett.traegt).min(1.0), if zuviel { ROT } else { GRUEN });
    h.leiste(x + 14.0, y + 62.0, breit - 34.0);
    if zahl == 0 {
        h.text(x + 22.0, y + 94.0, &t("nichts geladen"), Schrift::neu(18.0, LEISE));
    }
    // ---- the loads: a loose one amber
    for (i, &(n, _, fest)) in last.iter().take(zahl).enumerate() {
        let oben = y + 68.0 + 41.0 * i as f64;
        let q = &g.panzer[n];
        let (pw, ph) = (h.px(80.0), h.px(30.0));
        if let Some((bild, ver)) = welt.and_then(|w| bilder.seite(w, &Quelle::Fahrzeug(q.bau.clone()), pw, ph, warten)) {
            let (px, py) = (h.px(x + 60.0) - bild.w / 2, h.px(oben + 19.0) - bild.h / 2);
            h.ui.draw_image(&bild, ver, px, py, bild.w, bild.h);
        }
        let (name, wie) = (t(q.bau.art.name()), t(if fest { "verzurrt" } else { "lose" }));
        let kg = format!("{} t", tonnen(q.gewicht()));
        let kf = Schrift::neu(16.0, HELL).rechts();
        let kb = h.breit(&kg, kf);
        h.stumm(x + breit - 24.0, oben + 17.0, &kg, kf);
        let nf = h.passend(&name, breit - 112.0 - 34.0 - kb, Schrift::neu(18.0, HELL).fett());
        h.stumm(x + 112.0, oben + 17.0, &name, nf);
        h.stumm(x + 112.0, oben + 35.0, &wie, Schrift::neu(15.0, if fest { GRUEN } else { GELB }));
        let feld = [h.px(x + 12.0), h.px(oben), h.px(breit - 34.0), h.px(38.0)];
        h.sage(feld, &format!("{name}, {kg}, {wie}"));
    }
    let mut unten = y + 68.0 + 41.0 * zahl.max(1) as f64;
    if mehr > 0 {
        h.text(x + 112.0, unten + 17.0, &fuell(&t("und {} weitere"), &[format!("{mehr}")]), Schrift::neu(16.0, LEISE));
        unten += 26.0;
    }
    h.leiste(x + 14.0, unten + 4.0, breit - 34.0);
    // ---- the ramps
    let f = Schrift::neu(17.0, if b.liegen || b.bewegt { GELB } else { LEISE }).fett();
    let wo = t(if b.liegen { "unten" } else if b.bewegt { "klappen" } else { "oben" });
    h.griffe(x + 22.0, unten + 32.0, &[Griff::neu("T", stick(s), "Rampen")], Schrift::neu(17.0, HELL).fett(), None);
    h.text(x + breit - 22.0, unten + 32.0, &wo, f.rechts());
    true
}
