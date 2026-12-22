// inhalt -- the story's content (apps/game2/content/spiel/geschichte): the items, the quests, the dialogs and what using
// a thing of the workshop does, read from their text files with lib/game's story systems; checked for content tests
//
//   Inhalt        the definitions (ItemDefs, QuestDefs), the dialogs by name, the use rules; anfang(): the story at the
//                 start (money, the workshop's key, the debts)
//   Regel         use THING [if COND] [do EFFECTS] [say "TEXT"]: the first rule of a thing whose condition holds is what a
//                 press on "use" does there (benutzen.txt)
//
// The German text is each text's key (lib/game's dialogs: the text in the file is its own key); the window translates it
// with its catalogue (apps/game2/src/locales/ui.tsv).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::story::{Cond, Dialog, Effects, ItemDefs, Known, Problem, QuestDefs, Refs, Story};

pub const DINGE: &str = include_str!("../../content/spiel/geschichte/dinge.txt");
pub const AUFTRAEGE: &str = include_str!("../../content/spiel/geschichte/auftraege.txt");
/// (wave 5, the story) the chapters: a quest each; they begin with the flag kapitel.an
pub const KAPITEL: &str = include_str!("../../content/spiel/geschichte/kapitel.txt");
pub const BENUTZEN: &str = include_str!("../../content/spiel/geschichte/benutzen.txt");
/// the dialogs: (name, text)
/// (wave 5: the letters on the workshop's counter last: a save keeps a dialog's number)
pub const DIALOGE: [(&str, &str); 22] = [
    ("hagedorn", include_str!("../../content/spiel/geschichte/hagedorn.txt")),
    ("lindner", include_str!("../../content/spiel/geschichte/lindner.txt")),
    ("theke", include_str!("../../content/spiel/geschichte/theke.txt")),
    // (wave 5, part 2) the errands, the taxi, the shift (fahrten.rs)
    ("fahrten", include_str!("../../content/spiel/geschichte/fahrten.txt")),
    // (wave 5, the story) the chapters' talks (kapitel.rs)
    ("k_hagedorn", include_str!("../../content/spiel/geschichte/k_hagedorn.txt")),
    ("k_lindner", include_str!("../../content/spiel/geschichte/k_lindner.txt")),
    ("k_kunden", include_str!("../../content/spiel/geschichte/k_kunden.txt")),
    ("k_brandes", include_str!("../../content/spiel/geschichte/k_brandes.txt")),
    ("k_wendt", include_str!("../../content/spiel/geschichte/k_wendt.txt")),
    ("k_sommer", include_str!("../../content/spiel/geschichte/k_sommer.txt")),
    ("k_liesel", include_str!("../../content/spiel/geschichte/k_liesel.txt")),
    ("k_wirt", include_str!("../../content/spiel/geschichte/k_wirt.txt")),
    ("k_pfeiffer", include_str!("../../content/spiel/geschichte/k_pfeiffer.txt")),
    ("k_grabow", include_str!("../../content/spiel/geschichte/k_grabow.txt")),
    ("k_achenbach", include_str!("../../content/spiel/geschichte/k_achenbach.txt")),
    ("k_thiele", include_str!("../../content/spiel/geschichte/k_thiele.txt")),
    ("k_turmuhr", include_str!("../../content/spiel/geschichte/k_turmuhr.txt")),
    ("k_wand", include_str!("../../content/spiel/geschichte/k_wand.txt")),
    ("k_onkel", include_str!("../../content/spiel/geschichte/k_onkel.txt")),
    ("k_nische", include_str!("../../content/spiel/geschichte/k_nische.txt")),
    ("k_rat", include_str!("../../content/spiel/geschichte/k_rat.txt")),
    ("kassenbuch", include_str!("../../content/spiel/geschichte/kassenbuch.txt")),
];

/// the story at the start: 12 Mark in the pocket, the key of the workshop, 1200 Mark of the uncle's debts
pub const ANFANG: &str = "earn 1200; give schluessel; counter schulden = 120000";

/// what a press on "use" does at a thing
#[derive(Clone, Debug)]
pub struct Regel {
    pub ding: String,
    pub wenn: Option<Cond>,
    pub tue: Option<Effects>,
    /// the text to show (German, its own key); "{geld:ZÄHLER}" shows a counter as money
    pub sage: Option<String>,
    pub zeile: u32,
}

