// autocorrect -- (JD20) corrections while typing, as an office suite's AutoCorrect makes them: a
// list of replacements, the first letter of a sentence in upper case, two initial capitals made
// one ("ZWei" -> "Zwei"), the names of the days capitalised where the language writes them so
//
//   AutoCorrect::new(lang)            the start list of the language and every switch on;
//                                     AutoCorrect::empty(lang) without a list
//   ac.correct(before) -> Option<Fix> after a word ended (a blank, punctuation, a line break
//                                     typed): `before` is the text up to and with that
//                                     character; the fix replaces before[start..end] by `with`
//   ac.entries() / add(from, to) / remove(from) / lookup(word) / set_entries(v)
//   ac.to_text() / AutoCorrect::from_text(lang, text)   the list as lines "from<TAB>to"
//   ac.language()
//   switches: replace (the list), sentence_caps, two_initials, weekdays
//
// The start lists are this crate's own and small: a few frequent typing errors per language
// (de, en, es, it, fr; other languages start empty) and the three marks (c), (r), (tm).  A list
// entry matches the word as typed, its lower-case form for a Capitalised or UPPER word (the
// replacement then takes that case), or the whole chunk since the last blank ("(c)").  The day
// names are capitalised in German and English only: Spanish, Italian and French write them in
// lower case.  A sentence starts at the beginning of the text, after a line break, and after
// '.', '!' or '?' with a blank -- except after an abbreviation of the language's short list, a
// word with a dot inside ("z.B."), a single letter ("J.") or a number ("1. Mai").  Two initial
// capitals are corrected in words of three letters or more whose other letters are all lower
// case, except the plural of an abbreviation ("PCs").

use alloc::string::String;
use alloc::vec::Vec;

use crate::check::{lower, title, upper};

/// a correction: before[start..end] becomes `with`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub start: usize,
    pub end: usize,
    pub with: String,
}

/// corrections while typing for one language (see the module header)
#[derive(Clone, Debug)]
pub struct AutoCorrect {
    /// replace text while typing (the list)
    pub replace: bool,
    /// the first letter of a sentence in upper case
    pub sentence_caps: bool,
    /// TWo INitial CApitals corrected
    pub two_initials: bool,
    /// the names of the days capitalised (where the language does)
    pub weekdays: bool,
    list: Vec<(String, String)>,
    lang: String,
}

// the start lists: (from, to), this crate's own
const MARKS: &[(&str, &str)] = &[("(c)", "\u{00A9}"), ("(r)", "\u{00AE}"), ("(tm)", "\u{2122}")];
const DE: &[(&str, &str)] = &[
    ("dei", "die"),
    ("dsa", "das"),
    ("ud", "und"),
    ("nciht", "nicht"),
    ("ncht", "nicht"),
    ("wrid", "wird"),
    ("vieleicht", "vielleicht"),
    ("vielelicht", "vielleicht"),
    ("nähmlich", "nämlich"),
    ("seperat", "separat"),
    ("addresse", "adresse"),
    ("rythmus", "rhythmus"),
    ("maschiene", "maschine"),
    ("agressiv", "aggressiv"),
    ("wiederspiegeln", "widerspiegeln"),
];
const EN: &[(&str, &str)] = &[
    ("teh", "the"),
    ("adn", "and"),
    ("i", "I"),
    ("recieve", "receive"),
    ("seperate", "separate"),
    ("definately", "definitely"),
    ("occured", "occurred"),
    ("untill", "until"),
    ("wich", "which"),
    ("becuase", "because"),
    ("thier", "their"),
    ("accomodate", "accommodate"),
];
const ES: &[(&str, &str)] = &[
    ("qeu", "que"),
    ("tambien", "también"),
    ("despues", "después"),
    ("aqui", "aquí"),
    ("ademas", "además"),
    ("nesecario", "necesario"),
    ("atravez", "a través"),
];
const IT: &[(&str, &str)] = &[
    ("perchè", "perché"),
    ("perche", "perché"),
    ("poiche", "poiché"),
    ("affinche", "affinché"),
    ("propio", "proprio"),
    ("aereoporto", "aeroporto"),
];
const FR: &[(&str, &str)] = &[
    ("apres", "après"),
    ("deja", "déjà"),
    ("voila", "voilà"),
    ("parmis", "parmi"),
    ("developpement", "développement"),
    ("quelquechose", "quelque chose"),
    ("aujourdhui", "aujourd'hui"),
];

