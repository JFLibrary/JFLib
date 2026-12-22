// fahrten_hud -- (wave 5, part 2) what the window writes about the errands, the taxi and the way there (app.rs draws it over the picture)
//
//   zeichnen   the errand that runs and what comes next of it, under the quest; what the passenger says; the next turn of the way in the
//              car, a small arrow with the street it leads into; the name of the street one has just come into, on an enamelled sign as
//              it hangs at its corners, for a few seconds
//   ziel       where it goes, for the town's plan (stadtplan.rs)
//
// No meters: how content the passenger is they say themselves.

use alloc::format;
use alloc::string::String;

use game2_core::fahrten::Wo;
use game2_core::netz::Richtung;
use game2_core::spiel::{gier_von_iso, Modus, Spiel};
use game2_core::wegweiser::{self, Weisung};
use physics::Vec3;
use ui::*;

use crate::app::{text_w, App2};
use crate::stadtplan::Plan;
use crate::texte::{fuell, t};

/// how long a street's sign stays (ticks), how long it comes and goes
const SCHILD: u64 = 270;
const BLENDE: f64 = 24.0;

/// what the window remembers between two frames
#[derive(Default)]
pub struct Merk {
    /// the street one is in, since which tick
    strasse: String,
    seit: u64,
    /// one that has just begun (it counts once one is in it for a moment: crossings are short)
    neu: Option<(String, u64)>,
    /// the way's next turn and when it was asked for
    weisung: Option<Weisung>,
    gefragt: u64,
}

/// where the errand or the passenger wants to go, and what it is called there
pub fn ziel(s: &Spiel) -> Option<(Vec3, String)> {
    let f = s.fahrten.as_ref()?;
    if let Some(z) = f.taxi.ziel() {
        let h = &f.daten.halte[z as usize];
        return Some((h.ort, t(&h.schild)));
    }
    f.zettel().map(|z| (z.ziel, t(&z.schild)))
}

fn blasser(farbe: u32, k: f64) -> u32 {
    let a = ((farbe >> 24) as f64 * k.clamp(0.0, 1.0)) as u32;
    farbe & 0x00FF_FFFF | a << 24
}

fn fx(v: f64) -> i32 {
    (v * 256.0) as i32
}

/// the arrow of a turn in a square of `g` px at (x, y)
fn pfeil(ui: &mut Ui, art: Richtung, x: f64, y: f64, g: f64, farbe: u32) {
    let q = |a: f64, b: f64| [x + a * g, y + b * g];
    let linien: &[([f64; 2], [f64; 2])] = match art {
        Richtung::Gerade => &[([0.5, 0.95], [0.5, 0.08]), ([0.5, 0.08], [0.24, 0.36]), ([0.5, 0.08], [0.76, 0.36])],
        Richtung::Links => &[([0.68, 0.95], [0.68, 0.38]), ([0.68, 0.38], [0.08, 0.38]), ([0.08, 0.38], [0.34, 0.12]), ([0.08, 0.38], [0.34, 0.64])],
        Richtung::Rechts => &[([0.32, 0.95], [0.32, 0.38]), ([0.32, 0.38], [0.92, 0.38]), ([0.92, 0.38], [0.66, 0.12]), ([0.92, 0.38], [0.66, 0.64])],
        Richtung::Wende => &[([0.78, 0.95], [0.78, 0.18]), ([0.78, 0.18], [0.26, 0.18]), ([0.26, 0.18], [0.26, 0.88]), ([0.26, 0.88], [0.04, 0.64]), ([0.26, 0.88], [0.48, 0.64])],
    };
    ui.draw_color(farbe);
    for (a, b) in linien {
        let (a, b) = (q(a[0], a[1]), q(b[0], b[1]));
        ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(0.13 * g));
    }
}