/// the content
#[derive(Clone, Debug)]
pub struct Inhalt {
    pub dinge: ItemDefs,
    pub auftraege: QuestDefs,
    pub dialoge: Vec<(String, Dialog)>,
    pub regeln: Vec<Regel>,
}

/// benutzen.txt -> its rules (an error names the line)
pub fn regeln_lesen(src: &str) -> Result<Vec<Regel>, String> {
    let mut out = Vec::new();
    for (i, zeile) in src.lines().enumerate() {
        let nr = i as u32 + 1;
        let l = zeile.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let Some(rest) = l.strip_prefix("use ") else { return Err(format!("benutzen.txt:{nr}: „use“ erwartet")) };
        // the text last: say "…"
        let (rest, sage) = match rest.find(" say \"") {
            Some(k) => {
                let t = &rest[k + 6..];
                let Some(t) = t.strip_suffix('"') else { return Err(format!("benutzen.txt:{nr}: der Text endet nicht mit \"")) };
                if t.contains('"') {
                    return Err(format!("benutzen.txt:{nr}: ein \" im Text"));
                }
                (&rest[..k], Some(String::from(t)))
            }
            None => (rest, None),
        };
        let (rest, tue) = match rest.find(" do ") {
            Some(k) => (&rest[..k], Some(Effects::parse(&rest[k + 4..]).map_err(|e| format!("benutzen.txt:{nr}: {e}"))?)),
            None => (rest, None),
        };
        let (ding, wenn) = match rest.find(" if ") {
            Some(k) => (&rest[..k], Some(Cond::parse(&rest[k + 4..]).map_err(|e| format!("benutzen.txt:{nr}: {e}"))?)),
            None => (rest, None),
        };
        let ding = ding.trim();
        if ding.is_empty() || !ding.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            return Err(format!("benutzen.txt:{nr}: kein Ding „{ding}“"));
        }
        out.push(Regel { ding: String::from(ding), wenn, tue, sage, zeile: nr });
    }
    Ok(out)
}

impl Inhalt {
    /// the built-in files
    pub fn eingebaut() -> Result<Inhalt, String> {
        let dinge = ItemDefs::parse(DINGE).map_err(|e| format!("dinge.txt: {e}"))?;
        let mut auftraege = QuestDefs::parse(AUFTRAEGE).map_err(|e| format!("auftraege.txt: {e}"))?;
        for q in QuestDefs::parse(KAPITEL).map_err(|e| format!("kapitel.txt: {e}"))?.iter() {
            auftraege.add(q.clone());
        }
        let mut dialoge = Vec::new();
        for (n, src) in DIALOGE {
            dialoge.push((String::from(n), Dialog::parse(src).map_err(|e| format!("{n}.txt: {e}"))?));
        }
        let regeln = regeln_lesen(BENUTZEN)?;
        Ok(Inhalt { dinge, auftraege, dialoge, regeln })
    }

    pub fn dialog(&self, name: &str) -> Option<(usize, &Dialog)> {
        self.dialoge.iter().enumerate().find(|(_, (n, _))| n == name).map(|(i, (_, d))| (i, d))
    }

    /// the story as it starts
    pub fn anfang(&self) -> Story {
        let mut s = Story::new(self.dinge.clone(), self.auftraege.clone());
        if let Ok(fx) = Effects::parse(ANFANG) {
            let _ = s.apply(&fx);
        }
        s.take_events();
        s
    }

    /// what the content's validations find: the dialogs' problems (unknown items, quests, steps, jumps, speakers) and
    /// the rules' references
    pub fn probleme(&self) -> Vec<String> {
        let story = self.anfang();
        let known = Known::of(&story);
        let mut out = Vec::new();
        for (n, d) in &self.dialoge {
            for p in d.problems(&known) {
                out.push(format!("{n}.txt: {}", zeige(&p)));
            }
        }
        for r in &self.regeln {
            let mut ps: Vec<Problem> = Vec::new();
            let mut refs = Refs::default();
            if let Some(c) = &r.wenn {
                c.refs(&mut refs);
            }
            if let Some(e) = &r.tue {
                e.refs(&mut refs);
            }
            known.check(&refs, r.zeile, &mut ps);
            for p in ps {
                out.push(format!("benutzen.txt: {}", zeige(&p)));
            }
        }
        out
    }
}

fn zeige(p: &Problem) -> String {
    format!("{p}")
}