const DAYS_DE: &[&str] = &["montag", "dienstag", "mittwoch", "donnerstag", "freitag", "samstag", "sonnabend", "sonntag"];
const DAYS_EN: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

// abbreviations after which no sentence starts (without their last dot, lower case)
const ABBR_DE: &[&str] = &["bzw", "ca", "evtl", "ggf", "inkl", "nr", "usw", "vgl", "hr", "fr", "dr", "prof", "st", "str", "abs", "bspw"];
const ABBR_EN: &[&str] = &["etc", "vs", "mr", "mrs", "ms", "dr", "prof", "st", "no", "approx", "fig"];
const ABBR_ES: &[&str] = &["sr", "sra", "srta", "dr", "dra", "etc", "pág", "núm", "aprox", "ud", "uds"];
const ABBR_IT: &[&str] = &["sig", "sigg", "dott", "ecc", "pag", "prof", "ing", "avv"];
const ABBR_FR: &[&str] = &["m", "mme", "mlle", "dr", "etc", "cf", "env", "p", "pr"];

// the primary language of a tag ("de-DE" -> "de")
fn primary(lang: &str) -> String {
    lower(lang.split(['-', '_']).next().unwrap_or(""))
}

impl AutoCorrect {
    /// the start list of the language (see the module header), every switch on
    pub fn new(lang: &str) -> AutoCorrect {
        let mut ac = AutoCorrect::empty(lang);
        let own: &[(&str, &str)] = match primary(lang).as_str() {
            "de" => DE,
            "en" => EN,
            "es" => ES,
            "it" => IT,
            "fr" => FR,
            _ => &[],
        };
        for (f, t) in MARKS.iter().chain(own) {
            ac.add(f, t);
        }
        ac
    }

    /// no list, every switch on
    pub fn empty(lang: &str) -> AutoCorrect {
        AutoCorrect { replace: true, sentence_caps: true, two_initials: true, weekdays: true, list: Vec::new(), lang: String::from(lang) }
    }

    /// the language it was made for
    pub fn language(&self) -> &str {
        &self.lang
    }

    /// the list: (from, to), sorted by from
    pub fn entries(&self) -> &[(String, String)] {
        &self.list
    }

    /// add or change an entry (an empty or blank from is refused) -> it was taken
    pub fn add(&mut self, from: &str, to: &str) -> bool {
        let f = from.trim();
        if f.is_empty() || f.contains(char::is_whitespace) || to.contains(['\n', '\t']) {
            return false;
        }
        match self.list.binary_search_by(|e| e.0.as_str().cmp(f)) {
            Ok(i) => self.list[i].1 = String::from(to),
            Err(i) => self.list.insert(i, (String::from(f), String::from(to))),
        }
        true
    }

    /// take an entry off the list -> it was there
    pub fn remove(&mut self, from: &str) -> bool {
        match self.list.binary_search_by(|e| e.0.as_str().cmp(from)) {
            Ok(i) => {
                self.list.remove(i);
                true
            }
            Err(_) => false,
        }
    }

    /// replace the list
    pub fn set_entries(&mut self, v: &[(String, String)]) {
        self.list.clear();
        for (f, t) in v {
            self.add(f, t);
        }
    }

    /// the replacement of a word: the entry as typed, else of its lower-case form in the
    /// word's case (Capitalised, UPPER)
    pub fn lookup(&self, word: &str) -> Option<String> {
        let get = |w: &str| self.list.binary_search_by(|e| e.0.as_str().cmp(w)).ok().map(|i| self.list[i].1.clone());
        if let Some(t) = get(word) {
            return Some(t);
        }
        let l = lower(word);
        if l == word {
            return None;
        }
        let t = get(&l)?;
        let letters = word.chars().filter(|c| c.is_alphabetic()).count();
        if letters > 1 && word.chars().all(|c| !c.is_lowercase()) {
            Some(upper(&t))
        } else if word.chars().next().is_some_and(char::is_uppercase) {
            Some(title(&t))
        } else {
            None
        }
    }

