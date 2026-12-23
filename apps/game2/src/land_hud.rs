// land_hud -- (the region) what one reads while a barracks is being taken: its name, how far it is, why it does not go on; the mast beside it
// says the same (bild_fahnen.rs)

use alloc::format;
use alloc::string::String;

use game2_core::land_kaserne::EINNEHMEN;
use game2_core::spiel::Spiel;
use ui::*;

use crate::app::text_w;
use crate::landkarte::farbe;
use crate::texte::{fuell, t};

/// (the scripts and the tests) the line and what stands under it, the bar's share (0 .. 1), the side it goes to
pub fn stand(s: &Spiel) -> Option<(String, String, f64, u8)> {
    let k = s.karte.as_ref()?.kasernen.as_ref()?;
    let (n, streitig) = k.hier?;
    let q = k.liste.get(n)?;
    let mein = crate::spielerkarte::meine_seite(s);
    if q.seite == Some(mein) {
        return None;
    }
    let titel = fuell(&t("Kaserne {}"), &[q.name.clone()]);
    let zeile = if streitig { t("Gegner in der Nähe: erst müssen sie weg.") } else { fuell(&t("wird eingenommen: noch {} s"), &[format!("{}", (EINNEHMEN - q.uhr) as i64 + 1)]) };
    Some((titel, zeile, (q.uhr / EINNEHMEN).clamp(0.0, 1.0), mein))
}

/// at a loading ramp: what it is called, what one can do there
fn rampe(s: &Spiel) -> Option<(String, String)> {
    let b = s.karte.as_ref()?.bahn.as_ref()?;
    let h = b.halte.get(b.hier?)?;
    let zeile = match s.bahn_grund() {
        Some(g) => t(g),
        None if s.bahn_ziele().is_empty() => t("Von hier führt kein Gleis zu eigenen Städten."),
        None => t("M: Karte öffnen und das Ziel wählen"),
    };
    Some((fuell(&t("Verladerampe {}"), &[h.name.clone()]), zeile))
}

/// under everything else that is written: while the train goes the picture is dark
pub fn fahrt(ui: &mut Ui, w: i32, h: i32, s: &Spiel) {
    let Some(b) = s.karte.as_ref().and_then(|k| k.bahn.as_ref()) else { return };
    let (Some(f), d) = (b.fahrt, b.dunkel()) else { return };
    ui.draw_color(((d * 255.0) as u32) << 24);
    ui.draw_rect(0, 0, w, h);
    if d > 0.6 {
        let text = fuell(&t("Mit der Bahn nach {}, {} km"), &[b.halte[f.nach].name.clone(), format!("{:.0}", f.km)]);
        let px = ui.dp(22);
        ui.draw_color(0x00E8_E8DE | (((d - 0.6) * 2.5 * 255.0) as u32).min(255) << 24);
        ui.draw_text((w - text_w(&text, px)) / 2, h / 2, &text, ((px as u32) << 16) | FONT_REG);
        ui.sem_rect(K_TEXT, 0, [0, h / 2 - px, w, 2 * px], Some(&text), 0);
    }
}

pub fn zeichnen(ui: &mut Ui, w: i32, h: i32, s: &Spiel) {
    let mein = crate::spielerkarte::meine_seite(s);
    let Some((titel, zeile, k, seite)) = stand(s).or_else(|| rampe(s).map(|(a, b)| (a, b, -1.0, mein))) else { return };
    let (px, klein) = (ui.dp(19), ui.dp(15));
    let b = text_w(&titel, px).max(text_w(&zeile, klein)).max(ui.dp(260)) + ui.dp(36);
    // (at a ramp nothing goes on: no bar)
    let hh = if k < 0.0 { ui.dp(66) } else { ui.dp(84) };
    let (x, y) = ((w - b) / 2, (h * 14 / 100).max(ui.dp(76)));
    ui.draw_color(0xD014_1813);
    ui.draw_rrect(x, y, b, hh, ui.dp(5));
    ui.sem_rect(K_TEXT, 0, [x, y, b, hh], Some(&format!("{titel}, {zeile}")), 0);
    let mut text = |y: i32, z: &str, px: i32, fett: bool, farbe: u32| {
        ui.draw_color(farbe);
        ui.draw_text(x + (b - text_w(z, px)) / 2, y, z, ((px as u32) << 16) | if fett { FONT_BOLD } else { FONT_REG });
    };
    text(y + if k < 0.0 { hh * 38 / 100 } else { hh * 32 / 100 }, &titel, px, true, 0xFFFF_FFFF);
    text(y + if k < 0.0 { hh * 74 / 100 } else { hh * 58 / 100 }, &zeile, klein, false, 0xFFC8_CCBC);
    if k < 0.0 {
        return;
    }
    let (bx, bb, by, bh) = (x + ui.dp(18), b - ui.dp(36), y + hh - ui.dp(18), ui.dp(7));
    ui.draw_color(0xFF2C_3228);
    ui.draw_rect(bx, by, bb, bh);
    ui.draw_color(farbe(Some(seite)));
    ui.draw_rect(bx, by, (bb as f64 * k) as i32, bh);
}
