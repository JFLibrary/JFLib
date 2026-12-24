// t_menu -- the group menu: the window's and the story's texts
//
//   every text the window shows itself (texte::FENSTER) and every text of the story (lib/game's texts() of the dialogs, the
//   quests and the items; the use rules' "say") has its English row in locales/ui.tsv, and the catalogue has no row nobody
//   asks for; the "{}" of a row and its English agree; every character of the German and the English texts is in the app's
//   fonts (regular, semibold, bold: what they lack shows as "?"); the money's text in both languages ("3,50 M", "3.50 M")

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::inhalt::Inhalt;

use ui::Style;

use crate::texte::{FENSTER, UI_TSV};
use crate::Ctx;

/// the German texts the game shows: the window's and the story's
pub fn alle_texte() -> Vec<String> {
    let mut v: Vec<String> = FENSTER.iter().map(|s| String::from(*s)).collect();
    v.push(String::from("&Beenden"));
    if let Ok(i) = Inhalt::eingebaut() {
        let story = i.anfang();
        for t in story.texts() {
            v.push(t.text.clone());
        }
        for (_, d) in &i.dialoge {
            for t in d.texts() {
                v.push(t.text.clone());
            }
        }
        for r in &i.regeln {
            if let Some(s) = &r.sage {
                // ({geld:ZÄHLER} becomes "{}" in game2_core before the window translates it)
                let mut t = String::new();
                let mut rest = s.as_str();
                while let Some(a) = rest.find("{geld:") {
                    t.push_str(&rest[..a]);
                    t.push_str("{}");
                    rest = rest[a..].find('}').map_or("", |b| &rest[a + b + 1..]);
                }
                t.push_str(rest);
                v.push(t);
            }
        }
    }
    // (wave 5) the devices on the bench, their parts, faults and spare parts, the customers
    if let Ok(d) = game2_core::geraete::Daten::eingebaut() {
        v.extend(d.texte());
    }
    let gelaende = game2_core::gelaende::Gelaende::eingebaut().map(alloc::sync::Arc::new);
    // (wave 5) the story's cutscenes, marks, cash book and notebook (its talks are the content's dialogs above)
    if let Ok(e) = gelaende.clone().and_then(|g| game2_core::erzaehlung::Erzaehlung::eingebaut(&g)) {
        v.extend(e.texte());
    }
    // (wave 5) what the people of the town say
    v.push(String::from(game2_core::passanten::HINWEIS));
    v.extend(game2_core::passanten::SPRUECHE.iter().map(|s| String::from(s.2)));
    // (wave 5, part 2) the places and the notes of the errands, the taxi's places and what a passenger says
    if let Ok(d) = gelaende.and_then(|g| game2_core::fahrten::Daten::eingebaut(&g)) {
        v.extend(d.texte());
    }
    // (military wave 1) the kinds and the ammunition of the weapons' list
    v.extend(crate::militaer::texte());
    v.extend(crate::app::spectator::TEXTE.iter().map(|s| String::from(*s)));
    v.sort();
    v.dedup();
    v
}

pub fn run(c: &mut Ctx) {
    let mut zeilen: Vec<(String, String)> = Vec::new();
    let mut lines = UI_TSV.lines();
    let kopf = lines.next().unwrap_or("");
    c.check(kopf == "de\ten", || format!("the catalogue's head {kopf:?}"));
    for l in lines {
        let mut p = l.split('\t');
        let (de, en) = (p.next().unwrap_or(""), p.next().unwrap_or(""));
        c.check(p.next().is_none() && !de.is_empty() && !en.is_empty(), || format!("a row of the catalogue: {l:?}"));
        c.check(!zeilen.iter().any(|(d, _)| d == de), || format!("{de:?} twice in the catalogue"));
        c.check(de.matches("{}").count() == en.matches("{}").count(), || format!("{de:?}: the placeholders of the English {en:?}"));
        zeilen.push((String::from(de), String::from(en)));
    }
    let texte = alle_texte();
    c.check(texte.len() >= 80, || format!("only {} texts", texte.len()));
    for t in &texte {
        c.check(zeilen.iter().any(|(d, _)| d == t), || format!("{t:?} has no English row in locales/ui.tsv"));
    }
    for (d, _) in &zeilen {
        c.check(texte.contains(d), || format!("{d:?} in the catalogue, but the game does not show it"));
    }
    // the characters of both languages in the app's fonts
    let st = &style::STYLE;
    let fonts = text::Text::new(st.fonts(), st.font_names());
    let mut chars: Vec<char> = Vec::new();
    for (d, e) in &zeilen {
        for ch in d.chars().chain(e.chars()) {
            if !ch.is_ascii() && !chars.contains(&ch) {
                chars.push(ch);
            }
        }
    }
    for ch in &chars {
        for (font, name) in [(0, "regular"), (1, "semibold"), (2, "bold")] {
            c.check(fonts.has(font, *ch as u32), || format!("{:?} (U+{:04X}) is not in the app's {} font: it shows as \"?\"", ch, *ch as u32, name));
        }
    }
    c.note(&format!("{} Texte, {} Zeichen außerhalb von ASCII ({})", texte.len(), chars.len(), chars.iter().collect::<String>()));
    // the money
    c.check(game2_core::spiel::geld(350) == "3,50", || String::from("3,50"));
    c.check(crate::texte::fuell("{} km/h", &[String::from("18")]) == "18 km/h", || String::from("fuell"));
}
