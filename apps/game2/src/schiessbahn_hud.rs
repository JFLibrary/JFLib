// schiessbahn_hud -- (Munster, military round 3) what the player reads at the infantry's range (game2_core schiessbahn.rs): at the left edge under
// the map, the lane, what he has shot there, the exercise under way with its targets one after the other, its result and the best one with this weapon.
// The four corners of the window belong to the other displays.
//
//   zeilen     the lines (the tests read them)
//   zeichnen   the plate with them; the exercise's targets as a row of fields: green hit, red missed, light the one that is up

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::handwaffen::Handwaffe;
use game2_core::schiessbahn::{Bahn, MASSE, WERFER};
use game2_core::spiel::Spiel;

use crate::hud::{Hud, Schrift, GRUEN, HELL, ROT, UR};
use crate::texte::{fuell, t};

/// a result stays so long after the player has left the lane (ticks)
const BLEIBT: u64 = 900;

/// seconds with one place after the point
fn sekunden(v: f64) -> String {
    let z = (v * 10.0 + 0.5) as i64;
    format!("{},{}", z / 10, z % 10)
}

fn waffe<'a>(liste: &'a [Handwaffe], datei: &str) -> &'a str {
    liste.iter().find(|w| w.datei == datei).map_or("", |w| &w.name)
}

/// the lines (the first is the title); empty: nothing to show
pub fn zeilen(s: &Spiel, b: &Bahn) -> Vec<String> {
    let zahl = |v: u32| format!("{v}");
    let (Some(sch), jetzt) = (s.schuetze.as_ref(), s.takt) else { return Vec::new() };
    let frisch = b.ergebnis.filter(|e| jetzt.saturating_sub(e.takt) < BLEIBT);
    let Some(bahn) = b.hier.or(frisch.map(|e| e.bahn)) else { return Vec::new() };
    let mut out = Vec::new();
    out.push(if bahn == WERFER { t("Werferbahn") } else { fuell(&t("Schießbahn: Bahn {}"), &[format!("{}", bahn + 1)]) });
    if let Some(u) = &b.uebung {
        let weit = u.folge.get(u.nr).and_then(|&k| b.ziele.get(k)).map_or(0.0, |z| z.weit);
        out.push(fuell(&t("Übung: Scheibe {} von {}"), &[format!("{}", (u.nr + 1).min(u.folge.len())), format!("{}", u.folge.len())]));
        out.push(if u.oben.is_some() { fuell(&t("Jetzt: {} m"), &[format!("{}", weit as i64)]) } else { t("Achtung ...") });
        out.push(fuell(&t("{} Treffer  ·  {} Ringe  ·  {} s"), &[zahl(u.treffer), zahl(u.ringe), sekunden(u.zeit + u.oben.unwrap_or(0.0))]));
    } else if let Some(e) = frisch {
        out.push(fuell(&t("Ergebnis: {} von {} Ringen"), &[zahl(e.ringe), zahl(10 * e.von)]));
        out.push(fuell(&t("{} von {} Scheiben  ·  {} Schuss  ·  {} s"), &[zahl(e.treffer), zahl(e.von), zahl(e.schuesse), sekunden(e.zeit)]));
        if e.bestwert {
            out.push(t("Neuer Bestwert"));
        }
    } else {
        let z = b.zaehler[bahn];
        out.push(fuell(&t("{} Schuss  ·  {} Treffer  ·  {} Ringe"), &[zahl(z.schuesse), zahl(z.treffer), zahl(z.ringe)]));
    }
    if let Some(l) = b.letzter.filter(|l| jetzt.saturating_sub(l.takt) < 150) {
        if let Some(z) = b.ziele.get(l.ziel) {
            let weit = format!("{}", z.weit as i64);
            out.push(match (l.ringe, MASSE[z.art as usize][3] > 0.0) {
                (0, _) => fuell(&t("{} m: neben den Ringen"), &[weit]),
                (r, true) => fuell(&t("{} m: Ring {}"), &[weit, format!("{r}")]),
                _ => fuell(&t("{} m: Treffer"), &[weit]),
            });
        }
    }
    // ---- the best with the weapon in the hands
    let datei = frisch.map(|e| e.datei).or_else(|| sch.waffe().map(|w| w.datei));
    if let Some(w) = datei.and_then(|d| b.bestwerte.iter().find(|x| x.datei == d)) {
        out.push(fuell(&t("Bestwert {}: {} Ringe, {} s"), &[String::from(waffe(&sch.waffen, &w.datei)), zahl(w.ringe), sekunden(w.zeit)]));
    }
    out
}

/// `h`: the display's pen (ecken.rs)
pub fn zeichnen(h: &mut Hud, s: &Spiel, b: &Bahn) {
    let z = zeilen(s, b);
    if z.is_empty() {
        return;
    }
    const ZEILE: f64 = 26.0;
    const FELD: f64 = 16.0;
    let m = h.m;
    let schrift = |i: usize| if i == 0 { Schrift::neu(19.0, HELL).fett() } else { Schrift::neu(17.0, HELL) };
    let reihe = b.uebung.as_ref().map_or(0, |u| u.folge.len()) as f64;
    let innen = z.iter().enumerate().map(|(i, x)| h.breit(x, schrift(i))).fold(reihe * (FELD + 4.0), f64::max).min(0.36 * m.w);
    let hoch = z.len() as f64 * ZEILE + 22.0 + if reihe > 0.0 { FELD + 10.0 } else { 0.0 };
    // (under the map's corner; on foot nothing else stands at this edge)
    let (x, y) = (m.rand(), m.rand() + if m.klein { 204.0 } else { 232.0 } + 58.0);
    h.platte(x, y, innen + 40.0, hoch, UR, 0.8);
    for (i, t) in z.iter().enumerate() {
        h.text_in(x + 20.0, y + 28.0 + i as f64 * ZEILE, t, innen, schrift(i));
    }
    let Some(u) = &b.uebung else { return };
    let y = y + 18.0 + z.len() as f64 * ZEILE;
    for k in 0..u.folge.len() {
        let farbe = match u.einzeln.get(k) {
            Some(0) => ROT,
            Some(_) => GRUEN,
            None if k == u.nr && u.oben.is_some() => HELL,
            None => 0x50C8_D0C0,
        };
        h.rechteck(x + 20.0 + k as f64 * (FELD + 4.0), y, FELD, FELD, farbe);
    }
}

/// the best results as the file's lines "weapon=rings hits tenths of a second"
pub fn schreiben(b: &Bahn) -> String {
    b.bestwerte.iter().map(|w| format!("{}={} {} {}\n", w.datei, w.ringe, w.treffer, (w.zeit * 10.0 + 0.5) as i64)).collect()
}

/// the file's lines; what does not belong there is left out
pub fn lesen(text: &str) -> Vec<game2_core::schiessbahn::Bestwert> {
    let mut out: Vec<game2_core::schiessbahn::Bestwert> = Vec::new();
    for zeile in text.lines() {
        let Some((datei, werte)) = zeile.trim().split_once('=') else { continue };
        let v: Vec<u32> = werte.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        let bekannt = game2_core::handwaffen::DATEIEN.iter().any(|d| d.0 == datei);
        if let (true, [ringe @ 0..=1000, treffer @ 1..=100, zehntel @ 0..=100_000]) = (bekannt && out.iter().all(|x| x.datei != datei), &v[..]) {
            out.push(game2_core::schiessbahn::Bestwert { datei: String::from(datei), ringe: *ringe, treffer: *treffer, zeit: *zehntel as f64 / 10.0 });
        }
    }
    out
}