    /// the list as text: a line "from<TAB>to" per entry
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        for (f, t) in &self.list {
            s.push_str(f);
            s.push('\t');
            s.push_str(t);
            s.push('\n');
        }
        s
    }

    /// a list from to_text()'s form (every switch on); lines without a tab are skipped
    pub fn from_text(lang: &str, text: &str) -> AutoCorrect {
        let mut ac = AutoCorrect::empty(lang);
        for l in text.lines() {
            if let Some((f, t)) = l.split_once('\t') {
                ac.add(f, t);
            }
        }
        ac
    }

    /// the correction after a word ended (see the module header): `before` ends with the
    /// character that ended it
    pub fn correct(&self, before: &str) -> Option<Fix> {
        let delim = before.chars().next_back()?;
        if delim.is_alphanumeric() || delim == '\'' || delim == '-' {
            return None;
        }
        let body = &before[..before.len() - delim.len_utf8()];
        // the chunk since the last blank, and the word in it (punctuation around it off)
        let cs = body.rfind(char::is_whitespace).map_or(0, |i| i + body[i..].chars().next().map_or(1, char::len_utf8));
        let chunk = &body[cs..];
        if chunk.is_empty() {
            return None;
        }
        if self.replace {
            if let Some(t) = self.list.binary_search_by(|e| e.0.as_str().cmp(chunk)).ok().map(|i| self.list[i].1.clone()) {
                if !chunk.chars().any(char::is_alphabetic) || chunk.chars().any(|c| !c.is_alphanumeric()) {
                    return (t != chunk).then(|| Fix { start: cs, end: body.len(), with: t });
                }
            }
        }
        let lead = chunk.len() - chunk.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
        let core = chunk[lead..].trim_end_matches(|c: char| !c.is_alphanumeric());
        if core.is_empty() || !core.chars().next().is_some_and(char::is_alphabetic) {
            return None;
        }
        let (ws, we) = (cs + lead, cs + lead + core.len());
        let mut w = String::from(core);
        if self.replace {
            if let Some(t) = self.lookup(&w) {
                w = t;
            }
        }
        if self.two_initials && w == core {
            w = two_initials(&w);
        }
        if self.weekdays && self.days().contains(&w.as_str()) {
            w = title(&w);
        }
        if self.sentence_caps && w.chars().next().is_some_and(char::is_lowercase) && self.sentence_start(&before[..ws]) {
            w = title(&w);
        }
        (w != core).then(|| Fix { start: ws, end: we, with: w })
    }

    fn days(&self) -> &'static [&'static str] {
        match primary(&self.lang).as_str() {
            "de" => DAYS_DE,
            "en" => DAYS_EN,
            _ => &[],
        }
    }

    fn abbreviations(&self) -> &'static [&'static str] {
        match primary(&self.lang).as_str() {
            "de" => ABBR_DE,
            "en" => ABBR_EN,
            "es" => ABBR_ES,
            "it" => ABBR_IT,
            "fr" => ABBR_FR,
            _ => &[],
        }
    }

    // a sentence starts after `prefix` (the text before the word)
    fn sentence_start(&self, prefix: &str) -> bool {
        let p = prefix.trim_end_matches(|c: char| c.is_whitespace() && c != '\n' && c != '\r');
        if p.is_empty() || p.ends_with(['\n', '\r']) {
            return true;
        }
        if p.len() == prefix.len() {
            return false; // no blank before the word
        }
        // the end of the previous chunk: closing quotes and brackets off, then . ! ?
        let q = p.trim_end_matches(['"', '\'', ')', ']', '\u{201C}', '\u{201D}', '\u{2019}', '\u{00BB}', '\u{00AB}']);
        let Some(end) = q.chars().next_back() else { return false };
        if end == '!' || end == '?' {
            return true;
        }
        if end != '.' {
            return false;
        }
        let prev_start = q.rfind(char::is_whitespace).map_or(0, |i| i + 1);
        let prev = q[prev_start..q.len() - 1].trim_start_matches(['(', '[', '"', '\'', '\u{201E}', '\u{201C}', '\u{00AB}']);
        if prev.is_empty() {
            return true; // "..." alone
        }
        if prev.contains('.') || prev.chars().count() == 1 || prev.chars().all(|c| c.is_ascii_digit()) {
            return false; // "z.B.", "J.", "1."
        }
        !self.abbreviations().contains(&lower(prev).as_str())
    }
}

// "ZWei" -> "Zwei": two capitals, then lower-case letters only (not "PCs")
fn two_initials(w: &str) -> String {
    let cs: Vec<char> = w.chars().collect();
    if cs.len() < 3 || !cs[0].is_uppercase() || !cs[1].is_uppercase() || !cs[2..].iter().all(|c| c.is_lowercase()) {
        return String::from(w);
    }
    if cs.len() == 3 && cs[2] == 's' {
        return String::from(w);
    }
    let mut out = String::new();
    out.push(cs[0]);
    out.extend(cs[1].to_lowercase());
    out.extend(&cs[2..]);
    out
}