/// over the picture (see the module header); `oben`: below what is at the top right already
pub fn zeichnen(ui: &mut Ui, w: i32, h: i32, s: &Spiel, plan: &Plan, m: &mut Merk, oben: i32) {
    let Some(f) = &s.fahrten else { return };
    let rand = ui.dp(16);
    // ---- the errand
    if let Some(z) = f.zettel() {
        let lohn = fuell(&t("Botenlohn: {}"), &[crate::texte::geld(z.lohn)]);
        App2::block(ui, w - rand, oben, 2, &[t(&z.titel), fuell(&t(z.schritt), &[t(&z.schild)]), lohn], true);
    }
    // ---- what the passenger says
    if let Some(x) = f.taxi.sagt.as_ref().filter(|x| s.takt < x.bis) {
        let satz = if x.werte.is_empty() { t(&x.text) } else { fuell(&t(&x.text), &x.werte) };
        App2::block(ui, w / 2, h - rand - ui.dp(154), 1, &[format!("„{satz}“")], false);
    }
    // ---- the way: in the car, with somebody or something in it to bring
    let unterwegs = s.modus == Modus::ImAuto && (f.taxi.ziel().is_some() && f.taxi.besetzt() || f.zettel().is_some_and(|_| f.lauf.is_some_and(|l| l.wo != Wo::Hand)));
    if !unterwegs {
        m.weisung = None;
        m.gefragt = 0;
    } else if let Some((p, name)) = ziel(s) {
        if s.takt >= m.gefragt + 12 || s.takt < m.gefragt || m.gefragt == 0 {
            let l = s.auto_lage();
            m.weisung = wegweiser::weisung(&f.netz, l.pos, gier_von_iso(&l), p);
            m.gefragt = s.takt.max(1);
        }
        if let Some(x) = &m.weisung {
            let (art, wohin, weit) = match x.abbiegen {
                _ if x.wenden => (Richtung::Wende, t("Umdrehen, wo Platz ist"), None),
                Some((d, k)) => (f.netz.wege[k as usize].art, String::from(wegweiser::strasse_nach(&f.netz, k)), Some(d)),
                None => (Richtung::Gerade, name, Some(x.rest)),
            };
            let zeile = match weit {
                Some(d) if d >= 15.0 => format!("{wohin}  ·  {}", fuell(&t("{} m"), &[format!("{}", ((d / 10.0 + 0.5) as i64) * 10)])),
                _ => wohin,
            };
            let (px, g) = (ui.dp(17), ui.dp(26));
            let (bw, bh) = (text_w(&zeile, px) + g + ui.dp(34), ui.dp(42));
            let (x0, y0) = (rand, h - rand - ui.dp(44) - ui.dp(52));
            ui.draw_color(0xB01A_1E28);
            ui.draw_rrect(x0, y0, bw, bh, ui.dp(8));
            pfeil(ui, art, (x0 + ui.dp(10)) as f64, (y0 + ui.dp(8)) as f64, g as f64, 0xFFFF_E9B0);
            ui.next_rect_px(x0 + g + ui.dp(20), y0 + ui.dp(10), bw - g - ui.dp(26), ui.dp(24));
            ui.text(TS_BODY_STRONG, &zeile);
        }
    }
    // ---- the street
    let hier = plan.strasse_bei(s.fokus());
    if hier.is_empty() || hier == m.strasse {
        m.neu = None;
    } else if m.neu.as_ref().is_none_or(|n| n.0 != hier || s.takt < n.1) {
        m.neu = Some((String::from(hier), s.takt));
    } else if m.neu.as_ref().is_some_and(|n| s.takt > n.1 + 45) {
        m.strasse = String::from(hier);
        m.seit = s.takt;
        m.neu = None;
    }
    let alter = s.takt.saturating_sub(m.seit);
    if !m.strasse.is_empty() && alter < SCHILD && s.takt >= m.seit && s.gespraech.is_none() {
        let k = (alter as f64 / BLENDE).min((SCHILD - alter) as f64 / BLENDE).clamp(0.0, 1.0);
        let px = ui.dp(20);
        let (bw, bh) = (text_w(&m.strasse, px) + ui.dp(36), ui.dp(38));
        let (x, y) = ((w - bw) / 2, rand);
        ui.draw_color(blasser(0x7000_0000, k));
        ui.draw_rrect(x + ui.dp(2), y + ui.dp(3), bw, bh, ui.dp(5));
        ui.draw_color(blasser(0xFF1B_3A6B, k));
        ui.draw_rrect(x, y, bw, bh, ui.dp(5));
        ui.draw_color(blasser(0xFFF3_F1E8, k));
        ui.draw_frame(x + ui.dp(3), y + ui.dp(3), bw - ui.dp(6), bh - ui.dp(6), ui.dp(3), ui.dp(1).max(1));
        ui.draw_text(x + ui.dp(18), y + ui.dp(6), &m.strasse, ((px as u32) << 16) | FONT_BOLD);
    }
}
