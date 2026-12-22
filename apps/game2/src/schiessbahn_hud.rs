// schiessbahn_hud -- (Munster, military round 3) what the player reads at the infantry's range (game2_core schiessbahn.rs): at the left edge, half way
// down, the lane, what he has shot there, the exercise under way with its targets one after the other, its result and the best one with this weapon.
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
use ui::*;

use crate::app::text_w;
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

pub fn zeichnen(ui: &mut Ui, h: i32, s: &Spiel, b: &Bahn) {
    let z = zeilen(s, b);
    if z.is_empty() {
        return;
    }
    let (m, lh, pad) = (ui.dp(16), ui.dp(22), ui.dp(10));
    let feld = ui.dp(14);
    let reihe = b.uebung.as_ref().map_or(0, |u| u.folge.len() as i32);
    let breit = z.iter().map(|x| text_w(x, ui.dp(15))).max().unwrap_or(0).max(reihe * (feld + ui.dp(4))) + 2 * pad;
    let hoch = z.len() as i32 * lh + 2 * pad - ui.dp(4) + if reihe > 0 { feld + ui.dp(8) } else { 0 };
    // (a little over the middle: below it the weapon and its bar)
    let y = (h * 2 / 5 - hoch / 2).max(m);
    ui.draw_color(0xB01A_1E28);
    ui.draw_rrect(m, y, breit, hoch, ui.dp(8));
    for (i, x) in z.iter().enumerate() {
        ui.next_rect_px(m + pad, y + pad + i as i32 * lh, breit - 2 * pad, lh);
        ui.text(if i == 0 { TS_BODY_STRONG } else { TS_BODY }, x);
    }
    let Some(u) = &b.uebung else { return };
    let y = y + pad + z.len() as i32 * lh + ui.dp(4);
    for k in 0..u.folge.len() {
        let x = m + pad + k as i32 * (feld + ui.dp(4));
        let farbe = match u.einzeln.get(k) {
            Some(0) => 0xFFC8_4A3A,
            Some(_) => 0xFF6F_B04A,
            None if k == u.nr && u.oben.is_some() => 0xFFF2_E6B8,
            None => 0x50C8_D0C0,
        };
        ui.draw_color(farbe);
        ui.draw_rrect(x, y, feld, feld, ui.dp(3));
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

