// kapitel_text -- (wave 5, the story) the whole story to be read: game2 --kapitel-text FILE.md
//
// A player who asks everything there is to ask plays the six chapters in the replica of the market (t_kapitel.rs) and writes down what
// is said, in the order it is played; behind it the notebook, the cash book, and what this player did not hear, person by person.

use alloc::format;
use alloc::string::String;

use game2_core::erzaehlung::Erzaehlung;
use game2_core::spiel::geld;

use crate::out;
use crate::t_kapitel::{spiel, weiter, Buch, Held};

const LEUTE: [&str; 11] = ["lindner", "hagedorn", "wendt", "sommer", "liesel", "wirt", "pfeiffer", "brandes", "grabow", "achenbach", "thiele"];

fn schreiben() -> Result<String, String> {
    let mut s = spiel(true)?;
    s.ankommen();
    let mut h = Held::neu(s);
    h.buch = Some(Buch::default());
    weiter(&mut h, 0, &mut |n, h| {
        // (after each chapter everybody once, and an instalment for Hagedorn while there is one to pay)
        for name in LEUTE {
            if h.wo(name).is_some() {
                h.reden(name, &[]);
            }
        }
        for _ in 0..if n == 2 { 5 } else { 0 } {
            h.s.story.state.wallet.balance += 2000;
            h.reden("hagedorn", &["Hier sind zwanzig"]);
        }
        if n >= 5 {
            h.reden("onkel", &[]);
        }
        if n == 6 {
            h.reden("rat", &[]);
        }
    });
    let fehler = h.fehler.join("\n");
    let b = h.buch.take().unwrap_or_default();
    let mut t = String::from("# Die Geschichte von Gerbersheim\n\nSo, wie man sie spielt, wenn man alles fragt, was sich fragen lässt (game2 --kapitel-text). Schräg nach dem Strich: was der Spieler sagt.\n");
    t.push_str(&b.text);
    let e = Erzaehlung::eingebaut(&alloc::sync::Arc::new(game2_core::gelaende::Gelaende::eingebaut()?))?;
    t.push_str("\n## Das Notizbuch\n");
    let mut gruppe = "";
    for n in &e.notizen {
        if gruppe != n.gruppe {
            gruppe = &n.gruppe;
            t.push_str(&format!("\n**{gruppe}**\n\n"));
        }
        t.push_str(&format!("- {}\n", n.text));
    }
    t.push_str("\n**Die Zeichen**\n\n");
    for z in &e.zeichen {
        t.push_str(&format!("- {}\n", z.notiz));
    }
    t.push_str("\n## Das Kassenbuch\n");
    for s in e.seiten.iter().filter(|s| !s.zeilen.is_empty()) {
        t.push_str(&format!("\n**{}**\n\n| Tag | | ein | aus |\n|---|---|---|---|\n", s.monat));
        for z in &s.zeilen {
            let g = |v: i64| if v > 0 { geld(v) } else { String::new() };
            t.push_str(&format!("| {} | {} | {} | {} |\n", z.tag, z.text, g(z.ein), g(z.aus)));
        }
    }
    t.push_str("\n## Was dieser Spieler nicht gehört hat\n\nZeilen, die nur unter anderen Umständen kommen (früher oder später gefragt, anders geantwortet).\n");
    let i = game2_core::inhalt::Inhalt::eingebaut()?;
    for (name, d) in i.dialoge.iter().filter(|(n, _)| n.starts_with("k_") || n == "lindner" || n == "kassenbuch") {
        let mut kopf = false;
        for x in d.texts() {
            if b.gehoert.contains(&x.text) || b.gesagt.contains(&x.text) || d.speakers.iter().any(|s| s.name.as_ref().is_some_and(|n| n.text == x.text)) {
                continue;
            }
            if !kopf {
                t.push_str(&format!("\n**{name}**\n\n"));
                kopf = true;
            }
            t.push_str(&format!("- {}\n", x.text));
        }
    }
    if !fehler.is_empty() {
        return Err(fehler);
    }
    Ok(t)
}

pub fn run(datei: &str) -> i32 {
    match schreiben() {
        Ok(t) if plat::write_file(datei, t.as_bytes()) => {
            out(&format!("{datei}: {} Wörter\n", t.split_whitespace().count()));
            0
        }
        Ok(_) => {
            out(&format!("game2 --kapitel-text: {datei} lässt sich nicht schreiben\n"));
            1
        }
        Err(e) => {
            out(&format!("game2 --kapitel-text: {e}\n"));
            1
        }
    }
}
