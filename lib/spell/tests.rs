// the crate's unit tests (cargo test -p jflib-spell --lib; build_rs.py's suite runs them): (JD20)
// the exceptions of the proofing options, repeated words, AutoCorrect.  The Hunspell reader
// itself is tested by apps/spelltest against real dictionaries and Hunspell.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{repeated, tokens, tokens_with, AutoCorrect, Dictionary, Fix, Mark, Opts, Speller};

const AFF: &str = "SET UTF-8\nLANG de_DE\nTRY esianrtolcdugmphbfwkzvüäöß\n";
const DIC: &str = "8\nHaus\nder\nText\nund\nein\nist\nWort\nhier\n";

fn speller() -> Speller {
    Speller::with_dictionary(Dictionary::from_bytes(AFF.as_bytes(), DIC.as_bytes()), "de-DE")
}

fn words(text: &str, opts: &Opts) -> Vec<String> {
    tokens_with(text, &[], opts).iter().map(|t| String::from(&text[t.start..t.end])).collect()
}

fn marks(sp: &mut Speller, text: &str) -> Vec<(String, bool)> {
    sp.errors(text).iter().map(|m: &Mark| (String::from(&text[m.start..m.end]), m.repeated)).collect()
}

#[test]
fn default_opts_are_the_old_tokens() {
    let t = "Haus MP3 www.example.org ABC Text";
    assert_eq!(tokens(t, &[]), tokens_with(t, &[], &Opts::default()));
    assert_eq!(words(t, &Opts::default()), ["Haus", "ABC", "Text"]);
}

#[test]
fn exceptions() {
    let t = "Haus MP3 http://x.de/Pfad ABC A Text";
    let all = Opts { ignore_upper: false, ignore_digits: false, ignore_addresses: false, repeated: false };
    assert_eq!(words(t, &all), ["Haus", "MP3", "http", "x", "de", "Pfad", "ABC", "A", "Text"]);
    let upper = Opts { ignore_upper: true, ..all };
    // a single capital letter is no word in UPPER CASE, "MP3" is one
    assert_eq!(words(t, &upper), ["Haus", "http", "x", "de", "Pfad", "A", "Text"]);
    assert_eq!(words(t, &Opts::office()), ["Haus", "A", "Text"]);
}

#[test]
fn repeated_words() {
    let t = "der der Text Text\nText und Und, und";
    let toks = tokens(t, &[]);
    let r: Vec<&str> = repeated(t, &toks).iter().map(|&(a, b)| &t[a..b]).collect();
    // not across the line break, not across the comma; case does not count
    assert_eq!(r, ["der", "Text", "Und"]);
}

#[test]
fn speller_errors() {
    let mut sp = speller();
    assert_eq!(marks(&mut sp, "Hier ist ein Hasu"), [(String::from("Hasu"), false)]);
    // repeated words only with the option; UPPER words checked by default
    assert_eq!(marks(&mut sp, "der der XYZ"), [(String::from("XYZ"), false)]);
    let rev = sp.revision();
    sp.set_options(Opts::office());
    assert_ne!(sp.revision(), rev);
    assert_eq!(marks(&mut sp, "der der XYZ"), [(String::from("der"), true)]);
    // a misspelled word twice: marked as misspelled, not as repeated
    assert_eq!(marks(&mut sp, "Hasu Hasu"), [(String::from("Hasu"), false), (String::from("Hasu"), false)]);
    assert_eq!(sp.misspelled("Haus MP3 XYZ"), []);
}

fn fix(ac: &AutoCorrect, before: &str) -> Option<String> {
    ac.correct(before).map(|Fix { start, end, with }| {
        let mut s = String::from(&before[..start]);
        s.push_str(&with);
        s.push_str(&before[end..]);
        s
    })
}

#[test]
fn autocorrect_list() {
    let mut ac = AutoCorrect::new("de-DE");
    ac.sentence_caps = false;
    assert_eq!(fix(&ac, "das ist nciht ").as_deref(), Some("das ist nicht "));
    assert_eq!(fix(&ac, "das ist Nciht,").as_deref(), Some("das ist Nicht,"));
    assert_eq!(fix(&ac, "das ist NCIHT.").as_deref(), Some("das ist NICHT."));
    assert_eq!(fix(&ac, "Copyright (c) ").as_deref(), Some("Copyright \u{00A9} "));
    // a word not on the list, a word still being typed
    assert_eq!(fix(&ac, "das ist gut "), None);
    assert_eq!(fix(&ac, "das ist ncih"), None);
    assert!(ac.add("jfd", "JFDiagrammer"));
    assert!(!ac.add("zwei wörter", "x"));
    assert_eq!(fix(&ac, "mit jfd ").as_deref(), Some("mit JFDiagrammer "));
    assert!(ac.remove("jfd"));
    assert_eq!(fix(&ac, "mit jfd "), None);
    let back = AutoCorrect::from_text("de-DE", &ac.to_text());
    assert_eq!(back.entries(), ac.entries());
    ac.replace = false;
    assert_eq!(fix(&ac, "das ist nciht "), None);
    // every language has its own list
    assert_eq!(fix(&AutoCorrect::new("en-US"), "and teh ").as_deref(), Some("and the "));
    assert_eq!(fix(&AutoCorrect::new("en-US"), "and i ").as_deref(), Some("and I "));
    assert_eq!(fix(&AutoCorrect::new("fr-FR"), "et deja ").as_deref(), Some("et déjà "));
    assert_eq!(fix(&AutoCorrect::new("nl-NL"), "en teh "), None);
}

#[test]
fn autocorrect_caps() {
    let ac = AutoCorrect::new("de-DE");
    // two initial capitals, not the plural of an abbreviation
    assert_eq!(fix(&ac, "Das ZWei ").as_deref(), Some("Das Zwei "));
    assert_eq!(fix(&ac, "Die PCs "), None);
    assert_eq!(fix(&ac, "Die ABC "), None);
    // the start of a sentence: the text's, after a line break, after . ! ?
    assert_eq!(fix(&ac, "haus ").as_deref(), Some("Haus "));
    assert_eq!(fix(&ac, "Ende.\nanfang ").as_deref(), Some("Ende.\nAnfang "));
    assert_eq!(fix(&ac, "Ende. anfang ").as_deref(), Some("Ende. Anfang "));
    assert_eq!(fix(&ac, "Was? nein ").as_deref(), Some("Was? Nein "));
    // not after an abbreviation, a number, a single letter, a dot inside
    assert_eq!(fix(&ac, "Das ist z.B. gut "), None);
    assert_eq!(fix(&ac, "Es gibt usw. mehr "), None);
    assert_eq!(fix(&ac, "Am 1. mai "), None);
    assert_eq!(fix(&ac, "Von J. meier "), None);
    // the days: German and English, not Spanish
    assert_eq!(fix(&ac, "Bis montag ").as_deref(), Some("Bis Montag "));
    assert_eq!(fix(&AutoCorrect::new("en-GB"), "See you on monday.").as_deref(), Some("See you on Monday."));
    assert_eq!(fix(&AutoCorrect::new("es-ES"), "Hasta el lunes "), None);
}
